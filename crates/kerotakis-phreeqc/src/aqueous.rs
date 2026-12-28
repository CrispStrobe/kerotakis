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

/// Moles of free hydroxide, from PHREEQC's own species distribution.
///
/// `None` speciation means no solve has characterised this vessel yet, and
/// a beaker nobody has solved holds no measured hydroxide — which is the
/// right answer for the step that first adds an alkali, because the base
/// is then still a portion and is priced as one.
fn free_hydroxide_moles(species: Option<&[SpeciesDetail]>, water_kg: f64) -> f64 {
    measured_species_moles(species, "OH-", water_kg)
}

/// Moles of one species, from PHREEQC's own distribution. Absent means the
/// engine did not report it, which for `H+` or `OH-` means negligible.
fn measured_species_moles(species: Option<&[SpeciesDetail]>, name: &str, water_kg: f64) -> f64 {
    species
        .unwrap_or(&[])
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.molality * water_kg)
        .unwrap_or(0.0)
}

/// Say which dataset answers this beaker — once, at the moment it becomes
/// true, and not again while it holds.
///
/// **The rule is #653's and this is the only implementation of it.** That
/// PR built fire-on-change for the direct solve
/// ([`PhreeqcEquilibrator::finalize_solution_info`]) and tested it; the
/// owner's 2026-09-18 ruling extends it to the two paths that were writing
/// a `Provenance` into the vessel and announcing nothing — MIX, and
/// solvent-only characterisation. A vessel filled either way held
/// provenance in its state that no reader could ever reach, because the
/// drawer reads `event.provenance` and no event carried it.
///
/// The comparison is [`Provenance::source_key`] — the engine, the dataset,
/// the model, and the SHAPE of the routing recipe, with every measurement
/// taken out of it. A number moving inside a reason is not a new reason:
/// the concentrated-brine route carries the molality in its own sentence
/// and that moves with every spoonful of salt.
///
/// It is compared against [`Vessel::aqueous_routing_said`] — what this
/// vessel has been TOLD — and not against `solution.provenance`, which is
/// the current source and which a later solver in the stack nests its own
/// clause into. That field moves for reasons a reader was never told
/// about; this one is the record of the telling.
///
/// **Why the state lives on the vessel.** The thermal fixed point solves a
/// CLONE of the vessel up to eight times per step and keeps only the last
/// one's events. Memory held in the solver would announce on the first
/// pass and be silent on the pass whose events actually survive.
fn announce_routing(vessel: &mut Vessel, provenance: &Provenance, events: &mut Vec<Event>) {
    let said = provenance.source_key();
    if vessel.aqueous_routing_said.as_deref() == Some(said.as_str()) {
        return;
    }
    vessel.aqueous_routing_said = Some(said);
    events.push(Event::SolutionRouted {
        vessel: vessel.id,
        provenance: provenance.clone(),
    });
}

/// What to call the dataset a solve ran on — the file NAME in a slot, and
/// the clauses around it as the part a catalogue translates.
///
/// Not simply `{tag}.dat`, because minteq.v4 is not run as vendored: this
/// lab adds one reviewed lactate definition to it (see
/// `databases::minteq_v4`). Reporting the bare filename would name a
/// database we are not running, in the field whose entire job is to let a
/// reader trace where a number came from.
///
/// **And that is exactly why this is a recipe and not a string.** What it
/// used to build was one sentence — *wateq4f.dat plus USBM IC 9429
/// reference-temperature complexes, with the reviewed Sander HBr
/// gas-uptake slice* — in which the first token is a FILE NAME that no
/// language translates and everything after it is English that every
/// language must. A German reader met the whole of it in English.
///
/// Two levels, and the nesting is what keeps the German honest: the
/// Sander clause is said ONCE, in one catalogue row, and wraps whatever
/// the base was. A flat row per dataset would have asked a translator for
/// the same clause three times and let the three drift.
///
/// `{file}` carries the file through both levels, which is how
/// [`Provenance::dataset_file`] gets the name back out of the sentence
/// without cutting the sentence up.
fn dataset_phrase(db_tag: &str) -> Phrase {
    let base = match db_tag {
        "minteq.v4" => Slot::phrase(Phrase::new(
            "provenance.dataset.plus-lactate-and-reference-complexes",
            "{file} plus reviewed lactate and USBM IC 9429 reference-temperature complexes",
            vec![(
                Provenance::DATASET_FILE_SLOT.to_string(),
                Slot::text("minteq.v4.dat"),
            )],
        )),
        "wateq4f" => Slot::phrase(Phrase::new(
            "provenance.dataset.plus-reference-complexes",
            "{file} plus USBM IC 9429 reference-temperature complexes",
            vec![(
                Provenance::DATASET_FILE_SLOT.to_string(),
                Slot::text("wateq4f.dat"),
            )],
        )),
        // A dataset run exactly as vendored is a NAME and nothing else, so
        // it goes straight into the wrapper's slot as text.
        other => Slot::text(format!("{other}.dat")),
    };
    Phrase::new(
        "provenance.dataset.with-gas-uptake-slice",
        "{file}, with the reviewed Sander HBr gas-uptake slice",
        vec![(Provenance::DATASET_FILE_SLOT.to_string(), base)],
    )
}

/// The typed caveat for an activity-route pose above its row's validity
/// ceiling (see [`crate::activity_routes::ActivityRoute::max_ionic_strength`]).
fn activity_route_ceiling_caveat(
    routing: Phrase,
    route: &crate::activity_routes::ActivityRoute,
    estimated: f64,
) -> Phrase {
    Phrase::new(
        "routing.activity-route-above-validity-ceiling",
        "{routing}. The estimated ionic strength (~{ionic_strength} mol/kgw, from the input totals) is above about {ceiling} mol/kgw, beyond which {dataset}'s activity model is an extrapolation rather than a validated prediction",
        vec![
            ("routing".to_string(), Slot::phrase(routing)),
            (
                "ionic_strength".to_string(),
                Slot::number(format!("{estimated:.1}")),
            ),
            (
                "ceiling".to_string(),
                Slot::number(format!("{:.1}", route.max_ionic_strength)),
            ),
            ("dataset".to_string(), Slot::text(format!("{}.dat", route.db))),
        ],
    )
}

/// Why the ion-interaction model answers a strong solution.
fn concentrated_routing(problem: &Problem, potential_molality: f64, temperature_k: f64) -> Phrase {
    // A measured quantity, not a word: German writes
    // ~16,0 mol/kgw and the separator is the reader's.
    let molality = Slot::number(format!("{potential_molality:.1}"));
    if crate::activity_range::holds_an_unmeasured_trace(
        &activity_route_totals(problem, temperature_k),
        problem.kgw,
    ) {
        Phrase::new(
                    "routing.concentrated-with-unmeasured-trace",
                    "chosen because the solution is concentrated (~{molality} mol/kgw), where the ion-interaction model is the valid one; a small part of what is dissolved has no measured interaction coefficients, so its own acid strength is approximate here",
                    vec![("molality".to_string(), molality)],
                )
    } else {
        Phrase::new(
                    "routing.concentrated-ion-interaction",
                    "chosen because the solution is concentrated (~{molality} mol/kgw), where the ion-interaction model is the valid one",
                    vec![("molality".to_string(), molality)],
                )
    }
}

/// Whether a forced replay may land on `tag`: the three reviewed primary
/// routes (`wateq4f`, `minteq.v4`, `pitzer`), or a database selected by a
/// reviewed [`crate::activity_routes`] row — and in every case only when the
/// native fingerprint of its exact bytes is available, so a replay binds
/// the same database the original pose used. Unknown names stay refused.
fn replay_route_reviewed(tag: &str) -> bool {
    (matches!(tag, "pitzer" | "wateq4f" | "minteq.v4")
        || crate::activity_routes::route_for_db(tag).is_some())
        && crate::native_namespace::fingerprint(tag).is_ok()
}

/// A replay transition between two different reviewed routes.
fn replay_transition_reviewed(from: &str, to: &str) -> bool {
    from != to && replay_route_reviewed(from) && replay_route_reviewed(to)
}

/// Whether a forced replay's measured ionic strength is inside the routed
/// model's domain. wateq4f and minteq.v4: 0..=1 mol/kgw. Pitzer and the
/// activity-route databases: any finite non-negative value — above an
/// activity route's validity ceiling the pose is kept and carries the
/// `routing.activity-route-above-validity-ceiling` caveat instead.
fn replay_answer_in_domain(tag: &str, measured: Option<f64>) -> bool {
    if !replay_route_reviewed(tag) {
        return false;
    }
    match tag {
        "wateq4f" | "minteq.v4" => {
            measured.is_some_and(|mu| mu.is_finite() && (0.0..=1.0).contains(&mu))
        }
        _ => measured.is_some_and(|mu| mu.is_finite() && mu >= 0.0),
    }
}

fn dataset_sources(db_tag: &str) -> Vec<String> {
    let mut sources: Vec<_> = derived::index_for(db_tag)
        .citations
        .iter()
        .take(3)
        .cloned()
        .collect();
    if matches!(db_tag, "wateq4f" | "minteq.v4") {
        sources.push(crate::complexation::SOURCE_ID.into());
    }
    if db_tag == "minteq.v4" {
        sources.push(crate::aqueous_gases::sulfur_dioxide::SOURCE_ID.into());
    }
    sources.push(crate::aqueous_gases::SOURCE_ID.into());
    sources
}

fn reference_complex_boundary(vessel: &Vessel, distribution: &[SpeciesDetail]) -> Option<Event> {
    let thiocyanate = distribution
        .iter()
        .any(|s| s.molality > TRACE && (s.name.contains("Thiocyanate") || s.name.contains("SCN")));
    let complexes = distribution
        .iter()
        .any(|s| s.molality > TRACE && crate::complexation::uses_reference_complexes(&s.name));
    if !complexes && !thiocyanate {
        return None;
    }
    // Each caveat is a WHOLE sentence with its own key, and the space
    // between two of them is `look.sentence-join` rather than a
    // `push_str` — which is what the `.trim()` below used to be
    // apologising for. Three shapes fall out of two booleans, and a
    // language that joins sentences differently gets all three right from
    // one catalogue row.
    let temperature_note = if crate::complexation::temperature_covered(vessel.temperature.0) {
        Phrase::bare(
            "not-modeled.at-the-reference-temperature",
            "The solution is at the tabulated reference temperature.",
        )
    } else {
        Phrase::bare(
            "not-modeled.away-from-the-reference-temperature",
            "At this vessel temperature these are reference-temperature approximations, not validated temperature-dependent constants.",
        )
    };
    let complex_note = complexes.then(|| {
        Phrase::new(
            "not-modeled.usbm-reference-complexes",
            "Iron–thiocyanate speciation uses public-domain USBM IC 9429 constants and copper–ammonia speciation those of the NBS tables; both hold at 25 °C and zero ionic strength, with the selected database's activity corrections. {temperature} Rate laws and complex spectra are not supplied by this data slice, and the heat of forming these complexes is not charged; reaction heat and colour are incomplete where those contributions matter.",
            vec![("temperature".to_string(), Slot::phrase(temperature_note))],
        )
    });
    let thiocyanate_note = thiocyanate.then(|| {
        Phrase::bare(
            "not-modeled.thiocyanate-slice",
            "Thiocyanate is treated as a conserved SCN- ligand. HNCS protonation, ligand redox, and binding to metals other than Fe(III) are not covered by this slice; in particular it is not an exhaustive strong-acid thiocyanate model. KSCN is an aqueous analytical equivalent, not a solid dissolution model.",
        )
    });
    let reason = match (complex_note, thiocyanate_note) {
        (Some(complex), Some(scn)) => sentence_pair(complex, scn),
        (Some(only), None) | (None, Some(only)) => only,
        // Unreachable: the guard above returned on neither.
        (None, None) => return None,
    };
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        reason,
    ))
}

/// Native equilibrium includes bound ammonia, while the canonical NH3/NH4
/// portions still partition total reduced nitrogen using only free-ion weights.
///
/// Silver keeps its original key. Every other ammine complex the routed
/// databases define (enumerated in `ligand_routing`) carries the same
/// ledger limitation and receives the generic metal-ammine note.
fn silver_ammine_inventory_boundary(vessel: &Vessel, distribution: &[SpeciesDetail]) -> Vec<Event> {
    let mut events = Vec::new();
    let other_ammine = distribution.iter().any(|species| {
        species.molality > 0.0
            && !matches!(species.name.as_str(), "AgNH3+" | "Ag(NH3)2+")
            && crate::ligand_routing::is_ammine_complex(&species.name)
    });
    if other_ammine {
        events.push(Event::not_modeled(
            vessel.id,
            kerotakis_core::ops::NotModelledCause::ModelBoundary,
            Phrase::bare(
                "not-modeled.metal-ammine-ligand-inventory",
                "Metal-ammonia equilibrium complexes and free ligand are represented in the solution speciation. The canonical NH3/NH4 portions remain analytical total-nitrogen carriers, including complex-bound ammonia; they are not measured free NH3 amounts. Their use for downstream ammonia volatilisation or curated reaction availability is not yet reconciled with bound ligand. This limitation does not withdraw the reported equilibrium complex distribution",
            ),
        ));
    }
    if !distribution.iter().any(|species| {
        species.molality > 0.0 && matches!(species.name.as_str(), "AgNH3+" | "Ag(NH3)2+")
    }) {
        return events;
    }
    events.push(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::bare(
            "not-modeled.silver-ammine-ligand-inventory",
            "Silver-ammonia equilibrium complexes and free ligand are represented in the solution speciation. The canonical NH3/NH4 portions remain analytical total-nitrogen carriers, including complex-bound ammonia; they are not measured free NH3 amounts. Their use for downstream ammonia volatilisation or curated reaction availability is not yet reconciled with bound ligand. This limitation does not withdraw the reported equilibrium complex distribution",
        ),
    ));
    events
}

