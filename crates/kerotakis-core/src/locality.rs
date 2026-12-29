//! Bounded vessel regions and local phase-surface observations.
//!
//! The bulk vessel remains the well-mixed chemistry compartment used by the
//! aqueous and phase solvers. This module adds only the spatial information a
//! learner can see: a local drop plume, a density layer after pouring, a cool
//! wall that collects condensate or sublimate, a mouth gas pocket, a deposit
//! zone, a local reaction front, and a buoyant gas-rise record.
//!
//! Local inventories live in `LocalRegion::products` outside `contents`, so
//! they do not silently homogenise into the bulk solution. `Vessel::mass` and
//! `ConservedLedger` include them, which keeps every transport in this module
//! mass-conserving. Transient observations carry a small bounded lifetime
//! (`ttl_s`) and are cleared by mixing/stirring or elapsed time; these are
//! editorial classroom timescales, not measured mixing or diffusion rates.

use serde::{Deserialize, Serialize};

use crate::phrase::Phrase;
use crate::species::Phase;
use crate::units::Moles;
use crate::vessel::{Portion, Vessel};

/// Editorial lifetime of a visible drop plume before it mixes away, s.
pub const DROP_PLUME_TTL_S: f64 = 8.0;
/// Editorial lifetime of refractive density streaks after a pour, s.
pub const DENSITY_LAYER_TTL_S: f64 = 20.0;
/// Editorial lifetime of a buoyant-rise recollection, s.
pub const BUOYANT_RISE_TTL_S: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionKind {
    /// A local colour cloud at the point a dropped solution enters.
    DropSite,
    /// Refractive/density stratification after pouring a denser liquid.
    DensityLayer,
    /// Condensation or sublimation on the cooler wall/end of a vessel.
    CoolWall,
    /// Gas held at the mouth of a heated delivery tube.
    MouthGas,
    /// A visible mineral haze or coating left on glass after evaporation.
    DepositZone,
    /// A localised reaction front or dark streak in a heated tube.
    ReactionFront,
    /// Buoyant escape of gas through water or from an inverted open tube.
    BuoyantEscape,
    /// A patterned luminescent surface and its rinse front.
    SurfaceLight,
    /// A washing/rinsing front moving across a substrate.
    RinseFront,
    /// An inert solid reservoir outside the aqueous solver (for example a
    /// dead-burned anhydrite that no longer rehydrates in water); still owned
    /// in the mass and element ledger, with its own observation elsewhere.
    InertSolid,
    /// Evolved product gas held locally for a bounded temperature-dependent
    /// release into the headspace (carbonate/acid gas evolution clock).
    StagedGas,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalRegion {
    pub kind: RegionKind,
    /// Stable short class, e.g. `red-cloud`, `limescale`, `hydrogen`.
    pub label: String,
    /// Matter localised in this region, outside the bulk contents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub products: Vec<Portion>,
    /// Covering/advance/saturation fraction in `0..=1`.
    #[serde(default)]
    pub progress: f64,
    /// Seconds before a transient region mixes away; `0` is persistent.
    #[serde(default)]
    pub ttl_s: f64,
    /// Free-form bounded detail used only by the generic observation rules.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

impl LocalRegion {
    pub fn new(kind: RegionKind, label: impl Into<String>) -> Self {
        Self {
            kind,
            label: label.into(),
            products: Vec::new(),
            progress: 1.0,
            ttl_s: 0.0,
            detail: String::new(),
        }
    }

    /// Only gas at the mouth is available to collect or sweep. Gas still
    /// forming in the liquid enters the headspace on its release clock.
    pub(crate) fn exposes_gas(&self) -> bool {
        self.kind == RegionKind::MouthGas
    }

    pub fn transient(mut self, ttl_s: f64) -> Self {
        self.ttl_s = ttl_s.max(0.0);
        self
    }

    pub fn with_progress(mut self, progress: f64) -> Self {
        self.progress = progress.clamp(0.0, 1.0);
        self
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn add_product(&mut self, species: crate::species::SpeciesId, moles: Moles, phase: Phase) {
        if !(moles.0.is_finite() && moles.0 > 0.0) {
            return;
        }
        if let Some(existing) = self
            .products
            .iter_mut()
            .find(|p| p.species == species && p.phase == phase)
        {
            existing.moles = Moles(existing.moles.0 + moles.0);
        } else {
            self.products.push(Portion {
                species,
                moles,
                phase,
            });
        }
    }

    pub fn product_moles(&self, species: &str) -> f64 {
        self.products
            .iter()
            .filter(|p| p.species.0 == species)
            .map(|p| p.moles.0)
            .sum()
    }

    pub fn total_product_moles(&self) -> f64 {
        self.products.iter().map(|p| p.moles.0).sum()
    }
}

/// All local matter held outside the bulk contents of one vessel.
pub fn local_portions(vessel: &Vessel) -> impl Iterator<Item = &Portion> {
    vessel
        .local_regions
        .iter()
        .flat_map(|region| region.products.iter())
}

/// Drop (or merge) a region of the same kind and label.
pub fn add_region(vessel: &mut Vessel, region: LocalRegion) {
    if let Some(existing) = vessel
        .local_regions
        .iter_mut()
        .find(|existing| existing.kind == region.kind && existing.label == region.label)
    {
        for product in region.products {
            existing.add_product(product.species, product.moles, product.phase);
        }
        existing.progress = existing.progress.max(region.progress);
        existing.ttl_s = existing.ttl_s.max(region.ttl_s);
        if !region.detail.is_empty() {
            existing.detail = region.detail;
        }
        return;
    }
    vessel.local_regions.push(region);
}

fn replace_transient(vessel: &mut Vessel, region: LocalRegion) {
    vessel
        .local_regions
        .retain(|existing| existing.kind != region.kind);
    vessel.local_regions.push(region);
}

/// Record a local acid/base cloud at the point an addition entered.
pub fn add_drop_plume(vessel: &mut Vessel, acidic: bool) {
    let (label, detail) = if acidic {
        ("red-cloud", "acidic drop")
    } else {
        ("blue-cloud", "alkaline drop")
    };
    replace_transient(
        vessel,
        LocalRegion::new(RegionKind::DropSite, label)
            .transient(DROP_PLUME_TTL_S)
            .with_detail(detail),
    );
}

/// Record temporary density/refraction streaks where a poured liquid meets a
/// liquid of different density.
pub fn add_density_layer(vessel: &mut Vessel, density_delta_g_per_ml: f64) {
    let progress = (density_delta_g_per_ml.abs() / 0.25).clamp(0.15, 1.0);
    replace_transient(
        vessel,
        LocalRegion::new(RegionKind::DensityLayer, "refractive-streaks")
            .transient(DENSITY_LAYER_TTL_S)
            .with_progress(progress)
            .with_detail(format!("{density_delta_g_per_ml:.3}")),
    );
}

/// Deposit matter on the cool wall of a heated vessel.
pub fn add_cool_wall_product(
    vessel: &mut Vessel,
    species: crate::species::SpeciesId,
    moles: Moles,
    phase: Phase,
) {
    let region = vessel
        .local_regions
        .iter_mut()
        .find(|region| region.kind == RegionKind::CoolWall);
    if let Some(region) = region {
        region.add_product(species, moles, phase);
        return;
    }
    let mut new_region = LocalRegion::new(RegionKind::CoolWall, "cool-wall");
    new_region.add_product(species, moles, phase);
    vessel.local_regions.push(new_region);
}

/// Hold evolved delivery gas at the mouth of a heated vessel.
pub fn add_mouth_gas(vessel: &mut Vessel, species: crate::species::SpeciesId, moles: Moles) {
    let region = vessel
        .local_regions
        .iter_mut()
        .find(|region| region.kind == RegionKind::MouthGas);
    if let Some(region) = region {
        region.add_product(species, moles, Phase::Gas);
        return;
    }
    let mut new_region = LocalRegion::new(RegionKind::MouthGas, "mouth-gas");
    new_region.add_product(species, moles, Phase::Gas);
    vessel.local_regions.push(new_region);
}

/// Record a mineral/haze deposit zone on glass.
pub fn add_deposit_zone(vessel: &mut Vessel, label: &str, moles: f64) {
    let progress = (moles / 5e-6).clamp(0.1, 1.0);
    if let Some(region) = vessel
        .local_regions
        .iter_mut()
        .find(|region| region.kind == RegionKind::DepositZone && region.label == label)
    {
        region.progress = region.progress.max(progress);
        return;
    }
    vessel.local_regions.push(
        LocalRegion::new(RegionKind::DepositZone, label)
            .with_progress(progress)
            .with_detail(format!("{moles:.3e}")),
    );
}

/// Record a localised reaction front in a heated precipitate.
pub fn add_reaction_front(vessel: &mut Vessel, label: &str) {
    replace_transient(
        vessel,
        LocalRegion::new(RegionKind::ReactionFront, label).transient(30.0),
    );
}

/// Record a buoyant gas escape (submerged jar tilt or open inverted tube).
pub fn add_buoyant_escape(vessel: &mut Vessel, label: &str, moles: f64) {
    replace_transient(
        vessel,
        LocalRegion::new(RegionKind::BuoyantEscape, label)
            .transient(BUOYANT_RISE_TTL_S)
            .with_detail(format!("{moles:.6e}")),
    );
}

/// Record a patterned luminescent surface and optional rinse front.
pub fn set_surface_light_pattern(vessel: &mut Vessel, rinsed: bool) {
    if let Some(region) = vessel
        .local_regions
        .iter_mut()
        .find(|region| region.kind == RegionKind::SurfaceLight)
    {
        region.label = if rinsed { "rinsed" } else { "starry" }.to_string();
        region.progress = if rinsed { 0.0 } else { 1.0 };
        return;
    }
    vessel.local_regions.push(
        LocalRegion::new(
            RegionKind::SurfaceLight,
            if rinsed { "rinsed" } else { "starry" },
        )
        .with_progress(if rinsed { 0.0 } else { 1.0 }),
    );
}

/// Clear transient optical/plume regions after mixing or stirring.
pub fn clear_transient(vessel: &mut Vessel) {
    vessel
        .local_regions
        .retain(|region| region.ttl_s <= 0.0 && region.kind != RegionKind::RinseFront);
}

/// Advance transient local state by elapsed seconds.
pub fn advance(vessel: &mut Vessel, seconds: f64) {
    if seconds <= 0.0 {
        return;
    }
    vessel.local_regions.retain_mut(|region| {
        if region.ttl_s > 0.0 {
            region.ttl_s -= seconds;
            region.ttl_s > 0.0
        } else {
            true
        }
    });
}

fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-9
}

/// Observation clauses for local regions. None of these mutate state.
pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let liquid = has_liquid(vessel);
    for region in &vessel.local_regions {
        match region.kind {
            RegionKind::DropSite => {
                if liquid {
                    if region.label == "red-cloud" {
                        out.push(Phrase::bare(
                            "look.local-red-cloud",
                            "a brief red cloud forms locally where the acidic drop enters the blue solution and disappears again when the beaker is swirled",
                        ));
                    } else {
                        out.push(Phrase::bare(
                            "look.local-blue-cloud",
                            "a brief blue cloud forms locally where the alkaline drop enters the red solution and fades as the liquid mixes",
                        ));
                    }
                }
            }
            RegionKind::DensityLayer => {
                if liquid {
                    out.push(Phrase::bare(
                        "look.density-refraction-streaks",
                        "transparent streaks appear temporarily where the poured solution and the water meet, because of their density difference and the different refraction of the two liquids",
                    ));
                }
            }
            RegionKind::CoolWall => {
                let water = region.product_moles("water") + region.product_moles("H2O");
                if water > 1e-8 {
                    out.push(Phrase::bare(
                        "look.cool-wall-water-droplets",
                        "fine droplets of condensed water collect on the cooler part of the tube",
                    ));
                }
                let ammonium_chloride = region.product_moles("NH4Cl");
                if ammonium_chloride > crate::OBSERVABLE_MOLES {
                    out.push(Phrase::bare(
                        "look.cool-wall-ammonium-chloride-coating",
                        "a white coating of ammonium chloride is deposited on the cooler part of the test tube near its opening",
                    ));
                }
                if water <= 1e-8 && ammonium_chloride <= crate::OBSERVABLE_MOLES {
                    // Generic sublimate/condensate coating for any other
                    // species captured by the cool-wall rule.
                    let has_solid = region
                        .products
                        .iter()
                        .any(|p| p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES);
                    if has_solid {
                        out.push(Phrase::bare(
                            "look.cool-wall-coating",
                            "a white coating deposits on the cooler part of the tube",
                        ));
                    }
                }
            }
            RegionKind::MouthGas => {
                let hcl = region.product_moles("HCl");
                if hcl > crate::OBSERVABLE_MOLES {
                    out.push(Phrase::bare(
                        "look.mouth-hydrogen-chloride-vapour",
                        "sharp-smelling hydrogen chloride gas fills the tube mouth with white fumes and turns moistened blue litmus paper red",
                    ));
                }
                let chlorine = region.product_moles("Cl2");
                if chlorine > crate::OBSERVABLE_MOLES && has_liquid(vessel) {
                    let indicator = vessel.contents.iter().any(|p| {
                        p.moles.0 > 1e-9
                            && matches!(
                                p.species.0.as_str(),
                                "litmus"
                                    | "litmus_ox"
                                    | "anthocyanin"
                                    | "anthocyanin_ox"
                                    | "universal_indicator"
                            )
                    });
                    if indicator {
                        out.push(Phrase::bare(
                            "look.mouth-chlorine-test-paper",
                            "a moistened indicator paper strip held in the gas opening above the heated liquid first shows a red spot where the acidic chlorine vapour reaches it, and then gradually loses its colour as chlorine bleaches the indicator",
                        ));
                    }
                }
            }
            RegionKind::DepositZone if region.label == "limescale" => {
                if region.progress >= 0.75 {
                    out.push(Phrase::bare(
                        "look.limescale-strong-haze",
                        "a noticeably stronger white haze of limescale coats the glass of the vessel",
                    ));
                } else if region.progress > 0.0 {
                    out.push(Phrase::bare(
                        "look.limescale-faint-haze",
                        "a faint white haze of limescale is visible on the glass of the vessel",
                    ));
                }
            }
            // Surface reaction water and builder-sequestered hardness are
            // tracked locally only to conserve mass; they are not visible
            // dried deposits on the glass.
            RegionKind::DepositZone
                if region.label == "reaction-water" || region.label == "sequestered-hardness" => {}
            RegionKind::DepositZone => {
                if !region.label.is_empty() && region.progress > 0.0 {
                    out.push(Phrase::bare(
                        "look.local-deposit-zone",
                        "a white deposit zone marks the glass where the solution dried",
                    ));
                }
            }
            RegionKind::ReactionFront => {
                if region.label == "dark-streaks" {
                    out.push(Phrase::bare(
                        "look.reaction-front-dark-streaks",
                        "after a few seconds of heating, dark streaks begin to form locally in the pale blue precipitate where the heated part of the tube reacts first",
                    ));
                }
            }
            RegionKind::BuoyantEscape => {
                if region.label == "air" {
                    out.push(Phrase::bare(
                        "look.submerged-air-bubbles",
                        "tilting the submerged jar lets the trapped air rise upward through the water as bubbles because air is lighter than water",
                    ));
                } else if region.label == "hydrogen" {
                    out.push(Phrase::bare(
                        "look.inverted-tube-hydrogen-buoyant-escape",
                        "hydrogen is lighter than air, so while the open-end-down collection tube is held open a little of the lighter gas rises out of the mouth and most stays in the tube",
                    ));
                }
            }
            RegionKind::SurfaceLight => {
                if region.label == "starry" {
                    out.push(Phrase::bare(
                        "look.surface-light-starry-pattern",
                        "the damp surface sparkles like a blue-green-white starry sky, with blue-glowing ferricyanide spots, green zones of medium concentration and pale white thinly populated regions",
                    ));
                } else {
                    out.push(Phrase::bare(
                        "look.surface-light-rinsed-streaks",
                        "turning on the tap water makes all the light pull away in streaks and disappear down the drain",
                    ));
                }
            }
            RegionKind::RinseFront => {
                out.push(Phrase::bare(
                    "look.surface-rinse-front",
                    "the rinse water spreads across the surface in streaks, carrying the loose material away",
                ));
            }
            RegionKind::InertSolid | RegionKind::StagedGas => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::VesselId;

    #[test]
    fn drop_plume_is_transient_and_cleared_by_stirring() {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(crate::SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
        add_drop_plume(&mut v, true);
        assert!(clauses(&v).iter().any(|p| p.key == "look.local-red-cloud"));
        advance(&mut v, DROP_PLUME_TTL_S + 1.0);
        assert!(clauses(&v).is_empty());
        add_drop_plume(&mut v, false);
        clear_transient(&mut v);
        assert!(clauses(&v).is_empty());
    }
}
