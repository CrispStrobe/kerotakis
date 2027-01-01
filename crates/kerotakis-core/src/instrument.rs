//! INST-001: Instrument contract.
//!
//! An instrument observes or perturbs a vessel's state. The contract
//! separates sampling (read-only) from perturbation (adds energy or
//! removes material), so solvers know whether an observation changed
//! the system.

use serde::{Deserialize, Serialize};

use crate::species::Phase;
use crate::vessel::Vessel;

/// What an instrument does to the system when it measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstrumentMode {
    /// Pure observation — no state change.
    Passive,
    /// The measurement perturbs the system (e.g. calorimetry adds energy,
    /// sampling removes material).
    Perturbative,
}

/// A single reading from an instrument.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reading {
    /// What was measured (e.g. "temperature", "pH", "mass", "absorbance").
    pub observable: String,
    /// Numeric value in the instrument's native unit.
    pub value: f64,
    /// Unit symbol (e.g. "°C", "g", "pH").
    pub unit: String,
    /// Precision of the instrument (± in the same unit).
    #[serde(default)]
    pub precision: Option<f64>,
    /// Whether the reading is within the instrument's calibrated range.
    pub in_range: bool,
}

/// The instrument contract: every instrument can describe itself,
/// check applicability, and take a reading.
pub trait InstrumentContract {
    /// Human-readable name (e.g. "thermometer", "pH meter", "balance").
    fn name(&self) -> &'static str;

    /// Whether this instrument applies to the given vessel state.
    fn applies(&self, vessel: &Vessel) -> bool;

    /// Whether the measurement perturbs the system.
    fn mode(&self) -> InstrumentMode;

    /// Take a reading from the vessel.
    fn measure(&self, vessel: &Vessel) -> Option<Reading>;
}

// ── Built-in instruments (INST-002 migration targets) ──────────────

/// The bench thermometer's stated precision, K. A temperature difference
/// smaller than this cannot be observed on this bench.
pub const THERMOMETER_PRECISION_K: f64 = 0.1;

/// A simple thermometer: reads temperature, no perturbation.
pub struct Thermometer;

impl InstrumentContract for Thermometer {
    fn name(&self) -> &'static str {
        "thermometer"
    }

    fn applies(&self, _vessel: &Vessel) -> bool {
        true
    }

    fn mode(&self) -> InstrumentMode {
        InstrumentMode::Passive
    }

    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        Some(Reading {
            observable: "temperature".into(),
            value: vessel.temperature.0 - 273.15,
            unit: "°C".into(),
            precision: Some(THERMOMETER_PRECISION_K),
            in_range: vessel.temperature.0 > 233.15 && vessel.temperature.0 < 573.15,
        })
    }
}

/// A laboratory balance: reads total mass, no perturbation.
pub struct Balance;

impl InstrumentContract for Balance {
    fn name(&self) -> &'static str {
        "balance"
    }

    fn applies(&self, _vessel: &Vessel) -> bool {
        true
    }

    fn mode(&self) -> InstrumentMode {
        InstrumentMode::Passive
    }

    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        Some(Reading {
            observable: "mass".into(),
            value: vessel.mass().0,
            unit: "g".into(),
            precision: Some(0.01),
            in_range: true,
        })
    }
}

/// A pH meter: reads pH from the solved aqueous state.
pub struct PhMeter;

impl InstrumentContract for PhMeter {
    fn name(&self) -> &'static str {
        "pH meter"
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        vessel.solution.is_some() || crate::conductivity::neutral_aqueous_ph(vessel).is_some()
    }

    fn mode(&self) -> InstrumentMode {
        InstrumentMode::Passive
    }

    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        // A solution withdrawn for lying outside its activity model's
        // stated range has no pH to read, and no blank stands in for it.
        if vessel.solution.is_none() && vessel.activity_range_refusal.is_some() {
            return None;
        }
        let value = vessel
            .solution
            .as_ref()
            .map(|solution| solution.ph)
            .or_else(|| crate::conductivity::neutral_aqueous_ph(vessel))?;
        Some(Reading {
            observable: "pH".into(),
            value,
            unit: "pH".into(),
            precision: Some(0.01),
            in_range: value > 0.0 && value < 14.0,
        })
    }
}

