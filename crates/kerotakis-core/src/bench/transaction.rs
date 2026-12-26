//! One immutable pre-step state for observers and rollback. Solver-private
//! state is outside the transaction and the journal is append-only.

use super::*;

pub(super) struct Checkpoint {
    pub(super) vessels: Vec<Vessel>,
    spills: Vec<SpillCompartment>,
    broken: Vec<VesselId>,
    stock: crate::stock::StockLedger,
    log_len: usize,
}

impl Checkpoint {
    pub(super) fn capture(bench: &Bench) -> Self {
        Self {
            vessels: bench.vessels.clone(),
            spills: bench.spills.clone(),
            broken: bench.broken_vessels.clone(),
            stock: bench.stock.clone(),
            log_len: bench.log.len(),
        }
    }

    fn restore(self, bench: &mut Bench) {
        bench.vessels = self.vessels;
        bench.spills = self.spills;
        bench.broken_vessels = self.broken;
        bench.stock = self.stock;
        bench.log.truncate(self.log_len);
    }

    pub(super) fn finish(
        self,
        bench: &mut Bench,
        operator: Operator,
        result: Result<(Vec<Event>, ApplyDisposition), BenchError>,
    ) -> Result<Vec<Event>, BenchError> {
        let (mut events, disposition) = match result {
            Ok(outcome) => outcome,
            Err(error) => {
                self.restore(bench);
                return Err(error);
            }
        };
        let veto = |event: &Event| matches!(event, Event::SafetyVeto { .. });
        let vetoed = events.iter().any(veto);
        if disposition == ApplyDisposition::Unchanged || vetoed {
            self.restore(bench);
            if vetoed {
                events.retain(veto);
            }
            bench.log.push(LogEntry {
                step: bench.log.len(),
                operator,
                events: events.clone(),
            });
            return Ok(events);
        }
        if let Err(error) = bench.validate_numeric_state() {
            self.restore(bench);
            return Err(error);
        }

        // Removing a vessel shifts later positions without advancing time.
        // Fresh vessels have no prior clock. Keep the common case linear.
        let advanced = bench
            .vessels
            .iter()
            .enumerate()
            .filter_map(|(i, now)| {
                let same = |old: &&Vessel| old.id == now.id;
                let old = self
                    .vessels
                    .get(i)
                    .filter(same)
                    .or_else(|| self.vessels.iter().find(same))?;
                Some(now.elapsed_seconds - old.elapsed_seconds)
            })
            .fold(0.0f64, f64::max);
        crate::gas_boundary::record(&mut bench.vessels, &events, advanced);
        Ok(events)
    }
}
