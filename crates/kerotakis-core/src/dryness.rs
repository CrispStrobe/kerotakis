//! What a solution leaves behind when its solvent is taken to dryness.
//!
//! C1 audit, 2026-11-24: evaporating brine to dryness left "0.0183 mol
//! chloride ion, Aqueous" and "0.0183 mol sodium ion, Aqueous" in a dry
//! beaker, with the sentence that the solids "are not decidable from the
//! ions alone". That is true of SOME residues and false of most of the ones
//! a learner makes. Which salts a mixed solution dries to is genuinely
//! ambiguous only for a *reciprocal* system — two or more cations AND two or
//! more anions, where Na⁺/K⁺/Cl⁻/NO₃⁻ can dry to NaCl + KNO₃ or KCl + NaNO₃.
//! When every anion shares one cation (or every cation shares one anion),
//! electroneutrality fixes the residue uniquely: each ion can only leave as
//! the salt it forms with the common partner. Sodium chloride from brine,
//! sodium chloride + sodium sulfate from a mixed sodium solution, calcium
//! acetate from limewater neutralised with vinegar.
//!
//! A neutral molecular solute (sucrose) is simpler still: when its water is
//! gone it is the solid it was dissolved from, the same registry species.
//!
//! # The rule
//!
//! 1. A neutral aqueous solute whose registry species is a solid at room
//!    conditions is re-filed as that solid.
//! 2. Ions are paired only across a common ion (one cation species, or one
//!    anion species). Each partner ion is matched to the registry solid
//!    whose formula is exactly the charge-balanced combination, anhydrous
//!    and not a condensed gas. The formula is matched by element counts
//!    parsed from the registry, never by name.
//! 3. A neutral solute that is a liquid or a gas leaves with the water when
//!    its vapour pressure is a fair fraction of the water's
//!    ([`leaves_with_the_water`]); one that is known to be involatile stays
//!    in the dish as its own liquid. The same decision is taken for an acid
//!    re-formed from its anion and free H⁺, on glass and on paper alike.
//! 4. Two sulfates that make an alum join to it ([`DOUBLE_SALTS`]).
//! 5. Everything else — a reciprocal system, an ion with no solid in the
//!    registry, the acid/base basis (H⁺, OH⁻ and base equivalents, which
//!    are analytical coordinates and not free acid or hydroxide), a
//!    dissolved liquid or gas — stays where it was and is named by the
//!    existing stranded-solutes sentence. Nothing is guessed.
//!
//! # What is not modelled, and said
//!
//! The residue is booked ANHYDROUS: the water of crystallisation a real
//! dish keeps (MgCl₂·6H₂O, Na₂SO₄·10H₂O) left with the solvent, because
//! the step that removed the water does not know how much a hydrate would
//! have held back. And no heat of crystallisation is charged at dryness —
//! `evaporate` already books no heat for the water it removes. Both are
//! stated by one typed boundary note every time a residue is booked.

use crate::ops::{Event, NotModelledCause};
use crate::phrase::{Phrase, Slot};
use crate::species::{self, Phase, SpeciesId};
use crate::stoich::{parse_formula, Formula};
use crate::units::Moles;
use crate::vessel::Vessel;

/// Amounts below this are float dust, not residue.
const TRACE: f64 = 1e-12;

/// The solvent, which is the thing that left.
const SOLVENT: &str = "water";

fn formula_of(key: &str) -> Option<Formula> {
    let data = species::lookup(&SpeciesId::new(key))?;
    parse_formula(data.formula).ok()
}

fn same_counts(a: &Formula, b: &std::collections::BTreeMap<String, f64>) -> bool {
    a.counts.len() == b.len()
        && b.iter().all(|(el, n)| {
            a.counts
                .get(el)
                .is_some_and(|m| (m - n).abs() <= 1e-9 * n.abs().max(1.0))
        })
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// The registry solid formed by one cation and one anion, with how many of
/// each it holds per formula unit: `(key, cations, anions)`.
///
/// Matched on parsed element counts so that the registry's own formula is
/// the authority: a salt whose formula is not exactly the charge-balanced
/// combination is never offered, and a hydrate (which carries water the
/// dry dish no longer has) is never chosen.
pub fn salt_of(cation: &str, anion: &str) -> Option<(&'static str, f64, f64)> {
    let c = formula_of(cation)?;
    let a = formula_of(anion)?;
    if c.charge <= 0.0 || a.charge >= 0.0 {
        return None;
    }
    let zc = c.charge.round();
    let za = (-a.charge).round();
    if (zc - c.charge).abs() > 1e-9 || (za + a.charge).abs() > 1e-9 {
        return None;
    }
    let g = gcd(zc as u64, za as u64) as f64;
    let (nc, na) = (za / g, zc / g);
    let mut target = std::collections::BTreeMap::<String, f64>::new();
    for (el, n) in &c.counts {
        *target.entry(el.clone()).or_default() += n * nc;
    }
    for (el, n) in &a.counts {
        *target.entry(el.clone()).or_default() += n * na;
    }
    species::all_species().iter().find_map(|candidate| {
        if candidate.standard_phase != Phase::Solid
            || crate::phase_route::split_hydrate(candidate.formula).is_some()
            || crate::phase_route::is_condensed_gas(candidate.key)
        {
            return None;
        }
        let f = parse_formula(candidate.formula).ok()?;
        (f.charge == 0.0 && same_counts(&f, &target)).then_some((candidate.key, nc, na))
    })
}

/// A gaseous neutral molecule with the exact element counts of `target`
/// (charge zero). Used only for species the dry residue must release rather
/// than book as a solid (dissolved CO2 and volatile mineral acids).
fn gas_with_counts(target: &std::collections::BTreeMap<String, f64>) -> Option<&'static str> {
    species::all_species().iter().find_map(|candidate| {
        if crate::phase_route::is_condensed_gas(candidate.key) {
            return None;
        }
        let f = parse_formula(candidate.formula).ok()?;
        (f.charge == 0.0 && same_counts(&f, target)).then_some(candidate.key)
    })
}

fn acid_gas_for(anion_key: &str) -> Option<&'static str> {
    let a = formula_of(anion_key)?;
    if a.charge >= 0.0 {
        return None;
    }
    let mut target = a.counts.clone();
    *target.entry("H".to_string()).or_default() += 1.0;
    gas_with_counts(&target)
}

/// A neutral solid with exactly these element counts, charge zero and no
/// waters of crystallisation. This is the solid-acid counterpart of
/// [`salt_of`]: an anion that has protonated fully to a registry solid (for
/// example citrate to citric acid) dries to that solid rather than remaining
/// a stranded aqueous ion.
fn neutral_solid_with_counts(
    target: &std::collections::BTreeMap<String, f64>,
) -> Option<&'static str> {
    species::all_species().iter().find_map(|candidate| {
        if candidate.standard_phase != Phase::Solid
            || crate::phase_route::split_hydrate(candidate.formula).is_some()
            || crate::phase_route::is_condensed_gas(candidate.key)
        {
            return None;
        }
        let f = parse_formula(candidate.formula).ok()?;
        (f.charge == 0.0 && same_counts(&f, target)).then_some(candidate.key)
    })
}

/// The neutral solid formed by protonating an anion, with the number of
/// protons needed per anion formula unit.
fn solid_acid_for(anion_key: &str) -> Option<(&'static str, f64)> {
    let a = formula_of(anion_key)?;
    if a.charge >= 0.0 || (a.charge.round() - a.charge).abs() > 1e-9 {
        return None;
    }
    let missing = -a.charge;
    let mut target = a.counts.clone();
    *target.entry("H".to_string()).or_default() += missing;
    neutral_solid_with_counts(&target).map(|key| (key, missing))
}

