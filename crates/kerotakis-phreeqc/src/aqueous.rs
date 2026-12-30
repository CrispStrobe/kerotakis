//! The L2 aqueous equilibrator: maps a vessel's contents into a PHREEQC
//! problem, equilibrates against the thermodynamic database, and maps the
//! result back — dissolution, precipitation, pH and ionic strength, derived
//! rather than hardcoded.
//!
//! v1 inventory model: dissolved matter is tracked as element-total ions
//! (Na⁺, Cl⁻, Ag⁺, NO₃⁻) — exact for conservation, approximate as speciation
//! (complexes like AgCl(aq) are inside PHREEQC's solution, and the expert
//! register can surface them later). Solids with a known mineral phase enter
//! as amount-limited `EQUILIBRIUM_PHASES`, so partial dissolution at the
//! solubility limit is computed, not scripted.
//!
//! Known limitation, stated: dissolution/precipitation enthalpy is not yet
//! fed into the vessel's energy balance (curated ΔH arrives with the codex).

use kerotakis_core::i18n::Locale;
use kerotakis_core::phrase::{sentence_pair, Phrase, Slot};
use kerotakis_core::{
    species, Equilibrator, Event, ExchangeIon, ExchangeOccupancy, ExchangeSites, Headspace, Kelvin,
    Moles, Phase, Portion, Provenance, SolidSolution, SolidSolutionComponent, SolidSolutionModel,
    SolutionInfo, SolutionScope, SolveError, SpeciesDetail, SpeciesId, SurfaceOccupancy,
    SurfaceSiteKind, SurfaceSites, SurfaceSorbate, ThermalMode, Vessel,
};

#[cfg(feature = "engine")]
const RESET_NUMBERED_REACTANTS: &str = "DELETE\n    -all\nEND\n";
/// PHREEQC's own remedy for a solution that will not converge (user guide,
/// KNOBS): smaller steps and more of them. Strongly complexed copper citrate
/// needs it at 30 and at 120 C.
#[cfg(feature = "engine")]
const SMALL_NEWTON_STEPS: &str =
    "KNOBS\n    -iterations 2000\n    -step_size 2\n    -pe_step_size 2\nEND\n";

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::OnceLock;

#[cfg(feature = "engine")]
use crate::Phreeqc;
use crate::PhreeqcError;

fn env_dump_input_all() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("KERO_DUMP_INPUT").as_deref() == Ok("all"))
}

fn env_dump_input() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("KERO_DUMP_INPUT").is_ok())
}

fn env_redox() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("KERO_REDOX").is_ok())
}

fn env_readback() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("KERO_READBACK").is_ok())
}

// A solution property must be computed at the temperature the vessel finally
// reports. A loose 0.05 K thermal stop left pH from the preceding trial in the
// state; matched acid/base inventories could then retain their feed history at
// the fourth decimal place. This is an absolute numerical convergence target,
// not a chemistry-specific tolerance.
const THERMAL_FIXED_POINT_TOLERANCE_K: f64 = 1e-6;
// Selected-output amounts have finite decimal precision.  Near a phase
// boundary that can make the otherwise contracting thermal map alternate
// between two adjacent representable states instead of landing on one.  A
// cycle narrower than this is numerical quantisation, not non-convergence;
// wider cycles are still refused.
const THERMAL_FIXED_POINT_QUANTIZATION_CYCLE_K: f64 = 5e-5;
// The hot, near-saturated KCl route contracts more slowly than dilute acid/
// base states.  This is a safety ceiling, not an iteration budget: leave
// enough room for every normally contracting state to meet the same strict
// tolerance, while still refusing oscillation or divergence.
const MAX_THERMAL_FIXED_POINT_PASSES: usize = 64;

/// Plain substitution settles in a few passes when dissolution moves the
/// temperature gently. A step that crystallises a hydrate can overshoot for
/// ever, so after this many passes the root is bracketed instead.
const PLAIN_THERMAL_PASSES: usize = 12;

/// How closely a boiling solution's composition has to have been read at its
/// own boiling point, K.
const BOIL_SETTLED_K: f64 = 0.02;

/// A bracket this narrow around a hydrate's melting point holds no root: the
/// heat balance jumps there because the hydrate stops being offered.
const HYDRATE_LIMIT_BRACKET_K: f64 = 0.02;
/// How far from its measured melting point the databases' constants can melt
/// a hydrate, K: Glauber's salt at 32.4 C where the crystal goes at 31.9 C.
const DATABASE_MELTING_SPREAD_K: f64 = 3.0;

/// Once the bracket is closed to the fixed-point tolerance, what residual is
/// left is the native solver's own repeatability at that temperature (up to
/// 7e-4 K seen beside saturated sodium sulfate). Where two solids share an ion
/// it has two answers a little apart: potassium hydrogen sulfate that leaves
/// potassium sulfate behind ends 0.02 K higher or lower. No thermometer on the
/// bench tells those apart. Above this it is a real jump.
const BRACKETED_RESIDUAL_K: f64 = 2e-2;
/// A physical aqueous/gas reentry must close before its thermal quote can
/// become the accepted state. This is independent of the thermal ceiling.
/// Twelve, not eight: in a few millilitres of concentrated brine beside a
/// crystallising hydrate each pass closes the gap about thirtyfold, and the
/// 1e-10 mol/kg tolerance is then met on the ninth or tenth.
const MAX_CANONICAL_AQUEOUS_PASSES: usize = 12;
/// PHREEQC balances each total to 1e-8 of itself, and the activities of a
/// strong solution multiply that: two of its answers to one question agree to
/// about this share of all that is dissolved, and no closer.
const ENGINE_AGREEMENT: f64 = 1e-7;
/// From this pass on, answers that agree within [`ENGINE_AGREEMENT`] are the
/// same answer. Where that is more than the absolute tolerances allow, the
/// passes would swing between neighbours for ever. Strong sodium sulfide at
/// its boil has two answers 7e-5 of a pH unit apart and goes from one to the
/// other every few passes, so there have to be several in which two in a row
/// may agree. By the fifth each pass has long closed the gap to a fraction of
/// the last, and what is left of it is smaller still.
const PASSES_BEFORE_ENGINE_AGREEMENT: usize = 5;
/// A salt that gives off gas while it dissolves goes on for longer: what
/// leaves lets more of it dissolve, and each pass moves a fixed share of the
/// last. As long as the gas of a pass is well below that of the one before,
/// the series ends, and it may go on to this many passes.
/// Use the same hard bound for repeatability retries in concentrated solutions.
const MAX_EXTENDED_AQUEOUS_PASSES: usize = 40;

/// Extra work only. On the concentrated side of 1 mol/kg, native reentry
/// near a boiling point can alternate among neighbouring pH readings
/// (observed spread 7e-5, heat changes of a few mJ). Reserve the longer
/// budget for small, nonzero pH steps and small changes in the heat quote.
/// A pair must still pass every original closure and inventory check.
fn near_repeatability(before: &Vessel, after: &Vessel, heat_delta_j: f64) -> bool {
    let (Some(a), Some(b)) = (&before.solution, &after.solution) else {
        return false;
    };
    let change = (a.ph - b.ph).abs();
    a.ionic_strength >= 1.0
        && b.ionic_strength >= 1.0
        && change > 0.0
        && change <= 1e-4
        && heat_delta_j.abs() <= 0.01
}

/// The largest share of the last pass's gas that still counts as shrinking.
const SHRINKING_GAS_SHARE: f64 = 0.7;

use crate::derived::{self, DerivedRole, ATMOSPHERIC, EQUILIBRIUM_GASES};
use crate::enthalpy;
use crate::ion_pairs;

/// Molar mass of water, g/mol — `molar-mass/water` in the registry pack,
/// reached through the constant `kerotakis-core` generates from it.
///
/// This file carried its own `18.015` until 2026-09-15. It happened to agree
/// with the record, which is precisely what made it invisible: nothing kept
/// the two equal, and two of the eighteen sites that carried a copy had
/// drifted onto a different number.
///
/// The two conversions this constant drives are inverses of each other -
/// moles of solvent to kilograms on the way into PHREEQC, kilograms back to
/// moles on the way out - so a single value is not a tidiness argument here.
/// It is what makes the round trip exact.
const WATER_MOLAR_MASS: f64 = kerotakis_core::constants::WATER_MOLAR_MASS_G_PER_MOL;
const TRACE: f64 = 1e-12;
/// Below this molality, mol/kgw, an element cannot change the water activity
/// (each mole per kilogram takes off 0.018), so it has no say in who computes it.
const SECOND_OPINION_TRACE_MOLALITY: f64 = 1.0e-12;
/// Dissolved particle molality below which asking a second dataset for the
/// solvent's activity cannot buy anything.
///
/// Preserve the existing dilute-model admission boundary. Water activity now
/// comes from high-precision selected output, but that numerical improvement
/// does not independently validate a broader solvent-activity model domain.
const SECOND_OPINION_MIN_MOLALITY: f64 = 0.05;
const UNTRACKED_EXCHANGE_ELEMENTS: &[&str] = &[
    "Al", "Ba", "Cd", "Cu", "Fe", "K", "Li", "Mn", "Pb", "Sr", "Zn",
];

mod cache;
mod pass;
mod readback;
mod rebuild;
mod setup;

mod closure;
mod crystal;
mod input;
mod partition;
mod projection;
mod secondary;

mod auxiliary;
mod characterize;
mod engine;
mod routing;
use cache::*;
pub use cache::{CacheData, CacheEntry, PathOutcome, PathResult};
use characterize::*;
use closure::*;
use crystal::*;
#[cfg(any(test, feature = "engine"))]
pub(crate) use input::REDEFINED_INSTANCES;
use input::*;
pub use input::{fast_redox_elements, posable_fast_redox_states, respeciation_safe_partners};
pub(crate) use input::{parse_species_distribution, posed_phase};
use partition::*;
use projection::*;
use routing::*;
use secondary::*;

pub struct PhreeqcEquilibrator {
    /// wateq4f: inorganic natural-water chemistry, valid to high ionic
    /// strength — the default.
    #[cfg(feature = "engine")]
    inorganic: Phreeqc,
    /// minteq.v4: adds organic ligands (acetate), but its activity model is
    /// poor for concentrated brines (halite solubility comes out ~3.7
    /// instead of ~6.1 mol/kgw) — used only when the problem needs organics.
    /// Databases have validity domains; routing by problem is the honest
    /// answer.
    #[cfg(feature = "engine")]
    organic: Phreeqc,
    /// pitzer.dat: the specific-ion-interaction model, the right tool for
    /// Instances whose loaded database has been *redefined*: an input with a
    /// `SOLUTION_SPECIES` block (the state pins and holds of
    /// `build_input_at`) rewrites the loaded database for the lifetime of the
    /// IPhreeqc instance. So each set of redefinitions of a database has an
    /// instance of its own, and neither the pristine instances above nor
    /// another set ever sees it. One instance for all of them kept the pins
    /// of an earlier solve: iron held in two states is deliberately not
    /// pinned, and the pin before it turned all of it into iron(II). The last
    /// used is at the end; `REDEFINED_INSTANCES` of them are kept.
    #[cfg(feature = "engine")]
    redefined: Vec<((String, String), Phreeqc)>,
    /// sit.dat, reached only through `activity_routes`; loaded lazily on
    /// the first routed pose so no other problem pays for it.
    #[cfg(feature = "engine")]
    sit: Option<Phreeqc>,
    /// concentrated brines — but it only knows the major-ion elements.
    #[cfg(feature = "engine")]
    brine: Phreeqc,
    /// Content-addressed result cache: same species set, T and P is the
    /// same answer (PLAN.md, P2). Keyed by database + canonical input.
    /// Rc-wrapped so cache hits avoid deep-cloning the selected-output
    /// rows, speciation and saturation vectors (OPT-3).
    cache: std::collections::HashMap<String, Rc<CachedSolve>>,
    cache_hits: usize,
    /// Heat of neutralisation per database tag, kJ/mol, asked of the
    /// database the first time that database is used.
    neutralisation: std::collections::HashMap<String, f64>,
    /// Why the most recent `solve_once` could not price its whole-step
    /// heat, if it could not. Read by the thermal fixed point: a step whose
    /// heat ledger is incomplete is characterised at its supplied
    /// temperature and says so, rather than applying a partial ledger.
    last_heat_unpriced: Option<enthalpy::Unpriced>,
    /// The most recent decline was entirely inside changes an earlier
    /// solver of this step already charged (`StepStart::heat_paid`): the
    /// remainder of the step prices. The heat mode is unchanged — no extra
    /// heat is charged on top of the earlier owner — but the "not modelled"
    /// refusal would be false and is not emitted.
    last_heat_paid_elsewhere: bool,
    /// Set once a pass of the current thermal fixed point found its
    /// unpriced movers too large to bound away. The decision is then held
    /// for every later pass of the same step: a threshold that flipped with
    /// the trial temperature (charge at 25 C, refuse at 33 C) made the fixed
    /// point oscillate by 8.8 K and fail the whole solve.
    unpriced_bound_refused: Option<enthalpy::Unpriced>,
    /// An outside solver, for builds that cannot link IPhreeqc themselves.
    ///
    /// `wasm32-unknown-unknown` cannot host PHREEQC's C++, so the browser
    /// build has always carried pre-warmed results and reported a stated
    /// miss for anything nobody computed in advance. That is honest and it
    /// is also not a laboratory: "try things" quietly degrades to "replay
    /// what we prepared" in the one distribution channel schools can
    /// actually use. IPhreeqc *does* build for Emscripten — the module and
    /// its test have existed since P0 — so what was missing was a way to
    /// hand it the question.
    ///
    /// The hook takes the database tag and the canonical input and returns
    /// the engine's two outputs as JSON. Everything downstream — routing,
    /// caching, parsing, the temperature fixed point — is unchanged, so the
    /// browser gets the same answers by the same path rather than a second
    /// implementation that could drift.
    hook: Option<SolveHook>,
    /// Cache of raw coupled-trial runs, keyed by database tag + exact input
    /// text. The redox bisection asks the engine dozens of nearly identical
    /// questions per equilibration, and the temperature fixed point re-asks
    /// many of them verbatim on its way to convergence; identical text is an
    /// identical answer. The key is the full text, deliberately: a hash key
    /// would trade a collision — however improbable — for a wrong chemical
    /// answer, and that is not a trade this codebase makes.
    trial_cache: std::collections::HashMap<(String, String), Rc<SolveOutput>>,
    trial_cache_hits: usize,
    /// Second solves made for a solvent activity alone, split by whether
    /// the engine ran. This is the COST of
    /// [`Self::solvent_activity_second_opinion`], and it is counted rather
    /// than estimated because it is the whole argument for that feature
    /// being conditional: an unconditional one would be
    /// `solvent_activity_asked == every aqueous step`.
    solvent_activity_engine_calls: usize,
    solvent_activity_cache_hits: usize,
    /// The electron activity the last successfully *bracketed* coupled solve
    /// converged to, carried across the temperature fixed point's
    /// iterations: the pe root barely moves between temperature guesses, so
    /// the next bisection starts from a narrow window around it instead of
    /// the full water-stability bracket. Reset per equilibration; a stale
    /// value costs one narrow pass that falls back to the full bracket.
    warm_pe: Option<f64>,
    /// Raw engine invocations since construction — OPT-7's before/after
    /// number, kept as a counter so a test can hold the budget.
    engine_calls: usize,
}

