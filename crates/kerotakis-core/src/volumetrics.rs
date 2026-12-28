//! How much room the liquids in a vessel take, and the heat they give off or
//! take up when they mix.
//!
//! Two measured things decide a volume. Each liquid swells with temperature
//! along its own curve, and two liquids that dissolve in one another settle
//! into less (rarely more) room than they had apart. Both come from
//! `data/solutions/liquid-mixtures-v1.toml`. The heat of mixing is read there
//! as well, pair by pair.
//!
//! Three or more liquids are put together from their pairs by Kohler's rule:
//! every pair contributes what it would at its own proportions, scaled by the
//! square of its share of the whole. That is exact for a pair, does not care
//! in which order the liquids were poured, and changes nothing when a third
//! liquid is only a trace. A pair without a row is counted as ideal, no
//! shrinkage and no heat, and the bench says so where it could be noticed
//! ([`crate::hmix::unmeasured_mixing`]). A row of densities may stop short of the
//! pure liquid. From its last point the saving of room then fades evenly to none
//! in the pure liquid, which the bench says as well. UNIFAC does not stand in for it: set
//! against the measured pairs of organic liquids it finds a third to a half of
//! their heat, and none for cyclohexane with hexane.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::species::{self, Phase, SpeciesData};
use crate::units::{Grams, Liters, Moles};
use crate::vessel::Portion;

/// The bench's room temperature, at which an amount given in millilitres
/// without a temperature is measured.
const ROOM_K: f64 = 298.15;
const ZERO_CELSIUS_K: f64 = 273.15;

