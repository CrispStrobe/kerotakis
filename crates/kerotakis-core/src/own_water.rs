//! Crystals that melt in their own water.
//!
//! Sodium acetate trihydrate, the salt of heat packs, turns liquid at 58 °C.
//! Nothing in it melts as ice does: its water is enough to dissolve the salt
//! there, so the melt is a solution, about as strong as solutions come. What
//! is in the vessel then follows from two things that are measured, how much
//! of the salt water holds ([`crate::solubility`]) and what the solution and
//! the crystal are worth in heat ([`crate::electrolyte`],
//! [`crate::crystallisation`]). No heat of melting is stored.
//!
//! A salt and a given amount of water have one state at each temperature, and
//! so one at each content of heat. Melting, setting, and the warmth a seed
//! crystal sets free in a cold melt are that state read at another heat, and
//! what the crystals took up on melting they give back. (A dry salt that takes
//! up heat as it comes out can make two states of one heat; the vessel is then
//! in the one next to where it was.)
//!
//! The rule speaks for one salt whose heat was measured, near the strength of
//! its own crystal. A melt with other salts in it is handed on to
//! [`crate::mixed_melt`]; weaker solutions belong to the aqueous engine.

use crate::mixed_melt;
use crate::ops::Event;
use crate::solubility::{self, Row};
use crate::species::{Phase, SpeciesId, BASE_EQUIVALENTS};
use crate::units::{Kelvin, Moles};
use crate::vessel::{Portion, ThermalMode, Vessel};

/// Moles that are no crystals.
const TRACE: f64 = 1e-9;
/// With this much more water than the crystal has, the solution is the aqueous
/// engine's.
const NEAR: f64 = 1.5;
/// What else may be dissolved, or lie in it, beside a mole of the salt.
const FOREIGN: f64 = 0.01;
/// How far from the start a temperature is looked for, K.
const REACH_K: f64 = 200.0;
const COLDEST_K: f64 = 150.0;
/// The first step on the way there, K; each one after is twice as long.
const NEXT_K: f64 = 0.125;
/// A change of temperature or matter too small to tell.
const STILL_K: f64 = 1e-6;

