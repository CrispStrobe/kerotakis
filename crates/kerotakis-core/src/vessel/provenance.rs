//! Aqueous speciation provenance, claim rendering, solvent activity provenance, and redox state.

use serde::{Deserialize, Serialize};

use crate::i18n::Locale;
use crate::phrase::Phrase;

/// One aqueous species in the true equilibrium distribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeciesDetail {
    /// PHREEQC species name (e.g. "Ag+", "AgCl", "CO3-2").
    pub name: String,
    /// mol/kgw.
    pub molality: f64,
    /// Thermodynamic activity; activity/molality is the activity
    /// coefficient γ.
    pub activity: f64,
}

/// What a provenance was told about its dataset or its model: a NAME, or
/// a SENTENCE with a name inside it.
///
/// The two are genuinely different things and the old signature could not
/// tell them apart, which is how this defect lasted. `NASA CEA thermo.inp`
/// and `kerotakis:combustion:curated-fuels-v1` are names: nothing in them
/// is translated, and a catalogue row over one would be a row inviting a
/// translator to change it. *wateq4f.dat plus USBM IC 9429
/// reference-temperature complexes, with the reviewed Sander HBr
/// gas-uptake slice* is a name with two English clauses welded to it, and
/// a German reader met both in English.
///
/// So a composer passes whichever it has, and this decides what that
/// means. A `Phrase` fills the English field by rendering ITSELF in the
/// source language — the property the whole split rests on, because it
/// makes one sentence where there would otherwise be two, and
/// `dataset_in(Locale::EN)` byte-identical to `dataset` by construction.
#[derive(Debug, Clone, PartialEq)]
pub enum Claim {
    /// A name. Printed in every language exactly as written.
    Name(String),
    /// A sentence, with its names in slots the catalogue never touches.
    Said(Phrase),
}

impl Claim {
    fn split(self) -> (String, Option<Phrase>) {
        match self {
            Claim::Name(name) => (name, None),
            Claim::Said(phrase) => (phrase.render(Locale::EN), Some(phrase)),
        }
    }
}

impl From<&str> for Claim {
    fn from(name: &str) -> Claim {
        Claim::Name(name.to_string())
    }
}

impl From<String> for Claim {
    fn from(name: String) -> Claim {
        Claim::Name(name)
    }
}

impl From<Phrase> for Claim {
    fn from(said: Phrase) -> Claim {
        Claim::Said(said)
    }
}

