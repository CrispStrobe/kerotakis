//! How a dissolved neutral solute stands between two liquid layers.
//!
//! The ledger books a solute as dissolved, not in which layer. Where it is
//! follows from the distribution coefficient, the two volumes and what else
//! in the water holds it, so it is computed here, once, and every reader
//! asks this module: the bench's own sentence, the drain, the scene, the
//! colour of each layer, the amount of solid that still dissolves, and the
//! chemistry that needs the concentration left in the water.
//!
//! For a solute S that also forms a complex SL with something that stays in
//! the water,
//!
//! `total = a (1 + r) + K a B / (V + K a)`, `r = K_D V_upper / V_lower`,
//!
//! with `a` the moles of free S in the water and `B` those of L. The layers
//! are taken as shaken: there is no rate for the crossing of the boundary.

use crate::apparatus::{
    aqueous_only_complex, extract, extract_free_solute, partition_coefficient_row,
};
use crate::bench::{try_partition_k, PartitionPrediction};
use crate::ops::{Event, NotModelledCause};
use crate::species::{self, Phase, SpeciesId};
use crate::vessel::Vessel;
use kerotakis_thermo::unifac::UnifacError;

/// The two layers of a vessel, with the volume of each solvent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layers {
    pub upper: &'static str,
    pub lower: &'static str,
    pub upper_l: f64,
    pub lower_l: f64,
}

/// One solute at its place between the layers.
pub struct Share {
    pub upper_moles: f64,
    pub lower_moles: f64,
    pub prediction: PartitionPrediction,
}

impl Share {
    pub fn fraction_lower(&self) -> f64 {
        let total = self.upper_moles + self.lower_moles;
        if total > 0.0 {
            self.lower_moles / total
        } else {
            1.0
        }
    }
}

fn solvent_litres(vessel: &Vessel, key: &str) -> Option<f64> {
    let moles: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum();
    let volume = species::lookup_key(key)?.molar_volume_l_per_mol()? * moles;
    (volume > 0.0).then_some(volume)
}

/// The layers this vessel's liquids form, or `None` for one liquid.
pub fn layers(vessel: &Vessel) -> Option<Layers> {
    let (upper, lower) = crate::solve::layered_pair(vessel)?;
    Some(Layers {
        upper,
        lower,
        upper_l: solvent_litres(vessel, upper)?,
        lower_l: solvent_litres(vessel, lower)?,
    })
}

/// Where `dissolved` moles of `solute` stand between the layers `pair`.
/// `Ok(None)`: no reviewed distribution coefficient, so it stays where it is
/// dissolved. An ion never has one.
pub(crate) fn share_between(
    vessel: &Vessel,
    pair: &Layers,
    solute: &SpeciesId,
    dissolved: f64,
) -> Result<Option<Share>, UnifacError> {
    if dissolved <= 0.0 || dissolved.is_nan() {
        return Ok(None);
    }
    let t_k = vessel.temperature.0;
    let Some(prediction) = try_partition_k(
        solute,
        &SpeciesId::new(pair.upper),
        &SpeciesId::new(pair.lower),
        t_k,
    )?
    else {
        return Ok(None);
    };
    let complex = aqueous_only_complex(solute);
    if complex.is_some_and(|row| !row.covers(t_k)) {
        return Ok(None);
    }
    // What starch holds is out of the split, with the iodide it holds.
    let held = complex.map_or(0.0, |row| (row.held_moles)(vessel).min(dissolved));
    let free = dissolved - held;
    let k = prediction.k_organic_over_aqueous;
    let upper_moles = match complex {
        Some(row) => {
            let ligand = ((row.ligand_moles)(vessel) - held).max(0.0);
            extract_free_solute(
                free,
                ligand,
                pair.lower_l,
                pair.upper_l,
                k,
                row.association_k_at(t_k),
                1,
            )
        }
        None => extract(free, pair.lower_l, pair.upper_l, k),
    }
    .organic_moles;
    Ok(Some(Share {
        upper_moles,
        lower_moles: dissolved - upper_moles,
        prediction,
    }))
}

/// Moles of dissolved `solute` in this vessel, wherever it is.
fn dissolved_moles(vessel: &Vessel, solute: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == solute && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum()
}

/// Moles of dissolved `solute` that are in the upper layer; zero without
/// layers or without a coefficient.
pub fn upper_moles(vessel: &Vessel, solute: &str) -> f64 {
    let dissolved = dissolved_moles(vessel, solute);
    if dissolved <= 0.0 {
        return 0.0;
    }
    layers(vessel)
        .and_then(|pair| {
            share_between(vessel, &pair, &SpeciesId::new(solute), dissolved)
                .ok()
                .flatten()
        })
        .map_or(0.0, |share| share.upper_moles)
}

/// Moles of free `solute` the upper layer holds for each mole of it free in
/// the lower one: `K_D V_upper / V_lower`, zero without layers.
pub fn capacity_ratio(vessel: &Vessel, solute: &SpeciesId) -> f64 {
    let Some(pair) = layers(vessel) else {
        return 0.0;
    };
    try_partition_k(
        solute,
        &SpeciesId::new(pair.upper),
        &SpeciesId::new(pair.lower),
        vessel.temperature.0,
    )
    .ok()
    .flatten()
    .map_or(0.0, |p| {
        p.k_organic_over_aqueous * pair.upper_l / pair.lower_l
    })
}

