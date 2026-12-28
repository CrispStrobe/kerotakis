//! Register rendering: one event stream, three voices. Deterministic
//! templates over solver output — never a language model (PLAN.md).
//!
//! The solver has no idea who is asking; this module is the only place that
//! does.

mod apparatus;
mod combustion;
mod gas;
mod instruments;
mod materials;
mod observations;
mod reactions;
mod separations;
mod solution;
mod supplies;
mod temperature;

use crate::i18n::Locale;
use serde::{Deserialize, Serialize};

use crate::ops::{Event, Instrument};
use crate::species::Phase;
use crate::species::{self, SpeciesId};
use crate::vessel::{Headspace, SolutionInfo, Vessel};

/// How much detail an answer is rendered with.
///
/// Deliberately a *number*, not a set of named audiences: ages and labels
/// like "child" bake in an assumption about who a level is for, and the
/// levels want to multiply later (a level between equations and full
/// numerics, say). Adding one means adding a match arm where the wording
/// genuinely differs — everything unspecified inherits the nearest level
/// below, so nothing has to be rewritten to make room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Register(pub u8);

impl Register {
    /// Plain observation: what you would see and say.
    pub const LV1: Register = Register(1);
    /// Equations, names and quantities.
    pub const LV2: Register = Register(2);
    /// Full numeric detail, models and provenance.
    pub const LV3: Register = Register(3);

    pub fn level(self) -> u8 {
        self.0
    }

    /// Parse `lv2`, `2`, or `level2`. Unknown input is an error rather
    /// than a silent default: rendering at the wrong level is the kind of
    /// mistake nobody notices.
    pub fn parse(text: &str) -> Option<Register> {
        let t = text.trim().to_ascii_lowercase();
        let digits = t
            .trim_start_matches("level")
            .trim_start_matches("lv")
            .trim_start_matches('l');
        digits.parse::<u8>().ok().filter(|n| *n >= 1).map(Register)
    }
}

impl Default for Register {
    fn default() -> Self {
        Register::LV2
    }
}

impl std::fmt::Display for Register {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "lv{}", self.0)
    }
}

/// Keep ordinary classroom quantities easy to scan while never displaying a
/// real non-zero amount as zero. Scientific notation is reserved for values
/// below half a unit in the requested final decimal place.
fn quantity(value: f64, decimals: usize) -> String {
    let rounds_to_zero = value != 0.0 && value.abs() < 0.5 * 10_f64.powi(-(decimals as i32));
    if rounds_to_zero {
        format!("{value:.3e}")
    } else {
        format!("{value:.decimals$}")
    }
}

/// An amount and its unit, in a form that never shows a real quantity as
/// zero.
///
/// Four decimals is the right resolution for a classroom amount and the
/// wrong one for a trace. Electrolysing for a few seconds makes 3.9e-5 mol
/// of oxygen and the bench printed "0.0000 mol oxygen ↑" — a measurement
/// of nothing, in the same breath as the bubbles it is counting; a sealed
/// vessel reported "0.0000 mol carbon dioxide formed" while its pressure
/// rose. `quantity` already refuses to print a real amount as zero, but
/// its answer is scientific notation, which is the register of a lab book
/// rather than of the two levels a learner reads.
///
/// So below a hundredth of the base unit the amount moves to the largest
/// SI prefix that puts it at 1 or above, and is shown to three significant
/// figures — 39.0 µmol, 4.71 mmol, 812 nmol — which is how a chemist says
/// it out loud. At or above a hundredth nothing changes: the four decimals
/// the lessons are pinned to.
///
/// The unit travels WITH the number rather than being a literal in the
/// sentence, because the prefix is part of it; every template that used to
/// write `{moles} mol` now writes `{moles}`, in English and in German.
fn si_amount(locale: Locale, value: f64, unit: &str) -> String {
    let magnitude = value.abs();
    if magnitude == 0.0 || magnitude >= 0.01 {
        return format!("{} {unit}", locale.number(format!("{value:.4}")));
    }
    // The prefix that lands the number in [1, 1000). Picometres of
    // substance is the floor: below that the amount is not a quantity a
    // bench has any business naming, and it still reads rather than
    // vanishing.
    let (scale, prefix) = if magnitude >= 1e-3 {
        (1e3, "m")
    } else if magnitude >= 1e-6 {
        (1e6, "µ")
    } else if magnitude >= 1e-9 {
        (1e9, "n")
    } else {
        (1e12, "p")
    };
    let scaled = value * scale;
    let decimals = match scaled.abs() {
        s if s >= 100.0 => 0,
        s if s >= 10.0 => 1,
        _ => 2,
    };
    format!(
        "{} {prefix}{unit}",
        locale.number(format!("{scaled:.decimals$}"))
    )
}

/// A mole amount, unit included. See [`si_amount`].
fn moles_amount(locale: Locale, value: f64) -> String {
    si_amount(locale, value, "mol")
}

/// A mass in grams, unit included. See [`si_amount`].
fn grams_amount(locale: Locale, value: f64) -> String {
    si_amount(locale, value, "g")
}

/// Render a share without rounding partial extraction to absence or completion.
fn extraction_percent(locale: Locale, fraction: f64) -> String {
    let percent = if fraction == 0.0 {
        "0".to_string()
    } else if fraction == 1.0 {
        "100".to_string()
    } else if fraction > 0.0 && fraction < 0.0001 {
        "<0.01".to_string()
    } else if fraction < 1.0 && fraction > 0.9999 {
        ">99.99".to_string()
    } else {
        format!("{:.2}", fraction * 100.0)
    };
    locale.number(percent)
}

// ── The tables a coverage gate can walk ──────────────────────────────
//
// Four vocabularies below were written inline as `match` arms, which is
// the clearest way to read them at the call site and the one shape a test
// cannot enumerate. They are functions now for exactly one reason: so
// `tests/i18n_coverage.rs` can ask the engine what words it is able to
// emit, instead of a person maintaining a second list beside them.
//
// That matters more here than the tidiness would justify. Every one of
// these falls back to English per term, silently, so a word added to one
// of these tables without German renders in English inside a German
// sentence and nothing anywhere reports it. Walking the table is the only
// defence that survives someone adding an instrument in a hurry.

/// The catalogue key naming a phase — `phase.aqueous`.
///
/// `{:?}` printed "Liquid" in every language, which is how this started.
pub fn phase_key(phase: Phase) -> &'static str {
    match phase {
        Phase::Aqueous => "phase.aqueous",
        Phase::Liquid => "phase.liquid",
        Phase::Solid => "phase.solid",
        Phase::Gas => "phase.gas",
    }
}

/// The English a phase falls back to when a language has not named it.
pub fn phase_english(phase: Phase) -> &'static str {
    match phase {
        Phase::Aqueous => "Aqueous",
        Phase::Liquid => "Liquid",
        Phase::Solid => "Solid",
        Phase::Gas => "Gas",
    }
}

/// What the journal calls an instrument, in English.
///
/// This English IS the catalogue key — `instrument.pH meter` — the same
/// lookup-by-value the species and glassware tables use, so an instrument
/// nobody has translated reads in English inside a German sentence rather
/// than disappearing from it.
pub fn instrument_name(instrument: Instrument) -> &'static str {
    match instrument {
        Instrument::Thermometer => "thermometer",
        Instrument::Balance => "balance",
        Instrument::PhMeter => "pH meter",
        Instrument::Eyes => "eyes",
        Instrument::PressureGauge => "pressure gauge",
        Instrument::VolumeMeter => "volume meter",
        Instrument::ConductivityMeter => "conductivity meter",
        // Not "hydrometer": that is the instrument for a liquid, and
        // this one also answers for a dry solid, where the real apparatus
        // is a balance and a measuring cylinder. `measure v1 hydrometer`
        // still reaches it, because that is what a learner will type.
        Instrument::Densitometer => "density meter",
        Instrument::Spectrophotometer => "spectrophotometer",
        Instrument::Calorimeter => "calorimeter",
        // The column never emits a scalar Measured — it reports a peak
        // table via Chromatographed — but the name must exist.
        Instrument::Chromatograph => "chromatograph",
        Instrument::GeigerCounter => "Geiger counter",
        Instrument::MeltingPointApparatus => "melting-point apparatus",
        Instrument::BoilingPointApparatus => "boiling-point apparatus",
    }
}

