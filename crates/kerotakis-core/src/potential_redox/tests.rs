//! Unit tests for `crate::potential_redox`.

use super::*;

fn route(o: &str, r: &str) -> &'static Route {
    ROUTES
        .iter()
        .find(|x| x.oxidant == o && x.reductant == r)
        .unwrap()
}

fn formula(key: &str) -> crate::stoich::Formula {
    let text = if key == "water" {
        "H2O"
    } else {
        crate::species::lookup_key(key)
            .map(|d| d.formula)
            .unwrap_or(key)
    };
    crate::stoich::parse_formula(text).unwrap()
}

#[test]
fn every_route_closes_atoms_and_charge() {
    for r in ROUTES {
        let (ox, red) = pair(r);
        let (k, red_n, h, w) = per_oxidant(ox, red);
        let mut el: std::collections::BTreeMap<String, f64> = Default::default();
        let mut q = 0.0;
        let mut add = |key: &str, n: f64| {
            let f = formula(key);
            for (e, c) in f.counts {
                *el.entry(e).or_default() += n * c;
            }
            q += n * f.charge;
        };
        if let Some((ion, _)) = ox.binds {
            assert_eq!(ion, red.reduced, "{}", equation(r));
        }
        add(ox.oxidised, -1.0);
        add(red.reduced, -red_n - bound(ox, red));
        add("H+", -h);
        add(ox.reduced, ox.reduced_per_oxidised);
        add(red.oxidised, k);
        add("water", w);
        assert!(q.abs() < 1e-9, "{}: charge {q}", equation(r));
        assert!(
            el.values().all(|v| v.abs() < 1e-9),
            "{}: {el:?}",
            equation(r)
        );
        // Not every route is downhill at standard state: MnO₂ and
        // dichromate make chlorine only from concentrated acid, which is
        // what the Nernst crossing decides.
    }
}

#[test]
fn nitrogen_potentials_are_the_free_energies_of_the_decomposition() {
    use crate::nitrogen_oxides::{NBS_NO2_ION, NBS_NO3_ION, NBS_NO_G, NBS_WATER_L};
    let faraday = 96.485_33;
    let nitrous = -(NBS_NO_G.0 + NBS_WATER_L.0 - NBS_NO2_ION.0) / faraday;
    let nitrate = -(NBS_NO2_ION.0 + NBS_WATER_L.0 - NBS_NO3_ION.0) / (2.0 * faraday);
    assert!((nitrous - E0_NO2_NO).abs() < 1e-4, "{nitrous}");
    assert!((nitrate - E0_NO3_NO2).abs() < 1e-4, "{nitrate}");
}

#[test]
fn equations_read_like_the_textbook() {
    assert_eq!(
        equation(route("MnO2/Mn+2", "Cl2/Cl-")),
        "MnO₂ + 4 H⁺ + 2 Cl⁻ → Mn²⁺ + Cl₂↑ + 2 H₂O"
    );
    assert_eq!(
        equation(route("MnO4-/Mn+2", "Cl2/Cl-")),
        "2 MnO₄⁻ + 16 H⁺ + 10 Cl⁻ → 2 Mn²⁺ + 5 Cl₂↑ + 8 H₂O"
    );
    assert_eq!(
        equation(route("Cl2/Cl-", "Fe+3/Fe+2")),
        "Cl₂ + 2 Fe²⁺ → 2 Fe³⁺ + 2 Cl⁻"
    );
    assert_eq!(
        equation(route("Cl2/Cl-", "I2/I-")),
        "Cl₂ + 2 I⁻ → I₂ + 2 Cl⁻"
    );
    assert_eq!(
        equation(route("Cl2/Cl-", "Br2/Br-")),
        "Cl₂ + 2 Br⁻ → Br₂ + 2 Cl⁻"
    );
    assert_eq!(
        equation(route("Cr2O7-2/Cr+3", "Fe+3/Fe+2")),
        "Cr₂O₇²⁻ + 14 H⁺ + 6 Fe²⁺ → 2 Cr³⁺ + 6 Fe³⁺ + 7 H₂O"
    );
    assert_eq!(
        equation(route("HClO/Cl-", "Fe+3/Fe+2")),
        "HClO + H⁺ + 2 Fe²⁺ → 2 Fe³⁺ + Cl⁻ + H₂O"
    );
    assert_eq!(
        equation(route("MnO4-/Mn+2", "I2/I-")),
        "2 MnO₄⁻ + 16 H⁺ + 10 I⁻ → 2 Mn²⁺ + 5 I₂ + 8 H₂O"
    );
    assert_eq!(
        equation(route("IO3-/I2", "I2/I-")),
        "IO₃⁻ + 6 H⁺ + 5 I⁻ → 3 I₂ + 3 H₂O"
    );
    assert_eq!(
        equation(route("Cu+2/CuI", "I2/I-")),
        "2 Cu²⁺ + 4 I⁻ → 2 CuI + I₂"
    );
    assert_eq!(
        equation(route("Fe+3/Fe+2", "Fe+2/Fe")),
        "2 Fe³⁺ + Fe → 3 Fe²⁺"
    );
}

