//! KID-12: burning the solids a kitchen actually has, and letting a
//! flame run out of air.
//!
//! Combustion on this bench was, until now, whatever NASA CEA could
//! reach: hand it a hot charge of species the thermochemical data names,
//! and Gibbs minimisation finds the flame. That covers hydrogen, methane,
//! ethanol, magnesium — and it covers none of the three things a child
//! actually sets fire to. `thermo.inp` has no long-chain solid paraffin
//! (its C-numbers stop at naphthalene and n-decyl), no cellulose and no
//! sucrose, and `charge()` declines the WHOLE vessel the moment one
//! species is outside the dataset. So a candle, a sheet of paper and a
//! spoonful of sugar all reached `NotYetModeled` — the honest answer,
//! and a very thin one for the three commonest fires in a house.
//!
//! This module is the curated complement, and it is deliberately small:
//! a table of complete-combustion stoichiometries with a measured heat of
//! combustion each, an autoignition temperature each, and one piece of
//! real physics on top — **a flame needs a minimum oxygen fraction, not
//! merely some oxygen.** That last part is the whole reason the module
//! earns its place, because it is what the classic demonstrations are
//! about:
//!
//! * A candle under a jar goes out **with most of the oxygen still
//!   there** (about 16% of the jar, not 0%). Every child is told the
//!   flame "used up the oxygen"; it did not, and this model says so.
//! * Carbon dioxide poured over a flame puts it out **by dilution**,
//!   without touching the fuel and without reacting with anything. That
//!   is a fire extinguisher, and here it is one line of arithmetic
//!   rather than a special case.
//! * A nitrogen-swept vessel will not light at all.
//!
//! ## What this claims and what it does not
//!
//! It claims: complete combustion to carbon dioxide and water, the heat
//! that releases, the oxygen it consumes, and whether the surrounding gas
//! can still support a flame. It does **not** claim flame temperature
//! (CEA owns that where it has the data), soot, smoke, char, carbon
//! monoxide from incomplete burning, flame spread, a burn *rate*, or
//! anything about a wick. One `ignite` burns what the air allows, all at
//! once; the clock is not modelled. Where NASA data exists, CEA runs
//! first and this solver never sees the vessel — the table below is only
//! for fuels the dataset does not carry.
//!
//! ## Diesel arrived the same way (th-048)
//!
//! The table stopped being three kitchen solids when the corpus asked why
//! diesel and petrol need different ignition conditions. Petrol's
//! surrogate is hexane, which `thermo.inp` HAS, so petrol burns through
//! CEA and never reaches this file. Diesel's surrogate is a C12/C16
//! n-alkane pair, and `thermo.inp`'s saturated chains stop at n-octane
//! and the n-decyl radical — so diesel lands here, exactly as the candle
//! and the paper did, and for exactly the same reason.
//!
//! That routing split is not an accident of data coverage; it is the
//! answer. `burnable` fires the moment a vessel is above a fuel's
//! autoignition temperature with a boundary to burn against, and the
//! diesel surrogates' 476 K and 478 K are below the petrol surrogate's
//! 498 K. Warm a sealed flask of each to 490 K without a spark and the
//! diesel goes; the petrol is answered by `Event::BelowAutoignition` and
//! sits there. That is compression ignition, computed rather than
//! narrated. What this file does NOT carry is the flash point, which is
//! the other half of the real difference and the half that runs the other
//! way — see the `fuel/diesel` recipe's own lot assumptions.

use crate::ops::Event;
use crate::solve::{Equilibrator, SolveError, SolverRouteKind};
use crate::species::Phase;
use crate::units::{Kelvin, Moles};
use crate::vessel::{Headspace, Provenance, Vessel};
use crate::SpeciesId;

mod fuels;

pub use fuels::{
    fuel_of, gas_autoignition, holds_fuel, is_fuel, limiting_oxygen_fraction, Fuel,
    GasAutoignition, ELEMENTAL_FUELS, FUELS, GAS_AUTOIGNITION, LIMITING_OXYGEN_FRACTION,
    MEASURED_LIMITING_OXYGEN,
};

/// Fuels standing in this vessel with oxygen to hand — an O₂ portion, or
/// an open headspace on the room's air — while the vessel is below their
/// autoignition temperature. Each is returned with that temperature. A
/// spark (`ignite`) takes the vessel to 1200 K, above every row here, so
/// a sparked mixture is never on this list.
pub fn unsparked_fuels(vessel: &Vessel) -> Vec<(SpeciesId, f64)> {
    let oxygen = vessel.moles_of(&SpeciesId::new("O2")).0 > crate::OBSERVABLE_MOLES
        || matches!(vessel.headspace, crate::vessel::Headspace::Open);
    if !oxygen {
        return Vec::new();
    }
    GAS_AUTOIGNITION
        .iter()
        .filter(|row| vessel.temperature.0 < row.autoignition_k)
        .filter(|row| vessel.moles_of(&SpeciesId::new(row.species)).0 > crate::OBSERVABLE_MOLES)
        .map(|row| (SpeciesId::new(row.species), row.autoignition_k))
        .collect()
}

/// The oxygen mole fraction of the room's air.
///
/// An open vessel is not a ledger: its headspace is the room, and the
/// room is not tracked. Reporting an open beaker's oxygen fraction as
/// zero because no O₂ portion was ever deposited would be a false
/// reading, and it is the reading `moles_of("O2") / gas_moles()` gives.
/// The same 0.21 that `compartment.rs` fills standard air with.
pub const ROOM_OXYGEN_FRACTION: f64 = 0.21;

/// The oxygen fraction of the gas a flame in this vessel would meet.
///
/// One reading, two boundaries. A closed vessel owns its gas, so the
/// fraction is its own — and that is the number `FlameStarved` reports
/// when a jar puts a candle out. An open or swept vessel does not: the
/// open one draws on the room, and the swept one is a nitrogen purge
/// with none coming.
pub fn oxygen_fraction(vessel: &Vessel) -> f64 {
    match air(vessel) {
        Air::Room => ROOM_OXYGEN_FRACTION,
        Air::Inert => 0.0,
        Air::Owned { oxygen, total } => {
            if total > 0.0 {
                oxygen / total
            } else {
                0.0
            }
        }
    }
}

/// The most flammable thing standing in this vessel, and the temperature
/// it would light itself at.
#[derive(Debug, Clone, PartialEq)]
pub struct IgnitionCandidate {
    /// The species a flame would have taken.
    pub fuel: SpeciesId,
    /// How much of it is there.
    pub moles: Moles,
    /// Its autoignition temperature in air, K.
    pub autoignition_k: f64,
}

