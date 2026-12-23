//! "What could I add next?", answered by trying it.
//!
//! Each candidate is added to a copy of the vessel and the copy is thrown
//! away. A candidate is offered only when the bench's own result shows
//! something a person at the counter would see: gas, a new solid or cloud, a
//! changed colour, a flame, or a temperature a hand would notice. Nothing
//! here knows any chemistry, so nothing here can promise what the engine
//! would not then do.
//!
//! What the addition does to plain water does not count, unless water is all
//! the vessel holds: milk clouds anything, and that is not news.
//!
//! A mixture that raises any hazard warning is never offered. The warning
//! belongs to someone who chose the mixture, not to a suggestion.

use crate::ops::{Event, Operator};
use crate::species::Phase;
use crate::vessel::VesselId;
use crate::{appearance, Bench};
use serde::{Deserialize, Serialize};

/// What a bystander would notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Flame,
    Fizz,
    Solid,
    Colour,
    Heat,
    Cold,
}

/// An addition the bench has tried and found worth seeing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    /// What was added, as the script grammar spells it.
    pub key: String,
    /// The command that does it to the real vessel.
    pub line: String,
    pub effects: Vec<Effect>,
    /// It takes a while to show.
    pub slow: bool,
}

/// Ordinary kitchen and school substances: (key, amount per 100 mL of
/// liquid, unit). Only the menu is chosen here, not the outcome.
pub const CANDIDATES: &[(&str, f64, &str)] = &[
    ("white_vinegar_5_percent", 30.0, "mL"),
    ("baking_soda", 3.0, "g"),
    ("red_cabbage_juice", 10.0, "mL"),
    ("CuSO4", 1.0, "g"),
    ("magnesium_ribbon", 0.2, "g"),
    ("dry_yeast", 2.0, "g"),
    ("lugol_solution_1_percent", 2.0, "mL"),
    ("washing_soda", 3.0, "g"),
    ("lemon_juice", 20.0, "mL"),
    ("CaCl2", 5.0, "g"),
    ("iron_filings", 1.0, "g"),
    ("FeCl3", 0.5, "g"),
    ("citric_acid", 4.0, "g"),
    ("phenolphthalein", 0.01, "g"),
    ("Ca(OH)2", 0.2, "g"),
    ("whole_milk", 20.0, "mL"),
    ("KI", 1.0, "g"),
    ("zinc_strip", 2.0, "g"),
    ("MnO2", 0.3, "g"),
    ("H2O2", 1.0, "g"),
    ("AgNO3", 0.3, "g"),
    ("NH3", 0.5, "g"),
    ("NaOH", 1.0, "g"),
    ("NH4NO3", 10.0, "g"),
    ("table_salt", 10.0, "g"),
];

/// Reactions of solids and living things need a moment.
const PATIENCE: &str = "1min";
/// A hand on the glass notices this much.
const WARMTH_K: f64 = 4.0;
/// Gas worth calling a fizz, litres near room temperature: 5 mL.
const FIZZ_MOLES: f64 = 2.0e-4;
/// A pinch of new solid.
const SOLID_MOLES: f64 = 2.0e-5;
/// Change of one sRGB channel that reads as another colour.
const COLOUR_STEP: i32 = 45;

/// What one trial showed.
struct Seen {
    effects: Vec<Effect>,
    /// The liquid's colour afterwards.
    colour: [u8; 3],
    solids: Vec<String>,
    warming: f64,
}

type Run<'a> = dyn FnMut(&mut Bench, Operator) -> Option<Vec<Event>> + 'a;

/// The amount for this much liquid, in the round numbers a person would
/// measure out.
fn portion(per_100_ml: f64, ml: f64) -> f64 {
    let wanted = per_100_ml * (ml / 100.0).clamp(0.1, 5.0);
    let decade = 10f64.powf(wanted.log10().floor());
    let steps = [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];
    let nearest = steps
        .into_iter()
        .min_by(|a, b| {
            let off = |s: f64| (s * decade / wanted).ln().abs();
            off(*a).total_cmp(&off(*b))
        })
        .unwrap_or(1.0);
    // Shed the binary tail so the command reads as it would be typed.
    (nearest * decade * 1e6).round() / 1e6
}

