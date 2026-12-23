//! Borax in water, measured every five degrees.
//!
//! The registry's two solubilities cannot carry this salt: the solid in
//! contact changes near 61 °C and the curve bends there, so neither a line
//! nor a van 't Hoff fit between 20 and 100 °C comes near 60 or 80 °C.

/// Weight per cent of the DECAHYDRATE in the saturated solution at 0, 5,
/// 10 ... 100 °C: U.S. Borax, "Borax Decahydrate" product data sheet
/// (9/2024), table "Solubility in water",
/// <https://borax.com/resources/data-sheets/borax-decahydrate>.
const DECAHYDRATE_PERCENT: [f64; 21] = [
    1.99, 2.46, 3.09, 3.79, 4.70, 5.80, 7.20, 9.02, 11.22, 14.21, 17.91, 23.22, 30.32, 33.89,
    36.94, 40.18, 44.31, 48.52, 53.18, 58.94, 65.63,
];
/// Na2B4O7 over Na2B4O7·10H2O.
const ANHYDROUS_PER_DECAHYDRATE: f64 = 201.22 / 381.37;

/// Grams of the anhydrous salt that 100 g of water holds at `t_k`, the
/// water the crystals bring with them counted as water. Linear between
/// readings, held at the ends.
pub fn g_per_100_g(key: &str, t_k: f64) -> Option<f64> {
    if key != "Na2B4O7" || !t_k.is_finite() {
        return None;
    }
    let step = ((t_k - 273.15) / 5.0).clamp(0.0, 20.0);
    let low = (step.floor() as usize).min(19);
    let (a, b) = (DECAHYDRATE_PERCENT[low], DECAHYDRATE_PERCENT[low + 1]);
    let salt = (a + (b - a) * (step - low as f64)) / 100.0 * ANHYDROUS_PER_DECAHYDRATE;
    Some(100.0 * salt / (1.0 - salt))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3.17 g per 100 g of water at 25 °C is the CRC Handbook's figure,
    /// which this table was not made from.
    #[test]
    fn it_meets_an_independent_reading() {
        let g = g_per_100_g("Na2B4O7", 298.15).unwrap();
        assert!((g - 3.17).abs() < 0.03, "{g}");
        assert!(g_per_100_g("NaCl", 298.15).is_none());
    }

    #[test]
    fn it_rises_all_the_way_and_stops_at_the_ends() {
        let at = |c: f64| g_per_100_g("Na2B4O7", 273.15 + c).unwrap();
        assert!((0..20).all(|i| at(5.0 * i as f64) < at(5.0 * i as f64 + 5.0)));
        assert_eq!(at(-10.0), at(0.0));
        assert_eq!(at(120.0), at(100.0));
    }
}
