//! The aqueous heat balance, as one state-function inventory.
//!
//! Three separate heats used to be charged here, each from its own proxy:
//! neutralisation (from how much the solutes' net charge cancelled),
//! dissolution (from a registry enthalpy, per `Dissolved` event), and the
//! carbonate route (nothing at all, because the neutralisation enthalpy was
//! the wrong number for it and there was no other). They disagreed with each
//! other and with the beaker: baking soda and vinegar came out 0.17 K WARMER
//! in one pouring order and unmoved in the other, for a reaction a child can
//! feel go cold.
//!
//! The cause was never the enthalpies. It was that charge cancellation is
//! not the extent of the acid–carbonate reaction — a proton moves from
//! acetic acid to bicarbonate and the counter-ions stay put, so almost no
//! charge cancels while the whole reaction runs.
//!
//! Enthalpy is a state function, so the fix is not a better proxy but the
//! absence of one. Give every species an enthalpy relative to a single
//! basis, add up what the vessel holds before and after, and the difference
//! is the heat. Order independence is then not a property to test for and
//! hope: it is what a state function *is*.
//!
//! # The basis
//!
//! PHREEQC's master species, at the database's own standard state, are
//! zero. Everything else is measured from there:
//!
//! * an **aqueous species** carries the `SOLUTION_SPECIES` reaction
//!   enthalpy that defines it (`H+ + CO3-2 = HCO3-` → −14.6 kJ/mol);
//! * a **gas** carries the negative of its `PHASES` dissolution enthalpy,
//!   because that reaction is written dissolving *into* the basis;
//! * a **solid** carries the sum of its dissolution products' enthalpies
//!   less the registry's curated enthalpy of dissolution — the products
//!   matter, and getting that wrong is the subtlety this module exists to
//!   not repeat (see [`DISSOCIATION`]);
//! * **free acid and base** are carried by charge, not by portions: the
//!   readback never writes `H⁺` or `OH⁻` back (it would double-count
//!   water's own hydrogen and oxygen), so a solute charge of +q means q
//!   moles of unwritten hydroxide, and −q means that much free acid. `H⁺`
//!   is a master species and contributes nothing; `OH⁻` carries the
//!   database's own +55.81 kJ/mol.
//!
//! # What falls out
//!
//! `H⁺ + OH⁻ → H₂O` is not a special case in here. Neutralising a strong
//! acid with a strong base moves one mole of hydroxide (h = +55.81) to
//! water (h = 0), and the sum returns −55.81 kJ/mol without being asked —
//! the same figure `neutralisation_enthalpy` used to read off the engine.
//! Dissolving the alkali first is the other term of the same sum, so
//! `NaOH(s) + HCl → NaCl + H₂O` comes back as −100.31 kJ/mol, being −44.5
//! of dissolution and −55.81 of neutralisation, without either being
//! computed separately.
//!
//! The volcano comes back at +26.8 kJ/mol endothermic against a literature
//! +25 to +30, and by construction it returns the same number whichever way
//! round the beaker was filled.
//!
//! # Where it declines
//!
//! A species whose amount CHANGED and whose enthalpy this lab does not hold
//! stops the whole balance for that step, by name. A species that merely
//! sits there unpriced does not: it appears identically on both sides and
//! cancels, so an exotic spectator cannot silence the heat of a reaction it
//! took no part in.
//!
//! Declining is the deliberate behaviour and not a gap to be filled with
//! the nearest available number. Charging a plausible enthalpy for the
//! wrong substance is exactly how this went wrong before.

use kerotakis_core::{electrolyte, species, stoich, Phase, Portion, SpeciesId};
use std::collections::BTreeMap;

use crate::{dbindex, derived, dissolution_reference};

mod solid_route;

pub use solid_route::*;

/// A species the balance cannot price, named so the refusal can say which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpriced {
    pub species: String,
    pub why: &'static str,
}

/// A species' enthalpy against the primary basis (`species_basis_h_kj`).
/// A parsed chain that could not be closed declines; a stated enthalpy
/// with no parsed reaction behind it is all the index knows, and is read.
fn basis_enthalpy(idx: &dbindex::DbIndex, key: &str) -> Option<f64> {
    if idx.species_basis_declined.contains(key) {
        return None;
    }
    idx.species_basis_h_kj
        .get(key)
        .or_else(|| idx.species_delta_h_kj.get(key))
        .copied()
}

/// The enthalpy of one aqueous species relative to the master basis.
pub(crate) fn aqueous_enthalpy(key: &str, db_tag: &str) -> Option<f64> {
    let idx = derived::index_for(db_tag);
    // The public ledger spells the conserved ligand physically; its
    // native pseudo-component master is the same reference basis. This
    // must not map metal complexes to the free ligand's zero enthalpy.
    let key = match key {
        "SCN-" => "Thiocyanate-",
        "S2O3-2" => "Thiosulfate-2",
        "ClO3-" => "Chlorate-",
        "ClO4-" => "Perchlorate-",
        "IO3-" => "Iodate-",
        other => other,
    };
    if key == "water" || key == "H2O" {
        return Some(0.0);
    }
    // The registry and the database do not always spell the same substance
    // the same way: `CH3COOH` is `H(Acetate)` in minteq.v4, boric acid is
    // `B(OH)3` in pitzer.dat, and the citrate ion is `Citrate-3`.
    let known = |name: &str| {
        idx.species_delta_h_kj.contains_key(name) || idx.species_element.contains_key(name)
    };
    let split_form = || {
        derived::PROTONATION_SPLITS
            .iter()
            .flat_map(|(_, pairs)| pairs.iter())
            .filter(|(_, registry_name)| *registry_name == key)
            .flat_map(|(db_name, _)| derived::native_spellings(db_name))
            .find(|name| known(name))
    };
    let booked = || {
        idx.masters
            .iter()
            .find(|(element, _)| derived::booking_ion(element) == Some(key))
            .map(|(_, master)| master.species.as_str())
    };
    let key = if known(key) {
        key
    } else {
        // The brines' chromium is chromate only: chromium(III) is not it.
        if derived::stated_element(key).is_some_and(|state| !idx.has_element(state)) {
            return None;
        }
        split_form().or_else(booked).unwrap_or(key)
    };
    // Relative to the primary basis, never to whatever the defining
    // reaction happened to start from (see `species_basis_h_kj`). A
    // species with an enthalpy whose chain cannot be closed declines.
    if let Some(stated) = idx.species_delta_h_kj.get(key) {
        // Where the files have no value they write a zero (minteq.v4 for most
        // of its complexes, pitzer.dat for the borates).
        let measured = (*stated == 0.0).then(|| formation_by_redox(key, Phase::Aqueous, db_tag));
        return measured.flatten().or_else(|| basis_enthalpy(idx, key));
    }
    // A master species is the basis, unless it is another oxidation state of
    // an element whose basis is a different ion.
    let master = |name: &str| {
        crate::dbindex::anchored_enthalpy(name, |ion| aqueous_enthalpy(ion, db_tag)).unwrap_or(0.0)
    };
    idx.species_element.contains_key(key).then(|| master(key))
}

