//! Hydrate crystal-form transitions, air-drying equilibria, and dissolved salt ion-matching.

use super::*;

/// A hydrate the bench can take apart and put back together.
///
/// The stoichiometry is not stored: it is read off the registry formula, so
/// a hydrate whose formula says `·5H2O` cannot disagree with a table saying
/// four. Only the *temperature* is curated, because only the temperature is
/// a measurement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HydratePair {
    /// Registry key of the hydrate, e.g. `chalcanthite`.
    pub hydrate: &'static str,
    /// Registry key of the anhydrous salt, e.g. `CuSO4`.
    pub anhydrous: &'static str,
    /// Waters of crystallisation per formula unit.
    pub waters: f64,
    /// Where this bench drives them all off, K.
    pub dehydration_k: f64,
}

/// Split a hydrate formula into its anhydrous part and its water count.
///
/// `MgSO4·7H2O` → `("MgSO4", 7.0)`. Returns `None` for anything without a
/// hydrate dot, which is most of the registry.
pub fn split_hydrate(formula: &str) -> Option<(&str, f64)> {
    let (anhydrous, waters) = formula
        .split_once('·')
        .or_else(|| formula.split_once('*'))?;
    let waters = waters.trim();
    let rest = waters.strip_suffix("H2O")?;
    let n: f64 = if rest.is_empty() {
        1.0
    } else {
        rest.parse().ok()?
    };
    (n > 0.0).then_some((anhydrous.trim(), n))
}

/// Every hydrate/anhydrous pair the registry can actually take apart: the
/// hydrate carries a dehydration temperature AND its anhydrous partner is a
/// shipped species. A hydrate with no partner is not an error — it is a
/// hydrate this bench will not claim to dehydrate, and the melting-point
/// apparatus still reports its dehydration temperature as data.
pub fn hydrate_pairs() -> Vec<HydratePair> {
    let mut pairs = Vec::new();
    for species in crate::species::registry() {
        let Some(t) = species.transitions else {
            continue;
        };
        let Some(dehydration_k) = t.dehydration_k else {
            continue;
        };
        let Some((anhydrous_formula, waters)) = split_hydrate(species.formula) else {
            continue;
        };
        let Some(partner) = crate::species::registry()
            .iter()
            .find(|c| is_dry_form(species, anhydrous_formula, c))
        else {
            continue;
        };
        pairs.push(HydratePair {
            hydrate: species.key,
            anhydrous: partner.key,
            waters,
            dehydration_k,
        });
    }
    pairs
}

/// Whether `candidate` is what a hydrate of `formula` leaves when its water is
/// gone. An organic salt may write its formula the other way round (CH3COONa
/// for the crystal NaCH3COO·3H2O), so there the name and the atoms decide.
pub(super) fn is_dry_form(
    hydrate: &crate::species::SpeciesData,
    formula: &str,
    candidate: &crate::species::SpeciesData,
) -> bool {
    let atoms = |formula: &str| crate::stoich::parse_formula(formula).ok().map(|f| f.counts);
    if candidate.formula == formula {
        return same_salt(hydrate, candidate);
    }
    hydrate
        .name
        .strip_prefix(candidate.name)
        .is_some_and(|rest| rest.ends_with("hydrate"))
        && atoms(formula).is_some_and(|counts| Some(counts) == atoms(candidate.formula))
}

/// Whether a hydrate and a salt of the matching formula are the same
/// substance. An organic formula has isomers (lactose monohydrate is not
/// sucrose and water), so there the name has to agree as well.
pub(super) fn same_salt(
    hydrate: &crate::species::SpeciesData,
    anhydrous: &crate::species::SpeciesData,
) -> bool {
    let organic = crate::stoich::parse_formula(anhydrous.formula)
        .is_ok_and(|f| ["C", "H"].iter().all(|e| f.counts.contains_key(*e)));
    !organic || hydrate.name.starts_with(anhydrous.name)
}

