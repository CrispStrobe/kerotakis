//! How much room a liquid takes at its own temperature and in its mixture.
//!
//! The registry gives every liquid one density, near 25 °C. A measuring
//! cylinder, a float and a hot flask read the real volume, which differs in
//! two ways that have measurements behind them:
//!
//! - **Temperature.** Water follows the saturated-liquid density of IAPWS
//!   SR1-86(1992), which has the maximum at 4 °C in it.
//! - **Mixing.** Ethanol and water take up less room together than apart
//!   (50 mL and 50 mL make about 96 mL). The Bureau of Standards measured the
//!   density of the mixtures from 10 to 40 °C.
//!
//! Both act as a factor on the registry volume that is exactly 1 for a pure
//! liquid at 25 °C, so an amount measured out at room temperature is the
//! amount it was before. Other liquids keep the factor 1: no expansion data
//! for them are on file.

use std::sync::OnceLock;

use crate::species::{self, Phase};
use crate::units::{Kelvin, Liters};
use crate::vessel::Portion;

/// W. Wagner and A. Pruss, J. Phys. Chem. Ref. Data 22 (1993) 783, equation 2,
/// adopted as IAPWS SR1-86(1992).
const DENSITY_TERMS: [(f64, f64); 6] = [
    (1.992_740_64, 1.0 / 3.0),
    (1.099_653_42, 2.0 / 3.0),
    (-0.510_839_303, 5.0 / 3.0),
    (-1.754_934_79, 16.0 / 3.0),
    (-45.517_035_2, 43.0 / 3.0),
    (-6.746_944_50e5, 110.0 / 3.0),
];
const WATER_CRITICAL_K: f64 = 647.096;
const WATER_CRITICAL_G_PER_ML: f64 = 0.322;
const REFERENCE_K: f64 = 298.15;
/// The correlation starts at the triple point; supercooled water is held there.
const WATER_RANGE_K: (f64, f64) = (273.16, 640.0);

/// Density of saturated liquid water, g/mL.
pub fn water_g_per_ml(t_k: f64) -> f64 {
    let tau = 1.0 - t_k.clamp(WATER_RANGE_K.0, WATER_RANGE_K.1) / WATER_CRITICAL_K;
    WATER_CRITICAL_G_PER_ML
        * (1.0
            + DENSITY_TERMS
                .iter()
                .map(|(b, power)| b * tau.powf(*power))
                .sum::<f64>())
}

const MIXTURE_TABLE: &str = include_str!("../../../data/thermo/nbs-ethanol-water-density.tsv");
const MIXTURE_CELSIUS: [f64; 7] = [10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0];

fn mixture_rows() -> &'static [(f64, [f64; 7])] {
    static ROWS: OnceLock<Vec<(f64, [f64; 7])>> = OnceLock::new();
    ROWS.get_or_init(|| {
        MIXTURE_TABLE
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| {
                let mut numbers = line
                    .split_whitespace()
                    .map(|cell| cell.parse::<f64>().expect("a number in the density table"));
                let percent = numbers.next().expect("a weight per cent");
                let mut row = [0.0; 7];
                for cell in &mut row {
                    *cell = numbers.next().expect("seven densities a row");
                }
                (percent, row)
            })
            .collect()
    })
}

/// Density of an ethanol-water mixture, g/mL, at `fraction` ethanol by mass.
/// Straight lines between the table's points, continued beyond 10 and 40 °C.
fn ethanol_water_g_per_ml(fraction: f64, t_k: f64) -> f64 {
    let celsius = t_k - 273.15;
    let column = MIXTURE_CELSIUS
        .windows(2)
        .position(|pair| celsius < pair[1])
        .unwrap_or(MIXTURE_CELSIUS.len() - 2);
    let along = (celsius - MIXTURE_CELSIUS[column])
        / (MIXTURE_CELSIUS[column + 1] - MIXTURE_CELSIUS[column]);
    let at = |row: &[f64; 7]| row[column] + along * (row[column + 1] - row[column]);
    let rows = mixture_rows();
    let percent = (fraction * 100.0).clamp(0.0, 100.0);
    let upper = rows
        .iter()
        .position(|(edge, _)| *edge >= percent)
        .unwrap_or(rows.len() - 1)
        .max(1);
    let (low, high) = (&rows[upper - 1], &rows[upper]);
    let share = (percent - low.0) / (high.0 - low.0);
    at(&low.1) + share * (at(&high.1) - at(&low.1))
}

