//! One gas–liquid boundary for every route that makes a gas.
//!
//! # The cause this closes
//!
//! Before this module each route decided on its own what a gas it made
//! did at the vessel's boundary. The curated rows wrote every `↑` product
//! straight out of an open vessel (`Event::GasEvolved`), so bleach and acid
//! sent all of its chlorine into the room and left a neutral salt solution
//! behind, although chlorine is soluble (Henry's constant 0.092 mol L⁻¹
//! atm⁻¹, Sander 2015) and hydrolyses to HClO, H⁺ and Cl⁻. The kinetic
//! clocks did the opposite for most gases: the oxygen from peroxide stayed
//! as a gas portion inside an OPEN beaker, so it was listed in the ledger,
//! never left, and could not be tested because an open vessel "keeps no
//! gas". Sulfur dioxide and hydrogen sulfide had a third, correct path
//! ([`crate::volatility::settle_open_vessel_gas`]).
//!
//! # The model
//!
//! A gas made in a vessel goes to exactly one owner, chosen by the gas, not
//! by the route that made it ([`open_owner`]):
//!
//! * an owned headspace (sealed or pressure-controlled) keeps it;
//! * over an open vessel, a gas whose dissolved form has an aqueous owner
//!   on this bench dissolves up to its **bubble threshold** — the amount
//!   the liquid holds under one atmosphere of the pure gas, `H(T)·V_liq` —
//!   and only the excess escapes as bubbles. Chlorine is held in the
//!   chlorine-water pool whose hydrolysis [`crate::chlorine`] solves to its
//!   NBS constant; SO₂ and H₂S dissolve to their aqueous keys;
//! * CO₂ stays with the carbonate tail, which already owns its exchange
//!   with the room (`GasExchangeClock`, `carbonate_endpoint`);
//! * every other gas escapes. These are the sparingly soluble ones — O₂
//!   (1.3·10⁻³ mol L⁻¹ atm⁻¹), H₂ (7.8·10⁻⁴), N₂ (6.4·10⁻⁴), Sander 2015 —
//!   whose bubble threshold in a 50 mL beaker is a few tens of micromoles,
//!   below what the ledger reports and with no aqueous owner to hold it.
//!   That omission is the model boundary, stated here.
//!
//! What crossed the boundary is remembered on the vessel for one step
//! ([`crate::vessel::Vessel::gas_evolution`]): the eye reads it as bubbling
//! and the gas tests read it as the gas at the mouth of the vessel, which
//! is where a learner holds a glowing splint over fizzing peroxide.
//!
//! Dissolved chlorine left over in an open vessel then relaxes toward
//! chlorine-free room air through the same still-surface liquid film the
//! bench uses for CO₂ and ammonia ([`chlorine_film_outflux`]).
//!
//! All of it is a phase relabel or a departure of whole moles: atoms and
//! charge are conserved exactly, and no heat is booked for the crossing.

use crate::co_boiling::Volatile;
use crate::ops::Event;
use crate::species::{Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::{Headspace, Vessel};

/// One parcel of gas that left through the open boundary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EvolvedGas {
    pub species: SpeciesId,
    pub moles: f64,
    /// Duration of the step the gas left in; zero for an instantaneous step.
    pub seconds: f64,
}

/// What is left of a pressure for the gases over water, atm: the vapour of the
/// water takes its share (3 % of an atmosphere at 25 °C, 9 % at 45 °C, half at
/// 82 °C). Tables of gases in water at "1 atm total pressure" mean this. At
/// the boil the steam carries the gas off, which `steam` works out; from 1 K
/// below it, as near as a boiling point is known, 3 % are left here.
///
/// The vapour is that of pure water times `activity`, the water's in what is
/// dissolved in it. Far below the boil that changes little; at the boil it is
/// all that is left for a gas.
pub fn pressure_beside_vapour_atm(pressure_pa: f64, t_k: f64, activity: f64) -> f64 {
    let total = pressure_atm(pressure_pa);
    let vapour = match crate::solve::water_saturation_kpa(t_k) {
        Some(kpa) => activity * kpa / crate::dryness::ATMOSPHERE_KPA,
        None if t_k > crate::states::WATER_BOILING_K => total,
        None => 0.0,
    };
    beside_atm(total, vapour)
}

fn beside_atm(total: f64, vapour: f64) -> f64 {
    (total - vapour).max(0.03 * total)
}

fn pressure_atm(pressure_pa: f64) -> f64 {
    if pressure_pa.is_finite() && pressure_pa > 0.0 {
        pressure_pa / (crate::dryness::ATMOSPHERE_KPA * 1000.0)
    } else {
        1.0
    }
}

/// Pressures (atm) that the volatile liquids hold over their mixture at `t_k`,
/// in their order: `aᵢ Pᵢ(T)`, as where they boil ([`crate::co_boiling`]), with
/// the steam table for water. `water` is what dissolved matter leaves of its
/// activity.
pub(crate) fn vapours_atm(liquids: &[Volatile], t_k: f64, water: f64) -> Vec<f64> {
    crate::co_boiling::activities(liquids, t_k, water)
        .into_iter()
        .zip(liquids)
        .map(|(activity, liquid)| {
            let measured = (liquid.key == "water")
                .then(|| crate::solve::water_saturation_kpa(t_k))
                .flatten();
            let pure = measured
                .or_else(|| crate::dryness::pure_vapour_pressure_kpa(liquid.key, t_k))
                .unwrap_or(0.0);
            activity * pure / crate::dryness::ATMOSPHERE_KPA
        })
        .collect()
}