/// Where an answer came from, so any number can be traced: which engine,
/// which dataset, which model — and, where the dataset records it, the
/// literature its numbers came from (PLAN.md: offer different paths and be
/// open about where each came from).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    /// The solver that produced the answer, e.g. "PHREEQC (IPhreeqc)".
    pub engine: String,
    /// The dataset it consulted, e.g. "wateq4f.dat", in English.
    ///
    /// Kept as a finished string for the same reason [`Provenance::routing`]
    /// is: it has consumers that are not readers. `tools/chemistry-audit`
    /// files it beside the numbers it checked, and the dataset tests in
    /// `kerotakis-phreeqc` assert on it with `assert_eq!`. When
    /// `dataset_phrase` is present this is that recipe rendered in
    /// English, so every one of them sees exactly what it saw before.
    pub dataset: String,
    /// The model that dataset applies, e.g. "Pitzer specific-ion-interaction".
    ///
    /// **This field is read as a DECISION, not only as prose.**
    /// `solve.rs::solvent_activity_of` asks whether it starts with
    /// [`crate::states::ION_INTERACTION_MODEL_PREFIX`] to choose between
    /// the ion-interaction and the ideal colligative route, and a freezing
    /// point moves by degrees on the answer. So it stays English and stays
    /// byte-identical: `model_phrase` renders back to exactly this string
    /// in `Locale::EN`, which is the property that makes the split
    /// invisible to that branch.
    pub model: String,
    /// How the dataset itself documents its sources (a sample of the
    /// literature citations carried in the data file).
    #[serde(default)]
    pub dataset_sources: Vec<String>,
    /// Why this path was chosen over the alternatives, in English.
    ///
    /// Kept as a finished string because it has consumers that are not
    /// readers: `tools/chemistry-audit/analyse.py` files it verbatim as a
    /// `routing_claim` beside the numbers it checked, and three tests
    /// assert on what it says. Those want the SOURCE language and would be
    /// wrong to get German. **`kero explain` was listed here and should not
    /// have been** — it is a user-facing command and answers in the
    /// reader's language via [`Provenance::routing_in`] (owner's decision,
    /// 2026-09-18). It reads this field only in an English session, where
    /// the two are identical. When
    /// `routing_phrase` is present this is that recipe rendered in
    /// English, so every one of them sees exactly what it saw before.
    pub routing: String,
    /// The same sentence as a RECIPE — key, English source, typed slots —
    /// for the reader who does not read English.
    ///
    /// The routing line was the third instance of the defect #626 and
    /// #632 fixed one event along: prose welded shut inside a solver with
    /// `format!`, on a field that reaches a reader. A finished sentence on
    /// the wire is not an untranslated string, it is an untranslatable
    /// one, and no catalogue can get back the fact that "concentrated
    /// (~16.0 mol/kgw)" had a NUMBER in it.
    ///
    /// Optional and omitted on the wire when absent: a session saved
    /// before this field existed carries only the English, and
    /// [`Provenance::routing_in`] answers with it rather than with
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routing_phrase: Option<Phrase>,
    /// The dataset claim as a RECIPE — the file NAME in a slot, and the
    /// clauses welded around it as translatable text.
    ///
    /// The fifth instance of the defect `Inert.why` (#626),
    /// `NotYetModeled.what` (#632), `scene_vessel` (#628) and `routing`
    /// (#642) each were one field along. `dataset` was never one thing: it
    /// is a NAME — `wateq4f.dat`, and a name is never translated — with an
    /// English SENTENCE welded to it saying what this lab added to the
    /// vendored file and why. A German reader met that sentence in
    /// English in the middle of their own.
    ///
    /// The name travels in a [`crate::phrase::Slot::Text`], which is the
    /// slot that is never translated; the clauses are the template around
    /// it, which is.
    ///
    /// Absent where the dataset is a name and nothing else — `NASA CEA
    /// thermo.inp`, `kerotakis:combustion:curated-fuels-v1`. There is no
    /// sentence to translate there, and a catalogue row over a bare name
    /// would be a row inviting a translator to change one.
    ///
    /// Optional and omitted on the wire when absent, so a session saved
    /// before this field existed still loads and still answers in English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_phrase: Option<Phrase>,
    /// The model claim as a RECIPE — the model's NAME in a slot, its
    /// reliability range as a NUMBER in another, and the sentence between
    /// them as translatable text.
    ///
    /// The number is the half that could not survive as prose. *Davies
    /// equation (reliable to about I = 0.5 mol/kgw)* is a German *0,5*,
    /// and no catalogue over a finished string can know there was a
    /// decimal point in it to move.
    ///
    /// See [`Provenance::model`] for why the English field stays exactly
    /// where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_phrase: Option<Phrase>,
}

impl Provenance {
    /// A provenance whose sentences are recipes.
    ///
    /// Each of `routing`, `dataset` and `model` is filled by rendering its
    /// recipe in the SOURCE language, which is the property that makes
    /// this change invisible to every consumer that reads the string: the
    /// English is generated from the same template it used to be written
    /// as, so there is one sentence and not two.
    ///
    /// `dataset` and `model` take a [`Claim`], because unlike the routing
    /// they are sometimes a NAME and nothing else — `NASA CEA thermo.inp`
    /// — and a name is not a sentence to be translated. A `&str` call site
    /// says "this is a name" by passing one; a composer that has built a
    /// recipe passes the [`Phrase`].
    #[must_use]
    pub fn new(
        engine: impl Into<String>,
        dataset: impl Into<Claim>,
        model: impl Into<Claim>,
        dataset_sources: Vec<String>,
        routing: Phrase,
    ) -> Provenance {
        let (dataset, dataset_phrase) = dataset.into().split();
        let (model, model_phrase) = model.into().split();
        Provenance {
            engine: engine.into(),
            dataset,
            model,
            dataset_sources,
            routing: routing.render(Locale::EN),
            routing_phrase: Some(routing),
            dataset_phrase,
            model_phrase,
        }
    }

    /// Which dataset answered, in the reader's language.
    #[must_use]
    pub fn dataset_in(&self, locale: Locale) -> String {
        self.dataset_phrase
            .as_ref()
            .map_or_else(|| self.dataset.clone(), |phrase| phrase.render(locale))
    }

    /// Which model it applies, in the reader's language.
    #[must_use]
    pub fn model_in(&self, locale: Locale) -> String {
        self.model_phrase
            .as_ref()
            .map_or_else(|| self.model.clone(), |phrase| phrase.render(locale))
    }

