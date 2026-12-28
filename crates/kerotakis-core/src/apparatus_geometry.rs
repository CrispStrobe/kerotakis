//! Bounded apparatus geometry, phase-surface observations and local transport.
//!
//! This module owns the geometry a kit vessel actually has when it is not just
//! a beaker: an orientation (upright, tilted, inverted), an external water
//! basin at its mouth, a porous cardboard cover that can soak through, a hot
//! end and a cooler wall, nucleation sites from boiling chips, and bounded
//! surface/gesture states such as a fabric droplet, a plaster mould, a
//! transient oil dispersion, a flame record and a cooled coating.
//!
//! The rules are generic state transitions over existing operators (`heat`,
//! `cool`, `ignite`, `stir`, `wait`, `open`, `add`). No rule keys on an
//! experiment identifier. The apparatus kind chosen at `new <kind>` only seeds
//! initial geometry (a collection tube is inverted over water, for example);
//! every observation reads the geometry state itself.
//!
//! Bounded editorial constants (classroom timescales and thresholds, not
//! measured material properties):
//! * cardboard soak-through time 60 s;
//! * buoyant H2 loss fraction 0.05 per 4 s from an open inverted tube;
//! * oil redispersion half-life 15 s without an emulsifier;
//! * thermal-shock warning when hot liquid-bearing glass is cooled by >= 20 K
//!   from >= 343 K in one step;
//! * wall capture limits (2 mmol water, 5 mmol HCl/NH4Cl) keep a visible
//!   condensation/coating zone without pretending to model heat transfer.

use serde::{Deserialize, Serialize};

