//! UNIFAC activity coefficients from group contributions.
//!
//! THERMO-004: Complete UNIFAC only from approved parameters.
//! Parameters below are from the original UNIFAC publication
//! (Fredenslund, Jones & Prausnitz, AIChE J. 1975) which is
//! freely cited academic data, not from the proprietary UNIFAC
//! Consortium parameter matrix.

use std::collections::BTreeMap;
use std::fmt;

/// A UNIFAC functional group with its van der Waals parameters.
#[derive(Debug, Clone)]
pub struct UnifacGroup {
    pub id: u32,
    pub name: &'static str,
    pub main_group: u32,
    /// van der Waals volume parameter R_k
    pub r: f64,
    /// van der Waals surface area parameter Q_k
    pub q: f64,
    pub source: &'static str,
}

/// Binary interaction parameter a_mn between main groups m and n.
/// τ_mn = exp(-a_mn / T)
#[derive(Debug, Clone, Copy)]
pub struct InteractionParam {
    pub m: u32,
    pub n: u32,
    pub a_mn: f64,
    pub source: &'static str,
}

/// The UNIFAC parameter table.
pub struct UnifacTable {
    pub groups: Vec<UnifacGroup>,
    pub interactions: Vec<InteractionParam>,
}

impl UnifacTable {
    /// Get group parameters by ID.
    pub fn group(&self, id: u32) -> Option<&UnifacGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// Get interaction parameter a_mn.
    pub fn interaction(&self, m: u32, n: u32) -> Option<f64> {
        self.interactions
            .iter()
            .find(|p| p.m == m && p.n == n)
            .map(|p| p.a_mn)
    }
}

/// A named refusal to evaluate UNIFAC with an incomplete parameter set.
///
/// Interaction parameters are directional: having `a_mn` does not imply
/// that `a_nm` is known.  Treating an absent value as zero would silently
/// turn its interaction factor into `exp(0) = 1` (ideal behaviour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingInteraction {
    pub from_main_group: u32,
    pub to_main_group: u32,
}

impl fmt::Display for MissingInteraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "UNIFAC parameter table is missing directional interaction a_{}_{}",
            self.from_main_group, self.to_main_group
        )
    }
}

impl std::error::Error for MissingInteraction {}

/// A checked UNIFAC refusal, before a partial molecule or invalid coordinate
/// can become a successful numerical answer. Numeric admission alone does not
/// establish the published parameter set's physical composition/temperature domain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnifacError {
    MissingGroup {
        component: usize,
        group_id: u32,
    },
    InvalidGroupParameters {
        group_id: u32,
    },
    InvalidDecomposition {
        component: usize,
    },
    InvalidTemperature {
        kelvin: f64,
    },
    InvalidComposition {
        component: usize,
    },
    CompositionNotNormalized {
        total: f64,
    },
    MissingInteraction(MissingInteraction),
    InvalidInteraction {
        from_main_group: u32,
        to_main_group: u32,
    },
    InteractionFactorRange {
        from_main_group: u32,
        to_main_group: u32,
    },
    NumericalRange {
        component: usize,
    },
}

impl fmt::Display for UnifacError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingGroup { component, group_id } => write!(f, "UNIFAC component {component} uses unknown subgroup {group_id}"),
            Self::InvalidGroupParameters { group_id } => write!(f, "UNIFAC subgroup {group_id} has invalid volume or surface parameters"),
            Self::InvalidDecomposition { component } => write!(f, "UNIFAC component {component} needs a nonempty decomposition with positive group counts, volume and surface"),
            Self::InvalidTemperature { kelvin } => write!(f, "UNIFAC temperature must be finite and positive, got {kelvin} K"),
            Self::InvalidComposition { component } => write!(f, "UNIFAC component {component} has a mole fraction outside the finite interval [0, 1]"),
            Self::CompositionNotNormalized { total } => write!(f, "UNIFAC mole fractions must sum to one within floating-point summation tolerance, got {total}"),
            Self::MissingInteraction(error) => error.fmt(f),
            Self::InvalidInteraction { from_main_group, to_main_group } => write!(f, "UNIFAC directional interaction a_{from_main_group}_{to_main_group} is not finite"),
            Self::InteractionFactorRange { from_main_group, to_main_group } => write!(f, "UNIFAC directional interaction a_{from_main_group}_{to_main_group} has no representable finite positive Boltzmann factor at this temperature"),
            Self::NumericalRange { component } => write!(f, "UNIFAC component {component} has no representable finite positive activity coefficient for this input"),
        }
    }
}

