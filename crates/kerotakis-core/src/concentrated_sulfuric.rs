//! Concentrated oxidising and dehydrating acids — and hydrogen sulfide
//! oxidised by peroxide.
//!
//! Before this route, a beaker of concentrated H2SO4 was inert: the aqueous
//! model rightly refuses the medium (`not-modeled.concentrated-acid-medium`,
//! water a minority of the liquid), and nothing else claimed it. So sugar did
//! not char, table salt gave no hydrogen chloride, and copper, carbon and
//! sulfur sat unchanged in boiling acid.
//!
//! Every rule is a reaction CLASS driven by data rows, not a list of
//! reactions (see `docs/reaction-routes.md`):
//!
//! * **Dehydration** of every registry carbohydrate, recognised by its
//!   formula class Cn(H2O)m (n ≥ 5, m = n or n − 1: the pentoses, hexoses,
//!   disaccharides and the C6H10O5 unit of starch and cellulose), to carbon
//!   and water, e.g. C12H22O11 → 12 C + 11 H2O. Short Cn(H2O)n formulas
//!   (acetic and lactic acid, formaldehyde) are carboxylic acids or
//!   aldehydes, not carbohydrates, and are excluded by the n ≥ 5 bound.
//! * **Volatile-acid displacement**: a non-volatile strong acid
//!   ([`NONVOLATILE_ACIDS`]) and any solid salt of a volatile acid
//!   ([`VOLATILE_ACIDS`]) give the volatile acid and the acid's (hydrogen)
//!   salt, NaCl + H2SO4 → NaHSO4 + HCl↑, MgCl2 + H2SO4 → MgSO4 + 2 HCl↑,
//!   CH3COONa + H2SO4 → NaHSO4 + CH3COOH. The salt is recognised from the
//!   registry by formula (metal cation + the volatile acid's anion); the
//!   volatile acid leaves as a gas above its normal boiling point.
//! * **Oxidation by the acid's reduction couple** ([`OXIDISING_ACIDS`]):
//!   the acid half (SO4²⁻ + 4 H⁺ + 2 e⁻ → SO2 + 2 H2O; NO3⁻ + 4 H⁺ + 3 e⁻ →
//!   NO + 2 H2O; NO3⁻ + 2 H⁺ + e⁻ → NO2 + H2O) is balanced against each
//!   admitted reductant half (Cu → Cu²⁺; C → CO2; S → SO2) by electron
//!   count, and the protons and the metal's counter-anion are supplied by
//!   the acid itself: Cu + 2 H2SO4 → CuSO4 + SO2↑ + 2 H2O,
//!   3 Cu + 8 HNO3 → 3 Cu(NO3)2 + 2 NO↑ + 4 H2O. The same code serves hot
//!   concentrated sulfuric acid and nitric acid; a row whose acid or
//!   products the registry does not carry yet (nitric acid, NO, NO2) is
//!   dormant and says so with a typed note.
//! * H2S + H2O2 → S↓ + 2 H2O in water.
//!
//! WHAT IS NOT CLAIMED: no rate and no measured yield. The one heat booked
//! is a carbohydrate dehydration's own ΔrH° from NBS formation enthalpies
//! ([`DEHYDRATION_FORMATION_KJ`]); the acid's heat of hydration by the
//! product water is not counted, so the warming is a lower bound.
//! "Concentrated" is the bench's own existing editorial admission boundary
//! (water below half the liquid, [`crate::nonaqueous::AQUEOUS_WATER_FRACTION_FLOOR`]),
//! and the dehydrating and oxidising rows stop where their own product
//! water would carry the acid across that boundary. Sulfuric acid in that
//! medium is far from ideal, so its oxidations are admitted by the medium
//! (concentrated AND hot, [`HOT_ONSET_K`]), not by a Nernst crossing: at
//! unit activity its couple (SO4²⁻/H2SO3, 0.172 V) is below Cu²⁺/Cu
//! (0.3419 V), which is exactly why dilute sulfuric acid leaves copper
//! alone. Nitric acid's couples lie above Cu²⁺/Cu at unit activity, so its
//! aqueous row is admitted by the standard potentials. Every firing says so
//! through a typed `NotYetModeled` event.

use crate::nonaqueous::AQUEOUS_WATER_FRACTION_FLOOR;
use crate::ops::{Event, NotModelledCause};
use crate::phrase::{Phrase, Slot};
use crate::species::Phase;
use crate::stoich::Formula;
use crate::units::Moles;
use crate::vessel::Vessel;
use crate::SpeciesId;
use std::collections::BTreeMap;

mod tables;

pub use tables::*;

// ── medium ───────────────────────────────────────────────────────────

