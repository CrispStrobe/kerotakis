//! EXP-0: the quest engine. A lesson is a corridor — a script replayed.
//! A quest is the opposite: a stated goal, a fully open bench, nudges
//! that fire on what the learner actually does, and completion claims
//! satisfiable in any order. Nine audit parts of EXPERIMENTS.md wait
//! behind this module.
//!
//! Three claim kinds carry all of it: EVENT claims reuse the codex's
//! own `kind:detail` syntax and matcher; VALUE claims read the solved
//! state (pH, temperature, mass, moles, molarity) against a target ±
//! tolerance — the numeric-goal essence of the quantitative corpora;
//! IDENTIFY claims close the sealed-unknown loop — the quest hides a
//! species behind an alias, the engine computes it truthfully
//! underneath, and naming it from measurements IS the game.
//!
//! Nudges fire at most once, never block, and never prescribe the only
//! next step. Multiple quests run concurrently by construction; the
//! engine is a matcher, not a narrator — the codex remains the
//! pedagogical voice.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use kerotakis_core::{species, Bench, Event, SpeciesId};

mod lint;
mod types;

pub use lint::{lint, load_dir};
pub use types::{
    parse_quantity, resolved_components, Claim, ClaimKind, ClaimStatus, Constraint, Nudge,
    Placement, Quantity, QuestOutput, QuestSpec, QuestState, Registers, Reward, Route, Unmet,
};
use types::{partitioned_components, produced_moles};

/// The computed liquid volume of a vessel in litres — Σ n·M/ρ over
/// liquid portions. The stated model boundary for molarity claims.
fn liquid_volume_l(bench: &Bench, vessel: kerotakis_core::VesselId) -> f64 {
    bench
        .vessel(vessel)
        .map(|v| {
            v.contents
                .iter()
                .filter(|p| p.phase == species::Phase::Liquid)
                .filter_map(|p| {
                    species::lookup(&p.species)
                        .map(|d| p.moles.0 * d.molar_mass / d.density / 1000.0)
                })
                .sum()
        })
        .unwrap_or(0.0)
}

fn value_now(bench: &Bench, vessel_word: &str, q: &Quantity) -> Option<f64> {
    let vessel = kerotakis_core::script::parse_vessel(vessel_word).ok()?;
    let v = bench.vessel(vessel).ok()?;
    match q {
        Quantity::Ph => v.solution.as_ref().map(|s| s.ph),
        Quantity::TemperatureC => Some(v.temperature.to_celsius()),
        Quantity::MassG => Some(
            v.contents
                .iter()
                .filter_map(|p| species::lookup(&p.species).map(|d| p.moles.0 * d.molar_mass))
                .sum(),
        ),
        Quantity::Moles(key) => Some(v.moles_of(&SpeciesId::new(key)).0),
        Quantity::Molarity(key) => {
            let vol = liquid_volume_l(bench, vessel);
            if vol <= 0.0 {
                None
            } else {
                Some(v.moles_of(&SpeciesId::new(key)).0 / vol)
            }
        }
    }
}

