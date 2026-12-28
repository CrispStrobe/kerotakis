//! Heat of mixing on the bench, as a state function.
//!
//! The excess enthalpy is a function of what is in the vessel, so the bench
//! never integrates a path: at each settle the vessel's total is worked out
//! afresh and the difference from the stored value is released or taken up as
//! heat. Pouring the ethanol in one go or in five reaches the same
//! temperature.
//!
//! Liquids that dissolve in one another are read pair by pair from
//! measurements ([`crate::volumetrics`]), each layer by itself. A pair without
//! a measurement gives no heat, and [`unmeasured_mixing`] says so. Dissolved
//! electrolytes add what they still hold against infinite dilution
//! ([`crate::electrolyte`]).

use crate::ops::Event;
use crate::phrase::{Phrase, Slot};
use crate::solve::{Equilibrator, SolveError};
use crate::species::{Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

/// Whether the heat two liquids give off on mixing is known. Unordered: which
/// one was poured first is not a thermodynamic fact.
pub fn verified_pair(a: &str, b: &str) -> bool {
    crate::volumetrics::mixing_heat_known(a, b)
}

/// Mixing heats and the split into layers are read at this temperature, so that
/// the heat of mixing cannot move the layers that decide it.
const LAYERS_K: f64 = 298.15;

/// What is liquid or dissolved in the vessel, `(key, moles)`, one list for
/// each liquid: the watery one, and the organic one where it stands apart.
fn layers(vessel: &Vessel) -> [Vec<(&str, f64)>; 2] {
    // Pooled by species, in the order they were first met.
    let mut watery: Vec<(&str, f64)> = Vec::new();
    for p in &vessel.contents {
        if !matches!(p.phase, Phase::Liquid | Phase::Aqueous) || p.moles.0 <= 0.0 {
            continue;
        }
        let key = p.species.0.as_str();
        match watery.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 += p.moles.0,
            None => watery.push((key, p.moles.0)),
        }
    }
    let mut organic: Vec<(&str, f64)> = Vec::new();
    if watery.len() > 1 {
        for liquid in crate::immiscible::organic_layer(&watery, LAYERS_K).unwrap_or_default() {
            let apart = liquid.moles - liquid.in_water;
            if let Some(entry) = watery.iter_mut().find(|(k, _)| *k == liquid.key) {
                entry.1 -= apart;
                organic.push((liquid.key, apart));
            }
        }
    }
    [watery, organic]
}

/// The excess enthalpy of the liquids that dissolve in one another, each layer
/// by itself. An acid the water has dissolved is counted from endless dilution,
/// as the ions are: the heat of getting there belongs to the step that
/// dissolved it, and an alkali that takes the acid away must not give it back.
fn total_excess_j(vessel: &Vessel) -> f64 {
    let dissolved: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > 0.0)
        .filter_map(|p| {
            let heat = crate::volumetrics::dissolving_enthalpy_j_per_mol(&p.species.0)?;
            Some(p.moles.0 * heat)
        })
        .sum();
    let mixed: f64 = layers(vessel)
        .iter()
        .filter(|liquids| liquids.len() > 1)
        .map(|liquids| crate::volumetrics::mixing_enthalpy_j(liquids))
        .sum();
    mixed - dissolved
}

/// `x(1 − x)` of a pair from which a heat of mixing is felt. Two organic
/// liquids hold 1 to 8 kJ/mol times this, and a mole of them takes some 150 J
/// to warm by a kelvin: about one kelvin at this share.
const FELT_SHARE: f64 = 0.04;
/// And the part of its liquid the two have to make up.
const PART_OF_THE_LIQUID: f64 = 0.2;

