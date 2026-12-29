//! Kinetic rate-law, thermodynamic equilibrium, pressure-dependence, and catalyst types.

use super::*;

/// Arrhenius parameters behind a mass-action rate expression.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLaw {
    /// Pre-exponential factor A, in units that make k·Π[X]^n come out as
    /// mol·L⁻¹·s⁻¹ for the stated orders.
    pub pre_exponential: f64,
    /// Temperature exponent b in the modified Arrhenius expression. The
    /// curated school-level laws use zero; mechanism formats commonly carry
    /// a measured non-zero exponent.
    pub temperature_exponent: f64,
    /// Activation energy, J/mol.
    pub activation_energy: f64,
}

/// One signed entry in a reaction's stoichiometric vector.
///
/// Negative coefficients consume material and positive coefficients produce
/// it. Keeping one vector instead of unrelated reactant and product lists is
/// what lets the conservation lint inspect exactly what the evaluator applies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoichiometricTerm<'a> {
    pub species: &'a str,
    pub coefficient: f64,
    pub phase: Phase,
}

/// One concentration/activity dependency in a mass-action expression.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrderTerm<'a> {
    pub species: &'a str,
    /// `None` is reserved for derived activities such as H+; ordinary
    /// species should name the phase whose concentration drives the rate.
    pub phase: Option<Phase>,
    pub order: f64,
}

/// Dimensional exponents of a rate constant.
///
/// For a concentration law of total order `n`, `k` has dimensions
/// mol^(1-n) L^(n-1) s^-1. Exposing that fact prevents a mechanism importer
/// from treating every pre-exponential factor as though it had the same unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateDimensions {
    pub mole: f64,
    pub litre: f64,
    pub second: f64,
}

/// A rate expression in the network IR.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateExpression<'a> {
    pub arrhenius: RateLaw,
    pub orders: &'a [OrderTerm<'a>],
}

/// A one- or two-region NASA7 ideal-gas reference-state parameterization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nasa7Thermo {
    pub min_temperature_k: f64,
    pub midpoint_temperature_k: f64,
    pub max_temperature_k: f64,
    pub low_coefficients: [f64; 7],
    pub high_coefficients: [f64; 7],
    pub reference_pressure_pa: f64,
}

impl Nasa7Thermo {
    fn coefficients(self, temperature_k: f64) -> [f64; 7] {
        if temperature_k <= self.midpoint_temperature_k {
            self.low_coefficients
        } else {
            self.high_coefficients
        }
    }

    /// Standard-state Gibbs energy divided by `R*T`.
    pub fn dimensionless_gibbs(self, temperature_k: f64) -> f64 {
        let temperature_k = temperature_k.max(1.0);
        let [a1, a2, a3, a4, a5, a6, a7] = self.coefficients(temperature_k);
        let t2 = temperature_k * temperature_k;
        let t3 = t2 * temperature_k;
        let t4 = t3 * temperature_k;
        let enthalpy_rt = a1
            + a2 * temperature_k / 2.0
            + a3 * t2 / 3.0
            + a4 * t3 / 4.0
            + a5 * t4 / 5.0
            + a6 / temperature_k;
        let entropy_r = a1 * temperature_k.ln()
            + a2 * temperature_k
            + a3 * t2 / 2.0
            + a4 * t3 / 3.0
            + a5 * t4 / 4.0
            + a7;
        enthalpy_rt - entropy_r
    }
}

/// One stoichiometric contribution to an ideal-gas equilibrium constant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EquilibriumTerm<'a> {
    pub species: &'a str,
    pub coefficient: f64,
    pub thermo: Nasa7Thermo,
}

/// Thermodynamic detailed balance for an ideal-gas reaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IdealGasEquilibrium<'a> {
    pub terms: &'a [EquilibriumTerm<'a>],
}

impl IdealGasEquilibrium<'_> {
    /// Concentration equilibrium constant for concentrations in mol/L.
    pub fn concentration_equilibrium_constant(self, temperature_k: f64) -> f64 {
        const R_LITRE_PASCAL: f64 = 8_314.462_618;
        let temperature_k = temperature_k.max(1.0);
        let log_kc = self
            .terms
            .iter()
            .map(|term| {
                term.coefficient
                    * (-term.thermo.dimensionless_gibbs(temperature_k)
                        + (term.thermo.reference_pressure_pa / (R_LITRE_PASCAL * temperature_k))
                            .ln())
            })
            .sum::<f64>();
        log_kc.clamp(-700.0, 700.0).exp()
    }
}

/// One species' contribution to the effective third-body concentration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColliderEfficiency<'a> {
    pub species: &'a str,
    pub efficiency: f64,
}

/// Collider model shared by ordinary three-body and falloff reactions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdBody<'a> {
    pub default_efficiency: f64,
    pub efficiencies: &'a [ColliderEfficiency<'a>],
}

