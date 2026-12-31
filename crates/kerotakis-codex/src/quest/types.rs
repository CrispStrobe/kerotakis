//! Quest specification, claim, state, and output data types.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use kerotakis_core::Event;

/// One line of prose per register, like every codex surface.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Registers {
    pub lv1: String,
    pub lv2: String,
    pub lv3: String,
}

impl Registers {
    pub fn at(&self, level: u8) -> &str {
        match level {
            1 => &self.lv1,
            2 => &self.lv2,
            _ => &self.lv3,
        }
    }
}

/// A hint that fires once when its event pattern first matches.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Nudge {
    pub id: String,
    /// Codex claim syntax: `kind` or `kind:detail` (see
    /// [`crate::event_matches`]).
    pub when: String,
    pub say: Registers,
}

/// Shape-distinguished (untagged): a claim with `matches` is an event
/// claim, with `alias` an identify claim, with `quantity`+`target`+
/// `tolerance` a value claim. TOML stays flat and human-writable.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClaimKind {
    /// An event of this kind (codex `kind:detail` syntax) occurred.
    Event { matches: String },
    /// A quantity of the solved state reached `target ± tolerance`.
    /// `quantity` is one of `ph`, `temperature_c`, `mass_g`,
    /// `moles:<species>`, `molarity:<species>`.
    Value {
        vessel: String,
        quantity: String,
        target: f64,
        tolerance: f64,
    },
    /// The learner correctly named a sealed unknown
    /// (`quest answer <alias> <species>`).
    Identify { alias: String },
    /// WORLD-005 — PRODUCE: this species actually appeared, in a quantity
    /// worth seeing. Reads the step's own typed events (a precipitate, an
    /// evolved gas, a dissolution) rather than the bench, because producing
    /// a thing and having been handed it are different acts.
    Produce {
        produce: String,
        #[serde(default)]
        minimum_moles: f64,
    },
    /// WORLD-005 — SEPARATE: the sample came apart into this many
    /// components the instruments can tell apart.
    ///
    /// Two materially different solutions both count, which is the point:
    /// a column that baseline-resolves them, or a funnel that leaves them
    /// in different layers. Neither is the author's intended one.
    Separate { separate: u32 },
    /// WORLD-005 — COMPARE: two vessels differ, by enough to mean it.
    Compare {
        /// Same quantity vocabulary as a value claim.
        compare: String,
        /// Exactly two vessel words, `["v1", "v2"]`.
        between: Vec<String>,
        #[serde(default)]
        differ_by: f64,
    },
    /// WORLD-005 — DESIGN: the learner BUILT something, evidenced by a
    /// transport train of at least this many connected stages.
    Design { design: u32 },
    /// WORLD-005 — EXPLAIN: the learner stated the answer to a named
    /// question (`quest answer <topic> <answer>`), checked against the
    /// quest's own `explanations` table.
    Explain { explain: String },
}

/// WORLD-005: why a claim is not satisfied yet.
///
/// A stable tag with parameters, never prose — the same rule the catalog
/// follows, and for the same reason: the client says it in the learner's
/// language, and two clients say the same thing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "unmet", rename_all = "snake_case")]
pub enum Unmet {
    /// No qualifying evidence at all yet.
    NothingYet,
    /// Seen, but not enough of it.
    BelowThreshold { got: f64, wanted: f64 },
    /// The quantity was never measured on that vessel.
    NotMeasured { quantity: String },
    /// Measured, but not at the target.
    OutOfTolerance {
        got: f64,
        target: f64,
        tolerance: f64,
    },
    /// Separated, but not into enough distinguishable components.
    TooFewComponents { got: u32, wanted: u32 },
    /// Compared, but the two are closer than the claim asks.
    NoDifference { got: f64, wanted: f64 },
    /// A sealed unknown that has not been named.
    NotNamed { alias: String },
    /// A question that has not been answered.
    NotExplained { topic: String },
    /// Built, but not enough stages.
    TooFewStages { got: u32, wanted: u32 },
}

/// What one claim looks like right now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClaimStatus {
    pub id: String,
    pub satisfied: bool,
    /// Absent once satisfied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unmet: Option<Unmet>,
}

/// The chromatographic resolution below which two peaks are one component
/// on the trace. R = 2·Δt_R/(w₁+w₂).
const BASELINE_RESOLUTION: f64 = 1.0;

/// The share-of-the-lower-layer spread a funnel must achieve before it has
/// told two solutes apart rather than carrying both across. Measured
/// against the shipped separation sample: 0.024 at 10 mL of extracting
/// solvent, 0.107 at 50, 0.190 at 100 — so the bar sits between a token
/// splash and a real, sample-sized extraction.
const PARTITION_SPREAD: f64 = 0.15;

