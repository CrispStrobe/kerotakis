//! How much of a dissolved oxidant reaches a piece of metal in a given time.
//!
//! Where the potentials meet is a question for [`crate::potential_redox`] and,
//! between metals, [`crate::displacement`]. This
//! module answers how far the reaction gets in a timed step. An oxidant such
//! as iron(III) has to diffuse through the still film at the metal:
//!
//! `rate = k_L · area · c(oxidant)`
//!
//! with the sphere correlations [`crate::mineral_rate`] uses for `k_L`, free
//! convection in a still beaker and forced convection under a stir bar.
//!
//! The answer is an allowance on the vessel, not a reaction: the route books
//! the electron transfer inside the solve that follows, so the heat, the
//! speciation and any further displacement are priced as in every other step.
//!
//! **Size.** A lot's declared grain, from `grind` or a named form, or else the
//! grain the bench assumes for any solid of undeclared size. Pieces that are
//! not spheres are given the sphere of the same surface per volume, `6V/A`.
//! One metal displaces another at once from powder and at this rate from
//! larger pieces.
//!
//! **Bias.** The step at the surface is taken as fast, so the rate is an upper
//! bound. Oxide films, alloying and hydrogen bubbles are not modelled.

use crate::mineral_rate::{kinematic_viscosity, mass_transfer, FINE_POWDER_UM};
use crate::species::{self, Phase};
use crate::vessel::{MaterialLot, Vessel};

const T0: f64 = 298.15;

/// Of an ion at 25 °C, m²/s, from its limiting conductivity
/// (Nernst–Einstein: `D = RTλ / z²F²`).
fn diffusivity(ion: &str) -> Option<f64> {
    let (_, lambda) = crate::conductivity::LIMITING_CONDUCTIVITY
        .iter()
        .find(|(key, _)| *key == ion)?;
    let z = f64::from(crate::conductivity::ion_charge(ion));
    let f = crate::displacement::FARADAY;
    Some(crate::constants::GAS_CONSTANT * T0 * lambda * 1e-4 / (z * z * f * f))
}

/// One population of equal pieces.
#[derive(Debug, Clone, Copy)]
struct Pieces {
    start_moles: f64,
    moles: f64,
    start_diameter_m: f64,
}

impl Pieces {
    fn diameter_m(&self) -> f64 {
        self.start_diameter_m * (self.moles / self.start_moles).cbrt()
    }
}

fn solid_moles(vessel: &Vessel, metal: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.species.0 == metal)
        .map(|p| p.moles.0)
        .sum()
}

/// Lots keep the amount that was added. Brings those of a metal up to date
/// with what has been eaten since: powder goes first, then every larger piece
/// alike. Returns the metal present and the part of it in lots.
fn update_lots(vessel: &mut Vessel, metal: &str) -> (f64, f64) {
    let present = solid_moles(vessel, metal);
    let named = |vessel: &Vessel, coarse: bool| -> f64 {
        vessel
            .lots
            .iter()
            .filter(|lot| is_lot(lot, metal) && is_coarse(lot) == coarse)
            .map(|lot| lot.moles.0)
            .sum()
    };
    let (powder, pieces) = (named(vessel, false), named(vessel, true));
    let part = |left: f64, of: f64| if of > 0.0 { (left / of).min(1.0) } else { 1.0 };
    let pieces_left = part(present, pieces);
    let powder_left = part((present - pieces).max(0.0), powder);
    for lot in vessel.lots.iter_mut().filter(|lot| is_lot(lot, metal)) {
        let left = if is_coarse(lot) {
            pieces_left
        } else {
            powder_left
        };
        if left < 1.0 {
            lot.moles.0 *= left;
            lot.particle_size_um = lot.particle_size_um.map(|d| d * left.cbrt());
        }
    }
    (present, powder * powder_left + pieces * pieces_left)
}

fn is_lot(lot: &MaterialLot, metal: &str) -> bool {
    lot.species.0 == metal && lot.phase == Phase::Solid && lot.moles.0 > 0.0
}

fn is_coarse(lot: &MaterialLot) -> bool {
    lot.particle_size_um.is_some_and(|d| d > FINE_POWDER_UM)
}