/// The candidate a flame held to this vessel would have taken, if any.
///
/// "Most flammable" is the lowest autoignition temperature among the
/// species actually present, and both tables are read: `GAS_AUTOIGNITION`
/// for the vapours the equilibrium solver gates, `FUELS` for the curated
/// solids and liquids NASA CEA cannot name. Reading only one of them
/// would have called a candle unburnable in exactly the vessels the
/// curated table exists for.
///
/// This is a reading of the vessel, not a prediction: it says what is
/// there and what that thing needs, and nothing about whether a solver
/// would burn it.
pub fn ignition_candidate(vessel: &Vessel) -> Option<IgnitionCandidate> {
    let present = |species: &str, autoignition_k: f64| {
        let moles = vessel.moles_of(&SpeciesId::new(species));
        (moles.0 > crate::OBSERVABLE_MOLES).then(|| IgnitionCandidate {
            fuel: SpeciesId::new(species),
            moles,
            autoignition_k,
        })
    };
    GAS_AUTOIGNITION
        .iter()
        .filter_map(|row| present(row.species, row.autoignition_k))
        .chain(
            FUELS
                .iter()
                .filter_map(|fuel| present(fuel.species, fuel.autoignition_k)),
        )
        // Lowest autoignition temperature wins: the thing that would have
        // caught first is the thing the flame was offered. Ties cannot
        // happen between the two tables as they stand, and `min_by` keeps
        // the first if they ever do, which is table order and stable.
        .min_by(|a, b| {
            a.autoignition_k
                .partial_cmp(&b.autoignition_k)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// What the vessel's boundary offers a flame.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Air {
    /// Open to the room: the flame draws as much air as it needs. This
    /// is the same assumption CEA's `charge()` makes for an open vessel,
    /// where the atmosphere supplies oxygen up to the stoichiometric
    /// demand — being consistent with it matters more than either
    /// choice.
    Room,
    /// A closed boundary owns its gas, so the flame has exactly this
    /// much oxygen inside this much gas — and it goes out when the
    /// fraction falls too far, not when the oxygen runs out.
    Owned { oxygen: f64, total: f64 },
    /// A nitrogen purge. There is no oxygen and none is coming.
    Inert,
}

fn air(vessel: &Vessel) -> Air {
    match vessel.headspace {
        Headspace::Open => Air::Room,
        Headspace::Swept { .. } => Air::Inert,
        Headspace::Sealed { .. } | Headspace::PressureControlled { .. } => Air::Owned {
            oxygen: vessel
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Gas && p.species.0 == "O2")
                .map(|p| p.moles.0)
                .sum(),
            total: vessel.gas_moles().0,
        },
    }
}

/// How much fuel a closed vessel's gas can burn before the oxygen
/// fraction reaches the limit.
///
/// Burning ξ moles of fuel takes `a·ξ` oxygen out of the gas and puts
/// `(c + w)·ξ` back in, so both the oxygen and the total move. Solving
///
/// ```text
///   (O₂ − aξ) / (T + (c + w − a)ξ) = f
/// ```
///
/// for ξ gives the extent at which the flame reaches the limiting
/// fraction. A vessel that is ALREADY below the limit returns zero or
/// less: that is the carbon-dioxide extinguisher, and it needs no
/// special case.
fn oxygen_limited_extent(fuel: &Fuel, oxygen: f64, total: f64, char_share: f64) -> f64 {
    let f = limiting_oxygen_fraction(fuel.species);
    // Each carbon left as char removes one O2 and one CO2 from the
    // equation. Gas expansion per extent therefore stays the same.
    let swell = fuel.carbon_dioxide + fuel.water - fuel.oxygen;
    let demand = (fuel.oxygen - char_share * fuel.carbon_dioxide).max(0.0);
    let denominator = demand + f * swell;
    if denominator <= 0.0 {
        return (oxygen / demand.max(1e-12)).max(0.0);
    }
    ((oxygen - f * total) / denominator).max(0.0)
}

const CONDENSED: &[Phase] = &[Phase::Solid, Phase::Liquid, Phase::Aqueous];

/// Only count phases that this route can withdraw. Vapour belongs to
/// the gas solver and must not also generate heat and products here.
fn condensed_moles(vessel: &Vessel, species: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == species && CONDENSED.contains(&p.phase))
        .map(|p| p.moles.0)
        .sum()
}

/// Burning as a solver: it runs where a curated fuel is above its
/// autoignition temperature and there is a boundary to burn against.
#[derive(Debug, Default, Clone, Copy)]
pub struct CombustionEquilibrator;

/// Whether this vessel holds liquid water. Combustion declines those to
/// the aqueous engine, exactly as `cea-thermal` does: a vessel with a
/// solution in it is not a fire, and two solvers must not both own it.
fn has_liquid_water(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
}

/// Shared by the spark trial and its explanation after the spark is gone.
pub(crate) fn sugar_match_blocked(vessel: &Vessel) -> bool {
    vessel.thermal_state.sugar_ignition_barrier
        && crate::material::charring_catalyst_fraction(vessel).is_none()
}

fn burnable(vessel: &Vessel) -> Vec<(&'static Fuel, f64)> {
    if has_liquid_water(vessel) || vessel.label == "tea_light" || crate::paper::is_paper(vessel) {
        return Vec::new();
    }
    let sugar_barrier = vessel.ignition && sugar_match_blocked(vessel);
    FUELS
        .iter()
        .filter(|fuel| vessel.temperature.0 >= fuel.autoignition_k)
        .filter(|fuel| !(sugar_barrier && fuel.species == "sucrose"))
        .filter_map(|fuel| {
            let moles = condensed_moles(vessel, fuel.species);
            (moles > crate::OBSERVABLE_MOLES).then_some((fuel, moles))
        })
        .collect()
}

impl Equilibrator for CombustionEquilibrator {
    fn name(&self) -> &'static str {
        "curated-combustion"
    }

    /// Curated, because `SolverRouteKind` records PROVENANCE — where the
    /// numbers this road runs on came from — and every one of them is a
    /// curated table in this file. [`FUELS`] holds the fuels, their
    /// stoichiometries, their heats of combustion and their autoignition
    /// temperatures, each with a `provenance` string; [`GAS_AUTOIGNITION`]
    /// holds the same for the gases. The arithmetic that shares the oxygen
    /// out and turns moles into joules does not make the road a computed
    /// one, any more than an extent over a curated stoichiometry makes
    /// `curated-reactions` computed.
    ///
    /// Until 2026-09-13 this solver declared nothing and took the trait
    /// default, `Computed` — not a decision, an omission, and the one that
    /// made the pair with `PhaseRouteEquilibrator` look like an
    /// inconsistency. `PLAN.md`'s boil-route question settled the rule on
    /// 2026-09-11 and named this the mislabelled half;
    /// `direct_model_routes.rs::route_kinds_record_where_the_numbers_came_from`
    /// asserts both halves together so neither can flip in silence.
    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Curated
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        !burnable(vessel).is_empty()
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let fuels = burnable(vessel);
        if fuels.is_empty() {
            return Ok(Vec::new());
        }
        // An oxidiser salt beside the fuel gives up its oxygen first, from
        // its cited onset (potassium chlorate and sugar); a closed vessel's
        // flame then burns in that oxygen. See
        // `salt_decomposition::release_beside_curated_fuel`.
        let mut released = Vec::new();
        crate::salt_decomposition::release_beside_curated_fuel(vessel, &mut released);
        crate::nitrate_decomposition::release_beside_curated_fuel(vessel, &mut released);
        let fuels = burnable(vessel);
        let air_at_start = air(vessel);
        let (burned, released_j) = burn_condensed(vessel, &fuels, air_at_start);
        let mut events = released;
        events.extend(burned);
        if released_j <= 0.0 {
            return Ok(events);
        }
        let heat_stays = matches!(air_at_start, Air::Owned { .. });
        book_heat(
            vessel,
            released_j,
            heat_stays,
            curated_provenance(),
            &mut events,
        );
        Ok(events)
    }
}

