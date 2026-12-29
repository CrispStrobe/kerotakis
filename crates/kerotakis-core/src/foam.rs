//! Bounded gas-to-foam observable (BRD-074).
//!
//! Kinetics owns gas production. This module does not create matter: it maps a
//! temporary fraction of that gas volume to bubbles when a named recipe
//! declares a reviewed foam-stabilizer role. Drainage/coalescence uses a simple
//! exponential half-life, deliberately short of CFD or a universal detergent
//! claim.

mod geometry;
mod profile;
pub(crate) use profile::{flask_summary, profile};

pub(crate) use geometry::{custom_flask, project};

use crate::material::{self, MaterialRole};
use crate::vessel::Vessel;

const ROOM_MOLAR_GAS_VOLUME_L: f64 = 24.465;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoamObservation {
    pub trapped_gas_liters: f64,
    pub volume_liters: f64,
    /// Height of the standing head inside the vessel, excluding spill.
    pub height_cm: f64,
    pub overflow_liters: f64,
    pub half_life_seconds: f64,
}

/// Catalase-rich yeast suspension traps oxygen as a persistent foam layer
/// even without a declared surfactant recipe. Bounded classroom foam
/// parameters; no measured interfacial or drainage law is claimed.
fn catalase_foam_stabilizer(vessel: &Vessel) -> Option<(f64, f64, f64, f64, f64)> {
    let peroxide = vessel.contents.iter().any(|p| {
        p.species.0 == "H2O2"
            && matches!(
                p.phase,
                crate::species::Phase::Liquid | crate::species::Phase::Aqueous
            )
            && p.moles.0 > 1e-12
    });
    if !peroxide {
        return None;
    }
    let catalase = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "catalase" && p.moles.0 > 1e-12);
    let yeast_amount = vessel
        .unresolved_materials
        .iter()
        .filter(|portion| portion.recipe_id.contains("yeast"))
        .map(|portion| portion.amount)
        .sum::<f64>();
    if yeast_amount <= 0.0 && !catalase {
        return None;
    }
    let amount = yeast_amount.max(if catalase { 1.0 } else { 0.0 });
    Some((0.35, 0.80, 90.0, 1.0, amount))
}

/// Mechanical and reaction foam must use the same film properties for a
/// mixture, even when more than one recipe supplies a surfactant.
fn declared_stabilizer(vessel: &Vessel) -> Option<(f64, f64, f64, f64, f64)> {
    vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
            recipe.roles.into_iter().find_map(|role| match role {
                MaterialRole::FoamStabilizer {
                    trapping_efficiency,
                    gas_volume_fraction,
                    half_life_seconds,
                    saturation_amount,
                } => Some((
                    trapping_efficiency,
                    gas_volume_fraction,
                    half_life_seconds,
                    saturation_amount,
                    portion.amount,
                )),
                MaterialRole::OpaquePigment { .. }
                | MaterialRole::SurfaceFloater { .. }
                | MaterialRole::SurfaceTensionReducer { .. }
                | MaterialRole::AqueousImmiscibleLiquid { .. }
                | MaterialRole::AqueousEmulsifier { .. }
                | MaterialRole::OpaqueLiquidColloid { .. }
                | MaterialRole::AcidCurdlingColloid { .. }
                | MaterialRole::SurfaceColourant { .. }
                | MaterialRole::ConservedUnresolvedSolid { .. }
                | MaterialRole::UnresolvedResidueVisual { .. }
                | MaterialRole::ConservedUnresolvedLiquid
                | MaterialRole::FermentationCulture { .. }
                | MaterialRole::CoherentObject
                | MaterialRole::OsmoticMembrane { .. }
                | MaterialRole::BrowningSurface
                | MaterialRole::FattySoapEquivalent { .. }
                | MaterialRole::EnzymeSource { .. }
                | MaterialRole::BulkElectricalResistivity { .. }
                | MaterialRole::PolymerHeatResponse { .. }
                | MaterialRole::UvAttenuation { .. }
                | MaterialRole::CharringCatalyst { .. }
                | MaterialRole::SootCollector
                | MaterialRole::PeroxideBleachEquivalent { .. }
                | MaterialRole::LiquidColourTrace { .. }
                | MaterialRole::AnthocyaninShelfLife { .. }
                | MaterialRole::DoughMatrix { .. }
                | MaterialRole::PeroxidaseSource { .. }
                | MaterialRole::DissolvesInWater
                | MaterialRole::HardWaterSequestrant { .. }
                | MaterialRole::SurfaceTensionObject { .. }
                | MaterialRole::SealedCell { .. } => None,
            })
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// Fraction remaining from a uniform source over one interval, as distinct
/// from the survival of bubbles already present at the start. In the limit
/// of zero duration the source is a pulse. Keep the inspector in agreement
/// via the shared survival fixtures.
fn uniform_survival(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        -(-x).exp_m1() / x
    }
}

