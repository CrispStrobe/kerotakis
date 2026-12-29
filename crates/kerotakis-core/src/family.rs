//! BRD-020: the reaction-family intermediate representation.
//!
//! One audited rule applies a known transformation to structurally
//! matching substrates — without becoming an arbitrary predictor. The
//! tree already holds three partial answers, each grown ad hoc:
//!
//! * `curated.rs` — exact species pairs, with three bolted-on gates
//!   (`solvent`, `min_temp_k`, `catalyst`) added one experiment at a time;
//! * `kerotakis-org::templates` — SMIRKS transformations with their own
//!   `TemplateConditions`, reachable only through the `react` verb;
//! * `kinetics.rs` — rate laws with a third, separate catalyst notion.
//!
//! This module is the one vocabulary those grow toward: a versioned
//! record carrying the mapped transformation, the complete gate set, a
//! deterministic conflict order, the outcome model, provenance, and —
//! load-bearing, per the honesty rule — the requirement that a family
//! says *why it fired or declined* in words a learner can check.
//!
//! Structural matching is deliberately behind a trait. Today it is
//! implemented over `chematic` in `kerotakis-org`; BRD-022's selected
//! engine (Indigo or RDKit) replaces the implementation without touching
//! a single record, which is the point of an IR.
//!
//! What this deliberately is not (BRD-020's out-of-scope list): reaction
//! planning, retrosynthesis, learned outcome prediction, or rule mining.
//! Every record is authored, sourced, and linted.

use serde::Deserialize;

use crate::ops::{Event, NotModelledCause};
use crate::phrase::{Phrase, Slot};
use crate::solve::{Applicability, CapabilityReport, Equilibrator, SolveError, SolverRouteKind};
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

mod schema;

pub use schema::*;

// ── The router ──────────────────────────────────────────────────────
//
// BRD-020's open question was WHERE family matching sits. Decided
// 2026-09-05: immediately after the exact curated pairs and before every
// general engine (see `kerotakis-stack`). The bench has already screened
// the operator for safety and resolved every species name at parse time
// when a solver first sees the vessel, so this position is the IR's
// "after safety and identity resolution, before the honesty fallback".
// Curated rows answer first because an exact pair is the more specific
// claim; a family is asked only about structures the registry curated,
// and only once its gates admit the vessel.

const TRACE: f64 = 1e-12;

/// Free hydroxide, as the aqueous tail MEASURES it. After a solve the tail
/// does not keep a strong base as a portion: it writes back `Na+` and
/// persists the hydroxide it found in the species distribution as
/// [`Vessel::free_hydroxide`]. A record whose substrate is hydroxide names
/// this key and the router backs it with that measurement.
///
/// Not with the charge. The first version of this key read
/// `solute_charge > 0` as free base, and net charge is free base only in a
/// vessel of strong electrolytes: a bicarbonate solution carries its charge
/// excess as carbonate alkalinity and a beaker handed a bare cation carries
/// it as nothing at all — both would have opened a hydroxide gate on a
/// vessel nobody added a base to. The tail measures; the router reads.
pub const FREE_HYDROXIDE: &str = "OH-";
/// Free protons, symmetric with [`FREE_HYDROXIDE`] and measured the same
/// way ([`Vessel::free_proton`]). This is the acidity that is LOOSE, not the
/// titratable total `displacement::unspent_acidity` keeps for the
/// neutralisation extent: a beaker of vinegar holds two hundred times
/// fewer free protons than its titratable total suggests, and a catalyst
/// gate that read the total would call it sulfuric acid.
pub const FREE_PROTON: &str = "H+";

/// The free-proton concentration at which an acid-catalysed family counts
/// its catalyst as present: 1e-3 mol/L, pH 3. A concentration rather than
/// an amount, so the gate says the same thing about a drop of sulfuric acid
/// in a test tube and in a beaker.
pub const CATALYTIC_ACIDITY_MOL_PER_L: f64 = 1e-3;

/// How much of `key` the vessel holds for the router's purposes: portions,
/// and the measured free ions for the two virtual keys. Analytical acid/base
/// equivalents are inventory coordinates, not additional free ions.
fn amount_of(vessel: &Vessel, key: &str) -> f64 {
    let portions = vessel.moles_of(&SpeciesId::new(key)).0;
    // The bench clears SolutionInfo before dispatch, but intentionally retains
    // its free-ion measurements for the family gates ahead of the aqueous tail.
    let measured =
        vessel.solution.is_some() || vessel.free_hydroxide > 0.0 || vessel.free_proton > 0.0;
    match key {
        FREE_HYDROXIDE if measured => vessel.free_hydroxide,
        FREE_PROTON if measured => vessel.free_proton,
        _ => portions,
    }
}

fn is_virtual(key: &str) -> bool {
    key == FREE_HYDROXIDE || key == FREE_PROTON
}