/// What is left of a flame that this step has already told of does not also
/// "never catch": it caught, and it went out.
pub(crate) fn tell_flame_once(events: &mut Vec<Event>) {
    let burned_down: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::FlameStarved {
                vessel,
                fuel,
                burned,
                ..
            } if burned.0 > 0.0 => Some((*vessel, fuel.clone())),
            _ => None,
        })
        .collect();
    events.retain(|event| match event {
        Event::FlameStarved {
            vessel,
            fuel,
            burned,
            ..
        } => {
            burned.0 > 0.0
                || !burned_down
                    .iter()
                    .any(|(v, burned_fuel)| v == vessel && burned_fuel == fuel)
        }
        _ => true,
    });
}

/// Burn the curated condensed fuels against whatever the boundary offers,
/// returning the events and the heat released, J. Shared by the solver
/// route and the spark route ([`flame_at_spark`]).
fn burn_condensed(
    vessel: &mut Vessel,
    fuels: &[(&'static Fuel, f64)],
    air_at_start: Air,
) -> (Vec<Event>, f64) {
    let mut air = air_at_start;
    let mut events = Vec::new();
    let mut released_j = 0.0;
    let mut starved: Option<(SpeciesId, f64, f64)> = None;
    let charring_catalyst = crate::material::charring_catalyst_fraction(vessel);
    let soot_collector = crate::material::soot_collector(vessel).is_some();

    for &(fuel, present) in fuels {
        let carbohydrate = matches!(
            fuel.species,
            "sucrose" | "glucose" | "fructose" | "cellulose"
        );
        let char_share = if carbohydrate {
            charring_catalyst.unwrap_or(0.0)
        } else if fuel.species == "paraffin" && soot_collector {
            // A few percent of the carbon of a luminous paraffin diffusion
            // flame deposits as soot on a cool surface held in it.
            0.02
        } else {
            0.0
        };
        let oxygen_per_mol = (fuel.oxygen - char_share * fuel.carbon_dioxide).max(0.0);
        let co2_per_mol = (1.0 - char_share) * fuel.carbon_dioxide;
        let extent = match air {
            Air::Room => present,
            Air::Inert => 0.0,
            Air::Owned { oxygen, total } => {
                oxygen_limited_extent(fuel, oxygen, total, char_share).min(present)
            }
        };
        if extent <= crate::OBSERVABLE_MOLES {
            // Nothing of this fuel burned, and the reason is the air.
            // Report the fraction the flame actually met.
            let fraction = match air {
                Air::Room => 1.0,
                Air::Inert => 0.0,
                Air::Owned { oxygen, total } => {
                    if total > 0.0 {
                        oxygen / total
                    } else {
                        0.0
                    }
                }
            };
            starved.get_or_insert((SpeciesId::new(fuel.species), 0.0, fraction));
            continue;
        }

        let id = SpeciesId::new(fuel.species);
        let oxygen_used = extent * oxygen_per_mol;
        let carbon_dioxide = extent * co2_per_mol;
        let steam = extent * fuel.water;
        let char_moles = extent * char_share * fuel.carbon_dioxide;

        // Whatever phase holds it: the three kitchen fuels are solids,
        // the two diesel surrogates are liquids, and a fuel that
        // burned has left the vessel either way. Taking it from
        // `Phase::Solid` alone would have burned the diesel without
        // consuming it, and the ledger would have carried it forever.
        vessel.withdraw_phases(&id, Moles(extent), CONDENSED);
        let remaining = vessel.moles_of(&id);
        if char_moles > crate::OBSERVABLE_MOLES {
            vessel.deposit(SpeciesId::new("C"), Moles(char_moles), Phase::Solid);
            if carbohydrate {
                vessel.thermal_state.sucrose_charred = true;
            }
        }
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: if char_moles > crate::OBSERVABLE_MOLES {
                format!("{} + solid carbon char", fuel.equation)
            } else {
                fuel.equation.to_string()
            },
        });
        events.push(Event::Consumed {
            vessel: vessel.id,
            species: id.clone(),
            moles: Moles(extent),
            remaining: Some(remaining),
        });

        match air {
            Air::Room | Air::Inert => {
                // An open vessel exchanges with the room: the oxygen
                // came from outside the ledger and the products leave
                // it again. Nothing about the room is tracked, which
                // is why a candle in the open never runs out of air.
                // Through the one gas boundary, like every other route
                // that makes a gas (`gas_boundary::release`), so CO2 and
                // steam meet the same owner table as peroxide's oxygen.
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("CO2"),
                    Moles(carbon_dioxide),
                    &mut events,
                );
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("water"),
                    Moles(steam),
                    &mut events,
                );
            }
            Air::Owned { oxygen, total } => {
                let taken =
                    vessel.withdraw_phase(&SpeciesId::new("O2"), Moles(oxygen_used), Phase::Gas);
                events.push(Event::Consumed {
                    vessel: vessel.id,
                    species: SpeciesId::new("O2"),
                    moles: taken,
                    remaining: Some(vessel.moles_of(&SpeciesId::new("O2"))),
                });
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("CO2"),
                    Moles(carbon_dioxide),
                    &mut events,
                );
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("water"),
                    Moles(steam),
                    &mut events,
                );
                let oxygen_left = (oxygen - taken.0).max(0.0);
                let total_left = total - taken.0 + carbon_dioxide + steam;
                air = Air::Owned {
                    oxygen: oxygen_left,
                    total: total_left,
                };
                if extent < present {
                    // The flame stopped while fuel was still there:
                    // the jar, not the candle, ended this.
                    let fraction = if total_left > 0.0 {
                        oxygen_left / total_left
                    } else {
                        0.0
                    };
                    starved.get_or_insert((id.clone(), extent, fraction));
                }
            }
        }

        released_j += crate::reaction_heat::fuel_heat_released_j(fuel, extent) * (1.0 - char_share);
    }

    if let Some((fuel, burned, oxygen_fraction)) = starved {
        events.push(Event::FlameStarved {
            vessel: vessel.id,
            fuel,
            burned: Moles(burned),
            oxygen_fraction,
        });
    }

    (events, released_j)
}

/// Where a flame's heat goes.
///
/// In an OPEN vessel the products leave, and they leave hot: the energy
/// goes up with the exhaust, which is why a candle does not heat its own
/// candlestick to the flame temperature. Booking that heat into whatever
/// happens to be left in the beaker produced a 6000 °C beaker in the
/// curiosity corpus — the arithmetic was right and the physics was absent.
/// So an open burn reports its energy and warms nothing; only a closed
/// boundary, which keeps its own hot gas, can be warmed by it.
fn book_heat(
    vessel: &mut Vessel,
    released_j: f64,
    heat_stays: bool,
    provenance: Provenance,
    events: &mut Vec<Event>,
) {
    if heat_stays
        && matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
        && vessel.heat_capacity() > 0.0
    {
        let from = vessel.temperature;
        let to = Kelvin(vessel.temperature_after(released_j));
        vessel.temperature = to;
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from,
            to,
        });
    }
    events.push(Event::ThermalEquilibrium {
        vessel: vessel.id,
        temperature: vessel.temperature,
        reaction_energy_j: Some(released_j),
        holds_nothing: vessel.contents.is_empty(),
        provenance,
    });
}