fn liquid_ml(bench: &Bench, id: VesselId) -> f64 {
    bench
        .vessels
        .iter()
        .find(|v| v.id == id)
        .map_or(0.0, |v| v.liquid_volume().0 * 1000.0)
}

fn colour_of(bench: &Bench, id: VesselId) -> [u8; 3] {
    bench
        .vessels
        .iter()
        .find(|v| v.id == id)
        .and_then(|v| appearance::observe(v).liquid)
        .map(|c| [c.r, c.g, c.b])
        .unwrap_or([255; 3])
}

fn apart(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter()
        .zip(b)
        .any(|(a, b)| (i32::from(*a) - i32::from(b)).abs() >= COLOUR_STEP)
}

/// Run one command on `bench`; `None` when it was refused, failed, spilled
/// or is dangerous.
fn trial(bench: &mut Bench, id: VesselId, line: &str, run: &mut Run<'_>) -> Option<Seen> {
    let before = colour_of(bench, id);
    let start = bench.vessels.iter().find(|v| v.id == id)?.temperature.0;
    let op = crate::script::parse_op(line).ok()??;
    let events = run(bench, op)?;
    // Nor one that makes a gas nobody should smell.
    let noxious = |species: &str| {
        crate::senses::ODORS
            .iter()
            .any(|odor| odor.species == species && odor.hazardous)
    };
    let (mut gas, mut solids, mut flame) = (0.0, Vec::new(), false);
    let mut extreme = 0.0f64;
    for event in &events {
        match event {
            Event::HazardWarning { .. }
            | Event::SafetyVeto { .. }
            | Event::SolverFailed { .. }
            | Event::SpillCreated { .. }
            | Event::SpillHazard { .. }
            | Event::Burst { .. } => return None,
            Event::GasEvolved { species, moles, .. }
                if moles.0 >= FIZZ_MOLES && noxious(&species.0) =>
            {
                return None
            }
            Event::GasEvolved { vessel, moles, .. } if *vessel == id => gas += moles.0,
            Event::Precipitated {
                vessel,
                species,
                moles,
                ..
            } if *vessel == id && moles.0 >= SOLID_MOLES => solids.push(species.0.clone()),
            Event::Plated {
                vessel,
                species,
                moles,
                ..
            } if *vessel == id && moles.0 >= SOLID_MOLES => solids.push(species.0.clone()),
            Event::Ignited { vessel, .. } if *vessel == id => flame = true,
            Event::TemperatureChanged { vessel, to, .. } if *vessel == id => {
                let change = to.0 - start;
                if change.abs() > extreme.abs() {
                    extreme = change;
                }
            }
            _ => {}
        }
    }
    let colour = colour_of(bench, id);
    let mut effects = Vec::new();
    if flame {
        effects.push(Effect::Flame);
    }
    if gas >= FIZZ_MOLES {
        effects.push(Effect::Fizz);
    }
    if !solids.is_empty() {
        effects.push(Effect::Solid);
    }
    if apart(before, colour) {
        effects.push(Effect::Colour);
    }
    if extreme >= WARMTH_K {
        effects.push(Effect::Heat);
    } else if extreme <= -WARMTH_K {
        effects.push(Effect::Cold);
    }
    Some(Seen {
        effects,
        colour,
        solids,
        warming: extreme,
    })
}

/// Whether the vessel holds water and nothing else worth naming.
fn plain_water(bench: &Bench, id: VesselId) -> bool {
    bench.vessels.iter().find(|v| v.id == id).is_some_and(|v| {
        v.contents
            .iter()
            .filter(|p| p.phase != Phase::Gas && p.moles.0 > crate::OBSERVABLE_MOLES)
            .all(|p| p.species.0 == "water")
    })
}

/// Try candidate number `index` on a copy of `id`.
///
/// `None` once the menu is exhausted or the vessel is empty; `Some(None)`
/// when this one would show nothing, is dangerous or was refused.
pub fn try_candidate(
    bench: &Bench,
    id: VesselId,
    index: usize,
    run: &mut Run<'_>,
) -> Option<Option<Suggestion>> {
    let (key, per_100_ml, unit) = *CANDIDATES.get(index)?;
    let vessel = bench.vessels.iter().find(|v| v.id == id)?;
    if vessel.is_empty() || vessel.paper_state.heated || crate::paper::is_paper(vessel) {
        return None;
    }
    Some(suggest_one(bench, id, (key, per_100_ml, unit), run))
}

