//! Named organic reactions and selectivity verbs (`React`) on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_react(
        &mut self,
        op: &Operator,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::React { vessel, reaction } = op else {
            unreachable!("apply_react called with non-React operator");
        };
        let mut events = Vec::new();
        if crate::selectivity::is_selectivity_verb(reaction) {
            let v = self.vessel_mut(*vessel)?;
            events.extend(crate::selectivity::dispatch(v));
        } else {
            match crate::curated::ORG_REACTIONS
                .iter()
                .find(|r| r.name == reaction)
            {
                None => {
                    self.vessel(*vessel)?;
                    *disposition = ApplyDisposition::Unchanged;
                    // The parser vets names, but an operator can arrive
                    // by JSON; refuse out loud rather than panic.
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::NotParameterised,
                        Phrase::new(
                            "not-modeled.no-curated-reaction",
                            "no curated reaction named '{reaction}' — curated: {known}",
                            vec![
                                ("reaction".to_string(), Slot::text(reaction.clone())),
                                (
                                    "known".to_string(),
                                    Slot::texts(
                                        crate::curated::ORG_REACTIONS.iter().map(|r| r.name),
                                    ),
                                ),
                            ],
                        ),
                    ));
                }
                Some(r) if r.name == "saponification" => {
                    let v = self.vessel_mut(*vessel)?;
                    let result = crate::named_alkaline::saponify(v);
                    let ionic = result.as_ref().is_ok_and(|outcome| outcome.ionic);
                    let extent = result.map(|outcome| outcome.extent).map_err(|detail| {
                        Phrase::new(
                            "not-modeled.unproven-strong-base-capacity",
                            "Named hydrolysis cannot certify its strong-base reserve: {detail}",
                            vec![("detail".into(), Slot::text(detail))],
                        )
                    });
                    if let Some(extent) = curated_reaction_extent(
                        extent,
                        &crate::family::OutcomeModel::ToCompletion,
                        r,
                        *vessel,
                        true,
                        &mut events,
                    ) {
                        events.push(Event::OrgReacted {
                            vessel: *vessel, name: r.name.into(),
                            equation: if ionic { "CH3COOC2H5 + OH- → CH3COO- + C2H5OH".into() } else { r.equation.into() },
                            extent: Moles(extent),
                            boundary: if ionic { format!("{} Strong-base capacity is certified from the admitted alkali/anion/acetate inventory; counterions remain owned. This is a requested net ionic conversion, not a rate or heat prediction.", r.boundary) } else { r.boundary.into() },
                        });
                    }
                }
                Some(r) => {
                    let v = self.vessel_mut(*vessel)?;
                    let model = r.equilibrium_log_k.map_or(
                        crate::family::OutcomeModel::ToCompletion,
                        |log_k| crate::family::OutcomeModel::Equilibrium {
                            log_k,
                            source: r.source.into(),
                        },
                    );
                    let reactants = r
                        .reactants
                        .iter()
                        .map(|(k, c)| (k.to_string(), *c))
                        .collect::<Vec<_>>();
                    let products = r
                        .products
                        .iter()
                        .map(|(k, c, _)| (k.to_string(), *c))
                        .collect::<Vec<_>>();
                    let forward_available = !r.reactants.is_empty()
                        && r.reactants.iter().all(|(key, coefficient)| {
                            v.moles_of(&SpeciesId::new(key)).0 / coefficient > 1e-12
                        });
                    let reverse_available =
                        matches!(model, crate::family::OutcomeModel::Equilibrium { .. })
                            && !r.products.is_empty()
                            && r.products.iter().all(|(key, coefficient, _)| {
                                v.moles_of(&SpeciesId::new(key)).0 / coefficient > 1e-12
                            });
                    if let Some(extent) = curated_reaction_extent(
                        crate::family::outcome_extent(&model, v, &reactants, &products),
                        &model,
                        r,
                        *vessel,
                        forward_available || reverse_available,
                        &mut events,
                    ) {
                        if extent >= 0.0 {
                            for (key, coeff) in r.reactants {
                                v.withdraw(&SpeciesId::new(key), Moles(extent * coeff));
                            }
                            for (key, coeff, phase) in r.products {
                                v.deposit(SpeciesId::new(key), Moles(extent * coeff), *phase);
                            }
                        } else {
                            for (key, coeff, _) in r.products {
                                v.withdraw(&SpeciesId::new(key), Moles(-extent * coeff));
                            }
                            for (key, coeff) in r.reactants {
                                let phase = species::lookup_key(key)
                                    .expect("curated reactant")
                                    .standard_phase;
                                v.deposit(SpeciesId::new(key), Moles(-extent * coeff), phase);
                            }
                        }
                        events.push(Event::OrgReacted {
                            vessel: *vessel,
                            name: r.name.to_string(),
                            equation: r.equation.to_string(),
                            extent: Moles(extent),
                            boundary: r.boundary.to_string(),
                        });
                    }
                }
            }
        }
        Ok(events)
    }
}