/// One solid form of a salt that hydrates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrystalForm {
    pub key: &'static str,
    /// Waters of crystallisation per formula unit; zero for the anhydrous salt.
    pub waters: f64,
    /// Above this temperature the crystal is no longer the stable form, K.
    pub limit_k: f64,
    /// Beyond the limit it leaves its water behind as a liquid. Only where a
    /// database has the crystal's solubility, or all of it would dissolve.
    pub melts: bool,
    /// How it loses water as vapour. `None` where it melts first or no
    /// temperature is known.
    pub dries: Option<Drying>,
}

/// A step in which a crystal loses water by heat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drying {
    pub at_k: f64,
    /// The drier form it becomes.
    pub to: &'static str,
    /// Moles of water that leave a mole of it.
    pub waters: f64,
}

/// Where all water has left a crystal, K, as tabulated.
pub(super) fn is_dry_at_k(key: &str) -> Option<f64> {
    let t = crate::species::lookup_key(key)?.transitions?;
    t.dehydration_k.or(t.decomposition_k)
}

/// The step in which each form of a salt loses water by heat: of all drier
/// forms it becomes the one over which its steam reaches one atmosphere at the
/// lowest temperature, and that one goes on from there. A tabulated
/// temperature is where the last water leaves, so it holds for the last step.
/// Chlorides and nitrates of trivalent metals, copper nitrate and tin(II)
/// chloride give off acid before they are dry and are left out, but for a
/// tabulated temperature.
pub(super) fn drying_steps(forms: &[CrystalForm]) -> Vec<Option<Drying>> {
    let salt = crate::species::lookup_key(forms[0].key).map_or("", |data| data.formula);
    let gives_off_acid = ["Cl3", "(NO3)3", "Cu(NO3)2", "SnCl2"]
        .iter()
        .any(|end| salt.ends_with(end));
    let dry_at = forms[1..].iter().find_map(|form| is_dry_at_k(form.key));
    let step = |from: usize, to: usize, at_k: Option<f64>| {
        let waters = forms[from].waters - forms[to].waters;
        let steam = || steam_reaches_k(forms, forms[from].key, forms[to].key, waters, 1.0);
        Some(Drying {
            at_k: at_k.or_else(steam)?,
            to: forms[to].key,
            waters,
        })
    };
    (0..forms.len())
        .map(|from| match (from, dry_at) {
            (0, _) => None,
            (1, Some(_)) => step(1, 0, dry_at),
            _ if gives_off_acid => None,
            _ => (0..from)
                .filter_map(|to| step(from, to, None))
                .min_by(|a, b| a.at_k.total_cmp(&b.at_k)),
        })
        .collect()
}

/// The temperature at which the steam over two crystals of a salt, `waters`
/// apart, reaches a pressure, K: where the free energy of drying, less the
/// work of the pressure, passes zero, with heat and entropy as at 298.15 K.
/// For crystals of more than two waters it is within 6 K of the pressures that
/// were measured (see the tests). For those of one or two it can be fifty off
/// where only the heat is known, and old measurements differ by more.
pub(super) fn steam_reaches_k(
    forms: &[CrystalForm],
    from: &str,
    to: &str,
    waters: f64,
    atm: f64,
) -> Option<f64> {
    let heat = drying_j(from, to, waters)?;
    let standard = crate::units::Kelvin::STANDARD.0;
    let work = drying_work_j(forms, from, to, waters)?;
    let entropy = (heat - work) / standard;
    let k = heat / (entropy - waters * crate::constants::GAS_CONSTANT * atm.ln());
    (heat > work && work > 0.0 && k.is_finite()).then_some(k)
}

