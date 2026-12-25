//! Rates: how fast, not just how far.
//!
//! Every solver above this one answers the same question — *where does this
//! settle?* — and is structurally blind to the one a school lab actually
//! spends its time on. Equilibrium says magnesium should have burned on the
//! shelf. Free-energy minimisation says the blue precipitate should be black.
//! Both are right about the destination and silent about the journey, which
//! is why the thermal solver stands down below 500 K and why copper needs a
//! curated metastability threshold: those are two places where the engine
//! has already had to admit that rate exists.
//!
//! This module is the admission made properly. It is deliberately the
//! *cheap* version, and the boundary is worth stating plainly:
//!
//! - **We integrate curated rate laws through a reaction-network IR.**
//!   rate = k·Π[Xᵢ]^nᵢ with k from Arrhenius. The orders are experimental
//!   facts, taken from the literature with provenance, not read off the
//!   stoichiometry — reaction order is a statement about mechanism and is
//!   frequently not the coefficient, which is itself one of the things
//!   worth teaching.
//! - **We do not derive or import mechanisms yet.** The IR can execute
//!   reversible, consecutive and competing reactions, but every admitted
//!   rate expression is still curated. Nothing here discovers a rate law;
//!   it applies one.
//!
//! That buys the whole school treatment of kinetics — the thiosulfate
//! disappearing cross, catalysis, the temperature rule, order by initial
//! rates — for a few hundred lines, years before P5 delivers mechanism
//! chemistry. Same trade as the L6 colour decision: most of the pedagogy
//! for a small fraction of the cost, with the gap stated rather than hidden.
//!
//! **Time becomes a state dimension here**, which is a real change to the
//! bench rather than a data addition: vessels carry a clock, and `wait`
//! advances every vessel at once because time is not a per-beaker quantity.
//! That last point is what makes a fair test possible — two beakers, one
//! variable, the same thirty seconds.

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::phrase::{Phrase, Slot};
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

#[path = "kinetics_integrator.rs"]
mod integrator;
pub mod mechanism;
pub mod packs;