/// A neutral aqueous molecule that can take up protons to a registry cation,
/// with `(cation, protons consumed)`. Used only when the exact protonated
/// cation formula is in the registry, so no pKa or heuristic guess enters:
/// ammonia solution + H+ becomes ammonium, and the ordinary salt pairing
/// then decides which solid that ammonium dries to.
fn protonated_cation_for(neutral_key: &str) -> Option<(&'static str, f64)> {
    let base = formula_of(neutral_key)?;
    if base.charge.abs() > 1e-9 {
        return None;
    }
    for k in 1..=4 {
        let mut target = base.counts.clone();
        *target.entry("H".to_string()).or_default() += k as f64;
        if let Some(key) = species::all_species().iter().find_map(|candidate| {
            if candidate.standard_phase != Phase::Aqueous {
                return None;
            }
            let f = parse_formula(candidate.formula).ok()?;
            ((f.charge - k as f64).abs() <= 1e-9 && same_counts(&f, &target))
                .then_some(candidate.key)
        }) {
            return Some((key, k as f64));
        }
    }
    None
}

/// Protonate neutral aqueous bases whose exact protonated cation is in the
/// registry, transferring H+ into the cation inventory so the following
/// common-ion salt pairing can book the ammonium/cation salt rather than
/// stranding the neutral base beside acid and anion.
fn protonate_neutral_bases(vessel: &mut Vessel) -> bool {
    let mut moved = false;
    let neutral: Vec<(String, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| {
            let key = p.species.0.as_str();
            if key == SOLVENT || species::is_acid_base_basis(key) {
                return None;
            }
            let f = formula_of(key)?;
            (f.charge.abs() <= 1e-9).then(|| (key.to_string(), p.moles.0))
        })
        .collect();
    for (base, base_n) in neutral {
        let Some((cation, protons)) = protonated_cation_for(&base) else {
            continue;
        };
        let h_available: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.species.0 == "H+")
            .map(|p| p.moles.0)
            .sum();
        let n = base_n.min(h_available / protons);
        if n <= TRACE {
            continue;
        }
        vessel.withdraw_phase(&SpeciesId::new(base.as_str()), Moles(n), Phase::Aqueous);
        vessel.withdraw_phase(&SpeciesId::new("H+"), Moles(n * protons), Phase::Aqueous);
        vessel.deposit(SpeciesId::new(cation), Moles(n), Phase::Aqueous);
        moved = true;
    }
    moved
}

/// Saturated vapour pressures read from USCG CHRIS manuals, two rows each.
/// The lower row counts; the upper end is the registry's boiling point, so
/// that the liquid boils where the rest of the bench has it boil.
const CHRIS_VAPOUR_PRESSURE: &str =
    include_str!("../../../data/thermo/uscg-chris-vapour-pressure.tsv");

/// Entropy of vaporisation taken for a liquid whose boiling point is known
/// and whose heat of vaporisation is not: Trouton's rule, 88 J/(mol·K).
/// Estimate, for heats. For pressures see [`entropy_at_the_boil`].
const TROUTON_J_PER_MOL_K: f64 = 88.0;

/// How much the heat of vaporisation falls for each kelvin, J/(mol·K).
/// Estimate for every liquid. A line from the boiling point through one
/// measured pressure comes nearer to the whole curve with it than without it
/// for thirteen liquids of fifteen (docs/constants-checked-20261223.md).
const HEAT_FALLS_J_PER_MOL_K: f64 = 50.0;

/// Slope of `ln p` against `-1/T` at the boiling point over that
/// temperature, J/(mol·K), for a liquid without any measured pressure:
/// fitted to 23 measured curves of liquids without hydroxyl groups. Judged by
/// a fit without it, each lies within 16 % at 20 and 30 °C and 6 % in the
/// mean, where Trouton's rule is up to 60 % off.
fn entropy_at_the_boil(boiling_k: f64) -> f64 {
    91.4 + 20.0 * (boiling_k / 350.0).ln()
}

/// A solute leaves with the water when its own vapour pressure is at least
/// this fraction of water's at the same temperature: once the water is gone
/// it then needs no more than about a hundred times as long as an equal
/// amount of water did. Estimate; no real liquid here sits near it.
const LEAVES_WITH_WATER_RATIO: f64 = 0.01;

const GAS_CONSTANT_J: f64 = 8.314_462_618;
const WATER_HEAT_J: f64 = kerotakis_thermo::vle::WATER_HVAP_KJ_PER_MOL * 1000.0;
pub(crate) const ATMOSPHERE_KPA: f64 = 101.325;

fn registry_boiling_k(key: &str) -> Option<f64> {
    species::lookup(&SpeciesId::new(key))?
        .transitions?
        .boiling_k
}

/// `ln(p/atm)` at `t_kelvin` of a liquid whose heat of vaporisation is
/// `entropy * boiling_k` at the boiling point and falls as it gets warmer.
fn ln_atmospheres(entropy: f64, boiling_k: f64, t_kelvin: f64) -> f64 {
    let x = boiling_k / t_kelvin;
    -(entropy * (x - 1.0) + HEAT_FALLS_J_PER_MOL_K * (x - 1.0 - x.ln())) / GAS_CONSTANT_J
}

/// The boiling point, K, and the entropy of vaporisation there that take
/// [`ln_atmospheres`] through the pressure of the data sheet.
fn chris_line(key: &str) -> Option<(f64, f64)> {
    type Line = (&'static str, (f64, f64));
    static LINES: std::sync::OnceLock<Vec<Line>> = std::sync::OnceLock::new();
    LINES
        .get_or_init(|| {
            CHRIS_VAPOUR_PRESSURE
                .lines()
                .filter(|line| !line.starts_with('#'))
                .filter_map(chris_row)
                .collect()
        })
        .iter()
        .find(|(species, _)| *species == key)
        .map(|(_, line)| *line)
}

fn chris_row(line: &'static str) -> Option<(&'static str, (f64, f64))> {
    let mut fields = line.split_whitespace();
    let key = fields.next()?;
    let mut number = || fields.next()?.parse::<f64>().ok();
    let kelvin = (number()? - 32.0) / 1.8 + 273.15;
    let kpa = number()? * 6.894_757;
    let boiling = registry_boiling_k(key)?;
    let without = ln_atmospheres(0.0, boiling, kelvin);
    let entropy =
        (without - (kpa / ATMOSPHERE_KPA).ln()) * GAS_CONSTANT_J / (boiling / kelvin - 1.0);
    Some((key, (boiling, entropy)))
}

/// Vapour pressure, kPa, from the boiling point and one more thing known: a
/// pressure of the data sheet, else a reviewed heat of vaporisation, else
/// the rule for liquids ([`entropy_at_the_boil`]).
fn line_kpa(key: &str, boiling_k: f64, t_kelvin: f64) -> f64 {
    let (boiling, entropy) = chris_line(key).unwrap_or_else(|| {
        let heat = (key == SOLVENT)
            .then_some(WATER_HEAT_J)
            .or_else(|| crate::phase_route::reviewed_vaporisation_enthalpy(key));
        let entropy = heat.map_or_else(|| entropy_at_the_boil(boiling_k), |j| j / boiling_k);
        (boiling_k, entropy)
    });
    ATMOSPHERE_KPA * ln_atmospheres(entropy, boiling, t_kelvin).exp()
}

const MM_HG_KPA: f64 = 0.133_322_4;
/// Points of a table this close to the boiling point give way to it.
const NEAR_THE_BOIL_K: f64 = 5.0;

/// A measured curve: `1/T` falling and `ln p` in kPa.
struct Curve {
    key: String,
    boils_k: f64,
    points: Vec<(f64, f64)>,
}

fn curves() -> &'static [Curve] {
    #[derive(serde::Deserialize)]
    struct DataFile {
        schema: u32,
        liquid: Vec<Row>,
    }
    #[derive(serde::Deserialize)]
    struct Row {
        key: String,
        /// Not every table has one; then the registry must.
        boils_celsius: Option<f64>,
        mm_hg: Vec<(f64, f64)>,
    }
    static CURVES: std::sync::OnceLock<Vec<Curve>> = std::sync::OnceLock::new();
    CURVES.get_or_init(|| {
        let file: DataFile = toml::from_str(include_str!(
            "../../../data/solutions/vapour-pressure-v1.toml"
        ))
        .expect("the table of vapour pressures parses");
        assert_eq!(file.schema, 1, "vapour pressure schema");
        file.liquid
            .into_iter()
            .map(|row| {
                let boils_k = registry_boiling_k(&row.key)
                    .or(row.boils_celsius.map(|celsius| celsius + 273.15))
                    .expect("a liquid with a vapour pressure has a boiling point");
                let mut points: Vec<(f64, f64)> = row
                    .mm_hg
                    .iter()
                    .map(|(celsius, mm)| (celsius + 273.15, mm * MM_HG_KPA))
                    .filter(|(kelvin, _)| (kelvin - boils_k).abs() > NEAR_THE_BOIL_K)
                    .chain([(boils_k, ATMOSPHERE_KPA)])
                    .map(|(kelvin, kpa)| (1.0 / kelvin, kpa.ln()))
                    .collect();
                points.sort_by(|a, b| b.0.total_cmp(&a.0));
                Curve {
                    key: row.key,
                    boils_k,
                    points,
                }
            })
            .collect()
    })
}

