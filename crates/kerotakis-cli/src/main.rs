//! `kero` — the Kerotakis bench as a REPL, batch runner and JSON interface.
//!
//! The CLI consumes `kerotakis-core` only through its public API; `--json`
//! output is the API contract shared with the future wasm/mobile clients
//! (PLAN.md, "CLI first").
//!
//! Usage:
//!   kero                      interactive session
//!   kero run FILE.lab         replay a command script
//!   kero run FILE.lab --json  replay, one JSON object per step on stdout
//!   kero run FILE.lab --lang de   replay a file typed in German (or put
//!                             `lang de` on its first line); the bench
//!                             still echoes, logs and exports English
//!   kero species              list the registry
//!   kero materials            list the named household and school bottles
//!   kero find <word>          search species and materials together

mod balance_cmd;
mod balance_exercise;
mod chart_svg;
mod codex_cmd;
mod explain;
mod mechanism;

use balance_cmd::{balance_exercise_text, balance_text, ARROWS};
#[cfg(test)]
use codex_cmd::semantic_scalar_events;
use codex_cmd::{codex_concepts, codex_export, codex_gaps, codex_lint};
use explain::{explain_text, print_cabinet_search, print_lessons, print_materials};
use mechanism::mechanism_command;
mod coverage;
mod diagram;
mod fit;
mod mcp;
mod polarization;
mod provenance;
mod repl;
mod study;
mod sweep;
mod upstreams;

use std::io::{BufRead, Write};

use kerotakis_core::script::{parse_op, parse_vessel};
use kerotakis_core::*;

struct Session {
    bench: Bench,
    /// Stream position; unlike `step` (a bench log reference), inspections advance it.
    output_sequence: std::cell::Cell<u64>,
    register: Register,
    json: bool,
    stack: SolverStack,
    /// A second engine instance used only for `explain`'s path comparison,
    /// so comparing never disturbs the session's own solver state. Initialize
    /// on the first valid explanation and retain unavailable results too.
    paths: std::cell::OnceCell<Option<kerotakis_phreeqc::PhreeqcEquilibrator>>,
    /// EXP-0: loaded quest specs (lazy, from ./quests) and live states.
    quests: Vec<kerotakis_codex::quest::QuestSpec>,
    quest_states: std::collections::BTreeMap<String, kerotakis_codex::quest::QuestState>,
    /// Sealed-unknown display layer: alias → real species key. Chemistry
    /// is never touched — input words are unmasked before parsing, and
    /// rendered lines are re-masked before printing.
    aliases: std::collections::BTreeMap<String, String>,
    /// The display mask, one (real, alias) pair per sealed unknown. Kept
    /// longest-real-first so `sodium chloride` is rewritten before any
    /// fragment of it can shadow the replacement.
    masks: Vec<(String, String)>,
    /// A quest's `covers` list: the unknown's dissociation ions, which
    /// have no alias of their own to type. Applied only to lines about
    /// vessels the unknown has actually touched — chloride from a bottle
    /// of acid the learner poured themselves is not the sample's, and
    /// must not be dressed as it.
    cover_masks: Vec<(String, String)>,
    /// The vessels a sealed unknown has touched: sealed on `add`, and
    /// spread by every `Transferred` event out of a sealed vessel.
    sealed_vessels: std::collections::HashSet<VesselId>,
    /// The language the person READS in — every line this shell prints.
    ///
    /// It used to say "parser and nothing else: this shell still prints
    /// English", and that sentence was the bug. A German session parsed
    /// `zugeben v1 Wasser 100mL` and answered `v1: +5.5343 mol water`,
    /// where the same command in the GUI answers `v1: +5,5343 mol
    /// Wasser` — the host held the reader's language and handed the
    /// English-only render wrappers the register alone. The decimal
    /// separator rides here too, through `Locale::number`.
    ///
    /// Set from the INVOCATION — `--lang de`, `KERO_LANG`, or `lang de`
    /// typed at the prompt — because those are statements about the
    /// person. A `lang` directive on a file's first line is not: see
    /// `script_locale`.
    locale: kerotakis_core::Locale,
    /// The language the lines arriving are TYPED in, which reaches the
    /// parser and nothing else.
    ///
    /// Usually the same as `locale`, and separate for one case: a
    /// German-authored `.lab` that declares `lang de` on its first line.
    /// That line describes the FILE, not whoever runs it, so a shipped
    /// German lesson still reads back canonical English to an English
    /// reader — the invariant every shipped lesson, the corpus and the
    /// replay cache rest on.
    script_locale: kerotakis_core::Locale,
    /// True when the lines are being typed by the person reading the
    /// answers, i.e. the REPL. `run` is reading a file somebody else may
    /// have written, which is what makes `lang` mean two things.
    interactive: bool,
}