fn reactive_gas_boundary(vessel: &Vessel, problem: &Problem) -> Option<Event> {
    if !problem.gases.iter().any(|(_, species, _)| species == "HBr")
        && !problem
            .external_gases
            .iter()
            .any(|gas| gas.species == "HBr")
    {
        return None;
    }
    let temperature = if crate::aqueous_gases::temperature_covered(vessel.temperature.0) {
        Phrase::bare(
            "not-modeled.hbr-at-the-reference-temperature",
            "This state is at the 25 °C reference temperature.",
        )
    } else {
        Phrase::bare(
            "not-modeled.hbr-away-from-the-reference-temperature",
            "Away from 25 °C this uses a local constant-enthalpy van't Hoff approximation, not a validated broad-temperature correlation.",
        )
    };
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::new(
            "not-modeled.hbr-gas-uptake",
            "HBr gas uptake uses the dissociative Henry constant from the CC-BY Sander compilation, converted from concentration to the dilute molal standard state. The reaction enthalpy is derived from its local temperature slope and solvent-density correction, not an independent calorimetric measurement. {temperature} Gas transfer is an equilibrium boundary, not a time-dependent absorption model.",
            vec![("temperature".to_string(), Slot::phrase(temperature))],
        ),
    ))
}

/// The typed learner note for the SO2(g) slice, the analogue of
/// [`reactive_gas_boundary`]'s HBr note: emitted whenever the native solve
/// coupled SO2(g) to a finite owned headspace (`derived::
/// FINITE_EQUILIBRIUM_GASES`; `aqueous_gases::sulfur_dioxide`). Only the
/// minteq.v4 route defines the phase, and an open vessel never poses it,
/// so `problem.gases` holding it is exactly the coupled case.
fn sulfur_dioxide_headspace_boundary(vessel: &Vessel, problem: &Problem) -> Option<Event> {
    if !problem.gases.iter().any(|(phase, ..)| phase == "SO2(g)") {
        return None;
    }
    // Same constant-enthalpy van't Hoff convention as the HBr slice, so
    // the two temperature clauses are shared rather than re-worded.
    let temperature = if crate::aqueous_gases::temperature_covered(vessel.temperature.0) {
        Phrase::bare(
            "not-modeled.hbr-at-the-reference-temperature",
            "This state is at the 25 °C reference temperature.",
        )
    } else {
        Phrase::bare(
            "not-modeled.hbr-away-from-the-reference-temperature",
            "Away from 25 °C this uses a local constant-enthalpy van't Hoff approximation, not a validated broad-temperature correlation.",
        )
    };
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::new(
            "not-modeled.so2-finite-headspace",
            "Sulfur dioxide in this sealed headspace is equilibrated with the solution using the Goldberg and Parker (1985) NBS values for its solubility and first dissociation. The solve speciates dissolved sulfur(IV) without turning it into sulfate or sulfide; those redox reactions are handled separately. {temperature} Gas transfer is an equilibrium boundary, not a time-dependent absorption model, and an open vessel keeps its dissolved sulfur dioxide rather than losing it to the air.",
            vec![("temperature".to_string(), Slot::phrase(temperature))],
        ),
    ))
}

fn redox_distribution(
    problem: &Problem,
    db_tag: &str,
    value: &dyn Fn(&str) -> Option<f64>,
) -> Vec<kerotakis_core::RedoxState> {
    // The redox split, read back from the per-valence totals asked for
    // in `build_input`. A state at zero is kept out: "0 mol of Mn(VII)"
    // is true and is not what anyone means by a distribution.
    let mut redox: Vec<kerotakis_core::RedoxState> = Vec::new();
    for column in valence_totals(problem, db_tag) {
        let Some(moles) = value(&column) else {
            continue;
        };
        // A state that would render as "0%" is noise, not a
        // distribution: reporting "100% Fe(II), 0% Fe(III)" tells the
        // reader less than "all iron as Fe(II)" does.
        if moles <= 1e-12 {
            continue;
        }
        let Some((element, rest)) = column.split_once('(') else {
            continue;
        };
        let Ok(oxidation) = rest.trim_end_matches(')').parse::<i32>() else {
            continue;
        };
        redox.push(kerotakis_core::RedoxState {
            element: element.to_string(),
            oxidation,
            molality: moles,
        });
    }
    pin_uncoupled_fast_redox(
        &problem.totals,
        redox_coupling(problem, db_tag).is_some(),
        &mut redox,
    );
    add_units_of_their_own(problem, value, &mut redox);
    redox.sort_by(|a, b| {
        a.element
            .cmp(&b.element)
            .then(b.molality.total_cmp(&a.molality))
    });
    redox
}

/// Some ions are units of their own to the database: thiosulfate is not
/// counted under sulfur, nor iodate under iodine. Beside another state of the
/// same element they belong in its split, or sulfate next to twenty times as
/// much thiosulfate reads "all sulfur as S(VI)".
fn add_units_of_their_own(
    problem: &Problem,
    value: &dyn Fn(&str) -> Option<f64>,
    redox: &mut Vec<kerotakis_core::RedoxState>,
) {
    for (unit, moles) in &problem.totals {
        let Some((element, atoms, oxidation)) = oxyanion_unit(unit) else {
            continue;
        };
        if !redox.iter().any(|state| state.element == element) {
            continue;
        }
        let solvent_kg = value("mass_H2O").unwrap_or(problem.kgw);
        let molality = value(unit).unwrap_or(moles / solvent_kg) * atoms;
        if molality > 1e-12 {
            redox.push(kerotakis_core::RedoxState {
                element,
                oxidation,
                molality,
            });
        }
    }
}

/// The element of a unit made of one element and oxygen, its atoms per ion and
/// its (mean) oxidation state, from the ion's formula and charge.
fn oxyanion_unit(unit: &str) -> Option<(String, f64, i32)> {
    let ion = derived::booking_ion(unit)?;
    let formula = kerotakis_core::stoich::parse_formula(species::lookup_key(ion)?.formula).ok()?;
    let oxygens = formula.counts.get("O").copied()?;
    let mut others = formula.counts.iter().filter(|(atom, _)| *atom != "O");
    let (element, atoms) = others.next()?;
    let base = unit.split('(').next().unwrap_or(unit);
    if others.next().is_some() || base == element {
        return None;
    }
    let oxidation = (formula.charge + 2.0 * oxygens) / atoms;
    (oxidation.fract() == 0.0).then(|| (element.clone(), *atoms, oxidation as i32))
}

/// The reported split must be the split the vessel is booked in. With no
/// redox partner, a `FAST_REDOX` element goes back to the inventory in the
/// oxidation states it was added in (see the readback), while PHREEQC still
/// redistributes it against pe. Reporting the solver's split there said
/// "all Cr as Cr(III)" over an inventory of 136 µmol hydrogen chromate
/// (C1 dichromate-and-peroxide, 2026-11-27): both cannot be true, and the
/// inventory is what the bench owns. So the element's dissolved molality is
/// kept and re-split in the posed proportions. A bare, untagged input
/// (no stated state) leaves the solver's split alone.
fn pin_uncoupled_fast_redox(
    totals: &[(String, f64)],
    coupled: bool,
    redox: &mut Vec<kerotakis_core::RedoxState>,
) {
    if coupled {
        return;
    }
    for base in FAST_REDOX {
        let molality: f64 = redox
            .iter()
            .filter(|state| state.element == *base)
            .map(|state| state.molality)
            .sum();
        if molality <= 0.0 {
            continue;
        }
        let mut posed: Vec<(i32, f64)> = Vec::new();
        let mut untagged = false;
        for (key, moles) in totals {
            if *moles <= 0.0 {
                continue;
            }
            let Some((element, rest)) = key.split_once('(') else {
                if key == base {
                    untagged = true;
                }
                continue;
            };
            if element != *base {
                continue;
            }
            match rest.trim_end_matches(')').parse::<i32>() {
                Ok(oxidation) => match posed.iter_mut().find(|(o, _)| *o == oxidation) {
                    Some((_, n)) => *n += moles,
                    None => posed.push((oxidation, *moles)),
                },
                Err(_) => untagged = true,
            }
        }
        let posed_total: f64 = posed.iter().map(|(_, n)| n).sum();
        if untagged || posed_total <= 0.0 {
            continue;
        }
        redox.retain(|state| state.element != *base);
        for (oxidation, n) in posed {
            redox.push(kerotakis_core::RedoxState {
                element: base.to_string(),
                oxidation,
                molality: molality * n / posed_total,
            });
        }
    }
}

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

