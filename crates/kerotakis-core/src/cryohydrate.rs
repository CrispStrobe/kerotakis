//! The lowest temperature of a salt solution: where ice and the salt
//! crystallise together.
//!
//! Cooling a solution freezes out ice and concentrates the rest, until the
//! salt is saturated as well. From there on both solids form side by side and
//! the temperature stands still until no liquid is left. A salt that cools the
//! water while it dissolves stops there too: a cold pack makes some ice and
//! leaves some salt.
//!
//! Each salt has its own point, so the points are data. Salts without a row
//! keep the general boundary of the freezing model, and so does a salt whose
//! heat of solution nothing here prices.

use crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
use crate::phase_route::Solute;
use crate::species::{Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::Vessel;

/// Where one salt and ice are both in equilibrium with the solution.
#[derive(Debug, Clone, Copy)]
pub struct Cryohydrate {
    /// The crystal that forms beside the ice.
    pub salt: &'static str,
    pub kelvin: f64,
    /// Salt in the liquid there, mol per kg of water.
    pub molality: f64,
    pub source: &'static str,
}

const MARION: &str = "Linke 1965, in G. M. Marion et al., Icarus 2012, 220, 932";
const SEIDELL: &str = "A. Seidell, Solubilities, 2nd ed., New York 1919";

pub const CRYOHYDRATES: &[Cryohydrate] = &[
    Cryohydrate {
        salt: "NH4Cl",
        kelvin: 257.79,
        molality: 4.58,
        source: MARION,
    },
    Cryohydrate {
        salt: "NH4NO3",
        kelvin: 256.35,
        molality: 9.20,
        source: MARION,
    },
    Cryohydrate {
        salt: "(NH4)2SO4",
        kelvin: 254.15,
        molality: 5.00,
        source: MARION,
    },
    // -11 C, 24.6 g per 100 g of water, read to the degree.
    Cryohydrate {
        salt: "KCl",
        kelvin: 262.15,
        molality: 3.300,
        source: SEIDELL,
    },
    // Jones 1908: -2.8 C, 11.62 g per 100 g of water.
    Cryohydrate {
        salt: "KNO3",
        kelvin: 270.35,
        molality: 1.149,
        source: SEIDELL,
    },
    // -11.35 C, 54.54 g per 100 g of water.
    Cryohydrate {
        salt: "K2CrO4",
        kelvin: 261.80,
        molality: 2.809,
        source: SEIDELL,
    },
];

fn water(vessel: &Vessel, phase: Phase) -> f64 {
    amount(vessel, "water", phase)
}

fn amount(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn priced(row: &Cryohydrate) -> bool {
    crate::crystallisation::dissolution_enthalpy_kj(row.salt).is_some()
}

/// The row of the only salt in this solution, and what it holds of it.
fn of(vessel: &Vessel) -> Option<(&'static Cryohydrate, Solute)> {
    CRYOHYDRATES.iter().find_map(|row| {
        let solute = Solute::of(vessel, row.salt, 0.0)?;
        (solute.units > 0.0 && priced(row)).then_some((row, solute))
    })
}

/// The row of a salt mixed with nothing but ice.
fn frozen(vessel: &Vessel) -> Option<&'static Cryohydrate> {
    let row = CRYOHYDRATES
        .iter()
        .find(|row| amount(vessel, row.salt, Phase::Solid) > 0.0 && priced(row))?;
    vessel
        .contents
        .iter()
        .all(|p| {
            p.moles.0 <= 1e-12
                || (p.phase == Phase::Solid && (p.species.0 == "water" || p.species.0 == row.salt))
        })
        .then_some(row)
}

/// The temperature this solution cannot go below while any of it is liquid.
pub fn floor_k(vessel: &Vessel) -> Option<f64> {
    if water(vessel, Phase::Liquid) <= 0.0 {
        return None;
    }
    of(vessel).map(|(row, _)| row.kelvin)
}

/// The salt that stands beside ice and solution at their common point, to
/// within `kelvin`. There the measured point answers: a solubility and a
/// freezing point calculated apart from each other would each move it their
/// own way.
fn standing(vessel: &Vessel, kelvin: f64) -> Option<&'static str> {
    let liquid = water(vessel, Phase::Liquid);
    if liquid <= 0.0 {
        return None;
    }
    let (row, solute) = of(vessel)?;
    let molality = solute.units / (liquid * WATER_MOLAR_MASS_KG_PER_MOL);
    let saturated = water(vessel, Phase::Solid) > 0.0 || molality > 0.999 * row.molality;
    let there = saturated && (vessel.temperature.0 - row.kelvin).abs() < kelvin;
    (there && amount(vessel, row.salt, Phase::Solid) > 0.0).then_some(row.salt)
}

