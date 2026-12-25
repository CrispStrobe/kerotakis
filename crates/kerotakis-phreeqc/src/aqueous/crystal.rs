//! Mixed-crystal ownership reconciliation and arithmetic tolerance bounds.

use super::*;

// These are adapter acceptance ceilings, not validated chemical accuracy.
pub(super) const CRYSTAL_NATIVE_RELATIVE_CAP: f64 = 1e-7;
pub(super) const CRYSTAL_OUTPUT_RELATIVE_CAP: f64 = 5e-12;

#[derive(Clone, Copy)]
pub(super) enum CrystalReason {
    AmountInvalid,
    SolventMassInvalid,
    AmountOverflow,
    ReductionUnsupported,
    SurfaceExchangeCoowner,
    InventoryInvalid,
    ExternalPhaseUnknown,
    ExternalBoundaryUnsupported,
    PrimaryPhaseUnknown,
    PhaseOverdraw,
    RemainderInvalid,
    AqueousInventoryMissing,
    AqueousResidualUnexplained,
}

impl CrystalReason {
    pub(super) fn phrase(self) -> Phrase {
        let (key, en) = match self {
            Self::AmountInvalid => (
                "solver-reason.aqueous.crystal-amount-invalid",
                "A mixed-crystal amount is invalid.",
            ),
            Self::SolventMassInvalid => (
                "solver-reason.aqueous.crystal-solvent-mass-invalid",
                "The aqueous solvent mass is non-finite or non-positive.",
            ),
            Self::AmountOverflow => (
                "solver-reason.aqueous.crystal-amount-overflow",
                "A mixed-crystal amount sum overflowed.",
            ),
            Self::ReductionUnsupported => (
                "solver-reason.aqueous.crystal-reduction-unsupported",
                "The mixed-crystal arithmetic reduction is unsupported.",
            ),
            Self::SurfaceExchangeCoowner => (
                "solver-reason.aqueous.crystal-interface-coowner",
                "Surface or exchange ownership lacks an aqueous witness.",
            ),
            Self::InventoryInvalid => (
                "solver-reason.aqueous.crystal-inventory-invalid",
                "The typed crystal inventory is invalid.",
            ),
            Self::ExternalPhaseUnknown => (
                "solver-reason.aqueous.crystal-external-phase-unknown",
                "An external phase has no reviewed formula.",
            ),
            Self::ExternalBoundaryUnsupported => (
                "solver-reason.aqueous.crystal-external-boundary-unsupported",
                "An external phase lacks a reviewed element boundary.",
            ),
            Self::PrimaryPhaseUnknown => (
                "solver-reason.aqueous.crystal-primary-phase-unknown",
                "A primary phase has no reviewed formula.",
            ),
            Self::PhaseOverdraw => (
                "solver-reason.aqueous.crystal-phase-overdraw",
                "The final owned phase inventory exceeds the available amount.",
            ),
            Self::RemainderInvalid => (
                "solver-reason.aqueous.crystal-remainder-invalid",
                "The checked phase remainder is invalid.",
            ),
            Self::AqueousInventoryMissing => (
                "solver-reason.aqueous.crystal-aqueous-inventory-missing",
                "The aqueous readback is missing an owned elemental remainder.",
            ),
            Self::AqueousResidualUnexplained => (
                "solver-reason.aqueous.crystal-aqueous-residual-unexplained",
                "The aqueous readback does not match the checked phase remainder.",
            ),
        };
        Phrase::bare(key, en)
    }
}

pub(super) fn crystal_balance_error(
    reason: CrystalReason,
    detail: impl Into<String>,
) -> SolveError {
    SolveError::NotConverged {
        reason: Some(Box::new(reason.phrase())),
        solver: "phreeqc-aqueous".into(),
        detail: format!("mixed-crystal ownership: {}", detail.into()),
    }
}

pub(super) fn checked_crystal_sum(
    values: &[f64],
    owner: &str,
) -> Result<kerotakis_core::amount::Amount, SolveError> {
    use kerotakis_core::amount::Amount;
    values
        .iter()
        .try_fold(Amount::new(0.0).unwrap(), |sum, value| {
            let amount = Amount::new(*value).map_err(|_| {
                crystal_balance_error(
                    CrystalReason::AmountInvalid,
                    format!("{owner}: invalid amount {value}"),
                )
            })?;
            sum.checked_add(amount).map_err(|_| {
                crystal_balance_error(
                    CrystalReason::AmountOverflow,
                    format!("{owner}: amount sum overflow"),
                )
            })
        })
}