use cache::*;
pub use cache::{CacheData, CacheEntry, PathOutcome, PathResult};
use closure::*;
use crystal::*;
pub(crate) use input::parse_species_distribution;
#[cfg(any(test, feature = "engine"))]
pub(crate) use input::REDEFINED_INSTANCES;
use input::*;
pub use input::{fast_redox_elements, posable_fast_redox_states, respeciation_safe_partners};
use partition::*;
use projection::*;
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

    /// Install an outside solver. See [`SolveOutput`].
    pub fn set_hook(&mut self, hook: SolveHook) {
        self.hook = Some(hook);
    }

    /// Run one input and hand back the engine's two outputs.
    ///
    /// The single place the linked engine and an attached outside one are
    /// told apart, so everything above this — routing, the redox
    /// bisection, the caching — is written once and behaves identically in
    /// a terminal and in a browser tab.
    /// The instance an input runs on: one that redefines species gets the
    /// instance of exactly those redefinitions — see the field docs.
    #[cfg(feature = "engine")]
    fn engine_for(&mut self, db_tag: &str, input: &str) -> Result<&mut Phreeqc, SolveError> {
        let definitions = species_redefinitions(input);
        if !definitions.is_empty() {
            let key = (db_tag.to_string(), definitions);
            let entry = match self.redefined.iter().position(|(held, _)| *held == key) {
                Some(index) => self.redefined.remove(index),
                None => {
                    let engine =
                        load_native_database(db_tag).map_err(|e| SolveError::NotConverged {
                            reason: Some(Box::new(
                                AqueousReason::PinnedInstanceLoadFailed.phrase(),
                            )),
                            solver: "phreeqc-aqueous".to_string(),
                            detail: format!("could not load a pinned engine instance: {e}"),
                        })?;
                    if self.redefined.len() >= REDEFINED_INSTANCES {
                        self.redefined.remove(0);
                    }
                    (key, engine)
                }
            };
            self.redefined.push(entry);
            Ok(&mut self.redefined.last_mut().expect("just pushed").1)
        } else if db_tag == "sit" {
            if self.sit.is_none() {
                self.sit =
                    Some(
                        load_native_database("sit").map_err(|e| SolveError::NotConverged {
                            reason: Some(Box::new(
                                AqueousReason::ComponentNamespaceUnavailable.phrase(),
                            )),
                            solver: "phreeqc-aqueous".to_string(),
                            detail: format!("could not load the sit.dat engine instance: {e}"),
                        })?,
                    );
            }
            Ok(self.sit.as_mut().expect("just created"))
        } else {
            Ok(match db_tag {
                "minteq.v4" => &mut self.organic,
                "pitzer" => &mut self.brine,
                _ => &mut self.inorganic,
            })
        }
    }

    pub(crate) fn run_raw(&mut self, db_tag: &str, input: &str) -> Result<SolveOutput, SolveError> {
        self.engine_calls += 1;
        let namespace = crate::native_namespace::database(db_tag).map_err(|detail| {
            SolveError::NotConverged {
                reason: Some(Box::new(
                    AqueousReason::ComponentNamespaceUnavailable.phrase(),
                )),
                solver: "phreeqc-component-isolation".into(),
                detail,
            }
        })?;
        let native_input = crate::native_namespace::input(namespace, input);
        #[cfg(feature = "engine")]
        {
            let engine = self.engine_for(db_tag, input)?;
            engine
                .run(RESET_NUMBERED_REACTANTS)
                .map_err(|e| SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::ReusedEngineResetFailed.phrase())),
                    solver: "phreeqc-aqueous".to_string(),
                    detail: format!("could not reset reused IPhreeqc state: {e}"),
                })?;
            let mut outcome = engine.run(&native_input);
            // `pH 7 charge` makes pH the charge-balancing unknown; 7 is only
            // Newton's starting estimate. A strongly hydrolysing salt (Na2S:
            // S2-/HS- at pH ~12.5) can leave that start outside the basin of
            // convergence for the initial solution. The answer is still set
            // by charge balance, so on that specific refusal retry the same
            // question from alkaline and then acidic starting estimates.
            // Converged inputs never reach this, so nothing else moves.
            let initial_refused = outcome.as_ref().is_err_and(|first| {
                first
                    .to_string()
                    .contains("Model failed to converge for initial solution")
            });
            if initial_refused && input.contains(INITIAL_PH_ESTIMATE_LINE) {
                for start in ALTERNATE_INITIAL_PH_LINES {
                    let retry = crate::native_namespace::input(
                        namespace,
                        &input.replacen(INITIAL_PH_ESTIMATE_LINE, start, 1),
                    );
                    engine
                        .run(RESET_NUMBERED_REACTANTS)
                        .map_err(|e| SolveError::NotConverged {
                            reason: Some(Box::new(AqueousReason::ReusedEngineResetFailed.phrase())),
                            solver: "phreeqc-aqueous".to_string(),
                            detail: format!("could not reset reused IPhreeqc state: {e}"),
                        })?;
                    if engine.run(&retry).is_ok() {
                        outcome = Ok(());
                        break;
                    }
                }
            }
            // Still refused: the same question in smaller Newton steps. The
            // equations and the convergence tolerance stay as they are, so an
            // answer found this way is the answer, only reached slower. In a
            // new instance, because failed attempts leave their guesses
            // behind and those can spoil the next one.
            if initial_refused && outcome.is_err() {
                let slower = load_native_database(db_tag).and_then(|mut fresh| {
                    fresh.run(SMALL_NEWTON_STEPS)?;
                    fresh.run(&native_input)?;
                    Ok(fresh)
                });
                if let Ok(fresh) = slower {
                    return Ok(SolveOutput {
                        pe_undetermined: false,
                        selected: crate::native_namespace::selected(
                            namespace,
                            fresh.selected_output(),
                        ),
                        report: crate::native_namespace::report(namespace, &fresh.output_string()),
                    });
                }
            }
            outcome.map_err(|e| {
                // The input is the whole question; when the engine refuses
                // it, being able to see it is the difference between a
                // diagnosis and a guess.
                if env_dump_input() {
                    eprintln!("--- PHREEQC input that failed ---\n{native_input}---");
                }
                SolveError::NotConverged {
                    reason: None,
                    solver: "phreeqc-aqueous".to_string(),
                    detail: e.to_string(),
                }
            })?;
            Ok(SolveOutput {
                pe_undetermined: false,
                selected: crate::native_namespace::selected(namespace, engine.selected_output()),
                report: crate::native_namespace::report(namespace, &engine.output_string()),
            })
        }
        #[cfg(not(feature = "engine"))]
        {
            let Some(hook) = self.hook.as_mut() else {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::CacheMiss.phrase())),
                    solver: "phreeqc-aqueous (cache-only build)".to_string(),
                    detail: "this state is not in the shipped results and there is no solver here to compute it".to_string(),
                });
            };
            let mut output = hook(db_tag, &native_input).map_err(|e| SolveError::NotConverged {
                reason: None,
                solver: "phreeqc-aqueous (external engine)".to_string(),
                detail: e,
            })?;
            output.selected = crate::native_namespace::selected(namespace, output.selected);
            output.report = crate::native_namespace::report(namespace, &output.report);
            Ok(output)
        }
    }

    /// Solve the vessel with its redox elements *coupled*: find the
    /// electron activity at which the electrons that went in are the
    /// electrons that come out.
    ///
    /// Naming an oxidation state pins that element in its own mass balance,
    /// so an oxidant and a reductant entered that way never react. Removing
    /// the tags lets them react but leaves pe undetermined — and pe is
    /// exactly what the electron budget fixes. Σ(oxidation × moles) rises
    /// monotonically with pe, so this is a bisection, and it is the same
    /// move `equilibrate_hp` makes when it bisects temperature to conserve
    /// enthalpy.
    fn solve_coupled(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        coupling: &RedoxCoupling,
    ) -> Result<SolveOutput, SolveError> {
        // pe outside roughly −12..22 is past the stability field of water
        // at any pH, so nothing chemical lives there.
        // Bracketed by the stability field of water rather than by
        // arithmetic convenience. Above about pe 17 water itself is being
        // oxidised and chloride goes with it, which is where the solver
        // starts refusing — and a bracket that reaches into that region
        // lets a run of failures march the search into it.
        const FULL: (f64, f64) = (-10.0, WATER_OXIDATION_PE_CEILING);
        // The tolerance the balance is finally judged by.
        let residual_tol = 1e-9_f64.max(ELECTRON_BALANCE_SHARE * coupling.scale);
        // The precision a bracketed root is located to, which is a
        // different thing. Stopping the moment the verdict tolerance was
        // met (OPT-7) returned a root anywhere inside it, at a point that
        // depended on the search path — and the warm start moves the path
        // on every pass of the thermal fixed point. Iron(II) titrated with
        // permanganate in 1 mL steps then failed "coupled aqueous
        // temperature did not converge within 64 passes" at 17 mL: each
        // pass accepted an electron balance off by up to 1.4e-6 mol (1e-4
        // of the inventory), the reaction heat that carries moved T by
        // ~1e-4 K from pass to pass, and the 1e-6 K thermal tolerance could
        // never be met — no oscillation, just an inner solve far coarser
        // than the outer one it feeds. The same slack was also booked: the
        // next step's electron target was the previous answer's sum, so the
        // ledger drifted by the residual every addition. A root is
        // therefore located until the residual is negligible beside the
        // inventory (false position makes that a few evaluations), and the
        // verdict is still judged by `residual_tol`.
        let root_tol = 1e-15_f64.max(1e-11 * coupling.scale);
        // Above the water ceiling only when an oxidant the bench holds
        // kinetically inert toward water is what is in excess (see
        // `WATER_INERT_OXIDANTS`); otherwise the bracket is the
        // stability field of water, as before.
        let top = coupling
            .water_inert_ceiling
            .filter(|_| {
                // A gas may stand by if it takes no electrons here: carbon
                // dioxide from the room, not oxygen, whose reaction the
                // search above the ceiling holds.
                let inert = |phase: &str| !matches!(phase, "O2(g)" | "H2(g)");
                problem.gases.iter().all(|(phase, ..)| inert(phase))
                    && problem.external_gases.iter().all(|gas| inert(&gas.phase))
                    && !problem
                        .phases
                        .iter()
                        .any(|(name, ..)| name == ATMOSPHERIC_OXYGEN)
            })
            .unwrap_or(FULL.1);
        // Warm start (OPT-7): across the temperature fixed point's
        // iterations the pe root barely moves, so a narrow window around
        // the last *bracketed* answer usually contains it. The narrow pass
        // must prove itself by the same two standards as any other — root
        // seen from both sides, residual paid — and anything less falls
        // back to the full bracket, so refusals and undetermined-pe
        // verdicts are only ever pronounced on the full-bracket evidence
        // they were designed for.
        let search = match self.warm_pe.filter(|pe| pe - 0.75 < top) {
            Some(pe) => {
                let warm = self.bisect_pe(
                    vessel,
                    problem,
                    db_tag,
                    coupling,
                    (pe - 0.75).max(FULL.0),
                    (pe + 0.75).min(top),
                    root_tol,
                )?;
                let warm_residual = warm
                    .last_sum
                    .map_or(f64::INFINITY, |s| (s - coupling.target).abs());
                if warm.saw_below
                    && warm.saw_above
                    && !warm.unpoised
                    && warm_residual <= residual_tol
                {
                    warm
                } else {
                    self.bisect_pe(vessel, problem, db_tag, coupling, FULL.0, FULL.1, root_tol)?
                }
            }
            None => self.bisect_pe(vessel, problem, db_tag, coupling, FULL.0, FULL.1, root_tol)?,
        };
        // The balance's root lies above the water ceiling: every trial
        // found too few electrons on the oxidant side even at pe 17, which
        // is what an oxidant left over after the reductant ran out looks
        // like. Where that oxidant is kinetically inert toward water, its
        // excess stays oxidised and the root is a real, higher potential —
        // the purple of permanganate past the end point of a titration.
        // The search continues above the ceiling with water's own
        // oxidation held out of the solve (`build_input_at`).
        // Not where the balance is met already: with every element in its
        // highest or lowest state (chromate beside manganese(II)) nothing is
        // left over, and up there the search only made permanganate.
        let met = search.last_sum.is_some_and(|sum| {
            (sum - coupling.target).abs() <= ELECTRON_BALANCE_MET * coupling.scale
        });
        let search = if top > FULL.1 && search.saw_below && !search.saw_above && !met {
            let above = self.bisect_pe(vessel, problem, db_tag, coupling, FULL.1, top, root_tol)?;
            // Electrons a coupled element carries into a solid (iron(III)
            // hydroxide once an acid-starved flask's pH climbs) are part of
            // the balance (`solid_oxidation_delta`), so an above-ceiling root
            // is taken on the same books as any other.
            if above.best.is_some() {
                PeSearch {
                    saw_below: true,
                    ..above
                }
            } else {
                search
            }
        } else {
            search
        };
        let PeSearch {
            best,
            last_sum,
            saw_below,
            saw_above,
            unpoised,
            mid,
        } = search;
        // A narrowed bracket is not a struck balance. When the root lies
        // outside the water-stability window the interval simply collapses
        // onto an edge, and the last trial — an ordinary-looking
        // distribution — was being returned as though it were the answer.
        //
        // Excess oxidant is what does this. 0.0015 mol of permanganate
        // against 0.005 mol of iron(II) needs 0.0075 mol of electrons and
        // the iron can supply 0.005; the missing 0.0025 mol would have to
        // come from oxidising the water itself. (Chloride would go too, but
        // it is not what decides this: the same beaker made up with sulfuric
        // acid instead of hydrochloric is refused with an identical 2.500e-3
        // residual.) PHREEQC will do exactly
        // that, but the bench does not carry the oxygen it makes, so the
        // books came out 12% short while the beaker reported every last
        // manganese as Mn(II) — a colourless answer to the one titration
        // whose entire point is that the excess stays purple.
        //
        // Refusing here is the honest move and it costs nothing: the stack
        // carries on past a solver that declines, and the vessel is
        // reported as unmodelled rather than as solved.
        let residual = last_sum.map_or(f64::INFINITY, |sum| (sum - coupling.target).abs());
        if residual > residual_tol {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(if last_sum.is_some() {
                    AqueousReason::RedoxBalanceOutsideWater.phrase()
                } else {
                    AqueousReason::RedoxReadbackUnavailable.phrase()
                })),
                solver: "phreeqc-aqueous (redox)".to_string(),
                detail: format!(
                    "no electron activity in the stability field of water balances this \
                     beaker: {residual:.3e} mol of electron-equivalents are \
                     unaccounted for out of {:.3e}. An oxidant in excess of what \
                     the reductants can supply has to take its remaining electrons \
                     from the solvent itself, which this bench does not model",
                    coupling.scale,
                ),
            });
        }
        // The balance can be struck without pe being pinned by it.
        //
        // At exact equivalence both couple members are spent, so the sum is
        // flat in pe and approaches the target asymptotically instead of
        // crossing it: 1.699941e-2, 1.699992e-2, 1.699999e-2 against a
        // target of 1.7e-2, never once on the other side. The root is at
        // infinite pe — the last trace of iron(II) is only consumed in the
        // limit — so the search marches to the top of the bracket and the
        // residual there is a passing 1e-8.
        //
        // Reporting that as "pe 17.00 (+1.006 V)" would be publishing the
        // bracket ceiling as a measurement, which is the same fault the
        // residual check was added to remove, wearing a convergence as a
        // disguise. The distribution is right and is kept; the potential is
        // withheld, because at equivalence a redox potential genuinely is
        // undefined — that steepness is why the endpoint is detectable at
        // all.
        let rc = best.ok_or_else(|| SolveError::NotConverged {
            reason: Some(Box::new(AqueousReason::RedoxSearchDidNotConverge.phrase())),
            solver: "phreeqc-aqueous (redox)".to_string(),
            detail: "the electron balance did not converge".to_string(),
        })?;
        let mut out = Rc::unwrap_or_clone(rc);
        out.pe_undetermined = unpoised || !(saw_below && saw_above);
        if !out.pe_undetermined {
            // Only a genuinely bracketed root seeds the next warm start; an
            // asymptotic equivalence point has no pe worth starting from.
            self.warm_pe = Some(mid);
        }
        Ok(out)
    }

    /// One bisection pass of the electron-balance search over `[lo, hi]`.
    ///
    /// Returns what it saw and leaves the judging — was the balance
    /// struck, was the root bracketed — to `solve_coupled`, so the warm
    /// and full brackets are held to identical standards.
    #[allow(clippy::too_many_arguments)]
    fn bisect_pe(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        coupling: &RedoxCoupling,
        mut lo: f64,
        mut hi: f64,
        residual_tol: f64,
    ) -> Result<PeSearch, SolveError> {
        let mut best: Option<Rc<SolveOutput>> = None;
        let mut last_sum: Option<f64> = None;
        // Whether the residual was ever seen on both sides of zero. A
        // bisection that only ever approaches from one side never bracketed
        // a root: it walked to an edge, and the edge is not a measurement.
        let (mut saw_below, mut saw_above) = (false, false);
        let mut mid = 0.5 * (lo + hi);
        let mut interior_probe: u32 = 1;
        // Residuals (sum − target) at `lo` and `hi`, once a trial has been
        // seen there, for false position; and which side moved last, for
        // the Illinois weighting that stops one stale end from pinning it.
        let (mut r_lo, mut r_hi): (Option<f64>, Option<f64>) = (None, None);
        let mut last_side: Option<bool> = None;
        let mut unpoised = false;
        // Failed evaluations have no residual sign. Keep the valid bounds
        // unchanged and try dyadic interior points: midpoint, quarters,
        // eighths, sixteenths. Both sides of a numerical hole are explored.
        // Reset to the midpoint after each successful bound update. The
        // total evaluation budget and per-interval probe budget are bounded.
        for _ in 0..68 {
            let level = 31 - interior_probe.leading_zeros();
            let denominator = 1_u32 << (level + 1);
            let numerator = 2 * (interior_probe - (1_u32 << level)) + 1;
            let mut trial_pe = lo + (hi - lo) * numerator as f64 / denominator as f64;
            // Once the root is bracketed, the electron sum is a smooth
            // monotone function of pe and false position homes in on it in
            // a handful of evaluations where halving needs dozens. A
            // proposal hugging either end falls back to the midpoint, and
            // a failed evaluation always does (`interior_probe`).
            if let (1, Some(a), Some(b)) = (interior_probe, r_lo, r_hi) {
                if a < 0.0 && b > 0.0 {
                    let proposal = lo + (hi - lo) * (-a / (b - a));
                    let margin = 1e-3 * (hi - lo);
                    if proposal.is_finite() && proposal > lo + margin && proposal < hi - margin {
                        trial_pe = proposal;
                    }
                }
            }
            let input = build_input_at(vessel, problem, db_tag, Some((trial_pe, coupling)));
            let Ok(out) = self.run_trial(db_tag, &input) else {
                if interior_probe == 15 {
                    break;
                }
                interior_probe += 1;
                continue;
            };
            // The totals are per kg of the *solved* water (`mass_H2O`), which
            // the reaction itself changes: permanganate reduction makes
            // water and a precipitating hydroxide takes it, so converting
            // them with the input water mass mixes two bases in one sum.
            let solved_kgw = solved_water_kg(&out.selected).unwrap_or(problem.kgw);
            let Some(sum) =
                oxidation_sum(&out.selected, &coupling.columns, solved_kgw).and_then(|dissolved| {
                    solid_oxidation_delta(&out.selected, &problem.phases, &coupling.columns)
                        .map(|solid| dissolved + solid)
                })
            else {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::RedoxTotalsMissing.phrase())),
                    solver: "phreeqc-aqueous (redox)".to_string(),
                    detail: "the coupled run reported no oxidation-state totals".to_string(),
                });
            };
            mid = trial_pe;
            interior_probe = 1;
            if env_redox() {
                eprintln!("  pe={mid:.3} sum={sum:.6e} target={:.6e}", coupling.target);
            }
            // Where everything is already in its highest (or lowest) state, the
            // balance is met by a moderate pe and flat beyond it: its exact root
            // is at infinity, or set by traces. Chasing it ran to the ceiling,
            // where the engine makes oxygen by the mole per kilogram and no two
            // passes agree. Such a balance is met, and has no pe of its own.
            let off = (sum - coupling.target).abs();
            let steady =
                last_sum.is_some_and(|before| (sum - before).abs() <= 1e-9 * coupling.scale);
            unpoised = !holds_a_couple(&out.selected, &coupling.columns)
                && (off <= ELECTRON_BALANCE_MET * coupling.scale
                    || (steady && off <= ELECTRON_BALANCE_SHARE * coupling.scale));
            last_sum = Some(sum);
            best = Some(out);
            let residual = sum - coupling.target;
            let below = residual < 0.0;
            if below {
                saw_below = true;
                lo = mid;
                r_lo = Some(residual);
                if last_side == Some(true) {
                    r_hi = r_hi.map(|r| 0.5 * r);
                }
            } else {
                saw_above = true;
                hi = mid;
                r_hi = Some(residual);
                if last_side == Some(false) {
                    r_lo = r_lo.map(|r| 0.5 * r);
                }
            }
            last_side = Some(below);
            // Residual break: `residual_tol` is the root precision the
            // caller asked for (`solve_coupled`'s `root_tol`), much finer
            // than the tolerance the balance is judged by, so the answer
            // does not depend on where the search happened to start.
            if (sum - coupling.target).abs() <= residual_tol {
                break;
            }
            if unpoised {
                break;
            }
            if hi - lo < 1e-9 {
                break;
            }
        }
        Ok(PeSearch {
            best,
            last_sum,
            saw_below,
            saw_above,
            unpoised,
            mid,
        })
    }

    /// Whether this equilibrator can compute a state nobody pre-computed.
    pub fn can_solve(&self) -> bool {
        cfg!(feature = "engine") || self.hook.is_some()
    }
}

