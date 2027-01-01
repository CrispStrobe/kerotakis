//! Auxiliary operator, measurement, transition, and log-entry types shared by
//! [`Operator`] and [`Event`].

use serde::{Deserialize, Serialize};

use crate::species::{Phase, SpeciesId};
use crate::units::Moles;

use super::{Event, Operator};

/// Which side of a threshold a titration is waiting to land on.
///
/// A pH endpoint is a *crossing* — the curve arrives from one side and
/// leaves on the other, so the direction is discovered rather than
/// declared. A redox endpoint is not: past equivalence the potential
/// keeps climbing, and the practical says "titrate until the potential
/// passes X", which is an inequality and has to be written as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compare {
    Above,
    AtLeast,
    Below,
    AtMost,
}

impl Compare {
    pub fn holds(self, value: f64, threshold: f64) -> bool {
        match self {
            Compare::Above => value > threshold,
            Compare::AtLeast => value >= threshold,
            Compare::Below => value < threshold,
            Compare::AtMost => value <= threshold,
        }
    }

    /// The token that spells it, for narration and round-tripping.
    pub fn symbol(self) -> &'static str {
        match self {
            Compare::Above => ">",
            Compare::AtLeast => ">=",
            Compare::Below => "<",
            Compare::AtMost => "<=",
        }
    }
}

/// EXP-39: how a titration knows it has arrived.
///
/// CAP-12 could only chase a pH, which is the endpoint of exactly one
/// family of titrations. A redox titration has two of its own, and both
/// are read off state the engine already computes rather than off a new
/// solver: the potentiometric endpoint is the aqueous engine's own pe,
/// and the self-indicating endpoint is the computed colour of the
/// liquid — permanganate is its own indicator because ε(λ) says it is
/// visible at 10⁻⁵ mol/L, not because a constant somewhere says so.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Endpoint {
    /// The pH crosses `Operator::Titrate::target_ph`. CAP-12's endpoint,
    /// and still the default.
    #[default]
    Ph,
    /// Potentiometric: the solver's own pe passes `value`. A step where
    /// the engine withholds pe — at equivalence the electron balance has
    /// no root and printing a number there would republish a bracket
    /// ceiling as a measurement — never satisfies the comparison.
    Pe { compare: Compare, value: f64 },
    /// Self-indicating: the titrant's own colour survives in the flask.
    /// The endpoint is the first increment after which the colour word
    /// differs from the one before the first drop AND that difference is
    /// carried by titrant-derived matter: dissolved species holding one of
    /// the titrant's elements other than H and O, of which there is now
    /// more than at the start. A colour the titrant produces in the
    /// analyte (iron(III) from iron(II)) is not the titrant's colour and
    /// never ends the titration. Everything is equilibrated, so a colour
    /// that appears here is by construction a colour that stays — which
    /// is exactly what "persists" means at the bench.
    ColourPersists,
    /// Decolourising: the colour the flask started with is consumed.
    /// The endpoint is the first increment after which the matter the
    /// titrant has used up (everything dissolved the flask holds less of
    /// than before the first drop) no longer changes the colour word —
    /// iodine titrated with thiosulfate, with or without starch.
    ColourDisappears,
}

