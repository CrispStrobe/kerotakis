//! Unit tests for `crate::appearance`.

use super::*;
use crate::*;

fn vessel_with(items: &[(&str, f64, Phase)]) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    for (key, moles, phase) in items {
        v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
    }
    v
}

/// Sweep D, G-D2: a crucible of molten copper(I) oxide is a melt whose
/// colour this bench does not know, not a "colourless and clear" liquid.
#[test]
fn a_melt_of_a_solid_is_not_called_colourless() {
    let mut v = vessel_with(&[("Cu2O", 0.005, Phase::Liquid)]);
    v.temperature = Kelvin(1600.0);
    let a = observe(&v);
    assert!(a.words.contains("melt of"), "{}", a.words);
    assert!(!a.words.contains("colourless"), "{}", a.words);
    // Water beside it: the ordinary words stand.
    let w = vessel_with(&[("water", 2.0, Phase::Liquid)]);
    assert!(observe(&w).words.contains("colourless"));
}

/// D9 (2026-12-01 sweep): a dry crucible is called a crucible, in
/// every language; the beaker keeps its original clause.
#[test]
fn a_crucible_is_not_called_the_beaker() {
    let mut crucible = Vessel::new(VesselId(0), "crucible");
    crucible.deposit(SpeciesId::new("CuO"), Moles(0.01), Phase::Solid);
    let look = observe(&crucible);
    assert!(look.words.contains("in the crucible"), "{}", look.words);
    assert!(!look.words.contains("beaker"), "{}", look.words);
    let de = compose(&look.clauses, Locale::parse("de"));
    assert!(de.contains("Tiegel"), "{de}");
    let fr = compose(&look.clauses, Locale::parse("fr"));
    assert!(fr.contains("creuset"), "{fr}");

    let mut beaker = Vessel::new(VesselId(0), "beaker");
    beaker.deposit(SpeciesId::new("CuO"), Moles(0.01), Phase::Solid);
    assert!(observe(&beaker)
        .clauses
        .iter()
        .any(|c| c.key == "look.deposit-dry"));
    for (kind, _) in crate::vessel::VESSEL_KINDS {
        let v = Vessel::new(VesselId(0), *kind);
        let words = compose(&observe(&v).clauses, Locale::parse("de"));
        assert!(!words.contains("in the"), "{kind}: {words}");
    }
}

/// D9 (2026-12-01 sweep): a trace of gas is not bubbles; a visible
/// volume is.
#[test]
fn trace_gas_is_not_bubbles_but_a_visible_volume_is() {
    let looks = |o2: f64| {
        let v = vessel_with(&[("water", 2.775, Phase::Liquid), ("O2", o2, Phase::Gas)]);
        observe(&v).clauses.iter().any(|c| c.key == "look.bubbling")
    };
    assert!(!looks(2.1e-6), "2 µmol O2 (0.05 mL) is not bubbling");
    assert!(looks(1e-4), "0.1 mmol O2 (2.4 mL) is");
    assert!((gas_volume_ml(1.0, 273.15) - 22_413.97).abs() < 0.1);
}

/// Silver bromide is the cream halide precipitate; silver iodide, a
/// more saturated yellow, stays yellow (sweep S7).
#[test]
fn silver_bromide_is_cream_and_silver_iodide_yellow() {
    let agbr = species::lookup(&SpeciesId::new("AgBr"))
        .unwrap()
        .colour
        .unwrap();
    let agi = species::lookup(&SpeciesId::new("AgI"))
        .unwrap()
        .colour
        .unwrap();
    assert_eq!(colour_word(&agbr, true), "cream");
    assert_eq!(colour_word(&agi, true), "yellow");
    // A solution of the same tint is not called cream.
    assert_ne!(colour_word(&agbr, false), "cream");
}

/// Zinc oxide is drawn yellow hot and white cold (sweep S7).
#[test]
fn zinc_oxide_is_yellow_only_when_hot() {
    let mut v = vessel_with(&[("ZnO", 0.01, Phase::Solid)]);
    let cold = observe(&v);
    assert!(cold.words.contains("white"), "{}", cold.words);
    assert!(!cold.words.contains("yellow"), "{}", cold.words);
    v.temperature = Kelvin(1173.15);
    let hot = observe(&v);
    assert!(hot.words.contains("yellow"), "{}", hot.words);
    assert!(thermochromic_colour("ZnO", 1000.0).is_none());
    assert!(thermochromic_colour("CuO", 1173.15).is_none());
}

#[test]
fn water_is_colourless_and_clear() {
    let a = observe(&vessel_with(&[("water", 5.55, Phase::Liquid)]));
    assert!(a.words.contains("colourless"), "{}", a.words);
    assert!(a.words.contains("clear"), "{}", a.words);
    assert!(a.cloudiness < 0.01);
}

