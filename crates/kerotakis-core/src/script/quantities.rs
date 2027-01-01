//! Vessel-number, amount, mass/volume, energy, pressure, temperature, and
//! generic suffixed-quantity parsers for the `.lab` script grammar.

use kerotakis_data::{MaterialBasis, MaterialRecipe};

use crate::species::{self, SpeciesData};
use crate::units::{Grams, Joules, Kelvin, Liters, Moles, Pascal};
use crate::vessel::VesselId;
use crate::Refusal;

use super::finite;

/// A share of what a vessel holds: `0.5`, or the same thing as `50%`.
pub(super) fn parse_fraction(raw: &str) -> Result<f64, Refusal> {
    let bad = || {
        Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
            .with("what", "fraction")
            .with("raw", raw)
    };
    match raw.strip_suffix('%') {
        Some(percent) => Ok(percent.parse::<f64>().map_err(|_| bad())? / 100.0),
        None => raw.parse().map_err(|_| bad()),
    }
}

pub fn parse_vessel(word: &str) -> Result<VesselId, Refusal> {
    let digits = word.trim_start_matches('v');
    let n: usize = digits.parse().map_err(|_| {
        Refusal::new("error.bad-vessel", "bad vessel '{word}' (use v1, v2, …)").with("word", word)
    })?;
    if n == 0 {
        return Err(Refusal::new(
            "error.vessels-start-at-one",
            "vessels are numbered from v1",
        ));
    }
    Ok(VesselId(n - 1))
}

/// [`parse_amount`] for a liquid poured at a stated temperature. A hot
/// millilitre holds less of it than a cold one; a gram is a gram.
pub(super) fn parse_amount_at(
    word: &str,
    data: &SpeciesData,
    at: Option<Kelvin>,
) -> Result<Moles, Refusal> {
    let amount = parse_amount(word, data)?;
    let by_volume = matches!(
        split_unit(word)?.1,
        "mL" | "ml" | "L" | "l" | "cup" | "cups" | "splash" | "splashes" | "drop" | "drops"
    );
    Ok(match at {
        Some(t) if by_volume && data.standard_phase == species::Phase::Liquid => {
            Moles(amount.0 / crate::volumetrics::swelling(data.key, t.0))
        }
        _ => amount,
    })
}

/// `0.5mol`, `10g`, `100mL` (unit required, so units are never guessed).
pub fn parse_amount(word: &str, data: &SpeciesData) -> Result<Moles, Refusal> {
    let (value, unit) = split_unit(word)?;
    finite(value, "amount")?;
    let amount = match unit {
        "mol" => Ok(Moles(value)),
        // Household amounts. A child does not weigh things in grams, and
        // demanding they do is the fastest way to lose them. These are
        // ordinary kitchen measures, stated as such.
        "spoon" | "spoons" | "tsp" => Ok(data.moles_from_grams(Grams(value * 5.0))),
        "pinch" | "pinches" => Ok(data.moles_from_grams(Grams(value * 0.3))),
        "cup" | "cups" => Ok(data.moles_from_liters(Liters(value * 0.25))),
        "splash" | "splashes" => Ok(data.moles_from_liters(Liters(value * 0.02))),
        "drop" | "drops" => Ok(data.moles_from_liters(Liters(value * 0.00005))),
        "g" => Ok(data.moles_from_grams(Grams(value))),
        "mL" | "ml" => Ok(data.moles_from_liters(Liters(value / 1000.0))),
        "L" | "l" => Ok(data.moles_from_liters(Liters(value))),
        other => Err(Refusal::new(
            "error.unknown-amount",
            "unknown amount '{unit}' — try g, mL, L, mol, or a kitchen \
             measure: spoon, pinch, cup, splash, drop",
        )
        .with("unit", other)),
    }?;
    // A finite input can still overflow while converting a mass, volume or
    // kitchen measure to moles. Reject that at the grammar boundary too: every
    // operator containing an amount must remain serializable before it can
    // reach the bench or its saved log.
    finite(amount.0, "amount")?;
    Ok(amount)
}

