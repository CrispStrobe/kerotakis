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
//! `total = a (1 + r) + K a B / (V + K a)`, `r = K_D V_organic / V_aqueous`,
//!
//! with `a` the moles of free S in the water and `B` those of L. The layers
//! are taken as shaken: there is no rate for the crossing of the boundary.

use crate::apparatus::{
    aqueous_only_complex, extract, extract_free_solute, partition_coefficient_row,
};
use crate::bench::{try_partition_k, PartitionPrediction};
use crate::immiscible::{self, Organic};
use crate::ops::{Event, NotModelledCause};
use crate::phrase::{Phrase, Slot};
use crate::species::{self, Phase, SpeciesId};
use crate::vessel::Vessel;
use kerotakis_thermo::unifac::UnifacError;

/// The two layers of a vessel.
#[derive(Debug, Clone, PartialEq)]
pub struct Layers {
    /// What the organic layer is mostly made of.
    pub organic: &'static str,
    /// Every organic liquid, and how much of it the water holds.
    pub organics: Vec<Organic>,
    pub organic_on_top: bool,
    /// Volume of the organic layer, without what the water took of it.
    pub organic_l: f64,
    /// Volume of the water in the other layer.
    pub aqueous_l: f64,
}

/// What water holds less than this share of its own mass of stays out of the
/// books: a layer of hexane drained off leaves no trace of it in the water.
const COUNTS_AS_INSOLUBLE: f64 = 1e-3;

impl Layers {
    pub fn upper(&self) -> &'static str {
        if self.organic_on_top {
            self.organic
        } else {
            "water"
        }
    }

    pub fn lower(&self) -> &'static str {
        if self.organic_on_top {
            "water"
        } else {
            self.organic
        }
    }

    /// Whether this liquid makes up the organic layer, alone or with others.
    pub fn is_organic(&self, key: &str) -> bool {
        self.organics.iter().any(|o| o.key == key)
    }

    /// The share of a liquid that is in the water: all of the water and of
    /// whatever mixes with it, and a little of an organic liquid.
    pub fn aqueous_share_of_liquid(&self, key: &str) -> f64 {
        match self.organics.iter().find(|o| o.key == key) {
            Some(organic) => organic.in_water / organic.moles,
            None => 1.0,
        }
    }
}

/// One solute at its place between the layers.
pub(crate) struct Share {
    pub organic_moles: f64,
    pub aqueous_moles: f64,
    pub prediction: PartitionPrediction,
}

impl Share {
    pub fn aqueous_fraction(&self) -> f64 {
        let total = self.organic_moles + self.aqueous_moles;
        if total > 0.0 {
            self.aqueous_moles / total
        } else {
            1.0
        }
    }

    pub fn fraction_lower(&self, pair: &Layers) -> f64 {
        if pair.organic_on_top {
            self.aqueous_fraction()
        } else {
            1.0 - self.aqueous_fraction()
        }
    }
}

fn litres(key: &str, moles: f64) -> f64 {
    species::lookup_key(key)
        .and_then(|data| data.molar_volume_l_per_mol())
        .map_or(0.0, |molar| molar * moles)
}

/// The layers this vessel's liquids form, or `None` for one liquid.
pub fn layers(vessel: &Vessel) -> Option<Layers> {
    try_layers(vessel).ok().flatten()
}