/// Whether water is the only liquid with a vapour here, or there is none.
fn only_water(liquids: &[Volatile]) -> bool {
    liquids.iter().all(|liquid| liquid.key == "water")
}

/// What a dissolved gas has to reach before it forms bubbles, atm. A bubble
/// holds the vapour of the liquids too ([`pressure_beside_vapour_atm`]).
pub fn bubble_pressure_atm(vessel: &Vessel) -> f64 {
    let activity = crate::solve::vessel_water_activity(vessel);
    let liquids = crate::co_boiling::volatiles(vessel);
    let (pressure, t) = (vessel.pressure.0, vessel.temperature.0);
    if only_water(&liquids) {
        return pressure_beside_vapour_atm(pressure, t, activity);
    }
    let vapours: f64 = vapours_atm(&liquids, t, activity).iter().sum();
    beside_atm(pressure_atm(pressure), vapours)
}

/// Bubbles of gas leave a liquid full of its vapour. Takes that vapour and its
/// heat of vaporisation out of `vessel` for `gas` mol that went through it, and
/// returns what went, mol of each liquid. `heat_kept` is the share of the
/// step's heat that the room has not made good; `began` is the temperature (K)
/// the step started from.
///
/// Every volatile liquid goes by its own share of the pressure, so spirit loses
/// alcohol before water, and a layer that floats on the water goes with it. So
/// do volatile acids and gases dissolved in the water ([`crate::steam`]), but
/// for the gases `made` in this step; they are told as gases in `events`.
///
/// Worked out bubble by bubble. What makes the gas also makes or takes the
/// step's heat, so each bubble meets the liquid on its way from `began` to
/// where the step ends, cooled by the bubbles before it. Near the boil that is
/// several times less vapour than if all of them left at the end.
pub(crate) fn carry_vapour(
    vessel: &mut Vessel,
    gas: f64,
    heat_kept: f64,
    began: f64,
    made: &[SpeciesId],
    events: &mut Vec<Event>,
) -> Vec<(SpeciesId, f64)> {
    const PARCELS: usize = 40;
    const FREEZING_K: f64 = 273.15;
    /// Rounds in which what goes dissolved in the bubbles and the cold it
    /// makes agree, and how well, K.
    const SETTLING: usize = 24;
    const SETTLED_K: f64 = 0.02;
    struct Bubbled {
        t: f64,
        gone: Vec<f64>,
        /// The water's vapour, its pressure and the temperature it left at,
        /// for what goes beside it.
        warmth: f64,
        pressed: f64,
    }
    let liquids = crate::co_boiling::volatiles(vessel);
    if !(gas.is_finite() && gas > 0.0) || liquids.is_empty() {
        return Vec::new();
    }
    let watery = only_water(&liquids);
    let total = pressure_atm(vessel.pressure.0);
    let activity = crate::solve::vessel_water_activity(vessel);
    let start = vessel.temperature.0;
    let began = if began.is_finite() && began > 0.0 {
        began
    } else {
        start
    };
    let liquid_capacity: Vec<f64> = liquids
        .iter()
        .map(|liquid| {
            crate::species::lookup_key(liquid.key).map_or(0.0, |data| {
                crate::states::heat_capacity_at(data, Phase::Liquid, start)
            })
        })
        .collect();
    let water = liquids.iter().position(|liquid| liquid.key == "water");
    let mut solution = water.and_then(|_| crate::steam::Solution::in_bubbles(vessel, made));
    let in_them = solution.clone();
    let whole = vessel.heat_capacity();
    // The bubbles one after the other, each mole of water vapour in them with
    // `beside_j` for what goes along dissolved.
    let mut bubble_through = |beside_j: f64| {
        // Half a bubble's share of the step's heat, before and after it leaves.
        let share = (start - began) / (2 * PARCELS) as f64;
        let mut liquids = liquids.clone();
        let mut capacity = whole;
        let mut out = Bubbled {
            t: began,
            gone: vec![0.0; liquids.len()],
            warmth: 0.0,
            pressed: 0.0,
        };
        for _ in 0..PARCELS {
            out.t += share;
            let vapours = if watery {
                vec![total - pressure_beside_vapour_atm(vessel.pressure.0, out.t, activity)]
            } else {
                vapours_atm(&liquids, out.t, activity)
            };
            let dissolved = match (&mut solution, water) {
                (Some(solution), Some(at)) => {
                    vapours[at] * solution.beside_vapour(out.t, vapours[at])
                }
                _ => 0.0,
            };
            let sum: f64 = vapours.iter().sum::<f64>() + dissolved;
            let beside = beside_atm(total, sum);
            // Past the boil the vapours share what the gas leaves them.
            let fill = if sum > 0.0 {
                (total - beside) / sum
            } else {
                0.0
            };
            let mut heat = 0.0;
            for (i, liquid) in liquids.iter_mut().enumerate() {
                let parcel = gas / PARCELS as f64 * vapours[i] * fill / beside;
                // A liquid that is nearly gone is not dried by its last bubbles.
                let parcel = parcel.min(0.5 * liquid.moles);
                liquid.moles -= parcel;
                out.gone[i] += parcel;
                heat += parcel
                    * if liquid.key == "water" {
                        crate::solve::water_vaporisation_j(out.t, false) + beside_j
                    } else {
                        crate::co_boiling::latent_j(liquid.key)
                    };
                capacity -= parcel * liquid_capacity[i];
                if water == Some(i) {
                    out.warmth += parcel * out.t;
                    out.pressed += parcel * vapours[i];
                }
            }
            // Water would freeze; other liquids and what they are mixed with go on.
            let floor = if watery { FREEZING_K } else { 0.0 };
            if capacity > 0.0 && out.t > floor {
                out.t = (out.t - heat * heat_kept / capacity).max(floor);
            }
            out.t += share;
        }
        out
    };
    let mut bubbled = bubble_through(0.0);
    let along = in_them.as_ref().zip(water).and_then(|(solution, at)| {
        let read = |bubbled: &Bubbled| {
            let vapour = bubbled.gone[at];
            (vapour > 0.0).then(|| {
                let (k, pressed) = (bubbled.warmth / vapour, bubbled.pressed / vapour);
                (
                    solution.clone().carried_below_the_boil(vapour, k, pressed),
                    vapour,
                )
            })
        };
        let (mut carried, mut vapour) = read(&bubbled)?;
        // What goes along cools the liquid too, and a cooler one gives off
        // less of everything: both are had together.
        let mut booked = 0.0;
        for _ in 0..SETTLING {
            let whole_j = carried.heat_j - booked * vapour;
            if (whole_j * heat_kept / whole).abs() < SETTLED_K {
                break;
            }
            booked = 0.5 * (booked + carried.heat_j / vapour);
            bubbled = bubble_through(booked);
            (carried, vapour) = read(&bubbled)?;
        }
        Some((carried, booked * vapour))
    });
    let mut left = Vec::new();
    for (liquid, &moles) in liquids.iter().zip(&bubbled.gone) {
        let id = SpeciesId::new(liquid.key);
        let taken = vessel.withdraw_phase(&id, Moles(moles), Phase::Liquid).0;
        if taken > 0.0 {
            left.push((id, taken));
        }
    }
    vessel.temperature = crate::units::Kelvin(bubbled.t);
    if let Some((carried, booked_j)) = along {
        events.extend(carried.leave(vessel));
        let capacity = vessel.heat_capacity();
        if capacity > 0.0 {
            let t = bubbled.t - (carried.heat_j - booked_j) * heat_kept / capacity;
            vessel.temperature = crate::units::Kelvin(t.max(0.0));
        }
    }
    if !watery {
        // The heat the liquids gave on mixing is wanted back as they part.
        let mixing = crate::hmix::excess_taken_from(vessel);
        let capacity = vessel.heat_capacity();
        if capacity > 0.0 {
            let t = vessel.temperature.0 + mixing * heat_kept / capacity;
            vessel.temperature = crate::units::Kelvin(t.max(0.0));
        }
    }
    vessel.refresh_pressure();
    left
}

