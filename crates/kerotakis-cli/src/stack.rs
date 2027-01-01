//! Native CLI solver-stack assembly, shared aqueous handle, and optional
//! explanation engine initialization.

use kerotakis_core::ops::Event;
use kerotakis_core::solve::{Equilibrator, PhaseEquilibrator, SolveError, SolverStack};
use kerotakis_core::{Bench, Vessel, VesselId};

/// Native CLI bench sessions require their shipped aqueous engine. The
/// deliberately cache-only browser/core paths have a separate capability
/// contract; silently replacing this CLI's chemistry stack is not one.
pub(crate) fn build_stack() -> SolverStack {
    let aqueous = kerotakis_phreeqc::PhreeqcEquilibrator::new()
        .map(|engine| Box::new(engine) as Box<dyn Equilibrator>)
        .map_err(|error| error.to_string());
    stack_from_aqueous(aqueous).unwrap_or_else(|error| {
        eprintln!("kero: {error}");
        std::process::exit(1);
    })
}

/// Keep failure injection at the constructor boundary for tests, never in a
/// production environment-variable switch or an alternative chemistry route.
pub(crate) fn stack_from_aqueous(
    aqueous: Result<Box<dyn Equilibrator>, String>,
) -> Result<SolverStack, String> {
    let aqueous = aqueous.map_err(|error| {
        format!(
            "required PHREEQC aqueous engine failed to initialize: {error}. \
         No bench session was started. Reinstall a complete native Kerotakis build \
         or rebuild with its default native engine features; if this persists, \
         report this initialization error."
        )
    })?;
    // The order is kerotakis-stack's, shared with the shell and the wasm
    // bench — chemistry must not depend on which host ran it. Only the
    // aqueous tail is this host's to choose.
    let tail: Vec<Box<dyn Equilibrator>> = vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        kerotakis_core::DisplacementEquilibrator::wrapping(aqueous),
    )))];
    Ok(SolverStack::new(kerotakis_stack::standard_solvers(tail)))
}

/// The aqueous engine, held by the stack and still reachable here.
///
/// `prewarm` needs both: the stack has to own an `Equilibrator` for the
/// whole replay, and this scope has to call `export_cache` on the engine
/// afterwards. `SolverStack` takes `Box<dyn Equilibrator>` with no
/// lifetime, so a shared handle is the only way to have both, and the
/// delegation below is mechanical — every method forwards, so the stack
/// cannot tell this apart from the engine itself.
pub(crate) struct SharedAqueous(
    pub(crate) std::rc::Rc<std::cell::RefCell<kerotakis_phreeqc::PhreeqcEquilibrator>>,
);

impl Equilibrator for SharedAqueous {
    fn name(&self) -> &'static str {
        self.0.borrow().name()
    }
    fn route_kind(&self) -> kerotakis_core::solve::SolverRouteKind {
        self.0.borrow().route_kind()
    }
    fn applies(&self, vessel: &Vessel) -> bool {
        self.0.borrow().applies(vessel)
    }
    fn chemistry_applies(&self, vessel: &Vessel) -> bool {
        self.0.borrow().chemistry_applies(vessel)
    }
    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        self.0.borrow_mut().equilibrate(vessel)
    }
    fn record_route(&mut self, route: kerotakis_core::solve::SolverRoute) {
        self.0.borrow_mut().record_route(route);
    }
    fn time_boundaries(&self, vessel: &Vessel) -> Vec<Event> {
        self.0.borrow().time_boundaries(vessel)
    }
    fn mix(
        &mut self,
        vessel: &mut Vessel,
        soln_a: &Vessel,
        frac_a: f64,
        soln_b: &Vessel,
        frac_b: f64,
    ) -> Option<Result<Vec<Event>, SolveError>> {
        self.0
            .borrow_mut()
            .mix(vessel, soln_a, frac_a, soln_b, frac_b)
    }
    fn capability(&self, vessel: &Vessel) -> kerotakis_core::solve::CapabilityReport {
        self.0.borrow().capability(vessel)
    }
}

pub(crate) fn optional_explanation_engine() -> Option<kerotakis_phreeqc::PhreeqcEquilibrator> {
    match kerotakis_phreeqc::PhreeqcEquilibrator::new() {
        Ok(engine) => Some(engine),
        Err(error) => {
            eprintln!(
                "kero: optional explanation path comparison is unavailable ({error}); \
                 the initialized primary bench engine remains active"
            );
            None
        }
    }
}

pub(crate) fn explanation_paths<'a>(
    bench: &Bench,
    target: VesselId,
    paths: &'a mut std::cell::OnceCell<Option<kerotakis_phreeqc::PhreeqcEquilibrator>>,
    initialize: impl FnOnce() -> Option<kerotakis_phreeqc::PhreeqcEquilibrator>,
) -> Result<&'a mut Option<kerotakis_phreeqc::PhreeqcEquilibrator>, String> {
    // Invalid requests must not initialize an engine or emit its diagnostic.
    bench.vessel(target).map_err(|error| error.to_string())?;
    paths.get_or_init(initialize);
    Ok(paths.get_mut().expect("explanation state initialized"))
}
