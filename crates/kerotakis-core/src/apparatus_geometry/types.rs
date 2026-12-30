//! Apparatus geometry constants, state structs, and default-state predicates.

use super::*;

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