#[test]
fn covered_pairs_are_the_table_rows() {
    assert!(covers("Cl2", "I-"));
    assert!(covers("MnO4-", "I-"));
    assert!(covers("Cr2O7-2", "Fe+2"));
    assert!(!covers("MnO4-", "Fe+2"), "the aqueous engine owns it");
    assert!(!covers("I2", "Fe+2"));
    assert!(!covers("I2", "Cl-"));
    assert!(covers("H2O2", "Fe+2"));
    assert!(
        !covers("H2O2", "I-"),
        "the kinetic rate laws own peroxide/iodide"
    );
}

/// G-D7 (2026-12-02 sweep d28): 2 mmol H2O2 (booked as its shelf
/// liquid) in 50 mL of sulfuric acid with 2 mmol FeSO4 oxidises the
/// iron(II): H2O2 + 2 H+ + 2 Fe2+ -> 2 Fe3+ + 2 H2O, limited by Fe2+.
#[test]
fn acidified_peroxide_oxidises_iron_two() {
    assert_eq!(
        equation(route("H2O2/H2O", "Fe+3/Fe+2")),
        "H₂O₂ + 2 H⁺ + 2 Fe²⁺ → 2 Fe³⁺ + 2 H₂O"
    );
    let mut v = water_beaker(2.767);
    v.deposit(SpeciesId::new("Fe+2"), Moles(0.002), Phase::Aqueous);
    // Sulfuric acid as a solve leaves it: sulfate with its protons
    // carried by the charge imbalance (`unspent_acidity`).
    v.deposit(SpeciesId::new("SO4-2"), Moles(0.004), Phase::Aqueous);
    v.deposit(SpeciesId::new("H2O2"), Moles(0.002), Phase::Liquid);
    refresh_charge(&mut v);
    let mut events = Vec::new();
    assert!(fires_in(&v, Scope::Rest));
    assert!(apply_in(&mut v, &mut events, Scope::Rest));
    let fe3 = phase_moles(&v, "Fe+3", Phase::Aqueous);
    assert!((fe3 - 0.002).abs() < 1e-6, "Fe3+ = {fe3}");
    assert!(phase_moles(&v, "Fe+2", Phase::Aqueous) < 1e-6);
    let left = phase_moles(&v, "H2O2", Phase::Liquid) + phase_moles(&v, "H2O2", Phase::Aqueous);
    assert!(
        (left - 0.001).abs() < 1e-6,
        "half the peroxide spent: {left}"
    );
}