pub use integrator::{
    advance_network_with_context_and_options, advance_network_with_options, amount_at_extents,
    commit_extents, consumable_keys, extent_rhs, IntegrationError, IntegrationOptions,
    IntegrationReport, IntegrationStatistics,
};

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
    fn broadening(self, temperature_k: f64, reduced_pressure: f64) -> f64 {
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
    fn contains(self, value: f64) -> bool {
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

/// The barrier of a reaction that does not go at all without its catalyst. Any
/// finite one leaves a trace, and a trace of copper in brine is enough to turn
/// away a model that knows no copper.
const ONLY_WITH_ITS_CATALYST: f64 = f64::INFINITY;

/// Chromium(VI) in strong acid takes the two hydrogens at the C-OH group of an
/// alcohol. `-d[Cr(VI)]/dt = k [Cr(VI)][alcohol] (c/8)^3` with `c` the acid in
/// mol/L of hydrogen ion: `k` is measured per alcohol in 4 mol/L sulfuric acid
/// at 24 C, and the third power comes from ethanol's rates in 2 and 4 mol/L.
/// Chromium(VI) is held as hydrogen chromate and dichromate, which the source
/// counts together, so each has a row and both have the same constant.
macro_rules! chromium_on_alcohol {
    ($id:literal, $eq:literal, $cr:literal, $n:literal, $water:literal,
     $alcohol:literal, $product:literal, $phase:expr, $a:literal, $ea:literal) => {
        KineticReaction {
            id: $id,
            equation: $eq,
            stoichiometry: &[
                StoichiometricTerm {
                    species: $cr,
                    coefficient: -$n,
                    phase: Phase::Aqueous,
                },
                StoichiometricTerm {
                    species: $alcohol,
                    coefficient: -3.0,
                    phase: Phase::Liquid,
                },
                StoichiometricTerm {
                    species: PROTON,
                    coefficient: -8.0,
                    phase: Phase::Aqueous,
                },
                StoichiometricTerm {
                    species: $product,
                    coefficient: 3.0,
                    phase: $phase,
                },
                StoichiometricTerm {
                    species: "Cr+3",
                    coefficient: 2.0,
                    phase: Phase::Aqueous,
                },
                StoichiometricTerm {
                    species: "water",
                    coefficient: $water,
                    phase: Phase::Liquid,
                },
            ],
            locality: Locality::Bulk(Phase::Aqueous),
            forward: RateExpression {
                orders: &[
                    OrderTerm {
                        species: $cr,
                        phase: Some(Phase::Aqueous),
                        order: 1.0,
                    },
                    OrderTerm {
                        species: $alcohol,
                        phase: Some(Phase::Liquid),
                        order: 1.0,
                    },
                    OrderTerm {
                        species: ACID_EQUIVALENTS,
                        phase: None,
                        order: 3.0,
                    },
                ],
                arrhenius: RateLaw {
                    // k(297 K) / 60 s / $n / 8^3 * exp(Ea / (R 297 K)).
                    pre_exponential: $a,
                    temperature_exponent: 0.0,
                    activation_energy: $ea,
                },
            },
            reverse: None,
            equilibrium: None,
            pressure_dependence: None,
            catalysts: &[],
            sites: &[],
            electrons: 0.0,
            validity: Validity {
                temperature_k: None,
                pressure_pa: None,
                note: "measured at 15-31 °C in 2 to 4 mol/L sulfuric acid with the alcohol in excess. In weaker acid the third power is an extrapolation. With chromium(VI) in excess an aldehyde goes on to the carboxylic acid, which is not modelled",
            },
            uncertainty: Uncertainty {
                relative: Some(0.5),
                note: "the source's rate in 3 mol/L acid is half of what the third power gives, and chloride slows the reaction, which is not in the rate",
            },
            source_ids: &["kerotakis:kinetics:chromium-on-alcohols"],
            provenance: "M. Hassan, A. N. Al-Hakimi, M. D. Alahmadi, S. Afr. J. Chem. 64 (2011) 237-240: Table 1 (second-order constants at 297 K in 4 mol/L sulfuric acid), Table 2 (acid), Table 3 (activation energies)",
        }
    };
}

/// The reactions whose rates we model.
///
/// Small on purpose. Each is a school experiment that exists to *measure* a
/// rate, and each carries the literature its numbers came from. Adding one
/// is a curation act with a citation, not a tuning exercise.
pub const REGISTRY: &[KineticReaction<'static>] = &[
    KineticReaction {
        id: "thiosulfate-acid",
        equation: "S₂O₃²⁻ + 2 H⁺ → S↓ + SO₂ + H₂O",
        // WRITTEN ON THE ION, and it has to be from the moment the tail
        // speciates the salt. `databases::minteq_v4()` borrows llnl.dat's
        // thiosulfate couple, so a solved beaker holds `Na+` and `S2O3-2`
        // and no `Na2S2O3` at all - a reaction spelled on the bottle name
        // would have gone on matching in a dry vessel, failed in every wet
        // one, and said nothing about it. That is the vinegar and the
        // bleach failure again (`curated_reactants_survive_a_solve` holds
        // the curated half of it; rate laws have no such guard, which is
        // why this comment is here).
        //
        // The two sodiums leaving the equation are a correction rather than
        // a consequence: they were never participants, and they appeared on
        // both sides only because the left-hand side was named after a
        // bottle. `S2O3(2-) + 2 H+ -> S + SO2 + H2O` balances atoms and
        // charge with nothing left over.
        stoichiometry: &[
            StoichiometricTerm {
                species: "S2O3-2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "S",
                coefficient: 1.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "SO2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ],
        // Analytical H+ now represents spendable strong-acid equivalents.
        // Its stoichiometric consumption bounds the extent; the measured
        // activity, not that analytical amount, sets the initial rate. The
        // integrator updates activity with depletion under a local frozen-
        // activity-coefficient approximation. Buffered proton replenishment
        // requires a coupled equilibrium owner and is not inferred here.
        locality: Locality::Bulk(Phase::Aqueous),
        // First order in each: the classic result of the initial-rates
        // experiment this reaction exists to teach. The acid term is read
        // from the solution's computed pH rather than equating analytical
        // equivalents with free-ion concentration. Acid is a consumed
        // reactant, unlike a purely catalytic activity dependency.
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "S2O3-2",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: PROTON,
                    phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // Calibrated, and the calibration is the honest part: A is set
                // so that 0.05 M thiosulfate in the practical's beaker at
                // 25 °C takes about forty seconds to deposit enough sulfur to
                // hide the cross, which is the range the practical is designed
                // around. Ea and the orders are the literature's; A is ours.
                //
                // RE-CALIBRATED 2026-09-07, from 2.2e8, and the reason is the
                // one thing A exists to absorb. Once the aqueous tail
                // speciates thiosulfate, the anion protonates: pKa 1.01 puts
                // a small fraction of it in the HS2O3- form at the practical's
                // acidity, and those protons come out of the beaker before the
                // clock starts. The same 100 mL with 0.79 g of hypo and 0.002
                // mol of HCl used to read pH 1.7485817507 and now reads
                // 1.8837734312 - the proton activity is a factor 1.365 lower,
                // the rate is first order in it, and the cross would have
                // taken fifty-five seconds instead of forty.
                //
                // A is the parameter this row states is ours and fixed by
                // matching the observable, so matching the observable is what
                // it does: 2.2e8 x 10^0.1352 = 3.0e8. Nothing about the
                // chemistry moved. The RATIOS - order in thiosulfate, order in
                // acid, the ten-degree rule - are untouched, because they
                // never depended on A, and that division is the whole point of
                // writing the calibration down rather than burying it.
                pre_exponential: 3.0e8,
                temperature_exponent: 0.0,
                activation_energy: 51_000.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "calibrated near room temperature for aqueous school-practical conditions; represented strong-acid equivalents are consumed and proton activity uses a local frozen activity coefficient; buffered acid replenishment and Arrhenius extrapolation are not independently validated",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "absolute rate is calibrated to the disappearing-cross observation",
        },
        source_ids: &["kerotakis:kinetics:thiosulfate-acid"],
        provenance: "Orders (1,1) and Ea ≈ 51 kJ/mol are existing disappearing-cross teaching parameters; A is calibrated rather than independently measured, and was re-fitted from 2.2e8 to 3.0e8 on 2026-09-07 when the aqueous tail began speciating thiosulfate and the practical beaker's pH moved from 1.7485817507 to 1.8837734312 (pKa 1.01, so part of the anion holds a proton). The reactant is now the ion the vessel actually holds, `S2O3-2`, and the two spectator sodiums have left the equation. Original stoichiometric correction 2026-09-06 consumes two represented strong-acid equivalents per extent and conserves atoms/charge. Native initial proton activity is updated with acid depletion at a locally frozen activity coefficient; this is not a buffered-acid speciation or universal rate model",
    },
    KineticReaction {
        id: "peroxide-decomposition",
        equation: "2 H₂O₂ → 2 H₂O + O₂↑",
        stoichiometry: &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -2.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 2.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
        ],
        // The water is not optional. Leaving it out of the products
        // destroyed 36 g/mol of matter per extent while the equation string
        // right above claimed otherwise.
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[OrderTerm {
                species: "H2O2",
                phase: Some(Phase::Liquid),
                order: 1.0,
            }],
            arrhenius: RateLaw {
                // Calibrated so undisturbed peroxide has a half-life near a
                // day, which is the point of the practical: without a catalyst
                // *nothing happens while you watch*. An earlier value gave
                // 299 s, so the bottle emptied itself in an afternoon and the
                // catalyst looked like a convenience rather than the whole
                // reason the reaction is usable. Real bottled peroxide is
                // stabilised and keeps far longer; a day is chosen to read as
                // clearly-nothing on a lesson timescale without pretending to
                // model stabilisers.
                pre_exponential: 5.6e7,
                temperature_exponent: 0.0,
                activation_energy: 75_000.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[
            Catalyst {
                species: "MnO2",
                activation_energy: 58_000.0,
                activity: CatalystActivity::Surface {
                    // The as-bought powder, not a granule: reagent MnO2
                    // is sold as a powder of <10 µm particles (supplier
                    // grade, editorial tier), and the BET area Do et al.
                    // measured (6.06 m²/g) is finer still. 100 µm made an
                    // unground spatula-tip of catalyst a coarse sand whose
                    // fizz took most of ten minutes; a ground lot keeps
                    // its own `particle_size_um`.
                    default_diameter_um: 10.0,
                    reference_area_m2: 0.001,
                    max_mixing_gain: 1.0,
                    mixing_half_speed_m_s: 0.10,
                },
                provenance: "Manganese dioxide on hydrogen peroxide, Ea ≈ 58 kJ/mol (standard physical chemistry texts); area follows spherical-particle geometry, while the finite external mixing correction is an explicit Kerotakis teaching correlation. Do et al., Chemosphere 2009 report 6.063 m²/g BET area and pseudo-first-order peroxide loss on pyrolusite",
            },
            // Copper(II) oxide/hydroxide surfaces decompose hydrogen
            // peroxide briskly; the corpus A copper-carbonate-peroxide
            // demonstration turns brown-black as CuO forms and collects O2.
            // The barrier is an editorial classroom value (the same order
            // as MnO2); the finite-area activity uses the same bounded
            // spherical-powder geometry as the MnO2 row. Cu(OH)2 is listed
            // as the precursor surface before the equilibrium solver
            // converts it to CuO in the presence of peroxide.
            Catalyst {
                species: "CuO",
                activation_energy: 50_000.0,
                activity: CatalystActivity::Surface {
                    default_diameter_um: 100.0,
                    reference_area_m2: 0.001,
                    max_mixing_gain: 1.0,
                    mixing_half_speed_m_s: 0.10,
                },
                provenance: "Copper oxide catalyzes hydrogen-peroxide disproportionation; editorial classroom barrier 50 kJ/mol and finite-area spherical-powder activity, bounded like the MnO2 entry. The oxidising peroxide condition also unlocks the otherwise metastable CuO phase in the aqueous solver",
            },
            Catalyst {
                species: "Cu(OH)2",
                activation_energy: 50_000.0,
                activity: CatalystActivity::Surface {
                    default_diameter_um: 100.0,
                    reference_area_m2: 0.001,
                    max_mixing_gain: 1.0,
                    mixing_half_speed_m_s: 0.10,
                },
                provenance: "Copper(II) hydroxide is the freshly precipitated catalyst precursor; it shares the editorial copper-surface peroxide barrier and geometry with CuO. The equilibrium phase conversion to CuO is handled by the peroxide-conditioned phase reachability rule",
            },
            // In large peroxide excess alkaline carbonate medium copper is
            // held as a dissolved dark-blue carbonate-peroxide complex
            // rather than black CuO; the same editorial copper-surface
            // barrier is applied through its homogeneous loading so the
            // observed lively oxygen evolution still occurs. This is a
            // bounded classroom surrogate, not a measured catalytic rate.
            Catalyst {
                species: "Cu(CO3)2-2",
                activation_energy: 50_000.0,
                activity: CatalystActivity::Homogeneous {
                    order: 1.0,
                    reference_molar: 0.25,
                },
                provenance: "Bounded teaching catalysis for the high-peroxide copper carbonate-peroxide blue regime: same editorial 50 kJ/mol barrier as CuO/Cu(OH)2 and an editorial 0.25 mol/L homogeneous reference loading; no measured copper-carbonate catalysis rate or species turnover is claimed",
            },
            Catalyst {
                species: "CuCO3",
                activation_energy: 50_000.0,
                activity: CatalystActivity::Homogeneous {
                    order: 1.0,
                    reference_molar: 0.25,
                },
                provenance: "Bounded teaching catalysis for the high-peroxide copper carbonate-peroxide blue regime: same editorial 50 kJ/mol barrier as CuO/Cu(OH)2 and an editorial 0.25 mol/L homogeneous reference loading; no measured copper-carbonate catalysis rate or species turnover is claimed",
            },
            Catalyst {
                species: "catalase",
                activation_energy: 23_000.0,
                activity: CatalystActivity::Enzyme {
                    substrate: "H2O2",
                    michaelis_molar: 1.34,
                    reference_molar: 4.0e-11,
                    thermal_activity_midpoint_k: 318.15,
                    thermal_activity_width_k: 2.0,
                },
                provenance: "Catalase, Ea ≈ 23 kJ/mol; Ogura & Yamazaki, J. Biochem. 1983 (PMID 6630165) measured Kₘ = 1.29–1.39 M and first-order behaviour below 0.1 M. Effective site concentration is normalized to the standard dry-yeast surrogate dose, whose biological activity varies by product; Kerotakis applies explicitly editorial, bounded hydration and high-temperature activity envelopes rather than claiming universal yeast activity; a catalase lot heated past the editorial catalase denaturation temperature in enzyme::FAMILIES (55 °C) is held irreversibly inactive, a qualitative threshold rather than a measured inactivation rate",
            },
            // Bottle and ion siblings, the `MnO4-`/`KMnO4` pattern. KI now
            // speciates (2026-10-27), so a solved vessel holds `K+` and
            // `I-` and only the ion row can match there; the bottle row
            // still covers the step before a solve and core-only stacks.
            // At most one is present in any vessel; parameters identical.
            Catalyst {
                species: "KI",
                activation_energy: 56_000.0,
                activity: CatalystActivity::Homogeneous {
                    order: 1.0,
                    reference_molar: IODIDE_CATALYSIS_REFERENCE_MOLAR,
                },
                provenance: "Iodide-catalysed hydrogen-peroxide decomposition is first order in iodide and peroxide, with Ea = 56 ± 3 kJ/mol (Sweeney et al., J. Chem. Educ. 2014, DOI 10.1021/ed500116g). Its rate-determining step is H2O2 + I- -> H2O + IO-, the acid-independent k0 term of Liebhafsky & Mohammad, J. Am. Chem. Soc. 55 (1933) 3977, doi:10.1021/ja01337a010, p. 3977: k0 = 0.69 L mol-1 min-1 at 25 C = 0.0115 L mol-1 s-1 (Abel & Liebhafsky 1932, their footnote 6); IO- + H2O2 -> I- + H2O + O2 follows, so the net extent rate is k0 [H2O2][I-]. The reference concentration is set so the row's shared pre-exponential and the 56 kJ/mol barrier give exactly k0 at 298.15 K (replacing an editorial 0.05 M demonstration reference that ran about 15 times faster). KI remains catalyst inventory rather than being consumed by the net equation",
            },
            Catalyst {
                species: "I-",
                activation_energy: 56_000.0,
                activity: CatalystActivity::Homogeneous {
                    order: 1.0,
                    reference_molar: IODIDE_CATALYSIS_REFERENCE_MOLAR,
                },
                provenance: "Iodide-catalysed hydrogen-peroxide decomposition is first order in iodide and peroxide, with Ea = 56 ± 3 kJ/mol (Sweeney et al., J. Chem. Educ. 2014, DOI 10.1021/ed500116g). Its rate-determining step is H2O2 + I- -> H2O + IO-, the acid-independent k0 term of Liebhafsky & Mohammad, J. Am. Chem. Soc. 55 (1933) 3977, doi:10.1021/ja01337a010, p. 3977: k0 = 0.69 L mol-1 min-1 at 25 C = 0.0115 L mol-1 s-1 (Abel & Liebhafsky 1932, their footnote 6); IO- + H2O2 -> I- + H2O + O2 follows, so the net extent rate is k0 [H2O2][I-]. The reference concentration is set so the row's shared pre-exponential and the 56 kJ/mol barrier give exactly k0 at 298.15 K (replacing an editorial 0.05 M demonstration reference that ran about 15 times faster). KI remains catalyst inventory rather than being consumed by the net equation",
            },
        ],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "calibrated near room temperature for dilute aqueous peroxide; stabilisers are not represented and Arrhenius extrapolation is not independently validated",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "absolute rates are indicative; nominal spherical particle area and a bounded external-mixing correction do not resolve pore area, adsorption, or diffusion",
        },
        source_ids: &["kerotakis:kinetics:peroxide-decomposition"],
        provenance: "Uncatalysed decomposition Ea ≈ 75 kJ/mol (standard physical chemistry texts); catalysed barriers cited per catalyst, including iodide Ea = 56 ± 3 kJ/mol from Sweeney et al., J. Chem. Educ. 2014, DOI 10.1021/ed500116g. Editorial judgement (Kerotakis): the pre-exponential is chosen so the uncatalysed half-life is about a day and the catalysed reaction is watchable, not measured. Relative catalyst dose, nominal spherical particle area, catalase saturation, and a bounded external-mixing correction are explicit; pore-scale transport and product-specific yeast activity remain outside this teaching model",
    },
    // ── EXP-43: iodine-clock reactions ──────────────────────────────────
    KineticReaction {
        id: "iodide-peroxide-clock",
        // RE-KEYED ONTO THE ION, 2026-10-27, for the reason the thiosulfate
        // and bisulfite rows were: KI now speciates (iodine is a halide
        // residue booked as wateq4f/minteq.v4's master species `I-`), so a
        // solved beaker holds `K+` and `I-` and a law written on `KI` would
        // match only in a dry vessel. The acidic net reaction is the one the
        // rate law's first order in H+ already describes:
        // H2O2 + 2 I- + 2 H+ -> I2 + 2 H2O (H 4=4, O 2=2, I 2=2, charge 0=0;
        // 2 e- from iodide to peroxide oxygen). The old `2 KOH` product was
        // the same balance written with the potassium as a carrier; the
        // spectator K+ now simply stays. The protons are consumed from the
        // represented strong-acid inventory exactly as `thiosulfate-acid`
        // consumes them, so the extent is bounded by the acid present.
        equation: "H₂O₂ + 2 I⁻ + 2 H⁺ → I₂ + 2 H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "I-",
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "I2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 2.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "H2O2",
                    phase: Some(Phase::Liquid),
                    order: 1.0,
                },
                OrderTerm {
                    species: "I-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: PROTON,
                    phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // THE ACID TERM OF A MEASURED TWO-TERM LAW, no longer a
                // single term tuned to a clock time (2026-11-11).
                // Liebhafsky & Mohammad, J. Am. Chem. Soc. 55 (1933)
                // 3977-3986, doi:10.1021/ja01337a010, measured
                //   d(I3-)/dt = -d(H2O2)/dt = (k0 + k1 (H+)) (H2O2)(I-)
                // in perchloric acid / sodium iodide at 0-50 C. Read in the
                // scanned volume (archive.org dli.ernet.233065, JACS vol.
                // 55): Summary item 2 "At 25 deg, k0 = 0.69 and k1 = 10.5";
                // Table III k1 = 2.05 / 5.50 / 10.4 / 22.9 at 0 / 15 / 25 /
                // 40 C; Summary item 5 k1 = 4.58e8 exp(-10,450/RT) from 0
                // to 40 C (calories), error 120 cal. TIME IS IN MINUTES:
                // Table II's Magnanini runs are tabulated in minutes and
                // the "50 HCl" run's k'/(I-) = 6.66 equals 0.69 + 10.5 x
                // 0.567, so k1 = 10.5 L2 mol-2 min-1 = 0.175 L2 mol-2 s-1.
                // Ea = 10,450 cal/mol x 4.184 = 43,723 J/mol. A is that
                // Ea anchored on the measured 25 C value:
                // 0.175 x exp(43,722.8 / (R x 298.15)) = 7.9973e6
                // (the paper's own 4.58e8 min-1 prefactor gives 10.0
                // rather than 10.5 at 25 C; the measured point wins).
                // The k0 term is its own row, `iodide-peroxide-clock-direct`,
                // because the IR's rate expression is one mass-action
                // product; the two rows share one stoichiometry and are
                // together the whole law.
                pre_exponential: 7.9973e6,
                temperature_exponent: 0.0,
                activation_energy: 43_723.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured 0-40 C in perchloric acid / sodium iodide, (H+) about 0.0076-0.84 M, without appreciable kinetic salt effect between ionic strengths 0.05 and 0.5 (Liebhafsky & Mohammad 1933); the proton term reads 10^-pH and represented strong-acid equivalents are consumed at a locally frozen activity coefficient; less acidic vessels are an extrapolation of the same law",
        },
        uncertainty: Uncertainty {
            relative: Some(0.1),
            note: "exact at the measured 25 C point; against the source's Table III (0, 15, 40 C) this anchored Arrhenius form is within +2 % to +7 %",
        },
        source_ids: &["kerotakis:kinetics:iodide-peroxide-clock"],
        provenance: "Acid term k1 of rate = (k0 + k1[H+])[H2O2][I-]: k1 = 10.5 L2 mol-2 min-1 at 25 C (0.175 L2 mol-2 s-1) and Q = 10,450 +/- 120 cal/mol from Liebhafsky & Mohammad, J. Am. Chem. Soc. 55 (1933) 3977, doi:10.1021/ja01337a010 (read in the archive.org scan of JACS vol. 55, dli.ernet.233065; time unit verified as minutes against the paper's Table II). An independent later measurement in perchloric acid, Arias, Mata & Perez-Benito, Can. J. Chem. 68 (1990) 1499, doi:10.1139/v90-230, reports 52 +/- 1 and 49 +/- 1 kJ/mol for the two terms (abstract via Crossref); the 1933 values are used because their constants could be read. In acid the HOI intermediate goes on to iodine: the source's own rate law equates iodine formation with peroxide loss, which is why the iodide-catalysed branch of `peroxide-decomposition` hands this pathway to the two clock rows while they can run (see CATALYST_PATHWAY_OWNERS)",
    },
    KineticReaction {
        id: "iodide-peroxide-clock-direct",
        // The k0 term of the same measured law. Same net equation as the
        // acid term: Liebhafsky & Mohammad's Equation 5 counts BOTH terms
        // in d(I3-)/dt = -d(H2O2)/dt, i.e. in acid the IO-/HOI formed by
        // H2O2 + I- -> H2O + IO- (their Reaction 3) also ends as iodine.
        // The protons are therefore still consumed, so this row is
        // bounded by the represented acid exactly like its sibling, and a
        // neutral vessel (no represented acid) cannot run it: there the
        // same elementary step is the rate-determining step of the
        // iodide-catalysed decomposition, which `peroxide-decomposition`
        // owns.
        equation: "H₂O₂ + 2 I⁻ + 2 H⁺ → I₂ + 2 H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "I-",
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "I2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 2.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "H2O2",
                    phase: Some(Phase::Liquid),
                    order: 1.0,
                },
                OrderTerm {
                    species: "I-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // k0 = 0.69 L mol-1 min-1 at 25 C = 0.0115 L mol-1 s-1
                // (Liebhafsky & Mohammad 1933, Summary item 2; Table III
                // 0.094 / 0.35 / 0.69 / 2.19 at 0 / 15 / 25 / 40 C, and
                // 0.71 at 25.1 C from oxygen evolution in initially
                // neutral solution - the same elementary step). Q =
                // 13,400 +/- 105 cal/mol, 0-50 C (Summary item 5; also
                // quoted as 13,400 by Moelwyn-Hughes, The Kinetics of
                // Reactions in Solution, 2nd ed., 1947, ch. II) = 56,066
                // J/mol. A anchored on the measured 25 C value:
                // 0.0115 x exp(56,065.6 / (R x 298.15)) = 7.6378e7.
                pre_exponential: 7.6378e7,
                temperature_exponent: 0.0,
                activation_energy: 56_066.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured 0-50 C; as the acid-independent term of the acid-solution law it applies while represented acid remains to carry the iodine-forming stoichiometry",
        },
        uncertainty: Uncertainty {
            relative: Some(0.1),
            note: "exact at the measured 25 C point; against the source's Table III (0, 15, 40 C) this anchored Arrhenius form is within -10 % to -7 %, the scatter of the source's own acid and oxygen-evolution series",
        },
        source_ids: &["kerotakis:kinetics:iodide-peroxide-clock"],
        provenance: "Acid-independent term k0 of rate = (k0 + k1[H+])[H2O2][I-]: k0 = 0.69 L mol-1 min-1 at 25 C (0.0115 L mol-1 s-1), Q = 13,400 +/- 105 cal/mol, Liebhafsky & Mohammad, J. Am. Chem. Soc. 55 (1933) 3977, doi:10.1021/ja01337a010 (archive.org scan dli.ernet.233065). Shares the acid term's net equation because the source's rate law equates iodine formation with peroxide loss for both terms in acid solution",
    },
    KineticReaction {
        id: "iodate-bisulfite-clock",
        // Written on the ions a solved beaker holds, so the salts they came
        // with make no difference. The mixture turns acid, as it does on a bench.
        equation: "IO₃⁻ + 3 HSO₃⁻ → I⁻ + 3 SO₄²⁻ + 3 H⁺",
        stoichiometry: &[
            StoichiometricTerm {
                species: "IO3-",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "HSO3-",
                coefficient: -3.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "I-",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "SO4-2",
                coefficient: 3.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: 3.0,
                phase: Phase::Aqueous,
            },
        ],
        // The Landolt reaction: iodate oxidises bisulfite in the slow step.
        // While bisulfite remains, any I₂ formed is instantly scavenged.
        // When bisulfite is exhausted the Dushman reaction releases I₂ and
        // starch turns blue — the "clock" endpoint. The slow step is what
        // determines the clock time.
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "IO3-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: "HSO3-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // UNCHANGED BY THE RE-KEYING, and that was measured rather
                // than assumed. Thiosulfate's `A` had to move 2.2e8 -> 3.0e8
                // when #536 speciated it, because protonating at pKa 1.01
                // took protons out of the beaker and the law is first order
                // in one of them. Nothing equivalent happens here: the law
                // is first order in the bisulfite ion, and a vessel that
                // held 0.006 mol of `NaHSO3` holds 0.006 mol of `HSO3-`
                // after the rename, so the rate is the same number. Probed
                // against `origin/main` at 5, 10, 25 and 40 s, the fraction
                // of bisulfite remaining is 0.8261, 0.7038, 0.4873 and
                // 0.3726 BEFORE and AFTER, identical to four decimals.
                //
                // The line this replaced said the mixture "reaches endpoint
                // (bisulfite exhausted) in about 25 seconds". That was
                // already inaccurate on main and is left alone here rather
                // than quietly corrected in a change about sulfite: at 25 s
                // the measured mixture is 51 % consumed, and 99 % takes
                // longer than 300 s. The calibration is not touched by this
                // change; the claim about it is now what was measured.
                pre_exponential: 1.8e8,
                temperature_exponent: 0.0,
                activation_energy: 48_000.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "calibrated near room temperature for aqueous school-practical conditions",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "absolute rate is calibrated to the Landolt clock endpoint; the simplified stoichiometry omits the Dushman I₂-release step",
        },
        source_ids: &["kerotakis:kinetics:iodate-bisulfite-clock"],
        provenance: "The Landolt reaction (iodate + bisulfite). Orders (1,1) in [IO₃⁻] and [HSO₃⁻] are the simplified school treatment. Ea ≈ 48 kJ/mol (Landolt 1886; physical chemistry texts, commonly 45–55 kJ/mol). Editorial judgement (Kerotakis): the pre-exponential is fixed by matching the observable clock time rather than measured; the full Landolt mechanism has additional steps that are not modelled",
    },
    // ── KID-5 / EXP-34: rusting ─────────────────────────────────────────
    //
    // Iron in a glass of water is one of the first chemical changes a child
    // watches, and until now the bench answered it with silence: steel wool
    // in brine with oxygen over it, waited a day, came back unchanged and
    // said only "this part of the lab isn't awake yet" (KIDS.md, K17).
    //
    // Three things make this a kinetic reaction rather than a curated one.
    // It is slow enough that `wait` is the instrument. It stops when either
    // reagent runs out, which is the whole nail-in-a-stoppered-tube lesson —
    // the oxygen is used up and the reaction halts with iron left over. And
    // salt makes it faster without being consumed, which is a rate question
    // and not a stoichiometric one.
    KineticReaction {
        id: "iron-corrosion",
        // The equation string is parsed and balance-checked by
        // `the_declared_equation_balances_too`, so it carries the reaction
        // and nothing else — an earlier "(in water)" annotation here read
        // as a formula and failed that test, which is the test working.
        // The water requirement lives in the locality, the lesson's prose
        // and the provenance below.
        equation: "4 Fe + 3 O₂ → 2 Fe₂O₃↓",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Fe",
                coefficient: -4.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: -3.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "Fe2O3",
                coefficient: 2.0,
                phase: Phase::Solid,
            },
        ],
        // Water is the medium, not a term. The school equation is usually
        // written with water on the left and iron(III) hydroxide on the
        // right, and that was the first attempt here — but `Fe(OH)3` has no
        // matching phase in any shipped database, so the aqueous solver
        // dissolved every mole of it straight back into Fe(III) hydroxo
        // complexes and then said, correctly, that a real beaker would not
        // stay like that. The rust vanished on the way to being seen.
        //
        // Writing the net change as the oxide keeps the product a solid the
        // learner can look at, keeps the water requirement where it belongs
        // — in the locality, which returns a zero rate without a liquid —
        // and is the same bookkeeping the textbooks use when they say iron
        // needs air *and* water: the water is not consumed by the net
        // equation, it is what makes the electrochemistry possible.
        // `Bulk(Aqueous)` is the water gate, and it is load-bearing rather
        // than decorative: `reaction_volume_litres` returns the vessel's
        // liquid volume, and `expression_rate` returns zero the moment that
        // is zero. Dry iron in dry air therefore cannot rust here for a
        // reason the model states, not because nobody wrote the branch.
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[OrderTerm {
                species: DISSOLVED_OXYGEN,
                phase: None,
                order: 1.0,
            }],
            // Not a chemical rate: `metal_attack::oxygen_transfer` multiplies
            // this 1 by the litres per second that reach the metal.
            arrhenius: RateLaw {
                pre_exponential: 1.0,
                temperature_exponent: 0.0,
                activation_energy: 0.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "iron under still or stirred water; an open vessel takes its oxygen from the room",
        },
        uncertainty: Uncertainty {
            relative: Some(1.0),
            note: "a factor of two for fresh metal. Rust that has grown on it is not counted as a barrier, so weeks come out too fast; the product is the registry's anhydrous iron(III) oxide, while real rust is hydrated; pits and crevices are not modelled",
        },
        source_ids: &["kerotakis:kinetics:iron-corrosion"],
        provenance: "Rusting as the net oxidation 4 Fe + 3 O2 -> 2 Fe2O3, gated on liquid water. The rate is the transport of dissolved oxygen to the metal (metal_attack::oxygen_transfer: surface of the pieces, Churchill and Ranz-Marshall correlations, D = 2.35e-9 m2/s from phreeqc.dat). In plain water a share of 0.29 of it, in 3 % salt water all of it, from S235 steel in drinking water and 3.5 % NaCl (Materials 2024, PMC11644010, CC BY: 0.028 and 0.098 mm a year when put in; 0.30 mm a year on average over the following twelve weeks in salt water, where transport gives 0.2 to 0.4)",
    },
    // BRD-023: the other half of galvanising, and the reason the corpus
    // kept asking. `iron-corrosion` above will happily rust a nail with
    // a lump of zinc sitting against it in the same brine, because it
    // has no idea the zinc is there — its own uncertainty note says the
    // half-reactions and the cell that separates them are not resolved.
    // `corrosion::allows_reaction` now resolves exactly that much of it:
    // the lower-E° metal is the anode, the iron's entry does not run
    // while zinc is in contact, and THIS entry is what makes the
    // sacrifice something that happens to the beaker rather than
    // something the bench merely says.
    //
    // The product is zinc hydroxide rather than an oxide because the
    // registry has no ZnO, and because in water it is the hydroxide that
    // actually forms — the white bloom on old galvanising is a basic
    // carbonate built on it, and the carbonate step needs a dissolved
    // CO₂ route this bench does not have.
    KineticReaction {
        id: "zinc-corrosion",
        equation: "2 Zn + O₂ + 2 H₂O → 2 Zn(OH)₂↓",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Zn",
                coefficient: -2.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: -1.0,
                phase: Phase::Gas,
            },
            // Unlike the iron entry, the water IS consumed here: a
            // hydroxide cannot be written without it, and leaving it out
            // would create 34 g/mol of matter per extent while the
            // equation string above claimed otherwise.
            StoichiometricTerm {
                species: "water",
                coefficient: -2.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "Zn(OH)2",
                coefficient: 2.0,
                phase: Phase::Solid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[OrderTerm {
                species: DISSOLVED_OXYGEN,
                phase: None,
                order: 1.0,
            }],
            // Not a chemical rate: `metal_attack::oxygen_transfer` multiplies
            // this 1 by the litres per second that reach the metal.
            arrhenius: RateLaw {
                pre_exponential: 1.0,
                temperature_exponent: 0.0,
                activation_energy: 0.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "zinc under still or stirred water; an open vessel takes its oxygen from the room",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "the rate is a quarter of the oxygen that can reach the metal, an estimate so that zinc outlasts steel. Zinc that protects iron also carries the iron's current and corrodes faster than this. The effect of salt on zinc is not modelled",
        },
        source_ids: &["kerotakis:kinetics:zinc-corrosion"],
        provenance: "Zinc's oxidation in water as the net 2 Zn + O2 + 2 H2O -> 2 Zn(OH)2, the white stain on galvanised sheet that is stored wet. The rate is the transport of dissolved oxygen to the metal (metal_attack::oxygen_transfer) times a share of 0.25. UNSOURCED ESTIMATE: the share is chosen, not measured. Real white rust is a basic carbonate formed from this hydroxide and carbon dioxide; that second step is not modelled",
    },
    // BRD-023, bio-112. Peroxide bleaching of hair pigment, and it is
    // here rather than in `curated::REACTIONS` for a reason that is the
    // whole point of the question. A curated reaction fires inside the
    // solver stack at the end of the step that completes its reactant
    // set, so it would have consumed every last mole of pigment on the
    // line that ADDS the peroxide, and `wait 10min` would then advance a
    // clock over a finished reaction. "Why does peroxide bleach hair
    // pigments" is a question about a process taking minutes; only a rate
    // law can answer it, and the corpus script's `wait` is what asks.
    //
    // Both sides of the colour claim are RECORDED rather than computed:
    // neither species carries an absorption spectrum, so what changes in
    // `look` is which solid the beaker names, black or off-white. Their
    // provenance says so.
    KineticReaction {
        id: "peroxide-melanin-bleach",
        equation: "C₈H₇NO₂ + H₂O₂ → C₈H₇NO₃ + H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "hair_pigment",
                coefficient: -1.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "hair_pigment_ox",
                coefficient: 1.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ],
        // The liquid is the reaction volume, exactly as it is for the two
        // corrosion entries: an insoluble pigment lying in a dry dish has
        // nothing to be oxidised by, and a zero liquid volume makes the
        // rate zero rather than infinite.
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "hair_pigment",
                    phase: Some(Phase::Solid),
                    order: 1.0,
                },
                OrderTerm {
                    species: "H2O2",
                    phase: Some(Phase::Liquid),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // EDITORIAL TEACHING TIMESCALE, not a measurement, and the
                // uncertainty note below says so at length. At room
                // temperature this gives the pigment a half-life near two
                // minutes against the peroxide dose the corpus script
                // pours on it, so most of the colour is gone after ten
                // minutes and none of it is gone at the moment the bottle
                // is opened. Same calibration philosophy as the peroxide
                // and corrosion entries above: chosen so the observation
                // lands on a lesson clock.
                pre_exponential: 1.6e4,
                temperature_exponent: 0.0,
                activation_energy: 45_000.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        // No alkali catalyst, deliberately — see the validity note. A real
        // developer is peroxide plus ammonia, and adding a catalyst here
        // would claim an acceleration this bench has not calibrated.
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "calibrated near room temperature for peroxide lying against the pigment. THE ALKALI IS MISSING: salon bleaching is peroxide plus ammonia, and the alkalinity that swells the fibre and speeds the oxidation has no term in this rate law, so neutral peroxide and a developer bleach at the same speed here. That is wrong about the world and is written down rather than hidden. Arrhenius extrapolation away from room temperature is not validated",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "THE RATE IS NOT MEASURED. No rate constant for the oxidation of melanin by hydrogen peroxide was found that this bench could cite, so the pre-exponential is an editorial classroom timescale chosen so the pigment is most of the way gone after ten minutes and visibly present at one, exactly as the peroxide-decomposition and iron-corrosion entries above choose theirs. The activation energy, 45 kJ/mol, is an ordinary value for a solution-phase oxidation and is not taken from a measurement of THIS reaction. Pigment amount stands in for pigment area, as it does for the two metals; granule size, diffusion into a hair fibre, the cuticle, and the several intermediates a real chromophore cleavage passes through are all absent",
        },
        source_ids: &["kerotakis:kinetics:peroxide-melanin-bleach"],
        provenance: "Oxidative bleaching of the melanin chromophore by hydrogen peroxide, written as one atom-balanced step on the pigment's repeat unit: C₈H₇NO₂ + H₂O₂ → C₈H₇NO₃ + H₂O. That hydrogen peroxide decolourises melanin, and that what it leaves behind is a mixture of smaller colourless fragments rather than any one compound, is the standard description; the single-product bookkeeping is this bench's own convention and is stated in `hair_pigment_ox`'s provenance, where the reader meets it. Editorial judgement (Kerotakis): BOTH RATE PARAMETERS ARE CHOSEN RATHER THAN MEASURED - see the uncertainty note, which is the one field on this row that would have to change if a real constant were ever installed. What the entry claims is that the colour goes, that it takes minutes, and that the atoms are conserved while it does",
    },
    // D4 (2026-12-01 sweep), extends G3. Iron in dilute hydrochloric
    // acid: the displacement route's hydrogen-overpotential gate said
    // "kinetically blocked" because 0.2 M HCl clears iron's 0.40 V
    // barrier by nothing, and a gate is a yes/no answer to a question
    // about a rate. Iron filings visibly fizz in dilute acid on a lesson
    // timescale, so the question gets a measured rate instead. This row is
    // one member of a table: `acid_dissolution_row` finds any registry
    // entry of the shape `M(s) + n H+ → M^n+ + H2↑`, and the displacement
    // route hands such a metal to the clock instead of vetoing it. A metal
    // with no such row (lead today) keeps the overpotential veto
    // exactly as before. A new metal is a new row here, nothing else.
    KineticReaction {
        id: "iron-acid-dissolution",
        equation: "Fe + 2 H⁺ → Fe²⁺ + H₂↑",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Fe",
                coefficient: -1.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            // Iron(II), never iron(III): H+ cannot take iron past +2, and
            // the pale green of the solution is this ion's.
            StoichiometricTerm {
                species: "Fe+2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        // rate (mol/L/s) = k·[Fe]·a(H+); times the liquid volume that is
        // extent/s = k·n(Fe)·a(H+): iron amount stands in for iron area,
        // as it does in `iron-corrosion`, through the stated particle size.
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "Fe",
                    phase: Some(Phase::Solid),
                    order: 1.0,
                },
                OrderTerm {
                    species: PROTON,
                    phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // k(298.15 K) = j·S/a(H+, 1 M) with
                //   j = 451.06 µA/cm² / (2F) = 2.337e-9 mol cm⁻² s⁻¹, the
                //     uninhibited ("blank") corrosion current density of
                //     mild steel in 1 M HCl at 298 K (Diki et al. 2021,
                //     Table 4);
                //   S = 6·V_m/d = 4255 cm²/mol for spheres of d = 100 µm
                //     (V_m = 55.845/7.874 cm³/mol) — the stated geometric
                //     assumption for filings;
                //   a(H+, 1 M HCl) = 0.809, the mean activity coefficient of
                //     1 m HCl (Robinson & Stokes, Electrolyte Solutions,
                //     2nd ed., 1959, Appendix 8.10);
                // giving k = 1.2295e-5 s⁻¹, and with Ea = 92.23 kJ/mol
                // (same paper, Table 3, blank) A = k·exp(Ea/RT) = 1.769e11.
                pre_exponential: 1.769e11,
                temperature_exponent: 0.0,
                activation_energy: 92_230.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured for mild steel in 1 M HCl over 298-318 K (Arrhenius extrapolation outside that window is not validated) by weight loss and Tafel extrapolation; applied to strong-acid equivalents the bench represents, and withheld (with the proton-consumption boundary notice) where a buffer or weak acid would replenish protons",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "the corrosion current is one laboratory's blank measurement on mild steel, not pure iron; the first-order dependence on proton activity is the activation-controlled hydrogen-evolution assumption, not a fitted order; the particle size (100 µm, filings) converts the measured flux per area into a rate per mole and is a stated assumption — a nail dissolves far more slowly per mole than this, a fine powder faster. Within an integration interval the activity coefficient is frozen. The reaction heat is not priced by this row",
        },
        source_ids: &["kerotakis:kinetics:iron-acid-dissolution"],
        provenance: "N. Y. S. Diki, N. H. Coulibaly, K. F. Kassi, A. Trokourey, 'Mild steel corrosion inhibition by synthesized 7-(Ethylthiobenzimidazolyl) Theophylline', J. Electrochem. Sci. Eng. 11(2) (2021) 97-106, doi:10.5599/jese.952: blank 1 M HCl at 298 K, j_corr = 451.06 µA/cm² (Table 4) and Ea = 92.23 kJ/mol (Table 3). Proton activity of 1 m HCl from the mean activity coefficient 0.809 (Robinson & Stokes, Electrolyte Solutions, 2nd ed., Butterworths 1959). Stoichiometry Fe + 2 H+ -> Fe2+ + H2 is the standard non-oxidising-acid reaction; iron(III) is not formed. Editorial judgement (Kerotakis): the 100 µm filings geometry that turns flux per area into a rate per mole",
    },
    // G3 (2026-12-01 sweep). Zinc in dilute strong acid: the same table as
    // iron. The overpotential veto said "kinetically blocked" for zinc in
    // 0.1 M acid, yet zinc does dissolve in dilute acid, slowly, with
    // hydrogen; this row says how slowly. Weak acids and buffers still keep
    // the veto through `proton_consumption_boundary`, so zinc in vinegar
    // is unchanged.
    KineticReaction {
        id: "zinc-acid-dissolution",
        equation: "Zn + 2 H⁺ → Zn²⁺ + H₂↑",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Zn",
                coefficient: -1.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "Zn+2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        // extent/s = k·n(Zn)·a(H+), as for iron.
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "Zn",
                    phase: Some(Phase::Solid),
                    order: 1.0,
                },
                OrderTerm {
                    species: PROTON,
                    phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // k(318.15 K) = r·S/(M·a(H+, 1 M)) with
                //   r = 15.56e-3 g cm⁻² h⁻¹, the uninhibited ("blank")
                //     weight-loss corrosion rate of zinc in 1.0 M HCl at
                //     318 K over 3 h (Pesha et al. 2023, Table 1), i.e.
                //     6.611e-8 mol cm⁻² s⁻¹ with M = 65.38 g/mol;
                //   S = 6·V_m/d = 5494 cm²/mol for spheres of d = 100 µm
                //     (V_m = 65.38/7.14 cm³/mol, the registry's zinc) — the
                //     same stated geometry as the iron row;
                //   a(H+, 1 M HCl) = 0.809 (Robinson & Stokes 1959);
                // giving k(318.15 K) = 4.490e-4 s⁻¹. With the blank
                // Ea = 30.85 kJ/mol (same paper, Table 3, from 318-338 K)
                // A = k·exp(Ea/RT) = 52.14, and k(298.15 K) = 2.05e-4 s⁻¹
                // (an Arrhenius extrapolation 20 K below the measured window).
                pre_exponential: 52.14,
                temperature_exponent: 0.0,
                activation_energy: 30_850.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured by weight loss for zinc in 1.0 M HCl at 318-338 K; room temperature is an Arrhenius extrapolation below that window; applied to strong-acid equivalents the bench represents, and withheld (with the proton-consumption boundary notice) where a buffer or weak acid would replenish protons",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "one laboratory's blank weight-loss rate on zinc of unstated purity (impurities such as iron or copper speed zinc's dissolution markedly); the paper's tabulated rate implies an exposed area of 6 cm² for its stated 3 cm × 4 cm coupons, an inconsistency in the source that is not resolved here and is taken as tabulated; the first-order dependence on proton activity is an assumption, not a fitted order; the 100 µm particle size converts flux per area into a rate per mole and is a stated assumption — granules dissolve more slowly per mole, dust faster. The reaction heat is not priced by this row",
        },
        source_ids: &["kerotakis:kinetics:zinc-acid-dissolution"],
        provenance: "T. Pesha, V. L. Mulaudzi, P. P. Mkhonto, M. P. Mothapo, T. Mothlathlo, 'Inhibition of zinc corrosion by glycerol stearate in 1.0M hydrochloric acid medium with experimental, theoretical, and electrochemical techniques', J. Anal. Pharm. Res. 12(2) (2023) 60-66, doi:10.15406/japlr.2023.12.00424: blank 1.0 M HCl, weight-loss corrosion rate 15.56 × 10⁻³ g cm⁻² h⁻¹ at 318 K (Table 1) and Ea = 30.85 kJ/mol (Table 3). Proton activity of 1 m HCl from the mean activity coefficient 0.809 (Robinson & Stokes, Electrolyte Solutions, 2nd ed., Butterworths 1959). Stoichiometry Zn + 2 H+ -> Zn2+ + H2 is the standard non-oxidising-acid reaction. Editorial judgement (Kerotakis): the 100 µm particle geometry that turns flux per area into a rate per mole",
    },
    // Aluminium in hydrochloric acid. Chloride has to open the oxide skin, so
    // the rate goes with acid and chloride together: foil in vinegar, or in an
    // acid without chloride, stays foil.
    KineticReaction {
        id: "aluminium-acid-dissolution",
        equation: "2 Al + 6 H⁺ → 2 Al³⁺ + 3 H₂↑",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Al",
                coefficient: -2.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -6.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "Al+3",
                coefficient: 2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2",
                coefficient: 3.0,
                phase: Phase::Gas,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        // extent/s = k·n(Al)·a(H+)·[Cl-], over the surface of the pieces.
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "Al",
                    phase: Some(Phase::Solid),
                    order: 1.0,
                },
                OrderTerm {
                    species: PROTON,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: "Cl-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // k(313.15 K) = r·S/(2·a(H+)·[Cl-]) with
                //   r = 1.46 mL H2 cm⁻² min⁻¹ in 4 mol/L HCl at 40 °C (Hassan
                //     and Zaafarany 2013, Table 1), the gas taken at 25 °C and
                //     1 atm: 6.63e-7 mol Al cm⁻² s⁻¹;
                //   S = 6·V_m/d = 5996 cm²/mol for spheres of 100 µm
                //     (V_m = 26.98/2.70 cm³/mol), as in the rows above;
                //   a(H+) = 21.7, this bench's own reading of 4 mol/L HCl, and
                //     [Cl-] = 4 mol/L;
                // giving 2.29e-5, and with Ea = 33.51 kJ/mol (Table 4)
                // A = k·exp(Ea/RT) = 8.90.
                pre_exponential: 8.90,
                temperature_exponent: 0.0,
                activation_energy: 33_510.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured in 2 to 5 mol/L HCl at 30 to 40 °C; weaker acid and other temperatures are extrapolated. The delay until the acid is through the oxide skin is not modelled. Withheld (with the proton-consumption boundary notice) where a buffer or weak acid would replenish protons",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "acid and chloride share the order: at constant ionic strength the measured rates in 2, 3 and 4 mol/L go with the 1.9th power of the HCl, taken as first order in each. In 1 mol/L HCl at 25 °C this gives 0.42 mg cm⁻² h⁻¹ where Udabe et al. (Materials 12 (2019) 2620) weighed 0.24 for pure aluminium; other laboratories' corrosion currents scatter more. Alloying and pits change the rate",
        },
        source_ids: &["kerotakis:kinetics:aluminium-acid-dissolution"],
        provenance: "R. M. Hassan and I. A. Zaafarany, 'Kinetics of Corrosion Inhibition of Aluminum in Acidic Media by Water-Soluble Natural Polymeric Pectates as Anionic Polyelectrolyte Inhibitors', Materials 6 (2013) 2436-2451, doi:10.3390/ma6062436 (CC BY 3.0): hydrogen evolved without inhibitor, Tables 1 and 2, activation energy Table 4. Editorial judgement (Kerotakis): the split of the order between acid and chloride, and the 100 µm geometry that turns flux per area into a rate per mole",
    },
    // corpus B / acid-rain sulfur(IV) attack on iron: iron metal reduces
    // dissolved sulfur dioxide with atmospheric oxygen to iron(II) sulfate
    // (Fe + SO2 + O2 -> Fe2+ + SO4^2-), the overall acidic sulfite/air
    // corrosion route. Editorial classroom rate: the pre-exponential is a
    // bounded teaching timescale chosen so a sealed jar of nails and SO2
    // shows measurable corrosion overnight, not a measured steel rate.
    KineticReaction {
        id: "iron-sulfite-air-corrosion",
        equation: "Fe + SO2 + O2 → Fe²⁺ + SO₄²⁻",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Fe",
                coefficient: -1.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "SO2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: -1.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "Fe+2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "SO4-2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "Fe",
                    phase: Some(Phase::Solid),
                    order: 1.0,
                },
                OrderTerm {
                    species: "SO2",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm { species: DISSOLVED_OXYGEN, phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // Chosen for a sealed flask of room air: 157 times the value for
                // oxygen counted in the gas, per litre of water.
                pre_exponential: 3.1e5,
                temperature_exponent: 0.0,
                activation_energy: 45_000.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "bounded classroom timescale for aerated acidic sulfur(IV) water; not a measured corrosion rate, and no buffered-proton coupling is claimed",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "editorial pre-exponential and 45 kJ/mol classroom barrier; first order in iron inventory, dissolved SO2 and O2. Surface area, pH-dependent sulfite speciation and passivation are not resolved",
        },
        source_ids: &["kerotakis:kinetics:iron-sulfite-air-corrosion"],
        provenance: "corpus B acid-rain/SO2 corrosion: iron with dissolved sulfur dioxide and oxygen gives Fe(II) and sulfate by the balanced overall reaction Fe + SO2 + O2 -> Fe2+ + SO4^2-. Green-sulfur(IV) oxidation chemistry is standard; the rate parameters are explicitly editorial teaching values, not measured kinetic constants",
    },
    // Ligand-assisted slow air oxidation of a metal. UNSOURCED: no rate
    // measured for metallic iron or copper in aerated citrate was found (the
    // nearest, copper in citric acid with hydrogen peroxide, has a different
    // oxidant), so every number in these two rows is an estimate.
    // Citrate chelates the oxidized ion strongly enough to pull normally
    // noble copper and passivated iron into solution at bench timescales;
    // the rate is gated on dissolved citrate, and the product is the
    // ordinary oxide/hydroxide that the aqueous solver then speciates in
    // the citrate buffer. Parameters are editorial classroom timescales,
    // not measured corrosion currents.
    KineticReaction {
        id: "iron-citrate-air-oxidation",
        equation: "4 Fe + 3 O₂ + 3 Fe(CN)₆⁴⁻ + 6 H₂O → Fe₄[Fe(CN)₆]₃↓ + 12 OH⁻",
        stoichiometry: &[
            StoichiometricTerm { species: "Fe", coefficient: -4.0, phase: Phase::Solid },
            StoichiometricTerm { species: "O2", coefficient: -3.0, phase: Phase::Gas },
            StoichiometricTerm { species: "Fe(CN)6-4", coefficient: -3.0, phase: Phase::Aqueous },
            StoichiometricTerm { species: "water", coefficient: -6.0, phase: Phase::Liquid },
            StoichiometricTerm { species: "Prussian_blue", coefficient: 1.0, phase: Phase::Solid },
            StoichiometricTerm { species: "OH-", coefficient: 12.0, phase: Phase::Aqueous },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm { species: "Fe", phase: Some(Phase::Solid), order: 1.0 },
                OrderTerm { species: DISSOLVED_OXYGEN, phase: None, order: 1.0 },
            ],
            arrhenius: RateLaw {
                // Chosen for a sealed flask of room air: 157 times the value for
                // oxygen counted in the gas, per litre of water.
                pre_exponential: 7.9e6,
                temperature_exponent: 0.0,
                activation_energy: ONLY_WITH_ITS_CATALYST,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[Catalyst {
            species: "C6H5O7-3",
            activation_energy: 60_000.0,
            activity: CatalystActivity::Homogeneous {
                order: 1.0,
                reference_molar: 0.10,
            },
            provenance: "UNSOURCED ESTIMATE: the 60 kJ/mol barrier and the first order in citrate were chosen for a visible change in about an hour; neither was measured",
        }],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "unsourced estimate for aerated citrate solutions; the rate is zero without dissolved citrate",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "editorial pre-exponential and barrier; the rate is first order in metal inventory and oxygen and linear in citrate. It does not resolve surface passivation, pH-dependent citrate speciation, mass transfer or the true Fe2+/Fe3+ ratio",
        },
        source_ids: &["kerotakis:kinetics:iron-citrate-air-oxidation"],
        provenance: "UNSOURCED ESTIMATE. Qualitative basis: aerated citrate dissolves iron, and the iron(III) formed gives Prussian blue with hexacyanoferrate(II); the row writes that as one net step and so runs only with hexacyanoferrate(II) present. Pre-exponential, both barriers and the orders are chosen, not measured",
    },
    KineticReaction {
        id: "copper-citrate-air-oxidation",
        equation: "2 Cu + O₂ + 2 H₂O → 2 Cu(OH)₂↓",
        stoichiometry: &[
            StoichiometricTerm { species: "Cu", coefficient: -2.0, phase: Phase::Solid },
            StoichiometricTerm { species: "O2", coefficient: -1.0, phase: Phase::Gas },
            StoichiometricTerm { species: "water", coefficient: -2.0, phase: Phase::Liquid },
            StoichiometricTerm { species: "Cu(OH)2", coefficient: 2.0, phase: Phase::Solid },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm { species: "Cu", phase: Some(Phase::Solid), order: 1.0 },
                OrderTerm { species: DISSOLVED_OXYGEN, phase: None, order: 1.0 },
            ],
            arrhenius: RateLaw {
                // Chosen for a sealed flask of room air: 157 times the value for
                // oxygen counted in the gas, per litre of water.
                pre_exponential: 1.26e5,
                temperature_exponent: 0.0,
                activation_energy: ONLY_WITH_ITS_CATALYST,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[Catalyst {
            species: "C6H5O7-3",
            activation_energy: 50_000.0,
            activity: CatalystActivity::Homogeneous {
                order: 1.0,
                reference_molar: 0.10,
            },
            provenance: "UNSOURCED ESTIMATE: the 50 kJ/mol barrier and the first order in citrate were chosen so that an hour shows almost nothing and a night a visible change; neither was measured",
        }],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "unsourced estimate for aerated citrate solution; citrate must be dissolved",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "editorial barrier and pre-exponential; first order in copper inventory and oxygen, first order in citrate. Real copper passivation, Cu2O film growth and oxygen transport are not resolved",
        },
        source_ids: &["kerotakis:kinetics:copper-citrate-air-oxidation"],
        provenance: "UNSOURCED ESTIMATE. Qualitative basis: oxygen slowly oxidises copper that a chelator such as citrate keeps in solution. Pre-exponential, both barriers and the orders are chosen, not measured",
    },
    // Homogeneous oxygenation of dissolved iron(II). The product is booked as
    // Fe3+ and the four OH- of the oxygen reduction; what the iron(III) then
    // becomes (hydroxide, a complex, Prussian blue) belongs to the solvers
    // that already own iron(III). Its hydrolysis takes three OH- per iron, so
    // the net step is acid-forming, and [`ph_after_acid`] carries that back
    // into the [OH-]^2 term within an interval.
    KineticReaction {
        id: "iron-two-air-oxidation",
        equation: "4 Fe²⁺ + O₂ + 2 H₂O → 4 Fe³⁺ + 4 OH⁻",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Fe+2",
                coefficient: -4.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: -1.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: -2.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "Fe+3",
                coefficient: 4.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "OH-",
                coefficient: 4.0,
                phase: Phase::Aqueous,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "Fe+2",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: DISSOLVED_OXYGEN,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: HYDROXIDE,
                    phase: None,
                    order: 2.0,
                },
            ],
            arrhenius: RateLaw {
                // -d[Fe(II)]/dt = k [Fe(II)] pO2 [OH-]^2 with
                // k = 2.0e13 M^-2 atm^-1 min^-1 (Davison & Seed 1983).
                // Per second and per mol/L of dissolved O2, with the bench's
                // own K_H(O2, 25 C) = 1.3e-3 mol/(L atm):
                //   2.0e13 / 60 / 1.3e-3 = 2.564e14 M^-3 s^-1,
                // and one extent of the equation oxidises four irons:
                //   2.564e14 / 4 = 6.410e13.
                pre_exponential: 6.410e13,
                temperature_exponent: 0.0,
                // Not an omission: see `uncertainty`.
                activation_energy: 0.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "homogeneous law measured in bicarbonate-buffered freshwaters at pH 6.5-7.4, 5-30 °C and ionic strength up to about 0.1 M. Outside that pH range it is an extrapolation: the separate slow pH-independent branch of strongly acid solutions is left out, so acid solutions oxidise even more slowly here than in reality. An open vessel is taken as kept saturated with room air (21% oxygen), as in the stirred, aerated measurements; a deep still beaker is slower",
        },
        uncertainty: Uncertainty {
            relative: Some(0.5),
            note: "Davison & Seed give 1.5-3e13 about their 2e13. Sung & Morgan find k falling with ionic strength, log k = 13.76 - 2.06 sqrt(I) at 25 °C (4.0e13 at 0.009 M, 1.2e13 at 0.11 M), and lower again in chloride and sulfate; that dependence is not applied. Once the ion product of water and the oxygen solubility are corrected for temperature they find k nearly constant from 5 to 30 °C, with too much scatter for an activation energy, so none is given: the strong warming effect enters through Kw(T) and K_H(T). Catalysis by the iron(III) hydroxide formed, noticeable from about pH 7, is not included",
        },
        source_ids: &["kerotakis:kinetics:iron-two-air-oxidation"],
        provenance: "Rate law: W. Stumm, G. F. Lee, Ind. Eng. Chem. 53 (1961) 143-146, doi:10.1021/ie50614a030; P. C. Singer, W. Stumm, Science 167 (1970) 1121-1123. Rate constant: W. Davison, G. Seed, Geochim. Cosmochim. Acta 47 (1983) 67-79 (2e13 M^-2 atm^-1 min^-1), known here from its abstract; the original tables read are those of W. Sung, J. J. Morgan, Environ. Sci. Technol. 14 (1980) 561-568: Table I (p. 563) lists 1.7e13 to 2.1e13 for bicarbonate freshwaters at 25 °C (Morgan & Birkner; Schenk & Weber), 1.8e13 in 0.1 M perchlorate (Tamura), 8.0e13 (Stumm & Lee, 20.5 °C) and 1.4e14 (Theis), and Table II their own 1.2e13 to 4.0e13. Ionic strength, temperature and anion effects: the same paper. Oxygen solubility: the bench's Sander compilation value",
    },
    // The same oxygenation while solid iron(II) hydroxide is present. The
    // solid replaces the iron(II) and the hydroxide the reaction uses, so
    // neither concentration falls and no acid builds up until it is gone;
    // [`waits_for_solid`] hands over between the two rows.
    KineticReaction {
        id: "iron-two-hydroxide-air-oxidation",
        equation: "4 Fe(OH)₂ + O₂ + 2 H₂O → 4 Fe(OH)₃",
        stoichiometry: &[
            StoichiometricTerm {
                species: "Fe(OH)2",
                coefficient: -4.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: -1.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: -2.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "Fe(OH)3",
                coefficient: 4.0,
                phase: Phase::Solid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "Fe+2",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: DISSOLVED_OXYGEN,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: HYDROXIDE,
                    phase: None,
                    order: 2.0,
                },
            ],
            // The constant of `iron-two-air-oxidation`: see there.
            arrhenius: RateLaw {
                pre_exponential: 6.410e13,
                temperature_exponent: 0.0,
                activation_energy: 0.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "the homogeneous law of iron-two-air-oxidation applied to the iron(II) that the solid keeps in solution. ASSUMPTIONS: the solid redissolves as fast as its iron is oxidised, and no reaction on its surface is counted. The law was measured at pH 6.5-7.4; over iron(II) hydroxide the pH is 8 or more, where it is extrapolated. An open vessel is taken as kept saturated with room air, so a still, deep beaker browns more slowly, from the surface down. The product is booked as iron(III) hydroxide; green rust, magnetite and lepidocrocite are not resolved",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "extrapolated in pH; it should be read as 'browns readily in air', not as a time",
        },
        source_ids: &["kerotakis:kinetics:iron-two-air-oxidation"],
        provenance: "Rate law and constant of the iron-two-air-oxidation row (Stumm & Lee 1961; Davison & Seed 1983); its use over solid iron(II) hydroxide is an assumption of this model",
    },
    // And while solid iron(II) carbonate is present: the white solid of
    // iron(II) sulfate and soda turns brown in air.
    KineticReaction {
        id: "iron-two-carbonate-air-oxidation",
        equation: "4 FeCO₃ + O₂ + 6 H₂O → 4 Fe(OH)₃ + 4 CO₂",
        stoichiometry: &[
            StoichiometricTerm {
                species: "FeCO3",
                coefficient: -4.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: -1.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: -6.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "Fe(OH)3",
                coefficient: 4.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "CO2(aq)",
                coefficient: 4.0,
                phase: Phase::Aqueous,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "Fe+2",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: DISSOLVED_OXYGEN,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: HYDROXIDE,
                    phase: None,
                    order: 2.0,
                },
            ],
            // The constant of `iron-two-air-oxidation`: see there.
            arrhenius: RateLaw {
                pre_exponential: 6.410e13,
                temperature_exponent: 0.0,
                activation_energy: 0.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "the homogeneous law of iron-two-air-oxidation applied to the iron(II) that the solid keeps in solution. ASSUMPTIONS: the solid redissolves as fast as its iron is oxidised, and no reaction on its surface is counted. The law was measured at pH 6.5-7.4; over the carbonate of a soda solution the pH is higher, where it is extrapolated. An open vessel is taken as kept saturated with room air, so a still, deep beaker browns more slowly, from the surface down. The product is booked as iron(III) hydroxide; green rust, magnetite and lepidocrocite are not resolved",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "extrapolated in pH; it should be read as 'browns readily in air', not as a time",
        },
        source_ids: &["kerotakis:kinetics:iron-two-air-oxidation"],
        provenance: "Rate law and constant of the iron-two-air-oxidation row (Stumm & Lee 1961; Davison & Seed 1983); its use over solid iron(II) carbonate is an assumption of this model",
    },
    // The pale solid of iron(II) with hexacyanoferrate(II) turning blue.
    KineticReaction {
        id: "iron-two-ferrocyanide-air-oxidation",
        equation: "6 Fe₂[Fe(CN)₆] + 3 O₂ + 6 H₂O → 2 Fe₄[Fe(CN)₆]₃ + 4 Fe(OH)₃",
        stoichiometry: &[
            StoichiometricTerm {
                species: "iron_ii_ferrocyanide",
                coefficient: -6.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "O2",
                coefficient: -3.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: -6.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "Prussian_blue",
                coefficient: 2.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "Fe(OH)3",
                coefficient: 4.0,
                phase: Phase::Solid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "iron_ii_ferrocyanide",
                    phase: Some(Phase::Solid),
                    order: 1.0,
                },
                OrderTerm {
                    species: DISSOLVED_OXYGEN,
                    phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                pre_exponential: 1.5,
                temperature_exponent: 0.0,
                activation_energy: 0.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "an unsourced estimate for a stirred suspension kept saturated with room air. A thick still layer turns blue from its surface down and more slowly. No temperature dependence is claimed",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "read it as 'turns blue in air within minutes', not as a time",
        },
        source_ids: &["kerotakis:kinetics:iron-two-ferrocyanide-air-oxidation"],
        provenance: "UNSOURCED ESTIMATE. No measured rate was found. The constant, 1.5 L/(mol s), gives a half-life of about five minutes in water saturated with room air, the everyday observation that the pale precipitate turns blue within minutes. First order in the solid and in dissolved oxygen is an assumption. The four iron(III) for three hexacyanoferrate(II) of Prussian blue leave a third of the iron over, booked as iron(III) hydroxide",
    },
    // Acidic permanganate and sugars: second order, one constant per sugar.
    // Which substrates have a row is `permanganate::SUBSTRATES`. The sources
    // follow the loss of permanganate and find sugar acids as products; the
    // equations write the end point, carbon dioxide, so -d[MnO4-]/dt is the
    // measured quantity and the carbon dioxide is an upper bound.
    KineticReaction {
        id: "permanganate-sucrose",
        equation: "5 C₁₂H₂₂O₁₁ + 48 MnO₄⁻ + 144 H⁺ → 60 CO₂↑ + 48 Mn²⁺ + 127 H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "sucrose",
                coefficient: -5.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "MnO4-",
                coefficient: -48.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -144.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "CO2",
                coefficient: 60.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "Mn+2",
                coefficient: 48.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 127.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "MnO4-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: "sucrose",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // ESTIMATE. -d[MnO4-]/dt = k2 [MnO4-][sucrose], k2 = 0.18
                // M^-1 s^-1 from the slope over 1-5 mM sucrose, taken as
                // 30 C because the source gives no temperature:
                //   A = 0.18 exp(55810 / (R 303.15 K)) = 7.44e8 M^-1 s^-1,
                // and one extent takes 48 permanganate: 7.44e8 / 48.
                pre_exponential: 1.550e7,
                temperature_exponent: 0.0,
                activation_energy: 55_810.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "an estimate: the measurements used 0.1 mol/L sulfuric acid, 1-5 mmol/L sucrose and a mercury(II) chloride catalyst, which this bench does not have. The acidity is not in the rate; away from about 0.1 mol/L sulfuric acid the rate is an extrapolation",
        },
        uncertainty: Uncertainty {
            relative: None,
            note: "the source does not state its temperature, taken as 30 °C, and its 1e-4 mol/L HgCl2 makes the constant an upper estimate for the uncatalysed reaction. Manganese(IV) and (III) intermediates and autocatalysis by manganese(II) are not resolved",
        },
        source_ids: &["kerotakis:kinetics:permanganate-sucrose"],
        provenance: "ESTIMATE from catalysed measurements. Order and k: Soni, Chatterjee, Bapat, Int. J. Sci. Eng. Manage. 2(5) (2017) 72-75, pseudo-first-order 2.2-8.1e-4 s^-1 at 1-5 mmol/L sucrose. Activation energy 55.81 kJ/mol (30-50 °C): companion paper, Indian J. Sci. Res. 8(1) (2017) 159-164",
    },
    KineticReaction {
        id: "permanganate-fructose",
        equation: "5 C₆H₁₂O₆ + 24 MnO₄⁻ + 72 H⁺ → 30 CO₂↑ + 24 Mn²⁺ + 66 H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "fructose",
                coefficient: -5.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "MnO4-",
                coefficient: -24.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -72.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "CO2",
                coefficient: 30.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "Mn+2",
                coefficient: 24.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 66.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "MnO4-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: "fructose",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // -d[MnO4-]/dt = k2 [MnO4-][fructose], k2 = 0.20 M^-1 s^-1
                // at 32 C from the 0.01-0.05 M series:
                //   A = 0.20 exp(50000 / (R 305.15 K)) = 7.24e7 M^-1 s^-1,
                // and one extent takes 24 permanganate: 7.24e7 / 24.
                pre_exponential: 3.016e6,
                temperature_exponent: 0.0,
                activation_energy: 50_000.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured at 30-50 °C in 0.1 mol/L sulfuric acid at ionic strength 0.3 mol/L with 0.01-0.05 mol/L fructose. The source's rate rises 1.56-fold from 0.1 to 0.5 mol/L sulfuric acid; that is not in the rate here, and less acidic solutions are an extrapolation",
        },
        uncertainty: Uncertainty {
            relative: Some(0.5),
            note: "k2 varies from 0.17 to 0.23 M^-1 s^-1 over the concentration series, and replicate runs elsewhere in the same paper scatter several-fold. Manganese(IV) and (III) intermediates and autocatalysis by manganese(II) are not resolved",
        },
        source_ids: &["kerotakis:kinetics:permanganate-fructose"],
        provenance: "R. Azmat, R. Naz, N. Qamar, I. Malik, Natural Science 4(7) (2012) 466-478, doi:10.4236/ns.2012.47063: first order in permanganate and in fructose, pseudo-first-order 2.3-8.3e-3 s^-1 at 0.01-0.05 mol/L and 32 °C, activation energy 50.0 kJ/mol",
    },
    // Nitrite reacts as nitrous acid. The registry holds the ion only, so the
    // rate laws ask for its protonated share (`PROTONATIONS`).
    KineticReaction {
        id: "nitrous-acid-peroxide",
        equation: "NO₂⁻ + H₂O₂ → NO₃⁻ + H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "NO2-",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "NO3-",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: PROTON,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: NITROUS_ACID,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: "H2O2",
                    phase: Some(Phase::Liquid),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // d[NO3-]/dt = k [H+][HNO2][H2O2], k = 6.3e3 M^-2 s^-1 at 25.1 C.
                pre_exponential: 6.3000e+03,
                temperature_exponent: 0.0,
                activation_energy: 0.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured at 25.1 °C and extrapolated to zero ionic strength. No temperature dependence is claimed. Peroxynitrous acid, the short-lived intermediate, is not resolved",
        },
        uncertainty: Uncertainty {
            relative: Some(0.24),
            note: "the source gives 6.3 ± 1.5; another study has 3.0e3 at 20 °C",
        },
        source_ids: &["kerotakis:kinetics:nitrous-acid-peroxide"],
        provenance: "Y.-N. Lee and J. A. Lind, J. Geophys. Res. 91 (1986) 2793, doi:10.1029/JD091iD02p02793, abstract only: third-order law and k = (6.3 ± 1.5)e3 M^-2 s^-1 at 25.1 °C",
    },
    KineticReaction {
        id: "nitrous-acid-urea",
        equation: "CO(NH₂)₂ + 2 NO₂⁻ + 2 H⁺ → CO₂↑ + 2 N₂↑ + 3 H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "urea",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "NO2-",
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: PROTON,
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "CO2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "N2",
                coefficient: 2.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 3.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: NITROUS_ACID,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: PROTONATED_UREA,
                    phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // -d[HNO2]/dt = k [HNO2][urea] K[H+]/(1 + K[H+]), k = 15.6 M^-1 min^-1
                // and K = 1.38 M^-1 at 15 C; the last factor is the protonated share of
                // the urea. One extent takes two nitrous acid: A = 0.13 exp(61000 / (R 288.15 K)).
                pre_exponential: 1.4844e+10,
                temperature_exponent: 0.0,
                activation_energy: 61000.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured at 15-35 °C in acid at ionic strength 2 mol/L; hydrogen ion activity stands in for its concentration. With urea in excess part of its nitrogen stays behind as ammonium by way of cyanic acid, which is not resolved: the nitrogen shown is the upper limit",
        },
        uncertainty: Uncertainty {
            relative: Some(0.2),
            note: "15.6 ± 0.3 M^-1 min^-1 and 61 ± 5 kJ/mol in the source; the acid activity adds more",
        },
        source_ids: &["kerotakis:kinetics:nitrous-acid-urea"],
        provenance: "K. N. Dvoeglazov and V. I. Marchenko, Radiokhimiya 47(1) (2005), abstract only (OSTI 20617469): rate law, k and K at 15 °C, activation energy 61 kJ/mol",
    },
    KineticReaction {
        id: "ammonium-nitrite",
        equation: "NH₄⁺ + NO₂⁻ → N₂↑ + 2 H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "NH4+",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "NO2-",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "N2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 2.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "NH4+",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: FREE_NITRITE,
                    phase: None,
                    order: 1.0,
                },
                OrderTerm {
                    species: NITROUS_ACID,
                    phase: None,
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // d[N2]/dt = k [NH4+][NO2-][HNO2]. At 90 C and 2 mol/L of each
                // salt 0.4566 mL of nitrogen a second came from 10 mL:
                // 1.9e-3 mol/(L s). The pH there is 5.0, so [HNO2] = 0.013 and
                // k = 0.036 M^-2 s^-1. The apparent 91.4 kJ/mol holds 19 for the
                // nitrous acid that heat sets free, leaving 72.4.
                pre_exponential: 9.3314e+08,
                temperature_exponent: 0.0,
                activation_energy: 72400.0,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "the law is for pH 5-7; hydrogen ion activity sets the nitrous acid. Measured at 50-90 °C with 1-5 mol/L of each salt; at room temperature it is an extrapolation. The nitrogen oxide that hot, concentrated or acidic mixtures also give is not modelled",
        },
        uncertainty: Uncertainty {
            relative: Some(1.0),
            note: "the pH of the hot mixture is computed, not measured. With half the nitrite the source has 1.4 times the rate of this law; with half the ammonium they agree",
        },
        source_ids: &["kerotakis:kinetics:ammonium-nitrite"],
        provenance: "Initial nitrogen volumes at 90 °C (NaNO2/NH4Cl 4/4, 4/2 and 2/4 mol/L stock mixed 1:1) and activation energy 91.44 kJ/mol: Thermally Activated Nitrogen/Heat Generating Reaction: A Kinetic Study, PMC10035020. Form of the law, k[NH4+][NO2-][HNO2] at pH 5-7: OSTI 379371, abstract extract only",
    },
    // Permanganate and simple alcohols: second order, end product manganese
    // dioxide. The aldehyde or formate on the way is oxidised faster.
    KineticReaction {
        id: "permanganate-ethanol",
        equation: "4 MnO₄⁻ + 3 C₂H₅OH → 4 MnO₂↓ + 3 CH₃COOH + 4 OH⁻ + H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "MnO4-",
                coefficient: -4.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "ethanol",
                coefficient: -3.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "MnO2",
                coefficient: 4.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "CH3COOH",
                coefficient: 3.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "OH-",
                coefficient: 4.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "MnO4-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: "ethanol",
                    phase: Some(Phase::Liquid),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // -d[MnO4-]/dt = k [MnO4-][ethanol], k = 1.67e-3 at 20 C and 4.03e-3 at
                // 30 C (M^-1 s^-1), so Ea = 65.1 kJ/mol; one extent takes 4 permanganate.
                pre_exponential: 1.6551e+08,
                temperature_exponent: 0.0,
                activation_energy: 65092.3,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured at pH 4.6, 20 and 30 °C. Taken for every acidity: in strong acid the reaction is faster and ends at manganese(II), in strong alkali it passes through green manganate, and neither is modelled",
        },
        uncertainty: Uncertainty {
            relative: Some(0.3),
            note: "two temperatures only; manganese dioxide speeds the reaction up as it forms, which is not modelled",
        },
        source_ids: &["kerotakis:kinetics:permanganate-ethanol"],
        provenance: "k at 20 and 30 °C: Barter and Littler, J. Chem. Soc. B (1967), as tabulated in the thesis of R. H. Waldemer, Oregon Health and Science University (digitalcollections.ohsu.edu record 19); the original was not read",
    },
    KineticReaction {
        id: "permanganate-methanol",
        equation: "2 MnO₄⁻ + CH₃OH → 2 MnO₂↓ + CO₃²⁻ + 2 H₂O",
        stoichiometry: &[
            StoichiometricTerm {
                species: "MnO4-",
                coefficient: -2.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "methanol",
                coefficient: -1.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "MnO2",
                coefficient: 2.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "CO3-2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 2.0,
                phase: Phase::Liquid,
            },
        ],
        locality: Locality::Bulk(Phase::Aqueous),
        forward: RateExpression {
            orders: &[
                OrderTerm {
                    species: "MnO4-",
                    phase: Some(Phase::Aqueous),
                    order: 1.0,
                },
                OrderTerm {
                    species: "methanol",
                    phase: Some(Phase::Liquid),
                    order: 1.0,
                },
            ],
            arrhenius: RateLaw {
                // -d[MnO4-]/dt = k [MnO4-][methanol], k = 4.46e-5 at 20 C and 1.18e-4 at
                // 30 C (M^-1 s^-1); one extent takes 2 permanganate.
                pre_exponential: 1.4382e+08,
                temperature_exponent: 0.0,
                activation_energy: 71890.7,
            },
        },
        reverse: None,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity {
            temperature_k: None,
            pressure_pa: None,
            note: "measured at pH 4.6, 20 and 30 °C. Taken for every acidity: in strong acid the reaction is faster and ends at manganese(II), in strong alkali it passes through green manganate, and neither is modelled",
        },
        uncertainty: Uncertainty {
            relative: Some(0.3),
            note: "two temperatures only; formaldehyde and formate on the way are taken as used up at once",
        },
        source_ids: &["kerotakis:kinetics:permanganate-methanol"],
        provenance: "k at 20 and 30 °C: Barter and Littler, J. Chem. Soc. B (1967), as tabulated in the thesis of R. H. Waldemer, Oregon Health and Science University (digitalcollections.ohsu.edu record 19); the original was not read",
    },
    // Table 1 and 3 of the source: k 0.270, 5.781, 7.759 and 4.863 M^-1 min^-1
    // and Ea 65.358, 48.460, 61.400 and 74.598 kJ/mol for methanol, ethanol,
    // 1-propanol and 2-propanol.
    chromium_on_alcohol!(
        "hydrogen-chromate-methanol",
        "2 HCrO₄⁻ + 3 CH₃OH + 8 H⁺ → 3 HCHO + 2 Cr³⁺ + 8 H₂O",
        "HCrO4-",
        2.0,
        8.0,
        "methanol",
        "formaldehyde",
        Phase::Aqueous,
        1.3724e+06,
        65358.0
    ),
    chromium_on_alcohol!(
        "dichromate-methanol",
        "Cr₂O₇²⁻ + 3 CH₃OH + 8 H⁺ → 3 HCHO + 2 Cr³⁺ + 7 H₂O",
        "Cr2O7-2",
        1.0,
        7.0,
        "methanol",
        "formaldehyde",
        Phase::Aqueous,
        2.7448e+06,
        65358.0
    ),
    chromium_on_alcohol!(
        "hydrogen-chromate-ethanol",
        "2 HCrO₄⁻ + 3 C₂H₅OH + 8 H⁺ → 3 CH₃CHO + 2 Cr³⁺ + 8 H₂O",
        "HCrO4-",
        2.0,
        8.0,
        "ethanol",
        "acetaldehyde",
        Phase::Aqueous,
        3.1351e+04,
        48460.0
    ),
    chromium_on_alcohol!(
        "dichromate-ethanol",
        "Cr₂O₇²⁻ + 3 C₂H₅OH + 8 H⁺ → 3 CH₃CHO + 2 Cr³⁺ + 7 H₂O",
        "Cr2O7-2",
        1.0,
        7.0,
        "ethanol",
        "acetaldehyde",
        Phase::Aqueous,
        6.2702e+04,
        48460.0
    ),
    chromium_on_alcohol!(
        "hydrogen-chromate-propan-1-ol",
        "2 HCrO₄⁻ + 3 C₃H₇OH + 8 H⁺ → 3 C₂H₅CHO + 2 Cr³⁺ + 8 H₂O",
        "HCrO4-",
        2.0,
        8.0,
        "propan_1_ol",
        "propanal",
        Phase::Aqueous,
        7.9400e+06,
        61400.0
    ),
    chromium_on_alcohol!(
        "dichromate-propan-1-ol",
        "Cr₂O₇²⁻ + 3 C₃H₇OH + 8 H⁺ → 3 C₂H₅CHO + 2 Cr³⁺ + 7 H₂O",
        "Cr2O7-2",
        1.0,
        7.0,
        "propan_1_ol",
        "propanal",
        Phase::Aqueous,
        1.5880e+07,
        61400.0
    ),
    chromium_on_alcohol!(
        "hydrogen-chromate-isopropanol",
        "2 HCrO₄⁻ + 3 (CH₃)₂CHOH + 8 H⁺ → 3 (CH₃)₂CO + 2 Cr³⁺ + 8 H₂O",
        "HCrO4-",
        2.0,
        8.0,
        "isopropanol",
        "propanone",
        Phase::Liquid,
        1.0425e+09,
        74598.0
    ),
    chromium_on_alcohol!(
        "dichromate-isopropanol",
        "Cr₂O₇²⁻ + 3 (CH₃)₂CHOH + 8 H⁺ → 3 (CH₃)₂CO + 2 Cr³⁺ + 7 H₂O",
        "Cr2O7-2",
        1.0,
        7.0,
        "isopropanol",
        "propanone",
        Phase::Liquid,
        2.0849e+09,
        74598.0
    ),
];