/// The free energy of drying at 298.15 K, J: from the Gibbs energies of the
/// two crystals, from the steps that were measured on the way between them, or
/// by an estimate for what is left.
pub(super) fn drying_work_j(
    forms: &[CrystalForm],
    from: &str,
    to: &str,
    waters: f64,
) -> Option<f64> {
    use crate::formation::{drying_step_kj, gibbs_kj, STEAM_GIBBS_KJ};
    if let (Some(dry), Some(wet)) = (gibbs_kj(to), gibbs_kj(from)) {
        return Some(1000.0 * (dry + waters * STEAM_GIBBS_KJ - wet));
    }
    if let Some((next, step_kj)) = drying_step_kj(from) {
        if next == to {
            return Some(1000.0 * step_kj);
        }
        let holds = |key: &str| forms.iter().find(|f| f.key == key).map(|f| f.waters);
        let rest = waters - (holds(from)? - holds(next)?);
        if rest > 0.0 {
            return Some(1000.0 * step_kj + drying_work_j(forms, next, to, rest)?);
        }
    }
    let entropy = estimated_entropy(forms, to, waters);
    Some(drying_j(from, to, waters)? - crate::units::Kelvin::STANDARD.0 * waters * entropy)
}

/// Pressure of the steam over two crystals of a salt at `t_k`, atm, where the
/// step between them was measured. An estimated entropy will not do here: 14
/// J/(mol K) of water, its spread, are a factor of five in pressure.
pub(super) fn measured_steam_atm(from: &CrystalForm, to: &CrystalForm, t_k: f64) -> Option<f64> {
    use crate::formation::{drying_step_kj, gibbs_kj, STEAM_GIBBS_KJ};
    let waters = from.waters - to.waters;
    let step = drying_step_kj(from.key).filter(|step| step.0 == to.key);
    let work = match (gibbs_kj(to.key), gibbs_kj(from.key), step) {
        (Some(dry), Some(wet), _) => 1000.0 * (dry + waters * STEAM_GIBBS_KJ - wet),
        (_, _, Some((_, kj))) => 1000.0 * kj,
        _ => return None,
    };
    let heat = drying_j(from.key, to.key, waters)?;
    let entropy = (heat - work) / crate::units::Kelvin::STANDARD.0;
    Some((-(heat - t_k * entropy) / (waters * crate::constants::GAS_CONSTANT * t_k)).exp())
}

/// Waters in the wettest crystal of the salt that a solid is a form of.
pub(crate) fn most_waters(key: &str) -> f64 {
    hydrating_salts()
        .iter()
        .find(|forms| forms.iter().any(|form| form.key == key))
        .and_then(|forms| forms.last())
        .map_or(0.0, |form| form.waters)
}

/// What a dry crystal turns into in air with `room_atm` of water vapour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TurnsInAir {
    pub to: &'static str,
    /// Moles of water a mole of it takes up, or less than nothing if it loses them.
    pub waters: f64,
    /// The steam over the two crystals, atm: the air above a mixture of them.
    pub over_atm: f64,
}

/// The next step of a crystal in air: to the nearest wetter form over which there is
/// less steam than the room holds, or to the nearest drier one if there is more.
pub(crate) fn turns_in_air(key: &str, t_k: f64, room_atm: f64) -> Option<TurnsInAir> {
    let forms = hydrating_salts()
        .iter()
        .find(|forms| forms.iter().any(|form| form.key == key))?;
    let at = forms.iter().position(|form| form.key == key)?;
    let step = |wet: &CrystalForm, dry: &CrystalForm, to: &CrystalForm| {
        Some(TurnsInAir {
            to: to.key,
            waters: to.waters - forms[at].waters,
            over_atm: measured_steam_atm(wet, dry, t_k)?,
        })
    };
    let wetter = forms[at + 1..]
        .iter()
        .find_map(|wet| step(wet, &forms[at], wet))
        .filter(|step| step.over_atm < room_atm);
    wetter.or_else(|| {
        forms[..at]
            .iter()
            .rev()
            .find_map(|dry| step(&forms[at], dry, dry))
            .filter(|step| step.over_atm > room_atm)
    })
}

