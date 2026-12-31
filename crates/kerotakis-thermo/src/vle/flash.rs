//! Dew-point, isothermal TP flash, and isenthalpic HP flash solvers
//! (THERMO-005 and THERMO-006).

use super::{
    candidate_activity_matches, common_valid_range, composition_settled, preserves_components,
    valid_fractions, FlashComponent, VapourPressure, Volatile, KELVIN_OFFSET,
};

// ── THERMO-005: Dew point and TP flash ─────────────────────────────

/// What a condensing mixture is doing.
#[derive(Debug, Clone, PartialEq)]
pub struct DewPoint {
    /// Temperature at which the first liquid drop forms, °C.
    pub t_celsius: f64,
    /// Liquid composition at that temperature.
    pub x: Vec<f64>,
}

/// The dew-point temperature of a vapour mixture.
///
/// Bisection on Σ yᵢ/(γᵢ·P°ᵢ(T)) − 1/P = 0.
/// `mix[i].x` is treated as the vapour mole fraction yᵢ.
/// The same, for fixed activity coefficients: γ pinned per component.
pub fn dew_point(mix: &[Volatile], pressure_kpa: f64) -> Option<DewPoint> {
    let antoines: Vec<VapourPressure> = mix.iter().map(|c| c.antoine).collect();
    let y: Vec<f64> = mix.iter().map(|c| c.x).collect();
    let g: Vec<f64> = mix.iter().map(|c| c.gamma).collect();
    dew_point_with(&antoines, &y, pressure_kpa, &mut |_, _| g.clone())
}

/// The dew point with γ following the *liquid* composition and the
/// temperature (CAP-16).
///
/// Dew is the calculation where a fixed γ is most quietly wrong: the
/// activity coefficients belong to the condensing liquid, and the liquid
/// composition is exactly what the calculation is solving for. So γ here
/// is a function of (x, kelvin), and the answer is found by successive
/// substitution — start from x = y, bisect the temperature with γ(x, T)
/// live inside the residual, back the liquid composition out, repeat
/// until x stops moving. Constant γ converges on the first pass to the
/// same arithmetic the fixed wrapper always did.
pub fn dew_point_with(
    antoines: &[VapourPressure],
    y: &[f64],
    pressure_kpa: f64,
    gammas: &mut dyn FnMut(&[f64], f64) -> Vec<f64>,
) -> Option<DewPoint> {
    if antoines.is_empty()
        || antoines.len() != y.len()
        || !pressure_kpa.is_finite()
        || pressure_kpa <= 0.0
        || !valid_fractions(y)
    {
        return None;
    }
    let (range_lo, range_hi) = common_valid_range(antoines, y)?;
    let total_y: f64 = y.iter().sum();
    if !total_y.is_finite() || total_y <= 0.0 {
        return None;
    }
    let normalized: Vec<f64> = y.iter().map(|v| v / total_y).collect();
    if !preserves_components(y, &normalized) {
        return None;
    }
    let y = normalized;
    let mut x = y.clone();
    for _ in 0..80 {
        let mut residual = |t: f64, x: &[f64]| -> f64 {
            let g = gammas(x, t + KELVIN_OFFSET);
            if g.len() != antoines.len() || g.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                return f64::NAN;
            }
            let terms: Vec<f64> = antoines
                .iter()
                .zip(&y)
                .enumerate()
                .map(|(i, (a, yi))| {
                    yi / (g.get(i).copied().unwrap_or(1.0) * a.pressure_kpa_unchecked(t))
                })
                .collect();
            if !preserves_components(&y, &terms) {
                return f64::NAN;
            }
            let sum: f64 = terms.iter().sum();
            sum - 1.0 / pressure_kpa
        };
        let (mut lo, mut hi) = (range_lo, range_hi);
        let r_lo = residual(lo, &x);
        let r_hi = residual(hi, &x);
        if !r_lo.is_finite() || !r_hi.is_finite() || r_lo.signum() == r_hi.signum() {
            return None;
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            let r_mid = residual(mid, &x);
            if !r_mid.is_finite() {
                return None;
            }
            if r_mid.signum() == r_lo.signum() {
                lo = mid;
            } else {
                hi = mid;
            }
            if hi - lo < 1e-9 {
                break;
            }
        }
        let t = 0.5 * (lo + hi);
        let solved_residual = residual(t, &x);
        if !solved_residual.is_finite() || solved_residual.abs() * pressure_kpa > 1e-8 {
            return None;
        }
        let g = gammas(&x, t + KELVIN_OFFSET);
        if g.len() != antoines.len() || g.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return None;
        }
        let x_raw: Vec<f64> = antoines
            .iter()
            .zip(&y)
            .enumerate()
            .map(|(i, (a, yi))| {
                yi / (g.get(i).copied().unwrap_or(1.0) * a.pressure_kpa_unchecked(t)) * pressure_kpa
            })
            .collect();
        let x_sum: f64 = x_raw.iter().sum();
        if !x_sum.is_finite() || x_sum <= 0.0 {
            return None;
        }
        let x_new: Vec<f64> = x_raw.iter().map(|xi| xi / x_sum).collect();
        if !preserves_components(&y, &x_raw) || !preserves_components(&y, &x_new) {
            return None;
        }
        // Plain substitution: measured on the worst mid-range
        // ethanol–water case this contracts monotonically at a ratio near
        // 0.6 per pass, so eighty passes clear 1e-9 with a wide margin —
        // damping was tried and only slowed the walk down.
        if composition_settled(&x, &x_new, 1e-9)
            && candidate_activity_matches(gammas, &x_new, t + KELVIN_OFFSET, &g)?
        {
            return Some(DewPoint {
                t_celsius: t,
                x: x_new,
            });
        }
        x = x_new;
    }
    // Eighty passes without settling: refuse rather than return a drifting
    // composition dressed as an answer.
    None
}

