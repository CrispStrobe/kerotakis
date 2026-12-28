//! # kerotakis-core
//!
//! Bench and vessel state machine for the Kerotakis virtual laboratory:
//! operators, energy balance, solver router, L0 safety hook, and register
//! rendering. This crate is the invariant of the project — it compiles to
//! `wasm32-unknown-unknown` and all five native targets from one source, and
//! every client (CLI, wasm, mobile) consumes the same public API.
//!
//! See PLAN.md at the repository root for the architecture this implements.

/// The smallest amount worth telling a user about: bookkeeping stays
/// exact, but observation has a detection limit, exactly as instruments
/// do. A nanomole of chlorine is not a gas cloud, and reporting it as one
/// is a lie of scale.
pub const OBSERVABLE_MOLES: f64 = 1e-6;

pub mod acid_endpoint;
pub mod acid_nitrates;
pub(crate) mod acid_vapour;
pub mod adsorption;
pub mod amount;
pub mod amphoteric;
pub mod anode;
pub mod anthocyanin_sulfite;
pub mod apparatus;
pub mod apparatus_geometry;
pub mod appearance;
pub mod aqueous_continuation;
pub mod authority;
pub mod bench;
pub mod biopolymer;
pub mod biuret;
pub mod buoyancy;
pub mod butler_volmer;
pub mod cabinet;
pub mod cache_key;
mod carbonate_endpoint;
pub mod catalog;
pub mod centrifuge;
pub mod chart;
pub mod chemiluminescence;
pub mod chlorine;
pub mod clock;
pub mod co_boiling;
pub mod cold_brine;
pub mod combustion;
pub mod compartment;
pub mod complex_optics;
pub mod concentrated_sulfuric;
pub mod conductivity;
pub mod constants;
pub mod corrosion;
pub mod coverage;
pub mod cryohydrate;
pub mod crystallisation;
pub mod curated;
pub mod curdling;
pub(crate) mod damp_paper;
pub mod delta;
pub mod displacement;
pub mod dry_reactions;
pub mod drying;
pub mod dryness;
pub mod electrochem;
pub mod electrochemistry;
pub mod electrodiffusion;
pub mod electrolyte;
pub mod element_coverage;
pub mod emulsion;
pub mod enzyme;
pub mod enzyme_activity;
pub mod exact_stoich;
pub mod family;
pub mod fermentation;
pub mod flame;
pub mod flash_point;
pub mod foam;
pub mod food;
pub mod formation;
pub mod freezing_curve;
pub mod gas_boundary;
pub mod gas_colour;
pub mod gas_tests;
pub mod gel;
pub mod haloform;
pub mod halogen_redox;
pub mod heat_capacity;
pub mod heterogeneous;
pub mod hmix;
pub mod i18n;
pub mod immiscible;
pub mod indicator;
pub mod inference;
pub mod instrument;
pub mod instrument_coverage;
pub mod intern;
pub mod iodine_chemistry;
pub mod ion_partition;
pub mod ion_volume;
pub mod ionic;
pub mod iron_ferrocyanide;
pub mod kinetics;
pub mod kit_apparatus;
pub mod kitchen_biology;
pub mod layers;
mod least_energy;
pub mod ledger;
pub mod liquid_tension;
pub mod local_equilibrium;
pub mod locality;
pub mod material;
pub mod measurement;
pub mod melting_range;
pub mod melts;
mod metal_attack;
pub mod mineral_rate;
pub mod mixed_melt;
pub mod molecule;
mod named_alkaline;
pub mod nitrate_decomposition;
pub mod nitrogen_oxides;
pub mod nonaqueous;
pub mod nuclide;
pub mod ops;
pub mod orchestrator;
pub mod organic_solid_solubility;
pub mod own_water;
pub mod oxide_hydration;
mod oxide_skin;
pub mod packs;
pub mod packs_manifest;
pub mod paper;
pub mod parallel;
pub mod particles;
pub mod permanganate;
pub mod phase_density;
pub mod phase_route;
pub mod photochem;
pub mod phrase;
pub mod pigment;
pub mod plastics;
pub mod polarization;
pub mod polymer;
pub mod potential_redox;
pub mod precision;
pub mod properties;
pub mod protein;
pub mod reaction_heat;
pub mod reducing_sugar;
pub mod refusal;
pub mod relations;
pub mod render;
mod required_conservation;
pub mod rheology;
pub mod roasting;
pub mod salt_decomposition;
pub mod scene;
pub mod script;
pub mod selectivity;
pub mod senses;
pub mod sensory;
pub mod soap;
pub mod solubility;
pub mod solution_optics;
pub mod solution_stock;
pub mod solve;
pub mod species;
pub mod species_loader;
pub mod spectrum;
pub mod spill;
pub mod starch_amylase;
mod starch_iodine;
pub mod states;
pub mod statistics;
pub mod steam;
pub mod stock;
pub mod stoich;
pub mod strong_reserve;
pub mod suggest;
pub mod sulfide_synthesis;
pub mod sulfur_iv;
pub mod surface_colour;
pub mod surface_spread;
pub mod surface_tension;
pub mod swelling;
pub mod tannin;
pub mod thermal_chemistry;
pub(crate) mod thin_solution;
pub mod transport;
pub mod units;
pub mod uv;
pub mod uvvis_absorptivity;
pub mod vessel;
pub mod volatility;
pub mod volumetrics;
/// Shared pure-ice/liquid-water fusion and liquidus model.
mod wait_course;
pub mod water_fusion;

