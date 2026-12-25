//! `kero lessons`, `materials`, `find`, and `explain` command handlers.

use super::*;

/// Everything `explain` says, as a string — the REPL prints it, the MCP
/// server returns it, and building it in one place keeps them identical.
/// BRD-002: what `find` prints.
///
/// Species and materials in one list, because `add` takes them the same
/// way and a search that separated them would teach a distinction the
/// grammar does not make. The shelf level rides along where a bottle has
/// been stocked — the question "can I still use this?" is the same
/// question as "what is it called?", asked half a step later.
/// KID-1: the fifty named bottles, in the spelling `add` takes.
///
/// `species` answers "what pure substances does the registry know"; this
/// answers "what is on the shelf a child would recognise" — vinegar, milk,
/// dish soap, yeast, cornstarch, steel wool. Each row leads with the key
/// you type, because the audit's most common failure was a learner knowing
/// exactly what they wanted and not knowing what to call it.
///
/// What a recipe cannot resolve is printed rather than dropped: milk is
/// 87% water and 13% conserved-but-unresolved milk solids, and a listing
/// that showed only the water would be claiming the rest is not there.
/// KID-17: the lessons, listed.
///
/// Thirty-eight `.lab` files ship with the bench and no command named one,
/// so `kero run lessons/fizz.lab` was reachable only by reading the
/// repository. The first line of a lesson is its title by convention; that
/// convention is now load-bearing enough to be checked by a test.
pub(crate) fn print_lessons() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lessons");
    let dir = if dir.is_dir() {
        dir
    } else {
        std::path::PathBuf::from("lessons")
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!(
            "kero lessons: no lessons directory here (looked in {}) — run from a checkout, \
             or pass a path to `kero run`",
            dir.display()
        );
        std::process::exit(2);
    };
    let mut lessons: Vec<(String, String)> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "lab"))
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_string();
            let text = std::fs::read_to_string(&path).ok()?;
            let title = text
                .lines()
                .find_map(|line| line.strip_prefix('#').map(|rest| rest.trim().to_string()))
                .unwrap_or_default();
            Some((name, title))
        })
        .collect();
    lessons.sort();
    for (name, title) in &lessons {
        println!("{name:<34} {title}");
    }
    println!(
        "— {} lessons. Run one with `kero run lessons/<name>.lab`; \
         add `--json` for one JSON object per step.",
        lessons.len()
    );
}

pub(crate) fn print_materials() {
    let recipes = kerotakis_core::material::all();
    for recipe in &recipes {
        let form = match &recipe.physical_form {
            kerotakis_data::MaterialPhysicalForm::HomogeneousLiquid => "liquid",
            kerotakis_data::MaterialPhysicalForm::Suspension => "suspension",
            kerotakis_data::MaterialPhysicalForm::Powder => "powder",
            kerotakis_data::MaterialPhysicalForm::Granules => "granules",
            kerotakis_data::MaterialPhysicalForm::BulkSolid => "solid",
            kerotakis_data::MaterialPhysicalForm::GasMixture => "gas",
            kerotakis_data::MaterialPhysicalForm::CompositeObject { .. } => "object",
            kerotakis_data::MaterialPhysicalForm::Other { .. } => "other",
        };
        let unit = match recipe.basis {
            kerotakis_core::material::MaterialBasis::MassFraction => "g",
            kerotakis_core::material::MaterialBasis::MoleFraction => "mol",
            kerotakis_core::material::MaterialBasis::VolumeFraction => "mL",
        };
        println!(
            "{:<30} {:<10} {:<3} {}",
            recipe.canonical_key, form, unit, recipe.name
        );
        // A trace component rounds to "0%" at whole percent, and a shelf
        // row that says a substance is 0% of the bottle is worse than one
        // that omits it. Small fractions keep the digits that make them
        // true.
        let percent = |value: f64| -> String {
            let pc = 100.0 * value;
            if pc >= 10.0 {
                format!("{pc:.0}%")
            } else if pc >= 1.0 {
                format!("{pc:.1}%")
            } else if pc >= 0.001 {
                format!("{pc:.3}%")
            } else {
                // A catalase surrogate is parts per million of the bottle.
                // "0.000%" would read as absent, which is the one thing it
                // is not.
                format!("{pc:.1e}%")
            }
        };
        let mut resolves: Vec<String> = recipe
            .components
            .iter()
            .map(|component| {
                format!(
                    "{} {}",
                    component.species_id,
                    percent(0.5 * (component.fraction.lower + component.fraction.upper))
                )
            })
            .collect();
        if let Some(unresolved) = &recipe.unresolved_fraction {
            let mean = 0.5 * (unresolved.lower + unresolved.upper);
            if mean > 0.0 {
                resolves.push(format!("{} conserved but unresolved", percent(mean)));
            }
        }
        if !resolves.is_empty() {
            println!("      → {}", resolves.join(", "));
        }
        let mut also: Vec<String> = Vec::new();
        for (tag, aliases) in &recipe.aliases {
            for alias in aliases {
                // Print the spelling that can actually be typed: the
                // grammar splits on whitespace, and KID-1 made the
                // underscore form of every alias resolve. Several recipes
                // carry both the spaced and the underscored spelling of one
                // name, which is now the same name — print it once.
                let writable = format!("{}[{tag}]", alias.replace(char::is_whitespace, "_"));
                if !also.contains(&writable) {
                    also.push(writable);
                }
            }
        }
        if !also.is_empty() {
            println!("      also: {}", also.join(", "));
        }
    }
    println!(
        "— {} named bottles. Add one with `add v1 <key> <amount><mol|g|mL>`; \
         `kero find <word>` searches these and the pure species together.",
        recipes.len()
    );
}