/// A product in a NEW mineral phase fallback needs its own database
/// reference. `species_element` is insufficient: PHREEQC also records
/// Alkalinity pseudo-masters there, which are not zero-enthalpy basis ions.
/// An explicit species reaction heat may price a solid-phase product, but
/// only a real master or water licenses an analytical aqueous equivalent.
fn mineral_product_reference(product: &str, idx: &dbindex::DbIndex) -> Option<(f64, bool)> {
    let genuine_master = idx.masters.values().any(|master| master.species == product);
    let water = product == "H2O";
    let heat = if water {
        0.0
    } else if idx.species_delta_h_kj.contains_key(product) {
        basis_enthalpy(idx, product)?
    } else if genuine_master {
        crate::dbindex::anchored_enthalpy(product, |ion| {
            mineral_product_reference(ion, idx).map(|(price, _)| price)
        })
        .unwrap_or(0.0)
    } else {
        return None;
    };
    heat.is_finite().then_some((heat, water || genuine_master))
}

/// Reference enthalpies for a registry mineral on the exact phase selected
/// by the routed database. `products` is the analytical aqueous equivalent;
/// `solid` additionally reverses the phase's written dissolution reaction.
/// Neither number is a guessed formation heat or a temperature-dependent Cp.
fn mineral_reference(key: &str, db_tag: &str) -> Result<(Option<f64>, f64), Unpriced> {
    let decline = |why: &'static str| Unpriced {
        species: key.to_string(),
        why,
    };
    let Some(derived::DerivedRole::Mineral {
        phase: role_phase, ..
    }) = derived::role(key)
    else {
        return Err(decline("no exact derived mineral owner for this solid"));
    };
    let Some(routed) = derived::phase_in_db(role_phase, db_tag) else {
        return Err(decline("the routed database has no phase for this mineral"));
    };
    if routed != role_phase.as_str() {
        return Err(decline(
            "the routed phase substitutes a different mineral polymorph",
        ));
    }
    let idx = derived::index_for(db_tag);
    let phase = idx
        .phases
        .get(routed)
        .ok_or_else(|| decline("the routed database does not define the selected mineral phase"))?;
    let registry = species::lookup(&SpeciesId::new(key))
        .filter(|row| row.standard_phase == Phase::Solid)
        .ok_or_else(|| decline("the selected mineral has no solid registry identity"))?;
    let (base_formula, hydrate_waters) = dbindex::split_hydrate(registry.formula);
    // The index currently omits written H2O products from phase.products.
    // Until that water has an explicit stoichiometric owner, a hydrate's
    // dissolution heat cannot be balanced by the anhydrous-product check.
    if hydrate_waters != 0.0 || phase.waters != 0.0 {
        return Err(decline(
            "hydration water is not balanced by this mineral reference path",
        ));
    }
    let registry_atoms = dbindex::parse_formula(&base_formula)
        .ok_or_else(|| decline("the registry mineral formula cannot be balanced"))?;
    if phase.is_gas
        || !phase.waters.is_finite()
        || hydrate_waters != phase.waters
        || registry_atoms != phase.composition
        || derived::phase_by_name(routed).is_none_or(|owner| owner.species != key)
        || derived::registry_solid_for(&phase.composition, phase.waters) != Some(key)
    {
        return Err(decline(
            "the selected phase does not exactly match the registry mineral and hydrate",
        ));
    }
    let solid_formula = stoich::parse_formula(&base_formula)
        .map_err(|_| decline("the registry mineral has no physical formula"))?;
    if solid_formula.charge != 0.0 || phase.products.is_empty() {
        return Err(decline(
            "the selected mineral has no neutral, complete dissolution reaction",
        ));
    }
    let dissolution = phase
        .delta_h_kj
        .filter(|value| value.is_finite())
        .ok_or_else(|| {
            decline("the selected routed mineral states no finite reference dissolution enthalpy")
        })?;
    let mut product_atoms = BTreeMap::<String, f64>::new();
    let mut product_charge = 0.0;
    let mut product_enthalpy = 0.0;
    let mut analytical_master_basis = true;
    for (product, coefficient) in &phase.products {
        if !coefficient.is_finite() || *coefficient <= 0.0 {
            return Err(decline(
                "the selected mineral has an invalid dissolution coefficient",
            ));
        }
        let data = species::lookup(&SpeciesId::new(product.as_str()))
            .ok_or_else(|| decline("a dissolution product has no registry formula"))?;
        let formula = stoich::parse_formula(data.formula)
            .map_err(|_| decline("a dissolution product has no physical formula"))?;
        for (element, count) in formula.counts {
            *product_atoms.entry(element).or_default() += coefficient * count;
        }
        product_charge += coefficient * formula.charge;
        let (h, genuine_master_or_water) =
            mineral_product_reference(product, idx).ok_or_else(|| {
                decline("a dissolution product lacks a genuine master or explicit routed enthalpy")
            })?;
        product_enthalpy += coefficient * h;
        // A registry analytical amount denotes the dissociated component,
        // never a native ion pair that happens to share its name. Only a
        // complete master-species/water basis justifies that equivalence.
        analytical_master_basis &= genuine_master_or_water;
    }
    if product_charge.abs() > 1e-12
        || product_atoms
            .keys()
            .any(|key| !registry_atoms.contains_key(key))
        || registry_atoms.iter().any(|(element, amount)| {
            (product_atoms.get(element).copied().unwrap_or(0.0) - amount).abs() > 1e-12
        })
        || !product_enthalpy.is_finite()
    {
        return Err(decline(
            "the routed dissolution products do not balance the mineral formula",
        ));
    }
    let solid = product_enthalpy - dissolution;
    if !solid.is_finite() {
        return Err(decline(
            "the routed mineral reference enthalpy is nonfinite",
        ));
    }
    Ok((analytical_master_basis.then_some(product_enthalpy), solid))
}

