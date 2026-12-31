//! # kerotakis-phreeqc
//!
//! Safe Rust interface to IPhreeqc (USGS, public domain) — the L2
//! aqueous-equilibrium engine: speciation, mineral saturation, gas
//! partitioning, redox and ionic strength, solved simultaneously from
//! thermodynamic databases embedded in this binary.
//!
//! The entire interaction is string-in / value-out and never touches the
//! filesystem (`LoadDatabaseString`, `RunString`, selected-output strings) —
//! the property that makes the engine portable to every target (PLAN.md,
//! "PHREEQC runs on a phone").

#[cfg(feature = "engine")]
use std::ffi::{CStr, CString};

pub mod acceptance;
pub mod acid_endpoint_acceptance;
pub mod activity_range;
pub mod activity_routes;
mod aqueous;
pub mod aqueous_gases;
mod brine_metals;
pub mod charge_analogs;
pub mod complexation;
pub mod continuation_acceptance;
pub mod crystallisation_route;
pub mod dbindex;
pub mod derived;
pub mod dissolution_reference;
pub mod enthalpy;
pub mod gas_phases;
pub mod hydroxide_heats;
mod inventory;
pub mod ion_pairs;
mod ligand_heats;
pub mod ligand_routing;
mod native_namespace;
mod phase_diagnostics;
pub mod phase_selection;
pub mod pourbaix;
mod redox_isolation;
pub mod solubility_anchor;
pub mod tin;
/// Held-split respeciation coverage surface (`docs/redox-respeciation-coverage-20261111.json`).
pub use aqueous::{fast_redox_elements, posable_fast_redox_states, respeciation_safe_partners};
pub use aqueous::{
    CacheData, CacheEntry, PathOutcome, PathResult, PeAuthority, PhreeqcEquilibrator, SolveHook,
    SolveOutput,
};

/// The exact native database namespace expected by an external solver hook.
/// Hosts must load this version rather than an unextended upstream file.
pub fn aqueous_database(tag: &str) -> Result<String, String> {
    native_namespace::database(tag).map(|db| String::from_utf8_lossy(&db.database).into_owned())
}

#[cfg(feature = "engine")]
mod ffi {
    use std::os::raw::{c_char, c_int};

    // IPhreeqc's flat C API (src/IPhreeqc.h in the vendored source). Only the
    // string-based surface is declared — the VAR union API is deliberately
    // avoided.
    extern "C" {
        pub fn CreateIPhreeqc() -> c_int;
        pub fn DestroyIPhreeqc(id: c_int) -> c_int;
        pub fn LoadDatabaseString(id: c_int, input: *const c_char) -> c_int;
        pub fn RunString(id: c_int, input: *const c_char) -> c_int;
        pub fn GetErrorString(id: c_int) -> *const c_char;
        pub fn SetOutputFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetErrorFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetLogFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetDumpFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetSelectedOutputFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetSelectedOutputStringOn(id: c_int, value: c_int) -> c_int;
        pub fn GetSelectedOutputString(id: c_int) -> *const c_char;
        pub fn GetUserGraphJson(id: c_int) -> *const c_char;
        pub fn GetSelectedOutputStringLineCount(id: c_int) -> c_int;
        pub fn GetSelectedOutputStringLine(id: c_int, n: c_int) -> *const c_char;
        pub fn GetSpeciesDeltaH(id: c_int, name: *const c_char, delta_h: *mut f64) -> c_int;
        pub fn SetOutputStringOn(id: c_int, value: c_int) -> c_int;
        pub fn GetOutputString(id: c_int) -> *const c_char;
    }
}

/// Thermodynamic databases embedded in the binary: the upstream files carry
/// the USGS User Rights Notice; the shared ligand extension is independently
/// reviewed U.S. Bureau of Mines public-domain data.
///
/// Stored as bytes: some upstream files carry Latin-1 characters in comments
/// (e.g. the degree sign in pitzer.dat), so they are not valid UTF-8. PHREEQC
/// itself is encoding-agnostic.
pub mod databases;

#[derive(Debug, thiserror::Error)]
pub enum PhreeqcError {
    #[error("could not create IPhreeqc instance")]
    Create,
    #[error("input contained an interior NUL byte")]
    Nul,
    /// PHREEQC refused or failed — honest, first-class, never a crash
    /// (PLAN.md: "Solver failure is a first-class result").
    #[error("PHREEQC: {0}")]
    Engine(String),
    #[error("species {0:?} is not present in the loaded PHREEQC database")]
    UnknownSpecies(String),
    #[error("PHREEQC returned a non-finite enthalpy for species {0:?}")]
    NonFiniteSpeciesDeltaH(String),
}

#[cfg(feature = "engine")]
/// One IPhreeqc instance with a loaded database. All file output is disabled
/// at construction; results are read from the selected-output string.
pub struct Phreeqc {
    id: i32,
    /// The solids the last input opened with, which stay defined.
    phases: String,
}

