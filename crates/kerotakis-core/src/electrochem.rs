//! Generic electrochemistry: electrode-material half-reactions, local
//! electrode zones, paper-wick cells, and bounded ambient electrode chemistry.
//!
//! This module is the state-driven complement to the activity-series
//! electrolyser in `displacement.rs`. It does not branch on experiment ids or
//! vessel labels for chemistry: a cell is built from the electrode materials
//! present, the electrolyte, and the oxidisable/reducible solutes the vessel
//! already holds. The product of a run is both ordinary inventory and a
//! [`ElectrodeZone`] record (anode/cathode local products plus what a test
//! paper at that contact would show).
//!
//! ## Data and model discipline
//!
//! Standard potentials for Fe, Cu, Zn and the halogen/ferrocyanide couples
//! are the existing `displacement::SERIES` and
//! `halogen_redox::HALVES`/`potential_redox::COUPLES` rows already shipped in
//! this tree; no new standard potential is imported here. Aluminium's
//! sacrificial-anode half-reaction `Al -> Al³⁺ + 3 e⁻` is a bounded editorial
//! teaching half-reaction placed below zinc in the activity order (the
//! manual's own activity series), without a numeric E°. Iron dissolves as
//! iron(II) (`Fe -> Fe²⁺ + 2 e⁻`), two electrons per atom: the metal's
//! potential lies more than a volt below Fe³⁺/Fe²⁺, so iron(III) is never the
//! electrode product while metal is left. What the iron(II) becomes belongs to
//! the solvers that own it: hydroxide precipitation, the air-oxidation rate
//! law, anodic halogen, the complexes. Which oxidation the bulk cell's anode carries
//! is not decided here: `crate::anode` shares the current among the electrode
//! metal and the solutes by potential, kinetics and diffusion, with every
//! parameter's source beside it. The aluminium-in-acid hydrogen route, the
//! copper-ammonia air oxidation on damp paper, the ammoniacal peroxide
//! copper etch/decomposition split, and the small anodic-copper cementation
//! onto aluminium foil are bounded editorial teaching rules with the
//! applicability domains stated beside them. Their fractions are classroom
//! order-of-magnitude choices, not measured yields or rates.
//!
//! The local zones own their own small product inventories so a paper spot
//! does not homogenise into the bulk beaker. `Vessel::mass` and
//! `ConservedLedger` include those portions, so matter stays conserved.

use serde::{Deserialize, Serialize};

use crate::anode::{AnodeRoute, AnodeSurface, MetalStock, SurfaceState};
use crate::ops::Event;
use crate::phrase::Phrase;
use crate::species::{Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::{Portion, Vessel};

const TRACE: f64 = 1e-12;

/// Editorial applicability boundary: chlorine from an inert anode is
/// recombined with cathodic hydroxide into hypochlorite in brine-strength
/// chloride (>= 2 mol/L chloride). More dilute chloride keeps the historical
/// gas-evolution route; this is a bounded teaching domain, not a measured
/// chloralkali yield boundary.
pub const BRINE_HYPOCHLORITE_MIN_MOLAR: f64 = 2.0;

/// Editorial bounded amount of copper etched from a metal surface in damp
/// ammoniacal air per contact/elapsed step. A thin surface film is meant; no
/// measured rate or surface area is claimed.
const PAPER_COPPER_AMMONIA_LIMIT: f64 = 5e-6;

/// Editorial bounded partition of hydrogen peroxide in the ammoniacal
/// copper demonstration: a small share etches copper, a contact share
/// decomposes on freshly exposed copper, and half of what remains advances
/// on an elapsed step. These are classroom proportions, not measured rates
/// or yields.
const COPPER_PEROXIDE_ETCH_FRACTION: f64 = 0.20;
const COPPER_PEROXIDE_CONTACT_DECOMP_FRACTION: f64 = 0.10;
const COPPER_PEROXIDE_ELAPSED_DECOMP_FRACTION: f64 = 0.50;

/// Editorial bounded share of anodically dissolved copper that cements as
/// local spots on a contacting aluminium foil when no cathodic plating ion
/// was present at the start of the run. Not a measured deposition yield.
const ALUMINIUM_COPPER_CEMENTATION_FRACTION: f64 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneTerminal {
    Anode,
    Cathode,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneSite {
    BulkLiquid,
    PaperContact,
    MetalSurface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneFeature {
    HydrogenBubbles,
    Hydroxide,
    ChlorineBleach,
    Acid,
    BleachedLitmus,
    IodineBrown,
    MetalDissolved,
    CopperDissolved,
    IronDissolved,
    CopperDeposit,
    OxygenBubbles,
    FerricyanideOxidised,
    BlueGlowHalo,
}

/// One local electrode (or metal-surface) zone. `products` are local species
/// inventories kept out of the bulk liquid, so a paper spot or a local
/// alkaline film does not homogenise the whole vessel. They are included in
/// vessel mass and conserved-ledger element/charge totals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectrodeZone {
    pub terminal: ZoneTerminal,
    pub material: String,
    pub site: ZoneSite,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<ZoneFeature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub products: Vec<Portion>,
    #[serde(default)]
    pub charge_mol: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub litmus_started_red: Option<bool>,
}

struct MetalDef {
    key: &'static str,
    ion: &'static str,
    electrons: f64,
    feature: ZoneFeature,
}

/// Active electrode metals in decreasing nobility (noblest first). Cu/Fe/Zn
/// order follows the existing `displacement::SERIES`; aluminium is placed
/// below zinc by the editorial activity-order teaching rule described in the
/// module docs, with no numeric potential imported.
const ACTIVE_METALS: &[MetalDef] = &[
    MetalDef {
        key: "Cu",
        ion: "Cu+2",
        electrons: 2.0,
        feature: ZoneFeature::CopperDissolved,
    },
    MetalDef {
        key: "Fe",
        ion: "Fe+2",
        electrons: 2.0,
        feature: ZoneFeature::IronDissolved,
    },
    MetalDef {
        key: "Zn",
        ion: "Zn+2",
        electrons: 2.0,
        feature: ZoneFeature::MetalDissolved,
    },
    MetalDef {
        key: "Al",
        ion: "Al+3",
        electrons: 3.0,
        feature: ZoneFeature::MetalDissolved,
    },
];

fn material_name(key: &str) -> &str {
    match key {
        "Cu" => "copper",
        "Fe" => "iron",
        "Zn" => "zinc",
        "Al" => "aluminium",
        "carbon" => "carbon",
        "inert" => "inert metal",
        other => crate::species::lookup_key(other).map_or(other, |d| d.name),
    }
}

pub fn moles_in(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn condensed_moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| {
            p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid | Phase::Solid)
        })
        .map(|p| p.moles.0)
        .sum()
}

fn aqueous_ion_moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

fn solid_metals_present(vessel: &Vessel) -> Vec<&'static MetalDef> {
    ACTIVE_METALS
        .iter()
        .filter(|m| moles_in(vessel, m.key, Phase::Solid) > crate::OBSERVABLE_MOLES)
        .collect()
}

/// Whether at least two active electrode metals are present, so the
/// sacrificial-anode/other-metal pair should be resolved by the generic cell
/// rather than the single metal/own-ion half-cell path.
pub fn has_multiple_electrode_metals(vessel: &Vessel) -> bool {
    solid_metals_present(vessel).len() >= 2
}

fn chloride_molar(vessel: &Vessel) -> f64 {
    let litres = vessel.liquid_volume().0;
    if litres <= 0.0 {
        return 0.0;
    }
    let chloride = condensed_moles(vessel, "Cl-")
        + condensed_moles(vessel, "NaCl")
        + condensed_moles(vessel, "KCl");
    chloride / litres
}