/// WORLD-005: evaluate one claim against this step's evidence.
///
/// Returns the reason it is not satisfied as a stable tag with parameters,
/// so a client can say "you have 0.3 mL, you need 1" in its own language
/// rather than being handed a sentence in English or a bare false.
///
/// Three of the nine objective kinds are not variants here, deliberately:
/// OBSERVE and MEASURE are event claims (`matches = "observed"`,
/// `matches = "measured"`), and AVOID is a WORLD-004 constraint, which is
/// recorded rather than required because it must never block.
pub fn evaluate_claim(
    spec: &QuestSpec,
    claim: &Claim,
    state: &QuestState,
    events: &[Event],
    bench: &Bench,
) -> ClaimStatus {
    // Already banked: evidence does not un-happen.
    if state.satisfied.contains(&claim.id) {
        return ClaimStatus {
            id: claim.id.clone(),
            satisfied: true,
            unmet: None,
        };
    }
    let unmet = match &claim.kind {
        ClaimKind::Event { matches } => {
            if events.iter().any(|e| crate::event_matches(e, matches)) {
                None
            } else {
                Some(Unmet::NothingYet)
            }
        }
        ClaimKind::Value {
            vessel,
            quantity,
            target,
            tolerance,
        } => match parse_quantity(quantity)
            .ok()
            .and_then(|q| value_now(bench, vessel, &q))
        {
            None => Some(Unmet::NotMeasured {
                quantity: quantity.clone(),
            }),
            Some(now) if (now - target).abs() <= *tolerance => None,
            Some(now) => Some(Unmet::OutOfTolerance {
                got: now,
                target: *target,
                tolerance: *tolerance,
            }),
        },
        // Identify and Explain are satisfied through `answer`, never by
        // watching the bench: naming the thing IS the act.
        ClaimKind::Identify { alias } => Some(Unmet::NotNamed {
            alias: alias.clone(),
        }),
        ClaimKind::Explain { explain } => Some(Unmet::NotExplained {
            topic: explain.clone(),
        }),
        ClaimKind::Produce {
            produce,
            minimum_moles,
        } => match produced_moles(events, produce) {
            None => Some(Unmet::NothingYet),
            Some(got) if got >= *minimum_moles => None,
            Some(got) => Some(Unmet::BelowThreshold {
                got,
                wanted: *minimum_moles,
            }),
        },
        ClaimKind::Separate { separate } => {
            // Either route counts, and the better reading is the one
            // reported: a learner who ran both should be told the truth.
            let by_column = events
                .iter()
                .filter_map(|e| match e {
                    Event::Chromatographed { peaks, .. } => Some(resolved_components(peaks)),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            let by_funnel = if events.iter().any(|e| matches!(e, Event::Drained { .. })) {
                partitioned_components(events)
            } else {
                0
            };
            let got = by_column.max(by_funnel);
            if got >= *separate {
                None
            } else if got == 0 {
                Some(Unmet::NothingYet)
            } else {
                Some(Unmet::TooFewComponents {
                    got,
                    wanted: *separate,
                })
            }
        }
        ClaimKind::Compare {
            compare,
            between,
            differ_by,
        } => {
            let quantity = parse_quantity(compare).ok();
            let read = |word: &String| quantity.as_ref().and_then(|q| value_now(bench, word, q));
            match (
                between.first().and_then(read),
                between.get(1).and_then(read),
            ) {
                (Some(a), Some(b)) => {
                    let difference = (a - b).abs();
                    if difference >= *differ_by {
                        None
                    } else {
                        Some(Unmet::NoDifference {
                            got: difference,
                            wanted: *differ_by,
                        })
                    }
                }
                _ => Some(Unmet::NotMeasured {
                    quantity: compare.clone(),
                }),
            }
        }
        ClaimKind::Design { design } => {
            let stages = events
                .iter()
                .filter_map(|e| match e {
                    Event::Transported { chain, .. } => Some(chain.len() as u32),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            if stages >= *design {
                None
            } else if stages == 0 {
                Some(Unmet::NothingYet)
            } else {
                Some(Unmet::TooFewStages {
                    got: stages,
                    wanted: *design,
                })
            }
        }
    };
    let _ = spec;
    ClaimStatus {
        id: claim.id.clone(),
        satisfied: unmet.is_none(),
        unmet,
    }
}

/// Every claim's status, for a client that wants to show the whole board.
pub fn status(
    spec: &QuestSpec,
    state: &QuestState,
    events: &[Event],
    bench: &Bench,
) -> Vec<ClaimStatus> {
    spec.claims
        .iter()
        .map(|claim| evaluate_claim(spec, claim, state, events, bench))
        .collect()
}

/// Feed one step's events plus the settled bench through every active
/// quest. Answers to sealed unknowns arrive separately via [`answer`].
pub fn observe(
    specs: &[QuestSpec],
    states: &mut BTreeMap<String, QuestState>,
    events: &[Event],
    bench: &Bench,
) -> Vec<QuestOutput> {
    let mut out = Vec::new();
    for spec in specs {
        let Some(state) = states.get_mut(&spec.id) else {
            continue;
        };
        if state.complete {
            continue;
        }
        for nudge in &spec.nudges {
            if state.fired.contains(&nudge.id) {
                continue;
            }
            if events.iter().any(|e| crate::event_matches(e, &nudge.when)) {
                state.fired.insert(nudge.id.clone());
                out.push(QuestOutput::Nudge {
                    quest: spec.id.clone(),
                    say: nudge.say.clone(),
                });
            }
        }
        for constraint in &spec.constraints {
            if state.violated.contains(&constraint.id) {
                continue;
            }
            if events
                .iter()
                .any(|e| crate::event_matches(e, &constraint.forbid))
            {
                state.violated.insert(constraint.id.clone());
                out.push(QuestOutput::ConstraintViolated {
                    quest: spec.id.clone(),
                    say: constraint.say.clone(),
                });
            }
        }
        for claim in &spec.claims {
            if state.satisfied.contains(&claim.id) {
                continue;
            }
            // One evaluator, so what `status` reports and what `observe`
            // banks can never disagree.
            let hit = evaluate_claim(spec, claim, state, events, bench).satisfied;
            if hit {
                state.satisfied.insert(claim.id.clone());
                out.push(QuestOutput::ClaimSatisfied {
                    claim: claim.id.clone(),
                    quest: spec.id.clone(),
                    title: claim.title.clone(),
                });
            }
        }
        if !state.complete && spec.is_complete(state) {
            state.complete = true;
            out.push(QuestOutput::Completed {
                quest: spec.id.clone(),
                title: spec.title.clone(),
            });
        }
    }
    out
}

/// WORLD-007: why an answer was not accepted.
///
/// The last user-facing string in this lane that was English prose crossing
/// the host boundary. It is the same class as a balancing drill shipping its
/// coefficients: something went over the wire that should have been an id.
/// A stable tag with parameters lets a German client say it in German, and
/// lets a contract recognise it without matching on a sentence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum AnswerRefusal {
    /// Named, but not what the alias hides. The measurements already taken
    /// settle it, which is what the rendering says and the id implies.
    WrongGuess { alias: String, guess: String },
    /// Nothing active seals or asks about this alias.
    UnknownAlias { alias: String },
}

impl AnswerRefusal {
    /// The English rendering, kept so hosts that have not yet moved to the
    /// id keep printing exactly what they printed before. Every locale's
    /// version of this belongs in that locale's catalogue, keyed by the tag.
    pub fn said(&self) -> String {
        match self {
            AnswerRefusal::WrongGuess { alias, guess } => format!(
                "{alias} is not {guess} — the measurements you have already \
                 made rule this in or out; look at what they say"
            ),
            AnswerRefusal::UnknownAlias { alias } => {
                format!("no active quest seals an unknown called '{alias}'")
            }
        }
    }
}

impl std::fmt::Display for AnswerRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.said())
    }
}