use crate::locality::{self, RegionKind};
use crate::ops::{Event, Operator};
use crate::phrase::Phrase;
use crate::species::{Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::{Headspace, MouthClosure, Vessel, VesselId};

pub const COVER_SOAK_TIME_S: f64 = 60.0;
pub const THERMAL_SHOCK_MIN_START_K: f64 = 343.15;
pub const THERMAL_SHOCK_MIN_DROP_K: f64 = 20.0;
pub const OIL_REDISPERSION_HALF_LIFE_S: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ApparatusKind {
    #[default]
    Generic,
    InvertedVessel,
    CollectionTube,
    GasJar,
    CandleJar,
    Thermometer,
    Siphon,
    TeaLight,
    PaperSubstrate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    #[default]
    Upright,
    Tilted,
    Inverted,
    Horizontal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Submersion {
    /// External basin water present at the vessel mouth.
    pub basin: bool,
    /// Immersion depth of the mouth below the basin surface, m.
    #[serde(default)]
    pub mouth_depth_m: f64,
    /// External basin water inventory (not owned by this vessel; used only
    /// for geometry/observation and a bounded absorption-uptake record).
    #[serde(default)]
    pub basin_water_liters: f64,
}

impl Default for Submersion {
    fn default() -> Self {
        Self {
            basin: true,
            mouth_depth_m: 0.05,
            basin_water_liters: 0.5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PorousCover {
    pub material: String,
    #[serde(default)]
    pub soak_fraction: f64,
    #[serde(default = "default_soak_time")]
    pub soak_time_s: f64,
    #[serde(default)]
    pub breached: bool,
}

fn default_soak_time() -> f64 {
    COVER_SOAK_TIME_S
}

impl PorousCover {
    pub fn cardboard() -> Self {
        Self {
            material: "cardboard".to_string(),
            soak_fraction: 0.0,
            soak_time_s: COVER_SOAK_TIME_S,
            breached: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalGradient {
    pub hot_end_k: f64,
    pub cool_end_k: f64,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalStress {
    pub from_k: f64,
    pub to_k: f64,
    #[serde(default)]
    pub warned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoilingRegime {
    #[default]
    None,
    Superheated,
    Nucleated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IgnitionRecord {
    pub fuel: String,
    pub flame: FlameKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlameKind {
    SulfurAir,
    SulfurOxygen,
    IronSparkStream,
    SugarMeltDrip,
    EthanolBlue,
    Generic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OilDispersion {
    pub dispersed_fraction: f64,
    pub half_life_s: f64,
    #[serde(default)]
    pub was_dispersed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoldState {
    pub substrate: String,
    #[serde(default)]
    pub insert_present: bool,
    #[serde(default)]
    pub release_agent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_material: Option<String>,
    #[serde(default)]
    pub cast_solid: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricState {
    pub substrate: String,
    #[serde(default)]
    pub surfactant: bool,
    #[serde(default)]
    pub beaded: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VesselGeometry {
    #[serde(default)]
    pub kind: ApparatusKind,
    #[serde(default)]
    pub orientation: Orientation,
    #[serde(default)]
    pub tilt_degrees: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submersion: Option<Submersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<PorousCover>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thermal: Option<ThermalGradient>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub nucleation_sites: f64,
    #[serde(default)]
    pub boiling_regime: BoilingRegime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thermal_shock: Option<ThermalStress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_ignition: Option<IgnitionRecord>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub copper_colour_play: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub cooled_since_heating: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooled_coating: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub column_bubbles: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oil_dispersion: Option<OilDispersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mold: Option<MoldState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<FabricState>,
    /// Gas received from a generator that formed a visible fog/droplets in
    /// the receiver before dissolving (mass remains in ordinary contents).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received_gas_fog: Option<String>,
    /// Thin-walled narrow glass that shows bumping/superheat and thermal
    /// shock observations (test tube / collection tube / thermometer).
    #[serde(default, skip_serializing_if = "is_false")]
    pub thin_glass: bool,
    /// A copper object heated while a burning candle/tealight was present
    /// picked up a removable soot layer from the luminous diffusion flame.
    #[serde(default, skip_serializing_if = "is_false")]
    pub candle_soot: bool,
    /// Water was driven up into an inverted tube dipped in a water basin by
    /// sub-atmospheric internal pressure; cumulative uptake count and latest
    /// volume are bounded geometry observations.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub water_column_rises: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub water_column_has_risen: bool,
}

pub(crate) fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Default for VesselGeometry {
    fn default() -> Self {
        Self {
            kind: ApparatusKind::Generic,
            orientation: Orientation::Upright,
            tilt_degrees: 0.0,
            submersion: None,
            cover: None,
            thermal: None,
            nucleation_sites: 0.0,
            boiling_regime: BoilingRegime::None,
            thermal_shock: None,
            last_ignition: None,
            copper_colour_play: false,
            cooled_since_heating: false,
            cooled_coating: None,
            column_bubbles: false,
            oil_dispersion: None,
            mold: None,
            fabric: None,
            received_gas_fog: None,
            thin_glass: false,
            candle_soot: false,
            water_column_rises: 0.0,
            water_column_has_risen: false,
        }
    }
}

impl VesselGeometry {
    /// Initial geometry for a vessel created with the given kit kind.
    pub fn for_kind(label: &str) -> Self {
        let mut geometry = Self::default();
        match crate::vessel::glassware_family(label) {
            "inverted_tube" => {
                geometry.kind = ApparatusKind::InvertedVessel;
                geometry.orientation = Orientation::Inverted;
                geometry.thin_glass = true;
            }
            "collection_tube" => {
                geometry.kind = ApparatusKind::CollectionTube;
                geometry.orientation = Orientation::Inverted;
                geometry.submersion = Some(Submersion::default());
                geometry.thin_glass = true;
            }
            "gas_jar" => {
                geometry.kind = ApparatusKind::GasJar;
                geometry.orientation = Orientation::Inverted;
                geometry.submersion = Some(Submersion::default());
            }
            "candle_jar" => {
                geometry.kind = ApparatusKind::CandleJar;
            }
            "liquid_column_thermometer" => {
                geometry.kind = ApparatusKind::Thermometer;
                geometry.orientation = Orientation::Tilted;
                geometry.tilt_degrees = 35.0;
                geometry.thin_glass = true;
            }
            "siphon" => {
                geometry.kind = ApparatusKind::Siphon;
                geometry.orientation = Orientation::Tilted;
                geometry.tilt_degrees = 30.0;
                geometry.thin_glass = true;
            }
            "tea_light" => {
                geometry.kind = ApparatusKind::TeaLight;
            }
            "tube" | "flask" | "wide_flask" | "cylinder" | "angled_tube" => {
                geometry.thin_glass = !crate::foam::profile(label).is_some_and(|p| p.pet);
            }
            "paper_sheet"
            | "folded_paper"
            | "perforated_paper"
            | "filter_paper"
            | "filter_paper_strip"
            | "writing_paper_strip"
            | "paper_towel" => {
                geometry.kind = ApparatusKind::PaperSubstrate;
            }
            _ => {}
        }
        geometry
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether geometry carries a visible observation that must keep an
    /// otherwise-empty vessel out of the "nothing to see" fast path.
    pub fn has_observable_state(&self) -> bool {
        self.boiling_regime != BoilingRegime::None
            || self.thermal_shock.is_some()
            || self.last_ignition.is_some()
            || self.copper_colour_play
            || self.cooled_coating.is_some()
            || self.column_bubbles
            || self.oil_dispersion.is_some()
            || self.mold.is_some()
            || self.fabric.is_some()
            || self.received_gas_fog.is_some()
            || self.candle_soot
            || self.water_column_has_risen
    }
}

pub fn geometry_is_default(geometry: &VesselGeometry) -> bool {
    geometry.is_default()
}

pub fn invert(vessel: &mut Vessel) {
    vessel.geometry.orientation = Orientation::Inverted;
}

pub fn tilt(vessel: &mut Vessel, degrees: f64) {
    vessel.geometry.orientation = if degrees.abs() < 1e-6 {
        Orientation::Upright
    } else {
        Orientation::Tilted
    };
    vessel.geometry.tilt_degrees = degrees;
}

pub fn submerge_mouth(vessel: &mut Vessel, depth_m: f64, basin_water_liters: f64) {
    vessel.geometry.orientation = Orientation::Inverted;
    vessel.geometry.submersion = Some(Submersion {
        basin: true,
        mouth_depth_m: depth_m.max(0.0),
        basin_water_liters: basin_water_liters.max(0.0),
    });
}

pub fn set_porous_cover(vessel: &mut Vessel, material: &str, soak_time_s: f64) {
    vessel.geometry.cover = Some(PorousCover {
        material: material.to_string(),
        soak_fraction: 0.0,
        soak_time_s: soak_time_s.max(1e-6),
        breached: false,
    });
}

pub fn set_thermal_gradient(vessel: &mut Vessel, hot_end_k: f64, cool_end_k: f64) {
    vessel.geometry.thermal = Some(ThermalGradient {
        hot_end_k,
        cool_end_k,
        active: true,
    });
}

pub fn add_nucleation_sites(vessel: &mut Vessel, amount: f64) {
    if amount.is_finite() && amount > 0.0 {
        vessel.geometry.nucleation_sites += amount;
    }
}

fn moles_in(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-9
}

fn has_condensed_solid(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES)
}

fn has_material_recipe(vessel: &Vessel, needle: &str) -> bool {
    vessel
        .unresolved_materials
        .iter()
        .any(|portion| portion.recipe_id.contains(needle) || portion.material.contains(needle))
        || vessel.lots.iter().any(|lot| {
            lot.source
                .as_deref()
                .is_some_and(|source| source.contains(needle))
        })
}

fn has_surfactant(vessel: &Vessel) -> bool {
    vessel.unresolved_materials.iter().any(|portion| {
        crate::material::lookup_versioned(&portion.recipe_id, portion.recipe_version).is_some_and(
            |recipe| {
                recipe.roles.iter().any(|role| {
                    matches!(
                        role,
                        crate::material::MaterialRole::SurfaceTensionReducer { .. }
                    )
                })
            },
        )
    })
}

fn before_of(
    before: &[(VesselId, impl std::borrow::Borrow<Vessel>)],
    id: VesselId,
) -> Option<&Vessel> {
    before
        .iter()
        .find(|(candidate, _)| *candidate == id)
        .map(|(_, vessel)| vessel.borrow())
}

fn mineral_calcium_magnesium_moles(vessel: &Vessel) -> f64 {
    let keys = [
        "Ca+2", "Mg+2", "CaCO3", "Ca(OH)2", "gypsum", "CaSO4", "CaCl2",
    ];
    vessel
        .contents
        .iter()
        .filter(|p| keys.contains(&p.species.0.as_str()) || p.species.0.contains("calcium"))
        .map(|p| p.moles.0)
        .sum()
}

/// Track whether strong acid or alkaline carbonate was poured into a
/// luminol/peroxide liquor, so the pre-solve glow event and later look
/// agree about acid quenching and carbonate revival.
pub fn update_luminol_acid_quench(
    vessels: &mut [Vessel],
    op: &Operator,
    before: &[(VesselId, Vessel)],
) {
    update_luminol_acid_quench_from(vessels, op, before);
}

pub(crate) fn update_luminol_acid_quench_from(
    vessels: &mut [Vessel],
    op: &Operator,
    before: &[(VesselId, impl std::borrow::Borrow<Vessel>)],
) {
    let Operator::Decant { from, to, .. } = op else {
        return;
    };
    let source_ph = before_of(before, *from)
        .and_then(|src| src.solution.as_ref())
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite());
    let source_is_base = before_of(before, *from).is_some_and(|src| {
        source_ph.is_some_and(|p| p >= 10.0)
            || src.contents.iter().any(|p| {
                matches!(
                    p.species.0.as_str(),
                    "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "NaOH" | "KOH"
                ) && p.moles.0 > crate::OBSERVABLE_MOLES
            })
    });
    if let Some(v) = vessels.iter_mut().find(|v| v.id == *to) {
        let has_luminol = v.contents.iter().any(|p| p.species.0 == "luminol")
            || v.unresolved_materials
                .iter()
                .any(|p| p.recipe_id.contains("luminol") || p.material.contains("luminol"));
        if has_luminol {
            if source_ph.is_some_and(|p| p <= 3.0) {
                v.thermal_state.luminol_acid_quenched = true;
            } else if source_is_base {
                v.thermal_state.luminol_acid_quenched = false;
            }
        }
    }
}

/// Apply bounded geometry transitions after an operator and its solve.
pub fn after_step(
    vessels: &mut [Vessel],
    op: &Operator,
    before: &[(VesselId, Vessel)],
    events: &mut Vec<Event>,
) {
    after_step_from(vessels, op, before, events);
}

pub(crate) fn after_step_from(
    vessels: &mut [Vessel],
    op: &Operator,
    before: &[(VesselId, impl std::borrow::Borrow<Vessel>)],
    events: &mut Vec<Event>,
) {
    update_luminol_acid_quench_from(vessels, op, before);
    // Record a bounded classroom dissolution-rate observation from each
    // freshly dissolved solute added directly as a solid, using the pre-step
    // water temperature. Other steps clear the transient reading so later
    // looks do not repeat a dissolved salt's note after unrelated chemistry.
    let pure_material_add = match op {
        Operator::AddMaterial {
            recipe_id,
            recipe_version,
            ..
        } => crate::material::lookup_versioned(recipe_id, *recipe_version).is_some_and(|recipe| {
            recipe.components.len() == 1
                && recipe
                    .unresolved_fraction
                    .is_none_or(|range| range.upper <= 1e-9)
        }),
        _ => false,
    };
    let record_vessel = match op {
        Operator::Add { vessel, .. } => Some(*vessel),
        Operator::AddMaterial { vessel, .. } if pure_material_add => Some(*vessel),
        _ => None,
    };
    match op {
        Operator::Add { vessel, .. } | Operator::AddMaterial { vessel, .. } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                v.thermal_state.dissolution = None;
            }
        }
        Operator::Measure { .. } | Operator::Stir { .. } => {}
        _ => {
            for v in vessels.iter_mut() {
                v.thermal_state.dissolution = None;
            }
        }
    }
    if let Some(target_vessel) = record_vessel {
        // A reagent that dissolves while also reacting (for example copper
        // sulfate added to magnesium) is observed by its reaction, not by a
        // standalone dissolution-rate sentence; recording the rate only when
        // the step had no reaction also keeps the two addition orders in
        // corpus perturbation identical.
        let reactive_step = events.iter().any(|event| {
            matches!(
                event,
                Event::ReactionOccurred { vessel, .. }
                    | Event::Plated { vessel, .. }
                    | Event::Precipitated { vessel, .. }
                    if *vessel == target_vessel
            )
        });
        if !reactive_step {
            for event in events.iter() {
                if let Event::Dissolved {
                    vessel: id,
                    species,
                    moles,
                } = event
                {
                    if *id == target_vessel {
                        if let Some(v) = vessels.iter_mut().find(|v| v.id == *id) {
                            let temperature_k = before_of(before, *id)
                                .map(|b| b.temperature.0)
                                .unwrap_or(v.temperature.0);
                            crate::thermal_chemistry::record_dissolution(
                                v,
                                &species.0,
                                moles.0,
                                temperature_k,
                            );
                        }
                    }
                }
            }
        }
    }
    match op {
        Operator::AddMaterial {
            vessel,
            recipe_id,
            material,
            ..
        } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if recipe_id.contains("boiling-chips") || material.contains("boiling_chip") {
                    let amount = v.geometry.nucleation_sites.max(0.0);
                    add_nucleation_sites(v, 1.0 + amount);
                    // Boiling chips are a porous solid apparatus, not a
                    // suspended white cloud: mark their solid lots settled so
                    // they do not turn the water opaque.
                    for lot in &mut v.lots {
                        if lot.phase == Phase::Solid
                            && lot
                                .source
                                .as_deref()
                                .is_some_and(|s| s.contains("boiling-chips"))
                        {
                            lot.suspended_fraction = Some(0.0);
                        }
                    }
                }
                if recipe_id.contains("textile/cotton") || material.contains("cotton") {
                    v.geometry.fabric = Some(FabricState {
                        substrate: "cloth".to_string(),
                        surfactant: has_surfactant(v),
                        beaded: false,
                    });
                }
                if recipe_id.contains("dish-soap") || material.contains("dish_soap") {
                    if let Some(fabric) = v.geometry.fabric.as_mut() {
                        fabric.surfactant = true;
                    }
                }
                if recipe_id.contains("luminol") {
                    maybe_pattern_surface_light(v, None);
                }
            }
        }
        Operator::Add {
            vessel, species, ..
        } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if let Some(prev) = before_of(before, *vessel) {
                    let hot_solid = prev.temperature.0 >= 373.15
                        && prev.contents.iter().any(|p| {
                            p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
                        });
                    if hot_solid && v.liquid_volume().0 > prev.liquid_volume().0 + 1e-9 {
                        v.thermal_state.hot_contact_hiss = true;
                    }
                }
                if species.0 == "water" || species.0 == "H2O" {
                    let liquid_now = has_liquid(v);
                    if liquid_now {
                        let surfactant = has_surfactant(v);
                        if let Some(fabric) = v.geometry.fabric.as_mut() {
                            fabric.surfactant |= surfactant;
                        }
                        // Rinsing/washing a dry deposit removes the visible haze.
                        v.local_regions
                            .retain(|region| region.kind != RegionKind::DepositZone);
                    }
                }
                maybe_pattern_surface_light(v, before_of(before, *vessel));
                maybe_record_luminol_catalyst_trail(v, before_of(before, *vessel));
            }
        }
        Operator::AddSolution { vessel, .. } | Operator::Dilute { vessel, .. } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if v.geometry.fabric.is_some() {
                    let surfactant = has_surfactant(v);
                    if let Some(fabric) = v.geometry.fabric.as_mut() {
                        fabric.surfactant |= surfactant;
                    }
                }
                maybe_pattern_surface_light(v, before_of(before, *vessel));
            }
        }
        Operator::Decant { from, to, .. } => {
            let source_ph = before_of(before, *from)
                .and_then(|src| src.solution.as_ref())
                .map(|s| s.ph)
                .filter(|ph| ph.is_finite());
            let source_is_base = before_of(before, *from).is_some_and(|src| {
                source_ph.is_some_and(|p| p >= 10.0)
                    || src.contents.iter().any(|p| {
                        matches!(
                            p.species.0.as_str(),
                            "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "NaOH" | "KOH"
                        ) && p.moles.0 > crate::OBSERVABLE_MOLES
                    })
            });
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *to) {
                let has_luminol = v.contents.iter().any(|p| p.species.0 == "luminol")
                    || v.unresolved_materials
                        .iter()
                        .any(|p| p.recipe_id.contains("luminol") || p.material.contains("luminol"));
                if has_luminol {
                    if source_ph.is_some_and(|p| p <= 3.0) {
                        v.thermal_state.luminol_acid_quenched = true;
                    } else if source_is_base {
                        v.thermal_state.luminol_acid_quenched = false;
                    }
                }
            }
            // Update the mould cast if wax is poured into a plaster mould.
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *to) {
                let has_gypsum = has_gypsum_paste(v);
                let has_coin = has_material_recipe(v, "coin");
                let has_oil = has_material_recipe(v, "vegetable_oil");
                let has_wax = moles_in(v, "paraffin") > 1e-9
                    || has_material_recipe(v, "candle_wax")
                    || has_material_recipe(v, "paraffin");
                if has_gypsum {
                    let mold = v.geometry.mold.get_or_insert_with(|| MoldState {
                        substrate: "plaster".to_string(),
                        insert_present: false,
                        release_agent: false,
                        cast_material: None,
                        cast_solid: false,
                    });
                    mold.insert_present |= has_coin;
                    mold.release_agent |= has_oil;
                    if has_wax {
                        mold.cast_material = Some("candle wax".to_string());
                        mold.cast_solid = v
                            .contents
                            .iter()
                            .any(|p| p.species.0 == "paraffin" && p.phase == Phase::Solid);
                    }
                }
            }
            let _ = from;
        }
        Operator::SetClosure { vessel, closure } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if *closure == MouthClosure::Stopper
                    && v.geometry.orientation == Orientation::Inverted
                {
                    v.geometry.cover.get_or_insert_with(PorousCover::cardboard);
                }
            }
        }
        Operator::Open { vessel, .. } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if v.geometry.orientation == Orientation::Inverted {
                    if let Some(cover) = v.geometry.cover.as_mut() {
                        if !cover.breached {
                            cover.breached = true;
                            cover.soak_fraction = 1.0;
                        }
                    }
                    let before_vessel = before_of(before, *vessel);
                    let gas_before: f64 = before_vessel
                        .map(|b| {
                            b.contents
                                .iter()
                                .filter(|p| p.phase == Phase::Gas)
                                .map(|p| p.moles.0)
                                .sum()
                        })
                        .unwrap_or(0.0);
                    if v.geometry.submersion.is_some() && gas_before > 1e-7 && !has_liquid(v) {
                        locality::add_buoyant_escape(v, "air", gas_before);
                    }
                }
            }
        }
        Operator::Heat { vessel, .. } => {
            let burning_candle_source = vessels.iter().any(|other| {
                other.flame_burning
                    && matches!(
                        other.geometry.kind,
                        ApparatusKind::TeaLight | ApparatusKind::CandleJar
                    )
            }) || vessels.iter().any(|other| {
                other.id == *vessel
                    && other.flame_burning
                    && matches!(
                        other.geometry.kind,
                        ApparatusKind::TeaLight | ApparatusKind::CandleJar
                    )
            });
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                let before_vessel = before_of(before, *vessel).cloned();
                if v.geometry.thin_glass {
                    set_thermal_gradient(
                        v,
                        v.temperature.0,
                        before_vessel
                            .as_ref()
                            .map(|b| b.temperature.0.min(298.15))
                            .unwrap_or(298.15),
                    );
                }
                if burning_candle_source
                    && before_vessel.as_ref().is_some_and(|b| {
                        b.contents.iter().any(|p| {
                            p.species.0 == "Cu"
                                && p.phase == Phase::Solid
                                && p.moles.0 > crate::OBSERVABLE_MOLES
                        })
                    })
                {
                    v.geometry.candle_soot = true;
                }
                let was_liquid = before_vessel
                    .as_ref()
                    .is_some_and(|b| b.liquid_volume().0 > 1e-6);
                if v.geometry.thin_glass && v.temperature.0 >= 365.0 && has_liquid(v) {
                    v.geometry.boiling_regime = if v.geometry.nucleation_sites > 0.0 {
                        BoilingRegime::Nucleated
                    } else {
                        BoilingRegime::Superheated
                    };
                }
                if before_vessel.as_ref().is_some_and(|b| {
                    b.contents
                        .iter()
                        .any(|p| p.species.0 == "Cu" && p.phase == Phase::Solid)
                }) && moles_in(v, "CuO") > crate::OBSERVABLE_MOLES
                    && v.temperature.0 > 500.0
                {
                    v.geometry.copper_colour_play = true;
                }
                if let Some(b) = before_vessel.as_ref() {
                    let copper_basic = |candidate: &Vessel| {
                        candidate.contents.iter().any(|p| {
                            p.phase == Phase::Solid
                                && p.moles.0 > crate::OBSERVABLE_MOLES
                                && matches!(
                                    p.species.0.as_str(),
                                    "Cu(OH)2" | "Cu2(OH)2CO3" | "malachite"
                                )
                        })
                    };
                    let copper_hydroxide_before = copper_basic(b);
                    let copper_hydroxide_after = copper_basic(v);
                    if copper_hydroxide_before && copper_hydroxide_after && v.temperature.0 > 300.0
                    {
                        locality::add_reaction_front(v, "dark-streaks");
                    } else if !copper_hydroxide_after {
                        v.local_regions
                            .retain(|region| region.kind != RegionKind::ReactionFront);
                    }
                }
                // Dry mineral residue leaves a visible haze on the glass.
                if was_liquid && !has_liquid(v) {
                    let mineral = mineral_calcium_magnesium_moles(v);
                    if mineral > 1e-9 {
                        locality::add_deposit_zone(v, "limescale", mineral);
                    }
                }
            }
        }
        Operator::Cool { vessel, .. } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                let before_vessel = before_of(before, *vessel).cloned();
                let Some(b) = before_vessel else {
                    return;
                };
                let drop = b.temperature.0 - v.temperature.0;
                if v.geometry.thin_glass
                    && b.temperature.0 >= THERMAL_SHOCK_MIN_START_K
                    && drop >= THERMAL_SHOCK_MIN_DROP_K
                    && b.liquid_volume().0 > 1e-6
                {
                    v.geometry.thermal_shock = Some(ThermalStress {
                        from_k: b.temperature.0,
                        to_k: v.temperature.0,
                        warned: true,
                    });
                }
                if v.geometry.kind == ApparatusKind::Thermometer
                    && (drop >= 10.0 || v.temperature.0 < 278.0)
                {
                    v.geometry.column_bubbles = true;
                }
                if v.temperature.0 < 363.0 {
                    v.geometry.boiling_regime = BoilingRegime::None;
                }
                v.geometry.copper_colour_play = false;
                if v.geometry.thermal.is_some() {
                    v.geometry.cooled_since_heating = true;
                    let copper_or_oxide = moles_in(v, "CuO") > crate::OBSERVABLE_MOLES
                        || moles_in(v, "Cu") > crate::OBSERVABLE_MOLES;
                    if v.geometry.candle_soot && copper_or_oxide {
                        v.geometry.cooled_coating = Some("C".to_string());
                    } else if moles_in(v, "CuO") > crate::OBSERVABLE_MOLES {
                        v.geometry.cooled_coating = Some("CuO".to_string());
                    } else if v
                        .contents
                        .iter()
                        .any(|p| p.species.0 == "C" && p.phase == Phase::Solid)
                    {
                        v.geometry.cooled_coating = Some("C".to_string());
                    }
                }
            }
        }
        Operator::Ignite { vessel } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                let Some(b) = before_of(before, *vessel) else {
                    return;
                };
                let before_sulfur = b
                    .contents
                    .iter()
                    .any(|p| p.species.0 == "S" && p.moles.0 > crate::OBSERVABLE_MOLES);
                let before_iron_filings = b.lots.iter().any(|lot| {
                    lot.species.0 == "Fe"
                        && lot
                            .source
                            .as_deref()
                            .is_some_and(|s| s.contains("iron-filings"))
                }) || has_material_recipe(b, "iron_filings");
                let before_sugar = b.contents.iter().any(|p| {
                    matches!(
                        p.species.0.as_str(),
                        "sucrose" | "table_sugar" | "C12H22O11"
                    )
                });
                let before_copper = b
                    .contents
                    .iter()
                    .any(|p| p.species.0 == "Cu" && p.phase == Phase::Solid);
                if before_sulfur {
                    let oxygen_added = moles_in(b, "O2") > 5e-4
                        || b.contents.iter().any(|p| {
                            p.species.0 == "O2" && p.phase == Phase::Gas && p.moles.0 > 5e-4
                        });
                    v.geometry.last_ignition = Some(IgnitionRecord {
                        fuel: "sulfur".to_string(),
                        flame: if oxygen_added {
                            FlameKind::SulfurOxygen
                        } else {
                            FlameKind::SulfurAir
                        },
                    });
                } else if before_iron_filings {
                    v.geometry.last_ignition = Some(IgnitionRecord {
                        fuel: "iron filings".to_string(),
                        flame: FlameKind::IronSparkStream,
                    });
                } else if before_sugar && moles_in(v, "C") > crate::OBSERVABLE_MOLES {
                    v.geometry.last_ignition = Some(IgnitionRecord {
                        fuel: "sugar".to_string(),
                        flame: FlameKind::SugarMeltDrip,
                    });
                } else if before_copper {
                    v.geometry.last_ignition = Some(IgnitionRecord {
                        fuel: "copper".to_string(),
                        flame: FlameKind::Generic,
                    });
                } else if b.contents.iter().any(|p| {
                    matches!(p.species.0.as_str(), "ethanol" | "methanol")
                        && p.moles.0 > crate::OBSERVABLE_MOLES
                }) {
                    v.geometry.last_ignition = Some(IgnitionRecord {
                        fuel: "ethanol".to_string(),
                        flame: FlameKind::EthanolBlue,
                    });
                }
            }
        }
        Operator::Stir {
            vessel,
            rpm,
            seconds,
        } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if *rpm > 50.0 && *seconds > 0.0 {
                    crate::thermal_chemistry::mark_dissolution_mixed(v);
                }
                locality::clear_transient(v);
                v.local_regions
                    .retain(|region| region.kind != RegionKind::DropSite);
                let luminol = v
                    .unresolved_materials
                    .iter()
                    .any(|p| p.recipe_id.contains("luminol") || p.material.contains("luminol"))
                    || v.contents.iter().any(|p| p.species.0 == "luminol");
                let dark_copper = v.contents.iter().any(|p| {
                    p.phase == Phase::Solid
                        && p.moles.0 > crate::OBSERVABLE_MOLES
                        && matches!(p.species.0.as_str(), "CuO" | "Cu(OH)2")
                });
                if luminol && dark_copper && *rpm > 50.0 && *seconds > 0.0 {
                    v.thermal_state.luminol_copper_stirred = true;
                    for lot in &mut v.lots {
                        if lot.phase == Phase::Solid
                            && matches!(lot.species.0.as_str(), "CuO" | "Cu(OH)2")
                        {
                            lot.suspended_fraction = Some(0.0);
                        }
                    }
                }
                // A surfactant-free oil/water pair disperses only
                // temporarily when mechanically shaken/stirred.
                let has_oil = !crate::material::immiscible_liquid_layers(v).is_empty();
                if has_oil
                    && crate::emulsion::observe(v).is_none()
                    && !has_surfactant(v)
                    && *rpm > 50.0
                    && *seconds > 0.0
                {
                    let fraction = ((*rpm / 500.0) * (*seconds / 10.0)).clamp(0.0, 0.65);
                    v.geometry.oil_dispersion = Some(OilDispersion {
                        dispersed_fraction: fraction.max(0.25),
                        half_life_s: OIL_REDISPERSION_HALF_LIFE_S,
                        was_dispersed: true,
                    });
                }
            }
        }
        Operator::Wait { seconds } => {
            for v in vessels.iter_mut() {
                locality::advance(v, seconds.max(0.0));
                // A held mouth gas vents/absorbs once time passes.
                let mut vented = Vec::new();
                for region in &mut v.local_regions {
                    if region.kind == RegionKind::MouthGas {
                        for portion in region.products.drain(..) {
                            if portion.phase == Phase::Gas && portion.moles.0 > 0.0 {
                                vented.push((portion.species, portion.moles.0));
                            }
                        }
                    }
                }
                v.local_regions.retain(|region| {
                    !(region.kind == RegionKind::MouthGas && region.products.is_empty())
                });
                for (species, moles) in vented {
                    events.push(Event::GasEvolved {
                        vessel: v.id,
                        species,
                        moles: Moles(moles),
                    });
                }
                let wet = has_liquid(v);
                if let Some(cover) = v.geometry.cover.as_mut() {
                    if !cover.breached && wet {
                        cover.soak_fraction = (cover.soak_fraction
                            + seconds.max(0.0) / cover.soak_time_s)
                            .clamp(0.0, 1.0);
                        if cover.soak_fraction >= 1.0 {
                            cover.breached = true;
                        }
                    }
                }
                if let Some(dispersion) = v.geometry.oil_dispersion.as_mut() {
                    let decay = (-std::f64::consts::LN_2 * seconds.max(0.0)
                        / dispersion.half_life_s.max(1e-6))
                    .exp();
                    dispersion.dispersed_fraction *= decay;
                    if dispersion.dispersed_fraction <= 1e-6 {
                        dispersion.dispersed_fraction = 0.0;
                    }
                }
                // Buoyant loss of a light gas from an open-end-down tube.
                if v.geometry.orientation == Orientation::Inverted
                    && v.closure == MouthClosure::Open
                    && (v.owns_headspace_gas() || v.headspace_volume().is_some())
                    && *seconds > 0.0
                {
                    let mut released = Vec::new();
                    for portion in v.contents.iter_mut() {
                        if portion.phase == Phase::Gas
                            && matches!(portion.species.0.as_str(), "H2" | "He" | "CH4")
                        {
                            let fraction = (0.05 * seconds / 4.0).clamp(0.0, 0.35);
                            let take = portion.moles.0 * fraction;
                            if take > 0.0 {
                                portion.moles = Moles(portion.moles.0 - take);
                                released.push((portion.species.clone(), take));
                            }
                        }
                    }
                    v.contents.retain(|p| p.moles.0 > 1e-15);
                    if !released.is_empty() {
                        let total: f64 = released.iter().map(|(_, n)| *n).sum();
                        v.refresh_pressure();
                        locality::add_buoyant_escape(v, "hydrogen", total);
                        for (species, moles) in released {
                            events.push(Event::GasEvolved {
                                vessel: v.id,
                                species,
                                moles: Moles(moles),
                            });
                        }
                    }
                }
            }
        }
        _ => {}
    }

    if matches!(
        op,
        Operator::Add { .. } | Operator::AddMaterial { .. } | Operator::Stir { .. }
    ) {
        for v in vessels.iter_mut() {
            crate::thermal_chemistry::stage_carbonate_acid_gas(v, events);
        }
    }
    for v in vessels.iter_mut() {
        crate::thermal_chemistry::peroxide_deepens_trace_hexacyanoferrate(v, events);
    }
    // The small sulfur flame in a combustion spoon is a transient event:
    // keep it through the immediate `look`, but clear it on later operations
    // once the experiment moves on.
    let keep_flame = matches!(op, Operator::BurnSpoon { .. } | Operator::Ignite { .. })
        || matches!(
            op,
            Operator::Measure {
                instrument: crate::ops::Instrument::Eyes,
                ..
            }
        );
    if !keep_flame {
        for v in vessels.iter_mut() {
            if v.geometry
                .last_ignition
                .as_ref()
                .is_some_and(|ignition| ignition.fuel == "sulfur")
            {
                v.geometry.last_ignition = None;
            }
        }
    }

    // Apply thermal/shape/light state that is easier to read from the final
    // vessel contents than from the operator.
    for v in vessels.iter_mut() {
        // The cool-wall/mouth capture applies to vessels that were heated
        // this step, or that carry an active thermal gradient and evolve a
        // condensable gas during this solve.
        if !matches!(op, Operator::Wait { .. })
            && v.geometry.thermal.as_ref().is_some_and(|t| t.active)
        {
            capture_evolved_gases(v, events);
        }
        let coin = has_material_recipe(v, "coin");
        let oil = has_material_recipe(v, "vegetable_oil");
        if has_gypsum_paste(v) && (coin || oil) {
            let mold = v.geometry.mold.get_or_insert_with(|| MoldState {
                substrate: "plaster".to_string(),
                insert_present: false,
                release_agent: false,
                cast_material: None,
                cast_solid: false,
            });
            mold.insert_present |= coin;
            mold.release_agent |= oil;
        }
    }
}

