//! Vapour–liquid equilibrium: Antoine, Raoult, and the flash between them.
//!
//! The activity coefficients live in [`crate::unifac`]; this module is the
//! machinery that consumes them, and it is deliberately usable without
//! them. Pin γ at 1 and you have the ideal mixture school chemistry
//! teaches — which is worth having on its own, because the bench can then
//! show you the ideal prediction and the real one side by side and let the
//! gap do the teaching.

use serde::{Deserialize, Serialize};

/// Antoine constants for `log10(P/kPa) = a − b / (T/°C + c)`.
///
/// The form matters and is a common source of silent error: Antoine
/// constants are published against at least four combinations of pressure
/// unit and temperature unit, and a set fitted for mmHg and kelvin plugged
/// into this equation gives a plausible-looking number that is wrong by a
/// factor. The first draft of this file made exactly that mistake — the
/// source string said "converted to kPa" while `a` was still the mmHg
/// value — and boiled water at 51.9 °C. A wrong `a` does not look wrong;
/// it looks like a temperature. The unit convention is therefore part of the type, and
/// `valid_c` is carried because extrapolating Antoine outside its fitted
/// range is the second common source.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Antoine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    /// Temperature range the constants were fitted over, °C.
    pub valid_c: (f64, f64),
    pub source: &'static str,
}

impl Antoine {
    /// Saturation vapour pressure, kPa. `None` outside the fitted range,
    /// rather than an extrapolation dressed as a measurement.
    pub fn pressure_kpa(&self, t_celsius: f64) -> Option<f64> {
        if !t_celsius.is_finite()
            || !self.valid_c.0.is_finite()
            || !self.valid_c.1.is_finite()
            || self.valid_c.0 > self.valid_c.1
            || t_celsius < self.valid_c.0
            || t_celsius > self.valid_c.1
        {
            return None;
        }
        let pressure = 10f64.powf(self.a - self.b / (t_celsius + self.c));
        (pressure.is_finite() && pressure > 0.0).then_some(pressure)
    }

    /// The same, extrapolated, for the solver's inner loop.
    ///
    /// A flash iterating towards a bubble point will step outside the range
    /// on its way to a temperature that is inside it, and refusing mid-walk
    /// would make the solve fail for arithmetic reasons rather than
    /// physical ones. The *answer* is range-checked by the caller;
    /// intermediate steps are not.
    pub fn pressure_kpa_unchecked(&self, t_celsius: f64) -> f64 {
        10f64.powf(self.a - self.b / (t_celsius + self.c))
    }
}