/// INST-003: Pressure gauge — reads headspace pressure in kPa.
pub struct PressureGauge;

impl InstrumentContract for PressureGauge {
    fn name(&self) -> &'static str {
        "pressure gauge"
    }
    fn applies(&self, _vessel: &Vessel) -> bool {
        true
    }
    fn mode(&self) -> InstrumentMode {
        InstrumentMode::Passive
    }
    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        Some(Reading {
            observable: "pressure".into(),
            value: vessel.pressure.0 / 1000.0, // Pa → kPa
            unit: "kPa".into(),
            precision: Some(0.1),
            in_range: vessel.pressure.0 > 0.0 && vessel.pressure.0 < 1e7,
        })
    }
}

/// INST-004: Conductivity meter — Kohlrausch sum over the solved
/// speciation (see [`crate::conductivity`]), mean-mobility estimate when
/// the solver reported no speciation. `in_range` is honest about both the
/// instrument's span and the model's own validity: a concentrated
/// solution or an uncovered ion reads as out-of-calibration.
///
/// A vessel holding a dry solid and no solution is the other kind of
/// conductor entirely, and it takes the other path: the registry's curated
/// resistivity, reported in S/m. See
/// [`crate::conductivity::dry_solid_conductance`] for the four conditions
/// that path insists on before it will read anything.
pub struct ConductivityMeter;

impl InstrumentContract for ConductivityMeter {
    fn name(&self) -> &'static str {
        "conductivity meter"
    }
    fn applies(&self, vessel: &Vessel) -> bool {
        vessel.solution.is_some()
            || crate::conductivity::nonionic_aqueous_conductance(vessel).is_some()
            || crate::conductivity::dry_solid_conductance(vessel).is_some()
    }
    fn mode(&self) -> InstrumentMode {
        InstrumentMode::Passive
    }
    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        if let Some(sol) = vessel.solution.as_ref() {
            let est = crate::conductivity::specific_conductance(sol);
            return Some(Reading {
                observable: "conductivity".into(),
                value: est.microsiemens_per_cm,
                unit: "µS/cm".into(),
                precision: Some(1.0),
                in_range: est.trustworthy()
                    && est.microsiemens_per_cm > 0.0
                    && est.microsiemens_per_cm < 1e6,
            });
        }
        if let Some(value) = crate::conductivity::nonionic_aqueous_conductance(vessel) {
            return Some(Reading {
                observable: "conductivity".into(),
                value,
                unit: "µS/cm".into(),
                precision: Some(1.0),
                in_range: true,
            });
        }
        // A dry metal is the other kind of conductor, and it is reported in
        // the other kind of unit: S/m for a bulk material property, not
        // µS/cm for a solution's specific conductance. Putting the two on
        // one scale would invite a comparison that means nothing.
        let solid = crate::conductivity::dry_solid_conductance(vessel)?;
        Some(Reading {
            observable: "conductivity".into(),
            value: solid.conductivity_s_per_m,
            unit: "S/m".into(),
            precision: None,
            in_range: true,
        })
    }
}

/// INST-006: Simple calorimeter — reports temperature-change-based heat.
pub struct Calorimeter;

impl InstrumentContract for Calorimeter {
    fn name(&self) -> &'static str {
        "calorimeter"
    }
    fn applies(&self, _vessel: &Vessel) -> bool {
        true
    }
    fn mode(&self) -> InstrumentMode {
        // Reading temperature is passive; a real calorimeter has its own
        // heat capacity, but this simplified version just reads ΔT.
        InstrumentMode::Passive
    }
    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        // Report the vessel's total enthalpy relative to 25°C in kJ.
        let q_kj = vessel.enthalpy().0 / 1000.0;
        Some(Reading {
            observable: "enthalpy".into(),
            value: q_kj,
            unit: "kJ".into(),
            precision: Some(0.01),
            in_range: q_kj.abs() < 1e6,
        })
    }
}

/// INST-005: Spectrophotometer — measures absorbance across visible wavelengths.
///
/// Computes the total absorbance spectrum from all coloured solutes using
/// Beer-Lambert (A = ε·c·l), then reports the absorbance at the peak
/// wavelength. The full spectrum is available via `measure_spectrum()`.
pub struct Spectrophotometer {
    /// Path length in cm (cuvette width).
    pub path_cm: f64,
}

