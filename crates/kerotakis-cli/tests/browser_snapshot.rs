//! The numbers in the browser's reference picture, without a browser.
//!
//! `tools/golden/gui003-dom-five.json` holds what the page shows at the end of
//! five lessons, and `tools/test-gui003-dom.mjs` compares it in a browser. The
//! page takes its temperatures, boiling points, amounts and colours from the
//! scene, so a change of the chemistry shows here first, wherever the tests of
//! the workspace run. Labels are the browser's alone.
//!
//! A change that is meant goes into the reference by hand, one value at a
//! time, as this test prints them.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// The page's boiling point where the scene names none, K.
const PAGE_BOILING_K: f64 = 373.15;
/// A vessel this near its boiling point boils. The page then shows where it
/// boiled last, which is the temperature it stands at.
const AT_THE_BOIL_K: f64 = 0.2;

fn colour(of: &Value) -> String {
    let parts: Vec<String> = of["srgb"]
        .as_array()
        .expect("a colour")
        .iter()
        .map(Value::to_string)
        .collect();
    parts.join(",")
}

fn last_scene(root: &Path, lesson: &str) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_kero"))
        .current_dir(root)
        .args(["run", &format!("lessons/{lesson}.lab"), "--json"])
        .output()
        .expect("kero runs");
    assert!(
        output.status.success(),
        "{lesson}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|step| step.get("scene").cloned())
        .next_back()
        .expect("a scene")
}

// The two raw DOM attributes keep full JS precision for replay. Compare
// them numerically across native and wasm, whose last bits can differ.
// Keep the displayed fields (boiling, layers and solids) exact.
fn measurements(kelvin: f64, litres: f64) -> Vec<(String, String)> {
    assert!(kelvin.is_finite() && litres.is_finite() && litres >= 0.0);
    vec![
        ("temperature-k".into(), format!("{kelvin:.6}")),
        ("liquid-volume-l".into(), format!("{litres:.9}")),
    ]
}

/// What the page writes for one vessel: name of the value, and the value.
fn shown(vessel: &Value) -> Vec<(String, String)> {
    let number = |of: &Value, name: &str| of[name].as_f64().unwrap();
    let kelvin = number(vessel, "temperature_k");
    let boiling = vessel["boiling_point_k"]
        .as_f64()
        .map(|k| {
            if k - kelvin < AT_THE_BOIL_K {
                kelvin
            } else {
                k
            }
        })
        .unwrap_or(PAGE_BOILING_K);
    let litres = match &vessel["liquid"] {
        Value::Null => 0.0,
        liquid => number(liquid, "volume_l"),
    };
    let mut values = measurements(kelvin, litres);
    values.push(("boiling-k".into(), format!("{boiling:.2}")));
    for layer in vessel["layers"].as_array().into_iter().flatten() {
        let name = layer["species"].as_str().unwrap();
        let litres = format!("{:.6}", number(layer, "volume_l"));
        values.push((format!("{name} volume-l"), litres));
        values.push((format!("{name} srgb"), colour(layer)));
    }
    for solid in vessel["solids"].as_array().into_iter().flatten() {
        // What has not settled is drawn as grains and has no numbers.
        if number(solid, "settled_fraction") == 0.0 {
            continue;
        }
        let name = solid["species"].as_str().unwrap();
        let moles = format!("{:.6}", number(solid, "moles"));
        values.push((format!("{name} moles"), moles));
        values.push((format!("{name} srgb"), colour(solid)));
    }
    values
}

fn expected(vessel: &Value) -> Vec<(String, String)> {
    let text = |of: &Value, name: &str| of[name].as_str().unwrap().to_string();
    let mut values = measurements(
        text(vessel, "temperature-k").parse().unwrap(),
        text(vessel, "liquid-volume-l").parse().unwrap(),
    );
    values.push(("boiling-k".into(), text(vessel, "boiling-k")));
    for (list, amount) in [("liquids", "volume-l"), ("solids", "moles")] {
        for part in vessel[list].as_array().unwrap() {
            let name = text(part, "species");
            values.push((format!("{name} {amount}"), text(part, amount)));
            values.push((format!("{name} srgb"), text(part, "srgb")));
        }
    }
    values
}

#[test]
fn five_lessons_end_as_the_browser_shows_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let reference = std::fs::read_to_string(root.join("tools/golden/gui003-dom-five.json"))
        .expect("the browser's reference");
    let reference: Vec<Value> = serde_json::from_str(&reference).unwrap();
    assert_eq!(reference.len(), 5);
    let mut differences = Vec::new();
    for row in &reference {
        let lesson = row["lesson"].as_str().unwrap();
        let scene = last_scene(&root, lesson);
        let (now, then) = (
            scene["vessels"].as_array().unwrap(),
            row["vessels"].as_array().unwrap(),
        );
        assert_eq!(now.len(), then.len(), "vessels in {lesson}");
        for (vessel, was) in now.iter().zip(then) {
            let (now, then) = (shown(vessel), expected(was));
            if now != then {
                let id = &was["vessel-id"];
                differences.push(format!(
                    "{lesson}, vessel {id}\n  is  {now:?}\n  was {then:?}"
                ));
            }
        }
    }
    assert!(
        differences.is_empty(),
        "the page would show other values than tools/golden/gui003-dom-five.json:\n{}",
        differences.join("\n")
    );
}
