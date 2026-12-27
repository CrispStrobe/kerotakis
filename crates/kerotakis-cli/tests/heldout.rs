//! Held-out variants (`tests/heldout/README.md`): does a behaviour carry
//! over to a neighbouring experiment nobody fitted it to?

use serde::Deserialize;
use std::collections::BTreeSet;
use std::process::Command;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Corpus {
    case: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    status: Status,
    why: String,
    script: String,
    /// The vessel the amounts and the temperature are read from.
    #[serde(default = "first")]
    vessel: u64,
    /// Every one of these must appear in the transcript.
    #[serde(default)]
    text: Vec<String>,
    /// None of these may appear.
    #[serde(default)]
    absent: Vec<String>,
    #[serde(default)]
    amount: Vec<Amount>,
    /// Last balance reading plus the mass lost from the surface, in grams.
    balance_with_surface_g: Option<Range>,
    /// Final temperature, °C.
    celsius: Option<Range>,
    /// Final pH.
    ph: Option<Range>,
    reacts_or_says: Option<ReactsOrSays>,
}

fn first() -> u64 {
    1
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Status {
    Holds,
    KnownGap,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Amount {
    species: String,
    /// Count product lost by surface evaporation over the whole script.
    #[serde(default)]
    include_surface_export: bool,
    min: Option<f64>,
    max: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Range {
    min: f64,
    max: f64,
}

/// Silence is the failure: the species is used up to `max`, or `text` says
/// why not.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReactsOrSays {
    species: String,
    max: f64,
    text: String,
}

fn kero(script: &std::path::Path, json: bool) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kero"));
    command.arg("run").arg(script);
    if json {
        command.arg("--json");
    }
    let out = command.output().expect("kero runs");
    assert!(
        out.status.success(),
        "{} did not run: {}",
        script.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf-8 output")
}

/// Vessel `number` (v1 has JSON id 0) at the end of the script.
fn at_end(json: &str, number: u64) -> serde_json::Value {
    let last: serde_json::Value =
        serde_json::from_str(json.lines().last().expect("a JSON row")).expect("JSON");
    let vessels = last["bench"]["vessels"].as_array().expect("vessels");
    let vessel = vessels.iter().find(|v| v["id"] == number - 1);
    vessel.expect("the named vessel").clone()
}

/// Moles of `species` left in the vessel, over all phases.
fn left(json: &str, number: u64, species: &str) -> f64 {
    let vessel = at_end(json, number);
    let contents = vessel["contents"].as_array().expect("contents");
    // A vessel that never held anything would satisfy every upper bound
    // without testing one; one that has dried out has passed the test.
    let ever_held = json.lines().any(|line| {
        let row: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
        row["bench"]["vessels"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|v| {
                v["id"] == number - 1 && v["contents"].as_array().is_some_and(|c| !c.is_empty())
            })
    });
    assert!(ever_held, "v{number} never held anything in this script");
    contents
        .iter()
        .filter(|p| p["species"] == species)
        .map(|p| p["moles"].as_f64().expect("moles"))
        .sum()
}

/// Only losses at the free surface belong here. Steam from boiling and
/// vapour carried by bubbles must still be missing from the balance.
fn surface_export(json: &str, number: u64, species: Option<&str>) -> f64 {
    let mut exported = 0.0;
    for line in json.lines() {
        let row: serde_json::Value = serde_json::from_str(line).expect("JSON");
        for event in row["events"].as_array().expect("events") {
            if event["event"] != "vapour_carried"
                || event["vessel"] != number - 1
                || event["path"] != "surface"
            {
                continue;
            }
            let key = event["species"].as_str().expect("species");
            let moles = event["moles"].as_f64().expect("moles");
            assert!(moles.is_finite() && moles >= 0.0);
            match species {
                Some(wanted) if key == wanted => exported += moles,
                Some(_) => (),
                None => {
                    exported += moles * kerotakis_core::species::lookup_key(key).unwrap().molar_mass
                }
            }
        }
    }
    exported
}

#[test]
fn the_surface_ledger_stays_with_its_vessel_and_path() {
    let json = r#"{"events":[
        {"event":"vapour_carried","vessel":0,"path":"surface","species":"water","moles":0.1},
        {"event":"vapour_carried","vessel":1,"path":"surface","species":"water","moles":1.0},
        {"event":"vapour_carried","vessel":0,"path":"bubbles","species":"water","moles":0.3},
        {"event":"vapour_carried","vessel":0,"path":"surface","species":"ethanol","moles":0.2}
    ]}"#
    .replace('\n', "");
    assert_eq!(surface_export(&json, 1, Some("water")), 0.1);
    assert!((surface_export(&json, 1, None) - 11.015).abs() < 0.002);
}

/// The transcript as evidence of how things ended: of the colour changes it
/// announces, only the last new colour of each vessel. A colour that was there
/// before, or passed by, proves nothing.
fn last_colours_only(transcript: &str) -> String {
    const TURNS: &str = ": the liquid turns from ";
    let mut kept: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    for line in transcript.lines().rev() {
        match line.split_once(TURNS) {
            None => kept.push(line.to_string()),
            Some((vessel, colours)) => {
                let (_, to) = colours.rsplit_once(" to ").expect("a new colour");
                if seen.insert(vessel.trim().to_string()) {
                    kept.push(format!("{vessel}: the liquid turns {to}"));
                }
            }
        }
    }
    kept.reverse();
    kept.join("\n")
}