pub(crate) fn print_cabinet_search(query: &str, bench: &Bench) {
    use kerotakis_core::cabinet::{self, CabinetKind, CabinetMatch};
    let hits = cabinet::search(query, 30);
    if hits.is_empty() {
        println!("  nothing on the shelf matches '{query}'");
        return;
    }
    for hit in &hits {
        let kind = match hit.kind {
            CabinetKind::Species => "species",
            CabinetKind::Material => "material",
        };
        let level = match bench.stock.remaining(&hit.key) {
            Some(amount) => format!("  — {:.4} {} left", amount.amount, amount.unit),
            // An unstocked key is an unlimited supply, which is the
            // sandbox every script written before BRD-002 assumed. Say so
            // rather than printing a blank and letting it read as empty.
            None => "  — unstocked (unlimited)".to_string(),
        };
        let via = match (&hit.via, hit.matched) {
            (Some(alias), _) => format!("  [{alias}]"),
            (None, CabinetMatch::Substring) => String::new(),
            (None, _) => String::new(),
        };
        println!(
            "  {:<14} {:<8} {:<26} {} in {}{via}{level}",
            hit.key, kind, hit.name, hit.detail, hit.unit
        );
    }
    println!("  — add one with `add v1 <key> <amount><mol|g|mL>`");
}

/// The recipes this vessel was built from, as provenance.
///
/// Read off the bench log rather than the vessel, because the vessel keeps
/// only what a recipe could *not* resolve. A recipe that expanded cleanly
/// leaves no trace in the contents — its acetic acid is indistinguishable
/// from acetic acid poured from a bottle — and that is exactly the case
/// worth reporting: the number in front of you rests on a reviewed
/// estimate of a composition, and nothing else on screen says so.
pub(crate) fn material_provenance(bench: &Bench, target: VesselId) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let mut seen: Vec<(String, u32)> = Vec::new();
    for entry in &bench.log {
        let kerotakis_core::ops::Operator::AddMaterial {
            vessel,
            material,
            recipe_id,
            recipe_version,
            total_amount,
            ..
        } = &entry.operator
        else {
            continue;
        };
        if *vessel != target {
            continue;
        }
        // One report per recipe version, however many times it was poured:
        // the provenance of a substance does not change with the dose.
        if seen.contains(&(recipe_id.clone(), *recipe_version)) {
            continue;
        }
        seen.push((recipe_id.clone(), *recipe_version));
        let Some(recipe) = kerotakis_core::material::lookup_versioned(recipe_id, *recipe_version)
        else {
            writeln!(
                out,
                "  {target}: {material} came from recipe {recipe_id} v{recipe_version}, which this build no longer carries"
            )
            .unwrap();
            continue;
        };
        let unit = kerotakis_core::stock::stock_unit(&recipe.canonical_key)
            .map(|u| u.label())
            .unwrap_or("");
        writeln!(
            out,
            "  {target}: {} came from the recipe {}@v{} ({}), dispensed {:.4}{unit}",
            material, recipe.canonical_key, recipe.version, recipe.name, total_amount
        )
        .unwrap();
        // A confidence is a claim about how far to trust the composition,
        // so it is spelled out. `{:?}` would print "Surrogate", which is
        // an enum variant rather than a sentence and tells a learner
        // nothing about what it means for the number in front of them.
        let confidence = match recipe.confidence {
            kerotakis_core::material::MaterialConfidence::Measured => {
                "measured — the composition was determined, not assumed"
            }
            kerotakis_core::material::MaterialConfidence::Curated => {
                "curated — read off a specification or label and reviewed"
            }
            kerotakis_core::material::MaterialConfidence::Estimated => {
                "estimated — a reviewed estimate, within the stated ranges"
            }
            kerotakis_core::material::MaterialConfidence::Surrogate => {
                "surrogate — a stand-in composition that behaves like the real thing for the chemistry modelled here, and is not a claim about any particular product"
            }
        };
        writeln!(out, "    confidence: {confidence}").unwrap();
        for component in &recipe.components {
            let range = if component.fraction.lower == component.fraction.upper {
                format!("{:.4}", component.fraction.lower)
            } else {
                format!(
                    "{:.4}–{:.4}",
                    component.fraction.lower, component.fraction.upper
                )
            };
            writeln!(out, "      · {} {range}", component.species_id).unwrap();
        }
        // The honest remainder. A recipe that resolves 97% of itself is
        // making a claim about 97% of itself, and the other 3% is not
        // nothing — it is the part the review could not name.
        if let Some(unresolved) = &recipe.unresolved_fraction {
            writeln!(
                out,
                "      · unresolved {:.4}–{:.4} — real matter this recipe does not name",
                unresolved.lower, unresolved.upper
            )
            .unwrap();
        }
        for assumption in &recipe.lot_assumptions {
            writeln!(out, "    assumes: {assumption}").unwrap();
        }
    }
    out
}

