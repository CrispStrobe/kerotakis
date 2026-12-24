//! When the oxide skin of aluminium lets a dissolved oxidant at the metal.
//!
//! Aluminium stands far below copper, iron and tin, but foil in copper sulfate
//! stays foil: its oxide closes every scratch. A halide opens it, once the metal
//! is held above the pitting potential, and what holds it there is the oxidant:
//!
//! `E(oxidant) > E_pit = E0(halide) - (RT/F) ln [halide]`
//!
//! **Constants.** N. F. Jackson, Electrocomponent Science and Technology 2 (1975)
//! 33-44, table I and figure 5: pure aluminium at 25 C, chloride 0.1 to 1.7 M;
//! bromide and iodide at two concentrations, with the slope of chloride. Others
//! quoted there found -0.48 V (Kaesche, 1 M, the same from pH 2 to 11) and
//! -0.52 V (Broli and Holtan, 3 %) for chloride. The straight line holds from
//! 0.01 to 6 M (Kiosidou et al., Sandia SAND2021, OSTI 1890390). In 1 M sulfate
//! and iodate there are no pits up to +3 V (Galvele and De Micheli, Corrosion
//! Science 10 (1970) 795-807).
//!
//! **Once open**, the ions arrive by diffusion ([`crate::metal_attack`]): copper
//! on a turning aluminium disc is diffusion-controlled, 32.6 kJ/mol (Ekmekyapar
//! et al., Physicochem. Probl. Miner. Process. 48 (2012) 355-367).
//!
//! **Bias.** The whole surface counts as open, so the rate is an upper bound: real
//! attack starts at pits and takes a while to spread. Hydrogen made beside the
//! deposit is not modelled. Perchlorate and nitrate also pit aluminium, but at
//! potentials not found; the skin counts as closed there.

use crate::species::Phase;
use crate::vessel::Vessel;

/// Potential (V against hydrogen) at which pits start in 1 mol/L of the halide.
const HALIDES: &[(&str, f64)] = &[("Cl-", -0.52), ("Br-", -0.40), ("I-", -0.23)];

/// Below this (mol/L) the straight line has not been measured, and the skin
/// counts as closed.
const LEAST_HALIDE_MOLAR: f64 = 0.01;

/// Laboratories differ by this much (V), so an oxidant has to be further above.
const SCATTER_V: f64 = 0.04;

/// Whether this metal hides under such a skin.
pub(crate) fn covers(metal: &str) -> bool {
    metal == "Al"
}

fn dissolved(vessel: &Vessel, ion: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.species.0 == ion)
        .map(|p| p.moles.0)
        .sum()
}

/// Where the skin breaks in this solution, or `None` where it does not.
fn pitting_potential(vessel: &Vessel) -> Option<f64> {
    let litres = vessel.liquid_volume().0;
    if litres <= 0.0 {
        return None;
    }
    HALIDES
        .iter()
        .filter_map(|(ion, e0)| {
            let molar = dissolved(vessel, ion) / litres;
            (molar >= LEAST_HALIDE_MOLAR)
                .then(|| e0 - crate::relations::nernst_slope(vessel.temperature) * molar.log10())
        })
        .min_by(f64::total_cmp)
}

/// Whether water leaves the skin alone: the oxide is stable from pH 4 to 8.3
/// (Pourbaix diagram as given in NPTEL course 113108051, lecture 7, read in a search
/// extract; others say 9).
pub(crate) fn lasts(vessel: &Vessel) -> bool {
    vessel
        .solution
        .as_ref()
        .is_some_and(|solution| (4.0..=8.3).contains(&solution.ph))
}

/// Whether there is a halide that could open the skin.
pub(crate) fn has_opener(vessel: &Vessel) -> bool {
    pitting_potential(vessel).is_some()
}

/// Whether an oxidant at this potential (V) reaches the metal: always, for a
/// metal without such a skin.
pub(crate) fn lets_through(vessel: &Vessel, metal: &str, oxidant_v: f64) -> bool {
    !covers(metal) || pitting_potential(vessel).is_some_and(|e| oxidant_v > e + SCATTER_V)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::SpeciesId;
    use crate::units::Moles;

    fn with(ion: &str, moles: f64) -> Vessel {
        let mut v = Vessel::new(crate::VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(55.5), Phase::Liquid);
        v.deposit(SpeciesId::new(ion), Moles(moles), Phase::Aqueous);
        v
    }

    #[test]
    fn halides_open_it_and_sulfate_does_not() {
        for ion in ["Cl-", "Br-", "I-"] {
            assert!(lets_through(&with(ion, 0.5), "Al", 0.3), "{ion}");
            assert!(!lets_through(&with(ion, 0.001), "Al", 0.3), "{ion}");
        }
        assert!(!lets_through(&with("SO4-2", 0.5), "Al", 0.8));
        assert!(lets_through(&with("SO4-2", 0.5), "Zn", 0.3));
    }

    #[test]
    fn a_weak_oxidant_does_not_hold_it_open() {
        // Tin(II) and lead(II) do, iron(II) and zinc do not.
        let salt = with("Cl-", 0.5);
        assert!(lets_through(&salt, "Al", -0.17));
        assert!(!lets_through(&salt, "Al", -0.48));
        assert!(!lets_through(&salt, "Al", -0.80));
    }

    #[test]
    fn more_chloride_lowers_it() {
        let e = |c| pitting_potential(&with("Cl-", c)).unwrap();
        assert!((e(1.0) + 0.52).abs() < 0.005, "{}", e(1.0));
        assert!((e(0.1) - e(1.0) - 0.0592).abs() < 0.001);
    }
}
