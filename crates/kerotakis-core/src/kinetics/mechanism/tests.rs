
use super::*;
use crate::kinetics::advance_network;
use crate::units::{Liters, Moles};
use crate::vessel::{Headspace, Vessel, VesselId};

const HYDROGEN: &str = r#"
description: minimal hydrogen oxidation
units: {length: cm, quantity: mol, activation-energy: cal/mol}
phases:
- name: gas
  thermo: ideal-gas
  species: [H2, O2, H2O]
species:
- name: H2
  composition: {H: 2}
- name: O2
  composition: {O: 2}
- name: H2O
  composition: {H: 2, O: 1}
reactions:
- equation: 2 H2 + O2 => 2 H2O
  rate-constant: {A: 1.0e12, b: 0.5, Ea: 10.0 kcal/mol}
"#;

#[test]
fn parses_validates_and_lowers_elementary_mechanism() {
    let parsed = parse_yaml(HYDROGEN).unwrap();
    assert_eq!(parsed.summary().species, 3);
    assert_eq!(parsed.summary().reactions, 1);
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    assert_eq!(network.id, "minimal hydrogen oxidation");
    assert_eq!(network.reactions[0].stoichiometry.len(), 3);
    assert_eq!(network.reactions[0].forward.orders.len(), 2);
    assert_eq!(
        network.reactions[0].forward.arrhenius.temperature_exponent,
        0.5
    );
    assert_eq!(
        network.reactions[0].forward.arrhenius.activation_energy,
        41_840.0
    );
    // mol/cm³ -> mol/L. A third-order rate constant carries C^-2.
    assert_eq!(
        network.reactions[0].forward.arrhenius.pre_exponential,
        1.0e6
    );
}

#[test]
fn default_kmol_per_cubic_metre_matches_moles_per_litre() {
    let text = HYDROGEN.replace(
        "units: {length: cm, quantity: mol, activation-energy: cal/mol}",
        "units: {activation-energy: J/kmol}",
    );
    let text = text.replace("10.0 kcal/mol", "41840000");
    let parsed = parse_yaml(&text).unwrap();
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    assert_eq!(
        network.reactions[0].forward.arrhenius.pre_exponential,
        1.0e12
    );
    assert_eq!(
        network.reactions[0].forward.arrhenius.activation_energy,
        41_840.0
    );
}

#[test]
fn rejects_unbalanced_unknown_and_uncharacterised_reversible_reactions() {
    let unbalanced = HYDROGEN.replace("2 H2O", "H2O");
    assert!(matches!(
        parse_yaml(&unbalanced),
        Err(MechanismError::ElementImbalance { .. })
    ));
    let unknown = HYDROGEN.replace("2 H2O", "2 OH");
    assert!(matches!(
        parse_yaml(&unknown),
        Err(MechanismError::UnknownReactionSpecies { .. })
    ));
    let reversible = HYDROGEN.replace("=>", "<=>");
    let error = parse_yaml(&reversible).unwrap_err().to_string();
    assert!(error.contains("missing NASA7 thermochemistry"), "{error}");
}

const REVERSIBLE: &str = r#"
description: reversible isomerisation
phases:
- name: gas
  thermo: ideal-gas
  species: [A, B]
species:
- name: A
  composition: {X: 1}
  thermo:
    model: NASA7
    temperature-ranges: [200.0, 1000.0, 3000.0]
    data:
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
- name: B
  composition: {X: 1}
  thermo:
    model: NASA7
    reference-pressure: 1 atm
    temperature-ranges: [200.0, 1000.0, 3000.0]
    data:
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.3862943611198906]
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.3862943611198906]
reactions:
- equation: A <=> B
  rate-constant: {A: 1.0, b: 0, Ea: 0}
"#;