/// Preserve the existing numerical no-conversion threshold, while keeping a
/// computed equilibrium root distinct from unavailable reactants or a refusal.
pub(super) fn curated_reaction_extent(
    result: Result<f64, Phrase>,
    model: &crate::family::OutcomeModel,
    reaction: &crate::curated::OrgReaction,
    vessel: VesselId,
    direction_available: bool,
    events: &mut Vec<Event>,
) -> Option<f64> {
    let extent = match result {
        Err(detail) => {
            events.push(Event::not_modeled(
                vessel,
                crate::ops::NotModelledCause::ModelBoundary,
                detail,
            ));
            return None;
        }
        Ok(extent) if !extent.is_finite() => {
            events.push(Event::not_modeled(
                vessel,
                crate::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.non-finite-extent",
                    "{reaction} returned a non-finite reaction extent; no conversion applied",
                    vec![("reaction".to_string(), Slot::text(reaction.name))],
                ),
            ));
            return None;
        }
        Ok(extent) => extent,
    };
    if extent.abs() > 1e-12 {
        return Some(extent);
    }
    match model {
        crate::family::OutcomeModel::Equilibrium { .. } if !direction_available => events.push(Event::not_modeled(
                                                                                                   vessel,
                                                                                                   crate::ops::NotModelledCause::NothingToActOn,
                                                                                                   Phrase::new(
                                                                                                       "not-modeled.no-capacity-either-direction",
                                                                                                       "No conversion for {reaction}: neither forward nor reverse reactants provide capacity above the 1e-12 mol no-conversion tolerance",
                                                                                                       vec![("reaction".to_string(), Slot::text(reaction.name))],
                                                                                                   ),
                                                                                               )),
        crate::family::OutcomeModel::Equilibrium { .. } => events.push(Event::OrgReacted {
            vessel,
            name: reaction.name.into(),
            equation: reaction.equation.into(),
            extent: Moles(0.0),
            boundary: format!(
                "Computed equilibrium extent is within the 1e-12 mol no-conversion tolerance; inventory unchanged. {}",
                reaction.boundary
            ),
        }),
        crate::family::OutcomeModel::ToCompletion => events.push(Event::not_modeled(
                                                                     vessel,
                                                                     crate::ops::NotModelledCause::NothingToActOn,
                                                                     Phrase::new(
                                                                         "not-modeled.no-limiting-reactant",
                                                                         "No to-completion conversion for {reaction}: a limiting reactant is absent, depleted, or its capacity is within the 1e-12 mol no-conversion tolerance",
                                                                         vec![("reaction".to_string(), Slot::text(reaction.name))],
                                                                     ),
                                                                 )),
        crate::family::OutcomeModel::KineticLaw { .. } => events.push(Event::not_modeled(
                                                                          vessel,
                                                                          crate::ops::NotModelledCause::ModelBoundary,
                                                                          Phrase::bare(
                                                                              "not-modeled.kinetic-outcome-needs-a-time-model",
                                                                              "A kinetic outcome requires a routed time model; zero extent does not establish equilibrium",
                                                                          ),
                                                                      )),
    }
    None
}