/// Without acid the iron ends as hydroxide, whatever the oxidant: two
/// irons to each peroxide or hypochlorite, and no proton is spent.
#[test]
fn iron_two_goes_to_the_hydroxide_without_acid() {
    assert_eq!(
        equation(route("H2O2/H2O", "Fe(OH)3/Fe(OH)2")),
        "H₂O₂ + 2 Fe(OH)₂ → 2 Fe(OH)₃"
    );
    assert_eq!(
        equation(route("ClO-/Cl-", "Fe(OH)3/Fe(OH)2")),
        "ClO⁻ + 2 Fe(OH)₂ + H₂O → 2 Fe(OH)₃ + Cl⁻"
    );
    assert_eq!(
        equation(route("HClO/Cl-", "Fe(OH)3/Fe+2")),
        "HClO + 2 Fe²⁺ + 5 H₂O → 2 Fe(OH)₃ + Cl⁻ + 5 H⁺"
    );
    for (oxidant, phase) in [("H2O2", Phase::Liquid), ("ClO-", Phase::Aqueous)] {
        for (given, made) in [(0.0005, 0.001), (0.002, 0.002)] {
            let mut v = water_beaker(2.767);
            v.deposit(SpeciesId::new("Fe(OH)2"), Moles(0.002), Phase::Solid);
            v.deposit(SpeciesId::new(oxidant), Moles(given), phase);
            refresh_charge(&mut v);
            let before = v.solute_charge;
            assert!(apply_in(&mut v, &mut Vec::new(), Scope::Rest));
            refresh_charge(&mut v);
            let brown = phase_moles(&v, "Fe(OH)3", Phase::Solid)
                + phase_moles(&v, "Fe(OH)3", Phase::Aqueous);
            assert!((brown - made).abs() < 1e-9, "{oxidant}: {brown}");
            assert!((v.solute_charge - before).abs() < 1e-12);
        }
    }
}

/// Only metal waits for the oxidant to reach its surface.
#[test]
fn a_precipitate_is_not_a_piece_of_metal() {
    assert!(attacks_metal("Cu") && attacks_metal("Fe"));
    assert!(!attacks_metal("Fe(OH)2"));
}

/// Negative: with no acid beyond room air the proton-consuming route
/// does not fire.
#[test]
fn peroxide_on_iron_needs_acid() {
    let mut v = water_beaker(2.767);
    v.deposit(SpeciesId::new("Fe+2"), Moles(0.002), Phase::Aqueous);
    v.deposit(SpeciesId::new("SO4-2"), Moles(0.002), Phase::Aqueous);
    v.deposit(SpeciesId::new("H2O2"), Moles(0.002), Phase::Liquid);
    refresh_charge(&mut v);
    assert_eq!(extent(&v, route("H2O2/H2O", "Fe+3/Fe+2")), 0.0);
}

fn water_beaker(water_mol: f64) -> Vessel {
    let mut v = Vessel::new(crate::VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(water_mol), Phase::Liquid);
    v
}

fn phase_moles(v: &Vessel, key: &str, phase: Phase) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

/// D7 (2026-12-01 sweep): 1 mmol Br2 displaced into 50 mL of water is
/// far below its 33.6 g/L solubility, so it is bromine WATER — aqueous,
/// and coloured by the cited Br2(aq) row — not a separate liquid layer.
#[test]
fn displaced_bromine_below_its_solubility_is_bromine_water() {
    let mut v = water_beaker(2.775); // ~50 mL
    v.deposit(SpeciesId::new("K+"), Moles(0.002), Phase::Aqueous);
    v.deposit(SpeciesId::new("Br-"), Moles(0.002), Phase::Aqueous);
    v.deposit(SpeciesId::new("Cl2"), Moles(0.001), Phase::Aqueous);
    refresh_charge(&mut v);
    let mut events = Vec::new();
    assert!(apply_in(&mut v, &mut events, Scope::ChlorineOxidant));
    let aq = phase_moles(&v, "Br2", Phase::Aqueous);
    assert!((aq - 0.001).abs() < 1e-6, "Br2(aq) = {aq}");
    assert!(phase_moles(&v, "Br2", Phase::Liquid) < 1e-12);
    let a = crate::solution_optics::absorbance(&v, crate::spectrum::BEAKER_PATH_CM);
    let c = crate::spectrum::transmitted_colour(&a);
    assert!(c.r > c.b, "bromine water is yellow-orange: {c:?}");
}