    /// Replace the routing with a recipe, keeping the English in step.
    ///
    /// For the solvers that ADD to a routing another solver wrote — the
    /// electrode pass in `displacement.rs` nests the aqueous one inside
    /// its own clause rather than pushing a string onto it.
    pub fn say_routing(&mut self, routing: Phrase) {
        self.routing = routing.render(Locale::EN);
        self.routing_phrase = Some(routing);
    }

    /// The routing this provenance carries, ready to nest inside another
    /// solver's clause.
    ///
    /// A provenance built before the recipe existed, or read back from an
    /// older save, has only the English, and it travels in a TEXT slot —
    /// which is honest: the engine cannot translate a sentence it did not
    /// compose, and a made-up key over a string it cannot parse would be
    /// a row no translator could ever fill.
    #[must_use]
    pub fn routing_slot(&self) -> crate::phrase::Slot {
        self.routing_phrase.clone().map_or_else(
            || crate::phrase::Slot::text(self.routing.clone()),
            crate::phrase::Slot::phrase,
        )
    }

    /// Why this path was chosen, in the reader's language.
    #[must_use]
    pub fn routing_in(&self, locale: Locale) -> String {
        self.routing_phrase
            .as_ref()
            .map_or_else(|| self.routing.clone(), |phrase| phrase.render(locale))
    }

    /// The name of the slot a dataset recipe puts its FILE in.
    ///
    /// One name, shared by the composer and by [`Provenance::dataset_file`],
    /// so the reader and the writer cannot drift apart silently.
    pub const DATASET_FILE_SLOT: &'static str = "file";

    /// The dataset's FILE, without the prose welded to it.
    ///
    /// **This now ASKS the recipe rather than cutting up the sentence.**
    /// It was a whitespace scan when `dataset` was a finished string and
    /// the first token was the best guess available (#653). The recipe
    /// carries the file in a named [`crate::phrase::Slot::Text`], so the
    /// name comes back because it was put there, not because English
    /// happens to put the noun first — and the composer can now say
    /// *vendored USGS phreeqc.dat* without LV1 announcing "vendored".
    ///
    /// The scan stays as the fallback, and has two real callers: a
    /// provenance whose dataset is a bare NAME and carries no recipe at
    /// all (`kerotakis:combustion:curated-fuels-v1` comes back whole), and
    /// a session saved before the recipe existed, which is owed the answer
    /// it had.
    ///
    /// Used where the rest of the sentence would be actively wrong: the
    /// LV1 register, which is the one a nine-year-old reads, and which
    /// would otherwise meet an English clause in the middle of a German
    /// line.
    #[must_use]
    pub fn dataset_file(&self) -> &str {
        if let Some(file) = self
            .dataset_phrase
            .as_ref()
            .and_then(|phrase| phrase.text_slot(Provenance::DATASET_FILE_SLOT))
        {
            return file;
        }
        self.dataset
            .split_whitespace()
            .next()
            .unwrap_or(self.dataset.as_str())
            .trim_end_matches(',')
    }

    /// What makes this the SAME answer as another provenance, for a caller
    /// that has to decide whether the source of a vessel's numbers has
    /// moved.
    ///
    /// Which engine, which dataset, which model, and which REASONS the
    /// router gave — see [`Provenance::source_key`] for what the last of
    /// those means and why it is not the rendered sentence.
    ///
    /// Deliberately not `PartialEq` on the whole record:
    /// `dataset_sources` is a citation list that travels with the dataset
    /// and cannot move without `dataset` moving.
    #[must_use]
    pub fn same_source_as(&self, other: &Provenance) -> bool {
        self.source_key() == other.source_key()
    }

    /// The same comparison as [`Provenance::same_source_as`], as a value a
    /// caller can hold on to after the provenance itself has gone.
    ///
    /// The routing enters as its SHAPE ([`crate::phrase::Phrase::shape`]),
    /// not as a rendered sentence — the recipe's keys, its nesting, and
    /// every name in it, with the measurements taken out. Two reasons to
    /// do it that way, and the first is the one that matters:
    ///
    /// * **A number moving inside a reason is not a new reason.** The
    ///   concentrated-brine route says *chosen because the solution is
    ///   concentrated (~16.0 mol/kgw)*, and that number moves with every
    ///   spoonful of salt. Comparing rendered text would report a routing
    ///   change on every step of the lesson that adds salt, which is the
    ///   noise `Event::SolutionRouted` exists to avoid.
    /// * It is locale-free by construction. A reader switching to German
    ///   has not changed which dataset answers their beaker.
    ///
    /// A provenance old enough to have no recipe falls back to its
    /// English, which is all it has, and compares honestly against
    /// another of its own kind.
    ///
    /// `\u{1f}` — ASCII unit separator — because it is the one byte that
    /// cannot occur in a dataset name, a model name or a phrase key, so
    /// two different provenances cannot collide by having their fields
    /// land on the same concatenation.
    #[must_use]
    pub fn source_key(&self) -> String {
        let routing = self
            .routing_phrase
            .as_ref()
            .map_or_else(|| self.routing.clone(), crate::phrase::Phrase::shape);
        [
            self.engine.as_str(),
            self.dataset.as_str(),
            self.model.as_str(),
            routing.as_str(),
        ]
        .join("\u{1f}")
    }
}