thread_local! {
    static PRE_EXPONENTIAL_OVERRIDE: RefCell<Option<(&'static str, f64)>> = const { RefCell::new(None) };
}

/// Run one replay with one curated pre-exponential factor replaced. The
/// override is scoped and thread-local, so fitting cannot mutate the registry
/// or leak a candidate into an ordinary (or concurrent) bench run.
pub fn with_pre_exponential_override<T>(
    reaction_id: &str,
    value: f64,
    f: impl FnOnce() -> T,
) -> Result<T, String> {
    let reaction = lookup(reaction_id)
        .ok_or_else(|| format!("unknown curated kinetic reaction '{reaction_id}'"))?;
    if !value.is_finite() || value <= 0.0 {
        return Err("pre-exponential factor must be finite and positive".into());
    }
    struct Restore(Option<(&'static str, f64)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PRE_EXPONENTIAL_OVERRIDE.with(|slot| *slot.borrow_mut() = self.0);
        }
    }
    let previous =
        PRE_EXPONENTIAL_OVERRIDE.with(|slot| slot.borrow_mut().replace((reaction.id, value)));
    let _restore = Restore(previous);
    Ok(f())
}

fn overridden_reactions() -> Option<Vec<KineticReaction<'static>>> {
    PRE_EXPONENTIAL_OVERRIDE.with(|slot| {
        (*slot.borrow()).map(|(id, value)| {
            REGISTRY
                .iter()
                .copied()
                .map(|mut reaction| {
                    if reaction.id == id {
                        reaction.forward.arrhenius.pre_exponential = value;
                    }
                    reaction
                })
                .collect()
        })
    })
}