fn curated_provenance() -> Provenance {
    Provenance::new(
        "curated combustion (Kerotakis)",
        // A bare id, and there is nothing in it to translate.
        "kerotakis:combustion:curated-fuels-v1",
        crate::phrase::Phrase::bare(
            "provenance.model.curated-complete-combustion",
            "complete combustion to CO2 and H2O at a tabulated heat of combustion, with a fuel-specific oxygen limit where available and a 16% fallback in a closed vessel",
        ),
        FUELS
            .iter()
            .map(|fuel| format!("{}: {}", fuel.species, fuel.equation))
            .collect(),
        crate::phrase::Phrase::bare(
            "routing.curated-fuel-table",
            "NASA CEA carries no thermochemistry for this fuel, so the curated table answered instead of the vessel reaching the model boundary",
        ),
    )
}

// ── The spark itself (C1 audit, closed-vessel combustion) ──────────────
//
// `ignite` used to mean "take the WHOLE vessel to 1200 K and let the
// solvers decide". That is a fair stand-in for a match held to a dry
// spoonful of sugar, and the wrong physics everywhere else:
//
// * a jar over water, or a beaker whose headspace holds the hydrogen and
//   oxygen an electrolysis made, had its LIQUID raised to 1200 K — so the
//   water boiled away and the gas, which is what a match actually lights,
//   never burned (the aqueous engine owns any vessel with liquid water);
// * the equilibrium engine declines sealed and pressure-controlled
//   boundaries, so magnesium in a closed jar of oxygen only melted;
// * a candle sealed in a jar started from 1200 K and kept every joule in
//   its gas, which is how a 1 g candle burst a 500 mL jar.
//
// A spark heats a few cubic millimetres, not the vessel. So where the
// vessel is closed, or holds liquid water, or holds a gaseous fuel, the
// flame is resolved HERE, at the vessel's own temperature: premixed fuel
// gas burns if — and only if — the mixture is inside its flammability
// limits, condensed curated fuels burn until the closed gas falls to the
// limiting oxygen fraction, and a reactive metal burns the oxygen it is
// given. Heat comes from tabulated standard enthalpies of formation.

/// ΔfH°(H₂O, g, 298.15 K), J/mol. Wagman et al., "The NBS tables of
/// chemical thermodynamic properties", J. Phys. Chem. Ref. Data 11,
/// Suppl. 2 (1982).
const DHF_WATER_GAS: f64 = -241_818.0;
/// ΔfH°(CO₂, g, 298.15 K), J/mol. Wagman et al. (1982).
const DHF_CARBON_DIOXIDE: f64 = -393_509.0;

const WAGMAN_1982: &str = "ΔfH° at 298.15 K from D. D. Wagman et al., The NBS tables of chemical \
    thermodynamic properties, J. Phys. Chem. Ref. Data 11, Suppl. 2 (1982); products taken as \
    CO2(g) and H2O(g), so the heat is the lower heating value";
const ZABETAKIS_LIMITS: &str =
    "Lower and upper flammability limits in air at room temperature and \
    1 atm, upward propagation, from M. G. Zabetakis, Flammability Characteristics of Combustible \
    Gases and Vapors, U.S. Bureau of Mines Bulletin 627 (1965), Table A-1 (hydrogen 4.0–75 vol%, \
    consistent with H. F. Coward and G. W. Jones, Bulletin 503 (1952))";

/// A gaseous fuel a spark can light, with its flammability limits.
#[derive(Debug, Clone, Copy)]
pub struct GasFuel {
    /// Registry species key.
    pub species: &'static str,
    /// Moles of O₂ per mole of fuel for complete combustion.
    pub oxygen: f64,
    /// Moles of CO₂ per mole of fuel.
    pub carbon_dioxide: f64,
    /// Moles of H₂O per mole of fuel.
    pub water: f64,
    /// ΔfH° of the fuel gas at 298.15 K, J/mol (Wagman 1982).
    pub formation_j: f64,
    /// Lower flammability limit in air, mole fraction.
    pub lower_limit: f64,
    /// Upper flammability limit in air, mole fraction.
    pub upper_limit: f64,
    /// Balance-checked by `every_gas_fuel_balances`.
    pub equation: &'static str,
}

impl GasFuel {
    /// Heat released per mole of fuel burned to CO₂(g) and H₂O(g), J.
    pub fn heat_j_per_mol(&self) -> f64 {
        self.formation_j - self.carbon_dioxide * DHF_CARBON_DIOXIDE - self.water * DHF_WATER_GAS
    }
}

/// Gaseous fuels: ΔfH° from Wagman (1982), limits from Zabetakis (1965).
pub const GAS_FUELS: &[GasFuel] = &[
    GasFuel {
        species: "H2",
        oxygen: 0.5,
        carbon_dioxide: 0.0,
        water: 1.0,
        formation_j: 0.0,
        lower_limit: 0.040,
        upper_limit: 0.75,
        equation: "2 H2 + O2 -> 2 H2O",
    },
    GasFuel {
        species: "methane",
        oxygen: 2.0,
        carbon_dioxide: 1.0,
        water: 2.0,
        formation_j: -74_810.0,
        lower_limit: 0.050,
        upper_limit: 0.150,
        equation: "CH4 + 2 O2 -> CO2 + 2 H2O",
    },
    GasFuel {
        species: "CO",
        oxygen: 0.5,
        carbon_dioxide: 1.0,
        water: 0.0,
        formation_j: -110_525.0,
        lower_limit: 0.125,
        upper_limit: 0.74,
        equation: "2 CO + O2 -> 2 CO2",
    },
    GasFuel {
        species: "ethene",
        oxygen: 3.0,
        carbon_dioxide: 2.0,
        water: 2.0,
        formation_j: 52_260.0,
        lower_limit: 0.027,
        upper_limit: 0.36,
        equation: "C2H4 + 3 O2 -> 2 CO2 + 2 H2O",
    },
    GasFuel {
        species: "propane",
        oxygen: 5.0,
        carbon_dioxide: 3.0,
        water: 4.0,
        formation_j: -103_850.0,
        lower_limit: 0.021,
        upper_limit: 0.095,
        equation: "C3H8 + 5 O2 -> 3 CO2 + 4 H2O",
    },
    GasFuel {
        species: "butane",
        oxygen: 6.5,
        carbon_dioxide: 4.0,
        water: 5.0,
        formation_j: -126_150.0,
        lower_limit: 0.018,
        upper_limit: 0.084,
        equation: "2 C4H10 + 13 O2 -> 8 CO2 + 10 H2O",
    },
];

pub fn gas_fuel(species: &str) -> Option<&'static GasFuel> {
    GAS_FUELS.iter().find(|row| row.species == species)
}

/// A metal that burns in oxygen to a single oxide.
#[derive(Debug, Clone, Copy)]
pub struct MetalFuel {
    pub metal: &'static str,
    pub oxide: &'static str,
    /// Moles of O₂ per mole of metal.
    pub oxygen: f64,
    /// Moles of oxide per mole of metal.
    pub oxide_per_metal: f64,
    /// ΔfH° of the oxide at 298.15 K, J/mol (Wagman 1982).
    pub oxide_formation_j: f64,
    pub equation: &'static str,
}

/// Metals the spark route burns inside a closed boundary. Magnesium only:
/// it burns with a self-sustaining flame once lit, and its single oxide
/// is on the shelf. Iron (to Fe₃O₄) waits for that oxide to be
/// registered; it is not substituted with Fe₂O₃.
pub const METAL_FUELS: &[MetalFuel] = &[MetalFuel {
    metal: "Mg",
    oxide: "MgO",
    oxygen: 0.5,
    oxide_per_metal: 1.0,
    oxide_formation_j: -601_700.0,
    equation: "2 Mg + O2 -> 2 MgO",
}];