/// How much of a vessel's liquid composition a [`SolutionInfo`] describes.
///
/// Most engines speciate the represented solution as a whole. A
/// solvent-only record is deliberately narrower: it provides water's own
/// autoionisation state for instruments while leaving neutral or insoluble
/// spectators outside that calculation. Consumers that decide whether an
/// unmodelled-material diagnostic is still owed must be able to tell those
/// cases apart without parsing provenance prose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolutionScope {
    #[default]
    Complete,
    SolventOnly,
}

impl SolutionScope {
    fn is_complete(scope: &Self) -> bool {
        matches!(scope, Self::Complete)
    }
}

/// What an aqueous solver last computed about this vessel's solution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolutionInfo {
    /// Whether the numbers cover the represented solution or only the
    /// solvent. Omitted on the wire for the historical complete case.
    #[serde(default, skip_serializing_if = "SolutionScope::is_complete")]
    pub scope: SolutionScope,
    /// Solvent mass used by the native species distribution, in kg.
    /// Distinct from the solvent in the reconstructed analytical inventory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solvent_kg: Option<f64>,
    /// Native total molality of aqueous species other than water, before the
    /// species rows are rounded for presentation. None on historical records;
    /// consumers then sum the reported rows exactly as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particle_molality: Option<f64>,
    /// Electron activity, −log a(e⁻): the redox axis.
    ///
    /// pe is to electrons what pH is to protons, and the symmetry is worth
    /// making visible rather than describing. A solution has an acidity and
    /// an oxidising power, and school chemistry teaches the first at length
    /// while leaving the second as a table of standard potentials to
    /// memorise. This is computed on every solve; it was simply being
    /// thrown away.
    #[serde(default)]
    pub pe: Option<f64>,
    /// How each redox-active element is split between its oxidation
    /// states. Empty when nothing in the beaker has a redox chemistry.
    ///
    /// This is the observable a redox experiment is *for*: not "there is
    /// iron", but "half of it is iron(II) and half is iron(III)". School
    /// chemistry teaches acidity at length and leaves oxidation state as a
    /// table of standard potentials to memorise, largely because the split
    /// is invisible without an engine to compute it.
    #[serde(default)]
    pub redox: Vec<RedoxState>,
    pub ph: f64,
    /// Ionic strength, mol/kgw.
    pub ionic_strength: f64,
    /// Full species distribution (molality > 1e-9), descending. The expert
    /// register's raw material; empty when the solver did not report it.
    #[serde(default)]
    pub species: Vec<SpeciesDetail>,
    /// Where this answer came from.
    #[serde(default)]
    pub provenance: Option<Provenance>,
    /// A SECOND speciation, run on an ion-interaction dataset for one
    /// number the first one could not supply: the solvent's activity.
    ///
    /// `None` is the ordinary case and means exactly one solve produced
    /// this record — either the dataset in `provenance` was already an
    /// ion-interaction model, in which case its own `H2O` row IS the
    /// activity and nothing further was asked, or the solution was outside
    /// the band where a second opinion is worth an engine call. `Some` is
    /// the only way to tell from outside that this vessel cost two solves,
    /// and it names the dataset the activity came from, which is not the
    /// dataset the pH and the speciation came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solvent_activity: Option<SolventActivityProvenance>,
}