/// Result of an isothermal (TP) flash calculation.
#[derive(Debug, Clone, PartialEq)]
pub struct FlashResult {
    /// Vapour fraction (0 = all liquid, 1 = all vapour).
    pub vapour_fraction: f64,
    /// Liquid-phase mole fractions.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions.
    pub y: Vec<f64>,
    /// K-values: Kᵢ = yᵢ/xᵢ = γᵢ·P°ᵢ(T)/P.
    pub k: Vec<f64>,
}

/// Isothermal TP flash via the Rachford-Rice equation, γ fixed per
/// component. `components[i].x` is the overall feed mole fraction zᵢ.
pub fn tp_flash(components: &[Volatile], pressure_kpa: f64, t_celsius: f64) -> Option<FlashResult> {
    let antoines: Vec<VapourPressure> = components.iter().map(|c| c.antoine).collect();
    let z: Vec<f64> = components.iter().map(|c| c.x).collect();
    let g: Vec<f64> = components.iter().map(|c| c.gamma).collect();
    tp_flash_with(&antoines, &z, pressure_kpa, t_celsius, &mut |_, _| {
        g.clone()
    })
}

/// TP flash with γ following the liquid composition and temperature
/// (CAP-16): the γ–φ successive-substitution loop. K-values are built
/// from γ(x, T); Rachford–Rice gives a new liquid; repeat until the
/// liquid stops moving. Constant γ converges on the first pass to the
/// same arithmetic the fixed wrapper always did.
pub fn tp_flash_with(
    antoines: &[VapourPressure],
    z: &[f64],
    pressure_kpa: f64,
    t_celsius: f64,
    gammas: &mut dyn FnMut(&[f64], f64) -> Vec<f64>,
) -> Option<FlashResult> {
    if antoines.is_empty()
        || antoines.len() != z.len()
        || !pressure_kpa.is_finite()
        || pressure_kpa <= 0.0
        || !t_celsius.is_finite()
        || !valid_fractions(z)
    {
        return None;
    }
    let valid_range = common_valid_range(antoines, z);
    if match valid_range {
        Some((lo, hi)) => t_celsius < lo || t_celsius > hi,
        None => true,
    } {
        return None;
    }
    let z_total: f64 = z.iter().sum();
    if !z_total.is_finite() || z_total <= 0.0 {
        return None;
    }
    let normalized: Vec<f64> = z.iter().map(|v| v / z_total).collect();
    if !preserves_components(z, &normalized) {
        return None;
    }
    let z = normalized;
    let mut x_guess = z.clone();
    for _ in 0..60 {
        let g = gammas(&x_guess, t_celsius + KELVIN_OFFSET);
        if g.len() != antoines.len() || g.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return None;
        }
        let k: Vec<f64> = antoines
            .iter()
            .enumerate()
            .map(|(i, a)| {
                g.get(i).copied().unwrap_or(1.0) * a.pressure_kpa_unchecked(t_celsius)
                    / pressure_kpa
            })
            .collect();

        if k.iter().any(|ki| !ki.is_finite() || *ki <= 0.0) {
            return None;
        }

        // Subcooled liquid: Σ zᵢ·Kᵢ ≤ 1. The liquid is the feed itself, so
        // γ(z) is already self-consistent and the answer stands.
        let sum_zk: f64 = z.iter().zip(&k).map(|(zi, ki)| zi * ki).sum();
        if !sum_zk.is_finite() || sum_zk <= 0.0 {
            return None;
        }
        if sum_zk <= 1.0 {
            // A later liquid classification can use gamma from a previous
            // split's liquid guess. Re-evaluate the actual feed before
            // publishing a wholly liquid result and its K-values.
            if x_guess != z {
                x_guess = z.clone();
                continue;
            }
            let y: Vec<f64> = z.iter().zip(&k).map(|(zi, ki)| zi * ki / sum_zk).collect();
            if !preserves_components(&z, &y) {
                return None;
            }
            return Some(FlashResult {
                vapour_fraction: 0.0,
                x: z.clone(),
                y,
                k,
            });
        }
        // Superheated vapour: Σ zᵢ/Kᵢ ≤ 1. The trace liquid is dew-implied;
        // iterate its composition like the two-phase branch.
        let sum_z_over_k: f64 = z.iter().zip(&k).map(|(zi, ki)| zi / ki).sum();
        if !sum_z_over_k.is_finite() || sum_z_over_k <= 0.0 {
            return None;
        }
        if sum_z_over_k <= 1.0 {
            let x_new: Vec<f64> = z
                .iter()
                .zip(&k)
                .map(|(zi, ki)| zi / ki / sum_z_over_k)
                .collect();
            if !preserves_components(&z, &x_new) {
                return None;
            }
            let settled = composition_settled(&x_guess, &x_new, 1e-10);
            x_guess = x_new.clone();
            if settled && candidate_activity_matches(gammas, &x_new, t_celsius + KELVIN_OFFSET, &g)?
            {
                return Some(FlashResult {
                    vapour_fraction: 1.0,
                    x: x_new,
                    y: z.clone(),
                    k,
                });
            }
            continue;
        }

        // Two-phase: solve Rachford-Rice
        let rr = |v: f64| -> f64 {
            z.iter()
                .zip(&k)
                .map(|(zi, ki)| zi * (ki - 1.0) / (1.0 + v * (ki - 1.0)))
                .sum()
        };

        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        let rr_lo = rr(lo);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if rr(mid).signum() == rr_lo.signum() {
                lo = mid;
            } else {
                hi = mid;
            }
            if hi - lo < 1e-12 {
                break;
            }
        }
        let v = 0.5 * (lo + hi);

        let x: Vec<f64> = z
            .iter()
            .zip(&k)
            .map(|(zi, ki)| zi / (1.0 + v * (ki - 1.0)))
            .collect();
        let y: Vec<f64> = x.iter().zip(&k).map(|(xi, ki)| xi * ki).collect();
        if !preserves_components(&z, &x) || !preserves_components(&z, &y) {
            return None;
        }

        let settled = composition_settled(&x_guess, &x, 1e-10);
        x_guess = x.clone();
        if settled && candidate_activity_matches(gammas, &x, t_celsius + KELVIN_OFFSET, &g)? {
            return Some(FlashResult {
                vapour_fraction: v,
                x,
                y,
                k,
            });
        }
    }
    // Sixty passes without settling: refuse rather than publish a drifting
    // split as an equilibrium.
    None
}