/// Flame temperature a burning metal has to reach by its own heat to go on
/// burning, K: the rule of thumb for self-propagating combustion of solids
/// (Merzhanov's 1800 K, quoted here without the original read).
const SELF_SUSTAINING_K: f64 = 1800.0;

/// Adiabatic temperature of a metal burning in air to the oxide that gives
/// the most heat per mole of metal, from the registry's oxides and their heats
/// of formation. Heat capacities at the high-temperature limit: 3R per atom of
/// oxide, 33 J/(mol K) for the nitrogen the oxygen brings along.
pub fn metal_flame_k(metal: &str) -> Option<f64> {
    const NITROGEN_PER_OXYGEN: f64 = 0.7808 / 0.2095;
    let element = crate::stoich::parse_formula(metal).ok()?;
    if element.counts.len() != 1 {
        return None;
    }
    let symbol = element.counts.keys().next()?.clone();
    crate::species::all_species()
        .iter()
        .filter(|data| data.standard_phase == Phase::Solid)
        .filter_map(|data| {
            let formula = crate::stoich::parse_formula(data.formula).ok()?;
            let (oxygen, atoms) = (*formula.counts.get("O")?, *formula.counts.get(&symbol)?);
            if formula.counts.len() != 2 {
                return None;
            }
            let formed = crate::dry_reactions::formation(data.key)
                .map(|row| row.enthalpy_kj)
                .or_else(|| crate::formation::enthalpy_kj(data.key, Phase::Solid))?;
            let heat = -formed * 1000.0 / atoms;
            let capacity = 3.0 * 8.314 * (atoms + oxygen) / atoms
                + 33.0 * NITROGEN_PER_OXYGEN * oxygen / 2.0 / atoms;
            Some((heat, 298.15 + heat / capacity))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, kelvin)| kelvin)
}

/// Metals no oxide of which survives a flame, so that none is on the shelf.
const NOBLE: &[&str] = &["Ag", "Au", "Pt"];

/// The refusal of a flame held to nothing but metals that cannot keep
/// burning in air, copper for example. A metal whose oxides have no heat here
/// is left to the solvers.
pub fn metal_will_not_burn(vessel: &Vessel) -> Option<Event> {
    if !vessel.unresolved_materials.is_empty() || !vessel.material_objects.is_empty() {
        return None;
    }
    let mut largest: Option<(&SpeciesId, Moles)> = None;
    for portion in vessel.contents.iter().filter(|p| p.moles.0 > 0.0) {
        let key = portion.species.0.as_str();
        if portion.phase == Phase::Gas {
            if matches!(key, "O2" | "N2" | "CO2" | "water" | "Ar") {
                continue;
            }
            return None;
        }
        let metal = crate::displacement::is_elemental_metal(key)
            && (NOBLE.contains(&key)
                || metal_flame_k(key).is_some_and(|kelvin| kelvin < SELF_SUSTAINING_K));
        if !metal {
            return None;
        }
        if largest.is_none_or(|(_, moles)| portion.moles.0 > moles.0) {
            largest = Some((&portion.species, portion.moles));
        }
    }
    let (fuel, moles) = largest?;
    Some(Event::DidNotIgnite {
        vessel: vessel.id,
        reason: crate::ops::DidNotIgniteReason::SurfaceOnly,
        fuel: Some(fuel.clone()),
        fuel_moles: Some(moles),
        oxygen_fraction: None,
        gap_k: None,
    })
}

/// Whether a premixed fuel gas can carry a flame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Flammability {
    /// Inside the limits: a spark lights it.
    Flammable,
    /// Too little fuel: below the (mixture) lower limit.
    Lean { fuel_fraction: f64, limit: f64 },
    /// Too little oxygen per fuel: richer than the upper limit allows.
    Rich { fuel_fraction: f64, limit: f64 },
}

/// Judge a premixed gas against its flammability limits.
///
/// The limits of a fuel MIXTURE are Le Chatelier's rule,
/// `L = 1 / Σ(yᵢ / Lᵢ)` with `yᵢ` each fuel's share of the fuel. The lower
/// limit is a fuel fraction of the whole gas, so inert dilution counts
/// against it. The upper limit is tabulated in AIR; to apply it to a gas
/// that is not air (electrolysis gas, oxygen-enriched jars) it is read as
/// what it physically is — a minimum of oxygen per mole of fuel,
/// `0.2095·(1 − U)/U` — which leaves it exact in air and conservative in
/// oxygen (hydrogen in pure oxygen is flammable to 94%, Zabetakis 1965,
/// against the 93% this reading allows). Editorial reading (Kerotakis).
pub fn flammability(fuels: &[(&GasFuel, f64)], oxygen: f64, total: f64) -> Flammability {
    let fuel_total: f64 = fuels.iter().map(|(_, n)| n).sum();
    if fuel_total <= 0.0 || total <= 0.0 {
        return Flammability::Lean {
            fuel_fraction: 0.0,
            limit: 0.0,
        };
    }
    let mix = |limit: fn(&GasFuel) -> f64| {
        1.0 / fuels
            .iter()
            .map(|(fuel, n)| (n / fuel_total) / limit(fuel))
            .sum::<f64>()
    };
    let lower = mix(|f| f.lower_limit);
    let upper = mix(|f| f.upper_limit);
    let fraction = fuel_total / total;
    if fraction < lower {
        return Flammability::Lean {
            fuel_fraction: fraction,
            limit: lower,
        };
    }
    let oxygen_per_fuel_needed = 0.2095 * (1.0 - upper) / upper;
    if oxygen / fuel_total < oxygen_per_fuel_needed {
        return Flammability::Rich {
            fuel_fraction: fraction,
            limit: upper,
        };
    }
    Flammability::Flammable
}

fn gas_moles_of(vessel: &Vessel, species: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species.0 == species)
        .map(|p| p.moles.0)
        .sum()
}

/// The dataset id the spark route's `ThermalEquilibrium` carries.
pub const SPARK_FLAME_DATASET: &str = "kerotakis:combustion:spark-flame-v1";

fn spark_provenance() -> Provenance {
    Provenance::new(
        "spark flame (Kerotakis)",
        SPARK_FLAME_DATASET,
        crate::phrase::Phrase::bare(
            "provenance.model.spark-flame",
            "a spark lights only what is flammable where it is held: fuel gas inside its flammability limits burns to completion of the scarcer reactant, condensed fuels burn until a closed gas falls to the limiting oxygen fraction, and magnesium burns the oxygen it is given; heats from standard enthalpies of formation",
        ),
        GAS_FUELS
            .iter()
            .map(|f| format!("{}: {} ({WAGMAN_1982}; {ZABETAKIS_LIMITS})", f.species, f.equation))
            .chain(
                METAL_FUELS
                    .iter()
                    .map(|m| format!("{}: {} ({WAGMAN_1982})", m.metal, m.equation)),
            )
            .collect(),
        crate::phrase::Phrase::bare(
            "routing.spark-flame",
            "the spark was resolved where it is held — in the gas or on the fuel — instead of raising the whole vessel to flame temperature",
        ),
    )
}