/// The measured curve; past its ends [`line_kpa`], moved to meet it.
fn measured_vapour_pressure_kpa(key: &str, t_kelvin: f64) -> Option<f64> {
    let curve = curves().iter().find(|curve| curve.key == key)?;
    let points = &curve.points;
    let at = 1.0 / t_kelvin;
    let (coldest, hottest) = (points[0], points[points.len() - 1]);
    if at > coldest.0 || at < hottest.0 {
        let end = if at > coldest.0 { coldest } else { hottest };
        let line = |inverse: f64| line_kpa(key, curve.boils_k, 1.0 / inverse);
        return Some(end.1.exp() * line(at) / line(end.0));
    }
    points.windows(2).find(|pair| pair[1].0 <= at).map(|pair| {
        let (colder, warmer) = (pair[0], pair[1]);
        let share = (colder.0 - at) / (colder.0 - warmer.0);
        (colder.1 + share * (warmer.1 - colder.1)).exp()
    })
}

/// The normal boiling point, K: the registry's, or where the measured vapour
/// pressure reaches one atmosphere.
pub fn boiling_point_k(key: &str) -> Option<f64> {
    registry_boiling_k(key).or_else(|| {
        let curve = curves().iter().find(|curve| curve.key == key)?;
        Some(curve.boils_k)
    })
}

/// Heat of vaporisation of a molecular liquid without a reviewed row, J/mol:
/// the slope of its data sheet's pressures at the boiling point, else
/// Trouton's rule. `None` for water, which has a model of its own, and for
/// anything that is not a carbon compound of non-metals: a molten salt or a
/// metal does not follow Trouton's rule.
pub fn molecular_heat_of_vaporisation_j(key: &str) -> Option<f64> {
    if key == SOLVENT {
        return None;
    }
    if let Some((boiling, entropy)) = chris_line(key) {
        return Some(entropy * boiling);
    }
    let data = species::lookup(&SpeciesId::new(key))?;
    let formula = crate::stoich::parse_formula(data.formula).ok()?;
    let molecular = formula.charge == 0.0
        && formula.counts.contains_key("C")
        && formula.counts.keys().all(|element| {
            matches!(
                element.as_str(),
                "C" | "H" | "O" | "N" | "S" | "P" | "F" | "Cl" | "Br" | "I"
            )
        });
    (molecular && data.standard_phase != Phase::Gas)
        .then(|| registry_boiling_k(key).map(|boiling| TROUTON_J_PER_MOL_K * boiling))
        .flatten()
}

/// Heat of vaporisation, J/mol: the reviewed row, or Trouton's rule from the
/// registry's boiling point.
pub fn heat_of_vaporisation_j(key: &str) -> Option<f64> {
    if key == SOLVENT {
        return Some(WATER_HEAT_J);
    }
    crate::phase_route::vaporisation_enthalpy(key).or_else(|| {
        let boiling = species::lookup(&SpeciesId::new(key))?
            .transitions?
            .boiling_k?;
        Some(TROUTON_J_PER_MOL_K * boiling)
    })
}

/// Vapour pressure of the pure liquid `key`, kPa: the measured curve where
/// the bench holds one, otherwise [`line_kpa`]. `None` when no boiling point
/// is known.
pub fn pure_vapour_pressure_kpa(key: &str, t_kelvin: f64) -> Option<f64> {
    if let Some(p) = measured_vapour_pressure_kpa(key, t_kelvin) {
        return Some(p);
    }
    let boiling = registry_boiling_k(key).or_else(|| {
        crate::concentrated_sulfuric::VOLATILE_ACIDS
            .iter()
            .find(|row| row.acid == key)
            .map(|row| row.boiling_k)
    })?;
    Some(line_kpa(key, boiling, t_kelvin))
}

/// Whether a neutral solute goes off with the last of its water. `None` when
/// the bench holds nothing that decides it.
pub fn leaves_with_the_water(key: &str, t_kelvin: f64) -> Option<bool> {
    let data = species::lookup(&SpeciesId::new(key))?;
    match data.standard_phase {
        Phase::Gas => return Some(true),
        Phase::Solid => return Some(false),
        _ => {}
    }
    // A dissolved gas the registry keeps as its solution (ammonia).
    if crate::properties::henry_lookup(key).is_some() {
        return Some(true);
    }
    let water = pure_vapour_pressure_kpa(SOLVENT, t_kelvin)?;
    match pure_vapour_pressure_kpa(key, t_kelvin) {
        Some(p) => Some(p >= LEAVES_WITH_WATER_RATIO * water),
        // A liquid with no boiling point on record (lactic and phosphoric
        // acid): nothing says it can leave, so it is kept, as its liquid.
        None if data.standard_phase == Phase::Liquid && !data.formula.ends_with("(aq)") => {
            Some(false)
        }
        None => None,
    }
}

/// Neutral solutes that are not solids either leave with the water or stay
/// in the dish as their own liquid; none is left dissolved in nothing.
fn settle_molecular_liquids(vessel: &mut Vessel, events: &mut Vec<Event>) {
    let t = vessel.temperature.0;
    let settled: Vec<(SpeciesId, f64, bool)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| {
            let key = p.species.0.as_str();
            if key == SOLVENT || key.ends_with("(aq)") || species::is_acid_base_basis(key) {
                return None;
            }
            if formula_of(key)?.charge.abs() > 1e-9 {
                return None;
            }
            Some((p.species.clone(), p.moles.0, leaves_with_the_water(key, t)?))
        })
        .collect();
    for (species, amount, leaves) in settled {
        let removed = vessel.withdraw_phase(&species, Moles(amount), Phase::Aqueous);
        if leaves {
            crate::gas_boundary::release(vessel, species, removed, events);
        } else {
            vessel.deposit(species, removed, Phase::Liquid);
        }
    }
}