/// `explain`, in the reader's language.
///
/// The CLI localised only its errors before this: `:lang de` changed every
/// other line it printed and left this command's labels English. They go
/// through the ENGINE's catalogue, under `[explain]`, rather than a CLI
/// catalogue of its own — a third file per language would break the rule
/// that adding French is one core `.toml` and one web `.json`.
///
/// **The routing value is the reader's too.** Two records disagreed about
/// this — `vessel.rs` grouped `kero explain` with the audit script and the
/// three tests that "want the SOURCE language and would be wrong to get
/// German", while `ROADMAP-GUI.md` said `Provenance::routing_in` was
/// waiting for this function to gain a locale. The owner settled it on
/// 2026-09-18: **`explain` is a user-facing command, so it answers in the
/// reader's language.**
///
/// The machine consumers keep English and are untouched, because they do
/// not read this function: `tools/chemistry-audit/analyse.py` files the
/// `routing` FIELD verbatim from the JSON, and the three tests assert on
/// that field. `routing_in(Locale::EN)` is byte-identical to `routing` by
/// construction (#642), so an English session's output does not move.
pub(crate) fn explain_text(
    bench: &Bench,
    paths: &mut Option<kerotakis_phreeqc::PhreeqcEquilibrator>,
    target: VesselId,
    locale: Locale,
) -> Result<String, String> {
    use std::fmt::Write as _;
    let vessel = bench.vessel(target).map_err(|e| e.to_string())?;
    let mut out = String::new();
    // Where the standing answer came from.
    match vessel.solution.as_ref().and_then(|s| s.provenance.as_ref()) {
        Some(p) => {
            writeln!(
                out,
                "{}",
                locale.fill(
                    "explain.answered-by",
                    "  {vessel}: answered by {engine} using {dataset}",
                    &[
                        ("vessel", &target.to_string()),
                        ("engine", &p.engine),
                        ("dataset", &p.dataset_in(locale)),
                    ],
                )
            )
            .unwrap();
            writeln!(
                out,
                "    {} {}",
                locale.t("explain.model", "model:  "),
                p.model_in(locale)
            )
            .unwrap();
            writeln!(
                out,
                "    {} {}",
                locale.t("explain.routing", "routing:"),
                p.routing_in(locale)
            )
            .unwrap();
            // A vessel that cost two solves says so here, on its own line,
            // because "which dataset answered this?" has two answers for it
            // and the one above is only the first.
            if let Some(second) = vessel
                .solution
                .as_ref()
                .and_then(|s| s.solvent_activity.as_ref())
            {
                writeln!(
                    out,
                    "    {}",
                    locale.fill(
                        "explain.solvent-activity",
                        "solvent activity: a_w = {activity} from a second speciation on \
                         {dataset} ({model}), at {molality} mol/kgw of particles and \
                         I = {ionic_strength}",
                        &[
                            ("activity", &format!("{:.5}", second.water_activity)),
                            ("dataset", &second.dataset_in(locale)),
                            ("model", &second.model_in(locale)),
                            ("molality", &format!("{:.4}", second.particle_molality)),
                            ("ionic_strength", &format!("{:.4}", second.ionic_strength)),
                        ],
                    )
                )
                .unwrap();
            }
            if !p.dataset_sources.is_empty() {
                writeln!(
                    out,
                    "    {}",
                    locale.t(
                        "explain.dataset-sources",
                        "the dataset records its own sources, e.g.:"
                    )
                )
                .unwrap();
                for src in &p.dataset_sources {
                    writeln!(out, "      · {src}").unwrap();
                }
            }
        }
        None => writeln!(
            out,
            "{}",
            locale.fill(
                "explain.uncharacterised",
                "  {vessel}: no aqueous solver has characterised this vessel",
                &[("vessel", &target.to_string())],
            )
        )
        .unwrap(),
    }
    // BRD-002: where the *contents* came from, when some of them came
    // from a recipe rather than a bottle.
    //
    // A named material is a reviewed estimate of a composition — "vinegar"
    // is 5% acetic acid within a stated range, with lot assumptions and an
    // evidence record behind it. `explain` reported the solver's
    // provenance and said nothing about that, so a vessel whose answer
    // rests half on a recipe looked exactly like one that did not. The
    // dispense is in the log, pinned to a recipe id and version precisely
    // so a replay cannot drift, which is also what makes it reportable.
    out.push_str(&material_provenance(bench, target));
    // What every other dataset says about the same vessel.
    let vessel = vessel.clone();
    match paths.as_mut() {
        None => writeln!(
            out,
            "    {}",
            locale.t(
                "explain.no-engine",
                "(no engine available to compare paths)"
            )
        )
        .unwrap(),
        Some(engine) => {
            let compared = engine.compare_paths(&vessel);
            if compared.is_empty() {
                writeln!(
                    out,
                    "    {}",
                    locale.t("explain.nothing-aqueous", "(nothing aqueous to compare)")
                )
                .unwrap();
            } else {
                writeln!(
                    out,
                    "  {}",
                    locale.t(
                        "explain.same-question",
                        "the same question, asked of every dataset:"
                    )
                )
                .unwrap();
                for path in compared {
                    // Said in the reader's language BEFORE the match takes
                    // the outcome apart: `dataset_in` borrows the whole
                    // `PathResult`, and the arms below move fields out of
                    // it.
                    let dataset = path.dataset_in(locale);
                    let model = path.model_in(locale);
                    match path.outcome {
                        kerotakis_phreeqc::PathOutcome::Solved {
                            ph,
                            ionic_strength,
                            phases,
                        } => {
                            let solids: String = phases
                                .iter()
                                .filter(|(_, m)| *m > 1e-9)
                                .map(|(n, m)| format!(" · {n} {m:.4} mol"))
                                .collect();
                            writeln!(
                                out,
                                "    {:<14} pH {ph:.3} · I = {ionic_strength:.4} m{solids}",
                                dataset
                            )
                            .unwrap();
                            writeln!(out, "      {model}").unwrap();
                        }
                        kerotakis_phreeqc::PathOutcome::CannotExpress { missing_elements } => {
                            writeln!(
                                out,
                                "    {:<14} cannot express this problem (no {})",
                                dataset,
                                missing_elements.join(", ")
                            )
                            .unwrap()
                        }
                        kerotakis_phreeqc::PathOutcome::CannotExpressPhases { missing_phases } => {
                            writeln!(
                                out,
                                "    {:<14} {}",
                                dataset,
                                locale.fill(
                                    "explain.missing-supplied-phases",
                                    "cannot compare this inventory (no admitted model for supplied solid phases: {phases})",
                                    &[("phases", &missing_phases.join(", "))],
                                )
                            )
                            .unwrap()
                        }
                        kerotakis_phreeqc::PathOutcome::Failed { detail } => {
                            let short: String = detail.lines().next().unwrap_or("").into();
                            writeln!(out, "    {:<14} could not solve it: {short}", dataset)
                                .unwrap()
                        }
                    }
                }
                // Three answers are partly answers about different
                // admissible solids, not three opinions about one activity
                // model — say so rather than leave the reader to infer it.
                let coverage = kerotakis_phreeqc::derived::phase_coverage();
                writeln!(
                    out,
                    "  note: only {} of {} mineral phases exist in every dataset, so the answers",
                    coverage.shared, coverage.total
                )
                .unwrap();
                writeln!(
                    out,
                    "  can differ in which solids they may form, not only in activity model"
                )
                .unwrap();
            }
        }
    }
    Ok(out)
}