// ── THERMO-006: HP and UV flashes ──────────────────────────────────

/// Result of an adiabatic (HP) flash.
#[derive(Debug, Clone, PartialEq)]
pub struct HpFlashResult {
    /// Equilibrium temperature, °C.
    pub t_celsius: f64,
    /// Vapour fraction.
    pub vapour_fraction: f64,
    /// Liquid-phase mole fractions.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions.
    pub y: Vec<f64>,
}

/// Adiabatic (constant H, P) flash with fixed per-component γ: given
/// feed enthalpy and pressure, find the temperature and phase split.
pub fn hp_flash(
    components: &[FlashComponent],
    pressure_kpa: f64,
    feed_enthalpy_kj: f64,
    total_moles: f64,
) -> Option<HpFlashResult> {
    let g: Vec<f64> = components.iter().map(|c| c.volatile.gamma).collect();
    hp_flash_with(
        components,
        pressure_kpa,
        feed_enthalpy_kj,
        total_moles,
        &mut |_, _| g.clone(),
    )
}

/// The adiabatic flash with γ following the liquid composition and
/// temperature (CAP-16): the enthalpy bisection unchanged, every inner
/// TP flash running the γ–φ loop.
pub fn hp_flash_with(
    components: &[FlashComponent],
    pressure_kpa: f64,
    feed_enthalpy_kj: f64,
    total_moles: f64,
    gammas: &mut dyn FnMut(&[f64], f64) -> Vec<f64>,
) -> Option<HpFlashResult> {
    if components.is_empty()
        || !pressure_kpa.is_finite()
        || pressure_kpa <= 0.0
        || !feed_enthalpy_kj.is_finite()
        || !total_moles.is_finite()
        || total_moles <= 0.0
        || components.iter().any(|component| {
            !component.volatile.x.is_finite()
                || component.volatile.x < 0.0
                || !component.delta_hv_kj_per_mol.is_finite()
                || !component.cp_liquid_j_per_mol_k.is_finite()
        })
    {
        return None;
    }
    let antoines: Vec<VapourPressure> = components.iter().map(|c| c.volatile.antoine).collect();
    let z: Vec<f64> = components.iter().map(|c| c.volatile.x).collect();

    // Energy balance residual: H_feed - H(T, V) = 0
    // H(T, V) = Σ nᵢ [cp_L,i (T - T_ref) + V·yᵢ·ΔHv,i]
    let t_ref = 25.0; // reference temperature °C

    let enthalpy_at =
        |t: f64, gammas: &mut dyn FnMut(&[f64], f64) -> Vec<f64>| -> Option<(f64, FlashResult)> {
            let flash = tp_flash_with(&antoines, &z, pressure_kpa, t, gammas)?;
            let mut h = 0.0;
            // Sensible heat: all feed enters as liquid at T_ref, heated to T
            for c in components.iter() {
                let n_i = c.volatile.x * total_moles;
                h += n_i * c.cp_liquid_j_per_mol_k * (t - t_ref) / 1000.0;
            }
            // Latent heat: moles that vaporized × ΔHv
            for (i, c) in components.iter().enumerate() {
                let n_vap_i = total_moles * flash.vapour_fraction * flash.y[i];
                h += n_vap_i * c.delta_hv_kj_per_mol;
            }
            Some((h, flash))
        };

    // Bisection on H(T) - H_feed = 0
    let (mut lo, mut hi) = common_valid_range(&antoines, &z)?;
    let (h_lo, _) = enthalpy_at(lo, gammas)?;
    let (h_hi, _) = enthalpy_at(hi, gammas)?;
    let residual_lo = h_lo - feed_enthalpy_kj;
    let residual_hi = h_hi - feed_enthalpy_kj;

    if residual_lo.signum() == residual_hi.signum() {
        // Enthalpy not bracketed — return the closest bound
        return None;
    }

    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let (h_mid, _) = enthalpy_at(mid, gammas)?;
        let residual_mid = h_mid - feed_enthalpy_kj;
        if residual_mid.signum() == residual_lo.signum() {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-6 {
            break;
        }
    }
    let t = 0.5 * (lo + hi);
    let (_, flash) = enthalpy_at(t, gammas)?;
    Some(HpFlashResult {
        t_celsius: t,
        vapour_fraction: flash.vapour_fraction,
        x: flash.x,
        y: flash.y,
    })
}