/// Liquids mixed with or lying on the water that is now gone, and that are
/// volatile enough to have gone with it ([`leaves_with_the_water`]).
pub fn release_volatile_liquids(vessel: &mut Vessel, events: &mut Vec<Event>) {
    let t = vessel.temperature.0;
    let leaving: Vec<(SpeciesId, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid && p.moles.0 > TRACE && p.species.0 != SOLVENT)
        .filter(|p| leaves_with_the_water(&p.species.0, t) == Some(true))
        .map(|p| (p.species.clone(), p.moles.0))
        .collect();
    for (species, amount) in leaving {
        let removed = vessel.withdraw_phase(&species, Moles(amount), Phase::Liquid);
        crate::gas_boundary::release(vessel, species, removed, events);
    }
}

/// Remaining aqueous gas molecules (`CO2(aq)` etc.) leave to the gas
/// boundary when the last water is removed instead of staying filed aqueous.
fn vent_dissolved_gases(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut moved = false;
    let vented: Vec<(String, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| {
            let key = p.species.0.as_str();
            let gas_key = key.strip_suffix("(aq)")?;
            let data = species::lookup(&SpeciesId::new(gas_key))?;
            (data.standard_phase == Phase::Gas).then(|| (gas_key.to_string(), p.moles.0))
        })
        .collect();
    for (key, amount) in vented {
        let sid = SpeciesId::new(key.as_str());
        let aq_key = format!("{key}(aq)");
        let removed = vessel
            .withdraw_phase(&SpeciesId::new(&aq_key), Moles(amount), Phase::Aqueous)
            .0;
        if removed > TRACE {
            crate::gas_boundary::release(vessel, sid, Moles(removed), events);
            moved = true;
        }
    }
    moved
}

fn carbonate_protons_needed(key: &str) -> Option<f64> {
    let f = formula_of(key)?;
    let c = *f.counts.get("C")?;
    let o = *f.counts.get("O")?;
    if (c - 1.0).abs() > 1e-9 || (o - 3.0).abs() > 1e-9 {
        return None;
    }
    let h = f.counts.get("H").copied().unwrap_or(0.0);
    if f.charge > -0.5 || f.charge < -2.5 || (h - (2.0 + f.charge)).abs() > 1e-9 {
        return None;
    }
    Some(-f.charge)
}

/// A dry, hot residue cannot keep free protons paired with chloride or
/// carbonate as aqueous ions. Re-form the acids that hold one proton and
/// neutralise acid/carbonate to CO2 + water vapour; only genuinely
/// undecidable reciprocal salt mixtures remain stranded.
fn neutralise_dry_acidity(
    vessel: &mut Vessel,
    events: &mut Vec<Event>,
    booked: &mut Vec<&'static str>,
) -> bool {
    let mut moved = false;
    let h_key = SpeciesId::new("H+");
    let amount_of = |v: &Vessel, key: &str| -> f64 {
        v.contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.species.0 == key)
            .map(|p| p.moles.0)
            .sum()
    };
    // Acids of one proton first (HCl, HBr, HNO3, acetic, lactic...).
    let acids: Vec<String> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| {
            let key = p.species.0.as_str();
            if species::is_acid_base_basis(key) || carbonate_protons_needed(key).is_some() {
                return None;
            }
            acid_gas_for(key).map(|_| key.to_string())
        })
        .collect();
    for anion in acids {
        let Some(acid) = acid_gas_for(&anion) else {
            continue;
        };
        let h = amount_of(vessel, "H+");
        let a = amount_of(vessel, &anion);
        let n = h.min(a);
        if n <= TRACE {
            continue;
        }
        vessel.withdraw_phase(&h_key, Moles(n), Phase::Aqueous);
        vessel.withdraw_phase(&SpeciesId::new(&anion), Moles(n), Phase::Aqueous);
        // The re-formed acid is an ordinary neutral solute: the pass that
        // follows lets it leave or keeps it as its liquid.
        vessel.deposit(SpeciesId::new(acid), Moles(n), Phase::Aqueous);
        moved = true;
    }
    // Non-volatile acid anions whose fully protonated neutral acid is a
    // registry solid (citrate -> citric acid, for example). This is the
    // exact-formula counterpart of the volatile-acid path above and keeps
    // the residue at the room-condition solid the registry names.
    let acid_anions: Vec<String> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| {
            let key = p.species.0.as_str();
            if species::is_acid_base_basis(key) || carbonate_protons_needed(key).is_some() {
                return None;
            }
            acid_gas_for(key).is_none().then(|| key.to_string())
        })
        .collect();
    for anion in acid_anions {
        let Some((acid_solid, protons)) = solid_acid_for(&anion) else {
            continue;
        };
        let h = amount_of(vessel, "H+");
        let a = amount_of(vessel, &anion);
        let n = a.min(h / protons);
        if n <= TRACE {
            continue;
        }
        vessel.withdraw_phase(&h_key, Moles(n * protons), Phase::Aqueous);
        vessel.withdraw_phase(&SpeciesId::new(anion.as_str()), Moles(n), Phase::Aqueous);
        let sid = SpeciesId::new(acid_solid);
        vessel.deposit(sid.clone(), Moles(n), Phase::Solid);
        events.push(Event::Precipitated {
            vessel: vessel.id,
            species: sid,
            moles: Moles(n),
            dry: false,
        });
        if let Some(data) = species::lookup(&SpeciesId::new(acid_solid)) {
            if !booked.contains(&data.name) {
                booked.push(data.name);
            }
        }
        moved = true;
    }
    // Acid + bicarbonate/carbonate -> CO2(g) + H2O(g).
    let carbonates: Vec<(String, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| {
            let needed = carbonate_protons_needed(&p.species.0)?;
            (needed > 0.0).then(|| (p.species.0.clone(), needed))
        })
        .collect();
    for (anion, needed) in carbonates {
        let h = amount_of(vessel, "H+");
        let a = amount_of(vessel, &anion);
        let n = a.min(h / needed);
        if n <= TRACE {
            continue;
        }
        vessel.withdraw_phase(&h_key, Moles(n * needed), Phase::Aqueous);
        vessel.withdraw_phase(&SpeciesId::new(&anion), Moles(n), Phase::Aqueous);
        crate::gas_boundary::release(vessel, SpeciesId::new("CO2"), Moles(n), events);
        crate::gas_boundary::release(vessel, SpeciesId::new("water"), Moles(n), events);
        moved = true;
    }
    // Residual acid/base neutralisation (H+ + OH- -> water vapour).
    let h = amount_of(vessel, "H+");
    let oh = amount_of(vessel, "OH-");
    let n = h.min(oh);
    if n > TRACE {
        vessel.withdraw_phase(&h_key, Moles(n), Phase::Aqueous);
        vessel.withdraw_phase(&SpeciesId::new("OH-"), Moles(n), Phase::Aqueous);
        crate::gas_boundary::release(vessel, SpeciesId::new("water"), Moles(n), events);
        moved = true;
    }
    moved
}

