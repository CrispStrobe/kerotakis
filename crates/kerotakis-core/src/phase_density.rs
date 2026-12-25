//! Solid and liquid density of the SAME substance, where both are sourced
//! as a pair (th-004, 2026-11-11, round 4).
//!
//! The registry carries one density per species, for the phase it is
//! stocked in. A substance that has melted in the beaker was therefore
//! weighed against its own solid at the solid's density, and whether the
//! remaining solid floated or sank in its own melt came down to a
//! floating-point tie: th-004's half-melted paraffin "floated on top" of
//! the wax it was melting in. Real paraffin, like most substances, is
//! denser as a solid than as a melt and sinks in it.
//!
//! A row here supplies both densities from ONE source, so the comparison
//! is between two measured numbers rather than a number and itself.
//! `data/solutions/melt-density-v1.toml` has the melts of salts, metals and
//! sulfur, whose solids the registry's density describes. Where neither has a
//! row the registry density is used as before for both phases; nothing is
//! invented for a melt whose density is not sourced.

use crate::species::{self, Phase, SpeciesData, SpeciesId};
use serde::Deserialize;
use std::sync::OnceLock;

/// A sourced solid/liquid density pair of one substance, g/mL.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseDensityPair {
    pub species: &'static str,
    /// Density of the solid, g/mL, at `solid_at_c`.
    pub solid_g_per_ml: f64,
    pub solid_at_c: f64,
    /// Density of the melt, g/mL, at `liquid_at_c`.
    pub liquid_g_per_ml: f64,
    pub liquid_at_c: f64,
    /// Primary citation with DOI.
    pub source: &'static str,
}

/// * Paraffin wax: A. Gasia, L. Miró, A. de Gracia, C. Barreneche and
///   L. F. Cabeza, 'Experimental evaluation of a paraffin as phase change
///   material for thermal energy storage in laboratory equipment and in a
///   shell-and-tube heat exchanger', Appl. Sci. 6 (2016) 112,
///   doi:10.3390/app6040112, Table 1 (technical paraffin RT58, melting
///   53-59 degrees Celsius, manufacturer data): density solid 0.88 kg/L at
///   15 degrees Celsius, liquid 0.77 kg/L at 80 degrees Celsius, volume
///   expansion 12.5 %. The solid value agrees with the ~900 kg/m3 quoted
///   for paraffin wax by https://en.wikipedia.org/wiki/Paraffin_wax.
pub const PHASE_DENSITY_PAIRS: &[PhaseDensityPair] = &[PhaseDensityPair {
    species: "paraffin",
    solid_g_per_ml: 0.88,
    solid_at_c: 15.0,
    liquid_g_per_ml: 0.77,
    liquid_at_c: 80.0,
    source: "A. Gasia, L. Miró, A. de Gracia, C. Barreneche and L. F. Cabeza, Appl. Sci. 6 (2016) 112, doi:10.3390/app6040112, Table 1 (paraffin RT58): density solid 0.88 kg/L at 15 °C, liquid 0.77 kg/L at 80 °C",
}];

#[derive(Deserialize)]
struct MeltFile {
    #[cfg_attr(not(test), allow(dead_code))]
    source: Vec<MeltSource>,
    melt: Vec<Melt>,
}

#[derive(Deserialize)]
struct MeltSource {
    #[cfg_attr(not(test), allow(dead_code))]
    id: String,
}

/// A melt's density as a straight line in the temperature.
#[derive(Deserialize)]
struct Melt {
    species: String,
    /// `[a, b]`: `a - b T`, g/mL.
    line: [f64; 2],
    /// The temperatures it was measured between.
    kelvin: [f64; 2],
    #[cfg_attr(not(test), allow(dead_code))]
    source: String,
}

fn melts() -> &'static MeltFile {
    static MELTS: OnceLock<MeltFile> = OnceLock::new();
    MELTS.get_or_init(|| {
        toml::from_str(include_str!("../../../data/solutions/melt-density-v1.toml"))
            .expect("the melt densities parse")
    })
}

/// Density of a molten solid at a temperature, g/mL. `None` for what is a
/// liquid at room temperature and where nobody measured the melt.
pub fn of_the_melt(data: &SpeciesData, t_kelvin: f64) -> Option<f64> {
    if data.standard_phase != Phase::Solid {
        return None;
    }
    if let Some(pair) = pair(data.key) {
        return Some(pair.liquid_g_per_ml);
    }
    let melt = melts().melt.iter().find(|melt| melt.species == data.key)?;
    let [a, b] = melt.line;
    let [low, high] = melt.kelvin;
    Some(a - b * t_kelvin.clamp(low, high))
}

/// The sourced pair for a species, where it has one.
pub fn pair(species: &str) -> Option<&'static PhaseDensityPair> {
    PHASE_DENSITY_PAIRS
        .iter()
        .find(|row| row.species == species)
}

/// Density of a solid piece of `species`, g/mL: the sourced pair's value
/// where a pair exists, otherwise the registry's. `None` when neither is
/// known (or the registry carries 0).
pub fn of_the_solid(species: &SpeciesId) -> Option<f64> {
    if let Some(row) = pair(species.0.as_str()) {
        return Some(row.solid_g_per_ml);
    }
    species::lookup(species)
        .map(|data| data.density)
        .filter(|d| *d > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pair_is_cited_positive_and_registered() {
        for row in PHASE_DENSITY_PAIRS {
            assert!(row.source.contains("doi"), "{}", row.species);
            assert!(row.solid_g_per_ml > 0.0 && row.liquid_g_per_ml > 0.0);
            assert!(
                species::lookup(&SpeciesId::new(row.species)).is_some(),
                "{} is not in the registry",
                row.species
            );
        }
    }

    #[test]
    fn every_melt_is_lighter_than_its_solid() {
        for melt in &melts().melt {
            let name = &melt.species;
            assert!(melts().source.iter().any(|s| s.id == melt.source), "{name}");
            let data = species::lookup_key(name).unwrap_or_else(|| panic!("{name} unknown"));
            assert_eq!(data.standard_phase, Phase::Solid, "{name}");
            assert!(melt.kelvin[0] <= melt.kelvin[1], "{name}");
            let share = of_the_melt(data, melt.kelvin[0]).unwrap() / data.density;
            assert!((0.62..1.0).contains(&share), "{name}: {share}");
        }
    }

    #[test]
    fn melts_have_the_densities_of_the_tables() {
        let at = |key: &str, t: f64| of_the_melt(species::lookup_key(key).unwrap(), t).unwrap();
        // NSRDS-NBS 15, Table 20: 1.542 at 1100 K, 1.504 at 1170 K.
        assert!((at("NaCl", 1100.0) - 1.542).abs() < 0.0006);
        assert!((at("NaCl", 1170.0) - 1.504).abs() < 0.0006);
        assert!((at("Pb", 673.15) - 10.597).abs() < 0.001);
        assert!((at("S", 390.0) - 1.811).abs() < 1e-9);
        assert!(of_the_melt(species::lookup_key("water").unwrap(), 300.0).is_none());
    }
}
