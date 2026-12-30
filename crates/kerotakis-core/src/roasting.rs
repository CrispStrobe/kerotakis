//! How far a dry salt decomposes on the heat its vessel holds, and how warm the
//! rest is afterwards. One energy balance for every table of decompositions.
//!
//! Using one reference temperature (normally 25 °C), the initial sensible heat
//! is what the products hold after the reaction, with
//! the gases that left at the final temperature, plus the reaction energy at
//! that reference. A rigid sealed vessel uses internal energy, the others enthalpy.
//! So the extent and the final temperature belong together: charging the
//! enthalpy to the light residue alone took nickel oxide below absolute zero.
//! Salt that is left stands at its onset. Not counted: the heat of melting a salt
//! that comes apart as a melt, and the warmth of a gas without a heat capacity.

use crate::species::{self, Phase};
use crate::units::{Kelvin, Moles};
use crate::vessel::Vessel;
use crate::SpeciesId;

/// One salt coming apart; amounts per mole of it.
#[derive(Clone, Copy, Debug)]
pub struct Roast<'a> {
    pub salt: &'a str,
    /// What else changes, by moles: less than none is taken away.
    pub beside: &'a [(&'a str, Phase, f64)],
    pub residues: &'a [(&'a str, f64)],
    pub gases: &'a [(&'a str, f64)],
    pub onset_k: f64,
    /// Reaction enthalpy at the reference temperature, J per mole of salt.
    pub heat_j_per_mol: f64,
}

/// What the vessel's heat allows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub moles: f64,
    pub kelvin: f64,
}

const REFERENCE_K: f64 = 298.15;

/// Take `moles` of the salt out, as solid, as melt and as ions, and leave its
/// residues. Returns what was really there.
pub fn swap(vessel: &mut Vessel, roast: &Roast, moles: f64) -> f64 {
    let mut left = moles;
    for phase in [Phase::Solid, Phase::Liquid, Phase::Aqueous] {
        left -= vessel
            .withdraw_phase(&SpeciesId::new(roast.salt), Moles(left), phase)
            .0;
    }
    let taken = moles - left;
    for (key, phase, n) in roast.beside {
        let (key, by) = (SpeciesId::new(key), Moles(taken * n.abs()));
        if *n < 0.0 {
            vessel.withdraw_phase(&key, by, *phase);
        } else if *n > 0.0 {
            vessel.deposit(key, by, *phase);
        }
    }
    for (key, n) in roast.residues {
        vessel.deposit(SpeciesId::new(key), Moles(taken * n), Phase::Solid);
    }
    taken
}

/// The vessel after `moles` have come apart, and the gases that left it.
struct After {
    vessel: Vessel,
    escaped: Vec<(&'static species::SpeciesData, f64)>,
    /// The wall of a crucible that is empty now is still as warm, J/K.
    bare_wall: f64,
}

impl After {
    fn new(vessel: &Vessel, roast: &Roast, moles: f64) -> Self {
        let wall = vessel.wall_heat_capacity();
        let mut vessel = vessel.clone();
        let taken = swap(&mut vessel, roast, moles);
        let mut escaped = Vec::new();
        for (key, n) in roast.gases {
            let id = SpeciesId::new(key);
            if !vessel.retain_gas(id.clone(), Moles(taken * n)) {
                escaped.extend(species::lookup(&id).map(|data| (data, taken * n)));
            }
        }
        let bare_wall = wall - vessel.wall_heat_capacity();
        After {
            vessel,
            escaped,
            bare_wall,
        }
    }

