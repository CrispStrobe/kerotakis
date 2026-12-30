//! Unit conversion, NASA-7 thermo, collider/Troe, and equation balance validation.

use super::*;

pub(super) fn unique_pressures(rates: &[PressureRate]) -> Vec<f64> {
    let mut pressures = rates
        .iter()
        .map(|rate| rate.pressure_pa)
        .collect::<Vec<_>>();
    pressures.dedup();
    pressures
}

pub(super) fn compile_collider<'a>(
    collider: &OwnedThirdBody,
    arena: &'a MechanismArena,
) -> ThirdBody<'a> {
    let efficiencies = arena
        .storage
        .alloc_slice_fill_iter(collider.efficiencies.iter().map(|(species, efficiency)| {
            ColliderEfficiency {
                species: arena.storage.alloc_str(species),
                efficiency: *efficiency,
            }
        }));
    ThirdBody {
        default_efficiency: collider.default_efficiency,
        efficiencies,
    }
}

impl ResolvedUnits {
    pub(super) fn new(raw: &RawUnits) -> Result<Self, MechanismError> {
        reject_unknown_fields("units", &raw.extra, &["mass", "current"])?;
        // Cantera accepts a `temperature` default but rejects any scale with a
        // non-unity conversion from kelvin, so anything but K is refused here.
        if let Some(temperature) = raw.temperature.as_deref() {
            if temperature.trim() != "K" {
                return Err(unsupported("temperature", temperature));
            }
        }
        let volume_litres: f64 = match raw.length.as_deref().unwrap_or("m") {
            "m" => 1_000.0,
            "cm" => 1.0e-3,
            "mm" => 1.0e-6,
            unit => return Err(unsupported("length", unit)),
        };
        let quantity_moles = match raw.quantity.as_deref().unwrap_or("kmol") {
            "kmol" => 1_000.0,
            "mol" => 1.0,
            unit => return Err(unsupported("quantity", unit)),
        };
        let seconds = match raw.time.as_deref().unwrap_or("s") {
            "s" => 1.0,
            "ms" => 1.0e-3,
            "min" => 60.0,
            unit => return Err(unsupported("time", unit)),
        };
        // Cantera: "Setting default units for `energy` and `quantity` will
        // determine the default units of `activation-energy`, which can be
        // overridden by explicitly giving the desired units". Defaulting to a
        // fixed J/kmol instead misread `units: {quantity: mol}` — a very common
        // ck2yaml output shape — by a factor of one thousand.
        let energy_joules = match raw.energy.as_deref().unwrap_or("J") {
            "J" => 1.0,
            "kJ" => 1_000.0,
            "cal" => 4.184,
            "kcal" => 4_184.0,
            unit => return Err(unsupported("energy", unit)),
        };
        let activation_j_per_mol = match raw.activation_energy.as_deref() {
            Some(unit) => activation_unit(unit)?,
            None => energy_joules / quantity_moles,
        };
        let pressure_pa = pressure_unit(raw.pressure.as_deref().unwrap_or("Pa"))?;
        Ok(Self {
            concentration_mol_per_litre: quantity_moles / volume_litres,
            seconds,
            activation_j_per_mol,
            pressure_pa,
        })
    }
}

/// Render a rejected YAML value compactly so the error names what was refused.
pub(super) fn render_yaml_value(value: &serde_yaml_ng::Value) -> String {
    value.as_str().map_or_else(
        || {
            serde_yaml_ng::to_string(value)
                .unwrap_or_else(|_| "<unprintable>".to_string())
                .trim()
                .replace('\n', " ")
        },
        ToString::to_string,
    )
}

pub(super) fn unsupported(kind: &'static str, unit: &str) -> MechanismError {
    MechanismError::UnsupportedUnit {
        kind,
        unit: unit.to_string(),
    }
}

pub(super) fn activation_unit(unit: &str) -> Result<f64, MechanismError> {
    match unit.trim() {
        "J/mol" => Ok(1.0),
        "J/kmol" => Ok(1.0e-3),
        "kJ/mol" => Ok(1_000.0),
        "cal/mol" => Ok(4.184),
        "kcal/mol" => Ok(4_184.0),
        "K" => Ok(crate::constants::GAS_CONSTANT),
        unit => Err(unsupported("activation-energy", unit)),
    }
}

pub(super) fn pressure_unit(unit: &str) -> Result<f64, MechanismError> {
    match unit.trim() {
        "Pa" => Ok(1.0),
        "kPa" => Ok(1_000.0),
        "MPa" => Ok(1_000_000.0),
        "bar" => Ok(100_000.0),
        "atm" => Ok(101_325.0),
        unit => Err(unsupported("pressure", unit)),
    }
}