/// Mixing heats are read at this temperature whatever the vessel's own is.
/// That keeps the excess enthalpy a function of the contents alone, so heat
/// cannot be won by pouring in a different order.
const MIXING_HEAT_CELSIUS: f64 = 25.0;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    schema: u32,
    source: Vec<Source>,
    liquid: Vec<LiquidRow>,
    mixture: Vec<MixtureRow>,
    mixing_heat: Vec<HeatRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub citation: String,
    pub url: String,
    pub licence: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LiquidRow {
    species: String,
    registry_celsius: f64,
    range_celsius: [f64; 2],
    #[serde(default)]
    table: Vec<[f64; 2]>,
    #[serde(default)]
    density: Option<[f64; 4]>,
    #[serde(default)]
    volume: Option<[f64; 3]>,
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MixtureRow {
    species: String,
    with: String,
    percent: Vec<f64>,
    density: Vec<DensityRow>,
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DensityRow {
    celsius: f64,
    g_per_ml: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HeatRow {
    species: String,
    with: String,
    /// The aqueous engine takes `species` up as a dissolved molecule.
    #[serde(default)]
    dissolves_as_molecule: bool,
    evolved: Vec<EvolvedRow>,
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EvolvedRow {
    celsius: f64,
    kj_per_mol: Vec<[f64; 2]>,
}

/// Straight lines between the points, held at the ends.
fn interpolate(points: &[(f64, f64)], x: f64) -> f64 {
    let after = points.partition_point(|(at, _)| *at <= x);
    if after == 0 {
        return points.first().map_or(0.0, |p| p.1);
    }
    if after == points.len() {
        return points[after - 1].1;
    }
    let (x0, y0) = points[after - 1];
    let (x1, y1) = points[after];
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

enum Curve {
    /// `(Celsius, mL/g)`.
    Table(Vec<(f64, f64)>),
    /// Density polynomial in Celsius.
    Density([f64; 4]),
    /// Volume polynomial in Celsius, 1 at 0 °C.
    Volume([f64; 3]),
}

struct Liquid {
    species: String,
    curve: Curve,
    range: [f64; 2],
    /// The curve's volume at the temperature the registry density belongs to.
    at_registry: f64,
}

impl Liquid {
    fn raw(&self, celsius: f64) -> f64 {
        let t = celsius;
        match &self.curve {
            Curve::Table(points) => interpolate(points, t),
            Curve::Density([a, b, c, d]) => 1.0 / (a + t * (b + t * (c + t * d))),
            Curve::Volume([a, b, c]) => 1.0 + t * (a + t * (b + t * c)),
        }
    }

    /// Volume against the registry's own. Past the measured range the liquid
    /// goes on swelling at the rate it had at the end of it.
    fn relative_volume(&self, celsius: f64) -> f64 {
        const STEP: f64 = 0.5;
        let [low, high] = self.range;
        let inside = celsius.clamp(low, high);
        let mut volume = self.raw(inside);
        if celsius > high {
            volume += (self.raw(high) - self.raw(high - STEP)) / STEP * (celsius - high);
        }
        volume / self.at_registry
    }
}

struct Mixture {
    species: String,
    with: String,
    source: String,
    /// `(Celsius, [(mass fraction of species, excess volume mL/g)])`.
    rows: Vec<(f64, Vec<(f64, f64)>)>,
    /// Mass fraction of species up to which it was measured.
    measured_to: f64,
}

impl Mixture {
    fn excess_ml_per_g(&self, fraction: f64, celsius: f64) -> f64 {
        between_rows(&self.rows, celsius, |points| interpolate(points, fraction))
    }
}

struct MixingHeat {
    species: String,
    with: String,
    dissolves_as_molecule: bool,
    /// `(Celsius, [(mole fraction, heat evolved / x(1−x), J/mol)])`. Divided
    /// like this every measured pair is nearly a straight line.
    rows: Vec<(f64, Vec<(f64, f64)>)>,
}

/// Read two neighbouring temperatures and go between them; held outside.
fn between_rows<T>(rows: &[(f64, T)], celsius: f64, read: impl Fn(&T) -> f64) -> f64 {
    let readings: Vec<(f64, f64)> = rows.iter().map(|(t, row)| (*t, read(row))).collect();
    interpolate(&readings, celsius)
}

struct Tables {
    sources: Vec<Source>,
    liquids: Vec<Liquid>,
    mixtures: Vec<Mixture>,
    heats: Vec<MixingHeat>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let file: DataFile = toml::from_str(include_str!(
            "../../../data/solutions/liquid-mixtures-v1.toml"
        ))
        .expect("the liquid mixtures table parses");
        assert_eq!(file.schema, 1, "liquid mixtures schema");
        let known = |id: &str| {
            assert!(
                file.source.iter().any(|source| source.id == id),
                "unknown source {id}"
            );
        };
        let liquids: Vec<Liquid> = file
            .liquid
            .iter()
            .map(|row| {
                known(&row.source);
                let curve = match (row.density, row.volume) {
                    (Some(density), None) if row.table.is_empty() => Curve::Density(density),
                    (None, Some(volume)) if row.table.is_empty() => Curve::Volume(volume),
                    (None, None) if !row.table.is_empty() => {
                        Curve::Table(row.table.iter().map(|[t, d]| (*t, 1.0 / d)).collect())
                    }
                    _ => panic!("{}: one curve, no more and no less", row.species),
                };
                let mut liquid = Liquid {
                    species: row.species.clone(),
                    curve,
                    range: row.range_celsius,
                    at_registry: 1.0,
                };
                liquid.at_registry = liquid.raw(row.registry_celsius);
                liquid
            })
            .collect();
        let mixtures = file
            .mixture
            .iter()
            .map(|row| {
                known(&row.source);
                let measured_to = row.percent[row.percent.len() - 1] / 100.0;
                let whole = measured_to == 1.0;
                let rows = row
                    .density
                    .iter()
                    .map(|at| {
                        assert_eq!(at.g_per_ml.len(), row.percent.len(), "{}", row.species);
                        let none = at.g_per_ml[0];
                        let all = if whole {
                            at.g_per_ml[at.g_per_ml.len() - 1]
                        } else {
                            // The pure liquid as the bench has it otherwise.
                            let data = species::lookup_key(&row.species).expect("a stocked liquid");
                            let curve = liquids.iter().find(|l: &&Liquid| l.species == row.species);
                            data.density / curve.map_or(1.0, |l| l.relative_volume(at.celsius))
                        };
                        let mut points: Vec<(f64, f64)> = row
                            .percent
                            .iter()
                            .zip(&at.g_per_ml)
                            .map(|(percent, density)| {
                                let w = percent / 100.0;
                                (w, 1.0 / density - w / all - (1.0 - w) / none)
                            })
                            .collect();
                        if !whole {
                            points.push((1.0, 0.0));
                        }
                        (at.celsius, points)
                    })
                    .collect();
                Mixture {
                    measured_to,
                    species: row.species.clone(),
                    with: row.with.clone(),
                    source: row.source.clone(),
                    rows,
                }
            })
            .collect();
        let heats = file
            .mixing_heat
            .iter()
            .map(|row| {
                known(&row.source);
                let rows = row
                    .evolved
                    .iter()
                    .map(|at| {
                        let points = at
                            .kj_per_mol
                            .iter()
                            .map(|[x, kj]| (*x, 1000.0 * kj / (x * (1.0 - x))))
                            .collect();
                        (at.celsius, points)
                    })
                    .collect();
                MixingHeat {
                    species: row.species.clone(),
                    with: row.with.clone(),
                    dissolves_as_molecule: row.dissolves_as_molecule,
                    rows,
                }
            })
            .collect();
        Tables {
            sources: file.source,
            liquids,
            mixtures,
            heats,
        }
    })
}

/// The works the numbers were read from.
pub fn sources() -> &'static [Source] {
    &tables().sources
}

/// A liquid's volume at a temperature against the one its registry density
/// gives; 1 where nobody measured the expansion.
pub fn relative_volume(species: &str, t_kelvin: f64) -> f64 {
    tables()
        .liquids
        .iter()
        .find(|liquid| liquid.species == species)
        .map_or(1.0, |liquid| {
            liquid.relative_volume(t_kelvin - ZERO_CELSIUS_K)
        })
}

/// The same, against room temperature: what a millilitre measured at
/// `t_kelvin` holds less of than one measured cold.
pub fn swelling(species: &str, t_kelvin: f64) -> f64 {
    relative_volume(species, t_kelvin) / relative_volume(species, ROOM_K)
}

/// Volume of a pure liquid at room temperature.
pub fn liters_at_room(data: &SpeciesData, moles: Moles) -> Liters {
    // g / (g/mL) = mL
    Liters(
        data.grams_from_moles(moles).0 / data.density / 1000.0 * relative_volume(data.key, ROOM_K),
    )
}

/// The liquids among `contents` measured out at 25 °C, each on its own.
pub fn reference_volume(contents: &[Portion]) -> Liters {
    Liters(
        contents
            .iter()
            .filter(|p| p.phase == Phase::Liquid)
            .filter_map(|p| species::lookup(&p.species).map(|d| d.liters_from_moles(p.moles).0))
            .sum(),
    )
}

/// What a volume of the pure liquid holds, measured at room temperature.
pub fn moles_at_room(data: &SpeciesData, volume: Liters) -> Moles {
    data.moles_from_grams(Grams(
        volume.0 * 1000.0 * data.density / relative_volume(data.key, ROOM_K),
    ))
}

fn mixture(a: &str, b: &str) -> Option<&'static Mixture> {
    tables()
        .mixtures
        .iter()
        .find(|m| (m.species == a && m.with == b) || (m.species == b && m.with == a))
}

/// The work the densities of these two liquids together were read from, if it has
/// them in every proportion.
pub(crate) fn mixture_source(a: &str, b: &str) -> Option<&'static str> {
    mixture(a, b)
        .filter(|m| m.measured_to == 1.0)
        .map(|m| m.source.as_str())
}