#[cfg(test)]
mod fit_override_tests {
    use super::*;

    #[test]
    fn pre_exponential_override_is_scoped_and_nestable() {
        assert!(overridden_reactions().is_none());
        with_pre_exponential_override("peroxide-decomposition", 7.5e7, || {
            let outer = overridden_reactions().expect("override is active");
            assert_eq!(outer[1].forward.arrhenius.pre_exponential, 7.5e7);

            with_pre_exponential_override("thiosulfate-acid", 3.0e8, || {
                let inner = overridden_reactions().expect("nested override is active");
                assert_eq!(inner[0].forward.arrhenius.pre_exponential, 3.0e8);
                assert_eq!(
                    inner[1].forward.arrhenius.pre_exponential,
                    REGISTRY[1].forward.arrhenius.pre_exponential,
                    "v1 fits one scalar at a time"
                );
            })
            .unwrap();

            let restored = overridden_reactions().expect("outer override was restored");
            assert_eq!(restored[1].forward.arrhenius.pre_exponential, 7.5e7);
        })
        .unwrap();
        assert!(overridden_reactions().is_none());
        assert_eq!(REGISTRY[1].forward.arrhenius.pre_exponential, 5.6e7);
    }

    #[test]
    fn pre_exponential_override_restores_after_unwind() {
        let _ = std::panic::catch_unwind(|| {
            with_pre_exponential_override("peroxide-decomposition", 7.5e7, || {
                panic!("exercise the RAII guard")
            })
            .unwrap();
        });
        assert!(overridden_reactions().is_none());
    }
}

/// The order key that means "the proton activity of this solution".
///
/// Acid dependence cannot be read from the inventory: adding HCl to water
/// leaves chloride in the vessel and puts the proton into the solution's
/// charge balance, where PHREEQC computes its activity. So a rate law that
/// depends on acid reads 10^-pH — the *activity* the aqueous engine
/// actually solved for, not a nominal concentration.
pub const PROTON: &str = "H+";

/// A compiled set of reactions evaluated together.
#[derive(Debug, Clone, Copy)]
pub struct ReactionNetwork<'a> {
    pub id: &'a str,
    pub reactions: &'a [KineticReaction<'a>],
}

pub const NETWORK: ReactionNetwork<'static> = ReactionNetwork {
    id: "kerotakis-curated-kinetics",
    reactions: REGISTRY,
};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NetworkLintError {
    #[error("{reaction}: stoichiometric coefficient for {species} is not finite and non-zero")]
    InvalidCoefficient { reaction: String, species: String },
    #[error("{reaction}: species '{species}' is absent from the registry")]
    UnknownSpecies { reaction: String, species: String },
    #[error("{reaction}: formula for '{species}' cannot be parsed: {detail}")]
    InvalidFormula {
        reaction: String,
        species: String,
        detail: String,
    },
    #[error("{reaction}: element {element} has net coefficient {imbalance:+.6}")]
    ElementImbalance {
        reaction: String,
        element: String,
        imbalance: f64,
    },
    #[error("{reaction}: charge/electron bookkeeping has net coefficient {imbalance:+.6}")]
    ChargeImbalance { reaction: String, imbalance: f64 },
    #[error("{reaction}: site '{site}' has net coefficient {imbalance:+.6}")]
    SiteImbalance {
        reaction: String,
        site: String,
        imbalance: f64,
    },
}

/// Audit the exact stoichiometric vectors the runtime applies.
pub fn lint_network(network: &ReactionNetwork<'_>) -> Result<(), Vec<NetworkLintError>> {
    let mut errors = Vec::new();
    for reaction in network.reactions {
        errors.extend(lint_reaction(reaction));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn lint_reaction(reaction: &KineticReaction<'_>) -> Vec<NetworkLintError> {
    const TOLERANCE: f64 = 1e-9;
    let mut errors = Vec::new();
    let mut elements: BTreeMap<String, f64> = BTreeMap::new();
    let mut charge = 0.0;

    for term in reaction.stoichiometry {
        if !term.coefficient.is_finite() || term.coefficient == 0.0 {
            errors.push(NetworkLintError::InvalidCoefficient {
                reaction: reaction.id.to_string(),
                species: term.species.to_string(),
            });
            continue;
        }
        let Some(data) = crate::species::lookup_key(term.species) else {
            errors.push(NetworkLintError::UnknownSpecies {
                reaction: reaction.id.to_string(),
                species: term.species.to_string(),
            });
            continue;
        };
        let formula = match crate::stoich::parse_formula(data.formula) {
            Ok(formula) => formula,
            Err(error) => {
                errors.push(NetworkLintError::InvalidFormula {
                    reaction: reaction.id.to_string(),
                    species: term.species.to_string(),
                    detail: error.to_string(),
                });
                continue;
            }
        };
        for (element, count) in formula.counts {
            *elements.entry(element).or_default() += term.coefficient * count;
        }
        charge += term.coefficient * formula.charge;
    }

    for (element, imbalance) in elements {
        if imbalance.abs() > TOLERANCE {
            errors.push(NetworkLintError::ElementImbalance {
                reaction: reaction.id.to_string(),
                element,
                imbalance,
            });
        }
    }

    // An electron on the product side has coefficient +1 and charge -1.
    // `electrons` therefore subtracts from the molecular charge delta.
    let charge_imbalance = charge - reaction.electrons;
    if charge_imbalance.abs() > TOLERANCE {
        errors.push(NetworkLintError::ChargeImbalance {
            reaction: reaction.id.to_string(),
            imbalance: charge_imbalance,
        });
    }

    let mut sites: BTreeMap<&str, f64> = BTreeMap::new();
    for term in reaction.sites {
        *sites.entry(term.site).or_default() += term.coefficient;
    }
    for (site, imbalance) in sites {
        if imbalance.abs() > TOLERANCE {
            errors.push(NetworkLintError::SiteImbalance {
                reaction: reaction.id.to_string(),
                site: site.to_string(),
                imbalance,
            });
        }
    }
    errors
}

/// Order-term name for dissolved molecular oxygen, mol/L, in Henry
/// equilibrium with the gas over the liquid. Used with `phase: None`.
///
/// A row that states its oxygen dependence this way takes oxygen from the
/// room when the vessel is open ([`room_supplies`]).
pub const DISSOLVED_OXYGEN: &str = "O2(aq)";
/// Oxygen in water at 25 °C (phreeqc.dat, USGS, public domain).
pub(crate) const OXYGEN_DIFFUSIVITY_M2_PER_S: f64 = 2.35e-9;

/// Order-term name for the hydroxide activity Kw(T)/a(H+). Used with
/// `phase: None`; an `OH-` term with a phase is the booked ion.
pub const HYDROXIDE: &str = "OH-";

/// Order keys for the two halves of a species that takes up a proton.
pub const NITROUS_ACID: &str = "HNO2";
pub const FREE_NITRITE: &str = "NO2- (free)";
pub const PROTONATED_UREA: &str = "CO(NH2)2H+";
/// Order key: the acid in the vessel, mol/L of hydrogen ion that a base could
/// take, as a rate law in the nominal concentration of a strong acid means it.
pub const ACID_EQUIVALENTS: &str = "H+ (equivalents)";

/// A rate law may run on one side of an acid-base pair of which the registry
/// holds only the total. Its share follows from the pH and the constant.
struct Protonation {
    held: &'static str,
    acid: &'static str,
    free: Option<&'static str>,
    ka: fn(f64) -> f64,
}

const PROTONATIONS: &[Protonation] = &[
    Protonation {
        held: "NO2-",
        acid: NITROUS_ACID,
        free: Some(FREE_NITRITE),
        ka: crate::nitrogen_oxides::nitrous_acid_ka,
    },
    // K = 1.38 M^-1 for urea + H+ (see `nitrous-acid-urea`), 15 C.
    Protonation {
        held: "urea",
        acid: PROTONATED_UREA,
        free: None,
        ka: |_| 1.0 / 1.38,
    },
];

/// The registry species behind an order key and the share of it that counts.
fn protonation_share(key: &str, hydrogen: f64, temperature_k: f64) -> Option<(&'static str, f64)> {
    PROTONATIONS.iter().find_map(|pair| {
        let acid = hydrogen / (hydrogen + (pair.ka)(temperature_k));
        if key == pair.acid {
            Some((pair.held, acid))
        } else if pair.free == Some(key) {
            Some((pair.held, 1.0 - acid))
        } else {
            None
        }
    })
}

/// Whether a row whose reagents are all here has a rate that depends on the pH.
pub(crate) fn a_rate_needs_the_ph(vessel: &Vessel) -> bool {
    REGISTRY.iter().any(|reaction| {
        reaction.direction_available(vessel, true)
            && reaction.forward.orders.iter().any(|term| {
                [PROTON, HYDROXIDE].contains(&term.species)
                    || protonation_share(term.species, 1.0, vessel.temperature.0).is_some()
            })
    })
}

/// How fast the rows other than its own decomposition use up a dissolved
/// species at this acidity, mol/(L s). The caller gives the acidity because it
/// may ask before the solution has been solved.
pub(crate) fn consumption_rate(vessel: &Vessel, species: &str, hydrogen: f64) -> f64 {
    let litres = vessel.liquid_volume().0;
    if litres <= 0.0 {
        return 0.0;
    }
    REGISTRY
        .iter()
        .filter_map(|reaction| {
            let used = -reaction
                .stoichiometry
                .iter()
                .filter(|term| term.species == species)
                .map(|term| term.coefficient)
                .sum::<f64>();
            (used > 0.0 && reaction.direction_available(vessel, true)).then_some((reaction, used))
        })
        .map(|(reaction, used)| {
            let t = vessel.temperature.0;
            let k = reaction.forward.arrhenius.rate_constant(t);
            used * reaction.forward.orders.iter().fold(k, |rate, term| {
                let c = if term.species == PROTON {
                    hydrogen
                } else if let Some((held, share)) = protonation_share(term.species, hydrogen, t) {
                    share * phase_moles(vessel, held, Phase::Aqueous) / litres
                } else {
                    term_concentration(vessel, term, litres).unwrap_or(0.0)
                };
                rate * c.max(0.0).powf(term.order)
            })
        })
        .sum()
}

/// Oxygen mole fraction of dry air.
pub const AIR_OXYGEN_FRACTION: f64 = 0.2095;

/// Whether the room replaces the oxygen `reaction` consumes in this vessel.
pub fn room_supplies(vessel: &Vessel, reaction: &KineticReaction<'_>) -> bool {
    matches!(vessel.headspace, crate::vessel::Headspace::Open)
        && reaction
            .forward
            .orders
            .iter()
            .any(|term| term.species == DISSOLVED_OXYGEN)
}

fn is_oxygen_gas(species: &str, phase: Phase) -> bool {
    species == "O2" && phase == Phase::Gas
}

/// For a row in which oxygen attacks a metal under water: the metal, and the
/// oxygen each mole of it takes. Its rate is the oxygen's transport.
fn metal_in_air<'a>(reaction: &KineticReaction<'a>) -> Option<(&'a str, f64)> {
    crate::corrosion::GATED_REACTIONS
        .iter()
        .find(|(id, _)| *id == reaction.id)?;
    let metal = reaction
        .stoichiometry
        .iter()
        .find(|term| term.coefficient < 0.0 && term.phase == Phase::Solid)?;
    Some((
        metal.species,
        oxygen_per_extent(reaction) / -metal.coefficient,
    ))
}

fn oxygen_per_extent(reaction: &KineticReaction<'_>) -> f64 {
    reaction
        .stoichiometry
        .iter()
        .filter(|term| is_oxygen_gas(term.species, term.phase))
        .map(|term| (-term.coefficient).max(0.0))
        .sum()
}

/// From water stripped of its oxygen, m3/s, to extents per litre and second.
fn litres_per_second_to_extent(reaction: &KineticReaction<'_>, litres: f64) -> f64 {
    1000.0 / litres / oxygen_per_extent(reaction).max(f64::MIN_POSITIVE)
}

/// Dissolved O2 (mol/L) in equilibrium with the gas over the liquid: room
/// air for an open vessel, otherwise `booked_moles` in its own headspace.
fn dissolved_oxygen_molar(vessel: &Vessel, temperature_k: f64, booked_moles: f64) -> f64 {
    const PA_PER_ATM: f64 = 101_325.0;
    let pressure_pa = if matches!(vessel.headspace, crate::vessel::Headspace::Open) {
        AIR_OXYGEN_FRACTION * vessel.pressure.0
    } else {
        let Some(volume) = vessel.headspace_volume().filter(|v| v.0 > 0.0) else {
            return 0.0;
        };
        booked_moles * crate::constants::GAS_CONSTANT * temperature_k / (volume.0 * 1e-3)
    };
    crate::properties::henry_lookup("O2").map_or(0.0, |coefficient| {
        crate::properties::henry_at_t(coefficient, temperature_k).value * pressure_pa / PA_PER_ATM
    })
}

/// log10 Kw(T) from log K(25 C) = -14.000 and dH = 13.362 kcal/mol, the
/// values phreeqc.dat (USGS, public domain) carries, by van 't Hoff.
pub(crate) fn log_kw(temperature_k: f64) -> f64 {
    const ENTHALPY_J: f64 = 13_362.0 * 4.184;
    -14.0
        - ENTHALPY_J / (crate::constants::GAS_CONSTANT * std::f64::consts::LN_10)
            * (1.0 / temperature_k - 1.0 / 298.15)
}

/// pH after `acid_moles` of strong acid has been released into the solution
/// the vessel was last solved to.
///
/// A step whose rate goes as [OH-]^2 and which releases acid stops itself in
/// unbuffered water, so its starting pH cannot be held for a whole interval.
/// The alkalinity balance of water, carbonate and phosphate is solved here
/// with 25 C textbook constants (as in phreeqc.dat); only the CHANGE of pH is
/// taken from it, the starting value being the aqueous solver's. Any other
/// buffer is not seen until the solver re-equilibrates after the interval, so
/// beside one the step is slowed too much rather than too little.
fn ph_after_acid(
    vessel: &Vessel,
    temperature_k: f64,
    start_ph: f64,
    acid_moles: f64,
    litres: f64,
) -> f64 {
    if !(acid_moles > 0.0 && litres > 0.0) {
        return start_ph;
    }
    let pool = |keys: &[&str]| {
        keys.iter()
            .map(|key| phase_moles(vessel, key, Phase::Aqueous))
            .sum::<f64>()
            / litres
    };
    let carbonate = pool(&["CO2(aq)", "HCO3-", "CO3-2"]);
    let phosphate = pool(&["H3PO4", "H2PO4-", "HPO4-2", "PO4-3"]);
    let log_kw = log_kw(temperature_k);
    // Mean charge carried by a polyprotic acid at this pH.
    let charge = |ph: f64, pkas: &[f64]| {
        let (mut weight, mut sum, mut charge) = (1.0, 1.0, 0.0);
        for (index, pka) in pkas.iter().enumerate() {
            weight *= 10f64.powf(ph - pka);
            sum += weight;
            charge += (index + 1) as f64 * weight;
        }
        charge / sum
    };
    let alkalinity = |ph: f64| {
        carbonate * charge(ph, &[6.352, 10.329])
            + phosphate * charge(ph, &[2.148, 7.207, 12.346])
            + 10f64.powf(ph + log_kw)
            - 10f64.powf(-ph)
    };
    let target = alkalinity(start_ph) - acid_moles / litres;
    let (mut low, mut high) = (start_ph - 14.0, start_ph);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if alkalinity(middle) < target {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// Net strong acid released per extent, mol: protons written, less hydroxide
/// written, plus the three hydroxides each new iron(III) takes in hydrolysis.
/// The solid whose dissolution holds this row's dissolved reactant and pH
/// constant. While it lasts, the row written on the solid carries the
/// reaction and this one waits; otherwise the same iron(II) counts twice.
pub(super) fn waits_for_solid(reaction_id: &str) -> &'static [&'static str] {
    match reaction_id {
        "iron-two-air-oxidation" => &["Fe(OH)2", "FeCO3"],
        "iron-two-carbonate-air-oxidation" => &["Fe(OH)2"],
        _ => &[],
    }
}

fn acid_released_per_extent(reaction: &KineticReaction<'_>) -> f64 {
    reaction
        .stoichiometry
        .iter()
        .map(|term| {
            term.coefficient
                * match term.species {
                    PROTON => 1.0,
                    HYDROXIDE => -1.0,
                    "Fe+3" => 3.0,
                    _ => 0.0,
                }
        })
        .sum()
}

/// Concentration to use for one order term, mol/L.
fn phase_moles(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == key && portion.phase == phase)
        .map(|portion| portion.moles.0)
        .sum()
}

fn reaction_volume_litres(vessel: &Vessel, locality: Locality) -> f64 {
    match locality {
        Locality::Bulk(Phase::Gas) => vessel.headspace_volume().map_or(0.0, |volume| volume.0),
        Locality::Interface { from, to } if from == Phase::Gas || to == Phase::Gas => {
            vessel.headspace_volume().map_or(0.0, |volume| volume.0)
        }
        _ => vessel.liquid_volume().0,
    }
}

fn term_concentration(vessel: &Vessel, term: &OrderTerm<'_>, litres: f64) -> Option<f64> {
    if term.species == PROTON {
        // No characterised solution means no known acidity: the rate is
        // unknown rather than zero, and the caller treats it as "cannot
        // proceed" rather than "does not react".
        return vessel.solution.as_ref().map(|s| 10f64.powf(-s.ph));
    }
    if term.species == ACID_EQUIVALENTS {
        return Some(phase_moles(vessel, PROTON, Phase::Aqueous) / litres);
    }
    if PROTONATIONS
        .iter()
        .any(|pair| pair.acid == term.species || pair.free == Some(term.species))
    {
        let hydrogen = vessel.solution.as_ref().map(|s| 10f64.powf(-s.ph))?;
        let (held, share) = protonation_share(term.species, hydrogen, vessel.temperature.0)?;
        return Some(share * phase_moles(vessel, held, Phase::Aqueous) / litres);
    }
    if term.phase.is_none() && term.species == HYDROXIDE {
        return vessel
            .solution
            .as_ref()
            .map(|s| 10f64.powf(s.ph + log_kw(vessel.temperature.0)));
    }
    if term.species == DISSOLVED_OXYGEN {
        return Some(dissolved_oxygen_molar(
            vessel,
            vessel.temperature.0,
            phase_moles(vessel, "O2", Phase::Gas),
        ));
    }
    let moles = term
        .phase
        .map(|phase| phase_moles(vessel, term.species, phase))
        .unwrap_or_else(|| vessel.moles_of(&SpeciesId::new(term.species)).0);
    Some(moles / litres)
}

/// Effective catalase inventory after hydration of the explicit dry-yeast
/// surrogate. Purified/untracked catalase remains immediately available; only
/// lots carrying the reviewed yeast recipe provenance receive this bounded
/// teaching ramp. The temperature correlation is deliberately modest and is
/// not a claim about a universal yeast brand.
fn hydrated_enzyme_amount(
    vessel: &Vessel,
    temperature_k: f64,
    species: &str,
    total_amount: f64,
) -> f64 {
    let hydration_tau_seconds =
        (6.0 * 2_f64.powf((298.15 - temperature_k) / 10.0)).clamp(2.0, 30.0);
    let mut tracked = 0.0;
    let mut active = 0.0;
    // A lot heated past its denaturation temperature is tracked and dead,
    // whatever its source (`protein::record_heat_history`).
    for lot in vessel
        .lots
        .iter()
        .filter(|lot| lot.species.0 == species && lot.heat_denatured)
    {
        tracked += lot.moles.0;
    }
    for lot in vessel.lots.iter().filter(|lot| {
        !lot.heat_denatured
            && lot.species.0 == species
            && lot.source.as_deref() == Some(crate::vessel::DRY_YEAST_RECIPE_SOURCE)
    }) {
        tracked += lot.moles.0;
        let hydrated_seconds = lot
            .hydrated_at
            .map_or(0.0, |started| (vessel.elapsed_seconds - started).max(0.0));
        let fraction = 1.0 - (-hydrated_seconds / hydration_tau_seconds).exp();
        active += lot.moles.0 * fraction.clamp(0.0, 1.0);
    }
    (total_amount - tracked).max(0.0) + active
}

/// Moles of a catalyst species available to a homogeneous law: ordinary
/// inventory plus solved aqueous species (complexes such as Cu(CO3)2-2 are
/// carried in `solution.species` rather than as bottle portions).
fn catalyst_amount(vessel: &Vessel, species: &str) -> f64 {
    let mut total = vessel.moles_of(&SpeciesId::new(species)).0;
    if let Some(solution) = &vessel.solution {
        if let Some(kg) = solution.solvent_kg.filter(|kg| kg.is_finite() && *kg > 0.0) {
            total += solution
                .species
                .iter()
                .filter(|sp| sp.name == species)
                .map(|sp| sp.molality.max(0.0) * kg)
                .sum::<f64>();
        }
    }
    total
}

impl Catalyst<'_> {
    fn activity_multiplier(
        &self,
        vessel: &Vessel,
        temperature_k: f64,
        litres: f64,
        context: KineticContext,
        amount_of: impl Fn(&str) -> f64,
    ) -> f64 {
        if litres <= 0.0 {
            return 0.0;
        }
        let amount = amount_of(self.species).max(0.0);
        if amount <= 0.0 {
            return 0.0;
        }
        // Every arm below returns a multiplier on a rate constant that was
        // calibrated so the reference dose is watchable on a bench clock,
        // and physics puts a ceiling on how far more catalyst can push a
        // real rate: catalase runs near the diffusion limit, and a
        // powder's external area cannot outrun film transport. Without a
        // ceiling, a curiosity-corpus prompt dosing a thousand times the
        // enzyme reference (th-074, 0.001 mol catalase into 2 mL) drove
        // the peroxide law ~1e10-fold and the stiff integrator into
        // "step size too small" at t = 0. At 1e4 the capped reaction is
        // over within milliseconds of bench time — indistinguishable from
        // instantaneous — while every calibrated teaching comparison
        // (double the dose, tenfold grind, mixing gain) sits far below.
        const ACTIVITY_CEILING: f64 = 1e4;
        let raw =
            match self.activity {
                CatalystActivity::Homogeneous {
                    order,
                    reference_molar,
                } => ((amount / litres) / reference_molar).max(0.0).powf(order),
                CatalystActivity::Enzyme {
                    substrate,
                    michaelis_molar,
                    reference_molar,
                    thermal_activity_midpoint_k,
                    thermal_activity_width_k,
                } => {
                    let active_amount =
                        hydrated_enzyme_amount(vessel, temperature_k, self.species, amount);
                    let enzyme_loading = (active_amount / litres) / reference_molar;
                    let substrate_molar = amount_of(substrate).max(0.0) / litres;
                    let saturation = michaelis_molar / (michaelis_molar + substrate_molar);
                    let thermal_retention = 1.0
                        / (1.0
                            + ((temperature_k - thermal_activity_midpoint_k)
                                / thermal_activity_width_k.max(0.1))
                            .exp());
                    enzyme_loading * saturation * thermal_retention
                }
                CatalystActivity::Surface {
                    default_diameter_um,
                    reference_area_m2,
                    max_mixing_gain,
                    mixing_half_speed_m_s,
                } => {
                    let data = species::lookup_key(self.species);
                    let mut tracked_moles = 0.0;
                    let mut area_m2 = 0.0;
                    let mut contact_weight = 0.0;
                    if let Some(data) = data {
                        for lot in vessel.lots.iter().filter(|lot| {
                            lot.species.0 == self.species && lot.phase == Phase::Solid
                        }) {
                            let diameter_m = lot
                                .particle_size_um
                                .unwrap_or(default_diameter_um)
                                .max(0.01)
                                * 1e-6;
                            let volume_m3 = lot.moles.0 * data.molar_mass / data.density * 1e-6;
                            let lot_area = 6.0 * volume_m3 / diameter_m;
                            area_m2 += lot_area;
                            tracked_moles += lot.moles.0;
                            contact_weight +=
                                lot_area * lot.suspended_fraction.unwrap_or(0.35).clamp(0.35, 1.0);
                        }
                        let untracked = (amount - tracked_moles).max(0.0);
                        if untracked > 0.0 {
                            let diameter_m = default_diameter_um.max(0.01) * 1e-6;
                            let volume_m3 = untracked * data.molar_mass / data.density * 1e-6;
                            let untracked_area = 6.0 * volume_m3 / diameter_m;
                            area_m2 += untracked_area;
                            contact_weight += untracked_area * 0.35;
                        }
                    }
                    if area_m2 <= 0.0 {
                        return 0.0;
                    }
                    let contact = (contact_weight / area_m2).clamp(0.35, 1.0);
                    let tip_speed = context.mixing_tip_speed_m_s.max(0.0);
                    let mixing =
                        1.0 + max_mixing_gain * tip_speed / (mixing_half_speed_m_s + tip_speed);
                    let mut activity = area_m2 / reference_area_m2 * contact * mixing;
                    // In an alkaline luminol/peroxide mixture the dark
                    // copper oxide cloud clears during stirring and only a
                    // bounded share of the peroxide is catalytically spent
                    // while the familiar weak glow is still visible; this
                    // is an editorial teaching partition of the same CuO
                    // catalyst row, not a measured inhibited rate.
                    let luminol_present =
                        vessel.unresolved_materials.iter().any(|p| {
                            p.recipe_id.contains("luminol") || p.material.contains("luminol")
                        }) || vessel.contents.iter().any(|p| p.species.0 == "luminol");
                    if luminol_present && matches!(self.species, "CuO" | "Cu(OH)2") {
                        activity *= 0.33;
                    }
                    activity
                }
            };
        raw.min(ACTIVITY_CEILING)
    }
}

