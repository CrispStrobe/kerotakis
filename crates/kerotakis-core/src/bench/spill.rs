//! Spill-compartment transfer and recovery helpers for `Bench`.

use crate::authority::SpillDestination;
use crate::material;
use crate::ops::Event;
use crate::solve::{adiabatic_mix_into, portions_enthalpy, SafetyScreen, SafetyVerdict};
use crate::species::Phase;
use crate::spill::SpillCompartment;
use crate::units::Moles;
use crate::vessel::{ThermalMode, UnresolvedMaterialPortion, VesselId};

use super::{Bench, BenchError};

/// How matter came to leave a vessel — which decides both what leaves and
/// what a safety veto can still do about it.
///
/// A tipped beaker loses its liquid and keeps its powder; a broken one
/// loses everything; a discard takes everything that is not gas, because
/// the gas above it belongs to the room and is vented where a reader can
/// see it go rather than filed silently into a bin.
///
/// The veto rule follows from the same distinction. A spill has already
/// happened by the time the screen sees it — the acid is on the floor
/// whatever the verdict — so a veto there can only warn loudly. A discard
/// has NOT happened yet, so a veto refuses, the way `add` refuses, and
/// nothing moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SpillKind {
    /// Poured or knocked over: the liquid goes, the powder stays.
    Poured,
    /// The container failed: everything in it is now outside it.
    Broken,
    /// Deliberate disposal into the waste ledger.
    Discarded,
}

impl SpillKind {
    fn takes(self, phase: Phase) -> bool {
        match self {
            SpillKind::Poured => matches!(phase, Phase::Liquid | Phase::Aqueous),
            SpillKind::Discarded => phase != Phase::Gas,
            SpillKind::Broken => true,
        }
    }

    /// Unresolved material portions have no `Phase`; only the poured case
    /// has to ask the recipe whether the portion runs out of the vessel.
    fn takes_unresolved(self, portion: &UnresolvedMaterialPortion) -> bool {
        match self {
            SpillKind::Poured => material::unresolved_portion_is_liquid(portion),
            SpillKind::Broken | SpillKind::Discarded => true,
        }
    }

    /// Whether a veto refuses the move rather than shouting about it.
    fn refusable(self) -> bool {
        matches!(self, SpillKind::Discarded)
    }
}

impl Bench {
    /// Move a fraction of `from` into a spill compartment. `Ok(false)`
    /// means the safety screen refused a deliberate move; see [`SpillKind`].
    pub(super) fn move_to_spill(
        &mut self,
        from: VesselId,
        destination: &SpillDestination,
        fraction: f64,
        kind: SpillKind,
        screen: &dyn SafetyScreen,
        events: &mut Vec<Event>,
    ) -> Result<bool, BenchError> {
        let source = self.vessel(from)?.clone();
        let eligible = |phase: Phase| kind.takes(phase);
        let moved = source
            .contents
            .iter()
            .filter(|portion| eligible(portion.phase))
            .map(|portion| {
                let mut moved = portion.clone();
                moved.moles.0 *= fraction;
                moved
            })
            .filter(|portion| portion.moles.0 > 1e-15)
            .collect::<Vec<_>>();
        let unresolved = source
            .unresolved_materials
            .iter()
            .filter(|portion| kind.takes_unresolved(portion))
            .map(|portion| {
                let mut moved = portion.clone();
                moved.amount *= fraction;
                moved
            })
            .filter(|portion| portion.amount > 1e-15)
            .collect::<Vec<_>>();

        let mut spill = self
            .spill(destination)
            .cloned()
            .unwrap_or_else(|| SpillCompartment::new(destination.clone(), source.temperature));
        // The same enthalpy balance the vessels use: a puddle that read a
        // different table from the beaker it came out of would not conserve
        // energy across a spill.
        let held = spill.temperature.0;
        let arriving = source.temperature.0;
        let settled =
            crate::solve::adiabatic_rest_temperature(held.min(arriving), held.max(arriving), |t| {
                crate::solve::portions_enthalpy(
                    spill
                        .contents
                        .iter()
                        .map(|portion| (&portion.species, portion.moles.0, portion.phase)),
                    held,
                    t,
                ) + crate::solve::portions_enthalpy(
                    moved
                        .iter()
                        .map(|portion| (&portion.species, portion.moles.0, portion.phase)),
                    arriving,
                    t,
                )
            });
        spill.temperature = settled;
        for portion in &moved {
            if let Some(existing) = spill.contents.iter_mut().find(|candidate| {
                candidate.species == portion.species && candidate.phase == portion.phase
            }) {
                existing.moles.0 += portion.moles.0;
            } else {
                spill.contents.push(portion.clone());
            }
        }
        spill.unresolved_materials.extend(unresolved.clone());
        if !spill.sources.contains(&from) {
            spill.sources.push(from);
        }
        let mut contributors = spill
            .contents
            .iter()
            .map(|portion| portion.species.clone())
            .collect::<Vec<_>>();
        contributors.sort_by(|a, b| a.0.cmp(&b.0));
        contributors.dedup();
        match screen.assess(&spill.as_vessel_probe()) {
            SafetyVerdict::Allow => {}
            SafetyVerdict::Warn {
                severity,
                rule,
                hazard,
                real_world,
            } => events.push(Event::SpillHazard {
                destination: destination.clone(),
                severity,
                rule,
                hazard,
                real_world,
                contributors: contributors.clone(),
            }),
            SafetyVerdict::Veto { reason } => {
                if kind.refusable() {
                    events.push(Event::SafetyVeto { reason });
                    return Ok(false);
                }
                events.push(Event::SpillHazard {
                    destination: destination.clone(),
                    severity: crate::solve::Severity::Danger,
                    rule: String::new(),
                    hazard: reason,
                    real_world: "Do not touch the spill; follow the declared cleanup procedure."
                        .into(),
                    contributors,
                })
            }
        }

        // Only now, once the screen has let the move through: a refused
        // discard that had already announced its objects would be
        // describing a boundary nothing crossed.
        if !source.material_objects.is_empty() {
            events.push(Event::ObjectSpillBoundary {
                vessel: from,
                object_count: source.material_objects.len(),
            });
        }

        let source = self.vessel_mut(from)?;
        crate::foam::withdraw(source, fraction);
        for portion in &mut source.contents {
            if eligible(portion.phase) {
                portion.moles.0 *= 1.0 - fraction;
            }
        }
        source.contents.retain(|portion| portion.moles.0 > 1e-15);
        for portion in &mut source.unresolved_materials {
            if kind.takes_unresolved(portion) {
                portion.amount *= 1.0 - fraction;
            }
        }
        source
            .unresolved_materials
            .retain(|portion| portion.amount > 1e-15);
        crate::hmix::excess_taken_from(source);
        if let Some(existing) = self
            .spills
            .iter_mut()
            .find(|item| item.destination == *destination)
        {
            *existing = spill;
        } else {
            self.spills.push(spill);
        }
        Ok(true)
    }