#[test]
fn nasa7_reversible_rate_obeys_detailed_balance() {
    let parsed = parse_yaml(REVERSIBLE).unwrap();
    assert!(parsed.summary().reaction_details[0].reversible);
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let reaction = &network.reactions[0];
    assert_eq!(reaction.validity.temperature_k.unwrap().min, 200.0);
    assert_eq!(reaction.validity.temperature_k.unwrap().max, 3000.0);
    assert!(
        (reaction
            .equilibrium
            .unwrap()
            .concentration_equilibrium_constant(500.0)
            - 4.0)
            .abs()
            < 1e-12
    );

    let mut vessel = sealed_gas(&[("A", 0.5), ("B", 0.5)]);
    vessel.temperature = crate::Kelvin(500.0);
    vessel.refresh_pressure();
    assert!((reaction.rate_now(&vessel) - 0.375).abs() < 1e-12);

    let equilibrium = sealed_gas(&[("A", 0.2), ("B", 0.8)]);
    assert!(reaction.rate_now(&equilibrium).abs() < 1e-12);

    let mut evolving = sealed_gas(&[("A", 1.0)]);
    evolving.temperature = crate::Kelvin(500.0);
    evolving.refresh_pressure();
    advance_network(&mut evolving, 20.0, &network).unwrap();
    let a = evolving.moles_of(&crate::SpeciesId::new("A")).0;
    let b = evolving.moles_of(&crate::SpeciesId::new("B")).0;
    assert!((a - 0.2).abs() < 1e-6, "{a}");
    assert!((b - 0.8).abs() < 1e-6, "{b}");

    let mut outside_validity = sealed_gas(&[("A", 1.0)]);
    outside_validity.temperature = crate::Kelvin(100.0);
    outside_validity.refresh_pressure();
    assert!(advance_network(&mut outside_validity, 20.0, &network)
        .unwrap()
        .is_empty());
    assert_eq!(
        outside_validity.moles_of(&crate::SpeciesId::new("A")).0,
        1.0
    );
}

#[test]
fn nasa7_schema_errors_name_the_species() {
    let malformed = REVERSIBLE.replace(
        "temperature-ranges: [200.0, 1000.0, 3000.0]",
        "temperature-ranges: [3000.0, 1000.0, 200.0]",
    );
    let error = parse_yaml(&malformed).unwrap_err().to_string();
    assert!(error.contains("species 'A'"), "{error}");
    assert!(error.contains("temperature ranges"), "{error}");
}

#[test]
fn modified_arrhenius_temperature_exponent_is_executed() {
    let law = RateLaw {
        pre_exponential: 2.0,
        temperature_exponent: 0.5,
        activation_energy: 0.0,
    };
    assert!((law.rate_constant(400.0) - 40.0).abs() < 1e-12);
}

const COLLIDER_SPECIES: &str = r#"
description: collider tests
phases:
- name: gas
  thermo: ideal-gas
  species: [H, O, O2, HO2, AR]
species:
- name: H
  composition: {H: 1}
- name: O
  composition: {O: 1}
- name: O2
  composition: {O: 2}
- name: HO2
  composition: {H: 1, O: 2}
- name: AR
  composition: {Ar: 1}
"#;

fn sealed_gas(contents: &[(&str, f64)]) -> Vessel {
    let mut vessel = Vessel::new(VesselId(0), "reactor");
    vessel.headspace = Headspace::Sealed {
        volume: Liters(1.0),
    };
    for (species, moles) in contents {
        vessel.deposit(crate::SpeciesId::new(species), Moles(*moles), Phase::Gas);
    }
    vessel.refresh_pressure();
    vessel
}

const PLOG: &str = r#"
description: pressure grid
units: {pressure: atm, activation-energy: J/mol}
phases:
- name: gas
  thermo: ideal-gas
  species: [A, B]
species:
- name: A
  composition: {X: 1}
- name: B
  composition: {X: 1}
reactions:
- equation: A => B
  type: pressure-dependent-Arrhenius
  rate-constants:
  - {P: 1, A: 1, b: 0, Ea: 0}
  - {P: 1, A: 3, b: 0, Ea: 0}
  - {P: 100, A: 400, b: 0, Ea: 0}
"#;

fn sealed_gas_at_pressure(species: &str, pressure_pa: f64) -> Vessel {
    let temperature_k = 300.0;
    let concentration = pressure_pa / (8_314.462_618 * temperature_k);
    let mut vessel = sealed_gas(&[(species, concentration)]);
    vessel.temperature = crate::Kelvin(temperature_k);
    vessel.refresh_pressure();
    vessel
}