/// Volume of the liquids together, `(species, moles)`, at one temperature.
pub fn liquid_volume<'a>(
    liquids: impl Iterator<Item = (&'a SpeciesData, f64)>,
    t_kelvin: f64,
) -> Liters {
    let mut liters = 0.0;
    // Nearly always there is one liquid, and this is read at every step of the
    // slow clocks: the list is only made for a second one.
    let mut first: Option<(&str, f64)> = None;
    let mut grams: Vec<(&str, f64)> = Vec::new();
    for (data, moles) in liquids {
        let mass = moles * data.molar_mass;
        let density = crate::phase_density::of_the_melt(data, t_kelvin)
            .unwrap_or_else(|| data.density / relative_volume(data.key, t_kelvin));
        liters += mass / density / 1000.0;
        if mass <= 0.0 {
            continue;
        }
        let alone = first.is_none();
        let known = first
            .iter_mut()
            .chain(grams.iter_mut())
            .find(|(key, _)| *key == data.key);
        match (known, alone) {
            (Some(entry), _) => entry.1 += mass,
            (None, true) => first = Some((data.key, mass)),
            (None, false) => grams.push((data.key, mass)),
        }
    }
    if !grams.is_empty() {
        grams.extend(first);
    }
    if grams.len() > 1 {
        let celsius = t_kelvin - ZERO_CELSIUS_K;
        let excess_ml = kohler(&grams, &tables().mixtures, |mixture: &Mixture, w| {
            mixture.excess_ml_per_g(w, celsius)
        });
        liters += excess_ml / 1000.0;
    }
    Liters(liters)
}

/// A pair the tables hold, in the order they hold it.
trait Pairing {
    fn names(&self) -> (&str, &str);
}

impl Pairing for Mixture {
    fn names(&self) -> (&str, &str) {
        (&self.species, &self.with)
    }
}