/// The verb for a phase change, in English.
///
/// English builds these from a table and drops them into a translated
/// sentence, so German needs its own — gefror, schmolz, siedete — and a
/// table is where they belong. A suffix rule cannot inflect a German verb.
pub fn phase_change_verb(from: Phase, to: Phase) -> &'static str {
    match (from, to) {
        (Phase::Liquid, Phase::Solid) => "froze",
        (Phase::Solid, Phase::Liquid) => "melted",
        (Phase::Liquid, Phase::Gas) => "boiled",
        (Phase::Gas, Phase::Liquid) => "condensed",
        _ => "changed state",
    }
}

/// What a precipitate or a plating LOOKS like, in the reader's language.
///
/// The registry's `appearance` — "pale blue", "white crystalline powder" —
/// was dropped straight into a translated sentence, so a German reader got
/// "Ein white Feststoff erscheint am Boden". The colour is most of what
/// that sentence is FOR, so leaving it English loses the observation and
/// keeps the grammar.
///
/// German cannot inflect these as attributive adjectives — "weiß" before
/// "Feststoff" needs an ending, and "weißes kristallines Pulver" cannot
/// take one at all — so the German sentences carry the word as a free
/// apposition in parentheses and the table stays uninflected.
///
/// `None` is a species the registry does not describe; "new" is the word
/// English used for it, and it is looked up like any other.
///
/// The English sentences bring a noun of their own, so "white crystals" lends
/// them its "white" only.
fn appearance_word(appearance: Option<&'static str>, locale: Locale) -> &'static str {
    let english = appearance.unwrap_or("new");
    locale
        .lookup(&format!("appearance.{english}"))
        .unwrap_or_else(|| {
            [" crystals", " powder", " solid", " grains"]
                .iter()
                .find_map(|noun| english.strip_suffix(noun))
                .unwrap_or(english)
        })
}

/// "An orange solid", "A white solid". Only the English sentences ask for it.
fn article(word: &str) -> &'static str {
    match word.chars().next() {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "An",
        _ => "A",
    }
}