/// Entropy per mole of steam when a Gibbs energy is missing, J/(mol K).
/// The last water can bind more strongly than the outer waters. For a
/// monohydrate, prefer the average for the two innermost waters of this
/// salt if known. This estimate never uses the monohydrate's Gibbs energy.
pub(super) fn estimated_entropy(forms: &[CrystalForm], to: &str, waters: f64) -> f64 {
    use crate::formation::{gibbs_kj, CRYSTAL_WATER_TO_STEAM_J_PER_K, STEAM_GIBBS_KJ};
    let inner_pair = || {
        let pair = forms.iter().find(|f| f.waters == 2.0)?.key;
        let heat = drying_j(pair, to, 2.0)?;
        let work = 1000.0 * (gibbs_kj(to)? + 2.0 * STEAM_GIBBS_KJ - gibbs_kj(pair)?);
        Some((heat - work) / (2.0 * crate::units::Kelvin::STANDARD.0))
    };
    if waters == 1.0 && to == forms[0].key {
        if let Some(entropy) = inner_pair() {
            return entropy;
        }
    }
    CRYSTAL_WATER_TO_STEAM_J_PER_K
}

/// Heat for driving `waters` moles of steam out of a mole of one solid form,
/// which leaves the other, J.
pub(super) fn drying_j(from: &str, to: &str, waters: f64) -> Option<f64> {
    let h = |key| crate::formation::enthalpy_kj(key, Phase::Solid);
    Some(1000.0 * (h(to)? + waters * crate::formation::STEAM_ENTHALPY_KJ - h(from)?))
}

/// Dry every crystal that stands above its drying temperature, as far as the
/// heat reaches. Returns whether anything dried.
pub(crate) fn dry_hydrates(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let water = SpeciesId::new("water");
    let mut moved = false;
    // Under liquid water the crystal keeps its own.
    let under_water = moles_in_phase(vessel, &water, Phase::Liquid) > TRACE;
    // The wettest first: what it becomes may go on drying.
    let drying = hydrating_salts()
        .iter()
        .flat_map(|forms| forms.iter().rev())
        // Gypsum goes by way of plaster (`thermal_chemistry`).
        .filter(|form| form.key != "gypsum" && form.key != "bassanite")
        .filter_map(|form| Some((form.key, form.dries?)))
        .map(|(key, step)| (key, step.to, step.waters, step.at_k));
    // Hydrates without a formation enthalpy dry at their tabulated
    // temperature free of charge.
    let unpriced = hydrate_pairs()
        .into_iter()
        .filter(|pair| drying_j(pair.hydrate, pair.anhydrous, pair.waters).is_none())
        .map(|pair| {
            (
                pair.hydrate,
                pair.anhydrous,
                pair.waters,
                pair.dehydration_k,
            )
        });
    for (hydrate, anhydrous, waters, at_k) in drying.chain(unpriced) {
        if under_water {
            break;
        }
        let from = vessel.temperature;
        let n = dry_solid(vessel, hydrate, anhydrous, waters, at_k);
        if n <= TRACE {
            continue;
        }
        events.push(Event::Dehydrated {
            vessel: vessel.id,
            hydrate: SpeciesId::new(hydrate),
            anhydrous: SpeciesId::new(anhydrous),
            formula_units: Moles(n),
            water: Moles(n * waters),
            at: crate::units::Kelvin(at_k),
        });
        release_gas(vessel, water.clone(), Moles(n * waters), events);
        report_temperature(vessel, from, events);
        moved = true;
    }
    moved
}