/// Decay existing foam over `seconds` and integrate a bounded fraction of the
/// gas made in the vessel this step. Returns `None` for the no-soap control.
///
/// KID-11: the parameter used to be called `oxygen_moles`, and the caller
/// fed it from exactly one reaction id. Nothing in the arithmetic below
/// ever looked at which gas it was — carbon dioxide from a volcano lifts a
/// soap film exactly as oxygen from peroxide does — so the name was the
/// only thing claiming otherwise, and it was the name that came true: a
/// baking-soda volcano with dish soap in it made no foam at all, because
/// its gas came from the aqueous solver rather than from that one reaction.
pub fn advance(vessel: &mut Vessel, seconds: f64, gas_moles: f64) -> Option<FoamObservation> {
    advance_sources(vessel, seconds, gas_moles, 0.0)
}

/// Only a timed production report identifies a continuous source. A release
/// without timing information is booked at the end of the operation.
pub(crate) fn advance_sources(
    vessel: &mut Vessel,
    seconds: f64,
    uniform_moles: f64,
    pulse_moles: f64,
) -> Option<FoamObservation> {
    let stabilizer = declared_stabilizer(vessel).or_else(|| catalase_foam_stabilizer(vessel));
    let Some((efficiency, gas_fraction, half_life, saturation, amount)) = stabilizer else {
        vessel.foam = Default::default();
        return None;
    };

    let x = std::f64::consts::LN_2 * seconds.max(0.0) / half_life;
    vessel.foam.trapped_gas_liters *= (-x).exp();
    let dose = (amount / saturation).clamp(0.0, 1.0);
    // Kinetics already evaluated the reaction at the vessel temperature.
    // Convert only newly released gas at the open boundary. A sealed or
    // controlled headspace retains its reference-volume convention.
    let molar_l = match vessel.headspace {
        crate::vessel::Headspace::Open => ROOM_MOLAR_GAS_VOLUME_L * vessel.temperature.0 / 298.15,
        _ => ROOM_MOLAR_GAS_VOLUME_L,
    };
    let surviving = pulse_moles.max(0.0) + uniform_moles.max(0.0) * uniform_survival(x);
    let trapped_l = surviving * molar_l * efficiency * dose;
    Some(add_gas(vessel, trapped_l, gas_fraction, half_life))
}

fn add_gas(
    vessel: &mut Vessel,
    trapped_l: f64,
    gas_fraction: f64,
    half_life_seconds: f64,
) -> FoamObservation {
    if trapped_l > 0.0 {
        vessel.foam.removed_with_spoon = false;
    }
    vessel.foam.trapped_gas_liters += trapped_l;
    vessel.foam.volume_liters = vessel.foam.trapped_gas_liters / gas_fraction;
    vessel.foam.peak_volume_liters = vessel
        .foam
        .peak_volume_liters
        .max(vessel.foam.volume_liters);

    let (height_cm, overflow_liters) = project(vessel, occupied_liters(vessel));
    FoamObservation {
        trapped_gas_liters: vessel.foam.trapped_gas_liters,
        volume_liters: vessel.foam.volume_liters,
        height_cm,
        overflow_liters,
        half_life_seconds,
    }
}

// Every visible liquid layer, including the unresolved fraction of
// dish soap, occupies space. It stays out of the concentration ledger.
fn occupied_liters(vessel: &Vessel) -> f64 {
    vessel.liquid_volume().0
        + material::homogeneous_unresolved_liquid_volume_l(vessel)
        + material::immiscible_liquid_layers(vessel)
            .iter()
            .map(|layer| layer.volume_l)
            .sum::<f64>()
}

/// A bulk loss (e.g. a spill) removes a share of the temporary structure.
/// Gas moles and liquid mass are already accounted for by the chemistry
/// ledger. The peak is historical until the last of this batch has left.
pub(crate) fn withdraw(vessel: &mut Vessel, fraction: f64) {
    if fraction >= 1.0 {
        vessel.foam = Default::default();
    } else if fraction > 0.0 {
        vessel.foam.trapped_gas_liters *= 1.0 - fraction;
        vessel.foam.volume_liters *= 1.0 - fraction;
    }
}