impl Endpoint {
    /// Whether this is the legacy pH endpoint, and so may be omitted
    /// from the wire entirely.
    pub fn is_ph(&self) -> bool {
        matches!(self, Endpoint::Ph)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Instrument {
    Thermometer,
    Balance,
    PhMeter,
    /// Your own eyes. The first instrument anyone uses, and the only one a
    /// young learner needs to start.
    Eyes,
    /// INST-003: Gas pressure gauge — reads headspace pressure.
    PressureGauge,
    /// INST-003: Gas volume meter — reads headspace volume.
    VolumeMeter,
    /// INST-004: Conductivity meter — reads solution conductivity.
    ConductivityMeter,
    /// INST-005: UV-Vis spectrophotometer — reads absorbance spectrum.
    Spectrophotometer,
    /// INST-006: Calorimeter — reads enthalpy.
    Calorimeter,
    /// EXP-49: Geiger counter — total activity of the vessel's
    /// nuclide inventory, in becquerels.
    GeigerCounter,
    /// EXP-33: Melting-point apparatus — a capillary of dry solid in a
    /// heated block. Answers with the curated transition temperature for a
    /// pure sample and with the reason for a refusal otherwise.
    MeltingPointApparatus,
    /// EXP-33: the same instrument set up for a liquid: a distillation head
    /// with the bulb in the vapour.
    BoilingPointApparatus,
    /// KID-19a: a density reader. A hydrometer floats in a liquid and
    /// reads its density; for a single pure solid the same instrument is a
    /// balance and a measuring cylinder, and the answer is the substance's
    /// own density. Density is the property that tells copper from zinc
    /// from aluminium when a balance cannot: five grams of each weighs
    /// five grams.
    Densitometer,
    /// INST-007: Chromatography column — separates dissolved neutral
    /// solutes by their computed partition coefficients and reports the
    /// peak table. Non-destructive here: an analytical injection is an
    /// aliquot too small for the ledger to see.
    Chromatograph,
}

/// ORG-009: How confident the engine is in a claimed result.
///
/// This distinguishes "the thermodynamics say so" from "a template
/// matched but no rate was computed" from "we guessed." Displayed
/// to users so they know which answers are predictions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Thermodynamic equilibrium or exact stoichiometry — the engine's
    /// strongest claim. PHREEQC speciation, CEA equilibrium, exact
    /// precipitation stoichiometry.
    Computed,
    /// A kinetic model ran and produced this trajectory. The mechanism
    /// is validated but the rate constants carry uncertainty.
    Modeled,
    /// A reaction template matched and the products are correct, but
    /// no rate or equilibrium constant was available. The engine reports
    /// "this reacts" but not "how much" or "how fast."
    TemplateMatch,
    /// A curated lookup or editorial estimate. Useful but not computed
    /// from first principles.
    Curated,
    /// The engine could not determine an answer and is reporting the
    /// honest absence of knowledge.
    Unknown,
}

/// One peak in a reported chromatogram: who, when, how wide, how much.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElutedPeak {
    pub species: SpeciesId,
    /// Retention time t_R = t₀·(1 + K·β), seconds.
    pub retention_time_s: f64,
    /// Baseline width (4σ) from the plate count, seconds.
    pub width_s: f64,
    /// Area relative to the largest peak — proportional to moles
    /// injected, because an ideal detector counts what passes it.
    pub relative_area: f64,
    /// The computed partition coefficient that put the peak there.
    pub partition_k: f64,
    /// KID-9: the same K read as a paper strip reads it — the fraction of
    /// the solvent front's distance this solute travels. A column and a
    /// paper plate are one separation reported two ways, so both numbers
    /// come from one coefficient and cannot disagree.
    #[serde(default)]
    pub rf: f64,
}

/// One solid population's computed travel during a centrifuge run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CentrifugeSeparation {
    pub species: SpeciesId,
    pub particle_diameter_um: f64,
    pub particle_size_assumed: bool,
    pub particle_density_kg_m3: f64,
    pub terminal_speed_m_s: f64,
    pub distance_m: f64,
    pub separated_fraction: f64,
    pub direction: crate::centrifuge::SeparationDirection,
}

/// What one step produced. Everything user-visible derives from this.
/// Why a refusal is a refusal — the kind of gap, beside the sentence.
///
/// `NotYetModeled` carried its subject as prose and nothing else. That reads
/// well and groups not at all: three refusals mentioning water can be three
/// different problems, and the only way to ask "are these the same gap" was
/// to match sentences, which is the defect this programme has spent its time
/// removing everywhere else. The prose stays exactly as it was — it is what a
/// learner reads — and this sits next to it for everything that is not a
/// learner.
///
/// # This is for grouping and diagnosis. It is NOT for scoring.
///
/// Do not key a coverage rule, a disposition or any other verdict on it.
///
/// The reason is specific rather than stylistic. PR #362 tried to decide
/// whether a corpus row had been answered by looking at which event KINDS a
/// step emitted. It moved `mat-096`, which really does answer its question,
/// and `mat-099`, which does not — the iron rusts anyway and the zinc does
/// nothing, so the row demonstrates the opposite of "galvanizing protects
/// iron". Both rows emit the same events. `mat-003` and `mat-006` emit
/// BYTE-IDENTICAL event streams and differ only in what the prompt asks.
///
/// It was closed unmerged, and the sentence worth carrying forward is this:
/// the change shrank the missing column and therefore looked like progress.
/// A cause id makes exactly that mistake easier to make and harder to see,
/// because it looks principled. Deciding whether a question was answered
/// needs the QUESTION, which lives in the prompt and not in the engine.
///
/// If you are reading this because you want to key something on it: the
/// thing you actually want is for the prompt to say what it is asking about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotModelledCause {
    /// No aqueous solution has been characterised, so an instrument that
    /// reads one has nothing to read.
    NoSolution,
    /// The operation is modelled; the vessel simply does not hold what it
    /// needs. Nothing to evaporate, no substrate for the verb, an empty
    /// beaker under the hydrometer. Not a gap in the lab at all, which is
    /// exactly why it is worth being able to tell apart from one.
    NothingToActOn,
    /// No wired solver covers this state at all.
    NoSolver,
    /// The chemistry is right and the SPEED of it is not modelled.
    RateNotModelled,
    /// A model was asked outside the range it is parameterised for.
    ModelBoundary,
    /// The registry carries no reviewed value for a quantity this needs.
    NoReviewedDatum,
    /// A phase or oxidation state the databases know about is absent from
    /// this lab's registry, so nothing can form, dissolve or be named as it.
    PhaseNotInRegistry,
    /// The substance has no aqueous role that any shipped database can
    /// speciate.
    NotSpeciated,
    /// The matter exists and there is no modelled route between where it is
    /// and where the question looks — dissolved gas and a headspace, say.
    NoTransportPath,
    /// The vessel's boundary cannot do what the operation needs.
    BoundaryMismatch,
    /// A curated table has no row for this, and the general case is not
    /// derivable.
    NotParameterised,
    /// No shipped thermodynamic database defines the species at all, so no
    /// registry entry and no wiring can rescue it.
    ///
    /// Distinct from `PhaseNotInRegistry`, and the distinction is the whole
    /// value of the row: that one is in this lab's gift and this one is
    /// not. Hypochlorite is the example — searched by name across every
    /// `.dat` vendored with iphreeqc, and not one defines it — as is
    /// malate, and sodium acetate as a solid. A reader who groups by cause
    /// can tell "we have not got to it" from "nobody has".
    NotInAnyDatabase,
    /// Recorded before this field existed.
    ///
    /// Exists ONLY so that `serde(default)` can load an operator log or a
    /// golden fixture written earlier. New code must never construct it:
    /// if you find yourself reaching for it, the honest move is a new
    /// variant naming the actual cause. It is deliberately not a general
    /// `Other`, because an `Other` becomes the drawer everything is swept
    /// into and the grouping stops meaning anything. (The trap named by
    /// kerotakis-5f, who hit the serialisation half of it on `ElutedPeak`
    /// the same week.)
    #[default]
    Unclassified,
}