/// Two liquids that lie mixed in the vessel in amounts where it matters and
/// of which no measurement says what heat that gives or how much room it saves.
/// Of several such pairs in one liquid the weightiest is named.
pub fn unmeasured_mixing(vessel: &Vessel) -> Vec<Phrase> {
    use crate::nonaqueous::{liquid_medium, LiquidMedium};
    use crate::volumetrics::RoomTogether;
    let mut said = Vec::new();
    for liquids in layers(vessel) {
        let whole: f64 = liquids.iter().map(|(_, moles)| moles).sum();
        let mixing: Vec<(&str, f64)> = liquids
            .into_iter()
            .filter(|(key, _)| {
                matches!(
                    liquid_medium(key),
                    Some(LiquidMedium::Water | LiquidMedium::Organic)
                )
            })
            .collect();
        let mut weightiest: Option<(f64, Phrase)> = None;
        for (i, (a, n_a)) in mixing.iter().enumerate() {
            for (b, n_b) in &mixing[i + 1..] {
                let both = n_a + n_b;
                if n_a * n_b < FELT_SHARE * both * both || both < PART_OF_THE_LIQUID * whole {
                    continue;
                }
                // Two organic liquids are taken to keep their room.
                let with_water = *a == "water" || *b == "water";
                let room = if with_water {
                    crate::volumetrics::room_together((a, *n_a), (b, *n_b))
                } else {
                    RoomTogether::Measured
                };
                let heat = !verified_pair(a, b);
                if !heat && room == RoomTogether::Measured {
                    continue;
                }
                let weight = n_a * n_b / both;
                if weightiest.as_ref().is_some_and(|(most, _)| *most >= weight) {
                    continue;
                }
                let name = |key: &str| {
                    Slot::term(
                        "species",
                        crate::species::lookup_key(key).map_or(key, |data| data.name),
                    )
                };
                // The same two in the same order, whichever was poured first.
                let (one, other) = if a < b { (a, b) } else { (b, a) };
                let slots = vec![("one".into(), name(one)), ("other".into(), name(other))];
                let phrase = match (heat, room) {
                    (true, RoomTogether::Unknown) => Phrase::new(
                        "not-modeled.mixing-heat-and-volume",
                        "what heat {one} and {other} give off or take up on mixing, and how much less room they take together, is not in this lab's tables: temperature and volume are worked out as if they did neither",
                        slots,
                    ),
                    (true, RoomTogether::Measured) => Phrase::new(
                        "not-modeled.mixing-heat",
                        "what heat {one} and {other} give off or take up on mixing is not in this lab's tables: the temperature is worked out as if it were none",
                        slots,
                    ),
                    (true, RoomTogether::MeasuredThinner) => Phrase::new(
                        "not-modeled.mixing-heat-and-rich-volume",
                        "what heat {one} and {other} give off or take up on mixing is not in this lab's tables: the temperature is worked out as if it were none. How much less room they take together was measured in thinner mixtures only: from there the saving is taken to fade evenly to none in the pure liquid",
                        slots,
                    ),
                    (false, RoomTogether::MeasuredThinner) => Phrase::new(
                        "not-modeled.mixing-rich-volume",
                        "how much less room {one} and {other} take together was measured in thinner mixtures only: from there the saving is taken to fade evenly to none in the pure liquid",
                        slots,
                    ),
                    _ => Phrase::new(
                        "not-modeled.mixing-volume",
                        "how much less room {one} and {other} take together is not in this lab's tables: the volume is the sum of the two",
                        slots,
                    ),
                };
                weightiest = Some((weight, phrase));
            }
        }
        said.extend(weightiest.map(|(_, phrase)| phrase));
    }
    said
}

/// What a solution holds beyond its parts taken apart: joules at 25 °C, and
/// the difference its ions make to the heat capacity of the water.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SolutionHeat {
    pub held_j: f64,
    pub capacity_j_per_k: f64,
}

impl SolutionHeat {
    /// The joules held at `t_k`.
    pub fn at(self, t_k: f64) -> f64 {
        self.held_j + self.capacity_j_per_k * (t_k - crate::units::Kelvin::STANDARD.0)
    }
}

