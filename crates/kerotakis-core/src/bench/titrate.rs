//! Titration loop and optical/pH endpoint detection helpers for `Bench`.

use crate::ops::{Endpoint, Event, LogEntry, Operator};
use crate::phrase::{Phrase, Slot};
use crate::solve::{
    adiabatic_mix_into, portions_enthalpy, Equilibrator, SafetyScreen, SafetyVerdict,
};
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Kelvin, Liters, Moles};
use crate::vessel::{ThermalMode, Vessel};

use super::{Bench, BenchError};

/// The one word a person would use for the liquid in this vessel.
///
/// EXP-39's self-indicating endpoint reads this and nothing else. There is
/// no visibility constant anywhere in the path: the word comes out of the
/// registry's ε(λ) for whatever is dissolved, Beer–Lambert over the
/// vessel's own path length, and the CIE observer — the same pipeline that
/// paints the bench. Permanganate is its own indicator here for the reason
/// it is one in a flask, that its molar absorptivity is enormous, and a
/// species without a curated spectrum simply cannot end a titration this
/// way, which is the honest answer rather than a silent one.
pub(super) fn liquid_colour_word_of(vessel: &Vessel) -> &'static str {
    let seen = crate::appearance::observe(vessel);
    seen.liquid
        .as_ref()
        .map(|colour| crate::appearance::liquid_colour_word(colour, seen.cloudiness))
        .unwrap_or("colourless")
}

/// Elements named by a bottle key or a native species name. A name that
/// is neither a registry key nor a parseable formula carries no elements,
/// and so is never attributed to the titrant or the analyte.
fn elements_of_name(name: &str) -> std::collections::BTreeSet<String> {
    let formula = species::lookup_key(name).map(|d| d.formula).unwrap_or(name);
    crate::stoich::parse_formula_with(formula, crate::stoich::FormulaDialect::PhreeqcMaster)
        .map(|f| {
            f.counts
                .into_iter()
                .filter(|(_, n)| *n > 0.0)
                .map(|(e, _)| e)
                .collect()
        })
        .unwrap_or_default()
}

/// One dissolved or liquid thing the eye could be reading: a bottle
/// portion (`true`) or a native species row (`false`), by name.
type LiquidKey = (bool, String);

/// Moles of every dissolved or liquid portion and native species row.
/// Moles, not concentrations: the burette's water dilutes everything, and
/// a dilution is not a reaction.
fn liquid_amounts(v: &Vessel) -> std::collections::BTreeMap<LiquidKey, f64> {
    let mut out = std::collections::BTreeMap::new();
    for p in &v.contents {
        if matches!(p.phase, Phase::Aqueous | Phase::Liquid) {
            *out.entry((true, p.species.0.clone())).or_insert(0.0) += p.moles.0.max(0.0);
        }
    }
    if let Some(solution) = &v.solution {
        let kg = solution
            .solvent_kg
            .filter(|kg| kg.is_finite() && *kg > 0.0)
            .unwrap_or(0.0);
        for native in &solution.species {
            *out.entry((false, native.name.clone())).or_insert(0.0) +=
                native.molality.max(0.0) * kg;
        }
    }
    out
}

/// The flask's colour word with some of its dissolved matter taken out of
/// the light path. Solids are never removed: a colour endpoint is read
/// through the liquid.
fn colour_word_without(v: &Vessel, drop: impl Fn(&LiquidKey, f64) -> bool) -> &'static str {
    let mut seen = v.clone();
    seen.contents.retain(|p| {
        !(matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && drop(&(true, p.species.0.clone()), p.moles.0))
    });
    if let Some(solution) = &mut seen.solution {
        let kg = solution
            .solvent_kg
            .filter(|kg| kg.is_finite() && *kg > 0.0)
            .unwrap_or(0.0);
        solution
            .species
            .retain(|n| !drop(&(false, n.name.clone()), n.molality.max(0.0) * kg));
    }
    liquid_colour_word_of(&seen)
}

/// Least rise of the gelled share of a polymer that is worth a sentence.
pub(super) const GEL_VISIBLY_FIRMER: f64 = 0.01;

/// Relative margin below which an amount counts as unchanged.
const COLOUR_ENDPOINT_MARGIN: f64 = 1e-9;