/// How many components a peak table actually shows. Peaks closer than
/// baseline resolution co-elute into one, exactly as they would on the
/// recorder trace, so a failed separation cannot pass on raw peak count.
pub fn resolved_components(peaks: &[kerotakis_core::ops::ElutedPeak]) -> u32 {
    let mut ordered: Vec<&kerotakis_core::ops::ElutedPeak> = peaks.iter().collect();
    ordered.sort_by(|a, b| {
        a.retention_time_s
            .partial_cmp(&b.retention_time_s)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut components = 0u32;
    let mut previous: Option<&kerotakis_core::ops::ElutedPeak> = None;
    for peak in ordered {
        match previous {
            None => components = 1,
            Some(prev) => {
                let spread = prev.width_s + peak.width_s;
                let resolution = if spread > 0.0 {
                    2.0 * (peak.retention_time_s - prev.retention_time_s) / spread
                } else {
                    0.0
                };
                if resolution >= BASELINE_RESOLUTION {
                    components += 1;
                }
            }
        }
        previous = Some(peak);
    }
    components
}

/// Components a funnel told apart: solutes whose shares of the lower layer
/// span at least [`PARTITION_SPREAD`]. A solvent that carried the whole
/// sample across separated nothing, however many solutes it moved.
pub(super) fn partitioned_components(events: &[Event]) -> u32 {
    let mut fractions: Vec<f64> = Vec::new();
    for event in events {
        if let Event::Partitioned { fraction_lower, .. } = event {
            fractions.push(*fraction_lower);
        }
    }
    if fractions.len() < 2 {
        return 0;
    }
    let max = fractions.iter().cloned().fold(f64::MIN, f64::max);
    let min = fractions.iter().cloned().fold(f64::MAX, f64::min);
    if max - min >= PARTITION_SPREAD {
        fractions.len() as u32
    } else {
        0
    }
}

/// Moles of `key` this step actually PRODUCED, by the engine's own account.
pub(super) fn produced_moles(events: &[Event], key: &str) -> Option<f64> {
    let mut total: Option<f64> = None;
    for event in events {
        let contribution = match event {
            Event::Precipitated { species, moles, .. }
            | Event::GasEvolved { species, moles, .. }
            | Event::Dissolved { species, moles, .. } => (species.0 == key).then_some(moles.0),
            _ => None,
        };
        if let Some(amount) = contribution {
            total = Some(total.unwrap_or(0.0) + amount);
        }
    }
    total
}

#[derive(Debug, Clone)]
pub enum Quantity {
    Ph,
    TemperatureC,
    MassG,
    Moles(String),
    /// mol/L over the computed liquid volume (Σ n·M/ρ of liquid
    /// portions). A model, stated: solution volume ≈ solvent volume.
    Molarity(String),
}

pub fn parse_quantity(s: &str) -> Result<Quantity, String> {
    match s.split_once(':') {
        None => match s {
            "ph" => Ok(Quantity::Ph),
            "temperature_c" => Ok(Quantity::TemperatureC),
            "mass_g" => Ok(Quantity::MassG),
            other => Err(format!(
                "unknown quantity '{other}' (ph, temperature_c, mass_g,                  moles:<species>, molarity:<species>)"
            )),
        },
        Some(("moles", key)) => Ok(Quantity::Moles(key.to_string())),
        Some(("molarity", key)) => Ok(Quantity::Molarity(key.to_string())),
        Some((other, _)) => Err(format!("unknown quantity '{other}:…'")),
    }
}

/// One completion condition, with its own prose so status can speak
/// without leaking what a sealed claim is really checking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claim {
    pub id: String,
    pub title: Registers,
    #[serde(flatten)]
    pub kind: ClaimKind,
}

/// WORLD-004: where a mission sits in the world.
///
/// Placement is content, not code: the campus map reads it instead of a
/// hard-coded district table, so adding a mission to a district is a TOML
/// edit rather than a release.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Placement {
    /// Stable district id (`discovery-hall`, `matter-gardens`, …).
    pub district: String,
    /// Optional chapter within the district's story.
    #[serde(default)]
    pub chapter: Option<String>,
    /// Sort key inside the district; ties fall back to the quest id.
    #[serde(default)]
    pub order: Option<u32>,
}

/// WORLD-004: one materially different way to finish a mission.
///
/// A route is an AND of the claims it names; a mission with routes is an OR
/// of its routes. Deliberately the same combinator the web client's outcome
/// contracts use (GUI-080), because a learner separating a mixture on a
/// column and one separating it in a funnel have both separated the mixture,
/// and neither the engine nor the client may prefer the author's first idea.
///
/// A mission with NO routes is the v1 shape: every required claim, in any
/// order. That is what makes every shipped quest a valid v2 quest already.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    /// Names the approach, per register — shown only when a mission offers
    /// more than one, so a single-route mission never mentions a choice
    /// that does not exist.
    pub label: Registers,
    /// Claim ids that together satisfy this route.
    pub claims: Vec<String>,
}

/// WORLD-004: something the run must NOT do.
///
/// Constraints are how a mission says "not like that" without prescribing
/// what to do instead: a violation is recorded and spoken, never blocked,
/// because a lab that refuses the mistake never teaches it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Constraint {
    pub id: String,
    /// Codex claim syntax, same matcher as a nudge or an event claim.
    pub forbid: String,
    pub say: Registers,
}