/// The vessel's whole excess enthalpy: the liquids mixed with one
/// another, and what a
/// strong electrolyte still holds against infinite dilution
/// ([`crate::electrolyte`]), and what its ions make of the heat capacity.
///
/// `None` while an electrolyte has been poured in but not yet taken apart
/// into its ions. The solver that does so owns the heat of that step, and a
/// reading taken in between would book it twice.
pub fn settled_heat(vessel: &Vessel) -> Option<SolutionHeat> {
    let undissolved = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Liquid | Phase::Aqueous)
            && p.moles.0 > 0.0
            && crate::electrolyte::ions_of(&p.species.0).is_some()
    });
    if undissolved {
        return None;
    }
    let dissolved = crate::electrolyte::Solutes::of(vessel)
        .map_or(SolutionHeat::default(), |solutes| {
            solutes.heat_with(solutes.water())
        });
    Some(SolutionHeat {
        held_j: total_excess_j(vessel) + dissolved.held_j,
        ..dissolved
    })
}

/// What the solids give back that `vessel` holds more of than `before` did, J
/// at 25 C; `None` where one of them has no heat of solution.
fn crystals_gave_back(before: &Vessel, vessel: &Vessel) -> Option<f64> {
    let solid = |v: &Vessel, key: &SpeciesId| -> f64 {
        v.contents
            .iter()
            .filter(|p| p.phase == Phase::Solid && p.species == *key)
            .map(|p| p.moles.0)
            .sum()
    };
    let mut solids: Vec<&SpeciesId> = Vec::new();
    for portion in before.contents.iter().chain(&vessel.contents) {
        if portion.phase == Phase::Solid && !solids.contains(&&portion.species) {
            solids.push(&portion.species);
        }
    }
    let mut released = Some(0.0);
    for key in solids {
        let grown = solid(vessel, key) - solid(before, key);
        if grown.abs() > 1e-12 {
            let heat = crate::crystallisation::dissolution_enthalpy_kj(&key.0);
            released = released
                .zip(heat)
                .map(|(sum, kj)| sum + 1000.0 * kj * grown);
        }
    }
    released
}

/// Steps in which a temperature below the chilled one is looked for, and how
/// far below, K.
const COLDER_BY_K: f64 = 2.0;
const COLDEST_BY_K: f64 = 60.0;

/// Let what a chilled solution can no longer hold crystallise, and let the
/// crystals warm it: the temperature it comes to is the one it holds the rest
/// at. The vessel is left as it is where nothing comes out, or where the heat
/// of that is not known.
pub fn let_crystals_out(vessel: &mut Vessel) -> Vec<crate::solubility::Crystals> {
    if !matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
        || vessel.heat_capacity() <= 0.0
    {
        return Vec::new();
    }
    let chilled = vessel.temperature.0;
    let standard = crate::units::Kelvin::STANDARD.0;
    let was = vessel.energy_between(standard, chilled) + vessel.excess_enthalpy_j;
    // What has come out at `k`, and how warm that makes the vessel.
    let out_at = |k: f64| {
        let mut trial = vessel.clone();
        trial.temperature = crate::units::Kelvin(k);
        let crystals = crate::solubility::crystallise(&mut trial);
        trial.temperature = crate::units::Kelvin(chilled);
        let released = crystals_gave_back(vessel, &trial)?;
        // What nothing measured stands behind stays as it is booked.
        let measured =
            crate::electrolyte::Solutes::of(&trial).is_some_and(|s| s.heat_was_measured());
        if let Some(held) = settled_heat(&trial).filter(|_| measured) {
            trial.set_solution_heat(held);
        }
        let is = trial.energy_between(standard, chilled) + trial.excess_enthalpy_j;
        let warmed = trial.temperature_after(released + was - is);
        Some((trial, crystals, warmed))
    };
    let Some((_, crystals, hottest)) = out_at(chilled) else {
        return Vec::new();
    };
    if crystals.is_empty() {
        return Vec::new();
    }
    // The warmer it gets, the less comes out: one temperature fits.
    let (mut low, mut high) = (chilled, hottest.max(chilled));
    if hottest < chilled {
        // A salt that dissolves with warmth takes heat up as it comes out: the
        // vessel gets colder than it was chilled to, and more comes out.
        low = hottest;
        while out_at(low).is_some_and(|(_, _, warmed)| warmed < low) {
            low -= COLDER_BY_K;
            if low < chilled - COLDEST_BY_K {
                return Vec::new();
            }
        }
    }
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        match out_at(middle) {
            Some((_, _, warmed)) if warmed > middle => low = middle,
            Some(_) => high = middle,
            None => return Vec::new(),
        }
        if high - low < 1e-7 {
            break;
        }
    }
    let Some((mut trial, crystals, _)) = out_at(low) else {
        return Vec::new();
    };
    trial.temperature = crate::units::Kelvin(low);
    if let Some(start) = trial.step_start.as_mut() {
        start.rebase(&vessel.contents, &trial.contents);
    }
    *vessel = trial;
    crystals
}

