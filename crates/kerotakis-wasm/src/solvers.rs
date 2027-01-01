//! Browser-side `Equilibrator` adapters combining the Rust solver stack with
//! the cache/hook-backed aqueous engine.

use kerotakis_core::ops::Event;
use kerotakis_core::solve::{Equilibrator, SolverRoute, SolverStack};

/// Runs the pure-Rust stack and the cache-backed aqueous solver together.
pub(crate) struct CombinedSolver<'a> {
    pub(crate) stack: &'a mut SolverStack,
    pub(crate) aqueous: &'a mut kerotakis_phreeqc::PhreeqcEquilibrator,
}

impl Equilibrator for CombinedSolver<'_> {
    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn kerotakis_core::aqueous_continuation::TrustedAqueousReadback> {
        // The externally installed adapter is the aqueous owner. Refuse an
        // ambiguous composition rather than borrowing an arbitrary authority.
        if self
            .stack
            .solvers
            .iter_mut()
            .any(|solver| solver.trusted_aqueous_readback().is_some())
        {
            return None;
        }
        self.aqueous.trusted_aqueous_readback()
    }

    fn record_route(&mut self, route: SolverRoute) {
        self.stack.record_route(route);
    }

    fn time_boundaries(&self, vessel: &kerotakis_core::Vessel) -> Vec<Event> {
        let mut events = self.stack.time_boundaries(vessel);
        events.extend(self.aqueous.time_boundaries(vessel));
        events
    }

    fn name(&self) -> &'static str {
        "wasm-stack"
    }

    fn chemistry_applies(&self, vessel: &kerotakis_core::Vessel) -> bool {
        self.aqueous.chemistry_applies(vessel) || self.stack.chemistry_applies(vessel)
    }

    fn equilibrate(
        &mut self,
        vessel: &mut kerotakis_core::Vessel,
    ) -> Result<Vec<Event>, kerotakis_core::SolveError> {
        // The order is kerotakis-stack's. Running the whole Rust stack after
        // the cached aqueous answer once let the thermal pass overwrite the
        // heat of precipitation, and running corrosion before it made the
        // browser read the solution of the step before.
        let at = self
            .stack
            .solvers
            .len()
            .saturating_sub(kerotakis_stack::SOLVERS_AFTER_AQUEOUS);
        let mut aqueous = BrowserPhaseCoupled {
            inner: BrowserAqueous {
                inner: &mut *self.aqueous,
            },
        };
        self.stack
            .equilibrate_with_external_aqueous(at, &mut aqueous, vessel)
    }

    fn equilibrate_further(
        &mut self,
        vessel: &mut kerotakis_core::Vessel,
    ) -> Result<Vec<Event>, kerotakis_core::SolveError> {
        let mut routes = std::mem::take(&mut self.stack.last_routes);
        let answer = self.equilibrate(vessel);
        routes.append(&mut self.stack.last_routes);
        self.stack.last_routes = routes;
        answer
    }
}

/// Borrow the browser's cache/hook-backed aqueous engine while preserving the
/// same displacement-over-speciation layer used by the native stack.
pub(crate) struct BrowserAqueous<'a> {
    pub(crate) inner: &'a mut kerotakis_phreeqc::PhreeqcEquilibrator,
}

impl Equilibrator for BrowserAqueous<'_> {
    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn kerotakis_core::aqueous_continuation::TrustedAqueousReadback> {
        self.inner.trusted_aqueous_readback()
    }

    fn name(&self) -> &'static str {
        "phreeqc-aqueous (shipped results)"
    }

    fn applies(&self, vessel: &kerotakis_core::Vessel) -> bool {
        self.inner.applies(vessel)
    }

    fn chemistry_applies(&self, vessel: &kerotakis_core::Vessel) -> bool {
        kerotakis_core::displacement::applies_over(&*self.inner, vessel)
    }

    fn equilibrate(
        &mut self,
        vessel: &mut kerotakis_core::Vessel,
    ) -> Result<Vec<Event>, kerotakis_core::SolveError> {
        kerotakis_core::displacement::over(self.inner, vessel)
    }
}

/// The browser's borrowed aqueous adapter remains an unconditional solvent
/// phase stage, even when aqueous characterization does not apply.
struct BrowserPhaseCoupled<'a> {
    inner: BrowserAqueous<'a>,
}

impl Equilibrator for BrowserPhaseCoupled<'_> {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn kerotakis_core::aqueous_continuation::TrustedAqueousReadback> {
        self.inner.trusted_aqueous_readback()
    }

    fn chemistry_applies(&self, vessel: &kerotakis_core::Vessel) -> bool {
        self.inner.chemistry_applies(vessel)
    }

    fn equilibrate(
        &mut self,
        vessel: &mut kerotakis_core::Vessel,
    ) -> Result<Vec<Event>, kerotakis_core::SolveError> {
        kerotakis_core::equilibrate_phase_coupled(&mut self.inner, vessel)
    }
}