/// A family pack: `[[family]]` tables in TOML, every record linted on
/// load. A pack with one bad record is refused whole — a lint that let
/// the good records through would ship the bad one beside them.
pub fn load_records(toml_text: &str) -> Result<Vec<FamilyRecord>, String> {
    #[derive(Deserialize)]
    struct Pack {
        #[serde(default)]
        family: Vec<FamilyRecord>,
    }
    let pack: Pack =
        toml::from_str(toml_text).map_err(|e| format!("family pack does not parse: {e}"))?;
    let problems: Vec<String> = pack.family.iter().flat_map(lint_record).collect();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(pack.family)
}

/// How many mapped reactant molecules the SMIRKS names: top-level `.`
/// separators on its left-hand side, plus one. Zero for a ledger-only
/// record (empty SMIRKS), which fires on its ledger stoichiometry alone.
pub fn reactant_slots(smirks: &str) -> usize {
    let lhs = smirks.split(">>").next().unwrap_or("").trim();
    if lhs.is_empty() {
        return 0;
    }
    let mut depth = 0i32;
    let mut dots = 0usize;
    for ch in lhs.chars() {
        match ch {
            '[' => depth += 1,
            ']' => depth -= 1,
            '.' if depth == 0 => dots += 1,
            _ => {}
        }
    }
    dots + 1
}

/// One structural match of a record against a vessel: the substrates it
/// would consume (registry keys, coefficient one each) and the products
/// the oracle named for them.
#[derive(Debug, Clone)]
struct Matched {
    substrates: Vec<String>,
    products: Vec<String>,
}

/// What asking one record about a vessel came to, structurally.
enum MatchOutcome {
    Matched(Matched),
    NoMatch,
    /// The pattern matched but the oracle could not carry the products
    /// into the registry — a structure nobody curated, or a template that
    /// failed its own conservation check. The substrates are kept so the
    /// gates can still be asked: an unnameable product matters only where
    /// the family would actually fire.
    Refused {
        substrates: Vec<String>,
        why: Phrase,
    },
}

/// The key an oracle uses when the structure it made has no registry
/// name — the one refusal the router files as a REGISTRY gap rather than
/// a model boundary. Named here, beside the switch that reads it, so the
/// two cannot drift: an oracle lives in another crate.
pub const UNNAMEABLE_PRODUCT: &str = "not-modeled.unnameable-product";

/// A family whose structure matched and whose gates all admitted, with
/// the extent its outcome model allows.
#[derive(Debug, Clone)]
pub struct Ready {
    pub family: String,
    pub version: u32,
    pub gates_passed: Vec<String>,
    pub confidence: FamilyConfidence,
    pub substrates: Vec<String>,
    pub products: Vec<String>,
    /// Signed, in moles of the record as written. Negative runs the
    /// record toward its reactants — an equilibrium met from the product
    /// side.
    pub extent: f64,
}

/// What the router finds in a vessel, without touching it.
#[derive(Debug, Default)]
pub struct Evaluation {
    /// In conflict order.
    pub ready: Vec<Ready>,
    /// Structural matches a gate refused, each naming the gate.
    pub declined: Vec<Declined>,
    /// Structural matches whose gates admit but whose products the oracle
    /// could not carry into the registry — a product nobody curated, or a
    /// template that failed its own conservation check. Spoken as typed
    /// refusals, never dropped; the same match behind a refusing gate is
    /// a quiet decline instead.
    pub refused: Vec<Phrase>,
}

/// The reaction-family equilibrator: audited records, matched through a
/// structural oracle, gated, and applied to the vessel ledger.
pub struct FamilyRouter<O: StructureOracle> {
    oracle: O,
    records: Vec<FamilyRecord>,
}

impl<O: StructureOracle> FamilyRouter<O> {
    pub fn new(oracle: O, mut records: Vec<FamilyRecord>) -> Self {
        records.sort_by(conflict_order);
        FamilyRouter { oracle, records }
    }

    pub fn records(&self) -> &[FamilyRecord] {
        &self.records
    }

