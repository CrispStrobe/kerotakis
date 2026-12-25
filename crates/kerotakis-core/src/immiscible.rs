//! Liquids that do not mix with water in every proportion: whether a beaker
//! holds one liquid or two, and which of the two lies on top.
//!
//! Three measured facts decide (`data/solutions/water-immiscible-v1.toml`):
//! how much of the liquid water takes up, how much water the liquid takes up,
//! and how much ethanol makes one solution of both. Nothing here names a
//! pair: a liquid needs a row, and no code.
//!
//! **Without a third liquid** the beaker holds one liquid when all of the
//! organic liquid fits into the water, or all of the water into it. Several
//! organic liquids share one layer, and each saturates the water in
//! proportion to its share of that layer (Raoult), so together they fit when
//! the sum of `amount / solubility` is at most one.
//!
//! **With a liquid that mixes with both**, such as ethanol, it takes a
//! certain amount to bring them together. Bonner (1910, in Seidell 1919)
//! measured it for some thirty liquids. For a gram of liquid and water
//! together in equal parts it follows from the solubility in water alone, over
//! four powers of ten, within a quarter for nine of the eleven liquids the
//! curve was laid through (benzaldehyde and isobutanol need a third less than
//! it says); and from equal to other proportions it changes in the same way
//! for all of them ([`SHAPE`]). Other liquids that mix with water count as
//! ethanol, gram for gram: an estimate. Dissolved salts, which drive the
//! liquids apart again, are not counted.

use crate::species::{self, Phase, SpeciesData};
use crate::vessel::Vessel;
use serde::Deserialize;
use std::sync::OnceLock;

pub use crate::solubility::Source;

const ZERO_CELSIUS_K: f64 = 273.15;
const WATER_BOILS_K: f64 = 373.15;

/// Less than half a drop over what dissolves makes no layer anybody sees, nor
/// does a fiftieth of what dissolved. Water drained off a layer is saturated,
/// and a tenth of a degree would otherwise give it a layer of its own.
const HALF_A_DROP_G: f64 = 0.01;
const A_FIFTIETH: f64 = 0.02;

/// Whether this much is a layer beside what the other liquid holds of it.
fn is_a_layer(excess_g: f64, dissolved_g: f64) -> bool {
    excess_g > HALF_A_DROP_G.max(A_FIFTIETH * dissolved_g)
}

/// A liquid and what it and water take up of one another.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Liquid {
    pub key: String,
    /// Celsius and per cent by mass of the liquid in water saturated with it.
    pub in_water: Vec<(f64, f64)>,
    /// Celsius and per cent by mass of water in the liquid.
    #[serde(default)]
    pub water_in: Vec<(f64, f64)>,
    /// Grams of ethanol that make half a gram of it and half a gram of water
    /// one liquid, at 0 C.
    #[serde(default)]
    pub one_with_ethanol: Option<f64>,
    /// What water holds of it is in the ledger as dissolved already.
    #[serde(default)]
    pub dissolved_is_booked_apart: bool,
    pub source: String,
    #[serde(default)]
    pub also_from: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    schema: u32,
    liquid: Vec<Liquid>,
    source: Vec<Source>,
}

fn file() -> &'static DataFile {
    static FILE: OnceLock<DataFile> = OnceLock::new();
    FILE.get_or_init(|| {
        let file: DataFile = toml::from_str(include_str!(
            "../../../data/solutions/water-immiscible-v1.toml"
        ))
        .expect("the table of immiscible liquids parses");
        assert_eq!(file.schema, 1, "schema of the immiscible liquids");
        for liquid in &file.liquid {
            for work in std::iter::once(&liquid.source).chain(&liquid.also_from) {
                assert!(
                    file.source.iter().any(|source| source.id == *work),
                    "{}: unknown source {work}",
                    liquid.key,
                );
            }
        }
        file
    })
}

/// The works the numbers were read from.
pub fn sources() -> &'static [Source] {
    &file().source
}

pub fn liquids() -> &'static [Liquid] {
    &file().liquid
}

pub fn row_for(key: &str) -> Option<&'static Liquid> {
    liquids().iter().find(|liquid| liquid.key == key)
}

/// Between the readings in proportion, beyond them the last one.
fn on(points: &[(f64, f64)], celsius: f64) -> f64 {
    let Some(above) = points.iter().position(|(t, _)| *t >= celsius) else {
        return points.last().map_or(0.0, |(_, value)| *value);
    };
    if above == 0 {
        return points[0].1;
    }
    let ((t0, v0), (t1, v1)) = (points[above - 1], points[above]);
    v0 + (v1 - v0) * (celsius - t0) / (t1 - t0)
}

impl Liquid {
    /// Mass fraction of the liquid in water saturated with it.
    pub fn in_water_at(&self, kelvin: f64) -> f64 {
        on(&self.in_water, kelvin - ZERO_CELSIUS_K) / 100.0
    }

