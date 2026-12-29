//! EXP-33: the phase routes that are not the solvent's.
//!
//! `states.rs` is the solvent's story — water freezing and boiling, with the
//! thresholds moved by whatever is dissolved in it. This module is the other
//! ways matter changes state on this bench, and none of them is water's:
//!
//! * **The cryogen route.** Liquid nitrogen boils at 77 K, and what it takes
//!   from the beaker around it while doing so is the whole point of pouring
//!   it: ethanol at room temperature ends up a solid block. Freezing,
//!   melting, boiling and condensing for the substances that carry an
//!   enthalpy for it, with the freezing and the boiling COUPLED — heat
//!   released at a cryogen's boiling point does not raise a temperature, it
//!   boils more cryogen.
//!
//! * **Sublimation.** Ammonium chloride does not melt on a hot plate; it goes
//!   straight to vapour at 338 °C and comes back as a white crust on anything
//!   cool. That is a *separation*: heat a mixture of ammonium chloride and
//!   common salt, and one of them leaves.
//! * **Hydrate bookkeeping.** Blue copper sulfate is not copper sulfate; it is
//!   copper sulfate plus five waters, and the crucible proves it — heat it,
//!   weigh it, and the missing mass is exactly the water. Put a drop back and
//!   the blue returns.
//!
//! All three are curated thresholds rather than computed equilibria, and all
//! three say so. What is *not* curated is the arithmetic: the water driven off a
//! hydrate is counted in moles and reappears as mass on the balance, so the
//! classic mass-before / mass-after lesson closes to the digit rather than to
//! a rounding.
//!
//! ## What this module does not model
//!
//! * **Intermediate hydrates.** Copper sulfate pentahydrate really loses its
//!   waters stepwise (TGA: two near 63 °C, two near 109 °C, the last near
//!   200 °C) through a trihydrate and a monohydrate. Neither intermediate is
//!   in the registry, so this bench does the transition in ONE step at the
//!   final-water temperature and says so. A partially dehydrated hydrate is a
//!   real substance and this bench does not have it.
//! * **Dissociative sublimation.** Ammonium chloride vapour is really ammonia
//!   and hydrogen chloride, which recombine on the cold surface. The bench
//!   moves the intact formula unit, which is what the recovered crust weighs
//!   and what the demonstration shows, but the vapour is not NH₄Cl molecules.
//! * **Rates.** Both routes complete within the step that crosses the
//!   threshold. A real sublimation takes time and a real crucible takes
//!   minutes at temperature; no kinetics is claimed.
//! * **Water activity.** Whether an anhydrous salt takes water back as a
//!   hydrate or simply dissolves is, in truth, a question about water
//!   activity. Only one case needs no activity: with no more water than the
//!   crystals can hold, no solution is left at equilibrium
//!   (`hydrating_salts`). Everything wetter belongs to the aqueous engine.

use std::collections::BTreeMap;