impl Pairing for MixingHeat {
    fn names(&self) -> (&str, &str) {
        (&self.species, &self.with)
    }
}

/// Kohler's rule over the measured pairs among `amounts`.
fn kohler<P: Pairing>(
    amounts: &[(&str, f64)],
    pairs: &[P],
    excess: impl Fn(&P, f64) -> f64,
) -> f64 {
    let amount_of = |key: &str| {
        amounts
            .iter()
            .find(|(name, _)| *name == key)
            .map_or(0.0, |(_, amount)| *amount)
    };
    let present = |pair: &&P| {
        let (a, b) = pair.names();
        amount_of(a) > 0.0 && amount_of(b) > 0.0
    };
    // Only liquids that mix with something here share the volume; a layer of
    // hexane on top is not part of the mixture below it.
    let whole: f64 = amounts
        .iter()
        .filter(|(name, _)| {
            pairs.iter().filter(present).any(|pair| {
                let (a, b) = pair.names();
                a == *name || b == *name
            })
        })
        .map(|(_, amount)| *amount)
        .sum();
    if whole <= 0.0 {
        return 0.0;
    }
    pairs
        .iter()
        .filter(present)
        .map(|pair| {
            let (a, b) = pair.names();
            let (a, b) = (amount_of(a), amount_of(b));
            (a + b) * (a + b) / whole * excess(pair, a / (a + b))
        })
        .sum()
}

/// What is known of the room two liquids take together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomTogether {
    Measured,
    /// In thinner mixtures than this one.
    MeasuredThinner,
    Unknown,
}

/// What is known of the room these amounts, mol, of two liquids take together.
pub fn room_together(a: (&str, f64), b: (&str, f64)) -> RoomTogether {
    let Some(mixture) = mixture(a.0, b.0) else {
        return RoomTogether::Unknown;
    };
    let grams = |(key, moles): (&str, f64)| {
        species::lookup_key(key).map_or(0.0, |data| moles * data.molar_mass)
    };
    let (own, other) = if mixture.species == a.0 {
        (a, b)
    } else {
        (b, a)
    };
    // A hair past the last point is not another mixture.
    if grams(own) <= (mixture.measured_to + 0.005) * (grams(own) + grams(other)) {
        RoomTogether::Measured
    } else {
        RoomTogether::MeasuredThinner
    }
}

/// Whether the heat two liquids give off on mixing is known.
pub fn mixing_heat_known(a: &str, b: &str) -> bool {
    tables().heats.iter().any(|pair| {
        let (x, y) = pair.names();
        (x == a && y == b) || (x == b && y == a)
    })
}

/// Heat a mole of a liquid acid takes up as it dissolves in endless water,
/// J/mol: the thin end of its row. `None` for a liquid that stays one in water.
pub fn dissolving_enthalpy_j_per_mol(key: &str) -> Option<f64> {
    let pair = tables()
        .heats
        .iter()
        .find(|pair| pair.dissolves_as_molecule && pair.species == key)?;
    Some(-between_rows(&pair.rows, MIXING_HEAT_CELSIUS, |points| {
        interpolate(points, 0.0)
    }))
}