pub(super) fn thermo_error(species: &str, detail: impl Into<String>) -> MechanismError {
    MechanismError::InvalidThermo {
        species: species.to_string(),
        detail: detail.into(),
    }
}

pub(super) fn parse_reference_pressure(
    species: &str,
    value: Option<&Scalar>,
) -> Result<f64, MechanismError> {
    let pressure = match value {
        None => 101_325.0,
        Some(Scalar::Number(value)) => *value,
        Some(Scalar::Text(text)) => {
            let (number, unit) = text.trim().split_once(char::is_whitespace).ok_or_else(|| {
                thermo_error(species, format!("invalid reference pressure '{text}'"))
            })?;
            let number = number.parse::<f64>().map_err(|_| {
                thermo_error(species, format!("invalid reference pressure '{text}'"))
            })?;
            number
                * match unit.trim() {
                    "Pa" => 1.0,
                    "kPa" => 1_000.0,
                    "bar" => 100_000.0,
                    "atm" => 101_325.0,
                    _ => {
                        return Err(thermo_error(
                            species,
                            format!("unsupported reference-pressure unit '{}'", unit.trim()),
                        ))
                    }
                }
        }
    };
    if pressure.is_finite() && pressure > 0.0 {
        Ok(pressure)
    } else {
        Err(thermo_error(
            species,
            format!("reference pressure must be finite and positive (got {pressure})"),
        ))
    }
}

pub(super) fn nasa_coefficients(species: &str, row: &[f64]) -> Result<[f64; 7], MechanismError> {
    if row.len() != 7 || row.iter().any(|coefficient| !coefficient.is_finite()) {
        return Err(thermo_error(
            species,
            "each NASA7 data row must contain seven finite coefficients",
        ));
    }
    Ok(row.try_into().expect("NASA7 row length was checked"))
}

pub(super) fn validate_nasa7(
    species: &str,
    raw: &RawThermo,
) -> Result<Nasa7Thermo, MechanismError> {
    if raw.model != "NASA7" {
        return Err(thermo_error(
            species,
            format!("unsupported model '{}'", raw.model),
        ));
    }
    let (min_temperature_k, midpoint_temperature_k, max_temperature_k, low, high) =
        match (raw.temperature_ranges.as_slice(), raw.data.as_slice()) {
            ([min, max], [coefficients]) => (*min, *max, *max, coefficients, coefficients),
            ([min, midpoint, max], [low, high]) => (*min, *midpoint, *max, low, high),
            _ => {
                return Err(thermo_error(
                    species,
                    "NASA7 requires two temperature bounds and one data row, or three bounds and two data rows",
                ))
            }
        };
    if !min_temperature_k.is_finite()
        || !midpoint_temperature_k.is_finite()
        || !max_temperature_k.is_finite()
        || min_temperature_k <= 0.0
        || min_temperature_k >= midpoint_temperature_k
        || midpoint_temperature_k > max_temperature_k
        || (raw.data.len() == 2 && midpoint_temperature_k >= max_temperature_k)
    {
        return Err(thermo_error(
            species,
            "temperature ranges must be finite, positive, and strictly increasing",
        ));
    }
    Ok(Nasa7Thermo {
        min_temperature_k,
        midpoint_temperature_k,
        max_temperature_k,
        low_coefficients: nasa_coefficients(species, low)?,
        high_coefficients: nasa_coefficients(species, high)?,
        reference_pressure_pa: parse_reference_pressure(species, raw.reference_pressure.as_ref())?,
    })
}

pub(super) fn parse_activation_energy(
    value: &Scalar,
    default_scale: f64,
) -> Result<f64, MechanismError> {
    match value {
        Scalar::Number(value) => Ok(*value * default_scale),
        Scalar::Text(text) => {
            let (number, unit) = text
                .trim()
                .split_once(char::is_whitespace)
                .ok_or_else(|| unsupported("activation-energy", text))?;
            let number = number
                .parse::<f64>()
                .map_err(|_| unsupported("activation-energy", text))?;
            Ok(number * activation_unit(unit.trim())?)
        }
    }
}

pub(super) fn parse_reaction_pressure(
    value: &Scalar,
    default_scale: f64,
    reaction: usize,
) -> Result<f64, MechanismError> {
    let pressure = match value {
        Scalar::Number(value) => *value * default_scale,
        Scalar::Text(text) => {
            let (number, unit) = text.trim().split_once(char::is_whitespace).ok_or_else(|| {
                MechanismError::InvalidReaction {
                    reaction,
                    detail: format!("invalid pressure '{text}'"),
                }
            })?;
            let number = number
                .parse::<f64>()
                .map_err(|_| MechanismError::InvalidReaction {
                    reaction,
                    detail: format!("invalid pressure '{text}'"),
                })?;
            number * pressure_unit(unit.trim())?
        }
    };
    if pressure.is_finite() && pressure > 0.0 {
        Ok(pressure)
    } else {
        Err(MechanismError::InvalidReaction {
            reaction,
            detail: format!("pressure must be finite and positive (got {pressure})"),
        })
    }
}