/// The gas (mol) that bubbled out of the liquid of `vessel` in these events of
/// one step. Not a flame's, which never was in the liquid; not what boiling
/// drove off, whose steam is booked; not the `surface` parcels of the film
/// clock, nor on a wait chlorine and the acids of
/// [`crate::drying`], which leave the same way.
pub(crate) fn bubbled_through(
    events: &[Event],
    vessel: crate::vessel::VesselId,
    wait: bool,
    surface: f64,
) -> f64 {
    let mut gas = 0.0;
    for event in events {
        match event {
            Event::ThermalEquilibrium { vessel: id, .. } | Event::Burst { vessel: id, .. }
                if *id == vessel =>
            {
                return 0.0
            }
            Event::GasEvolved {
                vessel: id,
                species,
                moles,
            } if *id == vessel => {
                if species.0 == "water" {
                    return 0.0;
                }
                // What a liquid gives off is its own vapour, not a gas that
                // goes through it.
                let liquid = crate::species::lookup(species)
                    .is_some_and(|data| data.standard_phase == Phase::Liquid);
                // Nor is that of phenol, which melted before it boiled.
                let boiled = events.iter().any(|event| {
                    matches!(
                        event,
                        Event::StateChanged {
                            vessel: id,
                            species: of,
                            from: Phase::Liquid,
                            to: Phase::Gas,
                            ..
                        } if *id == vessel && of == species
                    )
                });
                if liquid || boiled {
                    continue;
                }
                let acid = |key: &str| crate::acid_vapour::acids().iter().any(|a| a.acid == key);
                let by_the_surface = wait
                    && (matches!(open_owner(&species.0), OpenOwner::ChlorinePool)
                        || acid(&species.0));
                if !by_the_surface && moles.0.is_finite() {
                    gas += moles.0.max(0.0);
                }
            }
            _ => {}
        }
    }
    (gas - surface).max(0.0)
}

/// What the film clock lets out by the surface in this step, mol: parcels that
/// wait in the vessel for the solve to spend them.
pub(crate) fn surface_parcels(vessel: &Vessel) -> f64 {
    [
        vessel.pending_co2_transfer_mol,
        vessel.pending_h2s_transfer_mol,
        vessel.pending_nh3_transfer_mol,
    ]
    .iter()
    .map(|parcel| (-parcel).max(0.0))
    .sum()
}