/// Whether some of this metal is in pieces larger than powder.
pub(crate) fn in_pieces(vessel: &Vessel, metal: &str) -> bool {
    solid_moles(vessel, metal) > 0.0
        && vessel
            .lots
            .iter()
            .any(|lot| is_lot(lot, metal) && is_coarse(lot))
}

/// The metal (mol) present as powder.
pub(crate) fn powder_moles(vessel: &mut Vessel, metal: &str) -> f64 {
    let (present, _) = update_lots(vessel, metal);
    let pieces: f64 = vessel
        .lots
        .iter()
        .filter(|lot| is_lot(lot, metal) && is_coarse(lot))
        .map(|lot| lot.moles.0)
        .sum();
    (present - pieces).max(0.0)
}

/// Oxidant (mol) that can still reach this metal in this step.
pub(crate) fn allowance(vessel: &Vessel, oxidant: &str, metal: &str) -> f64 {
    vessel
        .metal_reach
        .iter()
        .find(|(o, m, _)| *o == oxidant && *m == metal)
        .map_or(0.0, |(_, _, moles)| *moles)
}

pub(crate) fn spend(vessel: &mut Vessel, oxidant: &str, metal: &str, moles: f64) {
    for (o, m, left) in &mut vessel.metal_reach {
        if *o == oxidant && *m == metal {
            *left = (*left - moles).max(0.0);
        }
    }
}