pub(super) fn validate_rate(
    reaction: usize,
    field: &'static str,
    value: f64,
) -> Result<(), MechanismError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(MechanismError::InvalidRate {
            reaction,
            field,
            value,
        })
    }
}

pub(super) fn missing_rate(reaction: usize, field: &str) -> MechanismError {
    MechanismError::InvalidReaction {
        reaction,
        detail: format!("missing {field}"),
    }
}

pub(super) fn normalize_rate(
    raw: &RawRate,
    dimensional_order: f64,
    units: ResolvedUnits,
    reaction: usize,
) -> Result<RateLaw, MechanismError> {
    let declared = match &raw.pre_exponential {
        Scalar::Number(value) => *value,
        Scalar::Text(text) => {
            // Cantera allows `A: 1.0e12 cm^3/mol/s`. Per-value rate units are
            // not modelled, so refuse them by name instead of leaving serde to
            // report an opaque type mismatch.
            return Err(unsupported("pre-exponential", text));
        }
    };
    let pre_exponential = declared
        * units
            .concentration_mol_per_litre
            .powf(1.0 - dimensional_order)
        / units.seconds;
    validate_rate(reaction, "A", pre_exponential)?;
    if !raw.b.is_finite() {
        return Err(MechanismError::InvalidRate {
            reaction,
            field: "b",
            value: raw.b,
        });
    }
    let activation_energy =
        parse_activation_energy(&raw.activation_energy, units.activation_j_per_mol)?;
    if !activation_energy.is_finite() {
        return Err(MechanismError::NonFiniteActivationEnergy {
            reaction,
            value: activation_energy,
        });
    }
    Ok(RateLaw {
        pre_exponential,
        temperature_exponent: raw.b,
        activation_energy,
    })
}

/// Replace the equation-derived reactant orders with the ones the document
/// states, and refuse everything the portable subset does not model.
///
/// Three refusals, each of which changes an answer rather than a style:
///
/// - an order on a species that is not on the reactant side is Cantera's
///   `nonreactant-orders`, a different rate law shape (the CO step of a
///   two-step hydrocarbon mechanism depends on water, which it neither
///   consumes nor produces). It is refused by name rather than dropped;
/// - an order below zero without `negative-orders: true` is refused,
///   because Cantera requires the same acknowledgement and because a
///   stray minus sign turns a fuel into an inhibitor;
/// - a non-finite order is refused, since every downstream rate would be
///   NaN.
pub(super) fn apply_explicit_orders(
    reaction: usize,
    orders: &mut [OwnedOrder],
    declared: &BTreeMap<String, f64>,
    negative_allowed: bool,
) -> Result<(), MechanismError> {
    for (species, order) in declared {
        if !order.is_finite() {
            return Err(MechanismError::InvalidReaction {
                reaction,
                detail: format!("order for '{species}' must be finite (got {order})"),
            });
        }
        if *order < 0.0 && !negative_allowed {
            return Err(MechanismError::InvalidReaction {
                reaction,
                detail: format!(
                    "order for '{species}' is {order}; a negative order must declare negative-orders: true"
                ),
            });
        }
        let Some(slot) = orders.iter_mut().find(|term| term.species == *species) else {
            return Err(MechanismError::InvalidReaction {
                reaction,
                detail: format!(
                    "orders names '{species}', which is not a reactant of this equation (nonreactant-orders is not modelled)"
                ),
            });
        };
        slot.order = *order;
    }
    Ok(())
}

pub(super) fn default_collider() -> OwnedThirdBody {
    OwnedThirdBody {
        default_efficiency: 1.0,
        efficiencies: Vec::new(),
    }
}

pub(super) fn validate_collider(
    reaction: usize,
    default_efficiency: f64,
    efficiencies: BTreeMap<String, f64>,
    species: &BTreeMap<&str, &MechanismSpecies>,
) -> Result<Option<OwnedThirdBody>, MechanismError> {
    if !default_efficiency.is_finite() || default_efficiency < 0.0 {
        return Err(MechanismError::InvalidReaction {
            reaction,
            detail: format!("invalid default collider efficiency {default_efficiency}"),
        });
    }
    for (name, efficiency) in &efficiencies {
        if !species.contains_key(name.as_str()) {
            return Err(MechanismError::UnknownReactionSpecies {
                reaction,
                species: name.clone(),
            });
        }
        if !efficiency.is_finite() || *efficiency < 0.0 {
            return Err(MechanismError::InvalidReaction {
                reaction,
                detail: format!("invalid collider efficiency for '{name}': {efficiency}"),
            });
        }
    }
    if efficiencies.is_empty() && default_efficiency == 1.0 {
        Ok(None)
    } else {
        Ok(Some(OwnedThirdBody {
            default_efficiency,
            efficiencies: efficiencies.into_iter().collect(),
        }))
    }
}

