//! Freezing points measured on solutions of one substance.
//!
//! Sugars, alcohols and the strong acids and lyes lower the freezing point of
//! water by amounts an aqueous database does not give: it does not know the
//! molecules, and its activities are not made for strong acid in the cold.
//! For these the measured lowering stands in, up to the strongest solution
//! that was measured. The lowering per mole, not the lowering, is what is
//! interpolated, because it hardly changes in a dilute solution.

use crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
use crate::species::{self, Phase, SpeciesId, BASE_EQUIVALENTS};
use crate::states::WATER_FREEZING_K;
use crate::stoich::parse_formula;
use crate::vessel::Vessel;

/// M. S. Sherrill and R. E. Hall, Freezing-point lowerings of aqueous
/// solutions, International Critical Tables, vol. IV, New York 1928,
/// pp. 254-263. Public domain in the United States.
pub const SOURCE: &str = "International Critical Tables, vol. IV, New York 1928, pp. 254-263";

/// The course of one solute.
#[derive(Debug, PartialEq)]
pub struct FreezingCurve {
    /// What most of the solute is booked as in the water; for an acid or a lye
    /// the ion that is not hydrogen or hydroxide.
    pub solute: &'static str,
    /// Mol per kg of water, and the lowering for each of them, K kg/mol.
    pub points: &'static [(f64, f64)],
}

