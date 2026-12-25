//! Oxides that take up water: barium oxide to barium hydroxide, boron trioxide
//! to boric acid, sulfur trioxide to sulfuric acid.
//!
//! One rule. The partner is the registry's hydroxide or oxoacid whose formula is
//! the oxide plus whole waters, the amounts follow from the two formulas, and the
//! heat from the formation enthalpies. What the product then does in the water,
//! with its own heat, is the aqueous solver's.
//!
//! Only [`TAKES_WATER`] is data: which oxides do this on the bench within minutes.
//! Thermodynamics cannot tell them from corundum, whose hydroxide is as stable and
//! which lies in water for years. Quicklime and magnesia are not listed: the
//! aqueous solver has both the oxide and the hydroxide and answers for them.
//! Chromium(VI) oxide is not listed either: its acid exists only in solution, so
//! it dissolves as chromate and protons there.

use crate::ops::Event;
use crate::species::{self, Phase};
use crate::units::{Kelvin, Moles};
use crate::vessel::{ThermalMode, Vessel};
use crate::SpeciesId;
use std::collections::BTreeMap;

/// Oxides that water turns into hydroxide or acid within minutes: those of the
/// alkali metals and the heavier alkaline earths, and the anhydrides of acids and
/// of acid salts (a pyrosulfate is hydrogen sulfate less water).
pub const TAKES_WATER: &[&str] = &[
    "Li2O", "Na2O", "K2O", "SrO", "BaO", "B2O3", "P4O10", "SO3", "K2S2O7", "Na2S2O7",
];

/// `oxide + waters H2O -> products product`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hydration {
    pub oxide: &'static str,
    pub product: &'static str,
    pub waters: f64,
    pub products: f64,
    /// Reaction enthalpy at 25 °C, J per mole of oxide.
    pub enthalpy_j: f64,
}

fn atoms(key: &str) -> Option<BTreeMap<String, f64>> {
    let data = species::lookup_key(key)?;
    // A hydrate is its salt with water of crystallisation, not a partner; the
    // acids of sulfur and phosphorus are liquids.
    if data.formula.contains('·') || !matches!(data.standard_phase, Phase::Solid | Phase::Liquid) {
        return None;
    }
    let formula = crate::stoich::parse_formula(data.formula).ok()?;
    (formula.charge == 0.0).then_some(formula.counts)
}

/// How often `product` holds `oxide` and water, if it is made of just those.
fn made_of(oxide: &BTreeMap<String, f64>, product: &BTreeMap<String, f64>) -> Option<(f64, f64)> {
    let element = oxide.keys().find(|e| *e != "O")?;
    let products = oxide[element] / product.get(element)?;
    let waters = products * product.get("H")? / 2.0;
    let mut sum = oxide.clone();
    *sum.entry("H".into()).or_default() += 2.0 * waters;
    *sum.entry("O".into()).or_default() += waters;
    let same = sum.len() == product.len()
        && sum.iter().all(|(e, n)| {
            product
                .get(e)
                .is_some_and(|m| (m * products - n).abs() < 1e-9)
        });
    same.then_some((waters, products))
}

/// Every hydration, worked out once.
pub fn hydrations() -> &'static [Hydration] {
    static ALL: std::sync::OnceLock<Vec<Hydration>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        TAKES_WATER
            .iter()
            .filter_map(|oxide| hydration(oxide))
            .collect()
    })
}

fn hydration(oxide: &'static str) -> Option<Hydration> {
    let x = atoms(oxide)?;
    let own = |key: &str| crate::formation::enthalpy_kj(key, phase_of(key)?);
    let water = crate::formation::enthalpy_kj("water", Phase::Liquid)?;
    species::all_species()
        .into_iter()
        .map(|data| data.key)
        .filter(|key| *key != oxide)
        .filter_map(|product| {
            let (waters, products) = made_of(&x, &atoms(product)?)?;
            let heat = products * own(product)? - own(oxide)? - waters * water;
            Some(Hydration {
                oxide,
                product,
                waters,
                products,
                enthalpy_j: heat * 1000.0,
            })
        })
        // Metaboric acid takes one water, boric acid three: in water, the last.
        .max_by(|a, b| a.waters.total_cmp(&b.waters))
}

