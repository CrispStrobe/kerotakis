//! KID-13: the dancing raisin — an object that rides the gas.
//!
//! K11 was the last *unreachable* row in the children's first thirty: no
//! raisin on the shelf, and no model for a bubble that attaches to an
//! object and lifts it. It is one of the two experiments on that list
//! (with oobleck) where nothing reacts: the raisin is the same raisin
//! afterwards, the water is the same water, and what changes is only
//! where the raisin is.
//!
//! ## What this claims
//!
//! One number, and it is the number the experiment is about. A raisin
//! sinks because it is denser than water — about 1.35 g/mL against 1.00.
//! To lift it, the bubbles clinging to it must add enough VOLUME to bring
//! the average density of raisin-plus-bubbles below the liquid's:
//!
//! ```text
//!   m / (V + V_gas) < ρ_liquid   ⟹   V_gas / V > (ρ_object − ρ_liquid) / ρ_liquid
//! ```
//!
//! For a raisin in plain sparkling water that is 0.35 — the bubbles have
//! to be worth about a third of the raisin's own size before it goes up,
//! which is why you can watch them gather for a while before anything
//! happens. In a dense sugar syrup the same raisin floats with no bubbles
//! at all, and the fraction is the honest way to say why: it goes
//! negative, and there is nothing to lift.
//!
//! ## What this does not claim
//!
//! No period, no bubble count, no bubble size, no nucleation-site
//! density, no rise velocity, no number of trips, and no clock — this
//! bench degasses a glass in one step, so "how long the dancing lasts" is
//! not a question it can answer. Nothing here is a two-phase flow model.
//! The claim is: this object is denser than this liquid, gas is coming
//! out of the liquid, and THIS much attached gas would lift it.

use crate::vessel::Vessel;

/// A material the bench will let ride its own bubbles.
///
/// Membership is deliberately curated rather than derived from density
/// alone. A stone is also denser than water and gas does not lift it: the
/// effect needs a surface bubbles will actually stick to, and surface
/// texture is not something any recipe here describes. So the table
/// names the objects the demonstration is done with, and says so.
#[derive(Debug, Clone, Copy)]
pub struct BubbleRider {
    /// Material recipe canonical key.
    pub material: &'static str,
    pub provenance: &'static str,
}

pub const RIDERS: &[BubbleRider] = &[BubbleRider {
    material: "raisin",
    provenance: "A raisin's wrinkled skin is a field of nucleation sites, which is why this experiment is done with raisins and not with beads. Editorial judgement (Kerotakis): membership in this table is a statement that bubbles stick to the thing, and nothing in the registry describes surface texture — so the table is short and curated rather than inferred from density",
}];

/// What the bench can say about an object sitting in a fizzing liquid.
#[derive(Debug, Clone, PartialEq)]
pub struct BubbleRide {
    /// Display name of the material.
    pub material: String,
    pub object_density_g_per_ml: f64,
    pub liquid_density_g_per_ml: f64,
    /// Attached gas volume, as a fraction of the object's own volume,
    /// needed to lift it. Zero means it floats unaided.
    pub lift_gas_fraction: f64,
}

/// The density of the liquid the object is sitting in, g/mL: everything
/// dissolved in it counts, which is why sugar syrup lifts a raisin that
/// water does not.
///
/// `Vessel::liquid_volume` deliberately excludes solute volume — the
/// solution's volume is carried by its solvent, and a dissolved solid is
/// treated as taking none. That is a fine approximation for a pH and a
/// disastrous one here: 200 g of sugar in 100 mL of water came out at
/// **2.33 g/mL**, denser than any syrup that has ever existed, because
/// all of the sugar's mass and none of its volume was counted. So the
/// solute volume is added back from each species' own density, which is
/// the same additive-volume assumption the rest of the bench uses and
/// gives 1.33 g/mL for that syrup — the number a hydrometer would read.
pub fn liquid_density_g_per_ml(vessel: &Vessel) -> Option<f64> {
    let (mass_g, volume_ml) = liquid_mass_and_volume(vessel)?;
    (volume_ml > 0.0).then(|| mass_g / volume_ml)
}