/// Renderer-neutral data produced by PHREEQC `USER_GRAPH` blocks.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserGraphData {
    pub charts: Vec<UserGraphChart>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserGraphChart {
    pub user_number: i32,
    pub title: String,
    pub axis_titles: Vec<String>,
    pub series: Vec<UserGraphSeries>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserGraphSeries {
    pub id: String,
    pub color: String,
    pub symbol: String,
    pub line_width: f64,
    pub symbol_size: f64,
    pub y_axis: i32,
    pub points: Vec<[f64; 2]>,
}

// IPhreeqc instances are independent; the id is only used from the owning
// wrapper.
#[cfg(feature = "engine")]
unsafe impl Send for Phreeqc {}

/// Whether an input defines solids somewhere.
#[cfg(feature = "engine")]
fn has_phases(input: &str) -> bool {
    input.lines().any(|line| line.trim() == "PHASES")
}

/// The solids an input opens with, and the solution that follows them.
#[cfg(feature = "engine")]
fn opening_phases(input: &str) -> (&str, &str) {
    let body = input.trim_start();
    match body.find("\nSOLUTION ") {
        Some(end) if body.starts_with("PHASES\n") => {
            let (phases, rest) = body.split_at(end + 1);
            let solids_only = phases.lines().all(|line| {
                line.trim() == "PHASES" || line.is_empty() || line.starts_with(char::is_whitespace)
            });
            if solids_only {
                (phases, rest)
            } else {
                ("", input)
            }
        }
        _ => ("", input),
    }
}

#[cfg(all(test, feature = "engine"))]
mod repeated_solids {
    use super::*;

    const LIME: &str = "\nPHASES\n    Lime\n        CaO + 2 H+ = Ca+2 + H2O\n        log_k 32.7\n";
    const REST: &str = "SOLUTION 1\n    Ca 1e-3\n    Cl 2e-3 charge\nSELECTED_OUTPUT\n    -reset false\n    -saturation_indices Lime\nEND\n";

    fn index(engine: &mut Phreeqc, input: &str) -> f64 {
        engine.run(input).unwrap();
        engine.selected_output().last().unwrap()[0].parse().unwrap()
    }

    #[test]
    fn a_block_given_twice_goes_in_once_and_a_changed_one_again() {
        assert_eq!(opening_phases(&format!("{LIME}{REST}")).1, REST);
        let species = format!("{LIME}SOLUTION_SPECIES\n    H+ = H+\n{REST}");
        assert_eq!(opening_phases(&species).0, "", "a redefinition stays");
        let mut engine = Phreeqc::with_database(databases::wateq4f()).unwrap();
        let first = index(&mut engine, &format!("{LIME}{REST}"));
        assert!(!engine.phases.is_empty());
        assert_eq!(first, index(&mut engine, &format!("{LIME}{REST}")));
        let other = LIME.replace("32.7", "30.7");
        let moved = index(&mut engine, &format!("{other}{REST}"));
        assert!((moved - first - 2.0).abs() < 1e-6, "{first} {moved}");
        assert_eq!(first, index(&mut engine, &format!("{LIME}{REST}")));
    }
}

#[cfg(feature = "engine")]
impl Phreeqc {
    /// Create an instance and load a thermodynamic database from memory
    /// (see [`databases`]).
    pub fn with_database(database: impl AsRef<[u8]>) -> Result<Self, PhreeqcError> {
        let id = unsafe { ffi::CreateIPhreeqc() };
        if id < 0 {
            return Err(PhreeqcError::Create);
        }
        let this = Phreeqc {
            id,
            phases: String::new(),
        };
        unsafe {
            ffi::SetOutputFileOn(id, 0);
            ffi::SetErrorFileOn(id, 0);
            ffi::SetLogFileOn(id, 0);
            ffi::SetDumpFileOn(id, 0);
            ffi::SetSelectedOutputFileOn(id, 0);
            // Full run output to memory: the "Distribution of species"
            // block is the expert register's raw material.
            ffi::SetOutputStringOn(id, 1);
        }
        let db = CString::new(database.as_ref()).map_err(|_| PhreeqcError::Nul)?;
        let errors = unsafe { ffi::LoadDatabaseString(id, db.as_ptr()) };
        if errors != 0 {
            return Err(PhreeqcError::Engine(this.error_string()));
        }
        // Loading a database resets the selected-output string flag
        // (IPhreeqc.cpp clears SelectedOutputStringOn in its load path), so
        // it must be enabled after the load — and again before every run for
        // robustness.
        unsafe {
            ffi::SetSelectedOutputStringOn(id, 1);
        }
        Ok(this)
    }

    /// Run a PHREEQC input block. On success, selected output (if the input
    /// requested any) is available via [`Self::selected_output`].
    ///
    /// Solids an input opens with stay defined for the life of the instance.
    /// Given again, the engine sorts every interaction coefficient anew, which
    /// took most of the time of a long wait; so the same block goes in once.
    pub fn run(&mut self, input: &str) -> Result<(), PhreeqcError> {
        let (phases, rest) = opening_phases(input);
        let repeated = !phases.is_empty() && phases == self.phases;
        let outcome = self.run_as_given(if repeated { rest } else { input });
        if !repeated && has_phases(input) {
            self.phases.clear();
            if outcome.is_ok() && !has_phases(rest) {
                self.phases.push_str(phases);
            }
        }
        outcome
    }

    fn run_as_given(&mut self, input: &str) -> Result<(), PhreeqcError> {
        let input = CString::new(input).map_err(|_| PhreeqcError::Nul)?;
        let errors = unsafe {
            ffi::SetSelectedOutputStringOn(self.id, 1);
            ffi::RunString(self.id, input.as_ptr())
        };
        if errors != 0 {
            return Err(PhreeqcError::Engine(self.error_string()));
        }
        Ok(())
    }

    /// The selected-output block of the last run as rows of tab-separated
    /// columns: first row is the headings.
    pub fn selected_output(&self) -> Vec<Vec<String>> {
        let count = unsafe { ffi::GetSelectedOutputStringLineCount(self.id) };
        (0..count)
            .filter_map(|n| {
                let ptr = unsafe { ffi::GetSelectedOutputStringLine(self.id, n) };
                if ptr.is_null() {
                    return None;
                }
                let line = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
                Some(
                    line.split('\t')
                        .map(|cell| cell.trim().to_string())
                        .collect(),
                )
            })
            .collect()
    }

    /// The selected-output stream exactly as emitted by IPhreeqc.
    ///
    /// Unlike [`Self::selected_output`], this preserves tabs, leading spaces,
    /// and embedded newlines. It is useful for PHREEQC programs that generate
    /// another PHREEQC input through `USER_PUNCH`.
    pub fn selected_output_string(&self) -> String {
        let ptr = unsafe { ffi::GetSelectedOutputString(self.id) };
        if ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned()
        }
    }

    /// Renderer-neutral chart metadata and points emitted by `USER_GRAPH`.
    /// A CLI can serialize this directly; a Tauri frontend can render it with
    /// any native or web plotting library without coupling PHREEQC to a GUI.
    pub fn user_graph_data(&self) -> Result<UserGraphData, PhreeqcError> {
        let ptr = unsafe { ffi::GetUserGraphJson(self.id) };
        if ptr.is_null() {
            return Ok(UserGraphData::default());
        }
        let json = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
        serde_json::from_str(&json).map_err(|error| {
            PhreeqcError::Engine(format!("invalid USER_GRAPH JSON from IPhreeqc: {error}"))
        })
    }

    /// Value of a named selected-output column in the last data row.
    pub fn last_value(&self, column: &str) -> Option<f64> {
        let rows = self.selected_output();
        let idx = rows.first()?.iter().position(|h| h == column)?;
        rows.last()?.get(idx)?.parse().ok()
    }

    /// Reaction enthalpy for an aqueous species, in kJ/mol, evaluated by
    /// PHREEQC's native thermodynamic implementation at its current
    /// temperature and pressure state.
    ///
    /// Run a `SOLUTION` first when a state other than PHREEQC's initial
    /// 25 °C, 1 atm defaults is required.
    pub fn species_delta_h(&mut self, species: &str) -> Result<f64, PhreeqcError> {
        let name = CString::new(species).map_err(|_| PhreeqcError::Nul)?;
        let mut value = f64::NAN;
        let status = unsafe { ffi::GetSpeciesDeltaH(self.id, name.as_ptr(), &mut value) };
        if status == -3 {
            return Err(PhreeqcError::UnknownSpecies(species.to_string()));
        }
        if status != 0 {
            return Err(PhreeqcError::Engine(self.error_string()));
        }
        if !value.is_finite() {
            return Err(PhreeqcError::NonFiniteSpeciesDeltaH(species.to_string()));
        }
        Ok(value)
    }

    /// The complete PHREEQC output of the last run (the report a desktop
    /// PHREEQC user would read), from memory.
    pub fn output_string(&self) -> String {
        let ptr = unsafe { ffi::GetOutputString(self.id) };
        if ptr.is_null() {
            return String::new();
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }

    fn error_string(&self) -> String {
        let ptr = unsafe { ffi::GetErrorString(self.id) };
        if ptr.is_null() {
            return "unknown error".to_string();
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(feature = "engine")]
impl Drop for Phreeqc {
    fn drop(&mut self) {
        unsafe {
            ffi::DestroyIPhreeqc(self.id);
        }
    }
}