#[test]
fn plog_sums_duplicate_pressures_interpolates_logs_and_executes_implicitly() {
    let parsed = parse_yaml(PLOG).unwrap();
    let summary = parsed.summary();
    assert_eq!(
        summary.reaction_details[0].rate_model,
        "pressure_dependent_arrhenius"
    );
    assert_eq!(
        summary.reaction_details[0].pressure_points_pa,
        vec![101_325.0, 10_132_500.0]
    );
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let reaction = &network.reactions[0];

    for (pressure_pa, expected_k) in [
        (10_132.5, 4.0),
        (101_325.0, 4.0),
        (1_013_250.0, 40.0),
        (10_132_500.0, 400.0),
        (101_325_000.0, 400.0),
    ] {
        let vessel = sealed_gas_at_pressure("A", pressure_pa);
        let concentration = pressure_pa / (8_314.462_618 * 300.0);
        let actual_k = reaction.rate_now(&vessel) / concentration;
        assert!((actual_k - expected_k).abs() < 1e-10, "{actual_k}");
    }

    let mut vessel = sealed_gas_at_pressure("A", 1_013_250.0);
    let initial = vessel.moles_of(&crate::SpeciesId::new("A")).0;
    advance_network(&mut vessel, 0.01, &network).unwrap();
    let remaining = vessel.moles_of(&crate::SpeciesId::new("A")).0;
    assert!((remaining - initial * (-0.4f64).exp()).abs() < 1e-6);
}

#[test]
fn plog_rejects_missing_or_degenerate_pressure_grids() {
    let missing = PLOG.replace(
            "  - {P: 1, A: 1, b: 0, Ea: 0}\n  - {P: 1, A: 3, b: 0, Ea: 0}\n  - {P: 100, A: 400, b: 0, Ea: 0}",
            "  - {P: 1, A: 1, b: 0, Ea: 0}",
        );
    let error = parse_yaml(&missing).unwrap_err().to_string();
    assert!(
        error.contains("two distinct interpolation pressures"),
        "{error}"
    );

    let invalid = PLOG.replace("P: 100", "P: 0");
    let error = parse_yaml(&invalid).unwrap_err().to_string();
    assert!(
        error.contains("pressure must be finite and positive"),
        "{error}"
    );
}

#[test]
fn three_body_efficiencies_change_the_effective_collider_concentration() {
    let yaml = format!(
            "{COLLIDER_SPECIES}\nreactions:\n- equation: 2 O + M => O2 + M\n  type: three-body\n  rate-constant: {{A: 10.0, b: 0, Ea: 0}}\n  efficiencies: {{AR: 0.5}}\n"
        );
    let parsed = parse_yaml(&yaml).unwrap();
    assert_eq!(
        parsed.summary().reaction_details[0].rate_model,
        "three_body"
    );
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let vessel = sealed_gas(&[("O", 0.2), ("AR", 0.8)]);
    // [M]eff = [O] + 0.5[Ar] = 0.6 mol/L.
    let rate = network.reactions[0].rate_now(&vessel);
    assert!((rate - 10.0 * 0.2f64.powi(2) * 0.6).abs() < 1e-12, "{rate}");
}