/// Neat (undissolved) acid in the liquid.
fn neat(vessel: &Vessel, acid: &str) -> f64 {
    phase_moles(vessel, acid, &[Phase::Liquid])
}

/// Whether the vessel holds this acid concentrated by the bench's own
/// admission boundary: the liquid acid present and water below
/// [`AQUEOUS_WATER_FRACTION_FLOOR`] of the competing liquids.
///
/// A neat acid with no water at all is the pure-acid medium itself
/// (fuming nitric acid on copper, 2026-11-26). The water-fraction rule
/// cannot say so for a strong acid, because
/// [`crate::nonaqueous::water_fraction_among_solvents`] deliberately keeps
/// a dry strong acid silent (a bottle on its way into a solution); a
/// vessel whose only liquid is the acid is concentrated by any reading.
/// Dry solids never qualify: the acid must be present as a liquid.
fn concentrated_acid(vessel: &Vessel, acid: &str) -> bool {
    neat(vessel, acid) > TRACE
        && (!crate::nonaqueous::aqueous_model_admits(vessel)
            || phase_moles(vessel, "water", &[Phase::Liquid, Phase::Aqueous]) <= TRACE)
}

/// Whether the vessel holds concentrated sulfuric acid.
pub fn concentrated(vessel: &Vessel) -> bool {
    concentrated_acid(vessel, ACID)
}

/// Moles of product water the liquid can take before it crosses the
/// boundary: with water fraction w = W / (W + R), staying below the floor f
/// needs W ≤ R f / (1 − f).
fn water_room(vessel: &Vessel, acid: &str) -> f64 {
    // No solvent fraction at all is a liquid without water: the neat acid
    // itself is the whole liquid.
    let fraction = crate::nonaqueous::water_fraction_among_solvents(vessel).unwrap_or(0.0);
    let water = phase_moles(vessel, "water", &[Phase::Liquid, Phase::Aqueous]);
    let total = if fraction > 0.0 {
        water / fraction
    } else {
        neat(vessel, acid)
    };
    let rest = (total - water).max(0.0);
    let f = AQUEOUS_WATER_FRACTION_FLOOR;
    (rest * f / (1.0 - f) - water).max(0.0)
}

// ── dehydration ──────────────────────────────────────────────────────

/// (carbon, water) per formula unit when `formula` is in the carbohydrate
/// class Cn(H2O)m, n ≥ 5, m ∈ {n − 1, n}.
pub fn carbohydrate_class(formula: &Formula) -> Option<(f64, f64)> {
    if formula.charge != 0.0 || formula.counts.len() != 3 {
        return None;
    }
    let c = *formula.counts.get("C")?;
    let h = *formula.counts.get("H")?;
    let o = *formula.counts.get("O")?;
    let whole = |x: f64| (x - x.round()).abs() < 1e-9;
    if !(whole(c) && whole(o) && (h - 2.0 * o).abs() < 1e-9) {
        return None;
    }
    (c >= 5.0 && (o == c || o == c - 1.0)).then_some((c, o))
}

const DEHYDRATABLE_PHASES: &[Phase] = &[Phase::Solid, Phase::Liquid, Phase::Aqueous];

/// Carbohydrates in the vessel: (key, carbon, water) per formula unit.
fn carbohydrates(vessel: &Vessel) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = Vec::new();
    for p in &vessel.contents {
        if !DEHYDRATABLE_PHASES.contains(&p.phase) || p.moles.0 <= TRACE {
            continue;
        }
        let key = p.species.0.as_str();
        if out.iter().any(|(k, ..)| k == key) {
            continue;
        }
        let Some(data) = crate::species::lookup_key(key) else {
            continue;
        };
        let Ok(f) = crate::stoich::parse_formula(data.formula) else {
            continue;
        };
        if let Some((c, w)) = carbohydrate_class(&f) {
            out.push((key.to_string(), c, w));
        }
    }
    out
}

/// Concentrated acids that dehydrate carbohydrates.
pub const DEHYDRATING_ACIDS: &[&str] = &["H2SO4"];

/// ΔfH° (kJ/mol, 298.15 K, crystalline) of carbohydrates whose
/// dehydration heat is booked, from D. D. Wagman et al., The NBS tables of
/// chemical thermodynamic properties, J. Phys. Chem. Ref. Data 11,
/// Suppl. 2 (1982). C(graphite) is 0 by definition. A carbohydrate
/// without a row chars with no heat, as before.
pub const DEHYDRATION_FORMATION_KJ: &[(&str, f64)] = &[("sucrose", -2226.1), ("glucose", -1273.3)];
/// ΔfH°(H2O, l, 298.15 K), kJ/mol (Wagman 1982).
pub const WATER_LIQUID_FORMATION_KJ: f64 = -285.830;

