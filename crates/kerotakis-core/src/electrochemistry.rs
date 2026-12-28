//! ELEC-005/006/008: Electrochemical control modes, transport limits,
//! and deposit/passivation tracking.

use serde::{Deserialize, Serialize};

use crate::butler_volmer::ButlerVolmerParams;
pub use crate::constants::FARADAY;
use crate::constants::GAS_CONSTANT;
pub use crate::heterogeneous::{transport_limited_flux, ReactiveSurface};

/// Backward-compatible public name for the canonical gas constant.
pub const R_GAS: f64 = GAS_CONSTANT;

// ── ELEC-005: Galvanostatic and potentiostatic control ─────────────

/// How the electrochemical cell is driven.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum CellControl {
    /// Constant current (galvanostatic): the power supply delivers a
    /// fixed current regardless of voltage.
    Galvanostatic { current_amps: f64 },
    /// Constant voltage (potentiostatic): the power supply maintains a
    /// fixed potential difference.
    Potentiostatic { voltage: f64 },
    /// Open circuit: no external current flows.
    OpenCircuit,
}

// ── ELEC-006: Ohmic and diffusion limits ───────────────────────────

/// Transport limitations that reduce the observed current from the
/// kinetic (Butler–Volmer) limit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransportLimits {
    /// Solution resistance between electrodes, Ω.
    pub solution_resistance_ohm: f64,
    /// Limiting current density for the cathodic reaction, A/m².
    /// When |j| approaches this, diffusion controls the rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limiting_current_cathodic: Option<f64>,
    /// Limiting current density for the anodic reaction, A/m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limiting_current_anodic: Option<f64>,
}

impl TransportLimits {
    /// IR drop: voltage lost to solution resistance at a given current.
    pub fn ir_drop(&self, current_amps: f64) -> f64 {
        current_amps.abs() * self.solution_resistance_ohm
    }

    /// Signed solution-potential drop for implicit current-control solves.
    pub fn signed_ir_drop(&self, current_amps: f64) -> f64 {
        current_amps * self.solution_resistance_ohm
    }

    /// Whether the current is diffusion-limited on the cathodic side.
    pub fn is_cathodic_limited(&self, j: f64) -> bool {
        self.limiting_current_cathodic
            .map(|lim| j.abs() > 0.95 * lim)
            .unwrap_or(false)
    }
}

// ── ELEC-008: Deposit and passivation ──────────────────────────────

/// How an electrode's surface condition changes with deposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassivationEffect {
    /// The deposit conducts and doesn't block further reaction.
    Conductive,
    /// The deposit is an insulating oxide layer that blocks current.
    Passivating,
    /// The deposit partially blocks: current decreases with coverage.
    SemiPassivating,
}

/// Current coverage state of an electrode surface.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCoverage {
    /// Fraction of surface covered by deposit (0.0–1.0).
    pub theta: f64,
    /// How the deposit affects further reaction.
    pub effect: PassivationEffect,
}

impl SurfaceCoverage {
    /// Effective area fraction available for reaction.
    pub fn active_fraction(&self) -> f64 {
        match self.effect {
            PassivationEffect::Conductive => 1.0,
            PassivationEffect::Passivating => 1.0 - self.theta,
            PassivationEffect::SemiPassivating => (1.0 - self.theta).sqrt(),
        }
    }
}

// ── ELEC-003: Reviewed kinetic parameter records ──────────────────

/// Exchange-current density record with provenance (ELEC-003).
///
/// No folklore table enters runtime. Each value needs an allowlisted
/// source and stated validity conditions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeCurrentRecord {
    /// Stable identifier for this measured parameter set.
    pub id: String,
    /// The electrode reaction (e.g. "Cu²⁺/Cu").
    pub reaction: String,
    /// Electrode substrate or alloy on which the value was measured.
    pub electrode_material: String,
    /// Canonical SI kinetic parameters. Current density is A/m².
    pub kinetics: ElectrodeKineticModel,
    /// Whether the numbers are a direct fit, a reproduced published model,
    /// or a quarantined model that has not passed reproduction.
    pub evidence: KineticEvidenceKind,
    /// Published temperature/activity dependence of the kinetic prefactor.
    /// The stored kinetic model is always the cited reference condition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaling: Option<KineticConditionScaling>,
    /// Conditions under which this record may be applied.
    pub validity: KineticValidityDomain,
    /// Source citation.
    pub source: String,
    /// Licence applying to the distributable parameter record.
    pub license: PermissiveDataLicense,
    /// Relative standard uncertainty when the source supports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_uncertainty: Option<f64>,
    /// Joint admissible range of fitted kinetic parameters. This records
    /// protocol sensitivity and scatter without pretending the parameters are
    /// independent Gaussian errors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter_envelope: Option<KineticParameterEnvelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directional_tafel_envelope: Option<DirectionalTafelEnvelope>,
    /// Required account of measurement scatter, fit sensitivity and omissions.
    pub uncertainty_note: String,
    /// Whether this record has been reviewed for the runtime allowlist.
    pub reviewed: bool,
}

mod balance;
mod parameters;
mod step;

pub use balance::*;
pub use parameters::*;
pub use step::*;

#[cfg(test)]
#[path = "electrochemistry_tests.rs"]
mod tests;
