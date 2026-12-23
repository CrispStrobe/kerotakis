//! Surface tension of the liquid in a vessel, from what it is made of.
//!
//! **Pure liquids.** Water from IAPWS R1-76 ([`crate::properties`]); the
//! others `a - b t` (mN/m, t in °C) from J. J. Jasper, "The surface tension of
//! pure liquid compounds", J. Phys. Chem. Ref. Data 1 (1972) 841, tables 7.2,
//! 8, 9, 44.2, 51.4 and 58.2.
//!
//! **Water with an organic liquid.** The surface is richer in the organic than
//! the bulk. M. Tamura, M. Kurata and H. Odani, Bull. Chem. Soc. Jpn. 28 (1955)
//! 83, estimate its share there from the two pure tensions, the molar volumes
//! and one size number `q`; used as printed in Topping et al., Atmos. Chem.
//! Phys. 7 (2007) 2371, eqs. 3 to 5 (the 1955 paper itself was not read). They
//! quote errors below 10 % for `q < 5`. Against the measurements of Habrdová
//! et al. (2004, doi:10.1021/je049955d) it misses by at most 4 mN/m for
//! butanone and 2 for ethylene glycol, and by up to 12 for 1-butanol.
//!
//! Dissolved salts raise the tension by a few per cent at most; that is left
//! out. Soap and detergent are not here: [`crate::surface_tension`] adds them.

use crate::species::{self, Phase};
use crate::vessel::Vessel;

/// (registry key, a, b, size number for mixing with water).
/// The size number is the count of carbon atoms for alcohols and fatty acids,
/// one less for ketones; none means that no rule is stated or that the liquid
/// does not mix with water.
const LIQUIDS: &[(&str, f64, f64, Option<f64>)] = &[
    ("methanol", 24.00, 0.0773, Some(1.0)),
    ("ethanol", 24.05, 0.0832, Some(2.0)),
    ("propan_1_ol", 25.26, 0.0777, Some(3.0)),
    ("isopropanol", 22.90, 0.0789, Some(3.0)),
    ("butan_1_ol", 27.18, 0.08983, Some(4.0)),
    ("ethylene_glycol", 50.21, 0.0890, Some(2.0)),
    ("formic_acid", 39.87, 0.1098, Some(1.0)),
    ("CH3COOH", 29.58, 0.0994, Some(2.0)),
    ("propanoic_acid", 28.68, 0.0993, Some(3.0)),
    ("butanoic_acid", 28.35, 0.0920, Some(4.0)),
    ("propanone", 26.26, 0.112, Some(2.0)),
    ("butanone", 26.77, 0.1122, Some(3.0)),
    ("ethyl_acetate", 26.29, 0.1161, None),
    ("methyl_acetate", 27.95, 0.1289, None),
    ("butyl_acetate", 27.55, 0.1068, None),
    ("pentane", 18.25, 0.11021, None),
    ("hexane", 20.44, 0.1022, None),
    ("heptane", 22.10, 0.0980, None),
    ("octane", 23.52, 0.09509, None),
];

/// Above this share of the volume a liquid without data hides the answer.
const NEGLIGIBLE_SHARE: f64 = 0.01;

struct Part {
    moles: f64,
    ml: f64,
    tension: f64,
    size: f64,
}

/// Volume of the water alone, mL.
pub(crate) fn water_ml(vessel: &Vessel) -> f64 {
    let water = |p: &&crate::vessel::Portion| p.species.0 == "water" && p.phase == Phase::Liquid;
    let litres = |p: &crate::vessel::Portion| {
        species::lookup(&p.species).map_or(0.0, |data| data.liters_from_moles(p.moles).0)
    };
    1000.0
        * vessel
            .contents
            .iter()
            .filter(water)
            .map(litres)
            .sum::<f64>()
}

