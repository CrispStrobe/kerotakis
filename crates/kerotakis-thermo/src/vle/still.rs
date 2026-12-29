//! Binary ethanol-water batch still: Rayleigh drift, ideal stages, and latent heat balance.

use super::{
    ethanol_water_bubble_point_from_moles, normalized_binary, preserves_components, BubblePoint,
    ETHANOL_HVAP_KJ_PER_MOL, WATER_HVAP_KJ_PER_MOL,
};

/// Maximum ideal stage count supported by the bounded still kernels.
pub const MAX_STILL_STAGES: u32 = 128;

/// How much a still is asked to take overhead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StillTake {
    /// This fraction (0..=1) of the volatile liquid, by moles.
    Fraction(f64),
    /// As much as this much latent heat can lift, kJ.
    EnergyKj(f64),
}

/// Why a complete still cut could not be published.
///
/// These failures describe model and representation boundaries, not a partial
/// transfer. The legacy Option API remains available via `.ok()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StillError {
    InvalidInput,
    UnrepresentableRequest,
    PhaseEvaluation,
    UnrepresentableComposition,
    UnrepresentableCondensate,
    UnrepresentableResidue,
    UnrepresentableEnergy,
    IntegrationLimit,
    IncompleteCut,
}

impl StillError {
    /// Stable diagnostic identifier; callers need not parse the explanation.
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid-input",
            Self::UnrepresentableRequest => "request-precision",
            Self::PhaseEvaluation => "phase-evaluation",
            Self::UnrepresentableComposition => "composition-precision",
            Self::UnrepresentableCondensate => "condensate-precision",
            Self::UnrepresentableResidue => "residue-precision",
            Self::UnrepresentableEnergy => "energy-precision",
            Self::IntegrationLimit => "integration-limit",
            Self::IncompleteCut => "incomplete-cut",
        }
    }
}

impl std::fmt::Display for StillError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidInput => "the still needs finite nonnegative stocks, a valid cut, a supported stage count and positive pressure",
            Self::UnrepresentableRequest => "the requested cut or a required integration step is too small to retain at this inventory scale",
            Self::PhaseEvaluation => "a pot or column-stage boiling calculation could not return a supported phase state",
            Self::UnrepresentableComposition => "a positive component is too small to retain in a phase composition",
            Self::UnrepresentableCondensate => "a positive component cannot be retained in the accumulated condensate; try a smaller cut or fewer stages",
            Self::UnrepresentableResidue => "a positive remaining component cannot be retained separately from the condensate; try a smaller cut or fewer stages",
            Self::UnrepresentableEnergy => "the cut's latent heat cannot be retained within numerical precision or range",
            Self::IntegrationLimit => "the requested cut did not finish within the supported integration limit",
            Self::IncompleteCut => "the retained condensate does not match the requested cut",
        })
    }
}

impl std::error::Error for StillError {}

/// Closed-form amount and latent heat for one positive pure component.
/// Callers still validate the phase/pressure model; this helper only books
/// representable amounts. Pure cuts do not change composition, so neither
/// a Rayleigh mesh nor an ideal-stage cascade can change their answer.
#[cfg(test)]
pub(crate) fn pure_still_amount(amount: f64, latent: f64, take: StillTake) -> Option<(f64, f64)> {
    pure_still_amount_checked(amount, latent, take).ok()
}

pub(crate) fn pure_still_amount_checked(
    amount: f64,
    latent: f64,
    take: StillTake,
) -> Result<(f64, f64), StillError> {
    if !amount.is_finite() || amount <= 0.0 || !latent.is_finite() || latent <= 0.0 {
        return Err(StillError::InvalidInput);
    }
    let (mut overhead, full, energy_budget) = match take {
        StillTake::Fraction(f) if (0.0..=1.0).contains(&f) => {
            if f == 0.0 {
                return Ok((0.0, 0.0));
            }
            (amount * f, f == 1.0, None)
        }
        StillTake::EnergyKj(energy) if energy.is_finite() && energy >= 0.0 => {
            if energy == 0.0 {
                return Ok((0.0, 0.0));
            }
            // Overflow of unrequested full-inventory heat does not prevent
            // a finite affordable partial cut. A full cut must publish finite
            // positive latent heat, which is checked below.
            let full = energy >= amount * latent;
            ((energy / latent).min(amount), full, Some(energy))
        }
        _ => return Err(StillError::InvalidInput),
    };
    if !overhead.is_finite() || overhead <= 0.0 || overhead > amount {
        return Err(StillError::UnrepresentableRequest);
    }
    let mut heat = overhead * latent;
    if let Some(budget) = energy_budget {
        if !full && heat > budget {
            // Division followed by multiplication can round above the
            // budget. Choose the adjacent lower amount, then check whether
            // the requested heat is still representable at ordinary precision.
            overhead = f64::from_bits(overhead.to_bits() - 1);
            heat = overhead * latent;
        }
        if heat > budget || (!full && (heat / budget - 1.0).abs() > 8.0 * f64::EPSILON) {
            return Err(StillError::UnrepresentableEnergy);
        }
    }
    if overhead <= 0.0 {
        return Err(StillError::UnrepresentableRequest);
    }
    if !heat.is_finite() || heat <= 0.0 {
        return Err(StillError::UnrepresentableEnergy);
    }
    if !full && amount - overhead <= 0.0 {
        return Err(StillError::UnrepresentableResidue);
    }
    Ok((overhead, heat))
}