/// Maximum burning velocity of a fuel in air relative to propane at 100, and
/// the fuel in per cent of the stoichiometric amount where it has it: NACA
/// Report 1300 (1957), table XXXII, pp. 257-258, a US government work.
const RELATIVE_BURNING_VELOCITY: &[(&str, f64, f64)] = &[
    ("H2", 679.0, 170.0),
    ("methane", 87.0, 106.0),
    ("propane", 100.0, 114.0),
    ("butane", 97.0, 113.0),
    ("CO", 100.0, 170.0),
    ("methanol", 122.0, 101.0),
    ("propanone", 117.0, 131.0),
    ("hexane", 99.0, 117.0),
];
/// The slowest fuel of that table (isopropylamine), for a fuel without a row
/// of its own: ethanol has none.
const SLOWEST_BURNING_VELOCITY: (f64, f64) = (68.0, 114.0);
/// Propane itself, m/s: the lowest of the three methods in table XXXIII,
/// 1.28 ft/s.
const PROPANE_BURNING_VELOCITY: f64 = 0.39;
/// "As the fuel-oxygen ratio is increased from the lean flammability limit,
/// the flame velocity increases by a factor of 3 or 4 to a maximum" and falls
/// symmetrically beyond it (same report, chapter IV). A quarter of the maximum
/// is therefore the slowest any flammable mixture with air burns.
const LIMIT_SHARE_OF_MAXIMUM: f64 = 0.25;
/// Above this the flame gases break up into atoms and radicals, which the
/// bench's complete combustion leaves out. The hottest flame with air in table
/// XXXII has 4520 °R.
const DISSOCIATION_K: f64 = 2_500.0;
/// Even with pure oxygen the breaking up holds a flame near this temperature,
/// and it makes more molecules, not fewer.
const OXYGEN_FLAME_K: f64 = 3_000.0;

/// Thermal conductivity of a flame gas, W/(m K): air by the formula of the
/// US Standard Atmosphere (1976), hydrogen seven times that.
fn flame_gas_conductivity(t_k: f64, hydrogen_share: f64) -> f64 {
    let air = 2.646_38e-3 * t_k.powf(1.5) / (t_k + 245.4 * 10f64.powf(-12.0 / t_k));
    air * (1.0 + 6.0 * hydrogen_share)
}

/// The time a flame lit in the middle of a closed sphere takes to reach the
/// wall, in units of radius over burning velocity. `rise` is the final over
/// the first pressure. The burnt gas swells and pushes the flame outwards.
///
/// With the burnt share x of the gas the pressure is 1 + (rise - 1) x, the
/// unburnt gas is squeezed adiabatically, the flame stands at the radius that
/// leaves, and it eats dx/dt = 3 r^2 p^(1/gamma). The squeezed gas is warmer
/// and burns faster, which is left out and keeps this on the long side.
fn crossing_share(rise: f64) -> f64 {
    const STEPS: usize = 200;
    // x = u^3 takes the pole at the spark away.
    (0..STEPS)
        .map(|i| {
            let u = (i as f64 + 0.5) / STEPS as f64;
            let x = u * u * u;
            let squeeze = (1.0 + (rise.max(1.0) - 1.0) * x).powf(1.0 / 1.4);
            let radius = (1.0 - (1.0 - x) / squeeze).cbrt();
            3.0 * u * u / (3.0 * radius * radius * squeeze) / STEPS as f64
        })
        .sum()
}

/// The gas a premixed flame ran through.
struct Premixed<'a> {
    fuels: &'a [(&'static GasFuel, f64)],
    oxygen: f64,
    total: f64,
}

impl Premixed<'_> {
    /// Burning velocity, m/s: from a quarter of the maximum at the
    /// flammability limits straight up to the maximum, by the fuel the
    /// oxygen's own air would hold. The slowest of several fuels counts, and
    /// a mixture with less oxygen than air is taken at the quarter.
    fn burning_velocity(&self) -> f64 {
        let fuel: f64 = self.fuels.iter().map(|(_, n)| n).sum();
        let diluted = self.oxygen < 0.2 * (self.total - fuel);
        let in_air = fuel / (fuel + self.oxygen / 0.2095);
        self.fuels
            .iter()
            .map(|(f, _)| {
                let (relative, richness) = RELATIVE_BURNING_VELOCITY
                    .iter()
                    .find(|(key, ..)| *key == f.species)
                    .map_or(SLOWEST_BURNING_VELOCITY, |(_, v, at)| (*v, *at));
                let per_air = richness / 100.0 * 0.2095 / f.oxygen;
                let fastest = per_air / (1.0 + per_air);
                let limit = if in_air < fastest {
                    f.lower_limit
                } else {
                    f.upper_limit
                };
                let up = if diluted {
                    0.0
                } else {
                    ((in_air - limit) / (fastest - limit)).clamp(0.0, 1.0)
                };
                relative / 100.0
                    * PROPANE_BURNING_VELOCITY
                    * (LIMIT_SHARE_OF_MAXIMUM + (1.0 - LIMIT_SHARE_OF_MAXIMUM) * up)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The most heat, in joules, the flame can lose to the wall of a sealed
    /// vessel before it has crossed it.
    ///
    /// Meanwhile heat is conducted into a cold wall as
    /// into a half-space, over the whole wall from the first moment, although
    /// the flame touches it last: that makes this an upper bound. Gas motion
    /// is not in it.
    fn most_heat_lost(&self, volume_l: f64, rise_k: f64, peak_k: f64, released_j: f64) -> f64 {
        let volume = volume_l * 1e-3;
        let velocity = self.burning_velocity();
        if volume <= 0.0 || rise_k <= 0.0 || !velocity.is_finite() {
            return released_j;
        }
        let radius = (3.0 * volume / (4.0 * std::f64::consts::PI)).cbrt();
        let wall = 4.0 * std::f64::consts::PI * radius * radius;
        let hydrogen: f64 = self
            .fuels
            .iter()
            .filter(|(f, _)| f.species == "H2")
            .map(|(_, n)| n)
            .sum();
        let conductivity = flame_gas_conductivity(peak_k, hydrogen / self.total);
        // Heat capacity per volume, from the heat and the rise it caused.
        let capacity = released_j / rise_k / volume;
        let seconds = radius / velocity * crossing_share(peak_k / (peak_k - rise_k));
        let lost =
            2.0 * wall * rise_k * (conductivity * capacity * seconds / std::f64::consts::PI).sqrt();
        lost.min(released_j)
    }
}

/// Says how sure a closed flame's temperature and burst are. `premixed` holds
/// the gas when nothing else burned and no liquid took the heat: only then is
/// the flame's speed known.
fn closed_flame_notes(
    vessel: &Vessel,
    premixed: Option<&Premixed>,
    from_k: f64,
    released_j: f64,
) -> Vec<Event> {
    let Headspace::Sealed { volume } = vessel.headspace else {
        return vec![wall_loss_note(vessel.id)];
    };
    let peak = vessel.temperature.0;
    let rise = peak - from_k;
    let lost = match premixed {
        Some(gas) => gas.most_heat_lost(volume.0, rise, peak, released_j) / released_j,
        None => 1.0,
    };
    let mut events = Vec::new();
    if lost > 0.2 || peak > DISSOCIATION_K {
        events.push(wall_loss_note(vessel.id));
    }
    let rating = crate::senses::GLASS_BURST_PA;
    let lowest_k = (from_k + rise * (1.0 - lost)).min(OXYGEN_FLAME_K);
    let lowest = vessel.sealed_pressure_at(lowest_k);
    let upper = vessel.sealed_pressure_at(peak);
    if upper > rating && lowest <= rating {
        events.push(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::ModelBoundary,
            crate::phrase::Phrase::new(
                "not-modeled.sealed-flame-may-burst",
                "this burst is decided by the closed flame's adiabatic upper bound ({upper} Pa); with the most heat the wall can take while it burns the peak is only {lowest} Pa, below the teaching burst constant ({rating} Pa), so a real vessel MAY survive: the burst is shown as the safe assumption, not as a certain prediction",
                vec![
                    ("upper".into(), crate::phrase::Slot::number(format!("{upper:.3e}"))),
                    ("rating".into(), crate::phrase::Slot::number(format!("{rating:.3e}"))),
                    ("lowest".into(), crate::phrase::Slot::number(format!("{lowest:.3e}"))),
                ],
            ),
        ));
    }
    events
}

fn wall_loss_note(vessel: crate::VesselId) -> Event {
    Event::not_modeled(
        vessel,
        crate::ops::NotModelledCause::ModelBoundary,
        crate::phrase::Phrase::bare(
            "not-modeled.closed-flame-wall-loss",
            "heat loss from this closed flame to the vessel wall and the room is not modelled: every joule stays in the contents, so the temperature and pressure shown are an adiabatic upper bound; a real jar cools within seconds",
        ),
    )
}

/// Resolve a spark where the old "whole vessel to 1200 K" stand-in is the
/// wrong physics, or return `None` to leave `ignite` on that path (a dry,
/// open vessel with no fuel gas: a match to sugar, a spirit burner).
pub fn flame_at_spark(vessel: &mut Vessel) -> Option<Vec<Event>> {
    let held = oxidisers_below_onset(vessel);
    let mut events = spark_flame(vessel)?;
    // The spark route resolves a closed vessel's flame at the vessel's own
    // temperature. An oxidiser salt beside the fuel (potassium chlorate or
    // nitrate with sugar) would release its oxygen only at its cited
    // onset, and the lab has no sourced local flame temperature at the
    // salt to say whether that onset is reached. So the salt is left as it
    // is, and the bench says which datum is missing rather than burning
    // the fuel as though the salt were not there without comment.
    for (salt, onset) in held {
        events.push(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::NoReviewedDatum,
            crate::phrase::Phrase::new(
                "not-modeled.oxidiser-spark-local-temperature",
                "{species} beside the fuel: a spark heats only a small zone, and the lab has no sourced local flame temperature at the salt to tell whether it reaches the cited {onset} K decomposition onset, so the salt gives up no oxygen here",
                vec![
                    ("species".to_string(), crate::phrase::Slot::text(salt.to_string())),
                    ("onset".to_string(), crate::phrase::Slot::number(format!("{onset:.1}"))),
                ],
            ),
        ));
    }
    Some(events)
}