/// The enthalpy of one portion's species, kJ/mol, relative to the basis.
pub fn species_enthalpy(key: &str, phase: Phase, db_tag: &str) -> Result<f64, Unpriced> {
    let idx = derived::index_for(db_tag);
    match phase {
        // A gas is priced by where it goes, less what the trip costs —
        // the same rule as a solid, and for the same reason.
        //
        // `delta_h` is the enthalpy of the dissolution reaction AS THE
        // DATABASE WRITES IT, and the databases do not write the same
        // reaction. minteq.v4 dissolves CO2(g) to `2 H+ + CO3-2`, which are
        // master species and cost nothing, so the gas is just the reaction
        // reversed. wateq4f dissolves it to an aqueous `CO2` that carries
        // about -24 kJ/mol of its own, and ignoring that put the same gas
        // leaving the same beaker at +19.98 kJ/mol on one route and -4.06
        // on the other. The volcano then cooled by 1.70 K poured one way
        // and 1.28 K poured the other, and the 1.28 was the correct one.
        Phase::Gas => {
            let name = derived::gas_phase_name(key);
            if !idx.phases.contains_key(&name) {
                if let Some(h) = formation_molecule(key, Phase::Gas, db_tag) {
                    return Ok(h);
                }
            }
            let phase = idx.phases.get(&name).ok_or(Unpriced {
                species: key.to_string(),
                why: "the routed database defines no gas phase of this name",
            })?;
            let dissolution = phase.delta_h_kj.ok_or(Unpriced {
                species: key.to_string(),
                why: "the routed database states no enthalpy for this gas dissolving",
            })?;
            let mut sum = 0.0;
            for (product, n) in &phase.products {
                let h = aqueous_enthalpy(product, db_tag).ok_or(Unpriced {
                    species: product.clone(),
                    why: "a dissolution product the routed database does not define",
                })?;
                sum += h * n;
            }
            Ok(sum - dissolution)
        }
        // A solid is where its ions go, LESS what the trip costs.
        //
        // The enthalpy of dissolution belongs in this sum and not beside
        // it. It used to be charged separately, per `Dissolved` event, and
        // that survived as the last second path in the heat balance — with
        // exactly the failure a second path always has. Pouring baking soda
        // into water dissolves it through the aqueous tail, the event
        // fires, +16.7 kJ/mol is charged. Pouring it into vinegar lets the
        // curated row consume the solid outright: no dissolution event, no
        // dissolution heat, and the same reaction came out cooling by 0.49 K
        // one way round and 1.70 K the other.
        //
        // Here it is one term of one sum, so both routes begin from the
        // same solid in the same state and reach +26.8 kJ/mol either way.
        //
        // The subtlety, and it cost a factor of two before it was caught:
        // the products are NOT all master species. `NaHCO3 -> Na+ + HCO3-`
        // and the bicarbonate carries -14.6 of its own, so the solid is
        // `(0 + -14.6) - 16.7 = -31.3`, not `-16.7`. Both look reasonable.
        // Only one is within a mile of what the world measures.
        Phase::Solid => solid_route(key, db_tag).map(|priced| priced.enthalpy_kj),
        // Water is the solvent and the basis; any other miscible liquid is
        // priced as what it becomes in solution, which leaves its enthalpy
        // of MIXING to `hmix`, where it already lives, rather than counting
        // it twice.
        Phase::Liquid | Phase::Aqueous => {
            // The melt of a solid that lies beside its solution.
            if let Some(more) = (phase == Phase::Liquid)
                .then(|| derived::melt_holds_kj(key))
                .flatten()
            {
                return solid_route(key, db_tag).map(|priced| priced.enthalpy_kj + more);
            }
            // A neat liquid reagent that is ITSELF a stocked liquid (oleum-free
            // sulfuric acid, fuming nitric acid) and carries a reviewed
            // enthalpy of dissolution is priced exactly like a solid: its ions
            // less what the trip into water costs. Priced as bare ions it
            // diluted for free, and 0.05 mol of 98 % sulfuric acid poured into
            // 50 mL of water stayed at 25.0 °C instead of warming by about
            // 20 K. Any liquid with a `DISSOCIATION` row and a registry
            // dissolution enthalpy takes this route; one without the datum
            // keeps the ions-only price below.
            let neat_liquid = phase == Phase::Liquid
                && species::lookup_key(key).is_some_and(|d| d.standard_phase == Phase::Liquid);
            // A weak acid goes in as a whole molecule, with a measured heat.
            if let Some(heat) = neat_liquid
                .then(|| kerotakis_core::volumetrics::dissolving_enthalpy_j_per_mol(key))
                .flatten()
            {
                if let Some(dissolved) = aqueous_enthalpy(key, db_tag) {
                    return Ok(dissolved - heat / 1000.0);
                }
            }
            if let Some(curated) = neat_liquid.then(|| curated_solid(key, db_tag)).flatten() {
                return curated;
            }
            if let Some(formed) = neat_liquid
                .then(|| formation_neat(key, Phase::Liquid, db_tag))
                .flatten()
            {
                return Ok(formed);
            }
            // `CaCO3` here is an analytical amount of the mineral already
            // dissolved. A native ion pair with the same spelling is not
            // automatically that amount, and no solid dissolution remains
            // to be charged. Curated mappings keep their existing priority.
            let dissolves_whole = derived::PROTONATION_SPLITS
                .iter()
                .any(|(_, forms)| forms.iter().any(|(_, form)| *form == key));
            if phase == Phase::Aqueous
                && !dissolves_whole
                && !DISSOCIATION.iter().any(|(name, _)| *name == key)
                && !idx.species_delta_h_kj.contains_key(key)
                && matches!(
                    derived::role(key),
                    Some(derived::DerivedRole::Mineral { .. })
                )
            {
                return mineral_reference(key, db_tag).and_then(|(products, _)| {
                    products.ok_or(Unpriced {
                        species: key.to_string(),
                        why: "analytical mineral products are not a complete master-species basis",
                    })
                });
            }
            if let Some(h) = aqueous_enthalpy(key, db_tag)
                .or_else(|| formation_by_redox(key, Phase::Aqueous, db_tag))
            {
                return Ok(h);
            }
            // Already dissolved, and the database spells it only as its
            // ions: it is the sum of them, with no dissolution term
            // because there is no dissolution left to do.
            let Some(products) = DISSOCIATION
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, p)| *p)
            else {
                // A dissolved registry salt whose reviewed reaction is a
                // pure dissociation is its products, with no dissolution
                // term left to charge.
                if phase == Phase::Aqueous {
                    if let Some(h) = dissolution_reference::reference(key, db_tag)
                        .ok()
                        .and_then(|r| r.dissociative_kj)
                    {
                        return Ok(h);
                    }
                    if let Some(h) = dissolved_salt(key, db_tag) {
                        return Ok(h);
                    }
                }
                return Err(Unpriced {
                    species: key.to_string(),
                    why: "the routed database does not define this species in solution",
                });
            };
            let mut sum = 0.0;
            for (product, n) in products {
                let h = aqueous_enthalpy(product, db_tag).ok_or(Unpriced {
                    species: (*product).to_string(),
                    why: "a dissociation product the routed database does not define",
                })?;
                sum += h * n;
            }
            Ok(sum)
        }
    }
}