impl ThirdBody<'_> {
    pub(crate) fn efficiency(&self, species: &str) -> f64 {
        self.efficiencies
            .iter()
            .find(|entry| entry.species == species)
            .map_or(self.default_efficiency, |entry| entry.efficiency)
    }
}

/// Troe broadening parameters for a falloff reaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Troe {
    pub a: f64,
    pub t3: f64,
    pub t1: f64,
    pub t2: Option<f64>,
}

impl Troe {
    pub(super) fn broadening(self, temperature_k: f64, reduced_pressure: f64) -> f64 {
        if reduced_pressure <= 0.0 || !reduced_pressure.is_finite() {
            return 0.0;
        }
        let temperature_k = temperature_k.max(1.0);
        let mut f_cent = (1.0 - self.a) * (-temperature_k / self.t3).exp()
            + self.a * (-temperature_k / self.t1).exp();
        if let Some(t2) = self.t2 {
            f_cent += (-t2 / temperature_k).exp();
        }
        if f_cent <= 0.0 || !f_cent.is_finite() {
            return 0.0;
        }
        let log_f_cent = f_cent.log10();
        let c = -0.4 - 0.67 * log_f_cent;
        let n = 0.75 - 1.27 * log_f_cent;
        let shifted = reduced_pressure.log10() + c;
        let denominator = n - 0.14 * shifted;
        if denominator.abs() <= f64::EPSILON {
            return 0.0;
        }
        10f64.powf(log_f_cent / (1.0 + (shifted / denominator).powi(2)))
    }
}

/// One Arrhenius expression anchored at a pressure in a P-log rate table.
///
/// Entries are sorted by pressure. Multiple entries at the same pressure are
/// retained because their rate constants must be summed before interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressureRate {
    pub pressure_pa: f64,
    pub arrhenius: RateLaw,
}

/// Pressure dependence applied to an elementary mass-action expression.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PressureDependence<'a> {
    ThirdBody {
        collider: ThirdBody<'a>,
    },
    Falloff {
        collider: ThirdBody<'a>,
        low_pressure: RateLaw,
        troe: Option<Troe>,
    },
    Plog {
        rates: &'a [PressureRate],
    },
}

impl<'a> PressureDependence<'a> {
    pub(crate) fn collider(self) -> Option<ThirdBody<'a>> {
        match self {
            Self::ThirdBody { collider } | Self::Falloff { collider, .. } => Some(collider),
            Self::Plog { .. } => None,
        }
    }

    pub(crate) fn rate_constant(
        self,
        high_pressure: RateLaw,
        temperature_k: f64,
        collider_concentration: f64,
        pressure_pa: f64,
    ) -> f64 {
        if let Self::Plog { rates } = self {
            return plog_rate_constant(rates, temperature_k, pressure_pa);
        }
        if collider_concentration <= 0.0 || !collider_concentration.is_finite() {
            return 0.0;
        }
        let high = high_pressure.rate_constant(temperature_k);
        if high <= 0.0 || !high.is_finite() {
            return 0.0;
        }
        match self {
            Self::ThirdBody { .. } => high * collider_concentration,
            Self::Falloff {
                low_pressure, troe, ..
            } => {
                let reduced =
                    low_pressure.rate_constant(temperature_k) * collider_concentration / high;
                let lindemann = high * reduced / (1.0 + reduced);
                lindemann
                    * troe.map_or(1.0, |parameters| {
                        parameters.broadening(temperature_k, reduced)
                    })
            }
            Self::Plog { .. } => unreachable!("P-log rates return before collider evaluation"),
        }
    }
}

fn plog_rate_constant(rates: &[PressureRate], temperature_k: f64, pressure_pa: f64) -> f64 {
    if rates.is_empty() || pressure_pa <= 0.0 || !pressure_pa.is_finite() {
        return 0.0;
    }
    let group_rate = |start: usize| {
        let pressure = rates[start].pressure_pa;
        let mut end = start;
        let mut rate = 0.0;
        while end < rates.len() && rates[end].pressure_pa == pressure {
            rate += rates[end].arrhenius.rate_constant(temperature_k);
            end += 1;
        }
        (pressure, rate, end)
    };
    let (first_pressure, first_rate, mut next) = group_rate(0);
    if pressure_pa <= first_pressure {
        return first_rate;
    }
    let mut lower_pressure = first_pressure;
    let mut lower_rate = first_rate;
    while next < rates.len() {
        let (upper_pressure, upper_rate, following) = group_rate(next);
        if pressure_pa <= upper_pressure {
            if lower_rate <= 0.0 || upper_rate <= 0.0 {
                return 0.0;
            }
            let fraction =
                (pressure_pa / lower_pressure).ln() / (upper_pressure / lower_pressure).ln();
            return (lower_rate.ln() + fraction * (upper_rate.ln() - lower_rate.ln())).exp();
        }
        lower_pressure = upper_pressure;
        lower_rate = upper_rate;
        next = following;
    }
    lower_rate
}