// A wet film needs a carrier. Match the mechanical lather exclusions.
fn supports_wet_films(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 0.0
        && vessel.soap_scum.is_none()
        && crate::layers::layers(vessel).is_none()
        && material::immiscible_liquid_layers(vessel).is_empty()
}

/// Return surviving trapped gas in litres, never new chemical gas. Only
/// the wet, in-glass part of the head can ride a stream. The outside
/// froth lost during tilting collapses where it is. A partial pour pins
/// some films to the wetted wall until they drain with the source head.
/// Both coefficients are bounded teaching estimates. No extra clock time
/// elapses just because the renderer animates a pour.
pub(crate) fn pour(vessel: &mut Vessel, fraction: f64) -> f64 {
    const WALL_RETENTION: f64 = 0.20;
    const SURVIVAL: f64 = 0.75;
    let volume = vessel.foam.volume_liters;
    let gas = vessel.foam.trapped_gas_liters;
    if fraction <= 0.0 || volume <= 0.0 || gas <= 0.0 || !supports_wet_films(vessel) {
        withdraw(vessel, fraction);
        return 0.0;
    }
    let liquid = occupied_liters(vessel);
    let (_, outside) = project(vessel, liquid);
    // If even the liquid in the vessel would not suffice to wet the
    // entire foam, cap the mobile share by the available film liquid.
    let film = volume - gas;
    let wet = if film > liquid {
        (volume - outside).min(volume * (liquid / film))
    } else {
        volume - outside
    };
    let pinned = WALL_RETENTION * wet * fraction * (1.0 - fraction);
    withdraw(vessel, fraction - pinned / volume);
    SURVIVAL * (wet * fraction - pinned) * (gas / volume)
}

/// Accept only films the final mixture can sustain. Reuse its usual gas
/// fraction and drainage law without applying trapping efficiency twice.
pub(crate) fn receive(vessel: &mut Vessel, trapped_l: f64) {
    if trapped_l <= 0.0 || !supports_wet_films(vessel) {
        return;
    }
    let stabilizer = declared_stabilizer(vessel).or_else(|| catalase_foam_stabilizer(vessel));
    if let Some((_, gas_fraction, half_life, _, _)) = stabilizer {
        add_gas(vessel, trapped_l, gas_fraction, half_life);
    }
}

/// Bounded mechanical air entrainment: stirring/shaking a surfactant
/// solution traps a small volume of air as foam. The gas is not a new
/// chemical inventory — air is not part of the reaction ledger here — and
/// a lime-soap scum (hard water) suppresses lather. The trapped volume
/// approaches a small ceiling on the lesson timescale rather than claiming a
/// universal foam-volume rate.
/// This standalone addition does not advance the drainage clock.
pub fn agitate_air(vessel: &mut Vessel, seconds: f64) -> Option<FoamObservation> {
    entrain_air(vessel, seconds, false)
}

/// During a gas-free stir air enters while the head drains. A vessel
/// that cannot entrain air still gets the usual drainage pass.
pub(crate) fn advance_stir(vessel: &mut Vessel, seconds: f64) -> Option<FoamObservation> {
    entrain_air(vessel, seconds, true).or_else(|| advance(vessel, seconds, 0.0))
}

fn entrain_air(vessel: &mut Vessel, seconds: f64, drain: bool) -> Option<FoamObservation> {
    if seconds <= 0.0 || !supports_wet_films(vessel) {
        return None;
    }
    let (_, gas_fraction, half_life, saturation, amount) = declared_stabilizer(vessel)?;
    let ceiling = 0.012 * (amount / saturation).clamp(0.0, 1.0);
    let loss = if drain {
        std::f64::consts::LN_2 / half_life
    } else {
        0.0
    };
    let initial = vessel.foam.trapped_gas_liters;
    let surviving = initial * (-loss * seconds).exp();
    vessel.foam.trapped_gas_liters = surviving;
    if surviving >= ceiling {
        // A larger reaction head drains freely above the air ceiling.
        return Some(add_gas(vessel, 0.0, gas_fraction, half_life));
    }

    // Below the ceiling, dG/dt = (ceiling - G)/5 - loss*G. If the
    // head started above it, solve only from the instant it crossed.
    let elapsed = if initial > ceiling {
        seconds - (initial / ceiling).ln() / loss
    } else {
        seconds
    };
    let rate = 1.0 / 5.0 + loss;
    let equilibrium = ceiling / (5.0 * rate);
    let start = initial.min(ceiling);
    let end = start + (equilibrium - start) * -(-rate * elapsed).exp_m1();
    Some(add_gas(
        vessel,
        (end - surviving).max(0.0),
        gas_fraction,
        half_life,
    ))
}
