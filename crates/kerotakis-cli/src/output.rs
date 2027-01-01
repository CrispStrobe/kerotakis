//! CLI `--json` stream helpers, sweep harness, and usage banners.

use kerotakis_core::ops::{Event, Operator};
use kerotakis_core::script::parse_op;
use kerotakis_core::{Bench, Vessel, VesselId};

use crate::stack::build_stack;
use crate::sweep;

// ---------------------------------------------------------------------
// The `--json` contract, built in exactly one place. The CLI's `--json`
// stream and the MCP server both call these, so the two can never drift —
// which is the point of having a contract (PLAN.md, "CLI first").

pub(crate) fn json_step(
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
pub(crate) fn json_inspect(step: usize, vessels: &[&Vessel]) -> serde_json::Value {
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

pub(crate) fn json_particles(step: usize, v: &Vessel) -> serde_json::Value {
    serde_json::json!({
        "step": step,
        "operator": { "op": "particles", "vessel": v.id },
        "events": [],
        "particles": kerotakis_core::particles::census(v, 30),
    })
}

/// `explain` in the JSON stream: provenance is an answer too, and prose
/// printed into an NDJSON stream is the same defect `inspect` once had.
pub(crate) fn json_explain(step: usize, vessel: VesselId, text: &str) -> serde_json::Value {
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
pub(crate) fn run_sweep(filter: Option<&str>) -> ! {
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

pub(crate) fn properties_usage() -> ! {
    eprint!("kero properties — temperature-dependent property correlations\n\nusage:\n  kero properties water [--at 25C] [--json]   full water property table\n  kero properties <property> <arg>=<value>...  single property lookup\n\nproperties:\n");
    for p in kerotakis_core::properties::PROPERTIES {
        eprintln!("  {:<24} {}", p.name, p.description);
    }
    eprintln!("\nexamples:\n  kero properties water\n  kero properties water --at 50C\n  kero properties water --at 310K --json\n  kero properties water-density T=298.15\n  kero properties henry gas=CO2 T=298.15");
    std::process::exit(2);
}

pub(crate) fn calc_usage() -> ! {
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

pub(crate) fn usage() -> ! {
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
         \x20 kero coverage phases SOLID [--curve-c CELSIUS]\n\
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