/// Excess enthalpy of the measured pairs among `moles`, J. Negative where
/// mixing gives off heat.
pub fn mixing_enthalpy_j(moles: &[(&str, f64)]) -> f64 {
    kohler(moles, &tables().heats, |pair: &MixingHeat, x| {
        -x * (1.0 - x)
            * between_rows(&pair.rows, MIXING_HEAT_CELSIUS, |points| {
                interpolate(points, x)
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::lookup_key;

    fn volume_ml(liquids: &[(&str, f64)], celsius: f64) -> f64 {
        liquid_volume(
            liquids
                .iter()
                .map(|(key, grams)| lookup_key(key).map(|d| (d, grams / d.molar_mass)).unwrap()),
            celsius + ZERO_CELSIUS_K,
        )
        .0 * 1000.0
    }

    fn density(liquids: &[(&str, f64)], celsius: f64) -> f64 {
        liquids.iter().map(|(_, g)| g).sum::<f64>() / volume_ml(liquids, celsius)
    }

    #[test]
    fn every_row_names_a_liquid_the_bench_stocks_and_every_source_is_open() {
        let tables = tables();
        for liquid in &tables.liquids {
            assert!(lookup_key(&liquid.species).is_some(), "{}", liquid.species);
        }
        for (a, b) in tables
            .mixtures
            .iter()
            .map(Pairing::names)
            .chain(tables.heats.iter().map(Pairing::names))
        {
            assert!(
                lookup_key(a).is_some() && lookup_key(b).is_some(),
                "{a} {b}"
            );
        }
        assert!(sources()
            .iter()
            .all(|s| s.licence.starts_with("public domain") && s.url.starts_with("https://")));
    }

    #[test]
    fn a_millilitre_at_room_temperature_is_the_registry_millilitre_of_water() {
        assert_eq!(relative_volume("water", ROOM_K), 1.0);
        assert_eq!(swelling("H2O2", 350.0), 1.0, "nobody measured it: no claim");
    }

    /// Rows that stop short give back their densities, go over to the pure liquid
    /// without a jump, and say where they stop. The other isotherm of the same page,
    /// 18 °C, has propanoic acid at 10 per cent 0.0078 over water, and n-butyric at
    /// 10 per cent 0.0055.
    #[test]
    fn a_row_may_stop_short_of_the_pure_liquid() {
        for (key, percent, celsius, expected) in [
            ("propanoic_acid", 40.0, 25.0, 1.02051),
            ("butanoic_acid", 62.0, 25.0, 0.99132),
            ("acetonitrile", 16.0, 15.0, 0.97515),
            ("lactic_acid", 9.0, 25.0, 1.01801),
        ] {
            let at = |p: f64| density(&[(key, p), ("water", 100.0 - p)], celsius);
            let read = at(percent);
            assert!((read - expected).abs() < 2e-4, "{key}: {read} {expected}");
            let mut last = read;
            for step in 1..=20 {
                let next = at(percent + (99.999 - percent) * f64::from(step) / 20.0);
                assert!((next - last).abs() < 0.02, "{key}: {last} {next}");
                last = next;
            }
            let pure = density(&[(key, 100.0)], celsius);
            assert!((last - pure).abs() < 1e-4, "{key}: {last} {pure}");
            let known = |p: f64| {
                let moles = |key: &str, g: f64| g / lookup_key(key).unwrap().molar_mass;
                room_together(("water", moles("water", 100.0 - p)), (key, moles(key, p)))
            };
            assert_eq!(known(percent), RoomTogether::Measured);
            assert_eq!(known(percent + 5.0), RoomTogether::MeasuredThinner);
        }
        for (key, above) in [("propanoic_acid", 0.0078), ("butanoic_acid", 0.0055)] {
            let mixed = density(&[(key, 10.0), ("water", 90.0)], 18.0);
            let ours = mixed - density(&[("water", 100.0)], 18.0);
            assert!((ours - above).abs() < 0.0025, "{key}: {ours}");
        }
        let none = room_together(("water", 1.0), ("dmso", 1.0));
        assert_eq!(none, RoomTogether::Unknown);
    }

    /// Against Tanaka's equation, which is another determination altogether.
    #[test]
    fn water_follows_an_independent_equation() {
        for celsius in [0.0, 4.0, 12.0, 25.0, 33.0, 40.0] {
            let t = celsius + ZERO_CELSIUS_K;
            let tanaka = crate::properties::water_density_g_ml(t).unwrap();
            let ours = density(&[("water", 100.0)], celsius);
            assert!((ours - tanaka).abs() < 1.2e-4, "{celsius}: {ours} {tanaka}");
        }
    }

    /// Handbook values that none of the curves were made from.
    #[test]
    fn hot_liquids_are_as_light_as_the_handbooks_say() {
        for (key, celsius, expected, within) in [
            ("water", 60.0, 0.98320, 1e-3),
            ("water", 100.0, 0.95840, 1e-3),
            ("ethanol", 78.3, 0.7367, 4e-3),
        ] {
            let ours = density(&[(key, 100.0)], celsius);
            assert!((ours - expected).abs() < within, "{key}: {ours}");
        }
    }

    /// The pure-liquid curves and the end columns of the mixture tables are
    /// different measurements of the same thing.
    #[test]
    fn the_curves_agree_with_the_ends_of_the_mixture_tables() {
        for (key, celsius, expected) in [
            ("ethanol", 10.0, 0.79784),
            ("ethanol", 40.0, 0.77203),
            ("methanol", 15.0, 0.79577),
            ("isopropanol", 0.0, 0.8016),
            ("isopropanol", 30.0, 0.7770),
            ("propanone", 15.0, 0.7955),
        ] {
            let ours = density(&[(key, 100.0)], celsius);
            assert!(
                (ours - expected).abs() < 1.5e-3,
                "{key} at {celsius}: {ours} against {expected}"
            );
        }
    }

    #[test]
    fn mixtures_shrink_as_measured() {
        for (key, share, celsius, expected) in [
            ("ethanol", 50.0, 25.0, 0.90985),
            ("ethanol", 16.0, 25.0, 0.97199),
            ("methanol", 40.0, 15.0, 0.93720),
            ("isopropanol", 60.0, 20.0, 0.8825),
            ("propanone", 50.0, 25.0, 0.9152),
        ] {
            let ours = density(&[(key, share), ("water", 100.0 - share)], celsius);
            assert!(
                (ours - expected).abs() < 1.5e-3,
                "{share} % {key}: {ours} against {expected}"
            );
        }
    }

    #[test]
    fn a_trace_of_a_third_liquid_changes_a_trace() {
        let two = volume_ml(&[("ethanol", 40.0), ("water", 60.0)], 25.0);
        let three = volume_ml(
            &[("ethanol", 40.0), ("water", 60.0), ("methanol", 0.001)],
            25.0,
        );
        assert!((three - two - 0.001 / 0.787).abs() < 1e-3);
        let two = mixing_enthalpy_j(&[("ethanol", 1.0), ("water", 4.0)]);
        let three = mixing_enthalpy_j(&[("ethanol", 1.0), ("water", 4.0), ("methanol", 1e-6)]);
        assert!((three - two).abs() < 0.1, "{two} {three}");
    }

    /// Two tables of the same volume, different hands: joules a gram at 14 °C
    /// and kilojoules a mole at 25 °C. They lie up to a fifth apart.
    #[test]
    fn the_two_tables_of_heats_agree() {
        for (a, m_a, b, m_b, joules) in [
            ("chloroform", 119.378, "propanone", 58.08, 2327.0),
            ("chloroform", 119.378, "diethyl_ether", 74.123, 2653.0),
            ("ethyl_acetate", 88.106, "diethyl_ether", 74.123, -297.0),
        ] {
            // Half and half by weight, 100 g.
            let h = -mixing_enthalpy_j(&[(a, 50.0 / m_a), (b, 50.0 / m_b)]);
            assert!((h / joules - 1.0).abs() < 0.2, "{a} {b}: {h} J");
        }
    }

    /// International Critical Tables III: 50 g of the liquid with 50 g of water.
    #[test]
    fn liquids_shrink_in_water_as_measured() {
        for (key, celsius, measured) in [
            ("CH3COOH", 25.0, 1.0534),
            ("formic_acid", 20.0, 1.1207),
            ("glycerol", 20.0, 1.1263),
            ("propan_1_ol", 30.0, 0.9015),
            ("tert_butanol", 20.0, 0.9040),
        ] {
            let found = density(&[(key, 50.0), ("water", 50.0)], celsius);
            assert!((found - measured).abs() < 0.004, "{key}: {found} g/mL");
        }
    }

    #[test]
    fn a_hexane_layer_takes_no_part() {
        let apart = volume_ml(&[("hexane", 50.0)], 25.0)
            + volume_ml(&[("ethanol", 40.0), ("water", 60.0)], 25.0);
        let together = volume_ml(
            &[("hexane", 50.0), ("ethanol", 40.0), ("water", 60.0)],
            25.0,
        );
        assert!((apart - together).abs() < 1e-9);
    }

    #[test]
    fn mixing_heats_come_back_as_measured() {
        // Hirobe 1926, 25 °C.
        let h = mixing_enthalpy_j(&[("ethanol", 0.4417), ("propanone", 0.5583)]);
        assert!((h - 1123.0).abs() < 1.0, "{h}");
        // Bose 1907: 18 mol % ethanol gives off 0.7 to 0.8 kJ at 25 °C.
        let h = mixing_enthalpy_j(&[("ethanol", 0.18), ("water", 0.82)]);
        assert!((-800.0..-700.0).contains(&h), "{h}");
        assert_eq!(mixing_enthalpy_j(&[("ethanol", 1.0), ("hexane", 1.0)]), 0.0);
        // Schmidt 1926: 15 °C, 65 % water and 35 % acetone by weight, 32.2 J/g.
        let h = mixing_enthalpy_j(&[
            ("water", 65.0 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL),
            ("propanone", 35.0 / 58.08),
        ]);
        assert!((h + 3220.0).abs() < 5.0, "{h}");
        assert!(mixing_heat_known("water", "ethanol"));
        assert!(!mixing_heat_known("water", "hexane"));
    }
}