/// The same, telling a model that has no answer from a single liquid.
pub fn try_layers(vessel: &Vessel) -> Result<Option<Layers>, UnifacError> {
    let Some(mut two) = immiscible::two_liquids(vessel) else {
        return Ok(None);
    };
    let water: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum();
    let organic = two.organics[0];
    if organic.key == "hexane" {
        // Water and hexane have a model of their own for how far their
        // temperatures reach, and it refuses beyond that.
        kerotakis_thermo::lle::try_water_hexane_lle(
            organic.moles / (organic.moles + water),
            vessel.temperature.0,
        )?;
    }
    for liquid in &mut two.organics {
        let grams = |key: &str, moles: f64| {
            species::lookup_key(key).map_or(0.0, |data| data.molar_mass * moles)
        };
        if grams(liquid.key, liquid.in_water) < COUNTS_AS_INSOLUBLE * grams("water", water) {
            liquid.in_water = 0.0;
        }
    }
    let organic_l: f64 = two
        .organics
        .iter()
        .map(|o| litres(o.key, o.moles - o.in_water))
        .sum();
    let aqueous_l = litres("water", water);
    if organic_l <= 0.0 || aqueous_l <= 0.0 {
        return Ok(None);
    }
    Ok(Some(Layers {
        organic: organic.key,
        organics: two.organics,
        organic_on_top: two.organic_on_top,
        organic_l,
        aqueous_l,
    }))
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
        &SpeciesId::new(pair.organic),
        &SpeciesId::new("water"),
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
    let organic_moles = match complex {
        Some(row) => {
            let ligand = ((row.ligand_moles)(vessel) - held).max(0.0);
            extract_free_solute(
                free,
                ligand,
                pair.aqueous_l,
                pair.organic_l,
                k,
                row.association_k_at(t_k),
                1,
            )
        }
        None => extract(free, pair.aqueous_l, pair.organic_l, k),
    }
    .organic_moles;
    Ok(Some(Share {
        organic_moles,
        aqueous_moles: dissolved - organic_moles,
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

/// Moles of dissolved `solute` that are in the organic layer; zero without
/// layers or without a coefficient.
pub fn organic_moles(vessel: &Vessel, solute: &str) -> f64 {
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
        .map_or(0.0, |share| share.organic_moles)
}

/// Moles of free `solute` the organic layer holds for each mole of it free in
/// the water: `K_D V_organic / V_aqueous`, zero without layers.
pub fn capacity_ratio(vessel: &Vessel, solute: &SpeciesId) -> f64 {
    let Some(pair) = layers(vessel) else {
        return 0.0;
    };
    try_partition_k(
        solute,
        &SpeciesId::new(pair.organic),
        &SpeciesId::new("water"),
        vessel.temperature.0,
    )
    .ok()
    .flatten()
    .map_or(0.0, |p| {
        p.k_organic_over_aqueous * pair.organic_l / pair.aqueous_l
    })
}

fn unknown_share(solute: &SpeciesId, pair: &Layers) -> Phrase {
    Phrase::new(
        "not-modeled.unknown-share-between-layers",
        "how much {species} goes over into the {solvent}: no measured distribution coefficient is on file for this pair, so all of it is counted as dissolved in the water",
        vec![
            ("species".to_string(), Slot::term("species", &solute.0)),
            ("solvent".to_string(), Slot::term("species", pair.organic)),
        ],
    )
}

/// Say where each dissolved solute stands between the layers, when that is
/// news: a share that has not moved by a percent stands and says nothing. A
/// coefficient that does not reach the vessel's temperature is said once.
pub(crate) fn announce(vessel: &mut Vessel) -> Vec<Event> {
    let said = std::mem::take(&mut vessel.layer_shares_said);
    let Some(pair) = layers(vessel) else {
        return Vec::new();
    };
    let (organic, water) = (SpeciesId::new(pair.organic), SpeciesId::new("water"));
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
                let fraction_lower = share.fraction_lower(&pair);
                if share.organic_moles <= crate::OBSERVABLE_MOLES {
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
                let Some(row) = partition_coefficient_row(solute, &organic, &water) else {
                    if crate::bench::known_to_cross(solute) {
                        standing.push((solute.clone(), None));
                        if before != Some(None) {
                            events.push(Event::not_modeled(
                                vessel.id,
                                NotModelledCause::ModelBoundary,
                                unknown_share(solute, &pair),
                            ));
                        }
                    }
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
/// are dissolved in: all of it, or the water's layer.
pub fn solution_litres(vessel: &Vessel) -> f64 {
    let all = vessel.liquid_volume().0;
    match layers(vessel) {
        Some(pair) => (all - pair.organic_l).max(0.0),
        None => all,
    }
}

type Band = (f64, f64, f64);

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
pub const HYDROCARBON_BANDS: &[(&str, &[Band])] =
    &[("I2", &[(520.0, 980.0, 36.0), (645.0, 72.0, 35.0)])];

/// Solvents that leave the molecule as free as its vapour, so that the bands
/// above hold in them. Chloroform is the weakest of the violet ones: its band
/// lies some 10 nm lower.
const SHOWS_IT_FREE: &[&str] = &[
    "hexane",
    "pentane",
    "heptane",
    "octane",
    "dodecane",
    "hexadecane",
    "cyclohexane",
    "chloroform",
];

/// Absorbance of the solutes in a hydrocarbon layer, or in a hydrocarbon that
/// is the vessel's only solvent.
pub fn hydrocarbon_absorbance(vessel: &Vessel, path_cm: f64) -> crate::spectrum::Spectrum {
    let mut out = [0.0; crate::spectrum::BANDS];
    let pair = layers(vessel);
    let litres = match &pair {
        Some(pair) if SHOWS_IT_FREE.contains(&pair.organic) => pair.organic_l,
        Some(_) => return out,
        None => match crate::vessel::nonaqueous_solvent(&vessel.contents) {
            Some(solvent) if SHOWS_IT_FREE.contains(&solvent.0.as_str()) => {
                vessel.liquid_volume().0
            }
            _ => return out,
        },
    };
    if litres <= 0.0 {
        return out;
    }
    for &(key, bands) in HYDROCARBON_BANDS {
        let moles = if pair.is_some() {
            organic_moles(vessel, key)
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

/// The colour an organic layer has from its solutes; `None` when nothing in it
/// is coloured.
pub fn organic_colour(vessel: &Vessel) -> Option<crate::species::Colour> {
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