impl PhreeqcEquilibrator {
    #[cfg(feature = "engine")]
    pub fn new() -> Result<Self, PhreeqcError> {
        // Crystallisation on cooling is charged at the same dissolution
        // enthalpy this stack's heat balance uses (#867 `solid_route`).
        crate::enthalpy::register_crystallisation_pricer();
        let mut inorganic = load_native_database("wateq4f")?;
        let mut organic = load_native_database("minteq.v4")?;
        let mut brine = load_native_database("pitzer")?;
        // Asked once, of each dataset, rather than written down by us. A
        // dataset that declines to answer simply contributes no
        // neutralisation heat, which is the state the bench was in before.
        let mut neutralisation = std::collections::HashMap::new();
        for (tag, engine) in [
            ("wateq4f", &mut inorganic),
            ("minteq.v4", &mut organic),
            ("pitzer", &mut brine),
        ] {
            if let Some(dh) = neutralisation_enthalpy(engine) {
                neutralisation.insert(tag.to_string(), dh);
            }
        }
        Ok(PhreeqcEquilibrator {
            inorganic,
            organic,
            brine,
            redefined: Vec::new(),
            sit: None,
            cache: std::collections::HashMap::new(),
            cache_hits: 0,
            trial_cache: std::collections::HashMap::new(),
            trial_cache_hits: 0,
            solvent_activity_engine_calls: 0,
            solvent_activity_cache_hits: 0,
            warm_pe: None,
            engine_calls: 0,
            hook: None,
            neutralisation,
            last_heat_unpriced: None,
            last_heat_paid_elsewhere: false,
            unpriced_bound_refused: None,
        })
    }

    /// A cache-only equilibrator: no engine, answers come from shipped
    /// results. This is the wasm/mobile path where a C++ library cannot be
    /// linked — and the honest failure mode is a stated cache miss, never a
    /// guess.
    #[cfg(not(feature = "engine"))]
    pub fn new() -> Result<Self, PhreeqcError> {
        // Crystallisation on cooling is charged at the same dissolution
        // enthalpy this stack's heat balance uses (#867 `solid_route`).
        crate::enthalpy::register_crystallisation_pricer();
        Ok(PhreeqcEquilibrator {
            cache: std::collections::HashMap::new(),
            cache_hits: 0,
            trial_cache: std::collections::HashMap::new(),
            trial_cache_hits: 0,
            solvent_activity_engine_calls: 0,
            solvent_activity_cache_hits: 0,
            warm_pe: None,
            engine_calls: 0,
            hook: None,
            neutralisation: std::collections::HashMap::new(),
            last_heat_unpriced: None,
            last_heat_paid_elsewhere: false,
            unpriced_bound_refused: None,
        })
    }

    /// Cache hits so far (content-addressed on the canonical PHREEQC input,
    /// which is a deterministic function of the vessel state).
    pub fn cache_hits(&self) -> usize {
        self.cache_hits
    }

    /// Raw engine invocations since construction. This is OPT-7's
    /// measurement: a coupled equilibration used to cost up to ~272 of
    /// these; the trial cache, the warm-started bracket and the residual
    /// break exist to shrink this number, and a test holds the budget.
    pub fn engine_calls(&self) -> usize {
        self.engine_calls
    }

    /// Bisection trials answered from the trial cache instead of the
    /// engine.
    pub fn trial_cache_hits(&self) -> usize {
        self.trial_cache_hits
    }

    /// Solvent-activity second opinions that reached the engine, and ones
    /// answered from the content-addressed cache.
    ///
    /// The pair is the measurement, not the first number alone. The lean
    /// problem this feature poses drops everything about a vessel that does
    /// not change its solution's composition, so two steps that differ only
    /// in how much undissolved solid is at the bottom ask the same solvent
    /// question and the second is free — and the ratio here is how anyone
    /// checks that claim instead of believing it.
    pub fn solvent_activity_solves(&self) -> (usize, usize) {
        (
            self.solvent_activity_engine_calls,
            self.solvent_activity_cache_hits,
        )
    }

    /// One bisection trial, answered from the trial cache when the exact
    /// same question was asked before. Only the coupled search comes
    /// through here: its trials are the repetitive traffic. The main
    /// content-addressed cache stays where it is — it caches *parsed*
    /// results one level up.
    fn run_trial(&mut self, db_tag: &str, input: &str) -> Result<Rc<SolveOutput>, SolveError> {
        let key = (db_tag.to_string(), input.to_string());
        if let Some(hit) = self.trial_cache.get(&key) {
            self.trial_cache_hits += 1;
            return Ok(Rc::clone(hit));
        }
        let out = Rc::new(self.run_raw(db_tag, input)?);
        if self.trial_cache.len() >= 2048 {
            self.trial_cache.clear();
        }
        self.trial_cache.insert(key, Rc::clone(&out));
        Ok(out)
    }

    /// Export the cache for shipping (PLAN.md: pre-warmed cache — every
    /// vessel state reachable in the curated lessons computed at build time,
    /// so guided content never waits for a solver, on any device).
    pub fn export_cache(&self) -> CacheData {
        let mut neutralisation_kj_per_mol: Vec<_> = self
            .neutralisation
            .iter()
            .map(|(database, enthalpy)| (database.clone(), *enthalpy))
            .collect();
        neutralisation_kj_per_mol.sort_by(|a, b| a.0.cmp(&b.0));
        CacheData {
            entries: self
                .cache
                .iter()
                .map(|(k, c)| CacheEntry {
                    key: k.clone(),
                    rows: c.rows.clone(),
                    species: c.speciation.clone(),
                    saturation: c.saturation.clone(),
                    redox_adjusted: c.redox_adjusted,
                    pe_undetermined: !c.pe_determined,
                    pe_authority: c.pe_authority,
                })
                .collect(),
            neutralisation_kj_per_mol,
        }
    }

    /// Load a pre-warmed cache. Entries already present are kept.
    pub fn import_cache(&mut self, data: CacheData) -> usize {
        let before = self.cache.len();
        for mut e in data.entries {
            // A serialized witness must agree with the old endpoint bit.
            // An absent witness is valid old JSON, but never proves pe.
            if (matches!(
                e.pe_authority,
                PeAuthority::CoupledRoot | PeAuthority::OpenOxygen
            ) && e.pe_undetermined)
                || (e.pe_authority == PeAuthority::CoupledUnpinned && !e.pe_undetermined)
            {
                continue;
            }
            // New canonical inputs demand numerical water activity on import
            // too. Legacy keys remain distinct and cannot answer these inputs.
            let numerical = e.key.lines().any(|line| line.trim() == "-activities H2O")
                || e.rows
                    .first()
                    .is_some_and(|header| header.iter().any(|name| name == "la_H2O"));
            if numerical && apply_numerical_water_activity(&mut e.species, &e.rows).is_err() {
                continue;
            }
            let census = e
                .key
                .lines()
                .any(|line| line.trim() == "-headings particle_molality")
                || e.rows
                    .first()
                    .is_some_and(|header| header.iter().any(|name| name == "particle_molality"));
            if census && numerical_particle_molality(&e.rows).is_err() {
                continue;
            }
            self.cache.entry(e.key).or_insert_with(|| {
                Rc::new(CachedSolve {
                    rows: e.rows,
                    speciation: e.species,
                    saturation: e.saturation,
                    redox_adjusted: e.redox_adjusted,
                    pe_determined: !e.pe_undetermined,
                    pe_authority: e.pe_authority,
                })
            });
        }
        for (database, enthalpy) in data.neutralisation_kj_per_mol {
            self.neutralisation.entry(database).or_insert(enthalpy);
        }
        self.cache.len() - before
    }

    /// How many results are cached.
    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    #[cfg(feature = "engine")]
    /// Answer the same question from **every** dataset that can express it,
    /// so the paths can be compared rather than one being asserted
    /// (PLAN.md: offer different paths, be open about where each came from).
    ///
    /// Datasets that lack an element or a phase the problem needs are
    /// reported as such rather than silently skipped — a dataset declining
    /// to answer is itself information.
    pub fn compare_paths(&mut self, vessel: &Vessel) -> Vec<PathResult> {
        let Some(problem) = partition(vessel) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for db_tag in derived::DB_TAGS {
            let idx = derived::index_for(db_tag);
            let missing: Vec<String> = problem
                .elements
                .iter()
                .filter(|el| !idx.has_element(el))
                .cloned()
                .collect();
            if !missing.is_empty() {
                out.push(PathResult::new(
                    db_tag,
                    idx.activity_model,
                    PathOutcome::CannotExpress {
                        missing_elements: missing,
                    },
                ));
                continue;
            }
            let scoped = match comparison_problem(&problem, db_tag) {
                Ok(scoped) => scoped,
                Err(missing_phases) => {
                    out.push(PathResult::new(
                        db_tag,
                        idx.activity_model,
                        PathOutcome::CannotExpressPhases { missing_phases },
                    ));
                    continue;
                }
            };
            let input = build_input(vessel, &scoped, db_tag);
            let engine = match self.engine_for(db_tag, &input) {
                Ok(engine) => engine,
                Err(e) => {
                    out.push(PathResult::new(
                        db_tag,
                        idx.activity_model,
                        PathOutcome::Failed {
                            detail: e.to_string(),
                        },
                    ));
                    continue;
                }
            };
            let outcome = match engine
                .run(RESET_NUMBERED_REACTANTS)
                .and_then(|()| engine.run(&input))
            {
                Err(e) => PathOutcome::Failed {
                    detail: e.to_string(),
                },
                Ok(()) => {
                    let rows = engine.selected_output();
                    let value = |col: &str| -> Option<f64> {
                        let i = rows.first()?.iter().position(|h| h == col)?;
                        rows.last()?.get(i)?.parse().ok()
                    };
                    match (value("pH"), value("mu")) {
                        (Some(ph), Some(mu)) => PathOutcome::Solved {
                            ph,
                            ionic_strength: mu,
                            phases: scoped
                                .phases
                                .iter()
                                .filter_map(|(name, ..)| value(name).map(|m| (name.clone(), m)))
                                .collect(),
                        },
                        _ => PathOutcome::Failed {
                            detail: "expected columns missing from the result".to_string(),
                        },
                    }
                }
            };
            out.push(PathResult::new(db_tag, idx.activity_model, outcome));
        }
        out
    }
}