/// Who owns a gas that a route made in an open vessel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenOwner {
    /// Molecular chlorine: the chlorine-water pool (Henry cap + hydrolysis).
    ChlorinePool,
    /// A Henry's-law uptake to an aqueous key, up to the bubble threshold.
    HenryUptake,
    /// The carbonate tail owns CO₂'s exchange with the room.
    CarbonateTail,
    /// Sparingly soluble with no aqueous owner: escapes as bubbles.
    Escapes,
}

/// The single table: the gas decides its owner.
pub fn open_owner(species: &str) -> OpenOwner {
    if species == "Cl2" {
        OpenOwner::ChlorinePool
    } else if crate::volatility::OPEN_BOUNDARY_UPTAKE.contains(&species) {
        OpenOwner::HenryUptake
    } else if species == "CO2" {
        OpenOwner::CarbonateTail
    } else {
        OpenOwner::Escapes
    }
}

/// Write `n` mol of a gas a route just made, through the one boundary.
///
/// An owned headspace keeps it (`GasContained`); an open vessel routes it
/// by [`open_owner`]; a swept or otherwise non-retaining boundary loses it
/// (`GasEvolved`).
pub fn release(vessel: &mut Vessel, species: SpeciesId, n: Moles, events: &mut Vec<Event>) {
    if !(n.0.is_finite() && n.0 > 0.0) {
        return;
    }
    if vessel.retain_gas(species.clone(), n) {
        events.push(Event::GasContained {
            vessel: vessel.id,
            species,
            moles: n,
        });
        return;
    }
    if matches!(vessel.headspace, Headspace::Open) {
        match open_owner(&species.0) {
            OpenOwner::ChlorinePool => {
                crate::chlorine::emit_chlorine(vessel, n.0, events);
                return;
            }
            OpenOwner::HenryUptake => {
                vessel.deposit(species.clone(), n, Phase::Gas);
                events.extend(crate::volatility::settle_open_vessel_gas(
                    vessel,
                    &[(species, n.0)],
                ));
                return;
            }
            OpenOwner::CarbonateTail | OpenOwner::Escapes => {}
        }
    }
    events.push(Event::GasEvolved {
        vessel: vessel.id,
        species,
        moles: n,
    });
}

/// Update every vessel's [`Vessel::gas_evolution`] from one step's events.
///
/// A step that evolved gas from a vessel replaces its record; a step that
/// advanced time (`seconds > 0`) and evolved none clears it, because the
/// bubbling has stopped. An instantaneous step that evolved nothing (an
/// observation, a dose of something inert) leaves the record alone.
pub fn record(vessels: &mut [Vessel], events: &[Event], seconds: f64) {
    for vessel in vessels.iter_mut() {
        let mut parcels: Vec<EvolvedGas> = Vec::new();
        for event in events {
            if let Event::GasEvolved {
                vessel: id,
                species,
                moles,
            } = event
            {
                if *id != vessel.id || !(moles.0.is_finite() && moles.0 > 0.0) {
                    continue;
                }
                match parcels.iter_mut().find(|p| &p.species == species) {
                    Some(p) => p.moles += moles.0,
                    None => parcels.push(EvolvedGas {
                        species: species.clone(),
                        moles: moles.0,
                        seconds,
                    }),
                }
            }
        }
        if !parcels.is_empty() {
            vessel.gas_evolution = parcels;
        } else if seconds > 0.0 {
            vessel.gas_evolution.clear();
        }
    }
}

/// Carbon dioxide in the room's air, as a share of it.
pub(crate) const ROOM_AIR_CO2: f64 = 0.0004;

/// Molar volume of an ideal gas at `t` K and 1 atm, mL/mol.
fn molar_volume_ml(t: f64) -> f64 {
    crate::volatility::R_LITRE_ATM * t * 1000.0
}

/// Volume (mL at the vessel temperature, 1 atm) of gas evolved in the
/// last step that made any.
pub fn evolved_volume_ml(vessel: &Vessel) -> f64 {
    let n: f64 = vessel.gas_evolution.iter().map(|p| p.moles).sum();
    n * molar_volume_ml(vessel.temperature.0)
}

/// Mole fraction of `key` in the gas streaming out of the vessel's mouth,
/// or `None` when no visible volume of gas left in the last step.
///
/// A vessel bubbling a visible volume of gas sweeps the air out of its own
/// neck, so the gas at the mouth is the evolved gas (the reason a glowing
/// splint held in the neck of a test tube of fizzing peroxide relights).
/// What is still dissolved adds its equilibrium vapour.
pub fn mouth_fraction(vessel: &Vessel, key: &str) -> Option<f64> {
    if evolved_volume_ml(vessel) < crate::appearance::BUBBLES_VISIBLE_ML {
        return None;
    }
    let total: f64 = vessel.gas_evolution.iter().map(|p| p.moles).sum();
    let of: f64 = vessel
        .gas_evolution
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles)
        .sum::<f64>()
        .max(0.0);
    // Bubbles rise through the solution and leave with its vapour, steam as
    // well as a reaction's gas.
    let taken_up = vapour_over_solution_atm(vessel, key).unwrap_or(0.0);
    Some((of / total).max(taken_up).min(1.0))
}