pub(super) fn crystal_roundoff_cap(terms: usize) -> Result<f64, SolveError> {
    let roundoff = (terms as f64 + 4.0) * f64::EPSILON;
    if !roundoff.is_finite() || roundoff >= 1.0 {
        return Err(crystal_balance_error(
            CrystalReason::ReductionUnsupported,
            "unsupported arithmetic reduction size",
        ));
    }
    Ok(roundoff / (1.0 - roundoff))
}

pub(super) fn crystal_relative_cap(terms: usize) -> Result<f64, SolveError> {
    Ok(CRYSTAL_NATIVE_RELATIVE_CAP + CRYSTAL_OUTPUT_RELATIVE_CAP + crystal_roundoff_cap(terms)?)
}

/// Reconcile only witnessed exclusive aqueous totals and explicit Ca/Sr/C
/// owners. Inclusive selected totals and interface co-owners require a separate
/// same-solve witness; pre-solve budgets cannot establish that representation.
pub(super) fn checked_crystal_reconciliation(
    vessel: &Vessel,
    problem: &Problem,
    rows: &[Vec<String>],
    ions: &[(String, f64)],
    crystals: &[SolidSolution],
    value: &dyn Fn(&str) -> Option<f64>,
) -> Result<Vec<(String, f64)>, SolveError> {
    if !problem.surfaces.is_empty() || !problem.exchanges.is_empty() {
        return Err(crystal_balance_error(
            CrystalReason::SurfaceExchangeCoowner,
            "surface/exchange co-ownership lacks an aqueous witness",
        ));
    }
    if problem
        .solid_solutions
        .iter()
        .chain(crystals)
        .any(|phase| !phase.has_valid_state())
    {
        return Err(crystal_balance_error(
            CrystalReason::InventoryInvalid,
            "invalid typed crystal inventory",
        ));
    }
    for (element, amount) in ions {
        checked_crystal_sum(&[*amount], &format!("raw aqueous {element}"))?;
    }
    // Validate every owned gas column before using carbon or clamping anything.
    let gases: Vec<(&str, f64)> = problem
        .gases
        .iter()
        .map(|(phase, species, _)| {
            let column = format!("g_{phase}");
            let amount = value(&column).ok_or_else(|| missing(rows, &column))?;
            checked_crystal_sum(&[amount], &column)?;
            Ok((species.as_str(), amount))
        })
        .collect::<Result<_, SolveError>>()?;
    let mut corrected = ions.to_vec();
    for element in ["Ca", "Sr", "C"] {
        if element == "C"
            && problem
                .external_gases
                .iter()
                .any(|gas| gas.species == "CO2")
        {
            continue; // Explicitly open carbon; Ca/Sr remain closed.
        }
        let mut available: Vec<f64> = problem
            .totals
            .iter()
            .filter(|(key, _)| key.split('(').next().unwrap_or(key) == element)
            .map(|(_, amount)| *amount)
            .collect();
        let mut owned: Vec<f64> = Vec::new();
        for (phases, amounts) in [
            (problem.solid_solutions.as_slice(), &mut available),
            (crystals, &mut owned),
        ] {
            amounts.extend(
                phases
                    .iter()
                    .flat_map(|phase| &phase.components)
                    .filter(|amount| {
                        solid_solution_component_elements(amount.component).contains(&element)
                    })
                    .map(|amount| amount.moles.0),
            );
        }
        // Pure phases are independent owners, absent from SOLUTION totals.
        for (phase, initial, _) in &problem.phases {
            if let Some(external) = problem
                .external_gases
                .iter()
                .find(|gas| gas.phase == *phase)
            {
                let final_amount = value(phase).ok_or_else(|| missing(rows, phase))?;
                checked_crystal_sum(&[*initial], phase)?;
                checked_crystal_sum(&[external.initial_moles], phase)?;
                checked_crystal_sum(&[final_amount], phase)?;

                // Reviewed gas boundaries have no Ca/Sr owner. Only CO2 opens
                // carbon; HBr and atmospheric O2/N2 leave its budget closed.
                let formula = crate::dbindex::parse_formula(phase.trim_end_matches("(g)"))
                    .ok_or_else(|| {
                        crystal_balance_error(
                            CrystalReason::ExternalPhaseUnknown,
                            format!("unreviewed external phase {phase}"),
                        )
                    })?;
                if formula.contains_key(element) {
                    return Err(crystal_balance_error(
                        CrystalReason::ExternalBoundaryUnsupported,
                        format!("external {phase} lacks a reviewed {element} boundary"),
                    ));
                }
                continue;
            }

            let definition = derived::phase_by_name(phase).ok_or_else(|| {
                crystal_balance_error(
                    CrystalReason::PrimaryPhaseUnknown,
                    format!("unreviewed primary phase {phase}"),
                )
            })?;
            let final_amount = value(phase).ok_or_else(|| missing(rows, phase))?;
            checked_crystal_sum(&[*initial], phase)?;
            checked_crystal_sum(&[final_amount], phase)?;
            let coefficients: Vec<f64> = definition
                .elements
                .iter()
                .filter(|(key, _)| key.split('(').next().unwrap_or(key) == element)
                .map(|(_, coefficient)| *coefficient)
                .collect();
            let coefficient = checked_crystal_sum(&coefficients, phase)?.to_f64();
            available.push(initial * coefficient);
            owned.push(final_amount * coefficient);
        }
        if element == "C" {
            available.extend(
                vessel
                    .contents
                    .iter()
                    .filter(|portion| portion.phase == Phase::Gas && portion.species.0 == "CO2")
                    .map(|portion| portion.moles.0),
            );
            owned.extend(
                gases
                    .iter()
                    .filter(|(species, _)| *species == "CO2")
                    .map(|(_, amount)| *amount),
            );
        }
        let available_amount = checked_crystal_sum(&available, &format!("available {element}"))?;
        let total_available = available_amount.to_f64();
        let owned_amount = checked_crystal_sum(&owned, &format!("final owned {element}"))?;
        let total_owned = owned_amount.to_f64();
        let cap = crystal_relative_cap(available.len() + owned.len())?;
        let scale = total_available.max(total_owned);
        if total_owned > total_available && (total_owned - total_available) / scale > cap {
            return Err(crystal_balance_error(
                CrystalReason::PhaseOverdraw,
                format!(
                    "{element} phase overdraw: available={total_available:e}, owned={total_owned:e}"
                ),
            ));
        }
        // Only a checked within-cap residual may reach this nonnegative bound.
        let target = match available_amount.checked_sub(owned_amount) {
            Ok(remainder) => remainder.to_f64(),
            Err(kerotakis_core::amount::AmountError::Negative) => 0.0,
            Err(error) => {
                return Err(crystal_balance_error(
                    CrystalReason::RemainderInvalid,
                    format!("{element} remainder: {error}"),
                ));
            }
        };
        let raw_parts: Vec<f64> = ions
            .iter()
            .filter(|(key, _)| key.split('(').next().unwrap_or(key) == element)
            .map(|(_, amount)| *amount)
            .collect();
        let raw = checked_crystal_sum(&raw_parts, &format!("raw aqueous {element}"))?.to_f64();
        let raw_cap = crystal_relative_cap(raw_parts.len() + available.len() + owned.len())?;
        let discrepancy = (raw - target).abs();
        if raw == 0.0 && target > 0.0 {
            return Err(crystal_balance_error(
                CrystalReason::AqueousInventoryMissing,
                format!("{element} missing aqueous inventory: remainder={target:e}"),
            ));
        }
        if raw != target && discrepancy / raw.max(target) > raw_cap {
            // Scalar owner products and residual projection have a separate
            // arithmetic budget at owner scale. Preserve the aqueous witness,
            // never amplify a trace to match an ill-conditioned subtraction.
            let roundoff = crystal_roundoff_cap(raw_parts.len() + available.len() + owned.len())?;
            if scale > 0.0 && discrepancy / scale <= roundoff {
                continue;
            }
            return Err(crystal_balance_error(
                CrystalReason::AqueousResidualUnexplained,
                format!(
                    "{element} unexplained aqueous residual: raw={raw:e}, remainder={target:e}"
                ),
            ));
        }
        if raw > 0.0 {
            let factor = target / raw;
            for (key, amount) in &mut corrected {
                if key.split('(').next().unwrap_or(key) == element {
                    *amount *= factor;
                }
            }
        }
    }
    Ok(corrected)
}