/// What one pe-bisection pass saw, for the caller to judge. The pass
/// narrows a bracket; whether that narrowing was a *struck balance* — root
/// bracketed, residual paid — is a separate question, answered in
/// `solve_coupled` exactly once, whichever bracket produced the numbers.
struct PeSearch {
    best: Option<Rc<SolveOutput>>,
    last_sum: Option<f64>,
    saw_below: bool,
    saw_above: bool,
    /// The balance is met, but no couple is there to set the pe.
    unpoised: bool,
    mid: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeAuthority {
    /// A native pe column or a legacy cache's default boolean is not an
    /// electron boundary. Imported entries start here until the actual pose
    /// or a new coupled solve witnesses one.
    #[default]
    Unwitnessed,
    /// The reviewed fast-redox electron budget paid its residual and found
    /// a bracketed root, rather than merely returning a trial distribution.
    CoupledRoot,
    /// The electron budget settled without a publishable potential, either
    /// at equivalence or while respeciating an already held oxidation split.
    CoupledUnpinned,
    /// The actual canonical input imposed the open atmospheric O2 poise.
    OpenOxygen,
}

impl PeAuthority {
    fn is_unwitnessed(&self) -> bool {
        *self == Self::Unwitnessed
    }

    fn publishes_pe(self) -> bool {
        matches!(self, Self::CoupledRoot | Self::OpenOxygen)
    }
}

/// An atmospheric headspace label alone does not pose an electron boundary:
/// check the exact branch that wrote the native input as well. Finite sealed
/// O2 carried in GAS_PHASE_RAW is material stock, not this imposed poise.
fn open_oxygen_pe_authority(vessel: &Vessel, db_tag: &str, input: &str) -> PeAuthority {
    if vessel.uses_atmospheric_reservoir()
        && derived::index_for(db_tag).has_phase(ATMOSPHERIC_OXYGEN)
        && input.lines().any(|candidate| {
            candidate.split_whitespace().collect::<Vec<_>>()
                == ["pe", "4", ATMOSPHERIC_OXYGEN, ATMOSPHERIC_LOG_PO2]
        })
    {
        PeAuthority::OpenOxygen
    } else {
        PeAuthority::Unwitnessed
    }
}

fn current_pe_authority(
    recorded: PeAuthority,
    coupled_now: bool,
    coupling_failed: bool,
    vessel: &Vessel,
    db_tag: &str,
    input: &str,
) -> PeAuthority {
    match recorded {
        PeAuthority::CoupledRoot | PeAuthority::CoupledUnpinned
            if coupled_now && !coupling_failed =>
        {
            recorded
        }
        PeAuthority::OpenOxygen | PeAuthority::Unwitnessed if !coupled_now && !coupling_failed => {
            open_oxygen_pe_authority(vessel, db_tag, input)
        }
        _ => PeAuthority::Unwitnessed,
    }
}

#[derive(Clone)]
struct CachedSolve {
    rows: Vec<Vec<String>>,
    speciation: Vec<SpeciesDetail>,
    saturation: Vec<(String, f64)>,
    redox_adjusted: bool,
    pe_determined: bool,
    pe_authority: PeAuthority,
}

/// An outside aqueous solver: database tag and canonical input in, the
/// engine's two outputs out.
pub type SolveHook = Box<dyn FnMut(&str, &str) -> Result<SolveOutput, String>>;

/// What an outside solver must return: exactly what the linked engine
/// produces, so the code that reads it does not know the difference.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SolveOutput {
    /// Selected-output rows, header first.
    pub selected: Vec<Vec<String>>,
    /// The full run report, which carries the species distribution and the
    /// saturation indices.
    pub report: String,
    /// Set when the electron balance was struck but did not *pin* pe — the
    /// equivalence point of a titration, where the potential is undefined.
    ///
    /// Negative, defaulted, and for the same reason as `CacheEntry`'s copy
    /// of it: this struct is deserialised from whatever the browser's
    /// solver hook hands back, and that JSON is written by
    /// `web/kerotakis.mjs`, which knows nothing about electron balances. A
    /// required field here broke the demo outright; a field defaulting to
    /// "undetermined" would have been worse, because the demo would have
    /// kept working while quietly never reporting a potential again.
    #[serde(default)]
    pub pe_undetermined: bool,
}

/// Heat of neutralisation, kJ per mole of water formed, from the routed
/// database rather than from a constant of ours.
///
/// `H⁺ + OH⁻ → H₂O` is the reverse of the reaction that defines `OH-` in
/// every PHREEQC database, so its enthalpy is the negative of PHREEQC's
/// native species reaction-enthalpy calculation for `OH-`. The three datasets answer
/// 55.91, 55.81 and 56.36 kJ/mol, against a literature -55.8 for the ionic
/// reaction. (The -57.3 that school textbooks quote for "the enthalpy of
/// neutralisation" is the strong-acid/strong-base figure including dilution
/// effects, which is a different measurement.)
///
/// Read rather than curated on purpose: it cannot go stale, it moves with
/// the dataset the router chose, and the disagreement between the three is
/// the same disagreement the bench already shows for everything else.
#[cfg(feature = "engine")]
fn neutralisation_enthalpy(engine: &mut Phreeqc) -> Option<f64> {
    // Establish the temperature and pressure state explicitly rather than
    // relying on PHREEQC's constructor defaults.
    let probe = "SOLUTION 1\n    temp 25\n    pH 7\nEND\n";
    engine.run(probe).ok()?;
    let v = engine.species_delta_h("OH-").ok()?;
    (v.is_finite() && v > 0.0).then_some(-v)
}

#[cfg(feature = "engine")]
fn load_native_database(tag: &str) -> Result<Phreeqc, PhreeqcError> {
    let database = crate::native_namespace::database(tag).map_err(PhreeqcError::Engine)?;
    Phreeqc::with_database(&database.database)
}

impl PhreeqcEquilibrator {
    /// Settle the physical aqueous/gas answer at one thermal guess. The
    /// caller owns the candidate vessel; no intermediate answer is public.
    fn solve_at_temperature(
        &mut self,
        trial: &mut Vessel,
    ) -> Result<(Vec<Event>, f64, bool, f64), SolveError> {
        Self::solve_at_temperature_using(trial, AuxiliaryPolicy::Eager, |work| {
            self.perform_aqueous_work(work)
        })
    }

    fn perform_aqueous_work(&mut self, work: AqueousWork<'_>) -> Result<AqueousPass, SolveError> {
        match work {
            AqueousWork::Pose {
                candidate,
                past,
                owner,
                hint,
                auxiliary_policy,
            } => self.solve_once(candidate, past, owner, hint, auxiliary_policy),
            AqueousWork::Fulfil { candidate, pass } => self.fulfil_aqueous_pass(candidate, pass),
        }
    }

    fn first_pose_at_temperature(
        &mut self,
        owner: &Vessel,
    ) -> Result<AqueousFirstPose, SolveError> {
        Self::first_pose_at_temperature_with(owner, |trial| {
            self.solve_once(
                trial,
                &[],
                ComponentCertificate::Uncertified,
                FirstPoseHint::default(),
                AuxiliaryPolicy::DeferReservoir,
            )
        })
    }

    fn first_pose_at_temperature_with<F>(
        owner: &Vessel,
        solve: F,
    ) -> Result<AqueousFirstPose, SolveError>
    where
        F: FnOnce(&mut Vessel) -> Result<AqueousPass, SolveError>,
    {
        let owner_start = owner.clone();
        let mut trial = owner_start.clone();
        trial.step_start = Some(
            owner_start
                .step_start
                .clone()
                .unwrap_or_else(|| kerotakis_core::vessel::StepStart::capture(&owner_start)),
        );
        let pass = solve(&mut trial)?;
        Ok(AqueousFirstPose {
            owner_start,
            trial,
            pass,
        })
    }

    fn resume_first_pose(
        &mut self,
        output: &mut Vessel,
        seed: AqueousFirstPose,
    ) -> Result<(Vec<Event>, f64, bool, f64), SolveError> {
        Self::resume_first_pose_using(output, seed, |work| self.perform_aqueous_work(work))
    }

    #[cfg(test)]
    fn resume_first_pose_with<F>(
        output: &mut Vessel,
        seed: AqueousFirstPose,
        mut solve: F,
    ) -> Result<(Vec<Event>, f64, bool, f64), SolveError>
    where
        F: FnMut(
            &mut Vessel,
            &[Event],
            ComponentCertificate,
            FirstPoseHint,
        ) -> Result<AqueousPass, SolveError>,
    {
        Self::resume_first_pose_using(output, seed, |work| match work {
            AqueousWork::Pose {
                candidate,
                past,
                owner,
                hint,
                ..
            } => solve(candidate, past, owner, hint),
            AqueousWork::Fulfil { .. } => Err(SolveError::NotConverged {
                reason: None,
                solver: "phreeqc-canonical".into(),
                detail: "controlled pose adapter cannot invent an auxiliary answer".into(),
            }),
        })
    }