/// Matter available to collect or sweep. The mouth signal in gas_evolution
/// is evidence of gas that already left and is never part of this inventory.
pub(crate) fn transferable_gas(v: &Vessel) -> impl Iterator<Item = (&SpeciesId, f64)> {
    let exposed = v
        .local_regions
        .iter()
        .filter(|region| region.exposes_gas())
        .flat_map(|region| &region.products);
    v.contents
        .iter()
        .chain(exposed)
        .filter(|p| p.phase == Phase::Gas)
        .map(|p| (&p.species, p.moles.0))
        .chain(
            v.dense_gas
                .iter()
                .map(|layer| (&layer.species, layer.moles.0)),
        )
}

/// Partial pressure (atm) of a dissolved volatile above an open solution,
/// from Henry's law on its aqueous inventory: `p = c / H(T)`. `None` when
/// the gas has no reviewed coefficient or nothing is dissolved.
///
/// This is what damp litmus held over a beaker of ammonia solution meets:
/// the vapour in equilibrium with the surface, not a collected headspace.
pub fn vapour_over_solution_atm(vessel: &Vessel, key: &str) -> Option<f64> {
    let coeff = crate::properties::henry_lookup(key)?;
    let v = vessel.solvent_volume().0;
    if v <= 0.0 {
        return None;
    }
    let dissolved: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase != Phase::Gas)
        .map(|p| p.moles.0)
        .sum();
    if dissolved <= 0.0 {
        return None;
    }
    let h = crate::properties::henry_at_t(coeff, vessel.temperature.0).value;
    Some(dissolved / v / h)
}

/// Dissolved molecular chlorine leaving an open beaker for room air.
///
/// Room air holds no chlorine, so the whole dissolved pool is driving
/// force; it is spent in the closed form the bench uses for CO₂ and
/// ammonia, `n(t) = n₀(1 − exp(−t/τ))`, `τ = V/(k_L·A)`, with the
/// still-surface liquid-film coefficient [`crate::clock::STILL_SURFACE_K_L_M_PER_S`]
/// and the vessel's free-surface area. Only the molecular Cl₂ pool leaves;
/// HClO re-forms it through the hydrolysis solve at the next chlorine pass.
/// This is a liquid-film estimate (no gas-side resistance, no stirring),
/// not a calibrated rate. Returns the moles that left.
pub fn chlorine_film_outflux(vessel: &mut Vessel, seconds: f64, events: &mut Vec<Event>) -> f64 {
    if !matches!(vessel.headspace, Headspace::Open) || seconds <= 0.0 {
        return 0.0;
    }
    let pool = crate::chlorine::chlorine_pool(vessel);
    let volume_l = vessel.solvent_volume().0;
    if !(pool > 0.0 && volume_l > 0.0) {
        return 0.0;
    }
    let area = crate::clock::free_surface_area_m2(&vessel.label);
    let tau_s = volume_l / (crate::clock::STILL_SURFACE_K_L_M_PER_S * area * 1000.0);
    if !(tau_s.is_finite() && tau_s > 0.0) {
        return 0.0;
    }
    let leave = pool * (-(-seconds / tau_s).exp_m1());
    if !(leave.is_finite() && leave > 1e-12) {
        return 0.0;
    }
    let got = crate::chlorine::take_chlorine(vessel, leave);
    if got > 0.0 {
        vessel.refresh_pressure();
        events.push(Event::GasEvolved {
            vessel: vessel.id,
            species: SpeciesId::new("Cl2"),
            moles: Moles(got),
        });
    }
    got
}