    /// Grams of the liquid that a gram of water still takes up, beyond what
    /// the ledger has as dissolved already.
    fn taken_up_at(&self, kelvin: f64) -> f64 {
        if self.dissolved_is_booked_apart {
            return 0.0;
        }
        let fraction = self.in_water_at(kelvin);
        fraction / (1.0 - fraction)
    }

    /// Mass fraction of water in the liquid saturated with it.
    pub fn water_in_at(&self, kelvin: f64) -> f64 {
        on(&self.water_in, kelvin - ZERO_CELSIUS_K) / 100.0
    }

    /// Grams of ethanol per gram of liquid and water, in equal parts, that
    /// make them one.
    fn ethanol_for_equal_parts(&self) -> f64 {
        self.one_with_ethanol
            .unwrap_or_else(|| ethanol_by_solubility(self.in_water_at(ZERO_CELSIUS_K)))
    }
}

/// The curve through Bonner's liquids: ln(grams of ethanol) against
/// log10(per cent by mass in water), least squares over heptane, hexane,
/// toluene, benzene, benzaldehyde, chloroform, ethyl bromide, ethyl
/// propionate, ethyl acetate, isoamyl alcohol and isobutyl alcohol.
fn ethanol_by_solubility(in_water: f64) -> f64 {
    // The curve ends at heptane, the least soluble of them.
    let s = (100.0 * in_water).max(2.2e-4).log10();
    (-0.428 - 0.765 * s - 0.091 * s * s).exp()
}

/// How much ethanol other proportions take, against equal parts: the mass
/// fraction of the organic liquid in it and water together, and the mean over
/// Bonner's liquids. Single ones lie within 0.1 of it, up to 0.8.
const SHAPE: [(f64, f64); 9] = [
    (0.1, 0.85),
    (0.2, 0.95),
    (0.3, 1.03),
    (0.4, 1.03),
    (0.5, 1.0),
    (0.6, 0.94),
    (0.7, 0.85),
    (0.8, 0.71),
    (0.9, 0.44),
];

/// [`SHAPE`], brought to nothing at the two ends, where the water or the
/// organic liquid is just saturated without any ethanol.
fn shape(organic: f64, in_water: f64, water_in: f64) -> f64 {
    let (first, last) = (in_water.max(1e-6), 1.0 - water_in);
    let start = 0.1_f64.max(2.0 * first);
    let end = 0.9_f64.min(1.0 - 2.0 * water_in);
    let mut share = on(&SHAPE, organic);
    if organic < start {
        share *= ((organic / first).ln() / (start / first).ln()).max(0.0);
    }
    if organic > end {
        share *= ((last - organic) / (last - end)).max(0.0);
    }
    share
}

/// Liquids that mix with water and with the organic ones alike.
fn brings_together(key: &str) -> bool {
    crate::apparatus::WATER_MISCIBLE_LIQUIDS.contains(&key)
        || ["propan_1_ol", "acetonitrile"].contains(&key)
}

/// One organic liquid of a beaker.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Organic {
    pub key: &'static str,
    pub moles: f64,
    /// Moles of it that the water holds.
    pub in_water: f64,
}

/// A beaker with two liquids in it.
#[derive(Debug, Clone, PartialEq)]
pub struct TwoLiquids {
    /// The organic liquids, the largest first.
    pub organics: Vec<Organic>,
    pub organic_on_top: bool,
}

struct Amount {
    row: &'static Liquid,
    data: &'static SpeciesData,
    moles: f64,
    grams: f64,
}

/// The two liquids this vessel holds, or `None` for one.
pub fn two_liquids(vessel: &Vessel) -> Option<TwoLiquids> {
    let amounts: Vec<(&str, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid && p.moles.0 > crate::OBSERVABLE_MOLES)
        .map(|p| (p.species.0.as_str(), p.moles.0))
        .collect();
    let kelvin = vessel.temperature.0;
    let organics = organic_layer(&amounts, kelvin)?;
    Some(TwoLiquids {
        organic_on_top: floats(vessel, &organics),
        organics,
    })
}

/// The denser one sinks. Before a step has settled its heat a vessel can stand
/// far above the boil, where no density was measured.
fn floats(vessel: &Vessel, organics: &[Organic]) -> bool {
    let warmest = WATER_BOILS_K;
    let cooled: Vessel;
    let mut at = vessel;
    if vessel.temperature.0 > warmest {
        let mut copy = vessel.clone();
        copy.temperature = crate::Kelvin(warmest);
        cooled = copy;
        at = &cooled;
    }
    let (mut organic_g, mut organic_ml) = (0.0, 0.0);
    for (data, moles) in organics
        .iter()
        .filter_map(|o| Some((species::lookup_key(o.key)?, o.moles)))
    {
        organic_g += moles * data.molar_mass;
        organic_ml += data.liters_from_moles(crate::Moles(moles)).0
            * 1000.0
            * crate::volumetrics::relative_volume(data.key, at.temperature.0);
    }
    let Some((all_g, all_ml)) = crate::buoyancy::liquid_mass_and_volume(at) else {
        return true;
    };
    let watery = (all_g - organic_g) / (all_ml - organic_ml).max(1e-9);
    organic_g / organic_ml.max(1e-12) <= watery
}