/// `Phase` is not `Ord`, and this map wants a stable key rather than a
/// derive on a core type that nothing else asks for.
fn phase_key(phase: Phase) -> u8 {
    match phase {
        Phase::Solid => 0,
        Phase::Liquid => 1,
        Phase::Aqueous => 2,
        Phase::Gas => 3,
    }
}

fn phase_of(key: u8) -> Phase {
    match key {
        0 => Phase::Solid,
        1 => Phase::Liquid,
        2 => Phase::Aqueous,
        _ => Phase::Gas,
    }
}

/// Enthalpy, J, that the dissolved species hold beyond the names the ledger
/// books them under (`Vessel::bound_heat_j`).
///
/// Two kinds of species are booked under another name. A complex is booked as
/// its metal ion and its ligand, and a polyprotic acid such as oxalic acid is
/// booked as the acid in every state it is in. For each, this is the
/// database's enthalpy of the species less that of what it is booked as, so
/// that the step's balance charges the heat of binding once, whichever
/// solution was poured into which.
///
/// Counted for ammonia and for the ligands a database carries as units of
/// their own (oxalate, citrate, thiosulfate...), and for the hydroxide paired
/// with the metal of a strong base ([`paired_hydroxide_kj`]). Pairs with a salt's own
/// anion (sulfate, chloride) are weak and are part of the measured heat of
/// solution of that salt. A species whose enthalpy the database does not state
/// adds nothing, and neither does a pair of ions whose strong solutions were
/// measured, because that heat is in `electrolyte.rs`.
pub fn bound_heat_j(
    species: &[kerotakis_core::vessel::SpeciesDetail],
    water_kg: f64,
    db_tag: &str,
) -> f64 {
    let idx = derived::index_for(db_tag);
    let parsed: Vec<_> = species
        .iter()
        .filter(|s| s.molality > 0.0)
        .filter_map(|s| {
            let name = crate::complexation::physical_to_native(&s.name);
            let formula =
                stoich::parse_formula_with(name, stoich::FormulaDialect::PhreeqcMaster).ok()?;
            Some((name, s.molality, formula))
        })
        .collect();
    let mut total_kj = 0.0;
    for (element, symbol) in BOUND_LIGANDS {
        // What one ligand is booked as: the states the solve reports, in
        // proportion, or the single ion of an element without a split.
        let booked = match derived::protonation_split(element) {
            Some(split) => {
                let (mut amount, mut sum) = (0.0, 0.0);
                let names: std::collections::BTreeSet<_> = split.iter().map(|(_, n)| *n).collect();
                if let [only] = names.iter().copied().collect::<Vec<_>>()[..] {
                    species_enthalpy(only, Phase::Aqueous, db_tag).ok()
                } else {
                    for (native, name) in split {
                        let Some((_, molality, _)) =
                            parsed.iter().find(|(name, ..)| name == native)
                        else {
                            continue;
                        };
                        let Ok(h) = species_enthalpy(name, Phase::Aqueous, db_tag) else {
                            continue;
                        };
                        amount += molality;
                        sum += molality * h;
                    }
                    (amount > 0.0).then_some(sum / amount)
                }
            }
            None => derived::booking_ion(element)
                .and_then(|ion| species_enthalpy(ion, Phase::Aqueous, db_tag).ok()),
        };
        let (Some(booked), Some(master)) = (booked, idx.masters.get(*element)) else {
            continue;
        };
        let own_split = derived::protonation_split(element).unwrap_or(&[]);
        for (name, molality, formula) in &parsed {
            let Some(ligands) = formula.counts.get(*symbol).copied() else {
                continue;
            };
            // minteq.v4 writes a heat it does not know as zero.
            if idx.species_delta_h_kj.get(*name) == Some(&0.0) {
                continue;
            }
            let Some(h) = aqueous_enthalpy(name, db_tag) else {
                continue;
            };
            let metals: Vec<_> = formula
                .counts
                .iter()
                .filter(|(e, _)| !matches!(e.as_str(), "H" | "O") && e.as_str() != *symbol)
                .collect();
            let metal = match metals[..] {
                // The ligand alone, in one of its protonation states. States
                // that are booked under names of their own balance out.
                [] if ligands == 1.0
                    && (own_split.is_empty() || own_split.iter().any(|(n, _)| n == name)) =>
                {
                    let booked_as = own_split.iter().find(|(n, _)| n == name).map(|(_, r)| *r);
                    // Citrate has no names for its acids and is booked by the ion.
                    let own = match booked_as {
                        Some(n) => species_enthalpy(n, Phase::Aqueous, db_tag).ok(),
                        None => Some(booked),
                    };
                    if let Some(own) = own {
                        total_kj += molality * (h - own);
                    }
                    continue;
                }
                [(metal, n)] => {
                    // The metal's charge is what is left once the ligands, in
                    // the state of the master species, and any H and O are
                    // taken off.
                    let Ok(unit) = stoich::parse_formula_with(
                        &master.species,
                        stoich::FormulaDialect::PhreeqcMaster,
                    ) else {
                        continue;
                    };
                    let left = |e: &str| {
                        formula.counts.get(e).copied().unwrap_or(0.0)
                            - ligands * unit.counts.get(e).copied().unwrap_or(0.0)
                    };
                    let charge =
                        (formula.charge - ligands * unit.charge - left("H") + 2.0 * left("O")) / n;
                    let ion = match charge.round() as i64 {
                        1 => format!("{metal}+"),
                        z if z > 1 => format!("{metal}+{z}"),
                        _ => continue,
                    };
                    // The measured heat of the strong solution has it.
                    let measured = |booked: &str| electrolyte::heat_was_measured(&ion, booked);
                    if own_split.iter().any(|(_, booked)| measured(booked))
                        || derived::booking_ion(element).is_some_and(measured)
                    {
                        continue;
                    }
                    match aqueous_enthalpy(&ion, db_tag) {
                        Some(free) => free * n,
                        None => continue,
                    }
                }
                _ => continue,
            };
            total_kj += molality * (h - metal - ligands * booked);
        }
    }
    for (name, molality, _) in &parsed {
        total_kj += molality * paired_hydroxide_kj(name, db_tag);
    }
    total_kj * water_kg * 1000.0
}

