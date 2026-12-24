//! Reaction heats per declared EXTENT, from one rule.
//!
//! PR #850 found the peroxide decomposition releasing twice its heat: the
//! reference value, ~98.2 kJ per mole of H₂O₂, was multiplied by the
//! integrator's extent of `2 H₂O₂ → 2 H₂O + O₂`, and one extent consumes two
//! moles. The repair was correct and local. This module is the same repair
//! for every row that carries a reaction heat, so the convention cannot
//! diverge again:
//!
//! * a reference heat is always stated together with WHAT it is per — one
//!   extent of the written equation, or one mole of a named participant;
//! * the heat per extent is DERIVED as `reference × |coefficient|` of that
//!   participant in the equation the integrator actually advances, never
//!   retyped beside it;
//! * [`audit`] enumerates every heat-carrying row on the bench (curated
//!   kinetics, combustion fuels, shipped gas-mechanism packs) with its basis,
//!   coefficient and per-extent heat, and the kinetics registry is checked
//!   for heat-carrying rows that bypass this table.
//!
//! Sign: positive is heat RELEASED to the vessel (−ΔH).

use crate::kinetics::{self, KineticReaction};

/// What a reference reaction heat is stated per.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeatBasis {
    /// Per extent of the equation as written.
    PerExtent,
    /// Per mole of this participant consumed or produced.
    PerMoleOf(&'static str),
}

/// A reference heat attached to a curated kinetic reaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KineticHeat {
    pub reaction: &'static str,
    /// Heat released per [`HeatBasis`] unit, J.
    pub released_j: f64,
    pub basis: HeatBasis,
    pub source: &'static str,
}

/// Reference heats entered by hand. Every other curated kinetic reaction
/// takes its heat from [`crate::formation`]. A kinetic row with a reaction
/// heat anywhere else is a bypass.
pub const KINETIC_HEATS: &[KineticHeat] = &[KineticHeat {
    reaction: "peroxide-decomposition",
    released_j: 98_200.0,
    basis: HeatBasis::PerMoleOf("H2O2"),
    source: "Approximately 98.2 kJ released per mole of H2O2 consumed at 25 °C. \
                 NIST TN2126, Table 4-4(1), reports 98.48 ± 0.79 kJ/mol for liquid H2O2; \
                 solution mixing and temperature corrections remain absent (PR #850).",
}];

/// Reaction enthalpy per extent of the written equation at 298.15 K, J, by
/// Hess's law; `None` when any participant has no formation enthalpy here.
/// Negative is exothermic, the opposite sign of this module's `released_j`.
pub fn reaction_enthalpy_j(reaction: &KineticReaction<'_>) -> Option<f64> {
    reaction.stoichiometry.iter().try_fold(0.0, |sum, term| {
        let formation = crate::formation::enthalpy_kj(term.species, term.phase)?;
        Some(sum + term.coefficient * formation * 1000.0)
    })
}

/// `|coefficient|` of `species` in a stoichiometry, summed over its terms.
pub fn coefficient_of(reaction: &KineticReaction<'_>, species: &str) -> Option<f64> {
    let n: f64 = reaction
        .stoichiometry
        .iter()
        .filter(|t| t.species == species)
        .map(|t| t.coefficient)
        .sum();
    (n != 0.0).then_some(n.abs())
}

/// Heat released per extent of the written equation, J, for a reference
/// heat stated per `basis` of this reaction.
pub fn released_per_extent_j(
    reaction: &KineticReaction<'_>,
    released_j: f64,
    basis: HeatBasis,
) -> Option<f64> {
    match basis {
        HeatBasis::PerExtent => Some(released_j),
        HeatBasis::PerMoleOf(species) => Some(released_j * coefficient_of(reaction, species)?),
    }
}

/// The heat a curated kinetic reaction released over `extent`, J: a
/// reference heat of [`KINETIC_HEATS`] where one is entered, else Hess's law
/// over the written equation. `None` when a participant has no formation
/// enthalpy, so that the heat is reported as missing instead of as zero.
pub fn kinetic_heat_released_j(reaction: &KineticReaction<'_>, extent: f64) -> Option<f64> {
    let per_extent = match KINETIC_HEATS.iter().find(|row| row.reaction == reaction.id) {
        Some(row) => released_per_extent_j(reaction, row.released_j, row.basis)?,
        None => -reaction_enthalpy_j(reaction)?,
    };
    Some(per_extent * extent)
}