#[test]
fn lindemann_and_troe_match_their_closed_form_rates() {
    let base = format!(
            "{COLLIDER_SPECIES}\nreactions:\n- equation: H + O2 (+M) => HO2 (+M)\n  type: falloff\n  high-P-rate-constant: {{A: 100.0, b: 0, Ea: 0}}\n  low-P-rate-constant: {{A: 1000.0, b: 0, Ea: 0}}\n"
        );
    let parsed = parse_yaml(&base).unwrap();
    assert_eq!(parsed.summary().reaction_details[0].rate_model, "lindemann");
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let vessel = sealed_gas(&[("H", 0.01), ("O2", 0.02), ("AR", 0.97)]);
    // Pr = k0[M]/kinf = 10 and k = kinf Pr/(1+Pr).
    let expected = (100.0 * 10.0 / 11.0) * 0.01 * 0.02;
    let lindemann = network.reactions[0].rate_now(&vessel);
    assert!((lindemann - expected).abs() < 1e-12, "{lindemann}");

    let troe_yaml = format!("{base}  Troe: {{A: 0.5, T3: 1000.0, T1: 10000.0, T2: 5000.0}}\n");
    let troe_parsed = parse_yaml(&troe_yaml).unwrap();
    assert_eq!(troe_parsed.summary().reaction_details[0].rate_model, "troe");
    let troe_arena = MechanismArena::default();
    let troe_network = troe_parsed.compile_in(&troe_arena);
    let broadened = troe_network.reactions[0].rate_now(&vessel);
    let parameters = Troe {
        a: 0.5,
        t3: 1000.0,
        t1: 10000.0,
        t2: Some(5000.0),
    };
    let expected_broadened = expected * parameters.broadening(298.15, 10.0);
    assert!(
        (broadened - expected_broadened).abs() < 1e-12,
        "{broadened}"
    );
    assert!(broadened < lindemann);
}

#[test]
fn parsed_gas_network_advances_in_a_finite_headspace() {
    let yaml = r#"
description: gas integration
phases:
- name: gas
  thermo: ideal-gas
  species: [H2, H]
species:
- name: H2
  composition: {H: 2}
- name: H
  composition: {H: 1}
reactions:
- equation: H2 => 2 H
  rate-constant: {A: 1.0, b: 0, Ea: 0}
"#;
    let parsed = parse_yaml(yaml).unwrap();
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let mut vessel = sealed_gas(&[("H2", 1.0)]);
    let initial_pressure = vessel.pressure.0;
    let extents = advance_network(&mut vessel, 0.1, &network).unwrap();
    assert!(!extents.is_empty());
    assert!(vessel.moles_of(&crate::SpeciesId::new("H2")).0 < 1.0);
    assert!(vessel.moles_of(&crate::SpeciesId::new("H")).0 > 0.0);
    assert!(vessel.pressure.0 > initial_pressure);
}

/// [`REVERSIBLE`]'s two-species thermochemistry — A and B are isomers, and
/// B carries an entropy constant of ln 4, so Kc is exactly 4 at every
/// temperature — plus an inert argon collider, so a third-body factor can
/// be made distinguishable from 1.
const REVERSIBLE_COLLIDER: &str = r#"
description: reversible isomerisation with a collider
phases:
- name: gas
  thermo: ideal-gas
  species: [A, B, AR]
species:
- name: A
  composition: {X: 1}
  thermo:
    model: NASA7
    temperature-ranges: [200.0, 1000.0, 3000.0]
    data:
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
- name: B
  composition: {X: 1}
  thermo:
    model: NASA7
    temperature-ranges: [200.0, 1000.0, 3000.0]
    data:
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.3862943611198906]
    - [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.3862943611198906]
- name: AR
  composition: {Ar: 1}
"#;

/// BRD-040 §4 item 1. The collider concentration multiplies the reverse
/// direction as well as the forward one; applying it to only one of them
/// would move the equilibrium the thermochemistry fixes.
#[test]
fn reversible_three_body_applies_the_collider_to_both_directions() {
    let yaml = format!(
            "{REVERSIBLE_COLLIDER}reactions:\n- equation: A + M <=> B + M\n  type: three-body\n  rate-constant: {{A: 1.0, b: 0, Ea: 0}}\n  efficiencies: {{AR: 0.5}}\n"
        );
    let parsed = parse_yaml(&yaml).unwrap();
    let detail = &parsed.summary().reaction_details[0];
    assert!(detail.reversible);
    assert_eq!(detail.rate_model, "three_body");
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let reaction = &network.reactions[0];
    // `M` cancels between the sides, so it must not appear in the
    // stoichiometry the equilibrium constant is built from.
    assert_eq!(reaction.stoichiometry.len(), 2);
    assert!(
        (reaction
            .equilibrium
            .unwrap()
            .concentration_equilibrium_constant(500.0)
            - 4.0)
            .abs()
            < 1e-12
    );

    // [M]eff = [A] + [B] + 0.5[Ar] = 1.5 mol/L.
    let mut vessel = sealed_gas(&[("A", 0.5), ("B", 0.5), ("AR", 1.0)]);
    vessel.temperature = crate::Kelvin(500.0);
    vessel.refresh_pressure();
    let rates = reaction.rates_now(&vessel);
    assert!((rates.forward - 1.5 * 0.5).abs() < 1e-12, "{rates:?}");
    assert!((rates.reverse - 1.5 * 0.5 / 4.0).abs() < 1e-12, "{rates:?}");
    assert!((rates.net - 0.5625).abs() < 1e-12, "{rates:?}");

    // Detailed balance, and the property a one-sided collider factor
    // breaks: at [B]/[A] = Kc the net rate is zero for every bath-gas
    // loading, because the same factor divides out.
    for argon in [0.5, 1.0, 10.0] {
        let equilibrium = sealed_gas(&[("A", 0.2), ("B", 0.8), ("AR", argon)]);
        let net = reaction.rate_now(&equilibrium);
        assert!(net.abs() < 1e-12, "argon {argon}: {net}");
    }
}