/// The reverse of [`protonate_neutral_bases`]: a cation that is a protonated
/// volatile base gives its proton to the free base left beside it and leaves
/// as the gas, NH4+ + OH- -> NH3 + H2O. Ammonia solution dries to nothing,
/// and alkali drives ammonia out of any ammonium salt.
fn free_volatile_bases(vessel: &mut Vessel, events: &mut Vec<Event>) {
    let amount = |v: &Vessel, key: &str| -> f64 {
        v.contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.species.0 == key)
            .map(|p| p.moles.0)
            .sum()
    };
    let gases: Vec<(&'static str, &'static str, f64)> = species::all_species()
        .iter()
        .filter(|data| {
            data.standard_phase == Phase::Gas
                || leaves_with_the_water(data.key, vessel.temperature.0) == Some(true)
        })
        .filter_map(|data| {
            protonated_cation_for(data.key).map(|(cation, protons)| (data.key, cation, protons))
        })
        .filter(|(_, cation, _)| amount(vessel, cation) > TRACE)
        .collect();
    for (gas, cation, protons) in gases {
        for base in ["OH-", species::BASE_EQUIVALENTS] {
            let n = amount(vessel, cation).min(amount(vessel, base) / protons);
            if n <= TRACE {
                continue;
            }
            vessel.withdraw_phase(&SpeciesId::new(cation), Moles(n), Phase::Aqueous);
            vessel.withdraw_phase(&SpeciesId::new(base), Moles(n * protons), Phase::Aqueous);
            crate::gas_boundary::release(vessel, SpeciesId::new(gas), Moles(n), events);
            crate::gas_boundary::release(
                vessel,
                SpeciesId::new(SOLVENT),
                Moles(n * protons),
                events,
            );
        }
    }
}

/// What [`crystallise_to_dryness`] did.
#[derive(Debug, Default)]
pub struct DryResidue {
    /// Events describing every solid booked.
    pub events: Vec<Event>,
    /// Display names of the solutes still filed aqueous afterwards: the
    /// ones whose solid is not decidable, or not in the registry.
    pub stranded: Vec<&'static str>,
}

fn dissolved(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

/// The aqueous species one proton short of `key`, by exact formula.
/// Hydrosulfide keeps its proton: it is a weaker acid than water.
fn conjugate_base_of(key: &str) -> Option<&'static str> {
    if key == "HS-" {
        return None;
    }
    let acid = formula_of(key)?;
    let mut target = acid.counts.clone();
    let hydrogen = target.get_mut("H")?;
    *hydrogen -= 1.0;
    if *hydrogen < 1e-9 {
        target.remove("H");
    }
    species::all_species().iter().find_map(|candidate| {
        if candidate.standard_phase != Phase::Aqueous {
            return None;
        }
        let f = parse_formula(candidate.formula).ok()?;
        ((f.charge - acid.charge + 1.0).abs() <= 1e-9 && same_counts(&f, &target))
            .then_some(candidate.key)
    })
}

/// A base takes the protons it can still take as the last water goes:
/// HCO3- + OH- -> CO3-2 + H2O. In water the two stand side by side.
fn spend_base_on_weak_acids(vessel: &mut Vessel, events: &mut Vec<Event>) {
    const MOST_PROTONS: usize = 3;
    for _ in 0..MOST_PROTONS {
        let acids: Vec<(SpeciesId, &'static str)> = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
            .filter(|p| p.species.0 != SOLVENT && !species::is_acid_base_basis(&p.species.0))
            .filter_map(|p| Some((p.species.clone(), conjugate_base_of(&p.species.0)?)))
            .collect();
        for (acid, conjugate) in acids {
            for base in ["OH-", species::BASE_EQUIVALENTS] {
                let n = dissolved(vessel, &acid.0).min(dissolved(vessel, base));
                if n <= TRACE {
                    continue;
                }
                vessel.withdraw_phase(&acid, Moles(n), Phase::Aqueous);
                vessel.withdraw_phase(&SpeciesId::new(base), Moles(n), Phase::Aqueous);
                vessel.deposit(SpeciesId::new(conjugate), Moles(n), Phase::Aqueous);
                crate::gas_boundary::release(vessel, SpeciesId::new(SOLVENT), Moles(n), events);
            }
        }
    }
}

/// Double salts and the two single ones they are made of. Joining releases
/// free energy, 58.7 and 59 kJ for two moles by the NBS tables, so the last
/// drop of water leaves burnt alum and not a mixture of sulfates.
const DOUBLE_SALTS: &[(&str, &str, &str, &str)] = &[
    (
        "KAl(SO4)2",
        "K2SO4",
        "Al2(SO4)3",
        "K₂SO₄ + Al₂(SO₄)₃ → 2 KAl(SO₄)₂",
    ),
    (
        "NH4Al(SO4)2",
        "(NH4)2SO4",
        "Al2(SO4)3",
        "(NH₄)₂SO₄ + Al₂(SO₄)₃ → 2 NH₄Al(SO₄)₂",
    ),
];

/// The solids that lay together in the last of the water join to a double
/// salt, two formula units from one of each.
fn join_double_salts(vessel: &mut Vessel, events: &mut Vec<Event>, booked: &mut Vec<&'static str>) {
    for (double, first, second, equation) in DOUBLE_SALTS {
        let solid = |vessel: &Vessel, key: &str| -> f64 {
            let lots = vessel.contents.iter();
            lots.filter(|p| p.phase == Phase::Solid && p.species.0 == key)
                .map(|p| p.moles.0)
                .sum()
        };
        let units = solid(vessel, first).min(solid(vessel, second));
        if units <= 1e-9 {
            continue;
        }
        for key in [first, second] {
            vessel.withdraw_phase(&SpeciesId::new(*key), Moles(units), Phase::Solid);
        }
        let made = SpeciesId::new(*double);
        vessel.deposit(made.clone(), Moles(2.0 * units), Phase::Solid);
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: (*equation).to_string(),
        });
        events.push(Event::Precipitated {
            vessel: vessel.id,
            species: made,
            moles: Moles(2.0 * units),
            dry: true,
        });
        let name = |key: &str| species::lookup_key(key).map(|data| data.name);
        booked.retain(|b| {
            [first, second]
                .iter()
                .all(|key| name(key) != Some(*b) || solid(vessel, key) > TRACE)
        });
        booked.extend(name(double));
    }
}

/// Salts that took up water as they dissolved give it back:
/// 2 Na+ + 2 H3BO3 + 2 H2BO3- -> Na2B4O7 + 5 H2O.
fn rejoin_salts_that_took_up_water(vessel: &mut Vessel, out: &mut DryResidue) -> Vec<&'static str> {
    let mut booked = Vec::new();
    for row in crate::solubility::rows() {
        if row.takes_up_water <= 0.0 {
            continue;
        }
        let units = row
            .ions
            .iter()
            .map(|(ion, count)| dissolved(vessel, ion) / count)
            .fold(f64::INFINITY, f64::min);
        if !units.is_finite() || units <= TRACE {
            continue;
        }
        for (ion, count) in &row.ions {
            vessel.withdraw_phase(&SpeciesId::new(ion), Moles(units * count), Phase::Aqueous);
        }
        let water = Moles(units * row.takes_up_water);
        crate::gas_boundary::release(vessel, SpeciesId::new(SOLVENT), water, &mut out.events);
        let salt = SpeciesId::new(row.dissolves.as_str());
        vessel.deposit(salt.clone(), Moles(units), Phase::Solid);
        out.events.push(Event::Precipitated {
            vessel: vessel.id,
            species: salt.clone(),
            moles: Moles(units),
            dry: false,
        });
        booked.extend(species::lookup(&salt).map(|data| data.name));
    }
    booked
}

