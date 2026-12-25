//! `kero codex` subcommands (lint, gaps, export, concepts) and semantic state adapters.

use super::*;

/// Load every codex file in a directory.
pub(crate) fn load_codex(dir: &str) -> kerotakis_codex::Codex {
    let mut all = kerotakis_codex::Codex::default();
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| {
        eprintln!("kero codex: cannot read {dir}: {e}");
        std::process::exit(1);
    });
    let mut files: Vec<std::path::PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    // load_dir finds codex/i18n/*.toml as well as the English source. A
    // loader that walks the directory itself sees only English, and
    // nothing would fail — the catalogue would simply stop being German.
    let _ = files;
    let loaded = kerotakis_codex::Codex::load_dir(std::path::Path::new(dir)).unwrap_or_else(|e| {
        eprintln!("kero codex: {dir}: {e}");
        std::process::exit(1);
    });
    all.reactions.extend(loaded.reactions);
    all.models.extend(loaded.models);
    all
}

/// Validate the codex — structurally, and by replaying every entry through
/// the real solvers. A claim the chemistry no longer supports is an error,
/// which is the whole point of the format.
pub(crate) fn codex_lint(dir: &str) -> ! {
    let codex = load_codex(dir);
    let vocabulary = load_vocabulary(dir);
    let mut problems = codex.structural_problems();
    let mut stale: Vec<String> = Vec::new();

    for entry in &codex.reactions {
        let mut bench = Bench::new();
        let mut stack = build_stack();
        let mut observed: Vec<Event> = Vec::new();
        let mut semantic_trace = kerotakis_codex::semantic::Trace {
            states: vec![semantic_state(&bench)],
        };
        let mut failed = false;
        for line in entry.setup.script.lines() {
            match kerotakis_core::script::parse_op(line) {
                Ok(None) => {}
                Ok(Some(op)) => {
                    match bench.step_with(op, &mut stack, &kerotakis_safety::ReactiveGroupScreen) {
                        Ok(mut events) => {
                            // Scalar events belong only to this operation's
                            // post-state; never leak an older reading into a
                            // later `after:N` selector.
                            let scalar_events = semantic_scalar_events(&events);
                            observed.append(&mut events);
                            let mut state = semantic_state(&bench);
                            state.events = scalar_events;
                            semantic_trace.states.push(state);
                        }
                        Err(e) => {
                            problems.push(format!("{}: setup failed: {e}", entry.id));
                            failed = true;
                            break;
                        }
                    }
                }
                Err(e) => {
                    problems.push(format!("{}: bad setup script: {e}", entry.id));
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            continue;
        }
        for event in &observed {
            if let Event::SolverFailed { solver, detail, .. } = event {
                problems.push(format!(
                    "{}: solver '{solver}' could not answer during the setup: {detail}",
                    entry.id
                ));
            }
        }
        for anchor in &entry.spine {
            if !vocabulary.concepts.is_empty() && vocabulary.get(anchor).is_none() {
                problems.push(format!(
                    "{}: spine anchor '{anchor}' is not a topic in concepts.toml",
                    entry.id
                ));
            }
        }
        for claim in &entry.expect.events {
            if !observed
                .iter()
                .any(|e| kerotakis_codex::event_matches(e, claim))
            {
                problems.push(format!(
                    "{}: claims '{claim}', which the solvers did not produce",
                    entry.id
                ));
            }
        }
        for claim in &entry.expect.absent {
            if observed
                .iter()
                .any(|e| kerotakis_codex::event_matches(e, claim))
            {
                problems.push(format!(
                    "{}: claims '{claim}' does NOT happen, but it did",
                    entry.id
                ));
            }
        }
        for (index, assertion) in entry.expect.assertions.iter().enumerate() {
            if let Err(detail) = assertion.evaluate(&semantic_trace) {
                problems.push(format!(
                    "{}: semantic assertion {} ({:?}) did not hold: {detail}",
                    entry.id,
                    index + 1,
                    assertion.kind
                ));
            }
        }
        // Collect what the engine actually produced, so the prose can be
        // checked against it — see `kerotakis_codex::prose`.
        let mut values = kerotakis_codex::prose::EngineValues::default();
        for e in &observed {
            match e {
                Event::Added { moles, .. }
                | Event::Dissolved { moles, .. }
                | Event::Precipitated { moles, .. }
                | Event::GasEvolved { moles, .. }
                | Event::GasAbsorbed { moles, .. }
                | Event::Consumed { moles, .. }
                | Event::Plated { moles, .. }
                | Event::Electrolysed { moles, .. }
                | Event::Reacted { moles, .. } => values.moles.push(moles.0),
                _ => {}
            }
            // The mass equivalent of whatever moved. An entry that says
            // "weigh out 5.844 g" is quoting an amount the bench knows,
            // but once the salt dissolves there is no portion left to
            // compute a mass from, so it has to be caught at the event.
            if let Event::Added { species, moles, .. }
            | Event::Dissolved { species, moles, .. }
            | Event::Precipitated { species, moles, .. }
            | Event::Consumed { species, moles, .. }
            | Event::Plated { species, moles, .. }
            | Event::Electrolysed { species, moles, .. }
            | Event::GasEvolved { species, moles, .. }
            | Event::GasAbsorbed { species, moles, .. } = e
            {
                if let Some(d) = kerotakis_core::species::lookup(species) {
                    values.grams.push(moles.0 * d.molar_mass);
                }
            }
            match e {
                Event::TemperatureChanged { from, to, .. } => {
                    values.celsius.push(from.to_celsius());
                    values.celsius.push(to.to_celsius());
                    // Prose usually quotes the *rise*, not the reading: "a
                    // rise of roughly 10 °C" is the sentence an author
                    // writes, and it is as much a result as either endpoint.
                    values.celsius.push((to.0 - from.0).abs());
                }
                Event::ThermalEquilibrium { temperature, .. } => {
                    values.celsius.push(temperature.to_celsius())
                }
                Event::SolutionCharacterized { ph, .. } => values.ph.push(*ph),
                _ => {}
            }
            if let Event::Reacted { seconds, .. } = e {
                values.seconds.push(*seconds);
            }
        }
        // Molar masses are engine-known quantities and get quoted as such
        // — "172 g of gypsum is 36 g of water" is arithmetic on the
        // registry, not a number from thin air.
        for d in kerotakis_core::species::REGISTRY {
            values.grams.push(d.molar_mass);
        }
        for v in &bench.vessels {
            values.celsius.push(v.temperature.to_celsius());
            values.grams.push(v.mass().0);
            values.seconds.push(v.elapsed_seconds);
            if let Some(info) = &v.solution {
                values.ph.push(info.ph);
            }
            for p in &v.contents {
                values.moles.push(p.moles.0);
                if let Some(d) = kerotakis_core::species::lookup(&p.species) {
                    values.grams.push(p.moles.0 * d.molar_mass);
                }
            }
        }
        stale.extend(
            kerotakis_codex::prose::unsupported(entry, &values)
                .into_iter()
                .map(|q| format!("{}: {}", entry.id, q.describe())),
        );

        let vessel = bench.vessel(VesselId(0)).expect("first vessel");
        if let Some(range) = entry.expect.ph {
            match vessel.solution.as_ref().map(|s| s.ph) {
                Some(ph) if range.contains(ph) => {}
                Some(ph) => problems.push(format!(
                    "{}: claims pH {}–{}, computed {ph:.2}",
                    entry.id, range.min, range.max
                )),
                None => problems.push(format!(
                    "{}: claims a pH, but no solver characterised the solution",
                    entry.id
                )),
            }
        }
        if let Some(range) = entry.expect.temperature_c {
            let t = vessel.temperature.to_celsius();
            if !range.contains(t) {
                problems.push(format!(
                    "{}: claims {}–{} °C, computed {t:.1} °C",
                    entry.id, range.min, range.max
                ));
            }
        }
    }

    if problems.is_empty() {
        println!(
            "codex ok: {} entries, {} concepts, {} models ({} progressions) — every claim replayed through the solvers",
            codex.reactions.len(),
            codex.concept_index().len(),
            codex.models.len(),
            codex.model_chains().len(),
        );
        // Say what is checked and what is declared not to be. With
        // `equation` and `summary` separate, an entry with no equation is
        // making a statement rather than leaving a hole.
        let audit = codex.equation_audit();
        println!(
            "  equations: {} balanced (atoms and charge); {} entries describe something that is not a reaction",
            audit.balanced, audit.summary_only
        );
        if !stale.is_empty() {
            println!(
                "  prose: {} number(s) in register text that this replay does not account for —",
                stale.len()
            );
            for s in stale.iter().take(20) {
                println!("    · {s}");
            }
            if stale.len() > 20 {
                println!("    · … and {} more", stale.len() - 20);
            }
        }
        let pred = codex.prediction_audit();
        println!(
            "  predictions: {} questions, {}/{} wrong answers say what believing them reveals",
            pred.predictions, pred.diagnosed, pred.distractors
        );
        std::process::exit(0);
    }
    eprintln!("codex: {} problem(s)", problems.len());
    for p in &problems {
        eprintln!("  · {p}");
    }
    std::process::exit(1);
}

pub(crate) fn semantic_state(bench: &Bench) -> kerotakis_codex::semantic::State {
    use kerotakis_codex::semantic::{State, VesselValues};
    let vessels = bench
        .vessels
        .iter()
        .map(|v| {
            let mut moles = std::collections::BTreeMap::new();
            for portion in &v.contents {
                *moles.entry(portion.species.0.clone()).or_insert(0.0) += portion.moles.0;
            }
            (
                format!("v{}", v.id.0 + 1),
                VesselValues {
                    mass_g: v.mass().0,
                    temperature_c: v.temperature.to_celsius(),
                    pressure_kpa: v.pressure.0 / 1_000.0,
                    elapsed_s: v.elapsed_seconds,
                    ph: v.solution.as_ref().map(|s| s.ph),
                    moles,
                },
            )
        })
        .collect();
    State {
        vessels,
        events: Vec::new(),
    }
}

/// Numeric event fields exposed to semantic assertions. This strict allowlist
/// makes every addition to the assertion contract deliberate.
pub(crate) fn semantic_scalar_events(
    events: &[Event],
) -> Vec<kerotakis_codex::semantic::ScalarEvent> {
    use kerotakis_codex::semantic::ScalarEvent;

    events
        .iter()
        .filter_map(|event| {
            let (kind, fields): (&str, Vec<(&str, f64)>) = match event {
                Event::VoltmeterRead { volts, .. } => ("voltmeter_read", vec![("volts", *volts)]),
                Event::CellVoltage {
                    volts,
                    standard_volts,
                    ..
                } => (
                    "cell_voltage",
                    vec![("volts", *volts), ("standard_volts", *standard_volts)],
                ),
                Event::AcidMetalCellVoltage { volts, ph, .. } => (
                    "acid_metal_cell_voltage",
                    vec![("volts", *volts), ("ph", *ph)],
                ),
                Event::Measured { value, .. } => ("measured", vec![("value", *value)]),
                _ => return None,
            };
            Some(ScalarEvent {
                kind: kind.into(),
                fields: fields
                    .into_iter()
                    .map(|(name, value)| (name.into(), value))
                    .collect(),
            })
        })
        .collect()
}

/// Load the curriculum spine, if the directory carries one.
pub(crate) fn load_vocabulary(dir: &str) -> kerotakis_codex::Vocabulary {
    let path = std::path::Path::new(dir).join("concepts.toml");
    match std::fs::read_to_string(&path) {
        Ok(text) => kerotakis_codex::Vocabulary::parse(&text).unwrap_or_else(|e| {
            eprintln!("kero codex: {}: {e}", path.display());
            std::process::exit(1);
        }),
        Err(_) => kerotakis_codex::Vocabulary::default(),
    }
}

/// What the spine says a chemistry curriculum contains that we do not
/// teach yet. This is the codex's work list, and it comes from someone
/// else's published taxonomy rather than from our own imagination.
pub(crate) fn codex_gaps(dir: &str) -> ! {
    let codex = load_codex(dir);
    let vocab = load_vocabulary(dir);
    if vocab.concepts.is_empty() {
        eprintln!("kero codex: no spine at {dir}/concepts.toml");
        std::process::exit(1);
    }
    let gaps = vocab.gaps(&codex);
    let covered = vocab.concepts.len() - gaps.len();
    println!(
        "spine: {} topics · covered {covered} · remaining {}",
        vocab.concepts.len(),
        gaps.len()
    );
    // Group by their parent topic so the list reads as areas of work.
    let mut by_area: std::collections::BTreeMap<String, Vec<&str>> = Default::default();
    for c in &gaps {
        let area = c
            .broader
            .as_deref()
            .and_then(|b| vocab.get(b).map(|p| p.label_de.clone()))
            .unwrap_or_else(|| "—".to_string());
        by_area.entry(area).or_default().push(&c.label_de);
    }
    for (area, mut topics) in by_area {
        topics.sort_unstable();
        println!("\n{area} ({}):", topics.len());
        for t in topics {
            println!("  · {t}");
        }
    }
    std::process::exit(0);
}

pub(crate) fn codex_export(dir: &str, out_path: &str) -> ! {
    let codex = load_codex(dir);
    let vocabulary = load_vocabulary(dir);
    let export = kerotakis_codex::CodexExport::build(&codex, &vocabulary);
    let json = serde_json::to_string(&export).unwrap_or_else(|e| {
        eprintln!("kero codex export: serialization failed: {e}");
        std::process::exit(1);
    });
    if let Some(parent) = std::path::Path::new(out_path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).unwrap_or_else(|e| {
                eprintln!("kero codex export: cannot create {}: {e}", parent.display());
                std::process::exit(1);
            });
        }
    }
    std::fs::write(out_path, &json).unwrap_or_else(|e| {
        eprintln!("kero codex export: cannot write {out_path}: {e}");
        std::process::exit(1);
    });
    eprintln!(
        "codex: exported {} reactions, {} models, {} concepts → {out_path}",
        export.reactions.len(),
        export.models.len(),
        export.concepts.len(),
    );
    std::process::exit(0);
}

pub(crate) fn codex_concepts(dir: &str) -> ! {
    let codex = load_codex(dir);
    for (concept, entries) in codex.concept_index() {
        println!("{concept:<28} {}", entries.join(", "));
    }
    std::process::exit(0);
}