    pub(super) fn recover_spill(
        &mut self,
        destination: &SpillDestination,
        to: VesselId,
        fraction: f64,
        screen: &dyn SafetyScreen,
        events: &mut Vec<Event>,
    ) -> Result<bool, BenchError> {
        let index = self
            .spills
            .iter()
            .position(|spill| spill.destination == *destination)
            .ok_or(BenchError::NoSuchSpill)?;
        let spill = self.spills[index].clone();
        let mut probe = self.vessel(to)?.clone();
        for portion in &spill.contents {
            probe.deposit(
                portion.species.clone(),
                Moles(portion.moles.0 * fraction),
                portion.phase,
            );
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
                return Ok(false);
            }
        }
        let receiver = self.vessel_mut(to)?;
        if matches!(receiver.thermal_mode, ThermalMode::Adiabatic) {
            let settled = adiabatic_mix_into(receiver, spill.temperature, |t| {
                portions_enthalpy(
                    spill.contents.iter().map(|portion| {
                        (&portion.species, portion.moles.0 * fraction, portion.phase)
                    }),
                    spill.temperature.0,
                    t,
                )
            });
            receiver.temperature = settled;
        }
        receiver.excess_enthalpy_j += crate::hmix::settled_heat(&spill.as_vessel_probe())
            .map_or(0.0, |heat| heat.at(spill.temperature.0) * fraction);
        for portion in &spill.contents {
            receiver.deposit(
                portion.species.clone(),
                Moles(portion.moles.0 * fraction),
                portion.phase,
            );
        }
        receiver
            .unresolved_materials
            .extend(spill.unresolved_materials.iter().map(|portion| {
                let mut moved = portion.clone();
                moved.amount *= fraction;
                moved
            }));
        for portion in &mut self.spills[index].contents {
            portion.moles.0 *= 1.0 - fraction;
        }
        self.spills[index]
            .contents
            .retain(|portion| portion.moles.0 > 1e-15);
        for portion in &mut self.spills[index].unresolved_materials {
            portion.amount *= 1.0 - fraction;
        }
        self.spills[index]
            .unresolved_materials
            .retain(|portion| portion.amount > 1e-15);
        if self.spills[index].contents.is_empty()
            && self.spills[index].unresolved_materials.is_empty()
        {
            self.spills.remove(index);
        }
        Ok(true)
    }
}