/// Convert a user amount into a recipe's declared basis. Mass-fraction
/// materials may accept volume only when the reviewed recipe supplies a bulk
/// density; we never invent one at parse time.
pub fn parse_material_amount(word: &str, recipe: &MaterialRecipe) -> Result<f64, Refusal> {
    let (value, unit) = split_unit(word)?;
    if !value.is_finite() || value <= 0.0 {
        return Err(Refusal::new(
            "error.material-amount-positive",
            "material amount must be positive",
        ));
    }
    let amount = match recipe.basis {
        MaterialBasis::MassFraction => match unit {
            "g" => Ok(value),
            "mL" | "ml" => recipe
                .bulk_density
                .as_ref()
                .map(|density| value * density.value)
                .ok_or_else(|| {
                    Refusal::new(
                        "error.no-reviewed-bulk-density",
                        "material '{material}' has no reviewed bulk density; add it by mass (g)",
                    )
                    .with("material", &recipe.canonical_key)
                }),
            "L" | "l" => recipe
                .bulk_density
                .as_ref()
                .map(|density| value * 1000.0 * density.value)
                .ok_or_else(|| {
                    Refusal::new(
                        "error.no-reviewed-bulk-density",
                        "material '{material}' has no reviewed bulk density; add it by mass (g)",
                    )
                    .with("material", &recipe.canonical_key)
                }),
            other => Err(Refusal::new(
                "error.material-takes-mass-or-volume",
                "mass-fraction material '{material}' accepts g, mL, or L (got '{unit}')",
            )
            .with("material", &recipe.canonical_key)
            .with("unit", other)),
        },
        MaterialBasis::MoleFraction => match unit {
            "mol" => Ok(value),
            other => Err(Refusal::new(
                "error.material-takes-moles",
                "mole-fraction material '{material}' accepts mol (got '{unit}')",
            )
            .with("material", &recipe.canonical_key)
            .with("unit", other)),
        },
        MaterialBasis::VolumeFraction => match unit {
            "mL" | "ml" => Ok(value),
            "L" | "l" => Ok(value * 1000.0),
            other => Err(Refusal::new(
                "error.material-takes-volume",
                "volume-fraction material '{material}' accepts mL or L (got '{unit}')",
            )
            .with("material", &recipe.canonical_key)
            .with("unit", other)),
        },
    }?;
    finite(amount, "material amount")?;
    Ok(amount)
}

pub fn parse_energy(word: &str) -> Result<Joules, Refusal> {
    let (value, unit) = split_unit(word)?;
    let energy = match unit {
        "J" | "j" => Ok(Joules(value)),
        "kJ" | "kj" => Ok(Joules(value * 1000.0)),
        other => Err(Refusal::new(
            "error.unknown-energy-unit",
            "unknown energy unit '{unit}' (J, kJ)",
        )
        .with("unit", other)),
    }?;
    finite(energy.0, "energy")?;
    Ok(energy)
}

pub fn parse_volume(word: &str) -> Result<Liters, Refusal> {
    let (value, unit) = split_unit(word)?;
    if value <= 0.0 {
        return Err(Refusal::new(
            "error.headspace-volume-positive",
            "headspace volume must be positive",
        ));
    }
    let volume = match unit {
        "mL" | "ml" => Ok(Liters(value / 1000.0)),
        "L" | "l" => Ok(Liters(value)),
        other => Err(Refusal::new(
            "error.unknown-volume-unit",
            "unknown volume unit '{unit}' (mL, L)",
        )
        .with("unit", other)),
    }?;
    finite(volume.0, "volume")?;
    Ok(volume)
}