/// Drive the water out of as much of a hydrate as the heat above `limit_k`
/// pays for, and return the formula units that dried. The rest stands at the
/// limit. In a bath, or without formation enthalpies, all of it dries. The
/// steam is the caller's to release.
pub(crate) fn dry_solid(
    vessel: &mut Vessel,
    from: &str,
    to: &str,
    waters: f64,
    limit_k: f64,
) -> f64 {
    let (from_id, to_id) = (SpeciesId::new(from), SpeciesId::new(to));
    let units = moles_in_phase(vessel, &from_id, Phase::Solid);
    let now = vessel.temperature.0;
    if units <= TRACE || now < limit_k {
        return 0.0;
    }
    let paying = matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
        && vessel.heat_capacity() > 0.0;
    let cost = drying_j(from, to, waters).filter(|j| paying && *j > 0.0);
    let budget = vessel.energy_between(limit_k, now);
    let dried = cost.map_or(units, |j| units.min(budget / j));
    if dried <= TRACE {
        return 0.0;
    }
    withdraw_phase(vessel, &from_id, Phase::Solid, dried);
    vessel.deposit(to_id, Moles(dried), Phase::Solid);
    if let Some(j) = cost {
        let left = (budget - dried * j).max(0.0);
        let k = if dried < units {
            limit_k
        } else {
            // Never hotter than it came: what the lighter product cannot
            // hold leaves with the steam.
            vessel.temperature_after_from(limit_k, left).min(now)
        };
        vessel.temperature = crate::units::Kelvin(k);
    }
    dried
}

/// Every salt with a hydrate whose upper temperature limit is sourced: its
/// solid forms, driest first. The limit is the dehydration temperature where
/// there is one, else the temperature at which the crystal melts in its own
/// water, else the temperature where its vapour pressure would reach one
/// atmosphere. A hydrate with none is left out, and so is one without a
/// formation enthalpy: taking up water can heat a salt by a hundred kelvin.
pub fn hydrating_salts() -> &'static [Vec<CrystalForm>] {
    static SALTS: std::sync::OnceLock<Vec<Vec<CrystalForm>>> = std::sync::OnceLock::new();
    SALTS.get_or_init(|| {
        let shelf = || {
            crate::species::registry()
                .iter()
                .chain(crate::precision::bulk_registry())
        };
        let mut salts: Vec<Vec<CrystalForm>> = Vec::new();
        for species in shelf() {
            let Some((formula, waters)) = split_hydrate(species.formula) else {
                continue;
            };
            let Some(anhydrous) = shelf()
                .find(|c| c.standard_phase == Phase::Solid && is_dry_form(species, formula, c))
            else {
                continue;
            };
            if [species.key, anhydrous.key]
                .iter()
                .any(|key| crate::formation::enthalpy_kj(key, Phase::Solid).is_none())
            {
                continue;
            }
            let hydrate = CrystalForm {
                key: species.key,
                waters,
                limit_k: f64::NAN,
                melts: false,
                dries: None,
            };
            match salts.iter_mut().find(|forms| forms[0].key == anhydrous.key) {
                Some(forms) => forms.push(hydrate),
                None => salts.push(vec![
                    CrystalForm {
                        key: anhydrous.key,
                        waters: 0.0,
                        limit_k: f64::INFINITY,
                        melts: false,
                        dries: None,
                    },
                    hydrate,
                ]),
            }
        }
        for forms in &mut salts {
            forms.sort_by(|a, b| a.waters.total_cmp(&b.waters));
            let steps = drying_steps(forms);
            for (form, step) in std::iter::zip(forms.iter_mut(), steps).skip(1) {
                let t = crate::species::lookup_key(form.key).and_then(|data| data.transitions);
                let tabulated =
                    t.and_then(|t| t.dehydration_k.or(t.melting_k).or(t.decomposition_k));
                form.limit_k = crate::solubility::gives_way_at(form.key)
                    .or(tabulated)
                    .or(step.map(|step| step.at_k))
                    .unwrap_or(f64::NAN);
                form.melts = t.is_some_and(|t| t.dehydration_k.is_none())
                    && form.limit_k < WATER_BOILS_K
                    && MOL_WATER_PER_KG / form.waters <= MELT_MOLALITY_CEILING
                    && crate::precision::bulk_database_phases(form.key)
                        .next()
                        .is_some();
                form.dries = step.filter(|_| !form.melts);
            }
            forms.retain(|form| !form.limit_k.is_nan());
        }
        salts.retain(|forms| forms.len() > 1);
        salts
    })
}