/// Whether what is dissolved is a strong base, alone or with salts and
/// molecules that have no proton left for it. Only there do the base
/// equivalents count hydroxide ions; beside an aluminate they are a share
/// of it. The same holds beside a single cation, whichever it is: with no
/// other base there, its charge leaves nothing else for them to be. A nitrate
/// that lost some acid to the steam dries to nitrate and hydroxide.
fn is_plain_lye(vessel: &Vessel) -> bool {
    const STRONG_BASES: &[&str] = &[
        "Li+", "Na+", "K+", "Rb+", "Cs+", "Mg+2", "Ca+2", "Sr+2", "Ba+2",
    ];
    let dissolved = || {
        vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
            .map(|p| p.species.0.as_str())
    };
    let mut metals = dissolved().filter(|key| {
        !species::is_acid_base_basis(key)
            && *key != "NH4+"
            && formula_of(key).is_some_and(|f| f.charge > 0.0)
    });
    let first = metals.next();
    let lone = first.filter(|first| metals.all(|key| key == *first));
    dissolved().all(|key| {
        if species::is_acid_base_basis(key) {
            return key != "H+";
        }
        STRONG_BASES.contains(&key)
            || lone == Some(key)
            || formula_of(key).is_some_and(|f| {
                f.charge <= 0.0
                    && f.counts
                        .keys()
                        .all(|element| crate::flame::NONMETALS.contains(&element.as_str()))
                    && conjugate_base_of(key).is_none()
            })
    })
}

/// What a vessel is left with whose water has just been taken from it, if that
/// was the last liquid in it: marks dry, solids form, and what cannot be
/// decided is named.
///
/// Only a pass that took the water may ask. "There is no water and something
/// is still filed as dissolved" looks like a stranded solution and is not
/// always one: a kneaded dough holds its water in the flour and pours none
/// into the beaker, so a fermentation product filed aqueous beside it would
/// be called stranded with nothing wrong. `evaporate` and the clock on which
/// an open vessel dries ([`crate::drying`]) come here; the boiling branch of
/// [`crate::solve::StateEquilibrator`] says the same sentence.
///
/// The residue a dry dish can only form is booked first: a common-ion residue
/// is decidable, and a molecular solute is its own solid. Only what is left
/// after that is named stranded.
pub(crate) fn left_dry(vessel: &mut Vessel, events: &mut Vec<Event>) {
    let wet = vessel.moles_of(&SpeciesId::new(SOLVENT)).0 > 0.0
        || vessel.contents.iter().any(|p| p.phase == Phase::Liquid);
    if wet {
        return;
    }
    let id = vessel.id;
    if let Some(mark) = vessel.lemon_paper_mark.as_mut() {
        if !mark.dry {
            mark.dry = true;
            events.push(Event::LemonPaperDried { vessel: id });
        }
    }
    let residue = crystallise_to_dryness(vessel);
    events.extend(residue.events);
    events.extend(residue_heat_capacity_event(vessel));
    if !residue.stranded.is_empty() {
        events.push(Event::not_modeled(
            id,
            crate::ops::NotModelledCause::NoSolver,
            crate::solve::stranded_solutes(&residue.stranded),
        ));
    }
}

/// Book the residue of a vessel whose solvent has just left.
///
/// Called only by the passes that removed the water ([`left_dry`], and
/// the boiling branch of [`crate::solve::StateEquilibrator`]), for the
/// reason [`crate::solve::stranded_solutes`] gives: only they know the water
/// LEFT rather than never having been there.
pub fn crystallise_to_dryness(vessel: &mut Vessel) -> DryResidue {
    let mut out = DryResidue::default();
    let id = vessel.id;
    let mut booked: Vec<&'static str> = Vec::new();

    // 0. What water had taken apart further than into ions.
    spend_base_on_weak_acids(vessel, &mut out.events);
    booked.extend(rejoin_salts_that_took_up_water(vessel, &mut out));

    // Aqueous inventory by species (a species may sit in several lots).
    let mut aqueous: Vec<(String, f64)> = Vec::new();
    for p in &vessel.contents {
        if p.phase != Phase::Aqueous || p.species.0 == SOLVENT || p.moles.0 <= TRACE {
            continue;
        }
        match aqueous.iter_mut().find(|(k, _)| *k == p.species.0) {
            Some((_, n)) => *n += p.moles.0,
            None => aqueous.push((p.species.0.clone(), p.moles.0)),
        }
    }

    // 1. Neutral molecular solutes that are solids at room conditions.
    for (key, n) in &aqueous {
        // The acid/base basis (H+, OH-, base equivalents) is an analytical
        // coordinate, not an amount of free acid or base: pairing it would
        // invent a hydroxide or an acid salt. It is left stranded.
        if species::is_acid_base_basis(key) {
            continue;
        }
        let Some(f) = formula_of(key) else { continue };
        if f.charge.abs() <= 1e-9 {
            if let Some(data) = species::lookup(&SpeciesId::new(key)) {
                if data.standard_phase == Phase::Solid && !crate::phase_route::is_condensed_gas(key)
                {
                    let sid = SpeciesId::new(key.as_str());
                    let moved = vessel.withdraw_phase(&sid, Moles(*n), Phase::Aqueous);
                    vessel.deposit(sid.clone(), moved, Phase::Solid);
                    out.events.push(Event::Precipitated {
                        vessel: id,
                        species: sid,
                        moles: moved,
                        dry: false,
                    });
                    booked.push(data.name);
                }
            }
        }
    }

    // Neutral bases that have an exact protonated cation in the registry
    // are converted before pairing, so acid + ammonia dries to ammonium
    // sulfate rather than stranding neutral ammonia beside the acid.
    protonate_neutral_bases(vessel);
    free_volatile_bases(vessel, &mut out.events);

    // 2. Ions, across a common ion only (re-read after protonation).
    let lye = is_plain_lye(vessel);
    let mut cations: Vec<(String, f64)> = Vec::new();
    let mut anions: Vec<(String, f64)> = Vec::new();
    for p in &vessel.contents {
        if p.phase != Phase::Aqueous || p.species.0 == SOLVENT || p.moles.0 <= TRACE {
            continue;
        }
        let key = p.species.0.as_str();
        if species::is_acid_base_basis(key) && !(lye && key != "H+") {
            continue;
        }
        let Some(f) = formula_of(key) else { continue };
        if f.charge > 0.0 {
            if let Some(row) = cations.iter_mut().find(|(k, _)| k == key) {
                row.1 += p.moles.0;
            } else {
                cations.push((key.to_string(), p.moles.0));
            }
        } else if f.charge < 0.0 {
            if let Some(row) = anions.iter_mut().find(|(k, _)| k == key) {
                row.1 += p.moles.0;
            } else {
                anions.push((key.to_string(), p.moles.0));
            }
        }
    }
    let (shared, partners, shared_is_cation) = match (cations.len(), anions.len()) {
        (1, n) if n >= 1 => (cations[0].clone(), anions.clone(), true),
        (n, 1) if n >= 1 => (anions[0].clone(), cations.clone(), false),
        _ => (Default::default(), Vec::new(), false),
    };
    // (salt, units, partner key, partner moles used, shared moles used)
    let mut plan: Vec<(&'static str, f64, String, f64, f64)> = Vec::new();
    for (partner, n_partner) in &partners {
        let pair = if shared_is_cation {
            salt_of(&shared.0, partner).map(|(s, nc, na)| (s, na, nc))
        } else {
            salt_of(partner, &shared.0)
        };
        // `pair` is (salt, partner count, shared count) per formula unit.
        let Some((salt, per_partner, per_shared)) = pair else {
            continue;
        };
        let units = n_partner / per_partner;
        plan.push((salt, units, partner.clone(), *n_partner, units * per_shared));
    }
    let need: f64 = plan.iter().map(|row| row.4).sum();
    if need > TRACE {
        // The shared ion is the scarcer side only when something else (H⁺,
        // OH⁻, an unpaired ion) carried part of the charge; then every salt
        // is scaled back together rather than one being starved.
        let scale = (shared.1 / need).min(1.0);
        for (salt, units, partner, used_partner, used_shared) in plan {
            let units = units * scale;
            if units <= TRACE {
                continue;
            }
            vessel.withdraw_phase(
                &SpeciesId::new(partner.as_str()),
                Moles(used_partner * scale),
                Phase::Aqueous,
            );
            vessel.withdraw_phase(
                &SpeciesId::new(shared.0.as_str()),
                Moles(used_shared * scale),
                Phase::Aqueous,
            );
            let sid = SpeciesId::new(salt);
            vessel.deposit(sid.clone(), Moles(units), Phase::Solid);
            out.events.push(Event::Precipitated {
                vessel: id,
                species: sid,
                moles: Moles(units),
                dry: false,
            });
            if let Some(data) = species::lookup(&SpeciesId::new(salt)) {
                booked.push(data.name);
            }
        }
    }

    vent_dissolved_gases(vessel, &mut out.events);
    neutralise_dry_acidity(vessel, &mut out.events, &mut booked);
    settle_molecular_liquids(vessel, &mut out.events);
    join_double_salts(vessel, &mut out.events, &mut booked);
    // The rounding left over from a pairing is no ion in a dry dish.
    vessel
        .contents
        .retain(|p| p.phase != Phase::Aqueous || p.moles.0 > TRACE);

    if !booked.is_empty() {
        out.events.push(Event::not_modeled(
            id,
            NotModelledCause::ModelBoundary,
            dry_residue_note(&booked),
        ));
    }
    out.stranded = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| species::lookup(&p.species).map(|d| d.name))
        .collect();
    out
}