impl NotModelledCause {
    /// A stable kebab-case id, following the safety rule ids. Stable across
    /// releases: it is what a reader groups by.
    pub fn id(self) -> &'static str {
        match self {
            Self::NoSolution => "no-solution",
            Self::NothingToActOn => "nothing-to-act-on",
            Self::NoSolver => "no-solver",
            Self::RateNotModelled => "rate-not-modelled",
            Self::ModelBoundary => "model-boundary",
            Self::NoReviewedDatum => "no-reviewed-datum",
            Self::PhaseNotInRegistry => "phase-not-in-registry",
            Self::NotSpeciated => "not-speciated",
            Self::NoTransportPath => "no-transport-path",
            Self::BoundaryMismatch => "boundary-mismatch",
            Self::NotParameterised => "not-parameterised",
            Self::NotInAnyDatabase => "not-in-any-database",
            Self::Unclassified => "unclassified",
        }
    }
}

/// What a plastic is doing at the temperature it is being held at.
///
/// Three states and no fourth: a polymer object is rigid, or it has gone
/// soft enough to reshape, or it has decomposed. The bench claims nothing
/// between them — no viscosity, no rate of flow, no degree of cure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PolymerState {
    /// Below everything: it holds its shape.
    Rigid,
    /// Above the softening point and below decomposition: the chains
    /// slide, so it can be moulded, and cooling sets it in the new shape.
    Softened,
    /// Past the decomposition temperature. This one does not undo.
    Charred,
}

impl PolymerState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rigid => "rigid",
            Self::Softened => "softened",
            Self::Charred => "charred",
        }
    }
}

/// A step that never needed to chunk its delivery took one pass. Logs
/// written before chunked heating existed carry no `passes` field at all,
/// and one is what they meant.
pub(super) fn one_pass() -> u32 {
    1
}

/// A run that lost none of its charge to a side reaction. Logs written
/// before current efficiency was carried described exactly that case, so
/// reading them as fully efficient is what they meant.
pub(super) fn unit_efficiency() -> f64 {
    1.0
}

/// Omit the field when nothing was lost, so the common run serialises
/// byte-for-byte as it did before the field existed.
pub(super) fn is_unit_efficiency(value: &f64) -> bool {
    (*value - 1.0).abs() < 1e-12
}

/// Which of the six phase transitions a [`Event::StateChanged`] is.
///
/// It is a function of `from` and `to`, and it is on the wire anyway. The
/// reason is a real defect rather than convenience: a renderer reading
/// `to: gas` drew a rolling boil, and dry ice going straight to fog is a
/// `to: gas` that has no liquid, no bubbles and no plateau to hold. Naming
/// the route makes "solid to gas" impossible to mistake for a boil without
/// asking every client to reimplement the same two-line table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseTransition {
    /// Solid to liquid.
    Melting,
    /// Liquid to solid.
    Freezing,
    /// Liquid to gas.
    Boiling,
    /// Gas to liquid.
    Condensation,
    /// Solid straight to gas — dry ice, ammonium chloride, iodine.
    Sublimation,
    /// Gas straight to solid: the crust on the cool end of the tube.
    Deposition,
}