/// A comparison may omit unavailable zero-inventory precipitation candidates.
/// Positive supplied solids must use the same reviewed phase admission as the
/// direct solver, or the dataset must decline to compare this inventory.
#[cfg(any(feature = "engine", test))]
fn comparison_problem(problem: &Problem, db_tag: &str) -> Result<Problem, Vec<String>> {
    let mut scoped = problem.clone();
    scoped.phases.clear();
    let mut missing = Vec::new();
    // Preserve the direct solver's native-only domain for coupled redox and
    // typed surfaces. Comparison must not introduce an untracked solid pool.
    let native_only = redox_coupling_totals(&phase_inclusive_totals(problem), db_tag).is_some()
        || !problem.surfaces.is_empty();
    for (name, moles, si) in &problem.phases {
        let admitted = if native_only {
            derived::index_for(db_tag)
                .has_phase(name)
                .then_some(name.as_str())
        } else {
            posed_phase(name, db_tag)
        };
        if let Some(posed) = admitted {
            scoped.phases.push((posed.to_string(), *moles, *si));
        } else if *moles > 0.0 {
            missing.push(name.clone());
        }
    }
    if missing.is_empty() {
        Ok(scoped)
    } else {
        missing.sort();
        missing.dedup();
        Err(missing)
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
/// database without starting the native solver.
///
/// `phreeqc.dat` defines `H2O = OH- + H+` with the six-coefficient
/// temperature expression below. In a solvent-only problem electroneutrality
/// gives equal proton and hydroxide activities, so pH is exactly half pKw in
/// this ideal-dilute limit. A full engine call cannot add another degree of
/// freedom to that one-equation problem; it only makes routine water setup
/// hundreds of times more expensive.
fn water_autoionisation_log_k(temperature_k: f64) -> Option<f64> {
    if !temperature_k.is_finite() || temperature_k <= 0.0 {
        return None;
    }
    // vendor/iphreeqc/database/phreeqc.dat, aqueous species, OH-.
    const A: [f64; 6] = [
        293.29227,
        0.1360833,
        -10576.913,
        -123.73158,
        0.0,
        -6.996455e-5,
    ];
    let t = temperature_k;
    let log_k = A[0] + A[1] * t + A[2] / t + A[3] * t.log10() + A[4] / (t * t) + A[5] * t * t;
    log_k.is_finite().then_some(log_k)
}

/// A homogeneous analytical component input is not necessarily a complete
/// physical reagent. The legacy adapter charge-balances its non-H/O totals
/// through pH; never describe that convention as supplied counterions.
// Reporting resolution of the existing canonical readback, in mol of charge.
// Finite native gas/element convergence leaves nanomole-scale residuals; a
// neutral gas leaving can retain that residual after most ions have gone.
// This allowance changes neither inventory nor conservation acceptance.
const ANALYTICAL_CHARGE_READBACK_ALLOWANCE: f64 = 1e-8;

fn analytical_charge_note(vessel: &Vessel) -> Option<Event> {
    // These models own fixed/interfacial charge outside the bulk ledger.
    // Their admission and countercharge remain with their reviewed routes.
    if !vessel.surfaces.is_empty()
        || !vessel.exchanges.is_empty()
        || !vessel.electrodes.is_empty()
        || !vessel.contents.iter().any(|portion| {
            portion.species.0 == "water" && portion.phase == Phase::Liquid && portion.moles.0 > 0.0
        })
    {
        return None;
    }
    let mut charge = 0.0;
    let mut absolute_charge = 0.0;
    for portion in &vessel.contents {
        let Some(formula) = species::lookup(&portion.species)
            .and_then(|data| kerotakis_core::stoich::parse_formula(data.formula).ok())
        else {
            continue;
        };
        let contribution = formula.charge * portion.moles.0;
        charge += contribution;
        absolute_charge += contribution.abs();
    }
    // Current ionic magnitude alone is not a numerical error budget: opening
    // carbonated water vents neutral CO2 while retaining its earlier native
    // element/readback residual. Do not call that an uncompensated user dose.
    // Bare H/O input refusal remains separate and has no dose floor.
    if charge.abs() <= ANALYTICAL_CHARGE_READBACK_ALLOWANCE + absolute_charge * 1e-7 {
        return None;
    }
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::bare(
            "not-modeled.analytical-component-charge",
            "the supplied inventory has uncompensated ionic charge. This adapter interprets non-H/O element totals as an analytical component problem and adjusts pH to impose electroneutrality; H/O basis entries are conservation coordinates, not prescribed free-ion concentrations. A reported pH or speciation therefore describes that proton-compensated analytical problem, not a prediction for a complete physical mixture of these ions. Supply the actual counterions or use complete acid, base or salt reagents; no sodium, chloride or other counterion is inferred",
        ),
    ))
}

fn has_solvent_only_basis(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|portion| {
        portion.phase == Phase::Aqueous
            && species::is_acid_base_basis(&portion.species.0)
            && portion.moles.0 > 0.0
    }) && partition(vessel).is_some_and(|problem| problem.solvent_only)
}

fn characterize_solvent_only(vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
    let Some(log_k) = water_autoionisation_log_k(vessel.temperature.0) else {
        return Err(SolveError::NotConverged {
            reason: Some(Box::new(AqueousReason::WaterRelationUndefined.phrase())),
            solver: "water-autoionisation".to_string(),
            detail: format!(
                "the water-dissociation relation is undefined at {:.6} K",
                vessel.temperature.0
            ),
        });
    };
    let ph = -0.5 * log_k;
    let activity = 10.0_f64.powf(-ph);
    let solvent_kg = partition(vessel).map(|problem| problem.kgw);

    // The provenance, composed before the record it goes into, because a
    // reader has to be told about it and the telling is an event.
    //
    // This path answers WITHOUT invoking IPhreeqc — it evaluates the
    // vendored water-dissociation relation directly — so its engine, its
    // dataset and its model are all different from the ones a solve
    // reports. That is exactly the kind of thing the routing line exists
    // to say, and until now it was written into `vessel.solution` and
    // never announced: the drawer reads `event.provenance`, and no event
    // carried this one. Ruled in by the owner on 2026-09-18.
    let provenance = Provenance::new(
        "Kerotakis analytic equilibrium evaluator",
        // "vendored USGS" is two English words in front of a file
        // name, and LV1 used to announce them AS the dataset, because
        // `dataset_file` could only take the first token. The name is
        // in the slot now, so the register that wants the file gets
        // `phreeqc.dat` and the register that wants the sentence gets
        // it in German.
        Phrase::new(
            "provenance.dataset.vendored-usgs",
            "vendored USGS {file}",
            vec![(
                Provenance::DATASET_FILE_SLOT.to_string(),
                Slot::text("phreeqc.dat"),
            )],
        ),
        Phrase::new(
            "provenance.model.water-autoionisation",
            "ideal-dilute water autoionisation ({engine} six-coefficient log K relation)",
            vec![("engine".to_string(), Slot::text("PHREEQC"))],
        ),
        vec!["USGS PHREEQC thermodynamic database".to_string()],
        Phrase::bare(
            "routing.solvent-relation-only",
            "no represented acid, base, salt, surface, exchanger, gas transfer, or reactive aqueous solute; evaluated the solvent relation without invoking IPhreeqc, while preserving all spectator inventory",
        ),
    );
    // Fire-on-change, the same rule and the same implementation the direct
    // solve uses. **Solvent-only characterisation is MOST
    // characterisations**, and this is what keeps that from becoming a
    // line on every step: a beaker of water is routed here every time the
    // stack runs, and the answer is the same every time, so it is said
    // once — when this vessel first becomes a solvent the lab has
    // characterised, and again only if it ever leaves this path and comes
    // back.
    let mut events = Vec::new();
    announce_routing(vessel, &provenance, &mut events);
    vessel.free_proton = activity * solvent_kg.unwrap_or(0.0);
    vessel.free_hydroxide = activity * solvent_kg.unwrap_or(0.0);
    vessel.bound_heat_j = Some(0.0);
    vessel.activity_range_refusal = None;
    // Measured, not assumed: this path is only for water without carbon, so
    // the room's carbon dioxide has its full driving force.
    vessel.co2_partial_pressure_atm = Some(0.0);
    vessel.solution = Some(SolutionInfo {
        solvent_activity: None,
        scope: SolutionScope::SolventOnly,
        solvent_kg,
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph,
        // For equal monovalent H+ and OH-, I = 1/2 (m + m) = m.
        ionic_strength: activity,
        species: vec![
            SpeciesDetail {
                name: "H+".to_string(),
                molality: activity,
                activity,
            },
            SpeciesDetail {
                name: "OH-".to_string(),
                molality: activity,
                activity,
            },
        ],
        provenance: Some(provenance),
    });
    vessel.refresh_pressure();
    // This is support state, not a reaction result. The ordinary honesty
    // rung runs after us and retains ownership of any spectator
    // diagnostics.
    //
    // **The list used to be empty, and the reason it could not stay
    // empty.** A `Provenance` was written into the vessel here and no
    // event carried it, so a beaker of plain water held a claim about
    // which relation answered it that no reader could reach. The routing
    // announcement is the only thing in this list and it fires on CHANGE.
    //
    // The old comment said an empty list is what stops coverage filing
    // routine water setup as a computed answer, and that was true while
    // the route's `event_count` was the raw length of this vector. It is
    // `solve::answer_event_count` now — a routing announcement says WHERE
    // an answer came from and is not one — so the property survives the
    // line: `chemistry_applies` stays false for a solvent-only vessel, and
    // the count this contributes stays zero.
    Ok(events)
}

/// Split the pooled PHREEQC surface result back across identical physical
/// interfaces in proportion to the capacity each contributed. The solver
/// sees one thermodynamic HFO assemblage; the vessel keeps ownership and
/// finite capacity on each named interface.
fn distribute_surface_occupancy(
    surfaces: &mut [SurfaceSites],
    site: SurfaceSiteKind,
    sorbate: SurfaceSorbate,
    total_moles: f64,
) {
    let total_capacity: f64 = surfaces
        .iter()
        .map(|surface| surface.capacity(site).0)
        .sum();
    if total_capacity <= 0.0 || total_moles <= TRACE {
        return;
    }
    for surface in surfaces {
        let share = total_moles * surface.capacity(site).0 / total_capacity;
        if share > TRACE {
            surface.occupancy.push(SurfaceOccupancy {
                site,
                sorbate,
                moles: Moles(share),
            });
        }
    }
}

/// Return a site-reaction water transfer to the physical interfaces that
/// supplied those pooled sites. Positive values are water released into the
/// solution and therefore mass removed from the interface reference state.
fn distribute_surface_water_release(
    surfaces: &mut [SurfaceSites],
    site: SurfaceSiteKind,
    total_moles: f64,
) {
    let total_capacity: f64 = surfaces
        .iter()
        .map(|surface| surface.capacity(site).0)
        .sum();
    if total_capacity <= 0.0 || total_moles <= TRACE {
        return;
    }
    for surface in surfaces {
        surface.water_release.0 += total_moles * surface.capacity(site).0 / total_capacity;
    }
}

/// Return one pooled exchanger complex to each named physical exchanger in
/// proportion to the charge-equivalent capacity it contributed.
fn distribute_exchange_occupancy(
    exchanges: &mut [ExchangeSites],
    ion: ExchangeIon,
    total_moles: f64,
) {
    let total_capacity: f64 = exchanges.iter().map(|exchange| exchange.capacity.0).sum();
    if total_capacity <= 0.0 || total_moles <= TRACE {
        return;
    }
    for exchange in exchanges {
        let share = total_moles * exchange.capacity.0 / total_capacity;
        if share > TRACE {
            exchange.occupancy.push(ExchangeOccupancy {
                ion,
                moles: Moles(share),
            });
        }
    }
}

fn phreeqc_exchange_species(ion: ExchangeIon) -> &'static str {
    match ion {
        ExchangeIon::Hydrogen => "HX",
        ExchangeIon::Sodium => "NaX",
        ExchangeIon::Calcium => "CaX2",
        ExchangeIon::Magnesium => "MgX2",
    }
}

fn phreeqc_solid_solution_component(component: SolidSolutionComponent) -> &'static str {
    match component {
        SolidSolutionComponent::CalciumCarbonate => "Aragonite",
        SolidSolutionComponent::StrontiumCarbonate => "Strontianite",
    }
}

fn solid_solution_component_elements(component: SolidSolutionComponent) -> &'static [&'static str] {
    match component {
        SolidSolutionComponent::CalciumCarbonate => &["Ca", "C"],
        SolidSolutionComponent::StrontiumCarbonate => &["Sr", "C"],
    }
}