mod output;
mod stack;

use output::{
    calc_usage, json_explain, json_inspect, json_particles, json_step, properties_usage, run_sweep,
    usage,
};
use repl::{repl, typing_language};
use stack::{
    build_stack, explanation_paths, optional_explanation_engine, stack_from_aqueous, SharedAqueous,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("run") => {
            // The path is the first argument that is not a flag and not a
            // flag's value. Reading `args[1]` positionally worked for as
            // long as `run` took no options with values, and stops the
            // moment one does: `kero run --lang de lesson.lab` would have
            // tried to open a file called `--lang`.
            let mut path = None;
            let mut expects_value = false;
            for arg in &args[1..] {
                if expects_value {
                    expects_value = false;
                    continue;
                }
                if arg == "--lang" {
                    expects_value = true;
                    continue;
                }
                if arg.starts_with('-') {
                    continue;
                }
                path = Some(arg);
                break;
            }
            let path = path.unwrap_or_else(|| usage());
            let json = args.iter().any(|a| a == "--json");
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| {
                eprintln!("kero: cannot read {path}: {e}");
                std::process::exit(1);
            });
            let mut session = Session {
                bench: Bench::new(),
                output_sequence: Default::default(),
                register: Register::default(),
                json,
                stack: build_stack(),
                paths: Default::default(),
                quests: Vec::new(),
                quest_states: Default::default(),
                aliases: Default::default(),
                masks: Vec::new(),
                cover_masks: Vec::new(),
                sealed_vessels: Default::default(),
                // A `.lab` file is canonical English by default, and that
                // default is load-bearing: every shipped lesson, the
                // corpus and the replay cache are English lines, and none
                // of them may change meaning because of an environment
                // variable. `--lang de` (or `KERO_LANG=de`) says the
                // FILE was typed in that language, and even then an
                // English line is never rewritten — the alias index drops
                // any word the English grammar already spends — so a
                // shipped lesson run under `--lang de` executes the same
                // steps. What it now also says is who is reading: a
                // person who invoked the bench in German is answered in
                // German. The canonical, machine-read form is `--json`,
                // which is structure and carries no prose at all.
                locale: typing_language(),
                script_locale: typing_language(),
                interactive: false,
            };
            for (lineno, line) in text.lines().enumerate() {
                if let Err(e) = session.exec_line(line) {
                    eprintln!("kero: {path}:{}: {e}", lineno + 1);
                    std::process::exit(1);
                }
            }
        }
        Some("codex") => {
            let sub = args.get(1).map(String::as_str).unwrap_or("lint");
            let dir = args
                .iter()
                .position(|a| a == "--dir")
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_else(|| "codex".to_string());
            match sub {
                "lint" => codex_lint(&dir),
                "concepts" => codex_concepts(&dir),
                "gaps" => codex_gaps(&dir),
                "export" => {
                    let out_path = args.get(2).unwrap_or_else(|| {
                        eprintln!("usage: kero codex export <out.json>");
                        std::process::exit(2);
                    });
                    codex_export(&dir, out_path);
                }
                other => {
                    eprintln!(
                        "kero codex: unknown subcommand '{other}' (lint, concepts, gaps, export)"
                    );
                    std::process::exit(2);
                }
            }
        }
        Some("coverage") => coverage::command(&args[1..], build_stack),
        Some("pack") => {
            // DATA-010: compile a registry document into a .pack for
            // independent delivery. Default source: the checked-in
            // registry; --from for arbitrary documents (tests, future
            // pack authors).
            let sub = args.get(1).map(String::as_str).unwrap_or("");
            if sub != "export" {
                eprintln!("kero pack: usage: pack export [--from doc.json] OUT.pack");
                std::process::exit(2);
            }
            let from = args
                .iter()
                .position(|a| a == "--from")
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_else(|| "data/registry/registry-source-v1.json".to_string());
            let out = args
                .iter()
                .skip(2)
                .find(|a| *a != "--from" && !from.ends_with(a.as_str()))
                .cloned()
                .unwrap_or_else(|| "registry.pack".to_string());
            let text = std::fs::read_to_string(&from).unwrap_or_else(|e| {
                eprintln!("kero pack export: reading {from}: {e}");
                std::process::exit(2);
            });
            let doc: kerotakis_data::RegistryDocument =
                serde_json::from_str(&text).unwrap_or_else(|e| {
                    eprintln!("kero pack export: {from} is not a registry document: {e}");
                    std::process::exit(2);
                });
            let pack = kerotakis_data::build_pack(&doc);
            use sha2::{Digest, Sha256};
            let hash = format!("{:x}", Sha256::digest(&pack));
            std::fs::write(&out, &pack).unwrap_or_else(|e| {
                eprintln!("kero pack export: writing {out}: {e}");
                std::process::exit(2);
            });
            println!(
                "pack: {} species + {} material recipes → {out} ({} bytes, sha256 {hash})",
                doc.identities.len(),
                doc.material_recipes.len(),
                pack.len()
            );
        }
        Some("provenance") => {
            let sub = args.get(1).map(String::as_str).unwrap_or("lint");
            if sub != "lint" && sub != "upstreams" {
                eprintln!("kero provenance: unknown subcommand '{sub}' (lint, upstreams)");
                std::process::exit(2);
            }
            let root = args
                .iter()
                .position(|a| a == "--root")
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_else(|| ".".to_string());
            if sub == "upstreams" {
                // The scientific-source audit: may a NUMBER here have come
                // from a source the licence audit refused? A different
                // question from `lint`, which asks whether vendored BYTES may
                // ship. See `crate::upstreams`.
                let audit = args
                    .iter()
                    .position(|a| a == "--audit")
                    .and_then(|i| args.get(i + 1))
                    .cloned()
                    .unwrap_or_else(|| "provenance/upstreams.toml".to_string());
                let fail = args.iter().any(|a| a == "--fail");
                upstreams::upstreams_command(&audit, &root, fail);
            }
            let manifest = args
                .iter()
                .position(|a| a == "--manifest")
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_else(|| "provenance/sources.toml".to_string());
            provenance::lint_command(&manifest, &root);
        }
        Some("quest") => {
            let sub = args.get(1).map(String::as_str).unwrap_or("lint");
            if sub == "export" {
                // GUI-066: the quest specs as one JSON document, shipped
                // beside the web payload like the codex export.
                let out = args.get(2).map(String::as_str).unwrap_or("quests.json");
                let specs = kerotakis_codex::quest::load_dir(std::path::Path::new("quests"))
                    .unwrap_or_else(|e| {
                        eprintln!("kero quest export: {e}");
                        std::process::exit(2);
                    });
                let doc = serde_json::json!({ "quests": specs });
                std::fs::write(out, serde_json::to_string_pretty(&doc).unwrap()).unwrap_or_else(
                    |e| {
                        eprintln!("kero quest export: writing {out}: {e}");
                        std::process::exit(2);
                    },
                );
                println!("quest: exported {} quests → {out}", specs.len());
                return;
            }
            if sub != "lint" {
                eprintln!(
                    "kero quest: only 'lint' and 'export' work outside the REPL (quests are interactive)"
                );
                std::process::exit(2);
            }
            let dir = args
                .iter()
                .position(|a| a == "--dir")
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_else(|| "quests".to_string());
            match kerotakis_codex::quest::load_dir(std::path::Path::new(&dir)) {
                Ok(specs) => {
                    let problems = kerotakis_codex::quest::lint(&specs);
                    if problems.is_empty() {
                        println!("quests: {} spec(s), all sound", specs.len());
                    } else {
                        for p in &problems {
                            eprintln!("quest lint: {p}");
                        }
                        eprintln!("quests: {} problem(s)", problems.len());
                        std::process::exit(1);
                    }
                }
                Err(e) => {
                    eprintln!("kero quest lint: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("study") => {
            study::study_command(&args[1..]);
        }
        Some("fit") => fit::fit_command(&args[1..]),
        Some("polarization") => polarization::polarization_command(&args[1..]),
        Some("prewarm") => {
            // Build-time: replay lesson scripts through the real engine and
            // export every solver result, so guided content never waits for
            // an engine on device (PLAN.md: pre-warmed cache).
            let out = args
                .iter()
                .position(|a| a == "-o" || a == "--out")
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_else(|| "cache.postcard".to_string());
            let files: Vec<&String> = args[1..].iter().filter(|a| a.ends_with(".lab")).collect();
            if files.is_empty() {
                eprintln!("kero prewarm: no .lab files given");
                std::process::exit(2);
            }
            let engine = kerotakis_phreeqc::PhreeqcEquilibrator::new().unwrap_or_else(|e| {
                eprintln!("kero prewarm: aqueous engine unavailable: {e}");
                std::process::exit(1);
            });
            // THE CACHE MUST BE WARMED THROUGH THE STACK THAT WILL READ IT.
            //
            // This stepped the bench with the bare aqueous engine, so the
            // states it recorded were the ones PHREEQC saw with no rung
            // ahead of it. Every consumer — the CLI, the shell, the wasm
            // lab — runs `kerotakis_stack`'s full order, in which
            // `MixingEquilibrator` has already moved what a reviewed
            // solubility says dissolves before the aqueous rung is asked
            // anything. The two agreed only for as long as no solid on the
            // lesson path had a reviewed solubility above a trace.
            //
            // Sodium chloride arriving with the Earl of Berkeley's 1904
            // figure ended that. Prewarm recorded `Halite 0 9.92e-3` with
            // no sodium or chloride totals — salt as an undissolved phase —
            // and the wasm lab asked for the same beaker with the salt in
            // solution and got "this state is not in the shipped results".
            // `silver-and-salt.lab` stopped replaying in the browser while
            // every native suite stayed green, because the native suites
            // have an engine and never consult the cache.
            //
            // Sharing the engine is what lets the stack own the run and
            // this scope still export the cache afterwards. `SolverStack`
            // holds `Box<dyn Equilibrator>` with no borrow, so a handle is
            // the only way to have both.
            let shared = std::rc::Rc::new(std::cell::RefCell::new(engine));
            let mut stack =
                stack_from_aqueous(Ok(Box::new(SharedAqueous(std::rc::Rc::clone(&shared)))))
                    .unwrap_or_else(|e| {
                        eprintln!("kero prewarm: {e}");
                        std::process::exit(1);
                    });
            let mut steps = 0usize;
            for file in &files {
                let text = std::fs::read_to_string(file).unwrap_or_else(|e| {
                    eprintln!("kero prewarm: cannot read {file}: {e}");
                    std::process::exit(1);
                });
                let mut bench = Bench::new();
                for line in text.lines() {
                    match parse_op(line) {
                        Ok(Some(op)) => {
                            bench
                                .step_with(op, &mut stack, &kerotakis_safety::ReactiveGroupScreen)
                                .ok();
                            steps += 1;
                        }
                        Ok(None) => {}
                        Err(e) => {
                            eprintln!("kero prewarm: {file}: {e}");
                            std::process::exit(1);
                        }
                    }
                }
            }
            drop(stack);
            let mut engine = std::rc::Rc::try_unwrap(shared)
                .unwrap_or_else(|_| unreachable!("the stack was the only other handle"))
                .into_inner();
            // The shipped cache is also the offline R1 contract. Keep these
            // application scenarios beside the lesson states so a browser
            // with no attached engine can prove the same five outcomes.
            let r1 = kerotakis_phreeqc::acceptance::run_r1_acceptance(&mut engine);
            if !r1.passed() {
                eprintln!(
                    "kero prewarm: R1 acceptance failed:\n{}",
                    serde_json::to_string_pretty(&r1).expect("serialise R1 report")
                );
                std::process::exit(1);
            }
            let continuation =
                kerotakis_phreeqc::continuation_acceptance::run_continuation_acceptance(
                    &mut engine,
                    false,
                );
            if !continuation.passed() {
                eprintln!(
                    "kero prewarm: mechanical continuation acceptance failed:\n{}",
                    serde_json::to_string_pretty(&continuation)
                        .expect("serialise continuation report")
                );
                std::process::exit(1);
            }
            let acid_endpoint =
                kerotakis_phreeqc::acid_endpoint_acceptance::run_aqueous(&mut engine);
            if !acid_endpoint.passed() {
                eprintln!(
                    "kero prewarm: bounded acid endpoint acceptance failed:\n{}",
                    serde_json::to_string_pretty(&acid_endpoint)
                        .expect("serialise endpoint report")
                );
                std::process::exit(1);
            }
            kerotakis_phreeqc::acid_endpoint_acceptance::warm_missing_initials(&mut engine)
                .unwrap_or_else(|error| {
                    eprintln!("kero prewarm: {error}");
                    std::process::exit(1);
                });
            let data = engine.export_cache();
            let bytes = postcard::to_allocvec(&data).expect("serialise cache");
            std::fs::write(&out, &bytes).unwrap_or_else(|e| {
                eprintln!("kero prewarm: cannot write {out}: {e}");
                std::process::exit(1);
            });
            println!(
                "pre-warmed {} solver results from {steps} lesson steps and 5 R1 scenarios across {} lessons → {out} ({} bytes)",
                data.entries.len(),
                files.len(),
                bytes.len()
            );
            // What the dilute-brine solvent activity costs, on the most
            // representative script set this repo has: every shipped lesson,
            // replayed through the real engine. Printed rather than asserted
            // because it is a measurement, and a measurement that is only
            // ever quoted in a commit message rots.
            let (second_engine, second_cached) = engine.solvent_activity_solves();
            let total = engine.engine_calls();
            println!(
                "  solvent-activity second opinions: {second_engine} engine calls and {second_cached} cache hits, against {total} engine calls in total"
            );
        }
        Some("species") => {
            for s in species::REGISTRY {
                let verified = kerotakis_org::inchi_validate::CURATED_STRUCTURES
                    .iter()
                    .any(|(id, _)| *id == s.key);
                let mark = if verified { "✓" } else { " " };
                let hazards = kerotakis_safety::hazard_labels(s.key);
                let hz = if hazards.is_empty() {
                    String::new()
                } else {
                    format!("  ⚠ {}", hazards.join(", "))
                };
                println!(
                    "{:<10} {mark} {:<18} {:<8} M={:>8.3} g/mol   [{}]{hz}",
                    s.key, s.name, s.formula, s.molar_mass, s.provenance
                );
            }
            println!(
                "
✓ = identity verified: curated structure recomputed by the                  official IUPAC InChI library (1.07.5) matches the registry key"
            );
            println!(
                "{} named household and school bottles share this shelf — `kero materials` lists them, `kero find <word>` searches both halves.",
                kerotakis_core::material::all().len()
            );
        }
        // KID-1: the other half of the shelf, outside the REPL.
        //
        // `BRD-002` landed `find` as a REPL line, which is the right search
        // but the wrong reach: a script, a pipe, or anyone reading
        // `kero --help` never meets it. The audit in KIDS.md lost twelve of
        // thirty children's activities to names that were in the registry
        // the whole time, so both the listing and the search now exist as
        // subcommands too.
        Some("materials") => print_materials(),
        // KID-17: thirty-eight lessons ship and no command named one, so
        // `kero run lessons/fizz.lab` was reachable only by reading the
        // repository.
        Some("lessons") => print_lessons(),
        Some("find") => match args.get(1) {
            Some(query) => print_cabinet_search(query, &Bench::new()),
            None => {
                eprintln!(
                    "usage: kero find <word> — searches species keys, names, \
                     formulas and material aliases"
                );
                std::process::exit(2);
            }
        },
        Some("mechanism") => mechanism_command(&args[1..]),
        Some("sweep") => {
            // Drive a matrix of states through the whole stack and check
            // every invariant the engine claims about itself. Checking a
            // claim is cheaper than believing it.
            run_sweep(args.get(1).map(String::as_str));
        }
        Some("chart") => {
            // The universal outlet: any chart-contract JSON becomes SVG.
            // Producers write the contract; this renders it — the study
            // runner and the titration curve plug in here the day they
            // exist.
            let Some(input) = args.get(1) else {
                eprintln!("usage: kero chart <chart.json> [-o out.svg]");
                std::process::exit(2);
            };
            let out = match (args.get(2).map(String::as_str), args.get(3)) {
                (Some("-o") | Some("--out"), Some(p)) => p.clone(),
                _ => format!("{}.svg", input.trim_end_matches(".json")),
            };
            let text = match std::fs::read_to_string(input) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("kero chart: cannot read {input}: {e}");
                    std::process::exit(2);
                }
            };
            let chart: kerotakis_core::chart::Chart = match serde_json::from_str(&text) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("kero chart: {input} is not chart-contract JSON: {e}");
                    std::process::exit(2);
                }
            };
            if let Err(e) = std::fs::write(&out, chart_svg::render(&chart)) {
                eprintln!("kero chart: cannot write {out}: {e}");
                std::process::exit(2);
            }
            eprintln!("wrote {out}");
        }
        Some("diagram") => {
            // The workbench-class artefact, computed: `diagram pourbaix Fe`
            // solves a pe-pH grid cell by cell and draws what the
            // thermodynamics says, with refusals kept visible.
            match args.get(1).map(String::as_str) {
                Some("pourbaix") => {
                    if let Err(e) = diagram::run(&args[2..]) {
                        eprintln!("kero diagram: {e}");
                        std::process::exit(2);
                    }
                }
                Some("txy") => {
                    if let Err(e) = diagram::run_txy(&args[2..]) {
                        eprintln!("kero diagram: {e}");
                        std::process::exit(2);
                    }
                }
                _ => {
                    eprintln!("usage: kero diagram pourbaix <element> [--grid NxM] [--out FILE.svg] [--json]");
                    std::process::exit(2);
                }
            }
        }
        Some("calc") => {
            if args.len() < 2 {
                calc_usage();
            }
            let name = &args[1];
            if name == "help" || name == "--help" {
                calc_usage();
            }
            let relation_args: Vec<String> = args[2..].to_vec();
            match kerotakis_core::relations::evaluate(name, &relation_args) {
                Ok(result) => {
                    if args.iter().any(|a| a == "--json") {
                        let relation_args_clean: Vec<&String> =
                            relation_args.iter().filter(|a| *a != "--json").collect();
                        println!(
                            "{}",
                            serde_json::json!({
                                "relation": name,
                                "args": relation_args_clean,
                                "value": result.value,
                                "unit": result.unit,
                                "provenance": result.provenance,
                                "lv1": result.lv1,
                                "lv2": result.lv2,
                                "lv3": result.lv3,
                            })
                        );
                    } else {
                        println!("{}", result.lv3);
                    }
                }
                Err(e) => {
                    eprintln!("kero calc: {e}");
                    std::process::exit(2);
                }
            }
        }
        Some("properties") => {
            if args.len() < 2 {
                properties_usage();
            }
            let name = &args[1];
            if name == "help" || name == "--help" {
                properties_usage();
            }
            if *name == "water" {
                let t_k = args
                    .iter()
                    .position(|a| a == "--at")
                    .and_then(|i| args.get(i + 1))
                    .map(|s| s.as_str())
                    .or_else(|| args.iter().find_map(|a| a.strip_prefix("--at=")))
                    .map(|val| {
                        if val.ends_with('C') {
                            val.trim_end_matches('C').parse::<f64>().unwrap_or(25.0) + 273.15
                        } else {
                            val.trim_end_matches('K').parse::<f64>().unwrap_or(298.15)
                        }
                    })
                    .unwrap_or(298.15);
                let json = args.iter().any(|a| a == "--json");
                let table = kerotakis_core::properties::water_table(t_k);
                if json {
                    let entries: Vec<serde_json::Value> = table
                        .iter()
                        .map(|(name, r)| match r {
                            Ok(r) => serde_json::json!({
                                "property": name,
                                "value": r.value,
                                "unit": r.unit,
                                "provenance": r.provenance,
                            }),
                            Err(e) => serde_json::json!({
                                "property": name,
                                "error": e,
                            }),
                        })
                        .collect();
                    println!(
                        "{}",
                        serde_json::json!({
                            "species": "water",
                            "T_K": t_k,
                            "T_C": t_k - 273.15,
                            "properties": entries,
                        })
                    );
                } else {
                    println!("water at {:.2} K ({:.1} °C)\n", t_k, t_k - 273.15);
                    for (name, r) in &table {
                        match r {
                            Ok(r) => println!(
                                "  {:<16} {:.6} {:<16} {}",
                                name, r.value, r.unit, r.provenance
                            ),
                            Err(e) => println!("  {:<16} {}", name, e),
                        }
                    }
                    // Henry coefficients for all gases
                    println!("\nHenry's constants at {:.2} K:\n", t_k);
                    for c in kerotakis_core::properties::HENRY_COEFFICIENTS {
                        let h = kerotakis_core::properties::henry_at_t(c, t_k);
                        println!(
                            "  {:<6} ({:<16}) H = {:.4e} {}",
                            c.formula, c.gas, h.value, h.unit
                        );
                    }
                    println!(
                        "\n  {}",
                        kerotakis_core::properties::HENRY_COEFFICIENTS[0].provenance
                    );
                }
            } else {
                let prop_args: Vec<String> = args[2..].to_vec();
                match kerotakis_core::properties::evaluate(name, &prop_args) {
                    Ok(result) => {
                        if args.iter().any(|a| a == "--json") {
                            println!(
                                "{}",
                                serde_json::json!({
                                    "property": name,
                                    "value": result.value,
                                    "unit": result.unit,
                                    "provenance": result.provenance,
                                })
                            );
                        } else {
                            println!(
                                "{:.6} {} — {}",
                                result.value, result.unit, result.provenance
                            );
                        }
                    }
                    Err(e) => {
                        eprintln!("kero properties: {e}");
                        std::process::exit(2);
                    }
                }
            }
        }
        Some("balance") => {
            // Balancing is the null space of the element-count matrix, so
            // the lab can *do* it rather than check a memorised answer —
            // which makes "balance this equation" an exercise with the
            // engine as the arbiter.
            let Some(equation) = args.get(1) else {
                eprintln!("usage: kero balance \"Mg + O2 -> MgO\"");
                std::process::exit(2);
            };
            // GUI-095: the same solver posed as a drill. An equation is
            // never the bare word "exercise" — it has no arrow — so the
            // two readings of `args[1]` cannot collide.
            if equation == "exercise" {
                match balance_exercise_text(&args[2..]) {
                    Ok(text) => {
                        print!("{text}");
                        return;
                    }
                    Err(e) => {
                        eprintln!("kero balance exercise: {e}");
                        std::process::exit(2);
                    }
                }
            }
            if !ARROWS.iter().any(|a| equation.contains(a)) {
                eprintln!("kero balance: no reaction arrow in '{equation}'");
                std::process::exit(2);
            }
            match balance_text(equation) {
                Ok(text) => print!("{text}"),
                Err(e) => {
                    eprintln!("kero balance: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("serve") => {
            // The bench as an MCP server over stdio — the same public API
            // and the same `--json` contract, so a drafting agent gets
            // exactly the answers the CLI gets (PLAN.md, "Curation is
            // verifiable, so drafting can be assisted").
            if !args.iter().any(|a| a == "--mcp") {
                eprintln!("kero serve: only --mcp is available (kero serve --mcp)");
                std::process::exit(2);
            }
            let dir = args
                .iter()
                .position(|a| a == "--dir")
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_else(|| "codex".to_string());
            mcp::serve(dir);
        }
        // `kero` alone still opens the bench; `kero repl` names it, which
        // is what gives `--lang` somewhere to be written.
        Some("repl") => repl(),
        Some("help") | Some("--help") | Some("-h") => {
            usage();
        }
        Some(other) => {
            eprintln!("kero: unknown command '{other}' (try 'kero help')");
            std::process::exit(2);
        }
        None => repl(),
    }
}

#[cfg(test)]
mod native_startup_tests;