#[test]
fn a_colour_that_passed_by_is_no_evidence() {
    let shown = last_colours_only(
        "  v1: the liquid turns from colourless to brown\n  v2: the liquid turns from colourless to pink\n  v1: the liquid turns from brown to red\n  look",
    );
    assert!(!shown.contains("colourless") && !shown.contains("brown"));
    assert!(shown.contains("v1: the liquid turns red") && shown.contains("pink"));
    assert!(shown.ends_with("look"));
}

fn failures(case: &Case) -> Vec<String> {
    let path = std::env::temp_dir().join(format!(
        "kero-heldout-{}-{}.lab",
        std::process::id(),
        case.id
    ));
    std::fs::write(&path, format!("register lv2\n{}", case.script)).expect("write script");
    let (transcript, json) = std::thread::scope(|s| {
        let text = s.spawn(|| kero(&path, false));
        let json = kero(&path, true);
        (text.join().expect("transcript run"), json)
    });
    let _ = std::fs::remove_file(&path);
    let mut wrong = Vec::new();
    let shown = last_colours_only(&transcript);
    for wanted in &case.text {
        if !shown.contains(wanted.as_str()) {
            wrong.push(format!("never says {wanted:?}"));
        }
    }
    for unwanted in &case.absent {
        if transcript.contains(unwanted.as_str()) {
            wrong.push(format!("says {unwanted:?}"));
        }
    }
    for amount in &case.amount {
        let mut n = left(&json, case.vessel, &amount.species);
        if amount.include_surface_export {
            n += surface_export(&json, case.vessel, Some(&amount.species));
        }
        if amount.min.is_some_and(|min| n < min) || amount.max.is_some_and(|max| n > max) {
            wrong.push(format!(
                "{n:.3e} mol {} left, wanted {:?}..{:?}",
                amount.species, amount.min, amount.max
            ));
        }
    }
    if let Some(range) = &case.balance_with_surface_g {
        let last: serde_json::Value = serde_json::from_str(json.lines().last().unwrap()).unwrap();
        let reading = last["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| {
                e["vessel"] == case.vessel - 1
                    && e["event"] == "measured"
                    && e["instrument"] == "balance"
            })
            .expect("script must end with a balance reading");
        let mass = reading["value"].as_f64().unwrap() + surface_export(&json, case.vessel, None);
        if !(range.min..=range.max).contains(&mass) {
            wrong.push(format!(
                "{mass:.3} g including surface loss, wanted {}..{}",
                range.min, range.max
            ));
        }
    }
    if let Some(range) = &case.celsius {
        let t = at_end(&json, case.vessel)["temperature"]
            .as_f64()
            .expect("temperature")
            - 273.15;
        if !(range.min..=range.max).contains(&t) {
            wrong.push(format!("{t:.2} °C, wanted {}..{}", range.min, range.max));
        }
    }
    if let Some(range) = &case.ph {
        match at_end(&json, case.vessel)["solution"]["ph"].as_f64() {
            Some(ph) if (range.min..=range.max).contains(&ph) => {}
            ph => wrong.push(format!("pH {ph:?}, wanted {}..{}", range.min, range.max)),
        }
    }
    if let Some(rule) = &case.reacts_or_says {
        let n = left(&json, case.vessel, &rule.species);
        if n > rule.max && !transcript.contains(&rule.text) {
            wrong.push(format!(
                "{n:.3e} mol {} left and nothing said",
                rule.species
            ));
        }
    }
    wrong
}

#[test]
fn held_out_variants_behave_like_the_chemistry_they_vary() {
    check("cases.toml");
}

/// Variants by the models' own author: a regression guard, not a measure.
#[test]
fn author_variants_keep_behaving_like_the_chemistry() {
    check("author.toml");
}

/// Variants by a grader who wrote none of the models they test.
#[test]
fn independent_variants_behave_like_the_chemistry_they_vary() {
    check("independent.toml");
}

#[test]
fn foundation_variants_behave_like_the_chemistry_they_vary() {
    check("foundations.toml");
}

fn check(file: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/heldout")
        .join(file);
    let corpus: Corpus =
        toml::from_str(&std::fs::read_to_string(path).expect("corpus")).expect("valid corpus");
    let mut ids = BTreeSet::new();
    for case in &corpus.case {
        assert!(ids.insert(case.id.as_str()), "duplicate id {}", case.id);
        assert!(!case.why.trim().is_empty(), "{} gives no reason", case.id);
        assert!(
            !(case.text.is_empty()
                && case.absent.is_empty()
                && case.amount.is_empty()
                && case.celsius.is_none()
                && case.ph.is_none()
                && case.reacts_or_says.is_none()),
            "{} checks nothing",
            case.id
        );
    }
    // Four at a time: each case is two short engine runs.
    let mut results = Vec::new();
    for batch in corpus.case.chunks(4) {
        results.extend(std::thread::scope(|s| {
            let runs: Vec<_> = batch
                .iter()
                .map(|c| s.spawn(move || (c, failures(c))))
                .collect();
            runs.into_iter()
                .map(|r| r.join().expect("case ran"))
                .collect::<Vec<_>>()
        }));
    }
    let mut problems = Vec::new();
    let (mut holds, mut gaps) = (0, 0);
    for (case, wrong) in &results {
        match (case.status, wrong.is_empty()) {
            (Status::Holds, true) => holds += 1,
            (Status::Holds, false) => {
                problems.push(format!("{} ({}): {}", case.id, case.why, wrong.join("; ")));
            }
            (Status::KnownGap, false) => {
                gaps += 1;
                println!("known gap {}: {}", case.id, wrong.join("; "));
            }
            (Status::KnownGap, true) => problems.push(format!(
                "{} now passes: promote it to status = \"holds\"",
                case.id
            )),
        }
    }
    println!("{file}: {holds} hold, {gaps} known gaps");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
