//! Sulfur dioxide bleaches anthocyanin, and acid brings the red back.
//!
//! Hydrogen sulfite adds to the red flavylium cation and leaves a colourless
//! flavene-4-sulfonate:
//!
//! `AH⁺ + HSO₃⁻ ⇌ AHSO₃H`,  `K = [adduct] / ([AH⁺][HSO₃⁻])`
//!
//! Both partners depend on the pH in opposite ways: alkali takes the
//! flavylium cation away, strong acid the hydrogen sulfite. So one constant
//! says that a trace of sulfite bleaches weakly acid cabbage juice, hardly
//! touches it in alkali, and lets go of the dye in strong acid. The same rule
//! holds in a beaker and on wet paper.
//!
//! **Constant.** For cyanin, cyanidin 3,5-diglucoside, the core of red
//! cabbage's pigments: R. Brouillard and J.-M. El Hage Chahine, J. Am. Chem.
//! Soc. 102 (1980) 5375, 25 °C, 0.2 M. The paper itself was not read: search
//! extracts give (1.10 ± 0.05)e5 M⁻¹ and the rate constants
//! 4.20e2 M⁻¹ s⁻¹ and 3.85e-3 s⁻¹, whose ratio is 1.09e5.
//!
//! **Not modelled.** The minutes the adduct takes to fall apart, the heat, the
//! change of `K` with temperature, and the colourless hydrated pigment that
//! competes with the adduct in weak acid. The pH is the one solved before the
//! dye takes its sulfite; the next step solves it again.

use crate::ops::Event;
use crate::species::{Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

pub const PIGMENT: &str = "anthocyanin";
pub const ADDUCT: &str = "anthocyanin_sulfonate";

/// M⁻¹, against the flavylium cation.
const ADDITION: f64 = 1.10e5;

const SULFUR_IV: [&str; 3] = ["SO2", "HSO3-", "SO3-2"];

fn dissolved(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

/// The share of the dye that is held colourless.
pub fn bleached_fraction(vessel: &Vessel) -> f64 {
    let adduct = dissolved(vessel, ADDUCT);
    if adduct <= 0.0 {
        return 0.0;
    }
    adduct / (adduct + dissolved(vessel, PIGMENT))
}

/// Adduct (mol) at equilibrium. `strength` is adduct per free dye and per mole
/// of free sulfur(IV).
fn adduct_at_equilibrium(dye: f64, sulfur: f64, strength: f64) -> f64 {
    // x = strength (dye - x)(sulfur - x), the smaller root.
    let b = dye + sulfur + 1.0 / strength;
    2.0 * dye * sulfur / (b + (b * b - 4.0 * dye * sulfur).max(0.0).sqrt())
}

/// After the solve: bring dye, sulfur(IV) and adduct to equilibrium.
pub(crate) fn settle(vessel: &mut Vessel, events: &mut Vec<Event>) {
    let (free, held) = (dissolved(vessel, PIGMENT), dissolved(vessel, ADDUCT));
    let dye = free + held;
    let litres = vessel.liquid_volume().0;
    let Some(ph) = vessel.solution.as_ref().map(|s| s.ph) else {
        return;
    };
    if dye <= 0.0 || litres <= 0.0 || !ph.is_finite() {
        return;
    }
    let forms = SULFUR_IV.map(|key| dissolved(vessel, key));
    let sulfur: f64 = forms.iter().sum();
    let flavylium = crate::indicator::lookup_ladder(PIGMENT).map_or(0.0, |l| l.fractions(ph)[0]);
    let target = if sulfur > 1e-9 * dye {
        let strength = ADDITION * flavylium * (forms[1] / sulfur) / litres;
        if strength > 0.0 {
            adduct_at_equilibrium(dye, sulfur + held, strength)
        } else {
            0.0
        }
    } else {
        // An oxidant or the air has taken the free sulfur(IV), so the adduct
        // falls apart; the next solve shows what becomes of the rest.
        0.0
    };
    let change = target - held;
    if change.abs() <= 1e-3 * dye {
        return;
    }
    let water = SpeciesId::new("water");
    if change > 0.0 {
        vessel.withdraw_phase(&SpeciesId::new(PIGMENT), Moles(change), Phase::Aqueous);
        // The registry books the dye as a neutral molecule and the adduct as
        // dye + SO2 + H2O, so hydrogen sulfite (SO2 + OH-) gives up its
        // hydroxide and sulfite (SO2 + 2 OH- - H2O) two.
        let mut water_used = 0.0;
        for ((key, hydroxide), amount) in SULFUR_IV.iter().zip([0.0, 1.0, 2.0]).zip(forms) {
            let taken = change * amount / sulfur;
            vessel.withdraw_phase(&SpeciesId::new(*key), Moles(taken), Phase::Aqueous);
            if hydroxide > 0.0 && taken > 0.0 {
                vessel.deposit(
                    SpeciesId::new("OH-"),
                    Moles(taken * hydroxide),
                    Phase::Aqueous,
                );
            }
            water_used += taken * if hydroxide == 2.0 { 2.0 } else { 1.0 };
        }
        vessel.withdraw_phase(&water, Moles(water_used), Phase::Liquid);
        vessel.deposit(SpeciesId::new(ADDUCT), Moles(change), Phase::Aqueous);
    } else {
        let back = -change;
        vessel.withdraw_phase(&SpeciesId::new(ADDUCT), Moles(back), Phase::Aqueous);
        vessel.deposit(SpeciesId::new(PIGMENT), Moles(back), Phase::Aqueous);
        vessel.deposit(SpeciesId::new("SO2"), Moles(back), Phase::Aqueous);
        vessel.deposit(water, Moles(back), Phase::Liquid);
    }
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
    vessel.resolved.invalidate();
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: if change > 0.0 {
            "anthocyanin + SO₂ + H₂O → colourless anthocyanin bisulfite adduct"
        } else {
            "colourless anthocyanin bisulfite adduct → anthocyanin + SO₂ + H₂O"
        }
        .to_string(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_satisfies_the_equilibrium() {
        for (dye, sulfur, strength) in [(1e-5, 5e-4, 1e9), (1e-3, 1e-3, 50.0), (1e-5, 1e-7, 1e6)] {
            let x = adduct_at_equilibrium(dye, sulfur, strength);
            assert!(x > 0.0 && x < dye.min(sulfur));
            let back = strength * (dye - x) * (sulfur - x);
            assert!((back / x - 1.0).abs() < 1e-6, "{x} {back}");
        }
    }
}
