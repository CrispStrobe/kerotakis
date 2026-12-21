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
//! 3. Everything else — a reciprocal system, an ion with no solid in the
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

/// Co-evaporating volatile neutral molecular liquids with curated
/// vaporisation data and a normal boiling point no higher than about 127 C
/// leave when the water is gone, rather than being reported as dissolved in
/// a dry vessel. Sulfuric acid (bp 608.6 K) and naphthalene (bp 491 K) stay
/// outside this window; acetic acid (bp 391 K), ethanol, methanol, acetone
/// and hexane fall inside it.
fn vent_volatile_molecular_liquids(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    // A paper substrate retains the applied mark's organic residue for the
    // later heating test; drying the sheet does not turn the ink into nothing.
    if crate::paper::is_paper(vessel) {
        return false;
    }
    let vented: Vec<(String, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > TRACE)
        .filter_map(|p| {
            let key = p.species.0.as_str();
            if key == SOLVENT || species::is_acid_base_basis(key) {
                return None;
            }
            let data = species::lookup(&p.species)?;
            let f = parse_formula(data.formula).ok()?;
            if f.charge.abs() > 1e-9 || data.standard_phase != Phase::Liquid {
                return None;
            }
            let boiling = data.transitions?.boiling_k?;
            let volatile =
                boiling <= 400.0 && crate::phase_route::vaporisation_enthalpy(key).is_some();
            volatile.then(|| (key.to_string(), p.moles.0))
        })
        .collect();
    let mut moved = false;
    for (key, amount) in vented {
        let removed = vessel
            .withdraw_phase(&SpeciesId::new(key.as_str()), Moles(amount), Phase::Aqueous)
            .0;
        if removed > TRACE {
            crate::gas_boundary::release(
                vessel,
                SpeciesId::new(key.as_str()),
                Moles(removed),
                events,
            );
            moved = true;
        }
    }
    moved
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
/// carbonate as aqueous ions. Phase-transfer simple volatile acid gases and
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
    // Simple volatile mineral acids first (HCl, HBr, HNO3...).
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
        crate::gas_boundary::release(vessel, SpeciesId::new(acid), Moles(n), events);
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

/// What [`crystallise_to_dryness`] did.
#[derive(Debug, Default)]
pub struct DryResidue {
    /// Events describing every solid booked.
    pub events: Vec<Event>,
    /// Display names of the solutes still filed aqueous afterwards: the
    /// ones whose solid is not decidable, or not in the registry.
    pub stranded: Vec<&'static str>,
}

/// Book the residue of a vessel whose solvent has just left.
///
/// Called only by the two passes that removed the water (`evaporate`, and
/// the boiling branch of [`crate::solve::StateEquilibrator`]), for the
/// reason [`crate::solve::stranded_solutes`] gives: only they know the water
/// LEFT rather than never having been there.
pub fn crystallise_to_dryness(vessel: &mut Vessel) -> DryResidue {
    let mut out = DryResidue::default();
    let id = vessel.id;
    let mut booked: Vec<&'static str> = Vec::new();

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

    // 2. Ions, across a common ion only (re-read after protonation).
    let mut cations: Vec<(String, f64)> = Vec::new();
    let mut anions: Vec<(String, f64)> = Vec::new();
    for p in &vessel.contents {
        if p.phase != Phase::Aqueous || p.species.0 == SOLVENT || p.moles.0 <= TRACE {
            continue;
        }
        let key = p.species.0.as_str();
        if species::is_acid_base_basis(key) {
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
    vent_volatile_molecular_liquids(vessel, &mut out.events);
    neutralise_dry_acidity(vessel, &mut out.events, &mut booked);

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