fn has_gypsum_paste(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && (p.species.0.contains("gypsum")
                || crate::species::lookup(&p.species).is_some_and(|d| d.formula.contains("CaSO4")))
    }) && has_liquid(vessel)
}

/// Adding potassium hexacyanoferrate(III) to an already alkaline
/// luminol/peroxide liquid leaves a bounded transient local glow trail as
/// the catalyst crystals sink and dissolve. The trail is a local optical
/// region only; the crystal mass/photochemistry is not inventing new
/// chemistry here.
fn maybe_record_luminol_catalyst_trail(vessel: &mut Vessel, before: Option<&Vessel>) {
    let luminol = vessel
        .unresolved_materials
        .iter()
        .any(|p| p.recipe_id.contains("luminol") || p.material.contains("luminol"))
        || vessel.contents.iter().any(|p| p.species.0 == "luminol");
    let peroxide = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "H2O2" && matches!(p.phase, Phase::Liquid | Phase::Aqueous));
    let is_ferricyanide = |k: &str| matches!(k, "Fe(CN)6-3" | "K3Fe(CN)6" | "Na3Fe(CN)6");
    let before_ferri = before
        .map(|b| {
            let mut total = b
                .contents
                .iter()
                .filter(|p| is_ferricyanide(&p.species.0))
                .map(|p| p.moles.0)
                .sum::<f64>();
            if let Some(solution) = &b.solution {
                if let Some(kg) = solution.solvent_kg.filter(|kg| kg.is_finite() && *kg > 0.0) {
                    total += solution
                        .species
                        .iter()
                        .filter(|sp| is_ferricyanide(&sp.name))
                        .map(|sp| sp.molality.max(0.0) * kg)
                        .sum::<f64>();
                }
            }
            total
        })
        .unwrap_or(0.0);
    let mut now_ferri = vessel
        .contents
        .iter()
        .filter(|p| is_ferricyanide(&p.species.0))
        .map(|p| p.moles.0)
        .sum::<f64>();
    if let Some(solution) = &vessel.solution {
        if let Some(kg) = solution.solvent_kg.filter(|kg| kg.is_finite() && *kg > 0.0) {
            now_ferri += solution
                .species
                .iter()
                .filter(|sp| is_ferricyanide(&sp.name))
                .map(|sp| sp.molality.max(0.0) * kg)
                .sum::<f64>();
        }
    }
    if luminol
        && peroxide
        && now_ferri > before_ferri + crate::OBSERVABLE_MOLES
        && crate::chemiluminescence::observe(vessel).is_some()
    {
        locality::add_reaction_front(vessel, "luminol-crystal-trail");
    }
}