/// WORLD-004: what completing a mission is worth.
///
/// Rewards are DECLARED here and granted by derivation from completion —
/// they are not a ledger the save mutates, because a granted-rewards list is
/// a second copy of the truth that a failed write drops and a retried one
/// grants twice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reward {
    /// `equipment` (a catalog verb or `measure:<token>`) or `reagent`
    /// (a registry species key).
    pub kind: String,
    /// The catalog id this reward grants — the same id space WORLD-003's
    /// catalog answers with.
    pub id: String,
}

/// Schema version. Absent means 1: every quest written before v2 existed.
fn schema_v1() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestSpec {
    pub id: String,
    pub title: Registers,
    pub goal: Registers,
    #[serde(default)]
    pub nudges: Vec<Nudge>,
    pub claims: Vec<Claim>,
    /// Sealed reagents: alias → real registry species. The alias is
    /// what the learner sees and types; the chemistry underneath is
    /// never altered — only the display layer wears the mask.
    #[serde(default)]
    pub unknowns: BTreeMap<String, String>,
    /// Everything else the mask must cover, alias → species keys. A
    /// dissolved unknown does not sit in the vessel under its own name:
    /// it dissociates, and a census line reading `Na+` answers the quest
    /// no less than one reading `NaCl`. The quest author, who knows what
    /// the sample becomes on the bench, lists those keys here; keys of
    /// species the learner is meant to identify by measurement, not by
    /// reading (`H+`, `OH-` — water's own) do not belong in this list.
    #[serde(default)]
    pub covers: BTreeMap<String, Vec<String>>,

    // ── WORLD-004: schema v2. Every field below defaults, so a v1 quest
    // parses unchanged and behaves exactly as it did. ──────────────────
    /// 1 for quests written before v2. Never asserted against — it is here
    /// so a future breaking change can be detected rather than guessed.
    #[serde(default = "schema_v1")]
    pub version: u8,
    /// Where this mission sits in the world.
    #[serde(default)]
    pub placement: Option<Placement>,
    /// Alternative valid solutions. Empty = every required claim (v1).
    #[serde(default)]
    pub routes: Vec<Route>,
    /// Claim ids that are optional discoveries rather than requirements.
    ///
    /// TOML trap worth knowing: this is a ROOT key, so it must be written
    /// above the first `[[claims]]` table. Written below one it silently
    /// becomes a field of that claim and is ignored — serde has no way to
    /// refuse it, because `Claim` flattens `ClaimKind` and `flatten` and
    /// `deny_unknown_fields` cannot be combined. Same for `version`.
    #[serde(default)]
    pub discoveries: BTreeSet<String>,
    /// What the run must not do.
    #[serde(default)]
    pub constraints: Vec<Constraint>,
    /// What finishing is worth.
    #[serde(default)]
    pub rewards: Vec<Reward>,
    /// WORLD-005: topic → the answer an EXPLAIN claim accepts. Answered
    /// through the same channel a sealed unknown is named, because from
    /// the learner's side both are "say what you worked out".
    #[serde(default)]
    pub explanations: BTreeMap<String, String>,
}

impl QuestSpec {
    /// Claims that must be satisfied, as opposed to discoveries a learner
    /// may find and is never required to.
    pub fn required_claims(&self) -> impl Iterator<Item = &Claim> {
        self.claims
            .iter()
            .filter(|claim| !self.discoveries.contains(&claim.id))
    }

    /// Is this quest finished?
    ///
    /// With no routes, the v1 rule: every required claim. With routes, any
    /// one route in full — which is what lets two materially different
    /// solutions both be right.
    pub fn is_complete(&self, state: &QuestState) -> bool {
        if self.routes.is_empty() {
            return self
                .required_claims()
                .all(|claim| state.satisfied.contains(&claim.id));
        }
        self.routes
            .iter()
            .any(|route| route.claims.iter().all(|id| state.satisfied.contains(id)))
    }

    /// The route the learner actually completed, if any.
    pub fn completed_route(&self, state: &QuestState) -> Option<&Route> {
        self.routes
            .iter()
            .find(|route| route.claims.iter().all(|id| state.satisfied.contains(id)))
    }
}

/// Live progress of one started quest.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuestState {
    pub satisfied: BTreeSet<String>,
    pub fired: BTreeSet<String>,
    /// WORLD-004 constraint ids this run has tripped. Recorded, never
    /// blocking: the mistake is the lesson, and a mission that refuses to
    /// let it happen cannot teach it.
    #[serde(default)]
    pub violated: BTreeSet<String>,
    pub complete: bool,
}

/// What one observation pass produced, in the order it should be told.
#[derive(Debug, Clone)]
pub enum QuestOutput {
    Nudge {
        quest: String,
        say: Registers,
    },
    /// A constraint was tripped: said once, never blocking.
    ConstraintViolated {
        quest: String,
        say: Registers,
    },
    /// A claim was satisfied. Carries the claim's stable id as well as its
    /// prose: a client that already knows its claims by id should not have
    /// to recognise one by comparing a sentence, which two claims sharing a
    /// title would defeat.
    ClaimSatisfied {
        claim: String,
        quest: String,
        title: Registers,
    },
    Completed {
        quest: String,
        title: Registers,
    },
}