/// Whether a solid is the dry form of a salt whose hydrate keeps its water
/// past the boiling point (gypsum, blue vitriol, epsomite). Such a salt does
/// not crystallise dry from liquid water, even where equilibrium would allow
/// it: anhydrite is the stable form above some 45 °C, yet gypsum stands in
/// hot water for years.
pub fn crystallises_with_water(key: &str, now: f64) -> bool {
    hydrating_salts().iter().any(|forms| {
        forms
            .iter()
            .position(|form| form.key == key)
            .is_some_and(|at| {
                forms[at + 1..]
                    .iter()
                    .any(|wetter| wetter.limit_k >= WATER_BOILS_K && now < wetter.limit_k)
            })
    })
}

/// Whether the bench drives this hydrate's water out by heat.
pub fn dries_by_heat(key: &str) -> bool {
    hydrating_salts()
        .iter()
        .flatten()
        .any(|form| form.dries.is_some() && form.key == key)
        || hydrate_pairs().iter().any(|pair| pair.hydrate == key)
        || key == "bassanite"
}

/// Whether the bench melts this hydrate in its own water.
pub fn melts_in_own_water(key: &str) -> bool {
    hydrating_salts()
        .iter()
        .flatten()
        .any(|form| form.melts && form.key == key)
}

/// How a salt and `water` moles in all (crystal water and free water) divide
/// between its solid forms at `now`, one amount per form: the lever rule
/// between the two neighbours in water content. `None` when there is more
/// water than the wettest stable crystal holds, because then a solution
/// remains and the aqueous engine owns the answer.
pub(super) fn solid_field(
    forms: &[CrystalForm],
    salt: f64,
    water: f64,
    now: f64,
) -> Option<Vec<f64>> {
    let stable: Vec<usize> = (0..forms.len())
        .filter(|&i| now < forms[i].limit_k - LIMIT_TOLERANCE_K)
        .collect();
    let per_salt = water / salt;
    let upper = stable
        .iter()
        .position(|&i| per_salt <= forms[i].waters * (1.0 + 1e-9))?;
    let mut amounts = vec![0.0; forms.len()];
    let wet = stable[upper];
    let Some(dry) = upper.checked_sub(1).map(|i| stable[i]) else {
        amounts[wet] = salt;
        return Some(amounts);
    };
    let span = forms[wet].waters - forms[dry].waters;
    amounts[wet] = ((water - forms[dry].waters * salt) / span).clamp(0.0, salt);
    amounts[dry] = salt - amounts[wet];
    Some(amounts)
}

/// What forms beside a crystal that is at its melting point, or in water too
/// scant for a solution any model here covers: whatever is drier than the
/// wettest crystal still stable takes up water to become that one, and the
/// water left over is a solution's.
pub(super) fn next_drier_form(
    forms: &[CrystalForm],
    present: &[f64],
    free_water: f64,
    now: f64,
) -> Option<Vec<f64>> {
    let stable = |form: &CrystalForm| now < form.limit_k - LIMIT_TOLERANCE_K;
    let melting = |(form, n): (&CrystalForm, &f64)| form.melts && *n > TRACE && !stable(form);
    let salt: f64 = present.iter().sum();
    let scant = salt * MOL_WATER_PER_KG > MELT_MOLALITY_CEILING * free_water;
    if !scant && !forms.iter().zip(present).any(melting) {
        return None;
    }
    let next = forms.iter().rposition(|f| f.waters > 0.0 && stable(f))?;
    let mut target = present.to_vec();
    let mut taken = 0.0;
    for drier in 0..next {
        target[next] += target[drier];
        taken += target[drier] * (forms[next].waters - forms[drier].waters);
        target[drier] = 0.0;
    }
    (taken > TRACE && taken <= free_water).then_some(target)
}