fn moles(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == phase && p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

/// Whether an entry of the inventory is this ion: hydroxide has a second name.
fn is_ion(key: &str, ion: &str) -> bool {
    key == ion || (ion == "OH-" && key == BASE_EQUIVALENTS)
}

/// Moles of the salt in a solution of nothing else. The table's own count takes
/// hydroxide by what a solver last measured, and a melt has no such reading.
fn dissolved(row: &Row, vessel: &Vessel) -> f64 {
    if !row.ions.iter().any(|(ion, _)| ion == "OH-") {
        return row.dissolved_moles(vessel);
    }
    let ions = row.ions.iter().map(|(ion, count)| {
        let ours = |p: &&Portion| p.phase == Phase::Aqueous && is_ion(&p.species.0, ion);
        let there: f64 = vessel.contents.iter().filter(ours).map(|p| p.moles.0).sum();
        there / count
    });
    ions.fold(f64::INFINITY, f64::min)
}

/// One salt with its water: the row it is read from, and what there is of it.
struct Melt {
    row: &'static Row,
    salt: f64,
    water: f64,
    /// A crystal is there for more to grow on, or none is needed.
    seeded: bool,
    /// Whether the dry salt lies beside a melt as weak as the crystal. Its
    /// curve can belong to a drier hydrate that is not on the shelf.
    dry_beside: bool,
}

impl Melt {
    /// The same, with what it takes heat to find out.
    fn to_settle(vessel: &Vessel) -> Option<Self> {
        let melt = Self::of(vessel)?;
        let dry_beside = dry_salt_fits(melt.row);
        Some(Self { dry_beside, ..melt })
    }

    fn of(vessel: &Vessel) -> Option<Self> {
        let row = solubility::rows_for_melts()
            .find(|row| moles(vessel, &row.crystal, Phase::Solid) > TRACE)
            .or_else(|| {
                solubility::rows_for_melts()
                    .filter(|row| solubility::crystal_water(&row.crystal) > 0.0)
                    .find(|row| dissolved(row, vessel) > TRACE)
            })
            // The dry salt with the first water on it.
            .or_else(|| {
                let wet = moles(vessel, "water", Phase::Liquid) > TRACE;
                solubility::rows_for_melts()
                    .filter(|row| wet && solubility::crystal_water(&row.crystal) > 0.0)
                    .find(|row| moles(vessel, &row.dissolves, Phase::Solid) > TRACE)
            })?;
        if !heat_is_known(row) {
            return None;
        }
        let waters = solubility::crystal_water(&row.crystal);
        let crystals = moles(vessel, &row.crystal, Phase::Solid);
        let own = |p: &Portion| match p.phase {
            Phase::Liquid => p.species.0 == "water",
            Phase::Solid => p.species.0 == row.crystal || p.species.0 == row.dissolves,
            Phase::Aqueous => row.ions.iter().any(|(ion, _)| is_ion(&p.species.0, ion)),
            Phase::Gas => true,
        };
        let dry = if row.dissolves == row.crystal {
            0.0
        } else {
            moles(vessel, &row.dissolves, Phase::Solid)
        };
        let salt = crystals + dry + dissolved(row, vessel);
        let foreign: f64 = vessel
            .contents
            .iter()
            .filter(|p| !own(p))
            .map(|p| p.moles.0)
            .sum();
        let water = crystals * waters + moles(vessel, "water", Phase::Liquid);
        (foreign <= FOREIGN * salt && water <= NEAR * waters * salt).then_some(Self {
            row,
            salt,
            water,
            seeded: !row.waits_for_a_seed || crystals > TRACE,
            dry_beside: true,
        })
    }

    /// How much crystal there can be at the most. Short of water, the crystals
    /// would bind it all and leave salt over. Where that salt has no drier
    /// solid on the shelf it stays in as much water as `strongest`, the salt
    /// per water of the strongest solution that was read, leaves it.
    fn most_crystal(&self, waters: f64, strongest: f64) -> f64 {
        /// Salt per water against the crystal's own, where no reading is
        /// stronger than the crystal.
        const LEAST: f64 = 1.25;
        let bound = self.salt.min(self.water / waters);
        let has_a_dry_form = solubility::crystal_water(&self.row.dissolves) <= 0.0;
        if has_a_dry_form || self.salt * waters <= self.water {
            return bound;
        }
        let strongest = strongest.max(LEAST / waters);
        ((strongest * self.water - self.salt) / (strongest * waters - 1.0)).clamp(0.0, bound)
    }

    /// Moles of the crystal and of the dry salt at `kelvin`; the rest is
    /// dissolved.
    fn solids(&self, kelvin: f64) -> (f64, f64) {
        let row = self.row;
        let waters = solubility::crystal_water(&row.crystal);
        let per_salt = row.dry_g_per_mol();
        let per_water = crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
        // Salt that the water holds, per mole of water.
        let holds = |kelvin: f64| row.grams_per_kg_at(kelvin) / 1000.0 * per_water / per_salt;
        let melts = row.crystal_melts_at();
        let mut crystal = 0.0;
        if self.seeded && kelvin < melts {
            let bound = self.most_crystal(waters, holds(row.read_to_k()));
            let short = self.salt - holds(kelvin) * self.water;
            let gains = 1.0 - holds(kelvin) * waters;
            crystal = if short <= 0.0 {
                0.0
            } else if gains <= 0.0 {
                bound
            } else {
                (short / gains).min(bound)
            };
        }
        let out = row.share_out(kelvin);
        // The dry salt lies beside the melt, and beside crystals that have
        // taken all the water.
        let mut dry = 0.0;
        if solubility::crystal_water(&row.dissolves) <= 0.0 {
            let left = (self.water - crystal * waters).max(0.0);
            let beside_the_crystal = self.salt - crystal - holds(kelvin.min(melts)) * left;
            let melt_holds = |kelvin: f64| {
                let least = if self.dry_beside { 0.0 } else { 1.0 / waters };
                holds(kelvin).max(least) * self.water
            };
            let beside_the_melt = self.salt - melt_holds(kelvin.max(melts));
            dry = if kelvin >= melts || !self.seeded {
                self.salt - melt_holds(kelvin)
            } else {
                out * beside_the_crystal + (1.0 - out) * beside_the_melt.max(0.0)
            };
            // Without a crystal to grow on the dry salt does not form either.
            if !self.seeded && kelvin < melts {
                dry = 0.0;
            }
        }
        (crystal * out, dry.max(0.0))
    }

    /// The vessel with those amounts of solid.
    fn vessel_at(&self, start: &Vessel, kelvin: f64) -> Option<Vessel> {
        let row = self.row;
        let (crystal, dry) = self.solids(kelvin);
        let mut vessel = start.clone();
        let mut shift = |key: &str, phase: Phase, by: f64| -> bool {
            let key = SpeciesId::new(key);
            if by > 0.0 {
                vessel.deposit(key, Moles(by), phase);
            } else if by < 0.0 {
                if moles(&vessel, &key.0, phase) + by < -1e-9 * self.salt {
                    return false;
                }
                vessel.withdraw_phase(&key, Moles(-by), phase);
            }
            true
        };
        let more_crystal = crystal - moles(start, &row.crystal, Phase::Solid);
        let more_dry = if row.dissolves == row.crystal {
            0.0
        } else {
            dry - moles(start, &row.dissolves, Phase::Solid)
        };
        let waters = solubility::crystal_water(&row.crystal);
        let mut possible = shift(&row.crystal, Phase::Solid, more_crystal)
            && shift(&row.dissolves, Phase::Solid, more_dry)
            && shift("water", Phase::Liquid, -more_crystal * waters);
        for (ion, count) in &row.ions {
            // Under the name it goes by here.
            let base =
                is_ion(BASE_EQUIVALENTS, ion) && moles(start, "OH-", Phase::Aqueous) <= TRACE;
            let key = if base { BASE_EQUIVALENTS } else { ion };
            possible &= shift(key, Phase::Aqueous, -(more_crystal + more_dry) * count);
        }
        if !possible {
            return None;
        }
        // Once all is crystal, rounding must not leave a drop behind.
        let grain = TRACE * self.salt;
        vessel
            .contents
            .retain(|p| !matches!(p.phase, Phase::Liquid | Phase::Aqueous) || p.moles.0 > grain);
        vessel.temperature = Kelvin(kelvin);
        // Crystals without a drop between them hold no heat of dilution.
        let wet = moles(&vessel, "water", Phase::Liquid) > TRACE;
        vessel.set_solution_heat(if wet {
            crate::hmix::settled_heat(&vessel)?
        } else {
            Default::default()
        });
        Some(vessel)
    }

    /// What the vessel is worth in heat against the dissolved salt at 25 °C, J.
    fn enthalpy_j(&self, vessel: &Vessel) -> Option<f64> {
        let mut keys = vec![&self.row.crystal, &self.row.dissolves];
        keys.dedup();
        let mut solids = 0.0;
        for key in keys {
            let there = moles(vessel, key, Phase::Solid);
            if there > 0.0 {
                solids -= 1000.0 * there * crate::crystallisation::dissolution_enthalpy_kj(key)?;
            }
        }
        let warmed = vessel.energy_between(Kelvin::STANDARD.0, vessel.temperature.0);
        Some(solids + warmed + vessel.excess_enthalpy_j)
    }
}

/// Whether the curve above the melting point is that of a drier hydrate, not of
/// the dry salt. What gives out heat as it dissolves dissolves less in warmer
/// water, so a dry salt that does has no rising curve. Not asked where the
/// crystal's water is too little for its salt: there a solid is left over, and
/// the dry salt stands for it.
fn follows_a_drier_hydrate(row: &Row) -> bool {
    let melts = row.crystal_melts_at();
    let waters = solubility::crystal_water(&row.crystal);
    let whole = 1000.0 / (waters * crate::constants::WATER_MOLAR_MASS_G_PER_MOL);
    let holds = |kelvin: f64| row.grams_per_kg_at(kelvin) / row.dry_g_per_mol();
    melts.is_finite()
        && holds(melts) > 0.98 * whole
        && holds(melts + 15.0) > holds(melts + 1.0)
        && crate::crystallisation::dissolution_enthalpy_kj(&row.dissolves).is_some_and(|h| h < 0.0)
}

/// A substance at rest holds more heat the warmer it is. Where dry salt
/// that dissolves as the melt warms would give out more than the warming
/// takes, the curve is not this salt's. (Where the crystal's own water is
/// short for the salt, that salt still goes in by the curve.)
pub(crate) fn dry_salt_fits(row: &Row) -> bool {
    if solubility::crystal_water(&row.dissolves) > 0.0 {
        return true;
    }
    if follows_a_drier_hydrate(row) {
        return false;
    }
    let mut vessel = Vessel::new(crate::VesselId(0), "crucible");
    vessel.deposit(SpeciesId::new(&row.crystal), Moles(1.0), Phase::Solid);
    let holds = |kelvin: f64| -> Option<f64> {
        let melt = Melt::of(&vessel)?;
        melt.enthalpy_j(&melt.vessel_at(&vessel, kelvin)?)
    };
    let warmer = [0.0, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0].map(|by| row.crystal_melts_at() + by);
    let held: Option<Vec<f64>> = warmer.into_iter().map(holds).collect();
    held.is_none_or(|held| held.windows(2).all(|pair| pair[1] > pair[0]))
}

/// Whether the heat of both the crystal and its melt was measured.
fn heat_is_known(row: &Row) -> bool {
    let waters = solubility::crystal_water(&row.crystal);
    let priced = |key: &str| crate::crystallisation::dissolution_enthalpy_kj(key).is_some();
    waters > 0.0
        && row.takes_up_water == 0.0
        && crate::electrolyte::heat_reaches(&row.ions, waters)
        && priced(&row.crystal)
        && priced(&row.dissolves)
}

/// Whether the bench melts this crystal in its own water by the rule here.
pub fn melts(key: &str) -> bool {
    solubility::rows_for_melts()
        .any(|row| row.crystal == key && row.crystal_melts_at().is_finite() && heat_is_known(row))
}

/// Dissolved particles in a kilogram of the water of a vessel this module
/// [`owns`]: for telling that its pH is nobody's to say.
pub fn particles_per_kg(vessel: &Vessel) -> Option<f64> {
    let water = moles(vessel, "water", Phase::Liquid);
    let Some(melt) = Melt::of(vessel) else {
        return mixed_melt::particles_per_kg(vessel);
    };
    if water <= TRACE {
        return None;
    }
    let ions: f64 = melt.row.ions.iter().map(|(_, count)| count).sum();
    let kg = water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
    Some(dissolved(melt.row, vessel) * ions / kg)
}

fn begins_to_melt(row: &Row, kelvin: f64) -> bool {
    kelvin >= row.crystal_melts_at() || row.share_out(kelvin) < 1.0
}

/// Whether the state of this vessel is the one [`settle`] gives, and nobody
/// else's to work out.
pub fn owns(vessel: &Vessel) -> bool {
    match Melt::of(vessel) {
        Some(melt) => {
            moles(vessel, "water", Phase::Liquid) > TRACE
                || begins_to_melt(melt.row, vessel.temperature.0)
        }
        None => mixed_melt::owns(vessel),
    }
}

/// Whether crystals form or melt here on the way from one temperature to
/// another, and carry heat with them.
pub(crate) fn changes_between(vessel: &Vessel, from: f64, to: f64) -> bool {
    match Melt::of(vessel) {
        Some(melt) => {
            let wet = moles(vessel, "water", Phase::Liquid) > TRACE;
            melt.seeded && (wet || begins_to_melt(melt.row, from.max(to)))
        }
        None => mixed_melt::changes_between(vessel, from, to),
    }
}

/// Whether how much of this solid lies in the vessel is settled here.
pub fn settles(vessel: &Vessel, key: &str) -> bool {
    match Melt::of(vessel) {
        Some(melt) => owns(vessel) && (melt.row.crystal == key || melt.row.dissolves == key),
        None => mixed_melt::settles(vessel, key),
    }
}

/// The temperature at which this crystal melts and the heat a mole takes up
/// there, J.
pub fn heat_of_melting(key: &str) -> Option<(f64, f64)> {
    let row = solubility::rows_for_melts().find(|row| row.crystal == key)?;
    let melts = row.crystal_melts_at();
    let mut vessel = Vessel::new(crate::VesselId(0), "crucible");
    vessel.deposit(SpeciesId::new(key), Moles(1.0), Phase::Solid);
    vessel.temperature = Kelvin(melts);
    let melt = Melt::to_settle(&vessel)?;
    let melted = melt.vessel_at(&vessel, melts)?;
    Some((melts, melt.enthalpy_j(&melted)? - melt.enthalpy_j(&vessel)?))
}

/// The heat, J, in a mole of this crystal with `water` more moles of water, at
/// rest at each of these temperatures.
pub fn heat_held(key: &str, water: f64, kelvins: &[f64]) -> Option<Vec<f64>> {
    let mut vessel = Vessel::new(crate::VesselId(0), "crucible");
    for (key, moles, phase) in [(key, 1.0, Phase::Solid), ("water", water, Phase::Liquid)] {
        if moles > 0.0 {
            vessel.deposit(SpeciesId::new(key), Moles(moles), phase);
        }
    }
    let melt = Melt::to_settle(&vessel)?;
    let held = |kelvin: &f64| melt.enthalpy_j(&melt.vessel_at(&vessel, *kelvin)?);
    kelvins.iter().map(held).collect()
}

/// The heat, J, that a vessel of `heat` ends a step with. `stays` is what it
/// would hold at rest at the temperature it has: during a wait the room takes, or
/// gives, its share of what lies between the two.
pub(crate) fn after_the_room(vessel: &Vessel, heat: f64, stays: f64) -> f64 {
    let kept = vessel.step_start.as_ref().map_or(1.0, |s| s.heat_kept);
    stays + kept * (heat - stays)
}

/// Bring a salt and the little water it has to the state that belongs to
/// their heat: melt what is too warm to stay a crystal, let crystallise what
/// is too cold to stay dissolved. Whether anything changed.
pub fn settle(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let Some(melt) = Melt::to_settle(vessel) else {
        return mixed_melt::settle(vessel, events);
    };
    let from = vessel.temperature;
    let crystal = |v: &Vessel| moles(v, &melt.row.crystal, Phase::Solid);
    let dissolved = moles(vessel, "water", Phase::Liquid) > TRACE;
    // Dry crystals below where they begin to melt are only crystals.
    if !dissolved && !begins_to_melt(melt.row, from.0) {
        return false;
    }
    let bath = !matches!(vessel.thermal_mode, ThermalMode::Adiabatic);
    let stays_put = || melt.enthalpy_j(&melt.vessel_at(vessel, from.0)?);
    let settled = if bath {
        melt.vessel_at(vessel, from.0)
    } else {
        let (Some(heat), Some(stays)) = (melt.enthalpy_j(vessel), stays_put()) else {
            return false;
        };
        let heat = after_the_room(vessel, heat, stays);
        let over = |kelvin: f64| -> Option<f64> {
            let there = melt.vessel_at(vessel, kelvin)?;
            Some(melt.enthalpy_j(&there)? - heat)
        };
        // More than one temperature can fit, where a salt that comes out takes
        // up heat. The vessel comes to rest at the one nearest to it.
        let Some(too_warm) = over(from.0).map(|over| over > 0.0) else {
            return false;
        };
        let (mut near, mut step) = (from.0, NEXT_K);
        let mut far = near;
        while (far - from.0).abs() < REACH_K && far > COLDEST_K {
            far = if too_warm {
                (near - step).max(COLDEST_K)
            } else {
                near + step
            };
            match over(far) {
                Some(over) if (over > 0.0) == too_warm => near = far,
                Some(_) => break,
                None => return false,
            }
            step *= 2.0;
        }
        let (mut low, mut high) = (near.min(far), near.max(far));
        for _ in 0..60 {
            let middle = 0.5 * (low + high);
            match over(middle) {
                Some(over) if over > 0.0 => high = middle,
                Some(_) => low = middle,
                None => return false,
            }
        }
        melt.vessel_at(vessel, 0.5 * (low + high))
    };
    let Some(mut settled) = settled else {
        return false;
    };
    let grown = crystal(&settled) - crystal(vessel);
    let dry = |v: &Vessel| {
        if melt.row.dissolves == melt.row.crystal {
            0.0
        } else {
            moles(v, &melt.row.dissolves, Phase::Solid)
        }
    };
    let more_dry = dry(&settled) - dry(vessel);
    let still = 1e-6 * melt.salt;
    if (settled.temperature.0 - from.0).abs() < STILL_K
        && grown.abs() < still
        && more_dry.abs() < still
    {
        return false;
    }
    settled.invalidate_aqueous_diagnostics();
    // All of the base there is belongs to the salt.
    settled.free_hydroxide = moles(&settled, BASE_EQUIVALENTS, Phase::Aqueous);
    if let Some(start) = settled.step_start.as_mut() {
        start.rebase(&vessel.contents, &settled.contents);
    }
    let id = vessel.id;
    let waters = solubility::crystal_water(&melt.row.crystal);
    let key = SpeciesId::new(&melt.row.crystal);
    let melted = begins_to_melt(melt.row, settled.temperature.0);
    if grown < -still && !melted {
        events.push(Event::Dissolved {
            vessel: id,
            species: key,
            moles: Moles(-grown),
        });
    } else if grown < -still {
        let leaves = if more_dry > still {
            SpeciesId::new(&melt.row.dissolves)
        } else {
            SpeciesId::new("water")
        };
        events.push(Event::MeltedInOwnWater {
            vessel: id,
            hydrate: key,
            remaining: leaves,
            formula_units: Moles(-grown),
            water: Moles(-grown * waters),
            at: Kelvin(melt.row.crystal_melts_at()),
        });
    } else if grown > still {
        events.push(Event::Precipitated {
            vessel: id,
            species: key,
            moles: Moles(grown),
            dry: false,
        });
    }
    if more_dry.abs() > still && (grown >= -still || !melted) {
        let species = SpeciesId::new(&melt.row.dissolves);
        let moles = Moles(more_dry.abs());
        events.push(if more_dry > 0.0 {
            Event::Precipitated {
                vessel: id,
                species,
                moles,
                dry: false,
            }
        } else {
            Event::Dissolved {
                vessel: id,
                species,
                moles,
            }
        });
    }
    if (settled.temperature.0 - from.0).abs() > 0.01 {
        events.push(Event::TemperatureChanged {
            vessel: id,
            from,
            to: settled.temperature,
        });
    }
    settled.refresh_pressure();
    *vessel = settled;
    true
}