pub fn parse_pressure(word: &str) -> Result<Pascal, Refusal> {
    let (value, unit) = split_unit(word)?;
    if value <= 0.0 {
        return Err(Refusal::new(
            "error.pressure-positive",
            "pressure must be positive",
        ));
    }
    let pressure = match unit {
        "Pa" | "pa" => Ok(Pascal(value)),
        "kPa" | "kpa" => Ok(Pascal(value * 1_000.0)),
        "bar" => Ok(Pascal(value * 100_000.0)),
        "atm" => Ok(Pascal(value * Pascal::ATMOSPHERIC.0)),
        other => Err(Refusal::new(
            "error.unknown-pressure-unit",
            "unknown pressure unit '{unit}' (Pa, kPa, bar, atm)",
        )
        .with("unit", other)),
    }?;
    finite(pressure.0, "pressure")?;
    Ok(pressure)
}

/// Optional trailing `@ 60C` / `@ 333K` on `add`.
pub fn parse_at(words: &[&str]) -> Result<Option<Kelvin>, Refusal> {
    let temperature = match words {
        [] => Ok(None),
        ["@", t] => {
            let (value, unit) = split_unit(t)?;
            match unit {
                "C" | "c" => Ok(Some(Kelvin::from_celsius(value))),
                "K" | "k" => Ok(Some(Kelvin(value))),
                other => Err(Refusal::new(
                    "error.unknown-temperature-unit",
                    "unknown temperature unit '{unit}' (C, K)",
                )
                .with("unit", other)),
            }
        }
        _ => Err(Refusal::new(
            "error.temperature-goes-last",
            "temperature goes last: … @ 60C",
        )),
    }?;
    if let Some(value) = temperature {
        finite(value.0, "temperature")?;
    }
    Ok(temperature)
}

pub(super) fn parse_duration_seconds(raw: &str) -> Result<f64, Refusal> {
    parse_suffixed(
        raw,
        &[
            ("", 1.0),
            ("s", 1.0),
            ("sec", 1.0),
            ("secs", 1.0),
            ("seconds", 1.0),
            ("min", 60.0),
            ("mins", 60.0),
            ("minutes", 60.0),
            ("h", 3600.0),
            ("hr", 3600.0),
            ("hours", 3600.0),
        ],
        "duration",
    )
}

pub(super) fn split_unit(word: &str) -> Result<(f64, &str), Refusal> {
    // Do not split at the `e` in scientific notation. Looking for the first
    // alphabetic byte made a perfectly ordinary generated dose such as
    // `8e-05mol` become the number `8` with the unit `e-05mol`.
    for (split, _) in word.char_indices().skip(1) {
        let (number, unit) = word.split_at(split);
        if unit.chars().all(|c| c.is_ascii_alphabetic()) {
            if let Ok(value) = number.parse::<f64>() {
                return Ok((value, unit));
            }
        }
    }
    Err(Refusal::new(
        "error.needs-number-and-unit",
        "'{word}' needs a valid number and unit suffix",
    )
    .with("word", word))
}

/// A number with a unit suffix, matched longest-first so `ms` cannot be
/// read as `m`. Shared by the operators that take a physical quantity.
pub(super) fn parse_suffixed(raw: &str, units: &[(&str, f64)], what: &str) -> Result<f64, Refusal> {
    let digits: String = raw
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let value: f64 = digits.parse().map_err(|_| {
        Refusal::new("error.bad-quantity", "bad {what} '{raw}'")
            .with("what", what)
            .with("raw", raw)
    })?;
    let suffix = raw[digits.len()..].trim().to_ascii_lowercase();
    let mut best: Option<f64> = None;
    for (name, scale) in units {
        if suffix == *name {
            best = Some(*scale);
            break;
        }
    }
    match best {
        Some(scale) if value > 0.0 => Ok(value * scale),
        Some(_) => Err(
            Refusal::new("error.quantity-positive", "{what} must be positive").with("what", what),
        ),
        None => Err(Refusal::new(
            "error.unknown-quantity-unit",
            "unknown {what} unit '{unit}'",
        )
        .with("what", what)
        .with("unit", suffix)),
    }
}