pub const FREEZING_CURVES: &[FreezingCurve] = &[
    FreezingCurve {
        solute: "ethanol",
        points: &[
            (0.02, 1.83),
            (1.0, 1.83),
            (2.0, 1.84),
            (4.0, 1.93),
            (6.0, 2.05),
            (7.0, 2.12),
            (10.0, 2.2),
            (15.0, 2.0),
            (20.0, 1.8),
            (30.0, 1.4),
            (40.0, 1.2),
            (50.0, 1.0),
            (70.0, 0.9),
        ],
    },
    FreezingCurve {
        solute: "methanol",
        points: &[
            (0.01, 1.82),
            (0.2, 1.81),
            (2.0, 1.86),
            (4.0, 1.90),
            (6.0, 1.93),
            (10.0, 2.00),
            (20.0, 1.9),
            (30.0, 1.8),
            (45.0, 1.6),
        ],
    },
    FreezingCurve {
        solute: "isopropanol",
        points: &[
            (1.0, 1.70),
            (2.0, 1.73),
            (3.0, 1.80),
            (4.0, 1.89),
            (5.0, 1.98),
            (6.0, 2.07),
            (8.0, 2.03),
        ],
    },
    FreezingCurve {
        solute: "propanone",
        points: &[
            (0.02, 1.86),
            (0.1, 1.85),
            (1.0, 1.79),
            (4.0, 1.65),
            (7.0, 1.52),
        ],
    },
    FreezingCurve {
        solute: "glycerol",
        points: &[
            (0.01, 1.86),
            (0.2, 1.87),
            (0.5, 1.89),
            (1.0, 1.92),
            (1.5, 1.95),
            (2.5, 2.0),
            (5.0, 2.1),
            (22.0, 2.1),
        ],
    },
    FreezingCurve {
        solute: "H2O2",
        points: &[
            (0.2, 1.84),
            (0.5, 1.86),
            (1.0, 1.88),
            (2.0, 1.91),
            (5.0, 1.96),
            (10.0, 2.03),
            (20.0, 2.16),
            (24.05, 2.22),
        ],
    },
    FreezingCurve {
        solute: "CH3COOH",
        points: &[
            (0.1, 1.90),
            (0.3, 1.86),
            (0.7, 1.81),
            (1.0, 1.79),
            (5.0, 1.6),
            (10.0, 1.4),
            (18.0, 1.2),
            (23.95, 1.1),
        ],
    },
    FreezingCurve {
        solute: "formic_acid",
        points: &[
            (1.0, 1.83),
            (2.0, 1.78),
            (3.0, 1.75),
            (4.0, 1.71),
            (5.0, 1.69),
            (10.0, 1.5),
            (20.0, 1.3),
            (30.0, 1.2),
            (40.0, 1.1),
        ],
    },
    FreezingCurve {
        solute: "propanoic_acid",
        points: &[
            (0.1, 2.00),
            (0.2, 1.92),
            (0.4, 1.85),
            (1.0, 1.73),
            (4.0, 1.39),
            (8.0, 1.0),
            (10.0, 0.9),
            (20.0, 0.6),
            (30.0, 0.5),
            (50.0, 0.4),
            (90.0, 0.3),
        ],
    },
    FreezingCurve {
        solute: "lactic_acid",
        points: &[(0.5, 1.96), (1.0, 1.95), (2.0, 1.93), (2.5, 1.92)],
    },
    // The last point is where the crystals come, see `cryohydrate`.
    FreezingCurve {
        solute: "tartaric_acid",
        points: &[
            (0.01, 2.34),
            (0.05, 2.12),
            (0.1, 2.05),
            (0.2, 1.98),
            (0.5, 1.94),
            (0.8, 1.95),
            (1.5, 2.01),
            (3.0, 2.14),
            (4.0, 2.24),
            (5.0, 2.35),
            (6.53, 2.52),
        ],
    },
    FreezingCurve {
        solute: "C6H5O7-3",
        points: &[
            (0.01, 2.26),
            (0.02, 2.14),
            (0.05, 2.08),
            (0.1, 2.03),
            (0.5, 1.93),
            (1.0, 1.94),
            (1.5, 1.96),
            (2.0, 2.00),
            (3.0, 2.18),
            (4.7, 2.6),
        ],
    },
    FreezingCurve {
        solute: "glycine",
        points: &[(0.1, 1.85), (0.3, 1.80), (0.6, 1.74), (0.9, 1.69)],
    },
    // Measured to 0.5 mol/kg, and at the strength that is last to freeze.
    FreezingCurve {
        solute: "urea",
        points: &[(0.005, 1.850), (0.04, 1.850), (0.5, 1.863), (8.02, 1.385)],
    },
    FreezingCurve {
        solute: "sucrose",
        points: &[
            (0.005, 1.86),
            (0.05, 1.87),
            (0.1, 1.88),
            (0.2, 1.90),
            (0.4, 1.94),
            (0.5, 1.96),
            (0.7, 2.00),
            (1.0, 2.06),
            (1.2, 2.10),
            (1.5, 2.17),
            (2.0, 2.3),
            (3.0, 2.5),
            (4.0, 2.7),
            (4.8, 2.86),
        ],
    },
    FreezingCurve {
        solute: "glucose",
        points: &[
            (0.05, 1.86),
            (0.1, 1.86),
            (0.2, 1.87),
            (0.4, 1.89),
            (0.8, 1.91),
            (1.0, 1.92),
            (2.54, 2.00),
        ],
    },
    FreezingCurve {
        solute: "maltose",
        points: &[(0.05, 1.87), (0.2, 1.89), (0.4, 1.92), (1.0, 2.03)],
    },
    FreezingCurve {
        solute: "NH3",
        points: &[
            (0.5, 1.86),
            (2.0, 1.9),
            (5.0, 2.0),
            (10.0, 2.2),
            (15.0, 2.5),
            (20.0, 2.9),
            (25.0, 3.3),
        ],
    },
    // Hydrochloric acid.
    FreezingCurve {
        solute: "Cl-",
        points: &[
            (0.001, 3.690),
            (0.005, 3.635),
            (0.01, 3.601),
            (0.02, 3.568),
            (0.05, 3.532),
            (0.1, 3.523),
            (0.2, 3.54),
            (0.5, 3.68),
            (1.0, 3.94),
            (2.0, 4.43),
            (4.0, 5.65),
            (7.0, 8.45),
            (8.83, 9.74),
        ],
    },
    // Sulfuric acid.
    FreezingCurve {
        solute: "SO4-2",
        points: &[
            (0.0025, 5.052),
            (0.005, 4.814),
            (0.01, 4.584),
            (0.025, 4.300),
            (0.05, 4.112),
            (0.1, 3.940),
            (0.2, 3.790),
            (0.4, 3.68),
            (0.7, 3.77),
            (1.0, 4.04),
            (2.0, 5.07),
            (4.0, 7.05),
            (6.25, 12.0),
        ],
    },
    // Nitric acid.
    FreezingCurve {
        solute: "NO3-",
        points: &[
            (0.005, 3.67),
            (0.01, 3.64),
            (0.02, 3.61),
            (0.05, 3.55),
            (0.1, 3.51),
            (0.2, 3.47),
            (0.4, 3.46),
            (0.7, 3.51),
            (1.0, 3.58),
            (2.0, 3.79),
            (4.0, 4.16),
            (7.67, 5.64),
        ],
    },
    // Caustic soda.
    FreezingCurve {
        solute: "Na+",
        points: &[
            (0.01, 3.55),
            (0.02, 3.51),
            (0.05, 3.46),
            (0.1, 3.42),
            (0.2, 3.41),
            (0.5, 3.40),
            (1.0, 3.44),
            (2.0, 3.58),
            (4.0, 4.10),
            (6.11, 4.58),
        ],
    },
    // Caustic potash.
    FreezingCurve {
        solute: "K+",
        points: &[
            (0.005, 3.66),
            (0.01, 3.65),
            (0.02, 3.62),
            (0.05, 3.50),
            (0.1, 3.42),
            (0.2, 3.39),
            (0.5, 3.44),
            (1.0, 3.60),
            (2.0, 3.96),
            (3.0, 4.41),
            (5.0, 5.77),
            (7.95, 8.2),
        ],
    },
];