    fn resume_first_pose_using<F>(
        output: &mut Vessel,
        seed: AqueousFirstPose,
        mut perform: F,
    ) -> Result<(Vec<Event>, f64, bool, f64), SolveError>
    where
        F: for<'a> FnMut(AqueousWork<'a>) -> Result<AqueousPass, SolveError>,
    {
        let AqueousFirstPose {
            mut owner_start,
            trial,
            pass,
        } = seed;
        let pose_temperature = owner_start.temperature;
        let pose_headspace = owner_start.headspace;
        let heat_origin = owner_start
            .step_start
            .clone()
            .unwrap_or_else(|| kerotakis_core::vessel::StepStart::capture(&owner_start));
        let mut first = Some((trial, pass));
        let answer = Self::solve_at_temperature_using(
            &mut owner_start,
            AuxiliaryPolicy::DeferReservoir,
            |work| {
                let AqueousWork::Pose {
                    candidate,
                    past,
                    owner,
                    hint,
                    auxiliary_policy,
                } = work
                else {
                    return perform(work);
                };
                if let Some((trial, pass)) = first.take() {
                    // The driver still counts this native first pose as pass1.
                    // Replays use its immutable original owner and the normal
                    // callback; no post-solve stock becomes a new heat origin.
                    if !past.is_empty()
                        || owner != ComponentCertificate::Uncertified
                        || hint != FirstPoseHint::default()
                        || candidate.id != trial.id
                        || candidate.temperature != pose_temperature
                        || trial.temperature != pose_temperature
                        || candidate.headspace != pose_headspace
                        || candidate.step_start.as_ref() != Some(&heat_origin)
                    {
                        return Err(canonical_closure_error(
                            AqueousReason::FirstPoseSeedValidation,
                            "first aqueous pose does not match its original temperature/owner",
                        ));
                    }
                    *candidate = trial;
                    Ok(pass)
                } else {
                    perform(AqueousWork::Pose {
                        candidate,
                        past,
                        owner,
                        hint,
                        auxiliary_policy,
                    })
                }
            },
        )?;
        *output = owner_start;
        Ok(answer)
    }

    /// The closure is private to this module. Tests can supply a controlled
    /// native-answer sequence to prove cap exhaustion and rollback without
    /// changing a production route or executing a native engine locally.
    #[cfg(test)]
    fn solve_at_temperature_with<F>(
        vessel: &mut Vessel,
        mut solve: F,
    ) -> Result<(Vec<Event>, f64, bool, f64), SolveError>
    where
        F: FnMut(
            &mut Vessel,
            &[Event],
            ComponentCertificate,
            FirstPoseHint,
        ) -> Result<AqueousPass, SolveError>,
    {
        Self::solve_at_temperature_using(vessel, AuxiliaryPolicy::Eager, |work| match work {
            AqueousWork::Pose {
                candidate,
                past,
                owner,
                hint,
                ..
            } => solve(candidate, past, owner, hint),
            AqueousWork::Fulfil { .. } => Err(SolveError::NotConverged {
                reason: None,
                solver: "phreeqc-canonical".into(),
                detail: "controlled pose adapter cannot invent an auxiliary answer".into(),
            }),
        })
    }

    fn solve_at_temperature_using<F>(
        vessel: &mut Vessel,
        mut auxiliary_policy: AuxiliaryPolicy,
        mut perform: F,
    ) -> Result<(Vec<Event>, f64, bool, f64), SolveError>
    where
        F: for<'a> FnMut(AqueousWork<'a>) -> Result<AqueousPass, SolveError>,
    {
        let owner_start = vessel.clone();
        let caller_snapshot = owner_start.step_start.clone();
        let heat_origin = caller_snapshot
            .clone()
            .unwrap_or_else(|| kerotakis_core::vessel::StepStart::capture(&owner_start));
        let mut calls = 0;
        let mut first_hint = FirstPoseHint::default();
        let mut secondary_replayed = false;
        // Two models can each hand the step to the other: water saturated with
        // hydrogen sulfide holds as much as the brines admit without
        // coefficients, a little less by one model and a little more by the
        // other. Then the one that is valid at the measured strength keeps it.
        let mut abandoned = BTreeSet::<&'static str>::new();
        let mut held_route: Option<&'static str> = None;
        'replay: loop {
            if calls >= MAX_CANONICAL_AQUEOUS_PASSES {
                return Err(canonical_closure_error(
                    AqueousReason::PassCap,
                    format!("physical aqueous/gas answer did not close within {calls} passes"),
                ));
            }
            // A route change invalidates the entire hypothetical answer,
            // including its outward gas and spent clock parcel. Begin again
            // with the immutable owner input and heat origin.
            let mut trial = owner_start.clone();
            trial.step_start = Some(heat_origin.clone());
            calls += 1;
            let first = perform(AqueousWork::Pose {
                candidate: &mut trial,
                past: &[],
                owner: ComponentCertificate::Uncertified,
                hint: first_hint,
                auxiliary_policy,
            })?;
            if first.has_pending_secondary()?
                && (auxiliary_policy != AuxiliaryPolicy::DeferReservoir
                    || first.component_certificate != ComponentCertificate::ReservoirWithOpaque
                    || trial
                        .solution
                        .as_ref()
                        .is_none_or(|info| info.scope != SolutionScope::Complete))
            {
                return Err(canonical_closure_error(
                    AqueousReason::PendingPoseIneligible,
                    "only a complete private reservoir pose may retain pending auxiliary work",
                ));
            }
            if let Some(tag) = first_hint.primary_route {
                let info = trial
                    .solution
                    .as_ref()
                    .filter(|info| info.scope == SolutionScope::Complete);
                let measured = info.map(|info| info.ionic_strength);
                let in_domain = replay_answer_in_domain(tag, measured);
                if first.db_tag != tag || !in_domain {
                    return Err(canonical_closure_error(
                        AqueousReason::ForcedRouteValidation,
                        "forced replay route did not produce a complete answer inside its activity-model domain",
                    ));
                }
            }
            match first_hint.secondary {
                SecondaryFirstHint::Skip
                    if first.secondary_disposition != SecondaryDisposition::SkippedForReplay =>
                {
                    return Err(canonical_closure_error(
                        AqueousReason::SecondarySkipMismatch,
                        "secondary replay did not skip its first pose",
                    ));
                }
                SecondaryFirstHint::Probe
                    if first.secondary_disposition != SecondaryDisposition::Accepted =>
                {
                    return Err(canonical_closure_error(
                        AqueousReason::SecondaryProbeMismatch,
                        "secondary replay did not produce a valid provisional auxiliary answer",
                    ));
                }
                _ => {}
            }
            if first.component_certificate.is_certified()
                && first
                    .events
                    .iter()
                    .any(|event| matches!(event, Event::SolverFailed { .. }))
            {
                return Err(canonical_closure_error(
                    AqueousReason::CertifiedSolverFailure,
                    "first gas-aware aqueous answer reported a solver failure",
                ));
            }
            // Projection alone does not attest a current native answer. A
            // clock-owned opaque recipe stays outside the represented
            // solution and gets a separate immutable-stock certificate;
            // the represented solution itself must still be Complete.
            if !first.component_certificate.is_certified()
                || trial
                    .solution
                    .as_ref()
                    .is_none_or(|info| info.scope != SolutionScope::Complete)
            {
                if first.clock_co2_applied_mol != 0.0
                    || first.h2s_parcel_applied_mol != 0.0
                    || first.nh3_parcel_applied_mol != 0.0
                    || first_hint != FirstPoseHint::default()
                {
                    return Err(canonical_closure_error(
                        AqueousReason::CertifiedAnswerMissing,
                        "clock CO2 or model replay lacks a complete certified native answer",
                    ));
                }
                trial.step_start = caller_snapshot;
                *vessel = trial;
                return Ok((first.events, first.heat_quote_j, false, 0.0));
            }
            let route = first.db_tag;
            let component_owner = first.component_certificate;
            let clock_applied = first.clock_co2_applied_mol;
            let h2s_applied = first.h2s_parcel_applied_mol;
            let nh3_applied = first.nh3_parcel_applied_mol;
            if component_owner == ComponentCertificate::ClockWithOpaque
                && clock_applied == 0.0
                && h2s_applied == 0.0
                && nh3_applied == 0.0
            {
                return Err(canonical_closure_error(
                    AqueousReason::ClockBoundaryMissing,
                    "opaque aqueous owner has no spent clock boundary",
                ));
            }
            if !clock_applied.is_finite()
                || (clock_applied != 0.0
                    && (!clock_co2_bookable(&owner_start)
                        || owner_start.pending_co2_transfer_mol != clock_applied))
            {
                return Err(canonical_closure_error(
                    AqueousReason::ClockParcelMismatch,
                    "clock CO2 parcel did not match its typed input",
                ));
            }
            if !h2s_applied.is_finite()
                || (h2s_applied != 0.0 && owner_start.pending_h2s_transfer_mol != h2s_applied)
            {
                return Err(canonical_closure_error(
                    AqueousReason::ClockParcelMismatch,
                    "hydrogen sulfide parcel did not match its typed input",
                ));
            }
            if !nh3_applied.is_finite()
                || (nh3_applied != 0.0 && owner_start.pending_nh3_transfer_mol != nh3_applied)
            {
                return Err(canonical_closure_error(
                    AqueousReason::ClockParcelMismatch,
                    "ammonia parcel did not match its typed input",
                ));
            }
            let clock = crate::inventory::ClockCo2Boundary {
                vessel: trial.id,
                applied_mol: clock_applied,
                h2s_applied_mol: h2s_applied,
                nh3_applied_mol: nh3_applied,
            };
            // Only this private candidate spends the clock parcel. Every outer
            // temperature guess still starts from the original pending input.
            if clock_applied != 0.0 {
                trial.pending_co2_transfer_mol = 0.0;
            }
            if h2s_applied != 0.0 {
                trial.pending_h2s_transfer_mol = 0.0;
            }
            if nh3_applied != 0.0 {
                trial.pending_nh3_transfer_mol = 0.0;
            }
            let mut reservoirs = first.reservoirs.iter().cloned().collect::<BTreeSet<_>>();
            // Earlier native crossings retain their original reservoir owner
            // even if exact outward clock removal leaves no carbon candidate on
            // a later reentry.
            let mut owned_reservoirs = reservoirs.clone();
            let reservoir_refs = owned_reservoirs
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>();
            let finite_co2_dose = partition(&owner_start).is_some_and(|problem| {
                finite_clock_co2_dose(&owner_start, &problem, ComponentCertificate::Uncertified)
            });
            let mut all_events = first.events.clone();
            let mut own_gas_out = BTreeMap::<SpeciesId, f64>::new();
            // The dose is already in owner_start. Its first-pose uptake is
            // internal, whereas subsequent reservoir crossings are external.
            let first_external: Vec<_> = first
                .events
                .iter()
                .filter(|event| {
                    !(finite_co2_dose
                        && matches!(event,
                    Event::GasAbsorbed { species, .. } if species.0 == "CO2"))
                })
                .cloned()
                .collect();
            signed_external_gas(&trial, &first_external, &mut own_gas_out)?;
            if component_owner == ComponentCertificate::ReservoirWithOpaque {
                crate::inventory::certify_reservoir_opaque_inventory(
                    &owner_start,
                    &trial,
                    &net_gas_events(&trial, &own_gas_out),
                    &reservoir_refs,
                )?;
            } else {
                (if finite_co2_dose {
                    crate::inventory::certify_finite_clock_co2_external_inventory
                } else {
                    crate::inventory::certify_gas_aware_inventory
                })(
                    &owner_start,
                    &trial,
                    &net_gas_events(&trial, &own_gas_out),
                    &reservoir_refs,
                    clock,
                )?;
                if component_owner == ComponentCertificate::ClockWithOpaque {
                    crate::inventory::certify_opaque_clock_stock(&owner_start, &trial)?;
                }
            }
            let mut previous_state = trial.clone();
            let mut previous_pass = first;
            let mut gas_of_pass = f64::INFINITY;
            let mut shrinking = false;
            let mut retry = false;
            while calls < MAX_CANONICAL_AQUEOUS_PASSES
                || ((shrinking || retry) && calls < MAX_EXTENDED_AQUEOUS_PASSES)
            {
                retry = false;
                let mut private_snapshot = heat_origin.clone();
                for (species, signed) in &own_gas_out {
                    private_snapshot.note_gas_out(species, *signed);
                }
                if clock_applied != 0.0 {
                    private_snapshot.note_gas_out(&SpeciesId::new("CO2"), -clock_applied);
                }
                if h2s_applied != 0.0 {
                    private_snapshot
                        .note_gas_out(&SpeciesId::new("hydrogen_sulfide"), -h2s_applied);
                }
                if nh3_applied != 0.0 {
                    private_snapshot.note_gas_out(&SpeciesId::new("NH3"), -nh3_applied);
                }
                trial.step_start = Some(private_snapshot);
                calls += 1;
                let mut pass = perform(AqueousWork::Pose {
                    candidate: &mut trial,
                    past: &all_events,
                    owner: component_owner,
                    hint: FirstPoseHint {
                        primary_route: held_route,
                        ..FirstPoseHint::default()
                    },
                    auxiliary_policy,
                })?;
                if !pass.component_certificate.is_certified()
                    || pass.component_certificate != component_owner
                    || pass.clock_co2_applied_mol != 0.0
                    || pass.h2s_parcel_applied_mol != 0.0
                    || pass.nh3_parcel_applied_mol != 0.0
                    || pass
                        .events
                        .iter()
                        .any(|event| matches!(event, Event::SolverFailed { .. }))
                {
                    return Err(canonical_closure_error(
                        AqueousReason::ReentryCertificateBoundaryCheck,
                        "gas-aware aqueous route or ownership changed during reentry",
                    ));
                }
                if trial
                    .solution
                    .as_ref()
                    .is_none_or(|info| info.scope != SolutionScope::Complete)
                {
                    return Err(canonical_closure_error(
                        AqueousReason::ReentryAnswerIncomplete,
                        "route-changing aqueous reentry lacked a complete native answer",
                    ));
                }
                let previous_pending = previous_pass.has_pending_secondary()?;
                let current_pending = pass.has_pending_secondary()?;
                if current_pending && component_owner != ComponentCertificate::ReservoirWithOpaque {
                    return Err(canonical_closure_error(
                        AqueousReason::PendingOwnerNotReservoir,
                        "non-reservoir owner retained pending auxiliary work",
                    ));
                }
                if pass.db_tag != route {
                    if !replay_transition_reviewed(route, pass.db_tag) {
                        return Err(canonical_closure_error(
                            AqueousReason::ModelTransitionUnsupported,
                            "unsupported aqueous model transition",
                        ));
                    }
                    if previous_pending || current_pending {
                        auxiliary_policy = AuxiliaryPolicy::Eager;
                    }
                    abandoned.insert(route);
                    let next = if held_route.is_none() && abandoned.contains(pass.db_tag) {
                        let measured = trial.solution.as_ref().map(|info| info.ionic_strength);
                        let kept = if replay_answer_in_domain(pass.db_tag, measured) {
                            pass.db_tag
                        } else {
                            route
                        };
                        held_route = Some(kept);
                        kept
                    } else {
                        pass.db_tag
                    };
                    first_hint.primary_route = Some(next);
                    first_hint.secondary = SecondaryFirstHint::Auto;
                    continue 'replay;
                }
                if !previous_pending && !current_pending {
                    // Eager owners retain the original selector-before-ledger
                    // ordering: a hypothetical rejected route is discarded
                    // before its speculative stock/gas can be certified.
                    if let Some(next) = checked_secondary_reentry(
                        previous_pass.secondary_disposition,
                        pass.secondary_disposition,
                        first_hint.secondary,
                        &mut secondary_replayed,
                    )? {
                        first_hint.secondary = next;
                        continue 'replay;
                    }
                }
                if previous_pending != current_pending {
                    // A capability/input-floor transition is not an auxiliary
                    // answer. Replay eagerly from the original owner without
                    // refunding any physical poses already spent.
                    auxiliary_policy = AuxiliaryPolicy::Eager;
                    continue 'replay;
                }
                let next_reservoirs = pass.reservoirs.iter().cloned().collect::<BTreeSet<_>>();
                let only_clock_co2_emerged = clock_applied != 0.0
                    && !reservoirs.contains("CO2")
                    && next_reservoirs.len() == reservoirs.len() + 1
                    && next_reservoirs.contains("CO2")
                    && reservoirs.is_subset(&next_reservoirs);
                let only_physical_co2_exhausted =
                    reviewed_co2_exhaustion(&reservoirs, &next_reservoirs, &trial);
                if next_reservoirs != reservoirs
                    && !only_clock_co2_emerged
                    && !only_physical_co2_exhausted
                {
                    return Err(canonical_closure_error(
                        AqueousReason::ReservoirSetChanged,
                        "gas-aware aqueous route or ownership changed during reentry",
                    ));
                }
                if only_clock_co2_emerged || only_physical_co2_exhausted {
                    reservoirs = next_reservoirs;
                    owned_reservoirs.extend(reservoirs.iter().cloned());
                }
                let reservoir_refs = owned_reservoirs
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>();
                let gas_before = own_gas_out.clone();
                signed_external_gas(&trial, &pass.events, &mut own_gas_out)?;
                let crossed: f64 = own_gas_out
                    .iter()
                    .map(|(gas, total)| (total - gas_before.get(gas).unwrap_or(&0.0)).abs())
                    .sum();
                // Nothing at all counts only at the end of such a series.
                shrinking =
                    (crossed > 0.0 || shrinking) && crossed <= SHRINKING_GAS_SHARE * gas_of_pass;
                gas_of_pass = crossed;
                if component_owner == ComponentCertificate::ReservoirWithOpaque {
                    crate::inventory::certify_reservoir_opaque_inventory(
                        &owner_start,
                        &trial,
                        &net_gas_events(&trial, &own_gas_out),
                        &reservoir_refs,
                    )?;
                } else {
                    (if finite_co2_dose {
                        crate::inventory::certify_finite_clock_co2_external_inventory
                    } else {
                        crate::inventory::certify_gas_aware_inventory
                    })(
                        &owner_start,
                        &trial,
                        &net_gas_events(&trial, &own_gas_out),
                        &reservoir_refs,
                        clock,
                    )?;
                    if component_owner == ComponentCertificate::ClockWithOpaque {
                        crate::inventory::certify_opaque_clock_stock(&owner_start, &trial)?;
                    }
                }
                if previous_pending {
                    if canonical_primary_progress(&previous_state, &trial, &previous_pass, &pass)?
                        == PrimaryProgress::Moving
                    {
                        all_events.extend(pass.events.iter().cloned());
                        previous_state = trial.clone();
                        previous_pass = pass;
                        continue;
                    }
                    previous_pass = perform(AqueousWork::Fulfil {
                        candidate: &mut previous_state,
                        pass: previous_pass,
                    })?;
                    pass = perform(AqueousWork::Fulfil {
                        candidate: &mut trial,
                        pass,
                    })?;
                    if previous_pass.has_pending_secondary()? || pass.has_pending_secondary()? {
                        return Err(canonical_closure_error(
                            AqueousReason::PairedAuxiliaryIncomplete,
                            "paired auxiliary work was not fulfilled",
                        ));
                    }
                    if previous_pass.secondary_disposition != SecondaryDisposition::Accepted
                        || pass.secondary_disposition != SecondaryDisposition::Accepted
                    {
                        // Preserve native failure/decline as its actual typed
                        // result. The old eager owner decides its disposition;
                        // a missing result can never be promoted to Accepted.
                        auxiliary_policy = AuxiliaryPolicy::Eager;
                        continue 'replay;
                    }
                }
                if previous_pending {
                    if let Some(next) = checked_secondary_reentry(
                        previous_pass.secondary_disposition,
                        pass.secondary_disposition,
                        first_hint.secondary,
                        &mut secondary_replayed,
                    )? {
                        first_hint.secondary = next;
                        continue 'replay;
                    }
                }
                let agreement = if calls >= PASSES_BEFORE_ENGINE_AGREEMENT {
                    ENGINE_AGREEMENT
                } else {
                    0.0
                };
                let closed = canonical_physical_delta_closed(
                    &previous_state,
                    &trial,
                    &previous_pass,
                    &pass,
                    agreement,
                )?;
                if previous_pending && !closed {
                    // Primary progress was ready, but the two actual auxiliary
                    // answers did not close. Replay the original eager owner
                    // now; do not spend another speculative primary pose or
                    // refund the already-spent global physical-pass budget.
                    auxiliary_policy = AuxiliaryPolicy::Eager;
                    continue 'replay;
                }
                all_events.extend(pass.events.iter().cloned());
                if closed {
                    let events =
                        closed_aqueous_events(&owner_start, &trial, &all_events, &own_gas_out)?;
                    trial.step_start = caller_snapshot;
                    *vessel = trial;
                    return Ok((events, pass.heat_quote_j, true, clock_applied));
                }
                retry = calls >= MAX_CANONICAL_AQUEOUS_PASSES
                    && near_repeatability(
                        &previous_state,
                        &trial,
                        pass.heat_quote_j - previous_pass.heat_quote_j,
                    );
                previous_state = trial.clone();
                previous_pass = pass;
            }
            return Err(canonical_closure_error(
                AqueousReason::PassCap,
                format!("physical aqueous/gas answer did not close within {calls} passes"),
            ));
        }
    }
}