impl RateExpression<'_> {
    pub fn dimensions(&self) -> RateDimensions {
        let order: f64 = self.orders.iter().map(|term| term.order).sum();
        RateDimensions {
            mole: 1.0 - order,
            litre: order - 1.0,
            second: -1.0,
        }
    }
}

/// Where a kinetic transition is allowed to occur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locality {
    Bulk(Phase),
    Interface { from: Phase, to: Phase },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

impl Range {
    pub(super) fn contains(self, value: f64) -> bool {
        value >= self.min && value <= self.max
    }
}

/// Conditions under which the parameters are claimed to apply.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Validity<'a> {
    pub temperature_k: Option<Range>,
    pub pressure_pa: Option<Range>,
    pub note: &'a str,
}

/// Quantified parameter confidence where one exists, with an honest note
/// where it does not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uncertainty<'a> {
    pub relative: Option<f64>,
    pub note: &'a str,
}

/// Site bookkeeping is separate from molecular stoichiometry. Negative
/// coefficients consume a site state and positive coefficients create one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SiteTerm<'a> {
    pub site: &'a str,
    pub coefficient: f64,
}

impl RateLaw {
    /// k(T) = A·T^b·exp(−Ea/RT).
    pub fn rate_constant(&self, temperature_k: f64) -> f64 {
        crate::relations::arrhenius(
            self.pre_exponential,
            self.temperature_exponent,
            self.activation_energy,
            temperature_k,
        )
    }
}

/// One reaction in the runtime reaction-network IR.
#[derive(Debug, Clone, Copy)]
pub struct KineticReaction<'a> {
    pub id: &'a str,
    pub equation: &'a str,
    pub stoichiometry: &'a [StoichiometricTerm<'a>],
    pub locality: Locality,
    pub forward: RateExpression<'a>,
    /// A reverse expression makes the reaction reversible. Absence means the
    /// runtime is explicitly claiming only the forward direction.
    pub reverse: Option<RateExpression<'a>>,
    /// Ideal-gas thermodynamics used to derive `k_reverse = k_forward / Kc`.
    /// This is mutually exclusive with an independently parameterized reverse
    /// law in the mechanism front end.
    pub equilibrium: Option<IdealGasEquilibrium<'a>>,
    /// Third-body or falloff correction for gas-phase mechanisms.
    pub pressure_dependence: Option<PressureDependence<'a>>,
    /// A catalyst does not appear in the stoichiometry and is not consumed.
    /// Its pathway carries both a lower activation barrier and an explicit
    /// activity model: solution concentration, effective enzyme loading, or
    /// computed solid surface with mixing-dependent accessibility.
    pub catalysts: &'a [Catalyst<'a>],
    pub sites: &'a [SiteTerm<'a>],
    /// Electrons produced (positive) or consumed (negative) per mole of
    /// extent. The conservation lint balances their charge separately.
    pub electrons: f64,
    pub validity: Validity<'a>,
    pub uncertainty: Uncertainty<'a>,
    pub source_ids: &'a [&'a str],
    pub provenance: &'a str,
}

/// Instantaneous progress rates for both directions of one reaction.
///
/// Every value is in mol·L⁻¹·s⁻¹. `net` is positive in the direction the
/// equation is written and is exactly `forward - reverse`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReactionRates {
    pub forward: f64,
    pub reverse: f64,
    pub net: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Catalyst<'a> {
    pub species: &'a str,
    /// The activation energy this catalyst provides, J/mol. Lower than the
    /// uncatalysed value; the ratio of the two is the speed-up.
    pub activation_energy: f64,
    pub activity: CatalystActivity<'a>,
    pub provenance: &'a str,
}

/// How catalyst quantity enters a rate law. Every variant returns a
/// dimensionless multiplier relative to a declared teaching reference, so
/// the existing Arrhenius coefficient retains its units and calibration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CatalystActivity<'a> {
    Homogeneous {
        order: f64,
        reference_molar: f64,
    },
    Enzyme {
        substrate: &'a str,
        michaelis_molar: f64,
        reference_molar: f64,
        /// Midpoint of the bounded high-temperature activity loss.
        thermal_activity_midpoint_k: f64,
        /// Width of the smooth activity envelope around the midpoint.
        thermal_activity_width_k: f64,
    },
    Surface {
        default_diameter_um: f64,
        reference_area_m2: f64,
        max_mixing_gain: f64,
        mixing_half_speed_m_s: f64,
    },
}

/// Mechanical conditions delivered during a kinetic interval. A plain wait
/// is quiescent; a timed stir supplies its computed bar-tip speed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KineticContext {
    pub mixing_tip_speed_m_s: f64,
}