/// Share of anything else, by the atoms that are not hydrogen or oxygen, that
/// still leaves a solution of one substance.
const FOREIGN: f64 = 0.02;
/// Share of the solute that is there as the named species.
const MOSTLY: f64 = 0.9;

impl FreezingCurve {
    /// Strongest solution measured, mol/kg.
    pub fn strongest(&self) -> f64 {
        self.points[self.points.len() - 1].0
    }

    /// Freezing point of a solution of this molality, K. Beyond the last point
    /// the lowering per mole stays what it was.
    pub fn freezing_k(&self, molality: f64) -> f64 {
        let last = self.points.len() - 1;
        let per_mole = match self.points.iter().position(|(m, _)| molality < *m) {
            Some(0) => self.points[0].1,
            None => self.points[last].1,
            Some(i) => {
                let ((m0, y0), (m1, y1)) = (self.points[i - 1], self.points[i]);
                y0 + (molality - m0) / (m1 - m0) * (y1 - y0)
            }
        };
        WATER_FREEZING_K - molality * per_mole
    }

    /// Freezing point of the strongest solution measured, K.
    pub fn coldest_k(&self) -> f64 {
        self.freezing_k(self.strongest())
    }

    /// Mol of this solute, if the solution holds nothing else to speak of.
    fn alone(&self, vessel: &Vessel) -> Option<f64> {
        let counts = |key: &str| {
            let formula = species::lookup_key(key)?.formula;
            Some(parse_formula(formula).ok()?.counts)
        };
        let own = counts(self.solute)?;
        let mark = own
            .iter()
            .find(|(element, _)| !matches!(element.as_str(), "H" | "O"));
        let (mut named, mut total, mut foreign) = (0.0, 0.0, 0.0);
        for portion in dissolved(vessel) {
            let key = portion.species.0.as_str();
            if key == self.solute {
                named += portion.moles.0;
            }
            let held = counts(key).unwrap_or_default();
            match mark {
                Some((element, each)) => {
                    total += portion.moles.0 * held.get(element).copied().unwrap_or(0.0) / each;
                    foreign += portion.moles.0
                        * held
                            .iter()
                            .filter(|(e, _)| {
                                !matches!(e.as_str(), "H" | "O") && !own.contains_key(*e)
                            })
                            .map(|(_, n)| n)
                            .sum::<f64>();
                }
                None if key == self.solute => total += portion.moles.0,
                None => foreign += portion.moles.0,
            }
        }
        let alone = named > 0.0 && named >= MOSTLY * total && foreign <= FOREIGN * total;
        (alone && self.with_its_counterion(vessel, named)).then_some(total)
    }

    /// The ion of an acid with its hydrogen ions, that of a lye with its
    /// hydroxide.
    fn with_its_counterion(&self, vessel: &Vessel, named: f64) -> bool {
        let charge = species::lookup_key(self.solute)
            .and_then(|data| parse_formula(data.formula).ok())
            .map_or(0.0, |formula| formula.charge);
        let beside: &[&str] = if charge < 0.0 {
            &["H+"]
        } else {
            &[BASE_EQUIVALENTS, "OH-"]
        };
        let there: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && beside.contains(&p.species.0.as_str()))
            .map(|p| p.moles.0)
            .sum();
        there >= MOSTLY * charge.abs() * named
    }
}

/// What shares the water: the dissolved portions, and the liquids that mix with
/// it. Hydrogen ions and hydroxide follow from the rest.
fn dissolved(vessel: &Vessel) -> impl Iterator<Item = &crate::vessel::Portion> {
    vessel.contents.iter().filter(|p| {
        p.moles.0 > 0.0
            && (p.phase == Phase::Aqueous
                && !matches!(p.species.0.as_str(), "H+" | "OH-")
                && p.species.0 != BASE_EQUIVALENTS
                || p.phase == Phase::Liquid && mixes(&p.species))
    })
}