/// The real volume of `water_ml` and `ethanol_ml`, each measured at 25 °C,
/// once they are one liquid at `t_k`.
pub fn water_ethanol_ml(water_ml: f64, ethanol_ml: f64, t_k: f64) -> f64 {
    let water = water_ml * water_g_per_ml(REFERENCE_K) / water_g_per_ml(t_k);
    if ethanol_ml <= 0.0 {
        return water;
    }
    let pure = |fraction: f64, t: f64| ethanol_water_g_per_ml(fraction, t);
    let ethanol = ethanol_ml * pure(1.0, REFERENCE_K) / pure(1.0, t_k);
    if water_ml <= 0.0 {
        return ethanol;
    }
    let grams_water = water_ml * pure(0.0, REFERENCE_K);
    let grams_ethanol = ethanol_ml * pure(1.0, REFERENCE_K);
    let fraction = grams_ethanol / (grams_water + grams_ethanol);
    // The contraction is small and nearly free of temperature, so it is read
    // inside the measured range and the expansion is left to the pure liquids.
    let measured = t_k.clamp(283.15, 313.15);
    let ideal = fraction / pure(1.0, measured) + (1.0 - fraction) / pure(0.0, measured);
    let contraction = 1.0 / pure(fraction, measured) / ideal;
    (water + ethanol) * contraction
}

/// Volume of the liquid portions among `contents` at `temperature`.
pub fn liquid_volume(contents: &[Portion], temperature: Kelvin) -> Liters {
    let (mut water, mut ethanol, mut others) = (0.0, 0.0, 0.0);
    for portion in contents.iter().filter(|p| p.phase == Phase::Liquid) {
        let Some(data) = species::lookup(&portion.species) else {
            continue;
        };
        let litres = data.liters_from_moles(portion.moles).0;
        match portion.species.0.as_str() {
            "water" => water += litres,
            "ethanol" => ethanol += litres,
            _ => others += litres,
        }
    }
    let pair_ml = water_ethanol_ml(water * 1000.0, ethanol * 1000.0, temperature.0);
    Liters(others + pair_ml / 1000.0)
}

/// The same liquids measured out at 25 °C, each on its own.
pub fn reference_volume(contents: &[Portion]) -> Liters {
    Liters(
        contents
            .iter()
            .filter(|p| p.phase == Phase::Liquid)
            .filter_map(|p| species::lookup(&p.species).map(|d| d.liters_from_moles(p.moles).0))
            .sum(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_is_densest_near_four_degrees_and_expands_to_the_boil() {
        // Handbook densities of water at one atmosphere, not used in the fit.
        for (celsius, density) in [
            (4.0, 0.99997),
            (25.0, 0.99705),
            (60.0, 0.98320),
            (100.0, 0.95840),
        ] {
            let got = water_g_per_ml(celsius + 273.15);
            assert!((got - density).abs() < 1e-4, "{celsius}: {got}");
        }
        assert!(water_g_per_ml(277.15) > water_g_per_ml(274.15));
        assert!(water_g_per_ml(277.15) > water_g_per_ml(281.15));
    }

    #[test]
    fn a_pure_liquid_at_room_temperature_keeps_its_volume() {
        assert!((water_ethanol_ml(100.0, 0.0, 298.15) - 100.0).abs() < 1e-12);
        assert!((water_ethanol_ml(0.0, 100.0, 298.15) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn alcohol_and_water_take_less_room_together() {
        let both = water_ethanol_ml(50.0, 50.0, 298.15);
        assert!((96.0..97.2).contains(&both), "{both}");
        // A drop of either changes almost nothing, and the two ends join up.
        assert!((water_ethanol_ml(100.0, 1e-6, 298.15) - 100.0).abs() < 1e-5);
        assert!((water_ethanol_ml(1e-6, 100.0, 298.15) - 100.0).abs() < 1e-5);
        // Neither the hot nor the cold mixture leaves the pure liquids' range.
        for t in [265.0, 340.0] {
            let sum = water_ethanol_ml(50.0, 0.0, t) + water_ethanol_ml(0.0, 50.0, t);
            let mixed = water_ethanol_ml(50.0, 50.0, t);
            assert!(mixed < sum && mixed > 0.95 * sum, "{t}: {mixed} of {sum}");
        }
    }

    #[test]
    fn hot_ethanol_extrapolates_close_to_its_boiling_density() {
        // 0.7367 g/mL at 78.3 °C is the commonly tabulated value.
        let got = ethanol_water_g_per_ml(1.0, 351.45);
        assert!((got - 0.7367).abs() < 0.004, "{got}");
    }
}
