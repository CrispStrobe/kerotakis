//! What a little of a liquid does in much water.
//!
//! The group model of [`crate::flash_point`] is made from boiling mixtures.
//! In the cold, and where there is little of the liquid, it makes alcohols and
//! acetone up to three times too active: water closes around a lone molecule,
//! which gives off heat, and the model knows nothing of it. Measured are, for
//! each liquid that mixes with water in every proportion, Henry's constant,
//! the heat of dissolving and the two heat capacities. They fix its activity
//! coefficient `γ∞` in very much water at any temperature:
//!
//! `ln γ∞(T) = ln γ∞(T₀) + ΔH/R (1/T - 1/T₀) - ΔC/R (ln(T/T₀) + T₀/T - 1)`,
//!
//! with `γ∞(T₀)` the moles in a kilogram of water over Henry's constant and
//! the pressure of the pure liquid.
//!
//! # The bridge
//!
//! With `δᵢ = ln γ∞ᵢ(measured) - ln γ∞ᵢ(model)` the excess Gibbs energy of
//! `N` moles is changed by `RT x_w^m Σ δᵢ nᵢ`. Its derivatives are
//!
//! * for a liquid `ln γᵢ += x_w^m (δᵢ - m Σ δⱼ xⱼ)`,
//! * for the water `ln γ_w += m x_w^(m-1) (1 - x_w) Σ δⱼ xⱼ`,
//!
//! so liquid and water stay consistent with one another (Gibbs and Duhem),
//! thin solutions follow the measurement and strong ones the model. One `m`
//! holds for all. It was set by nine vapours over spirit (Smith 1975, the
//! test in [`crate::gas_boundary`]); methanol, 1-propanol and acetone, and
//! ethanol of another source, only test it.
//!
//! # In an alkane
//!
//! There the model makes a lone alcohol up to four times too much at home. What
//! isooctane takes up out of the gas is measured, and the funnel and the column
//! ([`crate::bench`]) use it beside the value in water. Mixtures do not.
//!
//! # Limits
//!
//! Outside 0 to 100 °C the change of 0 or 100 °C is used. A liquid without a
//! row, or without water beside it, is left to the model.

use std::sync::OnceLock;

use kerotakis_thermo::unifac::GroupDecomposition;
use serde::Deserialize;

use crate::units::Kelvin;

const WATER: &str = "water";
const GAS_CONSTANT: f64 = 8.314_462_618;
const KPA_PER_BAR: f64 = 100.0;
/// How fast the measured value for much water gives way to the model.
const SHARPNESS: f64 = 8.0;
/// 2,2,4-Trimethylpentane: 114.23 g/mol at 0.692 g/mL, and its groups.
const ISOOCTANE_L_PER_MOL: f64 = 0.1651;
const ISOOCTANE: [(u32, u32); 4] = [(1, 5), (2, 1), (3, 1), (4, 1)];
const COLDEST_K: f64 = 273.15;
const HOTTEST_K: f64 = 373.15;
/// Moles beside one of water that stand for "very little".
const VERY_LITTLE: f64 = 1e-9;

#[derive(Deserialize)]
struct DataFile {
    schema: u32,
    source: Vec<Source>,
    liquid: Vec<Row>,
}

#[derive(Deserialize)]
#[allow(dead_code)] // the citation and its address are for the reader
struct Source {
    id: String,
    citation: String,
    url: String,
}

#[derive(Deserialize)]
struct Row {
    key: String,
    henry_mol_per_kg_bar: f64,
    heat_evolved_kj_per_mol: f64,
    celsius: f64,
    dissolved_cp: f64,
    log_gas_to_isooctane: Option<f64>,
    sources: Vec<String>,
}

fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let file: DataFile = toml::from_str(include_str!(
            "../../../data/solutions/thin-solutions-v1.toml"
        ))
        .expect("the table of thin solutions parses");
        assert_eq!(file.schema, 1, "thin solutions schema");
        for id in file.liquid.iter().flat_map(|row| &row.sources) {
            assert!(
                file.source.iter().any(|source| source.id == *id),
                "unknown source {id}"
            );
        }
        file.liquid
    })
}