/// What one batch cut produced.
#[derive(Debug, Clone, PartialEq)]
pub struct StillCut {
    /// Moles of each component condensed into the receiver.
    pub water_over: f64,
    pub ethanol_over: f64,
    /// Pot boiling temperature at the start and end of the cut, °C —
    /// the drift between them is the Rayleigh story made visible.
    pub t_start_c: f64,
    pub t_end_c: f64,
    /// Latent heat the cut consumed, kJ — what the burner really paid
    /// and the condenser really dumped.
    pub energy_kj: f64,
    /// The column ran into the azeotrope: the top-stage vapour matches
    /// its liquid and more stages change nothing.
    pub azeotrope_limited: bool,
}

/// One ideal-stage cascade at total reflux: the vapour of stage n is the
/// liquid of stage n+1. Returns the top-stage vapour composition and
/// whether the walk hit the azeotrope on the way up. The total-reflux
/// idealisation is stated, not hidden: a real column at finite reflux
/// separates less, never more, so this is the honest *upper bound* a
/// learner's column cannot beat.
pub(super) fn cascade(
    pot: [f64; 2],
    stages: u32,
    pressure_kpa: f64,
    phase: &mut impl FnMut([f64; 2], f64) -> Option<BubblePoint>,
) -> Result<([f64; 2], BubblePoint, bool), StillError> {
    let x = normalized_binary(pot).ok_or(StillError::UnrepresentableComposition)?;
    let pot_bp = phase(x, pressure_kpa).ok_or(StillError::PhaseEvaluation)?;
    let mut y = normalized_binary(
        pot_bp
            .y
            .as_slice()
            .try_into()
            .map_err(|_| StillError::UnrepresentableComposition)?,
    )
    .ok_or(StillError::UnrepresentableComposition)?;
    if !preserves_components(&x, &y) {
        return Err(StillError::UnrepresentableComposition);
    }
    let mut hit = pot_bp.azeotropic;
    for _ in 1..stages {
        let bp = phase(y, pressure_kpa).ok_or(StillError::PhaseEvaluation)?;
        let next = normalized_binary(
            bp.y.as_slice()
                .try_into()
                .map_err(|_| StillError::UnrepresentableComposition)?,
        )
        .ok_or(StillError::UnrepresentableComposition)?;
        if !preserves_components(&y, &next) {
            return Err(StillError::UnrepresentableComposition);
        }
        if bp.azeotropic {
            hit = true;
            break;
        }
        y = next;
    }
    Ok((y, pot_bp, hit))
}

/// A batch distillation cut of the ethanol–water binary with full UNIFAC
/// γ(T): Rayleigh integration — the vapour composition follows the pot as
/// it drifts — through an `stages`-stage column at total reflux.
///
/// Exactly pure stocks use one phase solve and a closed-form latent account.
/// Mixture integration refines its overhead mesh near component depletion. Every
/// step removes at most a quarter of each present component, so finite
/// steps cannot manufacture a pure residue by clipping an overshoot.
/// Stage zero retains its historical one-stage meaning; counts above
/// [`MAX_STILL_STAGES`] refuse before phase evaluation.
/// Returns `None` if any required intermediate phase calculation is outside
/// the model domain; an unlabelled partial cut is never a successful result.
pub fn ethanol_water_still(
    water_moles: f64,
    ethanol_moles: f64,
    take: StillTake,
    stages: u32,
    pressure_kpa: f64,
) -> Option<StillCut> {
    ethanol_water_still_checked(water_moles, ethanol_moles, take, stages, pressure_kpa).ok()
}

