//! Electrolysis, headspace gas, operator-touch, and classification helpers for `Bench`.

use crate::material::{MaterialBasis, MaterialRecipe};
use crate::ops::{Event, Operator};
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Grams, Liters, Moles, Pascal};
use crate::vessel::{Headspace, Vessel, VesselId};

use super::{BenchError, STIR_BAR_LENGTH_M};

pub(super) fn stir_bar_tip_speed_m_s(rpm: f64) -> f64 {
    std::f64::consts::PI * STIR_BAR_LENGTH_M * rpm / 60.0
}

/// Refuse the whole current dose before any electrode product is booked.
/// The represented route is aqueous: exhausting the last observable solvent
/// would require a different phase/voltage model, so that endpoint is declined.
pub(super) fn require_electrolysis_water(vessel: &Vessel, required: f64) -> Result<(), BenchError> {
    let available: f64 = vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == "water" && portion.phase == Phase::Liquid)
        .map(|portion| portion.moles.0)
        .sum();
    if !required.is_finite()
        || required < 0.0
        || !available.is_finite()
        || available - required <= crate::OBSERVABLE_MOLES
    {
        return Err(BenchError::InvalidState(format!(
            "electrolysis water budget: requested dose requires {required} mol liquid water, \
             available {available} mol; an observable aqueous solvent remainder is required. \
             No electrode products or partial current dose were applied"
        )));
    }
    Ok(())
}

/// One `Electrolysed` for a solvent-electrolysis run, with BOTH electrodes
/// named.
///
/// The top-level fields describe the CATHODE, because that is the product
/// the register's Faraday chain walks; `anode_*` and `cathode_*` carry the
/// two half-reactions the run actually resolved. Electrolysing water
/// evolves twice as much hydrogen as oxygen — the whole point of the
/// experiment — and a wire carrying one product's moles cannot say so.
pub(super) fn electrolysed_run(
    vessel: VesselId,
    amps: f64,
    seconds: f64,
    run: &crate::displacement::SolventElectrolysis,
) -> Event {
    let cathode_moles = Moles(run.cathode_moles);
    let anode_evolves = run.anode_moles > crate::OBSERVABLE_MOLES;
    Event::Electrolysed {
        vessel,
        species: run.cathode.clone(),
        amps,
        seconds,
        coulombs: run.coulombs,
        electrons: Moles(run.electrons),
        moles: cathode_moles,
        grams: crate::species::lookup(&run.cathode)
            .map(|d| run.cathode_moles * d.molar_mass)
            .unwrap_or(0.0),
        // Electrons per unit of THIS product, which is the electrons that
        // reached it and not every electron the cell passed. Those are the
        // same number until the plating ion runs out; after that, dividing
        // by the full charge would report copper as taking more than two
        // electrons an atom, which is arithmetic reporting a shortage as a
        // change in the chemistry.
        per_ion: (run.electrons * run.current_efficiency)
            / run.cathode_moles.max(f64::MIN_POSITIVE),
        anode_species: anode_evolves.then(|| run.anode.clone()),
        anode_moles: anode_evolves.then_some(Moles(run.anode_moles)),
        cathode_species: Some(run.cathode.clone()),
        cathode_moles: Some(cathode_moles),
        current_efficiency: run.current_efficiency,
    }
}

/// Which vessels an operator touches (for re-equilibration).
pub(super) fn op_touches(op: &Operator) -> Vec<VesselId> {
    match op {
        Operator::NewVessel { .. }
        | Operator::RemoveVessel { .. }
        // Stocking the shelf changes the cabinet, not a vessel.
        | Operator::StockShelf { .. } => vec![],
        Operator::Add { vessel, .. }
        | Operator::AddSolution { vessel, .. }
        | Operator::AddMaterial { vessel, .. }
        | Operator::Heat { vessel, .. }
        | Operator::Cool { vessel, .. }
        | Operator::Stir { vessel, .. }
        | Operator::Seal { vessel, .. }
        | Operator::SetClosure { vessel, .. }
        | Operator::Regulate { vessel, .. }
        | Operator::Sweep { vessel, .. }
        | Operator::Open { vessel } => vec![*vessel],
        Operator::Evaporate { vessel, .. } | Operator::Ignite { vessel } => vec![*vessel],
        // Electrolysis moves matter, so the vessel is re-settled after it.
        Operator::Electrolyse { vessel, .. } => vec![*vessel],
        Operator::Spill { from, .. } => vec![*from],
        Operator::Discard { vessel } => vec![*vessel],
        Operator::Impact { vessel, .. } => vec![*vessel],
        Operator::RecoverSpill { to, .. } => vec![*to],
        Operator::TransferGas { from, to, .. }
        | Operator::Decant { from, to, .. }
        | Operator::Filter { from, to }
        | Operator::Magnet { from, to }
        | Operator::Distil { from, to, .. }
        | Operator::Drain { from, to }
        | Operator::Extract { from, to, .. } => vec![*from, *to],
        Operator::Mix { a, b, into, .. } => vec![*a, *b, *into],
        Operator::Grind { vessel, .. }
        | Operator::Centrifuge { vessel, .. }
        | Operator::Irradiate { vessel, .. }
        | Operator::Dilute { vessel, .. }
        | Operator::React { vessel, .. }
        | Operator::SpikeNuclide { vessel, .. }
        | Operator::Smell { vessel }
        | Operator::Taste { vessel }
        | Operator::Feel { vessel }
        | Operator::SkimFoam { vessel }
        | Operator::BurnSpoon { vessel }
        | Operator::Particles { vessel }
        | Operator::TestGas { vessel, .. }
        | Operator::Titrate { vessel, .. } => vec![*vessel],
        Operator::WipeSurface { from, to, .. } | Operator::DipInWater { vessel: from, water: to } => {
            vec![*from, *to]
        }
        Operator::Transport {
            chain,
            inlet,
            receiver,
            drain,
            ..
        } => {
            let mut touched = chain.clone();
            touched.push(*receiver);
            // A finite feed is drained, so its solution state is stale too.
            if *drain {
                touched.push(*inlet);
            }
            touched
        }
        Operator::Measure { .. } | Operator::Cell { .. } | Operator::Voltmeter { .. } => vec![],
        Operator::Wait { .. } => vec![],
    }
}