fn maybe_pattern_surface_light(vessel: &mut Vessel, before: Option<&Vessel>) {
    if !matches!(
        vessel.label.as_str(),
        "writing_paper_strip" | "paper_sheet" | "paper_towel" | "filter_paper"
    ) {
        return;
    }
    let luminol = vessel
        .unresolved_materials
        .iter()
        .any(|p| p.recipe_id.contains("luminol"))
        || has_material_recipe(vessel, "luminol");
    let ferricyanide = vessel
        .contents
        .iter()
        .any(|p| p.species.0.contains("Fe(CN)6"));
    let detergent = has_material_recipe(vessel, "laundry-detergent")
        || has_material_recipe(vessel, "laundry_detergent");
    if !(luminol && ferricyanide && detergent) {
        return;
    }
    let liquid = vessel.liquid_volume().0;
    if liquid <= 1e-9 {
        return;
    }
    let before_liquid = before.map(|b| b.liquid_volume().0).unwrap_or(0.0);
    let rinsed = liquid > 0.0015 || (before_liquid > 0.0015 && liquid > 0.0015);
    locality::set_surface_light_pattern(vessel, rinsed);
}

fn capture_evolved_gases(vessel: &mut Vessel, events: &mut Vec<Event>) {
    // Only heated/thermal-gradient vessels collect condensate or mouth gas.
    if !vessel.geometry.thermal.as_ref().is_some_and(|t| t.active) {
        return;
    }
    let id = vessel.id;
    let mut captured_water = 0.0;
    let mut captured_hcl = 0.0;
    let mut captured_nh4cl = 0.0;
    let mut captured_cl2 = 0.0;
    for event in events.iter_mut() {
        let Event::GasEvolved {
            vessel: event_vessel,
            species,
            moles,
        } = event
        else {
            continue;
        };
        if *event_vessel != id || moles.0 <= 0.0 {
            continue;
        }
        match species.0.as_str() {
            "water" | "H2O" if captured_water < 5e-4 => {
                let take = (moles.0 * 0.20).min(5e-4 - captured_water);
                if take > 1e-9 {
                    captured_water += take;
                    moles.0 -= take;
                    locality::add_cool_wall_product(
                        vessel,
                        SpeciesId::new("water"),
                        Moles(take),
                        Phase::Liquid,
                    );
                }
            }
            "HCl" if captured_hcl < 5e-3 => {
                let take = (moles.0 * 0.5).min(5e-3 - captured_hcl);
                if take > 1e-9 {
                    captured_hcl += take;
                    moles.0 -= take;
                    locality::add_mouth_gas(vessel, SpeciesId::new("HCl"), Moles(take));
                }
            }
            "NH4Cl" if captured_nh4cl < 5e-3 => {
                let take = (moles.0 * 0.20).min(5e-3 - captured_nh4cl);
                if take > 1e-9 {
                    captured_nh4cl += take;
                    moles.0 -= take;
                    locality::add_cool_wall_product(
                        vessel,
                        SpeciesId::new("NH4Cl"),
                        Moles(take),
                        Phase::Solid,
                    );
                }
            }
            "Cl2" if captured_cl2 < 5e-3 => {
                let take = (moles.0 * 0.50).min(5e-3 - captured_cl2);
                if take > 1e-9 {
                    captured_cl2 += take;
                    moles.0 -= take;
                    locality::add_mouth_gas(vessel, SpeciesId::new("Cl2"), Moles(take));
                }
            }
            _ => {}
        }
    }
    events.retain(|event| {
        !matches!(event, Event::GasEvolved { vessel, moles, .. } if *vessel == id && moles.0 <= 1e-15)
    });
    // A heated vessel evolving chlorine holds a bounded share of the green
    // gas at its mouth as a literal MouthGas region (moved, not copied, so
    // the ledger still closes). This is what a moistened indicator paper
    // held in the opening meets.
    let chlorine_now: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species.0 == "Cl2")
        .map(|p| p.moles.0)
        .sum();
    let already_mouth: f64 = vessel
        .local_regions
        .iter()
        .filter(|region| region.kind == RegionKind::MouthGas)
        .map(|region| region.product_moles("Cl2"))
        .sum();
    let take = (chlorine_now * 0.5).min(5e-3 - already_mouth).max(0.0);
    if take > 1e-9 {
        let mut remaining = take;
        for portion in &mut vessel.contents {
            if remaining <= 0.0 {
                break;
            }
            if portion.phase == Phase::Gas && portion.species.0 == "Cl2" {
                let moved = portion.moles.0.min(remaining);
                portion.moles = Moles(portion.moles.0 - moved);
                remaining -= moved;
            }
        }
        let moved = take - remaining;
        if moved > 1e-12 {
            locality::add_mouth_gas(vessel, SpeciesId::new("Cl2"), Moles(moved));
            vessel.contents.retain(|p| p.moles.0 > 1e-15);
        }
    }
}