fn phase_of(key: &str) -> Option<Phase> {
    species::lookup_key(key).map(|data| data.standard_phase)
}

fn amount(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn extent(vessel: &Vessel, h: &Hydration) -> f64 {
    amount(vessel, h.oxide, Phase::Solid).min(amount(vessel, "water", Phase::Liquid) / h.waters)
}

pub fn fires(vessel: &Vessel) -> bool {
    hydrations()
        .iter()
        .any(|h| extent(vessel, h) > crate::OBSERVABLE_MOLES)
}

pub fn equation(h: &Hydration) -> String {
    let term = |n: f64, key: &str| {
        let name = crate::halogen_redox::pretty(key);
        if (n - 1.0).abs() < 1e-9 {
            name
        } else {
            format!("{} {name}", n.round() as i64)
        }
    };
    format!(
        "{} + {} → {}",
        term(1.0, h.oxide),
        term(h.waters, "water"),
        term(h.products, h.product)
    )
}

pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut moved = false;
    for h in hydrations() {
        let x = extent(vessel, h);
        if x <= crate::OBSERVABLE_MOLES {
            continue;
        }
        moved = true;
        let before = vessel.contents.clone();
        vessel.withdraw_phase(&SpeciesId::new(h.oxide), Moles(x), Phase::Solid);
        vessel.withdraw_phase(&SpeciesId::new("water"), Moles(x * h.waters), Phase::Liquid);
        vessel.deposit(
            SpeciesId::new(h.product),
            Moles(x * h.products),
            phase_of(h.product).unwrap_or(Phase::Solid),
        );
        // Its heat is charged here, so the step's balance starts from the product.
        if let Some(start) = vessel.step_start.as_mut() {
            start.rebase(&before, &vessel.contents);
        }
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: equation(h),
        });
        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && vessel.heat_capacity() > 0.0 {
            let from = vessel.temperature;
            let to = Kelvin(vessel.temperature_after(-h.enthalpy_j * x));
            if (to.0 - from.0).abs() > 1e-6 {
                vessel.temperature = to;
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from,
                    to,
                });
            }
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_listed_oxide_has_its_partner_and_heat() {
        let found: Vec<_> = hydrations()
            .iter()
            .map(|h| (equation(h), (h.enthalpy_j / 1000.0).round()))
            .collect();
        assert_eq!(found.len(), TAKES_WATER.len(), "{found:?}");
        // NBS formation enthalpies; the textbook value for barium oxide is
        // -105 kJ/mol, for sodium oxide -151 kJ/mol.
        for (equation, heat) in [
            ("BaO + H₂O → Ba(OH)₂", -105.0),
            ("Na₂O + H₂O → 2 NaOH", -151.0),
            ("Li₂O + H₂O → 2 LiOH", -86.0),
            ("B₂O₃ + 3 H₂O → 2 H₃BO₃", -58.0),
            ("SrO + H₂O → Sr(OH)₂", -81.0),
            ("K₂O + H₂O → 2 KOH", -202.0),
            ("SO₃ + H₂O → H₂SO₄", -74.0),
            ("P₄O₁₀ + 6 H₂O → 4 H₃PO₄", -369.0),
            ("K₂S₂O₇ + H₂O → 2 KHSO₄", -49.0),
            ("Na₂S₂O₇ + H₂O → 2 NaHSO₄", -40.0),
        ] {
            assert!(
                found
                    .iter()
                    .any(|(e, h)| e == equation && (h - heat).abs() <= 1.0),
                "{equation}: {found:?}"
            );
        }
    }

    #[test]
    fn it_stops_when_the_water_is_used_up() {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        vessel.deposit(SpeciesId::new("BaO"), Moles(0.2), Phase::Solid);
        assert!(!fires(&vessel));
        vessel.deposit(SpeciesId::new("water"), Moles(0.05), Phase::Liquid);
        assert!(apply(&mut vessel, &mut Vec::new()));
        assert!((amount(&vessel, "Ba(OH)2", Phase::Solid) - 0.05).abs() < 1e-12);
        assert!((amount(&vessel, "BaO", Phase::Solid) - 0.15).abs() < 1e-12);
        assert!(!fires(&vessel));
    }
}
