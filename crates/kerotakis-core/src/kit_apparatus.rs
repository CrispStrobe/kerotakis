//! Bounded apparatus observations for the corpus A glassware: inverted and
//! angled tubes held by air pressure, a siphon, a liquid-column thermometer,
//! gas-collection tubes over water, dense-gas layers, a candle jar and a
//! stoichiometric stopper warning. These are geometry/state statements over
//! the ordinary vessel inventory; the chemistry stays in the solvers.

use crate::phrase::{Phrase, Slot};
use crate::species::Phase;
use crate::vessel::{Headspace, MouthClosure, Vessel};

fn gas_moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species.0 == key)
        .map(|p| p.moles.0)
        .sum::<f64>()
        + vessel
            .dense_gas
            .iter()
            .filter(|l| l.species.0 == key)
            .map(|l| l.moles.0)
            .sum::<f64>()
}

fn dense_layer_moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .dense_gas
        .iter()
        .filter(|layer| layer.species.0 == key)
        .map(|layer| layer.moles.0)
        .sum()
}

/// The least poured gas that makes a layer: about one millilitre. The
/// trace of carbon dioxide in room air is not one.
pub const DENSE_LAYER_MIN_MOLES: f64 = 4e-5;

fn has_water(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-6
}

/// True only when the liquid actually contains H2O, not melted paraffin or
/// another non-aqueous liquid that also contributes to `liquid_volume()`.
fn has_actual_water(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .filter(|p| {
            matches!(p.phase, Phase::Aqueous | Phase::Liquid)
                && matches!(p.species.0.as_str(), "H2O" | "water" | "H2O(aq)")
        })
        .map(|p| p.moles.0)
        .sum::<f64>()
        > 1e-6
        || vessel
            .solution
            .as_ref()
            .is_some_and(|solution| solution.solvent_kg.is_some_and(|kg| kg > 1e-6))
}

fn has_coin(vessel: &Vessel) -> bool {
    vessel
        .material_objects
        .iter()
        .any(|object| object.material == "coin" || object.recipe_id == "household/coin-surrogate")
        || vessel
            .unresolved_materials
            .iter()
            .any(|portion| portion.recipe_id == "household/coin-surrogate")
}

fn total_gas_moles(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas)
        .map(|p| p.moles.0)
        .sum::<f64>()
        + vessel.dense_gas.iter().map(|l| l.moles.0).sum::<f64>()
}

/// Mean molar mass of dry air, g/mol.
const AIR_MOLAR_MASS: f64 = 28.96;

/// Whether the gas a vessel holds, taken as one mixture at the room's
/// temperature, sinks in air.
pub fn gas_heavier_than_air(vessel: &Vessel) -> bool {
    let local = vessel
        .local_regions
        .iter()
        .flat_map(|region| &region.products)
        .filter(|p| p.phase == Phase::Gas)
        .map(|p| (&p.species, p.moles.0));
    let (moles, grams) = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas)
        .map(|p| (&p.species, p.moles.0))
        .chain(vessel.dense_gas.iter().map(|l| (&l.species, l.moles.0)))
        .chain(local)
        .filter_map(|(species, n)| crate::species::lookup(species).map(|d| (n, n * d.molar_mass)))
        .fold((0.0, 0.0), |sum, row| (sum.0 + row.0, sum.1 + row.1));
    moles > 0.0 && grams / moles > AIR_MOLAR_MASS
}

pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let label = vessel.label.as_str();
    let h2 = gas_moles(vessel, "H2");
    let o2 = gas_moles(vessel, "O2");
    let co2 = gas_moles(vessel, "CO2");
    let dense_co2 = dense_layer_moles(vessel, "CO2");
    let water = has_water(vessel);
    let _ = &water;

    match label {
        // Inverted/air-pressure geometry is owned by apparatus_geometry.
        "angled_tube" => {
            if water {
                if matches!(vessel.headspace, Headspace::Sealed { .. })
                    || vessel.closure != MouthClosure::Open
                {
                    out.push(Phrase::bare(
                        "look.angled-tube-sealed",
                        "water stays in the angled tube while one opening is sealed by the finger",
                    ));
                } else {
                    out.push(Phrase::bare(
                        "look.angled-tube-released",
                        "releasing the finger lets the water flow out of the lower opening of the angled tube",
                    ));
                }
            }
        }
        "siphon" => {
            if water {
                out.push(Phrase::bare(
                    "look.siphon-flows",
                    "water siphons over the edge into the lower beaker until the supply level falls or the outlet is raised",
                ));
            }
        }
        "liquid_column_thermometer" => {
            let delta = vessel.temperature.0 - 298.15;
            if delta > 0.03 {
                out.push(Phrase::bare(
                    "look.liquid-column-rises",
                    "hand warmth expands the air and raises the liquid column in the angled tube",
                ));
            } else if delta < -0.03 {
                out.push(Phrase::bare(
                    "look.liquid-column-falls",
                    "cooling contracts the air and the liquid column sinks below its starting mark",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.liquid-column-mark",
                    "the liquid column stands at its starting mark",
                ));
            }
        }
        "collection_tube" => {
            if h2 > 1e-7 {
                out.push(Phrase::bare(
                    "look.collection-tube-hydrogen-collected",
                    "bubbles rise through the water and force water out of the inverted tube, collecting hydrogen over water",
                ));
                match vessel.closure {
                    MouthClosure::Stopper => out.push(Phrase::bare(
                        "look.collection-tube-h2-stoppered",
                        "the hydrogen is sealed under water in the first inverted tube with a stopper",
                    )),
                    MouthClosure::CottonPlug => out.push(Phrase::bare(
                        "look.collection-tube-h2-cotton",
                        "the upside-down second hydrogen tube is held with a moist cotton wad; after five to six seconds it still holds hydrogen, and lighting it gives a soft puff or blue flame as the lighter hydrogen escapes",
                    )),
                    MouthClosure::Open => out.push(Phrase::bare(
                        "look.collection-tube-h2-pop",
                        "removing the stopper exposes hydrogen at the mouth: a burning stick gives a whistling pop and a blue flame enters the tube mouth",
                    )),
                }
            } else if o2 > 1e-7
                && total_gas_moles(vessel) > 0.0
                && o2 / total_gas_moles(vessel) > 0.5
            {
                out.push(Phrase::bare(
                    "look.collection-tube-oxygen",
                    "gas bubbles rise and force water out of the inverted tube, collecting oxygen over water; the collected gas relights a glowing splint, and a glowing wooden stick lowered into it flares up brightly",
                ));
            } else if total_gas_moles(vessel) > 1e-7 && water {
                out.push(Phrase::bare(
                    "look.collection-tube-over-water",
                    "air bubbles rise and force water out of the inverted tube, collecting gas over water",
                ));
            }
            if co2 > 1e-7 && h2 <= 1e-7 && o2 <= 1e-7 {
                out.push(Phrase::bare(
                    "look.collection-tube-co2",
                    "the collected carbon dioxide fills the tube for pouring or limewater testing",
                ));
            }
        }
        "gas_jar" => {
            if dense_co2 > DENSE_LAYER_MIN_MOLES {
                out.push(Phrase::bare(
                    "look.gas-jar-dense-co2",
                    "a dense layer of carbon dioxide fills the lower part of the gas jar like an invisible liquid",
                ));
            } else if co2 > 1e-5 && co2 / total_gas_moles(vessel).max(1e-12) > 0.01 {
                out.push(Phrase::bare(
                    "look.gas-jar-co2",
                    "the gas jar is filled with collected carbon dioxide",
                ));
            }
        }
        "candle_jar" => {
            let extinguished = co2 > 1e-7
                || !vessel.flame_burning
                    && !vessel
                        .contents
                        .iter()
                        .any(|p| p.species.0 == "paraffin" && p.phase == Phase::Solid);
            if has_actual_water(vessel)
                && extinguished
                && co2 > 1e-5
                && co2 / total_gas_moles(vessel).max(1e-12) > 0.01
            {
                if has_coin(vessel) {
                    out.push(Phrase::bare(
                        "look.candle-jar-suction",
                        "the burning candle goes out, basin water is sucked up into the jar, and the coin area is left dry",
                    ));
                } else {
                    out.push(Phrase::bare(
                        "look.candle-jar-suction-no-coin",
                        "the burning candle goes out and basin water is sucked up into the jar",
                    ));
                }
            }
        }
        "tea_light" => {
            if vessel.flame_burning {
                out.push(Phrase::bare(
                    "look.tea-light-burning",
                    "a small tea-light flame burns steadily on the candle",
                ));
            } else if dense_co2 > DENSE_LAYER_MIN_MOLES || co2 > 1e-7 {
                out.push(Phrase::bare(
                    "look.tea-light-extinguished",
                    "the dense carbon dioxide poured from the side extinguishes the burning tea-light flame",
                ));
            }
        }
        _ => {}
    }

    if dense_co2 > DENSE_LAYER_MIN_MOLES && label != "gas_jar" && label != "tea_light" {
        out.push(Phrase::bare(
            "look.dense-co2-layer",
            "a dense layer of carbon dioxide lies in the lower part of the vessel like an invisible liquid and extinguishes a burning splint or match lowered into it",
        ));
    }

    // Any other poured gas that sank here, by its own name.
    if let Some(layer) = vessel
        .dense_gas
        .iter()
        .filter(|layer| {
            layer.species.0 != "CO2" && layer.moles.0 > 1e-7 && layer.moles.0 > dense_co2
        })
        .max_by(|a, b| a.moles.0.total_cmp(&b.moles.0))
    {
        if let Some(data) = crate::species::lookup(&layer.species) {
            out.push(Phrase::new(
                "look.dense-gas-layer",
                "a layer of {gas}, heavier than air, lies in the lower part of the vessel",
                vec![("gas".to_string(), Slot::term("species", data.name))],
            ));
        }
    }

    if vessel.closure == MouthClosure::Stopper && vessel.pressure.0 > 125_000.0 && has_water(vessel)
    {
        out.push(Phrase::bare(
            "look.stopper-blow-off",
            "the sealed reaction pressurises the tube and the stopper is blown out with a spray of liquid unless held firmly",
        ));
    }

    // Water vapour in a closed headspace is visible on the cooler wall as
    // droplets; the gas inventory remains whatever the solver reports.
    let water_vapour: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && matches!(p.species.0.as_str(), "water" | "H2O"))
        .map(|p| p.moles.0)
        .sum();
    if water_vapour > 1e-7 && vessel.owns_headspace_gas() {
        out.push(Phrase::bare(
            "look.condensation-droplets",
            "water vapour condenses as a coating of fine water droplets on the cooler walls of the vessel",
        ));
    }

    out
}
