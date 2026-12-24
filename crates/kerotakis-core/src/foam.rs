//! Bounded gas-to-foam observable (BRD-074).
//!
//! Kinetics owns gas production. This module does not create matter: it maps a
//! temporary fraction of that gas volume to bubbles when a named recipe
//! declares a reviewed foam-stabilizer role. Drainage/coalescence uses a simple
//! exponential half-life, deliberately short of CFD or a universal detergent
//! claim.

use crate::material::{self, MaterialRole};
use crate::vessel::Vessel;

const ROOM_MOLAR_GAS_VOLUME_L: f64 = 24.465;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoamObservation {
    pub trapped_gas_liters: f64,
    pub volume_liters: f64,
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

/// Decay existing foam over `seconds`, then trap a bounded fraction of the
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
    let stabilizer = vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe = material::lookup(&portion.material, None)?;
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
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let stabilizer = stabilizer.or_else(|| catalase_foam_stabilizer(vessel));
    let Some((efficiency, gas_fraction, half_life, saturation, amount)) = stabilizer else {
        vessel.foam = Default::default();
        return None;
    };

    let decay = (-std::f64::consts::LN_2 * seconds.max(0.0) / half_life).exp();
    vessel.foam.trapped_gas_liters *= decay;
    let dose = (amount / saturation).clamp(0.0, 1.0);
    if gas_moles > 0.0 && dose > 0.0 {
        vessel.foam.removed_with_spoon = false;
    }
    vessel.foam.trapped_gas_liters +=
        gas_moles.max(0.0) * ROOM_MOLAR_GAS_VOLUME_L * efficiency * dose;
    vessel.foam.volume_liters = vessel.foam.trapped_gas_liters / gas_fraction;
    vessel.foam.peak_volume_liters = vessel
        .foam
        .peak_volume_liters
        .max(vessel.foam.volume_liters);

    let (capacity_l, cross_section_cm2) = geometry(&vessel.label);
    let height_cm = vessel.foam.volume_liters * 1000.0 / cross_section_cm2;
    let overflow_liters =
        (vessel.liquid_volume().0 + vessel.foam.volume_liters - capacity_l).max(0.0);
    Some(FoamObservation {
        trapped_gas_liters: vessel.foam.trapped_gas_liters,
        volume_liters: vessel.foam.volume_liters,
        height_cm,
        overflow_liters,
        half_life_seconds: half_life,
    })
}

/// Bounded mechanical air entrainment: stirring/shaking a surfactant
/// solution traps a small volume of air as foam. The gas is not a new
/// chemical inventory — air is not part of the reaction ledger here — and
/// a lime-soap scum (hard water) suppresses lather. The trapped volume
/// approaches a small ceiling on the lesson timescale rather than claiming a
/// universal foam-volume rate.
pub fn agitate_air(vessel: &mut Vessel, seconds: f64) -> Option<FoamObservation> {
    if seconds <= 0.0 || vessel.liquid_volume().0 <= 0.0 {
        return None;
    }
    let stabilizer = vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe = material::lookup(&portion.material, None)?;
            recipe.roles.into_iter().find_map(|role| match role {
                MaterialRole::FoamStabilizer {
                    gas_volume_fraction,
                    half_life_seconds,
                    saturation_amount,
                    ..
                } => Some((
                    gas_volume_fraction,
                    half_life_seconds,
                    saturation_amount,
                    portion.amount,
                )),
                _ => None,
            })
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    if vessel.soap_scum.is_some() || !crate::material::immiscible_liquid_layers(vessel).is_empty() {
        return None;
    }
    let (gas_fraction, half_life, saturation, amount) = stabilizer;
    let dose = (amount / saturation).clamp(0.0, 1.0);
    let ceiling_l = 0.012 * dose;
    let pressure_gain = (1.0 - (-seconds / 5.0).exp()).clamp(0.0, 1.0);
    vessel.foam.trapped_gas_liters +=
        (ceiling_l * pressure_gain).min(ceiling_l - vessel.foam.trapped_gas_liters.min(ceiling_l));
    vessel.foam.trapped_gas_liters = vessel.foam.trapped_gas_liters.clamp(0.0, ceiling_l);
    vessel.foam.volume_liters = vessel.foam.trapped_gas_liters / gas_fraction;
    vessel.foam.peak_volume_liters = vessel
        .foam
        .peak_volume_liters
        .max(vessel.foam.volume_liters);
    let (capacity_l, cross_section_cm2) = geometry(&vessel.label);
    let height_cm = vessel.foam.volume_liters * 1000.0 / cross_section_cm2;
    let overflow_liters =
        (vessel.liquid_volume().0 + vessel.foam.volume_liters - capacity_l).max(0.0);
    Some(FoamObservation {
        trapped_gas_liters: vessel.foam.trapped_gas_liters,
        volume_liters: vessel.foam.volume_liters,
        height_cm,
        overflow_liters,
        half_life_seconds: half_life,
    })
}

/// Capacity to the rim (L) and cross-section (cm2).
///
/// The beaker is the 250 mL low form of ISO 3819:2015, table 1: 70 mm across with
/// a wall of 1.1 mm, 95 mm high (97 at most). That is 36 cm2, and 0.33 L to the
/// rim after the base and its rounded edge; the 250 mL are only a mark. The other
/// pieces are estimates.
pub(crate) fn geometry(label: &str) -> (f64, f64) {
    match label {
        "tube" => (0.030, 3.0),
        "cylinder" => (0.100, 8.0),
        "flask" => (0.250, 20.0),
        "crucible" => (0.050, 18.0),
        _ => (0.330, 36.0),
    }
}