    /// Heat the contents and the escaped gases hold above the reference, J.
    fn heat(&self, reference_k: f64, kelvin: f64) -> f64 {
        let gases: f64 = self
            .escaped
            .iter()
            .map(|(data, n)| {
                n * { crate::states::enthalpy_between(data, Phase::Gas, reference_k, kelvin) }
            })
            .sum();
        self.vessel.energy_between(reference_k, kelvin)
            + self.bare_wall * (kelvin - reference_k)
            + gases
    }
}

/// How much of `available` moles comes apart, and the temperature then.
pub fn outcome(vessel: &Vessel, roast: &Roast, available: f64) -> Outcome {
    outcome_at(vessel, roast, available, REFERENCE_K)
}

/// Use the temperature of the reported enthalpy for both sides of the
/// balance, including the gas work correction for a rigid headspace.
pub(crate) fn outcome_at(
    vessel: &Vessel,
    roast: &Roast,
    available: f64,
    reference_k: f64,
) -> Outcome {
    let now = vessel.temperature.0;
    let none = Outcome {
        moles: 0.0,
        kelvin: now,
    };
    if now < roast.onset_k || available <= 0.0 {
        return none;
    }
    if vessel.heat_capacity() <= 0.0 {
        return Outcome {
            moles: available,
            kelvin: now,
        };
    }
    // Heat to spare at the onset: with nothing apart, and with all of it.
    // Use one reference throughout: a curve that ends between two temperatures
    // does not add up over them.
    let held = vessel.energy_between(reference_k, now);
    let spare = held - vessel.energy_between(reference_k, roast.onset_k);
    let after = After::new(vessel, roast, available);
    // At fixed volume the reference reaction costs ΔU° = ΔH° − RT°Δn(g)
    // for ideal gases with negligible condensed PV. The vessel already
    // uses Cv for sensible gas heat from T° to the endpoint. Subtracting
    // RT at the endpoint here would count that temperature span twice.
    // A pressure-controlled headspace retains gas but can expand.
    let reference_pv = if vessel.is_sealed() {
        let delta_gas = after.vessel.gas_moles().0 - vessel.gas_moles().0;
        crate::constants::GAS_CONSTANT * reference_k * delta_gas
    } else {
        0.0
    };
    let kept = held - available * roast.heat_j_per_mol + reference_pv;
    let left = kept - after.heat(reference_k, roast.onset_k);
    if left <= 0.0 {
        // Each mole costs the same at the onset, so the extent is a share.
        return Outcome {
            moles: available * (spare / (spare - left)).clamp(0.0, 1.0),
            kelvin: roast.onset_k,
        };
    }
    let (mut low, mut high) = (roast.onset_k, now.max(roast.onset_k + 1.0));
    for _ in 0..60 {
        if after.heat(reference_k, high) >= kept {
            break;
        }
        low = high;
        high = roast.onset_k + 2.0 * (high - roast.onset_k);
    }
    for _ in 0..100 {
        let middle = 0.5 * (low + high);
        if after.heat(reference_k, middle) < kept {
            low = middle;
        } else {
            high = middle;
        }
    }
    Outcome {
        moles: available,
        kelvin: 0.5 * (low + high),
    }
}

/// Set the temperature and say so.
pub fn settle(vessel: &mut Vessel, events: &mut Vec<crate::ops::Event>, kelvin: f64) {
    let from = vessel.temperature;
    if kelvin.is_finite() && (kelvin - from.0).abs() > 1e-9 {
        vessel.temperature = Kelvin(kelvin);
        // Gas was retained at the trial temperature. Subsequent routes
        // in this same pass need the settled pressure or piston volume.
        if vessel.owns_headspace_gas() {
            vessel.refresh_pressure();
        }
        events.push(crate::ops::Event::TemperatureChanged {
            vessel: vessel.id,
            from,
            to: Kelvin(kelvin),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{Liters, Pascal};
    use crate::vessel::Headspace;
    use crate::VesselId;

    fn hot(key: &str, moles: f64, kelvin: f64) -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "crucible");
        vessel.deposit(SpeciesId::new(key), Moles(moles), Phase::Solid);
        vessel.temperature = Kelvin(kelvin);
        vessel
    }

    /// Every row of both tables, barely hot, hot and very hot: nothing ends below
    /// its onset, and salt is left only at the onset.
    #[test]
    fn no_salt_cools_below_the_temperature_where_it_comes_apart() {
        let mut seen = 0;
        for row in crate::salt_decomposition::ROWS {
            for above in [20.0, 300.0, 1000.0] {
                let empty = Vessel::new(VesselId(0), "crucible");
                let onset = crate::salt_decomposition::onset_k(row, &empty).unwrap();
                let vessel = hot(row.salt, 0.05, onset + above);
                check(
                    &vessel,
                    &Roast {
                        salt: row.salt,
                        beside: &[],
                        residues: row.residues,
                        gases: row.gases,
                        onset_k: onset,
                        heat_j_per_mol: row.heat_j_per_mol,
                    },
                );
                seen += 1;
            }
        }
        for row in crate::nitrate_decomposition::ONSETS {
            let d = crate::nitrate_decomposition::decomposition(row.nitrate).unwrap();
            for above in [20.0, 300.0, 1000.0] {
                let vessel = hot(row.nitrate, 0.05, d.onset_k + above);
                let residues = [(d.residue.as_str(), d.residue_per_mol)];
                let gases = [("NO2", d.no2_per_mol), ("O2", d.o2_per_mol)];
                check(
                    &vessel,
                    &Roast {
                        salt: d.nitrate,
                        beside: &[],
                        residues: &residues,
                        gases: &gases,
                        onset_k: d.onset_k,
                        heat_j_per_mol: d.heat_j_per_mol,
                    },
                );
                seen += 1;
            }
        }
        assert!(seen > 100, "{seen}");
    }

    fn check(vessel: &Vessel, roast: &Roast) {
        let pressure = Pascal(101325.0);
        let volume = Liters(10.0);
        for boundary in [
            Headspace::Open,
            Headspace::Swept { pressure },
            Headspace::PressureControlled { volume, pressure },
            Headspace::Sealed { volume },
        ] {
            let mut sample = vessel.clone();
            sample.headspace = boundary;
            if sample.owns_headspace_gas() {
                // Inert gas cools with the sample but does not react.
                sample.retain_gas(SpeciesId::new("N2"), Moles(0.03));
            }
            check_energy(&sample, roast);
        }
    }

    fn check_energy(vessel: &Vessel, roast: &Roast) {
        let end = outcome(vessel, roast, 0.05);
        assert!(
            end.moles > 0.0 && end.kelvin >= roast.onset_k,
            "{}: {end:?}, onset {}",
            roast.salt,
            roast.onset_k
        );
        if end.moles < 0.05 {
            assert_eq!(end.kelvin, roast.onset_k, "{}", roast.salt);
        }
        // Independent endpoint balance: evaluate Cp for both inventories,
        // then subtract the full change in PV at the two actual temperatures.
        let mut after = After::new(vessel, roast, end.moles);
        if vessel.owns_headspace_gas() {
            settle(&mut after.vessel, &mut Vec::new(), end.kelvin);
            let mut refreshed = after.vessel.clone();
            refreshed.refresh_pressure();
            assert_eq!(after.vessel.pressure, refreshed.pressure, "{}", roast.salt);
            assert_eq!(
                after.vessel.headspace, refreshed.headspace,
                "{}",
                roast.salt
            );
        }
        let mut start = vessel.clone();
        let delta_pv = if vessel.is_sealed() {
            let produced = end.moles * roast.gases.iter().map(|(_, n)| n).sum::<f64>();
            let initial = vessel.gas_moles().0;
            assert!((after.vessel.gas_moles().0 - initial - produced).abs() < 1e-10);
            start.headspace = Headspace::Open;
            after.vessel.headspace = Headspace::Open;
            crate::constants::GAS_CONSTANT
                * ((initial + produced) * end.kelvin - initial * vessel.temperature.0)
        } else {
            0.0
        };
        let before = start.energy_between(REFERENCE_K, start.temperature.0);
        let sum = after.heat(REFERENCE_K, end.kelvin) + end.moles * roast.heat_j_per_mol - delta_pv;
        assert!(
            (before - sum).abs() < 1e-6,
            "{} at {:?}: {before} J before, {sum} J after",
            roast.salt,
            vessel.headspace
        );
    }
}