/// Take every gas out of the vessel.
pub(crate) fn vent_headspace(vessel: &mut Vessel) -> Vec<(SpeciesId, Moles)> {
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

/// CAP-25: sealed glass has a limit, and exceeding it is an event, not a
/// scripted animation. The seal fails, the gases vent, and the ledger stays
/// exact through the bang. Whether a closed flame's burst is certain, the flame
/// itself says (`combustion::closed_flame_notes`).
pub(crate) fn vent_if_burst(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if !vessel.is_sealed() || vessel.pressure.0 <= crate::senses::GLASS_BURST_PA {
        return false;
    }
    let id = vessel.id;
    let at = vessel.pressure.0;
    let gases = vent_headspace(vessel);
    vessel.headspace = crate::vessel::Headspace::Open;
    vessel.refresh_pressure();
    events.push(Event::Burst {
        vessel: id,
        at_pa: at,
        rating_pa: crate::senses::GLASS_BURST_PA,
    });
    events.push(Event::HazardWarning {
        severity: crate::solve::Severity::Danger,
        rule: "sealed-vessel-burst".to_string(),
        hazard: "sealed vessel over-pressurised and burst".to_string(),
        real_world: "flying glass and a pressure wave — a sealed \
                     vessel that makes gas or warms up is how real \
                     labs get hurt"
            .to_string(),
    });
    for (species, moles) in gases {
        events.push(Event::GasEvolved {
            vessel: id,
            species,
            moles,
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{Kelvin, Liters};
    use crate::vessel::VesselId;

    fn beaker(water_ml: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(
            SpeciesId::new("water"),
            Moles(water_ml * 0.997 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL),
            Phase::Liquid,
        );
        v
    }

    fn gas(v: &Vessel, key: &str) -> f64 {
        v.contents
            .iter()
            .filter(|p| p.species.0 == key && p.phase == Phase::Gas)
            .map(|p| p.moles.0)
            .sum()
    }

    #[test]
    fn a_boiling_liquid_does_not_bubble_through_itself() {
        let id = VesselId(0);
        let gone = |key: &str| Event::GasEvolved {
            vessel: id,
            species: SpeciesId::new(key),
            moles: Moles(0.1),
        };
        for key in ["water", "toluene", "ethanol", "formic_acid"] {
            assert_eq!(bubbled_through(&[gone(key)], id, false, 0.0), 0.0, "{key}");
        }
        let with_gas = [gone("toluene"), gone("CO2")];
        assert_eq!(bubbled_through(&with_gas, id, false, 0.0), 0.1);
    }

    #[test]
    fn the_gas_not_the_route_chooses_the_owner() {
        assert_eq!(open_owner("Cl2"), OpenOwner::ChlorinePool);
        assert_eq!(open_owner("SO2"), OpenOwner::HenryUptake);
        assert_eq!(open_owner("hydrogen_sulfide"), OpenOwner::HenryUptake);
        assert_eq!(open_owner("CO2"), OpenOwner::CarbonateTail);
        for g in ["O2", "H2", "N2", "NH2Cl"] {
            assert_eq!(open_owner(g), OpenOwner::Escapes, "{g}");
        }
    }

    #[test]
    fn a_gas_shares_its_bubbles_with_the_vapour_of_the_water() {
        // Hydrogen sulfide in water at 760 mm in all, g per 100 g of water:
        // Winkler 1906, 1912, in Seidell 1919. With 760 mm of the gas alone it
        // would be 0.25 at 40 C, 0.18 at 60 C.
        for (celsius, grams) in [
            (20.0, 0.380),
            (25.0, 0.334),
            (30.0, 0.295),
            (40.0, 0.233),
            (50.0, 0.186),
            (60.0, 0.146),
        ] {
            let mut v = beaker(100.0);
            v.temperature = Kelvin(273.15 + celsius);
            let kg = v.moles_of(&SpeciesId::new("water")).0
                * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            let mut events = Vec::new();
            release(
                &mut v,
                SpeciesId::new("hydrogen_sulfide"),
                Moles(0.05),
                &mut events,
            );
            let held = v.moles_of(&SpeciesId::new("H2S(aq)")).0 * 34.08 / kg / 10.0;
            assert!(
                (held / grams - 1.0).abs() < 0.12,
                "{celsius} C: {held} for {grams}"
            );
        }
    }

    #[test]
    fn the_vapour_of_boiling_water_leaves_next_to_nothing_for_a_gas() {
        let share = |celsius: f64| pressure_beside_vapour_atm(101_325.0, 273.15 + celsius, 1.0);
        assert!((share(25.0) - 0.9687).abs() < 0.001, "{}", share(25.0));
        assert!((share(81.7) - 0.5).abs() < 0.02, "{}", share(81.7));
        assert!((share(100.0) - 0.03).abs() < 1e-9 && share(99.0) > 0.03);
        // On a mountain, at half the pressure, it comes earlier.
        assert!(pressure_beside_vapour_atm(50_662.5, 273.15 + 81.7, 1.0) < 0.016);
        // Salt that lowers the vapour by 7 % leaves as much for the gas.
        let salted = pressure_beside_vapour_atm(101_325.0, 373.15, 0.93);
        assert!((salted - 0.07).abs() < 0.005, "{salted}");
    }

    #[test]
    fn oxygen_made_in_an_open_beaker_leaves_it() {
        let mut v = beaker(50.0);
        let mut events = Vec::new();
        release(&mut v, SpeciesId::new("O2"), Moles(0.003), &mut events);
        assert_eq!(gas(&v, "O2"), 0.0, "an open beaker keeps no oxygen");
        assert!(matches!(
            events.as_slice(),
            [Event::GasEvolved { moles, .. }] if (moles.0 - 0.003).abs() < 1e-15
        ));
    }

    fn water_carried(v: &mut Vessel, gas: f64, heat_kept: f64, began: f64) -> f64 {
        let left = carried(v, gas, heat_kept, began);
        assert!(left.len() == 1 && left[0].0 .0 == "water", "{left:?}");
        left[0].1
    }

    fn carried(v: &mut Vessel, gas: f64, heat_kept: f64, began: f64) -> Vec<(SpeciesId, f64)> {
        carry_vapour(v, gas, heat_kept, began, &[], &mut Vec::new())
    }

    fn mixed(liquids: &[(&str, f64)], celsius: f64) -> Vessel {
        let mut v = beaker(1000.0);
        v.contents.clear();
        for (key, moles) in liquids {
            v.deposit(SpeciesId::new(key), Moles(*moles), Phase::Liquid);
        }
        // Mixed long ago.
        crate::hmix::excess_taken_from(&mut v);
        v.temperature = Kelvin(273.15 + celsius);
        v
    }

    #[test]
    fn bubbles_through_alcohol_take_alcohol() {
        // Pure ethanol holds 7.87 kPa at 25 C (Antoine constants of the NIST
        // WebBook, Ambrose and Sprake 1970): 0.0842 mol a mole of gas.
        let mut v = mixed(&[("ethanol", 100.0)], 25.0);
        let left = carried(&mut v, 0.1, 1.0, 298.15);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].0 .0, "ethanol");
        // The bench draws a line through two measured points, 6 % low here.
        assert!((left[0].1 / 0.00842 - 1.0).abs() < 0.07, "{left:?}");
        assert!(v.temperature.0 < 298.15);
    }

    #[test]
    fn spirit_gives_the_vapour_measured_over_it() {
        // Mole fractions of ethanol in the liquid and in its vapour:
        // D. B. Smith, thesis, University of Aston 1975, tables A2.2, total
        // pressures in a static cell. The first row at 25 C (0.1591, 0.5928)
        // is left out: its activity coefficient is higher than that of the
        // weaker spirit in the next, which cannot be.
        let warm = [
            (0.0892, 0.4608),
            (0.0577, 0.3819),
            (0.0319, 0.2738),
            (0.0162, 0.1820),
        ];
        let cool = [
            (0.1256, 0.5078),
            (0.1052, 0.4684),
            (0.0813, 0.4057),
            (0.0505, 0.3144),
            (0.0307, 0.2398),
        ];
        // The group model alone has seven points too much alcohol in the cold.
        // `crate::thin_solution` brings it to Henry's constant; these rows set
        // how fast that fades. Two series of the thesis (0.24 and 0.35 at
        // 0.031) differ by more than what is left.
        let mut off = Vec::new();
        for (celsius, rows, within) in [(25.07, &cool[..], 0.03), (54.80, &warm[..], 0.03)] {
            for &(liquid, vapour) in rows {
                let mut v = mixed(
                    &[
                        ("water", 100.0 * (1.0 - liquid)),
                        ("ethanol", 100.0 * liquid),
                    ],
                    celsius,
                );
                let began = v.temperature.0;
                let left = carried(&mut v, 0.01, 1.0, began);
                let sum: f64 = left.iter().map(|l| l.1).sum();
                let ethanol = left.iter().find(|(s, _)| s.0 == "ethanol").unwrap().1;
                off.push((celsius, liquid, vapour, ethanol / sum - vapour, within));
            }
        }
        assert!(off.iter().all(|row| row.3.abs() < row.4), "{off:?}");
    }

    #[test]
    fn every_liquid_goes_by_its_own_share() {
        let shares = |liquids: &[(&str, f64)]| {
            let mut v = mixed(liquids, 25.0);
            let before = bubble_pressure_atm(&v);
            let left = carried(&mut v, 0.01, 1.0, 298.15);
            let of = |key: &str| left.iter().find(|(s, _)| s.0 == key).map_or(0.0, |l| l.1);
            // What it takes and what the gas had to push against are one rule.
            let sum: f64 = left.iter().map(|l| l.1).sum();
            assert!((0.01 / (0.01 + sum) / before - 1.0).abs() < 1e-3);
            (of("water"), of("ethanol"), of("toluene"))
        };
        // Spirit gives more alcohol than water, though it holds four times less.
        let (water, ethanol, _) = shares(&[("water", 80.0), ("ethanol", 20.0)]);
        assert!(ethanol > water, "{ethanol} {water}");
        // Two layers do not dilute one another: as much water as without oil.
        let (beside, _, toluene) = shares(&[("water", 80.0), ("toluene", 20.0)]);
        let (alone, ..) = shares(&[("water", 80.0)]);
        assert!((beside / alone - 1.0).abs() < 0.05, "{beside} {alone}");
        assert!(toluene > beside);
    }

    #[test]
    fn strong_acid_fumes_and_weak_acid_does_not() {
        let fumes = |moles: f64| {
            let mut v = mixed(&[("water", 55.508)], 30.0);
            for ion in ["H+", "Cl-"] {
                v.deposit(SpeciesId::new(ion), Moles(moles), Phase::Aqueous);
            }
            let (held, mut events) = (v.moles_of(&SpeciesId::new("Cl-")).0, Vec::new());
            let began = v.temperature.0;
            carry_vapour(&mut v, 0.1, 0.0, began, &[], &mut events);
            let left: f64 = events
                .iter()
                .filter_map(Event::left_as_gas)
                .inspect(|(_, species, _)| assert_eq!(species.0, "HCl"))
                .map(|(.., moles)| moles.0)
                .sum();
            // What left as gas is what the acid lost, ion by ion.
            for ion in ["H+", "Cl-"] {
                let lost = held - v.moles_of(&SpeciesId::new(ion)).0;
                assert!((lost - left).abs() < 1e-9, "{ion}: {lost} {left}");
            }
            left
        };
        assert!(fumes(7.74) > 1e-4);
        assert_eq!(fumes(0.1), 0.0);
    }

    #[test]
    fn bubbles_take_vapour_and_its_heat_along() {
        // Water at 45 °C: 9.59 kPa of vapour beside 91.7 of gas, 0.105 mol a mole.
        let mut v = beaker(1000.0);
        v.temperature = Kelvin(318.15);
        let taken = water_carried(&mut v, 0.1, 1.0, 318.15);
        assert!((taken - 0.0105).abs() < 0.0002, "{taken}");
        let cooled = 318.15 - v.temperature.0;
        let by_hand = taken * 43_100.0 / v.heat_capacity();
        assert!((cooled / by_hand - 1.0).abs() < 0.02, "{cooled} {by_hand}");
        // The room makes the heat good on a long wait, never the water.
        let mut v = beaker(1000.0);
        v.temperature = Kelvin(318.15);
        let slow = water_carried(&mut v, 0.1, 0.0, 318.15);
        assert!((slow - taken).abs() < 0.0002);
        assert_eq!(v.temperature.0, 318.15);
    }

    #[test]
    fn much_gas_cools_near_the_boil_and_then_takes_less() {
        let mut v = beaker(100.0);
        v.temperature = Kelvin(368.15);
        let taken = water_carried(&mut v, 1.0, 1.0, 368.15);
        // At 95 °C each mole would take five; cooling holds it near one.
        assert!(taken > 0.3 && taken < 1.5, "{taken}");
        assert!(v.temperature.0 < 350.0 && v.temperature.0 > 298.15);
    }

    #[test]
    fn gas_made_while_the_liquid_warms_takes_less_than_at_the_end() {
        // From 25 to 85 C with the gas. Steam tables, p/(P-p) at the middle of
        // four equal stretches (32.5, 47.5, 62.5, 77.5 C: 4.9, 10.9, 22.3,
        // 42.7 kPa): 0.051, 0.120, 0.282, 0.728, mean 0.295 a mole. At 85 C
        // (57.8 kPa) it would be 1.33.
        let mut v = beaker(10_000.0);
        v.temperature = Kelvin(358.15);
        let taken = water_carried(&mut v, 0.1, 1.0, 298.15);
        assert!((taken - 0.0295).abs() < 0.003, "{taken}");
        let mut v = beaker(10_000.0);
        v.temperature = Kelvin(358.15);
        let at_the_end = water_carried(&mut v, 0.1, 1.0, 358.15);
        assert!((at_the_end - 0.133).abs() < 0.005, "{at_the_end}");
    }

    #[test]
    fn a_sealed_flask_keeps_what_it_makes() {
        let mut v = beaker(50.0);
        v.headspace = Headspace::Sealed {
            volume: Liters(0.2),
        };
        let mut events = Vec::new();
        release(&mut v, SpeciesId::new("O2"), Moles(0.003), &mut events);
        assert!((gas(&v, "O2") - 0.003).abs() < 1e-15);
        assert!(matches!(events.as_slice(), [Event::GasContained { .. }]));
    }

    #[test]
    fn chlorine_dissolves_to_its_bubble_threshold_and_only_the_excess_bubbles() {
        // 0.092 mol/(L·atm) × 0.05 L = 4.6 mmol held at 1 atm (Sander 2015).
        let mut v = beaker(50.0);
        let mut events = Vec::new();
        release(&mut v, SpeciesId::new("Cl2"), Moles(0.01), &mut events);
        let kept = crate::chlorine::chlorine_pool(&v);
        let escaped: f64 = events
            .iter()
            .filter_map(|e| match e {
                Event::GasEvolved { moles, .. } => Some(moles.0),
                _ => None,
            })
            .sum();
        assert!(kept > 4.0e-3 && kept < 5.0e-3, "kept {kept}");
        assert!((kept + escaped - 0.01).abs() < 1e-12, "conserved");
    }

    #[test]
    fn the_record_keeps_the_last_burst_and_clears_on_a_quiet_wait() {
        let mut vs = vec![beaker(50.0)];
        let events = vec![Event::GasEvolved {
            vessel: VesselId(0),
            species: SpeciesId::new("O2"),
            moles: Moles(0.002),
        }];
        record(&mut vs, &events, 60.0);
        assert_eq!(vs[0].gas_evolution.len(), 1);
        assert!(evolved_volume_ml(&vs[0]) > 40.0);
        assert_eq!(mouth_fraction(&vs[0], "O2"), Some(1.0));
        record(&mut vs, &[], 0.0);
        assert_eq!(vs[0].gas_evolution.len(), 1, "a look does not stop bubbles");
        record(&mut vs, &[], 10.0);
        assert!(vs[0].gas_evolution.is_empty(), "a quiet wait does");
        assert_eq!(mouth_fraction(&vs[0], "O2"), None);
    }

    #[test]
    fn ammonia_solution_has_a_vapour_litmus_can_meet() {
        // 0.01 mol in 50 mL is 0.2 mol/L; over Sander's 59 mol/(L·atm) that
        // is ~3.4e-3 atm of ammonia at the surface.
        let mut v = beaker(50.0);
        v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Aqueous);
        let p = vapour_over_solution_atm(&v, "NH3").unwrap();
        assert!(p > 1e-3 && p < 1e-2, "{p}");
    }

    #[test]
    fn dissolved_chlorine_relaxes_toward_room_air() {
        let mut v = beaker(50.0);
        v.temperature = Kelvin(298.15);
        let mut events = Vec::new();
        release(&mut v, SpeciesId::new("Cl2"), Moles(0.004), &mut events);
        let before = crate::chlorine::chlorine_pool(&v);
        let mut out = Vec::new();
        let left = chlorine_film_outflux(&mut v, 600.0, &mut out);
        let after = crate::chlorine::chlorine_pool(&v);
        assert!(
            left > 0.0 && left < before,
            "some, not all, leaves in 10 min"
        );
        assert!((before - after - left).abs() < 1e-15, "conserved");
        assert!(matches!(out.as_slice(), [Event::GasEvolved { .. }]));
    }
}