impl Row {
    /// `ln γ` of this liquid in very much water.
    fn ln_gamma(&self, kelvin: f64) -> Option<f64> {
        let standard = Kelvin::STANDARD.0;
        let pure_bar = crate::dryness::pure_vapour_pressure_kpa(&self.key, standard)? / KPA_PER_BAR;
        let water = 1000.0 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
        let liquid = crate::species::lookup_key(&self.key)?.heat_capacity;
        let capacity = self.dissolved_cp - liquid;
        let measured_at = self.celsius + COLDEST_K;
        let heat = -1000.0 * self.heat_evolved_kj_per_mol + capacity * (standard - measured_at);
        Some(
            (water / (self.henry_mol_per_kg_bar * pure_bar)).ln()
                + heat / GAS_CONSTANT * (1.0 / kelvin - 1.0 / standard)
                - capacity / GAS_CONSTANT * ((kelvin / standard).ln() + standard / kelvin - 1.0),
        )
    }
}

/// `ln γ∞` measured less that of the group model.
fn gap(row: &Row, kelvin: f64) -> Option<f64> {
    let at = kelvin.clamp(COLDEST_K, HOTTEST_K);
    let thin = [(WATER, 1.0), (row.key.as_str(), VERY_LITTLE)];
    let modelled = crate::flash_point::by_groups(&thin, at)?[1];
    Some(row.ln_gamma(at)? - modelled.ln())
}

/// Whether a liquid has a row.
pub(crate) fn is_measured(key: &str) -> bool {
    rows().iter().any(|row| row.key == key)
}

/// How many times more active than by the group model a liquid is in very
/// much water; one for a liquid without a row.
pub(crate) fn measured_over_modelled(key: &str, kelvin: f64) -> f64 {
    rows()
        .iter()
        .find(|row| row.key == key)
        .and_then(|row| gap(row, kelvin))
        .map_or(1.0, f64::exp)
}

/// The activity coefficient of a little of a liquid in much isooctane at 25 C,
/// from what it leaves in the gas above: `RT / (K p V)`.
fn gamma_in_isooctane(row: &Row) -> Option<f64> {
    let standard = Kelvin::STANDARD.0;
    let k = 10f64.powf(row.log_gas_to_isooctane?);
    let kpa = crate::dryness::pure_vapour_pressure_kpa(&row.key, standard)?;
    // J/mol over kPa is litres per mole.
    Some(GAS_CONSTANT * standard / (k * kpa * ISOOCTANE_L_PER_MOL))
}

/// How many times more active than by the group model a liquid is in very
/// much of an alkane; one for a liquid without a measurement. It was measured
/// in isooctane at 25 C. The other alkanes and temperatures get the same
/// factor: what sets them apart is left to the model.
pub(crate) fn measured_over_modelled_in_alkane(key: &str, groups: &GroupDecomposition) -> f64 {
    rows()
        .iter()
        .find(|row| row.key == key)
        .and_then(gamma_in_isooctane)
        .and_then(|measured| {
            let isooctane = ISOOCTANE.iter().copied().collect();
            let standard = Kelvin::STANDARD.0;
            let modelled =
                kerotakis_thermo::lle::try_infinite_dilution_gamma(groups, &isooctane, standard);
            Some(measured / modelled.ok()?)
        })
        .unwrap_or(1.0)
}