/// Pairs of hydroxide with the metal of a strong base. The hydroxide balance
/// counts free hydroxide only, so what goes into such a pair would look
/// neutralised, and what comes out of it would come from nowhere.
const PAIRED_HYDROXIDE: &[(&str, &str)] =
    &[("CaOH+", "Ca+2"), ("SrOH+", "Sr+2"), ("BaOH+", "Ba+2")];

/// Enthalpy, kJ, of a mole of such a pair beyond its metal ion; 0 for any
/// other species. wateq4f states none, and minteq.v4 has the NIST values.
/// Where the strong solutions were measured, pairing is part of that heat.
fn paired_hydroxide_kj(name: &str, db_tag: &str) -> f64 {
    let Some((_, metal)) = PAIRED_HYDROXIDE.iter().find(|(pair, _)| *pair == name) else {
        return 0.0;
    };
    let stated = |tag: &str| {
        derived::index_for(tag)
            .species_delta_h_kj
            .get(name)
            .copied()
            .filter(|kj| *kj != 0.0)
    };
    (!electrolyte::heat_was_measured(metal, "OH-"))
        .then(|| stated(db_tag).or_else(|| stated("minteq.v4")))
        .flatten()
        .or_else(|| aqueous_enthalpy("OH-", db_tag))
        .unwrap_or(0.0)
}

/// Ligands of [`bound_heat_j`]: the element state the databases total them
/// under, and the symbol it has in a species' formula.
const BOUND_LIGANDS: &[(&str, &str)] = &[
    ("N(-3)", "N"),
    ("Si", "Si"),
    ("Oxalate", "Oxalate"),
    ("Citrate", "Citrate"),
    ("Tartarate", "Tartarate"),
    ("Malate", "Malate"),
    ("Formate", "Formate"),
    ("Propionate", "Propionate"),
    ("Butyrate", "Butyrate"),
    ("Glycine", "Glycine"),
    ("Ascorbate", "Ascorbate"),
    ("Acetylsalicylate", "Acetylsalicylate"),
    ("Benzoate", "Benzoate"),
    ("Salicylate", "Salicylate"),
    ("Phthalate", "Phthalate"),
    ("Phenolate", "Phenolate"),
    ("Naphtholate", "Naphtholate"),
    ("Vanillinate", "Vanillinate"),
    ("Paracetamolate", "Paracetamolate"),
    ("Aniline", "Aniline"),
    ("Acetate", "Acetate"),
    ("Lactate", "Lactate"),
    ("Thiosulfate", "Thiosulfate"),
    ("Thiocyanate", "Thiocyanate"),
    ("Edta", "Edta"),
];

/// Everything the vessel holds, as moles keyed by (species, phase).
fn tally(contents: &[Portion]) -> BTreeMap<(String, u8), f64> {
    let mut t = BTreeMap::new();
    for p in contents {
        // Analytical H/O equivalents are not free-ion activities. Hydroxide
        // enthalpy is supplied separately from the measured species state.
        if p.phase == Phase::Aqueous && species::is_acid_base_basis(&p.species.0) {
            continue;
        }
        *t.entry((p.species.0.clone(), phase_key(p.phase)))
            .or_insert(0.0) += p.moles.0;
    }
    t
}

/// Below this, a change is not a reaction — it is the solver's last digit.
const NEGLIGIBLE: f64 = 1e-12;

/// The heat released, in JOULES, by everything that changed between two
/// states of one vessel. Positive warms the beaker.
///
/// `gas_out` is what left the liquid during this step and is therefore no
/// longer in `after`; it is priced as gas and counted on the after side.
/// `oh_before`/`oh_after` are MOLES of free hydroxide, read from PHREEQC's
/// own species distribution. They are not inferred from the solutes' net
/// charge, and that distinction is load-bearing: a positive solute charge
/// means free base only when the vessel's inputs were charge-balanced, and
/// a beaker handed a bare cation is not. Reading 6.4 mol of `Ag+` as 6.4
/// mol of hydroxide charged 355 kJ of imaginary neutralisation and drove a
/// vessel to MINUS 198 K. Charge correlates with free base; it is not free
/// base, and the engine already reports the real thing.
///
/// Only species whose amount actually MOVED are priced, so an unpriceable
/// spectator costs nothing. If something that moved cannot be priced, the
/// whole step declines and says which species stopped it.
pub fn heat_released_j(
    before: &[Portion],
    oh_before: f64,
    after: &[Portion],
    oh_after: f64,
    gas_out: &[(String, f64)],
    db_tag: &str,
) -> Result<f64, Unpriced> {
    let quote = heat_quote(before, oh_before, after, oh_after, gas_out, db_tag)?;
    match quote.unpriced {
        Some(declined) => Err(declined),
        None => Ok(quote.released_j),
    }
}

/// The largest |ΔH| any phase of the routed database states, kJ/mol: the
/// database's own ceiling on what one mole of a dissolution reaction can
/// cost, used to bound a mover the ledger cannot price.
fn largest_phase_enthalpy_kj(db_tag: &str) -> f64 {
    derived::index_for(db_tag)
        .phases
        .values()
        .filter_map(|phase| phase.delta_h_kj)
        .filter(|h| h.is_finite())
        .fold(0.0, |max: f64, h| max.max(h.abs()))
}

/// The heavy elements (not H or O) of a mover, from its own routed phase
/// when the database has one, else from its registry formula.
fn heavy_elements(key: &str, db_tag: &str) -> std::collections::BTreeSet<String> {
    let base = |element: &str| element.split('(').next().unwrap_or(element).to_string();
    let idx = derived::index_for(db_tag);
    let from_phase = idx
        .phases
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, phase)| phase.elements.iter().map(|(e, _)| base(e)).collect());
    let elements: std::collections::BTreeSet<String> = from_phase.unwrap_or_else(|| {
        species::lookup(&SpeciesId::new(key))
            .and_then(|data| stoich::parse_formula(data.formula).ok())
            .map(|formula| formula.counts.keys().cloned().collect())
            .unwrap_or_default()
    });
    elements
        .into_iter()
        .filter(|e| e != "H" && e != "O")
        .collect()
}