impl Default for Spectrophotometer {
    fn default() -> Self {
        Self { path_cm: 1.0 }
    }
}

impl Spectrophotometer {
    /// Compute the full absorbance spectrum of the vessel's solution.
    pub fn measure_spectrum(&self, vessel: &Vessel) -> [f64; crate::spectrum::BANDS] {
        crate::solution_optics::absorbance(vessel, self.path_cm)
    }
}

impl InstrumentContract for Spectrophotometer {
    fn name(&self) -> &'static str {
        "spectrophotometer"
    }
    fn applies(&self, vessel: &Vessel) -> bool {
        vessel.contents.iter().any(|portion| {
            matches!(portion.phase, Phase::Liquid | Phase::Aqueous)
                && portion.moles.0.is_finite()
                && portion.moles.0 > 0.0
        })
    }
    fn mode(&self) -> InstrumentMode {
        InstrumentMode::Passive
    }
    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        // A complete zero reading needs a real liquid blank. Empty or dry
        // inventory has no optical sample, even when no spectrum is missing.
        if !self.applies(vessel) {
            return None;
        }
        let spectrum = self.measure_spectrum(vessel);
        // A partial spectrum is useful diagnostically, but is not a complete
        // instrument reading. The appearance reports the missing species.
        if !crate::solution_optics::coverage(vessel).is_complete() {
            return None;
        }
        let peak_abs = spectrum.iter().copied().fold(0.0f64, f64::max);
        let peak_idx = spectrum
            .iter()
            .position(|&a| (a - peak_abs).abs() < 1e-15)
            .unwrap_or(0);
        let peak_nm = crate::spectrum::BAND_NM[peak_idx];

        Some(Reading {
            observable: format!("absorbance at {peak_nm:.0} nm"),
            value: peak_abs,
            unit: "AU".into(),
            precision: Some(0.001),
            in_range: (0.0..4.0).contains(&peak_abs),
        })
    }
}

/// INST-007: Ideal-plate chromatography column.
///
/// Separates components by partition coefficient using ideal plate theory:
///   retention_time = t₀ · (1 + k')
///   k' = K · (Vs/Vm)  (capacity factor from partition coefficient)
///   N = 16 · (tR/w)²  (plate count from peak width)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChromatographyColumn {
    /// Number of theoretical plates.
    pub plates: u32,
    /// Void time (time for unretained species to elute), seconds.
    pub void_time_s: f64,
    /// Phase ratio Vs/Vm (stationary/mobile volume ratio).
    pub phase_ratio: f64,
}

/// A chromatographic peak for one component.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChromatographicPeak {
    pub species: String,
    pub retention_time_s: f64,
    pub peak_width_s: f64,
    /// Relative area proportional to amount.
    pub relative_area: f64,
}

impl ChromatographyColumn {
    /// The bench's standard column. The numbers are the ones the
    /// instrument-oracle test works by hand (N = 10⁴ plates, t₀ = 60 s,
    /// β = 0.5), so a learner who checks the worked example against the
    /// bench finds the same column in both places.
    pub fn school() -> Self {
        ChromatographyColumn {
            plates: 10_000,
            void_time_s: 60.0,
            phase_ratio: 0.5,
        }
    }

    /// Predict the retention time for a species with a given partition coefficient K.
    pub fn retention_time(&self, partition_k: f64) -> f64 {
        let capacity_factor = partition_k * self.phase_ratio;
        self.void_time_s * (1.0 + capacity_factor)
    }

    /// Predict the peak width (4σ) from the plate count and retention time.
    pub fn peak_width(&self, retention_time_s: f64) -> f64 {
        4.0 * retention_time_s / (self.plates as f64).sqrt()
    }

    /// Resolution between two peaks.
    pub fn resolution(&self, tr1: f64, tr2: f64) -> f64 {
        let w1 = self.peak_width(tr1);
        let w2 = self.peak_width(tr2);
        2.0 * (tr2 - tr1).abs() / (w1 + w2)
    }
}