/// Puts what [`reach`] finds on the vessel, for the solve that follows.
pub(crate) fn expose(
    vessel: &mut Vessel,
    oxidant: &'static str,
    oxidant_moles: f64,
    metals: &[(&'static str, f64)],
    seconds: f64,
    tip_speed_m_s: f64,
) {
    let reached = reach(
        vessel,
        oxidant,
        oxidant_moles,
        metals,
        seconds,
        tip_speed_m_s,
    );
    vessel
        .metal_reach
        .extend(reached.into_iter().map(|(metal, n)| (oxidant, metal, n)));
}

/// The metal as populations. Metal in no lot, or of no declared size, has the
/// assumed grain.
fn pieces(vessel: &mut Vessel, metal: &str) -> Vec<Pieces> {
    let (present, named) = update_lots(vessel, metal);
    if present <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for lot in vessel.lots.iter().filter(|lot| is_lot(lot, metal)) {
        out.push(Pieces {
            start_moles: lot.moles.0,
            moles: lot.moles.0,
            start_diameter_m: lot.particle_size_um.unwrap_or(FINE_POWDER_UM) * 1e-6,
        });
    }
    let unnamed = present - named;
    if unnamed > 1e-9 * present {
        out.push(Pieces {
            start_moles: unnamed,
            moles: unnamed,
            start_diameter_m: FINE_POWDER_UM * 1e-6,
        });
    }
    out
}

/// Oxidant (mol) that reaches each metal within `seconds`. The metals share
/// one solution, `oxidant_moles` in `water_kg`; `per_metal` is the oxidant one
/// mole of a metal uses up.
fn reach(
    vessel: &mut Vessel,
    oxidant: &str,
    oxidant_moles: f64,
    metals: &[(&'static str, f64)],
    seconds: f64,
    tip_speed_m_s: f64,
) -> Vec<(&'static str, f64)> {
    let volume_m3 = vessel.liquid_volume().0 / 1000.0;
    let Some(d0) = diffusivity(oxidant) else {
        return Vec::new();
    };
    if seconds <= 0.0 || oxidant_moles <= 0.0 || volume_m3 <= 0.0 {
        return Vec::new();
    }
    let temperature = vessel.temperature.0;
    let viscosity = kinematic_viscosity(temperature);
    // Stokes–Einstein carries the diffusivity over temperature.
    let diffusivity = d0 * temperature / T0 * kinematic_viscosity(T0) / viscosity;

    struct Metal {
        key: &'static str,
        per_metal: f64,
        /// m³/mol and kg/mol.
        molar_volume: f64,
        molar_mass: f64,
        pieces: Vec<Pieces>,
        reached: f64,
    }
    let mut metals: Vec<Metal> = metals
        .iter()
        .filter_map(|&(key, per_metal)| {
            let data = species::lookup_key(key)?;
            Some(Metal {
                key,
                per_metal,
                molar_volume: data.molar_mass / data.density * 1e-6,
                molar_mass: data.molar_mass / 1000.0,
                pieces: pieces(vessel, key),
                reached: 0.0,
            })
        })
        .collect();

    let mut oxidant_left = oxidant_moles;
    let mut left = seconds;
    while left > 0.0 && oxidant_left > 1e-6 * oxidant_moles {
        let concentration = oxidant_left / volume_m3;
        // Oxidant per second at every population, and the longest step that
        // takes a small part of either reagent.
        let mut total = 0.0;
        let mut step = left;
        let mut rates = Vec::new();
        for metal in &metals {
            for piece in &metal.pieces {
                if piece.moles <= 0.0 {
                    rates.push(0.0);
                    continue;
                }
                let diameter = piece.diameter_m();
                // The film gains the metal that dissolves into it, which is
                // what makes a still solution sink past the piece.
                let gain = metal.molar_mass * concentration / metal.per_metal / 1000.0;
                let k_l = mass_transfer(diameter, diffusivity, viscosity, gain, tip_speed_m_s);
                let area = 6.0 * piece.moles * metal.molar_volume / diameter;
                let rate = k_l * area * concentration;
                // The last thousandth of a piece goes at once.
                step = step
                    .min(0.05 * piece.moles.max(1e-3 * piece.start_moles) * metal.per_metal / rate);
                total += rate;
                rates.push(rate);
            }
        }
        if total <= 0.0 {
            break;
        }
        step = step.min(0.02 * oxidant_left / total);
        let mut rates = rates.into_iter();
        for metal in &mut metals {
            for piece in &mut metal.pieces {
                let rate = rates.next().unwrap_or(0.0);
                let used = (rate * step).min(piece.moles * metal.per_metal);
                piece.moles -= used / metal.per_metal;
                metal.reached += used;
                oxidant_left -= used;
            }
        }
        left -= step;
    }
    metals
        .into_iter()
        .filter(|m| m.reached > 0.0)
        .map(|m| (m.key, m.reached))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::SpeciesId;
    use crate::units::Moles;

    fn etch(diameter_um: Option<f64>, seconds: f64, tip: f64) -> f64 {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        vessel.deposit(SpeciesId::new("water"), Moles(5.534), Phase::Liquid);
        // 5 g of copper.
        vessel.deposit_lot(
            SpeciesId::new("Cu"),
            Moles(5.0 / 63.546),
            Phase::Solid,
            None,
            diameter_um,
        );
        reach(&mut vessel, "Fe+3", 0.04, &[("Cu", 2.0)], seconds, tip)
            .first()
            .map_or(0.0, |(_, n)| *n)
            / 0.04
    }

    /// CRC gives 0.604e-9 m²/s for iron(III) itself.
    #[test]
    fn conductivity_gives_the_tabulated_diffusivity() {
        let d = diffusivity("Fe+3").unwrap();
        assert!((d - 0.604e-9).abs() < 0.005e-9, "{d:e}");
    }

    #[test]
    fn a_sheet_takes_hours_and_powder_minutes() {
        assert_eq!(etch(Some(1500.0), 0.0, 0.0), 0.0);
        assert!(etch(Some(1500.0), 600.0, 0.0) < 0.3);
        assert!(etch(Some(1500.0), 86_400.0, 0.0) > 0.95);
        assert!(etch(None, 1800.0, 0.0) > 0.95);
    }

    #[test]
    fn stirring_and_a_finer_grain_are_faster() {
        let still = etch(Some(1500.0), 600.0, 0.0);
        assert!(etch(Some(1500.0), 600.0, 0.5) > 1.5 * still);
        assert!(etch(Some(700.0), 600.0, 0.0) > 1.5 * still);
    }

    /// The result may not depend on how many pieces of time it is asked in.
    #[test]
    fn the_first_moments_are_proportional_to_time() {
        let one = etch(Some(1500.0), 60.0, 0.0);
        let two = etch(Some(1500.0), 120.0, 0.0);
        assert!((two / one - 2.0).abs() < 0.05, "{one} {two}");
    }
}