/// The ceiling on one mole of an unpriced mover's heat, kJ/mol: the largest
/// |ΔH| the routed database states for any phase containing all of the
/// mover's heavy elements. Copper sulfate's trace antlerite is bounded by
/// copper-and-sulfur phases (206.5 kJ/mol, chalcocite, on wateq4f), not by
/// the most extreme mineral in the file (649.6). A mover sharing no stated
/// phase falls back to the whole database's ceiling.
fn unpriced_ceiling_kj(key: &str, db_tag: &str) -> f64 {
    let heavy = heavy_elements(key, db_tag);
    let base = |element: &str| element.split('(').next().unwrap_or(element).to_string();
    let family = derived::index_for(db_tag)
        .phases
        .values()
        .filter(|phase| {
            !heavy.is_empty()
                && heavy
                    .iter()
                    .all(|e| phase.elements.iter().any(|(pe, _)| base(pe) == *e))
        })
        .filter_map(|phase| phase.delta_h_kj)
        .filter(|h| h.is_finite())
        .fold(None, |max: Option<f64>, h| {
            Some(max.map_or(h.abs(), |m| m.max(h.abs())))
        });
    // Those are heats of dissolving, so what the ions themselves cost on the
    // basis comes on top: 346 kJ/mol for a hypochlorite.
    family.unwrap_or_else(|| largest_phase_enthalpy_kj(db_tag))
        + dissolved_salt(key, db_tag).map_or(0.0, f64::abs)
}

/// Does this registry solid dissolve as an intact molecule?
///
/// Urea, glucose, sucrose: no vendored database speciates them, so the
/// aqueous engine gives them no role at all and they enter solution as the
/// same molecule they left the crystal as. For such a substance the whole
/// heat of going into solution IS its enthalpy of dissolution — there are
/// no products to price, and the solid and the solute can share one
/// arbitrary basis because neither ever becomes anything else here.
///
/// That last clause is the condition, and [`molecular_dissolution`] checks
/// it per step: a molecule whose solid and dissolved amounts do not move
/// by equal and opposite amounts was consumed or produced by a reaction,
/// and that is not a dissolution.
///
/// Only solids this lab can actually put into water qualify: freely
/// soluble ones (`dissolves_without_speciation`), ones with a reviewed
/// solubility, or ones the registry gives an enthalpy of dissolution. A
/// metal, a condensed gas or an insoluble polymer is not a solute.
pub fn is_molecular_solute(key: &str) -> bool {
    key != "water"
        && derived::role(key).is_none()
        && !kerotakis_core::displacement::is_elemental_metal(key)
        && !kerotakis_core::phase_route::is_condensed_gas(key)
        && species::lookup_key(key).is_some_and(|d| {
            d.standard_phase == Phase::Solid
                && stoich::parse_formula(d.formula).is_ok_and(|f| f.charge == 0.0)
                && (d.dissolves_without_speciation
                    || d.dissolution_enthalpy_kj.is_some()
                    || d.aqueous_solubility_at(kerotakis_core::Kelvin::STANDARD.0)
                        .is_some_and(|g| g > 0.0))
        })
}

/// The registry's enthalpy of dissolution of a molecular solute, kJ/mol
/// (positive endothermic), or the refusal naming it. `None` for anything
/// that is not a molecular solute.
pub fn molecular_dissolution_route(key: &str) -> Option<Result<f64, Unpriced>> {
    if !is_molecular_solute(key) {
        return None;
    }
    Some(
        species::lookup_key(key)
            .and_then(|d| d.dissolution_enthalpy_kj)
            .or_else(|| {
                let formed = |phase| kerotakis_core::formation::enthalpy_kj(key, phase);
                Some(formed(Phase::Aqueous)? - formed(Phase::Solid)?)
            })
            .filter(|h| h.is_finite())
            .ok_or(Unpriced {
                species: key.to_string(),
                why: "a molecular solute with no reviewed enthalpy of dissolution",
            }),
    )
}

/// The molecular dissolutions between two states of one vessel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MolecularDissolution {
    /// Heat released by the priced ones, J (positive warms the beaker).
    pub released_j: f64,
    /// Registry keys whose solid-to-solution move is fully accounted for by
    /// `released_j`.
    pub priced: Vec<String>,
    /// The first molecule that went into (or out of) solution with no
    /// reviewed enthalpy.
    pub unpriced: Option<Unpriced>,
    /// The most such molecules can take up or give off here, J.
    pub unpriced_bound_j: f64,
}

/// More than a mole of any molecular solid takes up as it dissolves, kJ: the
/// largest on the shelf is citric acid's 29, and what they take up is mostly
/// their heat of fusion.
const MOLECULE_DISSOLVES_WITHIN_KJ: f64 = 60.0;

/// Price every molecular solute that only changed PHASE between `before`
/// and `after`: `-Δn(aq) × ΔH_dissolution`. A molecule whose total amount
/// changed is left alone (a reaction owns it, and the caller's refusal
/// rules apply); so is anything [`is_molecular_solute`] rejects.
pub fn molecular_dissolution(before: &[Portion], after: &[Portion]) -> MolecularDissolution {
    let mut moved: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (sign, side) in [(-1.0, before), (1.0, after)] {
        for p in side {
            let slot = match p.phase {
                Phase::Solid => 0,
                Phase::Aqueous => 1,
                _ => continue,
            };
            if !is_molecular_solute(&p.species.0) {
                continue;
            }
            let entry = moved.entry(p.species.0.as_str()).or_insert((0.0, 0.0));
            if slot == 0 {
                entry.0 += sign * p.moles.0;
            } else {
                entry.1 += sign * p.moles.0;
            }
        }
    }
    let mut out = MolecularDissolution::default();
    for (key, (d_solid, d_aqueous)) in moved {
        if d_aqueous.abs() <= NEGLIGIBLE {
            continue;
        }
        // Conserved as a molecule, to the solver's last digit relative to
        // what moved: only then is this a dissolution and nothing else.
        if (d_solid + d_aqueous).abs() > NEGLIGIBLE.max(1e-9 * d_aqueous.abs()) {
            continue;
        }
        match molecular_dissolution_route(key) {
            Some(Ok(h)) => {
                out.released_j -= d_aqueous * h * 1000.0;
                out.priced.push(key.to_string());
            }
            Some(Err(declined)) => {
                out.unpriced.get_or_insert(declined);
                out.unpriced_bound_j += d_aqueous.abs() * MOLECULE_DISSOLVES_WITHIN_KJ * 1000.0;
            }
            None => {}
        }
    }
    out
}