/// BRD-040 §4 item 2. The Troe broadening factor multiplies both
/// directions, so the forward/reverse ratio stays exactly Kc·[A]/[B]
/// however far into falloff the reaction is.
#[test]
fn reversible_falloff_broadens_both_directions() {
    let yaml = format!(
            "{REVERSIBLE_COLLIDER}reactions:\n- equation: A (+M) <=> B (+M)\n  type: falloff\n  high-P-rate-constant: {{A: 100.0, b: 0, Ea: 0}}\n  low-P-rate-constant: {{A: 1000.0, b: 0, Ea: 0}}\n  Troe: {{A: 0.5, T3: 1000.0, T1: 10000.0, T2: 5000.0}}\n"
        );
    let parsed = parse_yaml(&yaml).unwrap();
    let detail = &parsed.summary().reaction_details[0];
    assert!(detail.reversible);
    assert_eq!(detail.rate_model, "troe");
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let reaction = &network.reactions[0];

    // [M] = [A] + [B] = 1 mol/L, so Pr = k0[M]/kinf = 10 and the
    // Lindemann limit is kinf·Pr/(1+Pr), broadened by Troe's F.
    let vessel = sealed_gas(&[("A", 0.5), ("B", 0.5)]);
    let parameters = Troe {
        a: 0.5,
        t3: 1000.0,
        t1: 10000.0,
        t2: Some(5000.0),
    };
    let k = (100.0 * 10.0 / 11.0) * parameters.broadening(vessel.temperature.0, 10.0);
    let rates = reaction.rates_now(&vessel);
    assert!((rates.forward - k * 0.5).abs() < 1e-9, "{rates:?}");
    assert!((rates.reverse - k * 0.5 / 4.0).abs() < 1e-9, "{rates:?}");
    assert!(
        (rates.forward / rates.reverse - 4.0).abs() < 1e-9,
        "{rates:?}"
    );

    let equilibrium = sealed_gas(&[("A", 0.2), ("B", 0.8)]);
    assert!(reaction.rate_now(&equilibrium).abs() < 1e-12);
}

/// A reversible P-log reaction interpolates first and applies detailed
/// balance to the interpolated constant, so the ratio of the directions
/// is Kc·[A]/[B] at whatever pressure the vessel happens to hold.
#[test]
fn reversible_plog_applies_detailed_balance_to_the_interpolated_constant() {
    let yaml = format!(
            "{REVERSIBLE_COLLIDER}reactions:\n- equation: A <=> B\n  type: pressure-dependent-Arrhenius\n  rate-constants:\n  - {{P: 0.5 atm, A: 1.0, b: 0, Ea: 0}}\n  - {{P: 2.0 atm, A: 100.0, b: 0, Ea: 0}}\n"
        );
    let parsed = parse_yaml(&yaml).unwrap();
    assert!(parsed.summary().reaction_details[0].reversible);
    let arena = MechanismArena::default();
    let network = parsed.compile_in(&arena);
    let reaction = &network.reactions[0];

    let vessel = sealed_gas(&[("A", 0.5), ("B", 0.5)]);
    let rates = reaction.rates_now(&vessel);
    assert!(rates.forward > 0.0, "{rates:?}");
    assert!(
        (rates.forward / rates.reverse - 4.0).abs() < 1e-9,
        "{rates:?}"
    );

    let equilibrium = sealed_gas(&[("A", 0.2), ("B", 0.8)]);
    assert!(reaction.rate_now(&equilibrium).abs() < 1e-12);
}