/// Heat released (J, positive out) by dehydrating `x` mol of `key` to
/// carbon and `water` mol of liquid water per mole, or `None` without a row.
pub fn dehydration_heat_j(key: &str, water: f64, x: f64) -> Option<f64> {
    let (_, h) = DEHYDRATION_FORMATION_KJ.iter().find(|(k, _)| *k == key)?;
    Some(-(water * WATER_LIQUID_FORMATION_KJ - h) * 1000.0 * x)
}

fn dehydrating_acid(vessel: &Vessel) -> Option<&'static str> {
    DEHYDRATING_ACIDS
        .iter()
        .copied()
        .find(|a| concentrated_acid(vessel, a))
}

fn dehydration_extent(vessel: &Vessel, acid: &str, key: &str, water: f64) -> f64 {
    phase_moles(vessel, key, DEHYDRATABLE_PHASES).min(water_room(vessel, acid) / water)
}

// ── volatile-acid displacement ───────────────────────────────────────

/// One displacement found in the vessel.
#[derive(Debug, Clone)]
struct Displacement {
    salt: String,
    acid: &'static str,
    volatile: &'static VolatileAcid,
    /// Per salt unit: acid consumed, product formed, volatile acid released.
    acid_per: f64,
    product: Option<&'static str>,
    product_per: f64,
    released: f64,
    /// The acid's salt that would be written, for a dormant note.
    wanted: String,
}

/// The acid's salt of `metal` (charge `z`): the hydrogen salt (NaHSO4)
/// when the metal takes fewer protons than the acid has, else the neutral
/// salt (Na2SO4, MgSO4). Returns (registry key, metals and acid anions per
/// formula unit), or the formula it looked for.
fn salt_product(
    metal: &str,
    z: f64,
    acid: &Formula,
    anion_key: &str,
    anion: &Formula,
) -> Result<(&'static str, f64, f64), String> {
    let k = acid.counts.get("H").copied().unwrap_or(0.0);
    let q = -anion.charge;
    let mut candidates: Vec<(f64, f64, f64)> = Vec::new(); // (metals, anions, hydrogens)
    if z < k && (k - z - (k - z).round()).abs() < 1e-9 {
        candidates.push((1.0, 1.0, k - z));
    }
    let g = gcd(q.round() as u64, z.round() as u64).max(1) as f64;
    candidates.push((q / g, z / g, 0.0));
    let mut tried = Vec::new();
    for (metals, anions, hydrogens) in candidates {
        let mut counts: BTreeMap<String, f64> = BTreeMap::new();
        for (e, n) in &anion.counts {
            *counts.entry(e.clone()).or_default() += n * anions;
        }
        *counts.entry(metal.to_string()).or_default() += metals;
        if hydrogens > 0.0 {
            *counts.entry("H".to_string()).or_default() += hydrogens;
        }
        if let Some(key) = registry_with_counts(&counts) {
            return Ok((key, metals, anions));
        }
        tried.push(salt_name(metal, metals, hydrogens, anion_key, anions));
    }
    Err(tried.join(" / "))
}

