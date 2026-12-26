//! GUI-140: sentences a first-time reader is shown, checked against what
//! the event says.

use kerotakis_core::*;

fn lines(event: Event, register: Register, language: &str) -> Vec<String> {
    render_events_in(&[event], register, Locale::parse(language))
}

fn gas(species: &str) -> Event {
    Event::GasEvolved {
        vessel: VesselId(0),
        species: SpeciesId::new(species),
        moles: Moles(1e-4),
    }
}

/// Ammonia leaves a dilute solution from its surface; carbon dioxide fizzes.
#[test]
fn a_very_soluble_gas_is_not_said_to_bubble() {
    let ammonia = lines(gas("NH3"), Register::LV1, "en").join(" ");
    assert!(ammonia.contains("no bubbles"), "{ammonia}");
    let fizz = lines(gas("CO2"), Register::LV1, "en").join(" ");
    assert!(fizz.starts_with("Bubbles!"), "{fizz}");
}

fn foam(volume_liters: f64, overflow_liters: f64) -> Event {
    Event::FoamChanged {
        vessel: VesselId(0),
        trapped_gas_liters: volume_liters,
        volume_liters,
        subsiding: false,
        height_cm: 0.0,
        overflow_liters,
        half_life_seconds: 60.0,
    }
}

#[test]
fn draining_foam_above_the_rim_is_not_a_new_eruption() {
    let mut event = foam(0.7, 0.4);
    let old = serde_json::to_value(&event).unwrap();
    assert!(old.get("subsiding").is_none());
    let restored: Event = serde_json::from_value(old).unwrap();
    assert!(lines(restored, Register::LV1, "en")[0].contains("spills"));
    let Event::FoamChanged { subsiding, .. } = &mut event else {
        unreachable!()
    };
    *subsiding = true;
    for (language, word) in [("en", "settling"), ("de", "zusammen"), ("fr", "retombe")] {
        let line = lines(event.clone(), Register::LV1, language).join(" ");
        assert!(line.contains(word), "{line}");
    }
}

#[test]
fn foam_nobody_could_see_is_not_narrated() {
    assert!(lines(foam(9e-5, 0.0), Register::LV1, "en").is_empty());
    assert!(lines(foam(0.0, 0.0), Register::LV2, "en").is_empty());
    assert_eq!(lines(foam(0.02, 0.0), Register::LV1, "en").len(), 1);
    assert_eq!(lines(foam(0.0, 0.01), Register::LV1, "en").len(), 1);
}

/// A reaction is named in words, and its substances by name.
#[test]
fn an_organic_reaction_is_read_out_in_the_readers_language() {
    let made = || Event::OrgReacted {
        vessel: VesselId(0),
        name: "fischer-esterification".into(),
        equation: "CH3COOH + ethanol ⇌ ethyl_acetate + water".into(),
        extent: Moles(0.05),
        boundary: String::new(),
    };
    let english = lines(made(), Register::LV2, "en").join(" ");
    assert!(english.contains("Fischer esterification"), "{english}");
    assert!(english.contains("ethyl acetate"), "{english}");
    let german = lines(made(), Register::LV2, "de").join(" ");
    assert!(german.contains("Fischer-Veresterung"), "{german}");
    assert!(!german.contains("ethyl_acetate"), "{german}");
}