pub use appearance::{observe, Appearance};
pub use bench::{Bench, BenchError};
pub use compartment::{
    Compartment, ElectrodeDeposit, ElectrodeState, Environment, Interface, InterfaceKind,
    VolumeMode,
};
pub use coverage::{coverage_manifest, CoverageReport, SolverCoverage};
pub use curated::CuratedEquilibrator;
pub use delta::{DeltaError, MoleDelta, StateDelta, ThermalDelta};
pub use displacement::DisplacementEquilibrator;
pub use element_coverage::{
    element_coverage_json, element_coverage_report, element_coverage_report_with_lessons,
    element_coverage_report_with_routes, ElementCapability, ElementCoverageEntry,
    ElementCoverageError, ElementCoverageReport, ElementShelfItem, InstalledLessonRoute,
    InstalledRunnableRoute, RunnableElementRoute, ShelfItemKind, ELEMENT_SYMBOLS,
};
pub use heterogeneous::{ReactiveSurface, SurfaceRateError};
pub use i18n::Locale;
pub use instrument::{
    read_transition, Balance, ConductivityMeter, InstrumentContract, InstrumentMode,
    MeltingPointApparatus, PhMeter, PressureGauge, PurityVerdict, Reading, Thermometer,
    TransitionRead, TransitionReading,
};
pub use ionic::{net_ionic, net_ionic_for, IonTerm, IonicBasis, NetIonic};
pub use ledger::{audit_conservation, ConservedLedger};
pub use ops::{DiscardedPortion, Event, Instrument, LogEntry, Operator, PolymerState};
pub use orchestrator::Orchestrator;
pub use phase_route::PhaseRouteEquilibrator;
pub use phrase::{Phrase, Slot};
pub use pigment::{opaque_mixture_colour, PigmentAmount, PigmentMixError, PigmentOptics};
pub use refusal::{Refusal, Refuses};
pub use render::{
    localize_event, localize_events, render_event, render_event_in, render_events,
    render_events_for_journal, render_events_in, render_events_narrated,
    render_events_with_model_limits, render_ionic, render_ionic_for, render_ionic_in,
    render_vessel, render_vessel_in, Narration, Register,
};
pub use scene::{scene, scene_of, scene_vessel, Scene, SceneStockBottle, SceneVessel};
pub use solve::{
    equilibrate_phase_coupled, Applicability, CapabilityReport, Equilibrator, HonestyEquilibrator,
    MixingEquilibrator, PermissiveScreen, PhaseEquilibrator, SafetyScreen, SafetyVerdict, Severity,
    SolveError, SolverRoute, SolverRouteKind, SolverRouteOutcome, SolverStack, StateEquilibrator,
    ValidityBounds, PHASE_COUPLED_TEMPERATURE_TOLERANCE_K,
};
pub use species::{Colour, Phase, SpeciesId};
pub use spectrum::{Rgb, Spectrum};
pub use spill::SpillCompartment;
pub use stock::{stock_unit, StockAmount, StockLedger, StockRefusal, StockUnit};
pub use transport::{
    CellChain, CellReaction, MobileParcel, ReactiveTransportError, ReactiveTransportStep,
    TransportError, TransportStep,
};
pub use units::{Grams, Joules, Kelvin, Liters, Moles, Pascal};
pub use vessel::{
    Claim, ExchangeIon, ExchangeOccupancy, ExchangeSites, Headspace, Portion, Provenance,
    RedoxState, SolidSolution, SolidSolutionAmount, SolidSolutionComponent, SolidSolutionModel,
    SolutionInfo, SolutionScope, SpeciesDetail, SurfaceModel, SurfaceOccupancy, SurfaceSiteKind,
    SurfaceSites, SurfaceSorbate, ThermalMode, Vessel, VesselId,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal amounts of water at 20 °C and 80 °C meet in the middle - or
    /// rather, at 50.014 °C, which is where they actually meet.
    ///
    /// It used to be exactly 50.000, because both sides were charged the
    /// same constant 75.3 J/(mol·K) and a weighted mean of two equal weights
    /// is the midpoint. Water's real heat capacity has a MINIMUM near 35 °C
    /// and rises at both ends - 75.335 at 20, 75.575 at 80 - so the hot half
    /// gives up more per kelvin than the cold half takes, and they settle
    /// fractionally above halfway.
    ///
    /// The bench finds that by balancing enthalpies rather than averaging
    /// temperatures. Averaging is the same answer only while every heat
    /// capacity is a constant, and with curves it is not even conservative:
    /// pouring a millilitre of room-temperature water into a beaker a kelvin
    /// warm changed the bench's total enthalpy by 3 parts in 10^5, which is
    /// what `conservation::energy_is_conserved` is for.
    #[test]
    fn thermal_mixing_of_hot_and_cold_water() {
        let mut bench = Bench::new();
        let v = VesselId(0);
        bench
            .step(Operator::Add {
                vessel: v,
                species: SpeciesId::new("water"),
                moles: Moles(1.0),
                at: Some(Kelvin::from_celsius(20.0)),
            })
            .unwrap();
        bench
            .step(Operator::Add {
                vessel: v,
                species: SpeciesId::new("water"),
                moles: Moles(1.0),
                at: Some(Kelvin::from_celsius(80.0)),
            })
            .unwrap();
        let t = bench.vessel(v).unwrap().temperature.to_celsius();
        assert!(
            (t - 50.014).abs() < 0.005,
            "20 and 80 settle at 50.014 on water's own curve, not at 50.000, got {t}"
        );
    }

    /// Heat divided by heat capacity is a temperature rise - but the heat
    /// capacity is the one INTEGRATED over the rise, not the one at the
    /// bottom of it.
    ///
    /// 7530 J used to be exactly ten kelvin into ten moles of water, because
    /// ten moles at a flat 75.3 J/(mol·K) is 753 J/K. Water's curve makes
    /// those ten kelvin cost 7535.5 J, so 7530 J buys 9.9927 of them. The
    /// test asserts the balance rather than the rounding: what the vessel
    /// holds afterwards is what was put in.
    #[test]
    fn heating_raises_temperature_by_q_over_cp() {
        let mut bench = Bench::new();
        let v = VesselId(0);
        bench
            .step(Operator::Add {
                vessel: v,
                species: SpeciesId::new("water"),
                moles: Moles(10.0), // Cp = 753 J/K
                at: None,
            })
            .unwrap();
        bench
            .step(Operator::Heat {
                vessel: v,
                energy: Joules(7530.0),
                source: None,
            })
            .unwrap();
        let vessel = bench.vessel(v).unwrap();
        let t = vessel.temperature.0;
        assert!(
            (t - (298.15 + 9.9927)).abs() < 1e-3,
            "7530 J into ten moles of water is 9.9927 K on water's own curve, got {}",
            t - 298.15
        );
        let held = vessel.energy_between(298.15, t);
        assert!(
            (held - 7530.0).abs() < 1e-6,
            "and every joule of it is accounted for: {held}"
        );
    }

    #[test]
    fn decant_conserves_mass_and_enthalpy() {
        let mut bench = Bench::new();
        bench.step(Operator::NewVessel { kind: None }).unwrap();
        let (a, b) = (VesselId(0), VesselId(1));
        bench
            .step(Operator::Add {
                vessel: a,
                species: SpeciesId::new("water"),
                moles: Moles(2.0),
                at: Some(Kelvin::from_celsius(60.0)),
            })
            .unwrap();
        let before_h = bench.total_enthalpy().0;
        let before_n = bench.total_moles(&SpeciesId::new("water")).0;
        bench
            .step(Operator::Decant {
                from: a,
                to: b,
                fraction: 0.25,
            })
            .unwrap();
        assert!((bench.total_moles(&SpeciesId::new("water")).0 - before_n).abs() < 1e-12);
        assert!((bench.total_enthalpy().0 - before_h).abs() < 1e-6);
    }

    /// A solid in liquid is answered where a reviewed measurement says how
    /// much dissolves, and flagged honest-unmodelled where none does.
    ///
    /// Sodium chloride used to be the example of the second half: with no
    /// reviewed solubility the engine-free bench apologised for it, and
    /// this test asserted the apology "until L2 lands". It now carries the
    /// Earl of Berkeley's 1904 gravimetric figure, so salt in water is a
    /// computed amount here and the apology would be a lie. The guard is
    /// worth keeping, so it keeps both halves and picks a solid that is
    /// still in the gap — `Fe(OH)2`, which `repeated_honesty.rs` uses for
    /// the same reason and for which `PLAN.md` records that no reachable
    /// source publishes anything but a solubility product.
    #[test]
    fn a_solid_is_answered_where_a_measurement_exists_and_flagged_where_none_does() {
        let dissolve = |key: &str| {
            let mut bench = Bench::new();
            let v = VesselId(0);
            bench
                .step(Operator::Add {
                    vessel: v,
                    species: SpeciesId::new("water"),
                    moles: Moles(5.0),
                    at: None,
                })
                .unwrap();
            bench
                .step(Operator::Add {
                    vessel: v,
                    species: SpeciesId::new(key),
                    moles: Moles(0.1),
                    at: None,
                })
                .unwrap()
        };

        let salt = dissolve("NaCl");
        assert!(
            salt.iter()
                .any(|e| matches!(e, Event::Dissolved { species, .. } if species.0 == "NaCl")),
            "salt in water has a reviewed solubility and must be answered, not apologised for"
        );
        assert!(
            !salt
                .iter()
                .any(|e| matches!(e, Event::NotYetModeled { .. })),
            "and the apology must not stand beside the answer"
        );

        let gap = dissolve("Fe(OH)2");
        assert!(
            gap.iter().any(|e| matches!(e, Event::NotYetModeled { .. })),
            "a solid with no reviewed solubility must still be flagged honest-unmodelled"
        );
    }

    #[test]
    fn measure_never_mutates() {
        let mut bench = Bench::new();
        let v = VesselId(0);
        bench
            .step(Operator::Add {
                vessel: v,
                species: SpeciesId::new("ethanol"),
                moles: Moles(1.0),
                at: None,
            })
            .unwrap();
        let snapshot = serde_json::to_string(&bench.vessels).unwrap();
        bench
            .step(Operator::Measure {
                vessel: v,
                instrument: Instrument::Balance,
            })
            .unwrap();
        bench
            .step(Operator::Measure {
                vessel: v,
                instrument: Instrument::Thermometer,
            })
            .unwrap();
        assert_eq!(snapshot, serde_json::to_string(&bench.vessels).unwrap());
    }
}