/// Dry oxidiser salts with a decomposition row (`salt_decomposition`,
/// `nitrate_decomposition`) present beside a fuel and below the onset that
/// applies in this vessel: `(registry key, onset K)`.
pub fn oxidisers_below_onset(vessel: &Vessel) -> Vec<(&'static str, f64)> {
    if !holds_fuel(vessel) || has_liquid_water(vessel) {
        return Vec::new();
    }
    let dry = |key: &str| {
        vessel
            .contents
            .iter()
            .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Solid | Phase::Liquid))
            .map(|p| p.moles.0)
            .sum::<f64>()
            > crate::OBSERVABLE_MOLES
    };
    let t = vessel.temperature.0;
    let salts = crate::salt_decomposition::ROWS.iter().filter_map(|row| {
        if !row.gases.iter().any(|(gas, _)| *gas == "O2") {
            return None; // gives off no oxygen
        }
        let onset = crate::salt_decomposition::onset_k(row, vessel)?;
        (dry(row.salt) && t < onset).then_some((row.salt, onset))
    });
    let nitrates = crate::nitrate_decomposition::ONSETS
        .iter()
        .filter_map(|row| {
            let onset = crate::nitrate_decomposition::decomposition(row.nitrate)?.onset_k;
            (dry(row.nitrate) && t < onset).then_some((row.nitrate, onset))
        });
    salts.chain(nitrates).collect()
}