/// The `units:` block is the conversion trap, because `A` scales by one
/// concentration unit per order ABOVE the first and the low-pressure limb
/// of a falloff reaction is one order higher than its high-pressure limb.
/// A bimolecular `A` in cm³·mol⁻¹·s⁻¹ is 10⁻⁶ m³·mol⁻¹·s⁻¹, which is
/// 10⁻³ L·mol⁻¹·s⁻¹ in the litre-based unit the engine evaluates in; the
/// termolecular low-pressure `A` takes that factor twice.
#[test]
fn unit_blocks_scale_a_by_reaction_order_and_ea_by_the_calorie() {
    // (units block, one declared concentration unit in mol/L, Ea scale)
    let cases: [(&str, f64, f64); 4] = [
        (
            "units: {length: cm, quantity: mol, activation-energy: cal/mol}\n",
            1.0e3,
            4.184,
        ),
        (
            "units: {length: m, quantity: kmol, activation-energy: J/mol}\n",
            1.0,
            1.0,
        ),
        (
            "units: {length: m, quantity: mol, activation-energy: J/mol}\n",
            1.0e-3,
            1.0,
        ),
        // No `activation-energy` key: Cantera derives it from `energy`
        // over `quantity`, so cal over mol is cal/mol.
        (
            "units: {length: cm, quantity: mol, energy: cal}\n",
            1.0e3,
            4.184,
        ),
    ];
    for (block, concentration, ea_scale) in cases {
        let yaml = format!(
                "{COLLIDER_SPECIES}{block}reactions:\n- equation: H + O2 (+M) => HO2 (+M)\n  type: falloff\n  high-P-rate-constant: {{A: 1.0e12, b: 0, Ea: 1000.0}}\n  low-P-rate-constant: {{A: 1.0e18, b: 0, Ea: 1000.0}}\n"
            );
        let parsed = parse_yaml(&yaml).unwrap_or_else(|error| panic!("{block}: {error}"));
        let detail = &parsed.summary().reaction_details[0];
        // The high-pressure limb is second order: one concentration unit.
        let high = 1.0e12 / concentration;
        // The low-pressure limb is third order: two of them.
        let low = 1.0e18 / (concentration * concentration);
        assert!(
            (detail.pre_exponential / high - 1.0).abs() < 1e-9,
            "{block}: A {} vs {high}",
            detail.pre_exponential
        );
        let declared_low = detail
            .low_pressure_pre_exponential
            .expect("a falloff reaction reports its low-pressure limb");
        assert!(
            (declared_low / low - 1.0).abs() < 1e-9,
            "{block}: low-P A {declared_low} vs {low}"
        );
        assert!(
            (detail.activation_energy_j_per_mol / (1000.0 * ea_scale) - 1.0).abs() < 1e-9,
            "{block}: Ea {}",
            detail.activation_energy_j_per_mol
        );
    }
}

#[test]
fn pressure_dependent_schema_errors_are_explicit() {
    let missing_marker = format!(
            "{COLLIDER_SPECIES}\nreactions:\n- equation: 2 O => O2\n  type: three-body\n  rate-constant: {{A: 1.0, b: 0, Ea: 0}}\n"
        );
    let error = parse_yaml(&missing_marker).unwrap_err().to_string();
    assert!(error.contains("missing M or (+M)"), "{error}");

    let unknown_efficiency = format!(
            "{COLLIDER_SPECIES}\nreactions:\n- equation: 2 O + M => O2 + M\n  type: three-body\n  rate-constant: {{A: 1.0, b: 0, Ea: 0}}\n  efficiencies: {{NOPE: 2.0}}\n"
        );
    assert!(matches!(
        parse_yaml(&unknown_efficiency),
        Err(MechanismError::UnknownReactionSpecies { .. })
    ));
}