#[derive(Clone)]
struct Problem {
    kgw: f64,
    /// True when PHREEQC is being asked only for the solvent's
    /// autoionisation state. Neutral or otherwise unrepresented spectators
    /// are deliberately absent from the input and must not be rebuilt as if
    /// the aqueous engine had modelled them.
    solvent_only: bool,
    /// Exact off-ledger CO2 parcel added to `totals[C]` by this pose.
    /// It is a clock boundary, not a native gas phase or a cached answer.
    clock_co2_applied_mol: f64,
    h2s_parcel_applied_mol: f64,
    /// Exact outward ammonia parcel (open-boundary film transfer) taken
    /// off `totals[N(-3)]` by this pose.
    nh3_parcel_applied_mol: f64,
    /// Element totals in solution, mol.
    totals: Vec<(String, f64)>,
    /// Phases: (name, initial moles, target saturation index).
    phases: Vec<(String, f64, f64)>,
    /// Finite-headspace components: PHREEQC phase, registry species, and
    /// initial partial pressure in atmospheres.
    gases: Vec<(String, String, f64)>,
    /// Gas phases owned by an external boundary rather than the vessel.
    /// They are still amount-limited in PHREEQC so an added dose can be
    /// consumed by the liquid instead of only appearing as vented gas.
    external_gases: Vec<ExternalGas>,
    /// Finite oxide interfaces. The first supported model is pooled into one
    /// PHREEQC SURFACE assemblage and split back onto these ledgers by each
    /// interface's share of strong and weak capacity.
    surfaces: Vec<SurfaceSites>,
    /// Finite cation exchangers, pooled for PHREEQC and split back by each
    /// named interface's share of total charge-equivalent capacity.
    exchanges: Vec<ExchangeSites>,
    /// Finite mixed crystalline phases. The initial reviewed slice permits
    /// one non-ideal aragonite-strontianite assemblage.
    solid_solutions: Vec<SolidSolution>,
    /// Every element to read back: dissolved totals plus the elements of all
    /// involved phases (a dissolving solid puts its elements into solution
    /// even when none started there).
    elements: Vec<String>,
}

/// Evaluate the water-dissociation relation shipped in PHREEQC's own
/// The particles per kilogram of water at which the engine's water activity,
/// 1 - 0.017 per mole of them, reaches nothing. Past it there is no answer.
const NO_WATER_LEFT: f64 = 1.0 / 0.017;
/// The same strength from which an answer the engine does not find is no
/// surprise: the models here are made for less.
const STRONG: f64 = 6.0;

/// A salt goes on dissolving where the equations have ended: iron(III)
/// chloride at 80 C, five times the mass of the water. How much is measured, and
/// so is what comes out again. Its heat is that of the salt and of diluting
/// the solution, where both were measured. What is in the solution is not known
/// here, and said so.
fn dissolve_past_the_equations(vessel: &mut Vessel) -> Option<Vec<Event>> {
    let mut trial = vessel.clone();
    let (species, moles, particles) = kerotakis_core::solubility::dissolve_by_table(&mut trial)?;
    if particles < STRONG {
        return None;
    }
    trial.invalidate_aqueous_diagnostics();
    let holds = Slot::number(format!("{particles:.0}"));
    let no_answer = Phrase::new(
        "not-modeled.no-answer-this-strong",
        "what is in this solution: it holds {particles} mol of dissolved particles per kilogram of water, and the model's equations found no answer for one this strong. How much dissolves is the measured solubility; the pH, the activities and the heat of dissolving are not reported",
        vec![("particles".to_string(), holds)],
    );
    let no_water = Phrase::new(
        "not-modeled.no-water-left-in-model",
        "what is in this solution: it holds {particles} mol of dissolved particles per kilogram of water, and the model's equations end at about {limit}. How much dissolves is the measured solubility; the pH, the activities and the heat of dissolving are not reported",
        vec![
            (
                "particles".to_string(),
                Slot::number(format!("{particles:.0}")),
            ),
            (
                "limit".to_string(),
                Slot::number(format!("{NO_WATER_LEFT:.0}")),
            ),
        ],
    );
    let mut events = Vec::new();
    if moles.0 > 1e-9 {
        events.push(Event::Dissolved {
            vessel: vessel.id,
            species,
            moles,
        });
    }
    // Cooled, it lets go by the same table, often with all of its water, and
    // the heat of that decides how much: one temperature fits. Where the heat
    // of the crystals is not known the temperature stays.
    let without_crystals = trial.clone();
    let mut heat_known = kerotakis_core::hmix::settle_dissolved_by_table(vessel, &mut trial);
    let mut crystals = kerotakis_core::hmix::let_crystals_out(&mut trial);
    if crystals.is_empty() {
        trial = without_crystals;
        crystals = kerotakis_core::solubility::crystallise(&mut trial);
        heat_known = kerotakis_core::hmix::settle_dissolved_by_table(vessel, &mut trial);
    }
    for out in crystals {
        events.push(out.event(vessel.id));
    }
    let reason = if heat_known {
        strong_by_table(particles)
    } else if particles < NO_WATER_LEFT {
        no_answer
    } else {
        no_water
    };
    if (trial.temperature.0 - vessel.temperature.0).abs() > 0.01 {
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from: vessel.temperature,
            to: trial.temperature,
        });
    }
    if vessel.activity_range_refusal.as_ref() != Some(&reason) {
        events.push(Event::not_modeled(
            vessel.id,
            kerotakis_core::ops::NotModelledCause::ModelBoundary,
            reason.clone(),
        ));
    }
    trial.activity_range_refusal = Some(reason);
    *vessel = trial;
    Some(events)
}

/// What is said of a solution whose dissolving is read from tables.
fn strong_by_table(particles: f64) -> Phrase {
    Phrase::new(
        "not-modeled.strong-solution-by-table",
        "what is in this solution: it holds {particles} mol of dissolved particles per kilogram of water, more than the model's equations answer for. How much dissolves and the heat of it are measured; the pH and the activities are not reported",
        vec![(
            "particles".to_string(),
            Slot::number(format!("{particles:.0}")),
        )],
    )
}