fn spark_flame(vessel: &mut Vessel) -> Option<Vec<Event>> {
    let closed = matches!(
        vessel.headspace,
        Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
    );
    let open = matches!(vessel.headspace, Headspace::Open);
    if !closed && !open {
        return None;
    }
    let wet = has_liquid_water(vessel);
    let gases: Vec<(&'static GasFuel, f64)> = GAS_FUELS
        .iter()
        .map(|f| (f, gas_moles_of(vessel, f.species)))
        .filter(|(_, n)| *n > crate::OBSERVABLE_MOLES)
        .collect();
    let condensed: Vec<(&'static Fuel, f64)> = FUELS
        .iter()
        .map(|f| (f, condensed_moles(vessel, f.species)))
        .filter(|(_, n)| *n > crate::OBSERVABLE_MOLES)
        .collect();
    let metals: Vec<(&'static MetalFuel, f64)> = METAL_FUELS
        .iter()
        .map(|m| {
            let n = vessel
                .contents
                .iter()
                .filter(|p| p.species.0 == m.metal && p.phase == Phase::Solid)
                .map(|p| p.moles.0)
                .sum::<f64>();
            (m, n)
        })
        .filter(|(_, n)| closed && *n > crate::OBSERVABLE_MOLES)
        .collect();
    // A dry open vessel stays on the equilibrium road: NASA CEA owns a
    // methane or butane flame in the room's air and computes its flame
    // temperature. Only where that road is closed (a closed boundary) or
    // wrong (liquid water, which it would boil) does the spark resolve here.
    let ours = (closed && (!gases.is_empty() || !condensed.is_empty() || !metals.is_empty()))
        || (wet && (!gases.is_empty() || !condensed.is_empty()));
    if !ours {
        return None;
    }

    let id = vessel.id;
    let mut events = Vec::new();
    let mut released_j = 0.0;
    let mut burned: Option<SpeciesId> = None;
    let mut refused: Option<(SpeciesId, Flammability)> = None;

    let mixture = Premixed {
        fuels: &gases,
        oxygen: gas_moles_of(vessel, "O2"),
        total: vessel.gas_moles().0,
    };
    // 1. Premixed fuel gas.
    if !gases.is_empty() {
        let (oxygen, total) = if closed {
            (gas_moles_of(vessel, "O2"), vessel.gas_moles().0)
        } else {
            (f64::INFINITY, f64::INFINITY)
        };
        // An open vessel's fuel gas meets the room at its mouth: it burns
        // as it leaves, whatever its own composition (the "pop" of a test
        // tube of hydrogen). A closed one is judged as the mixture it is.
        let verdict = if closed {
            flammability(&gases, oxygen, total)
        } else {
            Flammability::Flammable
        };
        if verdict == Flammability::Flammable {
            let demand: f64 = gases.iter().map(|(f, n)| f.oxygen * n).sum();
            let share = if closed && demand > oxygen {
                oxygen / demand
            } else {
                1.0
            };
            let mut oxygen_used = 0.0;
            let mut co2 = 0.0;
            let mut steam = 0.0;
            for &(fuel, present) in &gases {
                let extent = present * share;
                let species = SpeciesId::new(fuel.species);
                vessel.withdraw_phase(&species, Moles(extent), Phase::Gas);
                events.push(Event::ReactionOccurred {
                    vessel: id,
                    equation: fuel.equation.to_string(),
                });
                events.push(Event::Consumed {
                    vessel: id,
                    species: species.clone(),
                    moles: Moles(extent),
                    remaining: Some(vessel.moles_of(&species)),
                });
                oxygen_used += extent * fuel.oxygen;
                co2 += extent * fuel.carbon_dioxide;
                steam += extent * fuel.water;
                released_j += extent * fuel.heat_j_per_mol();
                burned.get_or_insert(species);
            }
            book_products(vessel, closed, oxygen_used, co2, steam, &mut events);
        } else {
            refused = Some((SpeciesId::new(gases[0].0.species), verdict));
        }
    }

    let premixed_j = released_j;

    // 2. Reactive metals in a closed jar of oxygen.
    for &(metal, present) in &metals {
        let oxygen = gas_moles_of(vessel, "O2");
        let extent = present.min(oxygen / metal.oxygen);
        if extent <= crate::OBSERVABLE_MOLES {
            continue;
        }
        let species = SpeciesId::new(metal.metal);
        vessel.withdraw_phase(&species, Moles(extent), Phase::Solid);
        let taken = vessel.withdraw_phase(
            &SpeciesId::new("O2"),
            Moles(extent * metal.oxygen),
            Phase::Gas,
        );
        let oxide = extent * metal.oxide_per_metal;
        vessel.deposit(SpeciesId::new(metal.oxide), Moles(oxide), Phase::Solid);
        events.push(Event::ReactionOccurred {
            vessel: id,
            equation: metal.equation.to_string(),
        });
        events.push(Event::Consumed {
            vessel: id,
            species: species.clone(),
            moles: Moles(extent),
            remaining: Some(vessel.moles_of(&species)),
        });
        events.push(Event::Consumed {
            vessel: id,
            species: SpeciesId::new("O2"),
            moles: taken,
            remaining: Some(vessel.moles_of(&SpeciesId::new("O2"))),
        });
        released_j += -metal.oxide_formation_j * oxide;
        burned.get_or_insert(species);
    }

    // 3. Condensed curated fuels: the candle over water, the sealed jar.
    if !condensed.is_empty() && (closed || wet) {
        let (more, heat) = burn_condensed(vessel, &condensed, air(vessel));
        if heat > 0.0 {
            burned.get_or_insert(SpeciesId::new(condensed[0].0.species));
        }
        events.extend(more);
        released_j += heat;
    }

    if released_j <= 0.0 && refused.is_none() && closed && gas_moles_of(vessel, "O2") <= 0.0 {
        // A closed boundary with no oxygen in it at all: name the fuel
        // that could not light, so the absence is not read as "it cannot
        // burn" (a FlameStarved at zero extent says the same of a candle).
        let fuel = condensed
            .first()
            .map(|(f, _)| SpeciesId::new(f.species))
            .or_else(|| metals.first().map(|(m, _)| SpeciesId::new(m.metal)));
        if let Some(fuel) = fuel {
            let moles = vessel.moles_of(&fuel);
            events.push(Event::DidNotIgnite {
                vessel: id,
                reason: crate::ops::DidNotIgniteReason::NoOxygen,
                fuel: Some(fuel),
                fuel_moles: Some(moles),
                oxygen_fraction: Some(0.0),
                gap_k: None,
            });
        }
        return Some(events);
    }
    if released_j <= 0.0 {
        // Nothing caught. Say which absence this is, in the reading the
        // learner can check: the fuel gas is there and out of its limits.
        if let Some((fuel, verdict)) = refused {
            let moles = vessel.moles_of(&fuel);
            let oxygen_fraction = oxygen_fraction(vessel);
            let (fraction, limit, key, en) = match verdict {
                Flammability::Lean { fuel_fraction, limit } => (
                    fuel_fraction,
                    limit,
                    "not-modeled.gas-mixture-too-lean",
                    "the fuel gas is {fraction}% of the gas, below its lower flammability limit of {limit}%: a spark makes a small flash at most, and no flame travels through a mixture this lean",
                ),
                Flammability::Rich { fuel_fraction, limit } => (
                    fuel_fraction,
                    limit,
                    "not-modeled.gas-mixture-too-rich",
                    "the fuel gas is {fraction}% of the gas, with too little oxygen for its upper flammability limit of {limit}% in air: it cannot burn inside this vessel, only where it meets the air outside",
                ),
                Flammability::Flammable => unreachable!("a flammable verdict burns"),
            };
            events.push(Event::not_modeled(
                id,
                crate::ops::NotModelledCause::ModelBoundary,
                crate::phrase::Phrase::new(
                    key,
                    en,
                    vec![
                        (
                            "fraction".to_string(),
                            crate::phrase::Slot::number(format!("{:.1}", fraction * 100.0)),
                        ),
                        (
                            "limit".to_string(),
                            crate::phrase::Slot::number(format!("{:.1}", limit * 100.0)),
                        ),
                    ],
                ),
            ));
            events.push(Event::DidNotIgnite {
                vessel: id,
                reason: if matches!(verdict, Flammability::Rich { .. }) {
                    crate::ops::DidNotIgniteReason::NoOxygen
                } else {
                    crate::ops::DidNotIgniteReason::NotModelled
                },
                fuel: Some(fuel),
                fuel_moles: Some(moles),
                oxygen_fraction: Some(oxygen_fraction),
                gap_k: None,
            });
        }
        return Some(events);
    }

    let flame = burned
        .as_ref()
        .and_then(crate::species::lookup)
        .and_then(|d| d.flame_colour)
        .or_else(|| {
            // Editorial bounded flame-appearance rows for volatile fuels
            // whose small clean premixed flame is blue even though the
            // registry optical table carries no measured emission colour.
            // The class words are classroom observations, not measured
            // spectra or flame temperatures.
            burned
                .as_ref()
                .filter(|sp| matches!(sp.0.as_str(), "ethanol" | "methanol"))
                .map(|_| "blue")
        })
        .map(str::to_string);
    events.insert(
        0,
        Event::Ignited {
            vessel: id,
            flame,
            energy_j: Some(released_j),
        },
    );
    let from_k = vessel.temperature.0;
    book_heat(vessel, released_j, closed, spark_provenance(), &mut events);
    if closed {
        let premixed = (premixed_j == released_j && !wet).then_some(&mixture);
        events.extend(closed_flame_notes(vessel, premixed, from_k, released_j));
    }
    Some(events)
}

/// Put a gas burn's products where the boundary keeps them.
fn book_products(
    vessel: &mut Vessel,
    closed: bool,
    oxygen_used: f64,
    co2: f64,
    steam: f64,
    events: &mut Vec<Event>,
) {
    let id = vessel.id;
    if closed {
        let taken = vessel.withdraw_phase(&SpeciesId::new("O2"), Moles(oxygen_used), Phase::Gas);
        events.push(Event::Consumed {
            vessel: id,
            species: SpeciesId::new("O2"),
            moles: taken,
            remaining: Some(vessel.moles_of(&SpeciesId::new("O2"))),
        });
        for (species, moles) in [("CO2", co2), ("water", steam)] {
            if moles > 0.0 {
                vessel.deposit(SpeciesId::new(species), Moles(moles), Phase::Gas);
                events.push(Event::GasContained {
                    vessel: id,
                    species: SpeciesId::new(species),
                    moles: Moles(moles),
                });
            }
        }
    } else {
        for (species, moles) in [("CO2", co2), ("water", steam)] {
            if moles > 0.0 {
                events.push(Event::GasEvolved {
                    vessel: id,
                    species: SpeciesId::new(species),
                    moles: Moles(moles),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