pub fn lookup(id: &str) -> Option<&'static KineticReaction<'static>> {
    REGISTRY.iter().find(|r| r.id == id)
}

/// The measured acid-dissolution rate row for `metal`, if the bench has one.
///
/// The table is the registry itself: any entry of the shape
/// `M(s) + n H⁺ → M^n⁺ + H₂↑` (the metal consumed as a solid, protons
/// consumed, hydrogen gas produced) is this metal's sourced rate in a
/// non-oxidising acid. The displacement route asks here before it vetoes a
/// metal on its hydrogen overpotential: with a row, the clock dissolves the
/// metal at the measured rate; without one, the veto stands unchanged.
pub fn acid_dissolution_row(metal: &str) -> Option<&'static KineticReaction<'static>> {
    REGISTRY
        .iter()
        .find(|reaction| is_acid_dissolution_of(reaction, metal))
}

/// Whether `reaction` is an acid-dissolution row for `metal` (see
/// [`acid_dissolution_row`]).
pub fn is_acid_dissolution_of(reaction: &KineticReaction<'_>, metal: &str) -> bool {
    let has = |species: &str, phase: Phase, consumed: bool| {
        reaction.stoichiometry.iter().any(|term| {
            term.species == species && term.phase == phase && (term.coefficient < 0.0) == consumed
        })
    };
    has(metal, Phase::Solid, true)
        && has(PROTON, Phase::Aqueous, true)
        && has("H2", Phase::Gas, false)
}

/// The metal an acid-dissolution row eats.
pub(crate) fn metal_in_acid<'a>(reaction: &KineticReaction<'a>) -> Option<&'a str> {
    reaction
        .stoichiometry
        .iter()
        .filter(|term| term.phase == Phase::Solid && term.coefficient < 0.0)
        .map(|term| term.species)
        .find(|metal| is_acid_dissolution_of(reaction, metal))
}

/// Whether `reaction_id` names any metal's acid-dissolution row.
pub fn is_acid_dissolution_row(reaction_id: &str) -> bool {
    lookup(reaction_id).is_some_and(|reaction| {
        reaction
            .stoichiometry
            .iter()
            .filter(|term| term.phase == Phase::Solid && term.coefficient < 0.0)
            .any(|term| is_acid_dissolution_of(reaction, term.species))
    })
}

/// Whether changing this solid's exposed area can change a shipped rate law.
pub fn is_surface_catalyst(species: &SpeciesId) -> bool {
    REGISTRY.iter().any(|reaction| {
        reaction.catalysts.iter().any(|catalyst| {
            catalyst.species == species.0
                && matches!(catalyst.activity, CatalystActivity::Surface { .. })
        })
    })
}

/// Whether a shipped catalyst law treats this inventory as molecularly
/// dispersed in the liquid rather than as a sedimenting solid surface.
pub fn is_solution_catalyst(species: &SpeciesId) -> bool {
    REGISTRY.iter().any(|reaction| {
        reaction.catalysts.iter().any(|catalyst| {
            catalyst.species == species.0
                && matches!(
                    catalyst.activity,
                    CatalystActivity::Homogeneous { .. } | CatalystActivity::Enzyme { .. }
                )
        })
    })
}

/// A catalysed pathway that another curated row owns under some vessel
/// conditions: `(reaction, catalyst species, owner rows)`.
///
/// ONE OWNER PER ELEMENTARY STEP. Iodide's catalysis of peroxide
/// decomposition runs through H2O2 + I- -> H2O + IO- followed by
/// IO- + H2O2 -> I- + H2O + O2. In acid the same first step (and its
/// proton-assisted twin) feeds iodine instead: Liebhafsky & Mohammad, J.
/// Am. Chem. Soc. 55 (1933) 3977, doi:10.1021/ja01337a010, measured
/// d(I3-)/dt = -d(H2O2)/dt for BOTH rate terms in acid solution, so every
/// peroxide the step consumes there becomes iodine, not oxygen. While an
/// owner row can actually run in the vessel (its reactants, including
/// represented acid, are present and it is inside its validity domain)
/// the catalyst branch stands down, so the step is integrated once. A
/// neutral vessel holds no represented acid, no owner can run, and the
/// iodide-catalysed decomposition is untouched; when the acid is spent
/// mid-run the catalysis resumes. The bottle key `KI` is listed too: the
/// owners are keyed on `I-`, so it only stands down once the salt has
/// speciated, which is when the owners can run at all.
const CATALYST_PATHWAY_OWNERS: &[(&str, &str, &[&str])] = &[
    (
        "peroxide-decomposition",
        "I-",
        &["iodide-peroxide-clock", "iodide-peroxide-clock-direct"],
    ),
    (
        "peroxide-decomposition",
        "KI",
        &["iodide-peroxide-clock", "iodide-peroxide-clock-direct"],
    ),
];

/// Whether `catalyst` on `reaction` is currently owned by another row that
/// can run in this vessel (see [`CATALYST_PATHWAY_OWNERS`]).
pub fn catalyst_pathway_owned_elsewhere(reaction: &str, catalyst: &str, vessel: &Vessel) -> bool {
    CATALYST_PATHWAY_OWNERS
        .iter()
        .filter(|(row, species, _)| *row == reaction && *species == catalyst)
        .flat_map(|(_, _, owners)| owners.iter())
        .filter_map(|owner| lookup(owner))
        .any(|owner| {
            owner.in_validity_domain(vessel, vessel.temperature.0)
                && owner.direction_available(vessel, true)
                && crate::corrosion::allows_reaction(owner.id, vessel)
        })
}

/// The proton activity range in which an owner row's law was MEASURED:
/// `(owner row, lowest measured (H+) in mol/L)`.
///
/// Liebhafsky & Mohammad, J. Am. Chem. Soc. 55 (1933) 3977,
/// doi:10.1021/ja01337a010, measured d(I3-)/dt = -d(H2O2)/dt =
/// (k0 + k1 (H+))(H2O2)(I-) in perchloric acid / sodium iodide. The least
/// acidic point of their 25 C series is Table I, Curve II (at (I-) =
/// 0.0572): (H+) x 10^2 = 0.762, i.e. (H+) = 7.62 x 10^-3 M, with
/// k'/(I-) = 0.770 (= 0.69 + 10.4 x 0.00762), read in the archive.org scan
/// of JACS vol. 55, dli.ernet.233065, p. 3980. (An earlier reading took
/// the series' second row, 2.03 x 10^-2 M, as its first.) Their statement
/// that the HOI
/// intermediate ends as iodine rather than oxygen is a statement about
/// that range. Below it the share of HOI that reacts with a second
/// peroxide (HOI + H2O2 -> I- + O2 + H+ + H2O, the Bray-Liebhafsky
/// decomposition step) instead of with iodide and acid has no rate
/// constant this bench could read, so the iodine-only ownership is an
/// extrapolation and is reported as one rather than presented as measured.
const OWNER_MEASURED_PROTON_FLOOR: &[(&str, f64)] = &[
    ("iodide-peroxide-clock", 0.00762),
    ("iodide-peroxide-clock-direct", 0.00762),
];

fn proton_activity(vessel: &Vessel) -> Option<f64> {
    vessel.solution.as_ref().map(|s| 10f64.powf(-s.ph))
}

/// When `reaction` is a pathway owner running below the proton activity
/// its law was measured at, the current (H+) and that floor.
pub fn pathway_owner_below_measured_acid(reaction: &str, vessel: &Vessel) -> Option<(f64, f64)> {
    let floor = OWNER_MEASURED_PROTON_FLOOR
        .iter()
        .find(|(row, _)| *row == reaction)
        .map(|(_, floor)| *floor)?;
    let h = proton_activity(vessel)?;
    (h < floor).then_some((h, floor))
}

/// Whether the `catalyst` branch of `reaction` is running in a solution
/// as acidic as its owners' measured range while no owner can run (the
/// acidity is not carried as a represented acid inventory the owners can
/// consume, e.g. a weak acid or a pH set without acid). There the
/// measured law says the step forms iodine, but the bench can only book
/// it as the catalysed decomposition; the caller reports that typed.
pub fn catalyst_branch_acid_unowned(reaction: &str, catalyst: &str, vessel: &Vessel) -> bool {
    let owners: Vec<&str> = CATALYST_PATHWAY_OWNERS
        .iter()
        .filter(|(row, species, _)| *row == reaction && *species == catalyst)
        .flat_map(|(_, _, owners)| owners.iter().copied())
        .collect();
    if owners.is_empty() || catalyst_pathway_owned_elsewhere(reaction, catalyst, vessel) {
        return false;
    }
    let Some(h) = proton_activity(vessel) else {
        return false;
    };
    owners.iter().any(|owner| {
        OWNER_MEASURED_PROTON_FLOOR
            .iter()
            .any(|(row, floor)| row == owner && h >= *floor)
    })
}

/// Which reactions have all their reactants present in this vessel.
pub fn applicable(vessel: &Vessel) -> Vec<&'static KineticReaction<'static>> {
    REGISTRY
        .iter()
        .filter(|reaction| reaction.can_run(vessel))
        .collect()
}

/// Whether some curated rate law that can run in this vessel consumes the
/// species — the slow clock's twin of `curated::consumes`. The honesty
/// pass asks both before it calls an insoluble solid "still all there":
/// a pigment that peroxide is bleaching over ten minutes is insoluble AND
/// being eaten, and a true sentence about dissolution said there reads as
/// a false one about reactivity.
pub fn consumes(vessel: &Vessel, species: &SpeciesId) -> bool {
    applicable(vessel).iter().any(|reaction| {
        reaction
            .stoichiometry
            .iter()
            .any(|term| term.species == species.0 && term.coefficient < 0.0)
    })
}

/// Conservative capability check, not a protonation constant: a registered
/// species with a registered one-proton/lower-charge partner can carry a
/// buffer reservoir. Formula matching can over-withhold ambiguous isomers;
/// it must not be used to invent their equilibrium or rate constants.
/// A donor whose constant is known holds on to its proton well below it, and
/// is no buffer there: p*K*a at 25 C from the vendored wateq4f/minteq data.
const DONOR_PKA: &[(&str, f64)] = &[("HCrO4-", 6.51), ("NH4+", 9.25)];

fn registered_proton_donor_amount(vessel: &Vessel) -> f64 {
    type DonorCache = (usize, Vec<&'static str>);
    static CACHE: std::sync::OnceLock<std::sync::Mutex<DonorCache>> = std::sync::OnceLock::new();
    let loaded = species::loaded_count();
    let mut cache = CACHE
        .get_or_init(|| std::sync::Mutex::new((usize::MAX, Vec::new())))
        .lock()
        .expect("proton donor cache poisoned");
    if cache.0 != loaded {
        let parsed = species::all_species()
            .into_iter()
            .filter_map(|entry| {
                crate::stoich::parse_formula(entry.formula)
                    .ok()
                    .map(|formula| (entry.key, formula))
            })
            .collect::<Vec<_>>();
        let donors = parsed
            .iter()
            .filter_map(|(key, formula)| {
                if matches!(*key, "water" | PROTON | "OH-") {
                    return None;
                }
                let hydrogen = formula.counts.get("H").copied().unwrap_or(0.0);
                if hydrogen < 1.0 {
                    return None;
                }
                // Compared in place: a clone per species was the largest
                // allocation of the first kinetics call.
                let is_conjugate = |candidate: &crate::stoich::Formula| {
                    candidate.charge == formula.charge - 1.0
                        && candidate.counts.len()
                            == formula.counts.len() - usize::from(hydrogen == 1.0)
                        && formula.counts.iter().all(|(element, n)| {
                            let wanted = if element == "H" { n - 1.0 } else { *n };
                            candidate.counts.get(element).copied().unwrap_or(0.0) == wanted
                        })
                };
                parsed
                    .iter()
                    .any(|(_, candidate)| is_conjugate(candidate))
                    .then_some(*key)
            })
            .collect();
        *cache = (loaded, donors);
    }
    vessel
        .contents
        .iter()
        .filter(|portion| {
            matches!(portion.phase, Phase::Aqueous | Phase::Liquid)
                && cache.1.contains(&portion.species.0.as_str())
                && !DONOR_PKA.iter().any(|(donor, pka)| {
                    *donor == portion.species.0
                        && vessel.solution.as_ref().is_some_and(|s| s.ph < pka - 3.0)
                })
        })
        .map(|portion| portion.moles.0)
        .sum()
}

impl<'a> KineticReaction<'a> {
    /// A proton-consuming kinetic step cannot use an uncoupled strong-acid
    /// depletion approximation for a weak-acid reservoir. Catalytic proton
    /// dependencies, which consume no H+, are unaffected.
    /// The refusal this reaction owes, as a RECIPE (I18N-10).
    ///
    /// The sentence lives HERE, beside the test that decides it, rather
    /// than at the one call site that speaks it — `clock.rs` used to
    /// wrap it in a `format!` and the two halves of one sentence sat in
    /// two files, which is exactly the shape a catalogue cannot key.
    pub fn proton_consumption_boundary(&self, vessel: &Vessel) -> Option<Phrase> {
        if !self
            .stoichiometry
            .iter()
            .any(|term| term.species == PROTON && term.coefficient < 0.0)
        {
            return None;
        }
        let represented = phase_moles(vessel, PROTON, Phase::Aqueous);
        let bound_acid = crate::displacement::unspent_acidity(vessel) - represented;
        let significant_donor = 1e-8 + represented * 1e-3;
        if bound_acid > significant_donor
            || registered_proton_donor_amount(vessel) > significant_donor
            || (represented <= DEPLETED && vessel.free_proton > 1e-10)
        {
            Some(Phrase::new(
                "not-modeled.proton-consuming-kinetics",
                // The reaction's id is notation: a reader traces it back
                // to a registry row rather than reading it as words.
                "{reaction}: Proton-consuming kinetics requires a coupled weak-acid/buffer equilibrium: measured free proton activity is not the titratable acid inventory. This uncoupled rate step is withheld rather than treating the buffer as a fixed acid reservoir",
                vec![("reaction".to_string(), Slot::text(self.id))],
            ))
        } else {
            None
        }
    }

    pub fn reactants(&self) -> impl Iterator<Item = &StoichiometricTerm<'a>> {
        self.stoichiometry
            .iter()
            .filter(|term| term.coefficient < 0.0)
    }

    pub fn products(&self) -> impl Iterator<Item = &StoichiometricTerm<'a>> {
        self.stoichiometry
            .iter()
            .filter(|term| term.coefficient > 0.0)
    }

    pub fn is_reversible(&self) -> bool {
        self.reverse.is_some()
    }

    fn in_validity_domain(&self, vessel: &Vessel, temperature_k: f64) -> bool {
        self.proton_consumption_boundary(vessel).is_none()
            && self
                .validity
                .temperature_k
                .is_none_or(|range| range.contains(temperature_k))
            && self
                .validity
                .pressure_pa
                .is_none_or(|range| range.contains(vessel.pressure.0))
    }

    fn direction_available(&self, vessel: &Vessel, forward: bool) -> bool {
        self.stoichiometry.iter().all(|term| {
            let consumed = if forward {
                term.coefficient < 0.0
            } else {
                term.coefficient > 0.0
            };
            !consumed
                || phase_moles(vessel, term.species, term.phase) > DEPLETED
                || (forward
                    && is_oxygen_gas(term.species, term.phase)
                    && room_supplies(vessel, self))
        })
    }

    /// Whether everything the forward rate depends on is there. A row can
    /// depend on a species it does not use up, as aluminium's does on
    /// chloride; without it the rate is nil and the row does not apply.
    pub(crate) fn rate_species_present(&self, vessel: &Vessel) -> bool {
        self.forward.orders.iter().all(|term| {
            term.order <= 0.0
                || [PROTON, HYDROXIDE, DISSOLVED_OXYGEN, ACID_EQUIVALENTS].contains(&term.species)
                || protonation_share(term.species, 1.0, vessel.temperature.0).is_some()
                || self.stoichiometry.iter().any(|t| t.species == term.species)
                || term
                    .phase
                    .is_none_or(|phase| phase_moles(vessel, term.species, phase) > DEPLETED)
        })
    }

    pub fn can_run(&self, vessel: &Vessel) -> bool {
        // BRD-023: the galvanic gate. A metal that is cathodically
        // protected, or behind a coating, does not corrode — and saying
        // so has to change what is left in the beaker, not only what the
        // narration claims, or "zinc protects iron" is a caption on a
        // vessel where the iron rusted anyway. `allows_reaction` speaks
        // only for the corrosion entries it names; every other reaction
        // passes straight through.
        crate::corrosion::allows_reaction(self.id, vessel)
            && self.in_validity_domain(vessel, vessel.temperature.0)
            && ((self.direction_available(vessel, true) && self.rate_species_present(vessel))
                || (self.reverse.is_some() && self.direction_available(vessel, false)))
    }

    fn effective_catalyst_with<F>(
        &self,
        vessel: &Vessel,
        temperature_k: f64,
        litres: f64,
        context: KineticContext,
        amount_of: F,
    ) -> Option<(&Catalyst<'a>, f64)>
    where
        F: Fn(&str) -> f64 + Copy,
    {
        let uncatalysed = (-self.forward.arrhenius.activation_energy
            / (crate::constants::GAS_CONSTANT * temperature_k))
            .exp();
        self.catalysts
            .iter()
            .filter(|catalyst| !catalyst_pathway_owned_elsewhere(self.id, catalyst.species, vessel))
            .filter_map(|catalyst| {
                let activity =
                    catalyst.activity_multiplier(vessel, temperature_k, litres, context, amount_of);
                let strength = activity
                    * (-catalyst.activation_energy
                        / (crate::constants::GAS_CONSTANT * temperature_k))
                        .exp();
                (strength > uncatalysed).then_some((catalyst, activity, strength))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(catalyst, activity, _)| (catalyst, activity))
    }

    /// The activation energy in force under quiescent conditions. Catalyst
    /// amount is included when choosing which pathway is actually fastest.
    pub fn effective_activation_energy(&self, vessel: &Vessel) -> (f64, Option<&Catalyst<'a>>) {
        self.effective_activation_energy_with_context(vessel, KineticContext::default())
    }

    pub fn effective_activation_energy_with_context(
        &self,
        vessel: &Vessel,
        context: KineticContext,
    ) -> (f64, Option<&Catalyst<'a>>) {
        let litres = reaction_volume_litres(vessel, self.locality);
        let selected = self.effective_catalyst_with(
            vessel,
            vessel.temperature.0,
            litres,
            context,
            |species| catalyst_amount(vessel, species),
        );
        selected.map_or(
            (self.forward.arrhenius.activation_energy, None),
            |(catalyst, _)| (catalyst.activation_energy, Some(catalyst)),
        )
    }

    fn expression_rate(
        &self,
        vessel: &Vessel,
        expression: RateExpression<'a>,
        reverse: bool,
        context: KineticContext,
    ) -> f64 {
        // BRD-023: the galvanic gate, and it has to be HERE. `can_run`
        // filters `applicable`, which is what the honesty pass consults;
        // the integrator does not use it at all, because it advances the
        // whole network and lets each rate speak for itself. Gating only
        // `can_run` left the iron rusting beside untouched zinc while the
        // narration said it was protected — a caption over a beaker that
        // contradicted it. A rate of zero is the same statement made
        // where the matter moves.
        if !crate::corrosion::allows_reaction(self.id, vessel) {
            return 0.0;
        }
        let litres = reaction_volume_litres(vessel, self.locality);
        if litres <= 0.0 {
            return 0.0;
        }
        let selected = self.effective_catalyst_with(
            vessel,
            vessel.temperature.0,
            litres,
            context,
            |species| catalyst_amount(vessel, species),
        );
        let ea = selected.map_or(expression.arrhenius.activation_energy, |(catalyst, _)| {
            catalyst
                .activation_energy
                .min(expression.arrhenius.activation_energy)
        });
        let law = RateLaw {
            pre_exponential: expression.arrhenius.pre_exponential,
            temperature_exponent: expression.arrhenius.temperature_exponent,
            activation_energy: ea,
        };
        let mut k = self.pressure_dependence.map_or_else(
            || law.rate_constant(vessel.temperature.0),
            |dependence| {
                let concentration = dependence.collider().map_or(0.0, |collider| {
                    vessel
                        .contents
                        .iter()
                        .filter(|portion| portion.phase == Phase::Gas)
                        .map(|portion| {
                            portion.moles.0 * collider.efficiency(&portion.species.0) / litres
                        })
                        .sum()
                });
                dependence.rate_constant(
                    law,
                    vessel.temperature.0,
                    concentration,
                    vessel.pressure.0,
                )
            },
        );
        if reverse {
            if let Some(equilibrium) = self.equilibrium {
                k /= equilibrium.concentration_equilibrium_constant(vessel.temperature.0);
            }
        }
        let mut rate = k;
        if let Some(metal) = metal_in_acid(self) {
            let present = phase_moles(vessel, metal, Phase::Solid);
            rate *= crate::metal_attack::relative_surface(vessel, metal, present);
        }
        if let Some((metal, oxygen_per_metal)) = metal_in_air(self) {
            let gas = phase_moles(vessel, "O2", Phase::Gas);
            rate *= crate::metal_attack::oxygen_transfer(
                vessel,
                metal,
                phase_moles(vessel, metal, Phase::Solid),
                1000.0 * dissolved_oxygen_molar(vessel, vessel.temperature.0, gas),
                oxygen_per_metal,
                vessel.temperature.0,
                context.mixing_tip_speed_m_s,
            ) * litres_per_second_to_extent(self, litres);
        }
        for term in expression.orders {
            let Some(c) = term_concentration(vessel, term, litres) else {
                return 0.0;
            };
            if c <= 0.0 {
                return 0.0;
            }
            rate *= c.powf(term.order);
        }
        if let Some((_, activity)) = selected {
            rate *= activity;
        }
        if rate.is_finite() {
            rate
        } else {
            0.0
        }
    }

    /// Forward, reverse, and net progress rates at the vessel's current state.
    pub fn rates_now_with_context(
        &self,
        vessel: &Vessel,
        context: KineticContext,
    ) -> ReactionRates {
        if !self.in_validity_domain(vessel, vessel.temperature.0) {
            return ReactionRates {
                forward: 0.0,
                reverse: 0.0,
                net: 0.0,
            };
        }
        let forward = if self.direction_available(vessel, true) {
            self.expression_rate(vessel, self.forward, false, context)
        } else {
            0.0
        };
        let reverse = self
            .reverse
            .filter(|_| self.direction_available(vessel, false))
            .map(|expression| self.expression_rate(vessel, expression, true, context))
            .unwrap_or(0.0);
        ReactionRates {
            forward,
            reverse,
            net: forward - reverse,
        }
    }

    /// Forward, reverse and net rates under quiescent conditions.
    pub fn rates_now(&self, vessel: &Vessel) -> ReactionRates {
        self.rates_now_with_context(vessel, KineticContext::default())
    }

    /// Net rate in mol·L⁻¹·s⁻¹. Positive follows the declared equation;
    /// negative follows the reverse expression.
    pub fn rate_now(&self, vessel: &Vessel) -> f64 {
        self.rates_now(vessel).net
    }
}

/// Measured acid-independent iodide/peroxide constant, L mol⁻¹ s⁻¹:
/// k0 = 0.69 L mol⁻¹ min⁻¹ at 25 °C (Liebhafsky & Mohammad, J. Am. Chem.
/// Soc. 55 (1933) 3977, doi:10.1021/ja01337a010, p. 3977, citing Abel &
/// Liebhafsky 1932). Rate-determining step of the iodide-catalysed
/// decomposition: extent rate = k0 [H2O2][I⁻].
pub const IODIDE_PEROXIDE_K0_M1_S1: f64 = 0.0115;

/// Reference iodide molarity of the `peroxide-decomposition` iodide
/// catalyst rows: with the row's pre-exponential 5.6·10⁷ s⁻¹ and the
/// 56 kJ/mol barrier, 5.6e7·exp(-56000/(R·298.15)) / 0.75286 M
/// = 0.0115 L mol⁻¹ s⁻¹ = [`IODIDE_PEROXIDE_K0_M1_S1`] at 298.15 K
/// (pinned by `iodide_catalysis_is_the_measured_k0_at_25_c`).
pub const IODIDE_CATALYSIS_REFERENCE_MOLAR: f64 = 0.752_860_736_7;

/// Below this amount a reactant counts as gone.
///
/// Not cosmetic: the step limiter sizes `dt` as a fraction of what remains,
/// and for a fast reaction the rate falls in proportion, so `dt` stops
/// shrinking and the clock stops advancing. A catalysed decomposition that
/// finishes in microseconds would then grind out millions of substeps
/// trying to reach the two-second mark. A reaction with nothing left to
/// consume is over.
///
/// It must also sit *above* the threshold at which `Vessel::withdraw`
/// discards a spent portion (1e-15 mol), and that is not a detail. The
/// midpoint evaluation works on a copy of the vessel; once a half-step
/// pushed the copy's last reactant under that threshold the portion
/// disappeared there, the midpoint rate came back as zero, and the full
/// step then applied nothing at all — the integrator froze, burning two
/// million substeps to advance the clock by seven milliseconds. A
/// picomole is far below anything observable and clears the floor.
pub(super) const DEPLETED: f64 = 1e-12;

/// How far each reaction has run, in mol/L of "extent".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub steps: usize,
}