fn is_concentrated_brine(vessel: &Vessel) -> bool {
    // The bulk hypochlorite domain is a normal wet beaker cell (at least a
    // millilitre of liquid); tiny near-dry endpoint probes keep the old
    // solvent-electrolysis route and its water-budget refusal.
    vessel.liquid_volume().0 >= 1e-3
        && aqueous_ion_moles(vessel, "Cl-") > crate::OBSERVABLE_MOLES
        && chloride_molar(vessel) >= BRINE_HYPOCHLORITE_MIN_MOLAR
}

/// Whether the generic electrochem cell has a state-driven reason to run.
/// Dilute solvent-only cases without electrode metals, ferrocyanide or
/// brine-strength chloride keep the existing `electrolyse_solvent` route.
pub fn wants_bulk_cell(vessel: &Vessel) -> bool {
    if moles_in(vessel, "water", Phase::Liquid) <= crate::OBSERVABLE_MOLES {
        return false;
    }
    let carries_current = vessel.contents.iter().any(|p| {
        p.phase == Phase::Aqueous
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && crate::stoich::parse_formula(
                crate::species::lookup(&p.species)
                    .map(|d| d.formula)
                    .unwrap_or(""),
            )
            .map(|f| f.charge != 0.0)
            .unwrap_or(false)
    });
    if !carries_current {
        return false;
    }
    !solid_metals_present(vessel).is_empty()
        || aqueous_ion_moles(vessel, "Fe(CN)6-4") > crate::OBSERVABLE_MOLES
        || aqueous_ion_moles(vessel, "Fe+2") > crate::OBSERVABLE_MOLES
        || is_concentrated_brine(vessel)
}

/// Whether dissolved halide is present but diffusion cannot bring it to an
/// inert anode fast enough to carry the current. `electrolyse_solvent` gives
/// the whole charge to one anode product, so such a cell is not its.
///
/// The limit rests on an estimated electrode area and diffusion layer, so the
/// shortfall must exceed [`TRANSPORT_ESTIMATE_MARGIN`] before it counts.
pub fn halide_is_transport_starved(vessel: &Vessel, amps: f64) -> bool {
    let present = ["I-", "Br-", "Cl-"]
        .iter()
        .any(|ion| aqueous_ion_moles(vessel, ion) > crate::OBSERVABLE_MOLES);
    present
        && vessel.liquid_volume().0 >= 1e-3
        && crate::anode::halide_transport_limit_a(vessel) * TRANSPORT_ESTIMATE_MARGIN < amps
}

/// Whether water is easier to reduce here than this couple's ion, both at
/// their Nernst potentials, so that the metal plates only because hydrogen is
/// slow on it.
fn hydrogen_outranks(vessel: &Vessel, couple: &crate::displacement::Couple) -> bool {
    let slope = crate::relations::nernst_slope(vessel.temperature);
    let litres = vessel.liquid_volume().0;
    if litres <= 0.0 {
        return false;
    }
    // Molarity stands in for activity: a factor of two is 9 mV.
    let ion = (aqueous_ion_moles(vessel, couple.oxidised) / litres).max(TRACE);
    let metal = couple.e0_volts + slope / couple.electrons * ion.log10();
    metal < -slope * free_ph(vessel).unwrap_or(7.0)
}

/// Moles of a dissolved ion that diffusion brings to the estimated electrode
/// in `seconds`, its concentration falling as it is used up.
fn diffusion_reach(vessel: &Vessel, ion: &str, seconds: f64) -> f64 {
    let litres = vessel.liquid_volume().0;
    if litres <= 0.0 {
        return 0.0;
    }
    let per_second = METAL_ION_DIFFUSIVITY_M2_PER_S * crate::anode::ELECTRODE_AREA_M2
        / (crate::anode::DIFFUSION_LAYER_M * litres * 1e-3);
    aqueous_ion_moles(vessel, ion) * -(-per_second * seconds).exp_m1()
}

/// Tracer diffusion coefficient of a divalent metal ion. The `-dw` values of
/// the vendored vendor/iphreeqc/database/phreeqc.dat are 0.719e-9 (Fe²⁺),
/// 0.733e-9 (Cu²⁺) and 0.715e-9 (Zn²⁺) m²/s at 25 °C; one value serves all.
const METAL_ION_DIFFUSIVITY_M2_PER_S: f64 = 0.72e-9;

/// Whether the metal standing in a solution of its own ion is nevertheless
/// the positive electrode of `electrolyse`.
///
/// A half-cell such as copper in copper sulfate is read as the plating
/// cathode. That reading fails in two cases: this metal has already been the
/// positive electrode in this vessel, and the wires have not been swapped; or
/// the ion is only a trace of what the metal itself gave off, too little for
/// diffusion to bring the current's worth of it to a cathode where hydrogen
/// comes more easily anyway.
pub fn half_cell_metal_is_anode(vessel: &Vessel, amps: f64) -> bool {
    let Some(electrode) = crate::displacement::electrode(vessel) else {
        return false;
    };
    let couple = electrode.couple;
    if !ACTIVE_METALS.iter().any(|m| m.key == couple.reduced) {
        return false;
    }
    let was_anode = vessel.electrode_zones.iter().any(|z| {
        z.terminal == ZoneTerminal::Anode
            && z.site == ZoneSite::BulkLiquid
            && z.material == couple.reduced
    });
    let limit_a = diffusion_reach(vessel, couple.oxidised, 1.0)
        * couple.electrons
        * crate::displacement::FARADAY;
    was_anode || (hydrogen_outranks(vessel, couple) && limit_a * TRANSPORT_ESTIMATE_MARGIN < amps)
}

/// Time in which the liquid around one electrode of an undivided, unstirred
/// beaker mixes into the rest. ESTIMATE: a minute, for electrodes a few
/// centimetres apart with gas rising at one of them; no geometry is known.
/// It runs on waiting, not under current: while the cell runs, `contents` is
/// the liquid the anode stands in and the cathode keeps its hydroxide.
const ZONE_MIXING_TIME_S: f64 = 60.0;

/// Mix the bulk electrode zones into the liquid for `seconds` of standing.
/// `true` when dissolved matter moved, so the liquid must be solved again
/// before a rate reads it.
pub fn mix_bulk_zones(vessel: &mut Vessel, seconds: f64) -> bool {
    let holds_solutes = vessel.electrode_zones.iter().any(|z| {
        z.site == ZoneSite::BulkLiquid
            && z.products
                .iter()
                .any(|p| p.phase == Phase::Aqueous && p.moles.0 > 0.0)
    });
    if holds_solutes {
        disperse_bulk_zones(vessel, -(-seconds / ZONE_MIXING_TIME_S).exp_m1());
    }
    holds_solutes
}

/// Return `fraction` of every dissolved product held at a bulk electrode to
/// the liquid. What was only drawn at the electrode while its hydroxide stood
/// there goes with it.
fn disperse_bulk_zones(vessel: &mut Vessel, fraction: f64) {
    let mut returned = Vec::new();
    for zone in &mut vessel.electrode_zones {
        if zone.site != ZoneSite::BulkLiquid {
            continue;
        }
        let dissolved = |p: &Portion| p.phase == Phase::Aqueous;
        let most = zone
            .products
            .iter()
            .filter(|p| dissolved(p))
            .map(|p| p.moles.0)
            .fold(0.0, f64::max);
        let keep = 1.0 - fraction.clamp(0.0, 1.0);
        // A remainder nobody could see is no zone.
        let keep = if most * keep <= crate::OBSERVABLE_MOLES {
            0.0
        } else {
            keep
        };
        for p in zone.products.iter_mut().filter(|p| dissolved(p)) {
            returned.push((p.species.clone(), p.moles.0 * (1.0 - keep)));
            p.moles = Moles(p.moles.0 * keep);
        }
        zone.products.retain(|p| p.moles.0 > 0.0);
        zone.charge_mol *= keep;
        if keep == 0.0 {
            zone.features.retain(|f| *f != ZoneFeature::Hydroxide);
        }
    }
    if returned.is_empty() {
        return;
    }
    for (species, moles) in returned {
        vessel.deposit(species, Moles(moles), Phase::Aqueous);
    }
    refresh_charge(vessel);
}