impl PhaseTransition {
    /// The transition between two phases, or `None` where they are the
    /// same phase or the pair is not a transition this bench names.
    /// `Aqueous` is read as the liquid it is dissolved in.
    pub fn between(from: Phase, to: Phase) -> Option<Self> {
        let settle = |p: Phase| match p {
            Phase::Aqueous => Phase::Liquid,
            other => other,
        };
        match (settle(from), settle(to)) {
            (Phase::Solid, Phase::Liquid) => Some(Self::Melting),
            (Phase::Liquid, Phase::Solid) => Some(Self::Freezing),
            (Phase::Liquid, Phase::Gas) => Some(Self::Boiling),
            (Phase::Gas, Phase::Liquid) => Some(Self::Condensation),
            (Phase::Solid, Phase::Gas) => Some(Self::Sublimation),
            (Phase::Gas, Phase::Solid) => Some(Self::Deposition),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Melting => "melting",
            Self::Freezing => "freezing",
            Self::Boiling => "boiling",
            Self::Condensation => "condensation",
            Self::Sublimation => "sublimation",
            Self::Deposition => "deposition",
        }
    }
}

/// Why an ignition source found nothing to take.
///
/// Different absences, and a learner is doing a different experiment
/// in each: a beaker of water was never going to burn, a candle in a
/// nitrogen purge has fuel and no air, warm diesel is fuel and air and
/// merely cool, and the fourth is the bench saying it does not know. They
/// are told apart so a client can draw the one that happened; drawing all
/// four the same way is what "nothing happens" already did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DidNotIgniteReason {
    /// Nothing present is on either fuel table — neither the vapours
    /// `combustion::GAS_AUTOIGNITION` gates nor the curated
    /// `combustion::FUELS`. Water is the plain case.
    NoFuel,
    /// There is a fuel, and the gas around it cannot carry a flame: the
    /// oxygen fraction is below `combustion::LIMITING_OXYGEN_FRACTION`,
    /// which is the same threshold `FlameStarved` reports against.
    NoOxygen,
    /// Fuel and air both, and the vessel simply is not hot enough — the
    /// case `Event::BelowAutoignition` states in full. `gap_k` says by
    /// how much.
    BelowAutoignition,
    /// A liquid fuel whose vapour, at this temperature, is too thin to
    /// light (`flash_point`). `gap_k` says how far below its flash point.
    BelowFlashPoint,
    /// The same of a fuel mixed with water, which is why its vapour is thin.
    /// `gap_k` is absent when no temperature below the boil would do.
    VapourTooThin,
    /// The only thing here that oxidises is a metal whose oxide gives far
    /// too little heat to keep it alight in air (`combustion::metal_flame_k`).
    SurfaceOnly,
    /// A chemistry solver examined the vessel and found no reaction, and
    /// none of the three readings above explains it. The default,
    /// because it is the reading that claims least — an older event with
    /// no `reason` on the wire is exactly this much known.
    #[default]
    NotModelled,
    /// The simulated match could not start the plain crystalline sugar.
    /// This is a material barrier, independent of the bulk temperature gap.
    SugarBarrier,
}

/// One species' share of a `Discarded` line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscardedPortion {
    pub species: SpeciesId,
    pub moles: Moles,
    pub phase: Phase,
}

/// How a vapour gets out of a liquid that does not boil.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VapourPath {
    /// Inside the bubbles of a gas.
    #[default]
    Bubbles,
    /// By the open surface, into the room's air.
    Surface,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractionSplit {
    pub species: SpeciesId,
    pub extracted: Moles,
    pub remaining: Moles,
    pub partition_k: f64,
    pub single_stage_efficiency: f64,
    pub staged_efficiency: f64,
    pub model: String,
    pub provenance: String,
}

/// A solute the extraction left entirely in the aqueous phase by a stated
/// rule, not by a measured coefficient.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetainedSolute {
    pub species: SpeciesId,
    pub moles: Moles,
    /// `ion_partition::ion_class`.
    pub class: String,
    pub rule: String,
    pub provenance: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialComponentAdded {
    pub species: SpeciesId,
    pub basis_amount: f64,
    pub moles: Moles,
}

/// One entry of the bench log: the operator plus what it produced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub step: usize,
    pub operator: Operator,
    pub events: Vec<Event>,
}