/// KID-9 / EXP-8: the same separation, run on paper.
///
/// A column reports *when* a solute leaves; a paper strip reports *how far*
/// it went. Both are the one partition coefficient read two ways, so the
/// plate below deliberately takes the same `K` the column does — a solute
/// the column retains longest is the one nearest the pencil line, and the
/// bench cannot say otherwise in one experiment than in the other.
///
/// Rf = distance travelled ÷ distance the solvent front travelled, which for
/// a partition separation is `Kβ / (1 + Kβ)`: the fraction of its time a
/// solute spends in the moving phase.
pub struct PaperPlate {
    /// Volume of mobile phase per volume of stationary phase on the strip.
    pub phase_ratio: f64,
    /// How far the solvent front runs before the strip is taken out, mm.
    pub front_mm: f64,
}

impl PaperPlate {
    /// The bench's standard strip: a 10 cm run, and a phase ratio chosen so
    /// the shipped dyes land across the readable part of the plate rather
    /// than bunched at either end.
    pub fn school() -> Self {
        PaperPlate {
            phase_ratio: 1.0,
            front_mm: 100.0,
        }
    }

    /// Retardation factor for a solute with partition coefficient `K`.
    ///
    /// Bounded to (0, 1) by construction: a spot cannot outrun the solvent
    /// that carries it, and one that never leaves the origin has Rf 0.
    pub fn rf(&self, partition_k: f64) -> f64 {
        if !partition_k.is_finite() || partition_k <= 0.0 {
            return 0.0;
        }
        let k = partition_k * self.phase_ratio;
        (k / (1.0 + k)).clamp(0.0, 1.0)
    }

    /// Where the spot ends up, mm from the pencil line.
    pub fn distance_mm(&self, partition_k: f64) -> f64 {
        self.rf(partition_k) * self.front_mm
    }
}

/// KID-9: partition coefficients for solutes UNIFAC cannot decompose.
///
/// The column's `K` is `γ∞(water)/γ∞(alkane)` from a group decomposition,
/// which is the right way to get one and is available for exactly three
/// species here. A food dye is a large glycoside or a sulfonated aromatic;
/// splitting one into UNIFAC groups would be a fiction dressed as a
/// calculation. So these are curated instead, and say so — the same
/// position the codex takes wherever a number is reviewed rather than
/// derived.
///
/// They are ordered, not measured: what they reproduce is which dye runs
/// furthest on a school strip, and roughly how far apart the spots land.
/// No claim is made about a particular solvent system, paper, or the Rf a
/// laboratory would record.
pub const CURATED_PARTITION_K: &[(&str, f64, &str)] = &[
    (
        "indigo_carmine",
        0.18,
        "doubly sulfonated and the most water-loving of the shipped dyes: it barely leaves the pencil line",
    ),
    (
        "betanin",
        0.54,
        "a glycoside with a charged betalain core; it runs, but stays in the lower half",
    ),
    (
        "anthocyanin",
        0.82,
        "the cabbage pigment, a glycoside like betanin and a little less polar",
    ),
    (
        "curcumin",
        5.7,
        "a diarylheptanoid with no sugar and no charge: the one that runs with the front",
    ),
    (
        "litmus",
        2.8,
        "the blue lichen-dye component in a mildly alkaline marker-ink surrogate: a small neutral/zwitterionic dye fraction that runs between betanin and curcumin (editorial positioning for the classroom blue-marker comparison, not a measured Rf)",
    ),
];

/// The curated partition coefficient for a species, with the sentence that
/// justifies it.
pub fn curated_partition_k(species_key: &str) -> Option<(f64, &'static str)> {
    CURATED_PARTITION_K
        .iter()
        .find(|(key, _, _)| *key == species_key)
        .map(|(_, k, why)| (*k, *why))
}

/// Declared editorial threshold for a water-ethanol mobile phase: ethanol
/// mole fraction at or above 5% is treated as the alcohol-containing mobile
/// phase; pure water or a trace carrier ethanol stays the water phase.
/// Bounded teaching boundary, not a measured solvent-composition threshold.
pub const WATER_ETHANOL_MIN_MOLE_FRACTION: f64 = 0.05;

