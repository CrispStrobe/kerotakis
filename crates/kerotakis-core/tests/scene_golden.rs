//! GUI-003: numeric scene answers for the five release lessons.
//!
//! The whole-corpus protocol tests intentionally pin shape. This test pins
//! the values that shape carries after every executable lesson line, so a
//! renderer cannot silently inherit a changed temperature, colour, volume,
//! phase, gel fraction, or corrosion extent.

use kerotakis_core::{scene, script, Bench};
use serde_json::{Number, Value};
use std::fs;
use std::path::{Path, PathBuf};

const LESSONS: [&str; 5] = [
    "cabbage-rainbow",
    "boiling-curve",
    "water-filter",
    "slime",
    "rusting",
];

fn round_numbers(value: &mut Value) {
    match value {
        Value::Number(number) if number.is_f64() => {
            let value = number.as_f64().expect("a JSON float");
            let rounded = (value * 1_000_000.0).round() / 1_000_000.0;
            *number = Number::from_f64(if rounded == 0.0 { 0.0 } else { rounded })
                .expect("scene floats are finite");
        }
        Value::Array(values) => values.iter_mut().for_each(round_numbers),
        Value::Object(values) => values.values_mut().for_each(round_numbers),
        _ => {}
    }
}

/// Two platforms' math libraries and the implicit integrator agree only to
/// the integrator's own relative tolerance (1e-7), so a headspace pressure
/// near 9e4 Pa cannot be pinned to a microscopic last digit: Linux and macOS
/// differ there by 1e-8 of the value. Numbers are therefore compared to the
/// solver's tolerance; everything else, and every key and length, exactly.
const RELATIVE_TOLERANCE: f64 = 1e-7;
/// The golden stores six decimals, so half a unit of the last one is noise.
const ABSOLUTE_TOLERANCE: f64 = 1.5e-6;

fn compare(path: &str, expected: &Value, current: &Value, changes: &mut Vec<String>) {
    match (expected, current) {
        (Value::Number(a), Value::Number(b)) if a.is_f64() && b.is_f64() => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            let allowed = ABSOLUTE_TOLERANCE.max(RELATIVE_TOLERANCE * a.abs().max(b.abs()));
            if (a - b).abs() > allowed {
                changes.push(format!("{path}: golden {a}, now {b}"));
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(&format!("{path}/{index}"), a, b, changes);
            }
        }
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => {
            for (key, value) in a {
                compare(&format!("{path}/{key}"), value, &b[key], changes);
            }
        }
        _ if expected == current => {}
        _ => changes.push(format!("{path}: golden {expected}, now {current}")),
    }
}

#[test]
fn the_golden_comparison_sees_a_real_change_and_ignores_solver_noise() {
    let golden = serde_json::json!({"p": 89_472.380_902, "t": 25.0, "phase": "liquid"});
    let changed = |now: Value| {
        let mut changes = Vec::new();
        compare("", &golden, &now, &mut changes);
        changes.len()
    };
    assert_eq!(
        changed(serde_json::json!({"p": 89_472.380_014, "t": 25.0, "phase": "liquid"})),
        0
    );
    assert_eq!(
        changed(serde_json::json!({"p": 89_472.48, "t": 25.0, "phase": "liquid"})),
        1
    );
    assert_eq!(
        changed(serde_json::json!({"p": 89_472.380_902, "t": 25.000_01, "phase": "liquid"})),
        1
    );
    assert_eq!(
        changed(serde_json::json!({"p": 89_472.380_902, "t": 25.0, "phase": "solid"})),
        1
    );
    assert_eq!(
        changed(serde_json::json!({"p": 89_472.380_902, "phase": "liquid"})),
        1
    );
}

fn replay(path: &Path) -> Value {
    let source = fs::read_to_string(path).expect("lesson source");
    let mut bench = Bench::default();
    let mut frames = Vec::new();

    for (offset, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(operator) = script::parse_op(line)
            .unwrap_or_else(|error| panic!("{}:{}: {error}", path.display(), offset + 1))
        else {
            continue;
        };
        let outcome = match bench.step(operator) {
            Ok(events) => serde_json::json!({
                "events": events.into_iter().map(|event| {
                    serde_json::to_value(event).expect("serializable event")["event"]
                        .as_str().expect("tagged event").to_owned()
                }).collect::<Vec<_>>()
            }),
            Err(error) => panic!(
                "{}:{} canonical GUI-003 command failed: {error}",
                path.display(),
                offset + 1,
            ),
        };
        let mut picture = serde_json::to_value(scene(&bench)).expect("serializable scene");
        round_numbers(&mut picture);
        frames.push(serde_json::json!({
            "line": offset + 1,
            "command": line,
            "outcome": outcome,
            "scene": picture,
        }));
    }
    Value::Array(frames)
}

#[test]
fn five_release_lessons_match_numeric_scene_golden() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut lessons = serde_json::Map::new();
    for name in LESSONS {
        lessons.insert(
            name.to_owned(),
            replay(&root.join("lessons").join(format!("{name}.lab"))),
        );
    }
    let current = format!("{}\n", serde_json::to_string_pretty(&lessons).unwrap());
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/scene-five.json");

    if std::env::var("KEROTAKIS_BLESS_GOLDEN").as_deref() == Ok("1") {
        fs::write(&golden, &current).expect("write blessed GUI-003 golden");
        return;
    }
    let expected = fs::read_to_string(&golden).unwrap_or_else(|_| {
        panic!(
            "GUI-003 golden is absent; review and run \
             KEROTAKIS_BLESS_GOLDEN=1 cargo test -p kerotakis-core --test scene_golden"
        )
    });
    let current: Value = serde_json::from_str(&current).expect("the replay is JSON");
    let expected: Value = serde_json::from_str(&expected).expect("the golden is JSON");
    let mut changes = Vec::new();
    compare("", &expected, &current, &mut changes);
    assert!(
        changes.is_empty(),
        "GUI-003 scene values changed at {} places; bless only after reviewing the chemistry \
         and picture:\n{}",
        changes.len(),
        changes[..changes.len().min(40)].join("\n")
    );
}