/// An organic equation with its word-like registry keys (`ethyl_acetate`)
/// read out as names in the reader's language; formulas stay formulas.
fn organic_equation(locale: Locale, equation: &str) -> String {
    equation
        .split(' ')
        .map(|token| {
            if token.starts_with(|c: char| c.is_ascii_lowercase()) || token.contains('_') {
                let id = SpeciesId::new(token);
                if crate::species::lookup(&id).is_some() {
                    return species_name(locale, &id).to_string();
                }
            }
            token.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// An organic reaction family's name in the reader's language.
fn organic_reaction_name(locale: Locale, name: &str) -> String {
    match name {
        "fischer-esterification" => locale.fill(
            "reaction.fischer-esterification",
            "Fischer esterification",
            &[],
        ),
        "alkaline-ester-hydrolysis" => locale.fill(
            "reaction.alkaline-ester-hydrolysis",
            "alkaline ester hydrolysis",
            &[],
        ),
        "alkene-bromination" => locale.fill(
            "reaction.alkene-bromination",
            "addition of bromine to the double bond",
            &[],
        ),
        other => other.to_string(),
    }
}

/// What a species is called in the reader's language.
///
/// The species catalogue is the engine's, so its German belongs to the
/// engine too — but only where a language has actually named a species.
/// An unnamed one reads in English inside a German line rather than
/// falling back to its formula, which nobody asked for.
///
/// This is a FUNCTION rather than the two lines it replaces because the
/// two lines were the bug. Every arm that names a substance wrote
/// `species::lookup(id).map(|d| d.name)` — the catalogue's ENGLISH — and
/// roughly half of them then forgot the `locale.lookup` beside it. The
/// forgetting is invisible: the fallback is per term, so the English name
/// simply appears inside the German sentence and no gate anywhere
/// reports it. That is how "0,0108 mol carbon dioxide gebildet und
/// verbleibt im geschlossenen Gasraum" reached a German reader.
///
/// With one function there is nothing left to forget, and a grep for
/// `\.name` in this file is a real check rather than a hint.
/// The name of a substance leaving or standing as a gas. Two of them share a
/// registry row with their solution, whose name does not fit the gas.
fn gas_name(locale: Locale, id: &SpeciesId) -> &str {
    let english = match id.0.as_str() {
        "HCl" => "hydrogen chloride",
        "NH3" => "ammonia",
        _ => return species_name(locale, id),
    };
    locale
        .lookup(&format!("species.{english}"))
        .unwrap_or(english)
}

fn species_name(locale: Locale, id: &SpeciesId) -> &str {
    let english = species::english_name(id.0.as_str());
    locale
        .lookup(&format!("species.{english}"))
        .unwrap_or(english)
}

/// A material is named by its recipe, and the recipe already ships the
/// German.
///
/// `Event::Added` has gone through [`species_name`] since it existed, which
/// is why a German lesson reads "Du gibst Citronensäure in v1." Every event
/// that names a *material* printed the key the script typed instead, so the
/// next line of the same lesson read "Du gibst baking_soda in v1." and a
/// bottle of vinegar announced itself as "white vinegar 5 percent".
///
/// No translation is authored here. The registry's 132 recipes each carry
/// `aliases.de`, because the parser has always accepted German input; the
/// renderer simply never asked. The display name is looked up in the
/// catalogue under `material.<english name>` exactly as species are, so
/// adding French stays one data file and no code — the aliases remain the
/// parser's business and the catalogue remains the display's.
///
/// The typed string is resolved to its recipe first, so `baking_soda`,
/// `baking soda` and `Natron` all reach the same line.
fn material_name(locale: Locale, typed: &str) -> String {
    let english = crate::material::lookup(typed, None)
        .or_else(|| crate::material::lookup(typed, Some(locale.code())))
        .map(|recipe| recipe.name)
        .unwrap_or_else(|| typed.to_string());
    locale
        .lookup(&format!("material.{english}"))
        .map_or(english, str::to_string)
}

/// Which enzyme did it, as a word rather than as a Rust variant.
///
/// `{family:?}` prints `Lactase`. The word is nearly the same in German —
/// `Laktase`, `Katalase` — and "nearly" is the whole problem: a reader in
/// German got the English spelling, and lv1 additionally lower-cased it,
/// which German does not do to a noun.
///
/// So the fold is applied to the FALLBACK only. A catalogue row is a word
/// a translator wrote, capitalisation included; the Rust variant name is
/// Title Case by construction and is the only thing lv1 may safely fold.
fn enzyme_family_name(
    locale: Locale,
    family: &crate::enzyme::EnzymeFamily,
    lower_case: bool,
) -> String {
    let english = format!("{family:?}");
    match locale.lookup(&format!("enzyme-family.{english}")) {
        Some(word) => word.to_string(),
        None if lower_case => english.to_lowercase(),
        None => english,
    }
}

/// How bad L0 thinks it is, in the reader's language.
///
/// `{severity:?}` is `Caution`/`Danger` — the variant's Rust name. The
/// `[severity]` rows have said "Vorsicht"/"Gefahr" since the hazard
/// warning was translated; this is the same lookup, lifted out of that one
/// call site so the spill hazard's own line can reach it.
fn severity_name(locale: Locale, severity: &crate::solve::Severity) -> String {
    let english = format!("{severity:?}");
    locale
        .lookup(&format!("severity.{english}"))
        .map_or(english, str::to_string)
}

/// Where a spill ended up, as a name rather than as Rust.
///
/// `SpillDestination` is an enum with fields, so `{:?}` renders it
/// `Bench { zone: "react" }` — Rust's own syntax, mid-sentence, in
/// whatever language the sentence is in. Every register printed that,
/// lv1 included, and #649's brief named it as the hazard to avoid while
/// translating the lv3 lines that carry it.
///
/// The VARIANT chooses a key and the zone rides in a slot, because a zone
/// is an identifier the bench assigns: translating one would rename it.
///
/// The German rows are worded as a DESIGNATOR and carry no article —
/// "Labortisch (Bereich react)", the way a platform is "Gleis 3". One row
/// then serves `auf {where}` and `von {where}` alike; an article would
/// have to pick accusative or dative and be wrong at the other call site.
/// English keeps its article, because English has only the one form.
fn spill_site_name(locale: Locale, destination: &crate::authority::SpillDestination) -> String {
    use crate::authority::SpillDestination as D;
    match destination {
        D::Bench { zone } => locale.fill(
            "spill-site.bench",
            "the bench (zone {zone})",
            &[("zone", zone)],
        ),
        D::Tray { tray } => locale.fill("spill-site.tray", "the tray {tray}", &[("tray", tray)]),
        D::Floor { zone } => locale.fill(
            "spill-site.floor",
            "the floor (zone {zone})",
            &[("zone", zone)],
        ),
        D::Waste => locale
            .t("spill-site.waste", "the waste container")
            .to_string(),
    }
}

/// What Faraday's law does not tell you, appended to the line that used it.
///
/// The law converts charge to moles exactly. It is silent on how the charge
/// was divided between the reactions competing at the electrode, and a
/// register that prints a mass and stops has silently answered "all of it
/// went to the metal". That is a current-efficiency claim, and the bench is
/// not entitled to it.
///
/// Two cases, and the difference between them is the point:
///
/// * **A computed loss.** The plating ion ran out and the rest of the
///   charge reduced water. The fraction is exact, so it is reported as a
///   fact and the hydrogen is named.
/// * **No computed loss.** Every electron the model can follow reached the
///   metal. That is a ceiling rather than a prediction — real deposition
///   co-evolves hydrogen at any concentration, and resolving how much needs
///   exchange current densities and an electrode area this bench does not
///   have. Said at LV3, where a learner is being handed the arithmetic to
///   check on a balance and needs to know which way it can disagree.
///
/// Empty at LV1 and LV2 when nothing was lost: a beginner does not need a
/// caveat on a number that has none of the error it warns about.
fn efficiency_clause(locale: Locale, register: Register, efficiency: f64, name: &str) -> String {
    if !efficiency.is_finite() {
        return String::new();
    }
    if efficiency >= 1.0 - 1e-9 {
        if register.level() < 3 {
            return String::new();
        }
        return locale.fill(
            "event.electrolysed.efficiency.bound",
            " Assumes every electron reached the {name}: no hydrogen is co-evolved at the cathode, which this bench cannot resolve without electrode area and exchange current densities. A real electrode weighs this or less, never more.",
            &[("name", name)],
        );
    }
    let percent = locale.number(format!("{:.1}", efficiency * 100.0));
    match register.level() {
        1 => locale.fill(
            "event.electrolysed.efficiency.lv1",
            " The dissolved supply ran out part-way, so only {percent}% of the current kept making {name} — after that the bubbles are hydrogen.",
            &[("percent", &percent), ("name", name)],
        ),
        2 => locale.fill(
            "event.electrolysed.efficiency.lv2",
            " Current efficiency {percent}%: the ion ran out before the charge did, and the rest of it reduced water to hydrogen.",
            &[("percent", &percent)],
        ),
        _ => locale.fill(
            "event.electrolysed.efficiency.lv3",
            " Current efficiency for {name} = {percent}%: the ion was exhausted, so the balance of the charge went to hydrogen evolution, 2 H₂O + 2 e⁻ → H₂ + 2 OH⁻. The mass above stopped rising at that point; the current did not.",
            &[("percent", &percent), ("name", name)],
        ),
    }
}

/// Render a vessel for a person. CLI, Wasm, and future clients share this
/// instead of teaching each interface how to turn the state contract back
/// into laboratory prose.
pub fn render_vessel(v: &Vessel, register: Register) -> Vec<String> {
    render_vessel_in(v, register, Locale::EN)
}

/// `render_vessel`, in the reader's language.
pub fn render_vessel_in(v: &Vessel, register: Register, locale: Locale) -> Vec<String> {
    let mut out = Vec::new();
    let solution = v
        .solution
        .as_ref()
        .map(|s| {
            let redox = match (s.pe, s.eh_volts(v.temperature.0)) {
                (Some(pe), Some(eh)) => format!(", pe {pe:.2} ({eh:+.3} V)"),
                _ => String::new(),
            };
            locale.number(format!(
                ", {} {:.2}{redox}, I = {:.4} m",
                locale.t("vessel.ph", "pH"),
                s.ph,
                s.ionic_strength
            ))
        })
        .unwrap_or_default();
    let boundary = match v.headspace {
        Headspace::Open => locale.t("vessel.open", ", open to atmosphere").to_string(),
        Headspace::Sealed { volume } => locale.number(format!(
            "{}",
            format_args!(
                "{}{:.1}{}{:.3}{}",
                locale.t("vessel.sealed-before", ", sealed "),
                volume.0 * 1000.0,
                locale.t("vessel.sealed-after", " mL headspace at "),
                v.pressure.0 / 100_000.0,
                " bar"
            )
        )),
        Headspace::PressureControlled { pressure, volume } => locale.number(format!(
            "{}{:.1}{}{:.3}{}",
            locale.t(
                "vessel.pressure-controlled-before",
                ", pressure-controlled "
            ),
            volume.0 * 1000.0,
            locale.t("vessel.sealed-after", " mL headspace at "),
            pressure.0 / 100_000.0,
            " bar"
        )),
        Headspace::Swept { pressure } => locale.number(format!(
            "{}{:.3}{}",
            locale.t("vessel.swept-before", ", nitrogen-swept at "),
            pressure.0 / 100_000.0,
            " bar"
        )),
    };
    let family = crate::vessel::glassware_family(&v.label);
    let name = locale
        .lookup(&format!("glassware.{family}"))
        .unwrap_or_else(|| crate::vessel::glassware_name(family));
    let bore = crate::foam::flask_summary(&v.label)
        .map(|[mouth, ml, height]| {
            if ml == 250.0 {
                format!(" Ø {mouth} mm")
            } else {
                format!(" Ø {mouth} mm · {ml:.0} mL · {height} mm")
            }
        })
        .unwrap_or_default();
    // The id keeps its point (v1.2 is a name, not a number), so the comma
    // swap is applied to the measured part only.
    out.push(format!(
        "{} ({name}{bore}) — {}",
        v.id,
        locale.number(format!(
            "{:.2} °C, {:.1} g, {:.1} mL {}{boundary}{solution}",
            v.temperature.to_celsius(),
            v.mass().0 + 0.0,
            v.liquid_volume().0 * 1000.0 + 0.0,
            locale.t("vessel.liquid", "liquid")
        ))
    ));
    if let Some(redox) = redox_words(locale, v.solution.as_ref()) {
        out.push(format!(
            "    {} — {redox}",
            locale.t("vessel.redox", "redox")
        ));
    }
    for p in &v.contents {
        let name = species_name(locale, &p.species);
        // A dissolved metal booked on its cation can sit mostly as an
        // anionic complex: zinc in lye is ~80 % zincate, Zn(OH)4-2, and
        // calling all of it "zinc ion" told the learner the wrong thing.
        let dominant = (p.phase == Phase::Aqueous)
            .then_some(v.solution.as_ref())
            .flatten()
            .and_then(|info| dominant_opposite_form(info, &p.species.0));
        let name: std::borrow::Cow<str> = match dominant {
            Some((form, share)) => locale
                .fill(
                    "vessel.dominant-form",
                    "{name}, {share}% as {form}",
                    &[
                        ("name", name),
                        ("share", &format!("{:.0}", 100.0 * share)),
                        ("form", form),
                    ],
                )
                .into(),
            None => name.into(),
        };
        // `{:?}` on the phase printed "Liquid" in every language. It is a
        // closed set of four words, so it is worth naming properly.
        let phase = locale.t(phase_key(p.phase), phase_english(p.phase));
        // The comma goes here as well: a header reading 25,00 above rows
        // reading 11.0686 is worse than either convention used throughout.
        // `{:>10.4} mol` printed "0.0000 mol" for the 11 µmol of antlerite
        // a decanted copper sulfate left behind; the amount formatter the
        // feed uses says "11.1 µmol" and keeps the column.
        out.push(format!(
            "    {:>14}  {name:<18} {phase}",
            si_amount(locale, p.moles.0, "mol")
        ));
    }
    for solid_solution in &v.solid_solutions {
        out.push(format!(
            "    {:>10.4} mol  {} {}",
            solid_solution.total_moles().0,
            solid_solution.label,
            locale.t("vessel.mixed-crystal", "mixed crystal")
        ));
        if register >= Register::LV2 {
            for component in &solid_solution.components {
                out.push(format!(
                    "      {:>10.4} mol  {}",
                    component.moles.0,
                    component.component.species()
                ));
            }
        }
    }
    if v.is_empty() {
        out.push(locale.t("vessel.empty", "    (empty)").to_string());
    }
    if register >= Register::LV3 {
        if let Some(info) = &v.solution {
            if !info.species.is_empty() {
                out.push(
                    locale
                        .t(
                            "vessel.speciation",
                            "    speciation (mol/kgw · activity · γ):",
                        )
                        .to_string(),
                );
                for sp in &info.species {
                    let gamma = if sp.molality > 0.0 {
                        sp.activity / sp.molality
                    } else {
                        0.0
                    };
                    out.push(format!(
                        "      {:<12} {:>12.4e} {:>12.4e}   γ={:.3}",
                        sp.name, sp.molality, sp.activity, gamma
                    ));
                }
            }
        }
    }
    out
}

/// The species that holds most of a dissolved metal when it carries the
/// OPPOSITE charge sign to the cation the ledger books the metal on —
/// zincate for zinc in strong base, aluminate for aluminium, plumbite for
/// lead — with its share of the metal. `None` for anything else, including
/// a cation that is merely complexed as another cation, which the
/// speciation block at LV3 already shows.
pub fn dominant_opposite_form<'a>(info: &'a SolutionInfo, key: &str) -> Option<(&'a str, f64)> {
    let ion = crate::stoich::parse_formula(species::lookup_key(key)?.formula).ok()?;
    if ion.charge <= 0.0 {
        return None;
    }
    let mut heavy = ion.counts.iter().filter(|(e, _)| *e != "H" && *e != "O");
    let (element, count) = heavy.next()?;
    if heavy.next().is_some() || (*count - 1.0).abs() > 1e-9 {
        return None;
    }
    let mut total = 0.0;
    let mut best: Option<(&str, f64, f64)> = None;
    for sp in &info.species {
        let Ok(f) = crate::stoich::parse_formula(&sp.name) else {
            continue;
        };
        let n = f.counts.get(element).copied().unwrap_or(0.0);
        if n <= 0.0 || !sp.molality.is_finite() {
            continue;
        }
        let w = n * sp.molality;
        total += w;
        if best.is_none_or(|(_, bw, _)| w > bw) {
            best = Some((sp.name.as_str(), w, f.charge));
        }
    }
    let (form, w, charge) = best?;
    (total > 0.0 && charge < 0.0 && w / total >= 0.5).then_some((form, w / total))
}

fn redox_words(locale: Locale, solution: Option<&SolutionInfo>) -> Option<String> {
    let s = solution?;
    let mut elements: Vec<&str> = s.redox.iter().map(|r| r.element.as_str()).collect();
    elements.sort_unstable();
    elements.dedup();
    let mut parts = Vec::new();
    for element in elements {
        let states: Vec<_> = s
            .redox
            .iter()
            .filter(|state| state.element == element)
            .collect();
        let total: f64 = states.iter().map(|state| state.molality).sum();
        if total <= 0.0 {
            continue;
        }
        let visible: Vec<_> = states
            .into_iter()
            .filter(|state| state.molality / total >= 0.005)
            .collect();
        if visible.len() == 1 {
            parts.push(locale.fill(
                "vessel.redox-all-as",
                "all {element} as {state}",
                &[("element", element), ("state", &visible[0].label())],
            ));
        } else if !visible.is_empty() {
            let split: Vec<_> = visible
                .iter()
                .map(|state| {
                    format!(
                        "{}% {}",
                        locale.number(format!("{:.0}", 100.0 * state.molality / total)),
                        state.label()
                    )
                })
                .collect();
            parts.push(format!("{element}: {}", split.join(", ")));
        }
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// Render a step's events for a person: the observable ones, in order.
///
/// At lv1 identical lines collapse to one. Every unmodelled note renders
/// there as the same sentence — "this part of the lab isn't awake yet" —
/// and a step with two different notes read as a stutter; a young reader
/// cannot use the distinction between them anyway. At every register, exact
/// repeats of a model-limit event within this step are narrated once; distinct
/// limits and the raw event stream remain available.
pub fn render_events(events: &[Event], register: Register) -> Vec<String> {
    render_events_in(events, register, Locale::EN)
}

/// `render_events`, in the reader's language.
pub fn render_events_in(events: &[Event], register: Register, locale: Locale) -> Vec<String> {
    render_events_narrated(events, register, locale, Narration::FULL)
}

/// What a reader has asked to be TOLD, beside how much detail to tell it in.
///
/// The register answers *how much chemistry*; this answers *which kinds of
/// line at all*. They are different axes and were confused, because there
/// was only one of them: the aqueous routing announcement is a paragraph
/// at lv3 — which engine, which dataset, which activity model, and the
/// clause explaining why that dataset was chosen — and the only way to be
/// rid of it was to leave lv3, giving up every number the reader had
/// turned lv3 on for. On a German bench at lv3 it was **454 of one step's
/// 550 characters**.
///
/// **Only the PROSE is suppressed.** The event still travels in the step's
/// `events` and its provenance still reaches `routes`, so the provenance
/// drawer — which is where a reader goes when they want this — answers
/// exactly as before. A reader who has turned the announcement off has
/// said "not in the log", not "do not tell me".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Narration {
    /// Announce in the log which engine, dataset and activity model
    /// answered a vessel, whenever that changes.
    pub routing: bool,
}

impl Default for Narration {
    /// Everything. A host that has never heard of this renders what it
    /// always rendered.
    fn default() -> Self {
        Self::FULL
    }
}

impl Narration {
    /// Every kind of line — what `render_events_in` has always produced.
    pub const FULL: Self = Self { routing: true };

    /// The same, minus the routing announcements.
    pub const WITHOUT_ROUTING: Self = Self { routing: false };

    /// Does the reader still want a line for this event?
    fn announces(&self, event: &Event) -> bool {
        self.routing || !matches!(event, Event::SolutionRouted { .. })
    }
}

/// `render_events_in`, minus the kinds of line the reader has switched off.
///
/// The filter is on the EVENT and not on the words, which is the whole
/// point of doing this here rather than in a shell: `Event::SolutionRouted`
/// is a fact about the step, while "the line that starts with Route" is a
/// fact about one language's rendering of it at one register.
pub fn render_events_narrated(
    events: &[Event],
    register: Register,
    locale: Locale,
    narration: Narration,
) -> Vec<String> {
    render_events_with_model_limits(events, register, locale, narration).0
}

/// Render the transcript and mark the indices of its model-limit lines.
pub fn render_events_with_model_limits(
    events: &[Event],
    register: Register,
    locale: Locale,
    narration: Narration,
) -> (Vec<String>, Vec<usize>) {
    let (rendered, limits, _) = render_transcript(events, register, locale, narration, false);
    (rendered, limits)
}

type JournalTranscript = (
    Vec<String>,
    Vec<usize>,
    std::collections::BTreeMap<usize, String>,
);

/// The journal and notebook attach model assumptions to the rendered result.
pub fn render_events_for_journal(
    events: &[Event],
    register: Register,
    locale: Locale,
    narration: Narration,
) -> JournalTranscript {
    render_transcript(events, register, locale, narration, true)
}

fn render_transcript(
    events: &[Event],
    register: Register,
    locale: Locale,
    narration: Narration,
    journal: bool,
) -> JournalTranscript {
    let mut out: Vec<String> = Vec::new();
    let mut assumptions = std::collections::BTreeMap::new();
    let mut narrated_limits: Vec<&Event> = Vec::new();
    let mut model_limit_lines = Vec::new();
    for event in events
        .iter()
        .filter(|e| e.is_observable())
        .filter(|e| narration.announces(e))
    {
        // Internal solver passes can report the same coverage limit more than
        // once in one accepted step. Collapse only exact event repeats, not
        // equal prose: different vessels, causes and localized reasons matter.
        // This is deliberately local to narration; events and later steps keep
        // their complete evidence, and repeated chemistry remains visible.
        let is_model_limit = matches!(event, Event::NotYetModeled { .. });
        if is_model_limit {
            if narrated_limits.contains(&event) {
                continue;
            }
            narrated_limits.push(event);
        }
        let line = render_event_in(event, register, locale);
        if register.level() == 1 && out.contains(&line) {
            continue;
        }
        if is_model_limit {
            model_limit_lines.push(out.len());
        }
        let line = if journal {
            let (summary, assumption) = journal_result(event, &line, register, locale);
            if let Some(assumption) = assumption {
                assumptions.insert(out.len(), assumption);
            }
            if summary == line {
                line
            } else {
                summary.into_owned()
            }
        } else {
            line
        };
        out.push(line);
    }
    (out, model_limit_lines, assumptions)
}

/// Preserve actual current-efficiency results in the observation. Move ideal
/// electrode assumptions into a disclosure attached to the same observation.
fn journal_result<'a>(
    event: &Event,
    line: &'a str,
    register: Register,
    locale: Locale,
) -> (std::borrow::Cow<'a, str>, Option<String>) {
    let Event::Electrolysed {
        species,
        current_efficiency,
        anode_species,
        anode_moles,
        ..
    } = event
    else {
        return (line.into(), None);
    };
    if register.level() < 3 {
        return (line.into(), None);
    }
    let gas_cell = anode_species.is_some()
        && anode_moles.is_some()
        && crate::species::lookup(species).is_some_and(|data| data.standard_phase == Phase::Gas);
    let note = electrolysis_assumption(locale, gas_cell);
    let efficiency = efficiency_clause(
        locale,
        register,
        *current_efficiency,
        species_name(locale, species),
    );
    let suffix = format!("{note}{efficiency}");
    let Some(summary) = line.strip_suffix(&suffix) else {
        return (line.into(), None);
    };
    if *current_efficiency < 1.0 - 1e-9 {
        // The observed yield and current efficiency are separate facts.
        return (
            format!("{summary}{efficiency}").into(),
            Some(note.trim().to_owned()),
        );
    }
    let assumption = if gas_cell {
        note.trim().to_owned()
    } else {
        format!("{note}{efficiency}").trim().to_owned()
    };
    (summary.into(), Some(assumption))
}

fn electrolysis_assumption(locale: Locale, gas_cell: bool) -> String {
    if gas_cell {
        locale.fill(
            "event.electrolysed.gas.assumption",
            " Inert electrodes assumed: no overpotential, gas crossover, membrane or cell efficiency is modelled",
            &[],
        )
    } else {
        locale.fill(
            "event.electrolysed.assumption",
            " Inert anode assumed: the water is oxidised there, so the oxygen leaves and the acid stays",
            &[],
        )
    }
}

/// The net ionic equation as a line for the feed (GUI-092).
///
/// `None` at lv1 on purpose: an equation is lv2's business, and a reader
/// being told "it went cloudy" is not helped by being handed a charge
/// balance in the same breath. lv3 adds the ions that stayed out of it,
/// because naming the spectators is the half of the lesson the equation
/// itself cannot show — and, since 2026-09-21, the complete equation with
/// those spectators on both sides, where the engine could solve their
/// coefficients and verify the result.
pub fn render_ionic(net: &crate::ionic::NetIonic, register: Register) -> Option<String> {
    render_ionic_in(net, register, Locale::EN)
}

/// `render_ionic`, in the reader's language. Only the label is translated:
/// the equation itself is chemical notation, which is the same in every
/// language and must not be "localised" into something a chemist would not
/// recognise.
pub fn render_ionic_in(
    net: &crate::ionic::NetIonic,
    register: Register,
    locale: Locale,
) -> Option<String> {
    if register.level() < 2 {
        return None;
    }
    let label = locale.t("ionic.net", "net ionic");
    let mut line = format!("{}: {label}: {}", net.vessel, net.equation);
    if register.level() >= 3 {
        if let Some(phrase) = net.spectator_phrase() {
            let spectators = locale.t("ionic.spectators", "spectator ions");
            line.push_str(&format!("  ({spectators}: {phrase})"));
        }
        // The complete equation, where the engine could solve and verify
        // the spectators' coefficients (GUI-092). A reader in prose cannot
        // be shown a line struck through, so the feed prints it whole and
        // the spectators above say which terms cancel; the shell, which
        // can draw, strikes them. Absent is a real answer — see
        // `NetIonic::complete`.
        if let Some(complete) = &net.complete {
            let label = locale.t("ionic.complete", "complete ionic");
            line.push_str(&format!("  ({label}: {})", complete.equation));
        }
    }
    Some(line)
}

/// Every net ionic line a step's events earn, in order — the one call a
/// host needs beside `render_events_in`.
pub fn render_ionic_for(
    events: &[Event],
    vessels: &[Vessel],
    register: Register,
    locale: Locale,
) -> Vec<String> {
    crate::ionic::net_ionic_for(events, vessels, locale)
        .iter()
        .filter_map(|net| render_ionic_in(net, register, locale))
        .collect()
}

pub fn render_event(event: &Event, register: Register) -> String {
    render_event_in(event, register, Locale::EN)
}

/// `render_event`, in the reader's language.
///
/// The old signature keeps meaning English so the eight existing callers —
/// mostly tests asserting on English prose — need no change, the same
/// reasoning as `render_vessel_in`.
pub fn render_event_in(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::VesselCreated { .. }
        | Event::WallCalibrated { .. }
        | Event::VesselRemoved { .. }
        | Event::SpillCreated { .. }
        | Event::ContainerBroken { .. }
        | Event::CollisionWithstood { .. }
        | Event::SpillRecovered { .. }
        | Event::Discarded { .. }
        | Event::SpillHazard { .. }
        | Event::Added { .. }
        | Event::MaterialAdded { .. }
        | Event::SolutionAdded { .. } => supplies::render(event, register, locale),
        Event::ObjectSpillBoundary { .. }
        | Event::OsmosisChanged { .. }
        | Event::BrowningChanged { .. }
        | Event::SoapScumFormed { .. }
        | Event::LemonPaperMarked { .. }
        | Event::LemonPaperDried { .. }
        | Event::LemonPaperBrowned { .. }
        | Event::GasProduced { .. }
        | Event::Fermented { .. }
        | Event::EnzymeHydrolysed { .. }
        | Event::ReactionHeatReleased { .. }
        | Event::FoamChanged { .. }
        | Event::FoamRemoved { .. }
        | Event::Wiped { .. }
        | Event::Dipped { .. }
        | Event::SurfaceSpread { .. }
        | Event::SurfaceColourSpread { .. }
        | Event::LiquidColourChanged { .. }
        | Event::SurfaceColourMixed { .. } => materials::render(event, register, locale),
        Event::TemperatureChanged { .. }
        | Event::EnergyTransferred { .. }
        | Event::Stirred { .. }
        | Event::EmulsionChanged { .. }
        | Event::Thickened { .. }
        | Event::GelFormed { .. }
        | Event::PolymerSwelled { .. }
        | Event::ChemiluminescenceObserved { .. }
        | Event::CurdlingChanged { .. } => temperature::render(event, register, locale),
        Event::Ground { .. }
        | Event::Centrifuged { .. }
        | Event::UvAttenuated { .. }
        | Event::HeadspacePartitioned { .. }
        | Event::Irradiated { .. }
        | Event::GravitySettled { .. }
        | Event::Filtered { .. }
        | Event::MagnetSeparated { .. }
        | Event::Partitioned { .. }
        | Event::DissolvedInSolvent { .. }
        | Event::InertInSolvent { .. }
        | Event::OrgReacted { .. } => apparatus::render(event, register, locale),
        Event::ParticlesCounted { .. }
        | Event::Smelled { .. }
        | Event::Tasted { .. }
        | Event::Felt { .. }
        | Event::GasTested { .. }
        | Event::Burst { .. }
        | Event::HeatOfMixing { .. }
        | Event::NuclideSpiked { .. }
        | Event::Decayed { .. } => observations::render(event, register, locale),
        Event::Chromatographed { .. }
        | Event::Drained { .. }
        | Event::Extracted { .. }
        | Event::LayersFormed { .. }
        | Event::LayersUnited { .. }
        | Event::MaterialLayersFormed { .. }
        | Event::VapourCarried { .. }
        | Event::Evaporated { .. }
        | Event::Distilled { .. }
        | Event::Transferred { .. }
        | Event::Mixed { .. } => separations::render(event, register, locale),
        Event::Dissolved { .. }
        | Event::Neutralised { .. }
        | Event::Precipitated { .. }
        | Event::Supersaturated { .. }
        | Event::Plated { .. }
        | Event::Inert { .. }
        | Event::BelowAutoignition { .. }
        | Event::SealedCell { .. }
        | Event::PolymerHeated { .. }
        | Event::Corroded { .. }
        | Event::Adsorbed { .. }
        | Event::Consumed { .. } => reactions::render(event, register, locale),
        Event::Ignited { .. }
        | Event::FlameTest { .. }
        | Event::DidNotIgnite { .. }
        | Event::FlameStarved { .. }
        | Event::BubbleRide { .. }
        | Event::ThermalEquilibrium { .. } => combustion::render(event, register, locale),
        Event::SolutionCharacterized { .. }
        | Event::SolutionRouted { .. }
        | Event::Observed { .. }
        | Event::TransitionPointRead { .. }
        | Event::Dehydrated { .. }
        | Event::MeltedInOwnWater { .. }
        | Event::Hydrated { .. } => solution::render(event, register, locale),
        Event::Measured { .. }
        | Event::Electrolysed { .. }
        | Event::VoltmeterRead { .. }
        | Event::CellVoltage { .. }
        | Event::AcidMetalCellVoltage { .. }
        | Event::NoCell { .. }
        | Event::HazardWarning { .. }
        | Event::SafetyVeto { .. }
        | Event::ShelfStocked { .. }
        | Event::StockExhausted { .. }
        | Event::ReactionOccurred { .. } => instruments::render(event, register, locale),
        Event::GasEvolved { .. }
        | Event::GasAbsorbed { .. }
        | Event::GasContained { .. }
        | Event::VesselSealed { .. }
        | Event::VesselPressureControlled { .. }
        | Event::VesselSwept { .. }
        | Event::VesselOpened { .. }
        | Event::HeadspaceEquilibrated { .. }
        | Event::BoilingPointRouted { .. }
        | Event::StateChanged { .. }
        | Event::Reacted { .. } => gas::render(event, register, locale),
        Event::NotYetModeled {
            vessel,
            what,
            reason,
            beside_a_visible_change,
            ..
        } => {
            // `what` is English composed in bench.rs and carried in the
            // event, so a German frame was wrapping an English reason:
            // "v1: noch nicht modelliert — nothing to evaporate". Looked
            // up by value, the same way species and instrument names are.
            //
            // Only the reasons with no interpolated value can match this
            // way. The rest need the EVENT to carry a key and its
            // arguments rather than a finished sentence, which is a change
            // to the wire format and a separate decision.
            //
            // I18N-10 gives a converted site the other half: the event
            // carries the recipe, and the recipe wins. It fills its holes
            // in the reader's language and writes its numbers with the
            // reader's separator, neither of which a whole-sentence lookup
            // could ever have reached.
            let what = &match reason {
                Some(recipe) => recipe.render(locale),
                None => locale
                    .lookup(&format!("refusal.{what}"))
                    .map(str::to_string)
                    .unwrap_or_else(|| what.clone()),
            };
            match register.level() {
            // GUI-106. The lv1 sentence makes TWO claims — that part of
            // the lab is not awake, and that the vessel did nothing — and
            // only the first is this event's to make. Where the step
            // moved the vessel's appearance the second is false, and in
            // `starch-iodine-test.lab` it stood one line above "the
            // liquid is blue-black", in the lesson the colour change IS.
            //
            // The note is not dropped, here or at any register: a gap
            // that goes unsaid at lv1 is a gap the youngest reader is the
            // only one not told about. It is said in a sentence that does
            // not contradict the beaker in front of them.
            1 if *beside_a_visible_change => locale.fill(
                "event.not-yet-modeled.lv1-beside-change",
                "Something did change in {vessel} — but part of what happened isn't modelled yet.",
                &[("vessel", &vessel.to_string())],
            ),
            1 => locale.fill(
                "event.not-yet-modeled.lv1",
                "Hmm — nothing visible happens in {vessel} (this part of the lab isn't awake yet).",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.not-yet-modeled.lv2",
                "{vessel}: not yet modelled — {what}",
                &[("vessel", &vessel.to_string()), ("what", &what.to_string())],
            ),
            _ => locale.fill(
                "event.not-yet-modeled.lv3",
                "{vessel}: NOT MODELLED: {what}",
                &[("vessel", &vessel.to_string()), ("what", &what.to_string())],
            ),
            }
        }
        Event::SolverFailed {
            vessel,
            solver,
            detail,
            reason,
        } => match register.level() {
            1 => locale.fill(
                "event.solver-failed.lv1",
                "The lab couldn't work out what happens in {vessel}. That's honest — better than guessing!",
                &[("vessel", &vessel.to_string())],
            ),
            _ => {
                // The raw solver text is never the main message at any
                // register: an owned reason leads, and the detail follows
                // as a labelled technical suffix only.
                let fallback;
                let reason = match reason {
                    Some(reason) => reason.as_ref(),
                    None => {
                        fallback = solver_failed_fallback_reason(detail);
                        &fallback
                    }
                };
                let owned = reason.render(locale);
                locale.fill(
                    "event.solver-failed.owned.lv3",
                    "{vessel}: solver '{solver}' failed: {reason}\nTechnical detail: {detail}",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("solver", solver),
                        ("reason", &owned),
                        ("detail", detail),
                    ],
                )
            }
        },
        Event::Diluted {
            vessel,
            volume,
            moles,
        } => match register.level() {
            1 => locale.fill(
                "event.diluted.lv1",
                "You add water to {vessel} — the solution gets weaker.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.diluted.lv2",
                "{vessel}: diluted with {volume} mL water ({moles})",
                &[("vessel", &vessel.to_string()), ("volume", &locale.number(format!("{:.1}", volume.0 * 1000.0))), ("moles", &moles_amount(locale, moles.0))],
            ),
            _ => locale.fill(
                "event.diluted.lv3",
                "{vessel}: +{moles} mol H₂O from {volume} L dilution water",
                &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0))), ("volume", &locale.number(format!("{:.4}", volume.0)))],
            ),
        },
        Event::Titrated {
            vessel,
            titrant,
            concentration,
            steps,
            total_volume,
            final_ph,
            pe_curve,
            endpoint_reached,
            endpoint,
            ..
        } if !endpoint.is_ph() => {
            // EXP-39. A redox titration is not narrated as "the pH
            // reaches 7": the number a reader wants is the potential or
            // the colour, and the pH is a bystander. It is still printed
            // at lv3, because the endpoint of a permanganate titration
            // depends on the flask staying acidic and a reader checking
            // the work needs to see that it did.
            let name = species_name(locale, titrant);
            // A noun phrase in both languages, so the three sentences
            // below can slot it in without either one fighting the other
            // language's word order.
            let arrival = match endpoint {
                crate::ops::Endpoint::Pe { compare, value } => locale.fill(
                    "event.titrated.endpoint.pe",
                    "pe {compare} {value}",
                    &[("compare", compare.symbol()), ("value", &locale.number(format!("{value}")))],
                ),
                crate::ops::Endpoint::ColourDisappears => locale.t(
                    "event.titrated.endpoint.colour_gone",
                    "a flask whose colour has disappeared",
                ).to_string(),
                _ => locale.fill(
                    "event.titrated.endpoint.colour",
                    "a {name} colour that stays",
                    &[("name", name)],
                ),
            };
            let final_pe = match pe_curve.last() {
                Some(&(_, pe)) => locale.number(format!("{pe:.2}")),
                None => locale
                    .t(
                        "event.titrated.no_potential",
                        "undefined — no potential was pinned",
                    )
                    .to_string(),
            };
            let outcome = if endpoint_reached.unwrap_or(false) {
                locale.t("event.titrated.reached", "endpoint reached")
            } else {
                locale.t("event.titrated.not_reached", "endpoint NOT reached")
            };
            match register.level() {
                1 => locale.fill(
                    "event.titrated.redox.lv1",
                    "You titrate {vessel} with {name} until you get {arrival} — that took {steps} addition(s).",
                    &[("vessel", &vessel.to_string()), ("name", name), ("steps", &steps.to_string()), ("arrival", &arrival)],
                ),
                2 => locale.fill(
                    "event.titrated.redox.lv2",
                    "{vessel}: titrated with {concentration} mol/L {name} to {arrival}; {steps} step(s), {total_volume} mL total, {outcome}",
                    &[("vessel", &vessel.to_string()), ("concentration", &concentration.to_string()), ("name", name), ("arrival", &arrival), ("steps", &steps.to_string()), ("total_volume", &locale.number(format!("{:.1}", total_volume.0 * 1000.0))), ("outcome", outcome)],
                ),
                _ => locale.fill(
                    "event.titrated.redox.lv3",
                    "{vessel}: auto-titration with {titrant} standard solution ({concentration} mol/L; {steps} step(s), {total_volume} mL cumulative = {delivered} mol delivered with its carrier water); endpoint = {arrival}, {outcome}; final pe {final_pe}, final pH {final_ph}",
                    &[("vessel", &vessel.to_string()), ("titrant", &titrant.0.to_string()), ("concentration", &concentration.to_string()), ("steps", &steps.to_string()), ("total_volume", &locale.number(format!("{:.3}", total_volume.0 * 1000.0))), ("delivered", &locale.number(format!("{:.5}", concentration * total_volume.0))), ("arrival", &arrival), ("outcome", outcome), ("final_pe", &final_pe), ("final_ph", &locale.number(format!("{final_ph:.3}")))],
                ),
            }
        }
        Event::Titrated {
            vessel,
            titrant,
            concentration,
            steps,
            total_volume,
            final_ph,
            ..
        } => {
            let name = species_name(locale, titrant);
            match register.level() {
                1 => locale.fill(
                    "event.titrated.lv1",
                    "You titrate {vessel} with {name} — after {steps} addition(s) the pH reaches {final_ph}.",
                    &[("vessel", &vessel.to_string()), ("name", name), ("steps", &steps.to_string()), ("final_ph", &locale.number(format!("{final_ph:.1}")))],
                ),
                2 => locale.fill(
                    "event.titrated.lv2",
                    "{vessel}: titrated with {concentration} mol/L {name}; {steps} step(s), {total_volume} mL total, final pH {final_ph}",
                    &[("vessel", &vessel.to_string()), ("concentration", &concentration.to_string()), ("name", name), ("steps", &steps.to_string()), ("total_volume", &locale.number(format!("{:.1}", total_volume.0 * 1000.0))), ("final_ph", &locale.number(format!("{final_ph:.2}")))],
                ),
                _ => locale.fill(
                    "event.titrated.lv3",
                    "{vessel}: auto-titration with {titrant} standard solution ({concentration} mol/L; {steps} step(s), {total_volume} mL cumulative = {concentration2} mol delivered with its carrier water); final pH {final_ph}",
                    &[("vessel", &vessel.to_string()), ("titrant", &titrant.0.to_string()), ("concentration", &concentration.to_string()), ("steps", &steps.to_string()), ("total_volume", &locale.number(format!("{:.3}", total_volume.0 * 1000.0))), ("concentration2", &locale.number(format!("{:.5}", concentration * total_volume.0))), ("final_ph", &locale.number(format!("{final_ph:.3}")))],
                ),
            }
        }
        Event::Transported {
            chain,
            receiver,
            steps,
            courant,
            effluent_moles,
            inflow_moles,
            drain,
            inlet,
        } => {
            let cells = chain.len();
            let total: f64 = effluent_moles.iter().map(|(_, m)| m.0).sum();
            let source_term = transport_source_term(locale, inflow_moles, *drain, *inlet);
            let body = match register.level() {
                1 => locale.fill(
                    "event.transported.lv1",
                    "Solution flows through {cells} column cells and collects in {receiver}.",
                    &[("cells", &cells.to_string()), ("receiver", &receiver.to_string())],
                ),
                2 => {
                    let species_list: Vec<String> = effluent_moles
                        .iter()
                        .filter(|(_, m)| m.0 > crate::OBSERVABLE_MOLES)
                        .map(|(s, m)| {
                            locale.fill(
                                "event.transported.lv2-portion",
                                "{moles} {name}",
                                &[
                                    ("moles", &moles_amount(locale, m.0)),
                                    ("name", species_name(locale, s)),
                                ],
                            )
                        })
                        .collect();
                    let what = if species_list.is_empty() {
                        locale.t("chromatographed.solvent-only", "solvent only").to_string()
                    } else {
                        species_list.join(", ")
                    };
                    locale.fill(
                        "event.transported.lv2",
                        "{cells} cell(s) × {steps} step(s) (Cf={courant}); effluent → {receiver}: {what}",
                        &[
                            ("cells", &cells.to_string()),
                            ("steps", &steps.to_string()),
                            ("courant", &locale.number(format!("{courant:.2}"))),
                            ("receiver", &receiver.to_string()),
                            ("what", &what),
                        ],
                    )
                }
                _ => locale.fill(
                    "event.transported.lv3",
                    "1-D upwind transport: {cells} cell(s) × {steps} step(s) @ Cf={courant}; \
                     effluent total {total} mol → {receiver}",
                    &[("cells", &cells.to_string()), ("steps", &steps.to_string()), ("courant", &locale.number(format!("{courant:.4}"))), ("total", &locale.number(format!("{total:.6}"))), ("receiver", &receiver.to_string())],
                ),
            };
            let joiner = if body.ends_with('.') { " " } else { ". " };
            format!("{body}{joiner}{source_term}")
        }
    }
}