/// Heat released by burning `fuel_moles` of a curated fuel, J. The fuel's
/// coefficient in its own equation is one by construction (checked by
/// [`audit`]), so its reference per mole of fuel IS per extent.
pub fn fuel_heat_released_j(fuel: &crate::combustion::Fuel, fuel_moles: f64) -> f64 {
    fuel.heat_j_per_mol * fuel_moles
}

/// The leading coefficient of the FIRST reactant of a plain `a X + b Y -> ...`
/// equation (the fuel, in [`crate::combustion::FUELS`]).
fn first_reactant_coefficient(equation: &str) -> Option<f64> {
    let first = equation.split("->").next()?.split(" + ").next()?.trim();
    match first.split_once(' ') {
        Some((n, _)) => n.parse::<f64>().ok(),
        None => Some(1.0),
    }
}

/// One heat-carrying row on the bench.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatRow {
    /// `kinetics`, `combustion` or `gas-pack:<id>`.
    pub family: String,
    pub id: String,
    pub equation: String,
    /// What the reference heat is stated per.
    pub basis: String,
    /// `|coefficient|` of the basis participant (1 for per-extent).
    pub coefficient: f64,
    /// Reference heat released per basis unit, J.
    pub reference_j: f64,
    /// Derived heat released per extent of the written equation, J.
    pub per_extent_j: f64,
}