pub(super) fn validate_troe(reaction: usize, raw: RawTroe) -> Result<Troe, MechanismError> {
    if !raw.a.is_finite() || !(0.0..=1.0).contains(&raw.a) {
        return Err(MechanismError::InvalidReaction {
            reaction,
            detail: format!(
                "Troe A must be finite and between zero and one (got {})",
                raw.a
            ),
        });
    }
    for (name, value) in [("T3", raw.t3), ("T1", raw.t1)] {
        if !value.is_finite() || value <= 0.0 {
            return Err(MechanismError::InvalidReaction {
                reaction,
                detail: format!("Troe {name} must be finite and positive (got {value})"),
            });
        }
    }
    if raw
        .t2
        .is_some_and(|value| !value.is_finite() || value <= 0.0)
    {
        return Err(MechanismError::InvalidReaction {
            reaction,
            detail: format!("Troe T2 must be finite and positive (got {:?})", raw.t2),
        });
    }
    Ok(Troe {
        a: raw.a,
        t3: raw.t3,
        t1: raw.t1,
        t2: raw.t2,
    })
}

pub(super) struct Equation {
    pub(super) reactants: Vec<(String, f64)>,
    pub(super) products: Vec<(String, f64)>,
    pub(super) has_collider: bool,
    pub(super) reversible: bool,
}

pub(super) fn parse_equation(text: &str, reaction: usize) -> Result<Equation, MechanismError> {
    let (left, right, reversible) = if let Some((left, right)) = text.split_once("<=>") {
        (left, right, true)
    } else if let Some((left, right)) = text.split_once("=>") {
        (left, right, false)
    } else {
        return Err(MechanismError::InvalidReaction {
            reaction,
            detail: "expected the reaction arrow '=>' or '<=>'".to_string(),
        });
    };
    let (reactants, left_collider) = parse_side(left, reaction)?;
    let (products, right_collider) = parse_side(right, reaction)?;
    if left_collider != right_collider {
        return Err(MechanismError::InvalidReaction {
            reaction,
            detail: "third-body marker must appear on both sides of the equation".to_string(),
        });
    }
    Ok(Equation {
        reactants,
        products,
        has_collider: left_collider,
        reversible,
    })
}

pub(super) fn parse_side(
    text: &str,
    reaction: usize,
) -> Result<(Vec<(String, f64)>, bool), MechanismError> {
    let mut terms = Vec::new();
    let parenthetical = text.contains("(+M)");
    let cleaned = text.replace("(+M)", "");
    let mut bare = false;
    for raw in cleaned.split(" + ") {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err(MechanismError::InvalidReaction {
                reaction,
                detail: "empty equation term".to_string(),
            });
        }
        if raw == "M" {
            bare = true;
            continue;
        }
        let split = raw.find(char::is_whitespace);
        let (coefficient, species) = match split {
            Some(index) if raw[..index].parse::<f64>().is_ok() => (
                raw[..index].parse::<f64>().unwrap_or_default(),
                raw[index..].trim(),
            ),
            _ => (1.0, raw),
        };
        if !coefficient.is_finite() || coefficient <= 0.0 || species.is_empty() {
            return Err(MechanismError::InvalidReaction {
                reaction,
                detail: format!("invalid equation term '{raw}'"),
            });
        }
        terms.push((species.to_string(), coefficient));
    }
    Ok((terms, parenthetical || bare))
}

pub(super) fn validate_balance(
    reaction: usize,
    stoichiometry: &BTreeMap<String, f64>,
    species: &BTreeMap<&str, &MechanismSpecies>,
) -> Result<(), MechanismError> {
    let mut elements = BTreeMap::<&str, f64>::new();
    for (name, coefficient) in stoichiometry {
        for (element, count) in &species[name.as_str()].composition {
            *elements.entry(element).or_default() += coefficient * count;
        }
    }
    for (element, imbalance) in elements {
        if imbalance.abs() > 1e-9 {
            return Err(MechanismError::ElementImbalance {
                reaction,
                element: element.to_string(),
                imbalance,
            });
        }
    }
    Ok(())
}