/// How far the estimated electrode geometry may be off: an order of magnitude.
const TRANSPORT_ESTIMATE_MARGIN: f64 = 10.0;

fn has_litmus(vessel: &Vessel) -> bool {
    condensed_moles(vessel, "litmus") > 1e-9
}

fn has_ammonia(vessel: &Vessel) -> bool {
    condensed_moles(vessel, "NH3") > TRACE
        || condensed_moles(vessel, "NH4+") > TRACE
        || condensed_moles(vessel, "ammonia_solution") > TRACE
}

pub fn zones(vessel: &Vessel) -> &[ElectrodeZone] {
    &vessel.electrode_zones
}

/// Whether an electrode zone has already dissolved this metal in the
/// current cell, so the ordinary no-reaction / corrosion verdicts must not
/// contradict the electrochemistry that just ran.
pub fn owns_dissolved_metal(vessel: &Vessel, metal: &str) -> bool {
    let wanted = match metal {
        "Cu" => ZoneFeature::CopperDissolved,
        "Fe" => ZoneFeature::IronDissolved,
        "Zn" | "Al" => ZoneFeature::MetalDissolved,
        _ => return false,
    };
    vessel
        .electrode_zones
        .iter()
        .any(|zone| zone.material == metal && zone.features.contains(&wanted))
}

fn ensure_zone(
    vessel: &mut Vessel,
    terminal: ZoneTerminal,
    material: &str,
    site: ZoneSite,
    litmus_started_red: Option<bool>,
) -> usize {
    if let Some(index) = vessel
        .electrode_zones
        .iter()
        .position(|z| z.terminal == terminal && z.material == material && z.site == site)
    {
        if vessel.electrode_zones[index].litmus_started_red.is_none() {
            vessel.electrode_zones[index].litmus_started_red = litmus_started_red;
        }
        return index;
    }
    vessel.electrode_zones.push(ElectrodeZone {
        terminal,
        material: material.to_string(),
        site,
        features: Vec::new(),
        products: Vec::new(),
        charge_mol: 0.0,
        litmus_started_red,
    });
    vessel.electrode_zones.len() - 1
}

fn add_feature(vessel: &mut Vessel, zone: usize, feature: ZoneFeature) {
    if let Some(zone) = vessel.electrode_zones.get_mut(zone) {
        if !zone.features.contains(&feature) {
            zone.features.push(feature);
        }
    }
}

fn deposit_zone(vessel: &mut Vessel, zone: usize, key: &str, moles: f64, phase: Phase) {
    if moles <= 0.0 {
        return;
    }
    let Some(zone) = vessel.electrode_zones.get_mut(zone) else {
        return;
    };
    let sid = SpeciesId::new(key);
    if let Some(p) = zone
        .products
        .iter_mut()
        .find(|p| p.species == sid && p.phase == phase)
    {
        p.moles = Moles(p.moles.0 + moles);
    } else {
        zone.products.push(Portion {
            species: sid,
            moles: Moles(moles),
            phase,
        });
    }
}

fn withdraw_from_contents(vessel: &mut Vessel, key: &str, moles: f64) -> f64 {
    let id = SpeciesId::new(key);
    let mut remaining = moles.max(0.0);
    for phase in [Phase::Aqueous, Phase::Liquid, Phase::Solid] {
        if remaining <= TRACE {
            break;
        }
        let got = vessel
            .withdraw_phase(&id, Moles(remaining), phase)
            .0
            .max(0.0);
        remaining -= got;
    }
    (moles.max(0.0) - remaining).max(0.0)
}

/// Move spectator cations from the bulk into a local cathode zone so the
/// bulk aqueous phase stays electroneutral while the local negative
/// hydroxide film is paired with the cation that migrates toward the
/// cathode. Alkali-spectator cations are preferred over H+ so a local
/// alkaline spot does not silently titrate the bulk acid.
fn move_spectator_cation_to_zone(vessel: &mut Vessel, zone: usize, equivalents: f64) {
    let mut need = equivalents.max(0.0);
    for (key, charge) in [("Na+", 1.0), ("K+", 1.0), ("Ca+2", 2.0), ("H+", 1.0)] {
        if need <= TRACE {
            break;
        }
        let available = condensed_moles(vessel, key);
        if available <= TRACE {
            continue;
        }
        let take = (need / charge).min(available);
        let got = withdraw_from_contents(vessel, key, take);
        deposit_zone(vessel, zone, key, got, Phase::Aqueous);
        if let Some(z) = vessel.electrode_zones.get_mut(zone) {
            z.charge_mol += got * charge;
        }
        need -= got * charge;
    }
}

fn emit_gas(vessel: &mut Vessel, key: &str, moles: f64, events: &mut Vec<Event>) {
    if moles <= crate::OBSERVABLE_MOLES {
        return;
    }
    let species = SpeciesId::new(key);
    if vessel.retain_gas(species.clone(), Moles(moles)) {
        events.push(Event::GasContained {
            vessel: vessel.id,
            species,
            moles: Moles(moles),
        });
    } else {
        events.push(Event::GasEvolved {
            vessel: vessel.id,
            species,
            moles: Moles(moles),
        });
    }
    vessel.refresh_pressure();
}

fn reaction(events: &mut Vec<Event>, vessel: &Vessel, equation: &str) {
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: equation.to_string(),
    });
}

fn refresh_charge(vessel: &mut Vessel) {
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
}

fn free_ph(vessel: &Vessel) -> Option<f64> {
    vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite())
}

fn platable_cation(vessel: &Vessel) -> Option<&'static crate::displacement::Couple> {
    let slope = crate::relations::nernst_slope(vessel.temperature);
    let ph = free_ph(vessel).unwrap_or(7.0);
    let hydrogen_line = -slope * ph;
    crate::displacement::SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .filter(|c| {
            c.e0_volts > hydrogen_line - crate::displacement::hydrogen_overpotential(c.reduced)
        })
        .filter(|c| aqueous_ion_moles(vessel, c.oxidised) > crate::OBSERVABLE_MOLES)
        .max_by(|a, b| a.e0_volts.total_cmp(&b.e0_volts))
}

/// A solid metal of the activity series that has no row in [`ACTIVE_METALS`].
fn unparameterised_electrode(vessel: &Vessel) -> Option<&'static str> {
    crate::displacement::SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .filter(|c| !ACTIVE_METALS.iter().any(|m| m.key == c.reduced))
        .find(|c| moles_in(vessel, c.reduced, Phase::Solid) > crate::OBSERVABLE_MOLES)
        .map(|c| c.reduced)
}

