//! Whether a flame held over a liquid finds enough vapour to light.
//!
//! A liquid does not burn, its vapour does. The vapour over it holds
//! `yᵢ = γᵢ xᵢ pᵢ(T) / p` of each fuel, with the activity coefficients from
//! UNIFAC and Henry's constants and the vapour pressures the bench already
//! uses, and it lights when
//! `Σ yᵢ / Lᵢ ≥ 1` (Le Chatelier), `Lᵢ` being the lower flammable limits. The
//! temperature where the sum reaches one is the flash point. So one rule gives
//! alcohol that lights at room temperature, wine that does not, brandy that
//! does once it is warm, and glycol that has to be hot.

use std::collections::BTreeMap;

use kerotakis_thermo::unifac::{approved_table, try_activity_coefficients, GroupDecomposition};

use crate::ops::{DidNotIgniteReason, Event};
use crate::species::{self, Phase, SpeciesId};
use crate::vessel::Vessel;

const CHRIS_FLAMMABILITY: &str = include_str!("../../../data/thermo/uscg-chris-flammability.tsv");

const ATMOSPHERE_KPA: f64 = 101.325;
/// Past here a watery mixture boils before it could light.
const WATER_BOILS_K: f64 = 373.15;

/// UNIFAC subgroup counts, by the ids of `kerotakis_thermo::unifac`.
const GROUPS: &[(&str, &[(u32, u32)])] = &[
    ("water", &[(16, 1)]),
    ("methanol", &[(15, 1)]),
    ("ethanol", &[(1, 1), (2, 1), (14, 1)]),
    ("propan_1_ol", &[(1, 1), (2, 2), (14, 1)]),
    ("isopropanol", &[(1, 2), (3, 1), (14, 1)]),
    ("butan_1_ol", &[(1, 1), (2, 3), (14, 1)]),
    ("butan_2_ol", &[(1, 2), (2, 1), (3, 1), (14, 1)]),
    ("tert_butanol", &[(1, 3), (4, 1), (14, 1)]),
    ("pentan_1_ol", &[(1, 1), (2, 4), (14, 1)]),
    ("propanone", &[(1, 1), (18, 1)]),
    ("ethyl_acetate", &[(1, 1), (2, 1), (21, 1)]),
    ("pentane", &[(1, 2), (2, 3)]),
    ("hexane", &[(1, 2), (2, 4)]),
    ("heptane", &[(1, 2), (2, 5)]),
    ("octane", &[(1, 2), (2, 6)]),
    ("benzene", &[(9, 6)]),
    ("cyclohexane", &[(2, 6)]),
    ("toluene", &[(1, 1), (9, 5), (10, 1)]),
    ("CH3COOH", &[(1, 1), (42, 1)]),
    ("ethylene_glycol", &[(2, 2), (14, 2)]),
];

/// Lower flammable limit in air, mole fraction.
pub fn lower_limit(key: &str) -> Option<f64> {
    CHRIS_FLAMMABILITY
        .lines()
        .filter(|line| !line.starts_with('#'))
        .find_map(|line| {
            let mut fields = line.split_whitespace();
            (fields.next() == Some(key)).then(|| fields.next()?.parse::<f64>().ok())?
        })
        .map(|percent| percent / 100.0)
}

/// Activity coefficients in one solution of these mole numbers: UNIFAC's,
/// brought to what was measured where it is thin ([`crate::thin_solution`]).
/// `None` when the group table cannot spell or judge one of its liquids.
pub(crate) fn activity_coefficients<K: AsRef<str>>(
    liquid: &[(K, f64)],
    t_kelvin: f64,
) -> Option<Vec<f64>> {
    let mut gamma = by_groups(liquid, t_kelvin)?;
    crate::thin_solution::correct(liquid, &mut gamma, t_kelvin);
    Some(gamma)
}

/// UNIFAC's activity coefficients.
pub(crate) fn by_groups<K: AsRef<str>>(liquid: &[(K, f64)], t_kelvin: f64) -> Option<Vec<f64>> {
    let total: f64 = liquid.iter().map(|(_, n)| n).sum();
    let mix: Vec<(GroupDecomposition, f64)> = liquid
        .iter()
        .map(|(key, n)| {
            let (_, groups) = GROUPS.iter().find(|(name, _)| *name == key.as_ref())?;
            Some((
                groups.iter().copied().collect::<BTreeMap<_, _>>(),
                n / total,
            ))
        })
        .collect::<Option<_>>()?;
    try_activity_coefficients(&approved_table(), &mix, t_kelvin).ok()
}