use crate::ops::Event;
use crate::solve::{Equilibrator, SolveError};
use crate::species::{Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

/// Amounts below this are not chemistry, they are float dust.
const TRACE: f64 = 1e-12;

/// How close to its limit a crystal counts as no longer stable, K.
const LIMIT_TOLERANCE_K: f64 = 1e-6;

/// The normal boiling point of water, K, and its heat of vaporisation there,
/// J/mol (NIST Chemistry WebBook).
const WATER_BOILS_K: f64 = 373.15;
const STEAM_J_PER_MOL: f64 = 40_660.0;

const MOL_WATER_PER_KG: f64 = 55.508;
/// The melt of a hydrate with few waters is stronger than any activity model
/// here covers (the widest, Pitzer's, reaches some 6 mol/kg; iron(III)
/// chloride hexahydrate makes 9), and its heat is far from that of a dilute
/// solution. Such a crystal is left standing with the
/// notice that its melting is not modelled.
const MELT_MOLALITY_CEILING: f64 = 6.0;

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
fn is_dry_form(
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
fn same_salt(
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
fn is_dry_at_k(key: &str) -> Option<f64> {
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
fn drying_steps(forms: &[CrystalForm]) -> Vec<Option<Drying>> {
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
fn steam_reaches_k(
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
fn drying_work_j(forms: &[CrystalForm], from: &str, to: &str, waters: f64) -> Option<f64> {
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
fn measured_steam_atm(from: &CrystalForm, to: &CrystalForm, t_k: f64) -> Option<f64> {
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
fn estimated_entropy(forms: &[CrystalForm], to: &str, waters: f64) -> f64 {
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
fn drying_j(from: &str, to: &str, waters: f64) -> Option<f64> {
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
fn solid_field(forms: &[CrystalForm], salt: f64, water: f64, now: f64) -> Option<Vec<f64>> {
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
fn next_drier_form(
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
fn hydration_heat_j(vessel: &Vessel, forms: &[CrystalForm], steps: &[(usize, usize, f64)]) -> f64 {
    let mut after = vessel.clone();
    swap_forms(&mut after, forms, steps, 1.0);
    enthalpy_j(vessel) - enthalpy_j(&after)
}

/// Formation enthalpy of the contents, J. A species without one is not part of
/// a conversion (`hydrating_salts`, `Solute::of`) and cancels out.
fn enthalpy_j(vessel: &Vessel) -> f64 {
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
const DISSOLVED: CrystalForm = CrystalForm {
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

/// The solids that leave as vapour without melting first.
pub fn sublimes_at(species: &SpeciesId) -> Option<f64> {
    let data = crate::species::lookup(species)?;
    let t = data.transitions?;
    // A substance with a melting point melts; sublimation at 1 atm is for
    // the ones whose vapour pressure reaches an atmosphere while they are
    // still solid, and the registry records that by having no melting point
    // and a sublimation point instead.
    t.melting_k.is_none().then_some(t.sublimation_k)?
}

/// The latent heat one phase route has to pay for, in kJ/mol, positive
/// meaning "the vessel supplies it".
///
/// This is a curated table for the same reason `combustion::FUELS` is one:
/// the value is a measurement with a source, not something the registry
/// schema has a slot for. `PhaseTransitions` carries five temperatures and
/// no energies, and widening it would touch the build script, the runtime
/// loader, the export crate and their three fidelity tests for a claim
/// that two rows need.
///
/// **The table is deliberately not total, and that is load-bearing.** A
/// substance with no row here sublimes exactly as it did before this
/// tranche: all of it, in the step that crosses the threshold, at no
/// energy cost. Ammonium chloride is such a substance, and its behaviour
/// is unchanged — the crucible separation is a *separation*, and nobody
/// weighed the heat it took. Adding a row is therefore a deliberate act
/// that changes what a vessel does.
#[derive(Debug, Clone, Copy)]
pub struct LatentHeat {
    /// Registry species key of the CONDENSED phase.
    pub species: &'static str,
    /// kJ per mole of the formula unit.
    pub kj_per_mol: f64,
    pub provenance: &'static str,
}

/// Enthalpies of sublimation, keyed by the solid that leaves.
pub const SUBLIMATION_ENTHALPIES: &[LatentHeat] = &[LatentHeat {
    species: "NH4Cl",
    kj_per_mol: 176.0,
    provenance: "NH4Cl(cr) = NH3(g) + HCl(g), which is what its vapour is: formation enthalpies in kJ/mol from the NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), NH4Cl -314.43, NH3 -46.11, HCl -92.307, at 298.15 K. It is not corrected to the 611 K at which the salt sublimes; there it is smaller by a few per cent",
}, LatentHeat {
    species: "dry_ice",
    // 25.23 kJ/mol.
    kj_per_mol: 25.23,
    provenance: "Enthalpy of sublimation of carbon dioxide at its 194.7 K normal sublimation point, 25.2 kJ/mol, as commonly tabulated from NIST/CODATA-class evaluated data. PENDING REVIEW: no positively identified page was opened for this row, so no edition-level provenance is claimed and the value stands as the standard tabulated one. Sanity check a reviewer can run without a book: it is the sum of the tabulated 8.65 kJ/mol enthalpy of fusion at the triple point and about 16.7 kJ/mol of vaporisation there, and it is the number that makes 5 g of dry ice cool 100 g of water by about 6.8 K, which is what a kitchen thermometer reads",
}];

/// The enthalpy of sublimation of a solid, J/mol, or `None` where the
/// bench does not claim one.
pub fn sublimation_enthalpy(species: &str) -> Option<f64> {
    SUBLIMATION_ENTHALPIES
        .iter()
        .find(|row| row.species == species)
        .map(|row| row.kj_per_mol * 1000.0)
}

/// The gas a subliming solid becomes.
///
/// Ammonium chloride's vapour is ammonium chloride: nothing else on the
/// shelf has its formula, so the route moves the same key between phases
/// and the crust that comes back is the salt that left. Dry ice's vapour
/// is *carbon dioxide*, which this registry carries as its own gas
/// species — and calling it "dry ice gas" in a vessel would be a
/// contradiction in terms.
///
/// The pair is derived from the formula rather than tabulated, exactly as
/// `hydrate_pairs` derives its stoichiometry from one: a species that
/// claims to be the solid form of a shipped gas cannot disagree with the
/// gas about what it is made of.
pub fn sublimation_product(solid_key: &str) -> &'static str {
    let Some(solid) = crate::species::lookup(&SpeciesId::new(solid_key)) else {
        return "";
    };
    crate::species::registry()
        .iter()
        .find(|candidate| {
            candidate.standard_phase == Phase::Gas
                && candidate.formula == solid.formula
                && candidate.key != solid.key
        })
        .map_or(solid.key, |gas| gas.key)
}

/// The solid a gas deposits as, with the temperature it happens at:
/// the inverse of [`sublimation_product`], resolved over the registry.
pub fn deposition_partner(gas_key: &str) -> Option<(&'static str, f64)> {
    crate::species::registry().iter().find_map(|candidate| {
        let k = sublimes_at(&SpeciesId::new(candidate.key))?;
        (candidate.standard_phase != Phase::Gas && sublimation_product(candidate.key) == gas_key)
            .then_some((candidate.key, k))
    })
}

/// A condensed species that is a phase of a substance this registry also
/// ships as a gas: `dry_ice` for `CO2`.
///
/// Such a key exists so that a bench can HOLD the condensed phase — you
/// cannot put carbon dioxide gas in a beaker and call it dry ice. It is
/// emphatically not a mineral, and anything that pairs registry solids
/// with database phases by composition must skip it, or a carbonate
/// solution acquires a "mineral" with dry ice's formula and precipitates
/// it at 25 °C. `kerotakis_phreeqc::derived` is the caller that matters.
pub fn is_condensed_gas(key: &str) -> bool {
    let Some(data) = crate::species::lookup(&SpeciesId::new(key)) else {
        return false;
    };
    data.standard_phase != Phase::Gas && sublimation_product(key) != key
}

/// The temperature a condensed gas ARRIVES at when it is poured from its
/// bottle: its own sublimation or boiling point, K. `None` for everything
/// else — a reagent that is stable at room temperature arrives at the
/// room's.
///
/// `add` used to deposit every reagent at 298.15 K, and liquid nitrogen at
/// 298.15 K is a state that cannot exist. The route above discarded that
/// superheat, at the cost stated on `ledger`: it could not tell it from
/// heat a `heat` command had honestly put in. Depositing the cryogen cold
/// in the first place is the fix that cost pointed at — the adiabatic
/// mix on `add` then cools the flask the way pouring really does, and the
/// route finds a vessel already at the cryogen's temperature with nothing
/// impossible to discard.
pub fn arrives_at_k(key: &str) -> Option<f64> {
    if !is_condensed_gas(key) {
        return None;
    }
    sublimes_at(&SpeciesId::new(key)).or_else(|| boils_at(key))
}

/// The phase a pure reagent is in when it leaves its bottle at `t_k`.
///
/// The registry's `standard_phase` is the phase at 25 °C, and `add` used
/// to deposit every reagent in it whatever the bench temperature was: a
/// bottle of hexadecane at 10 °C arrived liquid although it melts at
/// 18 °C, and tert-butanol at 15 °C arrived liquid although it melts at
/// 25.8 °C. A reagent is stocked in the phase its OWN sourced melting point
/// says it is in at the temperature it arrives at.
///
/// The derivation only runs for a condensed reagent whose fusion this
/// bench can pay for in both directions — a [`FUSION_ENTHALPIES`] row, or
/// the solvent, whose ice `solve::StateEquilibrator` owns. Stocking a
/// solid the fusion ledger cannot later melt would trade one wrong phase
/// for a permanently stuck one, so a melting point without a latent heat
/// falls back to `standard_phase`, as does every reagent with no melting
/// point at all; `docs/stocking-phase-coverage-20261109.md` lists which
/// species are in which case. Exactly AT the melting point the standard
/// phase is kept, since either phase may coexist there.
///
/// The boiling point is deliberately not used to stock a vapour: a liquid
/// arriving above its boiling point is deposited liquid and boiled by the
/// vaporising route on the same step, so the latent heat is paid out of
/// the vessel rather than assumed. Gases and aqueous reagents are never
/// rephased here.
pub fn stocked_phase(data: &crate::species::SpeciesData, t_k: f64) -> Phase {
    let standard = data.standard_phase;
    if stocking_basis(data) != StockingBasis::Derived || !t_k.is_finite() {
        return standard;
    }
    let Some(melting) = data.transitions.and_then(|t| t.melting_k) else {
        return standard;
    };
    if t_k < melting {
        Phase::Solid
    } else if t_k > melting {
        Phase::Liquid
    } else {
        standard
    }
}

/// Why [`stocked_phase`] gives what it gives for a species: the row the
/// generated coverage table (`tools/stocking_phase_coverage.py`) prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockingBasis {
    /// Sourced melting point and a fusion owner: the phase is derived.
    Derived,
    /// A melting point is sourced but no latent heat is, so the bench
    /// could not pay to cross it later: `standard_phase` is used.
    MeltingPointWithoutLatentHeat,
    /// No melting point is sourced: `standard_phase` is used.
    NoMeltingPoint,
    /// A gas, an aqueous reagent, or a condensed gas (which arrives at its
    /// own transition point instead): never rephased.
    NotCondensed,
}

impl StockingBasis {
    pub fn key(self) -> &'static str {
        match self {
            Self::Derived => "derived",
            Self::MeltingPointWithoutLatentHeat => "melting_point_without_latent_heat",
            Self::NoMeltingPoint => "no_melting_point",
            Self::NotCondensed => "not_condensed",
        }
    }
}

/// The [`StockingBasis`] of a registry species.
pub fn stocking_basis(data: &crate::species::SpeciesData) -> StockingBasis {
    if !matches!(data.standard_phase, Phase::Solid | Phase::Liquid) || is_condensed_gas(data.key) {
        return StockingBasis::NotCondensed;
    }
    if data.transitions.and_then(|t| t.melting_k).is_none() {
        return StockingBasis::NoMeltingPoint;
    }
    // The solvent's ice belongs to `solve::StateEquilibrator`, which is why
    // water has no row in FUSION_ENTHALPIES and still owns its fusion.
    if fusion_enthalpy(data.key).is_some() || data.key == "water" {
        StockingBasis::Derived
    } else {
        StockingBasis::MeltingPointWithoutLatentHeat
    }
}

/// Refreeze what a flame that has been taken away melted.
///
/// `ignite` over something that does not burn puts the vessel back at the
/// temperature it had before the spark — the flame's heat is undone. But
/// the fusion route ran while the vessel sat at flame temperature, and a
/// pinch of salt held in a Bunsen flame really does melt at its edge. Left
/// alone, that melt survived the revert: NaCl and KCl ended the step as
/// molten pools at 25 °C (an-001/an-002), a state no bench can hold.
///
/// The latent heat the melt was paid with came from the same flame whose
/// heat the revert removes, so the refreeze returns it to the same place
/// and the energy books are unchanged by it: the vessel ends where it
/// started, solid and at its starting temperature, and the step's events
/// say both halves — it melted at the melting point, and it froze again
/// at the melting point as the flame was withdrawn. Only melts announced
/// in `step` are undone, and only where the restored temperature is below
/// the substance's melting point; nothing that was already liquid before
/// the spark is touched.
pub(crate) fn refreeze_flame_melts(vessel: &mut Vessel, step: &[Event]) -> Vec<Event> {
    let melted: Vec<(SpeciesId, f64, f64)> = step
        .iter()
        .filter_map(|event| match event {
            Event::StateChanged {
                vessel: id,
                species,
                from: Phase::Solid,
                to: Phase::Liquid,
                at,
                moles: Some(moles),
                ..
            } if *id == vessel.id => Some((species.clone(), at.0, moles.0)),
            _ => None,
        })
        .collect();
    let mut events = Vec::new();
    for (species, at, moles) in melted {
        let liquid = moles_in_phase(vessel, &species, Phase::Liquid);
        let n = if let Some(melting) = melts_at(&species.0) {
            if vessel.temperature.0 >= melting {
                continue;
            }
            moles.min(liquid)
        } else if let Some(row) = crate::melting_range::range(&species.0)
            .filter(|_| crate::melting_range::fusion_j_per_mol(&species.0).is_some())
        {
            // A range material (po-009 / th-004) refreezes only down to
            // the liquid fraction its range allows at the restored
            // temperature: none of it below the lower bound.
            let total = liquid + moles_in_phase(vessel, &species, Phase::Solid);
            let allowed = total * crate::melting_range::melted_fraction(row, vessel.temperature.0);
            moles.min(liquid - allowed)
        } else {
            continue;
        };
        if n <= TRACE {
            continue;
        }
        withdraw_phase(vessel, &species, Phase::Liquid, n);
        vessel.deposit(species.clone(), Moles(n), Phase::Solid);
        events.push(Event::state_changed(
            vessel.id,
            species,
            Phase::Liquid,
            Phase::Solid,
            crate::units::Kelvin(at),
            0.0,
            Moles(n),
        ));
    }
    events
}

/// Whether `ignite` lights this liquid rather than boiling it: the step is
/// an ignition, the liquid is a fuel, no colder than its autoignition
/// temperature where one is on record, and oxygen is to hand (room air over an
/// open dish, or an O2 portion).
fn burns_on_ignition(vessel: &Vessel, key: &str) -> bool {
    vessel.ignition
        && crate::combustion::is_fuel(key)
        && crate::combustion::gas_autoignition(key)
            .is_none_or(|row| vessel.temperature.0 >= row.autoignition_k)
        && crate::combustion::oxygen_fraction(vessel) > 0.0
}

fn moles_in_phase(vessel: &Vessel, species: &SpeciesId, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| &p.species == species && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

pub(crate) fn withdraw_phase(vessel: &mut Vessel, species: &SpeciesId, phase: Phase, moles: f64) {
    let mut remaining = moles;
    for p in vessel.contents.iter_mut() {
        if &p.species == species && p.phase == phase && remaining > 0.0 {
            let take = p.moles.0.min(remaining);
            p.moles = Moles(p.moles.0 - take);
            remaining -= take;
        }
    }
    vessel.contents.retain(|p| p.moles.0 > 1e-15);
}

/// Release `moles` of a gas: into the headspace if the vessel owns one,
/// otherwise across the boundary. Either way the balance notices.
pub(crate) fn release_gas(
    vessel: &mut Vessel,
    species: SpeciesId,
    moles: Moles,
    events: &mut Vec<Event>,
) {
    let id = vessel.id;
    if vessel.retain_gas(species.clone(), moles) {
        events.push(Event::GasContained {
            vessel: id,
            species,
            moles,
        });
    } else {
        events.push(Event::GasEvolved {
            vessel: id,
            species,
            moles,
        });
    }
}

/// Enthalpies of fusion, keyed by the substance that freezes or melts.
///
/// **Water is deliberately absent and has to stay absent.**
/// `solve::StateEquilibrator` owns the solvent's freezing and boiling,
/// with the colligative shifts `states.rs` computes on top, and two
/// solvers moving the same ice would be a bug rather than a redundancy.
/// This table is for the substances that model was never about.
///
/// ## Why the table is no longer one row
///
/// It used to be one, and the comment beside it said the shortness was the
/// point: a row here is a deliberate act, because [`Ledger`] turns it into
/// a plateau on a thermometer. That has not changed. What changed is the
/// claim the shortness was protecting — that the bench models water's
/// transitions and nobody else's — which PLAN P3s lists as a correctness
/// bug rather than a boundary. A bench that holds a crucible of lead at
/// 700 K and calls it solid is making the same mistake as the one that
/// reported liquid water at −7.95 °C: it is returning the absence of a
/// model as an observation.
///
/// So the route below is now general over the registry's own reviewed
/// melting points, and this table is what decides which of them the bench
/// will actually pay for. Every row is a substance whose melting a learner
/// can reach: the organic liquids a freezing mixture solidifies, the wax-
/// like solid a cooling curve is drawn on, the metals a flame can cast,
/// and the two alkali halides whose molten state is a different substance
/// from their solution.
///
/// ## Where the numbers come from
///
/// The rule is a **preference, not a prohibition**: a primary measurement
/// is better than a compilation, and a compilation is a perfectly good
/// citation where no primary can be had. A measured value is a fact;
/// citing a book is not redistributing it. Twenty-three of these
/// twenty-six rows now name a primary measurement or a public-domain
/// government compilation; three name the CRC Handbook and say so.
///
/// The one source this table refuses is the **NIST Chemistry WebBook /
/// JANAF-online**, which asserts copyright over its compilation under the
/// Standard Reference Data Act — a different kind of objection from
/// preferring a primary. Three rows cited it and no longer do. The
/// sentence "agrees with NIST SRD 69" that thirteen rows carried is gone
/// for a second reason that has nothing to do with licensing: nobody ever
/// checked it, so it was reassurance rather than evidence.
///
/// ## The mistake that is worth keeping
///
/// Seven of the nine inorganic rows cite a public-domain United States
/// Government document that PRINTS the enthalpy of fusion: US Bureau of
/// Mines Bulletin 672 (Pankratz, 1982) for the metals, and NSRDS-NBS 37 —
/// the 1971 JANAF second edition, the escape hatch PLAN.md's audit names —
/// for the two alkali halides. Neither bears a copyright notice. Magnesium
/// and copper cite nothing, because the documents that could source them
/// disagree with the value; their rows say so.
///
/// They briefly cited something else, and the correction is the useful
/// part. On 2026-09-13 all nine were re-sourced by differencing NASA CEA's
/// vendored `thermo.inp`: `H(liquid, Tm) - H(crystal, Tm)`. CEA is
/// Apache-2.0, already on disk, and already this repository's primary
/// thermochemistry source, so it looked like the cheapest possible answer.
/// Six values moved by a fraction of a per cent and the derived numbers
/// landed on round figures — 4812, 7300, 8400, 10700, 28200 J/mol — which
/// read as the derivation recovering the tables the fitters started from.
///
/// Silver moved 11.28 to 11.00 and that was written up as a disagreement
/// between evaluations. It was a mistake. Bulletin 672 prints 2.700
/// kcal/mol, 11.297, and corroborates it from its own enthalpy-increment
/// column; CEA's `Ag(cr)` agrees with Bulletin 672 to 0.2 per cent while
/// its `Ag(L)` sits about 350 J/mol low.
///
/// **A difference of two independently fitted polynomials is not a
/// tabulated transition enthalpy.** Both fits can be excellent over their
/// own intervals and their difference at the shared boundary still carries
/// both residuals, because nothing in the fitting makes them meet at the
/// evaluated ΔH. `thermo.inp` exists to compute thermodynamic functions,
/// not to tabulate phase changes. The tell was there to be read and was
/// read the wrong way round: CEA's silver records cite Cox 1989, the CODATA
/// Key Values, which does not publish enthalpies of fusion at all, so that
/// citation could never have supported an 11.00.
///
/// CEA is still consulted. `kerotakis-cea`'s
/// `latent_heats_are_the_vendored_file` differences it against every row as
/// an INDEPENDENT cross-check — which it now genuinely is, the values
/// coming from elsewhere — inside a three per cent band that catches a
/// transposed digit while leaving room for the residuals. Silver's gap is
/// pinned as a gap rather than tolerated.
///
/// ## The organic rows
///
/// CEA carries no condensed methanol, acetone, propan-2-ol, hexane, ethyl
/// acetate, acetic acid or naphthalene, so nothing on disk reaches them and
/// they were upgraded one at a time. Two public-domain NBS compilations
/// carry some outright — **Circular 500** (Rossini, 1952) and **Circular
/// 461** (the 1947 NBS/GPO edition of API Research Project 44, which is not
/// the copyrighted TRC product of the same name) — and the rest cite the
/// primary calorimetry by DOI. Several of those papers are from 1928–1929
/// and entered the United States public domain on 1 January 2026 under the
/// 95-year term; the publishers' paywalls on them are a business decision,
/// not a rights one.
///
/// **Acetone's boil is the one row that could not be upgraded.** It keeps
/// the handbook citation it always had, and its provenance records what was
/// tried so nobody repeats the search.
///
/// ## Why a row is never deleted for having a weak source
///
/// [`PhaseRoute::vaporising`] and [`PhaseRoute::condensing`] reach this
/// table through a `filter_map` with `?`. A liquid whose boiling point is
/// in the registry but whose latent heat is missing is therefore not
/// refused — it is skipped, and the vessel goes on holding it above its
/// boiling point and calling it liquid. That is the P3s correctness bug
/// quoted higher up this comment: returning the absence of a model as an
/// observation.
///
/// So downgrading a citation and removing a row are very different acts,
/// and only the first is ever the right answer to a provenance concern. An
/// honest shrink would have to take the registry's transition temperature
/// with it, so that `boils_at` returns `None` and the bench has no
/// transition to be silently wrong about — a change to the phase-transition
/// tranche, not to this table.
pub const FUSION_ENTHALPIES: &[LatentHeat] = &[
    LatentHeat {
        species: "benzoic_acid",
        kj_per_mol: 17.3,
        provenance: "Benzoic acid enthalpy of fusion 17.3 kJ/mol. International Critical Tables, vol. V (McGraw-Hill, 1929), Heat of Fusion, p. 133, public domain in the United States, https://archive.org/details/international-critical-tables_1929_5, read on the page image 2026-12-28: 121.8 degC, 141.9 +/- 4 J/g, 17.3 kJ per formula weight.",
    },
    LatentHeat {
        species: "phenol",
        kj_per_mol: 11.4,
        provenance: "Phenol enthalpy of fusion 11.4 kJ/mol. International Critical Tables, vol. V (McGraw-Hill, 1929), Heat of Fusion, p. 133, public domain in the United States, https://archive.org/details/international-critical-tables_1929_5, read on the page image 2026-12-28: 121.5 J/g, 11.4 kJ per formula weight, measured on undercooled phenol at 25.37 degC. Used at the melting point near 41 degC unchanged.",
    },
    LatentHeat {
        species: "menthol",
        kj_per_mol: 12.2,
        provenance: "Menthol enthalpy of fusion 12.2 kJ/mol. International Critical Tables, vol. V (McGraw-Hill, 1929), Heat of Fusion, p. 134, public domain in the United States, https://archive.org/details/international-critical-tables_1929_5, read on the page image 2026-12-28: l-alpha-menthol, 42 degC, 78 +/- 1 J/g, 12.2 kJ per formula weight.",
    },
    LatentHeat {
        species: "naphthol",
        kj_per_mol: 18.8,
        provenance: "2-Naphthol enthalpy of fusion 18.8 kJ/mol. International Critical Tables, vol. V (McGraw-Hill, 1929), Heat of Fusion, p. 134, public domain in the United States, https://archive.org/details/international-critical-tables_1929_5, read on the page image 2026-12-28: beta-naphthol, 120.6 degC, 131 +/- 4 J/g, 18.8 kJ per formula weight.",
    },
    LatentHeat {
        species: "FeO",
        kj_per_mol: 31.34,
        provenance: "Iron(II) oxide enthalpy of fusion 31.34 kJ/mol. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), public domain, https://stacks.cdc.gov/view/cdc/219421, read on the page image 2026-12-28: 1652 K, melting point of Fe0.947O, 7.491 kcal/mol. Taken for FeO as written, per mole of oxygen.",
    },
    LatentHeat {
        species: "Bi2O3",
        kj_per_mol: 16.74,
        provenance: "Bismuth(III) oxide enthalpy of fusion 16.74 kJ/mol. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), public domain, https://stacks.cdc.gov/view/cdc/219421, read on the page image 2026-12-28: 1098 K, melting point of Bi2O3, 4.000 kcal/mol. The change of crystal at 1003 K, 7.540 kcal/mol, is not modelled.",
    },
    LatentHeat {
        species: "formic_acid",
        // 3.03 kcal/mol.
        kj_per_mol: 12.68,
        provenance: "Formic acid enthalpy of fusion 12.68 kJ/mol at its melting point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952, Series II, Table 23-2; retrieved 2026-12-23 from https://archive.org/details/circularofbureau500ross. A United States Government work. It prints 3.03 kcal/mol at 281.46 K, and the entropy it prints beside it (10.8 cal/(deg mol)) agrees. Kerotakis transcribes one factual measurement.",
    },
    LatentHeat {
        species: "Cu2O",
        kj_per_mol: 64.236_585_444_921,
        provenance: "Copper(I) oxide fusion enthalpy derived as H(Cu2O(L),1516.7 K)-H(Cu2O(cr),1516.7 K) from the unchanged vendored NASA CEA thermo.inp coefficients (both records cite King,1973 p60), using R=8.31446261815324 J/(mol.K). The result is 64236.585444921 J/mol; it is a difference of this model's absolute enthalpies, not an independent measurement. The Gibbs difference at the shared endpoint is below 0.001 J/mol. Apache-2.0 NASA source; no extrapolation or temperature-independent latent heat outside the core transition model is claimed.",
    },
    LatentHeat {
        species: "ethanol",
        // 4.93 kJ/mol.
        kj_per_mol: 4.93,
        provenance: "Ethanol enthalpy of fusion 4.93 kJ/mol at its 159.0 K melting point. T. Haida, H. Suga and S. Seki, 'Calorimetric study of the glassy state XII: Plural glass-transition phenomena of ethanol', J. Chem. Thermodyn. 9 (1977) 1133-1148, doi:10.1016/0021-9614(77)90115-X: 4931 J/mol for crystal I to liquid at 159.00 K. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. WHICH CRYSTAL MATTERS HERE. Ethanol is polymorphic and has a glassy state as well as a crystal, so 'the enthalpy of fusion of ethanol' is ambiguous until the phase is named; this is the crystal-I row, which is the one a freezing mixture makes. The older public-domain alternative - Kelley, J. Am. Chem. Soc. 51 (1929) 779, doi:10.1021/ja01378a016, and NBS Circular 500 after it - gives 1.200 kcal/mol at 158.6 K, which is 5.02 and 1.8 per cent higher, and it is not preferred despite being the cleaner licence: it predates the polymorphism being understood. The value is roughly a fifth of water's 6.01 kJ/mol per mole and about a ninth per gram, which is why a small pour of liquid nitrogen can freeze ethanol but would barely dent the same mass of water",
    },
    LatentHeat {
        species: "methanol",
        // 3.17 kJ/mol.
        kj_per_mol: 3.17,
        provenance: "Methanol enthalpy of fusion 3.17 kJ/mol at its 175.26 K melting point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952; retrieved 2026-09-13 from https://archive.org/details/circularofbureau500ross. A United States Government work and not Standard Reference Data - the Standard Reference Data Act notice that governs the NIST WebBook is absent from it - so it carries no copyright and is not on PLAN.md's avoid row. Its own Preface states the scope limit that makes it reach some of these rows and not others: it covers carbon compounds of one and two carbon atoms only. Table 23-2 prints 0.757 kcal/mol at 175.26 K, which is 3167 J/mol at 1 cal = 4.184 J. The primary measurement behind it is K. K. Kelley, J. Am. Chem. Soc. 51 (1929) 180, doi:10.1021/ja01376a022, 757 cal/mol at 175.2 K, which is itself public domain now: works published in 1930 or earlier entered the United States public domain on 1 January 2026 under the 95-year term. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. THE VALUE MOVED, 3.18 to 3.17, which is the handbook's rounding replaced by the source's. NOT CLAIMED HERE: methanol also has a solid-solid transition at 157.4 K worth 0.154 kcal/mol, which Circular 500 carries and this bench does not model. This row is fusion only, and a cooling curve run below 157 K would miss a plateau it does not know about",
    },
    LatentHeat {
        species: "propanone",
        // 5.69 kJ/mol.
        kj_per_mol: 5.69,
        provenance: "Propanone (acetone) enthalpy of fusion 5.69 kJ/mol at its 177.6 K melting point. G. S. Parks and K. K. Kelley, 'Thermal data on organic compounds II', J. Phys. Chem. 32 (1928) 734-737, doi:10.1021/j150287a006: 1360 cal/mol at 177.6 K, which is 5690 J/mol. Published 1928, so in the United States public domain since 1 January 2026 under the 95-year term - the paywall on the publisher's scan is a business decision and not a rights one. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry.",
    },
    LatentHeat {
        species: "isopropanol",
        // 5.37 kJ/mol.
        kj_per_mol: 5.37,
        provenance: "Propan-2-ol enthalpy of fusion 5.37 kJ/mol at its 184.67 K melting point. K. K. Kelley, 'The heat capacities of isopropyl alcohol and acetone from 16 to 298 K', J. Am. Chem. Soc. 51 (1929) 1145-1150, doi:10.1021/ja01379a022: 1284 cal/mol at 184.67 K, which is 5372 J/mol. Published 1929, United States public domain since 1 January 2026. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry.",
    },
    LatentHeat {
        species: "hexane",
        // 13.08 kJ/mol.
        kj_per_mol: 13.08,
        provenance: "Hexane enthalpy of fusion 13.08 kJ/mol at its 177.84 K melting point. D. R. Douslin and H. M. Huffman, 'Low-temperature thermal data on the five isomeric hexanes', J. Am. Chem. Soc. 68 (1946) 1704-1708, doi:10.1021/ja01213a006: 3126 cal/mol at 177.84 K, which is 13079 J/mol. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. INDEPENDENTLY CORROBORATED BY A PUBLIC-DOMAIN DOCUMENT that was read in full: US Atomic Energy Commission report K-550 (1950), doi:10.2172/4430842, gives 3127 +/- 2 cal/mol at 177.844 K. NOT NBS CIRCULAR 461 FOR THIS ROW, although that document is public domain and is cited for hexane's boil below. Its Table 2z prints 3.114 kcal/mol, which is the superseded 1931 Huffman/Parks/Barmore determination: the table is dated 1945, a year before Douslin and Huffman measured it again. Preferring the open document there would have shipped a known-superseded number for the sake of a licence",
    },
    LatentHeat {
        species: "ethyl_acetate",
        // 10.48 kJ/mol.
        kj_per_mol: 10.48,
        provenance: "Ethyl acetate enthalpy of fusion 10.48 kJ/mol at its 189.3 K melting point. G. S. Parks, H. M. Huffman and S. B. Thomas... in the series's usual form, Parks, Huffman and Barmore, 'Thermal data on organic compounds XI', J. Am. Chem. Soc. 55 (1933) 2733-2740, doi:10.1021/ja01334a016: 2505.0 cal/mol at 189.3 K, which is 10481 J/mol. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. A DISCREPANCY A REVIEWER SHOULD SETTLE, recorded here rather than quietly fixed: the registry carries this species' melting point as 189.55 K, and both this calorimetry and the tabulated triple point put it at 189.3. A quarter of a kelvin does not matter to the latent heat but it is the temperature the bench freezes at, and the two numbers should not disagree",
    },
    LatentHeat {
        species: "CH3COOH",
        // 11.72 kJ/mol.
        kj_per_mol: 11.72,
        provenance: "Acetic acid enthalpy of fusion 11.72 kJ/mol at its 289.77 K melting point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952; retrieved 2026-09-13 from https://archive.org/details/circularofbureau500ross. A United States Government work and not Standard Reference Data - the Standard Reference Data Act notice that governs the NIST WebBook is absent from it - so it carries no copyright and is not on PLAN.md's avoid row. Its own Preface states the scope limit that makes it reach some of these rows and not others: it covers carbon compounds of one and two carbon atoms only. It prints 2.80 kcal/mol at 289.77 K, which is 11715 J/mol. Acetic acid is a two-carbon compound, so it falls inside Circular 500's stated scope. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. THE VALUE MOVED, 11.73 to 11.72, which is the handbook's third figure replaced by the source's. This is the row that makes 'glacial' mean something: pure acetic acid at 16.6 degrees Celsius is a solid, and a cold laboratory really does freeze the bottle. It says nothing about vinegar, which is acetic acid dissolved in water and freezes on the solvent's depressed point instead",
    },
    LatentHeat {
        species: "naphthalene",
        // 18.98 kJ/mol.
        kj_per_mol: 18.98,
        provenance: "Naphthalene enthalpy of fusion 18.98 kJ/mol at its 353.40 K melting point. J. P. McCullough, H. L. Finke, J. F. Messerly, S. S. Todd, T. C. Kincheloe and G. Waddington, 'The low-temperature thermodynamic properties of naphthalene...', J. Phys. Chem. 61 (1957) 1105-1116, doi:10.1021/j150554a016: 18.98 kJ/mol at 353.40 K. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. INDEPENDENTLY CORROBORATED BY A PUBLIC-DOMAIN DOCUMENT read in full: NIPER-678 (1993), doi:10.2172/10181459, reports its own measurement of 18.99 kJ/mol at 353.40 K. THE VALUE MOVED, 19.01 to 18.98, and the reason to distrust where 19.01 came from is worth writing down: the NIST WebBook's row for this very paper prints 18.226 kJ/mol, which is a 4536-to-4356 digit transposition and sits 4.2 per cent below every determination since 1926 - and its companion entropy of fusion is derived from the same bad number, so the page corroborates itself. A source that can agree with itself while being wrong is a source this bench should not be reading. Naphthalene is the substance school cooling-curve experiments are actually run on, because the plateau sits in a water bath's reach. No enthalpy of vaporisation is claimed for it here: its 491 K boiling point is outside what that experiment goes near, and a row would install a boil this tranche has not checked",
    },
    LatentHeat {
        species: "hexadecane",
        // 53.36 kJ/mol.
        kj_per_mol: 53.36,
        provenance: "n-Hexadecane enthalpy of fusion 53.36 kJ/mol at its 291.3 K melting point. H. L. Finke, M. E. Gross, G. Waddington and H. M. Huffman, 'Low-temperature thermal data for the nine normal paraffin hydrocarbons from octane to hexadecane', J. Am. Chem. Soc. 76 (1954) 333-341, doi:10.1021/ja01631a005: about 12.75 kcal/mol at the triple point. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. VERIFICATION IS INCOMPLETE AND THE ROW SAYS SO: the publication is the primary adiabatic calorimetry and its DOI resolves, but the figure was transcribed from the reviewer's reading of that work rather than checked against a scan of the table, so it is PENDING REVIEW in the same lane as propan-2-ol's boil. CORROBORATED 2026-11-11 (polymer/wax latent-heat lane): the NIST Chemistry WebBook (SRD 69) enthalpy-of-fusion single fact for n-hexadecane lists 53.359 kJ/mol at 291.34 K from this same Finke et al. (1954) paper, i.e. 235.6 J/g at M = 226.44 g/mol, which this row's 53.36 kJ/mol matches; the WebBook figure was quoted by the round-3 data-gap sourcing note, the paper's own table remains unread. The CRC Handbook of Chemistry and Physics, 'Enthalpy of Fusion' table, carries the same order of value and is the commercial fallback. This row exists so a bottle of cetane stocked below 18 degrees Celsius can be a solid that a warming step pays to melt (stocking-phase lane, 2026-11-09); without it the registry's melting point was a number the bench could read but never act on",
    },
    LatentHeat {
        species: "tert_butanol",
        // 6.70 kJ/mol.
        kj_per_mol: 6.70,
        provenance: "2-Methylpropan-2-ol (tert-butanol) enthalpy of fusion 6.70 kJ/mol at its 298.97 K melting point. F. L. Oetting, 'The heat capacity and entropy of 2-methyl-2-propanol from 15 to 330 K', J. Phys. Chem. 67 (1963) 2757-2761, doi:10.1021/j100806a061: 1602 cal/mol for the stable crystal to liquid. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. VERIFICATION IS INCOMPLETE AND THE ROW SAYS SO: primary calorimetry, DOI resolves, value not yet checked against a scan of the paper - PENDING REVIEW. tert-Butanol has solid-solid transitions below its melting point that this row does not claim. The registry's 298.96 K melting point and this 298.97 agree to a hundredth of a kelvin. This is the alcohol whose bottle is a solid on a cool morning and a liquid on a warm one, which is the whole of th-003's question (stocking-phase lane, 2026-11-09)",
    },
    LatentHeat {
        species: "Pb",
        // 4.80 kJ/mol.
        kj_per_mol: 4.80,
        provenance: "Lead enthalpy of fusion 4.80 kJ/mol at its 600.65 K melting point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-09-13 from https://stacks.cdc.gov/view/cdc/219421. A United States Government work: the document bears no copyright notice anywhere in its 518 pages, and CDC Stacks, which holds the legacy Bureau of Mines collection, records its rights as Public Domain. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672's Pb(c,l) table prints \"600.65 K, melting point of Pb; delta-H = 1.147 kcal/mol\", which is 4799 J/mol at 1 cal = 4.184 J.",
    },
    LatentHeat {
        species: "Sn",
        kj_per_mol: 7.03,
        provenance: "Tin enthalpy of fusion 7.03 kJ/mol. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982); retrieved 2026-12-23 from https://stacks.cdc.gov/view/cdc/219421. A United States Government work, recorded there as Public Domain. Its Sn(g) and SnO(c) tables both print \"505.12 K, melting point of Sn; delta-H = 1.680 kcal/mol\", which is 7029 J/mol.",
    },
    LatentHeat {
        species: "Zn",
        // 7.32 kJ/mol.
        kj_per_mol: 7.32,
        provenance: "Zinc enthalpy of fusion 7.32 kJ/mol at its 692.73 K melting point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-09-13 from https://stacks.cdc.gov/view/cdc/219421. A United States Government work: the document bears no copyright notice anywhere in its 518 pages, and CDC Stacks, which holds the legacy Bureau of Mines collection, records its rights as Public Domain. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672's Zn(c,l,g) table prints \"692.73 K, melting point of Zn; delta-H = 1.750 kcal/mol\" = 7322 J/mol, and the same table's enthalpy-increment column corroborates it internally: H-H(298) is 2.580 kcal/mol for the crystal and 4.330 for the liquid at that temperature, and the difference is the 1.750 printed above it.",
    },
    LatentHeat {
        species: "Mg",
        // 8.48 kJ/mol.
        kj_per_mol: 8.48,
        provenance: "Magnesium enthalpy of fusion 8.48 kJ/mol at its 923.15 K melting point. CRC Handbook of Chemistry and Physics, 97th ed., \"Enthalpy of Fusion\" and \"Enthalpy of Vaporization\" tables - a COMMERCIAL COMPILATION, which this project cites happily but ranks below a primary measurement. PENDING REVIEW: no positively identified copy was opened for this row, so no edition-level page provenance is claimed. THIS ROW IS WHERE THREE EVALUATIONS DISAGREE, which is why no primary source is cited even though several documents carry a number. US Bureau of Mines Bulletin 672 prints 2.139 kcal/mol at 922 K, which is 8.95 and five and a half per cent above this; differencing NASA CEA's Mg(L) against its Mg(cr) gives 8.40. Bulletin 672 would be the better-licensed citation and is NOT taken, because it rests on Hultgren 1973 and is here the OLDER evaluation rather than the better one - citing it would buy provenance with accuracy. The handbook's 8.48 is the modern consensus, and upgrading this row means finding the modern evaluation's own primary, not swapping compilations.",
    },
    LatentHeat {
        species: "Al",
        // 10.80 kJ/mol.
        kj_per_mol: 10.80,
        provenance: "Aluminium enthalpy of fusion 10.80 kJ/mol at its 933.61 K melting point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-09-13 from https://stacks.cdc.gov/view/cdc/219421. A United States Government work: the document bears no copyright notice anywhere in its 518 pages, and CDC Stacks, which holds the legacy Bureau of Mines collection, records its rights as Public Domain. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672 prints 2.580 kcal/mol at 933.61 K, which is 10795 J/mol.",
    },
    LatentHeat {
        species: "Ag",
        // 11.30 kJ/mol.
        kj_per_mol: 11.30,
        provenance: "Silver enthalpy of fusion 11.30 kJ/mol at its 1235.08 K melting point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-09-13 from https://stacks.cdc.gov/view/cdc/219421. A United States Government work: the document bears no copyright notice anywhere in its 518 pages, and CDC Stacks, which holds the legacy Bureau of Mines collection, records its rights as Public Domain. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672 p. 32, Ag(c,l), prints \"1235.08 K, melting point of Ag; delta-H = 2.700 kcal/mol\" = 11297 J/mol, and the table's own enthalpy increments corroborate it: H-H(298) is 6.315 kcal/mol for the crystal and 9.015 for the liquid at 1235.08 K, differing by exactly the 2.700 printed. Its data are from Hultgren's Selected Values of the Thermodynamic Properties of the Elements, corrected to IPTS-68. THIS ROW IS A CORRECTION. It shipped at 11.28 with a handbook citation, was moved to 11.00 on 2026-09-13 by differencing NASA CEA's Ag(L) and Ag(cr) polynomials, and is moved back here. The CEA number was wrong and the way it was wrong is the lesson: CEA's Ag(cr) record agrees with Bulletin 672 to 0.2 per cent, but its Ag(L) record sits about 350 J/mol low, so the DIFFERENCE carries both fits' residuals even where each fit is good. CEA's Ag records cite Cox 1989, the CODATA Key Values, which does not publish enthalpies of fusion at all - so that citation could never have been the provenance of an 11.00, and the 2.7 per cent was a fitting artefact rather than a rival evaluation.",
    },
    LatentHeat {
        species: "Cu",
        // 13.26 kJ/mol.
        kj_per_mol: 13.26,
        provenance: "Copper enthalpy of fusion 13.26 kJ/mol at its 1357.77 K melting point. CRC Handbook of Chemistry and Physics, 97th ed., \"Enthalpy of Fusion\" and \"Enthalpy of Vaporization\" tables - a COMMERCIAL COMPILATION, which this project cites happily but ranks below a primary measurement. PENDING REVIEW: no positively identified copy was opened for this row, so no edition-level page provenance is claimed. Three evaluations again, as for magnesium above: Bureau of Mines Bulletin 672 prints 3.120 kcal/mol at 1357.6 K, which is 13.05, and NASA CEA's difference gives 13.14. Bulletin 672 is the oldest of the three. The handbook's 13.26 is the modern consensus and stays until someone finds the primary behind it.",
    },
    LatentHeat {
        species: "Fe",
        // 13.81 kJ/mol.
        kj_per_mol: 13.81,
        provenance: "Iron enthalpy of fusion 13.81 kJ/mol at its 1811 K melting point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-09-13 from https://stacks.cdc.gov/view/cdc/219421. A United States Government work: the document bears no copyright notice anywhere in its 518 pages, and CDC Stacks, which holds the legacy Bureau of Mines collection, records its rights as Public Domain. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672 prints 3.300 kcal/mol at 1811 K = 13807 J/mol. Iron melts out of delta-iron, not the alpha the bench starts from. A laboratory Bunsen tops out at 1773.15 K (crate::apparatus::BUNSEN_CEILING_K), forty kelvin short of this, so the bench melts lead, zinc, aluminium, silver and copper over a flame and declines to melt iron. That is not a gap in the table; it is the reason a blacksmith needs a forge.",
    },
    LatentHeat {
        species: "NaCl",
        // 28.16 kJ/mol.
        kj_per_mol: 28.16,
        provenance: "Sodium chloride enthalpy of fusion 28.16 kJ/mol at its 1073.8 K melting point. JANAF Thermochemical Tables, second edition, D. R. Stull and H. Prophet, NSRDS-NBS 37, National Bureau of Standards, June 1971, doi:10.6028/NBS.NSRDS.37; retrieved 2026-09-13 from https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds37.pdf. PLAN.md's provenance audit names this edition as the public-domain escape hatch from the NIST SRD row, and the document itself bears no copyright notice - its copyright page carries nothing but a Library of Congress card number. This is emphatically NOT the 1985 third or 1998 fourth edition, whose copyright is secured under 15 U.S.C. 290e and assigned to the American Institute of Physics and the American Chemical Society. The ClNa table, Sodium Chloride (NaCl) (Crystal), prints T(m) = 1073.8 +/- 1.0 K and delta-H(m) = 6.73 +/- 0.04 kcal/mol, which is 28158 J/mol. Its own note records the competing measurement rather than hiding it: Dworkin and Bredig, J. Phys. Chem. 64, 269 (1960), reported 1073 K and 6.69 +/- 0.06 kcal/mol. Molten salt, not brine: this is the state a Downs cell electrolyses, and it is a different substance from the solution every other salt row on this bench is about.",
    },
    LatentHeat {
        species: "KCl",
        // 26.28 kJ/mol.
        kj_per_mol: 26.28,
        provenance: "Potassium chloride enthalpy of fusion 26.28 kJ/mol at its 1044 K melting point. JANAF Thermochemical Tables, second edition, D. R. Stull and H. Prophet, NSRDS-NBS 37, National Bureau of Standards, June 1971, doi:10.6028/NBS.NSRDS.37; retrieved 2026-09-13 from https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds37.pdf. PLAN.md's provenance audit names this edition as the public-domain escape hatch from the NIST SRD row, and the document itself bears no copyright notice - its copyright page carries nothing but a Library of Congress card number. This is emphatically NOT the 1985 third or 1998 fourth edition, whose copyright is secured under 15 U.S.C. 290e and assigned to the American Institute of Physics and the American Chemical Society. The ClK table, Potassium Chloride (KCl) (Crystal), prints T(m) = 1044 K and delta-H(m) = 6.282 kcal/mol, which is 26284 J/mol. Its note records alternatives of 6.34, 6.4 and 6.5 kcal/mol from other workers, so the spread on this row is about three per cent and the fourth figure here is the table's, not a measurement's.",
    },
    LatentHeat {
        species: "NaOH",
        // 6.36 kJ/mol.
        kj_per_mol: 6.36,
        provenance: "Sodium hydroxide enthalpy of fusion 6.36 kJ/mol at its 592.25 K melting point. JANAF Thermochemical Tables, second edition, D. R. Stull and H. Prophet, NSRDS-NBS 37, National Bureau of Standards, June 1971, doi:10.6028/NBS.NSRDS.37; retrieved 2026-11-24 from https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds37.pdf. The same public-domain edition the NaCl and KCl rows cite (NOT the copyrighted 1985 third or 1998 fourth edition); the value was read off the scanned table header, not the OCR text layer, which is unusable for the rotated table pages. The HNaO table, Sodium Hydroxide (NaOH) (Crystal), PDF page 829, prints T(m) = 592.25 K and delta-H(m) = 1.519 kcal/mol, which is 6356 J/mol; its text credits the adopted heat and temperature of melting to Douglas and Dever and notes Popov and Ginzburg's 1.629 kcal/mol at 595.16 K. STATED OMISSION: the same header prints a crystal-crystal transition at T(t) = 565.95 K with delta-H(t) = 1.519 kcal/mol, as large as the fusion itself; this bench has one solid NaOH and does not pay that transition, so heating NaOH through 566-593 K is under-charged by about 6.4 kJ/mol. The registry's melting point is 593 K and the fusion is paid there",
    },
    LatentHeat {
        species: "Na2B4O7",
        // 81.17 kJ/mol.
        kj_per_mol: 81.17,
        provenance: "Anhydrous sodium tetraborate (borax glass) enthalpy of fusion 81.17 kJ/mol at its 1015.6 K melting point. JANAF Thermochemical Tables, second edition, D. R. Stull and H. Prophet, NSRDS-NBS 37, National Bureau of Standards, June 1971, doi:10.6028/NBS.NSRDS.37; retrieved 2026-11-24 from https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds37.pdf. The same public-domain edition the NaCl and KCl rows cite (NOT the copyrighted 1985 third or 1998 fourth edition); the value was read off the scanned table header, not the OCR text layer, which is unusable for the rotated table pages. The B4Na2O7 table, Disodium Tetraborate (Na2B4O7) (Crystal), PDF page 225, prints T(m) = 1015.6 K and delta-H(m) = 19.4 +/- 1.5 kcal/mol, which is 81170 +/- 6300 J/mol. The registry's melting point is 1015 K and the fusion is paid there. The decahydrate is a different substance and is not this row. A melted borax BEAD's colour with a transition-metal salt is chemistry this row does not claim",
    },
    LatentHeat {
        species: "S",
        // 1.728 kJ/mol (per mole of S atoms).
        kj_per_mol: 1.728,
        provenance: "Sulfur enthalpy of fusion 1.728 kJ/mol of S at its 388.36 K melting point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-11-24 from https://stacks.cdc.gov/view/cdc/219421 (cdc_219421_DS1.pdf). A United States Government work with no copyright notice, recorded as Public Domain by CDC Stacks. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672's S(c,l) table prints \"388.36 K, melting point of S; delta-H = 0.413 kcal/mol\" = 1728 J/mol at 1 cal = 4.184 J. TWO STATED SIMPLIFICATIONS: the registry's melting point is 392 K (monoclinic sulfur's commonly quoted 119 degrees Celsius), so this heat is paid there rather than at the table's 388.36 K; and the same table's orthorhombic-to-monoclinic transformation at 368.3 K (0.096 kcal/mol = 402 J/mol) is a solid-solid change this bench does not represent and is not paid. Liquid sulfur's colour and viscosity changes above about 160 degrees Celsius (polymerisation, the table's 432.02 K second-order transformation) are not modelled either. No enthalpy of vaporisation is claimed: the same table boils sulfur at 717.824 K 'to an equilibrium mixture of Sn (n = 1 to 8)', which is not one gas species",
    },
    LatentHeat {
        species: "I2",
        // 15.52 kJ/mol.
        kj_per_mol: 15.52,
        provenance: "Iodine enthalpy of fusion 15.52 kJ/mol at its 386.8 K melting point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-11-24 from https://stacks.cdc.gov/view/cdc/219421 (cdc_219421_DS1.pdf). A United States Government work with no copyright notice, recorded as Public Domain by CDC Stacks. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672's I2(c,l) table prints \"386.8 K, melting point of I2; delta-H = 3.709 kcal/mol\" = 15518 J/mol at 1 cal = 4.184 J; the registry's melting point is the same 386.8 K. Iodine's familiar violet vapour below its melting point is sublimation below the triple point, which this row does not claim: at one atmosphere the bench melts iodine, then boils it",
    },
];

/// Enthalpies of vaporisation at the normal boiling point.
///
/// This table used to hold one row, liquid nitrogen, and refused ethanol
/// on the ground that "giving ethanol a row would silently install a
/// general boiling route through the back door of a cryogen tranche".
/// The route is no longer installed silently or through a back door: PLAN
/// P3s asks for it in as many words, and ethanol standing liquid at 200 °C
/// because nothing would boil it is exactly the dishonesty that item
/// names. The row is given, and the reason is written down here.
///
/// **Only liquids get a row, and that is a constraint rather than an
/// oversight.** [`condensation_partner`] can find a vapour's way back to
/// the flask only for a species the registry carries with
/// `standard_phase == Liquid`, so a boil given to a standard-phase solid —
/// iodine, naphthalene, molten zinc — would be one-way: the vapour could
/// leave a sealed vessel's liquid behind and never come back on cooling.
/// A transition this bench pays for has to run in both directions or the
/// ledger is not a ledger, so those substances melt here and do not boil,
/// and a reader who wants to know why is reading it.
///
/// **No metal boils here either**, for the same reason plus a sharper one:
/// zinc's 1180 K boiling point is inside a Bunsen's reach and zinc fume is
/// a real hazard with a real name, so it is a claim that wants its own
/// tranche and its own safety row rather than a line in this one.
pub const VAPORISATION_ENTHALPIES: &[LatentHeat] = &[
    LatentHeat {
        species: "liquid_nitrogen",
        // 5.58 kJ/mol.
        kj_per_mol: 5.58,
        provenance: "Nitrogen enthalpy of vaporisation 5.58 kJ/mol at its 77.364 K normal boiling point. T. R. Strobridge, The Thermodynamic Properties of Nitrogen from 64 to 300 K between 0.1 and 200 Atmospheres, NBS Technical Note 129, NBS Cryogenic Engineering Laboratory, January 1962, doi:10.6028/NBS.TN.129, Table 2 (Thermodynamic Properties of Nitrogen at Saturation), the 1.000 atm row: delta-H(vap) = 199.260 J/g, which at that document's own stated basis of M = 28.016 g/mol is 5582 J/mol, and 5582 with the modern 28.0134 as well. Retrieved 2026-09-13 from https://nvlpubs.nist.gov/nistpubs/Legacy/TN/nbstechnicalnote129.pdf. NBS Technical Notes are works of United States Government employees, are not Standard Reference Data, and this one carries no copyright notice. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. Corroborated by two further public-domain or age-expired determinations: NACA TN 2969 (Furukawa and McCoskey, NBS, 1953) gives 5592.2 J/mol at 77.395 K, and Giauque and Clayton, J. Am. Chem. Soc. 55 (1933) 4875, doi:10.1021/ja01339a024, gives 1332.9 cal/mol = 5577 J/mol. Four anchors inside half a per cent. THE VALUE MOVED, 5.6 to 5.58: the retired figure cited the NIST Chemistry WebBook SRD 69 and was quoted to two significant figures because that is what the WebBook displayed. NASA CEA was the other candidate and is wrong here for a reason worth keeping: its N2(L) record is an assigned enthalpy with no polynomial, and paired with CEA's IDEAL-gas N2 record it gives 5.68 kJ/mol. TN 129's is a real-gas saturated-vapour enthalpy, so the 1.7 per cent between them IS the vapour's non-ideality at 77 K, and it is the reason no vaporisation row on this bench cites CEA. It is about a fourteenth of water's 40.65 kJ/mol per mole, which is why liquid nitrogen boils away rapidly",
    },
    LatentHeat {
        species: "ethanol",
        // 38.58 kJ/mol.
        kj_per_mol: 38.58,
        provenance: "Ethanol enthalpy of vaporisation 38.58 kJ/mol at its normal boiling point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952; retrieved 2026-09-13 from https://archive.org/details/circularofbureau500ross. A United States Government work and not Standard Reference Data - the Standard Reference Data Act notice that governs the NIST WebBook is absent from it - so it carries no copyright and is not on PLAN.md's avoid row. Its own Preface states the scope limit that makes it reach some of these rows and not others: it covers carbon compounds of one and two carbon atoms only. It prints 9.22 kcal/mol at 78.5 degrees Celsius, which is 38576 J/mol. Ethanol is a two-carbon compound, inside Circular 500's stated scope. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. THE VALUE MOVED, 38.56 to 38.58. The retired figure traces through the NIST WebBook to Majer and Svoboda's 1985 IUPAC compilation, which is a copyrighted book. Against water's 40.65 kJ/mol it is nearly the same per mole and less than half per gram, which is why a spirit burner empties so much faster than a kettle",
    },
    LatentHeat {
        species: "methanol",
        // 35.27 kJ/mol.
        kj_per_mol: 35.27,
        provenance: "Methanol enthalpy of vaporisation 35.27 kJ/mol at its normal boiling point. E. F. Fiock, D. C. Ginnings and W. B. Holton, 'Calorimetric determinations of thermal properties of methyl alcohol, ethyl alcohol and benzene', J. Research NBS 6 (1931) 881-900 (RP312), doi:10.6028/jres.006.054: 1100.7 international joules per gram at 64.7 degrees Celsius, which is 35.27 kJ/mol. The Journal of Research of the NBS is a United States Government publication and is not Standard Reference Data; RP312 carries no copyright notice anywhere. Read in full 2026-09-13. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. NBS Circular 500 independently prints 8.43 kcal/mol at 337.9 K, the same 35.27. THE VALUE MOVED, 35.21 to 35.27. The retired figure was the handbook's, and PubChem's entry for this quantity was checked as a replacement and rejected: it gives 37.34 kJ/mol at 25 degrees Celsius citing 'Haynes, W.M. (ed.). CRC Handbook of Chemistry and Physics. 95th Edition' through HSDB, which would have laundered the handbook rather than replaced it",
    },
    LatentHeat {
        species: "propanone",
        // 29.10 kJ/mol.
        kj_per_mol: 29.10,
        provenance: "Propanone (acetone) enthalpy of vaporisation 29.10 kJ/mol at its normal boiling point. CRC Handbook of Chemistry and Physics, 97th ed., \"Enthalpy of Fusion\" and \"Enthalpy of Vaporization\" tables - a COMMERCIAL COMPILATION, which this project cites happily but ranks below a primary measurement. PENDING REVIEW: no positively identified copy was opened for this row, so no edition-level page provenance is claimed. THIS IS THE ONE ROW IN THE TABLE THAT SEARCHING FAILED TO UPGRADE, and it is worth recording what was tried so nobody repeats it. The primary publication is J. Pennington and K. A. Kobe, J. Am. Chem. Soc. 79 (1957) 300, whose DOI resolves - but the value could not be read, and the pointer to it is itself inconsistent: the NIST WebBook attributes that paper's value to 338 K, about nine kelvin above the boiling point, while quoting a figure identical to the 329 K compilation value, which is thermodynamically impossible. J. H. Mathews, J. Am. Chem. Soc. 48 (1926) 562, doi:10.1021/ja01414a002, measured enthalpies of vaporisation at boiling points and is United States public domain by age, but no copy is reachable online. NBS Circular 500 cannot help: its own Preface limits it to compounds of one and two carbon atoms, and acetone has three. NASA CEA cannot help either - it carries no condensed acetone. An interlibrary scan of either paper is the whole of what stands between this row and a primary citation.",
    },
    LatentHeat {
        species: "isopropanol",
        // 39.85 kJ/mol.
        kj_per_mol: 39.85,
        provenance: "Propan-2-ol enthalpy of vaporisation 39.85 kJ/mol at its normal boiling point. J. L. Hales, J. D. Cox and E. B. Lees, 'Thermodynamic properties of propan-1-ol and propan-2-ol', Trans. Faraday Soc. 59 (1963) 1544-1555, doi:10.1039/TF9635901544. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. VERIFICATION IS INCOMPLETE AND THE ROW SAYS SO. The publication is the right one and its DOI resolves, but the value was read through the NIST WebBook's rendering of it rather than off the paper, so this citation names the work the number came from without yet having been checked against it. That is the same position kerotakis-thermo's ISOPROPANOL_PROVENANCE takes on this substance's Antoine constants, with the same lane: primary literature, pending review. An independent determination agreeing to 0.1 kJ/mol exists if a reviewer wants a second anchor - Berman, Larkam and McKetta, J. Chem. Eng. Data 9 (1964) 218, doi:10.1021/je60021a020",
    },
    LatentHeat {
        species: "hexane",
        // 28.85 kJ/mol.
        kj_per_mol: 28.85,
        provenance: "Hexane enthalpy of vaporisation 28.85 kJ/mol at its 68.742 degrees Celsius boiling point. NBS Circular 461, F. D. Rossini et al., Selected Values of Properties of Hydrocarbons, National Bureau of Standards, 1947; retrieved 2026-09-13 from https://archive.org/details/circularofbureau461ross. This is the edition of American Petroleum Institute Research Project 44 that the NBS issued through the Government Printing Office - masthead 'American Petroleum Institute Research Project 44 / National Bureau of Standards' - and the whole document contains no occurrence of the word copyright. The later Thermodynamics Research Center editions of API RP-44 are a separate and copyrighted product; this is not one of them. Table 2m prints 80.03 cal/g, equivalently 6.896 kcal/mol, at 68.742 degrees Celsius, which is 28853 J/mol - agreeing with the shipped value to one part in ten thousand. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. This is the cleanest row in the table: a public-domain United States Government document that prints the quantity at the temperature the bench uses it at, and no value change at all",
    },
    LatentHeat {
        species: "ethyl_acetate",
        // 31.94 kJ/mol.
        kj_per_mol: 31.94,
        provenance: "Ethyl acetate enthalpy of vaporisation 31.94 kJ/mol at its normal boiling point. J. E. Connett, J. F. Counsell and D. A. Lee, 'Thermodynamic properties of organic oxygen compounds: enthalpy of vaporization of ethyl acetate', J. Chem. Thermodyn. 8 (1976) 1199-1203, doi:10.1016/0021-9614(76)90129-4. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. VERIFICATION IS INCOMPLETE AND THE ROW SAYS SO, in the same way as propan-2-ol above: the publication is right and its DOI resolves, but the value was read through the NIST WebBook's rendering rather than off the paper. A public-domain corroboration was read in full and DISAGREES by two per cent, which is why it is recorded rather than adopted: A. C. Brown, J. Chem. Soc. Trans. 83 (1903) 987, doi:10.1039/CT9038300987, measured 88.37 cal/g at 77.3 degrees Celsius, which is 32.58 kJ/mol. A 1903 determination two per cent above a 1976 one is the expected direction and not a reason to move the value, but a reviewer should know both numbers exist",
    },
    LatentHeat {
        species: "CH3COOH",
        // 24.39 kJ/mol.
        kj_per_mol: 24.39,
        provenance: "Acetic acid enthalpy of vaporisation 24.39 kJ/mol at its 118.2 degrees Celsius boiling point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952; retrieved 2026-09-13 from https://archive.org/details/circularofbureau500ross. A United States Government work and not Standard Reference Data - the Standard Reference Data Act notice that governs the NIST WebBook is absent from it - so it carries no copyright and is not on PLAN.md's avoid row. Its own Preface states the scope limit that makes it reach some of these rows and not others: it covers carbon compounds of one and two carbon atoms only. It prints 5.83 kcal/mol, which is 24392 J/mol. Kerotakis transcribes one factual measurement and redistributes no source text or table, the footing `literature/hartley-campbell-iodine-water` already stands on in the registry. INDEPENDENTLY CONFIRMED by a second document read in full and licensed CC0 by age: A. C. Brown, J. Chem. Soc. Trans. 83 (1903) 987, doi:10.1039/CT9038300987, measured 97.05 cal/g at the boiling point, which is also 24.39 kJ/mol. THE VALUE MOVED, 23.70 to 24.39, and this is the largest correction in the table at 2.9 per cent. The retired 23.70 was not a rounding of anything here: it traces to the CRC Handbook, and PubChem proves the chain rather than breaking it - PubChem's acetic acid record prints '23.70 kJ/mol at 117.9 degrees Celsius' citing 'Haynes, W.M. (ed.). CRC Handbook of Chemistry and Physics. 94th Edition' through HSDB. That is the shipped value, verbatim, with the avoid-row source named. The number still looks too small for a hydrogen-bonded liquid and the reason is chemistry rather than error: acetic acid vapour is largely the cyclic dimer, so half the hydrogen bonds survive the boil and are never paid for. Its Trouton entropy is about 62 J/(mol.K) against a normal 85, which is the tell. WHAT THIS NUMBER IS NOT: it is the enthalpy per mole of monomer to the REAL, largely dimeric vapour. Vaporisation to ideal MONOMER gas is about 51.6 kJ/mol (Konicek and Wadso, Acta Chem. Scand. 24 (1970) 2612, doi:10.3891/acta.chem.scand.24-2612, open access). This bench releases the vapour as monomeric CH3COOH because that is the only acetic acid the registry carries, and the dimer is not modelled - so the energy is right for the boil and the species is not, and any future path that treats the vapour as ideal monomer needs the larger number",
    },
    LatentHeat {
        species: "I2",
        // 41.93 kJ/mol.
        kj_per_mol: 41.93,
        provenance: "Iodine enthalpy of vaporisation 41.93 kJ/mol at its normal boiling point. L. B. Pankratz, Thermodynamic Properties of Elements and Oxides, United States Department of the Interior, Bureau of Mines Bulletin 672 (1982), Superintendent of Documents no. I 28.23:672; retrieved 2026-11-24 from https://stacks.cdc.gov/view/cdc/219421 (cdc_219421_DS1.pdf). A United States Government work with no copyright notice, recorded as Public Domain by CDC Stacks. Kerotakis transcribes one printed phase-change line per row and redistributes no table. Bulletin 672's I2(c,l) table prints \"458.4 K, boiling point of I2; delta-H = 10.021 kcal/mol of I2\" = 41928 J/mol at 1 cal = 4.184 J. The registry's boiling point is 457.2 K, 1.2 K below the table's; the heat is paid at the registry's temperature",
    },
    LatentHeat {
        species: "naphthalene",
        // 43.36 kJ/mol.
        kj_per_mol: 43.36,
        provenance: "Naphthalene enthalpy of vaporisation 43.36 kJ/mol at its 491.15 K normal boiling point. R. D. Chirico, S. E. Knipmeyer, A. Nguyen and W. V. Steele, 'The Thermodynamic Properties to 700 K of Naphthalene and 2,7-Dimethylnaphthalene', NIPER-678, US Department of Energy, August 1993, doi:10.2172/10181459 (retrieved 2026-11-24 from https://www.osti.gov/servlets/purl/10181459), the same public-domain report the fusion row cites. Its Table 9 gives Delta-vap H/(R K) = 5298 +/- 22 at 480 K and 5149 +/- 27 at 500 K from its Wagner fit to its own ebulliometric and inclined-piston vapour pressures; linear interpolation to 491.15 K gives 5214.9, times R = 8.314462 J/(mol K) = 43.36 kJ/mol, uncertainty about +/- 0.2 kJ/mol. The report checks its derived value against the only direct calorimetric determination it found (Barrow and McClellan, 46.38 +/- 0.13 kJ/mol at 400.9 K, against its own 46.35 +/- 0.30). This row lets molten naphthalene boil at its boiling point instead of standing as a liquid at any temperature; sublimation of the solid below its melting point (moth-ball smell, crystals on a cold lid) is not claimed",
    },
    LatentHeat {
        species: "H2SO4",
        // 13.39 kcal/mol = 56.02 kJ/mol.
        kj_per_mol: 56.02,
        provenance: "Sulfuric acid enthalpy of vaporisation 56.02 kJ/mol (13.39 kcal/mol x 4.184) at its 608.6 K thermodynamic boiling point. JANAF Thermochemical Tables, second edition, D. R. Stull and H. Prophet, NSRDS-NBS 37, National Bureau of Standards, June 1971, doi:10.6028/NBS.NSRDS.37; retrieved 2026-11-25 from https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds37.pdf and read from the page image (PDF page 853), the same public-domain second edition the NaCl and KCl fusion rows cite, NOT the copyrighted 1985/1998 editions. The table 'Sulfuric Acid (H2SO4) (Liquid)' prints 'Tb = [608.6] K' and 'Delta-Hv = [13.39] kcal/mol' in brackets: Tb is defined there as the temperature at which the Gibbs energy change of H2SO4(l) = H2SO4(g) reaches zero, and Delta-Hv as the difference of the two tables' enthalpies of formation at Tb - a value derived from the liquid and gas tables, not a calorimetric measurement. WHAT THIS ROW DOES NOT CLAIM: the same table notes (citing Kuchinskii, Zh. Fiz. Khim. 30 (1956) 1207) that the vapour over really boiling acid is 76.6 mol% SO3, 22.6% H2SO4 and 0.8% H2O; this bench boils it as H2SO4 vapour, which conserves every atom and charges the right latent heat per mole of acid but does not show the SO3 fume. Without the row the liquid acid stood at any temperature a burner could reach (C1 E147 read 947 C)",
    },
    LatentHeat {
        species: "Br2",
        // 7.084 kcal/mol = 29.64 kJ/mol.
        kj_per_mol: 29.64,
        provenance: "Bromine enthalpy of vaporisation 29.64 kJ/mol (7.084 kcal/mol x 4.184) at its 332.62 K boiling point. JANAF Thermochemical Tables, second edition, D. R. Stull and H. Prophet, NSRDS-NBS 37, National Bureau of Standards, June 1971, doi:10.6028/NBS.NSRDS.37; retrieved 2026-12-23 from https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds37.pdf and read from the page image (PDF page 325), the same public-domain second edition the NaCl and KCl fusion rows cite, NOT the copyrighted 1985/1998 editions. Without the row liquid bromine stood at any temperature a burner could reach",
    },
    LatentHeat {
        species: "formic_acid",
        // 5.32 kcal/mol.
        kj_per_mol: 22.26,
        provenance: "Formic acid enthalpy of vaporisation 22.26 kJ/mol at its normal boiling point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952, Series II, Table 23-2; retrieved 2026-12-23 from https://archive.org/details/circularofbureau500ross. A United States Government work. It prints 5.32 kcal/mol at 373.7 K, and the entropy it prints beside it (14.24 cal/(deg mol)) agrees. Kerotakis transcribes one factual measurement. As with acetic acid the vapour is largely the cyclic dimer, so this is the heat per mole to the real vapour; to the monomer it would be about twice as much",
    },
    LatentHeat {
        species: "dichloromethane",
        // 6.69 kcal/mol.
        kj_per_mol: 27.99,
        provenance: "Dichloromethane enthalpy of vaporisation 27.99 kJ/mol at its normal boiling point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952, Series II, Table 23-4; retrieved 2026-12-23 from https://archive.org/details/circularofbureau500ross. A United States Government work. It prints 6.69 kcal/mol at 313.0 K, and the entropy it prints beside it (21.4 cal/(deg mol)) agrees. Kerotakis transcribes one factual measurement.",
    },
    LatentHeat {
        species: "chloroform",
        // 7.02 kcal/mol.
        kj_per_mol: 29.37,
        provenance: "Trichloromethane enthalpy of vaporisation 29.37 kJ/mol at its normal boiling point. NBS Circular 500, F. D. Rossini et al., Selected Values of Chemical Thermodynamic Properties, National Bureau of Standards, 1952, Series II, Table 23-4; retrieved 2026-12-23 from https://archive.org/details/circularofbureau500ross. A United States Government work. It prints 7.02 kcal/mol at 334.4 K, and the entropy it prints beside it (20.99 cal/(deg mol)) agrees. Kerotakis transcribes one factual measurement.",
    },
    LatentHeat {
        species: "S",
        // 8.82 kJ per mole of sulfur atoms.
        kj_per_mol: 8.82,
        provenance: "Sulfur enthalpy of vaporisation 8.82 kJ per mole of S at its 718.2 K boiling point, computed from the NASA CEA database (vendor/nasa-cea/thermo.inp, records S(L) and S, S2 to S8): at 718.2 K the eight vapour species stand in equilibrium with the liquid at a total of 0.94 bar, mostly S8, S6 and S7, and their enthalpy over the liquid's, weighted by pressure and divided by the sulfur they carry, is 8.82 kJ/mol. WHAT THIS ROW DOES NOT CLAIM: the bench releases the vapour as S, one atom to the mole, so the heat and the mass are right and the pressure of sulfur vapour in a closed vessel is about six times too high",
    },
];

/// The enthalpy of fusion of a substance, J/mol, or `None` where this
/// bench claims none — which for a solvent means its own model owns it.
pub fn fusion_enthalpy(species: &str) -> Option<f64> {
    FUSION_ENTHALPIES
        .iter()
        .find(|row| row.species == species)
        .map(|row| row.kj_per_mol * 1000.0)
        .or_else(|| crate::melts::fusion_j_per_mol(species))
}

/// The reviewed heat of vaporisation of `species`, J/mol, where there is one.
pub(crate) fn reviewed_vaporisation_enthalpy(species: &str) -> Option<f64> {
    VAPORISATION_ENTHALPIES
        .iter()
        .find(|row| row.species == species)
        .map(|row| row.kj_per_mol * 1000.0)
}

/// The enthalpy of vaporisation of a liquid at its normal boiling point,
/// J/mol, or `None` where this bench does not boil it. A reviewed row comes
/// first; a molecular liquid without one takes the slope of its measured
/// vapour pressures, or Trouton's rule from its boiling point (an estimate,
/// good to about 10 %, that decides how long the boil lasts and not where it
/// stands). Salts and metals have neither and stay unboiled.
pub fn vaporisation_enthalpy(species: &str) -> Option<f64> {
    reviewed_vaporisation_enthalpy(species)
        .or_else(|| crate::dryness::molecular_heat_of_vaporisation_j(species))
}

/// The normal melting point of a substance, K: the registry's, or for a salt
/// it has none for, the one in the table of salt melts.
pub(crate) fn melts_at(key: &str) -> Option<f64> {
    crate::species::lookup(&SpeciesId::new(key))
        .and_then(|data| data.transitions)
        .and_then(|transitions| transitions.melting_k)
        .or_else(|| crate::melts::melting_k(key))
}

/// The normal boiling point of a substance, K: the registry's, or where its
/// measured vapour pressure reaches one atmosphere.
fn boils_at(key: &str) -> Option<f64> {
    crate::dryness::boiling_point_k(key)
}

/// The liquid a vapour condenses back to, with its boiling point: the
/// inverse of the formula pairing [`sublimation_product`] performs, for
/// the boiling route rather than the subliming one.
fn condensation_partner(gas_key: &str) -> Option<(&'static str, f64)> {
    static PARTNERS: std::sync::OnceLock<BTreeMap<&'static str, (&'static str, f64)>> =
        std::sync::OnceLock::new();
    PARTNERS
        .get_or_init(|| {
            let mut partners = BTreeMap::new();
            for candidate in crate::species::registry() {
                // A substance that is solid at room conditions but boils on
                // this bench (iodine, naphthalene) condenses back to its
                // LIQUID first and freezes through its own fusion row; only
                // the gases themselves are excluded (2026-11-24).
                if candidate.standard_phase == Phase::Gas
                    || vaporisation_enthalpy(candidate.key).is_none()
                {
                    continue;
                }
                if let Some(boiling) = boils_at(candidate.key) {
                    partners
                        .entry(sublimation_product(candidate.key))
                        .or_insert((candidate.key, boiling));
                }
            }
            partners
        })
        .get(gas_key)
        .copied()
}

/// Whether a bath holds the vessel at its temperature. It pays for whatever
/// melts or boils and takes what freezing gives back.
fn in_a_bath(vessel: &Vessel) -> bool {
    matches!(
        vessel.thermal_mode,
        crate::vessel::ThermalMode::Thermostatted(_)
    )
}

/// Heat with nothing left to absorb it warms the vessel.
fn spend_pool(vessel: &mut Vessel, pool: &mut f64, events: &mut Vec<Event>) {
    if *pool <= 0.0 {
        return;
    }
    if vessel.heat_capacity() <= 0.0 || in_a_bath(vessel) {
        *pool = 0.0;
        return;
    }
    let from = vessel.temperature;
    // Not `from + pool/Cp`: over a wide rise the heat capacity the vessel
    // ends with is not the one it started with, and the temperature that
    // absorbs this pool is the one where the INTEGRAL matches it.
    let to = crate::units::Kelvin(vessel.temperature_after(*pool));
    *pool = 0.0;
    if (to.0 - from.0).abs() <= 1e-9 {
        return;
    }
    vessel.temperature = to;
    vessel.refresh_pressure();
    events.push(Event::TemperatureChanged {
        vessel: vessel.id,
        from,
        to,
    });
}

/// What a latent-heat transition costs, and what the vessel can spend.
///
/// `budget` is the heat available to the transition, in joules, measured
/// from the transition temperature; `None` means no enthalpy is claimed
/// for this substance and the route stays athermal, exactly as it was
/// before this tranche, or that a bath pays.
struct Ledger {
    moles: f64,
    budget: Option<f64>,
    latent: f64,
    forward: bool,
}

/// ## The superheat a cryogen never had
///
/// `add` gives every portion the room temperature nobody asked it about
/// (`bench.rs` defaults `at` to `Kelvin::STANDARD`), and for a condensed
/// gas that is a state which does not exist: a block of dry ice is at
/// 194.7 K, not at 25 °C. Letting that fiction pay for the cooling would
/// be free energy — 5 g of "dry ice at 25 °C" carries 553 J of sensible
/// heat that no real block has.
///
/// A condensed gas arrives from its bottle at its own transition
/// temperature — `add` deposits it there ([`arrives_at_k`]) and the
/// adiabatic mix on the pour cools the rest of the vessel while nominally
/// warming the cryogen. That nominal warming is the state a real cryogen
/// cannot hold: the heat would have boiled (or sublimed) it. So the forward
/// route spends every joule the vessel shows above the threshold on the
/// latent change, the cryogen's own share included, and the vessel lands
/// at the threshold with the inventory the energy allows. A lone sample
/// with nothing to draw on sits at its own transition point and does not
/// leave, which is what an insulated flask of dry ice really does.
///
/// The one approximation left is stated rather than hidden: between the
/// pour and this route the cryogen's sensible heat is carried at its
/// CONDENSED heat capacity (a solid's for dry ice, a liquid's for
/// nitrogen), where the real substance warms as a gas. For 5 g of dry ice
/// in 100 g of water that over-counts the cooling by about half a kelvin.
///
/// Deposition needs no such correction: a vapour really is at the vessel
/// temperature, and the heat it gives back warms everything present.
fn ledger(
    vessel: &Vessel,
    _condensed: &str,
    latent: Option<f64>,
    inventory: f64,
    now: f64,
    threshold: f64,
    forward: bool,
) -> Ledger {
    let Some(latent) = latent.filter(|_| !in_a_bath(vessel)) else {
        return Ledger {
            moles: inventory,
            budget: None,
            latent: 0.0,
            forward,
        };
    };
    // The whole vessel's heat capacity, the condensed gas's own included.
    // Since `add` deposits a condensed gas at its own transition
    // temperature (`arrives_at_k`), any superheat the vessel shows above
    // that threshold was put there by the rest of the vessel warming the
    // cryogen in the adiabatic mix — heat a real cryogen would have spent
    // boiling — and it is this route's to spend. The earlier form excluded
    // the cryogen's own capacity to discard an arrival superheat that no
    // longer exists; keeping that exclusion here would lose the heat the
    // ethanol gave the nitrogen on the pour.
    // The heat between here and the threshold, integrated: over the span a
    // cryogen or a crucible covers, the area under Cp(T) and the rectangle
    // Cp(now) times the span are different numbers.
    let budget = if forward {
        vessel.energy_between(threshold, now)
    } else {
        vessel.energy_between(now, threshold)
    }
    .max(0.0);
    Ledger {
        moles: (budget / latent).min(inventory),
        budget: Some(budget),
        latent,
        forward,
    }
}

impl Ledger {
    /// Fold heat an exothermic change released in this same pass into an
    /// endothermic one's budget.
    ///
    /// This is what couples freezing to boiling, and without it energy
    /// goes missing. Ethanol dropped into liquid nitrogen freezes, and
    /// the 844 J that releases has to go somewhere — but the vessel is
    /// AT the nitrogen's boiling point, where heat does not raise a
    /// temperature, it boils nitrogen. Letting the freeze warm the flask
    /// to 83 K and then asking the boil-off to spend it would lose most
    /// of it to the superheat correction on [`ledger`], because liquid
    /// nitrogen at 83 K is exactly the impossible state that correction
    /// exists to discard.
    fn draw_on(&mut self, pool: &mut f64, inventory: f64) {
        if let Some(budget) = self.budget.as_mut() {
            *budget += *pool;
            *pool = 0.0;
            self.moles = (*budget / self.latent).min(inventory);
        }
    }
}

/// Spend the ledger and put the vessel at the temperature that leaves.
///
/// One expression covers all three cases the physics has. When the budget
/// is exactly consumed the vessel lands on the transition temperature and
/// stays there — the plateau, with condensed phase still in the flask.
/// When there is heat to spare the remainder warms (or, on deposition,
/// cools) whatever is left, over the heat capacity the vessel has AFTER
/// the move, so matter that left the ledger takes its own sensible heat
/// with it. And when nothing could be afforded at all, the same
/// expression puts the vessel on the transition temperature, which is the
/// correction described on [`ledger`].
fn settle(vessel: &mut Vessel, l: &Ledger, moved: f64, threshold: f64, events: &mut Vec<Event>) {
    let Some(budget) = l.budget else {
        return;
    };
    if vessel.heat_capacity() <= 0.0 {
        return;
    }
    let left = budget - moved * l.latent;
    // Spent from the threshold over the contents the vessel has NOW, and
    // integrated rather than divided: same three cases, one of which is
    // the plateau, where `left` is zero and this lands exactly on the
    // threshold as it always did.
    let to = if l.forward {
        vessel.temperature_after_from(threshold, left)
    } else {
        vessel.temperature_after_from(threshold, -left)
    };
    let to = crate::units::Kelvin(to.max(0.0));
    let from = vessel.temperature;
    if (to.0 - from.0).abs() <= 1e-9 {
        return;
    }
    vessel.temperature = to;
    vessel.refresh_pressure();
    events.push(Event::TemperatureChanged {
        vessel: vessel.id,
        from,
        to,
    });
}

/// Sublimation and hydrate bookkeeping, applied wherever the temperature
/// says they apply.
pub struct PhaseRouteEquilibrator;

impl PhaseRouteEquilibrator {
    /// Freezing, melting, boiling and condensing, for the substances that
    /// carry an enthalpy for it (th-123).
    ///
    /// This is the cryogen route, and it exists because pouring liquid
    /// nitrogen over ethanol is two coupled phase changes running at once:
    /// the nitrogen boils, the vessel falls to 77 K, the ethanol freezes,
    /// and the heat the freezing releases boils *more* nitrogen rather
    /// than warming anything. The pool is what couples them — see
    /// [`Ledger::draw_on`] — and running the exothermic half first in each
    /// pass is what lets the endothermic half spend it in the same pass.
    ///
    /// The sublimation route above deliberately has no pool: only one
    /// substance on this shelf sublimes and nothing exothermic coexists
    /// with it, so there is never anything to couple.
    ///
    /// Honest boundaries this route does NOT model: the Leidenfrost layer
    /// that makes a real pour skitter and slows the heat transfer to a
    /// fraction of what this instantaneous balance assumes; the glass that
    /// cracks when a warm beaker meets a cryogen; the fact that solid
    /// ethanol is a glassy slush before it is a block; and any heat
    /// leaking in from the room, which is the reason a real open dewar
    /// empties itself and this adiabatic one does not.
    fn cryogen(&self, vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
        let mut moved = false;
        // Latent heat an exothermic change has released and nothing has
        // spent yet.
        let mut pool = 0.0;
        // Each change pays its own latent heat here. To the solver that
        // balances the step's reactions, matter that boiled was vapour from
        // the start, and one that froze a solid.
        let before = vessel
            .step_start
            .is_some()
            .then(|| (vessel.contents.clone(), events.len()));
        for _ in 0..4 {
            let a = self.condensing(vessel, events, &mut pool);
            let b = self.vaporising(vessel, events, &mut pool);
            if !a && !b {
                break;
            }
            moved = true;
        }
        if let (true, Some((before, told)), Some(start)) =
            (moved, before, vessel.step_start.as_mut())
        {
            let mut after = vessel.contents.clone();
            after.extend(events[told..].iter().filter_map(|event| match event {
                Event::GasEvolved { species, moles, .. } => Some(crate::vessel::Portion {
                    species: species.clone(),
                    moles: *moles,
                    phase: Phase::Gas,
                }),
                _ => None,
            }));
            start.rebase(&before, &after);
        }
        spend_pool(vessel, &mut pool, events);
        moved
    }

    /// The exothermic half: a liquid below its melting point freezes, a
    /// vapour below its boiling point condenses. Neither raises the
    /// temperature here — the heat goes to the pool, and what nothing
    /// absorbs is spent at the end of the pass.
    ///
    /// Both are limited by how much heat the vessel can still take before
    /// it reaches the transition temperature, which is what stops a freeze
    /// warming the flask back above the melting point and melting the same
    /// substance again on the next pass.
    ///
    /// Its endothermic partner admits a candidate sitting EXACTLY on its
    /// transition temperature, which is why the coupling works at all: a
    /// beaker of boiling nitrogen is at 77.36 K, not above it, and if the
    /// boil-off refused to look at it there the freezing heat would have
    /// nowhere to go but the thermometer.
    fn condensing(&self, vessel: &mut Vessel, events: &mut Vec<Event>, pool: &mut f64) -> bool {
        let mut moved = false;
        let freezing: Vec<(SpeciesId, f64, f64)> = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Liquid && p.moles.0 > TRACE)
            .filter(|p| !crate::melts::melts_with_others(vessel, &p.species.0))
            .filter_map(|p| {
                let melting = melts_at(&p.species.0)?;
                let latent = fusion_enthalpy(&p.species.0)?;
                (vessel.temperature.0 < melting).then(|| (p.species.clone(), melting, latent))
            })
            .collect();
        for (species, melting, latent) in freezing {
            let now = vessel.temperature.0;
            if now >= melting {
                continue;
            }
            let inventory = moles_in_phase(vessel, &species, Phase::Liquid);
            let budget = vessel.energy_between(now, melting).max(0.0);
            // What an earlier round gave back and nothing has spent yet warms
            // the vessel in the end. Without it the same share froze again in
            // each round, and the thermometer rose above the melting point.
            let n = if in_a_bath(vessel) {
                inventory
            } else {
                ((budget - *pool).max(0.0) / latent).min(inventory)
            };
            if n <= TRACE {
                continue;
            }
            withdraw_phase(vessel, &species, Phase::Liquid, n);
            vessel.deposit(species.clone(), Moles(n), Phase::Solid);
            events.push(Event::state_changed(
                vessel.id,
                species,
                Phase::Liquid,
                Phase::Solid,
                crate::units::Kelvin(melting),
                0.0,
                Moles(n),
            ));
            // The deficit above was integrated with the pre-transition
            // phases. Rephasing changes Cp, so the heat that brings the
            // resulting inventory back to the transition is different.
            // Reference both states to the same threshold: otherwise a
            // freeze/condensation invents sensible heat and the next pass
            // melts or boils part of the paid transition back again.
            let after_deficit = vessel.energy_between(now, melting);
            *pool += n * latent + after_deficit - budget;
            moved = true;
        }

        let condensing: Vec<(SpeciesId, &'static str, f64, f64)> = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Gas && p.moles.0 > TRACE)
            .filter_map(|p| {
                let (liquid, boiling) = condensation_partner(&p.species.0)?;
                let latent = vaporisation_enthalpy(liquid)?;
                (vessel.temperature.0 < boiling)
                    .then(|| (p.species.clone(), liquid, boiling, latent))
            })
            .collect();
        for (gas, liquid, boiling, latent) in condensing {
            let now = vessel.temperature.0;
            if now >= boiling {
                continue;
            }
            let inventory = moles_in_phase(vessel, &gas, Phase::Gas);
            let budget = vessel.energy_between(now, boiling).max(0.0);
            let n = if in_a_bath(vessel) {
                inventory
            } else {
                ((budget - *pool).max(0.0) / latent).min(inventory)
            };
            if n <= TRACE {
                continue;
            }
            withdraw_phase(vessel, &gas, Phase::Gas, n);
            vessel.deposit(SpeciesId::new(liquid), Moles(n), Phase::Liquid);
            vessel.refresh_pressure();
            events.push(Event::state_changed(
                vessel.id,
                gas,
                Phase::Gas,
                Phase::Liquid,
                crate::units::Kelvin(boiling),
                0.0,
                Moles(n),
            ));
            let after_deficit = vessel.energy_between(now, boiling);
            *pool += n * latent + after_deficit - budget;
            moved = true;
        }
        moved
    }

    /// The endothermic half: a solid above its melting point melts, a
    /// liquid above its boiling point boils. Both spend the pool first and
    /// the vessel's own sensible heat after, and both take the superheat
    /// correction [`ledger`] describes — a liquid found above its boiling
    /// point is as impossible as a block of dry ice at room temperature.
    fn vaporising(&self, vessel: &mut Vessel, events: &mut Vec<Event>, pool: &mut f64) -> bool {
        let mut moved = false;
        // Nothing in water gets hotter than the water boils.
        let hottest = crate::solve::superheated_open_water_boils_at(vessel);
        let melting: Vec<(SpeciesId, f64, f64)> = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Solid && p.moles.0 > TRACE)
            .filter(|p| !crate::melts::melts_with_others(vessel, &p.species.0))
            .filter_map(|p| {
                let melting = melts_at(&p.species.0)?;
                let latent = fusion_enthalpy(&p.species.0)?;
                let reached = hottest.unwrap_or(vessel.temperature.0);
                (reached >= melting).then(|| (p.species.clone(), melting, latent))
            })
            .collect();
        for (species, point, latent) in melting {
            let now = vessel.temperature.0;
            if now < point {
                continue;
            }
            let inventory = moles_in_phase(vessel, &species, Phase::Solid);
            let mut l = ledger(
                vessel,
                &species.0,
                Some(latent),
                inventory,
                now,
                point,
                true,
            );
            l.draw_on(pool, inventory);
            if l.moles > TRACE {
                withdraw_phase(vessel, &species, Phase::Solid, l.moles);
                vessel.deposit(species.clone(), Moles(l.moles), Phase::Liquid);
                events.push(Event::state_changed(
                    vessel.id,
                    species.clone(),
                    Phase::Solid,
                    Phase::Liquid,
                    crate::units::Kelvin(point),
                    0.0,
                    Moles(l.moles),
                ));
                moved = true;
            }
            settle(vessel, &l, l.moles, point, events);
        }

        // Liquids that share a vessel boil together, each by its part in the
        // vapour; a burning one is left to the flame.
        let burning = vessel
            .contents
            .iter()
            .any(|p| p.phase == Phase::Liquid && burns_on_ignition(vessel, &p.species.0));
        let mixture: Vec<&str> = if !burning && crate::co_boiling::boil_together(vessel) {
            moved |= crate::co_boiling::settle(vessel, pool, events);
            crate::co_boiling::volatiles(vessel)
                .into_iter()
                .map(|liquid| liquid.key)
                .collect()
        } else {
            Vec::new()
        };
        // Down to one, it has a boiling point of its own again.
        let mixture = if mixture.len() > 1 {
            mixture
        } else {
            Vec::new()
        };
        let mut boiling: Vec<(SpeciesId, f64, f64)> = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Liquid && p.moles.0 > TRACE)
            .filter(|p| !mixture.contains(&p.species.0.as_str()))
            .filter_map(|p| {
                let boiling = boils_at(&p.species.0)?;
                let latent = vaporisation_enthalpy(&p.species.0)?;
                (vessel.temperature.0 >= boiling).then(|| (p.species.clone(), boiling, latent))
            })
            // A spark held to a liquid fuel: its vapour burns at the
            // surface, so it is left for the combustion solvers rather than
            // boiled off the dish (`Vessel::ignition`).
            .filter(|(species, ..)| !burns_on_ignition(vessel, &species.0))
            .collect();
        // Lowest boiling point first. A vessel overshooting several
        // boiling points (a heat booked at once, a strong exotherm) passes
        // the lowest on its way up, and that liquid takes the heat first:
        // in content order, a char's 0.1 mol of sulfuric acid boiled off
        // at 335 °C while its own water still stood below it.
        boiling.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (species, point, latent) in boiling {
            let now = vessel.temperature.0;
            if now < point {
                continue;
            }
            let inventory = moles_in_phase(vessel, &species, Phase::Liquid);
            let mut l = ledger(
                vessel,
                &species.0,
                Some(latent),
                inventory,
                now,
                point,
                true,
            );
            l.draw_on(pool, inventory);
            if l.moles > TRACE {
                let vapour = SpeciesId::new(sublimation_product(&species.0));
                withdraw_phase(vessel, &species, Phase::Liquid, l.moles);
                events.push(Event::state_changed(
                    vessel.id,
                    species.clone(),
                    Phase::Liquid,
                    Phase::Gas,
                    crate::units::Kelvin(point),
                    0.0,
                    Moles(l.moles),
                ));
                release_gas(vessel, vapour, Moles(l.moles), events);
                moved = true;
            }
            settle(vessel, &l, l.moles, point, events);
        }
        moved
    }

    fn sublimation(&self, vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
        let now = vessel.temperature.0;
        let mut moved = false;
        // Collect first: the loop mutates `contents`.
        //
        // A solid is a candidate if it has a sublimation point of its own;
        // a gas is a candidate if it has one (ammonium chloride vapour) or
        // if it is the vapour of a solid that does (carbon dioxide over
        // dry ice).
        let candidates: Vec<(SpeciesId, f64, Phase)> = vessel
            .contents
            .iter()
            .filter(|p| matches!(p.phase, Phase::Solid | Phase::Gas) && p.moles.0 > TRACE)
            .filter_map(|p| {
                let k = sublimes_at(&p.species).or_else(|| match p.phase {
                    Phase::Gas => deposition_partner(&p.species.0).map(|(_, k)| k),
                    _ => None,
                })?;
                Some((p.species.clone(), k, p.phase))
            })
            .collect();
        for (species, threshold, phase) in candidates {
            match phase {
                Phase::Solid if now >= threshold => {
                    let inventory = moles_in_phase(vessel, &species, Phase::Solid);
                    if inventory <= TRACE {
                        continue;
                    }
                    let l = ledger(
                        vessel,
                        &species.0,
                        sublimation_enthalpy(&species.0),
                        inventory,
                        now,
                        threshold,
                        true,
                    );
                    if l.moles > TRACE {
                        let vapour = SpeciesId::new(sublimation_product(&species.0));
                        withdraw_phase(vessel, &species, Phase::Solid, l.moles);
                        events.push(Event::state_changed(
                            vessel.id,
                            species.clone(),
                            Phase::Solid,
                            Phase::Gas,
                            crate::units::Kelvin(threshold),
                            0.0,
                            Moles(l.moles),
                        ));
                        release_gas(vessel, vapour, Moles(l.moles), events);
                        moved = true;
                    }
                    settle(vessel, &l, l.moles, threshold, events);
                }
                // Deposition: the cold-finger half of the separation. The
                // vapour only comes back where the vessel kept it.
                Phase::Gas if now < threshold => {
                    let inventory = moles_in_phase(vessel, &species, Phase::Gas);
                    if inventory <= TRACE {
                        continue;
                    }
                    let solid = SpeciesId::new(
                        deposition_partner(&species.0).map_or(species.0.as_str(), |(key, _)| key),
                    );
                    let l = ledger(
                        vessel,
                        &solid.0,
                        sublimation_enthalpy(&solid.0),
                        inventory,
                        now,
                        threshold,
                        false,
                    );
                    if l.moles > TRACE {
                        withdraw_phase(vessel, &species, Phase::Gas, l.moles);
                        vessel.deposit(solid.clone(), Moles(l.moles), Phase::Solid);
                        vessel.refresh_pressure();
                        events.push(Event::state_changed(
                            vessel.id,
                            species,
                            Phase::Gas,
                            Phase::Solid,
                            crate::units::Kelvin(threshold),
                            0.0,
                            Moles(l.moles),
                        ));
                        moved = true;
                    }
                    settle(vessel, &l, l.moles, threshold, events);
                }
                _ => {}
            }
        }
        moved
    }

    fn hydrates(&self, vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
        // Crystals melt before they are hot enough to dry.
        if crate::own_water::owns(vessel) {
            return crate::own_water::settle(vessel, events);
        }
        let dried = dry_hydrates(vessel, events);
        self.set_solid(vessel, events) | dried
    }

    /// A salt and no more water than its crystals hold: no solution is left at
    /// equilibrium, and the water is shared out by the lever rule.
    fn set_solid(&self, vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
        let water = SpeciesId::new("water");
        let free_water = moles_in_phase(vessel, &water, Phase::Liquid);
        if free_water <= TRACE {
            return self.melt_in_own_water(vessel, events);
        }
        // Water that is a guest in an organic liquid has an activity this rule
        // does not know.
        if crate::nonaqueous::water_fraction_among_solvents(vessel)
            .is_some_and(|fraction| fraction < crate::nonaqueous::AQUEOUS_WATER_FRACTION_FLOOR)
        {
            return false;
        }
        let mut moved = false;
        for forms in hydrating_salts() {
            let mut present: Vec<f64> = forms
                .iter()
                .map(|form| moles_in_phase(vessel, &SpeciesId::new(form.key), Phase::Solid))
                .collect();
            // What is dissolved counts as salt too, if it is this salt and
            // nothing else; another solute lowers the water activity, and then
            // the aqueous engine has to answer.
            let solid = present.iter().sum();
            let Some(solute) = Solute::of(vessel, forms[0].key, solid) else {
                continue;
            };
            let forms = &[forms.as_slice(), &[DISSOLVED]].concat();
            present.push(solute.units);
            let salt: f64 = present.iter().sum();
            let free_water = moles_in_phase(vessel, &water, Phase::Liquid);
            if salt <= TRACE || free_water <= TRACE {
                continue;
            }
            let bound: f64 = forms.iter().zip(&present).map(|(f, n)| f.waters * n).sum();
            let now = vessel.temperature.0;
            let Some(target) = solid_field(forms, salt, bound + free_water, now)
                .or_else(|| next_drier_form(forms, &present, free_water, now))
            else {
                continue;
            };
            let mut steps = conversions(&present, &target);
            // The heat may carry the vessel to the temperature where a crystal
            // that is forming stops being stable. It stops there, and the next
            // pass decides again with the forms that are left. If the water
            // boils first, the rest of the heat drives off steam.
            let limit = steps
                .iter()
                .map(|&(_, to, _)| forms[to].limit_k)
                .fold(f64::INFINITY, f64::min);
            let boiling = WATER_BOILS_K.max(vessel.temperature.0);
            let mut share = share_until(vessel, forms, &steps, |t| t <= limit.min(boiling));
            let mut steam = 0.0;
            // What is left after the steam is shared out by the lever rule too:
            // no dry salt stays beside a crystal of three waters.
            let shared = |steam: f64| solid_field(forms, salt, bound + free_water - steam, now);
            if share < 1.0 && boiling <= limit && shared(0.0).is_some() {
                let surplus = |steam: f64| {
                    let steps = conversions(&present, &shared(steam).unwrap());
                    let mut trial = vessel.clone();
                    convert(&mut trial, forms, &steps, 1.0);
                    trial.energy_between(boiling, trial.temperature.0) - steam * STEAM_J_PER_MOL
                };
                let (mut low, mut high) = (0.0, free_water);
                for _ in 0..50 {
                    let middle = 0.5 * (low + high);
                    if surplus(middle) > 0.0 {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                steam = high;
                steps = conversions(&present, &shared(steam).unwrap());
                share = 1.0;
            } else if share < 1.0 && boiling <= limit {
                let taken: f64 = steps
                    .iter()
                    .map(|&(a, b, n)| n * (forms[b].waters - forms[a].waters))
                    .sum();
                let vaporised = hydration_heat_j(vessel, forms, &steps).max(0.0) / STEAM_J_PER_MOL;
                let left = free_water - taken * share;
                let more = (left / (taken + vaporised)).min(1.0 - share);
                share += more;
                steam = more * vaporised;
            }
            let mut after = vessel.clone();
            convert(&mut after, forms, &steps, share);
            if steam > TRACE {
                after.temperature = crate::units::Kelvin(boiling);
                withdraw_phase(&mut after, &water, Phase::Liquid, steam);
            }
            let from = vessel.temperature;
            *vessel = after;
            for (source, to, units) in steps {
                let units = units * share;
                if units <= TRACE {
                    continue;
                }
                moved = true;
                // Dissolved salt with no water to go along comes out dry.
                if source == forms.len() - 1 && forms[to].waters <= 0.0 {
                    events.push(Event::Precipitated {
                        vessel: vessel.id,
                        species: SpeciesId::new(forms[to].key),
                        moles: Moles(units),
                        dry: false,
                    });
                    continue;
                }
                events.push(Event::Hydrated {
                    vessel: vessel.id,
                    anhydrous: SpeciesId::new(if source == forms.len() - 1 {
                        forms[0].key
                    } else {
                        forms[source].key
                    }),
                    hydrate: SpeciesId::new(forms[to].key),
                    formula_units: Moles(units),
                    water: Moles(units * (forms[to].waters - forms[source].waters)),
                });
            }
            if steam > TRACE {
                release_gas(vessel, water.clone(), Moles(steam), events);
            }
            report_temperature(vessel, from, events);
        }
        moved
    }

    /// The reverse: a crystal above the temperature where it melts leaves the
    /// next drier form and liquid water. The melting takes up its heat, so the
    /// vessel stays at the limit until the crystal is gone. What then dissolves
    /// in that water is for the aqueous engine.
    pub fn melt_in_own_water(&self, vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
        let mut moved = false;
        for forms in hydrating_salts() {
            for (index, form) in forms.iter().enumerate() {
                let now = vessel.temperature.0;
                if !form.melts || now < form.limit_k {
                    continue;
                }
                let key = SpeciesId::new(form.key);
                let units = moles_in_phase(vessel, &key, Phase::Solid);
                let Some(drier) = (0..index).rev().find(|&i| now < forms[i].limit_k) else {
                    continue;
                };
                if units <= TRACE {
                    continue;
                }
                let steps = [(index, drier, units)];
                let share = share_until(vessel, forms, &steps, |t| t >= form.limit_k);
                if units * share <= TRACE {
                    continue;
                }
                let from = vessel.temperature;
                convert(vessel, forms, &steps, share);
                events.push(Event::MeltedInOwnWater {
                    vessel: vessel.id,
                    hydrate: key,
                    remaining: SpeciesId::new(forms[drier].key),
                    formula_units: Moles(units * share),
                    water: Moles(units * share * (form.waters - forms[drier].waters)),
                    at: crate::units::Kelvin(form.limit_k),
                });
                report_temperature(vessel, from, events);
                moved = true;
            }
        }
        moved
    }
}

fn report_temperature(vessel: &mut Vessel, from: crate::units::Kelvin, events: &mut Vec<Event>) {
    if (vessel.temperature.0 - from.0).abs() > 1e-9 {
        vessel.refresh_pressure();
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from,
            to: vessel.temperature,
        });
    }
}

/// The largest share of the conversions that leaves the vessel at a
/// temperature `allowed`; the temperature moves one way with the share.
fn share_until(
    vessel: &Vessel,
    forms: &[CrystalForm],
    steps: &[(usize, usize, f64)],
    allowed: impl Fn(f64) -> bool,
) -> f64 {
    let fits = |share: f64| {
        let mut trial = vessel.clone();
        convert(&mut trial, forms, steps, share);
        allowed(trial.temperature.0)
    };
    if fits(1.0) {
        return 1.0;
    }
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..50 {
        let middle = 0.5 * (low + high);
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// Which form turns into which, `(from, to, formula units)`, for the amounts
/// to go from `present` to `target`.
fn conversions(present: &[f64], target: &[f64]) -> Vec<(usize, usize, f64)> {
    let mut left: Vec<f64> = target.iter().zip(present).map(|(t, p)| t - p).collect();
    let mut steps = Vec::new();
    for to in 0..left.len() {
        for from in 0..left.len() {
            let units = left[to].min(-left[from]);
            if units > TRACE {
                left[to] -= units;
                left[from] += units;
                steps.push((from, to, units));
            }
        }
    }
    steps
}

/// Move the matter of `share` of the conversions, crystal water included.
fn swap_forms(
    vessel: &mut Vessel,
    forms: &[CrystalForm],
    steps: &[(usize, usize, f64)],
    share: f64,
) {
    let water = SpeciesId::new("water");
    let mut taken = 0.0;
    let solid = forms
        .iter()
        .map(|form| moles_in_phase(vessel, &SpeciesId::new(form.key), Phase::Solid))
        .sum();
    let solute = Solute::of(vessel, forms[0].key, solid).filter(|s| !s.ions.is_empty());
    for &(from, to, units) in steps {
        let units = units * share;
        if forms[from] == DISSOLVED {
            let Some(solute) = &solute else {
                continue;
            };
            for (ion, count) in &solute.ions {
                withdraw_phase(vessel, ion, Phase::Aqueous, units * count);
            }
        } else {
            withdraw_phase(
                vessel,
                &SpeciesId::new(forms[from].key),
                Phase::Solid,
                units,
            );
        }
        vessel.deposit(SpeciesId::new(forms[to].key), Moles(units), Phase::Solid);
        taken += units * (forms[to].waters - forms[from].waters);
    }
    if taken < 0.0 {
        vessel.deposit(water, Moles(-taken), Phase::Liquid);
    } else {
        let free = moles_in_phase(vessel, &water, Phase::Liquid);
        withdraw_phase(vessel, &water, Phase::Liquid, taken.min(free));
    }
}

/// Carry out `share` of the conversions, with their water and their heat.
fn convert(vessel: &mut Vessel, forms: &[CrystalForm], steps: &[(usize, usize, f64)], share: f64) {
    let reference = crate::units::Kelvin::STANDARD.0;
    let held = vessel.energy_between(reference, vessel.temperature.0);
    let before = vessel.contents.clone();
    let enthalpy = enthalpy_j(vessel);
    swap_forms(vessel, forms, steps, share);
    // During a wait the room carries most of the heat away.
    let kept = vessel.step_start.as_ref().map_or(1.0, |s| s.heat_kept);
    let heat = (enthalpy - enthalpy_j(vessel)) * kept;
    if matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
        && vessel.heat_capacity() > 0.0
    {
        let to = vessel.temperature_after_from(reference, held + heat);
        vessel.temperature = crate::units::Kelvin(to.max(0.0));
    }
    if !vessel.contents.iter().any(|p| p.phase == Phase::Aqueous) {
        vessel.invalidate_aqueous_diagnostics();
        vessel.solute_charge = 0.0;
    }
    if let Some(start) = vessel.step_start.as_mut() {
        start.rebase(&before, &vessel.contents);
    }
}

impl Equilibrator for PhaseRouteEquilibrator {
    fn name(&self) -> &'static str {
        "phase-routes"
    }

    fn route_kind(&self) -> crate::solve::SolverRouteKind {
        crate::solve::SolverRouteKind::Curated
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        // Neither route is chemistry: no bond is made or broken by
        // sublimation, and a hydrate's water is held by the lattice. They
        // are phase changes, and claiming otherwise would route a beaker
        // away from the aqueous solver that should still see it.
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut events = Vec::new();
        // Two passes at most: dehydration can free water that a second
        // salt would take up, and deposition can never trigger sublimation
        // at the same temperature, so the sequence cannot cycle.
        for _ in 0..2 {
            // The cryogen route runs first: it is the one that can move
            // the vessel's temperature by two hundred kelvin, and both
            // routes below are temperature thresholds.
            // Salts that melt together come before it, for the same reason.
            let melted = crate::melts::settle(vessel);
            let a = self.cryogen(vessel, &mut events) || !melted.is_empty();
            events.extend(melted);
            let b = self.sublimation(vessel, &mut events);
            let c = self.hydrates(vessel, &mut events);
            if !a && !b && !c {
                break;
            }
        }
        // BRD-023: what heat has done to a named plastic. It lives here
        // rather than in a solver of its own for the reason the two routes
        // above share this module: it is a curated threshold on a
        // thermometer, decided by a reviewed temperature and not by an
        // equilibrium, and it moves no matter. It runs after them because
        // a hydrate's water leaving is a change to the vessel and the
        // plastic should be read against the vessel as it ends the step.
        events.extend(crate::plastics::settle(vessel));
        // Reviewed-transition-points lane: a solid above its sourced
        // melting point or range with no latent heat to melt it is told,
        // never silently kept solid (`melting_range`).
        // po-009 / th-004: a material that melts over a sourced RANGE with
        // a sourced enthalpy of fusion pays that latent heat as it is
        // heated through the range (and gets it back on cooling) before
        // anything is said about what stays solid.
        events.extend(crate::melting_range::settle_range_melts(vessel));
        events.extend(crate::melting_range::unmodelled_melts(vessel));
        events.extend(crate::melting_range::unmodelled_dehydrations(vessel));
        events.extend(crate::melting_range::unmodelled_boils(vessel));
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hydrate_formulas_split_into_salt_and_water() {
        assert_eq!(split_hydrate("MgSO4·7H2O"), Some(("MgSO4", 7.0)));
        assert_eq!(split_hydrate("CaSO4·2H2O"), Some(("CaSO4", 2.0)));
        assert_eq!(split_hydrate("NaCl"), None);
        // A lone water without a count is one water, not zero.
        assert_eq!(split_hydrate("XY·H2O"), Some(("XY", 1.0)));
    }

    /// International Critical Tables VII, pp. 254, 263, 276, 280, 281, 283,
    /// 292 and 298, K and atm, read on the page images: up to the temperature
    /// at which the wetter crystal gives way in its solution. Copper sulfate
    /// is given by formulas there, worked out at both ends of their range.
    #[test]
    fn steam_over_wet_crystals_is_what_was_measured() {
        type Pressures = &'static [(f64, f64)];
        let measured: [(&str, &str, Pressures); 12] = [
            (
                "chalcanthite",
                "CuSO4·3H2O",
                &[(298.1, 0.0103), (373.1, 0.931)],
            ),
            (
                "CuSO4·3H2O",
                "CuSO4·H2O",
                &[(298.1, 0.00686), (373.1, 0.721)],
            ),
            (
                "epsomite",
                "MgSO4·6H2O",
                &[(288.05, 0.00641), (318.17, 0.0753)],
            ),
            (
                "ZnSO4·7H2O",
                "ZnSO4·6H2O",
                &[(289.6, 0.0096), (307.6, 0.0375)],
            ),
            (
                "ZnSO4·6H2O",
                "ZnSO4·H2O",
                &[(290.95, 0.0104), (304.8, 0.02773)],
            ),
            (
                "MnSO4·5H2O",
                "MnSO4·H2O",
                &[(282.1, 0.00741), (293.1, 0.01703)],
            ),
            (
                "CoCl2·6H2O",
                "CoCl2·2H2O",
                &[(296.15, 0.0084), (325.35, 0.0639)],
            ),
            ("NiSO4·7H2O", "NiSO4·6H2O", &[(298.1, 0.02722)]),
            (
                "CoSO4·7H2O",
                "CoSO4·6H2O",
                &[(298.1, 0.0224), (313.32, 0.0637)],
            ),
            (
                "SrCl2·6H2O",
                "SrCl2·2H2O",
                &[(287.85, 0.00432), (323.1, 0.06126)],
            ),
            (
                "NiCl2·6H2O",
                "NiCl2·4H2O",
                &[(303.8, 0.02), (308.35, 0.0296)],
            ),
            (
                "NiCl2·4H2O",
                "NiCl2·2H2O",
                &[(298.1, 0.008), (339.44, 0.1106)],
            ),
        ];
        let waters = |key| {
            let formula = crate::species::lookup_key(key).unwrap().formula;
            split_hydrate(formula).unwrap().1
        };
        let mut off = Vec::new();
        for (wet, dry, points) in measured {
            let salt = hydrating_salts()
                .iter()
                .find(|forms| forms.iter().any(|form| form.key == wet))
                .unwrap();
            for (kelvin, atm) in points {
                let k = steam_reaches_k(salt, wet, dry, waters(wet) - waters(dry), *atm).unwrap();
                println!("{wet} {dry} {atm} atm: {:+.1} K", k - kelvin);
                off.push((k - kelvin).abs());
            }
        }
        let mean = off.iter().sum::<f64>() / off.len() as f64;
        println!("{mean:.1} K in the mean");
        assert!(mean < 2.5 && off.iter().all(|k| *k < 6.0), "{off:?}");
    }

    /// Drying and wetting are one reaction run both ways: what the drying
    /// took up, the wetting gives back.
    #[test]
    fn drying_takes_what_wetting_gives() {
        for forms in hydrating_salts() {
            for form in forms {
                let Some(step) = form.dries else {
                    continue;
                };
                let limit = step.at_k;
                assert!((330.0..650.0).contains(&limit), "{} at {limit}", form.key);
                let cost = drying_j(form.key, step.to, step.waters).unwrap();
                let per_water = cost / step.waters / 1000.0;
                // Steam alone takes 44 kJ/mol at 25 °C; the crystal holds it
                // a little tighter.
                assert!(
                    (44.0..95.0).contains(&per_water),
                    "{}: {per_water}",
                    form.key
                );

                let mut v = Vessel::new(crate::VesselId(0), "crucible");
                v.deposit(SpeciesId::new(form.key), Moles(1.0), Phase::Solid);
                v.temperature = crate::units::Kelvin(limit + 50.0);
                let paid = v.energy_between(limit, limit + 50.0);
                let units = dry_solid(&mut v, form.key, step.to, step.waters, limit);
                assert!((units * cost / paid - 1.0).abs() < 1e-9, "{}", form.key);
                assert_eq!(v.temperature.0, limit);

                // What it becomes keeps its water to a higher temperature, by
                // what an estimate from the heat alone can tell.
                let next = forms.iter().find(|f| f.key == step.to).unwrap();
                println!("{} {:.0} C {}", form.key, limit - 273.15, step.to);
                assert!(next.dries.is_none_or(|next| next.at_k > limit - 12.0));
            }
        }
    }

    fn forms_of(anhydrous: &str) -> &'static [CrystalForm] {
        hydrating_salts()
            .iter()
            .find(|forms| forms[0].key == anhydrous)
            .unwrap()
    }

    #[test]
    fn an_isomer_is_not_the_anhydrous_salt() {
        assert!(crate::species::lookup_key("lactose_monohydrate").is_some());
        assert!(!hydrating_salts().iter().any(|f| f[0].key == "sucrose"));
        assert!(!hydrate_pairs().iter().any(|p| p.anhydrous == "sucrose"));
    }

    /// Treat each measured Gibbs energy as missing in turn and check the
    /// fallback. For a crystal of more than two waters the
    /// temperature it gives is within 20 K of the one from the Gibbs energy.
    /// The last one or two are held less alike: 31 K too cold for strontium
    /// chloride, 28 K too hot for copper chloride, 46 K for zinc sulfate.
    #[test]
    fn crystal_water_gains_the_same_entropy_everywhere() {
        use crate::formation::{gibbs_kj, CRYSTAL_WATER_TO_STEAM_J_PER_K, STEAM_GIBBS_KJ};
        let standard = crate::units::Kelvin::STANDARD.0;
        let mut found = Vec::new();
        for forms in hydrating_salts() {
            let dry = forms[0].key;
            for form in &forms[1..] {
                let (Some(wet_kj), Some(dry_kj)) = (gibbs_kj(form.key), gibbs_kj(dry)) else {
                    continue;
                };
                let heat = drying_j(form.key, dry, form.waters).unwrap() / form.waters;
                let work = 1000.0 * ((dry_kj - wet_kj) / form.waters + STEAM_GIBBS_KJ);
                let entropy = (heat - work) / standard;
                let off = heat / estimated_entropy(forms, dry, form.waters) - heat / entropy;
                let allowed = if form.waters > 2.0 { 20.0 } else { 47.0 };
                assert!(
                    off.abs() < allowed,
                    "{}: {entropy:.1} J/K, {off:.0} K off",
                    form.key
                );
                println!("{}: {entropy:.1} J/K, {off:.0} K off", form.key);
                found.push(entropy);
            }
        }
        assert!(found.len() > 12, "{}", found.len());
        let mean = found.iter().sum::<f64>() / found.len() as f64;
        assert!(
            (mean - CRYSTAL_WATER_TO_STEAM_J_PER_K).abs() < 1.0,
            "{mean}"
        );
    }

    #[test]
    fn strontium_chloride_keeps_the_last_water_longest() {
        let forms = forms_of("SrCl2");
        let step = |n| forms.iter().find(|f| f.waters == n).unwrap().dries.unwrap();
        assert_eq!(step(6.0).to, "SrCl2·2H2O");
        assert_eq!(step(2.0).to, "SrCl2·H2O");
        assert_eq!(step(1.0).to, "SrCl2");
        assert!(step(1.0).at_k > step(2.0).at_k);
        assert!((estimated_entropy(forms, "SrCl2", 1.0) - 137.4).abs() < 0.1);
        // Where both Gibbs energies are known, they take precedence.
        assert!((step(1.0).at_k - 499.5).abs() < 1.0);
    }

    /// International Critical Tables VII, p. 294. The pressures rise as for
    /// 47.6 kJ/mol and the heats of formation give 51.9. From 172 C, where the
    /// step is taken from them, down to the first of these that is 9 K.
    #[test]
    fn calcium_chloride_keeps_two_waters_to_172_c() {
        let forms = forms_of("CaCl2");
        for (kelvin, atm) in [(338.1, 0.017), (373.1, 0.079), (448.6, 1.108)] {
            let k = steam_reaches_k(forms, "CaCl2·2H2O", "CaCl2·H2O", 1.0, atm).unwrap();
            assert!((k - kelvin).abs() < 9.0, "{atm} atm: {k} for {kelvin}");
        }
        let dries = forms.iter().find(|f| f.waters == 2.0).unwrap().dries;
        let dries = dries.unwrap();
        assert_eq!(dries.to, "CaCl2·H2O");
        assert!((dries.at_k - 445.0).abs() < 2.0, "{}", dries.at_k);
    }

    /// Eberbach et al. (2025), doi:10.1021/acs.cgd.4c00628, heating at
    /// 0.1 K/min. These are ramp onsets. Do not fit equilibrium constants to
    /// them or reverse this path for uptake. Cooling visits a 1/3 hydrate.
    #[test]
    fn compare_both_calcium_chloride_steps_at_twelve_mbar() {
        let forms = forms_of("CaCl2");
        let mut previous = 0.0;
        for (from, to, onset) in [
            ("CaCl2·2H2O", "CaCl2·H2O", 81.0),
            ("CaCl2·H2O", "CaCl2", 110.0),
        ] {
            let at = |atm| steam_reaches_k(forms, from, to, 1.0, atm).unwrap();
            let k = at(12.0 / 1013.25);
            assert!(k > previous && k < at(1.0), "{from}: {k} K");
            previous = k;
            println!(
                "DRYING {}",
                serde_json::json!({
                    "from": from, "to": to, "mbar": 12, "model_c": k - 273.15, "onset_c": onset
                })
            );
        }
    }

    #[test]
    fn a_hydrate_with_only_a_heat_dries_too() {
        // What the rule gives, 30 K to either side. Not measured values.
        for (salt, waters, low, high) in [
            ("FeCl2", 4.0, 100.0, 160.0),
            ("Sr(OH)2", 8.0, 82.0, 142.0),
            ("MnSO4", 1.0, 163.0, 223.0),
        ] {
            let mut forms = forms_of(salt).iter();
            let form = forms.find(|form| form.waters == waters).unwrap();
            let dries = form.dries.unwrap().at_k - 273.15;
            assert!((low..high).contains(&dries), "{salt}: {dries}");
        }
    }

    #[test]
    fn water_is_shared_by_the_lever_rule() {
        let soda = forms_of("Na2CO3");
        let waters: Vec<f64> = soda.iter().map(|f| f.waters).collect();
        assert_eq!(waters, [0.0, 1.0, 10.0]);
        let share = |water, now| solid_field(soda, 1.0, water, now);
        assert_eq!(share(0.25, 298.15), Some(vec![0.75, 0.25, 0.0]));
        assert_eq!(share(5.5, 298.15), Some(vec![0.0, 0.5, 0.5]));
        assert_eq!(share(10.0, 298.15), Some(vec![0.0, 0.0, 1.0]));
        // More water than the wettest stable crystal holds: a solution stays.
        assert_eq!(share(10.1, 298.15), None);
        assert_eq!(share(5.5, 310.0), None);
    }

    #[test]
    fn only_a_melt_the_activity_models_cover_is_melted() {
        assert!(melts_in_own_water("Na2SO4·10H2O"));
        assert!(!melts_in_own_water("FeCl3·6H2O"));
    }

    #[test]
    fn every_pair_conserves_mass_exactly() {
        // The whole hydrate lesson is a mass ledger, so the molar masses
        // have to be additive to the digit. If a hydrate's molar mass is
        // not its salt plus its water, the crucible cannot balance and no
        // amount of careful arithmetic downstream will fix it.
        for pair in hydrate_pairs() {
            let h = crate::species::lookup(&SpeciesId::new(pair.hydrate)).unwrap();
            let a = crate::species::lookup(&SpeciesId::new(pair.anhydrous)).unwrap();
            let w = crate::species::lookup(&SpeciesId::new("water")).unwrap();
            let sum = a.molar_mass + pair.waters * w.molar_mass;
            assert!(
                (h.molar_mass - sum).abs() < 1e-9,
                "{}: {} != {} + {}×{}",
                pair.hydrate,
                h.molar_mass,
                a.molar_mass,
                pair.waters,
                w.molar_mass
            );
        }
    }

    #[test]
    fn a_substance_that_melts_does_not_also_sublime() {
        // The registry records sublimation only where melting is not what
        // happens; iodine at one atmosphere melts, whatever the demo says.
        for species in crate::species::registry() {
            if let Some(t) = species.transitions {
                if t.sublimation_k.is_some() && t.melting_k.is_some() {
                    assert!(
                        sublimes_at(&SpeciesId::new(species.key)).is_none(),
                        "{} claims both a melting and a sublimation route",
                        species.key
                    );
                }
            }
        }
    }

    /// What lies on a shelf at half humidity, as it is known to: blue vitriol,
    /// Epsom salt, borax and hypo keep; sodium phosphate with twelve waters, white
    /// vitriol, washing soda and Glauber's salt crumble; and the white salts take water up.
    #[test]
    fn crystals_on_the_shelf() {
        let room = 0.5 * 0.03126;
        let turns = |key: &str| turns_in_air(key, 298.15, room);
        for keeps in [
            "chalcanthite",
            "epsomite",
            "Na2B4O7·10H2O",
            "Na2S2O3·5H2O",
            "BaCl2·2H2O",
        ] {
            assert_eq!(turns(keeps), None, "{keeps}");
        }
        for crumbles in [
            "Na2HPO4·12H2O",
            "ZnSO4·7H2O",
            "Na2CO3·10H2O",
            "Na2SO4·10H2O",
        ] {
            assert!(turns(crumbles).unwrap().waters < 0.0, "{crumbles}");
        }
        for (dry, waters) in [("CuSO4", 5.0), ("MgSO4", 7.0), ("BaCl2", 2.0)] {
            let (mut key, mut all) = (dry, 0.0);
            while let Some(step) = turns(key) {
                key = step.to;
                all += step.waters;
            }
            assert_eq!(all, waters, "{dry} ends as {key}");
        }
        // A salt whose steam nobody measured is left alone.
        assert_eq!(turns("NaCl"), None);
    }
}