/// A complete binary cut, with the model or precision failure reported explicitly.
/// No material is transferred by this numerical calculation.
pub fn ethanol_water_still_checked(
    water_moles: f64,
    ethanol_moles: f64,
    take: StillTake,
    stages: u32,
    pressure_kpa: f64,
) -> Result<StillCut, StillError> {
    ethanol_water_still_with_phase(
        water_moles,
        ethanol_moles,
        take,
        stages,
        pressure_kpa,
        |x, pressure| ethanol_water_bubble_point_from_moles(x[0], x[1], pressure),
    )
}

pub(super) fn ethanol_water_still_with_phase(
    water_moles: f64,
    ethanol_moles: f64,
    take: StillTake,
    stages: u32,
    pressure_kpa: f64,
    phase: impl FnMut([f64; 2], f64) -> Option<BubblePoint>,
) -> Result<StillCut, StillError> {
    ethanol_water_still_with_limit(
        water_moles,
        ethanol_moles,
        take,
        stages,
        pressure_kpa,
        phase,
        100_000,
    )
}

pub(super) fn ethanol_water_still_with_limit(
    water_moles: f64,
    ethanol_moles: f64,
    take: StillTake,
    stages: u32,
    pressure_kpa: f64,
    mut phase: impl FnMut([f64; 2], f64) -> Option<BubblePoint>,
    max_steps: usize,
) -> Result<StillCut, StillError> {
    if !water_moles.is_finite()
        || !ethanol_moles.is_finite()
        || water_moles < 0.0
        || ethanol_moles < 0.0
        || !pressure_kpa.is_finite()
        || pressure_kpa <= 0.0
        || stages > MAX_STILL_STAGES
    {
        return Err(StillError::InvalidInput);
    }
    let total0 = water_moles + ethanol_moles;
    if !total0.is_finite() || total0 <= 0.0 {
        return Err(StillError::InvalidInput);
    }
    let stages = stages.max(1);
    let (mut w, mut e) = (water_moles, ethanol_moles);
    let (mut w_over, mut e_over) = (0.0f64, 0.0f64);
    let mut energy_kj = 0.0f64;
    let mut azeo = false;

    let budget = match take {
        StillTake::Fraction(f) => {
            if !(0.0..=1.0).contains(&f) {
                return Err(StillError::InvalidInput);
            }
            f * total0
        }
        // Provisional mole budget for step sizing; the loop stops on the
        // real energy meter below.
        StillTake::EnergyKj(kj) => {
            if !kj.is_finite() || kj < 0.0 {
                return Err(StillError::InvalidInput);
            }
            (kj / WATER_HVAP_KJ_PER_MOL.min(ETHANOL_HVAP_KJ_PER_MOL)).min(total0)
        }
    };

    if water_moles == 0.0 || ethanol_moles == 0.0 {
        // Exactly pure only: a positive trace second component still needs
        // the activity model and the complete drifting integration.
        let is_ethanol = water_moles == 0.0;
        let bp = phase(
            if is_ethanol { [1.0, 0.0] } else { [0.0, 1.0] },
            pressure_kpa,
        )
        .ok_or(StillError::PhaseEvaluation)?;
        let latent = if is_ethanol {
            ETHANOL_HVAP_KJ_PER_MOL
        } else {
            WATER_HVAP_KJ_PER_MOL
        };
        let (overhead, energy_kj) = pure_still_amount_checked(total0, latent, take)?;
        return Ok(StillCut {
            water_over: if is_ethanol { 0.0 } else { overhead },
            ethanol_over: if is_ethanol { overhead } else { 0.0 },
            t_start_c: bp.t_celsius,
            t_end_c: bp.t_celsius,
            energy_kj,
            azeotrope_limited: false,
        });
    }
    let (_, bp0, _) = cascade([e, w], stages, pressure_kpa, &mut phase)?;
    let t_start_c = bp0.t_celsius;
    let mut t_end_c = t_start_c;

    const STEPS: usize = 1024;
    let dn = budget / STEPS as f64;
    if dn <= 0.0 {
        let requested_positive = match take {
            StillTake::Fraction(f) => f > 0.0,
            StillTake::EnergyKj(kj) => kj > 0.0,
        };
        if requested_positive {
            // A positive request that underflows in budget/substep sizing
            // is unsupported, not a successful zero transfer.
            return Err(StillError::UnrepresentableRequest);
        }
        return Ok(StillCut {
            water_over: 0.0,
            ethanol_over: 0.0,
            t_start_c,
            t_end_c,
            energy_kj: 0.0,
            azeotrope_limited: false,
        });
    }
    let tolerance = budget * 16.0 * f64::EPSILON;
    let mut completed = false;
    for _ in 0..max_steps {
        if matches!(take, StillTake::EnergyKj(kj) if energy_kj == kj) {
            // Exact completion owns no further transfer. In particular it
            // must not enter the affordable-share branch with a zero share.
            completed = true;
            break;
        }
        let remaining = budget - (w_over + e_over);
        if remaining <= tolerance {
            completed = true;
            break;
        }
        let pot = w + e;
        if pot <= 0.0 {
            return Err(StillError::UnrepresentableResidue);
        }
        // A requested cut is one operation. A missing intermediate phase
        // answer cannot be reported as a successful smaller cut: callers
        // have no partial-result/domain metadata in this Option contract.
        let (y_top, pot_bp, hit) = cascade([e, w], stages, pressure_kpa, &mut phase)?;
        t_end_c = pot_bp.t_celsius;
        azeo |= hit;
        let mut step = dn.min(remaining).min(pot);
        if y_top[0] > 0.0 && e > 0.0 {
            step = step.min(0.25 * e / y_top[0]);
        }
        if y_top[1] > 0.0 && w > 0.0 {
            step = step.min(0.25 * w / y_top[1]);
        }
        if !step.is_finite() || step <= 0.0 {
            return Err(StillError::UnrepresentableRequest);
        }
        let de = step * y_top[0];
        let dw = step * y_top[1];
        if de <= 0.0 || dw <= 0.0 || e_over + de == e_over || w_over + dw == w_over {
            return Err(StillError::UnrepresentableCondensate);
        }
        let step_kj = de * ETHANOL_HVAP_KJ_PER_MOL + dw * WATER_HVAP_KJ_PER_MOL;
        if !step_kj.is_finite() || !(energy_kj + step_kj).is_finite() {
            return Err(StillError::UnrepresentableEnergy);
        }
        if let StillTake::EnergyKj(kj) = take {
            if energy_kj + step_kj > kj {
                // The burner's budget ends mid-step: take the affordable
                // share of this step and stop.
                let share = ((kj - energy_kj) / step_kj).clamp(0.0, 1.0);
                let removed_e = de * share;
                let removed_w = dw * share;
                if removed_e <= 0.0
                    || removed_w <= 0.0
                    || e_over + removed_e == e_over
                    || w_over + removed_w == w_over
                {
                    return Err(StillError::UnrepresentableCondensate);
                }
                e_over += removed_e;
                w_over += removed_w;
                energy_kj = kj;
                completed = true;
                break;
            }
        }
        e_over += de;
        w_over += dw;
        // The phase state must match the residue represented by the public
        // cut, without repeated subtraction losing small mesh increments.
        e = ethanol_moles - e_over;
        w = water_moles - w_over;
        energy_kj += step_kj;
        // StillCut exposes only overhead amounts. If subtraction from the
        // original inventory would round a positive partial-cut residue to
        // zero, its state is not representable by that public contract.
        if budget < total0
            && ((ethanol_moles > 0.0 && ethanol_moles - e_over <= 0.0)
                || (water_moles > 0.0 && water_moles - w_over <= 0.0))
        {
            return Err(StillError::UnrepresentableResidue);
        }
    }
    let overhead = w_over + e_over;
    if !completed {
        return Err(StillError::IntegrationLimit);
    }
    if !overhead.is_finite() || overhead <= 0.0 {
        return Err(StillError::IncompleteCut);
    }
    if !energy_kj.is_finite() {
        return Err(StillError::UnrepresentableEnergy);
    }
    if overhead < total0
        && ((ethanol_moles > 0.0 && ethanol_moles - e_over <= 0.0)
            || (water_moles > 0.0 && water_moles - w_over <= 0.0))
    {
        return Err(StillError::UnrepresentableResidue);
    }
    if matches!(take, StillTake::Fraction(_))
        && (overhead - budget).abs() > 8.0 * STEPS as f64 * f64::EPSILON * budget
    {
        // Subnormal step rounding or depletion must not turn a requested
        // fraction into an unlabelled smaller/larger successful transfer.
        return Err(StillError::IncompleteCut);
    }
    // Report the endpoint represented by the public overhead result, not
    // the composition before the last integration step. In particular an
    // energy-limited last step may be only a fraction of the mesh interval.
    // A fully emptied pot has no bubble point; retain its last boiling
    // temperature. Every positive residue must still have a fitted answer.
    let residual_w = water_moles - w_over;
    let residual_e = ethanol_moles - e_over;
    let residual_total = residual_w + residual_e;
    if residual_total > 0.0 {
        let x = normalized_binary([residual_e, residual_w])
            .ok_or(StillError::UnrepresentableComposition)?;
        t_end_c = phase(x, pressure_kpa)
            .ok_or(StillError::PhaseEvaluation)?
            .t_celsius;
    }
    Ok(StillCut {
        water_over: w_over,
        ethanol_over: e_over,
        t_start_c,
        t_end_c,
        energy_kj,
        azeotrope_limited: azeo,
    })
}