/// The organic layer over or under the water of these liquids, `(key, moles)`,
/// or `None` where all is one liquid.
pub fn organic_layer(liquids: &[(&str, f64)], kelvin: f64) -> Option<Vec<Organic>> {
    let (mut water_g, mut between_g) = (0.0, 0.0);
    let mut organics: Vec<Amount> = Vec::new();
    for &(key, moles) in liquids {
        let Some(data) = species::lookup_key(key) else {
            continue;
        };
        let grams = moles * data.molar_mass;
        if key == "water" {
            water_g += grams;
        } else if brings_together(key) {
            between_g += grams;
        } else if let Some(row) = row_for(key) {
            organics.push(Amount {
                row,
                data,
                moles,
                grams,
            });
        }
    }
    if water_g <= 0.0 || organics.is_empty() {
        return None;
    }
    organics.sort_by(|a, b| b.grams.total_cmp(&a.grams));
    let organic_g: f64 = organics.iter().map(|o| o.grams).sum();
    let organic_moles: f64 = organics.iter().map(|o| o.moles).sum();
    let per_gram = |fraction: f64| fraction / (1.0 - fraction);

    // Does all of it fit into the water, or all of the water into it?
    let filled: f64 = organics
        .iter()
        .map(|o| o.grams / (o.row.taken_up_at(kelvin) * water_g))
        .sum();
    let water_taken: f64 = organics
        .iter()
        .map(|o| o.grams * per_gram(o.row.water_in_at(kelvin)))
        .sum();
    let dissolved_g = organic_g / filled;
    if !is_a_layer(organic_g - dissolved_g, dissolved_g)
        || !is_a_layer(water_g - water_taken, water_taken)
    {
        return None;
    }
    // Is there enough of a third liquid to bring them together?
    let mean = |of: &dyn Fn(&Amount) -> f64| {
        organics.iter().map(|o| o.grams * of(o)).sum::<f64>() / organic_g
    };
    let equal_parts = mean(&|o| o.row.ethanol_for_equal_parts().ln()).exp();
    let share = shape(
        organic_g / (organic_g + water_g),
        mean(&|o| o.row.in_water_at(kelvin)),
        mean(&|o| o.row.water_in_at(kelvin)),
    );
    if between_g > 0.0 && between_g >= (organic_g + water_g) * equal_parts * share {
        return None;
    }

    // What water holds of each goes by its share of the organic layer.
    let layer = organics
        .iter()
        .map(|o| {
            let soluble_g = o.row.taken_up_at(kelvin) * water_g;
            let in_water = soluble_g / o.data.molar_mass * o.moles / organic_moles;
            Organic {
                key: o.data.key,
                moles: o.moles,
                in_water: in_water.min(o.moles),
            }
        })
        .collect();
    Some(layer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kelvin, Moles, SpeciesId, VesselId};

    fn beaker(grams: &[(&str, f64)], celsius: f64) -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "beaker");
        vessel.temperature = Kelvin(ZERO_CELSIUS_K + celsius);
        for (key, grams) in grams {
            let data = species::lookup_key(key).unwrap_or_else(|| panic!("{key} unknown"));
            vessel.deposit(
                SpeciesId::new(key),
                Moles(grams / data.molar_mass),
                data.standard_phase,
            );
        }
        vessel
    }

    #[test]
    fn every_row_is_sound() {
        for liquid in liquids() {
            let name = &liquid.key;
            let data = species::lookup_key(name).unwrap_or_else(|| panic!("{name} unknown"));
            assert_eq!(data.standard_phase, Phase::Liquid, "{name}");
            assert!(!brings_together(name), "{name} mixes");
            for points in [&liquid.in_water, &liquid.water_in] {
                for pair in points.windows(2) {
                    assert!(pair[1].0 > pair[0].0, "{name}: temperatures");
                }
                for (_, percent) in points.iter() {
                    assert!((0.0..50.0).contains(percent), "{name}: {percent} %");
                }
            }
        }
        assert_eq!(sources().len(), 4);
    }

    /// The curve and the shape against readings of Bonner's: grams of the
    /// liquid, of water and of ethanol that just make one solution at 0 C.
    /// None is the equal parts of the row, but the shape is the mean over these
    /// same series: this says how far single liquids lie from the mean.
    #[test]
    fn ethanol_brings_oil_and_water_together_where_bonner_found_it() {
        for (key, organic, water, ethanol) in [
            ("heptane", 0.798, 0.202, 2.375),
            ("heptane", 0.196, 0.804, 2.96),
            ("hexane", 0.20, 0.80, 2.75),
            ("toluene", 0.80, 0.20, 0.95),
            ("toluene", 0.10, 0.90, 1.23),
            ("benzene", 0.70, 0.30, 0.91),
            ("benzene", 0.201, 0.799, 1.13),
            ("chloroform", 0.197, 0.803, 0.672),
            ("ethyl_propanoate", 0.80, 0.20, 0.38),
            ("ethyl_propanoate", 0.201, 0.799, 0.517),
            ("ethyl_acetate", 0.699, 0.301, 0.265),
            ("ethyl_acetate", 0.30, 0.70, 0.31),
        ] {
            let with = |share: f64| {
                beaker(
                    &[
                        (key, organic),
                        ("water", water),
                        ("ethanol", share * ethanol),
                    ],
                    0.0,
                )
            };
            assert!(
                two_liquids(&with(0.8)).is_some(),
                "{key} {organic}: too soon"
            );
            assert!(
                two_liquids(&with(1.2)).is_none(),
                "{key} {organic}: too late"
            );
        }
    }

    /// The liquids with a reading of their own say how far off the curve is
    /// for those without one.
    #[test]
    fn the_curve_is_near_the_readings_it_replaces() {
        for liquid in liquids() {
            let Some(measured) = liquid.one_with_ethanol else {
                continue;
            };
            let curve = ethanol_by_solubility(liquid.in_water_at(ZERO_CELSIUS_K));
            assert!(
                (0.65..1.6).contains(&(curve / measured)),
                "{}: {curve} g for {measured}",
                liquid.key
            );
        }
    }

    #[test]
    fn a_little_dissolves_and_more_makes_a_layer() {
        // 7.94 % by mass at 20 C: 8.6 g in 100 g of water.
        for (grams, two) in [(8.0, false), (9.5, true)] {
            let vessel = beaker(&[("water", 100.0), ("ethyl_acetate", grams)], 20.0);
            assert_eq!(two_liquids(&vessel).is_some(), two, "{grams} g");
        }
        // And 3 % of water in the ester.
        for (grams, two) in [(2.5, false), (4.0, true)] {
            let vessel = beaker(&[("water", grams), ("ethyl_acetate", 100.0)], 20.0);
            assert_eq!(two_liquids(&vessel).is_some(), two, "{grams} g of water");
        }
        // Warmth takes butanone out of water.
        for (celsius, two) in [(5.0, false), (60.0, true)] {
            let vessel = beaker(&[("water", 100.0), ("butanone", 30.0)], celsius);
            assert_eq!(two_liquids(&vessel).is_some(), two, "{celsius} C");
        }
    }

    #[test]
    fn the_denser_liquid_lies_below() {
        for (key, on_top) in [
            ("hexane", true),
            ("toluene", true),
            ("diethyl_ether", true),
            ("chloroform", false),
            ("dichloromethane", false),
            ("Br2", false),
        ] {
            let vessel = beaker(&[("water", 50.0), (key, 50.0)], 20.0);
            assert_eq!(
                two_liquids(&vessel).unwrap().organic_on_top,
                on_top,
                "{key}"
            );
        }
        // Aniline sinks in water and swims on brine.
        let mut vessel = beaker(&[("water", 50.0), ("aniline", 20.0)], 20.0);
        assert!(!two_liquids(&vessel).unwrap().organic_on_top);
        for ion in ["Na+", "Cl-"] {
            vessel.deposit(SpeciesId::new(ion), Moles(0.2), Phase::Aqueous);
        }
        assert!(two_liquids(&vessel).unwrap().organic_on_top);
    }

    /// Toluene and chloroform mix, and the layer of both holds less of each
    /// out to the water.
    #[test]
    fn organic_liquids_share_a_layer() {
        let both = beaker(
            &[("water", 100.0), ("toluene", 20.0), ("chloroform", 20.0)],
            20.0,
        );
        let two = two_liquids(&both).unwrap();
        assert_eq!(two.organics.len(), 2);
        let chloroform = |vessel: &Vessel| {
            let two = two_liquids(vessel).unwrap();
            two.organics
                .iter()
                .find(|o| o.key == "chloroform")
                .unwrap()
                .in_water
        };
        let alone = beaker(&[("water", 100.0), ("chloroform", 20.0)], 20.0);
        let ratio = chloroform(&both) / chloroform(&alone);
        assert!((0.4..0.5).contains(&ratio), "{ratio}");
    }
}