/// Bring the activity coefficients of one solution to what was measured in
/// much water.
pub(crate) fn correct<K: AsRef<str>>(liquid: &[(K, f64)], gamma: &mut [f64], kelvin: f64) {
    let total: f64 = liquid.iter().map(|(_, n)| n).sum();
    let Some(water) = liquid.iter().position(|(key, _)| key.as_ref() == WATER) else {
        return;
    };
    let of_water = liquid[water].1 / total;
    if of_water <= 0.0 {
        return;
    }
    let known: Vec<(usize, &Row)> = liquid
        .iter()
        .enumerate()
        .filter_map(|(i, (key, _))| Some((i, rows().iter().find(|r| r.key == key.as_ref())?)))
        .collect();
    if known.is_empty() {
        return;
    }
    let gap: Vec<(usize, f64)> = known
        .iter()
        .filter_map(|(i, row)| Some((*i, gap(row, kelvin)?)))
        .collect();
    let sum: f64 = gap.iter().map(|(i, gap)| gap * liquid[*i].1 / total).sum();
    let share = of_water.powf(SHARPNESS);
    // Every liquid thins the water, also one without a row.
    for (i, gamma) in gamma.iter_mut().enumerate() {
        let own = gap
            .iter()
            .find(|(j, _)| *j == i)
            .map_or(0.0, |(_, gap)| *gap);
        *gamma *= if i == water {
            (SHARPNESS * share / of_water * (1.0 - of_water) * sum).exp()
        } else {
            (share * (own - SHARPNESS * sum)).exp()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flash_point::{activity_coefficients, by_groups};

    /// At a temperature in Celsius the pressures in mm Hg of the pure liquid
    /// and of water, then mole fractions of the liquid in the solution and in
    /// the vapour over it: International Critical Tables, vol. III (1928),
    /// pp. 290-291, from the partial pressures given there. Rows in brackets,
    /// which are not measured, are left out. Nothing here set the rule.
    #[rustfmt::skip]
    // 0.318 is a mole fraction, not a part of pi.
    #[allow(clippy::type_complexity, clippy::approx_constant)]
    const MEASURED: &[(&str, f64, f64, f64, &[(f64, f64)])] = &[
        ("methanol", 39.9, 260.7, 54.7, &[(0.1499, 0.6277), (0.1785, 0.6623), (0.2107, 0.6961), (0.2731, 0.7375), (0.3106, 0.7571), (0.4010, 0.7956), (0.4700, 0.8180), (0.5580, 0.8530), (0.6890, 0.9002), (0.8600, 0.9571)]),
        ("methanol", 59.4, 609.3, 145.4, &[(0.2217, 0.6628), (0.2740, 0.7015), (0.3324, 0.7380), (0.3980, 0.7670), (0.4708, 0.7983), (0.5550, 0.8293), (0.6920, 0.8837), (0.7850, 0.9174), (0.8590, 0.9460)]),
        ("propan_1_ol", 30.3, 28.5, 32.2, &[(0.0866, 0.3575), (0.1577, 0.3660), (0.3902, 0.3936), (0.5550, 0.4213)]),
        ("propan_1_ol", 49.9, 90.0, 92.0, &[(0.0904, 0.3607), (0.1597, 0.3727), (0.3047, 0.3925), (0.4114, 0.4088), (0.5550, 0.4350), (0.7390, 0.5290), (0.8200, 0.5944)]),
        ("propan_1_ol", 65.9, 198.8, 195.6, &[(0.0887, 0.3604), (0.1581, 0.3664), (0.3028, 0.3981), (0.4782, 0.4290), (0.5550, 0.4543), (0.7390, 0.5511), (0.8200, 0.6210)]),
        ("propan_1_ol", 79.8, 374.6, 352.6, &[(0.0856, 0.3542), (0.1558, 0.3705), (0.3012, 0.4060), (0.4782, 0.4376), (0.5550, 0.4641), (0.7390, 0.5689), (0.8200, 0.6427)]),
        ("ethanol", 20.0, 43.6, 17.5, &[(0.2068, 0.5847), (0.2811, 0.6184), (0.3697, 0.6448), (0.4771, 0.6813), (0.6100, 0.7341), (0.7787, 0.8268), (0.9504, 0.9570)]),
        ("ethanol", 40.0, 134.0, 54.3, &[(0.0416, 0.3427), (0.0891, 0.4775), (0.1435, 0.5421), (0.2068, 0.5787), (0.2811, 0.6046), (0.3697, 0.6355), (0.4771, 0.6715), (0.6100, 0.7189), (0.7787, 0.8116), (0.9504, 0.9498)]),
        ("ethanol", 55.0, 283.0, 117.0, &[(0.0416, 0.3488), (0.0891, 0.4758), (0.1435, 0.5332), (0.2068, 0.5697), (0.2811, 0.5944), (0.3697, 0.6224), (0.4771, 0.6595), (0.6100, 0.7130), (0.7787, 0.8101), (0.9504, 0.9483)]),
        ("ethanol", 75.0, 667.0, 287.0, &[(0.0416, 0.3429), (0.0891, 0.4560), (0.1435, 0.5145), (0.2068, 0.5545), (0.2811, 0.5823), (0.3697, 0.6083), (0.4771, 0.6439), (0.6100, 0.7034), (0.7787, 0.8012), (0.9504, 0.9474)]),
        ("propanone", 25.0, 229.0, 23.0, &[(0.0333, 0.5846), (0.0720, 0.7404), (0.1170, 0.8077), (0.1710, 0.8389), (0.2360, 0.8690), (0.3180, 0.8444), (0.4200, 0.8770), (0.5540, 0.9192), (0.7370, 0.9187)]),
        ("propanone", 30.0, 281.0, 31.0, &[(0.0333, 0.5802), (0.0720, 0.7385), (0.1170, 0.8171), (0.1710, 0.8220), (0.2360, 0.8626), (0.3180, 0.8438), (0.4200, 0.8761), (0.5540, 0.9184), (0.7370, 0.9183)]),
        ("propanone", 45.0, 505.0, 71.0, &[(0.0333, 0.5706), (0.0720, 0.7328), (0.1170, 0.7931), (0.1710, 0.8049), (0.2360, 0.8414), (0.3180, 0.8378), (0.4200, 0.8621), (0.5540, 0.8949), (0.7370, 0.9038)]),
        ("propanone", 60.0, 860.0, 149.0, &[(0.0333, 0.5605), (0.0720, 0.7052), (0.1170, 0.7678), (0.1710, 0.7734), (0.2360, 0.8109), (0.3180, 0.8235), (0.4200, 0.8432), (0.5540, 0.8682), (0.7370, 0.8800)]),
    ];

    /// How far the vapour is off, root mean square of the mole fraction.
    fn off(key: &str, thin: bool) -> f64 {
        let mut all = Vec::new();
        for (_, celsius, pure, water, points) in MEASURED.iter().filter(|(k, ..)| *k == key) {
            let kelvin = celsius + COLDEST_K;
            for (x, y) in *points {
                let mix = [(key, *x), (WATER, 1.0 - x)];
                let gamma = if thin {
                    activity_coefficients(&mix, kelvin)
                } else {
                    by_groups(&mix, kelvin)
                }
                .unwrap();
                let (own, waters) = (gamma[0] * x * pure, gamma[1] * (1.0 - x) * water);
                all.push((own / (own + waters) - y).powi(2));
            }
        }
        (all.iter().sum::<f64>() / all.len() as f64).sqrt()
    }

    #[test]
    fn vapours_it_was_not_made_from_come_out_better() {
        for (key, within) in [
            ("methanol", 0.030),
            ("ethanol", 0.020),
            ("propan_1_ol", 0.030),
            ("propanone", 0.036),
        ] {
            let (model, now) = (off(key, false), off(key, true));
            eprintln!("{key}: {model:.4} by the model, {now:.4} now");
            assert!(now < within, "{key}: {now}");
            assert!(now < model + 0.002, "{key}: {now}, {model} without");
        }
    }

    /// Moles per litre in 2,2,4-trimethylpentane over those in the water, both
    /// layers shaken together at 25 C, as a decimal logarithm: T. W. Stephens
    /// and others, Global J. Phys. Chem. 3 (2012) 9, Table 2 (their reference
    /// 95). The constants here come from Table 1 there, other measurements.
    #[test]
    fn it_shares_out_between_two_layers_nearer_to_the_measurements() {
        const WATER_LITRES: f64 = 0.01807;
        let solvent = ISOOCTANE.into_iter().collect();
        let (mut model_off, mut now_off) = (0.0, 0.0);
        for (key, measured) in [
            ("ethanol", -1.997),
            ("propan_1_ol", -1.417),
            ("propanone", -0.802),
        ] {
            let groups = crate::bench::partition_groups(&crate::SpeciesId::new(key)).unwrap();
            let gamma = |solvent| {
                kerotakis_thermo::lle::try_infinite_dilution_gamma(&groups, solvent, 298.15)
                    .unwrap()
            };
            let ratio = gamma(&crate::bench::water_groups()) / gamma(&solvent);
            let model = (ratio * WATER_LITRES / ISOOCTANE_L_PER_MOL).log10();
            let now = model + measured_over_modelled(key, 298.15).log10()
                - measured_over_modelled_in_alkane(key, &groups).log10();
            eprintln!("{key}: {measured} measured, {model:.3} by the model, {now:.3} now");
            assert!((now - measured).abs() < (model - measured).abs(), "{key}");
            model_off += (model - measured).powi(2) / 3.0;
            now_off += (now - measured).powi(2) / 3.0;
        }
        assert!(now_off.sqrt() < 0.12 && model_off.sqrt() > 0.35);
    }

    /// Henry's constant comes back from the pressure over a thin solution.
    #[test]
    fn a_thin_solution_has_the_pressure_measured_over_it() {
        for row in rows() {
            let moles = 0.001;
            let mix = [
                (row.key.as_str(), moles),
                (WATER, 1000.0 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL),
            ];
            let gamma = activity_coefficients(&mix, 298.15).unwrap();
            let pure = crate::dryness::pure_vapour_pressure_kpa(&row.key, 298.15).unwrap();
            let bar = gamma[0] * moles / (moles + mix[1].1) * pure / KPA_PER_BAR;
            let henry = moles / bar;
            assert!(
                (henry / row.henry_mol_per_kg_bar - 1.0).abs() < 0.002,
                "{}: {henry}",
                row.key
            );
        }
    }

    /// What one liquid gains in activity the others lose, as the law of Gibbs
    /// and Duhem has it: `Σ xᵢ d ln γᵢ = 0`, with two dissolved liquids too.
    #[test]
    fn the_coefficients_agree_with_one_another() {
        for kelvin in [283.15, 333.15] {
            for step in [(1.0, 0.0), (0.0, 1.0)] {
                let ln = |d: f64| {
                    let mix = [
                        ("ethanol", 0.06 + d * step.0),
                        ("propanone", 0.03 + d * step.1),
                        (WATER, 0.91),
                    ];
                    let gamma = activity_coefficients(&mix, kelvin).unwrap();
                    gamma.into_iter().map(f64::ln).collect::<Vec<_>>()
                };
                let (more, less) = (ln(1e-4), ln(-1e-4));
                let sum: f64 = [0.06, 0.03, 0.91]
                    .iter()
                    .zip(more.iter().zip(&less))
                    .map(|(x, (a, b))| x * (a - b) / 2e-4)
                    .sum();
                assert!(sum.abs() < 1e-5, "{sum} at {kelvin}");
                assert!((more[0] - less[0]).abs() > 1e-5);
            }
        }
    }

    /// Strong spirit is the model's.
    #[test]
    fn strong_mixtures_are_left_to_the_model() {
        for row in rows() {
            let mix = [(row.key.as_str(), 0.6), (WATER, 0.4)];
            let (now, model) = (
                activity_coefficients(&mix, 298.15).unwrap(),
                by_groups(&mix, 298.15).unwrap(),
            );
            for (now, model) in now.iter().zip(&model) {
                assert!(
                    (now / model - 1.0).abs() < 0.01,
                    "{}: {now} {model}",
                    row.key
                );
            }
        }
    }
}