/// The typed boundary for a dry vessel whose remaining dissolved portions
/// are charged a Kopp's-rule heat capacity (`vessel::residue_molar`), or
/// `None` when nothing is estimated. Said by the same two passes that name
/// stranded solutes, after the decidable residue has been booked.
pub fn residue_heat_capacity_event(vessel: &Vessel) -> Option<Event> {
    let dry = vessel.solvent_gone();
    let mut estimated: Vec<&'static str> = Vec::new();
    for p in &vessel.contents {
        if p.moles.0 <= TRACE {
            continue;
        }
        if let Some(data) = species::lookup(&p.species) {
            if crate::vessel::residue_molar(data, p.phase, dry).is_some()
                && !estimated.contains(&data.name)
            {
                estimated.push(data.name);
            }
        }
    }
    (!estimated.is_empty()).then(|| {
        Event::not_modeled(
            vessel.id,
            NotModelledCause::ModelBoundary,
            residue_heat_capacity_note(&estimated),
        )
    })
}

/// The typed boundary for a vessel holding a solid whose heat capacity is
/// Kopp's-rule estimated because the registry has no reviewed figure for
/// it (`heat_capacity::estimated_solid_heat_capacity`), or `None` when no
/// such solid is present. Said wherever such a solid takes part in a heat
/// balance (heating, cooling).
pub fn estimated_heat_capacity_event(vessel: &Vessel) -> Option<Event> {
    let mut estimated: Vec<&'static str> = Vec::new();
    for p in &vessel.contents {
        if p.moles.0 <= TRACE {
            continue;
        }
        if let Some(data) = species::lookup(&p.species) {
            if crate::heat_capacity::estimated_solid_heat_capacity(data, p.phase).is_some()
                && !estimated.contains(&data.name)
            {
                estimated.push(data.name);
            }
        }
    }
    (!estimated.is_empty()).then(|| {
        Event::not_modeled(
            vessel.id,
            NotModelledCause::ModelBoundary,
            estimated_heat_capacity_note(&estimated),
        )
    })
}

/// The boundary a solid charged by Kopp's rule carries.
pub fn estimated_heat_capacity_note(names: &[&str]) -> Phrase {
    Phrase::new(
        "not-modeled.kopp-estimated-heat-capacity",
        "no measured heat capacity is tabulated for {names}, so its share of this heat balance uses an estimate by Kopp's rule (the sum of tabulated atomic contributions, Kopp 1865); the temperature reached is approximate to that extent",
        vec![(
            "names".to_string(),
            Slot::terms("species", names.iter().copied()),
        )],
    )
}

/// The boundary a dry residue charged by Kopp's rule carries.
pub fn residue_heat_capacity_note(names: &[&str]) -> Phrase {
    Phrase::new(
        "not-modeled.dry-residue-kopp-heat-capacity",
        "with the water gone, {names} are warmed as the solid residue they are, at a heat capacity estimated by Kopp's rule (the sum of tabulated atomic contributions, Kopp 1865) rather than a measured value; heat the residue cannot hold below the source's temperature is reported undelivered",
        vec![(
            "names".to_string(),
            Slot::terms("species", names.iter().copied()),
        )],
    )
}