/// A liquid other than water that has a curve here mixes with water.
fn mixes(species: &SpeciesId) -> bool {
    FREEZING_CURVES.iter().any(|c| c.solute == species.0)
}

fn water_kg(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0 * WATER_MOLAR_MASS_KG_PER_MOL)
        .sum()
}

/// The curve of the only solute in this vessel's water, and its molality.
pub fn of(vessel: &Vessel) -> Option<(&'static FreezingCurve, f64)> {
    let kg = water_kg(vessel);
    if kg <= 0.0 {
        return None;
    }
    FREEZING_CURVES
        .iter()
        .find_map(|curve| Some((curve, curve.alone(vessel)? / kg)))
}

/// Whether this solution is colder than any at which it was measured.
pub fn beyond_its_end(vessel: &Vessel) -> bool {
    let now = vessel.temperature.0;
    now < crate::states::BRINE_MODEL_MIN_K
        && of(vessel).is_some_and(|(curve, _)| now < curve.coldest_k() - 1e-6)
}

/// Molality of the liquids that mix with this vessel's water.
pub fn mingled(vessel: &Vessel) -> f64 {
    let kg = water_kg(vessel);
    if kg <= 0.0 {
        return 0.0;
    }
    let moles: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid && mixes(&p.species))
        .map(|p| p.moles.0)
        .sum();
    moles / kg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Moles;
    use crate::vessel::VesselId;

    fn solution(portions: &[(&str, f64, Phase)]) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(
            SpeciesId::new("water"),
            Moles(1.0 / WATER_MOLAR_MASS_KG_PER_MOL),
            Phase::Liquid,
        );
        for (key, moles, phase) in portions {
            v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
        }
        v
    }

    #[test]
    fn every_curve_falls_all_the_way_and_names_a_known_solute() {
        for curve in FREEZING_CURVES {
            assert!(
                species::lookup_key(curve.solute).is_some(),
                "{}",
                curve.solute
            );
            assert!(curve.points.windows(2).all(|p| p[0].0 < p[1].0));
            let steps = 400;
            let at = |i: i32| curve.freezing_k(curve.strongest() * f64::from(i) / f64::from(steps));
            for i in 0..steps {
                assert!(at(i + 1) < at(i), "{} at step {i}", curve.solute);
            }
            assert!(curve.coldest_k() > 185.0, "{}", curve.solute);
        }
    }

    /// Vodka: 40 % by volume is 11.4 mol/kg.
    #[test]
    fn spirits_and_battery_acid_freeze_where_they_were_measured() {
        let (curve, molality) = of(&solution(&[("ethanol", 10.0, Phase::Liquid)])).unwrap();
        assert!((molality - 10.0).abs() < 1e-9);
        assert!((curve.freezing_k(molality) - 251.15).abs() < 1e-9);
        let acid = [("SO4-2", 4.0, Phase::Aqueous), ("H+", 8.0, Phase::Aqueous)];
        let (curve, molality) = of(&solution(&acid)).unwrap();
        assert!((curve.freezing_k(molality) - 244.95).abs() < 1e-9);
    }

    #[test]
    fn a_mixture_is_not_a_solution_of_one_substance() {
        for mixture in [
            [("Cl-", 1.0, Phase::Aqueous), ("Na+", 1.0, Phase::Aqueous)],
            // Half neutralised.
            [("Cl-", 1.0, Phase::Aqueous), ("H+", 0.5, Phase::Aqueous)],
            [("NO3-", 1.0, Phase::Aqueous), ("NH4+", 1.0, Phase::Aqueous)],
            [
                ("sucrose", 1.0, Phase::Aqueous),
                ("ethanol", 6.0, Phase::Liquid),
            ],
            [
                ("sucrose", 1.0, Phase::Aqueous),
                ("K+", 0.1, Phase::Aqueous),
            ],
        ] {
            assert!(of(&solution(&mixture)).is_none(), "{mixture:?}");
        }
        let spiked = solution(&[
            ("sucrose", 1.0, Phase::Aqueous),
            ("ethanol", 6.0, Phase::Liquid),
        ]);
        assert!((mingled(&spiked) - 6.0).abs() < 1e-9);
    }
}
