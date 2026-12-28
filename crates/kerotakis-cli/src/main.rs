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

/// Native CLI bench sessions require their shipped aqueous engine. The
/// deliberately cache-only browser/core paths have a separate capability
/// contract; silently replacing this CLI's chemistry stack is not one.
fn build_stack() -> SolverStack {
    let aqueous = kerotakis_phreeqc::PhreeqcEquilibrator::new()
        .map(|engine| Box::new(engine) as Box<dyn Equilibrator>)
        .map_err(|error| error.to_string());
    stack_from_aqueous(aqueous).unwrap_or_else(|error| {
        eprintln!("kero: {error}");
        std::process::exit(1);
    })
}

/// Keep failure injection at the constructor boundary for tests, never in a
/// production environment-variable switch or an alternative chemistry route.
fn stack_from_aqueous(
    aqueous: Result<Box<dyn Equilibrator>, String>,
) -> Result<SolverStack, String> {
    let aqueous = aqueous.map_err(|error| {
        format!(
            "required PHREEQC aqueous engine failed to initialize: {error}. \
         No bench session was started. Reinstall a complete native Kerotakis build \
         or rebuild with its default native engine features; if this persists, \
         report this initialization error."
        )
    })?;
    // The order is kerotakis-stack's, shared with the shell and the wasm
    // bench — chemistry must not depend on which host ran it. Only the
    // aqueous tail is this host's to choose.
    let tail: Vec<Box<dyn Equilibrator>> = vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        kerotakis_core::DisplacementEquilibrator::wrapping(aqueous),
    )))];
    Ok(SolverStack::new(kerotakis_stack::standard_solvers(tail)))
}

/// The aqueous engine, held by the stack and still reachable here.
///
/// `prewarm` needs both: the stack has to own an `Equilibrator` for the
/// whole replay, and this scope has to call `export_cache` on the engine
/// afterwards. `SolverStack` takes `Box<dyn Equilibrator>` with no
/// lifetime, so a shared handle is the only way to have both, and the
/// delegation below is mechanical — every method forwards, so the stack
/// cannot tell this apart from the engine itself.
struct SharedAqueous(std::rc::Rc<std::cell::RefCell<kerotakis_phreeqc::PhreeqcEquilibrator>>);

impl Equilibrator for SharedAqueous {
    fn name(&self) -> &'static str {
        self.0.borrow().name()
    }
    fn route_kind(&self) -> kerotakis_core::solve::SolverRouteKind {
        self.0.borrow().route_kind()
    }
    fn applies(&self, vessel: &Vessel) -> bool {
        self.0.borrow().applies(vessel)
    }
    fn chemistry_applies(&self, vessel: &Vessel) -> bool {
        self.0.borrow().chemistry_applies(vessel)
    }
    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        self.0.borrow_mut().equilibrate(vessel)
    }
    fn record_route(&mut self, route: kerotakis_core::solve::SolverRoute) {
        self.0.borrow_mut().record_route(route);
    }
    fn time_boundaries(&self, vessel: &Vessel) -> Vec<Event> {
        self.0.borrow().time_boundaries(vessel)
    }
    fn mix(
        &mut self,
        vessel: &mut Vessel,
        soln_a: &Vessel,
        frac_a: f64,
        soln_b: &Vessel,
        frac_b: f64,
    ) -> Option<Result<Vec<Event>, SolveError>> {
        self.0
            .borrow_mut()
            .mix(vessel, soln_a, frac_a, soln_b, frac_b)
    }
    fn capability(&self, vessel: &Vessel) -> kerotakis_core::solve::CapabilityReport {
        self.0.borrow().capability(vessel)
    }
}

fn optional_explanation_engine() -> Option<kerotakis_phreeqc::PhreeqcEquilibrator> {
    match kerotakis_phreeqc::PhreeqcEquilibrator::new() {
        Ok(engine) => Some(engine),
        Err(error) => {
            eprintln!(
                "kero: optional explanation path comparison is unavailable ({error}); \
                 the initialized primary bench engine remains active"
            );
            None
        }
    }
}

fn explanation_paths<'a>(
    bench: &Bench,
    target: VesselId,
    paths: &'a mut std::cell::OnceCell<Option<kerotakis_phreeqc::PhreeqcEquilibrator>>,
    initialize: impl FnOnce() -> Option<kerotakis_phreeqc::PhreeqcEquilibrator>,
) -> Result<&'a mut Option<kerotakis_phreeqc::PhreeqcEquilibrator>, String> {
    // Invalid requests must not initialize an engine or emit its diagnostic.
    bench.vessel(target).map_err(|error| error.to_string())?;
    paths.get_or_init(initialize);
    Ok(paths.get_mut().expect("explanation state initialized"))
}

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

// ---------------------------------------------------------------------
// The `--json` contract, built in exactly one place. The CLI's `--json`
// stream and the MCP server both call these, so the two can never drift —
// which is the point of having a contract (PLAN.md, "CLI first").

fn json_step(
    step: usize,
    op: &Operator,
    events: &[Event],
    vessels: &[Vessel],
) -> serde_json::Value {
    serde_json::json!({
        "step": step,
        "operator": op,
        "events": events,
        // The render model (PROTOCOL.md, GUI-003): the same object the wasm
        // step() carries, so every host repaints from one round trip.
        "scene": kerotakis_core::scene_of(vessels),
        "bench": { "vessels": vessels },
    })
}

/// The vessels as they stand, unmasked. Every `--json` line goes through
/// [`Repl::mask_json`] before it is printed, which is where a sealed
/// unknown stops being nameable — see the doc there.
fn json_inspect(step: usize, vessels: &[&Vessel]) -> serde_json::Value {
    let mut out = serde_json::json!({
        "step": step,
        "operator": { "op": "inspect" },
        "events": [],
        "bench": { "vessels": vessels },
    });
    // Triiodide is a computed split of the I2(aq)/I- pools, not an
    // inventory entry; report it here from the same split the
    // spectrophotometer integrates, so inspect and absorbance agree. AN-004:
    // every iodine pool is named (free I2, I3-, free I-, the starch-bound
    // complex and any other iodine-bearing portion) and closed against the
    // ledger, and once any vessel holds iodine EVERY vessel is listed, so a
    // control whose iodine is all starch-bound (or a blank) is never dropped.
    let inventories: Vec<_> = vessels
        .iter()
        .map(|&v| kerotakis_core::iodine_chemistry::iodine_inventory(v))
        .collect();
    let iodine: Vec<serde_json::Value> = if inventories
        .iter()
        .any(kerotakis_core::iodine_chemistry::holds_iodine)
    {
        inventories
            .iter()
            .map(|inv| serde_json::to_value(inv).unwrap_or(serde_json::Value::Null))
            .collect()
    } else {
        Vec::new()
    };
    if !iodine.is_empty() {
        out["iodine_speciation"] = serde_json::Value::Array(iodine);
    }
    out
}