/// Whether ice, salt and solution are at rest.
pub fn settled(vessel: &Vessel) -> bool {
    standing(vessel, 1e-4).is_some()
}

/// Whether solid salt beside this solution stays solid while the solution is
/// speciated. A heat within that step moves the temperature a little; the ice
/// answers it, not the salt alone.
pub fn holds_solid(vessel: &Vessel, salt: &str) -> bool {
    standing(vessel, 0.05) == Some(salt)
}

/// What froze or crystallised; negative what melted or dissolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settled {
    pub salt: &'static str,
    pub floor_k: f64,
    pub ice_mol: f64,
    pub salt_mol: f64,
}

/// Heat one mole of the salt gives back when it crystallises at the lowest
/// point, J: its heat of solution at 25 C and what solid and solute differ by
/// in warming from there.
fn heat_of_crystal(row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> Option<f64> {
    let warming = |key: &SpeciesId, phase| {
        crate::species::lookup(key).map_or(0.0, |data| {
            crate::states::enthalpy_between(data, phase, row.kelvin, Kelvin::STANDARD.0)
        })
    };
    let solute: f64 = ions
        .iter()
        .map(|(ion, count)| count * warming(ion, Phase::Aqueous))
        .sum();
    let dissolving = crate::crystallisation::dissolution_enthalpy_kj(row.salt)?;
    Some(1000.0 * dissolving + warming(&SpeciesId::new(row.salt), Phase::Solid) - solute)
}

/// Bring a solution of one salt back to its lowest point: from below, paid for
/// by the ice and the salt that crystallise; from above, where there is still
/// ice beside solid salt, by both going into solution. `freezes_at` gives the
/// freezing point after so many moles of ice; where that is above the lowest
/// point there is no salt to come and ordinary freezing answers.
pub fn settle(vessel: &mut Vessel, freezes_at: impl Fn(f64) -> f64) -> Option<Settled> {
    let liquid = water(vessel, Phase::Liquid);
    let (row, solute) = if liquid > 0.0 {
        of(vessel)?
    } else {
        let row = frozen(vessel)?;
        (
            row,
            Solute {
                units: 0.0,
                ions: vec![(SpeciesId::new(row.salt), 1.0)],
            },
        )
    };
    let ice_there = water(vessel, Phase::Solid);
    let salt_there = amount(vessel, row.salt, Phase::Solid);
    let fusion = crate::water_fusion::enthalpy_at(row.kelvin)?;
    let crystal = heat_of_crystal(row, &solute.ions)?;
    // Salt per mole of water in the last liquid.
    let ratio = row.molality * WATER_MOLAR_MASS_KG_PER_MOL;
    // What crystallising has to give back; negative: what there is to spend.
    let owed = vessel.energy_between(vessel.temperature.0, row.kelvin);
    if !(owed != 0.0 && fusion > 0.0 && crystal > 0.0) {
        return None;
    }
    let (ice, salt) = if owed < 0.0 {
        let melts = (-owed / (fusion + ratio * crystal))
            .min(ice_there)
            .min(salt_there / ratio);
        if melts <= 0.0 {
            return None;
        }
        (-melts, -ratio * melts)
    } else {
        if liquid <= 0.0 {
            return None;
        }
        // salt - x = ratio * (liquid - ice), and ice * fusion + x * crystal = owed.
        let surplus = solute.units - ratio * liquid;
        let ice_first = (-surplus / ratio).max(0.0);
        if owed <= ice_first * fusion {
            let ice = owed / fusion;
            if freezes_at(ice) > row.kelvin {
                return None;
            }
            (ice, 0.0)
        } else if owed <= surplus.max(0.0) * crystal {
            (0.0, owed / crystal)
        } else {
            let ice = (owed - surplus * crystal) / (fusion + ratio * crystal);
            (ice.min(liquid), surplus + ratio * ice)
        }
    };
    let salt = salt.clamp(-salt_there, solute.units);
    let left = owed - ice * fusion - salt * crystal;

    let turn = |vessel: &mut Vessel, key: &SpeciesId, moles: f64, from: Phase, to: Phase| {
        let (from, to) = if moles < 0.0 { (to, from) } else { (from, to) };
        vessel.withdraw_phase(key, Moles(moles.abs()), from);
        vessel.deposit(key.clone(), Moles(moles.abs()), to);
    };
    turn(
        vessel,
        &SpeciesId::new("water"),
        ice,
        Phase::Liquid,
        Phase::Solid,
    );
    let crystals = SpeciesId::new(row.salt);
    if salt > 0.0 {
        vessel.deposit(crystals, Moles(salt), Phase::Solid);
        for (ion, count) in &solute.ions {
            vessel.withdraw_phase(ion, Moles(salt * count), Phase::Aqueous);
        }
    } else if salt < 0.0 {
        vessel.withdraw_phase(&crystals, Moles(-salt), Phase::Solid);
        for (ion, count) in &solute.ions {
            vessel.deposit(ion.clone(), Moles(-salt * count), Phase::Aqueous);
        }
    }
    vessel.temperature = Kelvin(row.kelvin);
    // One of them was used up; the rest of the heat goes past the point.
    if left.abs() > 1e-9 * owed.abs() {
        vessel.temperature = Kelvin(vessel.temperature_after_from(row.kelvin, -left).max(0.0));
    }
    Some(Settled {
        salt: row.salt,
        floor_k: row.kelvin,
        ice_mol: ice,
        salt_mol: salt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::VesselId;

    fn vessel(portions: &[(&str, f64, Phase)], t_k: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        for (key, moles, phase) in portions {
            v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
        }
        v.temperature = Kelvin(t_k);
        v
    }

    /// Enthalpy above the elements in solution at 25 C, J.
    fn enthalpy(v: &Vessel, row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> f64 {
        let fusion = crate::water_fusion::enthalpy_at(row.kelvin).unwrap();
        v.energy_between(row.kelvin, v.temperature.0)
            - water(v, Phase::Solid) * fusion
            - amount(v, row.salt, Phase::Solid) * heat_of_crystal(row, ions).unwrap()
    }

    #[test]
    fn every_row_is_a_known_salt_with_a_sane_point() {
        for row in CRYOHYDRATES {
            assert!(
                crate::species::lookup_key(row.salt).is_some(),
                "{}",
                row.salt
            );
            assert!((240.0..273.0).contains(&row.kelvin), "{}", row.salt);
            assert!(row.molality > 1.0, "{}", row.salt);
        }
    }

    /// 5 g of ammonium nitrate in 5 mL of water: it stops at the measured
    /// point, and warming it by the same heat gives the solution back.
    #[test]
    fn an_overcooled_solution_returns_to_its_point_and_back() {
        let salt = 5.0 / 80.043;
        let start = [
            ("water", 0.27754, Phase::Liquid),
            ("NH4+", salt, Phase::Aqueous),
            ("NO3-", salt, Phase::Aqueous),
        ];
        let row = &CRYOHYDRATES[1];
        assert_eq!(row.salt, "NH4NO3");
        let mut v = vessel(&start, 222.0);
        let ions = of(&v).unwrap().1.ions;
        let before = enthalpy(&v, row, &ions);
        let done = settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
        assert!(done.ice_mol > 0.0 && done.salt_mol > 0.0);
        assert_eq!(v.temperature.0, row.kelvin);
        assert!((enthalpy(&v, row, &ions) - before).abs() < 1e-6);
        assert!(settled(&v) && holds_solid(&v, "NH4NO3"));
        let left = amount(&v, "NH4+", Phase::Aqueous);
        let molality = left / (water(&v, Phase::Liquid) * WATER_MOLAR_MASS_KG_PER_MOL);
        assert!((molality - row.molality).abs() < 1e-9, "{molality}");

        let gained = v.temperature_after(1500.0);
        v.temperature = Kelvin(gained);
        let warm = enthalpy(&v, row, &ions);
        settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
        assert!((enthalpy(&v, row, &ions) - warm).abs() < 1e-6);
        assert!(v.temperature.0 >= row.kelvin);
    }

    /// Ice and dry salt, both at -2 C, make a freezing mixture.
    #[test]
    fn ice_and_dry_salt_cool_each_other() {
        let portions = [("water", 5.0, Phase::Solid), ("NH4Cl", 0.3, Phase::Solid)];
        let mut v = vessel(&portions, 271.0);
        let done = settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
        assert!(done.ice_mol < 0.0 && done.salt_mol < 0.0);
        assert!((v.temperature.0 - CRYOHYDRATES[0].kelvin).abs() < 1e-9);
        // A second salt goes lower still: left to the general model.
        let mut other = vessel(&portions, 271.0);
        other.deposit(SpeciesId::new("NaCl"), Moles(0.3), Phase::Solid);
        assert!(settle(&mut other, |_| f64::NEG_INFINITY).is_none());
    }

    /// Well above the lowest point only ice forms, and that is not this
    /// module's business.
    #[test]
    fn a_dilute_solution_is_left_to_ordinary_freezing() {
        let mut v = vessel(
            &[
                ("water", 5.0, Phase::Liquid),
                ("K+", 0.01, Phase::Aqueous),
                ("Cl-", 0.01, Phase::Aqueous),
            ],
            261.0,
        );
        assert!(settle(&mut v, |_| 272.0).is_none());
        assert_eq!(v.temperature.0, 261.0);
    }
}