/// Standard partial molar volume of a dissolved ion at 25 degrees C, cm3/mol,
/// on the convention that H+ is zero.
///
/// Evaluated at infinite dilution from the `-Vm` parameters of the vendored
/// USGS `phreeqc.dat` (Parkhurst and Appelo 2013), rounded to 0.5 cm3/mol.
/// A negative value is real: the ion pulls water in more tightly than it
/// takes up room itself. An ion without a row there is absent here, and
/// [`ionic_volume_unaccounted`] says so.
const ION_VOLUMES_ML_PER_MOL: &[(&str, f64)] = &[
    ("H+", 0.0),
    ("Li+", -1.5),
    ("Na+", -1.5),
    ("K+", 9.0),
    ("NH4+", 18.0),
    ("Mg+2", -22.0),
    ("Ca+2", -18.0),
    ("Sr+2", -18.0),
    ("Ba+2", -13.5),
    ("Fe+2", -22.0),
    ("Cu+2", -26.5),
    ("Zn+2", -25.5),
    ("Al+3", -42.5),
    ("Pb+2", -15.5),
    ("F-", -1.5),
    ("Cl-", 18.0),
    ("Br-", 24.5),
    ("OH-", -4.0),
    // The ledger's strong-base counterpart: hydroxide.
    (crate::species::BASE_EQUIVALENTS, -4.0),
    ("NO3-", 29.5),
    ("NO2-", 25.0),
    ("SO4-2", 14.5),
    ("HSO4-", 40.5),
    ("CO3-2", -4.5),
    ("HCO3-", 24.5),
];

fn ion_volume_ml_per_mol(species: &str) -> Option<f64> {
    ION_VOLUMES_ML_PER_MOL
        .iter()
        .find(|(key, _)| *key == species)
        .map(|(_, volume)| *volume)
}

/// How much more room an ion takes in a strong solution than in a dilute
/// one, cm3/mol: the Debye-Hückel limiting law for apparent molar volumes,
/// with Redlich and Meyer's 1.868 cm3 L^1/2 mol^-3/2 for water at 25 degrees
/// C (Chem. Rev. 64 (1964) 221), shared out between the ions of a salt by
/// z²/2. Without it 20 % Epsom salt solution came out 4 % too dense.
fn crowding_ml_per_mol(charge: i32, ionic_strength: f64) -> f64 {
    0.5 * 1.868 * f64::from(charge * charge) * ionic_strength.sqrt()
}

/// Volume of the liquid with its dissolved solutes, mL. `None` without a
/// liquid.
pub fn solution_volume_ml(vessel: &Vessel) -> Option<f64> {
    liquid_mass_and_volume(vessel).map(|(_, volume)| volume)
}

fn liquid_mass_and_volume(vessel: &Vessel) -> Option<(f64, f64)> {
    let mut volume_ml = vessel.liquid_volume().0 * 1000.0;
    if volume_ml <= 0.0 {
        return None;
    }
    // mol/L, over the volume of the solvent.
    let ionic_strength = vessel
        .contents
        .iter()
        .filter(|p| p.phase == crate::species::Phase::Aqueous)
        .map(|p| {
            let charge = f64::from(crate::conductivity::ion_charge(&p.species.0));
            0.5 * charge * charge * p.moles.0
        })
        .sum::<f64>()
        / (volume_ml / 1000.0);
    let mut mass_g = 0.0;
    for portion in &vessel.contents {
        let dissolved = portion.phase == crate::species::Phase::Aqueous;
        if !dissolved && portion.phase != crate::species::Phase::Liquid {
            continue;
        }
        let Some(data) = crate::species::lookup(&portion.species) else {
            continue;
        };
        let grams = portion.moles.0 * data.molar_mass;
        mass_g += grams;
        if dissolved {
            // Without a measured volume, the registry's 1.0 g/mL ion
            // placeholder adds the salt's mass and an equal volume of
            // water, so a saturated brine reads as 1.00 g/mL and an egg
            // can never float in it.
            let partial_ml = ion_volume_ml_per_mol(&portion.species.0);
            if let Some(vm) = partial_ml {
                let charge = crate::conductivity::ion_charge(&portion.species.0);
                volume_ml += portion.moles.0 * (vm + crowding_ml_per_mol(charge, ionic_strength));
            } else if data.density > 0.0 {
                volume_ml += grams / data.density;
            }
        }
        // A melt with a sourced liquid density occupies THAT volume, not
        // the registry's (solid) one `liquid_volume` counted it at (th-004).
        if !dissolved && data.density > 0.0 {
            if let Some(pair) = crate::phase_density::pair(portion.species.0.as_str()) {
                volume_ml += grams / pair.liquid_g_per_ml
                    - grams / data.density
                        * crate::volumetrics::relative_volume(
                            &portion.species.0,
                            vessel.temperature.0,
                        );
            }
        }
    }
    Some((mass_g, volume_ml))
}