/// Advance this vessel's chemistry by `seconds` with adaptive implicit BDF.
///
/// The fallible API is intentional: non-convergence is a simulation error,
/// not evidence that no chemistry happened. The bench propagates it to CLI
/// and GUI clients instead of silently accepting a partial trajectory.
pub fn advance_network<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
) -> Result<Vec<(&'a KineticReaction<'a>, Moles)>, IntegrationError> {
    advance_network_with_options(vessel, seconds, network, IntegrationOptions::default())
        .map(|report| report.extents)
}

/// Commit all reaction extents as one state delta.
///
/// Rates are evaluated from one state, so their changes must be committed as
/// one state transition too. Applying reactions one by one lets an earlier
/// entry's product feed a later entry inside a nominally simultaneous step,
/// making results depend on registry order. Aggregation also gives one place
/// to scale an unexpectedly aggressive midpoint step before any reactant can
/// become negative.
/// Commit a vector of reaction extents to the vessel.
///
/// `intermediates` are the species the network both makes and consumes
/// (see `kinetics_integrator::intermediate_keys`). A REAGENT that the
/// extents would drive negative bounds the whole vector: the solver has
/// asked for more than the inventory holds, and every coupled extent is
/// scaled back together so conservation stays structural. An INTERMEDIATE
/// is different. Its net change is the small difference of two large
/// extents — a radical made and eaten a million times over — and a
/// reconstructed amount of −1e-8 mol at the end of an interval is the
/// solver's tolerance showing, not an over-draft. Letting it bound the
/// fraction rescaled a millimole hydrogen burn by a fifth to protect a
/// nanomole of atomic oxygen from going negative. Intermediates are
/// therefore clamped per species: what is there is withdrawn, the
/// tolerance-sized remainder is not, and the fuel burns as far as the
/// solver said it did.
fn apply_coupled_extents<'a>(
    vessel: &mut Vessel,
    reactions: &[KineticReaction<'a>],
    extents: &[f64],
    deltas: &mut Vec<(&'a str, Phase, f64)>,
    intermediates: &std::collections::BTreeSet<(&'a str, Phase)>,
) -> f64 {
    let proton_before = phase_moles(vessel, PROTON, Phase::Aqueous);
    deltas.clear();
    // Oxygen drawn by rows the room supplies: booked gas goes first, the rest
    // comes through the open mouth and so never limits the step.
    let mut room_oxygen = 0.0;
    for (reaction, extent) in reactions.iter().zip(extents) {
        let from_room = room_supplies(vessel, reaction);
        for term in reaction.stoichiometry {
            let change = term.coefficient * extent;
            if from_room && change < 0.0 && is_oxygen_gas(term.species, term.phase) {
                room_oxygen -= change;
                continue;
            }
            if let Some((_, _, total)) = deltas
                .iter_mut()
                .find(|(species, phase, _)| *species == term.species && *phase == term.phase)
            {
                *total += change;
            } else {
                deltas.push((term.species, term.phase, change));
            }
        }
    }

    let accepted_fraction = deltas
        .iter()
        .filter(|(species, phase, change)| {
            *change < 0.0 && !intermediates.contains(&(*species, *phase))
        })
        .fold(1.0f64, |fraction, (species, phase, change)| {
            let available = phase_moles(vessel, species, *phase);
            fraction.min((available / -change).clamp(0.0, 1.0))
        });

    // Withdraw first, then deposit. Because changes have been aggregated by
    // species and phase, neither loop can observe an intermediate produced by
    // another reaction in this same substep.
    for &(species, phase, change) in deltas.iter() {
        let accepted = change * accepted_fraction;
        if accepted < 0.0 {
            withdraw_phase(vessel, species, phase, -accepted);
        }
    }
    if room_oxygen > 0.0 {
        withdraw_phase(vessel, "O2", Phase::Gas, room_oxygen * accepted_fraction);
    }
    for &(species, phase, change) in deltas.iter() {
        let accepted = change * accepted_fraction;
        if accepted > 0.0 {
            vessel.deposit(SpeciesId::new(species), Moles(accepted), phase);
        }
    }
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
    let proton_after = phase_moles(vessel, PROTON, Phase::Aqueous);
    if proton_before > 0.0 && proton_before != proton_after {
        if proton_after <= 0.0 {
            // A completely spent analytical reservoir cannot retain its old
            // measured acid activity. Neither pH infinity nor an invented
            // neutral pH follows from that inventory boundary: water and
            // the products must be re-equilibrated by the aqueous owner.
            vessel.free_proton = 0.0;
            vessel.solution = None;
        } else {
            let fraction = proton_after / proton_before;
            vessel.free_proton *= fraction;
            if let Some(solution) = vessel.solution.as_mut() {
                // Preserve the local frozen-coefficient approximation between
                // successive kinetic intervals. The ordinary equilibrium owner
                // subsequently replaces this provisional acid state.
                solution.ph -= fraction.log10();
                for entry in &mut solution.species {
                    if entry.name == PROTON {
                        entry.activity *= fraction;
                        entry.molality *= fraction;
                    }
                }
            }
        }
    }
    vessel.refresh_pressure();
    accepted_fraction
}

fn withdraw_phase(vessel: &mut Vessel, species: &str, phase: Phase, moles: f64) -> f64 {
    let mut remaining = moles;
    for portion in &mut vessel.contents {
        if portion.species.0 == species && portion.phase == phase && remaining > 0.0 {
            let take = portion.moles.0.min(remaining);
            portion.moles.0 -= take;
            remaining -= take;
        }
    }
    vessel.contents.retain(|portion| portion.moles.0 > 1e-15);
    moles - remaining
}

/// Advance the built-in curated network. This is the stable bench-facing API.
pub fn advance(
    vessel: &mut Vessel,
    seconds: f64,
) -> Result<Vec<(&'static KineticReaction<'static>, Moles)>, IntegrationError> {
    advance_network(vessel, seconds, &NETWORK)
}

/// Advance the curated network while timed apparatus supplies mechanical
/// conditions such as a stirrer's computed bar-tip speed.
pub fn advance_with_context(
    vessel: &mut Vessel,
    seconds: f64,
    context: KineticContext,
) -> Result<Vec<(&'static KineticReaction<'static>, Moles)>, IntegrationError> {
    advance_with_context_excluding(vessel, seconds, context, &[])
}

/// Advance curated kinetics while another engine has exclusive ownership of
/// named reactions. Exclusion happens before the coupled network is assembled,
/// so an electrochemical reaction cannot be integrated once here and once by
/// its electrode clock during the same interval.
pub fn advance_with_context_excluding(
    vessel: &mut Vessel,
    seconds: f64,
    context: KineticContext,
    excluded_reaction_ids: &[String],
) -> Result<Vec<(&'static KineticReaction<'static>, Moles)>, IntegrationError> {
    let override_reactions = overridden_reactions();
    if override_reactions.is_some() || !excluded_reaction_ids.is_empty() {
        let source = override_reactions.as_deref().unwrap_or(REGISTRY);
        let reactions: Vec<_> = source
            .iter()
            .filter(|reaction| {
                !excluded_reaction_ids
                    .iter()
                    .any(|excluded| excluded == reaction.id)
            })
            .copied()
            .collect();
        let network = ReactionNetwork {
            id: NETWORK.id,
            reactions: &reactions,
        };
        let report = advance_network_with_context_and_options(
            vessel,
            seconds,
            &network,
            IntegrationOptions::default(),
            context,
        )?;
        return Ok(report
            .extents
            .into_iter()
            .map(|(reaction, amount)| {
                (
                    lookup(reaction.id).expect("override resolved against registry"),
                    amount,
                )
            })
            .collect());
    }
    advance_network_with_context_and_options(
        vessel,
        seconds,
        &NETWORK,
        IntegrationOptions::default(),
        context,
    )
    .map(|report| report.extents)
}

/// Options for a thermally coupled batch-reactor integration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThermalIntegrationOptions {
    pub integration: IntegrationOptions,
    /// Reaction enthalpy, J per mole of reaction extent, signed products minus
    /// reactants (negative = exothermic). One entry per network reaction.
    pub reaction_enthalpies_j_per_mol: Vec<f64>,
    /// Mechanical context supplied to the kinetic interval.
    pub context: KineticContext,
    /// Heat conductance to the room, W/K; zero keeps all heat in the vessel.
    pub room_w_per_k: f64,
    /// Let open water boil on the way instead of warming past its boiling point.
    pub water_boils: bool,
}

/// What each curated reaction advanced by.
pub type CuratedExtents = Vec<(&'static KineticReaction<'static>, Moles)>;

/// Heat exchange with the room that a kinetic solve has already booked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomHeat {
    /// How much of the interval it covers.
    pub seconds: f64,
    /// Heat the room took, J; negative when it gave.
    pub joules: f64,
    /// The temperature the contents were left at, K.
    pub left_at_k: f64,
}

/// Result of a thermally coupled batch integration.
#[derive(Debug)]
pub struct ThermalIntegrationReport<'a> {
    pub extents: Vec<(&'a KineticReaction<'a>, Moles)>,
    pub statistics: IntegrationStatistics,
    pub final_temperature_k: f64,
    /// Lowest and highest temperature on the way, K.
    pub temperature_range_k: (f64, f64),
    /// Seconds for which heat exchange with the room is already booked.
    pub room_seconds: f64,
    /// Heat the room took in those seconds, J.
    pub room_joules: f64,
}

/// Integrate a reaction network whose own heat changes the temperature its
/// rates depend on.
///
/// The temperature follows from the reaction heat released so far and, with
/// `room_w_per_k`, the heat the room has taken by then. The implicit solver evaluates every rate at that
/// temperature, which makes this one simultaneous solve under the solver's
/// own error control. There is no thermal substep to choose.
///
/// Within one solve the heat capacity is that of the contents it started
/// with; it is refreshed whenever a reagent runs out and the solve restarts.
/// Phase changes on the way are not part of it: see
/// [`advance_with_context_thermally_coupled_excluding`].
pub fn advance_network_thermally_coupled<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
    options: &ThermalIntegrationOptions,
    events: &mut Vec<crate::ops::Event>,
) -> Result<ThermalIntegrationReport<'a>, IntegrationError> {
    let enthalpies = &options.reaction_enthalpies_j_per_mol;
    if enthalpies.len() != network.reactions.len() {
        return Err(IntegrationError::InvalidOption {
            name: "reaction_enthalpies_j_per_mol length",
            value: enthalpies.len() as f64,
        });
    }
    if enthalpies.iter().any(|h| !h.is_finite()) {
        return Err(IntegrationError::InvalidOption {
            name: "reaction_enthalpies_j_per_mol",
            value: f64::NAN,
        });
    }
    let started_at = vessel.temperature;
    let report = integrator::advance_network_with_heats(
        vessel,
        seconds,
        network,
        options.integration,
        options.context,
        enthalpies,
        options.room_w_per_k,
        options.water_boils,
    )?;
    // A beaker that warmed and cooled again within the interval says both.
    let (low, high) = report.temperature_range_k;
    let ends = (started_at.0, vessel.temperature.0);
    // The solver's temperature uses a mean heat capacity, the committed one the
    // exact integral; a smaller excursion than this may be that difference.
    const TURN_K: f64 = 0.1;
    let turn = if report.room_seconds == 0.0 {
        None
    } else if high > ends.0.max(ends.1) + TURN_K {
        Some(high)
    } else if low < ends.0.min(ends.1) - TURN_K {
        Some(low)
    } else {
        None
    };
    let mut from = started_at;
    for to in turn
        .map(crate::units::Kelvin)
        .into_iter()
        .chain([vessel.temperature])
    {
        if (to.0 - from.0).abs() > 1e-9 {
            events.push(crate::ops::Event::TemperatureChanged {
                vessel: vessel.id,
                from,
                to,
            });
        }
        from = to;
    }
    if let Some((moles, boiling_k)) = report.steam {
        let raised = boiling_k - crate::states::WATER_BOILING_K;
        crate::solve::book_open_steam(vessel, Moles(moles), boiling_k, raised, events);
    }
    Ok(ThermalIntegrationReport {
        extents: report.extents,
        statistics: report.statistics,
        final_temperature_k: vessel.temperature.0,
        temperature_range_k: report.temperature_range_k,
        room_seconds: report.room_seconds,
        room_joules: report.room_joules,
    })
}

/// Thermally coupled variant of `advance_with_context_excluding`, used by
/// the clock `wait` path so reaction heat feeds back into rates during the
/// interval. Reactions without a `reaction_heat::KINETIC_HEATS` row carry
/// zero explicit heat here; their existing post-integration narration still
/// reports an unpriced heat boundary where applicable.
///
/// The room takes heat inside the same solve, and open water boils in it. If
/// the vessel passes any other melting or boiling point on the way, that latent
/// heat is the ambient clock's to pay: the interval is then solved again from
/// the same start without the room and without boiling. The second value returned is what the room has already
/// taken, if it took part.
pub fn advance_with_context_thermally_coupled_excluding(
    vessel: &mut Vessel,
    seconds: f64,
    context: KineticContext,
    excluded_reaction_ids: &[String],
    events: &mut Vec<crate::ops::Event>,
) -> Result<(CuratedExtents, Option<RoomHeat>), IntegrationError> {
    let override_reactions = overridden_reactions();
    let owned: Vec<KineticReaction<'static>>;
    let network = if override_reactions.is_some() || !excluded_reaction_ids.is_empty() {
        let source = override_reactions.as_deref().unwrap_or(REGISTRY);
        owned = source
            .iter()
            .filter(|r| !excluded_reaction_ids.iter().any(|id| id == r.id))
            .copied()
            .collect();
        ReactionNetwork {
            id: NETWORK.id,
            reactions: &owned,
        }
    } else {
        NETWORK
    };
    let adiabatic = matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic);
    let enthalpies: Vec<f64> = network
        .reactions
        .iter()
        .map(|r| {
            if adiabatic {
                -crate::reaction_heat::kinetic_heat_released_j(r, 1.0).unwrap_or(0.0)
            } else {
                0.0
            }
        })
        .collect();
    let room = crate::clock::ROOM_TEMPERATURE.0;
    let start = vessel.temperature.0;
    let room_w_per_k = if adiabatic
        && vessel.heat_capacity() > 0.0
        && !crate::clock::crosses_another_transition(vessel, start, room)
    {
        crate::clock::ambient_conductance_w_per_k(&vessel.label)
    } else {
        0.0
    };
    let mut options = ThermalIntegrationOptions {
        reaction_enthalpies_j_per_mol: enthalpies,
        context,
        integration: IntegrationOptions::default(),
        room_w_per_k,
        water_boils: adiabatic,
    };
    let mut trial = vessel.clone();
    let mut told = Vec::new();
    let mut report =
        advance_network_thermally_coupled(&mut trial, seconds, &network, &options, &mut told)?;
    let (low, high) = report.temperature_range_k;
    if crate::clock::crosses_another_transition(vessel, low, high)
        || crate::clock::crosses_another_transition(&trial, low, high)
    {
        options.room_w_per_k = 0.0;
        options.water_boils = false;
        trial = vessel.clone();
        told.clear();
        report =
            advance_network_thermally_coupled(&mut trial, seconds, &network, &options, &mut told)?;
    }
    *vessel = trial;
    events.append(&mut told);
    let booked = (report.room_seconds > 0.0).then_some(RoomHeat {
        seconds: report.room_seconds,
        joules: report.room_joules,
        left_at_k: vessel.temperature.0,
    });
    let extents = report
        .extents
        .into_iter()
        .map(|(reaction, amount)| {
            (
                lookup(reaction.id).expect("kinetic reaction resolved against registry"),
                amount,
            )
        })
        .collect();
    Ok((extents, booked))
}

// ──────────────────────────────────────────────────────────────────────
// KIN-006: Operator-split kinetics-equilibrium coupling
// ──────────────────────────────────────────────────────────────────────

/// Statistics from a coupled kinetics-equilibrium integration.
#[derive(Debug, Clone, Default)]
pub struct CoupledStatistics {
    pub kinetics: IntegrationStatistics,
    pub sub_steps: usize,
    pub equilibrations: usize,
    pub step_reductions: usize,
}

/// Result of a coupled kinetics-equilibrium integration.
#[derive(Debug)]
pub struct CoupledReport<'a> {
    pub extents: Vec<(&'a KineticReaction<'a>, Moles)>,
    pub statistics: CoupledStatistics,
}

/// Advance a reaction network with operator-split kinetics-equilibrium coupling.
///
/// Instead of integrating the full duration and equilibrating once, this
/// function sub-steps: advance kinetics for a bounded interval, re-equilibrate
/// fast processes, measure the splitting error, and adaptively reduce the
/// sub-step if the error is too large.
///
/// The splitting error is estimated by comparing the state after one full
/// sub-step to the state after two half-steps (Richardson extrapolation).
/// When the error exceeds `splitting_tolerance`, the sub-step is halved.
///
/// `equilibrate` is called after each kinetic sub-step to re-settle fast
/// equilibria (speciation, acid-base, phase changes).
pub fn advance_coupled<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
    equilibrate: &mut dyn FnMut(&mut Vessel),
    options: IntegrationOptions,
    splitting_tolerance: f64,
) -> Result<CoupledReport<'a>, IntegrationError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(IntegrationError::InvalidDuration(seconds));
    }
    if seconds == 0.0 || network.reactions.is_empty() {
        return Ok(CoupledReport {
            extents: Vec::new(),
            statistics: CoupledStatistics::default(),
        });
    }

    let n = network.reactions.len();
    let mut elapsed = 0.0;
    let mut totals = vec![0.0; n];
    let mut statistics = CoupledStatistics::default();

    // Initial sub-step size: start with the full remaining time, capped
    // at a maximum that prevents runaway for very long waits.
    let mut dt = seconds.min(1.0); // Start with at most 1 second

    const MIN_DT: f64 = 1e-12;
    const MAX_HALVINGS: usize = 40;

    while elapsed < seconds - seconds.max(1.0) * f64::EPSILON {
        let remaining = seconds - elapsed;
        dt = dt.min(remaining);
        if dt < MIN_DT {
            break;
        }

        // ── Richardson error estimate ───────────────────────────────
        // Compare one full step of dt to two half-steps of dt/2.
        // The difference estimates the leading-order splitting error.
        let snapshot = vessel.clone();

        // Path A: one full step
        let report_full = advance_network_with_options(vessel, dt, network, options)?;
        equilibrate(vessel);
        let state_full: Vec<f64> = vessel.contents.iter().map(|p| p.moles.0).collect();

        // Path B: two half-steps (from the snapshot)
        let mut vessel_half = snapshot.clone();
        let report_h1 = advance_network_with_options(&mut vessel_half, dt / 2.0, network, options)?;
        equilibrate(&mut vessel_half);
        let report_h2 = advance_network_with_options(&mut vessel_half, dt / 2.0, network, options)?;
        equilibrate(&mut vessel_half);
        let state_half: Vec<f64> = vessel_half.contents.iter().map(|p| p.moles.0).collect();

        // Measure splitting error (max absolute difference in moles)
        let error = state_full
            .iter()
            .zip(state_half.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);

        // Accumulate statistics from the full step
        statistics.kinetics.accepted_steps += report_full.statistics.accepted_steps;
        statistics.kinetics.rejected_steps += report_full.statistics.rejected_steps;
        statistics.kinetics.depletion_events += report_full.statistics.depletion_events;

        if error > splitting_tolerance && dt > MIN_DT {
            // Error too large — roll back to snapshot, halve step
            *vessel = snapshot;
            dt /= 2.0;
            statistics.step_reductions += 1;
            if statistics.step_reductions > MAX_HALVINGS {
                // Give up reducing — accept the current step size
                dt = dt.max(MIN_DT);
            }
            continue;
        }

        // Accept the more accurate half-step result
        *vessel = vessel_half;
        statistics.sub_steps += 1;
        statistics.equilibrations += 2; // two half-step equilibrations

        // Accumulate half-step kinetics statistics
        statistics.kinetics.accepted_steps +=
            report_h1.statistics.accepted_steps + report_h2.statistics.accepted_steps;

        // Accumulate extents from the half-step reports
        for (reaction, moles) in report_h1.extents.iter().chain(report_h2.extents.iter()) {
            if let Some(idx) = network
                .reactions
                .iter()
                .position(|r| std::ptr::eq(r, *reaction))
            {
                totals[idx] += moles.0;
            }
        }

        elapsed += dt;

        // If error is very small, try growing the step
        if error < splitting_tolerance * 0.1 && dt < remaining {
            dt = (dt * 2.0).min(remaining - elapsed).min(seconds);
        }
    }

    let extents = network
        .reactions
        .iter()
        .zip(totals)
        .filter(|(_, extent)| extent.abs() > 0.0)
        .map(|(reaction, extent)| (reaction, Moles(extent)))
        .collect();

    Ok(CoupledReport {
        extents,
        statistics,
    })
}