/// [`try_candidate`] as both hosts put it on the wire: `done` past the end
/// of the menu, else the offer or null.
pub fn reply(outcome: Option<Option<Suggestion>>) -> serde_json::Value {
    match outcome {
        None => serde_json::json!({ "done": true, "suggestion": null }),
        Some(offer) => serde_json::json!({ "done": false, "suggestion": offer }),
    }
}

fn suggest_one(
    bench: &Bench,
    id: VesselId,
    (key, per_100_ml, unit): (&str, f64, &str),
    run: &mut Run<'_>,
) -> Option<Suggestion> {
    let ml = liquid_ml(bench, id);
    let amount = portion(per_100_ml, ml);
    let line = format!("add {id} {key} {amount}{unit}");
    let wait = format!("wait {PATIENCE}");

    let before = colour_of(bench, id);
    let mut copy = bench.clone();
    let mut seen = trial(&mut copy, id, &line, run)?;
    let mut water = control(ml);
    let mut plain = match &mut water {
        Some(water) if !plain_water(bench, id) => {
            trial(water, VesselId(0), &control_line(&line, id), run)
        }
        _ => None,
    };
    let mut effects = news(before, &seen, plain.as_ref());
    let slow = effects.is_empty();
    if slow {
        // The same comparison after a minute.
        seen = trial(&mut copy, id, &wait, run)?;
        if let (Some(water), Some(_)) = (&mut water, &plain) {
            plain = trial(water, VesselId(0), &wait, run);
        }
        effects = news(before, &seen, plain.as_ref());
    }
    (!effects.is_empty()).then(|| Suggestion {
        key: key.to_string(),
        line,
        effects,
        slow,
    })
}

/// The same volume of plain water in a vessel of its own.
fn control(ml: f64) -> Option<Bench> {
    if ml < 1.0 {
        return None;
    }
    let mut bench = Bench::new();
    let vessel = bench.vessels.first_mut()?;
    vessel.deposit(
        crate::SpeciesId::new("water"),
        crate::units::Moles(ml * 0.9970 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL),
        Phase::Liquid,
    );
    Some(bench)
}

fn control_line(line: &str, id: VesselId) -> String {
    line.replacen(&format!("add {id} "), &format!("add {} ", VesselId(0)), 1)
}

/// Whether mixing two coloured liquids gives `mixed` without a reaction:
/// each channel lies between the one that lets less light through than both
/// and the paler of the two.
fn just_a_blend(before: [u8; 3], added: [u8; 3], mixed: [u8; 3]) -> bool {
    (0..3).all(|i| {
        let (a, b, m) = (
            i32::from(before[i]),
            i32::from(added[i]),
            i32::from(mixed[i]),
        );
        m >= a * b / 255 - COLOUR_STEP && m <= a.max(b) + COLOUR_STEP
    })
}

/// The effects that plain water would not have shown too.
fn news(before: [u8; 3], seen: &Seen, plain: Option<&Seen>) -> Vec<Effect> {
    let Some(plain) = plain else {
        return seen.effects.clone();
    };
    seen.effects
        .iter()
        .copied()
        .filter(|effect| match effect {
            Effect::Colour => !just_a_blend(before, plain.colour, seen.colour),
            Effect::Solid => seen.solids.iter().any(|s| !plain.solids.contains(s)),
            Effect::Heat | Effect::Cold => (seen.warming - plain.warming).abs() >= WARMTH_K,
            other => !plain.effects.contains(other),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portions_are_round_numbers() {
        assert_eq!(portion(0.2, 99.57), 0.2);
        assert_eq!(portion(3.0, 150.0), 5.0);
        assert_eq!(portion(30.0, 20.0), 6.0);
        assert_eq!(portion(5.0, 0.0), 0.5);
    }

    #[test]
    fn a_blend_is_not_a_colour_change() {
        let (blue, clear) = ([120, 180, 230], [255, 255, 255]);
        assert!(just_a_blend(blue, clear, [165, 205, 238]));
        assert!(!just_a_blend(blue, clear, [30, 60, 190]));
        // Blue indicator turned red by a colourless acid.
        assert!(!just_a_blend(clear, [120, 90, 190], [210, 60, 80]));
    }
}