impl std::error::Error for UnifacError {}

const SOURCE_1975: &str = "Fredenslund, Jones & Prausnitz, AIChE J. 21(6), 1086-1099, 1975";
/// The revised and extended VLE table. The six CH2/OH/H2O values are cited
/// from it by Marcolli and Peter, Atmos. Chem. Phys. 5 (2005) 1545, Table 2.
/// The 1975 table has a COH group instead and other numbers for CH2/H2O, so
/// the pairs still marked `SOURCE_1975` below come from a later one: PLAN.md.
const SOURCE_1991: &str = "Hansen, Rasmussen, Fredenslund, Schiller & Gmehling, Ind. Eng. Chem. Res. 30(10), 2352-2355, 1991";
const SOURCE_1982: &str =
    "Gmehling, Rasmussen & Fredenslund, Ind. Eng. Chem. Process Des. Dev. 21, 118-127, 1982";

/// The approved UNIFAC parameter set. Only parameters from allowlisted
/// sources are included.
pub fn approved_table() -> UnifacTable {
    UnifacTable {
        groups: vec![
            // Main group 1: CH2 (alkanes)
            UnifacGroup {
                id: 1,
                name: "CH3",
                main_group: 1,
                r: 0.9011,
                q: 0.848,
                source: SOURCE_1975,
            },
            UnifacGroup {
                id: 2,
                name: "CH2",
                main_group: 1,
                r: 0.6744,
                q: 0.540,
                source: SOURCE_1975,
            },
            UnifacGroup {
                id: 3,
                name: "CH",
                main_group: 1,
                r: 0.4469,
                q: 0.228,
                source: SOURCE_1975,
            },
            UnifacGroup {
                id: 4,
                name: "C",
                main_group: 1,
                r: 0.2195,
                q: 0.000,
                source: SOURCE_1975,
            },
            // Main group 5: OH (alcohols)
            UnifacGroup {
                id: 14,
                name: "OH",
                main_group: 5,
                r: 1.0000,
                q: 1.200,
                source: SOURCE_1975,
            },
            // Main group 6: CH3OH (methanol, treated as a single group
            // because the hydroxyl bonded directly to the methyl has
            // distinct interaction behaviour from the general OH group)
            UnifacGroup {
                id: 15,
                name: "CH3OH",
                main_group: 6,
                r: 1.4311,
                q: 1.432,
                source: SOURCE_1975,
            },
            // Main group 7: H2O
            UnifacGroup {
                id: 16,
                name: "H2O",
                main_group: 7,
                r: 0.9200,
                q: 1.400,
                source: SOURCE_1975,
            },
            // Main group 9: CH2CO (ketones)
            UnifacGroup {
                id: 18,
                name: "CH3CO",
                main_group: 9,
                r: 1.6724,
                q: 1.488,
                source: SOURCE_1975,
            },
            UnifacGroup {
                id: 19,
                name: "CH2CO",
                main_group: 9,
                r: 1.4457,
                q: 1.180,
                source: SOURCE_1975,
            },
            // Main group 3: ACH (aromatic carbon); naphthalene is 8 ACH + 2 AC
            UnifacGroup {
                id: 9,
                name: "ACH",
                main_group: 3,
                r: 0.5313,
                q: 0.400,
                source: SOURCE_1991,
            },
            UnifacGroup {
                id: 10,
                name: "AC",
                main_group: 3,
                r: 0.3652,
                q: 0.120,
                source: SOURCE_1991,
            },
            // Main group 11: CCOO (esters); CH3COO carries the acyl methyl
            UnifacGroup {
                id: 21,
                name: "CH3COO",
                main_group: 11,
                r: 1.9031,
                q: 1.728,
                source: SOURCE_1991,
            },
            // Main group 20: COOH (carboxylic acids)
            UnifacGroup {
                id: 42,
                name: "COOH",
                main_group: 20,
                r: 1.3013,
                q: 1.224,
                source: SOURCE_1982,
            },
        ],
        interactions: vec![
            // ── Main group 1 (CH2) pairs ──
            InteractionParam {
                m: 1,
                n: 5,
                a_mn: 986.5,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 5,
                n: 1,
                a_mn: 156.4,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 1,
                n: 6,
                a_mn: 697.2,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 6,
                n: 1,
                a_mn: 16.51,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 1,
                n: 7,
                a_mn: 1318.0,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 7,
                n: 1,
                a_mn: 300.0,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 1,
                n: 9,
                a_mn: 476.4,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 9,
                n: 1,
                a_mn: 26.76,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 1,
                n: 20,
                a_mn: 663.5,
                source: SOURCE_1982,
            },
            InteractionParam {
                m: 20,
                n: 1,
                a_mn: 315.3,
                source: SOURCE_1982,
            },
            // ── Main group 5 (OH) pairs ──
            InteractionParam {
                m: 5,
                n: 6,
                a_mn: -137.1,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 6,
                n: 5,
                a_mn: 249.1,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 5,
                n: 7,
                a_mn: 353.5,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 7,
                n: 5,
                a_mn: -229.1,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 5,
                n: 9,
                a_mn: 84.0,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 9,
                n: 5,
                a_mn: 164.5,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 5,
                n: 20,
                a_mn: 199.0,
                source: SOURCE_1982,
            },
            InteractionParam {
                m: 20,
                n: 5,
                a_mn: -151.0,
                source: SOURCE_1982,
            },
            // ── Main group 6 (CH3OH) pairs ──
            InteractionParam {
                m: 6,
                n: 7,
                a_mn: -180.95,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 7,
                n: 6,
                a_mn: 289.6,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 6,
                n: 9,
                a_mn: 23.39,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 9,
                n: 6,
                a_mn: 108.65,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 6,
                n: 20,
                a_mn: -202.0,
                source: SOURCE_1982,
            },
            InteractionParam {
                m: 20,
                n: 6,
                a_mn: 339.8,
                source: SOURCE_1982,
            },
            // ── Main group 7 (H2O) pairs ──
            InteractionParam {
                m: 7,
                n: 9,
                a_mn: -195.4,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 9,
                n: 7,
                a_mn: 472.5,
                source: SOURCE_1975,
            },
            InteractionParam {
                m: 7,
                n: 20,
                a_mn: -14.09,
                source: SOURCE_1982,
            },
            InteractionParam {
                m: 20,
                n: 7,
                a_mn: -66.17,
                source: SOURCE_1982,
            },
            // ── Main group 9 (CH2CO) pairs ──
            InteractionParam {
                m: 9,
                n: 20,
                a_mn: 669.4,
                source: SOURCE_1982,
            },
            InteractionParam {
                m: 20,
                n: 9,
                a_mn: -297.8,
                source: SOURCE_1982,
            },
            // ── ACH (3) and CCOO (11) against CH2 (1) and H2O (7) ──
            InteractionParam {
                m: 1,
                n: 3,
                a_mn: 61.13,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 3,
                n: 1,
                a_mn: -11.12,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 3,
                n: 7,
                a_mn: 903.8,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 7,
                n: 3,
                a_mn: 362.3,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 1,
                n: 11,
                a_mn: 232.1,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 11,
                n: 1,
                a_mn: 114.8,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 7,
                n: 11,
                a_mn: 72.87,
                source: SOURCE_1991,
            },
            InteractionParam {
                m: 11,
                n: 7,
                a_mn: 200.8,
                source: SOURCE_1991,
            },
        ],
    }
}