/// Whether a salt here takes water back into its crystal on the way from one
/// temperature to another. It sets free the heat the crystal melted with, and
/// while it does the vessel stays where the crystal melts.
pub(crate) fn takes_water_back_between(vessel: &Vessel, from: f64, to: f64) -> bool {
    let free_water = moles_in_phase(vessel, &SpeciesId::new("water"), Phase::Liquid);
    if to >= from || free_water <= TRACE {
        return false;
    }
    // A vessel held there by the setting stands a rounding below the limit.
    let passes = |form: &CrystalForm| {
        form.waters > 0.0 && (to..=from + 2.0 * LIMIT_TOLERANCE_K).contains(&form.limit_k)
    };
    hydrating_salts().iter().any(|forms| {
        if !forms.iter().any(passes) {
            return false;
        }
        let (mut solid, mut bound) = (0.0, 0.0);
        for form in forms {
            let units = moles_in_phase(vessel, &SpeciesId::new(form.key), Phase::Solid);
            solid += units;
            bound += units * form.waters;
        }
        let Some(solute) = Solute::of(vessel, forms[0].key, solid) else {
            return false;
        };
        let salt = solid + solute.units;
        let wettest = forms.iter().map(|form| form.waters).fold(0.0, f64::max);
        // With more water than that a solution is left, the aqueous engine's.
        salt > TRACE
            && (bound + free_water <= wettest * salt * (1.0 + 1e-9)
                || salt * MOL_WATER_PER_KG > MELT_MOLALITY_CEILING * free_water)
    })
}

/// Heat released by carrying out the conversions, J, by Hess's law over what
/// they change.
pub(super) fn hydration_heat_j(
    vessel: &Vessel,
    forms: &[CrystalForm],
    steps: &[(usize, usize, f64)],
) -> f64 {
    let mut after = vessel.clone();
    swap_forms(&mut after, forms, steps, 1.0);
    enthalpy_j(vessel) - enthalpy_j(&after)
}

/// Formation enthalpy of the contents, J. A species without one is not part of
/// a conversion (`hydrating_salts`, `Solute::of`) and cancels out.
pub(super) fn enthalpy_j(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter_map(|p| {
            Some(p.moles.0 * 1000.0 * crate::formation::enthalpy_kj(&p.species.0, p.phase)?)
        })
        .sum()
}

/// The dissolved salt as one more form of it. Never the stable one: the rule
/// asks only where no solution is left.
pub(super) const DISSOLVED: CrystalForm = CrystalForm {
    key: "",
    waters: 0.0,
    limit_k: f64::NEG_INFINITY,
    melts: false,
    dries: None,
};

/// The ions a salt leaves in water, read from what is dissolved.
pub(crate) struct Solute {
    /// Formula units of the salt the solution holds.
    pub(crate) units: f64,
    /// Ion and its count per formula unit; empty for clean water.
    pub(crate) ions: Vec<(SpeciesId, f64)>,
}

impl Solute {
    /// Another solute may be there up to this share of the salt, counted by
    /// element, so that the hydrogencarbonate and hydroxide of a carbonate
    /// solution are its own (some carbon dioxide from the air is not). More of
    /// it lowers the water activity, and the crystals no longer take all the
    /// water.
    const FOREIGN: f64 = 0.02;

    /// `None` when the solution is not one of this salt. `solid` is what is not
    /// dissolved yet: a trace of sand or chalk in the water beside grams of dry
    /// salt is no other solution.
    pub(crate) fn of(vessel: &Vessel, salt: &str, solid: f64) -> Option<Self> {
        Self::of_formula(vessel, crate::species::lookup_key(salt)?.formula, solid)
    }