/// The boundary every booked dry residue carries.
pub fn dry_residue_note(names: &[&str]) -> Phrase {
    Phrase::new(
        "not-modeled.dry-residue-anhydrous",
        "the dry residue is booked as {names}: a dissolved molecule dries to its own solid, and ions that share one common partner can form only these salts; the residue is booked anhydrous, so any water of crystallisation a real dish keeps and the heat of crystallisation at dryness are not modelled",
        vec![(
            "names".to_string(),
            Slot::terms("species", names.iter().copied()),
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Kelvin;
    use crate::VesselId;

    const ROOM: f64 = 298.15;

    fn dish(solutes: &[(&str, f64)]) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "dish");
        v.temperature = Kelvin(ROOM);
        for (key, n) in solutes {
            v.deposit(SpeciesId::new(key), Moles(*n), Phase::Aqueous);
        }
        v
    }

    fn held(v: &Vessel, key: &str, phase: Phase) -> f64 {
        v.contents
            .iter()
            .filter(|p| p.species.0 == key && p.phase == phase)
            .map(|p| p.moles.0)
            .sum()
    }

    fn gone(events: &[Event], key: &str) -> f64 {
        events
            .iter()
            .map(|e| match e {
                Event::GasEvolved { species, moles, .. } if species.0 == key => moles.0,
                _ => 0.0,
            })
            .sum()
    }

    #[test]
    fn vapour_pressures_pass_through_the_rows_and_boiling_points_they_rest_on() {
        // Formic acid, 100 °F row of the same manual, not one of the two used.
        let p = pure_vapour_pressure_kpa("formic_acid", 310.93).unwrap();
        assert!((p / (1.441 * 6.894_757) - 1.0).abs() < 0.05, "{p}");
        for key in ["water", "ethanol", "butan_1_ol"] {
            let boiling = species::lookup_key(key)
                .and_then(|d| d.transitions)
                .and_then(|t| t.boiling_k)
                .unwrap();
            let p = pure_vapour_pressure_kpa(key, boiling).unwrap();
            assert!((p - ATMOSPHERE_KPA).abs() < 1e-9, "{key}: {p}");
        }
    }

    /// Pure liquids at the ends of series over mixtures, by other hands than
    /// the curves: International Critical Tables, vol. III, pp. 290-291, mm of
    /// mercury, and ethanol as D. B. Smith found it (thesis, University of
    /// Aston 1975).
    #[test]
    fn the_curves_meet_what_others_measured() {
        for (key, celsius, mm) in [
            ("methanol", 39.9, 260.7),
            ("methanol", 59.4, 609.3),
            ("ethanol", 25.07, 59.3),
            ("ethanol", 54.80, 278.0),
            ("ethanol", 75.0, 667.0),
            ("propan_1_ol", 30.3, 28.5),
            ("propan_1_ol", 49.9, 90.0),
            ("propan_1_ol", 65.9, 198.8),
            ("propan_1_ol", 79.8, 374.6),
            ("propanone", 25.0, 229.0),
            ("propanone", 45.0, 505.0),
            ("propanone", 60.0, 860.0),
        ] {
            let p = pure_vapour_pressure_kpa(key, celsius + 273.15).unwrap() / MM_HG_KPA;
            assert!(
                (p / mm - 1.0).abs() < 0.04,
                "{key} at {celsius} C: {p}, {mm}"
            );
        }
    }

    /// The curves from the tables of 1928 against data sheets of 1999 (USCG
    /// CHRIS, section 9.25), °F and psi. None of these rows is in the model.
    #[test]
    fn the_curves_meet_the_data_sheets() {
        for (key, fahrenheit, psi) in [
            ("benzene", 80.0, 1.989),
            ("benzene", 160.0, 11.060),
            ("heptane", 80.0, 0.960),
            ("heptane", 160.0, 6.104),
            ("propyl_acetate", 80.0, 0.697),
            ("propyl_acetate", 160.0, 5.183),
            ("propanoic_acid", 80.0, 0.092),
            ("propanoic_acid", 160.0, 1.004),
            ("toluene", 80.0, 0.600),
            ("toluene", 160.0, 4.109),
            ("pentane", 80.0, 10.540),
            ("chloroform", 80.0, 4.124),
            ("cyclohexane", 80.0, 1.978),
            ("Br2", 80.0, 4.436),
            ("ethyl_formate", 80.0, 5.029),
            ("octane", 80.0, 0.305),
        ] {
            let kelvin = (fahrenheit - 32.0) / 1.8 + 273.15;
            let p = pure_vapour_pressure_kpa(key, kelvin).unwrap() / 6.894_757;
            assert!((p / psi - 1.0).abs() < 0.04, "{key}: {p}, {psi} psi");
        }
        // Water, whose heat of vaporisation falls like that of the others.
        let water = pure_vapour_pressure_kpa("water", 298.15).unwrap();
        assert!((water / 3.169 - 1.0).abs() < 0.01, "{water} kPa");
    }

    /// The rule for liquids without a measured pressure, tried on those that
    /// have a curve and no hydroxyl group.
    #[test]
    fn the_rule_for_the_others_comes_near_the_curves() {
        let (mut off, mut tried) = (0.0, 0.0);
        for curve in curves() {
            let associates = ["methanol", "ethanol", "CH3COOH", "ethylene_glycol"]
                .contains(&curve.key.as_str())
                || curve.key.ends_with("_ol")
                || curve.key.ends_with("_acid");
            let (inverse, boiling) = (1.0 / 293.15, 1.0 / curve.boils_k);
            if associates || curve.points[0].0 < inverse || boiling > inverse {
                continue;
            }
            let rule = ln_atmospheres(entropy_at_the_boil(curve.boils_k), curve.boils_k, 293.15);
            let measured = measured_vapour_pressure_kpa(&curve.key, 293.15).unwrap();
            let error = (rule.exp() * ATMOSPHERE_KPA / measured - 1.0).abs();
            assert!(error < 0.18, "{}: {error}", curve.key);
            off += error;
            tried += 1.0;
        }
        assert!(tried > 15.0 && off / tried < 0.08, "{off} over {tried}");
    }

    /// Past its measured range a curve goes on without a step.
    #[test]
    fn a_curve_has_no_step_at_its_ends() {
        for curve in curves() {
            for (inverse, _) in &curve.points {
                let p = |k: f64| pure_vapour_pressure_kpa(&curve.key, k).unwrap();
                let (below, above) = (p(1.0 / inverse - 0.01), p(1.0 / inverse + 0.01));
                assert!(above > below && above / below < 1.003, "{}", curve.key);
            }
        }
    }

    #[test]
    fn volatility_decides_who_leaves_a_drying_dish() {
        for key in [
            "formic_acid",
            "CH3COOH",
            "HCl",
            "HNO3",
            "NH3",
            "ethanol",
            "HBr",
        ] {
            assert_eq!(leaves_with_the_water(key, ROOM), Some(true), "{key}");
        }
        for key in [
            "glycerol",
            "ethylene_glycol",
            "lactic_acid",
            "H3PO4",
            "H2SO4",
            "citric_acid",
        ] {
            assert_eq!(leaves_with_the_water(key, ROOM), Some(false), "{key}");
        }
        assert_eq!(leaves_with_the_water("litmus", ROOM), None);
    }

    #[test]
    fn an_acid_re_formed_from_its_ions_leaves_or_stays_by_the_same_rule() {
        let mut v = dish(&[("CH3COO-", 2e-3), ("H+", 2e-3)]);
        let out = crystallise_to_dryness(&mut v);
        assert!((gone(&out.events, "CH3COOH") - 2e-3).abs() < 1e-12);
        assert!(v.contents.iter().all(|p| p.moles.0 < 1e-12));

        let mut v = dish(&[("lactate", 2e-3), ("H+", 2e-3)]);
        let out = crystallise_to_dryness(&mut v);
        assert_eq!(gone(&out.events, "lactic_acid"), 0.0);
        assert!((held(&v, "lactic_acid", Phase::Liquid) - 2e-3).abs() < 1e-12);
    }

    #[test]
    fn what_leaves_and_what_stays_add_up_to_what_was_dissolved() {
        let mut v = dish(&[("formic_acid", 3e-3), ("glycerol", 1e-3), ("sucrose", 2e-3)]);
        let out = crystallise_to_dryness(&mut v);
        assert!((gone(&out.events, "formic_acid") - 3e-3).abs() < 1e-15);
        assert!((held(&v, "glycerol", Phase::Liquid) - 1e-3).abs() < 1e-15);
        assert!((held(&v, "sucrose", Phase::Solid) - 2e-3).abs() < 1e-15);
        assert!(out.stranded.is_empty(), "{:?}", out.stranded);
    }

    #[test]
    fn a_base_dries_to_its_hydroxide_or_to_the_salt_it_can_still_make() {
        let base = species::BASE_EQUIVALENTS;
        // Lye with table salt in it.
        let mut v = dish(&[("Na+", 5e-3), (base, 3e-3), ("Cl-", 2e-3)]);
        let out = crystallise_to_dryness(&mut v);
        assert!((held(&v, "NaOH", Phase::Solid) - 3e-3).abs() < 1e-12);
        assert!((held(&v, "NaCl", Phase::Solid) - 2e-3).abs() < 1e-12);
        assert!(out.stranded.is_empty(), "{:?}", out.stranded);

        // Washing soda: bicarbonate and base are the carbonate.
        let mut v = dish(&[
            ("Na+", 2e-3),
            ("CO3-2", 9e-4),
            ("HCO3-", 1e-4),
            (base, 1e-4),
        ]);
        let out = crystallise_to_dryness(&mut v);
        assert!((held(&v, "Na2CO3", Phase::Solid) - 1e-3).abs() < 1e-12);
        assert!((gone(&out.events, SOLVENT) - 1e-4).abs() < 1e-12);
        assert!(out.stranded.is_empty(), "{:?}", out.stranded);

        // Beside an aluminate the base is not free hydroxide.
        let mut v = dish(&[("Na+", 2e-3), ("Al+3", 1e-3), (base, 5e-3)]);
        crystallise_to_dryness(&mut v);
        assert_eq!(held(&v, "NaOH", Phase::Solid), 0.0);
    }

    #[test]
    fn borax_dries_to_one_salt_again() {
        let mut v = dish(&[("Na+", 2e-3), ("H3BO3", 2e-3), ("H2BO3-", 2e-3)]);
        let out = crystallise_to_dryness(&mut v);
        assert!((held(&v, "Na2B4O7", Phase::Solid) - 1e-3).abs() < 1e-12);
        assert!((gone(&out.events, SOLVENT) - 5e-3).abs() < 1e-12);
        assert!(v.contents.iter().all(|p| p.phase != Phase::Aqueous));
    }
}