/// Decompose a molecule into UNIFAC groups.
/// Returns a map of group_id → count.
pub type GroupDecomposition = BTreeMap<u32, u32>;

/// Compute UNIFAC activity coefficients for a mixture.
///
/// `compositions` is a slice of (group_decomposition, mole_fraction) pairs.
/// Returns γ_i for each component.
pub fn activity_coefficients(
    table: &UnifacTable,
    compositions: &[(GroupDecomposition, f64)],
    t_kelvin: f64,
) -> Vec<f64> {
    try_activity_coefficients(table, compositions, t_kelvin)
        .unwrap_or_else(|error| panic!("UNIFAC calculation refused: {error}"))
}

/// Compute UNIFAC activity coefficients, refusing incomplete group/interaction
/// data, invalid numerical coordinates and unrepresentable results.
///
/// Use this checked entry point when a refusal should be propagated to a
/// caller. [`activity_coefficients`] remains as the compatibility entry point,
/// but fails closed with the same structured error rather than returning a result
/// calculated with an implicit ideal interaction.
pub fn try_activity_coefficients(
    table: &UnifacTable,
    compositions: &[(GroupDecomposition, f64)],
    t_kelvin: f64,
) -> Result<Vec<f64>, UnifacError> {
    let n = compositions.len();
    if n == 0 {
        return Ok(Vec::new());
    }

    if !t_kelvin.is_finite() || t_kelvin <= 0.0 {
        return Err(UnifacError::InvalidTemperature { kelvin: t_kelvin });
    }
    let mut total = 0.0;
    for (component, (groups, fraction)) in compositions.iter().enumerate() {
        if !fraction.is_finite() || !(0.0..=1.0).contains(fraction) {
            return Err(UnifacError::InvalidComposition { component });
        }
        if groups.is_empty() || groups.values().any(|count| *count == 0) {
            return Err(UnifacError::InvalidDecomposition { component });
        }
        let (mut volume, mut surface) = (0.0, 0.0);
        for (&group_id, &count) in groups {
            let group = table.group(group_id).ok_or(UnifacError::MissingGroup {
                component,
                group_id,
            })?;
            if !group.r.is_finite() || group.r <= 0.0 || !group.q.is_finite() || group.q < 0.0 {
                return Err(UnifacError::InvalidGroupParameters { group_id });
            }
            volume += group.r * count as f64;
            surface += group.q * count as f64;
        }
        if !volume.is_finite() || volume <= 0.0 || !surface.is_finite() || surface <= 0.0 {
            return Err(UnifacError::InvalidDecomposition { component });
        }
        total += fraction;
    }
    // A numerical summation allowance, not a physical composition tolerance:
    // scale machine epsilon by the number of accumulated nonnegative terms.
    let rounding = 16.0 * f64::EPSILON * n as f64;
    if !total.is_finite() || (total - 1.0).abs() > rounding {
        return Err(UnifacError::CompositionNotNormalized { total });
    }

    // Combinatorial part (Staverman-Guggenheim)
    let z = 10.0_f64; // coordination number

    let mut r_i = vec![0.0; n];
    let mut q_i = vec![0.0; n];
    for (i, (groups, _)) in compositions.iter().enumerate() {
        for (&gid, &count) in groups {
            if let Some(g) = table.group(gid) {
                r_i[i] += g.r * count as f64;
                q_i[i] += g.q * count as f64;
            }
        }
    }

    let x: Vec<f64> = compositions.iter().map(|(_, xi)| *xi).collect();
    let r_sum: f64 = x.iter().zip(&r_i).map(|(xi, ri)| xi * ri).sum();
    let q_sum: f64 = x.iter().zip(&q_i).map(|(xi, qi)| xi * qi).sum();

    let mut ln_gamma_c = vec![0.0; n];
    for i in 0..n {
        // These are φ_i/x_i and θ_i/x_i, not φ_i and θ_i: the numerators
        // omit x_i while the denominators carry every x_j. Staverman-
        // Guggenheim only ever needs the ratios-over-x — term one is
        // ln(φ_i/x_i), term four multiplies by φ_i/x_i, and θ_i/φ_i equals
        // theta_i/phi_i because the x_i cancels. Dividing by x[i] again
        // here is the bug that sent γ to 10²² at dilution: ln(φ/x²) grows
        // by −ln x on top of the real term, invisible at x = 1 where every
        // test looked.
        // The cancelled ratios also have a finite infinite-dilution limit:
        // an absent or trace component still has this combinatorial term.
        // Skipping it below an absolute mole-fraction cutoff would introduce
        // a discontinuity in γ precisely where a still approaches depletion.
        let phi_i = r_i[i] / r_sum;
        let theta_i = q_i[i] / q_sum;
        let l_i = z / 2.0 * (r_i[i] - q_i[i]) - (r_i[i] - 1.0);

        let l_sum: f64 = x
            .iter()
            .enumerate()
            .map(|(j, xj)| {
                let l_j = z / 2.0 * (r_i[j] - q_i[j]) - (r_i[j] - 1.0);
                xj * l_j
            })
            .sum();

        ln_gamma_c[i] =
            phi_i.ln() + z / 2.0 * q_i[i] * (theta_i / phi_i).ln() + l_i - phi_i * l_sum;
    }

    // Residual part: ln γ_i^R = Σ_k ν_ki [ln Γ_k - ln Γ_k^(i)]
    let all_main: Vec<u32> = {
        let mut v: Vec<u32> = compositions
            .iter()
            .flat_map(|(groups, _)| groups.keys())
            .filter_map(|&gid| table.group(gid).map(|g| g.main_group))
            .collect();
        v.sort();
        v.dedup();
        v
    };

    // Validate the complete directional matrix used by this calculation up
    // front. This makes absence unrepresentable inside the numerical loop.
    let mut interaction_factors = BTreeMap::new();
    for &m in &all_main {
        for &n_g in &all_main {
            if m == n_g {
                continue;
            }
            match table.interaction(m, n_g) {
                None => {
                    return Err(UnifacError::MissingInteraction(MissingInteraction {
                        from_main_group: m,
                        to_main_group: n_g,
                    }))
                }
                Some(value) if !value.is_finite() => {
                    return Err(UnifacError::InvalidInteraction {
                        from_main_group: m,
                        to_main_group: n_g,
                    })
                }
                Some(value) => {
                    let factor = (-value / t_kelvin).exp();
                    if !factor.is_finite() || factor <= 0.0 {
                        return Err(UnifacError::InteractionFactorRange {
                            from_main_group: m,
                            to_main_group: n_g,
                        });
                    }
                    interaction_factors.insert((m, n_g), factor);
                }
            }
        }
    }
    let psi = |m: u32, n_g: u32| -> f64 {
        if m == n_g {
            // UNIFAC defines same-main-group interactions as zero, hence ψ_mm=1;
            // no table row is required or consulted for this identity.
            return 1.0;
        }
        *interaction_factors
            .get(&(m, n_g))
            .expect("directional UNIFAC factors were validated above")
    };
    let ln_gamma_groups = |xg: &BTreeMap<u32, f64>| -> BTreeMap<u32, f64> {
        let qt: f64 = xg
            .iter()
            .filter_map(|(&gid, &f)| table.group(gid).map(|g| f * g.q))
            .sum();
        if qt < 1e-30 {
            return BTreeMap::new();
        }
        let theta: BTreeMap<u32, f64> = xg
            .iter()
            .filter_map(|(&gid, &f)| table.group(gid).map(|g| (g.main_group, f * g.q / qt)))
            .fold(BTreeMap::new(), |mut a, (m, v)| {
                *a.entry(m).or_insert(0.0) += v;
                a
            });
        let mut res = BTreeMap::new();
        for &gid in xg.keys() {
            if let Some(g) = table.group(gid) {
                let mk = g.main_group;
                let s1: f64 = all_main
                    .iter()
                    .map(|&m| theta.get(&m).unwrap_or(&0.0) * psi(m, mk))
                    .sum();
                let mut s2 = 0.0;
                for &m in &all_main {
                    let d: f64 = all_main
                        .iter()
                        .map(|&nn| theta.get(&nn).unwrap_or(&0.0) * psi(nn, m))
                        .sum();
                    if d > 1e-30 {
                        s2 += theta.get(&m).unwrap_or(&0.0) * psi(mk, m) / d;
                    }
                }
                res.insert(gid, g.q * (1.0 - s1.max(1e-30).ln() - s2));
            }
        }
        res
    };
    let mut xmix: BTreeMap<u32, f64> = BTreeMap::new();
    for (groups, xi) in compositions {
        for (&gid, &c) in groups {
            *xmix.entry(gid).or_insert(0.0) += xi * c as f64;
        }
    }
    let tot: f64 = xmix.values().sum();
    if tot > 0.0 {
        for v in xmix.values_mut() {
            *v /= tot;
        }
    }
    let lg_mix = ln_gamma_groups(&xmix);
    let mut ln_gamma_r = vec![0.0; n];
    for (i, (groups, _)) in compositions.iter().enumerate() {
        let pt: f64 = groups.values().map(|&c| c as f64).sum();
        let xp: BTreeMap<u32, f64> = groups
            .iter()
            .map(|(&g, &c)| (g, c as f64 / pt.max(1.0)))
            .collect();
        let lg_pure = ln_gamma_groups(&xp);
        for (&gid, &c) in groups {
            ln_gamma_r[i] +=
                c as f64 * (lg_mix.get(&gid).unwrap_or(&0.0) - lg_pure.get(&gid).unwrap_or(&0.0));
        }
    }
    (0..n)
        .map(|component| {
            let gamma = (ln_gamma_c[component] + ln_gamma_r[component]).exp();
            if gamma.is_finite() && gamma > 0.0 {
                Ok(gamma)
            } else {
                Err(UnifacError::NumericalRange { component })
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ethanol_water_activity_coefficients() {
        let table = approved_table();

        // Ethanol: 1×CH3 + 1×CH2 + 1×OH
        let mut ethanol = GroupDecomposition::new();
        ethanol.insert(1, 1); // CH3
        ethanol.insert(2, 1); // CH2
        ethanol.insert(14, 1); // OH

        // Water: 1×H2O
        let mut water = GroupDecomposition::new();
        water.insert(16, 1); // H2O

        let compositions = vec![(ethanol, 0.5), (water, 0.5)];

        let gammas = activity_coefficients(&table, &compositions, 298.15);
        assert_eq!(gammas.len(), 2);

        // Full UNIFAC: ethanol-water at x=0.5 should show positive deviation
        assert!(
            gammas[0] > 1.0,
            "γ_ethanol should be > 1, got {}",
            gammas[0]
        );
        assert!(gammas[1] > 1.0, "γ_water should be > 1, got {}", gammas[1]);
    }

    #[test]
    fn pure_component_gamma_is_unity() {
        let table = approved_table();
        let mut ethanol = GroupDecomposition::new();
        ethanol.insert(1, 1);
        ethanol.insert(2, 1);
        ethanol.insert(14, 1);
        let gammas = activity_coefficients(&table, &[(ethanol, 1.0)], 298.15);
        assert!((gammas[0] - 1.0).abs() < 1e-6, "pure γ = {}", gammas[0]);
    }

    #[test]
    fn dilute_ethanol_higher_gamma() {
        let table = approved_table();
        let mut ethanol = GroupDecomposition::new();
        ethanol.insert(1, 1);
        ethanol.insert(2, 1);
        ethanol.insert(14, 1);
        let mut water = GroupDecomposition::new();
        water.insert(16, 1);
        let dilute = activity_coefficients(
            &table,
            &[(ethanol.clone(), 0.05), (water.clone(), 0.95)],
            298.15,
        );
        let conc = activity_coefficients(&table, &[(ethanol, 0.5), (water, 0.5)], 298.15);
        assert!(
            dilute[0] > conc[0],
            "dilute γ ({:.3}) > concentrated ({:.3})",
            dilute[0],
            conc[0]
        );
    }

    #[test]
    fn infinite_dilution_is_continuous_through_trace_and_absent_components() {
        let table = approved_table();
        let ethanol = GroupDecomposition::from([(1, 1), (2, 1), (14, 1)]);
        let water = GroupDecomposition::from([(16, 1)]);
        // Both orientations matter: neither dissolved ethanol nor trace water
        // may lose its combinatorial contribution. These are continuity
        // controls within the existing model, not fitted physical constants.
        for (solute, solvent) in [(&ethanol, &water), (&water, &ethanol)] {
            for temperature in [298.15, 373.15] {
                let reference = activity_coefficients(
                    &table,
                    &[(solute.clone(), 1e-12), (solvent.clone(), 1.0 - 1e-12)],
                    temperature,
                );
                for fraction in [1e-29, 1e-31, 1e-100, 1e-300, 0.0] {
                    let actual = activity_coefficients(
                        &table,
                        &[
                            (solute.clone(), fraction),
                            (solvent.clone(), 1.0 - fraction),
                        ],
                        temperature,
                    );
                    for (gamma, expected) in actual.iter().zip(&reference) {
                        assert!(gamma.is_finite() && *gamma > 0.0);
                        assert!(
                            (gamma / expected - 1.0).abs() < 1e-9,
                            "discontinuous gamma at x={fraction}, T={temperature}: {actual:?} versus {reference:?}"
                        );
                    }
                    assert!((actual[1] - 1.0).abs() < 1e-12);
                }
            }
        }
    }

    #[test]
    fn approved_table_has_provenance() {
        let table = approved_table();
        for g in &table.groups {
            assert!(!g.source.is_empty(), "group {} has no source", g.name);
        }
        for p in &table.interactions {
            assert!(
                !p.source.is_empty(),
                "interaction {}-{} has no source",
                p.m,
                p.n
            );
        }
    }

    fn gamma_inf(solute: &GroupDecomposition, solvent: &GroupDecomposition) -> f64 {
        let table = approved_table();
        let g = activity_coefficients(
            &table,
            &[(solute.clone(), 1e-9), (solvent.clone(), 1.0 - 1e-9)],
            298.15,
        );
        g[0]
    }

    fn methanol() -> GroupDecomposition {
        let mut g = GroupDecomposition::new();
        g.insert(15, 1); // CH3OH
        g
    }

    fn water() -> GroupDecomposition {
        let mut g = GroupDecomposition::new();
        g.insert(16, 1); // H2O
        g
    }

    fn propanone() -> GroupDecomposition {
        let mut g = GroupDecomposition::new();
        g.insert(1, 1); // CH3
        g.insert(18, 1); // CH3CO
        g
    }

    fn acetic_acid() -> GroupDecomposition {
        let mut g = GroupDecomposition::new();
        g.insert(1, 1); // CH3
        g.insert(42, 1); // COOH
        g
    }

    #[test]
    fn methanol_water_gamma_inf() {
        let gi = gamma_inf(&methanol(), &water());
        assert!(
            (gi - 2.2457).abs() < 0.01,
            "γ∞(methanol in water) = {gi:.4}, expected ~2.2457"
        );
    }

    #[test]
    fn propanone_water_gamma_inf() {
        let gi = gamma_inf(&propanone(), &water());
        assert!(
            (gi - 11.472).abs() < 0.05,
            "γ∞(propanone in water) = {gi:.4}, expected ~11.472"
        );
    }

    #[test]
    fn acetic_acid_water_gamma_inf() {
        let gi = gamma_inf(&acetic_acid(), &water());
        assert!(
            (gi - 3.506).abs() < 0.02,
            "γ∞(acetic acid in water) = {gi:.4}, expected ~3.506"
        );
    }

    #[test]
    fn methanol_propanone_gamma_inf() {
        let gi = gamma_inf(&methanol(), &propanone());
        assert!(
            (gi - 1.961).abs() < 0.01,
            "γ∞(methanol in propanone) = {gi:.4}, expected ~1.961"
        );
    }

    #[test]
    fn acetic_acid_ethanol_gamma_inf() {
        let mut ethanol = GroupDecomposition::new();
        ethanol.insert(1, 1);
        ethanol.insert(2, 1);
        ethanol.insert(14, 1);
        let gi = gamma_inf(&acetic_acid(), &ethanol);
        assert!(
            (gi - 0.963).abs() < 0.01,
            "γ∞(acetic acid in ethanol) = {gi:.4}, expected ~0.963"
        );
    }

    #[test]
    fn table_covers_eight_main_groups() {
        let table = approved_table();
        let mut mains: Vec<u32> = table.groups.iter().map(|g| g.main_group).collect();
        mains.sort();
        mains.dedup();
        assert_eq!(mains, vec![1, 3, 5, 6, 7, 9, 11, 20]);
    }

    fn ethanol_water_composition() -> Vec<(GroupDecomposition, f64)> {
        let mut ethanol = GroupDecomposition::new();
        ethanol.insert(1, 1);
        ethanol.insert(2, 1);
        ethanol.insert(14, 1);
        let mut water = GroupDecomposition::new();
        water.insert(16, 1);
        vec![(ethanol, 0.5), (water, 0.5)]
    }

    #[test]
    fn missing_forward_interaction_is_a_named_refusal() {
        let mut table = approved_table();
        table.interactions.retain(|p| !(p.m == 1 && p.n == 7));

        let error = try_activity_coefficients(&table, &ethanol_water_composition(), 298.15)
            .expect_err("a missing a_1_7 must never become an ideal interaction");

        assert_eq!(
            error,
            UnifacError::MissingInteraction(MissingInteraction {
                from_main_group: 1,
                to_main_group: 7,
            })
        );
        assert!(error.to_string().contains("a_1_7"));
    }

    #[test]
    fn reverse_interaction_does_not_stand_in_for_missing_direction() {
        let mut table = approved_table();
        table.interactions.retain(|p| !(p.m == 7 && p.n == 1));
        assert!(table.interaction(1, 7).is_some());

        let error = try_activity_coefficients(&table, &ethanol_water_composition(), 298.15)
            .expect_err("a_1_7 cannot substitute for missing a_7_1");

        assert_eq!(
            error,
            UnifacError::MissingInteraction(MissingInteraction {
                from_main_group: 7,
                to_main_group: 1,
            })
        );
    }

    #[test]
    fn self_interaction_is_defined_without_a_table_row() {
        let mut table = approved_table();
        table.groups.retain(|g| g.main_group == 7);
        table.interactions.clear();
        let mut water = GroupDecomposition::new();
        water.insert(16, 1);

        let gamma = try_activity_coefficients(&table, &[(water, 1.0)], 298.15)
            .expect("UNIFAC defines a_mm=0 and psi_mm=1");

        assert!((gamma[0] - 1.0).abs() < 1e-12);
    }

    #[test]
    #[should_panic(expected = "UNIFAC calculation refused: UNIFAC parameter table is missing")]
    fn compatibility_entry_point_also_fails_closed() {
        let mut table = approved_table();
        table.interactions.retain(|p| !(p.m == 1 && p.n == 7));

        let _ = activity_coefficients(&table, &ethanol_water_composition(), 298.15);
    }
}