/// Every heat-carrying reaction row, with its basis and derived per-extent
/// heat. Rows whose basis cannot be resolved against their own equation are
/// returned with a NaN per-extent heat, which the audit test rejects.
pub fn audit() -> Vec<HeatRow> {
    let mut rows = Vec::new();
    for reaction in kinetics::REGISTRY {
        let by_hand = KINETIC_HEATS.iter().find(|row| row.reaction == reaction.id);
        let (basis, coefficient, reference_j) = match by_hand {
            Some(heat) => match heat.basis {
                HeatBasis::PerExtent => ("extent".to_string(), 1.0, heat.released_j),
                HeatBasis::PerMoleOf(s) => (
                    format!("mol {s}"),
                    coefficient_of(reaction, s).unwrap_or(f64::NAN),
                    heat.released_j,
                ),
            },
            None => match reaction_enthalpy_j(reaction) {
                Some(enthalpy) => ("extent".to_string(), 1.0, -enthalpy),
                None => continue,
            },
        };
        rows.push(HeatRow {
            family: "kinetics".to_string(),
            id: reaction.id.to_string(),
            equation: reaction.equation.to_string(),
            basis,
            coefficient,
            reference_j,
            per_extent_j: reference_j * coefficient,
        });
    }
    for fuel in crate::combustion::FUELS {
        let coefficient = first_reactant_coefficient(fuel.equation).unwrap_or(f64::NAN);
        rows.push(HeatRow {
            family: "combustion".to_string(),
            id: fuel.species.to_string(),
            equation: fuel.equation.to_string(),
            basis: format!("mol {}", fuel.species),
            coefficient,
            reference_j: fuel.heat_j_per_mol,
            // The burn advances one extent per mole of fuel, so a fuel
            // written with any other coefficient would be mis-scaled.
            per_extent_j: if coefficient == 1.0 {
                fuel.heat_j_per_mol
            } else {
                f64::NAN
            },
        });
    }
    for pack in kinetics::packs::shipped() {
        for reaction in pack.network.reactions {
            let Some(dh) = pack.reaction_enthalpy_j_per_mol(reaction) else {
                continue;
            };
            rows.push(HeatRow {
                family: format!("gas-pack:{}", pack.id),
                id: reaction.id.to_string(),
                equation: reaction.equation.to_string(),
                basis: "extent".to_string(),
                coefficient: 1.0,
                reference_j: -dh,
                per_extent_j: -dh,
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PR #850, generalised: the peroxide heat per extent is derived from
    /// the coefficient the integrator advances, 2 × 98.2 kJ.
    #[test]
    fn peroxide_heat_is_per_mole_of_peroxide_not_per_extent() {
        let r = kinetics::lookup("peroxide-decomposition").expect("curated");
        let per_extent = released_per_extent_j(r, 98_200.0, HeatBasis::PerMoleOf("H2O2")).unwrap();
        assert!((per_extent - 196_400.0).abs() < 1e-6, "{per_extent}");
        // One extent consumes two moles; the heat follows the moles.
        let q = kinetic_heat_released_j(r, 0.005).unwrap();
        assert!((q - 0.01 * 98_200.0).abs() < 1e-6, "{q}");
    }

    /// Hess's law against numbers worked out by hand from the same tables:
    /// per mole of sugar, 6682.75 kJ and 3329.29 kJ released.
    #[test]
    fn formation_enthalpies_give_the_heat_of_the_written_equation() {
        for (id, sugar, expected_kj) in [
            ("permanganate-sucrose", "sucrose", 6682.75),
            ("permanganate-fructose", "fructose", 3329.29),
        ] {
            let r = kinetics::lookup(id).expect("curated");
            let moles = coefficient_of(r, sugar).unwrap();
            let per_mole = kinetic_heat_released_j(r, 1.0 / moles).unwrap() / 1000.0;
            assert!((per_mole - expected_kj).abs() < 0.01, "{id}: {per_mole}");
        }
    }

    /// Negative: a basis participant absent from the equation does not
    /// silently default to coefficient one.
    #[test]
    fn a_basis_species_not_in_the_equation_is_unresolved() {
        let r = kinetics::lookup("peroxide-decomposition").expect("curated");
        assert!(released_per_extent_j(r, 1.0, HeatBasis::PerMoleOf("NaCl")).is_none());
        assert_eq!(
            released_per_extent_j(r, 5.0, HeatBasis::PerExtent),
            Some(5.0)
        );
    }

    /// A row is priced from its own equation when every participant is known,
    /// and refuses the sum, instead of counting zero, when one is not.
    #[test]
    fn a_kinetic_row_is_priced_exactly_when_its_participants_are_known() {
        let unpriced: Vec<&str> = kinetics::REGISTRY
            .iter()
            .filter(|r| kinetic_heat_released_j(r, 1.0).is_none())
            .map(|r| r.id)
            .collect();
        // No formation enthalpy: melanin and its oxidation product, iron(II)
        // ferrocyanide, urea in water, and the alcohols with their oxidation
        // products, hydrogen chromate and manganese dioxide.
        assert_eq!(
            unpriced,
            [
                "peroxide-melanin-bleach",
                "iron-two-ferrocyanide-air-oxidation",
                "nitrous-acid-urea",
                "permanganate-ethanol",
                "permanganate-methanol",
                "hydrogen-chromate-methanol",
                "dichromate-methanol",
                "hydrogen-chromate-ethanol",
                "dichromate-ethanol",
                "hydrogen-chromate-propan-1-ol",
                "dichromate-propan-1-ol",
                "hydrogen-chromate-isopropanol",
                "dichromate-isopropanol",
            ]
        );
        // kJ per extent, worked out by hand from the tables.
        for (id, expected) in [
            ("zinc-acid-dissolution", 153.89),
            ("iron-acid-dissolution", 89.1),
            ("aluminium-acid-dissolution", 1062.0),
            ("iron-corrosion", 1648.4),
            ("thiosulfate-acid", -69.64),
            ("iodide-peroxide-clock", 247.51),
            ("ammonium-nitrite", 334.55),
        ] {
            let r = kinetics::lookup(id).expect("curated");
            let heat = kinetic_heat_released_j(r, 1.0).unwrap() / 1000.0;
            assert!((heat - expected).abs() < 0.01, "{id}: {heat}");
        }
    }

    /// The heat entered by hand for peroxide belongs to the neat liquid. The
    /// dissolved molecule gives 94.7 kJ/mol; the gap is kept visible here.
    #[test]
    fn the_hand_entered_peroxide_heat_differs_from_the_dissolved_one() {
        let r = kinetics::lookup("peroxide-decomposition").expect("curated");
        let derived = -reaction_enthalpy_j(r).unwrap() / 2000.0;
        assert!((derived - 94.66).abs() < 0.01, "{derived}");
        let entered = kinetic_heat_released_j(r, 0.5).unwrap() / 1000.0;
        assert!((entered / derived - 1.037).abs() < 0.001, "{entered}");
    }

    /// Every heat-carrying row resolves its basis against its own equation
    /// and states a finite per-extent heat.
    #[test]
    fn every_heat_row_is_per_declared_extent() {
        let rows = audit();
        assert!(rows.iter().any(|r| r.id == "peroxide-decomposition"));
        assert!(rows.iter().any(|r| r.family == "combustion"));
        for row in &rows {
            assert!(
                row.per_extent_j.is_finite() && row.coefficient.is_finite(),
                "{row:?}"
            );
            assert!(
                (row.per_extent_j - row.reference_j * row.coefficient).abs()
                    <= 1e-9 * row.reference_j.abs().max(1.0),
                "{row:?}"
            );
        }
        for kinetic in KINETIC_HEATS {
            assert!(
                kinetics::lookup(kinetic.reaction).is_some(),
                "{} is not a curated kinetic reaction",
                kinetic.reaction
            );
        }
    }
}