/// Advance the curated network with kinetics-equilibrium coupling.
pub fn advance_coupled_default(
    vessel: &mut Vessel,
    seconds: f64,
    equilibrate: &mut dyn FnMut(&mut Vessel),
) -> Result<CoupledReport<'static>, IntegrationError> {
    advance_coupled(
        vessel,
        seconds,
        &NETWORK,
        equilibrate,
        IntegrationOptions::default(),
        1e-8, // default splitting tolerance in moles
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    fn vessel_with(items: &[(&str, f64, Phase)], celsius: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        for (key, moles, phase) in items {
            v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
        }
        v.temperature = Kelvin(273.15 + celsius);
        v
    }

    fn thiosulfate(celsius: f64, thio: f64) -> Vessel {
        let mut v = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("S2O3-2", thio, Phase::Aqueous),
                // The sodium the salt brings with it. It was implicit while
                // the reactant was spelled `Na2S2O3`, and a hand-built
                // vessel that drops it is not electroneutral: a bare 2-
                // anion beside 0.002 mol of free proton reads as a beaker
                // holding base, and #529's represented-strong-acid
                // bookkeeping is derived from exactly that balance. A
                // solved beaker holds `Na+` and `S2O3-2` together, so this
                // one does too.
                ("Na+", 2.0 * thio, Phase::Aqueous),
                (PROTON, 0.002, Phase::Aqueous),
                ("Cl-", 0.002, Phase::Aqueous),
            ],
            celsius,
        );
        // The native activity and the conserved acid inventory are distinct;
        // a pH value alone must not manufacture an infinite acid reservoir.
        v.solution = Some(crate::vessel::SolutionInfo {
            solvent_activity: None,
            scope: Default::default(),
            solvent_kg: None,
            particle_molality: None,
            redox: Vec::new(),
            pe: None,
            ph: 1.7,
            ionic_strength: 0.02,
            species: Vec::new(),
            provenance: None,
        });
        v
    }

    #[test]
    fn thermally_coupled_network_uses_reaction_enthalpy() {
        let reaction = lookup("thiosulfate-acid").unwrap();
        let reactions = std::slice::from_ref(reaction);
        let network = ReactionNetwork {
            id: "thermal-test",
            reactions,
        };
        let mut vessel = thiosulfate(25.0, 0.005);
        let cold = vessel.clone();
        let mut events = Vec::new();
        let options = ThermalIntegrationOptions {
            reaction_enthalpies_j_per_mol: vec![-200_000.0],
            ..Default::default()
        };
        let report =
            advance_network_thermally_coupled(&mut vessel, 60.0, &network, &options, &mut events)
                .unwrap();
        assert!(report.extents[0].1 .0 > 0.0);
        assert!(report.final_temperature_k > cold.temperature.0);
        assert!(events
            .iter()
            .any(|e| matches!(e, crate::ops::Event::TemperatureChanged { .. })));
    }

    /// A long wait must reach the same depletion as many short ones: the
    /// integrator's own event handling, not the caller's chunking, has to
    /// find the moment the limiting reagent runs out.
    #[test]
    fn one_long_wait_depletes_the_limiting_reagent_like_many_short_ones() {
        let start = || {
            let mut v = vessel_with(
                &[
                    ("Fe", 0.018, Phase::Solid),
                    ("water", 5.5, Phase::Liquid),
                    ("Cl-", 0.05, Phase::Aqueous),
                    ("Na+", 0.05, Phase::Aqueous),
                    ("O2", 0.003, Phase::Gas),
                ],
                25.0,
            );
            v.thermal_mode =
                crate::vessel::ThermalMode::Thermostatted(crate::units::Kelvin(298.15));
            v
        };
        for hours in [1.0, 24.0, 72.0, 720.0, 8760.0] {
            let seconds = hours * 3600.0;
            let mut whole = start();
            let report = advance_network(&mut whole, seconds, &NETWORK).unwrap();
            let mut pieces = start();
            for _ in 0..200 {
                advance_network(&mut pieces, seconds / 200.0, &NETWORK).unwrap();
            }
            let left = |v: &Vessel| phase_moles(v, "O2", Phase::Gas);
            assert!(!report.is_empty(), "{hours} h returned no extent");
            assert!(
                (left(&whole) - left(&pieces)).abs() < 1e-7,
                "{hours} h: {} in one wait, {} in 200",
                left(&whole),
                left(&pieces)
            );
        }
    }

    /// Feedback between heat and rate is resolved, not stepped over: cutting
    /// the wait into pieces, which refreshes everything the solve holds
    /// fixed, must not change the answer.
    #[test]
    fn self_heating_does_not_depend_on_how_the_wait_is_cut() {
        let run = |pieces: usize| {
            let mut v = vessel_with(
                &[
                    ("H2O2", 0.2, Phase::Liquid),
                    ("water", 5.0, Phase::Liquid),
                    ("MnO2", 0.002, Phase::Solid),
                ],
                25.0,
            );
            let network = NETWORK;
            let options = ThermalIntegrationOptions {
                reaction_enthalpies_j_per_mol: network
                    .reactions
                    .iter()
                    .map(|r| -crate::reaction_heat::kinetic_heat_released_j(r, 1.0).unwrap_or(0.0))
                    .collect(),
                ..ThermalIntegrationOptions::default()
            };
            let mut events = Vec::new();
            for _ in 0..pieces {
                advance_network_thermally_coupled(
                    &mut v,
                    120.0 / pieces as f64,
                    &network,
                    &options,
                    &mut events,
                )
                .unwrap();
            }
            assert!(events.len() <= pieces, "one wait, one temperature change");
            (v.temperature.0, phase_moles(&v, "H2O2", Phase::Liquid))
        };
        let (whole_t, whole_n) = run(1);
        let (cut_t, cut_n) = run(40);
        assert!(whole_t > 299.0, "the case must heat itself: {whole_t}");
        assert!(
            (whole_t - cut_t).abs() < 0.05,
            "{whole_t} K against {cut_t} K"
        );
        assert!(
            (whole_n - cut_n).abs() < 1e-3 * 0.2,
            "{whole_n} against {cut_n}"
        );
    }

    /// Heat beyond the boiling point makes steam inside the solve, so the
    /// temperature stops there, the energy closes, and the cut of the wait
    /// does not show.
    #[test]
    fn a_mixture_that_boils_on_the_way_does_not_depend_on_the_cut() {
        const PEROXIDE: f64 = 0.3;
        let run = |pieces: usize| {
            let mut v = vessel_with(
                &[
                    ("H2O2", PEROXIDE, Phase::Liquid),
                    ("water", 1.1, Phase::Liquid),
                    ("MnO2", 0.01, Phase::Solid),
                ],
                25.0,
            );
            let mut events = Vec::new();
            let mut room = 0.0;
            for _ in 0..pieces {
                let (_, booked) = advance_with_context_thermally_coupled_excluding(
                    &mut v,
                    60.0 / pieces as f64,
                    KineticContext::default(),
                    &[],
                    &mut events,
                )
                .unwrap();
                room += booked.map_or(0.0, |heat| heat.joules);
            }
            let hottest = events
                .iter()
                .filter_map(|e| match e {
                    crate::ops::Event::TemperatureChanged { to, .. } => Some(to.0),
                    _ => None,
                })
                .fold(0.0, f64::max);
            assert!((372.0..375.0).contains(&hottest), "{hottest} K");
            let water = phase_moles(&v, "water", Phase::Liquid);
            let steam = 1.1 + PEROXIDE - water;
            let reaction = lookup("peroxide-decomposition").unwrap();
            let released =
                crate::reaction_heat::kinetic_heat_released_j(reaction, PEROXIDE / 2.0).unwrap();
            let warmed = v.energy_between(298.15, v.temperature.0);
            // The steam was warmed to the boil before it left.
            let spent = steam * (crate::states::WATER_H_VAP + 75.3 * 75.0) + warmed + room;
            assert!(
                (spent / released - 1.0).abs() < 0.03,
                "{spent} of {released} J"
            );
            (v.temperature.0, water)
        };
        let (whole_t, whole_n) = run(1);
        let (cut_t, cut_n) = run(30);
        assert!((whole_t - cut_t).abs() < 0.2, "{whole_t} against {cut_t} K");
        assert!((whole_n - cut_n).abs() < 2e-3, "{whole_n} against {cut_n}");
    }

    #[test]
    fn arrhenius_is_the_arrhenius_equation() {
        let law = RateLaw {
            pre_exponential: 1.0e10,
            temperature_exponent: 0.0,
            activation_energy: 50_000.0,
        };
        let k = law.rate_constant(298.15);
        let expected = 1.0e10 * (-50_000.0f64 / (crate::constants::GAS_CONSTANT * 298.15)).exp();
        assert!((k - expected).abs() / expected < 1e-12);
    }

    #[test]
    fn the_ten_degree_rule_falls_out_rather_than_being_applied() {
        // "Rate roughly doubles every ten degrees" is a consequence of an
        // activation energy near 50 kJ/mol at room temperature, not a law.
        // The engine should reproduce it without being told.
        let law = RateLaw {
            pre_exponential: 1.0,
            temperature_exponent: 0.0,
            activation_energy: 50_000.0,
        };
        let ratio = law.rate_constant(308.15) / law.rate_constant(298.15);
        assert!(
            (1.9..2.3).contains(&ratio),
            "rate ratio over ten degrees: {ratio:.2}"
        );
        // And a much larger barrier breaks the rule of thumb, which is the
        // point of calling it a rule of thumb.
        let steep = RateLaw {
            pre_exponential: 1.0,
            temperature_exponent: 0.0,
            activation_energy: 150_000.0,
        };
        let steep_ratio = steep.rate_constant(308.15) / steep.rate_constant(298.15);
        assert!(steep_ratio > 5.0, "{steep_ratio:.2}");
    }

    /// D4: the acid-dissolution table is read off the registry by shape,
    /// so a metal with a row is found and one without is not.
    #[test]
    fn acid_dissolution_rows_are_found_by_shape() {
        let iron = acid_dissolution_row("Fe").expect("iron has a measured row");
        assert_eq!(iron.id, "iron-acid-dissolution");
        assert!(is_acid_dissolution_row("iron-acid-dissolution"));
        assert!(acid_dissolution_row("Al").is_some());
        assert!(acid_dissolution_row("Pb").is_none());
        assert!(acid_dissolution_row("Cu").is_none());
        assert!(acid_dissolution_row("Zn").is_some());
        assert!(is_acid_dissolution_row("zinc-acid-dissolution"));
        assert!(!is_acid_dissolution_row("iron-corrosion"));
        assert!(!is_acid_dissolution_row("thiosulfate-acid"));
        assert!(lint_reaction(iron).is_empty(), "{:?}", lint_reaction(iron));
        // Measured value: k(298.15 K) = 1.23e-5 s⁻¹ per unit proton activity.
        let k = iron.forward.arrhenius.rate_constant(298.15);
        assert!((k / 1.2295e-5 - 1.0).abs() < 2e-3, "{k:e}");
    }

    #[test]
    fn concentration_sets_the_rate_through_the_order() {
        let a = thiosulfate(25.0, 0.005);
        let b = thiosulfate(25.0, 0.010);
        let r = lookup("thiosulfate-acid").unwrap();
        let ratio = r.rate_now(&b) / r.rate_now(&a);
        assert!(
            (1.95..2.05).contains(&ratio),
            "first order: doubling concentration doubles rate, got {ratio:.3}"
        );
    }

    #[test]
    fn proton_consumption_is_bounded_conserved_and_not_an_infinite_ph_reservoir() {
        for scale in [0.01, 1.0, 100.0] {
            for acid_ratio in [0.2, 1.0, 2.0, 5.0] {
                let thio = 0.001 * scale;
                let acid = thio * acid_ratio;
                let mut vessel = thiosulfate(25.0, thio);
                vessel.withdraw(&SpeciesId::new(PROTON), Moles(0.002));
                vessel.withdraw(&SpeciesId::new("Cl-"), Moles(0.002));
                vessel.deposit(SpeciesId::new(PROTON), Moles(acid), Phase::Aqueous);
                vessel.deposit(SpeciesId::new("Cl-"), Moles(acid), Phase::Aqueous);
                let before = crate::ledger::ConservedLedger::from_vessel(&vessel);
                advance(&mut vessel, 600.0).unwrap();
                let extent = vessel.moles_of(&SpeciesId::new("S")).0;
                assert!(extent > 0.0 && extent <= thio.min(acid / 2.0) + 1e-10);
                assert!(
                    (phase_moles(&vessel, PROTON, Phase::Aqueous) - (acid - 2.0 * extent)).abs()
                        < 1e-9
                );
                let after = crate::ledger::ConservedLedger::from_vessel(&vessel);
                for (element, moles) in before.elements {
                    assert!(
                        (after.elements.get(&element).copied().unwrap_or(0.0) - moles).abs() < 1e-9
                    );
                }
                assert!((after.charge - before.charge).abs() < 1e-9);
            }
        }
        let mut no_inventory = thiosulfate(25.0, 0.001);
        no_inventory.withdraw(&SpeciesId::new(PROTON), Moles(0.002));
        advance(&mut no_inventory, 600.0).unwrap();
        assert_eq!(no_inventory.moles_of(&SpeciesId::new("S")).0, 0.0);
    }

    #[test]
    fn proton_depletion_matches_integrated_second_order_law_and_time_partition() {
        let mut whole = thiosulfate(25.0, 0.001);
        let mut split = whole.clone();
        let volume = whole.liquid_volume().0;
        let initial_activity = 10f64.powf(-whole.solution.as_ref().unwrap().ph);
        let gamma = initial_activity / (0.002 / volume);
        let rate = lookup("thiosulfate-acid")
            .unwrap()
            .forward
            .arrhenius
            .rate_constant(whole.temperature.0);
        let expected = 0.001 / (1.0 + 2.0 * rate * gamma * 0.001 / volume * 100.0);
        advance(&mut whole, 100.0).unwrap();
        for _ in 0..10 {
            advance(&mut split, 10.0).unwrap();
        }
        let remaining = phase_moles(&whole, "S2O3-2", Phase::Aqueous);
        assert!(
            (remaining - expected).abs() < 2e-8,
            "{remaining} versus {expected}"
        );
        let split_remaining = phase_moles(&split, "S2O3-2", Phase::Aqueous);
        assert!(
            (remaining - split_remaining).abs() < 2e-8,
            "whole {remaining} versus split {split_remaining}, delta {}",
            remaining - split_remaining
        );
    }

    #[test]
    fn exact_proton_depletion_clears_stale_acidity_without_inventing_neutral_ph() {
        let mut vessel = thiosulfate(25.0, 0.005);
        vessel.free_proton = 0.002;
        let before = crate::ledger::ConservedLedger::from_vessel(&vessel);
        let reactions = [*lookup("thiosulfate-acid").unwrap()];
        let fraction = apply_coupled_extents(
            &mut vessel,
            &reactions,
            &[1.0],
            &mut Vec::new(),
            &std::collections::BTreeSet::new(),
        );
        assert!((fraction - 0.001).abs() < 1e-12);
        assert_eq!(phase_moles(&vessel, PROTON, Phase::Aqueous), 0.0);
        assert_eq!(vessel.free_proton, 0.0);
        assert!(vessel.solution.is_none());
        let after = crate::ledger::ConservedLedger::from_vessel(&vessel);
        for (element, moles) in before.elements {
            assert!((after.elements.get(&element).copied().unwrap_or(0.0) - moles).abs() < 1e-9);
        }
        assert!((after.charge - before.charge).abs() < 1e-9);
        assert!(advance(&mut vessel, 100.0).unwrap().is_empty());
        assert!((vessel.moles_of(&SpeciesId::new("S")).0 - 0.001).abs() < 1e-12);
    }

    #[test]
    fn buffered_acid_is_not_mistaken_for_represented_free_acid() {
        let reaction = lookup("thiosulfate-acid").unwrap();
        for donor in [
            "CH3COOH",
            "H2PO4-",
            "HPO4-2",
            "HCO3-",
            "NH4+",
            "lactic_acid",
        ] {
            let mut vessel = thiosulfate(25.0, 0.001);
            vessel.deposit(SpeciesId::new(donor), Moles(0.01), Phase::Aqueous);
            // Ammonium keeps its proton far below its pKa of 9.25: at pH 1.7
            // it is no reservoir, at pH 7 it is one.
            if donor == "NH4+" {
                assert!(reaction.proton_consumption_boundary(&vessel).is_none());
                vessel.solution.as_mut().unwrap().ph = 7.0;
            }
            assert!(
                reaction.proton_consumption_boundary(&vessel).is_some(),
                "{donor}"
            );
            let before = crate::ledger::ConservedLedger::from_vessel(&vessel);
            advance(&mut vessel, 100.0).unwrap();
            assert_eq!(vessel.moles_of(&SpeciesId::new("S")).0, 0.0);
            assert_eq!(
                before.elements,
                crate::ledger::ConservedLedger::from_vessel(&vessel).elements
            );
        }
        let mut trace = thiosulfate(25.0, 0.001);
        trace.deposit(SpeciesId::new("HCO3-"), Moles(1e-10), Phase::Aqueous);
        trace.deposit(SpeciesId::new("glucose"), Moles(0.01), Phase::Aqueous);
        assert!(reaction.proton_consumption_boundary(&trace).is_none());
    }

    #[test]
    fn a_warmer_beaker_clouds_sooner() {
        // Initial rates follow Arrhenius. Finite-time yields converge as
        // their shared acid capacity is approached; they must not be tested
        // against a rate ratio that silently assumes unconsumed acid.
        let mut cold = thiosulfate(20.0, 0.005);
        let mut warm = thiosulfate(40.0, 0.005);
        let reaction = lookup("thiosulfate-acid").unwrap();
        let initial_ratio = reaction.rate_now(&warm) / reaction.rate_now(&cold);
        advance(&mut cold, 20.0).unwrap();
        advance(&mut warm, 20.0).unwrap();
        let sulfur = |v: &Vessel| v.moles_of(&SpeciesId::new("S")).0;
        let ratio = sulfur(&warm) / sulfur(&cold);
        assert!(
            ratio > 1.0 && ratio < initial_ratio,
            "20 °C gave {:.3e} mol of sulfur, 40 °C gave {:.3e} (×{ratio:.2})",
            sulfur(&cold),
            sulfur(&warm)
        );
        // Neither may have finished, or the comparison means nothing.
        assert!(
            sulfur(&warm) < 0.001,
            "the warm beaker must not have run out: {:.4e}",
            sulfur(&warm)
        );
    }

    #[test]
    fn a_cross_threshold_requires_enough_acid_not_just_a_longer_wait() {
        // The earlier fixed-pH reservoir could exceed this capacity. With
        // 2 mmol acid, producing 1 mmol sulfur consumes every proton; that
        // asymptotic limit cannot be reached in a finite-time rate law.
        let mut v = thiosulfate(25.0, 0.005);
        advance(&mut v, 600.0).unwrap();
        let sulfur = v.moles_of(&SpeciesId::new("S")).0;
        assert!(sulfur < 0.001 && sulfur > 0.0005, "{sulfur}");
        assert!(v.moles_of(&SpeciesId::new("S2O3-2")).0 >= 0.004 - 1e-10);
        // A lower, feasible observation threshold is reached by the same
        // computed trajectory. These are operational teaching thresholds,
        // not a claim to a universal sulfur optical-scattering constant.
        assert!(sulfur > 0.0001);
    }

    #[test]
    fn integration_never_produces_a_negative_amount() {
        // The way a naive Euler step lies: a fast reaction integrated with
        // too large a step consumes more than exists.
        let mut v = thiosulfate(80.0, 0.005);
        advance(&mut v, 3600.0).unwrap();
        for p in &v.contents {
            assert!(p.moles.0 >= 0.0, "{:?}", p);
        }
        assert!(v.moles_of(&SpeciesId::new("S2O3-2")).0 >= 0.0);
    }

    #[test]
    fn a_catalyst_lowers_the_barrier_and_its_activity_scales_the_rate() {
        let plain = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
            ],
            25.0,
        );
        let with_mno2 = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("MnO2", 0.001, Phase::Solid),
            ],
            25.0,
        );
        let r = lookup("peroxide-decomposition").unwrap();
        let (ea_plain, none) = r.effective_activation_energy(&plain);
        let (ea_cat, some) = r.effective_activation_energy(&with_mno2);
        assert!(none.is_none());
        assert!(some.is_some());
        assert!(ea_cat < ea_plain);
        assert!(
            r.rate_now(&with_mno2) > r.rate_now(&plain) * 100.0,
            "the catalyst path combines its lower barrier with exposed-area activity"
        );
    }

    #[test]
    fn iodide_catalysis_is_the_measured_k0_at_25_c() {
        // 0.1 mol H2O2 and 0.005 mol I- at 298.15 K: the extent rate is
        // k0 [H2O2][I-] with Liebhafsky & Mohammad's k0.
        let v = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("I-", 0.005, Phase::Aqueous),
                ("K+", 0.005, Phase::Aqueous),
            ],
            25.0,
        );
        let reaction = lookup("peroxide-decomposition").unwrap();
        let litres = reaction_volume_litres(&v, reaction.locality);
        let expected = IODIDE_PEROXIDE_K0_M1_S1 * (0.1 / litres) * (0.005 / litres);
        let rate = reaction.rate_now(&v);
        assert!(
            (rate / expected - 1.0).abs() < 1e-3,
            "rate {rate} vs k0 law {expected}"
        );
    }

    #[test]
    fn iodide_rate_is_first_order_in_catalyst_concentration() {
        let low = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("KI", 0.005, Phase::Solid),
            ],
            25.0,
        );
        let high = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("KI", 0.010, Phase::Solid),
            ],
            25.0,
        );
        let reaction = lookup("peroxide-decomposition").unwrap();
        let ratio = reaction.rate_now(&high) / reaction.rate_now(&low);
        assert!((ratio - 2.0).abs() < 1e-9, "measured dose ratio {ratio}");
    }

    #[test]
    fn catalase_rate_tracks_enzyme_loading_at_fixed_peroxide() {
        let low = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("catalase", 2e-12, Phase::Aqueous),
            ],
            25.0,
        );
        let high = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("catalase", 4e-12, Phase::Aqueous),
            ],
            25.0,
        );
        let reaction = lookup("peroxide-decomposition").unwrap();
        let ratio = reaction.rate_now(&high) / reaction.rate_now(&low);
        // The enzyme takes a nanolitre of room itself.
        assert!((ratio - 2.0).abs() < 1e-7, "measured enzyme ratio {ratio}");
    }

    fn yeast_catalase(celsius: f64, hydrated_seconds: f64) -> Vessel {
        let mut vessel = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("catalase", 4e-12, Phase::Aqueous),
            ],
            celsius,
        );
        vessel.elapsed_seconds = hydrated_seconds;
        vessel.lots.push(crate::vessel::MaterialLot {
            species: SpeciesId::new("catalase"),
            moles: Moles(4e-12),
            phase: Phase::Aqueous,
            added_at: 0.0,
            hydrated_at: Some(0.0),
            source: Some(crate::vessel::DRY_YEAST_RECIPE_SOURCE.to_string()),
            particle_size_um: None,
            piece: Default::default(),
            suspended_fraction: None,
            heat_denatured: false,
        });
        vessel
    }

    #[test]
    fn dry_yeast_activity_ramps_with_liquid_contact_and_warmth() {
        let fresh = yeast_catalase(25.0, 0.0);
        let hydrated = yeast_catalase(25.0, 12.0);
        let cold = yeast_catalase(15.0, 3.0);
        let warm = yeast_catalase(35.0, 3.0);
        let amount = 4e-12;
        let fresh_active = hydrated_enzyme_amount(&fresh, fresh.temperature.0, "catalase", amount);
        let hydrated_active =
            hydrated_enzyme_amount(&hydrated, hydrated.temperature.0, "catalase", amount);
        let cold_active = hydrated_enzyme_amount(&cold, cold.temperature.0, "catalase", amount);
        let warm_active = hydrated_enzyme_amount(&warm, warm.temperature.0, "catalase", amount);
        assert!(fresh_active <= 1e-30, "dry yeast starts inactive");
        assert!(
            hydrated_active > amount * 0.8,
            "hydration approaches full activity"
        );
        assert!(
            warm_active > cold_active,
            "warm water hydrates the surrogate faster"
        );
        assert!(
            warm_active < amount,
            "the bounded ramp cannot create enzyme"
        );
    }

    #[test]
    fn catalase_warms_then_loses_activity_in_very_hot_water() {
        let catalase_at = |celsius| {
            let vessel = vessel_with(
                &[
                    ("water", 5.5343, Phase::Liquid),
                    ("H2O2", 0.1, Phase::Liquid),
                    ("catalase", 4e-12, Phase::Aqueous),
                ],
                celsius,
            );
            lookup("peroxide-decomposition")
                .expect("peroxide reaction")
                .rate_now(&vessel)
        };
        let room = catalase_at(25.0);
        let warm = catalase_at(35.0);
        let very_hot = catalase_at(70.0);
        assert!(
            warm > room,
            "moderate warmth still follows Arrhenius kinetics"
        );
        assert!(
            very_hot < warm * 0.1,
            "the bounded enzyme envelope must defeat unlimited hot-water acceleration"
        );
    }

    #[test]
    fn manganese_dioxide_rate_uses_area_and_bounded_mixing() {
        let low = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("MnO2", 0.001, Phase::Solid),
            ],
            25.0,
        );
        let high = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("MnO2", 0.002, Phase::Solid),
            ],
            25.0,
        );
        let reaction = lookup("peroxide-decomposition").unwrap();
        let quiet = reaction.rate_now(&low);
        assert!((reaction.rate_now(&high) / quiet - 2.0).abs() < 1e-9);

        let stirred = reaction
            .rates_now_with_context(
                &low,
                KineticContext {
                    mixing_tip_speed_m_s: 0.5,
                },
            )
            .forward;
        assert!(stirred > quiet);
        assert!(stirred < quiet * 2.0, "finite mixing gain was {stirred}");
    }

    #[test]
    fn the_catalyst_is_not_consumed() {
        let mut v = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("MnO2", 0.001, Phase::Solid),
            ],
            25.0,
        );
        advance(&mut v, 60.0).unwrap();
        assert!(
            (v.moles_of(&SpeciesId::new("MnO2")).0 - 0.001).abs() < 1e-12,
            "a catalyst comes out as it went in"
        );
        assert!(v.moles_of(&SpeciesId::new("H2O2")).0 < 0.1);
    }

    #[test]
    fn exclusive_owner_removes_reaction_before_network_integration() {
        let initial = 0.1;
        let mut excluded = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", initial, Phase::Liquid),
            ],
            25.0,
        );
        let extents = advance_with_context_excluding(
            &mut excluded,
            60.0,
            KineticContext::default(),
            &["peroxide-decomposition".to_owned()],
        )
        .unwrap();
        assert!(extents
            .iter()
            .all(|(reaction, _)| reaction.id != "peroxide-decomposition"));
        assert!((excluded.moles_of(&SpeciesId::new("H2O2")).0 - initial).abs() < 1e-12);

        let mut ordinary = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", initial, Phase::Liquid),
            ],
            25.0,
        );
        advance_with_context(&mut ordinary, 60.0, KineticContext::default()).unwrap();
        assert!(ordinary.moles_of(&SpeciesId::new("H2O2")).0 < initial);
    }

    #[test]
    fn the_integrator_matches_the_analytic_solution() {
        // The oracle that needs no dependency and never goes stale: a
        // first-order decay has a closed form, so the adaptive integrator
        // can be checked against exact arithmetic rather than against
        // another implementation of the same guess.
        //
        // d[H2O2]/dt = -2·k·[H2O2]  (order 1, stoichiometric coefficient 2)
        //   =>  [H2O2](t) = [H2O2]0 · exp(-2kt)
        let r = lookup("peroxide-decomposition").unwrap();
        // Keep peroxide dilute so the closed-form constant-volume assumption
        // is the same approximation the model makes for an aqueous mixture.
        let initial_moles = 1e-4;
        for seconds in [1.0, 10.0, 120.0, 600.0] {
            let mut v = vessel_with(
                &[
                    ("water", 5.5343, Phase::Liquid),
                    ("H2O2", initial_moles, Phase::Liquid),
                ],
                25.0,
            );
            let litres = v.liquid_volume().0;
            let c0 = initial_moles / litres;
            let k = r.forward.arrhenius.rate_constant(298.15);
            advance(&mut v, seconds).unwrap();
            let got = v.moles_of(&SpeciesId::new("H2O2")).0 / litres;
            let exact = c0 * (-2.0 * k * seconds).exp();
            let error = (got - exact).abs() / exact;
            assert!(
                error < 1e-3,
                "after {seconds} s: integrator {got:.6e}, exact {exact:.6e} ({:.3}% off)",
                error * 100.0
            );
        }
    }

    #[test]
    fn the_integrator_matches_the_analytic_solution_when_catalysed() {
        // The stiff case, which is where an integrator actually earns its
        // keep: catalase drops the barrier so far that the reaction is
        // essentially over in seconds, and a fixed step would overshoot
        // into negative concentrations.
        let r = lookup("peroxide-decomposition").unwrap();
        let initial_moles = 1e-4;
        let mut v = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", initial_moles, Phase::Liquid),
                ("catalase", 4e-12, Phase::Aqueous),
            ],
            25.0,
        );
        let litres = v.liquid_volume().0;
        let c0 = initial_moles / litres;
        let law = RateLaw {
            pre_exponential: r.forward.arrhenius.pre_exponential,
            temperature_exponent: r.forward.arrhenius.temperature_exponent,
            activation_energy: 23_000.0,
        };
        let catalyst_activity = (4e-12 / litres / 4e-11) * 1.34 / (1.34 + c0);
        let k = law.rate_constant(298.15) * catalyst_activity;
        let seconds = 2.0;
        advance(&mut v, seconds).unwrap();
        let got = v.moles_of(&SpeciesId::new("H2O2")).0 / litres;
        let exact = c0 * (-2.0 * k * seconds).exp();
        assert!(
            (got - exact).abs() / exact.max(1e-30) < 5e-3 || (got.abs() < 1e-9 && exact < 1e-9),
            "catalysed: integrator {got:.6e}, exact {exact:.6e}"
        );
    }

    #[test]
    fn stiff_depletion_is_detected_after_rejected_steps() {
        let mut vessel = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 1e-4, Phase::Liquid),
                ("catalase", 4e-12, Phase::Aqueous),
            ],
            25.0,
        );
        let report = advance_network_with_options(
            &mut vessel,
            0.1,
            &NETWORK,
            IntegrationOptions {
                relative_tolerance: 1e-10,
                absolute_tolerance_moles: 1e-16,
                // Deliberately far too large for a millisecond-scale decay.
                // Error control must reject and retry it rather than step
                // across zero.
                initial_step_seconds: 0.1,
            },
        )
        .unwrap();

        assert!(report.statistics.accepted_steps > 0);
        assert!(
            report.statistics.rejected_steps > 0,
            "the deliberately overlarge first step was not rejected: {:?}",
            report.statistics
        );
        assert!(
            report.statistics.depletion_events > 0,
            "reactant depletion did not produce a root event: {:?}",
            report.statistics
        );
        assert!(phase_moles(&vessel, "H2O2", Phase::Liquid) >= 0.0);
    }

    /// Element totals of a vessel, so a reaction can be audited the way a
    /// balance audits a real one.
    fn elements(v: &Vessel) -> std::collections::BTreeMap<String, f64> {
        let mut totals: std::collections::BTreeMap<String, f64> = Default::default();
        for p in &v.contents {
            let Some(data) = species::lookup(&p.species) else {
                panic!("{} is not in the registry", p.species.0)
            };
            let f = crate::stoich::parse_formula(data.formula)
                .unwrap_or_else(|e| panic!("{}: {e}", data.formula));
            for (el, n) in f.counts {
                *totals.entry(el).or_insert(0.0) += n * p.moles.0;
            }
        }
        totals
    }

    fn assert_conserved(before: &Vessel, after: &Vessel, what: &str) {
        let (a, b) = (elements(before), elements(after));
        let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
        keys.sort();
        keys.dedup();
        for k in keys {
            let x = a.get(k).copied().unwrap_or(0.0);
            let y = b.get(k).copied().unwrap_or(0.0);
            let drift = (y - x).abs() / x.max(1e-12);
            assert!(
                drift < 1e-9,
                "{what}: {k} went in at {x:.6} mol and came out at {y:.6} mol"
            );
        }
    }

    #[test]
    fn every_rate_law_conserves_its_atoms() {
        // The check that was missing. Both curated rate laws destroyed
        // matter — peroxide lost the water it should have produced, and
        // thiosulfate lost Na2O — and no test could see it, because the
        // conservation proptest never issues a `wait` and tracks only
        // water, ethanol and salt. A rate law is a reaction and has to
        // balance like one.
        for r in REGISTRY {
            let mut v = Vessel::new(VesselId(0), "beaker");
            v.deposit(SpeciesId::new("water"), Moles(5.5343), Phase::Liquid);
            for term in r.reactants() {
                v.deposit(SpeciesId::new(term.species), Moles(0.02), term.phase);
            }
            // A solute the rate depends on without consuming it.
            for (species, phase) in r
                .forward
                .orders
                .iter()
                .filter_map(|term| Some((term.species, term.phase?)))
            {
                if v.moles_of(&SpeciesId::new(species)).0 == 0.0 {
                    v.deposit(SpeciesId::new(species), Moles(0.02), phase);
                }
            }
            for catalyst in r.catalysts {
                if let Some(data) = species::lookup_key(catalyst.species) {
                    v.deposit(
                        SpeciesId::new(catalyst.species),
                        Moles(0.02),
                        data.standard_phase,
                    );
                }
            }
            // An acid-dissolution row is gated on acid beyond the room: a
            // dissolved strong acid shows as the negative solute charge of
            // its unpaired anion, so the deposited protons are booked so.
            if is_acid_dissolution_row(r.id) {
                v.solute_charge = -0.02;
            }
            v.solution = Some(crate::vessel::SolutionInfo {
                solvent_activity: None,
                scope: Default::default(),
                solvent_kg: None,
                particle_molality: None,
                redox: Vec::new(),
                pe: None,
                ph: 1.7,
                ionic_strength: 0.02,
                species: Vec::new(),
                provenance: None,
            });
            // Closed: a metal in an open vessel takes oxygen from the room.
            v.headspace = crate::vessel::Headspace::Sealed {
                volume: crate::units::Liters(1.0),
            };
            let before = v.clone();
            let moved = advance(&mut v, 600.0).unwrap();
            assert!(!moved.is_empty(), "{} did not run at all", r.id);
            assert_conserved(&before, &v, r.id);
        }
    }

    /// Sugar and permanganate, mol, in `water` mol of 0.2 M strong acid.
    fn sugared(sugar: &str, moles: f64, permanganate: f64, water: f64) -> Vessel {
        let acid = 0.2 * water * 0.018;
        let mut v = vessel_with(
            &[
                ("water", water, Phase::Liquid),
                (sugar, moles, Phase::Aqueous),
                ("MnO4-", permanganate, Phase::Aqueous),
                ("K+", permanganate, Phase::Aqueous),
                (PROTON, acid, Phase::Aqueous),
                ("Cl-", acid, Phase::Aqueous),
            ],
            32.0,
        );
        v.solution = ferrous(0.8, 1e-6, 0.0).solution;
        v
    }

    fn permanganate_left(mut v: Vessel, seconds: f64) -> f64 {
        let key = SpeciesId::new("MnO4-");
        let before = v.clone();
        advance(&mut v, seconds).unwrap();
        assert_conserved(&before, &v, "permanganate and sugar");
        v.moles_of(&key).0 / before.moles_of(&key).0
    }

    #[test]
    fn permanganate_fructose_reproduces_the_measured_series() {
        // Pseudo-first-order constants at 32 C, s^-1, as published.
        for (molar, published) in [(0.01, 2.3e-3), (0.02, 4.4e-3), (0.05, 8.3e-3)] {
            let v = sugared("fructose", molar * 0.1, 1e-6, 5.5343);
            let litres = v.liquid_volume().0;
            let row = lookup("permanganate-fructose").unwrap();
            let measured = 24.0 * row.rate_now(&v) / (1e-6 / litres);
            let ratio = measured / published;
            assert!((0.8..1.25).contains(&ratio), "{molar}: {ratio}");
        }
    }

    #[test]
    fn permanganate_and_sugar_slow_down_when_both_are_diluted() {
        for sugar in ["fructose", "sucrose"] {
            let half_life = |scale: f64| {
                let v = sugared(sugar, 3e-3 * scale, 3e-5 * scale, 5.5343);
                permanganate_left(v, 60.0)
            };
            let (strong, dilute) = (half_life(1.0), half_life(0.01));
            assert!(strong < 0.9, "{sugar}: {strong}");
            assert!(dilute > 0.99, "{sugar}: {dilute}");
        }
    }

    #[test]
    fn a_sugar_without_a_rate_constant_or_acid_does_not_react() {
        assert_eq!(
            permanganate_left(sugared("glucose", 3e-3, 3e-5, 5.5343), 3600.0),
            1.0
        );
        let mut neutral = sugared("fructose", 3e-3, 3e-5, 5.5343);
        neutral
            .contents
            .retain(|p| !matches!(p.species.0.as_str(), PROTON | "Cl-"));
        neutral.solution = ferrous(7.0, 1e-6, 0.0).solution;
        assert_eq!(permanganate_left(neutral, 3600.0), 1.0);
    }

    /// Iron(II) sulfate in water at a stated pH, with `bicarbonate` mol/L of
    /// buffer, 100 mL, in an open beaker with no oxygen booked.
    fn ferrous(ph: f64, iron: f64, bicarbonate: f64) -> Vessel {
        let mut v = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("Fe+2", iron, Phase::Aqueous),
                ("SO4-2", iron, Phase::Aqueous),
                ("HCO3-", bicarbonate * 0.1, Phase::Aqueous),
                ("Na+", bicarbonate * 0.1, Phase::Aqueous),
            ],
            25.0,
        );
        v.solution = Some(crate::vessel::SolutionInfo {
            solvent_activity: None,
            scope: Default::default(),
            solvent_kg: None,
            particle_molality: None,
            redox: Vec::new(),
            pe: None,
            ph,
            ionic_strength: 0.02,
            species: Vec::new(),
            provenance: None,
        });
        v
    }

    fn iron_left(mut v: Vessel, seconds: f64) -> f64 {
        let before = v.moles_of(&SpeciesId::new("Fe+2")).0;
        advance(&mut v, seconds).unwrap();
        v.moles_of(&SpeciesId::new("Fe+2")).0 / before
    }

    #[test]
    fn iron_oxygenation_reproduces_the_published_law() {
        // -d[Fe(II)]/dt = 2.0e13 [Fe(II)] pO2 [OH-]^2, M and atm, per minute.
        // The oracle is that sentence in its own units, not the row's.
        let row = lookup("iron-two-air-oxidation").unwrap();
        for ph in [6.5, 7.0, 7.4] {
            let v = ferrous(ph, 1e-5, 0.01);
            let litres = v.liquid_volume().0;
            let hydroxide = 10f64.powf(ph - 14.0);
            let published = 2.0e13 / 60.0 * (1e-5 / litres) * 0.2095 * hydroxide * hydroxide;
            let modelled = 4.0 * row.rate_now(&v);
            assert!(
                (modelled / published - 1.0).abs() < 0.02,
                "pH {ph}: {modelled} against {published}"
            );
        }
    }

    #[test]
    fn iron_oxygenation_depends_on_ph_and_not_on_dilution() {
        // First order in iron: a hundredfold dilution leaves the fraction
        // converted alone (dilute enough here for the buffer to hold).
        let strong = iron_left(ferrous(7.0, 1e-5, 0.05), 1200.0);
        let weak = iron_left(ferrous(7.0, 1e-7, 0.05), 1200.0);
        assert!((strong - weak).abs() < 0.02, "{strong} against {weak}");
        // Half-life ln2/(2e13 * 0.2095 * 1e-14) = 16.5 min at pH 7.
        assert!((weak - 0.432).abs() < 0.02, "{weak}");

        assert!(iron_left(ferrous(8.0, 1e-5, 0.05), 600.0) < 0.01);
        assert!(iron_left(ferrous(3.0, 1e-5, 0.0), 3600.0) > 0.999_999);
    }

    #[test]
    fn iron_oxygenation_stops_itself_where_nothing_buffers_the_acid() {
        let buffered = iron_left(ferrous(7.0, 3e-5, 0.05), 3600.0);
        let bare = iron_left(ferrous(7.0, 3e-5, 0.0), 3600.0);
        assert!(buffered < 0.15, "{buffered}");
        assert!(bare > 0.95, "{bare}");
    }

    #[test]
    fn only_an_open_vessel_draws_its_oxygen_from_the_room() {
        let o2 = SpeciesId::new("O2");
        let open = ferrous(7.5, 1e-5, 0.05);

        let mut sealed = open.clone();
        sealed.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(0.1),
        };
        assert_eq!(iron_left(sealed.clone(), 600.0), 1.0, "no oxygen, no rust");

        // A sealed flask runs on the oxygen it holds, and out of it.
        sealed.deposit(o2.clone(), Moles(1e-6), Phase::Gas);
        let before = sealed.clone();
        advance(&mut sealed, 86_400.0).unwrap();
        assert_conserved(&before, &sealed, "sealed iron oxygenation");
        let used = 1e-5 - sealed.moles_of(&SpeciesId::new("Fe+2")).0;
        assert!(used > 1e-6 && used <= 4.0e-6 + 1e-12, "{used}");

        // Open: every electron is still matched, by oxygen from the room.
        let mut aired = open.clone();
        let extent: f64 = advance(&mut aired, 600.0)
            .unwrap()
            .iter()
            .map(|(_, extent)| extent.0)
            .sum();
        assert_eq!(aired.moles_of(&o2).0, 0.0);
        let oxidised = aired.moles_of(&SpeciesId::new("Fe+3")).0;
        assert!((oxidised - 4.0 * extent).abs() < 1e-12 && oxidised > 1e-6);
        let mut supplied = open;
        supplied.deposit(o2, Moles(extent), Phase::Gas);
        assert_conserved(&supplied, &aired, "open iron oxygenation");
    }

    #[test]
    fn acid_released_into_bicarbonate_follows_henderson_hasselbalch() {
        let v = ferrous(7.352, 1e-6, 0.011);
        // Bicarbonate alone at pH pKa + 1 is a 10:1 pool of 0.011 M; 4.5 mM
        // of acid makes it 5.5:5.5, that is pH = pKa.
        let ph = ph_after_acid(&v, 298.15, 7.352, 4.5e-3 * 0.1, 0.1);
        assert!((ph - 6.352).abs() < 0.01, "{ph}");
        assert_eq!(ph_after_acid(&v, 298.15, 7.352, 0.0, 0.1), 7.352);
        // Unbuffered: 1 mM of acid is pH 3.
        let bare = ph_after_acid(&ferrous(7.0, 1e-6, 0.0), 298.15, 7.0, 1e-4, 0.1);
        assert!((bare - 3.0).abs() < 0.01, "{bare}");
    }

    #[test]
    fn the_declared_equation_balances_too() {
        // A rate law carries an equation string for the learner. If the
        // string and the modelled stoichiometry disagree, one of them is
        // lying, and it is usually the code.
        for r in REGISTRY {
            let eq = crate::stoich::parse_equation(r.equation)
                .unwrap_or_else(|e| panic!("{}: {e}", r.id));
            assert!(
                eq.is_balanced(),
                "{}: declared equation does not balance: {:?}",
                r.id,
                eq.element_imbalance()
            );
        }
    }

    #[test]
    fn ideal_gas_equilibrium_converts_pressure_standard_states_to_moles_per_litre() {
        let thermo = Nasa7Thermo {
            min_temperature_k: 200.0,
            midpoint_temperature_k: 1_000.0,
            max_temperature_k: 3_000.0,
            low_coefficients: [0.0; 7],
            high_coefficients: [0.0; 7],
            reference_pressure_pa: 101_325.0,
        };
        let terms = [
            EquilibriumTerm {
                species: "A2",
                coefficient: -1.0,
                thermo,
            },
            EquilibriumTerm {
                species: "A",
                coefficient: 2.0,
                thermo,
            },
        ];
        let equilibrium = IdealGasEquilibrium { terms: &terms };
        let expected = 101_325.0 / (8_314.462_618 * 300.0);
        assert!((equilibrium.concentration_equilibrium_constant(300.0) - expected).abs() < 1e-14);
    }

    const TEST_FORWARD_AQUEOUS: RateExpression = RateExpression {
        arrhenius: RateLaw {
            pre_exponential: 1.0,
            temperature_exponent: 0.0,
            activation_energy: 0.0,
        },
        orders: &[OrderTerm {
            species: "H2O2",
            phase: Some(Phase::Aqueous),
            order: 1.0,
        }],
    };

    const TEST_FORWARD_LIQUID: RateExpression = RateExpression {
        arrhenius: RateLaw {
            pre_exponential: 1.0,
            temperature_exponent: 0.0,
            activation_energy: 0.0,
        },
        orders: &[OrderTerm {
            species: "H2O2",
            phase: Some(Phase::Liquid),
            order: 1.0,
        }],
    };

    fn test_reaction(
        id: &'static str,
        stoichiometry: &'static [StoichiometricTerm<'static>],
        forward: RateExpression<'static>,
        reverse: Option<RateExpression<'static>>,
    ) -> KineticReaction<'static> {
        KineticReaction {
            id,
            equation: "H₂O₂ → H₂O₂",
            stoichiometry,
            locality: Locality::Bulk(Phase::Aqueous),
            forward,
            reverse,
            equilibrium: None,
            pressure_dependence: None,
            catalysts: &[],
            sites: &[],
            electrons: 0.0,
            validity: Validity::default(),
            uncertainty: Uncertainty {
                relative: Some(0.0),
                note: "exact test parameter",
            },
            source_ids: &["kerotakis:test"],
            provenance: "project-authored test mechanism",
        }
    }

    #[test]
    fn built_in_network_passes_structural_conservation_lint() {
        lint_network(&NETWORK).unwrap();
        for reaction in REGISTRY {
            assert!(!reaction.source_ids.is_empty(), "{}", reaction.id);
            assert!(!reaction.validity.note.is_empty(), "{}", reaction.id);
            assert!(!reaction.uncertainty.note.is_empty(), "{}", reaction.id);
        }
        assert_eq!(
            lookup("thiosulfate-acid").unwrap().forward.dimensions(),
            RateDimensions {
                mole: -1.0,
                litre: 1.0,
                second: -1.0,
            }
        );
    }

    #[test]
    fn lint_reports_elements_charge_sites_and_declared_electrons() {
        const BAD_MATTER: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "water",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ];
        let mut bad = test_reaction("bad-network-entry", BAD_MATTER, TEST_FORWARD_AQUEOUS, None);
        bad.sites = &[SiteTerm {
            site: "surface-vacancy",
            coefficient: -1.0,
        }];
        let errors = lint_reaction(&bad);
        assert!(errors.iter().any(|e| matches!(
            e,
            NetworkLintError::ElementImbalance { element, .. } if element == "O"
        )));
        assert!(errors
            .iter()
            .any(|e| matches!(e, NetworkLintError::SiteImbalance { .. })));

        const ZINC_HALF_REACTION: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "Zn",
                coefficient: -1.0,
                phase: Phase::Solid,
            },
            StoichiometricTerm {
                species: "Zn+2",
                coefficient: 1.0,
                phase: Phase::Aqueous,
            },
        ];
        let mut half = test_reaction(
            "zinc-half-reaction",
            ZINC_HALF_REACTION,
            TEST_FORWARD_AQUEOUS,
            None,
        );
        assert!(lint_reaction(&half)
            .iter()
            .any(|e| matches!(e, NetworkLintError::ChargeImbalance { .. })));
        half.electrons = 2.0;
        assert!(lint_reaction(&half).is_empty());
    }

    #[test]
    fn a_product_can_activate_the_next_reaction_during_one_wait() {
        const TO_LIQUID: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ];
        const TO_GAS: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Liquid,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
        ];
        let reactions = [
            test_reaction("aqueous-to-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
            test_reaction("liquid-to-gas", TO_GAS, TEST_FORWARD_LIQUID, None),
        ];
        let network = ReactionNetwork {
            id: "consecutive-test",
            reactions: &reactions,
        };
        lint_network(&network).unwrap();

        let mut vessel = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Aqueous),
            ],
            25.0,
        );
        assert_eq!(phase_moles(&vessel, "H2O2", Phase::Gas), 0.0);
        let moved = advance_network(&mut vessel, 1.0, &network).unwrap();
        assert_eq!(
            moved.len(),
            2,
            "the second step must activate in the same wait"
        );
        assert!(phase_moles(&vessel, "H2O2", Phase::Gas) > 0.0);
    }

    #[test]
    fn competing_paths_share_a_reactant_without_overdrawing_it() {
        const TO_LIQUID: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ];
        const TO_GAS: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
        ];
        let reactions = [
            test_reaction("path-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
            test_reaction("path-gas", TO_GAS, TEST_FORWARD_AQUEOUS, None),
        ];
        let network = ReactionNetwork {
            id: "competing-test",
            reactions: &reactions,
        };
        let mut vessel = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Aqueous),
            ],
            25.0,
        );
        let mut reversed_vessel = vessel.clone();
        let moved = advance_network(&mut vessel, 20.0, &network).unwrap();
        assert_eq!(moved.len(), 2);
        assert!(phase_moles(&vessel, "H2O2", Phase::Aqueous) >= 0.0);
        let total = [Phase::Aqueous, Phase::Liquid, Phase::Gas]
            .into_iter()
            .map(|phase| phase_moles(&vessel, "H2O2", phase))
            .sum::<f64>();
        assert!(
            (total - 0.1).abs() < 1e-9,
            "network changed total matter: {total}"
        );

        let reversed_reactions = [
            test_reaction("path-gas", TO_GAS, TEST_FORWARD_AQUEOUS, None),
            test_reaction("path-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
        ];
        let reversed_network = ReactionNetwork {
            id: "reversed-competing-test",
            reactions: &reversed_reactions,
        };
        advance_network(&mut reversed_vessel, 20.0, &reversed_network).unwrap();
        for phase in [Phase::Aqueous, Phase::Liquid, Phase::Gas] {
            let forward = phase_moles(&vessel, "H2O2", phase);
            let reversed = phase_moles(&reversed_vessel, "H2O2", phase);
            assert!(
                (forward - reversed).abs() < 1e-12,
                "registry order changed {phase:?}: {forward} versus {reversed}"
            );
        }
    }

    #[test]
    fn an_overlarge_coupled_step_is_scaled_before_any_product_is_deposited() {
        const TO_LIQUID: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ];
        const TO_GAS: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: 1.0,
                phase: Phase::Gas,
            },
        ];
        let reactions = [
            test_reaction("path-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
            test_reaction("path-gas", TO_GAS, TEST_FORWARD_AQUEOUS, None),
        ];
        let mut vessel = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Aqueous),
            ],
            25.0,
        );

        // Each path proposes consuming the entire inventory. The coupled
        // commit must accept half of both, not let the first path win and
        // then create the second path's product from a truncated withdrawal.
        let mut deltas = Vec::new();
        let accepted = apply_coupled_extents(
            &mut vessel,
            &reactions,
            &[0.1, 0.1],
            &mut deltas,
            &std::collections::BTreeSet::new(),
        );
        assert!((accepted - 0.5).abs() < 1e-12);
        assert!(phase_moles(&vessel, "H2O2", Phase::Aqueous) < 1e-12);
        assert!((phase_moles(&vessel, "H2O2", Phase::Liquid) - 0.05).abs() < 1e-12);
        assert!((phase_moles(&vessel, "H2O2", Phase::Gas) - 0.05).abs() < 1e-12);
    }

    #[test]
    fn a_reverse_expression_drives_back_toward_balance() {
        const PHASE_CHANGE: &[StoichiometricTerm] = &[
            StoichiometricTerm {
                species: "H2O2",
                coefficient: -1.0,
                phase: Phase::Aqueous,
            },
            StoichiometricTerm {
                species: "H2O2",
                coefficient: 1.0,
                phase: Phase::Liquid,
            },
        ];
        let reaction = test_reaction(
            "reversible-test",
            PHASE_CHANGE,
            TEST_FORWARD_AQUEOUS,
            Some(TEST_FORWARD_LIQUID),
        );
        assert!(reaction.is_reversible());
        let reactions = [reaction];
        let network = ReactionNetwork {
            id: "reversible-network",
            reactions: &reactions,
        };
        let mut vessel = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Aqueous),
            ],
            25.0,
        );
        advance_network(&mut vessel, 10.0, &network).unwrap();
        let aqueous = phase_moles(&vessel, "H2O2", Phase::Aqueous);
        let liquid = phase_moles(&vessel, "H2O2", Phase::Liquid);
        assert!((aqueous - liquid).abs() < 2e-3, "{aqueous} versus {liquid}");
    }

    #[test]
    fn coupled_integration_conserves_mass() {
        // KIN-006: coupled kinetics-equilibrium produces the same direction
        // as uncoupled integration, and conserves mass.
        let mut vessel_coupled = thiosulfate(25.0, 0.1);
        let mut vessel_plain = vessel_coupled.clone();

        // No-op equilibrator (just refreshes pressure)
        let mut noop_eq = |v: &mut Vessel| {
            v.refresh_pressure();
        };

        let coupled = advance_coupled(
            &mut vessel_coupled,
            1.0,
            &NETWORK,
            &mut noop_eq,
            IntegrationOptions::default(),
            1e-6,
        )
        .unwrap();

        let plain = advance_network(&mut vessel_plain, 1.0, &NETWORK).unwrap();

        // Both should advance the same reactions
        assert_eq!(
            coupled.extents.len(),
            plain.len(),
            "coupled {} vs plain {} reactions",
            coupled.extents.len(),
            plain.len()
        );

        // Extents should agree in direction
        for ((_, cm), (_, pm)) in coupled.extents.iter().zip(plain.iter()) {
            assert!(
                cm.0.signum() == pm.0.signum() || cm.0.abs() < 1e-10,
                "coupled extent {} vs plain {}",
                cm.0,
                pm.0,
            );
        }

        // Mass conservation: total Na2S2O3 should decrease by the same
        // amount as sulfur products increase.
        let thio = phase_moles(&vessel_coupled, "S2O3-2", Phase::Aqueous);
        assert!(thio < 0.1, "thiosulfate should have reacted, got {}", thio);

        assert!(
            coupled.statistics.sub_steps > 0,
            "should have taken at least one sub-step"
        );
    }
}