/// The boundary source term of an open column, stated at every register.
///
/// The default inlet is a constant-composition reservoir (as a PHREEQC
/// TRANSPORT boundary solution): it is never debited, so the matter that
/// entered the first cell came from outside the bench. Without this line a
/// reader summing the vessels sees that matter as duplicated. A drained
/// (finite) feed states the same amounts as what the feed lost.
fn transport_source_term(
    locale: Locale,
    inflow_moles: &[(SpeciesId, crate::units::Moles)],
    drain: bool,
    inlet: Option<crate::vessel::VesselId>,
) -> String {
    let portions: Vec<String> = inflow_moles
        .iter()
        .filter(|(_, m)| m.0 > 0.0)
        .map(|(s, m)| {
            locale.fill(
                "event.transported.lv2-portion",
                "{moles} {name}",
                &[
                    ("moles", &moles_amount(locale, m.0)),
                    ("name", species_name(locale, s)),
                ],
            )
        })
        .collect();
    let what = if portions.is_empty() {
        locale
            .t("event.transported.inflow-none", "nothing")
            .to_string()
    } else {
        portions.join(", ")
    };
    let inlet = match inlet {
        Some(v) => v.to_string(),
        None => locale
            .t("event.transported.inlet-unnamed", "(not recorded)")
            .to_string(),
    };
    if drain {
        locale.fill(
            "event.transported.finite-feed",
            "Inlet {inlet} is a finite feed and was debited by what entered the column: {what}.",
            &[("inlet", &inlet), ("what", &what)],
        )
    } else {
        locale.fill(
            "event.transported.reservoir",
            "Inlet {inlet} is a constant reservoir and is not debited; it supplied from outside the bench (source term): {what}.",
            &[("inlet", &inlet), ("what", &what)],
        )
    }
}