/// Declared editorial water-ethanol (4:3 water-alcohol) paper Rf table for
/// the shipped teaching dyes. The water-only values are [`CURATED_PARTITION_K`];
/// adding ethanol is an editorial classroom ordering that changes which
/// runners move faster and can widen the separation. No measured Rf in a
/// particular solvent system, paper or laboratory is claimed, and no
/// external source data is used here.
pub const WATER_ETHANOL_EDITORIAL_RF: &[(&str, f64, &str)] = &[
    (
        "indigo_carmine",
        0.10,
        "editorial water-ethanol shift: more strongly retained, moving more slowly than in water alone",
    ),
    (
        "betanin",
        0.66,
        "editorial water-ethanol shift: moves faster than in water alone",
    ),
    (
        "anthocyanin",
        0.78,
        "editorial water-ethanol shift: moves much faster than in water alone and overtakes litmus",
    ),
    (
        "litmus",
        0.62,
        "editorial water-ethanol shift: moves more slowly than in water alone and falls behind anthocyanin",
    ),
    (
        "curcumin",
        0.93,
        "editorial water-ethanol shift: runs closer to the solvent front",
    ),
];

/// Mobile phase composition for a paper strip. Only water and a bounded
/// ethanol co-solvent are recognised; the threshold is declared above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MobilePhase {
    Water,
    WaterEthanol { ethanol_mole_fraction: f64 },
}

impl MobilePhase {
    pub fn from_ethanol_moles(ethanol: f64, water: f64) -> Self {
        let total = ethanol + water;
        if total <= 0.0 || !total.is_finite() {
            return MobilePhase::Water;
        }
        let fraction = (ethanol / total).clamp(0.0, 1.0);
        if fraction >= WATER_ETHANOL_MIN_MOLE_FRACTION {
            MobilePhase::WaterEthanol {
                ethanol_mole_fraction: fraction,
            }
        } else {
            MobilePhase::Water
        }
    }

    pub fn is_water(self) -> bool {
        matches!(self, MobilePhase::Water)
    }

    pub fn ethanol_mole_fraction(self) -> f64 {
        match self {
            MobilePhase::Water => 0.0,
            MobilePhase::WaterEthanol {
                ethanol_mole_fraction,
            } => ethanol_mole_fraction,
        }
    }

    /// Rf on the school paper strip for one of the curated teaching dyes.
    pub fn rf_for_curated_dye(self, species_key: &str) -> Option<f64> {
        match self {
            MobilePhase::Water => {
                curated_partition_k(species_key).map(|(k, _)| PaperPlate::school().rf(k))
            }
            MobilePhase::WaterEthanol { .. } => WATER_ETHANOL_EDITORIAL_RF
                .iter()
                .find(|(key, _, _)| *key == species_key)
                .map(|(_, rf, _)| *rf),
        }
    }

    /// Effective partition coefficient read by the same paper relation as
    /// the water-only column, keeping retention order and Rf order
    /// consistent (`Rf = K/(1+K)` for the school plate's unit phase ratio).
    pub fn curated_partition_k(self, species_key: &str) -> Option<(f64, &'static str)> {
        match self {
            MobilePhase::Water => curated_partition_k(species_key),
            MobilePhase::WaterEthanol { .. } => WATER_ETHANOL_EDITORIAL_RF
                .iter()
                .find(|(key, _, _)| *key == species_key)
                .map(|(_key, rf, why)| {
                    let bounded = rf.clamp(1e-6, 0.999999);
                    (bounded / (1.0 - bounded), *why)
                }),
        }
    }
}

/// INST-008: Qualitative analysis — computed identification from tests.
///
/// Instead of a scripted answer key, the system runs actual computed tests
/// (solubility, flame colour, pH, precipitation) and compares results
/// against detection limits to narrow down the identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualitativeTest {
    pub name: String,
    pub observable: String,
    pub detection_limit: f64,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualitativeResult {
    pub test_name: String,
    pub observed_value: f64,
    pub detected: bool,
    pub consistent_with: Vec<String>,
}

mod melting_point;
pub use melting_point::{
    read_transition, MeltingPointApparatus, PurityVerdict, TransitionRead, TransitionReading,
    APPARATUS_BOUNDARY, IMMISCIBLE_BLEND_BOUNDARY, MIXTURE_BOUNDARY, PURITY_TRACE_FRACTION,
};

#[cfg(test)]
mod tests;