impl kerotakis_core::aqueous_continuation::TrustedAqueousReadback for PhreeqcEquilibrator {
    fn characterize_optional_current(
        &mut self,
        vessel: &mut Vessel,
    ) -> Result<
        (
            Vec<Event>,
            Option<kerotakis_core::aqueous_continuation::CurrentAqueousAnswer>,
        ),
        SolveError,
    > {
        let input = vessel.clone();
        let mut candidate = input.clone();
        candidate.solution = None;
        candidate.resolved.invalidate();
        candidate.free_proton = 0.0;
        candidate.free_hydroxide = 0.0;
        candidate.bound_heat_j = None;
        let events = self.equilibrate(&mut candidate)?;
        let answer = if candidate
            .solution
            .as_ref()
            .is_some_and(|s| s.scope == kerotakis_core::vessel::SolutionScope::Complete)
        {
            Some(
                kerotakis_core::aqueous_continuation::CurrentAqueousAnswer::attest_computed(
                    &input, &candidate,
                )?,
            )
        } else {
            None
        };
        *vessel = candidate;
        Ok((events, answer))
    }

    fn characterize_current(
        &mut self,
        vessel: &mut Vessel,
    ) -> Result<
        (
            Vec<Event>,
            kerotakis_core::aqueous_continuation::CurrentAqueousAnswer,
        ),
        SolveError,
    > {
        // Concrete native/hook/cache adapter: no generic Equilibrator may
        // manufacture a freshness receipt by restoring an old SolutionInfo.
        let input = vessel.clone();
        let mut candidate = input.clone();
        candidate.solution = None;
        candidate.resolved.invalidate();
        candidate.free_proton = 0.0;
        candidate.free_hydroxide = 0.0;
        candidate.bound_heat_j = None;
        let events = self.equilibrate(&mut candidate)?;
        let receipt = kerotakis_core::aqueous_continuation::CurrentAqueousAnswer::attest_computed(
            &input, &candidate,
        )?;
        *vessel = candidate;
        Ok((events, receipt))
    }
}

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
        let freezes_at = |solution: &Vessel| {
            let k = kerotakis_core::solve::vessel_transitions(solution)
                .0
                .freezing_k;
            if k.is_finite() {
                k
            } else {
                kerotakis_core::states::BRINE_MODEL_MIN_K
            }
        };
        // A hair below it counts as on it: beside ice the vessel rests there,
        // and looking at it again must not move it.
        let no_colder = |k: f64, freeze: f64| {
            if k < freeze - BOIL_SETTLED_K {
                freeze
            } else {
                k
            }
        };
        let icy = kerotakis_core::states::WATER_FREEZING_K;
        let mut freeze = f64::NEG_INFINITY;
        if free_to_freeze && start.temperature.0 < icy {
            // Beside ice it is where it freezes, as far as anyone knows yet.
            let beside_ice = start
                .contents
                .iter()
                .any(|p| p.species.0 == "water" && p.phase == Phase::Solid);
            freeze = if beside_ice {
                kerotakis_core::states::BRINE_MODEL_MIN_K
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
            let solved_at = no_colder(guess.min(boil), freeze);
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
                if (no_colder(guess, now) - solved_at).abs() > BOIL_SETTLED_K {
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
                } else if no_colder(posed, freeze) == posed {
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

impl PhreeqcEquilibrator {
    /// Ask the settled state again, posed from the INVENTORY rather than
    /// from the operation that produced it.
    ///
    /// # The defect this exists for
    ///
    /// `solution.solvent_kg` was path-dependent. The same beaker — the
    /// corpus row `aq-023`, 100 mL of water, 0.01 mol of calcium chloride
    /// and 5 g of a carbonate laundry powder — read `0.0997010580` kg when
    /// the salt went in first and `0.0996909590` kg when the powder did.
    /// One part in 1e4, about 10 mg of water in 100 g. Every molality is
    /// per kg of that mass, so the residue propagates into
    /// `ionic_strength` and from there into every activity coefficient,
    /// every saturation index and the pH.
    ///
    /// Both numbers come from the same line of the same function, so this
    /// was never two sources disagreeing. It is one source asked two
    /// different questions:
    ///
    ///   * `partition` takes the solvent mass from the vessel's **water
    ///     portion**, and that portion is whatever the previous step's
    ///     [`crate::inventory::complete_basis`] wrote — the water implied
    ///     by conserved H and O once every solute is booked. That figure
    ///     is order-free: the two orderings agree on it to one part in
    ///     4e8, because conservation does not care what order matter
    ///     arrived in.
    ///   * `mass_H2O` is PHREEQC's own solvent mass, and it comes back
    ///     from the solve tracking the water the INPUT declared. The input
    ///     to the last operation's solve is the *intermediate* vessel plus
    ///     one reagent — and the intermediate vessels of the two orderings
    ///     are different solutions, holding different amounts of their
    ///     hydrogen and oxygen inside species rather than inside water.
    ///     So the last solve is handed the same final contents in two
    ///     different representations and answers each faithfully.
    ///
    /// PHREEQC's `mass_H2O` is not representation-invariant — `aqueous.rs`
    /// already says exactly that of the surface-complexation readback —
    /// and that is a fact about the solver, not a bug in it.
    ///
    /// # What "canonically" means here, decided explicitly
    ///
    /// A canonical pose is one built from **what the vessel holds**, never
    /// from what just happened to it:
    ///
    ///   1. the **settled contents**, after the readback and after
    ///      `complete_basis` has put the H/O residue back into water, acid
    ///      and base equivalents — the one representation of this state
    ///      that conservation pins;
    ///   2. through the ordinary [`partition`], which already sorts the
    ///      portions and accumulates **aggregated element totals**, so
    ///      feed order cannot reach the accumulation;
    ///   3. and then through the ordinary [`Self::setup_problem`] and
    ///      `build_input`, so the routing, the candidate phases and the
    ///      formatting are the ones every other solve gets.
    ///
    /// Two orderings of the same reagents therefore hand this pass the
    /// same contents, which produce the same `Problem`, which prints
    /// almost the same input string — and what survives into the text is
    /// worth being exact about, because it is what the invariance is
    /// actually worth. Measured on the `aq-023` chemistry, salt-first
    /// against powder-first:
    ///
    /// ```text
    ///                       solvent_kg     ionic strength   pH
    ///   before, salt   0.0997010580   0.2759516202   10.9521249278
    ///   before, powder 0.0996909590   0.2759782269   10.9521322284
    ///   after,  salt   0.0996939730   0.2759702852   10.9521300644
    ///   after,  powder 0.0996939730   0.2759702847   10.9521300643
    ///
    ///   apart, relative  solvent_kg   ionic strength   pH (absolute)
    ///   before             1.0129e-4       9.6418e-5       7.3007e-6
    ///   after             1.0023e-13       1.8361e-9       1.1000e-10
    /// ```
    ///
    /// The measurements above describe the historical nine-decimal input.
    /// Current inputs preserve solvent mass with sixteen scientific digits
    /// so the native total is the written molality times the same water
    /// mass used to calculate it. Cache keys include that full input. The
    /// canonical pose still derives from settled contents, and no displayed
    /// number is used as an inventory correction.
    ///
    /// # What it deliberately does NOT do
    ///
    /// It does not rebuild the vessel. Contents, phases, surfaces and
    /// temperature stay exactly as the operation left them; this pass
    /// refreshes reported solution fields and the measured free-ion and CO2
    /// pressure coordinates from the same numerical answer. It corrects
    /// the `SolutionCharacterized` event that carries pH and ionic strength.
    ///
    /// Overwriting `solvent_kg` with the vessel's own water inventory was
    /// the obvious alternative and is not available: molalities are per kg
    /// of the solver's `mass_H2O`, so substituting a different mass would
    /// leave `n = m × kg` false by exactly the discrepancy it repaired.
    /// The invariance has to come from what the solver is ASKED.
    ///
    /// # Cost
    ///
    /// One `dispatch_solve` per **equilibration**, not per pass of the
    /// thermal fixed point (which re-solves a clone up to eight times) and
    /// not per solver in the stack. It is placed here, after `settled`,
    /// for that reason. Some of those calls never reach the engine at all:
    /// a re-pose whose input the content-addressed cache already holds is
    /// answered from it.
    ///
    /// Measured on the two `aq-023` orderings, which are three
    /// equilibrations each (one of them the solvent-only opening water,
    /// which this pass declines): **8 engine calls became 9, and 6 became
    /// 8**. At most one more call per equilibration, which is what the
    /// ruling accepted, and sometimes none. `tests/order_invariance.rs`
    /// pins both the invariance and the ceiling.
    ///
    /// # When it declines
    ///
    /// A vessel with no solution, a solvent-only vessel (there is no
    /// engine call behind that answer to repeat) and any re-pose the
    /// engine refuses are all left exactly as they were. A refusal here
    /// must not turn a step that worked into a step that failed — but it
    /// does silently restore the path dependence, which is why the test
    /// asserts the invariance on the live path rather than trusting this
    /// branch never to be taken.
    fn recharacterise_canonically(
        &mut self,
        vessel: &mut Vessel,
        events: &mut [Event],
    ) -> Result<(), SolveError> {
        let Some(scope) = vessel.solution.as_ref().map(|info| info.scope) else {
            return Ok(());
        };
        if scope == SolutionScope::SolventOnly {
            return Ok(());
        }
        let Ok(Some(setup)) = self.setup_problem(vessel, None) else {
            return Ok(());
        };
        if setup.problem.solvent_only {
            return Ok(());
        }
        // The route has to be the one the record already names.
        //
        // `setup_problem` picks the dataset from the problem it is handed,
        // and this one is built from the settled contents rather than from
        // the contents plus the reagent. The two agree in every case this
        // bench has, because a readback moves the totals by parts in 1e6
        // and the thresholds it crosses — an element the default dataset
        // lacks, a molality past 1 mol/kgw — are nowhere near that. If a
        // vessel ever does sit on one of those edges, reporting a pH from
        // one dataset beside a provenance naming another is worse than
        // reporting a path-dependent one, so this declines instead.
        let routed_file = format!("{}.dat", setup.db_tag);
        let same_route = vessel
            .solution
            .as_ref()
            .and_then(|info| info.provenance.as_ref())
            .is_some_and(|provenance| provenance.dataset.contains(&routed_file));
        if !same_route {
            return Ok(());
        }
        let Ok((cached, _)) = self.dispatch_solve(
            vessel,
            &setup.problem,
            setup.db_tag,
            &setup.input,
            setup.key,
        ) else {
            return Ok(());
        };
        let value = |column: &str| -> Option<f64> {
            let idx = cached.rows.first()?.iter().position(|h| h == column)?;
            cached.rows.last()?.get(idx)?.parse().ok()
        };
        let (Some(solvent_kg), Some(ph), Some(mu)) = (value("mass_H2O"), value("pH"), value("mu"))
        else {
            return Ok(());
        };
        // The auxiliary solvent diagnostics belong to the same pose as the
        // pH and ionic strength rewritten below. Left alone they keep the
        // value from the last `solve_once`, posed from "previous contents
        // + reagent", which is what made a zero-time addition and its
        // zero-time repeat disagree by 7.3e-5 in particle molality
        // (docs/zero-time-determinism-20261119.md). Re-ask the same
        // question of the settled contents; accept the answer only when it
        // comes from the same dataset and model the record already names,
        // so the routing prose stays true. Anything else (a decline, a
        // different model) leaves the field exactly as it was, like every
        // other decline in this pass.
        let refreshed_activity = match vessel
            .solution
            .as_ref()
            .and_then(|info| info.solvent_activity.as_ref())
        {
            Some(previous) => {
                let previous_route = (previous.dataset.clone(), previous.model.clone());
                let value_fn: &dyn Fn(&str) -> Option<f64> = &value;
                let answer = self.solvent_activity_second_opinion(
                    vessel,
                    &setup.problem,
                    setup.db_tag,
                    value_fn,
                    SecondaryFirstHint::Auto,
                    None,
                );
                answer.provenance.filter(|fresh| {
                    (fresh.dataset.clone(), fresh.model.clone()) == previous_route
                        && fresh.water_activity.is_finite()
                        && fresh.particle_molality.is_finite()
                        && fresh.ionic_strength.is_finite()
                })
            }
            None => None,
        };
        // The same rule decides here which pH is reported; it has already
        // been said on what it rests.
        let (ph, _) = Self::reading_in_range(
            vessel,
            setup.db_tag,
            &setup.problem.elements,
            &value,
            &cached.saturation,
            ph,
        );
        refresh_measured_coordinates(vessel, &cached.rows, &cached.speciation, solvent_kg)?;
        // As in a mixed solution: the next balance starts from all of this.
        vessel.bound_heat_j = Some(enthalpy::bound_heat_j(
            &cached.speciation,
            solvent_kg,
            setup.db_tag,
        ));
        let Some(info) = vessel.solution.as_mut() else {
            return Ok(());
        };
        if let Some(fresh) = refreshed_activity {
            info.solvent_activity = Some(fresh);
        }
        info.solvent_kg = Some(solvent_kg);
        info.particle_molality = value("particle_molality");
        info.ph = ph;
        info.ionic_strength = mu;
        info.species = cached.speciation.clone();
        // The event carries the same two numbers and must not disagree
        // with the field. Patched in place, exactly as the headspace
        // pressure below is patched once the final temperature is known.
        if let Some(Event::SolutionCharacterized {
            ph: said_ph,
            ionic_strength: said_mu,
            ..
        }) = events
            .iter_mut()
            .rev()
            .find(|event| matches!(event, Event::SolutionCharacterized { .. }))
        {
            *said_ph = ph;
            *said_mu = mu;
        }
        Ok(())
    }

    /// Ask `pitzer.dat` for the solvent's activity, and nothing else.
    ///
    /// **Why a second solve exists at all.** The router sends a solution to
    /// the ion-interaction dataset only when it is CONCENTRATED — above
    /// 1 mol/kgw, where the Debye-Hückel datasets are out of their validity
    /// domain for the chemistry. Below that the chemistry is fine on
    /// `wateq4f.dat` and the solvent's activity is not: PHREEQC does not
    /// model a_w on a Debye-Hückel database, it prints the hard-coded
    /// `1 - 0.017*Sum(m)` placeholder, which carries no information about
    /// what is dissolved. `states::SolventActivity` therefore declines it
    /// and Raoult's law stands in, which put a tenth-molal brine at
    /// -0.371 °C: a dissolved salt's whole effect on its solvent taken as
    /// a mole-fraction correction, with nothing in it about the salt. That
    /// is the same defect, in the same direction and for the same reason,
    /// as the one at one molal that 2026-09-11 fixed at the concentrated
    /// end. No measured value is quoted here or asserted anywhere in this
    /// feature's tests; `colligative_numbers.rs` says why, and PLAN.md
    /// records the world-facing anchor as still owed.
    ///
    /// So the gap is not in the chemistry and does not want the chemistry
    /// re-solved. It is one number, and this asks one dataset for it.
    ///
    /// **What is posed.** Element totals and the solvent mass, and nothing
    /// else: no phases, no gas phase, no surfaces, no exchangers, no solid
    /// solutions. That is deliberate in both directions. It is cheap — the
    /// engine has no phase assemblage to iterate against — and it is
    /// *cache-dense*, because the key is the input string and this input
    /// drops everything about the vessel that does not change the solution's
    /// composition. Two steps that differ only in how much undissolved
    /// solid is sitting at the bottom pose the same solvent question and
    /// the second is free.
    ///
    /// **When it is asked.** Only inside a band where the answer would both
    /// differ from Raoult's law and be trustworthy, and only where posing
    /// the lean problem cannot misrepresent the solution:
    ///
    /// 1. the chemistry did NOT route to `pitzer` — if it did, the `H2O`
    ///    row of that solve is already the activity and a second one would
    ///    be the same solve twice;
    /// 2. `pitzer.dat` carries every element, or it cannot answer;
    /// 3. no surfaces, exchangers or solid solutions, and no gas phase —
    ///    each of those takes ions out of (or puts them into) the solution,
    ///    so the totals handed to the lean problem would not be the
    ///    solution's;
    /// 4. no solid phase survived the main solve with a positive amount,
    ///    for the same reason: a saturated solution's dissolved totals are
    ///    not its input totals, and the lean problem has no phase to hold
    ///    the excess;
    /// 5. dissolved particles are at or above
    ///    [`SECOND_OPINION_MIN_MOLALITY`]. This preserves the previously
    ///    admitted band. Numerical water activity removes report rounding,
    ///    but is not evidence for widening the solvent model's domain.
    ///
    /// A failure is not an error: a dataset that cannot answer leaves
    /// `None`, the vessel keeps the ideal route it had before this existed,
    /// and nothing about the chemistry is disturbed.
    ///
    /// **That fallback is also the one thing to watch on the wasm side.** A
    /// cache-only build has no engine, so this solve is a cache lookup and
    /// nothing else; a key the shipped cache does not carry silently leaves
    /// the vessel on the ideal route while the native bench takes the
    /// ion-interaction one, and that is the 2026-08 native/wasm one-value
    /// hazard wearing a new coat. It does not bite, because the cache is
    /// generated by replaying the same lessons through this same code path
    /// (`kero prewarm`), so a vessel whose main solve is in the cache has
    /// its solvent question in there beside it — both keys are written by
    /// the same run. The invariant to keep is that pairing: anything that
    /// warms one key must warm the other, and "The two wasm halves,
    /// together" is the gate that would notice if it stopped.
    ///
    /// **How a reader tells which happened.** Two ways, and they answer
    /// different questions. `SolutionInfo::solvent_activity` is `Some` on
    /// exactly the vessels that cost two solves, and names the dataset the
    /// activity came from — which is not the dataset in `provenance` that
    /// the pH and the speciation came from. And `Provenance::routing`,
    /// which is rendered wherever provenance is, gains a sentence saying so
    /// in prose. A vessel that took one solve has neither.
    fn solvent_activity_second_opinion(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        value: &dyn Fn(&str) -> Option<f64>,
        hint: SecondaryFirstHint,
        finite_uptake: Option<CertifiedFiniteCo2Uptake>,
    ) -> SecondaryResult {
        match Self::prepare_secondary(vessel, problem, db_tag, value, hint, finite_uptake) {
            PreparedSecondary::Resolved(result) => *result,
            PreparedSecondary::Question(question) => {
                if question.validate_input().is_err() {
                    return SecondaryResult::declined(SecondaryDisposition::Declined(
                        SecondaryDecline::InvalidResult,
                    ));
                }
                self.fulfil_secondary_question(&question)
            }
        }
    }

    fn prepare_secondary(
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        value: &dyn Fn(&str) -> Option<f64>,
        hint: SecondaryFirstHint,
        finite_uptake: Option<CertifiedFiniteCo2Uptake>,
    ) -> PreparedSecondary {
        const SECOND: &str = "pitzer";
        // `KERO_TRACE_SOLVENT_ACTIVITY=1` says which of the gates below
        // turned a vessel away, in the same spirit as `KERO_DUMP_INPUT`.
        // Every gate here is a silent `None`, and a silent `None` that is
        // one gate too wide looks exactly like a feature that does not
        // work: the first version of this declined every OPEN beaker on a
        // condition that read as "no gas boundary", which is most of this
        // bench, and nothing said so.
        let decline = |disposition: SecondaryDisposition, reason: &str| -> PreparedSecondary {
            if std::env::var("KERO_TRACE_SOLVENT_ACTIVITY").is_ok() {
                eprintln!("solvent-activity second opinion declined: {reason}");
            }
            PreparedSecondary::Resolved(Box::new(SecondaryResult::declined(disposition)))
        };
        if hint == SecondaryFirstHint::Skip {
            return PreparedSecondary::Resolved(Box::new(SecondaryResult::declined(
                SecondaryDisposition::SkippedForReplay,
            )));
        }
        if db_tag == SECOND {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::AlreadyPrimary),
                "the chemistry already routed to pitzer, so its own H2O row is the activity",
            );
        }
        if !problem.surfaces.is_empty()
            || !problem.exchanges.is_empty()
            || !problem.solid_solutions.is_empty()
            || !problem.gases.is_empty()
        {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "a surface, exchanger, solid solution or finite gas headspace owns part of this composition",
            );
        }
        // An external gas RESERVOIR is not a reason to decline, and reading
        // it as one is what made the first version of this feature fire on
        // almost nothing. `partition` gives every OPEN vessel an
        // atmospheric reservoir — `O2(g)` unconditionally, because its
        // element requirement outside H and O is empty and therefore
        // vacuously met — so "no external gases" meant "not an open
        // beaker", which is most of this bench. The reservoir is a phase
        // offered holding ZERO moles: PHREEQC can precipitate into it and
        // cannot dissolve from it, so it can only take matter OUT, and
        // anything it took out shows up as a positive amount in the phase
        // check below. Uptake from the room does not come through it at
        // all — `GasExchangeClock` sizes that and `partition` has already
        // put it in the element totals this lean problem is posed from.
        //
        // An unowned DOSE remains unsupported: stripping its phase could
        // delete matter. A certified finite CO2 uptake is different: its
        // physical source, vent and clock already closed above, and the lean
        // question below is rebuilt from actual solved dissolved totals.
        // This admits no other dose and changes no selector-reentry guard.
        if problem
            .external_gases
            .iter()
            .any(|gas| !matches!(gas.kind, ExternalGasKind::Reservoir))
            && !finite_uptake.is_some_and(|witness| witness.matches(vessel, problem))
        {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "an external gas DOSE is carried as a phase, not as a total",
            );
        }
        // What is dissolved decides, not what is listed: a rounding residue of
        // copper moves no water activity, and it comes and goes between passes.
        let elements: Vec<String> = problem
            .elements
            .iter()
            .filter(|el| {
                value(el).is_none_or(|molality| {
                    !(0.0..SECOND_OPINION_TRACE_MOLALITY).contains(&molality)
                })
            })
            .cloned()
            .collect();
        let brine = derived::index_for(SECOND);
        if !elements.iter().all(|el| brine.has_element(el)) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "pitzer.dat cannot express every element here",
            );
        }
        // A phase that came out of the solve holding matter is a phase the
        // lean problem has nowhere to put. For a mineral that means the
        // solution is saturated against it and its dissolved totals are not
        // its input totals; for an atmospheric reservoir it means gas left
        // the liquid within the step. Either way the lean problem, which
        // has no phases at all, would be posed from totals that are not the
        // solution's — so it is not asked.
        // The lean problem is posed from the solution AS SOLVED, not from
        // the problem as posed, and that distinction is the whole of why
        // the first three versions of this declined a plain beaker of
        // brine. `partition` does not put a dissolving SOLID in `totals`:
        // sodium chloride added to water arrives as a `Halite` phase
        // carrying its moles, and `totals` for that beaker is empty. A
        // lean problem built by clearing `phases` therefore threw the
        // entire solute away and asked pitzer for the activity of pure
        // water, which is below any floor and was declined as too dilute —
        // a correct-looking refusal for a completely wrong reason.
        //
        // The selected output already carries the right numbers.
        // `build_input` asks for `-totals` over every element, so
        // `value(el)` is that element's DISSOLVED total in mol/kgw after
        // the solve: the salt that went into solution is in it, the solid
        // still sitting at the bottom is not, and the room's uptake is
        // already folded in. Posing from those is both correct and more
        // general than posing from the input — a saturated solution's
        // dissolved totals are its solved totals, so no phase list is
        // needed to hold the excess and none of this has to decline a
        // solution merely for having a solid in the beaker.
        let solved_kgw = value("mass_H2O").unwrap_or(problem.kgw);
        if !(solved_kgw.is_finite() && solved_kgw > 0.0) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                "no solvent mass",
            );
        }
        // A valence-tagged element would need `build_input`'s own merge to
        // be repeated here, and every such problem is a redox one that the
        // gate below declines anyway. Declining early keeps one rule.
        if elements.iter().any(|el| el.contains('(')) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "a valence-tagged element belongs to a redox problem",
            );
        }
        let mut dissolved: Vec<(String, f64)> = Vec::new();
        for el in &elements {
            match value(el) {
                Some(molality) => {
                    if !molality.is_finite() || molality < 0.0 {
                        return decline(
                            SecondaryDisposition::Declined(SecondaryDecline::InvalidResult),
                            &format!("negative or nonfinite dissolved total read back for {el}"),
                        );
                    }
                    if molality > 0.0 {
                        dissolved.push((el.clone(), molality * solved_kgw));
                    }
                }
                // An element with no readback column would be silently
                // dropped from the lean problem, which is matter quietly
                // disappearing — the one thing this engine keeps having to
                // root out. Decline instead.
                None => {
                    return decline(
                        SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                        &format!("no dissolved total read back for {el}"),
                    );
                }
            }
        }
        // It has the element, and still no value for the pair: what it says
        // of such a mixture is no better than what it would be asked about.
        if crate::activity_range::lacks_a_pair(&dissolved, solved_kgw) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "pitzer.dat lacks the interaction of a pair dissolved here",
            );
        }
        let posed: f64 = dissolved.iter().map(|(_, n)| n).sum::<f64>() / solved_kgw;
        if !posed.is_finite() {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::InvalidResult),
                "nonfinite dissolved element total molality",
            );
        }
        let mut lean = problem.clone();
        lean.totals = dissolved;
        lean.elements = elements;
        lean.kgw = solved_kgw;
        lean.phases.clear();
        lean.gases.clear();
        lean.external_gases.clear();
        lean.surfaces.clear();
        lean.exchanges.clear();
        lean.solid_solutions.clear();
        // A coupled solve bisects for pe and is the most expensive shape this
        // engine has. It is also not what is being asked for: the question is
        // the solvent's activity, and a beaker whose electron budget needs
        // solving can keep the route it had. Declining here is what keeps the
        // worst case of this feature one ordinary solve rather than a search.
        if redox_coupling(&lean, SECOND).is_some() {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "the lean problem would be redox-coupled",
            );
        }

        let input = build_input(vessel, &lean, SECOND);
        let Ok(database_hash) = crate::native_namespace::fingerprint(SECOND) else {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "pitzer.dat has no fingerprint",
            );
        };
        // Classify the floor only after every non-native capability gate.
        // A typed floor witness must mean the lean question would otherwise
        // be admissible, rather than hiding an unsupported redox owner.
        if posed < SECOND_OPINION_MIN_MOLALITY && hint != SecondaryFirstHint::Probe {
            return decline(
                SecondaryDisposition::BelowInputFloor,
                "dissolved element totals are below the molality floor",
            );
        }
        let key = format!("#solvent-activity-v1:{SECOND}:{database_hash}\n{input}");
        PreparedSecondary::Question(Box::new(ExactAuxiliaryQuestion {
            pose: vessel.clone(),
            problem: lean,
            database: SECOND,
            database_fingerprint: database_hash.to_string(),
            input,
            key,
            witness: None,
        }))
    }

    fn fulfil_secondary_question(&mut self, question: &ExactAuxiliaryQuestion) -> SecondaryResult {
        const SECOND: &str = "pitzer";
        let vessel = &question.pose;
        let lean = &question.problem;
        let input = &question.input;
        let key = question.key.clone();
        let brine = derived::index_for(SECOND);
        let decline = |disposition: SecondaryDisposition, reason: &str| -> SecondaryResult {
            if std::env::var("KERO_TRACE_SOLVENT_ACTIVITY").is_ok() {
                eprintln!("solvent-activity second opinion declined: {reason}");
            }
            SecondaryResult::declined(disposition)
        };
        let engine_before = self.engine_calls;
        let cached = match self.dispatch_solve(vessel, lean, SECOND, input, key) {
            Ok((cached, _)) => cached,
            Err(error) => {
                return decline(
                    SecondaryDisposition::Declined(SecondaryDecline::EngineFailure),
                    &format!("the second solve refused: {error}"),
                );
            }
        };
        if self.engine_calls > engine_before {
            self.solvent_activity_engine_calls += 1;
        } else {
            self.solvent_activity_cache_hits += 1;
        }

        let Some(water) = cached.speciation.iter().find(|sp| sp.name == "H2O") else {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                "the second speciation reported no H2O row",
            );
        };
        let Ok(particle_molality) = numerical_particle_molality(&cached.rows) else {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                "the second solve reported no numerical particle census",
            );
        };
        if !particle_molality.is_finite() || particle_molality < SECOND_OPINION_MIN_MOLALITY {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::BelowOutputParticleFloor),
                "the second speciation reported too few particles",
            );
        }
        let ionic_strength = match secondary_ionic_strength(&cached.rows) {
            Ok(mu) => mu,
            Err(reason) => {
                return decline(
                    SecondaryDisposition::Declined(reason),
                    "the second solve reported missing, negative or nonfinite ionic strength",
                );
            }
        };
        // The same plausibility gate `SolventActivity::from_speciation`
        // applies, applied here too so a useless answer is not recorded as
        // provenance. An activity that fails it would leave the vessel on
        // the ideal route regardless, and a `Some` that meant "ideal" would
        // be the most misleading thing this field could hold.
        if kerotakis_core::states::SolventActivity::from_speciation(
            water.activity,
            particle_molality,
            ionic_strength,
        )
        .osmotic_coefficient
        .is_none()
        {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::InvalidResult),
                &format!(
                    "the activity is not one an osmotic model produced: a_w = {} at {particle_molality} mol/kgw",
                    water.activity
                ),
            );
        }

        let dataset = dataset_phrase(SECOND);
        let model = brine.activity_model.phrase();
        SecondaryResult {
            provenance: Some(kerotakis_core::vessel::SolventActivityProvenance {
                dataset: dataset.render(Locale::EN),
                model: model.render(Locale::EN),
                dataset_phrase: Some(dataset),
                model_phrase: Some(model),
                water_activity: water.activity,
                particle_molality,
                ionic_strength,
            }),
            disposition: SecondaryDisposition::Accepted,
        }
    }

    fn fulfil_aqueous_pass(
        &mut self,
        vessel: &mut Vessel,
        pass: AqueousPass,
    ) -> Result<AqueousPass, SolveError> {
        if !pass.has_pending_secondary()? {
            return Err(canonical_closure_error(
                AqueousReason::QuestionMissing,
                "no queued auxiliary question to fulfil",
            ));
        }
        let question = pass.pending_secondary.as_ref().expect("checked question");
        question.validate_pose(vessel, &pass)?;
        let result = self.fulfil_secondary_question(question);
        Self::complete_secondary_result(vessel, pass, result)
    }

    fn complete_secondary_result(
        vessel: &mut Vessel,
        mut pass: AqueousPass,
        result: SecondaryResult,
    ) -> Result<AqueousPass, SolveError> {
        if !pass.has_pending_secondary()? {
            return Err(canonical_closure_error(
                AqueousReason::QuestionMissing,
                "no queued auxiliary question to fulfil",
            ));
        }
        pass.pending_secondary
            .as_ref()
            .expect("checked question")
            .validate_pose(vessel, &pass)?;
        let question = pass.pending_secondary.take().expect("checked question");
        if result.disposition == SecondaryDisposition::Pending
            || (result.disposition == SecondaryDisposition::Accepted) != result.provenance.is_some()
        {
            return Err(canonical_closure_error(
                AqueousReason::AuxiliaryResultAuthority,
                "native auxiliary answer remained pending",
            ));
        }
        let info = vessel.solution.as_mut().ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::PrimarySolutionMissing,
                "queued auxiliary pose lost its primary solution",
            )
        })?;
        let mut provenance = info.provenance.clone().ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::PrimaryProvenanceMissing,
                "queued auxiliary pose lost its primary provenance",
            )
        })?;
        let routing = provenance.routing_phrase.clone().ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::PrimaryRoutingMissing,
                "queued primary routing lacks its native recipe",
            )
        })?;
        provenance.say_routing(secondary_routing(routing, result.provenance.as_ref()));
        info.solvent_activity = result.provenance;
        info.provenance = Some(provenance.clone());
        // The pending explanation was private. Recompose exactly the eager
        // announcement against its original routing history, before acceptance.
        pass.events
            .retain(|event| !matches!(event, Event::SolutionRouted { .. }));
        vessel.aqueous_routing_said = question.pose.aqueous_routing_said.clone();
        announce_routing(vessel, &provenance, &mut pass.events);
        pass.secondary_disposition = result.disposition;
        Ok(pass)
    }

    fn dispatch_solve(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        input: &str,
        key: String,
    ) -> Result<(Rc<CachedSolve>, Option<String>), SolveError> {
        // Content-addressed cache: database + input string is a
        // deterministic canonicalisation of (species set, amounts, T) — same
        // state, same answer, no engine call.
        let mut coupling_failed: Option<String> = None;
        let coupling = redox_coupling(problem, db_tag);
        let coupled_problem = coupling.is_some();
        // A legacy imported cache has no proof that its pe came from a
        // bracketed electron root. Recompute that one result rather than
        // treating the old default `pe_undetermined=false` as a witness.
        let cached = if let Some(hit) = self.cache.get(&key).filter(|hit| {
            !coupled_problem
                || matches!(
                    hit.pe_authority,
                    PeAuthority::CoupledRoot | PeAuthority::CoupledUnpinned
                )
        }) {
            self.cache_hits += 1;
            Rc::clone(hit)
        } else {
            // Redox elements that equilibrate on a bench timescale are
            // coupled and pe is solved for; everything else keeps the
            // oxidation state it was added in. Which is which is curated —
            // see FAST_REDOX — because it is a claim about rates.
            // `KERO_DUMP_INPUT=1` shows the input only when the engine
            // refuses it; `=all` shows every one. A wrong answer the engine
            // was perfectly happy to give needs the same view as a refused
            // one — diffing two of these is what found the missing
            // dissolution enthalpy below.
            if env_dump_input_all() {
                eprintln!("--- PHREEQC input ---\n{input}---");
            }
            let mut carried = 1.0;
            let (out, pe_authority) = match coupling {
                Some(coupling) => match self.solve_coupled(vessel, problem, db_tag, &coupling) {
                    Ok(out) => {
                        let authority = if out.pe_undetermined || coupling.held_only {
                            PeAuthority::CoupledUnpinned
                        } else {
                            PeAuthority::CoupledRoot
                        };
                        (out, authority)
                    }
                    // A coupled solve can fail where an uncoupled one
                    // succeeds, and the reason is chemistry rather than
                    // arithmetic: iron(II) oxidised near neutral pH wants
                    // to be iron(III), which is insoluble there, and no
                    // iron hydroxide is in our registry for it to become.
                    // Falling back keeps the rest of the answer — pH,
                    // speciation, everything not about electrons — and the
                    // failure is said out loud rather than swallowed.
                    Err(e) => {
                        coupling_failed = Some(e.to_string());
                        (self.run_raw(db_tag, input)?, PeAuthority::Unwitnessed)
                    }
                },
                None => match self.run_raw(db_tag, input) {
                    Ok(out) => match self.pose_from_the_solid_side(vessel, problem, db_tag, &out) {
                        Some(answer) => answer,
                        None => (out, open_oxygen_pe_authority(vessel, db_tag, input)),
                    },
                    // A refusal may be about how the question was posed
                    // rather than about the chemistry. Ask it the other way
                    // round — most of the salt as solid, dissolving to
                    // saturation — before accepting the failure.
                    //
                    // Read back against the *original* problem, so the
                    // precipitation the vessel is told about is measured
                    // from the solid it actually had, not from the solid we
                    // invented to make the question answerable.
                    // With no solid to take the excess, the strongest
                    // solution it does answer stands in.
                    Err(e) => {
                        let from_solid = condense_supersaturated(problem).and_then(|recast| {
                            let input = build_input(vessel, &recast, db_tag);
                            let out = self.run_raw(db_tag, &input).ok()?;
                            Some((out, open_oxygen_pe_authority(vessel, db_tag, &input)))
                        });
                        match from_solid {
                            Some(answer) => answer,
                            None => {
                                let (out, authority, factor) = self
                                    .pose_from_within_reach(vessel, problem, db_tag)
                                    .ok_or(e)?;
                                carried = factor;
                                (out, authority)
                            }
                        }
                    }
                },
            };
            let mut speciation = numerical_species_distribution(&out.report, &out.selected)?;
            if carried != 1.0 {
                for species in speciation.iter_mut().filter(|s| s.name != "H2O") {
                    species.molality *= carried;
                    species.activity *= carried;
                }
            }
            let cached = Rc::new(CachedSolve {
                pe_determined: !out.pe_undetermined && pe_authority != PeAuthority::CoupledUnpinned,
                pe_authority,
                rows: out.selected,
                speciation,
                saturation: parse_saturation_indices(&out.report),
                redox_adjusted: out.report.contains("Adjusted to redox equilibrium"),
            });
            if self.cache.len() >= 10_000 {
                self.cache.clear(); // simple bound; refine when profiling says so
            }
            // A failed coupled root has a real warning on this route. Do
            // not cache its raw fallback without that warning and let a
            // later hit silently turn the fallback into a coupled success.
            if coupling_failed.is_none() {
                self.cache.insert(key, Rc::clone(&cached));
            }
            cached
        };
        Ok((cached, coupling_failed))
    }

    /// A solution too strong for the engine to converge on: the answer for
    /// the same solute in more water, carried back to the water there is, and
    /// the factor by which everything dissolved is stronger than in it.
    ///
    /// How the solute divides between its species changes little out here,
    /// where hardly any water is left free. Boiling point and heat of
    /// dilution are read off measurements elsewhere (`electrolyte.rs`), and
    /// `activity_range` withdraws the pH. Not for anything that may leave as
    /// a solid or a gas: added water would keep it in solution. A trace of a
    /// gas from the air does not count where, as strong as it is, it would
    /// still not come out.
    fn pose_from_within_reach(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
    ) -> Option<(SolveOutput, PeAuthority, f64)> {
        let of_the_air = |(name, moles, _): &(String, f64, f64)| {
            *moles <= 0.0 && problem.external_gases.iter().any(|gas| gas.phase == *name)
        };
        if problem.kgw <= 0.0
            || !problem.phases.iter().all(of_the_air)
            || !problem.gases.is_empty()
            || !problem.surfaces.is_empty()
            || !problem.exchanges.is_empty()
            || !problem.solid_solutions.is_empty()
        {
            return None;
        }
        let strongest = problem.totals.iter().map(|(_, n)| *n).fold(0.0, f64::max) / problem.kgw;
        for reach in [20.0, 16.0, 12.0, 8.0] {
            if reach >= strongest {
                continue;
            }
            let factor = strongest / reach;
            let mut weaker = problem.clone();
            weaker.kgw *= factor;
            let input = build_input(vessel, &weaker, db_tag);
            let Ok(mut out) = self.run_raw(db_tag, &input) else {
                continue;
            };
            // What a gas is made of in solution may be two ions, and each is
            // stronger by the factor.
            let saturation = parse_saturation_indices(&out.report);
            let stays = |(name, _, target): &(String, f64, f64)| {
                saturation
                    .iter()
                    .find(|(phase, _)| phase == name)
                    .is_none_or(|(_, index)| index + 2.0 * factor.log10() < *target)
            };
            if !weaker.phases.iter().all(stays) {
                return None;
            }
            strengthen(
                &mut out.selected,
                &problem.elements,
                factor,
                weaker.kgw - problem.kgw,
            )?;
            let authority = open_oxygen_pe_authority(vessel, db_tag, &input);
            return Some((out, authority, factor));
        }
        None
    }

    /// A second opinion on an answer far beyond the model's fit, started from
    /// the solid. `None` when the first answer stands.
    fn pose_from_the_solid_side(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        first: &SolveOutput,
    ) -> Option<(SolveOutput, PeAuthority)> {
        let strength = secondary_ionic_strength(&first.selected).ok()?;
        if strength <= FAR_BEYOND_THE_FIT {
            return None;
        }
        let recast = pose_as_solid(problem, 0.1)?;
        let input = build_input(vessel, &recast, db_tag);
        let second = self.run_raw(db_tag, &input).ok()?;
        let nearer = secondary_ionic_strength(&second.selected).ok()? < 0.99 * strength;
        nearer.then(|| {
            let authority = open_oxygen_pe_authority(vessel, db_tag, &input);
            (second, authority)
        })
    }
}

#[cfg(test)]
#[path = "aqueous_tests.rs"]
mod inline_tests;