/// `Σ yᵢ / Lᵢ` over a liquid of these mole numbers at `t_kelvin`.
fn share_of_limit(liquid: &[(String, f64)], t_kelvin: f64) -> f64 {
    let total: f64 = liquid.iter().map(|(_, n)| n).sum();
    let coefficients = activity_coefficients(liquid, t_kelvin);
    liquid
        .iter()
        .enumerate()
        .filter_map(|(i, (key, n))| {
            let limit = lower_limit(key)?;
            let pressure = crate::dryness::pure_vapour_pressure_kpa(key, t_kelvin)?;
            // A liquid that will not mix floats as its own layer, whose
            // activity is one; so does one the group table cannot judge.
            let activity = coefficients
                .as_ref()
                .map_or(1.0, |gamma| (gamma[i] * n / total).min(1.0));
            Some(activity * pressure / ATMOSPHERE_KPA / limit)
        })
        .sum()
}

/// Temperature at which the vapour over the liquid first lights, K.
pub fn flash_point_k(liquid: &[(String, f64)]) -> Option<f64> {
    let (mut low, mut high) = (180.0, 520.0);
    if share_of_limit(liquid, high) < 1.0 {
        return None;
    }
    for _ in 0..40 {
        let middle = 0.5 * (low + high);
        if share_of_limit(liquid, middle) < 1.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(high)
}

/// The refusal of a flame held over a liquid that is too cool to give a
/// flammable vapour, or `None` when the vessel holds another fuel, no liquid
/// this module judges, or vapour enough.
pub fn refusal(vessel: &Vessel) -> Option<Event> {
    let mut liquid: Vec<(String, f64)> = Vec::new();
    for portion in &vessel.contents {
        let key = portion.species.0.as_str();
        if portion.moles.0 <= crate::OBSERVABLE_MOLES {
            continue;
        }
        let wet = matches!(portion.phase, Phase::Liquid | Phase::Aqueous);
        if wet && (key == "water" || lower_limit(key).is_some()) {
            match liquid.iter_mut().find(|(name, _)| name == key) {
                Some((_, n)) => *n += portion.moles.0,
                None => liquid.push((key.to_string(), portion.moles.0)),
            }
        } else if crate::combustion::is_fuel(key) {
            return None;
        }
    }
    let (fuel, moles) = liquid
        .iter()
        .filter(|(key, _)| lower_limit(key).is_some())
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if !vessel.unresolved_materials.is_empty() || !vessel.material_objects.is_empty() {
        return None; // a wick, paper or cloth decides for itself
    }
    let t = vessel.temperature.0;
    if share_of_limit(&liquid, t) >= 1.0 {
        return None;
    }
    let id = SpeciesId::new(fuel.as_str());
    species::lookup(&id)?;
    let watery = liquid.iter().any(|(key, _)| key == "water");
    Some(Event::DidNotIgnite {
        vessel: vessel.id,
        reason: if watery {
            DidNotIgniteReason::VapourTooThin
        } else {
            DidNotIgniteReason::BelowFlashPoint
        },
        fuel: Some(id),
        fuel_moles: Some(crate::units::Moles(*moles)),
        oxygen_fraction: None,
        gap_k: flash_point_k(&liquid)
            .filter(|flash| !watery || *flash <= WATER_BOILS_K)
            .map(|flash| flash - t),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The closed-cup flash points of the same data sheets were not used to
    /// build the model.
    #[test]
    fn pure_liquids_flash_where_they_were_measured() {
        for line in CHRIS_FLAMMABILITY.lines().filter(|l| !l.starts_with('#')) {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let measured = (fields[2].parse::<f64>().unwrap() - 32.0) / 1.8;
            let ours = flash_point_k(&[(fields[0].to_string(), 1.0)]).unwrap() - 273.15;
            eprintln!("{:16} {ours:6.1} measured {measured:6.1}", fields[0]);
            assert!(
                (ours - measured).abs() < 12.0,
                "{}: {ours} vs {measured}",
                fields[0]
            );
        }
    }

    /// Ethanol and water, volume percent at 20 °C as mole numbers.
    #[test]
    fn spirits_light_and_wine_does_not() {
        let mix = |percent: f64| {
            vec![
                ("ethanol".to_string(), percent * 0.789 / 46.07),
                (
                    "water".to_string(),
                    (100.0 - percent) / crate::constants::WATER_MOLAR_MASS_G_PER_MOL,
                ),
            ]
        };
        let flash = |percent: f64| flash_point_k(&mix(percent)).unwrap() - 273.15;
        eprintln!("10 {} 40 {} 70 {}", flash(10.0), flash(40.0), flash(70.0));
        // Beer-to-wine strength needs warming well past the room.
        assert!((36.0..55.0).contains(&flash(10.0)));
        assert!((22.0..32.0).contains(&flash(40.0)));
        assert!(flash(70.0) < 22.0);
    }
}