/// Surface tension of the liquid's top, mN/m, or `None` when a liquid without
/// data takes part.
pub fn surface_tension_mn_m(vessel: &Vessel) -> Option<f64> {
    let t_k = vessel.temperature.0;
    let t_c = t_k - 273.15;
    let mut water = (0.0_f64, 0.0_f64);
    let mut mixed: Vec<Part> = Vec::new();
    let mut layers: Vec<(f64, f64, f64)> = Vec::new();
    let mut unknown_ml = 0.0;
    for portion in &vessel.contents {
        // Dissolved organic molecules count as they do in the liquid.
        if !matches!(portion.phase, Phase::Liquid | Phase::Aqueous) || portion.moles.0 <= 0.0 {
            continue;
        }
        let key = portion.species.0.as_str();
        let Some(data) = species::lookup(&portion.species) else {
            continue;
        };
        let ml = data.liters_from_moles(portion.moles).0 * 1000.0;
        if key == "water" {
            water.0 += portion.moles.0;
            water.1 += ml;
            continue;
        }
        match LIQUIDS.iter().find(|row| row.0 == key) {
            Some((_, a, b, Some(size))) => mixed.push(Part {
                moles: portion.moles.0,
                ml,
                tension: a - b * t_c,
                size: *size,
            }),
            Some((_, a, b, None)) if portion.phase == Phase::Liquid => {
                layers.push((ml, data.density, a - b * t_c));
            }
            None if portion.phase == Phase::Liquid => unknown_ml += ml,
            _ => {}
        }
    }
    let base_ml = water.1 + mixed.iter().map(|part| part.ml).sum::<f64>();
    let layer_ml: f64 = layers.iter().map(|layer| layer.0).sum();
    let total_ml = base_ml + layer_ml + unknown_ml;
    if total_ml <= 0.0 || unknown_ml > NEGLIGIBLE_SHARE * total_ml {
        return None;
    }
    // A light liquid that does not mix lies on top.
    if layer_ml > NEGLIGIBLE_SHARE * total_ml {
        let mean = |pick: fn(&(f64, f64, f64)) -> f64| {
            layers
                .iter()
                .map(|layer| layer.0 * pick(layer))
                .sum::<f64>()
                / layer_ml
        };
        if water.1 <= 0.0 || mean(|layer| layer.1) < 1.0 {
            return Some(mean(|layer| layer.2));
        }
    }
    let organic_ml: f64 = mixed.iter().map(|part| part.ml).sum();
    if water.1 <= 0.0 {
        return (organic_ml > 0.0)
            .then(|| mixed.iter().map(|p| p.ml * p.tension).sum::<f64>() / organic_ml);
    }
    let pure_water = crate::properties::water_surface_tension_mn_m(t_k.clamp(273.15, 373.15))
        .ok()?
        .value;
    if organic_ml <= 1e-9 {
        return Some(pure_water);
    }
    // Several organics act as one with their volume-averaged properties.
    let average =
        |pick: fn(&Part) -> f64| mixed.iter().map(|p| p.ml * pick(p)).sum::<f64>() / organic_ml;
    let organic_moles: f64 = mixed.iter().map(|part| part.moles).sum();
    Some(aqueous(
        (water.0, water.1 / water.0, pure_water),
        (
            organic_moles,
            organic_ml / organic_moles,
            average(|p| p.tension),
        ),
        average(|p| p.size),
        t_k,
    ))
}

/// Tamura, Kurata and Odani; each liquid is (mol, cm³/mol, mN/m).
fn aqueous(water: (f64, f64, f64), organic: (f64, f64, f64), q: f64, t_k: f64) -> f64 {
    let (vw, vo) = (water.0 * water.1, organic.0 * organic.1);
    // Mole fractions and amounts give the same ratio: the powers cancel.
    let bulk = (vw.powf(q) / vo * (vw + vo).powf(1.0 - q)).log10();
    let area = |tension: f64, volume: f64| tension * volume.powf(2.0 / 3.0);
    let pull = 0.441 * q / t_k * (area(organic.2, organic.1) / q - area(water.2, water.1));
    let ratio = 10.0_f64.powf(bulk + pull);
    // Water's share of the surface: share^q / (1 - share) = ratio.
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..60 {
        let share = 0.5 * (low + high);
        if share.powf(q) > ratio * (1.0 - share) {
            high = share;
        } else {
            low = share;
        }
    }
    let share = 0.5 * (low + high);
    (share * water.2.powf(0.25) + (1.0 - share) * organic.2.powf(0.25)).powi(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WATER: (f64, f64) = (18.07, 71.97);

    fn at_25(x: f64, volume: f64, tension: f64, q: f64) -> f64 {
        aqueous((1.0 - x, WATER.0, WATER.1), (x, volume, tension), q, 298.15)
    }

    #[test]
    fn dilute_solutions_match_the_measurements() {
        // Habrdova, Hovorka and Bartovska (2004), doi:10.1021/je049955d, read
        // from the NIST ThermoML archive: mole fraction, mN/m at 25 °C.
        for (x, measured) in [
            (2.96e-4, 70.0),
            (9.97e-4, 66.8),
            (4.05e-3, 58.6),
            (1.2048e-2, 48.8),
        ] {
            let model = at_25(x, 90.1, 23.97, 3.0);
            assert!((model - measured).abs() < 4.0, "butanone {x}: {model}");
        }
        for (x, measured) in [
            (1.0123e-2, 70.7),
            (4.5192e-2, 66.6),
            (0.100976, 62.5),
            (0.199955, 57.9),
        ] {
            let model = at_25(x, 55.9, 47.99, 2.0);
            assert!((model - measured).abs() < 2.0, "glycol {x}: {model}");
        }
    }

    #[test]
    fn the_ends_are_the_pure_liquids_and_the_way_between_only_falls() {
        assert!((at_25(1e-9, 58.7, 21.97, 2.0) - WATER.1).abs() < 0.01);
        assert!((at_25(1.0 - 1e-9, 58.7, 21.97, 2.0) - 21.97).abs() < 0.01);
        let mut last = f64::INFINITY;
        for step in 1..100 {
            let now = at_25(f64::from(step) / 100.0, 58.7, 21.97, 2.0);
            assert!(now < last);
            last = now;
        }
    }
}