#[cfg(test)]
mod pure_still_cost {
    use super::super::ATMOSPHERE_KPA;
    use super::*;

    #[test]
    fn paired_cascade_refuses_lost_components_at_every_stage() {
        for stages in [1, 4] {
            for vanish_at in 0..stages {
                for coordinate in 0..2 {
                    let mut calls = 0;
                    assert!(cascade([0.25, 0.75], stages, ATMOSPHERE_KPA, &mut |x, _| {
                        let mut y = x;
                        if calls == vanish_at {
                            y[coordinate] = 0.0;
                            y[1 - coordinate] = 1.0;
                        }
                        calls += 1;
                        Some(BubblePoint {
                            t_celsius: 90.0,
                            y: y.to_vec(),
                            azeotropic: false,
                        })
                    })
                    .is_err());
                    assert_eq!(calls, vanish_at + 1);
                }
            }
        }
    }

    #[test]
    fn paired_cascade_retains_water_when_ethanol_rounds_to_one() {
        let mut calls = 0;
        let (y, _, _) = cascade([1.0, 1e-100], 4, ATMOSPHERE_KPA, &mut |x, _| {
            calls += 1;
            assert_eq!(x, [1.0, 1e-100]);
            Some(BubblePoint {
                t_celsius: 78.0,
                y: x.to_vec(),
                azeotropic: false,
            })
        })
        .unwrap();
        assert_eq!(y, [1.0, 1e-100]);
        assert_eq!(calls, 4);
    }