/// "Until colour persists": the colour the TITRANT brings survives.
///
/// The titrant-derived matter is every dissolved thing that carries one
/// of the titrant's characteristic elements (its elements other than H
/// and O, which water already supplies) and of which the flask now holds
/// more than it did before the first drop. Before equivalence the
/// titrant is consumed into its reduced or bound form; past it, its own
/// coloured form accumulates. The endpoint is reached when removing that
/// matter from the light path changes what the eye reports — so a colour
/// produced in the ANALYTE (iron(III) from iron(II), say) never ends a
/// titration, and a colourless titrant never "persists".
fn titrant_colour_persists(
    v: &Vessel,
    titrant_elements: &std::collections::BTreeSet<String>,
    baseline: &std::collections::BTreeMap<LiquidKey, f64>,
) -> bool {
    if titrant_elements.is_empty() {
        return false;
    }
    let increased_titrant = |key: &LiquidKey, moles: f64| {
        let before = baseline.get(key).copied().unwrap_or(0.0);
        moles > before * (1.0 + COLOUR_ENDPOINT_MARGIN)
            && !elements_of_name(&key.1).is_disjoint(titrant_elements)
    };
    let shown = liquid_colour_word_of(v);
    let without = colour_word_without(v, increased_titrant);
    if shown == without {
        return false;
    }
    // The titrant's own increased matter must itself be visibly coloured.
    // A colourless reduced product such as Mn(II) can shift the hue of a
    // strong iron(III) solution by a word without being the titrant's
    // purple endpoint; removing all analyte colour must leave the
    // titrant-derived species visible on their own.
    let mut titrant_only = v.clone();
    titrant_only.contents.retain(|p| {
        !(matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.species.0 != "water"
            && !increased_titrant(&(true, p.species.0.clone()), p.moles.0))
    });
    if let Some(solution) = &mut titrant_only.solution {
        let kg = solution
            .solvent_kg
            .filter(|kg| kg.is_finite() && *kg > 0.0)
            .unwrap_or(0.0);
        solution
            .species
            .retain(|n| increased_titrant(&(false, n.name.clone()), n.molality.max(0.0) * kg));
    }
    liquid_colour_word_of(&titrant_only) != "colourless"
}

/// "Until colour disappears": the colour the flask started with is gone.
///
/// The consumed matter is every dissolved thing of which the flask now
/// holds less than before the first drop. The endpoint is reached when
/// the colour of what is left of it no longer shows: removing it from
/// the light path changes nothing the eye reports. A colour that was
/// never there cannot disappear, so a colourless start never arrives.
fn consumed_colour_disappeared(
    v: &Vessel,
    baseline_colour: &str,
    baseline: &std::collections::BTreeMap<LiquidKey, f64>,
) -> bool {
    if baseline_colour == "colourless" {
        return false;
    }
    let shown = liquid_colour_word_of(v);
    let without = colour_word_without(v, |key, moles| {
        baseline
            .get(key)
            .is_some_and(|&before| moles < before * (1.0 - COLOUR_ENDPOINT_MARGIN))
    });
    shown == without
}