/// KID-19b: whether this liquid holds dissolved ions whose VOLUME the
/// density reading cannot account for.
///
/// Ions in the registry carry a density of exactly 1.0 g/mL: a structural
/// default, not a measurement. The common ones have a measured partial molar
/// volume above; for the rest a dissolved salt still adds its mass and an
/// equal volume of "water", so its solution reads too light.
///
/// This was found by K32 and not by the density meter's own tests, because
/// sucrose — the solute those tests used — has a real measured density and
/// happens to work. A placeholder that produces a believable number is the
/// hardest kind to see.
///
/// The reading is still worth giving: the solvent's density is right, and
/// for a molecular solute the whole answer is. What must not happen is the
/// bench claiming a brine is as light as water without saying why.
pub fn ionic_volume_unaccounted(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|portion| {
        portion.phase == crate::species::Phase::Aqueous
            && portion.moles.0 > crate::OBSERVABLE_MOLES
            && crate::conductivity::ion_charge(&portion.species.0) != 0
            && ion_volume_ml_per_mol(&portion.species.0).is_none()
    })
}

/// KID-19b: does this solid float in this liquid?
///
/// K32 asked which plastics float, and all four sat as undifferentiated
/// solids at the bottom of the beaker while the registry knew every one of
/// their densities. Nothing was missing but the comparison: KID-13 computes
/// the liquid's density and KID-19a reads the solid's, and no code put the
/// two side by side.
///
/// `None` means the question cannot be asked — no density for the species,
/// or nothing to float in. It is deliberately not "false": a solid whose
/// density the registry does not carry has not been shown to sink.
///
/// What this does NOT claim: a piece's shape, whether it is hollow, or
/// surface tension. A steel boat floats and a steel nail does not, and this
/// compares materials rather than objects — the same boundary the density
/// meter states.
///
/// The solid's density is read for the SOLID phase
/// (`phase_density::density_in_phase`): where a substance has a sourced
/// solid/liquid pair, a lump of it in its own melt is compared at two
/// measured densities, so solid paraffin sinks in molten paraffin.
pub fn floats_in(species: &crate::SpeciesId, liquid_density_g_per_ml: f64) -> Option<bool> {
    let density = crate::phase_density::density_in_phase(species, crate::species::Phase::Solid)?;
    (density > 0.0 && liquid_density_g_per_ml > 0.0).then_some(density < liquid_density_g_per_ml)
}

/// The bubble-riding reading for this vessel, if it holds a rider in a
/// liquid.
pub fn observe(vessel: &Vessel) -> Option<BubbleRide> {
    let liquid_density = liquid_density_g_per_ml(vessel)?;
    if !liquid_density.is_finite() || liquid_density <= 0.0 {
        return None;
    }
    for portion in &vessel.unresolved_materials {
        if !RIDERS
            .iter()
            .any(|rider| portion.recipe_id.ends_with(rider.material))
        {
            continue;
        }
        let Some(recipe) =
            crate::material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        else {
            continue;
        };
        let Some(object_density) = recipe.bulk_density.as_ref().map(|density| density.value) else {
            continue;
        };
        return Some(BubbleRide {
            material: recipe.name.clone(),
            object_density_g_per_ml: object_density,
            liquid_density_g_per_ml: liquid_density,
            lift_gas_fraction: ((object_density - liquid_density) / liquid_density).max(0.0),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    /// The arithmetic the experiment is about, on its own: a raisin needs
    /// about a third of its own volume in attached gas, and in a liquid
    /// dense enough it needs none.
    #[test]
    fn the_lift_fraction_is_the_density_gap_over_the_liquid() {
        let ride = |object: f64, liquid: f64| ((object - liquid) / liquid).max(0.0);
        assert!((ride(1.35, 1.0) - 0.35).abs() < 1e-12);
        // A heavy sugar syrup: the raisin floats and there is nothing for
        // the bubbles to do.
        assert_eq!(ride(1.35, 1.4), 0.0);
    }
}