    #[test]
    fn pure_binary_cuts_require_one_phase_answer_regardless_of_stage_count() {
        for (water, ethanol) in [(1.0, 0.0), (0.0, 1.0)] {
            for stages in [1, 4, 128] {
                let mut calls = 0;
                let cut = ethanol_water_still_with_phase(
                    water,
                    ethanol,
                    StillTake::Fraction(0.2),
                    stages,
                    101.325,
                    |x, pressure| {
                        calls += 1;
                        ethanol_water_bubble_point_from_moles(x[0], x[1], pressure)
                    },
                )
                .unwrap();
                assert_eq!(calls, 1);
                assert_eq!(cut.t_start_c, cut.t_end_c);
                assert!(!cut.azeotrope_limited);
            }
        }
    }

    #[test]
    fn every_positive_second_component_keeps_the_integration_path() {
        let mut calls = 0;
        // A cheap injected phase law checks path selection without fitting a
        // physical claim. Existing integration tests exercise real phase data.
        ethanol_water_still_with_phase(
            1.0,
            1e-14,
            StillTake::Fraction(0.01),
            1,
            101.325,
            |x, _| {
                calls += 1;
                Some(BubblePoint {
                    t_celsius: 90.0,
                    y: x.to_vec(),
                    azeotropic: false,
                })
            },
        )
        .unwrap();
        assert!(
            calls > 2,
            "a positive trace was rounded into a pure shortcut"
        );
    }

    #[test]
    fn rounded_partial_requests_never_become_complete_inventory_transfers() {
        let tiny = f64::from_bits(2);
        let nearly_one = f64::from_bits(1.0f64.to_bits() - 1);
        assert!(pure_still_amount(tiny, 40.0, StillTake::Fraction(nearly_one)).is_none());
        assert!(pure_still_amount(f64::from_bits(1), 0.01, StillTake::EnergyKj(1.0)).is_none());
        assert!(pure_still_amount(1.0, 40.0, StillTake::EnergyKj(f64::from_bits(1))).is_none());
        let energy = f64::from_bits(40.0f64.to_bits() - 1);
        if let Some((amount, heat)) = pure_still_amount(1.0, 40.0, StillTake::EnergyKj(energy)) {
            assert!(amount < 1.0 && heat <= energy);
        }
    }
}