/// Settle a vessel in which salt has dissolved or crystallised by a table,
/// at one temperature and without the aqueous engine: the crystals' own heat
/// and what the solution holds then. `before` is the vessel before that.
///
/// Returns whether the heat is known. Where it is not, the vessel keeps its
/// temperature, and what its solution holds is booked without one, so that no
/// later step takes that part for a change.
pub fn settle_dissolved_by_table(before: &Vessel, vessel: &mut Vessel) -> bool {
    let released = crystals_gave_back(before, vessel);
    let measured = crate::electrolyte::Solutes::of(vessel).is_some_and(|s| s.heat_was_measured());
    let Some(held) = settled_heat(vessel) else {
        return false;
    };
    let Some(released) = released.filter(|_| measured) else {
        vessel.set_solution_heat(held);
        return false;
    };
    if matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
        && vessel.heat_capacity() > 0.0
    {
        // The heats are those at 25 C, so each side is warmed from there.
        let standard = crate::units::Kelvin::STANDARD.0;
        let from = vessel.temperature.0;
        let was = before.energy_between(standard, from) + before.excess_enthalpy_j;
        vessel.set_solution_heat(held);
        let is = vessel.energy_between(standard, from) + held.held_j;
        vessel.temperature = crate::units::Kelvin(vessel.temperature_after(released + was - is));
    } else {
        vessel.set_solution_heat(held);
    }
    true
}

/// The parts of a bottled liquid as they stand in the bottle, and the heat, J,
/// they still hold there against endless dilution.
///
/// Whatever was dissolved in it dissolved long ago, and the heat of that went
/// off into the store room: a salt, an alkali or an acid comes out of the
/// bottle dissolved, not as the crystals or the neat liquid it was made from.
/// Poured from its bottle, 25 % caustic soda used to heat itself to 109 °C.
pub(crate) fn as_bottled(portions: &mut [(SpeciesId, Phase, Moles)]) -> f64 {
    let water: f64 = portions
        .iter()
        .filter(|(key, phase, _)| key.0 == "water" && *phase == Phase::Liquid)
        .map(|(_, _, moles)| moles.0)
        .sum();
    let mut held = 0.0;
    if water > 0.0 {
        for (key, phase, moles) in portions.iter_mut() {
            let ionic = crate::electrolyte::ions_of(&key.0).is_some();
            let gives_heat = crate::species::lookup(key)
                .is_some_and(|data| data.dissolution_enthalpy_kj.is_some());
            if (*phase == Phase::Solid && (ionic || gives_heat))
                || (*phase == Phase::Liquid && ionic)
            {
                *phase = Phase::Aqueous;
                held += crate::electrolyte::stock_enthalpy_j(&key.0, moles.0, water);
            }
        }
    }
    let liquids: Vec<(&str, f64)> = portions
        .iter()
        .filter(|(_, phase, moles)| *phase == Phase::Liquid && moles.0 > 0.0)
        .map(|(key, _, moles)| (key.0.as_str(), moles.0))
        .collect();
    if liquids.len() > 1 {
        held += crate::volumetrics::mixing_enthalpy_j(&liquids);
    }
    held
}