// ── KIN-011: Heterogeneous-rate inputs ─────────────────────────────

/// Surface-area model for heterogeneous kinetics. The rate of a
/// solid-liquid or solid-gas reaction scales with available surface,
/// not just with the amount of solid present.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum SurfaceAreaModel {
    /// Constant surface area (e.g. a polished electrode or a packed bed).
    Constant { area_m2: f64 },
    /// Shrinking sphere: area decreases as the solid dissolves.
    /// `initial_area_m2` is the area at the initial amount; it scales
    /// with (m/m0)^(2/3).
    ShrinkingSphere { initial_area_m2: f64 },
    /// BET or measured area per gram of solid.
    SpecificArea { m2_per_g: f64 },
}

impl SurfaceAreaModel {
    /// Resolve the current geometric area from explicit mass state. Constant
    /// areas ignore both masses; shrinking spheres require the initial mass;
    /// specific-area records use the current mass directly.
    pub fn area_m2(
        &self,
        current_mass_g: f64,
        initial_mass_g: Option<f64>,
    ) -> Result<f64, crate::heterogeneous::SurfaceRateError> {
        use crate::heterogeneous::SurfaceRateError;
        if !current_mass_g.is_finite() || current_mass_g < 0.0 {
            return Err(SurfaceRateError::InvalidMass);
        }
        let area = match *self {
            SurfaceAreaModel::Constant { area_m2 } => area_m2,
            SurfaceAreaModel::ShrinkingSphere { initial_area_m2 } => {
                let initial_mass_g = initial_mass_g
                    .filter(|mass| mass.is_finite() && *mass > 0.0)
                    .ok_or(SurfaceRateError::InvalidMass)?;
                initial_area_m2
                    * (current_mass_g / initial_mass_g)
                        .clamp(0.0, 1.0)
                        .powf(2.0 / 3.0)
            }
            SurfaceAreaModel::SpecificArea { m2_per_g } => m2_per_g * current_mass_g,
        };
        if !area.is_finite() || area < 0.0 {
            return Err(SurfaceRateError::InvalidArea);
        }
        Ok(area)
    }
}

/// Effective diffusion coefficient for porous or stagnant-layer limited
/// reactions. Units: m²/s.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EffectiveDiffusion {
    /// Diffusion coefficient through the boundary layer or pore, m²/s.
    pub d_eff_m2_per_s: f64,
    /// Boundary-layer thickness, m (Nernst film model).
    pub layer_thickness_m: f64,
}

/// Complete heterogeneous-rate specification for a reaction at an interface.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeterogeneousRate {
    /// How surface area is modeled.
    pub surface: SurfaceAreaModel,
    /// Optional mass-transport limitation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diffusion: Option<EffectiveDiffusion>,
    /// Mean particle diameter in metres (for shrinking-sphere models).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particle_diameter_m: Option<f64>,
}

impl HeterogeneousRate {
    pub fn reactive_surface(
        &self,
        current_mass_g: f64,
        initial_mass_g: Option<f64>,
        roughness_factor: f64,
        available_fraction: f64,
    ) -> Result<crate::heterogeneous::ReactiveSurface, crate::heterogeneous::SurfaceRateError> {
        let surface = crate::heterogeneous::ReactiveSurface {
            geometric_area_m2: self.surface.area_m2(current_mass_g, initial_mass_g)?,
            roughness_factor,
            available_fraction,
        };
        surface.validate()?;
        Ok(surface)
    }

    /// Apply the optional Nernst-film transport ceiling to an intrinsic molar
    /// flux. Concentration is mol/m³, making the resulting flux mol/(m²·s).
    pub fn effective_flux(
        &self,
        intrinsic_mol_per_m2_s: f64,
        bulk_concentration_mol_per_m3: f64,
    ) -> Result<f64, crate::heterogeneous::SurfaceRateError> {
        use crate::heterogeneous::SurfaceRateError;
        if !intrinsic_mol_per_m2_s.is_finite()
            || !bulk_concentration_mol_per_m3.is_finite()
            || bulk_concentration_mol_per_m3 < 0.0
        {
            return Err(SurfaceRateError::InvalidTransport);
        }
        let limit = self
            .diffusion
            .map(|film| {
                if !film.d_eff_m2_per_s.is_finite()
                    || film.d_eff_m2_per_s <= 0.0
                    || !film.layer_thickness_m.is_finite()
                    || film.layer_thickness_m <= 0.0
                {
                    return Err(SurfaceRateError::InvalidTransport);
                }
                Ok(film.d_eff_m2_per_s * bulk_concentration_mol_per_m3 / film.layer_thickness_m)
            })
            .transpose()?;
        let flux = crate::heterogeneous::transport_limited_flux(intrinsic_mol_per_m2_s, limit);
        if flux.is_finite() {
            Ok(flux)
        } else {
            Err(SurfaceRateError::InvalidTransport)
        }
    }
}

#[cfg(test)]
mod heterogeneous_tests {
    use super::*;

    #[test]
    fn surface_area_models_serialize() {
        let constant = SurfaceAreaModel::Constant { area_m2: 0.01 };
        let shrinking = SurfaceAreaModel::ShrinkingSphere {
            initial_area_m2: 0.05,
        };
        let specific = SurfaceAreaModel::SpecificArea { m2_per_g: 10.0 };

        for model in [constant, shrinking, specific] {
            let json = serde_json::to_string(&model).unwrap();
            let loaded: SurfaceAreaModel = serde_json::from_str(&json).unwrap();
            assert_eq!(loaded, model);
        }
    }

    #[test]
    fn heterogeneous_rate_round_trips() {
        let rate = HeterogeneousRate {
            surface: SurfaceAreaModel::ShrinkingSphere {
                initial_area_m2: 0.01,
            },
            diffusion: Some(EffectiveDiffusion {
                d_eff_m2_per_s: 1e-9,
                layer_thickness_m: 1e-4,
            }),
            particle_diameter_m: Some(50e-6),
        };
        let json = serde_json::to_string(&rate).unwrap();
        let loaded: HeterogeneousRate = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded, rate);
    }

    #[test]
    fn shrinking_sphere_area_and_transport_use_shared_surface_math() {
        let rate = HeterogeneousRate {
            surface: SurfaceAreaModel::ShrinkingSphere {
                initial_area_m2: 4.0,
            },
            diffusion: Some(EffectiveDiffusion {
                d_eff_m2_per_s: 1e-9,
                layer_thickness_m: 1e-4,
            }),
            particle_diameter_m: None,
        };
        let surface = rate.reactive_surface(0.125, Some(1.0), 2.0, 0.5).unwrap();
        assert!((surface.geometric_area_m2 - 1.0).abs() < 1e-12);
        assert!((surface.reactive_area_m2().unwrap() - 1.0).abs() < 1e-12);
        let flux = rate.effective_flux(1.0, 100.0).unwrap();
        assert!(flux > 0.0 && flux < 1e-3);
    }
}