fn json_particles(step: usize, v: &Vessel) -> serde_json::Value {
    serde_json::json!({
        "step": step,
        "operator": { "op": "particles", "vessel": v.id },
        "events": [],
        "particles": kerotakis_core::particles::census(v, 30),
    })
}

/// `explain` in the JSON stream: provenance is an answer too, and prose
/// printed into an NDJSON stream is the same defect `inspect` once had.
fn json_explain(step: usize, vessel: VesselId, text: &str) -> serde_json::Value {
    serde_json::json!({
        "step": step,
        "operator": { "op": "explain", "vessel": vessel },
        "events": [],
        "text": text,
    })
}

/// The sweep: a matrix of vessel states through the real solver stack.
///
/// Cases are built from a small alphabet — a solvent, things to dissolve,
/// acids and bases, an oxidant and a reductant, heat, cold, time — because
/// the interesting failures have all come from *combinations* nobody
/// thought to try, not from any one operator.
fn run_sweep(filter: Option<&str>) -> ! {
    let solvents = ["water 100mL", "water 250mL"];
    let solutes = [
        "NaCl 0.1mol",
        "KCl 0.05mol",
        "CaCl2 0.05mol",
        "CuSO4 0.01mol",
        "AgNO3 0.01mol",
        "Na2CO3 0.02mol",
        "NaHCO3 0.05mol",
        "CaCO3 2g",
        "MgSO4 0.02mol",
        "KMnO4 0.001mol",
        "FeSO4 0.005mol",
        "Na2S2O3 0.5g",
        "H2O2 0.05mol",
        "gypsum 1g",
        "CaO 1g",
        "MnO2 0.2g",
    ];
    let reagents = [
        "",
        "HCl 0.02mol",
        "NaOH 0.02mol",
        "CH3COOH 0.05mol",
        "H3PO4 0.02mol",
        "AgNO3 0.005mol",
        "KMnO4 0.0005mol",
        "MnO2 0.1g",
    ];
    let finishers = [
        "",
        "heat v1 5kJ",
        "cool v1 20kJ",
        "wait 30s",
        "stir v1",
        "evaporate v1 0.3",
    ];

    let mut cases: Vec<(String, String)> = Vec::new();
    for solvent in solvents {
        for solute in solutes {
            for reagent in reagents {
                for finish in finishers {
                    let mut script = format!("add v1 {solvent}\nadd v1 {solute}\n");
                    if !reagent.is_empty() {
                        script.push_str(&format!("add v1 {reagent}\n"));
                    }
                    if !finish.is_empty() {
                        script.push_str(finish);
                        script.push('\n');
                    }
                    let name = format!("{solvent} + {solute} + [{reagent}] + [{finish}]");
                    cases.push((name, script));
                }
            }
        }
    }
    if let Some(f) = filter {
        cases.retain(|(name, _)| name.contains(f));
    }

    let total = cases.len();
    eprintln!("sweeping {total} states…");
    let mut findings: Vec<sweep::Finding> = Vec::new();
    let mut refused = 0usize;
    let mut solved = 0usize;

    for (i, (name, script)) in cases.iter().enumerate() {
        if i % 200 == 0 && i > 0 {
            eprintln!("  {i}/{total}");
        }
        let mut bench = Bench::new();
        let mut stack = build_stack();
        let mut ok = true;
        for line in script.lines() {
            let Ok(Some(op)) = parse_op(line) else {
                continue;
            };
            let before = bench.vessel(VesselId(0)).cloned().ok();
            match bench.step_with(op, &mut stack, &kerotakis_safety::ReactiveGroupScreen) {
                Ok(events) => {
                    // A stated refusal is a correct outcome, not a failure.
                    if events
                        .iter()
                        .any(|e| matches!(e, Event::SolverFailed { .. }))
                    {
                        refused += 1;
                    }
                    if let (Some(before), Ok(after)) = (before, bench.vessel(VesselId(0))) {
                        findings.extend(sweep::check(name, &before, after, &events));
                    }
                }
                Err(_) => ok = false,
            }
        }
        if ok {
            solved += 1;
        }
    }

    println!("\nswept {total} states — {solved} ran, {refused} step(s) stated a refusal");
    if findings.is_empty() {
        println!("no invariant was violated.");
        std::process::exit(0);
    }
    let mut by_kind: std::collections::BTreeMap<String, Vec<&sweep::Finding>> = Default::default();
    for f in &findings {
        by_kind
            .entry(format!("{:?}", f.invariant))
            .or_default()
            .push(f);
    }
    println!("{} violation(s):", findings.len());
    for (kind, group) in &by_kind {
        println!("\n  {kind} — {} case(s)", group.len());
        for f in group.iter().take(4) {
            println!("    · {}", f.detail);
            println!("      in: {}", f.case);
        }
        if group.len() > 4 {
            println!("    · … and {} more", group.len() - 4);
        }
    }
    std::process::exit(1);
}

fn properties_usage() -> ! {
    eprint!("kero properties — temperature-dependent property correlations\n\nusage:\n  kero properties water [--at 25C] [--json]   full water property table\n  kero properties <property> <arg>=<value>...  single property lookup\n\nproperties:\n");
    for p in kerotakis_core::properties::PROPERTIES {
        eprintln!("  {:<24} {}", p.name, p.description);
    }
    eprintln!("\nexamples:\n  kero properties water\n  kero properties water --at 50C\n  kero properties water --at 310K --json\n  kero properties water-density T=298.15\n  kero properties henry gas=CO2 T=298.15");
    std::process::exit(2);
}