/// A saturation-pressure correlation composed of contiguous Antoine fits.
///
/// Antoine fits are local correlations. This small value type lets a fluid
/// retain a trusted low-temperature fit while extending its domain with a
/// separately sourced fit; gaps remain refusals rather than extrapolations.
#[derive(Debug, Clone, Copy)]
pub enum VapourPressure {
    Antoine(Antoine),
    Piecewise(&'static [Antoine]),
    /// Smoothstep interpolation of log pressure within adjacent fitted overlaps.
    /// This numerical join is not a new empirical fit. Both source fits apply
    /// inside an overlap; outside it their original values are unchanged.
    Blended(&'static [Antoine]),
}

impl VapourPressure {
    /// The source correlations in selection order.
    pub const fn segments(&self) -> &[Antoine] {
        match self {
            Self::Antoine(segment) => std::slice::from_ref(segment),
            Self::Piecewise(segments) | Self::Blended(segments) => segments,
        }
    }

    /// The correlation selected at this temperature, if the temperature is
    /// inside a reviewed segment. Overlaps deliberately select the earlier
    /// segment until its upper bound. For Blended this returns the leading
    /// constituent, not the effective pressure; use `segments_at` for both
    /// contributors and `pressure_kpa` for the joined value.
    pub fn segment_at(&self, t_celsius: f64) -> Option<&Antoine> {
        self.segments_at(t_celsius).first()
    }

    /// Original fitted constituents that contribute at this temperature.
    pub fn segments_at(&self, t_celsius: f64) -> &[Antoine] {
        self.contributing_indices(t_celsius)
            .map(|range| &self.segments()[range])
            .unwrap_or(&[])
    }

    pub(crate) fn contributing_indices(&self, t: f64) -> Option<std::ops::Range<usize>> {
        let segments = self.segments();
        if matches!(self, Self::Blended(_)) {
            for (i, pair) in segments.windows(2).enumerate() {
                let lo = pair[1].valid_c.0;
                let hi = pair[0].valid_c.1;
                if t > lo && t < hi {
                    return Some(i..i + 2);
                }
                if t == hi {
                    return Some(i + 1..i + 2);
                }
            }
        }
        segments
            .iter()
            .position(|s| t >= s.valid_c.0 && t <= s.valid_c.1)
            .map(|i| i..i + 1)
    }

    pub fn valid_range(&self) -> Option<(f64, f64)> {
        let segments = self.segments();
        if matches!(self, Self::Blended(_)) {
            return blended_valid_range(segments);
        }
        let first = segments.first()?;
        let lo = first.valid_c.0;
        let mut hi = first.valid_c.1;
        if !lo.is_finite()
            || !hi.is_finite()
            || lo > hi
            || !first.a.is_finite()
            || !first.b.is_finite()
            || !first.c.is_finite()
        {
            return None;
        }
        for segment in &segments[1..] {
            let (next_lo, next_hi) = segment.valid_c;
            if !next_lo.is_finite()
                || !next_hi.is_finite()
                || next_lo > next_hi
                || next_lo > hi
                || next_lo < lo
                || next_hi <= hi
                || !segment.a.is_finite()
                || !segment.b.is_finite()
                || !segment.c.is_finite()
            {
                return None;
            }
            // The implementation selects the earlier segment throughout the
            // overlap and switches at its upper bound. A large jump there can
            // manufacture a bisection "root", so reject it as an invalid
            // correlation rather than trusting a final solver temperature.
            let previous = segments
                .iter()
                .find(|candidate| candidate.valid_c.1 == hi)?;
            let p_before = previous.pressure_kpa(hi)?;
            let p_after = segment.pressure_kpa(hi)?;
            let relative_jump = (p_before - p_after).abs() / p_before.max(p_after);
            if relative_jump > 0.01 {
                return None;
            }
            hi = hi.max(next_hi);
        }
        Some((lo, hi))
    }

    pub fn pressure_kpa(&self, t_celsius: f64) -> Option<f64> {
        if matches!(self, Self::Blended(_)) {
            let (lo, hi) = self.valid_range()?;
            if !t_celsius.is_finite() || t_celsius < lo || t_celsius > hi {
                return None;
            }
            let p = self.pressure_kpa_unchecked(t_celsius);
            return (p.is_finite() && p > 0.0).then_some(p);
        }
        self.segment_at(t_celsius)
            .and_then(|segment| segment.pressure_kpa(t_celsius))
    }

    fn pressure_kpa_unchecked(&self, t_celsius: f64) -> f64 {
        let segments = self.segments();
        if matches!(self, Self::Blended(_)) {
            for pair in segments.windows(2) {
                let (lo, hi) = (pair[1].valid_c.0, pair[0].valid_c.1);
                if t_celsius >= lo && t_celsius <= hi {
                    if t_celsius == lo {
                        return pair[0].pressure_kpa_unchecked(t_celsius);
                    }
                    if t_celsius == hi {
                        return pair[1].pressure_kpa_unchecked(t_celsius);
                    }
                    let s = (t_celsius - lo) / (hi - lo);
                    let w = s * s * (3.0 - 2.0 * s);
                    let low = pair[0].a - pair[0].b / (t_celsius + pair[0].c);
                    let high = pair[1].a - pair[1].b / (t_celsius + pair[1].c);
                    return 10f64.powf(low + w * (high - low));
                }
            }
        }
        let segment = self
            .segments()
            .iter()
            .find(|segment| t_celsius >= segment.valid_c.0 && t_celsius <= segment.valid_c.1)
            .unwrap_or_else(|| {
                if t_celsius < segments[0].valid_c.0 {
                    &segments[0]
                } else {
                    segments.last().expect("vapour-pressure segments")
                }
            });
        10f64.powf(segment.a - segment.b / (t_celsius + segment.c))
    }
}

// Analytic checks rather than a temperature grid: extrema of the log-pressure
// disagreement occur at endpoints or equal Antoine slopes. A conservative
// derivative bound proves the joined pure pressure remains increasing.
fn blended_valid_range(segments: &[Antoine]) -> Option<(f64, f64)> {
    let first = segments.first()?;
    for s in segments {
        let (lo, hi) = s.valid_c;
        if !lo.is_finite()
            || !hi.is_finite()
            || lo >= hi
            || !s.a.is_finite()
            || !s.b.is_finite()
            || s.b <= 0.0
            || !s.c.is_finite()
            || lo + s.c <= 0.0
        {
            return None;
        }
        s.pressure_kpa(lo)?;
        s.pressure_kpa(hi)?;
    }
    for (i, pair) in segments.windows(2).enumerate() {
        let (low, high) = (&pair[0], &pair[1]);
        let (lo, hi) = (high.valid_c.0, low.valid_c.1);
        let width = hi - lo;
        if !width.is_finite()
            || width <= 0.0
            || lo < low.valid_c.0
            || high.valid_c.1 <= hi
            || (i > 0 && lo < segments[i - 1].valid_c.1)
        {
            return None;
        }
        let delta = |t: f64| {
            std::f64::consts::LN_10
                * ((high.a - high.b / (t + high.c)) - (low.a - low.b / (t + low.c)))
        };
        let mut d_min = delta(lo).min(delta(hi));
        let mut d_max = delta(lo).max(delta(hi));
        let (bl, bh) = (low.b.sqrt(), high.b.sqrt());
        if bl != bh {
            let critical = (bl * high.c - bh * low.c) / (bh - bl);
            if critical > lo && critical < hi {
                d_min = d_min.min(delta(critical));
                d_max = d_max.max(delta(critical));
            }
        }
        let disagreement = d_min.abs().max(d_max.abs());
        if !disagreement.is_finite() || disagreement > -0.99_f64.ln() {
            return None;
        }
        let slope = |fit: &Antoine| std::f64::consts::LN_10 * fit.b / (hi + fit.c).powi(2);
        let bound = slope(low).min(slope(high)) + 1.5 * d_min.min(0.0) / width;
        if !bound.is_finite() || bound <= 0.0 {
            return None;
        }
    }
    Some((first.valid_c.0, segments.last()?.valid_c.1))
}

impl From<Antoine> for VapourPressure {
    fn from(value: Antoine) -> Self {
        Self::Antoine(value)
    }
}

/// The common fitted temperature interval shared by every component.
/// A mixture has no defensible Antoine answer when those intervals do not
/// overlap: choosing the union would necessarily extrapolate at least one
/// component.
fn common_valid_range(antoines: &[VapourPressure], fractions: &[f64]) -> Option<(f64, f64)> {
    if antoines.len() != fractions.len() {
        return None;
    }
    let mut lo = f64::NEG_INFINITY;
    let mut hi = f64::INFINITY;
    let mut active = false;
    for (antoine, fraction) in antoines.iter().zip(fractions) {
        let (component_lo, component_hi) = antoine.valid_range()?;
        if *fraction == 0.0 {
            continue;
        }
        active = true;
        lo = lo.max(component_lo);
        hi = hi.min(component_hi);
    }
    (active && lo <= hi).then_some((lo, hi))
}

fn valid_fractions(values: &[f64]) -> bool {
    values
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
}

// Positive modeled volatiles must survive normalization; exact zeros remain
// legitimate inactive coordinates. Refuse loss instead of inventing purity.
fn preserves_components(input: &[f64], output: &[f64]) -> bool {
    input.len() == output.len()
        && input.iter().zip(output).all(|(before, after)| {
            after.is_finite()
                && if *before > 0.0 {
                    *after > 0.0
                } else {
                    *after == 0.0
                }
        })
}

fn relative_change_bounded(before: f64, after: f64, tolerance: f64) -> bool {
    before.is_finite()
        && after.is_finite()
        && (before == after
            || (before > 0.0
                && after > 0.0
                && (before - after).abs() / before.max(after) <= tolerance))
}

fn composition_settled(before: &[f64], after: &[f64], tolerance: f64) -> bool {
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .all(|(a, b)| (a - b).abs() <= tolerance && relative_change_bounded(*a, *b, tolerance))
}

// Activity coefficients must belong to the composition we publish, even if a
// small composition update crosses a sharp activity-law boundary.
fn candidate_activity_matches(
    gammas: &mut dyn FnMut(&[f64], f64) -> Vec<f64>,
    candidate: &[f64],
    temperature_k: f64,
    previous: &[f64],
) -> Option<bool> {
    let actual = gammas(candidate, temperature_k);
    if actual.len() != previous.len() || actual.iter().any(|g| !g.is_finite() || *g <= 0.0) {
        return None;
    }
    Some(
        previous
            .iter()
            .zip(&actual)
            .all(|(a, b)| relative_change_bounded(*a, *b, 1e-8)),
    )
}

/// Standard atmospheric pressure, kPa.
pub const ATMOSPHERE_KPA: f64 = 101.325;

/// Water below its normal boiling point: the range an open bench lives in.
const WATER_ANTOINE: Antoine = Antoine {
    a: 7.19621,
    b: 1730.63,
    c: 233.426,
    valid_c: (1.0, 100.0),
    source: "Antoine constants for water (1-100 °C): Stull, D.R., \
             Ind. Eng. Chem. 39(4), 517-540 (1947), Table I. \
             Published as log10(P/mmHg) = 8.07131 - 1730.63/(T/°C + 233.426); \
             `a` carries the kPa conversion: 8.07131 - log10(760/101.325) = 7.19621. \
             Gives 101.34 kPa at 100 °C (lit. 100.0 °C at 1 atm)",
};

/// Water under pressure. The Antoine form is fitted here, from 100 to 200 °C,
/// to the IAPWS saturation equation, and tied to [`WATER_ANTOINE`] at 100 °C
/// so that nothing jumps where the two meet. It stays within 0.08 % of the
/// IAPWS pressure (`water_under_pressure_follows_the_iapws_equation`).
const WATER_ANTOINE_HIGH: Antoine = Antoine {
    a: 7.04058,
    b: 1634.3,
    c: 224.6,
    valid_c: (100.0, 200.0),
    source: "Antoine form fitted to equation (1) of IAPWS SR1-86(1992), Revised \
             Supplementary Release on Saturation Properties of Ordinary Water \
             Substance, https://iapws.org/technical-guidance/release/Supp-sat",
};

/// Water from 1 to 200 °C, 0.7 to 1555 kPa.
pub const WATER: VapourPressure = VapourPressure::Piecewise(&[WATER_ANTOINE, WATER_ANTOINE_HIGH]);

/// Ethanol, over the range that spans its boiling point.
pub const ETHANOL_LOW: Antoine = Antoine {
    a: 7.32907,
    b: 1642.89,
    c: 230.300,
    valid_c: (-57.0, 80.0),
    source: "Antoine constants for ethanol (-57 to 80 °C): Stull, D.R., \
             Ind. Eng. Chem. 39(4), 517-540 (1947), Table I. \
             Published as log10(P/mmHg) = 8.20417 - 1642.89/(T/°C + 230.300); \
             `a` carries the kPa conversion: 8.20417 - log10(760/101.325) = 7.32907. \
             Gives 101.65 kPa at 78.4 °C (lit. 78.37 °C at 1 atm)",
};

/// Experimentally fitted high-temperature ethanol saturation pressure.
///
/// Susial Badajoz, García Montesdeoca, and Santiago measured pure-ethanol
/// vapour pressures from 107 to 1015 kPa and fitted
/// `log10(P/kPa) = 6.99161 - 1460.701/(T/K - 58.477)`. The Celsius `c`
/// below is the exact unit transform `273.15 - 58.477`. Their article and
/// its data tables are licensed CC BY 4.0:
/// <https://doi.org/10.1021/acsomega.6c04827>.
pub const ETHANOL_HIGH: Antoine = Antoine {
    a: 6.99161,
    b: 1460.701,
    c: 214.673,
    valid_c: (79.65, 151.95),
    source: "Susial Badajoz, P., Garcia Montesdeoca, I., & Santiago, D.E. (2026), \
             ACS Omega 11, 48295-48312, DOI 10.1021/acsomega.6c04827, CC BY 4.0. \
             Experimental pure-ethanol fit over 107-1015 kPa (352.8-425.1 K): \
             log10(P/kPa) = 6.99161 - 1460.701/(T/K - 58.477); \
             converted exactly to the Celsius denominator T/°C + 214.673",
};

const ETHANOL_SEGMENTS: &[Antoine] = &[ETHANOL_LOW, ETHANOL_HIGH];
/// Both original ethanol fits, joined in their shared 79.65–80 °C interval.
/// Smoothstep log-pressure interpolation is a numerical approximation; the
/// original fitted correlations and their source attribution remain available.
pub const ETHANOL: VapourPressure = VapourPressure::Blended(ETHANOL_SEGMENTS);

/// Isopropanol over the NIST fit range that spans its normal boiling point.
/// NIST publishes pressure in bar and temperature in kelvin; `a` includes
/// the bar-to-kPa factor and `c` includes the kelvin-to-Celsius offset.
const ISOPROPANOL_ANTOINE: Antoine = Antoine {
    a: 6.861,
    b: 1357.427,
    c: 197.336,
    valid_c: (56.77, 89.26),
    source: "Stull, D. R., Ind. Eng. Chem. 39(4), 517-540 (1947), Table I, isopropyl alcohol, 329.92-362.41 K, doi:10.1021/ie50448a022. The coefficients were transcribed from the NIST Chemistry WebBook SRD 69 RENDERING of that fit, log10(P/bar) = 4.8610 - 1357.427/(T/K - 75.814), converted here to kPa and Celsius; the WebBook is a rejected source class in the BRD-031 audit, so the citation names the publication it renders and records the detour rather than naming the renderer. pack.rs ISOPROPANOL_PROVENANCE already carried it this way round; this line now agrees with it.",
};
pub const ISOPROPANOL: VapourPressure = VapourPressure::Antoine(ISOPROPANOL_ANTOINE);

/// Methanol, over the range spanning its boiling point at 64.7 °C.
const METHANOL_ANTOINE: Antoine = Antoine {
    a: 7.20607,
    b: 1582.271,
    c: 239.726,
    valid_c: (15.0, 84.0),
    source: "Antoine constants for methanol (15-84 °C): Stull, D.R., \
             Ind. Eng. Chem. 39(4), 517-540 (1947), Table I. \
             Published as log10(P/mmHg) = 8.08097 - 1582.271/(T/°C + 239.726); \
             `a` carries the kPa conversion: 8.08097 - log10(760/101.325) = 7.20607. \
             Gives 102.3 kPa at 64.7 °C (lit. 64.7 °C at 1 atm)",
};
pub const METHANOL: VapourPressure = VapourPressure::Antoine(METHANOL_ANTOINE);

/// Propanone (acetone), over the range spanning its boiling point at 56.05 °C.
const PROPANONE_ANTOINE: Antoine = Antoine {
    a: 6.14957,
    b: 1161.0,
    c: 224.0,
    valid_c: (-20.0, 77.0),
    source: "Antoine constants for propanone (-20 to 77 °C): Stull, D.R., \
             Ind. Eng. Chem. 39(4), 517-540 (1947), Table I. \
             Published as log10(P/mmHg) = 7.02447 - 1161.0/(T/°C + 224.0); \
             `a` carries the kPa conversion: 7.02447 - log10(760/101.325) = 6.14957. \
             Gives 100.7 kPa at 56.05 °C (lit. 56.05 °C at 1 atm)",
};
pub const PROPANONE: VapourPressure = VapourPressure::Antoine(PROPANONE_ANTOINE);

/// Ethanoic acid (acetic acid), over the range spanning its boiling point at 117.9 °C.
const ETHANOIC_ACID_ANTOINE: Antoine = Antoine {
    a: 6.51292,
    b: 1533.313,
    c: 222.309,
    valid_c: (17.0, 157.0),
    source: "Antoine constants for ethanoic acid (17-157 °C): Stull, D.R., \
             Ind. Eng. Chem. 39(4), 517-540 (1947), Table I. \
             Published as log10(P/mmHg) = 7.38782 - 1533.313/(T/°C + 222.309); \
             `a` carries the kPa conversion: 7.38782 - log10(760/101.325) = 6.51292. \
             Gives 101.4 kPa at 117.9 °C (lit. 117.9 °C at 1 atm)",
};
pub const ETHANOIC_ACID: VapourPressure = VapourPressure::Antoine(ETHANOIC_ACID_ANTOINE);

/// A pure component's contribution to a mixture.
pub struct Volatile {
    pub antoine: VapourPressure,
    /// Mole fraction in the liquid (or feed z, or vapour y, depending on context).
    pub x: f64,
    /// Activity coefficient. 1.0 is Raoult's law.
    pub gamma: f64,
}

/// Extended component data for energy-coupled flash calculations.
pub struct FlashComponent {
    pub volatile: Volatile,
    /// Molar heat of vaporization in kJ/mol at the normal boiling point.
    pub delta_hv_kj_per_mol: f64,
    /// Liquid heat capacity in J/(mol·K).
    pub cp_liquid_j_per_mol_k: f64,
}

/// What a boiling mixture is doing.
#[derive(Debug, Clone, PartialEq)]
pub struct BubblePoint {
    /// Temperature at which the mixture's partial pressures reach the
    /// ambient pressure, °C.
    pub t_celsius: f64,
    /// Vapour composition at that temperature — what comes over.
    pub y: Vec<f64>,
    /// True when the vapour has the same composition as the liquid, so
    /// distilling changes nothing. This is the azeotrope, and it is a
    /// computed observation rather than a table entry.
    pub azeotropic: bool,
}

/// Resolution of the approximate liquid/vapour composition comparison.
/// The activity model and rounded experimental azeotrope composition do
/// not identify a root to machine precision: retain the tenth-of-a-mole-
/// percent absolute composition band, while requiring each present
/// component to change by at most one percent of its own fraction. The
/// relative bound prevents dilute endpoints inheriting the absolute band.
const AZEOTROPE_TOLERANCE: f64 = 1e-3;
const AZEOTROPE_RELATIVE_TOLERANCE: f64 = 1e-2;

/// Absolute zero, °C — the one conversion this module admits.
pub const KELVIN_OFFSET: f64 = 273.15;

/// The temperature at which a liquid mixture starts to boil, and what
/// comes off it first, with activity coefficients that follow the
/// temperature.
///
/// Bisection on Σ xᵢ γᵢ(T) P°ᵢ(T) − P. Both factors move with T and that is
/// why `gammas` is called *inside* the loop rather than once: UNIFAC's
/// ψ_mn = exp(−a_mn/T) is temperature-dependent, and γ(water) at x = 0.95
/// is 2.40 at 298 K against 2.53 at 351 K. Evaluating γ once at a guessed
/// temperature and then solving for a different one would be a subtle way
/// to be wrong by a few per cent — which is the size of the azeotrope's
/// whole displacement from pure ethanol.
///
/// `gammas` takes **kelvin**, because every thermodynamic expression on the
/// other side of the seam is in kelvin and a +273.15 at a boundary is a
/// bug waiting for a tired reader. Antoine is in Celsius on this side; the
/// conversion happens here, once, where it can be seen.
pub fn bubble_point_with<F>(
    antoines: &[VapourPressure],
    x: &[f64],
    pressure_kpa: f64,
    mut gammas: F,
) -> Option<BubblePoint>
where
    F: FnMut(f64) -> Vec<f64>,
{
    if antoines.is_empty()
        || antoines.len() != x.len()
        || !pressure_kpa.is_finite()
        || pressure_kpa <= 0.0
        || !valid_fractions(x)
    {
        return None;
    }
    let (mut lo, mut hi) = common_valid_range(antoines, x)?;
    let total_x: f64 = x.iter().sum();
    if !total_x.is_finite() || total_x <= 0.0 {
        return None;
    }
    let partials = |t_c: f64, gammas: &mut F| -> Vec<f64> {
        let g = gammas(t_c + KELVIN_OFFSET);
        if g.len() != antoines.len() || g.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return vec![f64::NAN];
        }
        antoines
            .iter()
            .zip(x)
            .enumerate()
            .map(|(i, (a, xi))| {
                if *xi == 0.0 {
                    return 0.0;
                }
                let fraction = xi / total_x;
                let corrected = fraction * g[i];
                let partial = corrected * a.pressure_kpa_unchecked(t_c);
                // Every positive volatile must remain represented at each
                // arithmetic seam. A vanished trace is not a pure mixture.
                if *xi > 0.0
                    && (fraction <= 0.0
                        || corrected <= 0.0
                        || partial <= 0.0
                        || !partial.is_finite())
                {
                    f64::NAN
                } else {
                    partial
                }
            })
            .collect()
    };
    let total = |t_c: f64, gammas: &mut F| -> f64 { partials(t_c, gammas).iter().sum() };

    let total_lo = total(lo, &mut gammas);
    let total_hi = total(hi, &mut gammas);
    if !total_lo.is_finite()
        || !total_hi.is_finite()
        || total_lo > pressure_kpa
        || total_hi < pressure_kpa
    {
        return None;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let total_mid = total(mid, &mut gammas);
        if !total_mid.is_finite() {
            return None;
        }
        if total_mid < pressure_kpa {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-9 {
            break;
        }
    }
    let t = 0.5 * (lo + hi);
    let p = partials(t, &mut gammas);
    let p_total: f64 = p.iter().sum();
    if !p_total.is_finite()
        || p_total <= 0.0
        || (p_total - pressure_kpa).abs() / pressure_kpa > 1e-8
    {
        return None;
    }
    let y: Vec<f64> = p.iter().map(|pi| pi / p_total).collect();
    if x.iter()
        .zip(&y)
        .any(|(xi, yi)| !yi.is_finite() || (*xi > 0.0 && *yi <= 0.0))
    {
        return None;
    }
    // Pure-component equality is not an azeotrope. Relative equality also
    // prevents a dilute component being called azeotropic merely because
    // both its liquid and vapour fractions fall below an absolute tolerance.
    let azeotropic = x.iter().filter(|xi| **xi > 0.0).count() >= 2
        && x.iter().zip(&y).all(|(xi, yi)| {
            let fraction = xi / total_x;
            let difference = (fraction - yi).abs();
            difference <= AZEOTROPE_TOLERANCE
                && difference <= AZEOTROPE_RELATIVE_TOLERANCE * fraction.max(*yi)
        });
    Some(BubblePoint {
        t_celsius: t,
        y,
        azeotropic,
    })
}

/// The same, for a mixture whose activity coefficients do not move with
/// temperature — an ideal one, or a curated γ held fixed.
pub fn bubble_point(mix: &[Volatile], pressure_kpa: f64) -> Option<BubblePoint> {
    let antoines: Vec<VapourPressure> = mix.iter().map(|c| c.antoine).collect();
    let x: Vec<f64> = mix.iter().map(|c| c.x).collect();
    let g: Vec<f64> = mix.iter().map(|c| c.gamma).collect();
    bubble_point_with(&antoines, &x, pressure_kpa, |_| g.clone())
}

/// Where, if anywhere, a binary mixture stops separating.
///
/// Walks the composition axis looking for the crossing of y₁ − x₁, which is
/// positive where the first component enriches in the vapour and negative
/// where it depletes. A sign change is an azeotrope; no sign change means
/// the mixture separates all the way and a tall enough column reaches a
/// pure component.
///
/// Ideal mixtures never produce one, which is exactly why running this with
/// γ = 1 and then with real activity coefficients is the demonstration.
pub fn azeotrope<F>(
    a: VapourPressure,
    b: VapourPressure,
    pressure_kpa: f64,
    mut gammas: F,
) -> Option<(f64, BubblePoint)>
where
    F: FnMut(f64, f64) -> (f64, f64),
{
    let point = |x1: f64, gammas: &mut F| -> Option<BubblePoint> {
        bubble_point_with(&[a, b], &[x1, 1.0 - x1], pressure_kpa, |t_k| {
            let (g1, g2) = gammas(x1, t_k);
            vec![g1, g2]
        })
    };
    // The ends are excluded: at x = 0 and x = 1 the vapour trivially
    // matches the liquid, and calling that an azeotrope would report every
    // mixture as having two.
    // Some correlations overlap only on part of the composition axis at the
    // requested pressure. Find a bracket among valid points instead of making
    // one out-of-domain endpoint suppress an in-domain azeotrope.
    let mut previous: Option<(f64, f64)> = None;
    let mut bracket = None;
    for step in 1..1000 {
        let x = step as f64 / 1000.0;
        let Some(bp) = point(x, &mut gammas) else {
            continue;
        };
        let f = bp.y[0] - x;
        if let Some((previous_x, previous_f)) = previous {
            if f.signum() != previous_f.signum() {
                bracket = Some((previous_x, x, previous_f));
                break;
            }
        }
        previous = Some((x, f));
    }
    let (mut lo, mut hi, mut f_lo) = bracket?;
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let f_mid = point(mid, &mut gammas)?.y[0] - mid;
        if f_mid.signum() == f_lo.signum() {
            lo = mid;
            f_lo = f_mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-12 {
            break;
        }
    }
    let x = 0.5 * (lo + hi);
    point(x, &mut gammas).map(|bp| (x, bp))
}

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

/// Mass fraction of the first component, from its mole fraction.
pub fn mass_fraction(x1: f64, m1: f64, m2: f64) -> f64 {
    let (a, b) = (x1 * m1, (1.0 - x1) * m2);
    a / (a + b)
}

/// Full-UNIFAC activity coefficients for the ethanol–water binary at a
/// liquid composition and temperature — the one seam every ethanol–water
/// helper shares, so the formulas cannot fork (the CAP-5 rule).
pub fn ethanol_water_activity(x_ethanol: f64, t_kelvin: f64) -> (f64, f64) {
    ethanol_water_activity_pair([x_ethanol, 1.0 - x_ethanol], t_kelvin)
}

fn ethanol_water_activity_pair(x: [f64; 2], t_kelvin: f64) -> (f64, f64) {
    let table = crate::unifac::approved_table();
    let mut ethanol_groups = crate::unifac::GroupDecomposition::new();
    ethanol_groups.insert(1, 1); // CH3
    ethanol_groups.insert(2, 1); // CH2
    ethanol_groups.insert(14, 1); // OH
    let mut water_groups = crate::unifac::GroupDecomposition::new();
    water_groups.insert(16, 1); // H2O
    let g = crate::unifac::activity_coefficients(
        &table,
        &[(ethanol_groups, x[0]), (water_groups, x[1])],
        t_kelvin,
    );
    (g[0], g[1])
}

/// Bubble point of the ethanol–water binary with full UNIFAC γ(T)
/// (Fredenslund 1975 parameters) — the mixture the school still is built
/// around, packaged so a bench does not need to know group
/// decompositions. `x_ethanol` is the ethanol mole fraction of the
/// volatile liquid.
pub fn ethanol_water_bubble_point(x_ethanol: f64, pressure_kpa: f64) -> Option<BubblePoint> {
    ethanol_water_bubble_point_from_moles(x_ethanol, 1.0 - x_ethanol, pressure_kpa)
}

fn normalized_binary(amounts: [f64; 2]) -> Option<[f64; 2]> {
    let total = amounts[0] + amounts[1];
    if !valid_fractions(&amounts) || !total.is_finite() || total <= 0.0 {
        return None;
    }
    let x = [amounts[0] / total, amounts[1] / total];
    preserves_components(&amounts, &x).then_some(x)
}

/// Bubble point with both component inventories retained independently.
/// Unlike a scalar ethanol fraction, this represents a positive water trace
/// even when the normalized ethanol fraction rounds to one. Normalization or
/// partial-pressure underflow still refuses rather than losing a component.
pub fn ethanol_water_bubble_point_from_moles(
    ethanol_moles: f64,
    water_moles: f64,
    pressure_kpa: f64,
) -> Option<BubblePoint> {
    let x = normalized_binary([ethanol_moles, water_moles])?;
    bubble_point_with(&[ETHANOL, WATER], &x, pressure_kpa, |t_k| {
        let (ge, gw) = ethanol_water_activity_pair(x, t_k);
        vec![ge, gw]
    })
}

/// Dew point of ethanol–water vapour with full UNIFAC γ(x, T): the γ of
/// the condensing liquid follows the successive-substitution loop in
/// [`dew_point_with`].
pub fn ethanol_water_dew_point(y_ethanol: f64, pressure_kpa: f64) -> Option<DewPoint> {
    dew_point_with(
        &[ETHANOL, WATER],
        &[y_ethanol, 1.0 - y_ethanol],
        pressure_kpa,
        &mut |x, t_k| {
            let (ge, gw) = ethanol_water_activity_pair([x[0], x[1]], t_k);
            vec![ge, gw]
        },
    )
}

/// TP flash of an ethanol–water feed with full UNIFAC γ(x, T).
pub fn ethanol_water_tp_flash(
    z_ethanol: f64,
    pressure_kpa: f64,
    t_celsius: f64,
) -> Option<FlashResult> {
    tp_flash_with(
        &[ETHANOL, WATER],
        &[z_ethanol, 1.0 - z_ethanol],
        pressure_kpa,
        t_celsius,
        &mut |x, t_k| {
            let (ge, gw) = ethanol_water_activity_pair([x[0], x[1]], t_k);
            vec![ge, gw]
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_water_bubble_point() {
        let mix = [Volatile {
            antoine: WATER,
            x: 1.0,
            gamma: 1.0,
        }];
        let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
        assert!(
            (bp.t_celsius - 100.0).abs() < 0.5,
            "water boils at {:.2} °C",
            bp.t_celsius
        );
    }

    #[test]
    fn pure_water_dew_point() {
        let mix = [Volatile {
            antoine: WATER,
            x: 1.0,
            gamma: 1.0,
        }];
        let dp = dew_point(&mix, ATMOSPHERE_KPA).unwrap();
        assert!(
            (dp.t_celsius - 100.0).abs() < 0.5,
            "water dew point at {:.2} °C",
            dp.t_celsius
        );
    }

    #[test]
    fn pure_methanol_bubble_point() {
        let mix = [Volatile {
            antoine: METHANOL,
            x: 1.0,
            gamma: 1.0,
        }];
        let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
        assert!(
            (bp.t_celsius - 64.7).abs() < 0.5,
            "methanol boils at {:.2} °C (expected ~64.7)",
            bp.t_celsius
        );
    }

    #[test]
    fn pure_isopropanol_boils_at_the_reviewed_temperature() {
        let mix = [Volatile {
            antoine: ISOPROPANOL,
            x: 1.0,
            gamma: 1.0,
        }];
        let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
        assert!(
            (bp.t_celsius - 82.35).abs() < 0.5,
            "isopropanol boils at {:.2} °C (expected ~82.35)",
            bp.t_celsius
        );
        assert!(ISOPROPANOL.pressure_kpa(40.0).is_none());
    }

    #[test]
    fn pure_propanone_bubble_point() {
        let mix = [Volatile {
            antoine: PROPANONE,
            x: 1.0,
            gamma: 1.0,
        }];
        let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
        assert!(
            (bp.t_celsius - 56.1).abs() < 0.5,
            "propanone boils at {:.2} °C (expected ~56.1)",
            bp.t_celsius
        );
    }

    #[test]
    fn pure_ethanoic_acid_bubble_point() {
        let mix = [Volatile {
            antoine: ETHANOIC_ACID,
            x: 1.0,
            gamma: 1.0,
        }];
        let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
        assert!(
            (bp.t_celsius - 117.9).abs() < 0.5,
            "ethanoic acid boils at {:.2} °C (expected ~117.9)",
            bp.t_celsius
        );
    }

    #[test]
    fn bubble_below_dew_for_binary() {
        let mix = [
            Volatile {
                antoine: METHANOL,
                x: 0.5,
                gamma: 1.0,
            },
            Volatile {
                antoine: PROPANONE,
                x: 0.5,
                gamma: 1.0,
            },
        ];
        let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
        let dp = dew_point(&mix, ATMOSPHERE_KPA).unwrap();
        assert!(
            bp.t_celsius < dp.t_celsius,
            "bubble {:.2} should be below dew {:.2}",
            bp.t_celsius,
            dp.t_celsius
        );
    }

    #[test]
    fn tp_flash_subcooled_liquid() {
        // At 20°C, 1 atm: water-ethanol is all liquid
        let mix = [
            Volatile {
                antoine: ETHANOL,
                x: 0.5,
                gamma: 1.0,
            },
            Volatile {
                antoine: WATER,
                x: 0.5,
                gamma: 1.0,
            },
        ];
        let result = tp_flash(&mix, ATMOSPHERE_KPA, 20.0).unwrap();
        assert!(
            result.vapour_fraction < 1e-10,
            "should be all liquid at 20°C, V = {}",
            result.vapour_fraction
        );
    }

    #[test]
    fn tp_flash_superheated_vapour() {
        // At 50°C and 10 kPa, everything is vapour without leaving either
        // component's fitted interval.
        let mix = [
            Volatile {
                antoine: METHANOL,
                x: 0.5,
                gamma: 1.0,
            },
            Volatile {
                antoine: PROPANONE,
                x: 0.5,
                gamma: 1.0,
            },
        ];
        let result = tp_flash(&mix, 10.0, 50.0).unwrap();
        assert!(
            (result.vapour_fraction - 1.0).abs() < 1e-10,
            "should be all vapour at 200°C, V = {}",
            result.vapour_fraction
        );
    }

    #[test]
    fn tp_flash_two_phase() {
        // At bubble point + a few degrees: partial vaporization
        let mix_bp = [
            Volatile {
                antoine: METHANOL,
                x: 0.3,
                gamma: 1.0,
            },
            Volatile {
                antoine: PROPANONE,
                x: 0.7,
                gamma: 1.0,
            },
        ];
        let bp = bubble_point(&mix_bp, ATMOSPHERE_KPA).unwrap();

        // Flash just above the bubble point, inside this close-boiling
        // binary's narrow two-phase interval.
        let mix_flash = [
            Volatile {
                antoine: METHANOL,
                x: 0.3,
                gamma: 1.0,
            },
            Volatile {
                antoine: PROPANONE,
                x: 0.7,
                gamma: 1.0,
            },
        ];
        let result = tp_flash(&mix_flash, ATMOSPHERE_KPA, bp.t_celsius + 0.2).unwrap();
        assert!(
            result.vapour_fraction > 0.0 && result.vapour_fraction < 1.0,
            "should be two-phase just above T_bubble, V = {}",
            result.vapour_fraction
        );
        // The lower-boiling propanone should be enriched in the vapour.
        assert!(
            result.y[1] > result.x[1],
            "propanone should enrich in vapour: y={:.4} vs x={:.4}",
            result.y[1],
            result.x[1]
        );
    }

    #[test]
    fn flash_compositions_sum_to_one() {
        let mix = [
            Volatile {
                antoine: METHANOL,
                x: 0.4,
                gamma: 1.0,
            },
            Volatile {
                antoine: PROPANONE,
                x: 0.6,
                gamma: 1.0,
            },
        ];
        let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
        let result = tp_flash(&mix, ATMOSPHERE_KPA, bp.t_celsius + 3.0).unwrap();

        let x_sum: f64 = result.x.iter().sum();
        let y_sum: f64 = result.y.iter().sum();
        assert!(
            (x_sum - 1.0).abs() < 1e-10,
            "liquid fractions sum to {}",
            x_sum
        );
        assert!(
            (y_sum - 1.0).abs() < 1e-10,
            "vapour fractions sum to {}",
            y_sum
        );
    }

    // ── THERMO-006 tests ──────────────────────────────────────────

    fn water_component(x: f64) -> FlashComponent {
        FlashComponent {
            volatile: Volatile {
                antoine: WATER,
                x,
                gamma: 1.0,
            },
            delta_hv_kj_per_mol: 40.7, // water at 100°C
            cp_liquid_j_per_mol_k: 75.3,
        }
    }

    fn ethanol_component(x: f64) -> FlashComponent {
        FlashComponent {
            volatile: Volatile {
                antoine: ETHANOL,
                x,
                gamma: 1.0,
            },
            delta_hv_kj_per_mol: 38.6, // ethanol at 78°C
            cp_liquid_j_per_mol_k: 112.0,
        }
    }

    #[test]
    fn hp_flash_finds_temperature() {
        // Feed 1 mol of 50/50 ethanol/water at a known enthalpy
        let components = [ethanol_component(0.5), water_component(0.5)];
        let total_moles = 1.0;
        // Enthalpy of liquid at 80°C: roughly Σ x_i cp_i (80 - 25) / 1000
        let h_liquid = 0.5 * 112.0 * 55.0 / 1000.0 + 0.5 * 75.3 * 55.0 / 1000.0;

        let result = hp_flash(&components, ATMOSPHERE_KPA, h_liquid, total_moles);
        assert!(result.is_some(), "HP flash should converge");
        let r = result.unwrap();
        // Temperature should be between bubble and dew points
        assert!(
            r.t_celsius > 50.0 && r.t_celsius < 120.0,
            "T = {:.1} °C should be reasonable",
            r.t_celsius
        );
    }

    #[test]
    fn hp_flash_latent_heat_plateau() {
        // Feed enough enthalpy to partially vaporize: the temperature should
        // plateau at the bubble point while latent heat is absorbed.
        let components = [water_component(1.0)];
        let total_moles = 1.0;
        // Enthalpy just above bubble point: liquid heating + small vaporization
        let h_near_boil = 75.3 * 75.0 / 1000.0 + 0.02 * 40.7; // 75°C heating + 2% vaporized
        let result = hp_flash(&components, ATMOSPHERE_KPA, h_near_boil, total_moles);
        assert!(result.is_some());
        let r = result.unwrap();
        // The HP flash should find a temperature near 100°C with some
        // vaporization. For pure water, the flash is either all liquid
        // (below 100°C) or all vapour (above). A true HP flash on a
        // pure component at the boiling point gives V = (H - H_liq) / ΔHv.
        // With the simplified enthalpy model, the temperature should be
        // near the boiling point.
        assert!(
            r.t_celsius > 90.0 && r.t_celsius < 110.0,
            "should be near 100°C, got {:.1}",
            r.t_celsius
        );
    }

    #[test]
    fn antoine_range_endpoints_are_inclusive_and_nonfinite_is_refused() {
        let (lo, hi) = WATER.valid_range().unwrap();
        assert!(WATER.pressure_kpa(lo).is_some());
        assert!(WATER.pressure_kpa(hi).is_some());
        let immediately_below = f64::from_bits(lo.to_bits() - 1);
        assert!(WATER.pressure_kpa(immediately_below).is_none());
        assert!(WATER.pressure_kpa(f64::NAN).is_none());
        assert!(WATER.pressure_kpa(f64::INFINITY).is_none());
    }

    /// Equation (1) of IAPWS SR1-86(1992), section 3, kPa.
    fn iapws_saturation_kpa(t_celsius: f64) -> f64 {
        const A: [(f64, f64); 6] = [
            (-7.85951783, 1.0),
            (1.84408259, 1.5),
            (-11.7866497, 3.0),
            (22.6807411, 3.5),
            (-15.9618719, 4.0),
            (1.80122502, 7.5),
        ];
        let (critical_k, critical_kpa) = (647.096, 22_064.0);
        let t = t_celsius + 273.15;
        let tau = 1.0 - t / critical_k;
        let sum: f64 = A.iter().map(|(a, n)| a * tau.powf(*n)).sum();
        critical_kpa * (critical_k / t * sum).exp()
    }

    #[test]
    fn water_under_pressure_follows_the_iapws_equation() {
        assert_eq!(WATER.valid_range(), Some((1.0, 200.0)));
        for step in 0..=100 {
            let t = 100.0 + f64::from(step);
            let here = WATER.pressure_kpa(t).unwrap();
            let there = iapws_saturation_kpa(t);
            assert!((here / there - 1.0).abs() < 1e-3, "{t}: {here} {there}");
        }
        let below = WATER_ANTOINE.pressure_kpa(100.0).unwrap();
        let above = WATER_ANTOINE_HIGH.pressure_kpa(100.0).unwrap();
        assert!((above / below - 1.0).abs() < 2e-5);
    }

    #[test]
    fn ethanol_piecewise_range_is_continuous_inclusive_and_bounded() {
        assert!(ETHANOL.pressure_kpa(ETHANOL_LOW.valid_c.0).is_some());
        assert!(ETHANOL.pressure_kpa(ETHANOL_HIGH.valid_c.1).is_some());
        assert!(ETHANOL
            .pressure_kpa(ETHANOL_HIGH.valid_c.1 + 1e-9)
            .is_none());

        let low = ETHANOL_LOW.pressure_kpa(80.0).unwrap();
        let high = ETHANOL_HIGH.pressure_kpa(80.0).unwrap();
        let relative_jump = (high - low).abs() / low;
        assert!(
            relative_jump < 0.0005,
            "80 °C segment jump must remain below 0.05%, got {:.5}%",
            relative_jump * 100.0
        );
    }

    #[test]
    fn ethanol_high_fit_agrees_with_independent_published_observations() {
        // Table 2 of Susial Badajoz et al. reports (352.8 K, 107 kPa) and
        // (425.1 K, 1015 kPa). The paper gives expanded pressure uncertainty
        // U(k=2) = 3 kPa and a fit SD of 1.11 kPa; 5 kPa covers both without
        // regenerating an oracle from these same coefficients.
        for (t_celsius, observed_kpa) in [(79.65, 107.0), (151.95, 1015.0)] {
            let fitted = ETHANOL_HIGH.pressure_kpa(t_celsius).unwrap();
            assert!((fitted - observed_kpa).abs() < 5.0);
        }
    }

    #[test]
    fn malformed_piecewise_correlations_refuse_without_zero_fraction_panics() {
        const EMPTY: VapourPressure = VapourPressure::Piecewise(&[]);
        let mix = [
            Volatile {
                antoine: EMPTY,
                x: 0.0,
                gamma: 1.0,
            },
            Volatile {
                antoine: WATER,
                x: 1.0,
                gamma: 1.0,
            },
        ];
        assert!(bubble_point(&mix, ATMOSPHERE_KPA).is_none());

        const DISCONTINUOUS_SEGMENTS: &[Antoine] = &[
            Antoine {
                a: 1.0,
                b: 0.0,
                c: 1.0,
                valid_c: (0.0, 10.0),
                source: "synthetic discontinuity test, low",
            },
            Antoine {
                a: 2.0,
                b: 0.0,
                c: 1.0,
                valid_c: (9.0, 20.0),
                source: "synthetic discontinuity test, high",
            },
        ];
        const DISCONTINUOUS: VapourPressure = VapourPressure::Piecewise(DISCONTINUOUS_SEGMENTS);
        assert!(DISCONTINUOUS.valid_range().is_none());
        assert!(bubble_point(
            &[Volatile {
                antoine: DISCONTINUOUS,
                x: 1.0,
                gamma: 1.0,
            }],
            50.0,
        )
        .is_none());
    }

    #[test]
    fn water_rich_atmospheric_distillation_uses_high_ethanol_segment() {
        let bubble = ethanol_water_bubble_point(0.05, ATMOSPHERE_KPA)
            .expect("five mole-percent ethanol must have an in-range atmospheric root");
        assert!(bubble.t_celsius > 80.0 && bubble.t_celsius < 100.0);

        let cut = ethanol_water_still(0.95, 0.05, StillTake::Fraction(0.01), 1, ATMOSPHERE_KPA)
            .expect("water-rich wine-strength feed must no longer be range-refused");
        assert!(cut.t_start_c > 80.0 && cut.t_start_c < 100.0);
        assert!(cut.ethanol_over > 0.0);
    }

    #[test]
    fn solvers_refuse_non_overlapping_antoine_ranges() {
        let low = Antoine {
            valid_c: (0.0, 10.0),
            ..WATER_ANTOINE
        };
        let high = Antoine {
            valid_c: (20.0, 30.0),
            ..ETHANOL_LOW
        };
        let mix = [
            Volatile {
                antoine: low.into(),
                x: 0.5,
                gamma: 1.0,
            },
            Volatile {
                antoine: high.into(),
                x: 0.5,
                gamma: 1.0,
            },
        ];
        assert!(bubble_point(&mix, ATMOSPHERE_KPA).is_none());
        assert!(dew_point(&mix, ATMOSPHERE_KPA).is_none());
        assert!(tp_flash(&mix, ATMOSPHERE_KPA, 15.0).is_none());
    }

    #[test]
    fn tp_flash_refuses_temperature_outside_any_component_fit() {
        let mix = [
            Volatile {
                antoine: ETHANOL,
                x: 0.5,
                gamma: 1.0,
            },
            Volatile {
                antoine: WATER,
                x: 0.5,
                gamma: 1.0,
            },
        ];
        assert!(tp_flash(&mix, ATMOSPHERE_KPA, 0.0).is_none());
        assert!(tp_flash(&mix, ATMOSPHERE_KPA, 80.0).is_some());
        assert!(tp_flash(&mix, ATMOSPHERE_KPA, 90.0).is_some());
        // The mixture's range ends where the first component's does: ethanol's.
        let (_, end) = ETHANOL.valid_range().unwrap();
        let immediately_above = f64::from_bits(end.to_bits() + 1);
        assert!(tp_flash(&mix, ATMOSPHERE_KPA, immediately_above).is_none());
        assert!(tp_flash(&mix, ATMOSPHERE_KPA, f64::NAN).is_none());
    }

    #[test]
    fn solvers_refuse_nonfinite_inputs_and_activity_coefficients() {
        let mix = [Volatile {
            antoine: WATER,
            x: 1.0,
            gamma: f64::NAN,
        }];
        assert!(bubble_point(&mix, ATMOSPHERE_KPA).is_none());
        assert!(dew_point(&mix, ATMOSPHERE_KPA).is_none());
        assert!(tp_flash(&mix, ATMOSPHERE_KPA, 50.0).is_none());
        assert!(bubble_point(&mix, f64::INFINITY).is_none());
    }
}

// ── CAP-17: the batch still — Rayleigh drift, stages, latent energy ──

/// Molar enthalpy of vaporisation, kJ/mol, at each component's normal
/// boiling point. Water from the IAPWS-95 formulation (Wagner & Pruß,
/// J. Phys. Chem. Ref. Data 31, 2002): 40.657 kJ/mol at 100 °C.
///
/// Ethanol is 38.58 kJ/mol at 78.5 °C from **NBS Circular 500** (Rossini
/// et al., 1952), which prints 9.22 kcal/mol. It read 38.56 from Majer &
/// Svoboda's "Enthalpies of Vaporization of Organic Compounds" (IUPAC
/// Chemical Data Series No. 32, 1985) until 2026-09-13; that is a
/// copyrighted book, and the same value and the same chain stood behind
/// `phase_route`'s ethanol row, which moved with this one so the two
/// cannot drift apart. Circular 500 is a United States Government work and
/// is not Standard Reference Data, so it carries no copyright.
///
/// Both are held constant over the still's narrow temperature range — a
/// stated approximation worth ~1 % across 78–100 °C.
pub const WATER_HVAP_KJ_PER_MOL: f64 = 40.657;
pub const ETHANOL_HVAP_KJ_PER_MOL: f64 = 38.58;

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
fn cascade(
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

fn ethanol_water_still_with_phase(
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

fn ethanol_water_still_with_limit(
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

#[cfg(test)]
#[path = "still_failure_tests.rs"]
mod still_failure_tests;

#[cfg(test)]
#[path = "overlap_tests.rs"]
mod overlap_tests;