/// The endpoint pH of every acid–base indicator dissolved in this vessel.
fn indicator_endpoints_of(vessel: &Vessel) -> Vec<f64> {
    let mut out: Vec<f64> = vessel
        .contents
        .iter()
        .filter(|p| p.moles.0 > 0.0)
        .filter_map(|p| crate::indicator::lookup(&p.species.0))
        .map(|indicator| indicator.endpoint_ph())
        .collect();
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

impl Bench {
    pub(super) fn titrate_loop(
        &mut self,
        op: Operator,
        solver: &mut dyn Equilibrator,
        screen: &dyn SafetyScreen,
    ) -> Result<Vec<Event>, BenchError> {
        let (vessel, titrant, concentration, step, target_ph, max_steps, endpoint) = match &op {
            Operator::Titrate {
                vessel,
                titrant,
                concentration,
                step,
                target_ph,
                max_steps,
                endpoint,
            } => (
                *vessel,
                titrant.clone(),
                *concentration,
                *step,
                *target_ph,
                *max_steps,
                *endpoint,
            ),
            _ => unreachable!(),
        };

        // Validate the individual inputs before multiplication: two negative
        // factors must not manufacture a positive dose, and NaN must not pass
        // through an ordered comparison. No endpoint range is invented here.
        if !concentration.is_finite() || !step.0.is_finite() || !target_ph.is_finite() {
            return Err(BenchError::InvalidState(
                "titration concentration, volume and pH target must be finite".into(),
            ));
        }
        if concentration <= 0.0 || step.0 <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }
        self.validate_numeric_state()?;

        let data =
            species::lookup(&titrant).ok_or_else(|| BenchError::UnknownSpecies(titrant.clone()))?;
        // The burette holds a standard solution: each step delivers
        // concentration × volume moles of titrant, carried by the water
        // of the step volume. (Delivering the *pure* substance by volume
        // — the previous reading — doses ~50× per mL for NaOH and leaps
        // the whole curve in one step; no practical is run that way.)
        let moles_per_step = Moles(concentration * step.0);
        let water = SpeciesId::new("water");
        let water_data =
            species::lookup(&water).ok_or_else(|| BenchError::UnknownSpecies(water.clone()))?;
        let water_per_step = water_data.moles_from_liters(step);
        if !moles_per_step.0.is_finite() || !water_per_step.0.is_finite() {
            return Err(BenchError::InvalidState(
                "titration dose and carrier amount must be finite".into(),
            ));
        }
        if moles_per_step.0 <= 0.0 || water_per_step.0 <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }

        let mut events = Vec::new();
        let mut curve: Vec<(f64, f64)> = Vec::new();
        // EXP-39: the redox half of the same curve, sparse by design —
        // a step where the engine withholds pe contributes no point,
        // because at equivalence pe is undefined rather than large.
        let mut pe_curve: Vec<(f64, f64)> = Vec::new();

        // Read initial pH if available.
        {
            let v = self.vessel(vessel)?;
            if let Some(info) = &v.solution {
                curve.push((0.0, info.ph));
                if let Some(pe) = info.pe {
                    pe_curve.push((0.0, pe));
                }
            }
        }

        // EXP-39: the flask as the eye finds it before the first drop.
        // A self-indicating endpoint is a *change* from this, not an
        // absolute colour — a titration into an already-yellow solution
        // still has an endpoint, and hard-coding "not colourless" would
        // have declared it reached before the burette was opened.
        let baseline_colour = liquid_colour_word_of(self.vessel(vessel)?);
        // An acid–base indicator in the flask makes the colour endpoint a
        // statement about the indicator, not about whichever colour word a
        // dilution happens to tip over: the eye reads the indicator's
        // change, and that change happens where its sourced transition puts
        // it (`Indicator::endpoint_ph`). Reading the word alone let an
        // overdosed dye "change" colour at pH 0.4 merely by being diluted,
        // and stopped titrations long before equivalence.
        let indicator_endpoints = indicator_endpoints_of(self.vessel(vessel)?);
        let baseline_ph = self.vessel(vessel)?.solution.as_ref().map(|s| s.ph);
        // The colour endpoints are judged against the flask's dissolved
        // inventory before the first drop: what the titrant ADDS (persists)
        // and what it CONSUMES (disappears).
        let baseline_amounts = liquid_amounts(self.vessel(vessel)?);
        let titrant_elements: std::collections::BTreeSet<String> = elements_of_name(&titrant.0)
            .into_iter()
            .filter(|e| e != "H" && e != "O")
            .collect();

        let mut total_volume = Liters(0.0);
        let mut reached = false;
        let mut pe_ever_pinned = false;

        // Every trial starts from the SAME pre-increment inventory. This avoids
        // accumulating matter, heat or gas-exchange events during root finding.
        enum TrialFailure {
            Invalid(BenchError),
            Veto(String),
            Solver(crate::solve::SolveError),
        }
        let validate_trial = |v: &Vessel| {
            let errors = crate::delta::StateDelta::validate_state(v);
            if errors.is_empty() {
                Ok(())
            } else {
                Err(TrialFailure::Invalid(BenchError::InvalidState(
                    errors
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; "),
                )))
            }
        };
        let dose = |start: &Vessel, fraction: f64, solver: &mut dyn Equilibrator| {
            let mut v = start.clone();
            if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                // Main integrates each side along its own Cp(T) rather than
                // multiplying two flat rectangles, and this dose is a FRACTION
                // of the increment while the root is being found — so the
                // enthalpy it carries in is that fraction too. Charging a whole
                // increment's heat for a tenth of a drop moves the very curve
                // the bisection is reading.
                let settled = adiabatic_mix_into(&v, Kelvin::STANDARD, |t| {
                    portions_enthalpy(
                        [
                            (&titrant, fraction * moles_per_step.0, data.standard_phase),
                            (&water, fraction * water_per_step.0, Phase::Liquid),
                        ],
                        Kelvin::STANDARD.0,
                        t,
                    )
                });
                v.temperature = settled;
            }
            v.deposit(
                titrant.clone(),
                Moles(fraction * moles_per_step.0),
                data.standard_phase,
            );
            v.deposit(
                water.clone(),
                Moles(fraction * water_per_step.0),
                Phase::Liquid,
            );
            v.solution = None;
            v.step_start = Some(crate::vessel::StepStart::capture(&v));
            // One increment is delivered with no elapsed time: an open
            // boundary may release only effervescing gas, not relax the
            // solution to room air (see `Vessel::zero_time_dose`).
            v.zero_time_dose = true;
            // Both the full dose and every refinement candidate are checked
            // before safety, applicability or equilibrium hooks see them.
            validate_trial(&v)?;
            let mut trial_events = Vec::new();
            match screen.assess(&v) {
                SafetyVerdict::Allow => {}
                SafetyVerdict::Warn {
                    severity,
                    rule,
                    hazard,
                    real_world,
                } => {
                    trial_events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    });
                }
                SafetyVerdict::Veto { reason } => return Err(TrialFailure::Veto(reason)),
            }
            let before_solve = v.clone();
            let result = if solver.applies(&v) {
                solver.equilibrate(&mut v)
            } else {
                Ok(Vec::new())
            };
            v.step_start = None;
            v.heat_input = None;
            v.zero_time_dose = false;
            v.refresh_pressure();
            let mut solved_events = result.map_err(TrialFailure::Solver)?;
            validate_trial(&v)?;
            // Keep settled-state hazards with this private trial. Refinement
            // discards the full-dose events when it accepts a smaller dose.
            match screen.assess_equilibrated(&before_solve, &v) {
                SafetyVerdict::Allow => {}
                SafetyVerdict::Warn {
                    severity,
                    rule,
                    hazard,
                    real_world,
                } => {
                    trial_events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    });
                }
                SafetyVerdict::Veto { reason } => return Err(TrialFailure::Veto(reason)),
            }
            trial_events.append(&mut solved_events);
            Ok((v, trial_events))
        };

        for _ in 0..max_steps {
            let start = self.vessel(vessel)?.clone();
            if matches!(endpoint, Endpoint::Ph)
                && start
                    .solution
                    .as_ref()
                    .is_some_and(|s| (s.ph - target_ph).abs() <= 1e-4)
            {
                reached = true;
                break;
            }
            let (mut accepted, mut accepted_events) = match dose(&start, 1.0, solver) {
                Ok(result) => result,
                Err(TrialFailure::Invalid(error)) => return Err(error),
                Err(TrialFailure::Veto(reason)) => return Ok(vec![Event::SafetyVeto { reason }]),
                Err(TrialFailure::Solver(e)) => {
                    events.push(Event::SolverFailed {
                        reason: e.owned_reason().cloned().map(Box::new),
                        vessel,
                        solver: solver.name().to_string(),
                        detail: e.to_string(),
                    });
                    break;
                }
            };
            let mut fraction = 1.0;
            let mut refined = false;
            if let (Endpoint::Ph, Some(before), Some(after)) =
                (endpoint, &start.solution, &accepted.solution)
            {
                let mut lo_value = before.ph - target_ph;
                if lo_value * (after.ph - target_ph) <= 0.0 {
                    let (mut lo, mut hi) = (0.0, 1.0);
                    let mut error = (after.ph - target_ph).abs();
                    for _ in 0..48 {
                        if error <= 1e-4 {
                            break;
                        }
                        let mid = 0.5 * (lo + hi);
                        let (trial, trial_events) = match dose(&start, mid, solver) {
                            Ok(result) => result,
                            Err(TrialFailure::Invalid(error)) => return Err(error),
                            Err(TrialFailure::Veto(reason)) => {
                                return Ok(vec![Event::SafetyVeto { reason }]);
                            }
                            Err(TrialFailure::Solver(_)) => break,
                        };
                        let Some(info) = &trial.solution else {
                            break;
                        };
                        let value = info.ph - target_ph;
                        if !value.is_finite() {
                            break;
                        }
                        if lo_value * value <= 0.0 {
                            hi = mid;
                        } else {
                            lo = mid;
                            lo_value = value;
                        }
                        if value.abs() < error {
                            error = value.abs();
                            fraction = mid;
                            accepted = trial;
                            accepted_events = trial_events;
                        }
                    }
                    refined = error <= 1e-4;
                    if !refined {
                        events.push(Event::not_modeled(
                                        vessel,
                                        crate::ops::NotModelledCause::ModelBoundary,
                                        Phrase::bare(
                                            "not-modeled.titration-endpoint-not-refined",
                                            "pH crossing bracketed, but endpoint refinement did not converge to 0.0001 pH; the closest computed state is retained",
                                        ),
                                    ));
                    }
                }
            }
            *self.vessel_mut(vessel)? = accepted;
            // A limitation is said once per titration, not once per drop: a
            // methyl-orange run repeated the indicator-dye notice at every
            // increment, about forty times (D9, 2026-12-01 sweep). Only an
            // identical notice (same key, same slots) is dropped, so a
            // limitation that changes along the curve is still reported.
            accepted_events.retain(|event| {
                !(matches!(event, Event::NotYetModeled { .. }) && events.contains(event))
            });
            events.append(&mut accepted_events);
            total_volume = Liters(total_volume.0 + step.0 * fraction);

            // Read pH after this step.
            let v = self.vessel(vessel)?;
            // The colour is read from the same equilibrated vessel, so a
            // colour seen here is a colour that stays: the endpoint of a
            // self-indicating titration is a statement about equilibrium,
            // not about how long you stand and watch.
            let colour = liquid_colour_word_of(v);
            match &v.solution {
                Some(info) => {
                    let ml = total_volume.0 * 1000.0;
                    let ph = info.ph;
                    curve.push((ml, ph));
                    if let Some(pe) = info.pe {
                        pe_curve.push((ml, pe));
                        pe_ever_pinned = true;
                    }
                    let arrived = match endpoint {
                        Endpoint::Ph => refined || (ph - target_ph).abs() <= 1e-4,
                        Endpoint::Pe { compare, value } => {
                            info.pe.is_some_and(|pe| compare.holds(pe, value))
                        }
                        // An acid–base indicator turns where its sourced
                        // transition puts it, which is both a colour that
                        // appears and one that disappears.
                        Endpoint::ColourPersists | Endpoint::ColourDisappears
                            if baseline_ph.is_some() && !indicator_endpoints.is_empty() =>
                        {
                            let start = baseline_ph.unwrap_or(f64::NAN);
                            indicator_endpoints
                                .iter()
                                .any(|&turn| (start - turn) * (ph - turn) <= 0.0 && start != turn)
                        }
                        Endpoint::ColourPersists => {
                            colour != baseline_colour
                                && titrant_colour_persists(v, &titrant_elements, &baseline_amounts)
                        }
                        Endpoint::ColourDisappears => {
                            consumed_colour_disappeared(v, baseline_colour, &baseline_amounts)
                        }
                    };
                    if arrived {
                        reached = true;
                        break;
                    }
                }
                None => {
                    // Without a characterised solution there is no pH and
                    // no speciation, so no endpoint of any kind can be
                    // read. The colour endpoint is the one exception worth
                    // naming: it is read off the vessel, not the solve —
                    // but an unsolved vessel holds the titrant as the
                    // solid it was added as, and a solid has no ε(λ).
                    events.push(Event::not_modeled(
                        vessel,
                        crate::ops::NotModelledCause::NoSolver,
                        Phrase::bare(
                            "not-modeled.titration-needs-an-aqueous-solver",
                            "titration needs an aqueous solver to compute pH \
                               after each addition — none is wired",
                        ),
                    ));
                    break;
                }
            }
        }

        // CAP-12 promised a titration that "refuses politely when no
        // endpoint is reachable and says why". The pH endpoint keeps its
        // original silence — changing it would rewrite curves that are
        // already pinned — but the EXP-39 endpoints say so, and say which
        // of the two ways they failed: the target was never met, or, for
        // the potentiometric one, no potential was ever definable at all.
        // Those are different findings and a reader is owed the difference:
        // a flask holding only the reduced half of a couple has no
        // potential, and reporting that as "pe never got high enough"
        // would invent a measurement to explain a missing one.
        if !reached && !curve.is_empty() {
            // `{steps}` is a COUNT, `{target}` is the comparison as the
            // reader typed it (`>=`, a number) — notation, not words —
            // and the liquid's colour is an appearance word, which is
            // exactly the distinction a flat `format!` could not carry.
            let steps = || ("steps".to_string(), Slot::number(max_steps.to_string()));
            let target = |compare: crate::ops::Compare, value: f64| {
                (
                    "target".to_string(),
                    Slot::text(format!("{} {value}", compare.symbol())),
                )
            };
            let reason = match endpoint {
                Endpoint::Ph => None,
                Endpoint::Pe { compare, value } if !pe_ever_pinned => Some(Phrase::new(
                    "not-modeled.titration-pe-never-pinned",
                    "the burette ran to its {steps}-step limit without reaching \
                     pe {target}: no potential was pinned at any point in this \
                     titration. With only one oxidation state of a couple in the \
                     flask the electron balance has no root, so pe is undefined \
                     rather than low — add the other half of a redox couple, or \
                     titrate to a colour instead",
                    vec![steps(), target(compare, value)],
                )),
                Endpoint::Pe { compare, value } => Some(Phrase::new(
                    "not-modeled.titration-pe-out-of-reach",
                    "the burette ran to its {steps}-step limit without reaching \
                     pe {target}; the last potential this flask pinned was {last}",
                    vec![
                        steps(),
                        target(compare, value),
                        (
                            "last".to_string(),
                            Slot::number(format!(
                                "{:.2}",
                                pe_curve.last().map(|&(_, pe)| pe).unwrap_or(f64::NAN)
                            )),
                        ),
                    ],
                )),
                Endpoint::ColourPersists => Some(Phrase::new(
                    "not-modeled.titration-colour-persists",
                    "the burette ran to its {steps}-step limit and the liquid is \
                     still {colour}: either the endpoint is further away \
                     than {steps} increments, or nothing here carries a curated \
                     absorption spectrum for the eye to read. Raise `max`, or \
                     titrate to a pH or a pe instead",
                    vec![
                        steps(),
                        (
                            "colour".to_string(),
                            Slot::term("appearance", baseline_colour),
                        ),
                    ],
                )),
                Endpoint::ColourDisappears => Some(Phrase::new(
                    "not-modeled.titration-colour-disappears",
                    "the burette ran to its {steps}-step limit and the colour \
                     it was meant to remove still shows: the liquid is \
                     {colour}. Either the endpoint is further away than \
                     {steps} increments, or the flask began without a colour \
                     the titrant consumes. Raise `max`, or titrate to a pH or \
                     a pe instead",
                    vec![
                        steps(),
                        (
                            "colour".to_string(),
                            Slot::term("appearance", liquid_colour_word_of(self.vessel(vessel)?)),
                        ),
                    ],
                )),
            };
            if let Some(reason) = reason {
                events.push(Event::not_modeled(
                    vessel,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
            }
        }

        let final_ph = curve.last().map(|&(_, p)| p).unwrap_or(f64::NAN);
        let step_count = if curve.is_empty() {
            0
        } else {
            (curve.len() as u32).saturating_sub(1)
        };

        if step_count > 0 || reached {
            events.push(Event::Titrated {
                vessel,
                titrant,
                concentration,
                steps: step_count,
                total_volume,
                final_ph,
                curve,
                pe_curve,
                endpoint_reached: Some(reached),
                endpoint,
            });
        }

        self.log.push(LogEntry {
            step: self.log.len(),
            operator: op,
            events: events.clone(),
        });
        Ok(events)
    }
}