/// What is said of a melt that will give off nitric acid.
fn acid_melt(particles: f64, onset_k: f64) -> Phrase {
    Phrase::new(
        "not-modeled.melt-that-loses-acid",
        "what is in this melt: it holds {particles} mol of dissolved particles per kilogram of water, more than the model's equations answer for. The pH, the activities and how much of its acid leaves before {temperature} °C are not reported",
        vec![
            (
                "particles".to_string(),
                Slot::number(format!("{particles:.0}")),
            ),
            (
                "temperature".to_string(),
                Slot::number(format!("{:.0}", Kelvin(onset_k).to_celsius())),
            ),
        ],
    )
}

/// Oxides of the metals whose hydroxides are bases take up water as solids.
/// With much water the equations carry this as a solution does it. With hardly
/// more than the oxide binds there is none, and the powder slakes dry: one
/// solid becomes the other, and the heat of it stays in the powder.
fn slake_without_a_solution(vessel: &mut Vessel) -> Option<Vec<Event>> {
    const BASE_METALS: [&str; 8] = ["Li", "Na", "K", "Rb", "Cs", "Ca", "Sr", "Ba"];
    let before = vessel.contents.clone();
    let mut events = Vec::new();
    for solid in before.iter().filter(|p| p.phase == Phase::Solid) {
        let Some(oxide) = species::lookup(&solid.species) else {
            continue;
        };
        let Ok(formula) = kerotakis_core::stoich::parse_formula(oxide.formula) else {
            continue;
        };
        let (Some(oxygens), 2) = (formula.counts.get("O"), formula.counts.len()) else {
            continue;
        };
        let Some((metal, metals)) = formula
            .counts
            .iter()
            .find(|(element, _)| BASE_METALS.contains(&element.as_str()))
        else {
            continue;
        };
        let hydroxyls = 2.0 * oxygens / metals;
        // A peroxide or superoxide gives off oxygen as well.
        let valence = if matches!(metal.as_str(), "Ca" | "Sr" | "Ba") {
            2.0
        } else {
            1.0
        };
        if hydroxyls != valence {
            continue;
        }
        let hydroxide_formula = if valence == 1.0 {
            format!("{metal}OH")
        } else {
            format!("{metal}(OH)2")
        };
        let Some(hydroxide) = species::lookup_key(&hydroxide_formula) else {
            continue;
        };
        let extent = solid.moles.0.min(water_moles(vessel) / oxygens);
        if extent <= 1e-9 {
            continue;
        }
        vessel.withdraw_phase(&solid.species, Moles(extent), Phase::Solid);
        vessel.withdraw_phase(
            &SpeciesId::new("water"),
            Moles(extent * oxygens),
            Phase::Liquid,
        );
        vessel.deposit(
            SpeciesId::new(hydroxide.key),
            Moles(extent * metals),
            Phase::Solid,
        );
        let count = |n: f64| {
            if n == 1.0 {
                String::new()
            } else {
                format!("{n} ")
            }
        };
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: format!(
                "{} + {}H2O → {}{hydroxide_formula}",
                oxide.formula,
                count(*oxygens),
                count(*metals),
            ),
        });
    }
    if events.is_empty() {
        return None;
    }
    let heat =
        enthalpy::heat_released_j(&before, 0.0, &vessel.contents, 0.0, &[], "wateq4f").ok()?;
    if !matches!(
        vessel.thermal_mode,
        kerotakis_core::ThermalMode::Thermostatted(_)
    ) {
        let from = vessel.temperature;
        let to = Kelvin(vessel.temperature_after(heat));
        vessel.temperature = to;
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from,
            to,
        });
    }
    vessel.invalidate_aqueous_diagnostics();
    Some(events)
}

fn water_moles(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid && p.species.0 == "water")
        .map(|p| p.moles.0)
        .sum()
}

/// The crystals in the vessel that melt in their own water.
fn standing_hydrates(vessel: &Vessel) -> Vec<Portion> {
    vessel
        .contents
        .iter()
        .filter(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > 1e-9
                && kerotakis_core::phase_route::melts_in_own_water(&p.species.0)
        })
        .cloned()
        .collect()
}

impl PhreeqcEquilibrator {
    fn settle_with_crystals(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        if standing_hydrates(vessel).is_empty() {
            return self.settle(vessel);
        }
        let start = vessel.clone();
        let refused = match self.settle(vessel) {
            Err(refused) => refused,
            answered => return answered,
        };
        *vessel = start.clone();
        self.settle_beside_hydrates(vessel).map_err(|_| {
            *vessel = start;
            refused
        })
    }

    /// A salt that dissolved can bring another past its limit: copper sulfate
    /// in silver nitrate. The first answer is then settled once more, and the
    /// second round prices only what it changes itself.
    fn let_new_crystals_out(&mut self, vessel: &mut Vessel, events: &mut Vec<Event>) {
        if !kerotakis_core::solubility::holds_too_much(vessel) {
            return;
        }
        let first = vessel.clone();
        if let Some(start) = vessel.step_start.as_mut() {
            let done = start.contents.clone();
            start.rebase(&done, &vessel.contents);
            start.free_hydroxide = vessel.free_hydroxide;
            start.free_proton = vessel.free_proton;
            start.bound_heat_j = vessel.bound_heat_j;
        }
        match self.settle_with_crystals(vessel) {
            Ok(mut more) => {
                // One change of temperature and one solution to tell of.
                let warmed = |event: &Event| match event {
                    Event::TemperatureChanged { from, .. } => Some(*from),
                    _ => None,
                };
                let began = events.iter().find_map(warmed);
                for event in &mut more {
                    if let (Event::TemperatureChanged { from, .. }, Some(began)) = (event, began) {
                        *from = began;
                    }
                }
                let again = more.iter().any(|event| warmed(event).is_some());
                events.retain(|event| {
                    !matches!(event, Event::SolutionCharacterized { .. })
                        && !(again && warmed(event).is_some())
                });
                events.extend(more);
            }
            Err(_) => *vessel = first,
        }
    }

    /// The solution beside a hydrate that is at its melting point. There the
    /// crystal and the solution keep each other's temperature: colder, the
    /// crystal would bind the water, warmer, it would melt, and no equilibrium
    /// at one temperature describes the vessel. So the crystal stands by while
    /// the rest settles. If that warms the vessel, more of the crystal melts
    /// and the rest settles again.
    fn settle_beside_hydrates(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        /// Each round melts what the last one's heat can pay for.
        const ROUNDS: usize = 6;
        let mut events = self.settle_with_hydrates_aside(vessel)?;
        for _ in 1..ROUNDS {
            let mut melted = Vec::new();
            if !kerotakis_core::PhaseRouteEquilibrator.melt_in_own_water(vessel, &mut melted) {
                break;
            }
            events.append(&mut melted);
            events.extend(self.settle_with_hydrates_aside(vessel)?);
        }
        Ok(events)
    }