/// Conservative deterministic break thresholds in N·s. Unknown glassware
/// uses the beaker threshold; replay therefore never depends on scene timing.
pub(super) fn impact_threshold_ns(kind: &str) -> f64 {
    match kind {
        "tube" => 0.8,
        "flask" => 1.2,
        "cylinder" => 1.0,
        "crucible" => 2.5,
        _ => 1.5,
    }
}

pub(super) fn material_amount_to_moles(
    recipe: &MaterialRecipe,
    amount: f64,
    data: &species::SpeciesData,
) -> Moles {
    match recipe.basis {
        MaterialBasis::MassFraction => data.moles_from_grams(Grams(amount)),
        MaterialBasis::MoleFraction => Moles(amount),
        MaterialBasis::VolumeFraction => data.moles_from_liters(Liters(amount / 1000.0)),
    }
}

pub(super) fn vent_headspace(vessel: &mut Vessel) -> Vec<(SpeciesId, Moles)> {
    let gases = vessel
        .contents
        .iter()
        .filter(|portion| portion.phase == Phase::Gas)
        .map(|portion| (portion.species.clone(), portion.moles))
        .collect();
    vessel
        .contents
        .retain(|portion| portion.phase != Phase::Gas);
    gases
}

/// Fill a newly material-closed boundary from the environment it replaced.
/// An open room contributes dry air; an inert sweep contributes nitrogen.
/// Reconfiguring an already closed boundary preserves its existing inventory.
pub(super) fn trap_boundary_gas(
    vessel: &mut Vessel,
    previous: Headspace,
    volume: Liters,
    pressure: Pascal,
) -> Moles {
    if matches!(
        previous,
        Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
    ) {
        return Moles(0.0);
    }

    const R_LITRE_PASCAL: f64 = 8_314.462_618;
    const AIR_N2: f64 = 0.7901;
    const AIR_O2: f64 = 0.2095;
    const AIR_CO2: f64 = 0.0004;
    let moles = pressure.0 * volume.0 / (R_LITRE_PASCAL * vessel.temperature.0);
    if matches!(previous, Headspace::Swept { .. }) {
        vessel.deposit(SpeciesId::new("N2"), Moles(moles), Phase::Gas);
    } else {
        vessel.deposit(SpeciesId::new("N2"), Moles(moles * AIR_N2), Phase::Gas);
        vessel.deposit(SpeciesId::new("O2"), Moles(moles * AIR_O2), Phase::Gas);
        vessel.deposit(SpeciesId::new("CO2"), Moles(moles * AIR_CO2), Phase::Gas);
    }
    Moles(moles)
}

/// UNIFAC group decompositions for the partitioning solutes and the two
/// curated layer solvents. A solute earns partitioning by entering this
/// table; everything else travels entirely with the water it is
/// dissolved in, which is exactly right for ions.
/// Whether a dissolved species carries a charge.
///
/// The line between "outside the method" and "outside the model" for a
/// partition column: a column separates by how a NEUTRAL solute divides
/// between two phases, so an ion is genuinely outside the method however
/// good the parameters get — it wants ion exchange. A neutral solute with
/// no curated decomposition is merely unparameterised, and a real column
/// would separate it.
pub(super) fn is_ionic(species: &SpeciesId) -> bool {
    crate::stoich::parse_formula(&species.0)
        .map(|f| f.charge != 0.0)
        .unwrap_or(false)
}