/// The solvent activity a second, ion-interaction speciation reported, with
/// enough of the state it solved at to turn it back into an osmotic
/// coefficient.
///
/// φ is `−ln a_w / (M_w·Σm)` at the molality that speciation itself solved
/// at, so the molality and the ionic strength travel WITH the activity
/// rather than being re-derived from the other dataset's answer by whoever
/// reads it — the two datasets do not agree about either, and pairing one's
/// a_w with the other's Σm is the mistake this field exists to make
/// impossible. See `states::SolventActivity::from_speciation`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolventActivityProvenance {
    /// The dataset asked for the activity, e.g. "vendored USGS pitzer.dat",
    /// in English. See [`Provenance::dataset`] for why the English stays.
    pub dataset: String,
    /// The model that dataset applies. English, and
    /// [`SolventActivityProvenance::model_phrase`] renders back to it.
    pub model: String,
    /// The dataset claim as a recipe — see [`Provenance::dataset_phrase`].
    ///
    /// This half of the second speciation reaches a reader twice: on
    /// `kero explain`'s solvent-activity line, and NESTED inside the
    /// aqueous routing sentence, which says *the solvent's activity is …
    /// from a second speciation … on {dataset} ({model})*. Both were
    /// English inside a German paragraph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_phrase: Option<Phrase>,
    /// The model claim as a recipe — see [`Provenance::model_phrase`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_phrase: Option<Phrase>,
    /// a_w: the `H2O` row of that dataset's species distribution.
    pub water_activity: f64,
    /// Dissolved particle molality in THAT solve, mol/kgw.
    pub particle_molality: f64,
    /// Ionic strength in THAT solve, mol/kgw.
    pub ionic_strength: f64,
}

impl SolventActivityProvenance {
    /// Which dataset answered for the solvent, in the reader's language.
    #[must_use]
    pub fn dataset_in(&self, locale: Locale) -> String {
        self.dataset_phrase
            .as_ref()
            .map_or_else(|| self.dataset.clone(), |phrase| phrase.render(locale))
    }

    /// Which model it applies, in the reader's language.
    #[must_use]
    pub fn model_in(&self, locale: Locale) -> String {
        self.model_phrase
            .as_ref()
            .map_or_else(|| self.model.clone(), |phrase| phrase.render(locale))
    }

    /// The dataset claim ready to NEST inside another solver's clause.
    ///
    /// The aqueous routing sentence names the second dataset inside
    /// itself. It travelled as [`crate::phrase::Slot::Text`] — correct
    /// while the value was a name, wrong the moment it was a name with a
    /// sentence on it — and travels as the recipe now, falling back to
    /// text for a provenance built before the recipe existed.
    #[must_use]
    pub fn dataset_slot(&self) -> crate::phrase::Slot {
        self.dataset_phrase.clone().map_or_else(
            || crate::phrase::Slot::text(self.dataset.clone()),
            crate::phrase::Slot::phrase,
        )
    }

    /// The model claim ready to nest — see
    /// [`SolventActivityProvenance::dataset_slot`].
    #[must_use]
    pub fn model_slot(&self) -> crate::phrase::Slot {
        self.model_phrase.clone().map_or_else(
            || crate::phrase::Slot::text(self.model.clone()),
            crate::phrase::Slot::phrase,
        )
    }
}

/// One oxidation state of one element, and how much of it there is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RedoxState {
    /// "Fe", "Mn".
    pub element: String,
    /// The oxidation number: +2, +3, +7, −3.
    pub oxidation: i32,
    /// mol/kgw.
    pub molality: f64,
}

impl RedoxState {
    /// The state in the notation chemists read: `Fe(III)`.
    pub fn label(&self) -> String {
        format!("{}({})", self.element, roman(self.oxidation))
    }
}

/// Roman numerals, as oxidation states are written. Negative states are
/// written with a sign — nitrogen(−III) — because the Romans had no use
/// for them and chemists do.
fn roman(n: i32) -> String {
    let sign = if n < 0 { "−" } else { "" };
    let mut v = n.unsigned_abs();
    if v == 0 {
        return "0".to_string();
    }
    let table = [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut out = String::new();
    for (value, sym) in table {
        while v >= value {
            out.push_str(sym);
            v -= value;
        }
    }
    format!("{sign}{out}")
}

impl SolutionInfo {
    /// Redox potential in volts, from pe.
    ///
    /// Eh = pe · 2.303·R·T/F — the same quantity in the units a voltmeter
    /// reads, which is how electrochemistry is taught and measured. The
    /// factor is temperature-dependent (0.05916 V at 25 °C), so it takes
    /// the temperature rather than assuming room conditions.
    pub fn eh_volts(&self, temperature_k: f64) -> Option<f64> {
        self.pe
            .map(|pe| pe * crate::relations::nernst_slope(crate::units::Kelvin(temperature_k)))
    }
}