    fn settle_with_hydrates_aside(
        &mut self,
        vessel: &mut Vessel,
    ) -> Result<Vec<Event>, SolveError> {
        let aside = standing_hydrates(vessel);
        let from = vessel.temperature.0;
        vessel.contents.retain(|p| !aside.contains(p));
        if let Some(start) = vessel.step_start.as_mut() {
            start.rebase(&aside, &[]);
        }
        vessel.hydrates_withheld = true;
        let answered = self.settle(vessel);
        vessel.hydrates_withheld = false;
        let mut events = answered?;
        let heat = vessel.energy_between(from, vessel.temperature.0);
        // The next round prices only what it changes itself.
        vessel.contents.extend(aside);
        if let Some(start) = vessel.step_start.as_mut() {
            let done = start.contents.clone();
            start.rebase(&done, &vessel.contents);
            start.free_hydroxide = vessel.free_hydroxide;
            start.free_proton = vessel.free_proton;
            start.bound_heat_j = vessel.bound_heat_j;
        }
        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
            vessel.temperature = Kelvin(vessel.temperature_after_from(from, heat));
            for event in &mut events {
                if let Event::TemperatureChanged { to, .. } = event {
                    *to = vessel.temperature;
                }
            }
        }
        Ok(events)
    }

    fn settle(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        // Each equilibration is its own question; a pe carried over from a
        // different vessel is a guess, not a memory. The warm start exists
        // for the temperature fixed point *inside* this call.
        self.warm_pe = None;
        validate_clock_boundary(vessel, partition(vessel).as_ref())?;
        if let Some(boundary) = kerotakis_core::nonaqueous::aqueous_admission_boundary(vessel) {
            return Ok(vec![boundary]);
        }
        if has_solvent_only_basis(vessel) {
            // The water relation cannot price a finite H+/OH- reaction or
            // normalize its water inventory. A neutral reading would hide
            // that missing chemistry, even for a charge-balanced pair.
            vessel.solution = None;
            vessel.free_proton = 0.0;
            vessel.free_hydroxide = 0.0;
            vessel.bound_heat_j = None;
            vessel.resolved.invalidate();
            return Ok(vec![Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::ModelBoundary,
                Phrase::bare(
                    "not-modeled.bare-acid-base-basis",
                    "this solvent-only inventory contains explicit acid/base equivalents. Their neutralisation, water balance and reaction heat are not implemented by the solvent autoionisation path. The inventory is retained and no solution reading is assigned; use complete acid/base reagents for a supported neutralisation experiment",
                ),
            )]);
        }
        if partition(vessel).is_some_and(|problem| problem.solvent_only) {
            let start = vessel.clone();
            let mut events = characterize_solvent_only(vessel)?;
            events.extend(molecular_dissolution_heat(&start, vessel));
            // The reading is the one at the temperature it comes to.
            if vessel.temperature != start.temperature {
                events.extend(characterize_solvent_only(vessel)?);
            }
            return Ok(events);
        }
        let component_charge_note = analytical_charge_note(vessel);
        if let Some(surface) = vessel
            .surfaces
            .iter()
            .find(|surface| !surface.has_valid_capacity())
        {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::SurfaceCapacityInvalid.phrase())),
                solver: self.name().to_string(),
                detail: format!(
                    "surface '{}' has non-positive geometry, invalid capacity, or occupancy above capacity",
                    surface.label
                ),
            });
        }
        if let Some(exchange) = vessel
            .exchanges
            .iter()
            .find(|exchange| !exchange.has_valid_capacity())
        {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::ExchangeCapacityInvalid.phrase())),
                solver: self.name().to_string(),
                detail: format!(
                    "exchange '{}' has non-positive support/capacity or occupancy that does not exactly counter-balance its finite capacity",
                    exchange.label
                ),
            });
        }
        if vessel.solid_solutions.len() > 1 {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::MixedCrystalUnsupported.phrase())),
                solver: self.name().to_string(),
                detail: "the first typed solid-solution slice supports one mixed crystalline phase per vessel"
                    .to_string(),
            });
        }
        if let Some(solid_solution) = vessel
            .solid_solutions
            .iter()
            .find(|solid_solution| !solid_solution.has_valid_state())
        {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::SolidSolutionStateInvalid.phrase())),
                solver: self.name().to_string(),
                detail: format!(
                    "solid solution '{}' must contain one finite, non-negative amount of each reviewed end member",
                    solid_solution.label
                ),
            });
        }
        if partition(vessel).is_none()
            && (holds_unspeciated_acid(vessel) || holds_unspeciated_solute(vessel))
        {
            // Nothing here has an equation. What it says of itself is said,
            // and what only went into solution has its heat all the same.
            let start = vessel.clone();
            let mut events = unspeciated_acid_notes(&start);
            events.extend(unspeciated_solute_notes(&start));
            events.extend(component_charge_note);
            book_excess_enthalpy(vessel);
            events.extend(molecular_dissolution_heat(&start, vessel));
            return Ok(events);
        }
        // Each thermal guess starts with the same unspent clock input. The
        // private aqueous answer records what was actually posed and spent;
        // only that settled answer may produce the one public clock event.
        let start = vessel.clone();
        let t0 = start.temperature.0;
        let mut guess = t0;
        let mut volume_guess = start.headspace_volume();
        let mut settled: Option<(Vessel, Vec<Event>, f64, bool, f64)> = None;
        let mut settled_unpriced: Option<enthalpy::Unpriced> = None;
        let mut settled_paid_elsewhere = false;
        let mut fixed_point_converged = false;
        let mut last_temperature_residual = f64::INFINITY;
        let mut previous_guess: Option<f64> = None;
        let mut previous_was_provisional = false;
        let mut full_strict_thermal = false;
        self.unpriced_bound_refused = None;
        let mut hydrates_withheld = vessel.hydrates_withheld;
        let mut plain_passes = 0;
        // Highest guess that wanted to be warmer, lowest that wanted cooler.
        let mut bracket = (f64::NEG_INFINITY, f64::INFINITY);
        // Water that is free to boil never lets its solution get hotter than
        // the boil, however much heat the step gives off. The composition is
        // worked out there; the surplus stays in the vessel's temperature,
        // for the boiling solver to drive off as steam.
        let free_to_boil = matches!(start.thermal_mode, ThermalMode::Adiabatic)
            && !matches!(start.headspace, Headspace::Sealed { .. });
        let mut boil = f64::INFINITY;
        // Nor does it stay liquid below its freezing point. What a chilled
        // vessel lacks in heat the ice pays afterwards. Worked out down there
        // the databases' constants, run on from 0 C, dissolve so much air
        // that no freezing point is left.
        let free_to_freeze = matches!(start.thermal_mode, ThermalMode::Adiabatic);
        // A known eutectic extends the range below the general brine
        // boundary. Jumping back to 252 K when activity crosses that
        // endpoint changes the activity itself on the next thermal pass.
        let freezing_floor = |solution: &Vessel| {
            let boundary = kerotakis_core::states::BRINE_MODEL_MIN_K;
            kerotakis_core::cryohydrate::floor_k(solution)
                .unwrap_or(boundary)
                .min(boundary)
        };
        let freezes_at = |solution: &Vessel| {
            let k = kerotakis_core::solve::vessel_transitions(solution)
                .0
                .freezing_k;
            if k.is_finite() {
                k
            } else {
                freezing_floor(solution)
            }
        };
        // Apply the liquidus continuously. Use the tolerance only when
        // checking convergence. A dead band here made the next chemistry
        // pose jump by 0.02 K for a tiny change in the freezing point.
        let icy = kerotakis_core::states::WATER_FREEZING_K;
        let mut freeze = f64::NEG_INFINITY;
        if free_to_freeze && start.temperature.0 < icy {
            // Beside ice it is where it freezes, as far as anyone knows yet.
            let beside_ice = start
                .contents
                .iter()
                .any(|p| p.species.0 == "water" && p.phase == Phase::Solid);
            freeze = if beside_ice {
                freezing_floor(&start)
            } else {
                freezes_at(&start)
            };
        }
        // Crystals come out before the ions settle among themselves, and what
        // the ions then do moves the strength off the measured limit. These
        // are the limits that end up on it.
        let mut crystal_limits = kerotakis_core::solubility::Limits::default();

        let mut passes = 0;
        while passes < MAX_THERMAL_FIXED_POINT_PASSES {
            passes += 1;
            let mut trial = start.clone();
            let solved_at = guess.min(boil).max(freeze);
            trial.temperature = Kelvin(solved_at);
            trial.hydrates_withheld = hydrates_withheld;
            trial.crystal_limits = crystal_limits.clone();
            if let (Headspace::PressureControlled { pressure, .. }, Some(volume)) =
                (trial.headspace, volume_guess)
            {
                trial.headspace = Headspace::PressureControlled { pressure, volume };
            }
            // What the solution can no longer hold at this temperature comes
            // out first, and its heat goes into the balance of this pass.
            let before_crystals = trial.contents.clone();
            let free_hydroxide = trial.free_hydroxide;
            let crystals = kerotakis_core::solubility::crystallise(&mut trial);
            if !crystals.is_empty() {
                if let Some(start) = trial.step_start.as_mut() {
                    start.rebase(&before_crystals, &trial.contents);
                    // The hydroxide in the crystals is not neutralised.
                    let gone = free_hydroxide - trial.free_hydroxide;
                    start.free_hydroxide = (start.free_hydroxide - gone).max(0.0);
                }
            }
            let mut crystals_unpriced = None;
            let crystals_j = crystals
                .iter()
                .map(
                    |out| match enthalpy::dissolution_enthalpy_kj(&out.solid.0) {
                        Some(kj) => out.moles.0 * kj * 1000.0,
                        None => {
                            crystals_unpriced = Some(enthalpy::Unpriced {
                                species: out.solid.0.clone(),
                                why: "has no reviewed enthalpy on this route",
                            });
                            0.0
                        }
                    },
                )
                .sum::<f64>()
                * trial.step_start.as_ref().map_or(1.0, |step| step.heat_kept);
            let mut boil_moved = false;
            let mut freeze_moved = false;
            let mut deferred_seed = None;
            let mut withhold = false;
            self.last_heat_unpriced = None;
            self.last_heat_paid_elsewhere = false;
            let priced_so_far = self.unpriced_bound_refused.is_none();
            let answer = if full_strict_thermal {
                self.solve_at_temperature(&mut trial)
            } else {
                (|| {
                    let seed = match self.first_pose_at_temperature(&trial) {
                        // Where the hydrate would bind all the water there is
                        // no solution to solve for. If the heat of forming it
                        // carries the vessel past its melting point, the
                        // solution without it is the answer.
                        Err(_)
                            if !hydrates_withheld
                                && standing_hydrates(&start).is_empty()
                                && offers_meltable_hydrate(&trial) =>
                        {
                            withhold = true;
                            return Err(canonical_closure_error(
                                AqueousReason::PassCap,
                                "solved again without the hydrate",
                            ));
                        }
                        answer => answer?,
                    };
                    if seed.pass.component_certificate == ComponentCertificate::ReservoirWithOpaque
                    {
                        // Only the new open-reservoir opaque class defers its
                        // physical reentries. Every other owner retains the
                        // original strict schedule, reusing this first pose.
                        trial = seed.trial.clone();
                        let provisional = (
                            seed.pass.events.clone(),
                            seed.pass.heat_quote_j,
                            false,
                            seed.pass.clock_co2_applied_mol,
                        );
                        deferred_seed = Some(seed);
                        Ok(provisional)
                    } else {
                        self.resume_first_pose(&mut trial, seed)
                    }
                })()
            };
            if withhold {
                hydrates_withheld = true;
                plain_passes = 0;
                bracket = (f64::NEG_INFINITY, f64::INFINITY);
                previous_guess = None;
                continue;
            }
            // What has no price can be absent or small enough to pass over in
            // one pose and too large in the next. One answer holds for the
            // whole step, so the step is solved again without its heat.
            if answer.is_err() && priced_so_far && self.unpriced_bound_refused.is_some() {
                guess = t0;
                bracket = (f64::NEG_INFINITY, f64::INFINITY);
                previous_guess = None;
                continue;
            }
            let (mut events, q_joules, mut physical_canonical_closed, mut clock_applied) = answer?;
            // Enthalpy, not temperature, is what survives a solve.
            //
            // Dissolved matter carries no heat capacity in this model — the
            // ions are all Cp 0 — so the vessel's Cp *drops* when a solute
            // speciates. Computing `t0 + q/cp` then quietly destroys the
            // sensible heat the pre-solve heat capacity was holding, and the
            // loss shows up as a broken Hess's law: hydrochloric acid into
            // a beaker already warmed by caustic soda ended 0.19 K below the
            // same two reagents added the other way round. The acid was
            // credited with a heat capacity while it was still a liquid, and
            // stripped of it the moment the solver called it chloride.
            //
            // Balancing enthalpy instead makes the relabelling free, which
            // is what it physically is. Working both orders through by hand,
            // each lands on T₀ + q/Cp(water): the mixing term that cools the
            // second beaker is exactly the term the enthalpy balance gives
            // back.
            //
            // And it is the INTEGRAL that has to balance, not the rectangle.
            // `Cp(start)·(t₀ − t_ref)` and `Cp(trial)·(t − t_ref)` read one
            // curve at two temperatures and then treat both as flat, and the
            // error that leaves depends on where the beaker was standing when
            // the reagent arrived — so it is a different error for each order
            // they arrive in, and Hess's law breaks again in the fifth
            // decimal. Acid-then-base passes through 25 °C and base-then-acid
            // through 35.7 °C, and the two rectangles landed 7.25e-5 K apart
            // on the same final solution. The area under each side's own
            // Cp(T) is a state function and puts them back together.
            // A vessel held at a bath temperature is held: only an adiabatic
            // one moves with the heat its own chemistry released, and letting
            // the fixed-point loop walk a thermostatted vessel away from t0
            // made the bath a suggestion.
            // Unknown-heat continuation is characterisation at the supplied
            // temperature, not an adiabatic prediction. Even a Cp/water basis
            // change must not reconstruct omitted endpoint heat indirectly.
            let mut heat_unpriced = self
                .last_heat_unpriced
                .clone()
                .or(crystals_unpriced.clone());
            let mut heat_paid_elsewhere = self.last_heat_paid_elsewhere;
            let mut next = aqueous_temperature_target(
                &start,
                &trial,
                q_joules + crystals_j,
                heat_unpriced.is_none(),
            );
            let mut next_volume = trial.headspace_volume();
            last_temperature_residual = (next - guess).abs();
            if free_to_boil && (guess > boil || next > kerotakis_core::states::WATER_BOILING_K) {
                let now = kerotakis_core::solve::vessel_transitions(&trial)
                    .0
                    .boiling_k;
                // The answer has to have been read at its own boiling point.
                if (guess.max(next).min(now) - solved_at).abs() > BOIL_SETTLED_K {
                    last_temperature_residual = last_temperature_residual.max(BOIL_SETTLED_K);
                    boil_moved = true;
                }
                boil = now;
            }
            if free_to_freeze && guess < icy {
                let now = freezes_at(&trial);
                if (guess.max(now) - solved_at).abs() > BOIL_SETTLED_K {
                    last_temperature_residual = last_temperature_residual.max(BOIL_SETTLED_K);
                    freeze_moved = true;
                }
                freeze = now;
            }
            let crystals_moved = crystal_limits.correct(&trial, &crystals);
            let provisional_thermal = deferred_seed.is_some();
            let mut converged = aqueous_thermal_pose_converged(
                &start,
                guess,
                next,
                volume_guess,
                next_volume,
                previous_guess.filter(|_| provisional_thermal == previous_was_provisional),
            ) && !boil_moved
                && !freeze_moved
                && !crystals_moved;
            let mut reset_thermal_history = false;
            if converged {
                if let Some(seed) = deferred_seed {
                    let (strict_events, strict_heat, strict_closed, strict_clock) =
                        self.resume_first_pose(&mut trial, seed)?;
                    if !strict_closed {
                        return Err(canonical_closure_error(
                            AqueousReason::StrictClosureMissing,
                            "deferred reservoir answer lacks strict physical closure",
                        ));
                    }
                    events = strict_events;
                    physical_canonical_closed = strict_closed;
                    clock_applied = strict_clock;
                    heat_unpriced = self
                        .last_heat_unpriced
                        .clone()
                        .or(crystals_unpriced.clone());
                    heat_paid_elsewhere = self.last_heat_paid_elsewhere;
                    next = aqueous_temperature_target(
                        &start,
                        &trial,
                        strict_heat + crystals_j,
                        heat_unpriced.is_none(),
                    );
                    next_volume = trial.headspace_volume();
                    last_temperature_residual = (next - guess).abs();
                    // A provisional two-cycle cannot witness the strict heat
                    // function. If final closure moves T or volume, continue
                    // permanently with the original full-strict thermal map.
                    converged = aqueous_thermal_pose_converged(
                        &start,
                        guess,
                        next,
                        volume_guess,
                        next_volume,
                        None,
                    );
                    if !converged {
                        // Another heat balance from here on, with a root of
                        // its own a few millikelvins off: what the first one
                        // learnt no longer encloses it. The strict balance
                        // gets its own passes, once.
                        if !full_strict_thermal {
                            passes = 0;
                        }
                        full_strict_thermal = true;
                        reset_thermal_history = true;
                    }
                }
            }
            // `trial` was solved at `guess`, so preserve that exact
            // temperature with its speciation.  `next` is the enthalpy-map
            // residual used only to decide convergence; storing it beside a
            // solution computed at `guess` was the original feed-order bug.
            events.extend(crystals.into_iter().map(|out| out.event(start.id)));
            settled = Some((
                trial,
                events,
                guess,
                physical_canonical_closed,
                clock_applied,
            ));
            settled_unpriced = heat_unpriced;
            settled_paid_elsewhere = heat_paid_elsewhere;
            previous_guess = if reset_thermal_history {
                None
            } else {
                Some(guess)
            };
            previous_was_provisional = provisional_thermal;
            let posed = guess;
            guess = next;
            // One hot first answer must not send the next pose out of the
            // databases' temperature range before that range's end is tried.
            let ceiling = kerotakis_core::solve::AQUEOUS_MODEL_CEILING_K;
            if !converged && !free_to_boil && posed < ceiling && next > ceiling {
                guess = ceiling;
            }
            let physical_volume_settled = aqueous_thermal_pose_converged(
                &start,
                posed,
                posed,
                volume_guess,
                next_volume,
                None,
            );
            volume_guess = next_volume;
            plain_passes += 1;
            if reset_thermal_history {
                plain_passes = 0;
                bracket = (f64::NEG_INFINITY, f64::INFINITY);
            } else if freeze_moved {
                // Read at another temperature than the vessel's. It bounds
                // the answer only from below, and from where it was read.
                if next > solved_at {
                    bracket.0 = bracket.0.max(solved_at);
                } else if posed >= freeze {
                    // It was liquid there after all: ask again, there.
                    guess = posed;
                }
            } else if next > posed {
                bracket.0 = bracket.0.max(posed);
            } else {
                bracket.1 = bracket.1.min(posed);
            }
            if bracket.0 >= bracket.1 {
                // The balance moved under the bracket: the limits of the
                // crystals are corrected as the passes go. Only what this
                // pass said still counts.
                bracket = if next > posed {
                    (posed, f64::INFINITY)
                } else {
                    (f64::NEG_INFINITY, posed)
                };
            }
            let (low, high) = bracket;
            if !converged
                && plain_passes >= PLAIN_THERMAL_PASSES
                && low.is_finite()
                && high.is_finite()
                && low < high
            {
                let narrow = high - low < HYDRATE_LIMIT_BRACKET_K;
                let at_hydrate_limit = !hydrates_withheld
                    && narrow
                    && derived::candidate_phases().iter().any(|phase| {
                        phase.waters > 0.0
                            && hydrate_melting_k(phase.species)
                                .is_some_and(|limit| low < limit && limit <= high)
                    });
                // Beside a standing crystal the jump sits where the databases'
                // constants melt it, near its melting point and seldom on it;
                // `settle_beside_hydrates` answers there. Far from it there
                // is no jump, only a steep slope, and halving gets there.
                let melting_beside = narrow
                    && standing_hydrates(&start).iter().any(|crystal| {
                        hydrate_melting_k(&crystal.species.0).is_none_or(|limit| {
                            low - DATABASE_MELTING_SPREAD_K < limit
                                && limit < high + DATABASE_MELTING_SPREAD_K
                        })
                    });
                if melting_beside {
                    break;
                }
                if high - low < THERMAL_FIXED_POINT_TOLERANCE_K
                    && last_temperature_residual < BRACKETED_RESIDUAL_K
                    && physical_volume_settled
                {
                    fixed_point_converged = true;
                    break;
                }
                if at_hydrate_limit {
                    hydrates_withheld = true;
                    plain_passes = 0;
                    bracket = (f64::NEG_INFINITY, f64::INFINITY);
                    previous_guess = None;
                    guess = low;
                } else {
                    guess = 0.5 * (low + high);
                }
            } else if !converged
                && low.is_finite()
                && high.is_finite()
                && !(low..=high).contains(&guess)
            {
                // Two passes have the root between them, so a step past
                // either is wasted, and beside crystals worse than that:
                // what it learns of their limits belongs to a temperature
                // the vessel never sees.
                guess = 0.5 * (low + high);
            }
            if converged {
                fixed_point_converged = true;
                break;
            }
        }

        if !fixed_point_converged {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::ThermalPassCap.phrase())),
                solver: self.name().to_string(),
                detail: format!(
                    "coupled aqueous temperature did not converge within {MAX_THERMAL_FIXED_POINT_PASSES} passes (last residual {:.6e} K)",
                    last_temperature_residual
                ),
            });
        }

        let Some((solved, mut events, t_final, physical_canonical_closed, clock_applied)) = settled
        else {
            let mut notes = unspeciated_acid_notes(&start);
            notes.extend(unspeciated_solute_notes(&start));
            notes.extend(component_charge_note);
            return Ok(notes);
        };
        *vessel = solved;
        // The final state, posed canonically, before the last word on it.
        if !physical_canonical_closed {
            match self.recharacterise_canonically(vessel, &mut events) {
                Ok(()) => {}
                Err(error) => {
                    *vessel = start;
                    return Err(error);
                }
            }
        }
        vessel.hydrates_withheld = false;
        vessel.crystal_limits = Default::default();
        book_excess_enthalpy(vessel);
        events.extend(unspeciated_acid_notes(vessel));
        events.extend(unspeciated_solute_notes(vessel));
        events.extend(component_charge_note);
        // A decline that lies wholly inside a change another solver of this
        // step already charged is not a missing heat: the refusal would
        // tell the reader the temperature stayed put while it visibly rose
        // by exactly that owner's heat. Temperature handling is unchanged.
        if let Some(unpriced) = settled_unpriced.filter(|_| {
            !settled_paid_elsewhere
                && matches!(vessel.thermal_mode, ThermalMode::Adiabatic)
                && kerotakis_core::aqueous_continuation::whole_step_heat_available(&start)
        }) {
            let partly_paid = vessel
                .step_start
                .as_ref()
                .is_some_and(|start| !start.heat_paid.is_empty());
            events.push(if partly_paid {
                unpriced_remainder_heat_note(vessel.id, &unpriced)
            } else {
                unpriced_heat_note(vessel.id, &unpriced)
            });
        }
        let ph_now = vessel.solution.as_ref().map(|s| s.ph);
        events.extend(milk_buffer_notes(vessel, ph_now));
        // Observability gates narration, never the physical state. Dropping
        // sub-0.01 K updates loses energy and makes pouring order matter.
        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
            vessel.temperature = Kelvin(t_final.max(0.0));
        }
        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && (t_final - t0).abs() > 0.01 {
            // From where the vessel actually started, not from the last
            // trial temperature the iteration happened to stop on.
            let from = Kelvin(t0);
            let to = Kelvin(t_final.max(0.0));
            vessel.temperature = to;
            events.push(Event::TemperatureChanged {
                vessel: vessel.id,
                from,
                to,
            });
        }
        // The last chemistry pass ran at the converged temperature guess,
        // while the assignment above records the final enthalpy-balanced
        // temperature. Keep the derived ideal-gas pressure—and the event
        // that reports it—on that same final state.
        vessel.refresh_pressure();
        if let Some(Event::HeadspaceEquilibrated {
            pressure,
            total_moles,
            ..
        }) = events
            .iter_mut()
            .rev()
            .find(|event| matches!(event, Event::HeadspaceEquilibrated { .. }))
        {
            *pressure = vessel.pressure;
            *total_moles = vessel.gas_moles();
        }
        if clock_applied != 0.0 {
            // The private candidate already spent this exact parcel. Native
            // reservoir crossings are separate, collected by the driver.
            events.push(if clock_applied > 0.0 {
                Event::GasAbsorbed {
                    vessel: vessel.id,
                    species: SpeciesId::new("CO2"),
                    moles: Moles(clock_applied),
                }
            } else {
                Event::GasEvolved {
                    vessel: vessel.id,
                    species: SpeciesId::new("CO2"),
                    moles: Moles(-clock_applied),
                }
            });
        }
        // The hydrogen sulfide parcel is spent only by the certified
        // canonical candidate, which zeroes its own pending field. Announce
        // exactly the typed input once; a parcel still pending was not
        // spent, and the whole step refuses rather than half-commit.
        let h2s_parcel = start.pending_h2s_transfer_mol;
        if h2s_parcel != 0.0 {
            if vessel.pending_h2s_transfer_mol != 0.0 {
                *vessel = start;
                return Err(canonical_closure_error(
                    AqueousReason::ClockParcelMismatch,
                    "hydrogen sulfide parcel was not spent by a certified answer",
                ));
            }
            events.push(Event::GasEvolved {
                vessel: vessel.id,
                species: SpeciesId::new("hydrogen_sulfide"),
                moles: Moles(-h2s_parcel),
            });
        }
        // Ammonia moved across the open surface by the film clock: same
        // contract, announced once, with its typed rate boundary.
        let nh3_parcel = start.pending_nh3_transfer_mol;
        if nh3_parcel.abs() > kerotakis_core::clock::CO2_TRANSFER_FLOOR_MOL {
            if vessel.pending_nh3_transfer_mol != 0.0 {
                *vessel = start;
                return Err(canonical_closure_error(
                    AqueousReason::ClockParcelMismatch,
                    "ammonia parcel was not spent by a certified answer",
                ));
            }
            events.push(Event::GasEvolved {
                vessel: vessel.id,
                species: SpeciesId::new("NH3"),
                moles: Moles(-nh3_parcel),
            });
            events.push(kerotakis_core::clock::ammonia_film_notice(vessel.id));
        }
        Ok(events)
    }
}