/// What liquids that condensed together hold, J: they arrive mixed, and the
/// condenser has taken the heat of that along with the rest.
pub(crate) fn condensed_together<'a>(liquids: impl Iterator<Item = (&'a SpeciesId, f64)>) -> f64 {
    let liquids: Vec<(&str, f64)> = liquids
        .filter(|(_, moles)| *moles > 0.0)
        .map(|(key, moles)| (key.0.as_str(), moles))
        .collect();
    crate::volumetrics::mixing_enthalpy_j(&liquids)
}

/// Move the excess enthalpy that left `source` with the liquid just taken
/// from it: what it held before, less what its remaining contents hold.
pub(crate) fn excess_taken_from(source: &mut Vessel) -> f64 {
    let Some(kept) = settled_heat(source) else {
        return 0.0;
    };
    let t = source.temperature.0;
    let taken = source.solution_heat().at(t) - kept.at(t);
    source.set_solution_heat(kept);
    taken
}

/// A temperature change smaller than this is applied and not announced, K.
const ANNOUNCED_K: f64 = 0.01;

/// Below this, the difference is numerical noise, not chemistry.
const OBSERVABLE_J: f64 = 0.05;
const OBSERVABLE_J_PER_K: f64 = 0.001;

/// Whether nothing but ions is mixed with the water in here.
pub(crate) fn is_only_ions(vessel: &Vessel) -> bool {
    total_excess_j(vessel) == 0.0
        && crate::electrolyte::Solutes::of(vessel).is_some_and(|s| s.has_ions())
}

/// Book the heat the solution now holds, and let the difference to what it held
/// before warm or cool the vessel.
pub(crate) fn settle(vessel: &mut Vessel) -> Vec<Event> {
    let mut events = Vec::new();
    let Some(now) = settled_heat(vessel) else {
        return events;
    };
    let from = vessel.temperature;
    let held = vessel.solution_heat();
    // Forming a more negative Hᴱ releases heat: q = −ΔHᴱ.
    let q = held.at(from.0) - now.at(from.0);
    vessel.set_solution_heat(now);
    if matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
        && vessel.heat_capacity() > 0.0
    {
        // During a wait the room makes good most of it.
        let kept = vessel.step_start.as_ref().map_or(1.0, |s| s.heat_kept);
        let to = crate::units::Kelvin(vessel.temperature_after(q * kept));
        vessel.temperature = to;
        // A solution gains or loses a little of this in almost every step;
        // what no thermometer shows is booked without a sentence.
        if (to.0 - from.0).abs() < ANNOUNCED_K {
            return events;
        }
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from,
            to,
        });
    }
    if q.abs() <= OBSERVABLE_J {
        return events;
    }
    events.push(Event::HeatOfMixing {
        vessel: vessel.id,
        joules: q,
    });
    events
}

/// Applies the heat of mixing incrementally as composition changes.
/// Runs in every stack between the mixing pass and the honesty pass.
pub struct MixingEnthalpyEquilibrator;

impl Equilibrator for MixingEnthalpyEquilibrator {
    fn name(&self) -> &'static str {
        "heat-of-mixing"
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        // Characterising a solution at a fixed temperature owns no heat.
        // Nor does this pass where nothing but ions is mixed with the water:
        // the aqueous engine comes next and settles their heat with the rest.
        crate::aqueous_continuation::whole_step_heat_available(vessel)
            && !is_only_ions(vessel)
            && settled_heat(vessel).is_some_and(|now| {
                let held = vessel.solution_heat();
                let t = vessel.temperature.0;
                (now.at(t) - held.at(t)).abs() > OBSERVABLE_J
                    || (now.capacity_j_per_k - held.capacity_j_per_k).abs() > OBSERVABLE_J_PER_K
            })
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        Ok(settle(vessel))
    }
}