fn calc_usage() -> ! {
    eprint!("kero calc — evaluate a named physical relation\n\nusage: kero calc <relation> <arg>=<value>... [--json]\n\nrelations:\n");
    for r in kerotakis_core::relations::RELATIONS {
        eprintln!(
            "  {:<24} {}\n{:>28}{}\n{:>28}{}",
            r.name, r.equation, "", r.args, "", r.purpose
        );
    }
    eprintln!("\nexamples:\n  kero calc nernst e0=0.3419 n=2 a=0.01 T=298.15\n  kero calc arrhenius A=1e10 Ea=50000 T=298.15\n  kero calc henderson-hasselbalch pKa=4.76 cA=0.1 cB=0.01\n  kero calc debye-huckel z=2 I=0.01\n  kero calc ionic-strength 1:0.1 -1:0.1 2:0.05 -2:0.1\n  kero calc van-t-hoff dH=-57000 K1=1e14 T1=298.15 T2=373.15\n  kero calc eyring dG=65000 T=298.15");
    std::process::exit(2);
}

fn usage() -> ! {
    eprintln!(
        "kerotakis — a virtual laboratory that computes real chemistry\n\
         \n\
         usage:\n\
         \x20 kero [repl] [--lang de]    interactive bench IN that language: you\n\
         \x20                            type in it and the bench answers in it\n\
         \x20 kero run FILE.lab [--json] [--lang de]\n\
         \x20                            replay a command script and read the answers\n\
         \x20                            in that language. A `lang de` FIRST LINE in\n\
         \x20                            the file is a different statement: it says\n\
         \x20                            which language the file was TYPED in, so a\n\
         \x20                            German lesson still reads back in English to\n\
         \x20                            an English reader\n\
         \x20 kero study FILE.lab --vary add:v1:HCl=0.005..0.02:4\n\
         \x20        --collect ph@v1[,…] [--csv]   run it varied over a parameter\n\
         \x20 kero fit FILE.lab --param rate:REACTION:pre_exponential\n\
         \x20        --data observations.csv --observe amount:SPECIES@vN\n\
         \x20        --bounds LO..HI --loss sse [--isothermal]    fit one curated rate constant\n\
         \x20        --isothermal holds the observed vessel at its post-setup temperature\n\
         \x20 kero polarization predict|fit --model MODEL.json --data CURVE.csv\n\
         \x20        --potential-column NAME --current-column NAME --area-m2 AREA\n\
         \x20        --current-sign anodic-positive|cathodic-positive\n\
         \x20        (--reference she | --reference-offset-v V --reference-label LABEL)\n\
         \x20        [--format whitespace --skip-lines N --potential-index N\n\
         \x20         --current-index N --time-index N --derive-sweep-rate\n\
         \x20         --header-line N --potential-header-token TEXT\n\
         \x20         --current-header-token TEXT\n\
         \x20         [--allow-time-segments]\n\
         \x20         --min-abs-sweep-rate V --max-abs-sweep-rate V]\n\
         \x20 kero serve --mcp           the bench as an MCP server (stdio)\n\
         \x20 kero species               list known species\n\
         \x20 kero materials             list the named household and school bottles\n\
         \x20 kero find <word>           search both halves of the shelf\n\
         \x20 kero lessons               list the shipped .lab lessons\n\
         \x20 kero coverage curiosity [--smoke] [--json]\n\
         \x20 kero calc <relation> ...   evaluate a named physical relation\n\
         \x20 kero properties water     temperature-dependent property table\n\
         \x20 kero balance \"Mg + O2 -> MgO\"   find the coefficients\n\
         \x20 kero balance exercise list|unusable [--dir codex] [--limit N]\n\
         \x20 kero balance exercise show <id>\n\
         \x20 kero balance exercise check <id> <c1,c2,…>\n\
         \x20 kero balance exercise answer <id>\n\
         \x20 kero provenance lint       validate source/distribution policy\n\
         \x20 kero provenance upstreams  report values sourced from refused upstreams\n\
         \x20 kero mechanism inspect FILE.yaml [--json]\n\
         \x20 kero mechanism rates FILE.yaml --volume-l L --temperature-k K\n\
         \x20        --feed SPECIES=MOLES [--feed ...] [--json]\n\
         \x20 kero mechanism simulate FILE.yaml --seconds S --volume-l L\n\
         \x20        --temperature-k K --feed SPECIES=MOLES [--samples N] [--json]\n\
         \n\
         bench commands (REPL and .lab files):\n\
         \x20 add <vessel> <species> <amount><mol|g|mL> [@ <T>C]\n\
         \x20 heat <vessel> <energy><J|kJ>\n\
         \x20 wall <empty-vessel> auto|<capacity>J/K    include vessel thermal mass\n\
         \x20 cool <vessel> <energy><J|kJ>\n\
         \x20 stir <vessel>\n\
         \x20 wait <duration><s|min|h>\n\
         \x20 seal <vessel> <volume><mL|L>          close over a finite headspace\n\
         \x20 regulate <vessel> <pressure> <volume>  hold gas at fixed pressure\n\
         \x20 sweep <vessel> <pressure>              purge with nitrogen\n\
         \x20 open <vessel>                          vent headspace to the room\n\
         \x20 ignite <vessel>                        hold a flame to it\n\
         \x20 decant <from> <to> <fraction>\n\
         \x20 filter <from> <to>                     solids stay, liquid passes\n\
         \x20 evaporate <vessel> <fraction>\n\
         \x20 dilute <vessel> <volume><mL|L>         add water by volume\n\
         \x20 distil <from> <to> <frac|energy> [stages <n>]\n\
         \x20 drain <from> <to>                      lower layer through stopcock\n\
         \x20 transport <v..> from <inlet> to <recv> steps <n> [courant <f>] [drain|reservoir]\n\
         \x20 titrate <v> <titrant> [<c>M] <step><mL|L> until <endpoint> [max <n>]\n\
         \x20   endpoint: ph <target> | pe <op> <value> | colour persists | colour disappears\n\
         \x20 measure <vessel> <thermometer|balance|ph|pressure|conductivity|uvvis|calorimeter>\n\
         \x20 look <vessel>                          observe with your eyes\n\
         \x20 cell <vessel> <vessel>                 wire two half-cells\n\
         \x20 electrolyse <vessel> <current>A <time><s|min|h>\n\
         \x20 grind <vessel> <species> <diameter>um\n\
         \x20 irradiate <vessel> <wavelength>nm <irradiance>W/m2\n\
         \x20 new                                    create a vessel\n\
         \x20 inspect [vessel]                       show state\n\
         \x20 explain [vessel]                       provenance\n\
         \x20 register <lv1|lv2|lv3>                 detail level\n\
         \x20 lang <en|de>                           the language the LINES are typed in\n\
         \x20 species                                list available species\n\
         \x20 quit"
    );
    std::process::exit(2);
}