impl Equilibrator for PhreeqcEquilibrator {
    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn kerotakis_core::aqueous_continuation::TrustedAqueousReadback> {
        Some(self)
    }

    fn name(&self) -> &'static str {
        "phreeqc-aqueous"
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        // Above the ceiling the databases' temperature expressions have
        // ended and a solve is an extrapolated crash waiting to happen
        // (superheated water, curiosity th-022). The honesty pass names
        // the boundary when this gate declines.
        let inside_validity = vessel.temperature.0
            <= kerotakis_core::solve::AQUEOUS_MODEL_CEILING_K
            && kerotakis_core::nonaqueous::aqueous_model_admits(vessel);

        // "Has this solver anything to say about this vessel?" — and having
        // to say *no* is an answer, not a reason to stand down.
        //
        // `partition` declines a beaker of malic acid and water, because
        // nothing in it speciates: the acid dissolves on the neutral-solute
        // rung and the databases have no malate. Standing down there meant
        // the stack skipped this solver entirely, so the one place that
        // knows the acidity is missing never got to say so. The refusal is
        // the whole point of carrying the substance at all.
        inside_validity
            && (partition(vessel).is_some()
                || holds_unspeciated_acid(vessel)
                || holds_unspeciated_solute(vessel))
    }

    fn chemistry_applies(&self, vessel: &Vessel) -> bool {
        // Characterising water's own H+/OH- equilibrium is useful support
        // state for meters, but it is not an answer that anything in the
        // beaker reacted. Keep that distinction in the machine-readable
        // route: coverage must not call an unrelated experiment "computed"
        // merely because its setup included water.
        self.applies(vessel)
            && (has_solvent_only_basis(vessel)
                || partition(vessel).is_some_and(|problem| !problem.solvent_only)
                || holds_unspeciated_acid(vessel)
                || holds_unspeciated_solute(vessel))
    }

    /// Solve, and keep solving until the temperature stops moving.
    ///
    /// Solubility depends on temperature and dissolution changes the
    /// temperature, so the two have to be settled together. Solving once
    /// and then applying the heat produces a vessel whose stated
    /// composition and stated temperature describe *different* states:
    /// 60 g of KCl in 100 mL used to report 0.4777 mol dissolved beside a
    /// thermometer reading of 6.05 °C, when only ~0.40 mol will dissolve at
    /// 6 °C. Twenty per cent out, at saturation, which is exactly where a
    /// solubility lesson lives.
    ///
    /// The iteration is the physical statement T* = T₀ + q(T*)/c_p, and it
    /// contracts: an endothermic salt that cools the beaker dissolves less,
    /// which cools it less. Two or three passes settle it.
    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        // A crystal melted in its own water is past what the databases reach.
        if kerotakis_core::own_water::owns(vessel) {
            let mut events = Vec::new();
            kerotakis_core::own_water::settle(vessel, &mut events);
            if let Some(particles) = kerotakis_core::own_water::particles_per_kg(vessel) {
                let reason = strong_by_table(particles);
                // Once while it stays such a solution, not at every strength.
                let said = vessel.activity_range_refusal.as_ref();
                if said.is_none_or(|said| said.shape() != reason.shape()) {
                    events.push(Event::not_modeled(
                        vessel.id,
                        kerotakis_core::ops::NotModelledCause::ModelBoundary,
                        reason.clone(),
                    ));
                }
                vessel.activity_range_refusal = Some(reason);
            } else {
                vessel.activity_range_refusal = None;
            }
            return Ok(events);
        }
        // Nor is what such a crystal becomes when it loses water and acid.
        if let Some((particles, onset)) =
            kerotakis_core::acid_nitrates::beyond_the_databases(vessel)
        {
            let reason = acid_melt(particles, onset);
            let said = vessel.activity_range_refusal.replace(reason.clone());
            vessel.solution = None;
            let anew = said.is_none_or(|said| said.shape() != reason.shape());
            let boundary = kerotakis_core::ops::NotModelledCause::ModelBoundary;
            let event = anew.then(|| Event::not_modeled(vessel.id, boundary, reason));
            return Ok(event.into_iter().collect());
        }
        // Ice and the crystals of cold brines are not in the databases.
        if kerotakis_core::cold_brine::owns(vessel) {
            return Ok(kerotakis_core::cold_brine::settle(vessel));
        }
        let start = vessel.clone();
        let refused = match self.settle_with_crystals(vessel) {
            Err(refused) => refused,
            Ok(mut events) => {
                self.let_new_crystals_out(vessel, &mut events);
                kerotakis_core::solubility::tell_once(&mut events);
                return Ok(events);
            }
        };
        *vessel = start;
        if let Some(mut events) = slake_without_a_solution(vessel) {
            // What water is over settles over the hydroxide. A trace of it is
            // no solution, and the heat is about to drive it off.
            let slaked = vessel.clone();
            match self.settle_with_crystals(vessel) {
                Ok(settled) => events.extend(settled),
                Err(_) => *vessel = slaked,
            }
            return Ok(events);
        }
        dissolve_past_the_equations(vessel).ok_or(refused)
    }

    fn mix(
        &mut self,
        vessel: &mut Vessel,
        soln_a: &Vessel,
        frac_a: f64,
        soln_b: &Vessel,
        frac_b: f64,
    ) -> Option<Result<Vec<Event>, SolveError>> {
        // This optimization serializes dissolved totals and zero-inventory
        // precipitation candidates only. Supplied solids, retained gas and
        // typed interfaces need the ordinary target solve: MIX would otherwise
        // omit their matter and rebuild the target from an incomplete ledger.
        if [vessel as &Vessel, soln_a, soln_b].iter().any(|source| {
            source.contents.iter().any(|portion| {
                portion.moles.0 > 0.0 && matches!(portion.phase, Phase::Solid | Phase::Gas)
            }) || !source.surfaces.is_empty()
                || !source.exchanges.is_empty()
                || !source.solid_solutions.is_empty()
                || source.pending_co2_transfer_mol != 0.0
                || !source.pending_co2_transfer_mol.is_finite()
                || source.pending_h2s_transfer_mol != 0.0
                || source.pending_nh3_transfer_mol != 0.0
        }) {
            return None;
        }
        // Native MIX has its own whole-step thermal bookkeeping. An active
        // unknown-heat continuation must use the ordinary guarded readback.
        if !kerotakis_core::aqueous_continuation::whole_step_heat_available(vessel) {
            return None;
        }
        // Neither source nor target may bypass the ordinary analytical
        // component/basis reporting boundary through the MIX optimization.
        if [vessel as &Vessel, soln_a, soln_b].iter().any(|source| {
            has_solvent_only_basis(source) || analytical_charge_note(source).is_some()
        }) {
            return None;
        }
        // Both source vessels must be solvable aqueous problems.
        let problem_a = partition(soln_a)?;
        let problem_b = partition(soln_b)?;
        // Let the ordinary mixed-vessel equilibrium path handle these. It
        // has a zero-engine fast path when the result is still solvent-only,
        // while a real solute in the other source still receives a complete
        // aqueous solve. Native MIX would turn every pour of plain water into
        // an expensive engine call for no additional information.
        if problem_a.solvent_only || problem_b.solvent_only {
            return None;
        }

        // Route both to the same database; refuse if they disagree.
        let needs_extended_a = problem_a
            .elements
            .iter()
            .any(|e| !derived::index_for("wateq4f").has_element(e) || e == "P");
        let needs_extended_b = problem_b
            .elements
            .iter()
            .any(|e| !derived::index_for("wateq4f").has_element(e) || e == "P");
        let db_tag = if needs_extended_a || needs_extended_b {
            "minteq.v4"
        } else {
            "wateq4f"
        };

        // Merged elements for readback.
        let mut merged_elements: Vec<String> = Vec::new();
        for el in problem_a.elements.iter().chain(problem_b.elements.iter()) {
            if !merged_elements.contains(el) {
                merged_elements.push(el.clone());
            }
        }

        // Separate sources can each use wateq4f while their combination
        // needs metal-ligand complexes (silver ammines and every other
        // family in `ligand_routing`). Leave that new ligand problem to the
        // ordinary target solve, which owns capability routing/provenance
        // and the typed refusal when no route defines the family.
        if crate::ligand_routing::select(&merged_elements).blocks(db_tag) {
            return None;
        }

        // Candidate phases for the mixed solution, reconciled with the
        // routed database by the same `posed_phase` the direct path uses in
        // `setup_problem`. Keeping only the names the database defines
        // *natively* was the A4 divergence: polymorph translation and
        // reviewed foreign-phase injection are chemistry the direct path
        // applies, and a beaker reached by combining two solutions could
        // not grow a precipitate the same beaker reached directly grew.
        // The posed name is carried into `merged_problem` below, because it
        // is also the selected-output column the readback asks for.
        //
        // The union of the two lists is not the mixture's list, either.
        // `partition` derives candidates from one vessel's element set, so a
        // solid whose elements only meet on mixing — Halite, from an iron
        // *chloride* poured into a *sodium* hydroxide — is proposed by
        // neither source and could not form on the MIX solve, while the
        // direct path poses it. The merged set goes through the same
        // derivation rather than through a union of two answers to a
        // different question.
        let merged_phases: Vec<(String, f64, f64)> = {
            let mut candidates: Vec<(String, f64, f64)> = Vec::new();
            for (name, _, si) in problem_a.phases.iter().chain(problem_b.phases.iter()) {
                if !candidates.iter().any(|(listed, ..)| listed == name) {
                    candidates.push((name.clone(), 0.0, *si));
                }
            }
            append_candidate_phases(vessel, &merged_elements, &mut candidates);
            let mut phases: Vec<(String, f64, f64)> = Vec::new();
            for (name, _, si) in &candidates {
                let Some(posed) = posed_phase(name, db_tag) else {
                    continue;
                };
                if !phases.iter().any(|(candidate, ..)| candidate == posed) {
                    phases.push((posed.to_string(), 0.0, *si));
                }
            }
            phases
        };

        // The merged Problem describes the beaker the MIX makes: the element
        // set and candidate phases the input poses, and the totals the
        // readback reconciles against. It is built before the input because
        // the input is built *from* it — the pin block and the
        // per-oxidation-state `-totals` split are both statements about the
        // mixture, not about either source solution.
        let merged_problem = Problem {
            kgw: problem_a.kgw * frac_a + problem_b.kgw * frac_b,
            solvent_only: false,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            totals: {
                let mut t: Vec<(String, f64)> = Vec::new();
                for (el, moles) in &problem_a.totals {
                    if let Some(entry) = t.iter_mut().find(|(e, _)| e == el) {
                        entry.1 += moles * frac_a;
                    } else {
                        t.push((el.clone(), moles * frac_a));
                    }
                }
                for (el, moles) in &problem_b.totals {
                    if let Some(entry) = t.iter_mut().find(|(e, _)| e == el) {
                        entry.1 += moles * frac_b;
                    } else {
                        t.push((el.clone(), moles * frac_b));
                    }
                }
                t
            },
            phases: merged_phases,
            gases: Vec::new(),
            external_gases: Vec::new(),
            surfaces: Vec::new(),
            exchanges: Vec::new(),
            solid_solutions: Vec::new(),
            elements: merged_elements,
        };

        // Native MIX does not run the closed electron-budget root. Let the
        // ordinary equilibrium owner compute coupled redox from the already
        // merged inventory; accepting MIX here would choose a different
        // electron reservoir merely because the user poured two solutions.
        if redox_coupling(&merged_problem, db_tag).is_some() {
            return None;
        }

        let input = build_mix_input(
            soln_a,
            &problem_a,
            soln_b,
            &problem_b,
            frac_a,
            frac_b,
            db_tag,
            &merged_problem,
            phase_input_precision(vessel),
        );

        if env_dump_input_all() {
            eprintln!("--- PHREEQC MIX input ---\n{input}---");
        }

        // `Bench` treats a failed MIX as advisory and silently re-solves the
        // target through the direct path, so an abandoned MIX is invisible
        // except in the engine calls it costs. Say why, when asked.
        let abandoned = |e: SolveError| -> Option<Result<Vec<Event>, SolveError>> {
            if env_dump_input() {
                eprintln!("--- PHREEQC MIX abandoned: {e} ---\n{input}---");
            }
            Some(Err(e))
        };

        let out = match self.run_raw(db_tag, &input) {
            Ok(out) => out,
            Err(e) => return abandoned(e),
        };

        let speciation = match numerical_species_distribution(&out.report, &out.selected) {
            Ok(speciation) => speciation,
            Err(error) => return abandoned(error),
        };
        let cached = Rc::new(CachedSolve {
            pe_determined: !out.pe_undetermined,
            pe_authority: PeAuthority::Unwitnessed,
            rows: out.selected,
            speciation,
            saturation: parse_saturation_indices(&out.report),
            redox_adjusted: out.report.contains("Adjusted to redox equilibrium"),
        });

        let value = |column: &str| -> Option<f64> {
            let idx = cached.rows.first()?.iter().position(|h| h == column)?;
            cached.rows.last()?.get(idx)?.parse().ok()
        };

        let readback = self.readback_raw_values(&merged_problem, db_tag, &cached.rows, &value);
        let (
            solvent_kgw_out,
            mut new_surfaces,
            new_exchanges,
            new_solid_solutions,
            mut new_ions,
            unnameable,
            protonation,
        ) = match readback {
            Ok(v) => v,
            Err(e) => return abandoned(e),
        };

        if unnameable.iter().any(|(_, n)| *n > 1e-10) {
            return abandoned(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::ReadbackUnrepresented.phrase())),
                solver: "phreeqc-inventory".into(),
                detail: format!("cannot commit unrepresented elemental states: {unnameable:?}"),
            });
        }

        let balance = Self::apply_balance_corrections(
            vessel,
            &merged_problem,
            &cached.rows,
            &mut new_ions,
            &mut new_surfaces,
            &new_exchanges,
            &new_solid_solutions,
            &value,
            ComponentCertificate::Uncertified,
            false,
        );
        let (new_phases, new_gases, ph, mu, gas_components_certified) = match balance {
            Ok(v) => v,
            Err(e) => return abandoned(e),
        };
        if gas_components_certified {
            if let Err(error) = certify_projected_protonation(&new_ions, &protonation) {
                return abandoned(error);
            }
        }

        let (mut events, contents) = Self::rebuild_contents_and_events(
            vessel,
            &merged_problem,
            &[],
            solvent_kgw_out,
            &new_ions,
            &new_phases,
            &new_gases,
            &new_solid_solutions,
            &protonation,
        );

        let before_inventory = vessel.clone();
        vessel.contents = contents;
        vessel.surfaces = new_surfaces;
        vessel.exchanges = new_exchanges;
        vessel.solid_solutions = new_solid_solutions;
        let reservoirs: Vec<&str> = merged_problem
            .external_gases
            .iter()
            .filter(|g| matches!(g.kind, ExternalGasKind::Reservoir))
            .map(|g| g.species.as_str())
            .collect();
        if let Err(error) = crate::inventory::complete_basis(
            &before_inventory,
            vessel,
            &events,
            &reservoirs,
            crate::inventory::ClockCo2Boundary::none(before_inventory.id),
        ) {
            *vessel = before_inventory;
            return abandoned(error);
        }
        if gas_components_certified {
            if let Err(error) = crate::inventory::certify_gas_aware_inventory(
                &before_inventory,
                vessel,
                &events,
                &reservoirs,
                crate::inventory::ClockCo2Boundary::none(vessel.id),
            ) {
                *vessel = before_inventory;
                return abandoned(error);
            }
        }
        if let Err(error) =
            refresh_measured_coordinates(vessel, &cached.rows, &cached.speciation, solvent_kgw_out)
        {
            *vessel = before_inventory;
            return abandoned(error);
        }
        // The next balance starts from this distribution, so all of it does.
        vessel.bound_heat_j = Some(enthalpy::bound_heat_j(
            &cached.speciation,
            solvent_kgw_out,
            db_tag,
        ));
        vessel.refresh_pressure();

        events.extend(reference_complex_boundary(vessel, &cached.speciation));
        events.extend(silver_ammine_inventory_boundary(vessel, &cached.speciation));
        // Composed BEFORE the record it goes into, because a reader has
        // to be told about it and the telling is an event.
        //
        // A MIX writes a provenance of its own — a different dataset is
        // reachable here than the one either source used, and the ROUTING
        // is `MIX: two solved solutions combined by fraction`, which is
        // not a sentence any other path composes. Until now it went into
        // `vessel.solution` and stopped there: the drawer reads
        // `event.provenance`, no event carried this one, and a beaker
        // filled by pouring two others held provenance nobody could see.
        // Ruled in by the owner on 2026-09-18, after #653 scoped it out.
        let provenance = Provenance::new(
            "PHREEQC (IPhreeqc, USGS)",
            dataset_phrase(db_tag),
            derived::index_for(db_tag).activity_model.phrase(),
            dataset_sources(db_tag),
            Phrase::bare(
                "routing.mix-by-fraction",
                "MIX: two solved solutions combined by fraction",
            ),
        );
        // After the events that say what the pour DID, and before the
        // characterisation: the reader is told what happened, then where
        // the numbers for it came from.
        announce_routing(vessel, &provenance, &mut events);
        let (ph, beyond) = Self::reading_in_range(
            vessel,
            db_tag,
            &merged_problem.elements,
            &value,
            &cached.saturation,
            ph,
        );
        vessel.solution = Some(SolutionInfo {
            solvent_activity: None,
            scope: Default::default(),
            solvent_kg: value("mass_H2O"),
            particle_molality: value("particle_molality"),
            // MIX itself does not solve the lab's electron-budget root.
            pe: None,
            redox: redox_distribution(&merged_problem, db_tag, &value),
            ph,
            ionic_strength: mu,
            species: cached.speciation.clone(),
            provenance: Some(provenance),
        });

        if vessel.activity_range_refusal.is_none() {
            events.push(Event::SolutionCharacterized {
                vessel: vessel.id,
                ph,
                ionic_strength: mu,
            });
            events.extend(beyond);
        }

        Some(Ok(events))
    }
}

#[cfg(test)]
use engine::comparison_problem;

#[cfg(test)]
#[path = "aqueous_tests.rs"]
mod inline_tests;