    /// [`Self::of`] for a dry salt given by its formula, which need not be on
    /// the shelf.
    pub(crate) fn of_formula(vessel: &Vessel, salt: &str, solid: f64) -> Option<Self> {
        let formula =
            |key: &str| crate::stoich::parse_formula(crate::species::lookup_key(key)?.formula).ok();
        let dissolved: Vec<_> = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
            .collect();
        let clean = Self {
            units: 0.0,
            ions: Vec::new(),
        };
        if dissolved.is_empty() {
            return Some(clean);
        }
        let salt = crate::stoich::parse_formula(salt).ok()?.counts;
        let mut held: BTreeMap<String, f64> = BTreeMap::new();
        for portion in &dissolved {
            for (element, n) in formula(&portion.species.0)
                .map(|f| f.counts)
                .unwrap_or_default()
            {
                if !matches!(element.as_str(), "H" | "O") {
                    *held.entry(element).or_default() += n * portion.moles.0;
                }
            }
        }
        let in_salt = |element: &str| salt.get(element).copied().unwrap_or(0.0);
        let whole = salt
            .iter()
            .filter(|(e, _)| !matches!(e.as_str(), "H" | "O"))
            .map(|(e, n)| held.get(e).copied().unwrap_or(0.0) / n)
            .fold(f64::INFINITY, f64::min);
        let foreign: f64 = held.iter().map(|(e, n)| n - whole * in_salt(e)).sum();
        if foreign > Self::FOREIGN * whole {
            // Little of anything dissolved: the water is as good as clean, and
            // what it holds stays as it is.
            return (foreign + whole <= Self::FOREIGN * solid).then_some(clean);
        }
        let priced = |p: &&&crate::vessel::Portion| {
            crate::formation::enthalpy_kj(&p.species.0, Phase::Aqueous).is_some()
        };
        for cation in dissolved.iter().filter(priced) {
            let plus = formula(&cation.species.0)?;
            for anion in dissolved.iter().filter(priced) {
                let minus = formula(&anion.species.0)?;
                let Some((cations, anions)) = Self::makes(&salt, &plus, &minus) else {
                    continue;
                };
                let units = (cation.moles.0 / cations).min(anion.moles.0 / anions);
                // What is left whole of an anion that water has split, as it
                // does sulfide, is not what the salt is dissolved as.
                if units < 0.5 * whole {
                    continue;
                }
                return Some(Self {
                    units,
                    ions: vec![
                        (cation.species.clone(), cations),
                        (anion.species.clone(), anions),
                    ],
                });
            }
        }
        None
    }

    /// How many of a cation and of an anion make a formula unit of this salt.
    fn makes(
        salt: &BTreeMap<String, f64>,
        plus: &crate::stoich::Formula,
        minus: &crate::stoich::Formula,
    ) -> Option<(f64, f64)> {
        if plus.charge <= 0.0 || minus.charge >= 0.0 {
            return None;
        }
        // Neutral, so one count fixes the other; the metal gives it.
        let cations = plus
            .counts
            .iter()
            .find_map(|(e, n)| salt.get(e).map(|there| there / n))?;
        let anions = -cations * plus.charge / minus.charge;
        let mut made: BTreeMap<String, f64> = BTreeMap::new();
        for (ion, count) in [(plus, cations), (minus, anions)] {
            for (element, n) in &ion.counts {
                *made.entry(element.clone()).or_default() += n * count;
            }
        }
        let same = made.len() == salt.len()
            && made
                .iter()
                .all(|(e, n)| salt.get(e).is_some_and(|m| (n - m).abs() < 1e-9));
        same.then_some((cations, anions))
    }

    /// The ions a formula unit of a dry salt comes apart into, of those whose
    /// formation is tabulated.
    pub(crate) fn dissociated(salt: &str) -> Option<Vec<(SpeciesId, f64)>> {
        let salt = crate::stoich::parse_formula(salt).ok()?.counts;
        let ions: Vec<_> = crate::formation::FORMATION_ENTHALPIES
            .iter()
            .filter(|row| row.phase == Phase::Aqueous)
            .filter_map(|row| {
                let formula = crate::species::lookup_key(row.species)?.formula;
                let formula = crate::stoich::parse_formula(formula).ok()?;
                (formula.charge != 0.0).then_some((row.species, formula))
            })
            .collect();
        ions.iter().find_map(|(cation, plus)| {
            ions.iter().find_map(|(anion, minus)| {
                let (cations, anions) = Self::makes(&salt, plus, minus)?;
                Some(vec![
                    (SpeciesId::new(cation), cations),
                    (SpeciesId::new(anion), anions),
                ])
            })
        })
    }
}