/// Translate the prose a host renders directly off a serialised event.
///
/// Most engine text reaches the reader through `render_event_in`, which
/// takes a locale. `HazardWarning` does not: the shell reads `hazard` and
/// `real_world` off the event itself, so a German session showed a German
/// frame around English safety prose. These strings are built in
/// `bench.rs` and the safety screen, neither of which knows the locale —
/// it lives in the wasm wrapper — so the translation happens here, on the
/// way out.
///
/// Untranslated strings pass through unchanged. English is a working
/// fallback for a hazard note; a missing one is not.
pub fn localize_event(event: &Event, locale: Locale) -> Event {
    if locale.is_english() {
        return event.clone();
    }
    match event {
        Event::HazardWarning {
            severity,
            rule,
            hazard,
            real_world,
        } => Event::HazardWarning {
            severity: *severity,
            // The rule id is machine identity, not prose: it crosses the
            // locale boundary untranslated so contracts recognise it in
            // every language.
            rule: rule.clone(),
            hazard: localize_hazard(hazard, locale),
            real_world: locale
                .lookup(&format!("real_world.{real_world}"))
                .map(str::to_string)
                .unwrap_or_else(|| real_world.clone()),
        },
        // A spill warns with the same two sentences a vessel does, and the
        // shell reads them straight off the event — so they have to be
        // translated here or not at all. Missing this arm is how
        // `HazardWarning` shipped a German frame around English prose.
        Event::SpillHazard {
            destination,
            severity,
            rule,
            hazard,
            real_world,
            contributors,
        } => Event::SpillHazard {
            destination: destination.clone(),
            severity: *severity,
            rule: rule.clone(),
            hazard: localize_hazard(hazard, locale),
            real_world: locale
                .lookup(&format!("real_world.{real_world}"))
                .map(str::to_string)
                .unwrap_or_else(|| real_world.clone()),
            contributors: contributors.clone(),
        },
        // Translating the sentence must not lose the cause: the German
        // reader is entitled to the same grouping the English one has.
        Event::NotYetModeled {
            vessel,
            what,
            cause,
            reason,
            beside_a_visible_change,
        } => Event::NotYetModeled {
            vessel: *vessel,
            what: match reason {
                Some(recipe) => recipe.render(locale),
                None => localize_refusal(what, locale),
            },
            cause: *cause,
            beside_a_visible_change: *beside_a_visible_change,
            // The recipe is the source and stays in it: a host that reads
            // the event rather than the rendered line composes it itself,
            // and a recipe translated on the way past would be translated
            // twice.
            reason: reason.clone(),
        },
        // A host that reads the EVENT rather than the rendered line — the
        // web bench paints from the appearance object — must see the same
        // German the notebook shows. The clause list is left alone: it is
        // the recipe, it stays in the source language, and translating it
        // twice would be the bug this shape exists to prevent.
        Event::Observed { vessel, appearance } => Event::Observed {
            vessel: *vessel,
            appearance: crate::appearance::Appearance {
                words: appearance.say(locale),
                ..appearance.clone()
            },
        },
        // The one PROVENANCE a host reads off an event rather than out of
        // a rendered line: the provenance drawer prints
        // `provenance.routing` verbatim beside the numbers, so a German
        // session met the routing sentence in English. Same shape as the
        // refusal above — the recipe is the source and stays on the
        // event, and only the rendered field is translated.
        Event::ThermalEquilibrium { .. } => {
            let mut translated = event.clone();
            if let Event::ThermalEquilibrium { provenance, .. } = &mut translated {
                localize_provenance(provenance, locale);
            }
            translated
        }
        // The aqueous half of the same thing, and the reason this event
        // exists. `provenance.ts` lifts `event.provenance` off ANY event
        // and `ProvenanceDrawer.svelte` prints `source.routing` verbatim,
        // so this arm is what stops a German session meeting the aqueous
        // routing paragraph in English in the drawer. Same shape as the
        // combustion one directly above: the recipe stays on the event as
        // the source, and only the rendered field is translated.
        Event::SolutionRouted { .. } => {
            let mut translated = event.clone();
            if let Event::SolutionRouted { provenance, .. } = &mut translated {
                localize_provenance(provenance, locale);
            }
            translated
        }
        other => other.clone(),
    }
}