/// Resolve the electrode pair from the materials actually present.
/// With two electrode metals the nobler one is the positive/sacrificial
/// anode and the more active one the negative electrode; with one metal the
/// metal is the sacrificial anode and the counter-electrode is inert. A
/// metal this module has no dissolution row for still is the electrode and
/// is named as such. Only with no added metal is the kit's carbon
/// positive/inert counter-electrode pair used.
fn resolve_electrodes(
    vessel: &Vessel,
) -> (
    Option<&'static MetalDef>,
    Option<&'static MetalDef>,
    &'static str,
    &'static str,
) {
    let metals = solid_metals_present(vessel);
    match metals.as_slice() {
        [] => match unparameterised_electrode(vessel) {
            Some(metal) => (None, None, metal, "inert"),
            None => (None, None, "carbon", "Al"),
        },
        [only] => (Some(only), None, only.key, "inert"),
        [first, second, ..] => (Some(first), Some(second), first.key, second.key),
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_electrolysed(
    vessel: &Vessel,
    amps: f64,
    seconds: f64,
    electrons: f64,
    cathode_species: &str,
    cathode_moles: f64,
    anode_species: Option<&str>,
    anode_moles: Option<f64>,
    current_efficiency: f64,
    events: &mut Vec<Event>,
) {
    if cathode_moles <= TRACE {
        return;
    }
    let species = SpeciesId::new(cathode_species);
    let molar = crate::species::lookup(&species)
        .map(|d| d.molar_mass)
        .unwrap_or(0.0);
    let per_ion = if cathode_moles > TRACE {
        (electrons * current_efficiency) / cathode_moles
    } else {
        1.0
    };
    events.push(Event::Electrolysed {
        vessel: vessel.id,
        species,
        amps,
        seconds,
        coulombs: amps * seconds,
        electrons: Moles(electrons),
        moles: Moles(cathode_moles),
        grams: cathode_moles * molar,
        per_ion,
        anode_species: anode_species.map(SpeciesId::new),
        anode_moles: anode_moles.map(Moles),
        cathode_species: Some(SpeciesId::new(cathode_species)),
        cathode_moles: Some(Moles(cathode_moles)),
        current_efficiency,
    });
}

/// Generic bulk-electrolyte cell with active/inert electrodes and local
/// zones. The caller has already checked `wants_bulk_cell` and the water
/// budget.
pub fn electrolyse_bulk(vessel: &mut Vessel, amps: f64, seconds: f64, events: &mut Vec<Event>) {
    let electrons = amps * seconds / crate::displacement::FARADAY;
    if electrons <= TRACE {
        return;
    }
    let litmus_red = if has_litmus(vessel) {
        free_ph(vessel).map(|ph| ph <= 5.0)
    } else {
        None
    };
    let concentrated_before = is_concentrated_brine(vessel);
    let (anode_metal, cathode_metal, anode_material, cathode_material) = resolve_electrodes(vessel);

    // Cathode plating is decided from the initial solution inventory, before
    // anodic dissolution adds any new ion.
    let platable = platable_cation(vessel);
    let mut plated_moles = 0.0;
    let mut plated_electrons = 0.0;
    let mut plated_species: Option<&'static str> = None;
    let cathode_zone_index = ensure_zone(
        vessel,
        ZoneTerminal::Cathode,
        cathode_material,
        ZoneSite::BulkLiquid,
        litmus_red,
    );
    if let Some(couple) = platable {
        let available = aqueous_ion_moles(vessel, couple.oxidised) / couple.oxidised_per_reduced;
        let demanded = electrons / couple.electrons;
        let reach = if hydrogen_outranks(vessel, couple) {
            diffusion_reach(vessel, couple.oxidised, seconds) / couple.oxidised_per_reduced
        } else {
            available
        };
        let moles = demanded.min(available).min(reach).max(0.0);
        if moles > TRACE {
            let taken = moles * couple.oxidised_per_reduced;
            withdraw_from_contents(vessel, couple.oxidised, taken);
            vessel.deposit(SpeciesId::new(couple.reduced), Moles(moles), Phase::Solid);
            plated_moles = moles;
            plated_electrons = moles * couple.electrons;
            plated_species = Some(couple.reduced);
            if couple.reduced == "Cu" {
                add_feature(vessel, cathode_zone_index, ZoneFeature::CopperDeposit);
            }
            reaction(
                events,
                vessel,
                &format!(
                    "{} + {} e⁻ → {} on the negative {} electrode",
                    pretty(couple.oxidised),
                    couple.electrons,
                    pretty(couple.reduced),
                    material_name(cathode_material)
                ),
            );
        }
    }

    // Anode: every oxidation this electrode and solution offer shares the
    // current at one common potential (`crate::anode`).
    let surface = if anode_material == "carbon" {
        AnodeSurface::Carbon
    } else {
        AnodeSurface::OxidisedMetal
    };
    let stock = anode_metal.map(|metal| MetalStock {
        key: metal.key,
        moles: moles_in(vessel, metal.key, Phase::Solid),
        electrons: metal.electrons,
    });
    let anode = crate::anode::share_current(vessel, stock, surface, amps, electrons);
    let anode_zone_index = ensure_zone(
        vessel,
        ZoneTerminal::Anode,
        anode_material,
        ZoneSite::BulkLiquid,
        litmus_red,
    );
    let electrode_name = material_name(anode_material);
    let mut chloride_oxidised = 0.0;
    let mut dissolved: Option<(&'static str, f64)> = None;
    let mut anode_product: Option<(&'static str, f64, f64)> = None;
    if anode_material != "carbon" && anode_metal.is_none() {
        events.push(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::NotParameterised,
            Phrase::new(
                "not-modeled.electrode-metal-dissolution",
                "whether the positive {material} electrode itself dissolves: this lab has no reviewed anodic kinetics for {material}, so only the solution is oxidised on it here",
                vec![(
                    "material".to_string(),
                    crate::phrase::Slot::term("species", electrode_name),
                )],
            ),
        ));
    }
    for share in &anode.electrode {
        let equation = match share.route {
            AnodeRoute::Metal => match anode_material {
                "Cu" => "Cu → Cu²⁺ + 2 e⁻",
                "Fe" => "Fe → Fe²⁺ + 2 e⁻",
                "Zn" => "Zn → Zn²⁺ + 2 e⁻",
                "Al" => "Al → Al³⁺ + 3 e⁻",
                _ => "metal → metal ion + electrons",
            },
            AnodeRoute::Ferrocyanide => "[Fe(CN)₆]⁴⁻ → [Fe(CN)₆]³⁻ + e⁻",
            AnodeRoute::Iodide => "2 I⁻ → I₂ + 2 e⁻",
            AnodeRoute::Ferrous => "Fe²⁺ → Fe³⁺ + e⁻",
            AnodeRoute::Bromide => "2 Br⁻ → Br₂ + 2 e⁻",
            AnodeRoute::Chloride => "2 Cl⁻ → Cl₂↑ + 2 e⁻",
            AnodeRoute::Water => "2 H₂O → O₂↑ + 4 H⁺ + 4 e⁻",
        };
        let remark = match (share.route, anode.state) {
            (_, SurfaceState::Passive { .. }) => " (a passive oxide film protects the metal)",
            _ => "",
        };
        reaction(
            events,
            vessel,
            &format!("{equation} at the positive {electrode_name} electrode{remark}"),
        );
    }
    for step in &anode.follow_ups {
        let equation = match (step.oxidant, step.reductant) {
            (AnodeRoute::Chloride, AnodeRoute::Ferrocyanide) => {
                "Cl₂ + 2 [Fe(CN)₆]⁴⁻ → 2 Cl⁻ + 2 [Fe(CN)₆]³⁻"
            }
            (AnodeRoute::Chloride, AnodeRoute::Iodide) => "Cl₂ + 2 I⁻ → 2 Cl⁻ + I₂",
            (AnodeRoute::Chloride, AnodeRoute::Ferrous) => "Cl₂ + 2 Fe²⁺ → 2 Cl⁻ + 2 Fe³⁺",
            (AnodeRoute::Bromide, AnodeRoute::Ferrous) => "Br₂ + 2 Fe²⁺ → 2 Br⁻ + 2 Fe³⁺",
            (AnodeRoute::Chloride, AnodeRoute::Bromide) => "Cl₂ + 2 Br⁻ → 2 Cl⁻ + Br₂",
            (AnodeRoute::Bromide, AnodeRoute::Ferrocyanide) => {
                "Br₂ + 2 [Fe(CN)₆]⁴⁻ → 2 Br⁻ + 2 [Fe(CN)₆]³⁻"
            }
            (AnodeRoute::Bromide, AnodeRoute::Iodide) => "Br₂ + 2 I⁻ → 2 Br⁻ + I₂",
            _ => continue,
        };
        reaction(events, vessel, equation);
    }
    for route in [
        AnodeRoute::Metal,
        AnodeRoute::Ferrocyanide,
        AnodeRoute::Iodide,
        AnodeRoute::Ferrous,
        AnodeRoute::Bromide,
        AnodeRoute::Chloride,
        AnodeRoute::Water,
    ] {
        let taken = anode.net_electrons(route);
        if taken <= TRACE {
            continue;
        }
        let (product, extent) = match route {
            AnodeRoute::Metal => {
                let Some(metal) = anode_metal else { continue };
                let extent = taken / metal.electrons;
                withdraw_from_contents(vessel, metal.key, extent);
                vessel.deposit(SpeciesId::new(metal.ion), Moles(extent), Phase::Aqueous);
                add_feature(vessel, anode_zone_index, metal.feature);
                dissolved = Some((metal.ion, extent));
                (metal.ion, extent)
            }
            AnodeRoute::Ferrocyanide => {
                withdraw_from_contents(vessel, "Fe(CN)6-4", taken);
                vessel.deposit(SpeciesId::new("Fe(CN)6-3"), Moles(taken), Phase::Aqueous);
                add_feature(vessel, anode_zone_index, ZoneFeature::FerricyanideOxidised);
                ("Fe(CN)6-3", taken)
            }
            AnodeRoute::Iodide => {
                withdraw_from_contents(vessel, "I-", taken);
                vessel.deposit(SpeciesId::new("I2"), Moles(taken / 2.0), Phase::Aqueous);
                add_feature(vessel, anode_zone_index, ZoneFeature::IodineBrown);
                ("I2", taken / 2.0)
            }
            AnodeRoute::Ferrous => {
                withdraw_from_contents(vessel, "Fe+2", taken);
                vessel.deposit(SpeciesId::new("Fe+3"), Moles(taken), Phase::Aqueous);
                ("Fe+3", taken)
            }
            AnodeRoute::Bromide => {
                withdraw_from_contents(vessel, "Br-", taken);
                vessel.deposit(SpeciesId::new("Br2"), Moles(taken / 2.0), Phase::Aqueous);
                ("Br2", taken / 2.0)
            }
            AnodeRoute::Chloride => {
                // The chlorine itself is booked with the cathode's
                // hydroxide below: absorbed as hypochlorite or evolved.
                withdraw_from_contents(vessel, "Cl-", taken);
                chloride_oxidised = taken / 2.0;
                add_feature(vessel, anode_zone_index, ZoneFeature::ChlorineBleach);
                add_feature(vessel, anode_zone_index, ZoneFeature::Acid);
                ("Cl2", taken / 2.0)
            }
            AnodeRoute::Water => {
                let oxygen = taken / 4.0;
                withdraw_from_contents(vessel, "water", 2.0 * oxygen);
                vessel.deposit(SpeciesId::new("H+"), Moles(taken), Phase::Aqueous);
                emit_gas(vessel, "O2", oxygen, events);
                add_feature(vessel, anode_zone_index, ZoneFeature::OxygenBubbles);
                ("O2", oxygen)
            }
        };
        // The run's event has room for one anode product: the main one.
        if anode_product.is_none_or(|(_, _, most)| taken > most) {
            anode_product = Some((product, extent, taken));
        }
    }
    let anode_species = anode_product.map(|(species, _, _)| species);
    let anode_moles_value = anode_product.map(|(_, moles, _)| moles);

    // Cathode hydrogen remainder and the undivided-cell fate of the
    // cathodic hydroxide / anodic chlorine.
    let h2_electrons = (electrons - plated_electrons).max(0.0);
    let h2_moles = h2_electrons / 2.0;
    let active_metal_cell = anode_metal.is_some();
    let mut absorbed_hypochlorite = 0.0;
    if h2_electrons > TRACE {
        if concentrated_before && chloride_oxidised > TRACE && !active_metal_cell {
            let absorb = chloride_oxidised.min(h2_electrons / 2.0);
            if absorb > TRACE {
                let water_net = (h2_electrons - absorb).max(0.0);
                withdraw_from_contents(vessel, "water", water_net);
                vessel.deposit(SpeciesId::new("ClO-"), Moles(absorb), Phase::Aqueous);
                vessel.deposit(SpeciesId::new("Cl-"), Moles(absorb), Phase::Aqueous);
                absorbed_hypochlorite = absorb;
                add_feature(vessel, cathode_zone_index, ZoneFeature::Hydroxide);
                add_feature(vessel, cathode_zone_index, ZoneFeature::HydrogenBubbles);
                reaction(events, vessel, "Cl₂ + 2 OH⁻ → ClO⁻ + Cl⁻ + H₂O");
            }
            if h2_electrons - 2.0 * absorb > TRACE {
                let extra = h2_electrons - 2.0 * absorb;
                vessel.deposit(SpeciesId::new("OH-"), Moles(extra), Phase::Aqueous);
            }
        } else if active_metal_cell {
            withdraw_from_contents(vessel, "water", h2_electrons);
            deposit_zone(
                vessel,
                cathode_zone_index,
                "OH-",
                h2_electrons,
                Phase::Aqueous,
            );
            move_spectator_cation_to_zone(vessel, cathode_zone_index, h2_electrons);
            add_feature(vessel, cathode_zone_index, ZoneFeature::Hydroxide);
            add_feature(vessel, cathode_zone_index, ZoneFeature::HydrogenBubbles);
            reaction(
                events,
                vessel,
                "2 H₂O + 2 e⁻ → H₂↑ + 2 OH⁻ at the negative electrode",
            );
        } else {
            withdraw_from_contents(vessel, "water", h2_electrons);
            vessel.deposit(SpeciesId::new("OH-"), Moles(h2_electrons), Phase::Aqueous);
            add_feature(vessel, cathode_zone_index, ZoneFeature::Hydroxide);
            add_feature(vessel, cathode_zone_index, ZoneFeature::HydrogenBubbles);
            reaction(
                events,
                vessel,
                "2 H₂O + 2 e⁻ → H₂↑ + 2 OH⁻ at the negative electrode",
            );
        }
        if h2_moles > crate::OBSERVABLE_MOLES {
            emit_gas(vessel, "H2", h2_moles, events);
        }
    }

    // Chlorine the cathode's hydroxide did not absorb leaves as gas.
    let free_chlorine = chloride_oxidised - absorbed_hypochlorite;
    if free_chlorine > TRACE {
        emit_gas(vessel, "Cl2", free_chlorine, events);
    }

    // Aluminium foil at the negative electrode in acidic electrolyte also
    // evolves hydrogen chemically; bounded teaching route (no rate claimed).
    if cathode_metal.is_some_and(|m| m.key == "Al") {
        let al_available = moles_in(vessel, "Al", Phase::Solid);
        if al_available > TRACE {
            let acidity = crate::displacement::unspent_acidity(vessel);
            if acidity > crate::OBSERVABLE_MOLES && free_ph(vessel).is_none_or(|ph| ph < 4.0) {
                let extent = (acidity / 3.0).min(al_available).max(0.0);
                if extent > TRACE {
                    crate::displacement::consume_acidity(vessel, 3.0 * extent);
                    withdraw_from_contents(vessel, "Al", extent);
                    vessel.deposit(SpeciesId::new("Al+3"), Moles(extent), Phase::Aqueous);
                    let hydrogen = 1.5 * extent;
                    emit_gas(vessel, "H2", hydrogen, events);
                    add_feature(vessel, cathode_zone_index, ZoneFeature::HydrogenBubbles);
                    reaction(
                        events,
                        vessel,
                        "2 Al + 6 H⁺ → 2 Al³⁺ + 3 H₂↑ on the aluminium foil in acid",
                    );
                }
            }
        }
    }

    // Bounded local copper spots on aluminium when anodic copper dissolves
    // and no cathodic plating ion was available at the start.
    if plated_moles <= TRACE {
        if let (Some(("Cu+2", extent)), Some(cathode)) = (dissolved, cathode_metal) {
            if cathode.key == "Al" && extent > TRACE {
                let cement = (extent * ALUMINIUM_COPPER_CEMENTATION_FRACTION).max(0.0);
                let al_available = moles_in(vessel, "Al", Phase::Solid);
                let cement = cement.min(al_available * 1.5);
                if cement > TRACE {
                    withdraw_from_contents(vessel, "Cu+2", cement);
                    withdraw_from_contents(vessel, "Al", cement * 2.0 / 3.0);
                    vessel.deposit(
                        SpeciesId::new("Al+3"),
                        Moles(cement * 2.0 / 3.0),
                        Phase::Aqueous,
                    );
                    // Book the loose dark copper spots on the aluminium foil
                    // as local surface deposit products so wiping can transfer
                    // them onto paper without moving the bulk electrodes.
                    deposit_zone(vessel, cathode_zone_index, "Cu", cement, Phase::Solid);
                    add_feature(vessel, cathode_zone_index, ZoneFeature::CopperDeposit);
                    reaction(
                        events,
                        vessel,
                        "2 Al + 3 Cu²⁺ → 2 Al³⁺ + 3 Cu (dark copper spots on the aluminium foil)",
                    );
                }
            }
        }
    }

    refresh_charge(vessel);
    let main_electrons = electrons;
    if plated_moles > TRACE {
        let eff = (plated_electrons / main_electrons).clamp(0.0, 1.0);
        emit_electrolysed(
            vessel,
            amps,
            seconds,
            main_electrons,
            plated_species.unwrap_or("Cu"),
            plated_moles,
            anode_species,
            anode_moles_value,
            eff,
            events,
        );
    } else if h2_moles > crate::OBSERVABLE_MOLES {
        emit_electrolysed(
            vessel,
            amps,
            seconds,
            main_electrons,
            "H2",
            h2_moles,
            anode_species,
            anode_moles_value,
            1.0,
            events,
        );
    }
}

/// Electrolysis on a damp paper substrate. Reactions produce local zone
/// products (chlorine, iodine, hydroxide paired with a migrated spectator
/// cation) and bulk ions only where a later bulk reagent must see them
/// (dissolved copper/nickel/iron ions from a sacrificial anode).
pub fn electrolyse_paper(vessel: &mut Vessel, amps: f64, seconds: f64, events: &mut Vec<Event>) {
    let electrons = amps * seconds / crate::displacement::FARADAY;
    if electrons <= TRACE {
        return;
    }
    let litmus_red = if has_litmus(vessel) {
        free_ph(vessel).map(|ph| ph <= 5.0)
    } else {
        None
    };
    let (anode_metal, _cathode_metal, anode_material, cathode_material) =
        resolve_electrodes(vessel);
    let contact_name = material_name(anode_material);
    let mut anode_electrons = electrons;
    let mut anode_species: Option<&'static str> = None;
    let mut anode_moles_value: Option<f64> = None;
    let anode_zone = ensure_zone(
        vessel,
        ZoneTerminal::Anode,
        anode_material,
        ZoneSite::PaperContact,
        litmus_red,
    );
    if let Some(metal) = anode_metal {
        let ion = metal.ion;
        let electrons_per_metal = metal.electrons;
        let available = moles_in(vessel, metal.key, Phase::Solid);
        let extent = (anode_electrons / electrons_per_metal)
            .min(available)
            .max(0.0);
        if extent > TRACE {
            withdraw_from_contents(vessel, metal.key, extent);
            vessel.deposit(SpeciesId::new(ion), Moles(extent), Phase::Aqueous);
            anode_species = Some(ion);
            anode_moles_value = Some(extent);
            anode_electrons = (anode_electrons - extent * electrons_per_metal).max(0.0);
            add_feature(vessel, anode_zone, metal.feature);
            let equation = match metal.key {
                "Cu" => "Cu → Cu²⁺ + 2 e⁻ at the positive paper-cell contact",
                "Fe" => "Fe → Fe²⁺ + 2 e⁻ at the positive paper-cell contact",
                "Zn" => "Zn → Zn²⁺ + 2 e⁻ at the positive paper-cell contact",
                "Al" => "Al → Al³⁺ + 3 e⁻ at the positive paper-cell contact",
                _ => "metal → metal ion + electrons at the positive paper-cell contact",
            };
            reaction(events, vessel, equation);
        }
    }
    if anode_electrons > TRACE {
        let iodide = aqueous_ion_moles(vessel, "I-");
        let extent = (anode_electrons / 2.0).min(iodide / 2.0).max(0.0);
        if extent > TRACE {
            withdraw_from_contents(vessel, "I-", 2.0 * extent);
            deposit_zone(vessel, anode_zone, "I2", extent, Phase::Aqueous);
            anode_species = Some("I2");
            anode_moles_value = Some(extent);
            anode_electrons = (anode_electrons - 2.0 * extent).max(0.0);
            add_feature(vessel, anode_zone, ZoneFeature::IodineBrown);
            reaction(
                events,
                vessel,
                &format!("2 I⁻ → I₂ + 2 e⁻ at the positive {contact_name} contact"),
            );
        }
    }
    if anode_electrons > TRACE {
        let ferro = aqueous_ion_moles(vessel, "Fe(CN)6-4");
        let extent = anode_electrons.min(ferro).max(0.0);
        if extent > TRACE {
            withdraw_from_contents(vessel, "Fe(CN)6-4", extent);
            deposit_zone(vessel, anode_zone, "Fe(CN)6-3", extent, Phase::Aqueous);
            anode_species = Some("Fe(CN)6-3");
            anode_moles_value = Some(extent);
            anode_electrons = (anode_electrons - extent).max(0.0);
            add_feature(vessel, anode_zone, ZoneFeature::FerricyanideOxidised);
            reaction(
                events,
                vessel,
                &format!("[Fe(CN)₆]⁴⁻ → [Fe(CN)₆]³⁻ + e⁻ at the positive {contact_name} contact"),
            );
        }
    }
    if anode_electrons > TRACE {
        let chloride = aqueous_ion_moles(vessel, "Cl-");
        let extent = (anode_electrons / 2.0).min(chloride / 2.0).max(0.0);
        if extent > TRACE {
            withdraw_from_contents(vessel, "Cl-", 2.0 * extent);
            deposit_zone(vessel, anode_zone, "Cl2", extent, Phase::Aqueous);
            anode_species = Some("Cl2");
            anode_moles_value = Some(extent);
            anode_electrons = (anode_electrons - 2.0 * extent).max(0.0);
            add_feature(vessel, anode_zone, ZoneFeature::ChlorineBleach);
            add_feature(vessel, anode_zone, ZoneFeature::Acid);
            if has_litmus(vessel) && litmus_red == Some(false) {
                add_feature(vessel, anode_zone, ZoneFeature::BleachedLitmus);
            }
            reaction(
                events,
                vessel,
                &format!("2 Cl⁻ → Cl₂ + 2 e⁻ at the positive {contact_name} contact"),
            );
        }
    }
    if anode_electrons > TRACE {
        let extent = anode_electrons / 4.0;
        let water = moles_in(vessel, "water", Phase::Liquid);
        let extent = extent.min(water / 2.0).max(0.0);
        if extent > TRACE {
            withdraw_from_contents(vessel, "water", 2.0 * extent);
            deposit_zone(vessel, anode_zone, "H+", 4.0 * extent, Phase::Aqueous);
            emit_gas(vessel, "O2", extent, events);
            anode_species = Some("O2");
            anode_moles_value = Some(extent);
            add_feature(vessel, anode_zone, ZoneFeature::OxygenBubbles);
            add_feature(vessel, anode_zone, ZoneFeature::Acid);
            reaction(
                events,
                vessel,
                "2 H₂O → O₂ + 4 H⁺ + 4 e⁻ at the positive contact",
            );
        }
    }

    // Cathode: plating only if a platable ion was present before the anodic
    // step; otherwise local water reduction gives H2 and an alkaline film.
    let h2_electrons = electrons;
    let h2_moles = h2_electrons / 2.0;
    let cathode_zone = ensure_zone(
        vessel,
        ZoneTerminal::Cathode,
        cathode_material,
        ZoneSite::PaperContact,
        litmus_red,
    );
    if h2_electrons > TRACE {
        let water = moles_in(vessel, "water", Phase::Liquid);
        let electrons_here = h2_electrons.min(water);
        if electrons_here > TRACE {
            withdraw_from_contents(vessel, "water", electrons_here);
            deposit_zone(vessel, cathode_zone, "OH-", electrons_here, Phase::Aqueous);
            move_spectator_cation_to_zone(vessel, cathode_zone, electrons_here);
            add_feature(vessel, cathode_zone, ZoneFeature::Hydroxide);
            add_feature(vessel, cathode_zone, ZoneFeature::HydrogenBubbles);
            reaction(
                events,
                vessel,
                "2 H₂O + 2 e⁻ → H₂ + 2 OH⁻ at the negative contact",
            );
            if electrons_here / 2.0 > crate::OBSERVABLE_MOLES {
                emit_gas(vessel, "H2", electrons_here / 2.0, events);
            }
        }
    }
    refresh_charge(vessel);
    if h2_moles > crate::OBSERVABLE_MOLES {
        emit_electrolysed(
            vessel,
            amps,
            seconds,
            electrons,
            "H2",
            h2_moles,
            anode_species,
            anode_moles_value,
            1.0,
            events,
        );
    }
}

/// Ambient (non-electrode-current) bounded copper chemistry:
/// * copper metal on damp paper with ammonia and atmospheric oxygen slowly
///   produces a blue copper-ammonia spot;
/// * copper metal in alkaline ammoniacal hydrogen peroxide etches to blue
///   copper(II) ammine and catalytically decomposes peroxide to oxygen.
///
/// Called by the bench for contact additions and elapsed steps after the
/// operator has been applied and before the aqueous solve, so the dissolved
/// copper is speciated normally.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AmbientPhase {
    Contact,
    Elapsed {
        seconds: f64,
    },
    /// The liquid was stirred: electrode zones mix in, nothing else happens.
    Stirred,
}

pub fn ambient_step(vessel: &mut Vessel, phase: AmbientPhase, events: &mut Vec<Event>) {
    match phase {
        // The bench has mixed the zones already, before the clock ran.
        AmbientPhase::Contact | AmbientPhase::Elapsed { .. } => {}
        AmbientPhase::Stirred => {
            disperse_bulk_zones(vessel, 1.0);
            return;
        }
    }

    // 1) Damp paper + copper metal + ammonia + air -> blue copper-ammine spot.
    if crate::paper::is_paper(vessel) {
        let cu_solid = moles_in(vessel, "Cu", Phase::Solid);
        if cu_solid > TRACE && has_ammonia(vessel) {
            let water = moles_in(vessel, "water", Phase::Liquid);
            let extent = cu_solid.min(PAPER_COPPER_AMMONIA_LIMIT).min(water).max(0.0);
            if extent > TRACE {
                withdraw_from_contents(vessel, "Cu", extent);
                withdraw_from_contents(vessel, "water", extent);
                vessel.deposit(SpeciesId::new("Cu+2"), Moles(extent), Phase::Aqueous);
                vessel.deposit(SpeciesId::new("OH-"), Moles(2.0 * extent), Phase::Aqueous);
                let zone = ensure_zone(
                    vessel,
                    ZoneTerminal::Local,
                    "Cu",
                    ZoneSite::PaperContact,
                    None,
                );
                add_feature(vessel, zone, ZoneFeature::CopperDissolved);
                reaction(
                    events,
                    vessel,
                    "2 Cu + O₂(air) + 2 H₂O + 8 NH₃ → 2 Cu(NH₃)₄²⁺ + 4 OH⁻ (damp paper, atmospheric oxidation)",
                );
            }
        }
    }

    // 2) Copper metal in alkaline ammoniacal hydrogen peroxide.
    let cu_solid = moles_in(vessel, "Cu", Phase::Solid);
    let peroxide = condensed_moles(vessel, "H2O2");
    if cu_solid > TRACE && peroxide > TRACE && has_ammonia(vessel) {
        let alkaline = free_ph(vessel).is_some_and(|ph| ph >= 8.0)
            || condensed_moles(vessel, "OH-") > TRACE
            || condensed_moles(vessel, "base_equivalents") > TRACE
            || condensed_moles(vessel, "CO3-2") > TRACE
            || condensed_moles(vessel, "HCO3-") > TRACE;
        if alkaline {
            let mut changed = false;
            let etch = (peroxide * COPPER_PEROXIDE_ETCH_FRACTION)
                .min(cu_solid)
                .max(0.0);
            if etch > TRACE {
                let taken = withdraw_from_contents(vessel, "H2O2", etch);
                if taken > TRACE {
                    withdraw_from_contents(vessel, "Cu", taken);
                    vessel.deposit(SpeciesId::new("Cu+2"), Moles(taken), Phase::Aqueous);
                    vessel.deposit(SpeciesId::new("OH-"), Moles(2.0 * taken), Phase::Aqueous);
                    let zone = ensure_zone(
                        vessel,
                        ZoneTerminal::Local,
                        "Cu",
                        ZoneSite::MetalSurface,
                        None,
                    );
                    add_feature(vessel, zone, ZoneFeature::CopperDissolved);
                    add_feature(vessel, zone, ZoneFeature::BlueGlowHalo);
                    reaction(
                        events,
                        vessel,
                        "Cu + H₂O₂ → Cu²⁺ + 2 OH⁻ (ammoniacal peroxide etch)",
                    );
                    changed = true;
                }
            }
            let remaining = condensed_moles(vessel, "H2O2");
            let fraction = match phase {
                AmbientPhase::Contact | AmbientPhase::Stirred => {
                    COPPER_PEROXIDE_CONTACT_DECOMP_FRACTION
                }
                AmbientPhase::Elapsed { .. } => COPPER_PEROXIDE_ELAPSED_DECOMP_FRACTION,
            };
            let decomp = (remaining * fraction).max(0.0);
            if decomp > TRACE {
                let taken = withdraw_from_contents(vessel, "H2O2", decomp);
                if taken > TRACE {
                    vessel.deposit(SpeciesId::new("water"), Moles(taken), Phase::Liquid);
                    emit_gas(vessel, "O2", taken / 2.0, events);
                    let zone = ensure_zone(
                        vessel,
                        ZoneTerminal::Local,
                        "Cu",
                        ZoneSite::MetalSurface,
                        None,
                    );
                    add_feature(vessel, zone, ZoneFeature::CopperDissolved);
                    add_feature(vessel, zone, ZoneFeature::BlueGlowHalo);
                    add_feature(vessel, zone, ZoneFeature::OxygenBubbles);
                    reaction(
                        events,
                        vessel,
                        "2 H₂O₂ → 2 H₂O + O₂↑ (copper-ammine catalysed)",
                    );
                    changed = true;
                }
            }
            let _ = changed;
        }
    }
    if free_ph(vessel).is_some() {
        refresh_charge(vessel);
    }
}

/// Local electrode/metal-surface observation clauses. Paper-contact zones are
/// phrased by `paper::clauses` with the rest of the paper spot vocabulary.
pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let litmus = has_litmus(vessel);
    let glow_obs = crate::chemiluminescence::observe(vessel);
    let glow = glow_obs
        .as_ref()
        .is_some_and(|seen| seen.relative_intensity > 0.05);
    let glow_elapsed = glow_obs.as_ref().map(|seen| seen.elapsed_s).unwrap_or(0.0);
    let h2o2_lots = vessel
        .lots
        .iter()
        .filter(|lot| lot.species.0 == "H2O2")
        .count();
    for zone in &vessel.electrode_zones {
        if zone.site == ZoneSite::PaperContact {
            continue;
        }
        let material = material_name(&zone.material);
        match zone.terminal {
            ZoneTerminal::Anode => {
                if zone.features.contains(&ZoneFeature::CopperDissolved) {
                    out.push(Phrase::bare(
                        "look.electrode-positive-copper",
                        "at the positive copper electrode, a bluish-green local zone of dissolved copper forms under the wire while no gas bubbles develop there",
                    ));
                } else if zone.features.contains(&ZoneFeature::IronDissolved) {
                    out.push(Phrase::bare(
                        "look.electrode-positive-iron",
                        "the positive iron electrode is eaten away as its iron goes into solution as iron(II)",
                    ));
                } else if zone.features.contains(&ZoneFeature::MetalDissolved) {
                    out.push(Phrase::new(
                        "look.electrode-positive-metal",
                        "at the positive {material} electrode, the metal dissolves locally into the surrounding solution",
                        vec![("material".to_string(), crate::phrase::Slot::text(material))],
                    ));
                }
                if zone.features.contains(&ZoneFeature::ChlorineBleach) && zone.material != "carbon"
                {
                    out.push(Phrase::new(
                        "look.electrode-positive-chlorine-metal",
                        "at the positive {material} electrode a local acidic chlorine/bleach zone forms: chlorine bubbles form at the surface, and damp litmus pressed there turns red in places before fading pale",
                        vec![("material".to_string(), crate::phrase::Slot::term("species", material))],
                    ));
                } else if zone.features.contains(&ZoneFeature::ChlorineBleach) {
                    out.push(Phrase::bare(
                        "look.electrode-positive-chlorine",
                        "at the positive carbon electrode a local acidic chlorine/bleach zone forms: chlorine bubbles form at the surface, and damp litmus pressed there turns red in places before fading pale",
                    ));
                }
                if zone.features.contains(&ZoneFeature::IodineBrown) {
                    out.push(Phrase::bare(
                        "look.electrode-positive-iodine",
                        "a brown elemental-iodine zone forms at the positive electrode",
                    ));
                }
                if zone.features.contains(&ZoneFeature::FerricyanideOxidised)
                    && zone.material != "carbon"
                {
                    out.push(Phrase::new(
                        "look.electrode-positive-ferricyanide-metal",
                        "a yellow-green tint spreads from the positive {material} electrode where hexacyanoferrate(II) is oxidised to hexacyanoferrate(III)",
                        vec![("material".to_string(), crate::phrase::Slot::term("species", material))],
                    ));
                } else if zone.features.contains(&ZoneFeature::FerricyanideOxidised) {
                    out.push(Phrase::bare(
                        "look.electrode-positive-ferricyanide",
                        "a bluish shimmer appears around the positive carbon electrode where hexacyanoferrate(II) is oxidised to hexacyanoferrate(III), and the liquid glows softly",
                    ));
                }
                if zone.features.contains(&ZoneFeature::OxygenBubbles)
                    && !zone.features.contains(&ZoneFeature::ChlorineBleach)
                {
                    out.push(Phrase::bare(
                        "look.electrode-positive-oxygen",
                        "bubbles of oxygen rise at the positive electrode",
                    ));
                }
            }
            ZoneTerminal::Cathode => {
                if zone.features.contains(&ZoneFeature::CopperDeposit) {
                    out.push(Phrase::new(
                        "look.electrode-negative-copper-deposit",
                        "dark flakes and spots of copper deposit on the negative {material} electrode",
                        vec![("material".to_string(), crate::phrase::Slot::text(material))],
                    ));
                }
                if zone.features.contains(&ZoneFeature::Hydroxide) {
                    if litmus {
                        out.push(Phrase::new(
                            "look.electrode-negative-alkaline-litmus",
                            "at the negative {material} terminal a local alkaline zone forms: the litmus turns blue at the terminal while the solution near the positive electrode stays essentially unchanged",
                            vec![("material".to_string(), crate::phrase::Slot::text(material))],
                        ));
                    } else if zone.features.contains(&ZoneFeature::HydrogenBubbles) {
                        out.push(Phrase::new(
                            "look.electrode-negative-alkaline-hydrogen",
                            "bubbles of hydrogen gas rise from the negative {material} terminal and hydroxide builds up locally there",
                            vec![("material".to_string(), crate::phrase::Slot::text(material))],
                        ));
                    } else {
                        out.push(Phrase::new(
                            "look.electrode-negative-alkaline",
                            "a local alkaline zone forms around the negative {material} electrode",
                            vec![("material".to_string(), crate::phrase::Slot::text(material))],
                        ));
                    }
                } else if zone.features.contains(&ZoneFeature::HydrogenBubbles) {
                    out.push(Phrase::new(
                        "look.electrode-negative-hydrogen",
                        "bubbles of hydrogen gas rise from the negative {material} terminal",
                        vec![("material".to_string(), crate::phrase::Slot::text(material))],
                    ));
                }
            }
            ZoneTerminal::Local => {
                if zone.features.contains(&ZoneFeature::BlueGlowHalo) && zone.material == "Cu" {
                    if glow && h2o2_lots > 1 && glow_elapsed <= 5.0 {
                        out.push(Phrase::bare(
                            "look.copper-wire-peroxide-glow-returns",
                            "adding more hydrogen peroxide brings back the steady gas evolution and the blue glow halo around the copper wire for a little while as the whole liquid glows blue",
                        ));
                    } else if glow && glow_elapsed <= 15.0 {
                        out.push(Phrase::bare(
                            "look.copper-wire-peroxide-glow",
                            "a blue glow halo surrounds the bare copper wire, gas bubbles evolve around it, the whole liquid glows blue then fades, and the solution turns blue as copper dissolves into the ammoniacal peroxide liquor",
                        ));
                    } else {
                        out.push(Phrase::bare(
                            "look.copper-wire-peroxide-faded",
                            "the blue glow around the copper wire has faded, gas bubbles still evolve around it, and the solution is blue from dissolved copper",
                        ));
                    }
                } else if zone.features.contains(&ZoneFeature::CopperDissolved)
                    && zone.material == "Cu"
                {
                    out.push(Phrase::bare(
                        "look.copper-wire-dissolving",
                        "the bare copper wire dissolves locally and the solution turns blue",
                    ));
                }
            }
        }
    }
    out
}

/// Paper-clause query helpers.
pub fn paper_zone_has(vessel: &Vessel, terminal: ZoneTerminal, feature: ZoneFeature) -> bool {
    vessel.electrode_zones.iter().any(|z| {
        z.site == ZoneSite::PaperContact && z.terminal == terminal && z.features.contains(&feature)
    })
}

pub fn paper_litmus_started_red(vessel: &Vessel) -> Option<bool> {
    vessel
        .electrode_zones
        .iter()
        .filter(|z| z.site == ZoneSite::PaperContact)
        .find_map(|z| z.litmus_started_red)
}

/// Concentrated-brine hypochlorite forces the extended-chemistry dataset,
/// whose Halite solubility is outside its validated concentrated domain and
/// can precipitate salt that the real brine keeps dissolved. A vessel that
/// carries a bulk chlorine/bleach electrode zone and hypochlorite is kept
/// with that precipitated salt redissolved as its ions so the observable is
/// the clear hypochlorite liquor the electrochemistry made, not a fallback
/// activity-model artefact. The notice already printed by the aqueous route
/// states the limitation of that domain.
pub fn recover_precipitated_brine_salt(vessel: &mut Vessel) -> Option<f64> {
    let bulk_chlorine_zone = vessel.electrode_zones.iter().any(|zone| {
        zone.site == ZoneSite::BulkLiquid && zone.features.contains(&ZoneFeature::ChlorineBleach)
    });
    if !bulk_chlorine_zone || aqueous_ion_moles(vessel, "ClO-") <= crate::OBSERVABLE_MOLES {
        return None;
    }
    let salt = moles_in(vessel, "NaCl", Phase::Solid);
    if salt <= crate::OBSERVABLE_MOLES {
        return None;
    }
    let removed = vessel
        .withdraw_phase(&SpeciesId::new("NaCl"), Moles(salt), Phase::Solid)
        .0;
    if removed <= crate::OBSERVABLE_MOLES {
        return None;
    }
    vessel.deposit(SpeciesId::new("Na+"), Moles(removed), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("Cl-"), Moles(removed), Phase::Aqueous);
    refresh_charge(vessel);
    Some(removed)
}

fn pretty(key: &str) -> String {
    crate::species::lookup_key(key)
        .map(|d| d.name.to_string())
        .unwrap_or_else(|| key.to_string())
}