#[test]
fn copper_sulfate_solution_is_blue() {
    let a = observe(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("Cu+2", 0.05, Phase::Aqueous),
    ]));
    let c = a.liquid.expect("a colour");
    assert!(c.b > c.r, "blue channel dominates: {c:?}");
    assert!(a.words.contains("blue"), "{}", a.words);
}

#[test]
fn a_short_path_azure_copper_solution_is_not_blue_green() {
    let mut v = Vessel::new(VesselId(1), "tube");
    v.deposit(SpeciesId::new("water"), Moles(0.5534), Phase::Liquid);
    v.deposit(SpeciesId::new("Cu+2"), Moles(0.00313), Phase::Aqueous);
    v.deposit(SpeciesId::new("SO4-2"), Moles(0.00313), Phase::Aqueous);
    let a = observe(&v);
    assert_eq!(
        colour_word(&a.liquid.expect("a colour"), false),
        "blue",
        "{}",
        a.words
    );
}

#[test]
fn permanganate_is_visible_at_a_tiny_concentration() {
    // The point of the strength parameter: you can see permanganate at
    // a concentration where copper would be invisible.
    let faint = observe(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("MnO4-", 0.00001, Phase::Aqueous),
    ]));
    assert_ne!(colour_word(&faint.liquid.unwrap(), false), "colourless");

    let copper_same = observe(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("Cu+2", 0.00001, Phase::Aqueous),
    ]));
    assert_eq!(
        colour_word(&copper_same.liquid.unwrap(), false),
        "colourless"
    );
}

/// A plated metal is the most visible thing in the beaker and the
/// least cloudy.
///
/// Displaced copper grows on the surface it came out on, or settles as
/// a coherent sponge; it does not hang in the water. Counting every
/// solid as turbidity made a magnesium ribbon in copper sulfate report
/// a liquid "so cloudy you cannot see through it", which is the one
/// thing that beaker is not.
#[test]
fn a_plated_metal_does_not_cloud_the_liquid() {
    let a = observe(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("Cu", 0.01, Phase::Solid),
    ]));
    assert!(a.cloudiness < 0.01, "cloudiness {}", a.cloudiness);
    assert!(!a.words.contains("cloudy"), "{}", a.words);
    // Still seen, still named — it is the deposit, not a suspension.
    assert!(a.words.contains("copper"), "{}", a.words);
}

#[test]
fn a_black_suspension_is_not_a_white_cloud() {
    // Charred sugar in a little liquid (sweep E, G-E15): the cloud is
    // carbon, and carbon is black.
    let a = observe(&vessel_with(&[
        ("water", 0.1, Phase::Liquid),
        ("C", 0.1, Phase::Solid),
    ]));
    assert!(a.cloudiness > 0.6, "cloudiness {}", a.cloudiness);
    assert!(!a.words.contains("white"), "{}", a.words);
    assert!(a.words.contains("black"), "{}", a.words);
}

/// GUI-139: a cloud is the colour of the powder that makes it, whether or
/// not anything has settled it yet, and only a white powder makes a white
/// one.
#[test]
fn a_coloured_precipitate_is_not_a_white_cloud() {
    let word = |key: &str| {
        let v = vessel_with(&[("water", 5.55, Phase::Liquid), (key, 0.01, Phase::Solid)]);
        let a = observe(&v);
        assert!(a.cloudiness > 0.6, "{key}: cloudiness {}", a.cloudiness);
        seen_liquid_word(&v).unwrap_or_else(|| panic!("{key}: no colour in {}", a.words))
    };
    assert_eq!(word("PbI2"), "yellow");
    assert_eq!(word("AgCl"), "white");
    for key in ["Fe(OH)3", "Cu(OH)2", "Ni(OH)2"] {
        assert!(
            !["white", "colourless"].contains(&word(key).as_str()),
            "{key}"
        );
    }
}

#[test]
fn a_precipitate_makes_it_cloudy() {
    let a = observe(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("AgCl", 0.01, Phase::Solid),
    ]));
    assert!(a.cloudiness > 0.1, "cloudiness {}", a.cloudiness);
    assert!(a.words.contains("cloudy"), "{}", a.words);
    assert!(a.words.contains("silver chloride"), "{}", a.words);
}

#[test]
fn permanganate_goes_from_pink_to_purple_as_it_concentrates() {
    // The payoff of computing colour from a spectrum rather than
    // tinting: one substance, one ε(λ), and the *word* changes with
    // concentration exactly as it does in a beaker.
    let word_at = |c: f64| {
        let a = observe(&vessel_with(&[
            ("water", 55.5, Phase::Liquid),
            ("MnO4-", c, Phase::Aqueous),
        ]));
        colour_word(&a.liquid.expect("a colour"), false)
    };
    assert_eq!(word_at(1e-5), "pink", "dilute permanganate is pink");
    assert_eq!(
        word_at(1e-3),
        "purple",
        "concentrated permanganate is purple"
    );
}

#[test]
fn an_empty_beaker_says_so() {
    let a = observe(&Vessel::new(VesselId(0), "beaker"));
    assert!(a.words.contains("empty"));
}