/// Negative: bromine beyond its solubility keeps the excess as its own
/// liquid layer, with exactly the saturated amount dissolved.
#[test]
fn bromine_past_its_solubility_separates_the_excess() {
    let mut v = water_beaker(2.775);
    let mut events = Vec::new();
    emit_product(&mut v, "Br2", 0.05, Phase::Liquid, &mut events);
    let room = crate::solve::aqueous_room(&water_beaker(2.775), &SpeciesId::new("Br2"));
    assert!(
        room > 0.008 && room < 0.013,
        "50 mL holds ~10.5 mmol Br2: {room}"
    );
    let aq = phase_moles(&v, "Br2", Phase::Aqueous);
    let liquid = phase_moles(&v, "Br2", Phase::Liquid);
    assert!((aq - room).abs() < 1e-12, "{aq} vs {room}");
    assert!((aq + liquid - 0.05).abs() < 1e-12, "bromine conserved");
    assert!(liquid > 0.03);
}

/// Negative: with no water, or for a product with no reviewed
/// solubility, the product keeps its own phase as before.
#[test]
fn no_water_or_no_solubility_row_keeps_the_product_phase() {
    let mut dry = Vessel::new(crate::VesselId(0), "beaker");
    let mut events = Vec::new();
    emit_product(&mut dry, "Br2", 0.001, Phase::Liquid, &mut events);
    assert_eq!(phase_moles(&dry, "Br2", Phase::Aqueous), 0.0);
    assert!((phase_moles(&dry, "Br2", Phase::Liquid) - 0.001).abs() < 1e-15);
    assert_eq!(
        crate::solve::aqueous_room(&water_beaker(2.775), &SpeciesId::new("no-such-species")),
        0.0
    );
}

/// Iodide's constant passes through its three measured points and stays at
/// the ends beyond them.
#[test]
fn iodide_constant_follows_its_measured_points() {
    for (ph, k) in [
        (5.0, 29.0),
        (7.0, 6.9),
        (10.0, 2.7),
        (2.0, 29.0),
        (13.0, 2.7),
    ] {
        assert!((iodide_k(ph) / k - 1.0).abs() < 0.01, "pH {ph}");
    }
}

/// The dioxide's potential closes the cycle of the two measured beside it.
#[test]
fn manganese_potentials_close_their_cycle() {
    let direct = 5.0 * E0_MNO4;
    assert!((3.0 * E0_MNO4_MNO2 + 2.0 * E0_MNO2 - direct).abs() < 1e-12);
    assert!((1.68..1.71).contains(&E0_MNO4_MNO2));
}

#[test]
fn a_route_without_acid_writes_hydroxide() {
    let route = ROUTES
        .iter()
        .find(|r| r.oxidant == "MnO4-/MnO2" && r.reductant == "I2/I-")
        .unwrap();
    assert_eq!(
        equation(route),
        "2 MnO₄⁻ + 6 I⁻ + 4 H₂O → 2 MnO₂ + 3 I₂ + 8 OH⁻"
    );
}

#[test]
fn neutral_permanganate_takes_thiosulfate_to_sulfate() {
    let route = route("MnO4-/MnO2", THIOSULFATE);
    assert_eq!(
        equation(route),
        "8 MnO₄⁻ + 3 S₂O₃²⁻ + H₂O → 8 MnO₂ + 6 SO₄²⁻ + 2 OH⁻"
    );
    // The line the rate comes from, against the measured iodide constant.
    let iodide = 10f64.powf(2.86 - 1.90 * 0.985);
    assert!((0.5..2.0).contains(&(iodide / iodide_k(7.0))));
}

#[test]
fn a_pair_without_a_route_in_this_medium_is_still_named() {
    let mut vessel = Vessel::new(crate::vessel::VesselId(1), "beaker");
    vessel.deposit(SpeciesId::new("water"), Moles(5.5), Phase::Liquid);
    assert!(covers_here(&vessel, "MnO4-", "S2O3-2"));
    assert!(covers_here(&vessel, "MnO4-", "NO2-"));
    assert!(!covers_here(&vessel, "MnO4-", "ascorbic_acid"));
    // Sulfuric acid as the bench holds it: its sulfate, and the charge.
    vessel.deposit(SpeciesId::new("SO4-2"), Moles(0.005), Phase::Aqueous);
    vessel.solute_charge = crate::displacement::solute_charge(&vessel);
    assert!(!covers_here(&vessel, "MnO4-", "S2O3-2"));
    assert!(covers_here(&vessel, "MnO4-", "NO2-"));
    assert!(covers_here(&vessel, "MnO4-", "ascorbic_acid"));
}