/// Observation clauses driven purely by apparatus geometry and local state.
pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let geometry = &vessel.geometry;
    let liquid = has_liquid(vessel);

    // Inverted/submerged geometry and air-pressure retention.
    if geometry.orientation == Orientation::Inverted {
        if liquid {
            let pressure = vessel.pressure.0;
            let gas = vessel.gas_moles().0;
            let pressure_drop = 1.0 - pressure / crate::units::Pascal::ATMOSPHERIC.0;
            let noun = match geometry.kind {
                ApparatusKind::GasJar => "jar",
                ApparatusKind::InvertedVessel => "tube",
                _ => "vessel",
            };
            if geometry.kind == ApparatusKind::CollectionTube {
                // The collection-tube over-water clauses are owned by
                // kit_apparatus; do not duplicate retention narration.
            } else if geometry.cover.as_ref().is_some_and(|c| !c.breached) {
                out.push(Phrase::new(
                    "look.inverted-tube-cardboard",
                    &format!(
                        "the cardboard stays against the inverted {noun} and the water does not flow out, held by external air pressure"
                    ),
                    Vec::new(),
                ));
            } else if geometry.cover.as_ref().is_some_and(|c| c.breached) {
                out.push(Phrase::new(
                    "look.inverted-cover-soak-failure",
                    &format!(
                        "once the cardboard soaks through and lets air in, the water falls out of the inverted {noun}"
                    ),
                    Vec::new(),
                ));
            } else if geometry.submersion.is_some() || vessel.owns_headspace_gas() {
                if pressure_drop > 0.05
                    && gas > 1e-7
                    && matches!(vessel.headspace, Headspace::Sealed { .. })
                {
                    if (0.12..=0.32).contains(&pressure_drop) {
                        out.push(Phrase::new(
                            "look.inverted-tube-water-level-rise",
                            &format!(
                                "water rises slowly up the inverted {noun} and is marked at the new level, taking up about a fifth of the tube space because the oxygen share of the air is consumed"
                            ),
                            Vec::new(),
                        ));
                    } else {
                        out.push(Phrase::new(
                            "look.inverted-tube-water-level-rise-general",
                            &format!(
                                "water rises up the inverted {noun} to a marked new level as the enclosed gas is consumed"
                            ),
                            Vec::new(),
                        ));
                    }
                } else if geometry.kind == ApparatusKind::GasJar {
                    out.push(Phrase::bare(
                        "look.inverted-jar-air-pressure-retention",
                        "the water remains held in the inverted jar by external air pressure, and the same air-pressure retention works for an inverted jar up to a water column of about 10 m",
                    ));
                } else {
                    out.push(Phrase::new(
                        "look.inverted-air-pressure-retention",
                        &format!(
                            "the water remains held in the inverted {noun} by external air pressure, up to a water column of about 10 m"
                        ),
                        Vec::new(),
                    ));
                }
            } else if geometry.kind == ApparatusKind::GasJar {
                out.push(Phrase::bare(
                    "look.inverted-jar-air-pressure-retention-open",
                    "the water remains held in the upright open inverted jar by air pressure, up to a water column of about 10 m",
                ));
            } else {
                out.push(Phrase::new(
                    "look.inverted-air-pressure-retention-open",
                    &format!(
                        "water remains held in the upright open inverted {noun} by air pressure, up to a water column of about 10 m"
                    ),
                    Vec::new(),
                ));
            }
        } else if geometry.submersion.is_some()
            && !has_condensed_solid(vessel)
            && vessel.gas_moles().0 > 1e-7
            && !matches!(vessel.headspace, Headspace::Open)
        {
            out.push(Phrase::bare(
                "look.submerged-air-jar",
                "the open-end-down jar pushed into the water stays full of trapped air and water does not enter it; the trapped air is only slightly compressed because the invisible air takes up room",
            ));
        }
    }

    if let Some(stress) = &geometry.thermal_shock {
        if stress.warned {
            out.push(Phrase::bare(
                "look.thermal-shock-crack-risk",
                "cooling hot glass suddenly with water would crack or shatter it, so the hot tube must be cooled slowly",
            ));
        }
    }

    match geometry.boiling_regime {
        BoilingRegime::Superheated if liquid && vessel.temperature.0 >= 365.0 => {
            out.push(Phrase::bare(
                "look.superheated-bumping",
                "the smoothly heated liquid is superheated, and a steam bubble forming at the bottom can make the water bump and shoot out of the tube",
            ));
        }
        BoilingRegime::Nucleated if liquid && vessel.temperature.0 >= 365.0 => {
            out.push(Phrase::bare(
                "look.nucleated-steady-boiling",
                "the porous boiling rod releases a steady stream of small bubbles from its nucleation sites and stops the liquid from bumping, jiggling or spraying",
            ));
        }
        _ => {}
    }

    if let Some(ignition) = &geometry.last_ignition {
        match ignition.flame {
            FlameKind::SulfurAir => out.push(Phrase::bare(
                "look.sulfur-small-blue-flame",
                "the sulfur burns with a small, weak blue flame",
            )),
            FlameKind::SulfurOxygen => out.push(Phrase::bare(
                "look.sulfur-bright-oxygen-flame",
                "in the oxygen-filled vessel the sulfur burns much more brightly with an intense blue-white flame",
            )),
            FlameKind::IronSparkStream => out.push(Phrase::bare(
                "look.iron-spark-stream",
                "the iron filings trickle through the flame and burn with a rain of sparks",
            )),
            FlameKind::SugarMeltDrip => out.push(Phrase::bare(
                "look.sugar-melt-drip",
                "some of the burning sugar melts and drips down while black carbon is left behind",
            )),
            FlameKind::EthanolBlue => out.push(Phrase::bare(
                "look.ethanol-blue-flame",
                "the alcohol-air mixture ignites when the burning splint is lowered in, and a pale blue flame may be seen",
            )),
            FlameKind::Generic => {}
        }
    }
    if geometry.copper_colour_play {
        out.push(Phrase::bare(
            "look.copper-colour-play",
            "a pretty play of colours appears in the flame above the heated copper wire",
        ));
    }
    if let Some(coating) = &geometry.cooled_coating {
        match coating.as_str() {
            "CuO" => out.push(Phrase::bare(
                "look.cooled-oxide-adherent",
                "after cooling the dark copper(II) oxide coating is firmly adherent and cannot be rubbed off the wire with paper or cloth",
            )),
            "C" => out.push(Phrase::bare(
                "look.cooled-soot-rubs-off",
                "after cooling the black soot coating can be rubbed off with paper or cloth, leaving clean copper",
            )),
            _ => {}
        }
    }
    if geometry.column_bubbles && geometry.kind == ApparatusKind::Thermometer {
        out.push(Phrase::bare(
            "look.liquid-column-air-bubbles",
            "the strong cooling contracts the trapped air so much that a few bubbles of air rise through the water in the angled tube",
        ));
    }

    // Hydrogen chloride gas in a dry receiver tube.
    let hcl_gas: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species.0 == "HCl")
        .map(|p| p.moles.0)
        .sum();
    if hcl_gas > crate::OBSERVABLE_MOLES {
        out.push(Phrase::bare(
            "look.hydrogen-chloride-receiver-fog",
            "the dry tube fills with a white fog of sharp-smelling hydrogen chloride vapour; moistened blue litmus paper held at the opening turns red",
        ));
    } else if geometry.received_gas_fog.as_deref() == Some("HCl") {
        out.push(Phrase::bare(
            "look.hydrogen-chloride-receiver-condensed",
            "the white fog of hydrogen chloride fills the receiver tube and water droplets condense at its cooler end before the gas dissolves in the receiver water to give an acidic solution",
        ));
    }

    if let Some(dispersion) = &geometry.oil_dispersion {
        if dispersion.dispersed_fraction > 0.12 {
            out.push(Phrase::bare(
                "look.oil-temporary-dispersion",
                "after vigorous shaking the oil spreads temporarily through the water as fine droplets without forming a permanent emulsion",
            ));
        } else if dispersion.was_dispersed {
            out.push(Phrase::bare(
                "look.oil-droplets-rise",
                "the dispersed oil droplets rise back to the surface in little droplets and the separate upper oil layer re-forms",
            ));
        }
    }

    if let Some(fabric) = &geometry.fabric {
        if fabric.surfactant && liquid {
            out.push(Phrase::bare(
                "look.cloth-soap-wets",
                "the soap solution spreads across the cloth and penetrates the fabric, wetting it",
            ));
        } else if liquid {
            out.push(Phrase::bare(
                "look.cloth-water-beads",
                "the water drop sits as a round bead on the new cloth and does not soak into the fabric",
            ));
        }
    }

    if geometry.water_column_has_risen {
        out.push(Phrase::bare(
            "look.water-column-rises",
            "water is pushed up through the pointed tube into the inverted tube because the pressure inside is below the surrounding water pressure; shaking again lets the solution swallow more gas and draw more water in",
        ));
    }
    if let Some(mold) = &geometry.mold {
        if let Some(_cast) = &mold.cast_material {
            if mold.cast_solid {
                out.push(Phrase::bare(
                    "look.plaster-cast-released",
                    "the melted candle wax filling the plaster mold cools and solidifies into a one-sided embossed counterfeit coin that lifts out",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.plaster-cast-filling",
                    "the melted wax is poured into the mould and spreads over the one-sided coin cavity",
                ));
            }
        } else if mold.insert_present && mold.release_agent {
            out.push(Phrase::bare(
                "look.plaster-coin-impression",
                "the oil-rubbed coin is pressed into the setting plaster; lifting the coin out leaves a dry mold with a one-sided impression",
            ));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::VesselId;

    #[test]
    fn cardboard_cover_soaks_through_over_time() {
        let mut v = Vessel::new(VesselId(0), "inverted_tube");
        v.deposit(SpeciesId::new("water"), Moles(1.1), Phase::Liquid);
        set_porous_cover(&mut v, "cardboard", 10.0);
        assert!(clauses(&v)
            .iter()
            .any(|p| p.key == "look.inverted-tube-cardboard"));
        let mut events = Vec::new();
        after_step(
            std::slice::from_mut(&mut v),
            &Operator::Wait { seconds: 12.0 },
            &[],
            &mut events,
        );
        assert!(clauses(&v)
            .iter()
            .any(|p| p.key == "look.inverted-cover-soak-failure"));
    }

    #[test]
    fn inverted_water_column_rise_uses_pressure_drop() {
        let mut v = Vessel::new(VesselId(0), "inverted_tube");
        v.deposit(SpeciesId::new("water"), Moles(0.28), Phase::Liquid);
        v.headspace = Headspace::Sealed {
            volume: crate::Liters(0.060),
        };
        v.deposit(SpeciesId::new("N2"), Moles(1.9e-3), Phase::Gas);
        v.pressure = crate::Pascal(80_000.0);
        assert!(clauses(&v)
            .iter()
            .any(|p| p.key == "look.inverted-tube-water-level-rise"));
    }

    #[test]
    fn transient_oil_dispersion_recoalesces_on_wait() {
        let mut v = Vessel::new(VesselId(0), "tube");
        v.deposit(SpeciesId::new("water"), Moles(0.28), Phase::Liquid);
        v.unresolved_materials
            .push(crate::vessel::UnresolvedMaterialPortion {
                material: "vegetable_oil".into(),
                recipe_id: "household/vegetable-oil-surrogate".into(),
                recipe_version: 1,
                basis: crate::material::MaterialBasis::MassFraction,
                amount: 1.84,
                protein_denatured_fraction: 0.0,
                protein_extracted_fraction: 0.0,
                enzyme_hydrolysis: None,
            });
        let mut events = Vec::new();
        after_step(
            std::slice::from_mut(&mut v),
            &Operator::Stir {
                vessel: VesselId(0),
                rpm: 500.0,
                seconds: 10.0,
            },
            &[],
            &mut events,
        );
        assert!(clauses(&v)
            .iter()
            .any(|p| p.key == "look.oil-temporary-dispersion"));
        after_step(
            std::slice::from_mut(&mut v),
            &Operator::Wait { seconds: 90.0 },
            &[],
            &mut events,
        );
        assert!(clauses(&v)
            .iter()
            .any(|p| p.key == "look.oil-droplets-rise"));
    }
}