/// The language tags a `lang` directive may name, for the refusal that
/// says so. Read from the engine's own registry rather than written out,
/// so a language added to `Locale::available` is offered here the same
/// day.
fn shipped_languages() -> String {
    kerotakis_core::Locale::available()
        .iter()
        .map(|locale| locale.code())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What language the lines being fed to the bench are typed in.
///
/// `--lang de` on the command line, else `KERO_LANG`, else English.
/// Anything unknown is English rather than an error: someone whose shell
/// is set to a language nobody has translated should get the bench they
/// had, not a refusal where the bench used to be.
///
/// The REPL and `run` share it, and sharing it is the point: a learner
/// who can type `zugeben v1 Wasser 100mL` at the prompt could not put
/// the same line in a file, because `run` hard-coded English. Nothing
/// about the default moves — every shipped `.lab`, the corpus and the
/// replay cache are canonical English, and stay so under any `--lang`,
/// because a line the English grammar already parses is never rewritten.
fn typing_language() -> kerotakis_core::Locale {
    let args: Vec<String> = std::env::args().collect();
    let flag = args
        .iter()
        .position(|a| a == "--lang")
        .and_then(|i| args.get(i + 1).cloned())
        .or_else(|| {
            args.iter()
                .find_map(|a| a.strip_prefix("--lang=").map(str::to_string))
        })
        .or_else(|| std::env::var("KERO_LANG").ok());
    flag.map_or(kerotakis_core::Locale::EN, |tag| {
        kerotakis_core::Locale::parse(&tag)
    })
}

fn repl() {
    println!("kerotakis 0.0.1 — the bench is ready. 'help' lists commands.");
    let mut session = Session {
        bench: Bench::new(),
        output_sequence: Default::default(),
        register: Register::default(),
        json: false,
        stack: build_stack(),
        paths: Default::default(),
        quests: Vec::new(),
        quest_states: Default::default(),
        aliases: Default::default(),
        masks: Vec::new(),
        cover_masks: Vec::new(),
        sealed_vessels: Default::default(),
        locale: typing_language(),
        script_locale: typing_language(),
        interactive: true,
    };
    let stdin = std::io::stdin();
    loop {
        print!("kero> ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let line = line.trim();
        if line == "quit" || line == "exit" {
            break;
        }
        // KID-17: a help text that names two thirds of the grammar teaches
        // that the other third does not exist. `magnet`, `smell`, `test`,
        // `chromatograph` and `react` were all landed, all working, and all
        // absent from every surface a reader has — the children's corpus in
        // KIDS.md lost four experiments to verbs that were already there.
        // The invariant is held by a test: every verb in `script::VERBS`
        // appears here.
        if line == "help" {
            println!(
                "put things in    add <v> <name> <amount><mol|g|mL> [@ <T>C] · stock <name> <amount>\n\
                 energy           wall <empty-v> auto|<capacity>J/K · heat/cool <v> <E><J|kJ> · ignite <v> · irradiate <v> <nm> <W/m2>\n\
                 time and mixing  wait <t><s|min|h> · stir <v> [<rpm> <s>] · grind <v> <name> <um>\n\
                 gas boundary     seal <v> <vol> · stopper <v> · plug <v> [cotton] · collect_gas <from> <to>\n\
                 \x20                pour_gas <from> <to> <frac> · regulate <v> <bar> <vol> · sweep <v> <bar> · open <v>\n\
                 move things      decant/filter/drain <from> <to> · dilute <v> <vol> · evaporate <v> <frac>\n\
                 \x20                extract <from> <to> <solvent> <amount> [stages <n>]\n\
                 \x20                distil <from> <to> <frac|energy> [stages <n>] · magnet <from> <to>\n\
                 \x20                centrifuge <v> <g> <s> · transport <v..> from <in> to <out> steps <n>\n\
                 \x20                skim <v> · wipe <from> <to> [frac] · dip <v> <water> · burn_spoon <v>\n\
                 look and measure look <v> · smell <v> · taste <v> · feel <v> · measure <v> <thermometer|balance|ph|…>\n\
                 \x20                test <v> <splint|limewater|…> · chromatograph <v> · particles [v]\n\
                 electrochemistry cell <v> <v> · electrolyse <v> <A> <t>   (each half-cell wants its metal)\n\
                 analysis         titrate <v> <name> [<c>M] <step><mL|L> until <ph <t>|pe <op> <v>|colour persists|colour disappears>\n\
                 named reactions  react <v> <esterification|saponification|alcohol-oxidation|respiration>\n\
                 the bench        new [beaker|flask|wide_flask|tube|cylinder|crucible] · discard <v> · remove <v>\n\
                 \x20                inspect [v]\n\
                 \x20                register <lv1|lv2|lv3> · lang <en|de> · explain [v] · quest · quit\n\
                 what is here     species (pure substances) · materials (household bottles) · find <word>\n\
                 your own words   kero repl --lang de · kero run --lang de FILE.lab · `lang de` as a\n\
                 \x20                file's first line · zugeben/erhitzen/messen — the bench logs the English"
            );
            continue;
        }
        if line == "species" {
            for s in species::REGISTRY {
                println!("  {:<10} {} ({})", s.key, s.name, s.formula);
            }
            println!(
                "  — {} species. `find <word>` searches these and the named materials.",
                species::REGISTRY.len()
            );
            continue;
        }
        // BRD-002: the cabinet is searchable. `species` lists several
        // hundred rows and no materials at all, which is a catalogue a
        // learner can scroll past rather than one they can use.
        if let Some(query) = line.strip_prefix("find ") {
            print_cabinet_search(query, &session.bench);
            continue;
        }
        if line == "find" {
            println!("  usage: find <word> — searches species keys, names, formulas and material aliases");
            continue;
        }
        if line == "materials" {
            print_materials();
            continue;
        }
        if let Err(e) = session.exec_line(line) {
            println!("  ! {e}");
        }
    }
}

impl Session {
    fn exec_line(&mut self, line: &str) -> Result<(), String> {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return Ok(());
        }
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        match words[0] {
            "register" => {
                self.register = match words.get(1).and_then(|w| Register::parse(w)) {
                    Some(r) => r,
                    None => {
                        return Err(format!(
                            "unknown level {:?} — use lv1 (what you see), lv2 (equations), lv3 (full detail)",
                            words.get(1)
                        ))
                    }
                };
                Ok(())
            }
            // A German-authored lesson declares itself, the way it
            // declares its register. Without this a `.lab` written in
            // German is only runnable by someone who remembers to pass
            // `--lang de` on the command line, which makes the file's
            // language a property of how it was invoked rather than of
            // the file — and a lesson that is shared is invoked by
            // someone else. It belongs on the first line; it is accepted
            // wherever `register` is, because there is no reason for two
            // rules.
            //
            // What the DIRECTIVE changes is the PARSER and nothing else.
            // The bench still echoes, logs, saves and exports canonical
            // English, so a lesson with `lang de` at the top produces the
            // same transcript as its English twin — which is what lets a
            // German-authored lesson be shared with an English reader.
            // Typed at the prompt it means one thing more, because there
            // the person typing is the person reading: see the handler.
            "lang" => {
                let Some(tag) = words.get(1) else {
                    return Err(format!(
                        "lang: name a language — the bench ships {}",
                        shipped_languages()
                    ));
                };
                let locale = kerotakis_core::Locale::parse(tag);
                // `Locale::parse` answers English for anything it does not
                // ship, which is the right answer for an environment
                // variable someone else set and the wrong one for a line
                // an author wrote on purpose: silently parsing a lesson
                // written in a language we do not have as English fails
                // later, somewhere else, with a message about a verb.
                let primary = tag
                    .split(['-', '_'])
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if locale.code() != primary {
                    return Err(format!(
                        "unknown language {tag:?} — the bench ships {}",
                        shipped_languages()
                    ));
                }
                self.script_locale = locale;
                // `lang` in a FILE describes the file; `lang` at the
                // PROMPT describes the person. A shipped German-authored
                // lesson must still read back the same to an English
                // reader, so the directive moves the parser only — while
                // a learner who types it at the prompt is saying what
                // language they read in, and gets it.
                if self.interactive {
                    self.locale = locale;
                }
                Ok(())
            }
            "explain" => {
                let target = words
                    .get(1)
                    .map(|w| parse_vessel(w))
                    .transpose()?
                    .unwrap_or(VesselId(0));
                let paths = explanation_paths(
                    &self.bench,
                    target,
                    &mut self.paths,
                    optional_explanation_engine,
                )?;
                let text = explain_text(&self.bench, paths, target, self.locale)?;
                if self.json {
                    println!(
                        "{}",
                        self.mask_json(json_explain(self.bench.log.len(), target, &text))
                    );
                } else {
                    // Provenance prose names species too; sealed unknowns
                    // keep their mask on in `explain` like everywhere else.
                    print!("{}", self.mask_for(target, &text));
                }
                Ok(())
            }
            "particles" | "zoom" => {
                // The submicroscopic vertex of Johnstone's triangle. The
                // ratios are solved, not drawn — which is the whole reason
                // this is worth showing rather than illustrating.
                let target = words.get(1).map(|w| parse_vessel(w)).transpose()?;
                let vessels: Vec<&Vessel> = self
                    .bench
                    .vessels
                    .iter()
                    .filter(|v| target.is_none() || target == Some(v.id))
                    .collect();
                for v in vessels {
                    if self.json {
                        println!(
                            "{}",
                            self.mask_json(json_particles(self.bench.log.len(), v))
                        );
                    } else {
                        // The caption under the drawing went through
                        // the catalogue in `particles.rs`; the HEADER
                        // above it was a bare `println!`, so a German
                        // session read a German drawing under an English
                        // title.
                        println!(
                            "  {}",
                            self.locale.fill(
                                "repl.particles-header",
                                "{vessel} — what the particles are doing:",
                                &[("vessel", &v.id.to_string())],
                            )
                        );
                        // The census names ions the vessel line never
                        // shows; a sealed unknown's `Na+` row is the
                        // answer in a different font, so it wears the
                        // mask like every other rendered line.
                        print!(
                            "{}",
                            self.mask_for(
                                v.id,
                                &kerotakis_core::particles::census(v, 30)
                                    .render(self.register, self.locale)
                            )
                        );
                    }
                }
                Ok(())
            }
            "inspect" => {
                let target = words.get(1).map(|w| parse_vessel(w)).transpose()?;
                let vessels: Vec<&Vessel> = self
                    .bench
                    .vessels
                    .iter()
                    .filter(|v| target.is_none() || target == Some(v.id))
                    .collect();
                if self.json {
                    // The --json stream is the API contract: every line is a
                    // JSON object, inspect included.
                    println!(
                        "{}",
                        self.mask_json(json_inspect(self.bench.log.len(), &vessels))
                    );
                } else {
                    for v in vessels {
                        self.print_vessel(v);
                    }
                }
                Ok(())
            }
            "quest" => self.quest_command(&words[1..]),
            _ => {
                // Sealed unknowns: the learner types the alias; the parser
                // gets the truth. Whole-word substitution only.
                let mut used_alias = false;
                let unmasked = if self.aliases.is_empty() {
                    trimmed.to_string()
                } else {
                    trimmed
                        .split_whitespace()
                        .map(|w| match self.aliases.get(w) {
                            Some(real) => {
                                used_alias = true;
                                real.as_str()
                            }
                            None => w,
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                let command = kerotakis_core::script::parse_command(&unmasked, self.script_locale)
                    .map_err(|e| e.detail)?;
                match command.operator {
                    Some(op) => {
                        // Sealing keys on the alias being typed, not on the
                        // species: `add v2 NaCl` from the learner's own
                        // shelf must not put v2 behind the covers just
                        // because NaCl is also this quest's secret.
                        if used_alias {
                            if let Operator::Add { vessel, .. } = &op {
                                self.sealed_vessels.insert(*vessel);
                            }
                        }
                        self.run_op(op)
                    }
                    None => Ok(()),
                }
            }
        }
    }

    /// Re-mask a rendered line for sealed unknowns: each masked species'
    /// key and display name both become the alias. Display-layer only.
    fn mask(&self, line: &str) -> String {
        Self::apply_masks(&self.masks, line)
    }

    /// The mask plus the covers — for lines about a vessel the unknown
    /// has touched, where an ion row is the answer in a different font.
    fn mask_covered(&self, line: &str) -> String {
        Self::apply_masks(&self.cover_masks, &Self::apply_masks(&self.masks, line))
    }

    /// The right mask for a line about one specific vessel.
    fn mask_for(&self, vessel: VesselId, line: &str) -> String {
        if self.sealed_vessels.contains(&vessel) {
            self.mask_covered(line)
        } else {
            self.mask(line)
        }
    }

    /// The `--json` stream with sealed unknowns masked, and a declaration
    /// of what the placeholders mean.
    ///
    /// This was a KNOWN LIMIT rather than an oversight, and the reasoning
    /// against fixing it was sound as far as it went: hosts key rendering,
    /// colours and spectra off species ids, so rewriting those ids is a
    /// change hosts have to be told about. The conclusion — leave the true
    /// keys in — did not follow. The mask is the whole point of a sealed
    /// unknown, and a guarantee that holds in the REPL and not on the wire
    /// is not a guarantee; it is a guarantee plus a way around it, and
    /// `--json` is the easier of the two to read.
    ///
    /// So the ids *are* rewritten, and the change is additive in the way
    /// that matters: a `sealed` object on every line declares which
    /// vessels the unknown has touched and which ids in this line are
    /// placeholders rather than species. A host that ignores it sees ids
    /// it cannot look up and renders them as the unknowns they are, which
    /// is the correct behaviour; a host that reads it can say so
    /// deliberately. Neither is shown the answer.
    ///
    /// The rule is the text layer's rule, applied to a tree instead of a
    /// line: the unknown's own alias masks everywhere, because that
    /// species *is* the sealed sample wherever it turns up; the `covers`
    /// (its dissociation ions, which have no alias to type) join in only
    /// once some vessel is sealed, because chloride from a bottle of acid
    /// the learner poured themselves is not the sample's and must not be
    /// dressed as it. Object keys are masked as well as values — a
    /// speciation map keyed by species id would otherwise carry the answer
    /// in its keys.
    fn mask_json(&self, mut value: serde_json::Value) -> serde_json::Value {
        if let Some(map) = value.as_object_mut() {
            let sequence = self.output_sequence.get();
            map.insert("output_sequence".into(), sequence.into());
            self.output_sequence.set(sequence + 1);
        }
        if self.masks.is_empty() {
            return value;
        }
        const NONE: &[(String, String)] = &[];
        let covers: &[(String, String)] = if self.sealed_vessels.is_empty() {
            NONE
        } else {
            &self.cover_masks
        };
        let mut masked = Self::mask_json_value(&self.masks, covers, value);
        if let Some(map) = masked.as_object_mut() {
            map.insert("sealed".into(), self.sealed_declaration());
        }
        masked
    }

    fn mask_json_value(
        masks: &[(String, String)],
        covers: &[(String, String)],
        value: serde_json::Value,
    ) -> serde_json::Value {
        let mask = |text: &str| Self::apply_masks(covers, &Self::apply_masks(masks, text));
        match value {
            serde_json::Value::String(text) => serde_json::Value::String(mask(&text)),
            serde_json::Value::Array(items) => serde_json::Value::Array(
                items
                    .into_iter()
                    .map(|item| Self::mask_json_value(masks, covers, item))
                    .collect(),
            ),
            serde_json::Value::Object(map) => serde_json::Value::Object(
                map.into_iter()
                    .map(|(key, item)| (mask(&key), Self::mask_json_value(masks, covers, item)))
                    .collect(),
            ),
            other => other,
        }
    }

    /// What the placeholders in this line mean — the additive field.
    ///
    /// Deliberately not the mapping. Telling a host that `sample A` is
    /// really sodium chloride would be the leak with an extra step; what
    /// it is told is which ids are placeholders and which vessels the
    /// unknown has reached, which is everything it needs to render
    /// honestly and nothing it needs to give the game away.
    fn sealed_declaration(&self) -> serde_json::Value {
        let mut vessels: Vec<usize> = self.sealed_vessels.iter().map(|v| v.0).collect();
        vessels.sort_unstable();
        let mut placeholders: Vec<&str> = self
            .masks
            .iter()
            .chain(self.cover_masks.iter())
            .map(|(_, alias)| alias.as_str())
            .collect();
        placeholders.sort_unstable();
        placeholders.dedup();
        serde_json::json!({ "vessels": vessels, "placeholders": placeholders })
    }

    fn apply_masks(masks: &[(String, String)], line: &str) -> String {
        let mut out = line.to_string();
        for (real, alias) in masks {
            out = out.replace(real, alias);
            // Every spelling the registry knows for this species: the
            // level-1 census names ions by formula lookup, so the mask
            // matches by key OR formula and covers name and formula both.
            for d in kerotakis_core::species::registry()
                .iter()
                .filter(|d| d.key == real.as_str() || d.formula == real.as_str())
            {
                out = out.replace(d.name, alias);
                out = out.replace(d.formula, alias);
            }
        }
        out
    }

    /// One string a mask table must cover, as (real, alias). Tables stay
    /// longest-real-first so a compound's full name is rewritten before
    /// any of its fragments can shadow it.
    fn add_mask(table: &mut Vec<(String, String)>, real: &str, alias: &str) {
        if table.iter().any(|(r, _)| r == real) {
            return;
        }
        table.push((real.to_string(), alias.to_string()));
        table.sort_by_key(|entry| std::cmp::Reverse(entry.0.len()));
    }

    fn quest_command(&mut self, words: &[&str]) -> Result<(), String> {
        use kerotakis_codex::quest;
        if self.quests.is_empty() {
            if let Ok(specs) = quest::load_dir(std::path::Path::new("quests")) {
                self.quests = specs;
            }
        }
        match words.first().copied() {
            Some("list") | None => {
                if self.quests.is_empty() {
                    println!("  no quests found (looked in ./quests)");
                }
                for spec in &self.quests {
                    let state = self.quest_states.get(&spec.id);
                    let mark = match state {
                        Some(st) if st.complete => "done",
                        Some(_) => "active",
                        None => "     ",
                    };
                    println!(
                        "  {:6} {} — {}",
                        mark,
                        spec.id,
                        spec.title.at(self.register.level())
                    );
                }
                Ok(())
            }
            Some("start") => {
                let id = words.get(1).ok_or("usage: quest start <id>")?;
                let spec = self
                    .quests
                    .iter()
                    .find(|s| s.id == *id)
                    .ok_or_else(|| format!("no quest '{id}' — `quest list`"))?
                    .clone();
                self.quest_states.entry(spec.id.clone()).or_default();
                for (alias, real) in &spec.unknowns {
                    self.aliases.insert(alias.clone(), real.clone());
                    Self::add_mask(&mut self.masks, real, alias);
                }
                for (alias, keys) in &spec.covers {
                    for key in keys {
                        Self::add_mask(&mut self.cover_masks, key, alias);
                    }
                }
                println!("  quest started: {}", spec.title.at(self.register.level()));
                println!("  {}", spec.goal.at(self.register.level()));
                if !spec.unknowns.is_empty() {
                    let names: Vec<&str> = spec.unknowns.keys().map(String::as_str).collect();
                    println!(
                        "  sealed on your shelf: {} — add them like any reagent;                          name one with `quest answer <alias> <species>`",
                        names.join(", ")
                    );
                }
                Ok(())
            }
            Some("status") => {
                for spec in &self.quests {
                    let Some(state) = self.quest_states.get(&spec.id) else {
                        continue;
                    };
                    let done = spec
                        .claims
                        .iter()
                        .filter(|c| state.satisfied.contains(&c.id))
                        .count();
                    println!(
                        "  {} — {}/{} claims{}",
                        spec.id,
                        done,
                        spec.claims.len(),
                        if state.complete { " — COMPLETE" } else { "" }
                    );
                    for claim in &spec.claims {
                        let mark = if state.satisfied.contains(&claim.id) {
                            "✓"
                        } else {
                            "·"
                        };
                        println!("    {mark} {}", claim.title.at(self.register.level()));
                    }
                }
                Ok(())
            }
            Some("answer") => {
                let alias = words
                    .get(1)
                    .ok_or("usage: quest answer <alias> <species>")?;
                let guess = words
                    .get(2)
                    .ok_or("usage: quest answer <alias> <species>")?;
                match quest::answer(&self.quests, &mut self.quest_states, alias, guess) {
                    Ok(outputs) => {
                        self.print_quest_outputs(&outputs);
                        Ok(())
                    }
                    Err(msg) => {
                        println!("  {msg}");
                        Ok(())
                    }
                }
            }
            Some(other) => Err(format!(
                "unknown quest command '{other}' (list, start, status, answer)"
            )),
        }
    }

    fn print_quest_outputs(&self, outputs: &[kerotakis_codex::quest::QuestOutput]) {
        use kerotakis_codex::quest::QuestOutput as Q;
        for o in outputs {
            match o {
                Q::Nudge { say, .. } => {
                    println!("  ❯ {}", self.mask(say.at(self.register.level())))
                }
                // Said, not enforced: the mistake is the lesson.
                Q::ConstraintViolated { say, .. } => {
                    println!("  ⚠ {}", self.mask(say.at(self.register.level())))
                }
                Q::ClaimSatisfied { title, .. } => {
                    println!("  ✓ {}", self.mask(title.at(self.register.level())))
                }
                Q::Completed { title, .. } => println!(
                    "  ★ quest complete: {}",
                    self.mask(title.at(self.register.level()))
                ),
            }
        }
    }

    fn run_op(&mut self, op: Operator) -> Result<(), String> {
        let events = self
            .bench
            .step_with(
                op.clone(),
                &mut self.stack,
                &kerotakis_safety::ReactiveGroupScreen,
            )
            // I18N: `kero --lang de` refuses in German too. The refusal is
            // the one line a learner reads most often and it was the last
            // English one left in a German REPL.
            .map_err(|e| e.localize(self.locale))?;
        // The sealed set follows the matter: `exec_line` seals the vessel
        // an alias was added to, and every transfer out of a sealed
        // vessel seals the destination. Chemistry is untouched — this
        // only decides which lines the covers apply to.
        for event in &events {
            if let kerotakis_core::ops::Event::Transferred { from, to, .. } = event {
                if self.sealed_vessels.contains(from) {
                    self.sealed_vessels.insert(*to);
                }
            }
        }
        if self.json {
            println!(
                "{}",
                self.mask_json(json_step(
                    self.bench.log.len() - 1,
                    &op,
                    &events,
                    &self.bench.vessels
                ))
            );
        } else {
            // The ledger records everything; a person is shown what they
            // could notice, once each. Event lines are not scoped to one
            // vessel, so the covers join the mask as soon as any vessel
            // is sealed — conservative on purpose.
            let masker = if self.sealed_vessels.is_empty() {
                Self::mask
            } else {
                Self::mask_covered
            };
            // I18N: the reader's language, not the build's. `render_events`
            // is the English-only wrapper — calling it here was why a German
            // session read its own step back in English, and why it read
            // `+5.5343` where German writes `+5,5343`: the decimal separator
            // rides on the same locale, through `Locale::number`.
            for line in render_events_in(&events, self.register, self.locale) {
                println!("  {}", masker(self, &line));
            }
            // GUI-092: the equation the beaker actually ran, derived from
            // the solved speciation. Silent at lv1 and silent wherever no
            // solver characterised the solution.
            for line in kerotakis_core::render_ionic_for(
                &events,
                &self.bench.vessels,
                self.register,
                // The equation itself is chemical notation and is the same
                // in every language; the LABEL ("net ionic", "spectator
                // ions") is prose and was pinned to English here.
                self.locale,
            ) {
                println!("  {}", self.mask(&line));
            }
        }
        if !self.quest_states.is_empty() {
            let outputs = kerotakis_codex::quest::observe(
                &self.quests,
                &mut self.quest_states,
                &events,
                &self.bench,
            );
            self.print_quest_outputs(&outputs);
        }
        Ok(())
    }

    fn print_vessel(&self, v: &Vessel) {
        // Through the mask: `inspect` on a sealed unknown was the one
        // window that printed the vessel's truth unmasked, which made
        // the identification quest a reading exercise.
        // I18N: same defect as `run_op` — the host held the reader's
        // language and handed the English-only wrapper the register alone.
        for line in render_vessel_in(v, self.register, self.locale) {
            println!("  {}", self.mask_for(v.id, &line));
        }
    }
}

#[cfg(test)]
mod native_startup_tests {
    use super::*;

    #[test]
    fn invalid_explanation_target_does_not_initialize_optional_paths() {
        let bench = Bench::new();
        let mut paths = std::cell::OnceCell::new();
        let expected = bench.vessel(VesselId(999)).unwrap_err().to_string();
        let result = explanation_paths(&bench, VesselId(999), &mut paths, || {
            panic!("invalid target must not initialize optional paths")
        });
        assert_eq!(result.err().unwrap(), expected);
        assert!(paths.get().is_none());
    }

    #[test]
    fn unavailable_explanation_is_cached_and_primary_chemistry_remains_active() {
        let mut bench = Bench::new();
        let mut stack = build_stack();
        let mut paths = std::cell::OnceCell::new();
        let attempts = std::cell::Cell::new(0);
        let before = serde_json::to_value(&bench).unwrap();
        for _ in 0..2 {
            let state = explanation_paths(&bench, VesselId(0), &mut paths, || {
                attempts.set(attempts.get() + 1);
                None
            })
            .unwrap();
            let explanation = explain_text(&bench, state, VesselId(0), Locale::EN).unwrap();
            assert!(explanation.contains("no engine available to compare paths"));
        }
        assert_eq!(attempts.get(), 1);
        assert_eq!(serde_json::to_value(&bench).unwrap(), before);
        for (species, amount) in [("water", 3.0), ("NaCl", 0.001)] {
            let events = bench
                .step_with(
                    Operator::Add {
                        vessel: VesselId(0),
                        species: SpeciesId::new(species),
                        moles: Moles(amount),
                        at: None,
                    },
                    &mut stack,
                    &kerotakis_safety::ReactiveGroupScreen,
                )
                .unwrap();
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, Event::SolverFailed { .. })),
                "{events:?}"
            );
        }
        let solution = bench
            .vessel(VesselId(0))
            .unwrap()
            .solution
            .as_ref()
            .unwrap();
        assert!(solution.ph.is_finite() && solution.ionic_strength > 0.0);
        assert!(solution
            .provenance
            .as_ref()
            .expect("computed primary engine provenance")
            .engine
            .contains("PHREEQC"));
    }

    #[test]
    fn semantic_event_adapter_exposes_only_documented_scalar_fields() {
        let events = vec![
            Event::CellVoltage {
                anode: VesselId(0),
                cathode: VesselId(1),
                volts: 1.08,
                standard_volts: 1.10,
                notation: "cell".into(),
                equation: "reaction".into(),
            },
            Event::AcidMetalCellVoltage {
                anode: VesselId(0),
                cathode: VesselId(1),
                volts: 0.72,
                ph: 1.5,
            },
            Event::Measured {
                vessel: VesselId(0),
                instrument: Instrument::PressureGauge,
                value: 101.325,
                unit: "kPa".into(),
                note: Some("not a scalar contract field".into()),
                note_reason: None,
            },
            Event::SolutionCharacterized {
                vessel: VesselId(0),
                ph: 7.0,
                ionic_strength: 0.1,
            },
        ];

        let scalars = semantic_scalar_events(&events);
        assert_eq!(scalars.len(), 3);
        assert_eq!(scalars[0].kind, "cell_voltage");
        assert_eq!(scalars[0].fields.len(), 2);
        assert_eq!(scalars[0].fields["volts"], 1.08);
        assert_eq!(scalars[0].fields["standard_volts"], 1.10);
        assert_eq!(scalars[1].kind, "acid_metal_cell_voltage");
        assert_eq!(scalars[1].fields["volts"], 0.72);
        assert_eq!(scalars[1].fields["ph"], 1.5);
        assert_eq!(scalars[2].kind, "measured");
        assert_eq!(scalars[2].fields.len(), 1);
        assert_eq!(scalars[2].fields["value"], 101.325);
    }

    #[test]
    fn primary_engine_initialization_failure_never_constructs_a_reduced_stack() {
        let result = stack_from_aqueous(Err("injected database initialization failure".into()));
        let error = match result {
            Err(error) => error,
            Ok(_) => panic!("a missing required engine must not produce a bench stack"),
        };
        assert!(error.contains("required PHREEQC aqueous engine"));
        assert!(error.contains("injected database initialization failure"));
        assert!(error.contains("No bench session was started"));
        assert!(error.contains("Reinstall") && error.contains("rebuild"));
    }

    #[test]
    fn successful_native_startup_retains_aqueous_computation_and_provenance() {
        let engine = kerotakis_phreeqc::PhreeqcEquilibrator::new().expect("native PHREEQC");
        let mut stack =
            stack_from_aqueous(Ok(Box::new(engine))).unwrap_or_else(|error| panic!("{error}"));
        let names: Vec<_> = stack.solvers.iter().map(|solver| solver.name()).collect();
        let phase = names
            .iter()
            .position(|name| *name == "phase-coupled")
            .unwrap();
        let thermal = names
            .iter()
            .position(|name| *name == "cea-thermal")
            .unwrap();
        assert!(thermal < phase);
        assert!(phase < names.iter().position(|name| *name == "honesty").unwrap());
        let mut bench = Bench::new();
        // Solvent alone is not a speciation problem and this adapter declines
        // it, so the characterisation is asserted once there is something
        // dissolved to characterise — which is what "the native stack really
        // computes aqueous chemistry" means.
        for (species, amount, characterised) in [("water", 3.0, false), ("NaCl", 0.001, true)] {
            let events = bench
                .step_with(
                    Operator::Add {
                        vessel: VesselId(0),
                        species: SpeciesId::new(species),
                        moles: Moles(amount),
                        at: None,
                    },
                    &mut stack,
                    &PermissiveScreen,
                )
                .expect("normal native operation");
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, Event::SolverFailed { .. })),
                "{events:?}"
            );
            assert_eq!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::SolutionCharacterized { .. })),
                characterised,
                "{events:?}"
            );
        }
        let solution = bench
            .vessel(VesselId(0))
            .unwrap()
            .solution
            .as_ref()
            .unwrap();
        assert!(solution.ph.is_finite() && solution.ionic_strength > 0.0);
        let provenance = solution
            .provenance
            .as_ref()
            .expect("computed engine provenance");
        assert!(provenance.engine.contains("PHREEQC"));
    }
}