/// A readable formula for a salt the registry lacks (KHSO₄, K₂SO₄).
fn salt_name(metal: &str, metals: f64, hydrogens: f64, anion_key: &str, anions: f64) -> String {
    let count = |n: f64| {
        if (n - 1.0).abs() < 1e-9 {
            String::new()
        } else {
            format!("{}", n.round() as i64)
        }
    };
    let body = anion_key
        .rfind(['+', '-'])
        .map_or(anion_key, |i| &anion_key[..i]);
    let anion = if (anions - 1.0).abs() < 1e-9 {
        body.to_string()
    } else {
        format!("({body}){}", count(anions))
    };
    let h = if hydrogens > 0.0 {
        format!("H{}", count(hydrogens))
    } else {
        String::new()
    };
    crate::halogen_redox::pretty(&format!("{metal}{}{h}{anion}", count(metals)))
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn displacements(vessel: &Vessel) -> Vec<Displacement> {
    let mut out = Vec::new();
    for &(acid, acid_anion, _, _) in NONVOLATILE_ACIDS {
        if !concentrated_acid(vessel, acid) {
            continue;
        }
        let (Some(acid_f), Some(acid_anion_f)) = (formula_of(acid), formula_of(acid_anion)) else {
            continue;
        };
        for p in &vessel.contents {
            if p.phase != Phase::Solid || p.moles.0 <= TRACE {
                continue;
            }
            let key = p.species.0.as_str();
            if out.iter().any(|d: &Displacement| d.salt == key) {
                continue;
            }
            let Some(salt_f) = formula_of(key) else {
                continue;
            };
            for volatile in VOLATILE_ACIDS {
                let Some(anion_f) = formula_of(volatile.anion) else {
                    continue;
                };
                let Some((metal, a, z, b)) = split_salt(&salt_f, &anion_f) else {
                    continue;
                };
                let (product, product_per, acid_per, wanted) =
                    match salt_product(&metal, z, &acid_f, acid_anion, &acid_anion_f) {
                        Ok((salt, metals, anions)) => {
                            (Some(salt), a / metals, a / metals * anions, String::new())
                        }
                        Err(wanted) => (None, 0.0, 0.0, wanted),
                    };
                out.push(Displacement {
                    salt: key.to_string(),
                    acid,
                    volatile,
                    acid_per,
                    product,
                    product_per,
                    released: b,
                    wanted,
                });
                break;
            }
        }
    }
    out
}

fn admitted(d: &Displacement) -> bool {
    d.product.is_some() && in_registry(d.volatile.acid) && !d.volatile.refused
}

fn displacement_extent(vessel: &Vessel, d: &Displacement) -> f64 {
    if !admitted(d) {
        return 0.0;
    }
    phase_moles(vessel, &d.salt, &[Phase::Solid]).min(neat(vessel, d.acid) / d.acid_per)
}

fn volatile_boiling_k(v: &VolatileAcid) -> f64 {
    crate::species::lookup_key(v.acid)
        .and_then(|d| d.transitions)
        .and_then(|t| t.boiling_k)
        .unwrap_or(v.boiling_k)
}

fn whole_scale(values: &[f64]) -> f64 {
    (1..=6)
        .map(f64::from)
        .find(|s| {
            values
                .iter()
                .all(|v| ((s * v) - (s * v).round()).abs() < 1e-9)
        })
        .unwrap_or(1.0)
}

fn displacement_equation(d: &Displacement, gas: bool) -> String {
    let product = d.product.unwrap_or_default();
    let s = whole_scale(&[d.acid_per, d.product_per, d.released]);
    let arrow = if gas { "↑" } else { "" };
    format!(
        "{} + {} → {} + {}{arrow}",
        term(s, &display(&d.salt)),
        term(s * d.acid_per, &display(d.acid)),
        term(s * d.product_per, &display(product)),
        term(s * d.released, &display(d.volatile.acid)),
    )
}

// ── oxidation by the acid ────────────────────────────────────────────

/// One balanced oxidation, per unit of reductant.
#[derive(Debug, Clone)]
pub struct AcidOxidation {
    pub acid: &'static OxidisingAcid,
    pub reductant: &'static AcidReductant,
    /// Acid consumed (as the neutral acid) per reductant.
    pub acid_per: f64,
    /// (key, amount, phase) products per reductant, merged by key; water
    /// is listed last when produced.
    pub products: Vec<(String, f64, Phase)>,
    /// Water consumed per reductant (0 when produced).
    pub water_in: f64,
    /// A product the registry lacks (dormant row).
    pub missing: Option<String>,
}

/// Balance one acid half against one reductant half.
pub fn balance(acid: &'static OxidisingAcid, r: &'static AcidReductant) -> AcidOxidation {
    let q = r.electrons / acid.electrons; // acid halves per reductant
    let anion_q = formula_of(acid.anion).map(|f| -f.charge).unwrap_or(1.0);
    let mut products: Vec<(String, f64, Phase)> = Vec::new();
    let mut missing = None;
    let push =
        |products: &mut Vec<(String, f64, Phase)>, key: &str, n: f64, phase: Phase| match products
            .iter_mut()
            .find(|(k, ..)| k == key)
        {
            Some(slot) => slot.1 += n,
            None => products.push((key.to_string(), n, phase)),
        };
    let mut counter_anions = 0.0;
    match r.oxidised {
        Oxidised::Cation { ion, charge } => {
            counter_anions = charge / anion_q;
            // The metal's salt of the acid anion, found by formula.
            let salt = formula_of(ion)
                .zip(formula_of(acid.anion))
                .and_then(|(c, a)| {
                    let mut counts = c.counts.clone();
                    for (e, n) in a.counts {
                        *counts.entry(e).or_default() += n * counter_anions;
                    }
                    registry_with_counts(&counts)
                });
            match salt {
                Some(key) => {
                    let phase = if acid.medium == Medium::Aqueous {
                        Phase::Aqueous
                    } else {
                        Phase::Solid
                    };
                    push(&mut products, key, 1.0, phase)
                }
                None => {
                    missing = Some(format!(
                        "{}({})",
                        crate::halogen_redox::pretty(ion),
                        crate::halogen_redox::pretty(acid.anion)
                    ))
                }
            }
        }
        Oxidised::Molecule { key, phase } => {
            push(&mut products, key, 1.0, phase);
            if !in_registry(key) {
                missing = Some(key.to_string());
            }
        }
    }
    let reduced_phase = Phase::Gas;
    push(&mut products, acid.reduced, q, reduced_phase);
    if missing.is_none() && !in_registry(acid.reduced) {
        missing = Some(acid.reduced.to_string());
    }
    if missing.is_none() && !in_registry(acid.acid) {
        missing = Some(acid.acid.to_string());
    }
    let water = q * acid.water - r.water_consumed;
    if water > 0.0 {
        push(&mut products, "water", water, Phase::Liquid);
    }
    AcidOxidation {
        acid,
        reductant: r,
        acid_per: q + counter_anions,
        products,
        water_in: (-water).max(0.0),
        missing,
    }
}

/// Every (oxidising acid, reductant) row, balanced.
pub fn acid_oxidations() -> Vec<AcidOxidation> {
    let mut out = Vec::new();
    for acid in OXIDISING_ACIDS {
        for key in acid.reductants {
            if let Some(r) = ACID_REDUCTANTS.iter().find(|r| r.key == *key) {
                out.push(balance(acid, r));
            }
        }
    }
    out
}

/// The reductant couple's standard potential: a metal's from the activity
/// series, a non-metal's from its row.
pub fn reductant_e0(r: &AcidReductant) -> Option<f64> {
    match r.oxidised {
        Oxidised::Cation { ion, .. } => crate::displacement::SERIES
            .iter()
            .find(|c| c.oxidised == ion)
            .map(|c| c.e0_volts),
        Oxidised::Molecule { .. } => r.e0_v,
    }
}

fn medium_admits(vessel: &Vessel, acid: &OxidisingAcid, r: &AcidReductant) -> bool {
    match acid.medium {
        Medium::Concentrated { hot_onset_k } => {
            concentrated_acid(vessel, acid.acid)
                && hot_onset_k.is_none_or(|t| vessel.temperature.0 >= t)
        }
        Medium::Aqueous => {
            phase_moles(vessel, "water", &[Phase::Liquid]) > TRACE
                && crate::nonaqueous::aqueous_model_admits(vessel)
                && reductant_e0(r).is_some_and(|e| acid.e0_v > e)
                && acid_amount(vessel, acid)
                    > DILUTE_NITRIC_ONSET_MOLAL
                        * phase_moles(vessel, "water", &[Phase::Liquid])
                        * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL
        }
    }
}

fn acid_amount(vessel: &Vessel, acid: &OxidisingAcid) -> f64 {
    match acid.medium {
        Medium::Concentrated { .. } => neat(vessel, acid.acid),
        Medium::Aqueous => {
            phase_moles(vessel, acid.acid, &[Phase::Liquid, Phase::Aqueous])
                + dissolved_acid(vessel, acid)
        }
    }
}

/// Acid a solve has already ionised (nitric acid booked as H⁺ + NO₃⁻): the
/// acid's dissolved anion, as far as represented acidity pairs with it. A
/// beaker of dilute nitric acid is the same oxidant after its first solve as
/// before it.
fn dissolved_acid(vessel: &Vessel, acid: &OxidisingAcid) -> f64 {
    let anion = phase_moles(vessel, acid.anion, &[Phase::Aqueous]);
    if anion <= TRACE {
        return 0.0;
    }
    let mut v = vessel.clone();
    v.solute_charge = crate::displacement::solute_charge(&v);
    anion.min(crate::displacement::unspent_acidity(&v).max(0.0))
}

/// Book the ionised acid back as the literal acid so the row can spend it.
fn molecularise_dissolved_acid(vessel: &mut Vessel, acid: &OxidisingAcid) {
    let n = dissolved_acid(vessel, acid);
    if n <= TRACE {
        return;
    }
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
    crate::displacement::consume_acidity(vessel, n);
    withdraw(vessel, acid.anion, n, &[Phase::Aqueous]);
    vessel.deposit(SpeciesId::new(acid.acid), Moles(n), Phase::Aqueous);
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
}

fn oxidation_extent(vessel: &Vessel, row: &AcidOxidation) -> f64 {
    if row.missing.is_some() || !medium_admits(vessel, row.acid, row.reductant) {
        return 0.0;
    }
    let mut x = phase_moles(vessel, row.reductant.key, &[Phase::Solid, Phase::Liquid])
        .min(acid_amount(vessel, row.acid) / row.acid_per);
    if row.water_in > 0.0 {
        x = x.min(phase_moles(vessel, "water", &[Phase::Liquid]) / row.water_in);
    }
    if row.acid.medium == Medium::Aqueous {
        // The attack dies out once the acid is spent down to the floor.
        let litres = phase_moles(vessel, "water", &[Phase::Liquid])
            * crate::constants::WATER_MOLAR_MASS_G_PER_MOL
            / 1000.0;
        let above = acid_amount(vessel, row.acid) - AQUEOUS_ATTACK_MOLAR * litres;
        x = x.min(above.max(0.0) / row.acid_per);
    }
    if let Medium::Concentrated { .. } = row.acid.medium {
        let made = row
            .products
            .iter()
            .find(|(k, ..)| k == "water")
            .map(|(_, n, _)| *n)
            .unwrap_or(0.0);
        if made > 0.0 {
            x = x.min(water_room(vessel, row.acid.acid) / made);
        }
    }
    x
}

/// The smallest whole-number equation for a balanced acid oxidation.
pub fn oxidation_equation(row: &AcidOxidation) -> String {
    let mut values = vec![1.0, row.acid_per, row.water_in];
    values.extend(row.products.iter().map(|(_, n, _)| *n));
    let s = whole_scale(&values);
    let hot = matches!(
        row.acid.medium,
        Medium::Concentrated {
            hot_onset_k: Some(_)
        }
    );
    let mut left = vec![
        term(s, &display(row.reductant.key)),
        term(s * row.acid_per, &display(row.acid.acid)),
    ];
    if row.water_in > 0.0 {
        left.push(term(s * row.water_in, "H₂O"));
    }
    let right: Vec<String> = row
        .products
        .iter()
        .map(|(k, n, phase)| {
            let text = if k == "water" {
                "H₂O".to_string()
            } else {
                display(k)
            };
            let arrow = if *phase == Phase::Gas { "↑" } else { "" };
            term(s * n, &format!("{text}{arrow}"))
        })
        .collect();
    format!(
        "{} {} {}",
        left.join(" + "),
        if hot { "→Δ" } else { "→" },
        right.join(" + ")
    )
}

// ── peroxide on hydrogen sulfide ─────────────────────────────────────

fn peroxide_extent(vessel: &Vessel) -> f64 {
    if phase_moles(vessel, "water", &[Phase::Liquid]) <= TRACE {
        return 0.0;
    }
    phase_moles(vessel, "H2S(aq)", &[Phase::Aqueous]).min(phase_moles(
        vessel,
        "H2O2",
        &[Phase::Liquid, Phase::Aqueous],
    ))
}

/// Whether any row can fire in this vessel now.
pub fn fires(vessel: &Vessel) -> bool {
    if peroxide_extent(vessel) > TRACE {
        return true;
    }
    if let Some(acid) = dehydrating_acid(vessel) {
        if carbohydrates(vessel)
            .iter()
            .any(|(key, _, water)| dehydration_extent(vessel, acid, key, *water) > TRACE)
        {
            return true;
        }
    }
    displacements(vessel)
        .iter()
        .any(|d| displacement_extent(vessel, d) > TRACE)
        || acid_oxidations()
            .iter()
            .any(|row| oxidation_extent(vessel, row) > TRACE)
}

fn withdraw(vessel: &mut Vessel, key: &str, moles: f64, phases: &[Phase]) {
    let id = SpeciesId::new(key);
    let mut left = moles;
    for phase in phases {
        if left <= 0.0 {
            break;
        }
        left -= vessel.withdraw_phase(&id, Moles(left), *phase).0;
    }
}

fn release_gas(vessel: &mut Vessel, key: &str, moles: f64, events: &mut Vec<Event>) {
    let species = SpeciesId::new(key);
    let n = Moles(moles);
    if vessel.retain_gas(species.clone(), n) {
        events.push(Event::GasContained {
            vessel: vessel.id,
            species,
            moles: n,
        });
    } else {
        events.push(Event::GasEvolved {
            vessel: vessel.id,
            species,
            moles: n,
        });
    }
}

fn concentrated_note(vessel: &Vessel) -> Event {
    Event::not_modeled(
        vessel.id,
        NotModelledCause::ModelBoundary,
        Phrase::bare(
            "not-modeled.concentrated-sulfuric-qualitative",
            "this reaction of concentrated sulfuric acid is a qualitative curated route, not calibrated: the textbook stoichiometry is booked to the limiting reagent, the acid counts as concentrated only while water stays below half of the liquid (an editorial boundary, which also ends the dehydration once the product water has diluted it), \"hot\" is an editorial onset at the boiling point of water, and no rate and no measured yield are claimed; a carbohydrate's dehydration releases only its own formation-enthalpy difference (NBS) into the vessel, without the acid's heat of taking up the water",
        ),
    )
}

fn oxidising_acid_note(vessel: &Vessel, acid: &str) -> Event {
    Event::not_modeled(
        vessel.id,
        NotModelledCause::ModelBoundary,
        Phrase::new(
            "not-modeled.oxidising-acid-qualitative",
            "{acid} oxidised the metal or non-metal here by its own reduction couple (CRC standard potentials): the stoichiometry is booked to the limiting reagent with one reduction product, although real mixtures give several, and no rate, no reaction heat and no measured yield are claimed",
            vec![("acid".to_string(), Slot::text(display(acid)))],
        ),
    )
}

fn peroxide_note(vessel: &Vessel) -> Event {
    Event::not_modeled(
        vessel.id,
        NotModelledCause::ModelBoundary,
        Phrase::bare(
            "not-modeled.sulfide-peroxide-qualitative",
            "hydrogen peroxide oxidising dissolved hydrogen sulfide to sulfur is a qualitative curated route, not calibrated: it is booked to completion of the limiting reagent as elemental sulfur, although further oxidation to sulfate is possible, and no rate, no reaction heat and no measured yield are claimed",
        ),
    )
}

fn partly_oxidised_note(vessel: &Vessel, d: &Displacement, halogen: &str) -> Event {
    Event::not_modeled(
        vessel.id,
        NotModelledCause::ModelBoundary,
        Phrase::new(
            "not-modeled.volatile-acid-partly-oxidised",
            "{volatile} set free from {salt} by concentrated {acid} is partly oxidised by the acid to {halogen} and sulfur dioxide; no reviewed split between the two is available, so all of it is booked as {volatile}",
            vec![
                ("volatile".to_string(), Slot::text(display(d.volatile.acid))),
                ("salt".to_string(), Slot::text(display(&d.salt))),
                ("acid".to_string(), Slot::text(display(d.acid))),
                ("halogen".to_string(), Slot::text(display(halogen))),
            ],
        ),
    )
}

/// Typed notes for rows that would fire but cannot be written: a salt whose
/// volatile acid or acid salt the registry lacks, an iodide the acid
/// oxidises instead of displacing, an oxidation whose product is missing.
/// Read by the honesty tail every step (see `halogen_redox::unpriced_notes`).
pub fn dormant_notes(vessel: &Vessel) -> Vec<Event> {
    let mut out = Vec::new();
    for d in displacements(vessel) {
        if admitted(&d) {
            continue;
        }
        if d.volatile.refused {
            out.push(Event::not_modeled(
                vessel.id,
                NotModelledCause::NoReviewedDatum,
                Phrase::new(
                    "not-modeled.volatile-acid-oxidised-instead",
                    "concentrated {acid} oxidises the anion of {salt} (to {halogen}, sulfur dioxide, sulfur and hydrogen sulfide) instead of setting {volatile} free; no reviewed product split is available, so it is left unreacted. That is a gap in the model, not evidence that nothing happens",
                    vec![
                        ("acid".to_string(), Slot::text(display(d.acid))),
                        ("salt".to_string(), Slot::text(display(&d.salt))),
                        (
                            "halogen".to_string(),
                            Slot::text(display(d.volatile.oxidised_to.unwrap_or("I2"))),
                        ),
                        ("volatile".to_string(), Slot::text(display(d.volatile.acid))),
                    ],
                ),
            ));
            continue;
        }
        let missing = if !in_registry(d.volatile.acid) {
            crate::halogen_redox::pretty(d.volatile.acid)
        } else {
            d.wanted.clone()
        };
        out.push(acid_unregistered_note(
            vessel,
            d.acid,
            &display(&d.salt),
            &missing,
        ));
    }
    for row in acid_oxidations() {
        let Some(missing) = &row.missing else {
            continue;
        };
        let present = phase_moles(vessel, row.reductant.key, &[Phase::Solid, Phase::Liquid])
            > TRACE
            && acid_amount(vessel, row.acid) > TRACE;
        if present && medium_admits(vessel, row.acid, row.reductant) {
            out.push(acid_unregistered_note(
                vessel,
                row.acid.acid,
                &display(row.reductant.key),
                missing,
            ));
        }
    }
    out
}

fn acid_unregistered_note(vessel: &Vessel, acid: &str, with: &str, missing: &str) -> Event {
    Event::not_modeled(
        vessel.id,
        NotModelledCause::PhaseNotInRegistry,
        Phrase::new(
            "not-modeled.acid-route-product-unregistered",
            "concentrated {acid} would react with {reactant} here, but the registry has no {product} to write, so it is left unreacted. That is a gap in the model, not evidence that nothing happens",
            vec![
                ("acid".to_string(), Slot::text(display(acid))),
                ("reactant".to_string(), Slot::text(with.to_string())),
                ("product".to_string(), Slot::text(missing.to_string())),
            ],
        ),
    )
}

/// Apply every row to its limiting reagent. Returns whether anything reacted.
pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut concentrated_fired = false;
    let mut peroxide_fired = false;
    let mut oxidising: Vec<&'static str> = Vec::new();

    let x = peroxide_extent(vessel);
    if x > TRACE {
        withdraw(vessel, "H2S(aq)", x, &[Phase::Aqueous]);
        withdraw(vessel, "H2O2", x, &[Phase::Aqueous, Phase::Liquid]);
        vessel.deposit(SpeciesId::new("S"), Moles(x), Phase::Solid);
        vessel.deposit(SpeciesId::new("water"), Moles(2.0 * x), Phase::Liquid);
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: "H₂S + H₂O₂ → S↓ + 2 H₂O".to_string(),
        });
        peroxide_fired = true;
    }

    if let Some(acid) = dehydrating_acid(vessel) {
        for (key, carbon, water) in carbohydrates(vessel) {
            let x = dehydration_extent(vessel, acid, &key, water);
            if x <= TRACE {
                continue;
            }
            withdraw(vessel, &key, x, DEHYDRATABLE_PHASES);
            vessel.deposit(SpeciesId::new("C"), Moles(carbon * x), Phase::Solid);
            vessel.deposit(SpeciesId::new("water"), Moles(water * x), Phase::Liquid);
            if let Some(released) = dehydration_heat_j(&key, water, x) {
                if matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
                    && vessel.heat_capacity() > 0.0
                {
                    let from = vessel.temperature;
                    let to = crate::units::Kelvin(vessel.temperature_after(released));
                    vessel.temperature = to;
                    events.push(Event::TemperatureChanged {
                        vessel: vessel.id,
                        from,
                        to,
                    });
                }
            }
            let formula = crate::species::lookup_key(&key)
                .map(|d| d.formula)
                .unwrap_or(key.as_str());
            events.push(Event::ReactionOccurred {
                vessel: vessel.id,
                equation: format!("{formula} →({}) {carbon} C + {water} H₂O", display(acid)),
            });
            concentrated_fired = true;
        }
    }

    for d in displacements(vessel) {
        let x = displacement_extent(vessel, &d);
        if x <= TRACE {
            continue;
        }
        let product = d.product.expect("admitted displacement has a product");
        withdraw(vessel, &d.salt, x, &[Phase::Solid]);
        withdraw(vessel, d.acid, x * d.acid_per, &[Phase::Liquid]);
        vessel.deposit(
            SpeciesId::new(product),
            Moles(x * d.product_per),
            Phase::Solid,
        );
        let gas = vessel.temperature.0 >= volatile_boiling_k(d.volatile);
        if gas {
            release_gas(vessel, d.volatile.acid, x * d.released, events);
        } else {
            vessel.deposit(
                SpeciesId::new(d.volatile.acid),
                Moles(x * d.released),
                Phase::Liquid,
            );
        }
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: displacement_equation(&d, gas),
        });
        if let Some(halogen) = d.volatile.oxidised_to {
            events.push(partly_oxidised_note(vessel, &d, halogen));
        }
        concentrated_fired = true;
    }

    for row in acid_oxidations() {
        let x = oxidation_extent(vessel, &row);
        if x <= TRACE {
            continue;
        }
        if row.acid.medium == Medium::Aqueous {
            molecularise_dissolved_acid(vessel, row.acid);
        }
        let acid_phases: &[Phase] = match row.acid.medium {
            Medium::Concentrated { .. } => &[Phase::Liquid],
            Medium::Aqueous => &[Phase::Aqueous, Phase::Liquid],
        };
        withdraw(vessel, row.reductant.key, x, &[Phase::Solid, Phase::Liquid]);
        withdraw(vessel, row.acid.acid, row.acid_per * x, acid_phases);
        if row.water_in > 0.0 {
            withdraw(vessel, "water", row.water_in * x, &[Phase::Liquid]);
        }
        for (key, coeff, phase) in &row.products {
            if *phase == Phase::Gas {
                release_gas(vessel, key, coeff * x, events);
            } else {
                vessel.deposit(SpeciesId::new(key.as_str()), Moles(coeff * x), *phase);
            }
        }
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: oxidation_equation(&row),
        });
        if row.acid.acid == "H2SO4" {
            concentrated_fired = true;
        } else if !oxidising.contains(&row.acid.acid) {
            oxidising.push(row.acid.acid);
        }
    }

    if peroxide_fired {
        events.push(peroxide_note(vessel));
    }
    if concentrated_fired {
        events.push(concentrated_note(vessel));
    }
    for acid in &oxidising {
        events.push(oxidising_acid_note(vessel, acid));
    }
    peroxide_fired || concentrated_fired || !oxidising.is_empty()
}

#[cfg(test)]
mod tests;