    /// Species in the vessel the oracle can see the structure of, in a
    /// fixed order. A species without a curated structure is never a
    /// candidate: a family asked about it has not matched — it was
    /// never asked.
    fn candidates(&self, vessel: &Vessel) -> Vec<String> {
        let mut keys: Vec<String> = vessel
            .contents
            .iter()
            .filter(|p| p.moles.0 > TRACE)
            .map(|p| p.species.0.clone())
            .chain(
                // The measured hydroxide: a candidate exactly when the tail
                // found free base in its last solve.
                (vessel.free_hydroxide > TRACE).then(|| FREE_HYDROXIDE.to_string()),
            )
            .filter(|k| self.oracle.groups_of(k).is_some())
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    /// The first candidate tuple the record's pattern matches cleanly, in
    /// a fixed order — so the same vessel always yields the same match
    /// regardless of pouring order. Two-slot templates try ordered pairs
    /// of DISTINCT species; a record needing three mapped reactants is
    /// not asked here (none exists yet, and the IR says such a record
    /// should say which slot is which). A tuple whose products the oracle
    /// cannot name does not end the search — another pair in the same
    /// vessel may match cleanly — but is remembered and reported if
    /// nothing does.
    fn find_match(&self, record: &FamilyRecord, candidates: &[String]) -> MatchOutcome {
        let tuples: Vec<Vec<&str>> = match reactant_slots(&record.smirks) {
            0 => {
                return MatchOutcome::Matched(Matched {
                    substrates: Vec::new(),
                    products: Vec::new(),
                })
            }
            1 => candidates.iter().map(|k| vec![k.as_str()]).collect(),
            2 => {
                let mut pairs = Vec::new();
                for a in candidates {
                    for b in candidates {
                        if a != b {
                            pairs.push(vec![a.as_str(), b.as_str()]);
                        }
                    }
                }
                pairs
            }
            _ => return MatchOutcome::NoMatch,
        };
        let mut refused = None;
        for keys in tuples {
            // Structural group requirements are part of the match, not just
            // operating conditions. For example, a carboxylic OH must not
            // masquerade as an alcohol and produce an esterification warning
            // in an acid-only vessel before its temperature gate is checked.
            let groups: Vec<_> = keys
                .iter()
                .filter_map(|key| self.oracle.groups_of(key))
                .flatten()
                .collect();
            if record
                .gates
                .required_groups
                .iter()
                .any(|group| !groups.contains(group))
            {
                continue;
            }
            match self.oracle.apply(record, &keys) {
                Ok(Some(products)) => {
                    return MatchOutcome::Matched(Matched {
                        substrates: keys.iter().map(|k| k.to_string()).collect(),
                        products,
                    })
                }
                Ok(None) => {}
                Err(why) => {
                    if refused.is_none() {
                        refused = Some(MatchOutcome::Refused {
                            substrates: keys.iter().map(|k| k.to_string()).collect(),
                            why,
                        });
                    }
                }
            }
        }
        refused.unwrap_or(MatchOutcome::NoMatch)
    }

    /// Every gate in order; the first refusing gate names itself.
    fn check_gates(
        &self,
        record: &FamilyRecord,
        vessel: &Vessel,
        substrates: &[String],
    ) -> Result<Vec<String>, Declined> {
        let g = &record.gates;
        let declined = |gate: &str, reason: Phrase| Declined {
            detail: Some(Box::new(reason.clone())),
            family: record.id.clone(),
            version: record.version,
            gate: gate.to_string(),
            reason: reason.render(crate::i18n::Locale::EN),
        };
        let mut passed = Vec::new();
        if let Some(medium) = &g.medium {
            medium_admits(medium, vessel).map_err(|why| declined("medium", why))?;
            passed.push("medium".to_string());
        }
        // A rate row speaks only when time passes: on an operation with no
        // elapsed time (an addition, a pour, a named reaction request) the
        // second-order law has had no seconds to run, so the family keeps
        // its temperature gate there and the row decides on `wait`.
        let rate_row = record
            .rate_rows
            .iter()
            .find(|r| substrates.contains(&r.substrate))
            .filter(|_| !vessel.zero_time_dose);
        if let Some(row) = rate_row {
            // A sourced rate replaces the temperature gate for this substrate.
            let kelvin = vessel.temperature.0;
            let litres = vessel.liquid_volume().0;
            // Hydroxide enters the rate law as the certified strong-base
            // reserve, never the instantaneous free OH- of a measurement: a
            // buffer, a weak base or the acetate a finished hydrolysis left
            // behind holds free OH- that the reaction itself would
            // regenerate, and the rate row is measured for caustic soda.
            // The same reserve the named saponification spends
            // (`named_alkaline`); a pool it cannot certify gives none.
            let conc: Vec<f64> = substrates
                .iter()
                .map(|k| {
                    let n = if *k == FREE_HYDROXIDE {
                        crate::named_alkaline::strong_base_reserve(vessel)
                    } else {
                        amount_of(vessel, k)
                    };
                    if litres > 0.0 && n > crate::OBSERVABLE_MOLES {
                        n / litres
                    } else {
                        0.0
                    }
                })
                .collect();
            let a = conc.iter().cloned().fold(f64::INFINITY, f64::min);
            let b = conc.iter().cloned().fold(0.0, f64::max);
            let seconds = if conc.len() >= 2 {
                row.seconds_to_half(kelvin, a, b)
            } else {
                f64::INFINITY
            };
            if seconds.is_nan() || seconds > RATE_ROW_WINDOW_S {
                return Err(declined(
                    "temperature_k",
                    Phrase::new(
                        "family-gate.rate-row-too-slow",
                        "at {actual} K the sourced rate for {species} gives a half-life of {seconds} s here, longer than the {window} s this family runs within",
                        vec![
                            ("actual".into(), Slot::number(format!("{kelvin:.1}"))),
                            ("species".into(), Slot::term("family-species", row.substrate.clone())),
                            (
                                "seconds".into(),
                                Slot::number(if seconds.is_finite() {
                                    format!("{seconds:.0}")
                                } else {
                                    "∞".to_string()
                                }),
                            ),
                            ("window".into(), Slot::number(format!("{RATE_ROW_WINDOW_S:.0}"))),
                        ],
                    ),
                ));
            }
            passed.push("temperature_k".to_string());
        } else if let Some(w) = &g.temperature_k {
            if !w.admits(vessel.temperature.0) {
                return Err(declined(
                    "temperature_k",
                    Phrase::new(
                        "family-gate.temperature",
                        "the vessel stands at {actual} K and the family needs {window} K",
                        vec![
                            (
                                "actual".into(),
                                Slot::number(format!("{:.1}", vessel.temperature.0)),
                            ),
                            ("window".into(), Slot::phrase(describe_window(w.min, w.max))),
                        ],
                    ),
                ));
            }
            passed.push("temperature_k".to_string());
        }
        if let Some(w) = &g.ph {
            match vessel.solution.as_ref().map(|s| s.ph) {
                None => {
                    return Err(declined(
                        "ph",
                        Phrase::bare(
                            "family-gate.ph-uncharacterised",
                            "no characterised aqueous solution to read a pH from — the gate declines rather than assuming neutrality",
                        ),
                    ))
                }
                Some(ph) => {
                    if !(w.min.is_none_or(|m| ph >= m) && w.max.is_none_or(|m| ph <= m)) {
                        return Err(declined(
                            "ph",
                            Phrase::new(
                                "family-gate.ph-outside",
                                "pH {actual} is outside {window}",
                                vec![
                                    ("actual".into(), Slot::number(format!("{ph:.2}"))),
                                    ("window".into(), Slot::phrase(describe_window(w.min, w.max))),
                                ],
                            ),
                        ));
                    }
                }
            }
            passed.push("ph".to_string());
        }
        if let Some(c) = &g.catalyst {
            // A species is present by amount; free acidity is present by
            // concentration, so the gate does not depend on the beaker.
            let present = |key: &str| {
                if key == FREE_PROTON {
                    let litres = vessel.liquid_volume().0;
                    litres > 0.0 && amount_of(vessel, key) / litres >= CATALYTIC_ACIDITY_MOL_PER_L
                } else {
                    amount_of(vessel, key) > TRACE
                }
            };
            let (ok, wanted) = match c {
                CatalystGate::Species { key } => {
                    (present(key), Slot::term("family-species", key.clone()))
                }
                CatalystGate::AnyOf { keys } => {
                    (keys.iter().any(|k| present(k)), catalyst_alternatives(keys))
                }
            };
            if !ok {
                return Err(declined(
                    "catalyst",
                    Phrase::new(
                        "family-gate.catalyst-missing",
                        "no {wanted} in the vessel — the family needs its catalyst present",
                        vec![("wanted".into(), wanted)],
                    ),
                ));
            }
            passed.push("catalyst".to_string());
        }
        if g.light.is_some() {
            return Err(declined(
                "light",
                Phrase::bare(
                    "family-gate.light-unreadable",
                    "irradiation reaches the bench as a typed event, not as a state the vessel keeps (BRD-076); a light gate cannot yet be read, so it declines",
                ),
            ));
        }
        if !g.required_groups.is_empty() {
            let mut seen: Vec<String> = Vec::new();
            for key in substrates {
                match self.oracle.groups_of(key) {
                    Some(groups) => seen.extend(groups),
                    None => {
                        return Err(declined(
                            "required_groups",
                            Phrase::new(
                                "family-gate.structure-missing",
                                "{species} has no curated structure, so its groups cannot be seen",
                                vec![("species".into(), Slot::term("family-species", key.clone()))],
                            ),
                        ))
                    }
                }
            }
            if let Some(missing) = g.required_groups.iter().find(|r| !seen.contains(r)) {
                return Err(declined(
                    "required_groups",
                    Phrase::new(
                        "family-gate.required-group-missing",
                        "no substrate carries a {group} group",
                        vec![("group".into(), Slot::term("family-group", missing.clone()))],
                    ),
                ));
            }
            passed.push("required_groups".to_string());
        }
        if !g.forbidden_groups.is_empty() {
            for p in vessel.contents.iter().filter(|p| p.moles.0 > TRACE) {
                if let Some(groups) = self.oracle.groups_of(&p.species.0) {
                    if let Some(f) = g.forbidden_groups.iter().find(|f| groups.contains(f)) {
                        return Err(declined(
                            "forbidden_groups",
                            Phrase::new(
                                "family-gate.forbidden-group-present",
                                "{species} carries a {group} group, which this family refuses to run beside",
                                vec![
                                    ("species".into(), Slot::term("family-species", p.species.0.clone())),
                                    ("group".into(), Slot::term("family-group", f.clone())),
                                ],
                            ),
                        ));
                    }
                }
            }
            passed.push("forbidden_groups".to_string());
        }
        Ok(passed)
    }

    /// Look, without touching.
    pub fn evaluate(&self, vessel: &Vessel) -> Evaluation {
        let mut out = Evaluation::default();
        let candidates = self.candidates(vessel);
        for record in &self.records {
            let matched = match self.find_match(record, &candidates) {
                MatchOutcome::Matched(m) => m,
                MatchOutcome::NoMatch => continue,
                // Citric acid beside a sugar's alcohol group matches the
                // esterification pattern in every glass of lemonade; the
                // ester nobody curated is worth a word only where the
                // family would actually run. Cold and uncatalysed, it
                // declines at its gate like any other match.
                MatchOutcome::Refused { substrates, why } => {
                    match self.check_gates(record, vessel, &substrates) {
                        Ok(_) => out.refused.push(why),
                        Err(d) => out.declined.push(d),
                    }
                    continue;
                }
            };
            let gates = match self.check_gates(record, vessel, &matched.substrates) {
                Ok(g) => g,
                Err(d) => {
                    out.declined.push(d);
                    continue;
                }
            };
            let (reactants, products) = sides(record, &matched);
            match solve_extent(record, vessel, &reactants, &products) {
                Ok(x) if x.abs() > TRACE => out.ready.push(Ready {
                    family: record.id.clone(),
                    version: record.version,
                    gates_passed: gates,
                    confidence: record.confidence,
                    substrates: matched.substrates,
                    products: matched.products,
                    extent: x,
                }),
                Ok(_) => {}
                Err(why) => out.declined.push(Declined {
                    family: record.id.clone(),
                    version: record.version,
                    gate: "outcome".to_string(),
                    reason: why.render(crate::i18n::Locale::EN),
                    detail: Some(Box::new(why)),
                }),
            }
        }
        out
    }
}

fn medium_admits(medium: &MediumGate, vessel: &Vessel) -> Result<(), Phrase> {
    let liquid = |p: &crate::vessel::Portion| {
        matches!(p.phase, Phase::Liquid | Phase::Aqueous) && p.moles.0 > TRACE
    };
    let water_liquid = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && liquid(p));
    let any_liquid = vessel.contents.iter().any(liquid);
    match medium {
        MediumGate::Any => Ok(()),
        MediumGate::Aqueous => {
            let watery = water_liquid && crate::nonaqueous::aqueous_model_admits(vessel);
            // A cached solution describes an earlier question; it cannot
            // override the current liquid inventory's medium admission.
            if watery {
                Ok(())
            } else {
                Err(Phrase::bare(
                    "family-gate.medium-water",
                    "the family runs in water, and this vessel holds no water-majority liquid",
                ))
            }
        }
        MediumGate::OrganicSolvent { solvent } => {
            match crate::nonaqueous::single_organic_solvent(vessel) {
                Some(s) if s == solvent => Ok(()),
                Some(s) => Err(Phrase::new(
                    "family-gate.medium-other-solvent",
                    "the liquid is {actual}, and the family runs in {wanted}",
                    vec![
                        ("actual".into(), Slot::term("family-species", s.to_string())),
                        (
                            "wanted".into(),
                            Slot::term("family-species", solvent.clone()),
                        ),
                    ],
                )),
                None => Err(Phrase::new(
                    "family-gate.medium-no-solvent",
                    "no single water-free {wanted} phase to run in",
                    vec![(
                        "wanted".into(),
                        Slot::term("family-species", solvent.clone()),
                    )],
                )),
            }
        }
        MediumGate::Anhydrous => {
            if vessel.moles_of(&SpeciesId::new("water")).0 > TRACE {
                Err(Phrase::bare(
                    "family-gate.medium-water-present",
                    "water is present, and this family needs it absent",
                ))
            } else {
                Ok(())
            }
        }
        MediumGate::Dry => {
            if any_liquid {
                Err(Phrase::bare(
                    "family-gate.medium-liquid-present",
                    "a liquid is present, and this family runs between dry solids and gases",
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn describe_window(min: Option<f64>, max: Option<f64>) -> Phrase {
    match (min, max) {
        (Some(a), Some(b)) => Phrase::new(
            "family-gate.window-between",
            "between {min} and {max}",
            vec![
                ("min".into(), Slot::number(format!("{a:.1}"))),
                ("max".into(), Slot::number(format!("{b:.1}"))),
            ],
        ),
        (Some(a), None) => Phrase::new(
            "family-gate.window-min",
            "at least {min}",
            vec![("min".into(), Slot::number(format!("{a:.1}")))],
        ),
        (None, Some(b)) => Phrase::new(
            "family-gate.window-max",
            "at most {max}",
            vec![("max".into(), Slot::number(format!("{b:.1}")))],
        ),
        (None, None) => Phrase::bare("family-gate.window-any", "any"),
    }
}

fn catalyst_alternatives(keys: &[String]) -> Slot {
    let mut choices = keys.iter().rev();
    let Some(last) = choices.next() else {
        return Slot::text("");
    };
    choices.fold(Slot::term("family-species", last.clone()), |rest, first| {
        Slot::phrase(Phrase::new(
            "family-gate.alternative",
            "{first} or {rest}",
            vec![
                ("first".into(), Slot::term("family-species", first.clone())),
                ("rest".into(), rest),
            ],
        ))
    })
}

/// One side of a record as (registry key, coefficient) pairs.
type Side = Vec<(String, f64)>;

/// The two sides of a matched record: the structural substrates and
/// products at one each, then the ledger bridge for the species the
/// structural layer does not model.
fn sides(record: &FamilyRecord, m: &Matched) -> (Side, Side) {
    let mut reactants: Side = m.substrates.iter().map(|k| (k.clone(), 1.0)).collect();
    reactants.extend(record.ledger_reactants.iter().map(|(k, c)| (k.clone(), *c)));
    let mut products: Side = m.products.iter().map(|k| (k.clone(), 1.0)).collect();
    products.extend(record.ledger_products.iter().map(|(k, c)| (k.clone(), *c)));
    (reactants, products)
}

/// The extent the outcome model allows, signed. `ToCompletion` runs to
/// the limiting reagent. `Equilibrium` finds the extent at which the
/// mole-basis quotient meets K — valid where the stoichiometric sums
/// match so the volume cancels, which the record is checked for — and
/// may be negative when the mixture already stands past K.
fn solve_extent(
    record: &FamilyRecord,
    vessel: &Vessel,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
) -> Result<f64, Phrase> {
    outcome_extent(&record.outcome, vessel, reactants, products)
}

/// Compute a signed reaction extent from the current inventory, not a preset yield.
/// Shared by the family router and explicit reaction requests.
pub(crate) fn outcome_extent(
    outcome: &OutcomeModel,
    vessel: &Vessel,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
) -> Result<f64, Phrase> {
    let amount = |k: &str| amount_of(vessel, k);
    let forward_max = reactants
        .iter()
        .map(|(k, c)| amount(k) / c)
        .fold(f64::INFINITY, f64::min);
    if !forward_max.is_finite() {
        return Ok(0.0);
    }
    match outcome {
        OutcomeModel::ToCompletion => Ok(forward_max.max(0.0)),
        OutcomeModel::KineticLaw { kinetics_id } => Err(Phrase::new(
            "not-modeled.kinetic-law-not-routed",
            "outcome model kinetic_law ({kinetics}) is not yet routed — BRD-050 owns admitting \
             a rate law from a family",
            vec![("kinetics".to_string(), Slot::text(kinetics_id.clone()))],
        )),
        OutcomeModel::Equilibrium { log_k, .. } => {
            let sum_r: f64 = reactants.iter().map(|(_, c)| c).sum();
            let sum_p: f64 = products.iter().map(|(_, c)| c).sum();
            if (sum_r - sum_p).abs() > 1e-9 {
                return Err(Phrase::new(
                    "not-modeled.unequal-stoichiometric-sums",
                    "the equilibrium model needs equal stoichiometric sums so the volume cancels; \
                     this record has {in_sum} in and {out_sum} out",
                    vec![
                        ("in_sum".to_string(), Slot::number(sum_r.to_string())),
                        ("out_sum".to_string(), Slot::number(sum_p.to_string())),
                    ],
                ));
            }
            let reverse_max = products
                .iter()
                .map(|(k, c)| amount(k) / c)
                .fold(f64::INFINITY, f64::min);
            let ln_k = log_k * std::f64::consts::LN_10;
            // ln Q(x) − ln K: rises with x, because products grow and
            // reactants shrink. Its zero is the extent.
            let f = |x: f64| -> f64 {
                let mut v = -ln_k;
                for (k, c) in products {
                    v += c * (amount(k) + c * x).max(1e-300).ln();
                }
                for (k, c) in reactants {
                    v -= c * (amount(k) - c * x).max(1e-300).ln();
                }
                v
            };
            let lo = if reverse_max.is_finite() {
                -reverse_max
            } else {
                0.0
            };
            let hi = forward_max;
            if f(hi) <= 0.0 {
                return Ok(hi);
            }
            if f(lo) >= 0.0 {
                return Ok(lo);
            }
            let (mut a, mut b) = (lo, hi);
            for _ in 0..200 {
                let mid = 0.5 * (a + b);
                if f(mid) < 0.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            Ok(0.5 * (a + b))
        }
    }
}

fn phase_of(key: &str) -> Result<Phase, String> {
    species::lookup_key(key)
        .map(|d| d.standard_phase)
        .ok_or_else(|| format!("the registry has no species '{key}' to deposit"))
}

#[derive(Debug)]
enum FamilyExtentRefusal {
    Solvent,
    ProductPhase { key: String, detail: String },
}

impl FamilyExtentRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            Self::Solvent => Phrase::bare(
                "solver-reason.family.solvent",
                "The reaction family has insufficient solvent to supply the measured acid/base ions conservatively.",
            ),
            Self::ProductPhase { key, .. } => Phrase::new(
                "solver-reason.family.product-phase",
                "The reaction family cannot resolve a product phase for registry key {key}.",
                vec![("key".into(), Slot::text(key))],
            ),
        }
    }
}

impl std::fmt::Display for FamilyExtentRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Solvent => f.write_str(
                "insufficient solvent to supply the measured acid/base ions conservatively",
            ),
            Self::ProductPhase { detail, .. } => f.write_str(detail),
        }
    }
}

/// Move the matter. Every product phase is resolved BEFORE the first
/// withdrawal: a half-applied transformation would be the one thing
/// worse than none.
fn apply_extent(
    vessel: &mut Vessel,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
    x: f64,
) -> Result<(), FamilyExtentRefusal> {
    let (consumed, formed) = if x >= 0.0 {
        (reactants, products)
    } else {
        (products, reactants)
    };
    let n = x.abs();
    // Free-ion measurements and analytical equivalents are different pools.
    // If a measured ion has no matching analytical portion, its H/O must
    // still come from solvent: H2O -> H+ + OH-. Preflight that withdrawal
    // before changing anything, so a missing solvent cannot half-apply a row.
    let solvent_needed: f64 = consumed
        .iter()
        .map(|(key, coefficient)| {
            if is_virtual(key) {
                (n * coefficient - vessel.moles_of(&SpeciesId::new(key)).0).max(0.0)
            } else if key == "water" {
                n * coefficient
            } else {
                0.0
            }
        })
        .sum();
    if solvent_needed > vessel.moles_of(&SpeciesId::new("water")).0 + TRACE {
        return Err(FamilyExtentRefusal::Solvent);
    }
    let phases: Vec<Option<Phase>> = formed
        .iter()
        .map(|(k, _)| {
            if is_virtual(k) {
                Ok(Some(Phase::Aqueous))
            } else {
                phase_of(k)
                    .map(Some)
                    .map_err(|detail| FamilyExtentRefusal::ProductPhase {
                        key: k.clone(),
                        detail,
                    })
            }
        })
        .collect::<Result<_, _>>()?;
    for (k, c) in consumed {
        let withdrawn = vessel.withdraw(&SpeciesId::new(k), Moles(n * c)).0;
        let deficit = (n * c - withdrawn).max(0.0);
        if is_virtual(k) && deficit > 0.0 {
            vessel.withdraw(&SpeciesId::new("water"), Moles(deficit));
            let counterpart = if k == FREE_HYDROXIDE {
                FREE_PROTON
            } else {
                FREE_HYDROXIDE
            };
            vessel.deposit(SpeciesId::new(counterpart), Moles(deficit), Phase::Aqueous);
        }
        match k.as_str() {
            FREE_HYDROXIDE => vessel.free_hydroxide = (vessel.free_hydroxide - n * c).max(0.0),
            FREE_PROTON => vessel.free_proton = (vessel.free_proton - n * c).max(0.0),
            _ => {}
        }
    }
    for ((k, c), phase) in formed.iter().zip(phases) {
        if let Some(phase) = phase {
            vessel.deposit(SpeciesId::new(k), Moles(n * c), phase);
        }
    }
    // The aqueous tail reads this current; a family that moves ions has
    // to leave it right, exactly as `curated.rs` does.
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
    Ok(())
}

fn equation_of(
    record: &FamilyRecord,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
) -> String {
    let side = |s: &[(String, f64)]| {
        s.iter()
            .map(|(k, c)| {
                if (*c - 1.0).abs() < 1e-12 {
                    k.clone()
                } else {
                    format!("{c} {k}")
                }
            })
            .collect::<Vec<_>>()
            .join(" + ")
    };
    let arrow = match record.outcome {
        OutcomeModel::Equilibrium { .. } => "⇌",
        _ => "→",
    };
    format!("{} {arrow} {}", side(reactants), side(products))
}

fn boundary_of(record: &FamilyRecord, ready: &Ready) -> String {
    let gates = if ready.gates_passed.is_empty() {
        "none required".to_string()
    } else {
        ready.gates_passed.join(", ")
    };
    let direction = if ready.extent < 0.0 {
        "; ran toward the reactants, because the mixture stood past its equilibrium"
    } else {
        ""
    };
    format!(
        "{} (family {} v{}, {:?}; gates passed: {gates}{direction})",
        record.refusal_domain, record.id, record.version, record.confidence
    )
}

impl<O: StructureOracle> Equilibrator for FamilyRouter<O> {
    fn name(&self) -> &'static str {
        "reaction-families"
    }

    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Curated
    }

    /// A family that would fire, or a match the registry cannot carry —
    /// both are this solver having something to say. A gate decline is
    /// not: the vessel was examined and the answer is "not under these
    /// conditions", which `capability` reports in words without adding
    /// a line to every step of a lesson that never meant to esterify.
    fn applies(&self, vessel: &Vessel) -> bool {
        let e = self.evaluate(vessel);
        !e.ready.is_empty() || !e.refused.is_empty()
    }

    fn capability(&self, vessel: &Vessel) -> CapabilityReport {
        let e = self.evaluate(vessel);
        let applicability = if !e.ready.is_empty() {
            Applicability::Applicable
        } else if !e.declined.is_empty() {
            Applicability::NotApplicable {
                reason: e
                    .declined
                    .iter()
                    .map(|d| {
                        format!(
                            "{} v{} declined at {}: {}",
                            d.family, d.version, d.gate, d.reason
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; "),
            }
        } else {
            Applicability::NotApplicable {
                reason: "no reaction family's pattern matches this vessel".to_string(),
            }
        };
        CapabilityReport {
            solver: self.name(),
            applicability,
            is_chemistry: self.chemistry_applies(vessel),
            validity: None,
        }
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut events = Vec::new();
        let mut spoken: Vec<Phrase> = Vec::new();
        // One family per pass, then look again: what the first one made
        // may be what the next one needs, and an equilibrium record
        // re-evaluates to nothing once it stands at K.
        for _ in 0..8 {
            let evaluation = self.evaluate(vessel);
            for why in evaluation.refused {
                if spoken.contains(&why) {
                    continue;
                }
                // On the KEY, not on the English. This test read
                // `why.contains("cannot name")` until I18N-10, so a
                // reworded refusal would have quietly refiled itself as a
                // model boundary — an English sentence doing structural
                // work, which is the whole defect this pass exists to
                // remove.
                let cause = if why.key == UNNAMEABLE_PRODUCT {
                    NotModelledCause::PhaseNotInRegistry
                } else {
                    NotModelledCause::ModelBoundary
                };
                events.push(Event::not_modeled(vessel.id, cause, why.clone()));
                spoken.push(why);
            }
            let Some(ready) = evaluation.ready.into_iter().next() else {
                break;
            };
            let record = self
                .records
                .iter()
                .find(|r| r.id == ready.family)
                .expect("a ready family is one of this router's records");
            let matched = Matched {
                substrates: ready.substrates.clone(),
                products: ready.products.clone(),
            };
            let (reactants, products) = sides(record, &matched);
            apply_extent(vessel, &reactants, &products, ready.extent).map_err(|error| {
                SolveError::NotConverged {
                    reason: Some(Box::new(error.phrase())),
                    solver: "reaction-families".to_string(),
                    detail: error.to_string(),
                }
            })?;
            events.push(Event::OrgReacted {
                vessel: vessel.id,
                name: record.id.clone(),
                equation: equation_of(record, &reactants, &products),
                extent: Moles(ready.extent.abs()),
                boundary: boundary_of(record, &ready),
            });
        }
        Ok(events)
    }

    fn time_boundaries(&self, vessel: &Vessel) -> Vec<Event> {
        self.evaluate(vessel).declined.into_iter().map(|d| {
            // Owned gates retain their structured recipe; old/external
            // declines without one keep the honest by-value fallback.
            let reason = Phrase::new(
                "not-modeled.family-declined-at-gate",
                "{family} v{version} matched, but declined at {gate}: {why}. Waiting does not supply a missing reaction rate or satisfy the condition gate",
                vec![
                    ("family".to_string(), Slot::text(d.family.clone())),
                    ("version".to_string(), Slot::text(d.version.to_string())),
                    ("gate".to_string(), Slot::term("family-gate-label", d.gate.clone())),
                    (
                        "why".to_string(),
                        match &d.detail {
                            Some(recipe) => Slot::phrase((**recipe).clone()),
                            None => Slot::term("family-gate", d.reason.clone()),
                        },
                    ),
                ],
            );
            Event::not_modeled(vessel.id, NotModelledCause::ModelBoundary, reason)
        }).collect()
    }
}

#[cfg(test)]
mod tests;