/// The learner names a sealed unknown. A correct answer satisfies the
/// matching Identify claim; a wrong one is answered with the goal
/// register's diagnosis style — spoken, never punished, never blocking.
pub fn answer(
    specs: &[QuestSpec],
    states: &mut BTreeMap<String, QuestState>,
    alias: &str,
    guess: &str,
) -> Result<Vec<QuestOutput>, String> {
    answer_typed(specs, states, alias, guess).map_err(|refusal| refusal.said())
}

/// The same decision, with the refusal as a stable id rather than a
/// sentence. `answer` is this function plus a rendering, so there is one
/// place a wrong answer is judged and the prose cannot drift from the id.
pub fn answer_typed(
    specs: &[QuestSpec],
    states: &mut BTreeMap<String, QuestState>,
    alias: &str,
    guess: &str,
) -> Result<Vec<QuestOutput>, AnswerRefusal> {
    let mut out = Vec::new();
    let mut seen_alias = false;
    for spec in specs {
        // WORLD-005: an EXPLAIN topic answers through this same channel.
        // Checked first so a quest may name a topic and a sealed sample the
        // same way without the sample's species matcher swallowing it.
        if let Some(expected) = spec.explanations.get(alias) {
            seen_alias = true;
            let Some(state) = states.get_mut(&spec.id) else {
                continue;
            };
            let claim = spec
                .claims
                .iter()
                .find(|c| matches!(&c.kind, ClaimKind::Explain { explain } if explain == alias));
            let Some(claim) = claim else { continue };
            if state.satisfied.contains(&claim.id) {
                continue;
            }
            if guess.trim().eq_ignore_ascii_case(expected.trim()) {
                state.satisfied.insert(claim.id.clone());
                out.push(QuestOutput::ClaimSatisfied {
                    claim: claim.id.clone(),
                    quest: spec.id.clone(),
                    title: claim.title.clone(),
                });
                if spec.is_complete(state) {
                    state.complete = true;
                    out.push(QuestOutput::Completed {
                        quest: spec.id.clone(),
                        title: spec.title.clone(),
                    });
                }
            }
            continue;
        }
        let Some(real) = spec.unknowns.get(alias) else {
            continue;
        };
        seen_alias = true;
        let Some(state) = states.get_mut(&spec.id) else {
            continue;
        };
        let claim = spec
            .claims
            .iter()
            .find(|c| matches!(&c.kind, ClaimKind::Identify { alias: a } if a == alias));
        let Some(claim) = claim else { continue };
        if state.satisfied.contains(&claim.id) {
            continue;
        }
        if guess == real
            || species::lookup(&SpeciesId::new(guess))
                .zip(species::lookup(&SpeciesId::new(real)))
                .is_some_and(|(g, r)| g.key == r.key)
        {
            state.satisfied.insert(claim.id.clone());
            out.push(QuestOutput::ClaimSatisfied {
                claim: claim.id.clone(),
                quest: spec.id.clone(),
                title: claim.title.clone(),
            });
            if spec.is_complete(state) {
                state.complete = true;
                out.push(QuestOutput::Completed {
                    quest: spec.id.clone(),
                    title: spec.title.clone(),
                });
            }
        } else {
            return Err(AnswerRefusal::WrongGuess {
                alias: alias.to_string(),
                guess: guess.to_string(),
            });
        }
    }
    if seen_alias {
        Ok(out)
    } else {
        Err(AnswerRefusal::UnknownAlias {
            alias: alias.to_string(),
        })
    }
}