/// What the ledger could price, and a bound on what it could not.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatQuote {
    /// Heat released by every mover that has a reviewed enthalpy, J.
    pub released_j: f64,
    /// The first mover with none, if any.
    pub unpriced: Option<Unpriced>,
    /// Worst case for the unpriced movers, J: each `|Δn|` times the largest
    /// |ΔH| of the routed phases sharing its heavy elements
    /// ([`unpriced_ceiling_kj`]). Zero when everything was priced.
    pub unpriced_bound_j: f64,
}

/// [`heat_released_j`] without the refusal: unpriced movers are reported
/// with a bound instead of declining the step. A trace precipitate with no
/// reviewed enthalpy anywhere (5.5e-5 mol antlerite from 8 g of copper
/// sulfate, 0.1 % of the copper) otherwise vetoes the 3.3 kJ the salt
/// itself owns. Whether a bound is small enough is the caller's decision;
/// a hydroxide the vessel cannot account for is still a hard refusal.
pub fn heat_quote(
    before: &[Portion],
    oh_before: f64,
    after: &[Portion],
    oh_after: f64,
    gas_out: &[(String, f64)],
    db_tag: &str,
) -> Result<HeatQuote, Unpriced> {
    quote_changes(before, oh_before, after, oh_after, gas_out, db_tag, false)
}

/// [`heat_quote`] with metals priced too, for changes no earlier owner in the
/// step has charged: iron(III) that dissolved a metal, for one.
pub fn heat_quote_with_metals(
    before: &[Portion],
    oh_before: f64,
    after: &[Portion],
    oh_after: f64,
    gas_out: &[(String, f64)],
    db_tag: &str,
) -> Result<HeatQuote, Unpriced> {
    quote_changes(before, oh_before, after, oh_after, gas_out, db_tag, true)
}

fn booked_hydroxide(portions: &[Portion]) -> f64 {
    portions
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.species.0 == "OH-")
        .map(|p| p.moles.0)
        .sum()
}

/// Net charge of the dissolved ions other than hydroxide, mol; the hydroxide (positive) or acid
/// (negative) the ledger does not write is what balances it.
fn ionic_charge(portions: &[Portion]) -> f64 {
    portions
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && !species::is_acid_base_basis(&p.species.0))
        .filter_map(|p| {
            let formula = species::lookup_key(&p.species.0)?.formula;
            Some(p.moles.0 * kerotakis_core::stoich::parse_formula(formula).ok()?.charge)
        })
        .sum()
}

fn quote_changes(
    before: &[Portion],
    oh_before: f64,
    after: &[Portion],
    oh_after: f64,
    gas_out: &[(String, f64)],
    db_tag: &str,
    metals: bool,
) -> Result<HeatQuote, Unpriced> {
    let mut delta = tally(after);
    for (k, n) in tally(before) {
        *delta.entry(k).or_insert(0.0) -= n;
    }
    for (species, moles) in gas_out {
        *delta
            .entry((species.clone(), phase_key(Phase::Gas)))
            .or_insert(0.0) += moles;
    }
    // The unwritten hydroxide. Free acid is H+, a master species, and
    // contributes nothing, so only the base side appears here.
    // Hydroxide a reaction of this step has booked as ions is there already,
    // and that reaction has charged for it.
    let oh_before = oh_before + booked_hydroxide(before);
    let d_oh = oh_after - oh_before;
    // Hydroxide has to come from somewhere nameable.
    //
    // A beaker handed bare `Na+` — 3.9 mol of cation with no anion — is
    // charge-balanced by the engine with 3.9 mol of hydroxide, and that
    // hydroxide is real as far as the speciation is concerned. But nothing
    // in the ledger supplied it: the sodium is priced as the master
    // species it is, and the hydroxide then appears out of the basis
    // carrying +55.81 kJ/mol of enthalpy each. 3.9 mol of that is 218 kJ
    // of invented cooling, and it drove a vessel to MINUS 27 K.
    //
    // A real alkali does not do this, because it arrives as a portion that
    // is priced with its hydroxide in it — `NaOH(s)` is Na+ plus OH-, so
    // the hydroxide appearing on one side is paid for by the solid
    // disappearing on the other, and the two cancel. So the rule is simply
    // that: if free hydroxide GREW, something that contains hydroxide must
    // have been consumed to make it. Nothing did, and the vessel was never
    // charge-coherent to begin with, so no heat may be drawn from it.
    //
    // Hydroxide SHRINKING needs no such licence — that is neutralisation,
    // and what consumed it is the acid, which is priced already.
    if d_oh.abs() > NEGLIGIBLE {
        let h = aqueous_enthalpy("OH-", db_tag).ok_or(Unpriced {
            species: "OH-".to_string(),
            why: "the routed database does not define hydroxide",
        })?;
        *delta
            .entry(("__free_hydroxide".to_string(), phase_key(Phase::Aqueous)))
            .or_insert(0.0) += d_oh;
        // Priced directly rather than through species_enthalpy, since the
        // key is ours and not a registry name.
        let _ = h;
    }

    // How much hydroxide has to appear before something must account for
    // it. The two cases this separates are six orders of magnitude apart,
    // so the line is not delicate:
    //
    // * a bicarbonate solution sits at pH 8.3 and makes about 9 µmol of
    //   hydroxide by hydrolysing — genuinely supplied, by a weak base this
    //   table does not list as a hydroxide source, and worth 0.5 J;
    // * a beaker handed 3.9 mol of bare `Na+` is charge-balanced by the
    //   engine with 3.9 MOL of hydroxide, worth 218 kJ, and reached minus
    //   27 K before this check existed.
    //
    // A millimole is comfortably above every hydrolysis this bench sees
    // and a factor of ~4000 below the pathology. What slips under it is
    // worth at most 56 J, which is 0.13 K in a 100 g beaker and is charged
    // rather than refused — declining a real reaction's heat to avoid a
    // rounding error would be the worse trade.
    //
    // A reaction makes hydroxide too: permanganate without acid takes its
    // hydrogen ions from water. Then the ions before the step carried no more
    // charge than the hydroxide that was there, unlike the bare `Na+`. Some of
    // it may have been paired with its metal, and the ledger has it all.
    const HYDROXIDE_FROM_A_REAGENT: f64 = 1e-3;
    if d_oh > HYDROXIDE_FROM_A_REAGENT {
        let supplied = delta.iter().any(|((key, _), moved)| {
            *moved < -NEGLIGIBLE
                && (hydroxide_equivalents(key, db_tag) > 0.0 || is_basic_solid(key))
        });
        let base: f64 = before
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.species.0 == species::BASE_EQUIVALENTS)
            .map(|p| p.moles.0)
            .sum();
        let coherent = ionic_charge(before) - oh_before.max(base) <= HYDROXIDE_FROM_A_REAGENT;
        // A strong carbonate makes more than that by hydrolysis alone. Such
        // hydroxide has the charge of the other ions behind it: what they
        // moved adds up to it. A bare cation was there before and moved none.
        let behind_it: f64 = delta
            .iter()
            .filter(|((key, _), _)| key != "__free_hydroxide")
            .map(|((key, _), moved)| kerotakis_core::electrolyte::charge_of(key) * moved)
            .sum();
        let hydrolysed = (behind_it - d_oh).abs() < HYDROXIDE_FROM_A_REAGENT;
        if !supplied && !hydrolysed && !coherent {
            return Err(Unpriced {
                species: "OH-".to_string(),
                why: "free hydroxide appeared with nothing in the vessel to supply it — \
                      the charge was balanced by the engine, not by a reagent, so this \
                      beaker was never charge-coherent",
            });
        }
    }

    let mut d_h_kj = 0.0;
    // A molecule that only went into solution is its enthalpy of
    // dissolution and nothing else; it has no basis-relative enthalpy of
    // its own, so it is taken out of the per-species sum here.
    let molecular = molecular_dissolution(before, after);
    d_h_kj -= molecular.released_j / 1000.0;
    for key in &molecular.priced {
        delta.remove(&(key.clone(), phase_key(Phase::Solid)));
        delta.remove(&(key.clone(), phase_key(Phase::Aqueous)));
    }
    let mut unpriced: Option<Unpriced> = None;
    let mut unpriced_bound_kj = 0.0;
    for ((key, phase), moved) in &delta {
        if moved.abs() <= NEGLIGIBLE {
            continue;
        }
        let h = if key == "__free_hydroxide" {
            aqueous_enthalpy("OH-", db_tag).ok_or(Unpriced {
                species: "OH-".to_string(),
                why: "the routed database does not define hydroxide",
            })?
        } else if let Some(h) = (metals && phase_of(*phase) == Phase::Solid)
            .then(|| elemental_metal(key, db_tag))
            .flatten()
        {
            h
        } else {
            match species_enthalpy(key, phase_of(*phase), db_tag) {
                Ok(h) => h,
                Err(declined) => {
                    if std::env::var("KERO_BAL").is_ok() {
                        eprintln!("    [d] {key:<12} ph={phase} moved={moved:+.9} UNPRICED");
                    }
                    unpriced_bound_kj += moved.abs() * unpriced_ceiling_kj(key, db_tag);
                    unpriced.get_or_insert(declined);
                    continue;
                }
            }
        };
        d_h_kj += h * moved;
        if std::env::var("KERO_BAL").is_ok() {
            eprintln!(
                "    [d] {key:<12} ph={phase} moved={moved:+.9} h={h:+.3} -> {:+.4} kJ",
                h * moved
            );
        }
    }
    let unpriced_bound_j = if unpriced.is_some() {
        unpriced_bound_kj * 1000.0
    } else {
        0.0
    };
    // Heat released is the negative of the enthalpy the contents gained.
    Ok(HeatQuote {
        released_j: -d_h_kj * 1000.0,
        unpriced,
        unpriced_bound_j,
    })
}

