//! Vessel-to-vessel transfer operators (`Decant`, `Mix`, `Transport`) on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_decant(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Decant { from, to, fraction } = op else {
            unreachable!("apply_decant called with non-Decant operator");
        };
        let mut events = Vec::new();
        if !(0.0..=1.0).contains(fraction) {
            return Err(BenchError::BadFraction);
        }
        if from == to {
            return Err(BenchError::SelfTransfer);
        }
        // Work out what would move, without mutating yet.
        let (would_move, unresolved_move, t_from) = {
            let src = self.vessel(*from)?;
            let moved: Vec<_> = src
                .contents
                .iter()
                .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                .filter_map(|p| {
                    let n = Moles(p.moles.0 * fraction);
                    (n.0 > 0.0).then(|| (p.species.clone(), n, p.phase))
                })
                .collect();
            let unresolved: Vec<_> = src
                .unresolved_materials
                .iter()
                .filter(|portion| material::unresolved_portion_is_liquid(portion))
                .map(|portion| {
                    let mut moved = portion.clone();
                    moved.amount *= fraction;
                    moved
                })
                .filter(|portion| portion.amount > 1e-15)
                .collect();
            (moved, unresolved, src.temperature)
        };

        let created_destination = !self.vessels.iter().any(|vessel| vessel.id == *to);
        self.ensure_destination(*to, &mut events);

        // L0 on the prospective target state, before mutation —
        // pouring one vessel into another can create the hazard.
        let mut probe = self.vessel(*to)?.clone();
        for (s, n, phase) in &would_move {
            probe.deposit(s.clone(), *n, *phase);
        }
        match screen.assess(&probe) {
            SafetyVerdict::Allow => {}
            SafetyVerdict::Warn {
                severity,
                rule,
                hazard,
                real_world,
            } => events.push(Event::HazardWarning {
                severity,
                rule,
                hazard,
                real_world,
            }),
            SafetyVerdict::Veto { reason } => {
                if created_destination {
                    self.vessels.retain(|vessel| vessel.id != *to);
                    events.retain(
                        |event| !matches!(event, Event::VesselCreated { vessel } if *vessel == *to),
                    );
                }
                events.push(Event::SafetyVeto { reason });
                *disposition = ApplyDisposition::Unchanged;
                return Ok(events);
            }
        }

        // Pouring disturbs both free surfaces. Release any localized
        // dye into the ordinary conserved liquid inventory before
        // proportional withdrawal; a zero-fraction rehearsal changes
        // no physical state.
        if *fraction > 0.0 {
            for id in [*from, *to] {
                let count = crate::surface_colour::homogenize(self.vessel_mut(id)?);
                if count > 0 {
                    events.push(Event::SurfaceColourMixed {
                        vessel: id,
                        spot_count: count,
                    });
                }
            }
        }

        // Apply: take the liquid fraction out of `from`…
        let carried = crate::foam::pour(self.vessel_mut(*from)?, *fraction);
        let (portions, aqueous_snapshot, moved_protein, moved_protein_denatured) = {
            let src = self.vessel_mut(*from)?;
            let aqueous_snapshot = AqueousTransferSnapshot::take(src, *fraction)?;
            for p in src.contents.iter_mut() {
                if matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
                    p.moles = Moles(p.moles.0 * (1.0 - fraction));
                }
            }
            src.contents.retain(|p| p.moles.0 > 1e-15);
            for portion in &mut src.unresolved_materials {
                if material::unresolved_portion_is_liquid(portion) {
                    portion.amount *= 1.0 - fraction;
                }
            }
            src.unresolved_materials
                .retain(|portion| portion.amount > 1e-15);
            let moved_protein = src.dissolved_protein_g * fraction;
            let protein_denatured = src.dissolved_protein_denatured_fraction;
            src.dissolved_protein_g -= moved_protein;
            if src.dissolved_protein_g <= 1e-15 {
                src.dissolved_protein_g = 0.0;
                src.dissolved_protein_denatured_fraction = 0.0;
            }
            (
                would_move,
                aqueous_snapshot,
                moved_protein,
                protein_denatured,
            )
        };
        // …and mix it into `to` with the energy balance.
        let dst = self.vessel_mut(*to)?;
        dst.dissolved_protein_g += moved_protein;
        if moved_protein > 0.0 {
            dst.dissolved_protein_denatured_fraction = moved_protein_denatured;
        }
        if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
            let t_new = adiabatic_mix_into(dst, t_from, |t| {
                portions_enthalpy(portions.iter().map(|(s, n, p)| (s, n.0, *p)), t_from.0, t)
            });
            if !portions.is_empty() && (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: *to,
                    from: dst.temperature,
                    to: t_new,
                });
            }
            dst.temperature = t_new;
        }
        for (s, n, phase) in portions {
            dst.deposit(s, n, phase);
        }
        dst.unresolved_materials.extend(unresolved_move);
        if let Some(aqueous_snapshot) = aqueous_snapshot {
            aqueous_snapshot.deposit(dst)?;
        }
        crate::foam::receive(dst, carried);
        events.push(Event::Transferred {
            from: *from,
            to: *to,
            fraction: *fraction,
        });
        Ok(events)
    }

    pub(super) fn apply_mix(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Mix {
            a,
            b,
            into,
            fraction_a,
            fraction_b,
        } = op
        else {
            unreachable!("apply_mix called with non-Mix operator");
        };
        let mut events = Vec::new();
        if !(0.0..=1.0).contains(fraction_a) || !(0.0..=1.0).contains(fraction_b) {
            return Err(BenchError::BadFraction);
        }
        if a == into || b == into {
            return Err(BenchError::SelfTransfer);
        }
        if a == b {
            return Err(BenchError::SelfTransfer);
        }
        // Gather what would move from each source.
        let (move_a, unresolved_a, t_a) = {
            let src = self.vessel(*a)?;
            let moved: Vec<_> = src
                .contents
                .iter()
                .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                .filter_map(|p| {
                    let n = Moles(p.moles.0 * fraction_a);
                    (n.0 > 0.0).then(|| (p.species.clone(), n, p.phase))
                })
                .collect();
            let unresolved: Vec<_> = src
                .unresolved_materials
                .iter()
                .filter(|portion| material::unresolved_portion_is_liquid(portion))
                .map(|portion| {
                    let mut moved = portion.clone();
                    moved.amount *= fraction_a;
                    moved
                })
                .filter(|portion| portion.amount > 1e-15)
                .collect();
            (moved, unresolved, src.temperature)
        };
        let (move_b, unresolved_b, t_b) = {
            let src = self.vessel(*b)?;
            let moved: Vec<_> = src
                .contents
                .iter()
                .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                .filter_map(|p| {
                    let n = Moles(p.moles.0 * fraction_b);
                    (n.0 > 0.0).then(|| (p.species.clone(), n, p.phase))
                })
                .collect();
            let unresolved: Vec<_> = src
                .unresolved_materials
                .iter()
                .filter(|portion| material::unresolved_portion_is_liquid(portion))
                .map(|portion| {
                    let mut moved = portion.clone();
                    moved.amount *= fraction_b;
                    moved
                })
                .filter(|portion| portion.amount > 1e-15)
                .collect();
            (moved, unresolved, src.temperature)
        };

        // L0 on the prospective target state.
        let mut probe = self.vessel(*into)?.clone();
        for (s, n, phase) in move_a.iter().chain(move_b.iter()) {
            probe.deposit(s.clone(), *n, *phase);
        }
        match screen.assess(&probe) {
            SafetyVerdict::Allow => {}
            SafetyVerdict::Warn {
                severity,
                rule,
                hazard,
                real_world,
            } => events.push(Event::HazardWarning {
                severity,
                rule,
                hazard,
                real_world,
            }),
            SafetyVerdict::Veto { reason } => {
                events.push(Event::SafetyVeto { reason });
                *disposition = ApplyDisposition::Unchanged;
                return Ok(events);
            }
        }

        // Combining streams is itself mechanical mixing. Only a
        // source that contributes liquid is disturbed; the receiving
        // surface is disturbed when either stream contributes.
        for (id, active) in [
            (*a, *fraction_a > 0.0),
            (*b, *fraction_b > 0.0),
            (*into, *fraction_a > 0.0 || *fraction_b > 0.0),
        ] {
            if active {
                let count = crate::surface_colour::homogenize(self.vessel_mut(id)?);
                if count > 0 {
                    events.push(Event::SurfaceColourMixed {
                        vessel: id,
                        spot_count: count,
                    });
                }
            }
        }

        // Sample both standing heads before detaching either solution.
        let carried_a = crate::foam::pour(self.vessel_mut(*a)?, *fraction_a);
        let carried_b = crate::foam::pour(self.vessel_mut(*b)?, *fraction_b);

        // The measured hydroxide/proton coordinates travel with
        // their liquid exactly as on a pour. Left behind, a mixed
        // strong acid and strong base met no hydroxide in the
        // receiver's StepStart and the neutralisation heat
        // (~-55.8 kJ/mol) was never charged: the mixture sat at
        // the average of its two inlet temperatures.
        let snapshot_a = AqueousTransferSnapshot::take(self.vessel_mut(*a)?, *fraction_a)?;
        let snapshot_b = AqueousTransferSnapshot::take(self.vessel_mut(*b)?, *fraction_b)?;
        // Withdraw fractions from sources.
        {
            let src_a = self.vessel_mut(*a)?;
            for p in src_a.contents.iter_mut() {
                if matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
                    p.moles = Moles(p.moles.0 * (1.0 - fraction_a));
                }
            }
            src_a.contents.retain(|p| p.moles.0 > 1e-15);
            for portion in &mut src_a.unresolved_materials {
                if material::unresolved_portion_is_liquid(portion) {
                    portion.amount *= 1.0 - fraction_a;
                }
            }
            src_a
                .unresolved_materials
                .retain(|portion| portion.amount > 1e-15);
            src_a.solution = None;
        }
        {
            let src_b = self.vessel_mut(*b)?;
            for p in src_b.contents.iter_mut() {
                if matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
                    p.moles = Moles(p.moles.0 * (1.0 - fraction_b));
                }
            }
            src_b.contents.retain(|p| p.moles.0 > 1e-15);
            for portion in &mut src_b.unresolved_materials {
                if material::unresolved_portion_is_liquid(portion) {
                    portion.amount *= 1.0 - fraction_b;
                }
            }
            src_b
                .unresolved_materials
                .retain(|portion| portion.amount > 1e-15);
            src_b.solution = None;
        }

        // Deposit into target with adiabatic energy balance.
        let dst = self.vessel_mut(*into)?;
        if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
            // Three-body adiabatic mix: vessel + stream_a + stream_b.
            // One root, three enthalpies, all measured from where
            // their own matter currently is.
            let held = dst.temperature.0;
            let lo = held.min(t_a.0).min(t_b.0);
            let hi = held.max(t_a.0).max(t_b.0);
            let t_new = crate::solve::adiabatic_rest_temperature(lo, hi, |t| {
                dst.energy_between(held, t)
                    + portions_enthalpy(move_a.iter().map(|(s, n, p)| (s, n.0, *p)), t_a.0, t)
                    + portions_enthalpy(move_b.iter().map(|(s, n, p)| (s, n.0, *p)), t_b.0, t)
            });
            if (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: *into,
                    from: dst.temperature,
                    to: t_new,
                });
            }
            dst.temperature = t_new;
        }
        for (s, n, phase) in move_a.into_iter().chain(move_b) {
            dst.deposit(s, n, phase);
        }
        let protein_from_a = self.vessel(*a)?.dissolved_protein_g * fraction_a;
        let protein_from_b = self.vessel(*b)?.dissolved_protein_g * fraction_b;
        let protein_denatured_a = self.vessel(*a)?.dissolved_protein_denatured_fraction;
        let protein_denatured_b = self.vessel(*b)?.dissolved_protein_denatured_fraction;
        for (id, fraction) in [(*a, *fraction_a), (*b, *fraction_b)] {
            let src = self.vessel_mut(id)?;
            src.dissolved_protein_g *= 1.0 - fraction;
            if src.dissolved_protein_g <= 1e-15 {
                src.dissolved_protein_g = 0.0;
                src.dissolved_protein_denatured_fraction = 0.0;
            }
        }
        let dst = self.vessel_mut(*into)?;
        dst.unresolved_materials
            .extend(unresolved_a.into_iter().chain(unresolved_b));
        dst.dissolved_protein_g += protein_from_a + protein_from_b;
        if protein_from_a + protein_from_b > 0.0 {
            dst.dissolved_protein_denatured_fraction = if protein_from_a >= protein_from_b {
                protein_denatured_a
            } else {
                protein_denatured_b
            };
        }
        for snapshot in [snapshot_a, snapshot_b].into_iter().flatten() {
            snapshot.deposit(dst)?;
        }
        crate::foam::receive(dst, carried_a + carried_b);
        events.push(Event::Mixed {
            a: *a,
            b: *b,
            into: *into,
            fraction_a: *fraction_a,
            fraction_b: *fraction_b,
            temperature_a: t_a,
            temperature_b: t_b,
            temperature_into: dst.temperature,
        });
        Ok(events)
    }

    pub(super) fn apply_transport(
        &mut self,
        op: &Operator,
        solver: &mut dyn Equilibrator,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Transport {
            chain,
            inlet,
            receiver,
            steps,
            courant,
            drain,
        } = op
        else {
            unreachable!("apply_transport called with non-Transport operator");
        };
        let mut events = Vec::new();
        let drain = *drain;
        if chain.is_empty() {
            return Err(BenchError::NonPositiveAmount);
        }
        if *steps == 0 {
            return Err(BenchError::NonPositiveAmount);
        }
        for cid in chain.iter() {
            self.vessel(*cid)?;
        }
        self.vessel(*inlet)?;
        self.vessel(*receiver)?;
        // Alias guards: chain/inlet/receiver are distinct finite
        // boundaries. A receiver that is also a chain cell would have
        // its chain-mutated state overwritten by the receiver proposal,
        // silently losing ownership; similarly inlet must be external.
        {
            use std::collections::HashSet;
            let mut seen = HashSet::new();
            for cid in chain.iter() {
                if !seen.insert(*cid) {
                    return Err(crate::transport::TransportError::DuplicateChainCell {
                        vessel: *cid,
                    }
                    .into());
                }
            }
            if chain.contains(inlet) {
                return Err(
                    crate::transport::TransportError::InletIsChainCell { vessel: *inlet }.into(),
                );
            }
            if chain.contains(receiver) {
                return Err(crate::transport::TransportError::ReceiverIsChainCell {
                    vessel: *receiver,
                }
                .into());
            }
            if inlet == receiver {
                return Err(crate::transport::TransportError::ReceiverIsInlet {
                    vessel: *receiver,
                }
                .into());
            }
        }
        // Zero-Courant is validated no-movement: geometry checks run
        // but caches and temperatures must not be cleared. The outer
        // step_with loop unconditionally clears touched vessels, so
        // mark this as Unchanged to preserve caches and still emit
        // Transported with zero effluent.
        if *courant == 0.0 {
            let mut inlet_vessel = self.vessel(*inlet)?.clone();
            let chain_vessels: Vec<crate::vessel::Vessel> = chain
                .iter()
                .map(|id| self.vessel(*id).cloned())
                .collect::<Result<_, _>>()?;
            let mut cell_chain = crate::transport::CellChain::new(chain_vessels)?;
            // With zero movement every requested step has identical
            // inputs, so validate once rather than repeat a no-op.
            if drain {
                cell_chain.advance_from_feed(&mut inlet_vessel, *courant, 1)?;
            } else {
                cell_chain.advance(&inlet_vessel, *courant)?;
            }
            *disposition = ApplyDisposition::Unchanged;
            events.push(Event::Transported {
                chain: chain.clone(),
                receiver: *receiver,
                steps: *steps,
                courant: *courant,
                effluent_moles: Vec::new(),
                inflow_moles: Vec::new(),
                drain,
                inlet: Some(*inlet),
            });
            return Ok(events);
        }
        // Every vessel below is a local proposal; nothing is published
        // until all steps succeeded, and `step_with` restores the
        // checkpoint on any error.
        let mut inlet_vessel = self.vessel(*inlet)?.clone();
        let chain_vessels: Vec<crate::vessel::Vessel> = chain
            .iter()
            .map(|id| self.vessel(*id).cloned())
            .collect::<Result<_, _>>()?;
        let mut cell_chain = crate::transport::CellChain::new(chain_vessels)?;

        // Bounded-memory receiver proposal: mix each actual effluent
        // parcel directly into a local clone, retaining only the
        // aggregated Event ABI. The bench previously collapsed every
        // parcel to (SpeciesId, Moles) and priced enthalpy as Liquid
        // at the inlet temperature, losing hot-cell heat and
        // inventing solid/charge.
        let mut receiver_proposal = self.vessel(*receiver)?.clone();
        let temp_before = receiver_proposal.temperature;
        let mut total_effluent: Vec<(SpeciesId, Moles)> = Vec::new();
        let mut total_inflow: Vec<(SpeciesId, Moles)> = Vec::new();
        let accumulate = |total: &mut Vec<(SpeciesId, Moles)>,
                          parcel: &crate::transport::MobileParcel| {
            for portion in &parcel.contents {
                if let Some(entry) = total.iter_mut().find(|(s, _)| *s == portion.species) {
                    entry.1 = Moles(entry.1 .0 + portion.moles.0);
                } else {
                    total.push((portion.species.clone(), portion.moles));
                }
            }
        };
        let mut has_movement = false;
        for step_index in 0..*steps {
            // Operator splitting per step: the cells re-equilibrate
            // after EVERY transport step, not once per command, so a
            // reactive bed (cementation, precipitation, sorption,
            // mineral dissolution) acts on each pore volume as it
            // arrives. The last step's solve is the ordinary
            // post-operator pass over the touched vessels.
            if step_index > 0 {
                for (offset, cell) in cell_chain.cells_mut().iter_mut().enumerate() {
                    cell.mark_liquid_contact();
                    cell.solution = None;
                    cell.step_start = Some(crate::vessel::StepStart::capture(cell));
                    if solver.applies(cell) {
                        match solver.equilibrate(cell) {
                            Ok(mut more) => events.append(&mut more),
                            Err(e) => events.push(Event::SolverFailed {
                                reason: e.owned_reason().cloned().map(Box::new),
                                vessel: chain[offset],
                                solver: solver.name().to_string(),
                                detail: e.to_string(),
                            }),
                        }
                    }
                    cell.step_start = None;
                    cell.heat_input = None;
                    cell.refresh_pressure();
                }
            }
            let step = if drain {
                cell_chain.advance_from_feed(&mut inlet_vessel, *courant, step_index + 1)?
            } else {
                cell_chain.advance(&inlet_vessel, *courant)?
            };
            accumulate(&mut total_inflow, &step.injected);
            accumulate(&mut total_effluent, &step.effluent);
            let effluent = step.effluent;
            let is_empty = effluent.contents.is_empty()
                && effluent.solute_charge == 0.0
                && effluent.free_hydroxide == 0.0
                && effluent.free_proton == 0.0;
            if is_empty {
                continue;
            }
            has_movement = true;
            if matches!(receiver_proposal.thermal_mode, ThermalMode::Adiabatic) {
                let t_new = adiabatic_mix_into(&receiver_proposal, effluent.temperature, |t| {
                    effluent.energy_between(effluent.temperature.0, t)
                });
                receiver_proposal.temperature = t_new;
            }
            receiver_proposal.bound_heat_j = receiver_proposal
                .bound_heat_j
                .zip(effluent.bound_heat_j)
                .map(|(there, carried)| there + carried);
            for portion in &effluent.contents {
                receiver_proposal.deposit(portion.species.clone(), portion.moles, portion.phase);
            }
            receiver_proposal.solute_charge += effluent.solute_charge;
            receiver_proposal.excess_enthalpy_j += effluent.excess_enthalpy_j;
            receiver_proposal.free_hydroxide += effluent.free_hydroxide;
            receiver_proposal.free_proton += effluent.free_proton;
        }
        // Publish chain only after every domain check succeeded. The
        // whole cell is published: the intermediate solves may have
        // moved interfaces, solids or gas, not just the mobile phase.
        for (i, cid) in chain.iter().enumerate() {
            *self.vessel_mut(*cid)? = cell_chain.cells()[i].clone();
        }
        if drain {
            *self.vessel_mut(*inlet)? = inlet_vessel;
        }
        if has_movement {
            receiver_proposal.solution = None;
            receiver_proposal.resolved.invalidate();
            let temp_after = receiver_proposal.temperature;
            if (temp_after.0 - temp_before.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: *receiver,
                    from: temp_before,
                    to: temp_after,
                });
            }
            *self.vessel_mut(*receiver)? = receiver_proposal;
        }

        events.push(Event::Transported {
            chain: chain.clone(),
            receiver: *receiver,
            steps: *steps,
            courant: *courant,
            effluent_moles: total_effluent,
            inflow_moles: total_inflow,
            drain,
            inlet: Some(*inlet),
        });
        Ok(events)
    }
}