/// Put a provenance a HOST reads off the event into the reader's language.
///
/// Three fields, one rule, and the rule is the point: each rendered field
/// is replaced by its recipe in `locale`, and each RECIPE is left exactly
/// where it is. A host that reads the event rather than the rendered line
/// — `provenance.ts` lifts `event.provenance` off any event and
/// `ProvenanceDrawer.svelte` prints `dataset`, `model` and `routing`
/// verbatim — must see the same German the notebook shows; a host that
/// composes its own sentence from the recipe must not find it already
/// translated, because it would then be translated twice.
///
/// **This does not change what the ENGINE holds.** It mutates a clone on
/// its way out. `solve.rs` routes the colligative answer on
/// `Provenance.model.starts_with("Pitzer")` against the vessel's own
/// provenance, which never passes through here — and could not, because
/// nothing reads an event back into a vessel.
fn localize_provenance(provenance: &mut crate::vessel::Provenance, locale: Locale) {
    provenance.dataset = provenance.dataset_in(locale);
    provenance.model = provenance.model_in(locale);
    provenance.routing = provenance.routing_in(locale);
}

/// A gap reason that arrived as a finished English sentence, looked up by
/// VALUE in `[refusal]`.
///
/// **Nothing the engine emits reaches this any more.** I18N-10 converted
/// the last of the eighty-two sites, so every `NotYetModeled` on the wire
/// carries a `Phrase` and `localize_event` above prefers it. What is left
/// here is a REPLAY shim: a session saved before today holds events with
/// `reason: None` and the English in `what`, and a reader opening that
/// save is owed the German it had.
///
/// The two suffix branches are the shape that shim is, and they are worth
/// looking at squarely. They find the species by STRIPPING a known
/// sentence off the end of the English and filling a template with what
/// is left — which was the only way to reach a refusal with a hole in it
/// while the event carried prose, works only because English puts the
/// noun first, and is exactly why the event carries a recipe now. They
/// stay because deleting them would silently un-translate old saves, and
/// they take no new work: a site added today cannot reach them, because
/// `Event::not_modeled` is the only constructor and it always sets
/// `reason`.
fn localize_refusal(what: &str, locale: Locale) -> String {
    if let Some(translated) = locale.lookup(&format!("refusal.{what}")) {
        return translated.to_string();
    }

    // Each const is the LIVE site's template, hole and all, and the tail
    // is that template minus the hole. Written as the tail alone — which
    // is how these read until #649 — the const was a second copy of the
    // sentence that no longer looked like the first, and `engine-locale-
    // lint.py` counted it as untranslatable English because it is not a
    // string this file ever says. It is a string this file READS.
    const CONTACT: &str =
        "{name} in contact with liquid: no wired solver models this dissolution/reaction";
    if let Some(name) = what.strip_suffix(CONTACT.strip_prefix("{name}").unwrap_or(CONTACT)) {
        let translated_name = locale.lookup(&format!("species.{name}")).unwrap_or(name);
        return locale.fill(
            // The key the LIVE site composes, so one German row serves
            // both paths. Two rows for one sentence is how a product
            // starts reading like two, and #628 found two of those
            // already in flight.
            "not-modeled.no-dissolution-solver",
            "{name} in contact with liquid: no wired solver models this dissolution/reaction",
            &[("name", translated_name)],
        );
    }

    const UNSPECIATED: &str = "{name} dissolves, but no wired engine speciates it: it contributes nothing to the pH or the ionic strength here, and those numbers are for everything else in the beaker";
    if let Some(name) = what.strip_suffix(UNSPECIATED.strip_prefix("{name}").unwrap_or(UNSPECIATED))
    {
        let translated_name = locale.lookup(&format!("species.{name}")).unwrap_or(name);
        return locale.fill(
            "not-modeled.dissolves-unspeciated",
            "{name} dissolves, but no wired engine speciates it: it contributes nothing to the pH or the ionic strength here, and those numbers are for everything else in the beaker",
            &[("name", translated_name)],
        );
    }

    what.to_string()
}

/// As `localize_event`, over a slice.
pub fn localize_events(events: &[Event], locale: Locale) -> Vec<Event> {
    events.iter().map(|e| localize_event(e, locale)).collect()
}

fn localize_hazard(hazard: &str, locale: Locale) -> String {
    // Two tables, tried in turn: the fixed hazards the safety screen and
    // bench raise, then the per-substance vapour sentences. Both are keyed
    // by the exact English, so an untranslated one renders in English
    // rather than vanishing.
    locale
        .lookup(&format!("hazard.{hazard}"))
        .or_else(|| locale.lookup(&format!("hazard_vapour.{hazard}")))
        .map(str::to_string)
        .unwrap_or_else(|| hazard.to_string())
}

// Composed in `orchestrator.rs`, next to the other solver-failure reasons,
// so the locale lint counts its keys where they are written.
pub use crate::orchestrator::solver_failed_fallback_reason;

#[cfg(test)]
#[path = "render_tests.rs"]
mod inline_tests;