/// Enthalpy of dissolution of a registry solid, kJ/mol (positive
/// endothermic): what one mole costs going from the solid to its dissolved
/// products, both priced by the ONE ownership chain of this module
/// ([`solid_route`] for the solid, the dissociative aqueous price for the
/// solution). The first route (wateq4f, minteq.v4, pitzer) that prices
/// both sides answers. This is the pricer the crystallisation ledger in
/// `kerotakis_core::crystallisation` charges crystallisation heat with;
/// see [`register_crystallisation_pricer`].
///
/// A salt with a solubility curve is priced as the ions the curve books it
/// as, which for borax are boric acid and borate.
pub fn dissolution_enthalpy_kj(key: &str) -> Option<f64> {
    let row = kerotakis_core::solubility::row_for(key);
    crate::derived::DB_TAGS.iter().find_map(|tag| {
        let solid = species_enthalpy(key, Phase::Solid, tag).ok()?;
        let dissolved = match row {
            Some(row) => row
                .ions
                .iter()
                .map(|(ion, n)| Some(n * species_enthalpy(ion, Phase::Aqueous, tag).ok()?))
                .sum::<Option<f64>>()?,
            // The free ions it leaves; the water of a hydrate is the zero of
            // the basis. Not the ion pair that a database may have under the
            // name of the salt: that of baking soda holds 8 kJ/mol more.
            None => {
                let by_ions: Option<f64> =
                    kerotakis_core::cryohydrate::ions_of_salt(key).and_then(|ions| {
                        ions.iter()
                            .map(|(ion, n)| {
                                Some(n * species_enthalpy(&ion.0, Phase::Aqueous, tag).ok()?)
                            })
                            .sum()
                    });
                by_ions.or_else(|| species_enthalpy(key, Phase::Aqueous, tag).ok())?
            }
        };
        let dh = dissolved - solid;
        dh.is_finite().then_some(dh)
    })
}

/// Heat of a reaction between dissolved species, given as what it makes and,
/// negative, uses up, kJ/mol, by the first route that prices them all. Water is
/// the zero of the basis.
pub fn solution_enthalpy_kj(made: &[(&str, f64)]) -> Option<f64> {
    crate::derived::DB_TAGS.iter().find_map(|tag| {
        let kj = |key: &str| match key {
            "OH-" => aqueous_enthalpy(key, tag),
            _ => species_enthalpy(key, Phase::Aqueous, tag).ok(),
        };
        let dh: f64 = made
            .iter()
            .map(|(key, count)| Some(count * kj(key)?))
            .sum::<Option<f64>>()?;
        dh.is_finite().then_some(dh)
    })
}

/// Hand [`dissolution_enthalpy_kj`] and [`solution_enthalpy_kj`] to the core
/// crystallisation ledger. Idempotent: the core keeps the first registration.
pub fn register_crystallisation_pricer() {
    kerotakis_core::crystallisation::register_solution_pricer(solution_enthalpy_kj);
    kerotakis_core::crystallisation::register_dissolution_pricer(dissolution_enthalpy_kj);
}

#[cfg(test)]
mod tests;