/// Say where each dissolved solute stands between the layers, when that is
/// news: a share that has not moved by a percent stands and says nothing. A
/// coefficient that does not reach the vessel's temperature is said once.
pub(crate) fn announce(vessel: &mut Vessel) -> Vec<Event> {
    let said = std::mem::take(&mut vessel.layer_shares_said);
    let Some(pair) = layers(vessel) else {
        return Vec::new();
    };
    let (upper_id, lower_id) = (SpeciesId::new(pair.upper), SpeciesId::new(pair.lower));
    let mut standing: Vec<(SpeciesId, Option<f64>)> = Vec::new();
    let mut events = Vec::new();
    for portion in &vessel.contents {
        let solute = &portion.species;
        if portion.phase != Phase::Aqueous
            || portion.moles.0 <= crate::OBSERVABLE_MOLES
            || standing.iter().any(|(s, _)| s == solute)
        {
            continue;
        }
        let before = said.iter().find(|(s, _)| s == solute).map(|(_, f)| *f);
        let share = share_between(vessel, &pair, solute, dissolved_moles(vessel, &solute.0));
        match share {
            Ok(Some(share)) => {
                let fraction_lower = share.fraction_lower();
                if share.upper_moles <= crate::OBSERVABLE_MOLES {
                    continue;
                }
                match before.flatten() {
                    Some(old) if (old - fraction_lower).abs() < 0.01 => {
                        standing.push((solute.clone(), Some(old)));
                    }
                    _ => {
                        standing.push((solute.clone(), Some(fraction_lower)));
                        events.push(Event::Partitioned {
                            vessel: vessel.id,
                            species: solute.clone(),
                            fraction_lower,
                        });
                    }
                }
            }
            Err(error) => {
                standing.push((solute.clone(), None));
                if before != Some(None) {
                    events.push(Event::not_modeled(
                        vessel.id,
                        NotModelledCause::ModelBoundary,
                        crate::bench::liquid_partition_refusal(solute, vessel.temperature.0, error),
                    ));
                }
            }
            Ok(None) => {
                let Some(row) = partition_coefficient_row(solute, &upper_id, &lower_id) else {
                    continue;
                };
                standing.push((solute.clone(), None));
                if before != Some(None) {
                    events.push(Event::not_modeled(
                        vessel.id,
                        NotModelledCause::ModelBoundary,
                        crate::bench::coefficient_temperature_refusal(row, vessel.temperature.0),
                    ));
                }
            }
        }
    }
    vessel.layer_shares_said = standing;
    events
}

/// The part of the liquid that ions and every solute without a coefficient
/// are dissolved in: all of it, or the lower layer.
pub fn solution_litres(vessel: &Vessel) -> f64 {
    let all = vessel.liquid_volume().0;
    match layers(vessel) {
        Some(pair) => (all - pair.upper_l).max(0.0),
        None => all,
    }
}

/// The visible bands of a molecule in a hydrocarbon, where they differ from the
/// one it has in water: (species, [(centre nm, epsilon L/(mol cm), sigma nm)]).
///
/// Iodine: in a hydrocarbon the molecule is as free as in its vapour, hence
/// the violet. epsilon(520 nm) = 980 L/(mol cm) in cyclohexane, Proc. Indian
/// Acad. Sci. (Chem. Sci.) 101 (1989) 89-91, as read from its abstract; in
/// heptane "~1000 at 520-540 nm", Engert et al., ACS Omega 10 (2025) 57197,
/// doi:10.1021/acsomega.5c06724. The shape is the vapour's, from the spectrum
/// the IUPAC panel recommends (MPI-Mainz UV/VIS Spectral Atlas,
/// doi:10.5194/essd-5-365-2013): half height at 483 and 567 nm, and a weak
/// second band that leaves 7 % of the height at 650 nm. That tail takes the
/// red out of a strong solution and keeps it violet.
pub const HYDROCARBON_BANDS: &[(&str, &[(f64, f64, f64)])] =
    &[("I2", &[(520.0, 980.0, 36.0), (645.0, 72.0, 35.0)])];

/// Solvents the bands above hold in.
const HYDROCARBONS: &[&str] = &["hexane"];

/// Absorbance of the solutes in a hydrocarbon layer, or in a hydrocarbon that
/// is the vessel's only solvent.
pub fn hydrocarbon_absorbance(vessel: &Vessel, path_cm: f64) -> crate::spectrum::Spectrum {
    let mut out = [0.0; crate::spectrum::BANDS];
    let pair = layers(vessel);
    let litres = match &pair {
        Some(pair) if HYDROCARBONS.contains(&pair.upper) => pair.upper_l,
        Some(_) => return out,
        None => match crate::vessel::nonaqueous_solvent(&vessel.contents) {
            Some(solvent) if HYDROCARBONS.contains(&solvent.0.as_str()) => vessel.liquid_volume().0,
            _ => return out,
        },
    };
    if litres <= 0.0 {
        return out;
    }
    for &(key, bands) in HYDROCARBON_BANDS {
        let moles = if pair.is_some() {
            upper_moles(vessel, key)
        } else {
            dissolved_moles(vessel, key)
        };
        if moles <= 0.0 {
            continue;
        }
        let band = crate::spectrum::bands(bands);
        for (total, at) in out.iter_mut().zip(band) {
            *total += at * moles / litres * path_cm;
        }
    }
    out
}

/// The colour a hydrocarbon layer has from its solutes; `None` when nothing in
/// it is coloured.
pub fn upper_colour(vessel: &Vessel) -> Option<crate::species::Colour> {
    layers(vessel)?;
    let absorbance = hydrocarbon_absorbance(vessel, crate::vessel::path_cm_for(&vessel.label));
    if absorbance.iter().all(|a| *a <= 0.0) {
        return None;
    }
    let rgb = crate::spectrum::transmitted_colour(&absorbance);
    Some(crate::species::Colour {
        r: rgb.r,
        g: rgb.g,
        b: rgb.b,
        strength: 0.0,
    })
}
