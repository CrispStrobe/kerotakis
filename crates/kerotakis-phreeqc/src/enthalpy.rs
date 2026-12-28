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

/// What each solid with a curated enthalpy of dissolution actually
/// dissolves INTO, in the database's own spelling.
///
/// This table is stoichiometry only — every enthalpy in the calculation
/// still comes from the database or the registry. It exists because
/// `h(solid) = Σ h(products) − ΔH_dissolution` needs the products, and
/// getting that wrong is quiet and plausible: taking `h(NaHCO₃) = −16.7`
/// (the enthalpy alone, as though the products were all masters) rather
/// than `(0 + −14.6) − 16.7 = −31.3` puts the volcano at +12.2 kJ/mol
/// instead of +26.8. Both look like reasonable answers. Only one of them
/// is within a mile of what the world measures.
///
/// A solid absent from this table can only use a fully validated routed
/// native mineral phase with explicit/index-derived reference reaction heat.
/// Otherwise its step declines by name. Splitting a formula to guess products
/// would have to guess for exactly the awkward cases.
pub const DISSOCIATION: &[(&str, &[(&str, f64)])] = &[
    ("NaCl", &[("Na+", 1.0), ("Cl-", 1.0)]),
    ("KCl", &[("K+", 1.0), ("Cl-", 1.0)]),
    ("CaCl2", &[("Ca+2", 1.0), ("Cl-", 2.0)]),
    ("NaOH", &[("Na+", 1.0), ("OH-", 1.0)]),
    ("KOH", &[("K+", 1.0), ("OH-", 1.0)]),
    ("Ca(OH)2", &[("Ca+2", 1.0), ("OH-", 2.0)]),
    // Also flagged: +16.7 matches neither the formation-enthalpy
    // difference (~+18.7) nor a tabulated ~+17.5. The volcano test below
    // asserts the LITERATURE BAND rather than a point precisely so a
    // correction here moves the answer without breaking the test — at
    // +18.7 the reaction comes out near +28.8, still inside 25–30.
    ("NaHCO3", &[("Na+", 1.0), ("HCO3-", 1.0)]),
    // Anhydrous standard dissolution reference, not a hydrated mineral.
    ("Na2CO3", &[("Na+", 2.0), ("CO3-2", 1.0)]),
    ("NaOAc", &[("Na+", 1.0), ("Acetate-", 1.0)]),
    ("Na2SO4", &[("Na+", 2.0), ("SO4-2", 1.0)]),
    ("CuSO4", &[("Cu+2", 1.0), ("SO4-2", 1.0)]),
    ("ZnSO4", &[("Zn+2", 1.0), ("SO4-2", 1.0)]),
    ("AgNO3", &[("Ag+", 1.0), ("NO3-", 1.0)]),
    ("AgCl", &[("Ag+", 1.0), ("Cl-", 1.0)]),
    ("AgIO3", &[("Ag+", 1.0), ("IO3-", 1.0)]),
    ("Pb(NO3)2", &[("Pb+2", 1.0), ("NO3-", 2.0)]),
    // Soluble-salt class (A2): NBS/Wagman 1982 standard dissolution
    // enthalpies to the fully ionised state. Hydrolysis of PO4-3 and Al+3
    // after dissolution is the routed database's own delta_h, so it is not
    // folded into these numbers and is not counted twice.
    ("KBr", &[("K+", 1.0), ("Br-", 1.0)]),
    ("CuCl2", &[("Cu+2", 1.0), ("Cl-", 2.0)]),
    ("Na3PO4", &[("Na+", 3.0), ("PO4-3", 1.0)]),
    ("Al2(SO4)3", &[("Al+3", 2.0), ("SO4-2", 3.0)]),
    // Missing-species lane (2026-11-24): anhydrous MgCl2 and CoCl2,
    // NBS/Wagman 1982 cr -> ai. Hydrolysis is the routed database's own.
    ("MgCl2", &[("Mg+2", 1.0), ("Cl-", 2.0)]),
    ("CoCl2", &[("Co+2", 1.0), ("Cl-", 2.0)]),
    // Generic-Cp lane (2026-11-25), NBS/Wagman 1982 cr -> ai.
    ("Co(NO3)2", &[("Co+2", 1.0), ("NO3-", 2.0)]),
    ("Ca(CH3COO)2", &[("Ca+2", 1.0), ("CH3COO-", 2.0)]),
    // SUSPECT VALUE, kept rather than dropped. kerotakis-59's registry
    // agent could not reproduce the registry's +16.2 kJ/mol against a
    // commonly tabulated ~+43.6, and the gap is not a sign, a unit or a
    // hydrate. It is left in because the `Dissolved` loop this replaces
    // charges the same +16.2 today, so keeping it is the status quo and
    // dropping it would silently remove a heat permanganate vessels
    // already get. When the registry row is corrected this follows it
    // without a change here — the number is read, never copied.
    ("KMnO4", &[("K+", 1.0), ("MnO4-", 1.0)]),
    ("NH4Cl", &[("NH4+", 1.0), ("Cl-", 1.0)]),
    // To the whole acid; what it gives off then is the database's own.
    ("oxalic_acid_dihydrate", &[("H2C2O4", 1.0)]),
    ("NH4NO3", &[("NH4+", 1.0), ("NO3-", 1.0)]),
    // Sweep-D (2026-12-02), NBS/Wagman 1982 cr -> ai, the registry row.
    ("(NH4)2SO4", &[("NH4+", 2.0), ("SO4-2", 1.0)]),
    // Acids that dissolve whole: what the molecule then gives off is the
    // database's own heat of ionisation.
    ("citric_acid", &[("H3(Citrate)", 1.0)]),
    ("tartaric_acid", &[("H2(Tartarate)", 1.0)]),
    ("malic_acid", &[("Malate-2", 1.0)]),
    ("ascorbic_acid", &[("Ascorbate-2", 1.0)]),
    // Below here the registry names a substance that is ALREADY in
    // solution and that the database spells only as its ions. These carry
    // no enthalpy of dissolution — there is no dissolution left to do —
    // so they are priced as the sum of what they are. `NaOAc` appears in
    // both halves on purpose: as a solid it is these ions less its
    // dissolution enthalpy, and as the aqueous portion a curated reaction
    // deposits it is just the ions.
    ("HCl", &[("H+", 1.0), ("Cl-", 1.0)]),
    ("HBr", &[("H+", 1.0), ("Br-", 1.0)]),
    ("HNO3", &[("H+", 1.0), ("NO3-", 1.0)]),
    ("H2SO4", &[("H+", 2.0), ("SO4-2", 1.0)]),
    // An aqueous analytical equivalent only. This expresses the same
    // conserved master-basis inventory, not a measured heat of dissolving
    // solid KSCN (which has no curated dissolution enthalpy here).
    ("KSCN", &[("K+", 1.0), ("Thiocyanate-", 1.0)]),
];

/// The reviewed hydration enthalpy `oxide + n H2O -> k hydroxide`, kJ per
/// mole of oxide, derived generically by
/// [`dissolution_reference::hydration`] for EVERY registry oxide with a
/// registry hydroxide partner: the two stablest phases of ONE vendored
/// database must both balance and differ by exactly the waters.
///
/// Quicklime is the case that put this here: wateq4f, the default route,
/// has Portlandite but no Lime, and the old per-event fallback charged only
/// the precipitating portlandite and cooled the beaker. minteq.v4 writes
/// `CaO + 2H+ = Ca+2 + H2O` at -193.91 kJ and `Ca(OH)2 + 2H+ = Ca+2 + 2H2O`
/// at -128.62 kJ, so the hydration is -65.29 kJ/mol (standard tables -65.2).
/// Domain: 25 °C reference reaction enthalpies, as every other term.
pub fn hydration_enthalpy(oxide: &str) -> Option<f64> {
    dissolution_reference::hydration(oxide).map(|h| h.delta_h_kj)
}

/// How a solid's enthalpy on the routed basis was owned.
#[derive(Debug, Clone, PartialEq)]
pub enum SolidRoute {
    /// [`DISSOCIATION`] products and the registry's enthalpy of dissolution.
    Curated,
    /// Through a priced registry hydroxide and a reviewed hydration.
    Hydration {
        hydroxide: &'static str,
        source: &'static str,
    },
    /// The routed database's own neutral dissociation phase.
    RoutedMineral,
    /// A reviewed vendored phase that passed every convention check.
    Reference { source: &'static str, phase: String },
    /// Formation enthalpies of the solid and its ions
    /// ([`kerotakis_core::formation`]), by Hess's law.
    Formation,
}

/// A priced solid and the route that owns its price.
#[derive(Debug, Clone, PartialEq)]
pub struct PricedSolid {
    pub route: SolidRoute,
    pub enthalpy_kj: f64,
}

fn curated_solid(key: &str, db_tag: &str) -> Option<Result<f64, Unpriced>> {
    let products = DISSOCIATION
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, p)| *p)?;
    let dissolution =
        species::lookup(&SpeciesId::new(key)).and_then(|d| d.dissolution_enthalpy_kj)?;
    let mut sum = 0.0;
    for (product, n) in products {
        let Some(h) = aqueous_enthalpy(product, db_tag) else {
            return Some(Err(Unpriced {
                species: (*product).to_string(),
                why: "a dissociation product the routed database does not define",
            }));
        };
        sum += h * n;
    }
    Some(Ok(sum - dissolution))
}

/// Two evaluations further apart than this do not both describe the salt.
const EVALUATIONS_KJ: f64 = 20.0;

/// The one ownership chain for a solid's enthalpy: curated, then a reviewed
/// hydration through a priced hydroxide, then the routed mineral phase, then
/// any reviewed vendored phase. The refusal names the reason of the last.
pub fn solid_route(key: &str, db_tag: &str) -> Result<PricedSolid, Unpriced> {
    if let Some(curated) = curated_solid(key, db_tag) {
        return curated.map(|enthalpy_kj| PricedSolid {
            route: SolidRoute::Curated,
            enthalpy_kj,
        });
    }
    if let Some(hydration) = dissolution_reference::hydration(key) {
        // h(oxide) + n h(water) + dH_hydration = k h(hydroxide).
        if let Ok(h_hydroxide) = species_enthalpy(hydration.hydroxide, Phase::Solid, db_tag) {
            let h_water = species_enthalpy("water", Phase::Liquid, db_tag)?;
            return Ok(PricedSolid {
                route: SolidRoute::Hydration {
                    hydroxide: hydration.hydroxide,
                    source: hydration.source,
                },
                enthalpy_kj: hydration.hydroxides * h_hydroxide
                    - hydration.waters * h_water
                    - hydration.delta_h_kj,
            });
        }
    }
    // Two careful evaluations of one salt lie a few kJ apart, up to 15 for the
    // carbonates of iron and cobalt. The databases also had entries that are
    // wrong; `databases` corrects those that were found. One that comes with a
    // new database or phase is left to the formation heats.
    let formed = formation_solid(key, db_tag);
    let is_mistaken = |kj: f64| formed.is_some_and(|formed| (kj - formed).abs() > EVALUATIONS_KJ);
    if let Some(enthalpy_kj) = mineral_reference(key, db_tag)
        .ok()
        .map(|(_, solid)| solid)
        .filter(|solid| !is_mistaken(*solid))
    {
        return Ok(PricedSolid {
            route: SolidRoute::RoutedMineral,
            enthalpy_kj,
        });
    }
    let reference = dissolution_reference::reference(key, db_tag);
    if let (Some(enthalpy_kj), Ok(r)) = (formed, &reference) {
        if is_mistaken(r.solid_kj) {
            return Ok(PricedSolid {
                route: SolidRoute::Formation,
                enthalpy_kj,
            });
        }
    }
    match reference {
        Ok(r) => Ok(PricedSolid {
            route: SolidRoute::Reference {
                source: r.source,
                phase: r.phase,
            },
            enthalpy_kj: r.solid_kj,
        }),
        Err(refusal) => formed
            .or_else(|| formation_molecule(key, Phase::Solid, db_tag))
            .or_else(|| measured_solid(key, db_tag))
            .or_else(|| formation_by_redox(key, Phase::Solid, db_tag))
            .map(|enthalpy_kj| PricedSolid {
                route: SolidRoute::Formation,
                enthalpy_kj,
            })
            .ok_or(refusal),
    }
}

/// A solid priced from formation enthalpies: `solid + h H+ -> ions + w H2O`,
/// one ion per dissolved element, the protons and waters following from the
/// hydrogen and oxygen balance. The reaction must then close in charge too.
/// Water and the proton are the zero of the database basis, so the solid is
/// its ions on that basis less the heat of this reaction. `None` where the
/// solid, or an ion, has no value of the same evaluation.
fn formation_solid(key: &str, db_tag: &str) -> Option<f64> {
    formation_neat(key, Phase::Solid, db_tag)
}

/// The same for any neat reagent, solid or liquid.
fn formation_neat(key: &str, phase: Phase, db_tag: &str) -> Option<f64> {
    use kerotakis_core::formation;
    let neat_kj = formation::enthalpy_kj(key, phase)?;
    let (ions, waters) = ions_of(key)?;
    let (mut on_basis, mut formed) = (0.0, 0.0);
    for (ion, n) in ions {
        on_basis += n * aqueous_enthalpy(ion, db_tag)?;
        formed += n * formation::enthalpy_kj(ion, Phase::Aqueous)?;
    }
    let water_kj = formation::enthalpy_kj("water", Phase::Liquid)?;
    Some(on_basis - (formed + waters * water_kj - neat_kj))
}

/// A solid whose heat of solution was measured: its ions less that heat.
fn measured_solid(key: &str, db_tag: &str) -> Option<f64> {
    let heat = species::lookup_key(key)?.dissolution_enthalpy_kj?;
    Some(dissolved_salt(key, db_tag)? - heat)
}

/// The ions a salt goes into solution as, one per dissolved element, and the
/// waters formed. `None` unless atoms and charge balance with protons alone.
fn ions_of(key: &str) -> Option<(Vec<(&'static str, f64)>, f64)> {
    use kerotakis_core::stoich;
    let (derived::DerivedRole::Dissolves(elements)
    | derived::DerivedRole::Mineral { elements, .. }) = derived::role(key)?
    else {
        return None;
    };
    let mut open = stoich::parse_formula(species::lookup_key(key)?.formula)
        .ok()?
        .counts;
    let (mut ions, mut charge) = (Vec::new(), 0.0);
    for (element, moles) in elements {
        let ion = derived::booking_ion(element)?;
        let ion_formula = stoich::parse_formula(species::lookup_key(ion)?.formula).ok()?;
        let symbol = element.split('(').next().unwrap_or(element);
        let n = moles / ion_formula.counts.get(symbol).copied().unwrap_or(1.0);
        charge += n * ion_formula.charge;
        for (atom, count) in &ion_formula.counts {
            *open.entry(atom.clone()).or_insert(0.0) -= n * count;
        }
        ions.push((ion, n));
    }
    let waters = open.remove("O").unwrap_or(0.0);
    let protons = open.remove("H").unwrap_or(0.0) - 2.0 * waters;
    let closed = |x: f64| x.abs() < 1e-6;
    (closed(charge + protons) && open.values().all(|x| closed(*x))).then_some((ions, waters))
}

/// Whether a solid takes up acid as it dissolves, by its own oxygen: oxides,
/// hydroxides and basic salts. A carbonate does it with its ion instead.
pub(crate) fn is_basic_solid(key: &str) -> bool {
    ions_of(key).is_some_and(|(ions, _)| charge_of(&ions) > 1e-6)
}

/// Whether a solid goes into solution as nothing but metal ions and the
/// anions of strong acids, with or without protons.
pub(crate) fn is_salt_of_a_strong_acid(key: &str) -> bool {
    ions_of(key).is_some_and(|(ions, _)| {
        charge_of(&ions) < 1e-6 && ions.iter().all(|(ion, _)| takes_up_no_acid(ion))
    })
}

/// Positive ions and the anions of strong acids.
pub(crate) fn takes_up_no_acid(ion: &str) -> bool {
    matches!(
        ion,
        "Cl-" | "Br-" | "I-" | "NO3-" | "SO4-2" | "ClO4-" | "ClO3-"
    ) || species::lookup_key(ion)
        .and_then(|data| kerotakis_core::stoich::parse_formula(data.formula).ok())
        .is_some_and(|formula| formula.charge > 0.0)
}

fn charge_of(ions: &[(&'static str, f64)]) -> f64 {
    ions.iter()
        .filter_map(|(ion, n)| {
            let formula = species::lookup_key(ion)?.formula;
            Some(n * kerotakis_core::stoich::parse_formula(formula).ok()?.charge)
        })
        .sum()
}

/// A salt already in solution but named whole: the sum of its ions.
fn dissolved_salt(key: &str, db_tag: &str) -> Option<f64> {
    let (ions, _) = ions_of(key)?;
    ions.iter()
        .map(|(ion, n)| Some(n * aqueous_enthalpy(ion, db_tag)?))
        .sum()
}

/// A molecule that goes into water whole, such as solid iodine or chlorine
/// gas: its dissolved price less the heat of dissolving.
fn formation_molecule(key: &str, phase: Phase, db_tag: &str) -> Option<f64> {
    let formed = |phase| kerotakis_core::formation::enthalpy_kj(key, phase);
    let trip = formed(Phase::Aqueous)? - formed(phase)?;
    let dissolved = aqueous_enthalpy(key, db_tag)
        .or_else(|| formation_by_redox(key, Phase::Aqueous, db_tag))?;
    Some(dissolved - trip)
}

/// A metal, `M -> M+n + n e-`: zero by definition on the scale of formation
/// enthalpies, so its ion on the database basis less the ion's own formation.
/// Only for [`heat_quote_with_metals`]: displacement charges its own heat, and
/// the refusal of a metal is what keeps the step from being charged again.
fn elemental_metal(key: &str, db_tag: &str) -> Option<f64> {
    let couple = kerotakis_core::displacement::displacing_couple(key)?;
    let ion = aqueous_enthalpy(couple.oxidised, db_tag)?;
    Some(couple.oxidised_per_reduced * (ion - couple.dfh_oxidised_kj))
}

/// The basis ion each element is counted in when a dissolved species is priced
/// from formation enthalpies.
const REFERENCE_IONS: &[(&str, &str)] = &[
    ("Cl", "Cl-"),
    ("Br", "Br-"),
    ("I", "I-"),
    ("S", "SO4-2"),
    ("Fe", "Fe+2"),
    ("Cu", "Cu+2"),
    ("B", "H3BO3"),
    ("Mn", "Mn+2"),
];

/// A dissolved species the routed database does not price, or a solid that
/// goes into solution only by redox (manganese dioxide), from formation
/// enthalpies: `n ion + p H+ + w H2O -> species + e e-`. The proton, the
/// electron and water are the zero of both scales, so only the ion's own
/// value on the database basis is added.
fn formation_by_redox(key: &str, phase: Phase, db_tag: &str) -> Option<f64> {
    use kerotakis_core::{formation, stoich};
    // By the registry's name: B(OH)4- is H2BO3-.
    let key = derived::PROTONATION_SPLITS
        .iter()
        .flat_map(|(_, forms)| forms.iter())
        .find(|(name, _)| derived::native_spellings(name).any(|spelling| spelling == key))
        .map_or(key, |(_, form)| form);
    // The others are counted from these, so nothing is left to count them from.
    if REFERENCE_IONS.iter().any(|(_, ion)| *ion == key) {
        return None;
    }
    let formed_kj = formation::enthalpy_kj(key, phase)?;
    let mut open = stoich::parse_formula(species::lookup_key(key)?.formula)
        .ok()?
        .counts;
    // Metals and other solid elements belong to the owners that charge their
    // own heat ([`elemental_metal`]).
    if phase == Phase::Solid && open.len() < 2 {
        return None;
    }
    let mut ions = Vec::new();
    for (element, ion) in REFERENCE_IONS {
        if let Some(n) = open.remove(*element) {
            let formula = stoich::parse_formula(species::lookup_key(ion)?.formula).ok()?;
            let oxygens = formula.counts.get("O").copied().unwrap_or(0.0);
            *open.entry("O".to_string()).or_insert(0.0) -= n * oxygens;
            ions.push((*ion, n));
        }
    }
    let waters = open.remove("O").unwrap_or(0.0);
    open.remove("H");
    if open.values().any(|n| n.abs() > 1e-9) {
        return None;
    }
    let mut price = formed_kj - waters * formation::enthalpy_kj("water", Phase::Liquid)?;
    for (ion, n) in ions {
        price +=
            n * (aqueous_enthalpy(ion, db_tag)? - formation::enthalpy_kj(ion, Phase::Aqueous)?);
    }
    Some(price)
}

/// Moles of hydroxide one mole of this species supplies (or protons it
/// consumes) when it dissolves, from the same reaction that prices it.
pub fn hydroxide_equivalents(key: &str, db_tag: &str) -> f64 {
    if let Some((_, products)) = DISSOCIATION.iter().find(|(k, _)| *k == key) {
        return products
            .iter()
            .filter(|(p, _)| *p == "OH-")
            .map(|(_, n)| n)
            .sum();
    }
    if let Some(h) = dissolution_reference::hydration(key) {
        let per = hydroxide_equivalents(h.hydroxide, db_tag);
        if per > 0.0 {
            return h.hydroxides * per;
        }
    }
    if let Ok(reference) = dissolution_reference::reference(key, db_tag) {
        return reference.base_equivalents.max(0.0);
    }
    // A solid priced from formation enthalpies: the hydroxide that closes the
    // charge of its ions.
    ions_of(key).map_or(0.0, |(ions, _)| {
        ions.iter()
            .filter_map(|(ion, n)| {
                let formula = species::lookup_key(ion)?.formula;
                Some(n * kerotakis_core::stoich::parse_formula(formula).ok()?.charge)
            })
            .sum::<f64>()
            .max(0.0)
    })
}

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
mod tests {
    use super::*;
    use kerotakis_core::{Moles, SpeciesId};

    fn portion(key: &str, moles: f64, phase: Phase) -> Portion {
        Portion {
            species: SpeciesId::new(key),
            moles: Moles(moles),
            phase,
        }
    }

    const DB: &str = "minteq.v4";

    /// Each database heat of a solid that has formation heats too agrees with
    /// them. `databases` corrects the entries that did not: by WATEQ4F
    /// MnCl2·4H2O took up 73 kJ/mol, which froze the glass, and nickel
    /// hydroxide dissolved in lye ten times over when that got warm.
    #[test]
    fn no_database_heat_contradicts_the_formation_heats() {
        let mut compared = 0;
        for data in species::REGISTRY
            .iter()
            .chain(kerotakis_core::precision::bulk_registry())
            .filter(|data| data.standard_phase == Phase::Solid)
        {
            for tag in crate::derived::DB_TAGS {
                let (Ok((_, written)), Some(formed)) = (
                    mineral_reference(data.key, tag),
                    formation_solid(data.key, tag),
                ) else {
                    continue;
                };
                compared += 1;
                let apart = written - formed;
                assert!(
                    apart.abs() <= EVALUATIONS_KJ,
                    "{} on {tag}: {apart} kJ/mol apart",
                    data.key
                );
            }
        }
        assert!(compared >= 50, "{compared}");
        // -220.75 - 2 x 167.16 - 4 x 285.83 + 1687.4, by the NBS tables.
        let released = solid_route("MnCl2·4H2O", "wateq4f").unwrap().enthalpy_kj;
        assert!((released - 11.0).abs() < 1.0, "{released}");
    }

    /// `sit.dat` writes `- H+ + H2O = OH-`; the proton in front was lost, and
    /// with it the heat of everything written that way.
    #[test]
    fn every_database_has_the_heat_of_making_hydroxide() {
        for tag in ["wateq4f", "minteq.v4", "pitzer", "sit"] {
            let h = aqueous_enthalpy("OH-", tag);
            assert!(h.is_some_and(|h| (h - 55.8).abs() < 0.6), "{tag}: {h:?}");
        }
        let idx = derived::index_for("sit");
        let known = idx.species_basis_h_kj.len();
        let lost = idx.species_basis_declined.len();
        assert!(lost * 50 < known, "{lost} lost of {known}");
    }

    /// The crystals a cooled solution gives back are priced by the same
    /// ions as the solution, whatever the acid or base among them.
    #[test]
    fn crystals_give_back_what_dissolving_took() {
        // Formation enthalpies (NBS 1982, TN 270-3): 2 Na+ -480.24,
        // 2 H3BO3 -2144.64, 2 B(OH)4- -2688.06, 3 H2O -857.49, less the
        // decahydrate's -6288.6. The databases give up 13.49 kJ per borate
        // where these formation values have 14.1: 116.9.
        // What baking soda is charged with going in, on every database.
        let soda = dissolution_enthalpy_kj("NaHCO3").unwrap();
        assert!((soda - 16.7).abs() < 0.1, "{soda}");
        let borax = dissolution_enthalpy_kj("Na2B4O7·10H2O").unwrap();
        assert!((borax - 118.2).abs() < 1.5, "{borax}");
        let drier = |row: &'static kerotakis_core::solubility::Row| {
            std::iter::once(&row.crystal).chain(row.then.iter().map(|(_, solid)| solid))
        };
        for key in kerotakis_core::solubility::rows().iter().flat_map(drier) {
            let Some(heat) = dissolution_enthalpy_kj(key) else {
                continue;
            };
            assert!((-100.0..130.0).contains(&heat), "{key}: {heat}");
        }
    }

    /// A species is priced against the PRIMARY master basis, not against
    /// whatever its defining reaction happens to start from.
    ///
    /// wateq4f defines `NH4+` from `NO3-` by an eight-electron reduction
    /// (-782.6 kJ/mol) and `NH3` from `NH4+` (+52.2). Reading the two raw
    /// put an acid-base pair 835 kJ/mol apart: `NH4Cl + NaOH` cooled 50 mL
    /// of water by 26 K and froze it, and `NH3 + HCl` heated it by 40 K.
    /// The same split sits under ferric complexes (`Fe+3` from `Fe+2`) and
    /// sulfides (`HS-` from `SO4-2`), so the check covers all three
    /// families on every routed database that defines them.
    ///
    /// Literature (NBS/NIST standard enthalpies of formation, aqueous,
    /// 298.15 K): NH4+ -132.51, NH3 -80.29, OH- -229.99, H2O(l) -285.83
    /// kJ/mol, so `NH4+ + OH- -> NH3 + H2O` is -3.62 and
    /// `NH3 + H+ -> NH4+` is -52.22 kJ/mol.
    #[test]
    fn derived_species_are_priced_against_the_primary_basis() {
        for db in ["wateq4f", "minteq.v4"] {
            let n = 0.01;
            // NH4+ + OH- -> NH3 + H2O: nearly thermoneutral.
            let ions = |nh: &str| {
                vec![
                    portion(nh, n, Phase::Aqueous),
                    portion("Na+", n, Phase::Aqueous),
                    portion("Cl-", n, Phase::Aqueous),
                ]
            };
            let released = heat_released_j(&ions("NH4+"), n, &ions("NH3"), 0.0, &[], db)
                .expect("ammonium/ammonia priced");
            let dh = -released / n / 1e3;
            assert!(
                (dh + 3.62).abs() < 0.6,
                "{db}: NH4+ + OH- -> NH3 + H2O came out {dh:.2} kJ/mol, literature -3.62"
            );
            // NH3 + H+ -> NH4+ (free acid H+ is the basis zero).
            let protonation =
                aqueous_enthalpy("NH4+", db).unwrap() - aqueous_enthalpy("NH3", db).unwrap();
            assert!(
                (protonation + 52.22).abs() < 1.0,
                "{db}: NH3 + H+ -> NH4+ came out {protonation:.2} kJ/mol, literature -52.22"
            );
        }
        // Within every family, a defining reaction's own enthalpy is
        // recovered exactly from the basis: pricing a step against the
        // basis never changes a heat the database states directly.
        let idx = derived::index_for("wateq4f");
        for (species, parent, extra) in [
            ("NH3", "NH4+", 0.0),
            ("FeOH+2", "Fe+3", 0.0),
            (
                "FeCl+2",
                "Fe+3",
                aqueous_enthalpy("Cl-", "wateq4f").unwrap(),
            ),
            ("HS-", "H2S", 0.0),
        ] {
            let stated = idx.species_delta_h_kj[species];
            let basis = aqueous_enthalpy(species, "wateq4f").unwrap()
                - aqueous_enthalpy(parent, "wateq4f").unwrap()
                - extra;
            assert!(
                (basis - stated).abs() < 1e-9,
                "{species} from {parent}: basis gives {basis}, database states {stated}"
            );
        }
        // And the cross-family member is genuinely chained, not left raw.
        assert!(aqueous_enthalpy("NH3", "wateq4f").unwrap() < -700.0);
    }

    #[test]
    fn aqueous_thiocyanate_relabelling_preserves_known_heat_not_unknown_properties() {
        for db in ["wateq4f", "minteq.v4"] {
            let neutralisation =
                heat_released_j(&[], 0.01, &[], 0.0, &[], db).expect("known hydroxide heat");
            assert!(neutralisation > 0.0);
            for moles in [1e-6, 0.001, 0.1] {
                let before = [portion("KSCN", moles, Phase::Aqueous)];
                let after = [
                    portion("K+", moles, Phase::Aqueous),
                    portion("SCN-", moles, Phase::Aqueous),
                ];
                let relabel = heat_released_j(&before, 0.0, &after, 0.0, &[], db)
                    .expect("same aqueous master-basis inventory");
                assert!(relabel.abs() < 1e-12, "{db}: {relabel}");
                let combined = heat_released_j(&before, 0.01, &after, 0.0, &[], db)
                    .expect("analytical relabelling cannot suppress known reaction heat");
                assert!((combined - neutralisation).abs() < 1e-10);
            }
            // The crystal has its own formation enthalpy since 2026-12-25:
            // it takes 24.22 kJ/mol to dissolve (NBS 1982).
            let crystal = species_enthalpy("KSCN", Phase::Solid, db).unwrap();
            assert!((crystal + 24.22).abs() < 0.02, "{db}: {crystal}");
            assert!(species_enthalpy("NaHSO3", Phase::Solid, db).is_err());
            for complex in [
                "Fe(SCN)+2",
                "Fe(SCN)2+",
                "Fe(Thiocyanate)+2",
                "Fe(Thiocyanate)2+",
            ] {
                assert!(species_enthalpy(complex, Phase::Aqueous, db).is_err());
            }
            // The copper ammine has a stated heat: 4 NH3 taken up, -92.1 kJ.
            let of = |key: &str| species_enthalpy(key, Phase::Aqueous, db).unwrap();
            let taken_up = of("Cu(NH3)4+2") - 4.0 * of("NH3");
            assert!((taken_up + 92.1).abs() < 0.05, "{db}: {taken_up}");
        }
        // A brine knows the ion since 2026-12-25, and no iron complex of it.
        let ion = species_enthalpy("SCN-", Phase::Aqueous, "pitzer").unwrap();
        let salt = species_enthalpy("KSCN", Phase::Aqueous, "pitzer").unwrap();
        let potassium = species_enthalpy("K+", Phase::Aqueous, "pitzer").unwrap();
        assert!((salt - ion - potassium).abs() < 1e-12);
        let crystal = species_enthalpy("KSCN", Phase::Solid, "pitzer").unwrap();
        assert!((crystal - salt + 24.22).abs() < 0.02, "{crystal} {salt}");
        assert!(species_enthalpy("Fe(SCN)+2", Phase::Aqueous, "pitzer").is_err());
    }

    /// A solid is where its ions go, less what the trip costs. Both terms
    /// belong in this one number: charging the dissolution separately, per
    /// event, was the last second path in the balance and it made the
    /// answer depend on which solver happened to consume the solid.
    #[test]
    fn a_solids_enthalpy_is_its_ions_less_the_cost_of_getting_there() {
        // NaHCO3 -> Na+ (0) + HCO3- (-14.6), less +16.7 of dissolution.
        // Taking the dissolution alone gives -16.7 and puts the volcano at
        // +12.2 kJ/mol instead of +26.8. Both look reasonable; one is not.
        let h = species_enthalpy("NaHCO3", Phase::Solid, DB).expect("priced");
        assert!((h - (-31.3)).abs() < 1e-9, "{h}");
        // NaOH -> Na+ (0) + OH- (+55.81), less -44.5 of dissolution. Both
        // halves of `NaOH + HCl` are in this one number.
        let h = species_enthalpy("NaOH", Phase::Solid, DB).expect("priced");
        assert!((h - 100.31).abs() < 1e-9, "{h}");
        // NaCl -> two master species, so it is only its dissolution.
        let h = species_enthalpy("NaCl", Phase::Solid, DB).expect("priced");
        assert!((h - (-3.88)).abs() < 1e-9, "{h}");
    }

    /// The anhydrous reagent has its own standard reference, independent of
    /// any hydrated carbonate phase in the native databases. Both intermediate
    /// dissolution and direct precipitation must use that same reference.
    #[test]
    fn sodium_carbonate_reference_closes_dissolution_and_calcium_cycle_on_each_basis() {
        let data = species::lookup_key("Na2CO3").expect("anhydrous reagent");
        assert_eq!(data.dissolution_enthalpy_kj, Some(-26.656));
        let formula = kerotakis_core::stoich::parse_formula(data.formula).unwrap();
        let products = DISSOCIATION
            .iter()
            .find(|(key, _)| *key == "Na2CO3")
            .unwrap()
            .1;
        let mut dissolved = kerotakis_core::stoich::Formula::default();
        for (key, n) in products {
            let ion = species::lookup_key(key).expect("registered dissociation product");
            let f = kerotakis_core::stoich::parse_formula(ion.formula).unwrap();
            for (element, count) in f.counts {
                *dissolved.counts.entry(element).or_default() += count * n;
            }
            dissolved.charge += f.charge * n;
        }
        assert_eq!(
            formula, dissolved,
            "dissociation preserves atoms and charge"
        );

        for db in ["wateq4f", "minteq.v4", "pitzer"] {
            let before = [portion("Na2CO3", 0.01, Phase::Solid)];
            let ions = [
                portion("Na+", 0.02, Phase::Aqueous),
                portion("CO3-2", 0.01, Phase::Aqueous),
            ];
            let q = heat_released_j(&before, 0.0, &ions, 0.0, &[], db)
                .expect("anhydrous dissolution is priced");
            assert!((q - 266.56).abs() < 1e-9, "{db}: {q} J");
            let reverse = heat_released_j(&ions, 0.0, &before, 0.0, &[], db).unwrap();
            assert!((q + reverse).abs() < 1e-9, "{db}: reverse sign");

            let salts = [
                portion("Na2CO3", 0.01, Phase::Solid),
                portion("CaCl2", 0.01, Phase::Solid),
            ];
            let intermediate = [
                portion("Na2CO3", 0.01, Phase::Solid),
                portion("Ca+2", 0.01, Phase::Aqueous),
                portion("Cl-", 0.02, Phase::Aqueous),
            ];
            let precipitated = [
                portion("CaCO3", 0.01, Phase::Solid),
                portion("Na+", 0.02, Phase::Aqueous),
                portion("Cl-", 0.02, Phase::Aqueous),
            ];
            let direct = heat_released_j(&salts, 0.0, &precipitated, 0.0, &[], db)
                .expect("complete salt and mineral heat");
            let first = heat_released_j(&salts, 0.0, &intermediate, 0.0, &[], db).unwrap();
            let second = heat_released_j(&intermediate, 0.0, &precipitated, 0.0, &[], db).unwrap();
            assert!((direct - first - second).abs() < 1e-9, "{db}: Hess cycle");
            assert!(species_enthalpy("unregistered_carbonate", Phase::Solid, db).is_err());
            assert!(species_enthalpy("NaHSO3", Phase::Solid, db).is_err());
        }
    }

    /// The native phase reaction, not a nearest curated salt or a registry
    /// heat-capacity guess, supplies the solid reference. The pre-existing
    /// exact native aqueous-complex heat keeps priority where the database
    /// gives one; only its absence admits the analytical master-ion fallback.
    /// This preserves a legacy reference, not a new molecular-state claim.
    #[test]
    fn calcite_reference_prices_solid_and_analytical_aqueous_on_each_routed_basis() {
        for (db, dissolution, native_aqueous) in [
            ("wateq4f", -9.610_648, 3.545 * 4.184),
            ("minteq.v4", -8.0, 16.0),
        ] {
            let index = derived::index_for(db);
            let phase = &index.phases["Calcite"];
            assert_eq!(derived::phase_in_db("Calcite", db), Some("Calcite"));
            assert_eq!(phase.products.len(), 2);
            assert!((phase.delta_h_kj.expect("phase delta H") - dissolution).abs() < 1e-9);
            assert_eq!(
                index.species_delta_h_kj.get("CaCO3").copied(),
                Some(native_aqueous),
                "{db}: explicit aqueous complex reference"
            );
            let solid = species_enthalpy("CaCO3", Phase::Solid, db).expect("Calcite solid");
            let native =
                species_enthalpy("CaCO3", Phase::Aqueous, db).expect("dissolved CaCO3 amount");
            assert!((solid + dissolution).abs() < 1e-9, "{db}: {solid}");
            assert!((native - native_aqueous).abs() < 1e-12, "{db}: {native}");
        }
        // Pitzer's inline -delta_h is attached to the log_k line; the
        // source parser instead takes the slope of its separate -analytic
        // expression. Differentiate the literal source coefficients by a
        // symmetric finite difference, independently of dbindex's formula.
        let log_k = |t: f64| -67.278 - 5.0767e-2 * t + 29.8956 * t.log10();
        let t = 298.15_f64;
        let dt = 1e-3;
        let slope = (log_k(t + dt) - log_k(t - dt)) / (2.0 * dt);
        let independently_derived =
            8.314_462_618_153_24 * t * t * std::f64::consts::LN_10 * slope / 1000.0;
        assert!((independently_derived + 12.287_557_49).abs() < 1e-5);
        assert!((independently_derived + 12.300_96).abs() > 0.01);
        let indexed = derived::index_for("pitzer").phases["Calcite"]
            .delta_h_kj
            .expect("Pitzer analytic phase reference");
        assert!((indexed - independently_derived).abs() < 1e-6);
        let solid = species_enthalpy("CaCO3", Phase::Solid, "pitzer").expect("Pitzer Calcite");
        assert!((solid + indexed).abs() < 1e-9);
        assert!(
            species_enthalpy("CaCO3", Phase::Aqueous, "pitzer")
                .expect("Pitzer analytical CaCO3")
                .abs()
                < 1e-12
        );
        // Existing curated values and honest unknowns retain their paths.
        assert!((species_enthalpy("NaCl", Phase::Solid, DB).unwrap() + 3.88).abs() < 1e-9);
        assert!(species_enthalpy("NaHSO3", Phase::Solid, DB).is_err());
        assert!(species_enthalpy("CaCO3", Phase::Solid, "unknown-db").is_err());
    }

    #[test]
    fn pseudo_master_alias_is_not_a_new_mineral_reference_and_hydrates_decline() {
        let mut index = dbindex::DbIndex::default();
        // The parser records Alkalinity's HCO3- alias here even though it
        // does not put it in masters. That mapping cannot invent zero heat.
        index.species_element.insert("HCO3-".into(), "C".into());
        assert_eq!(mineral_product_reference("HCO3-", &index), None);
        index.species_delta_h_kj.insert("HCO3-".into(), -14.6);
        assert_eq!(
            mineral_product_reference("HCO3-", &index),
            Some((-14.6, false))
        );
        index.masters.insert(
            "C".into(),
            dbindex::MasterSpecies {
                element: "C".into(),
                species: "HCO3-".into(),
            },
        );
        assert_eq!(
            mineral_product_reference("HCO3-", &index),
            Some((-14.6, true))
        );
        assert_eq!(mineral_product_reference("H2O", &index), Some((0.0, true)));
        assert!(mineral_product_reference("unknown", &index).is_none());
        let gypsum =
            mineral_reference("gypsum", "wateq4f").expect_err("hydrate water is not priced");
        assert_eq!(
            gypsum.why,
            "hydration water is not balanced by this mineral reference path"
        );
    }

    /// The strong-acid/strong-base heat is not a special case in here; it
    /// is one hydroxide going to water, and the sum says so.
    #[test]
    fn neutralisation_falls_out_of_the_basis() {
        // A beaker holding 0.1 mol of free base, neutralised to nothing.
        let before = [portion("Na+", 0.1, Phase::Aqueous)];
        let after = [
            portion("Na+", 0.1, Phase::Aqueous),
            portion("Cl-", 0.1, Phase::Aqueous),
        ];
        let q = heat_released_j(&before, 0.1, &after, 0.0, &[], DB).expect("priced");
        // 0.1 mol x -55.81 kJ/mol of enthalpy lost = that much heat out.
        assert!(
            (q - 5581.0).abs() < 1e-6,
            "expected the database's own 55.81 kJ/mol, got {} J",
            q
        );
    }

    /// Hydrogen sulfide takes 19.07 kJ/mol to leave water (NBS tables: the gas
    /// at -20.63, dissolved at -39.7), under the bench's own name for it.
    #[test]
    fn a_gas_is_priced_under_the_name_the_bench_gives_it() {
        // Both have the gas by its measured curve, 18.9 at 25 C.
        for (db, off) in [("wateq4f", 0.3), ("minteq.v4", 0.3)] {
            let gas = species_enthalpy("hydrogen_sulfide", Phase::Gas, db).expect("priced");
            let water = aqueous_enthalpy("H2S", db).or_else(|| aqueous_enthalpy("H2S(aq)", db));
            let leaving = gas - water.expect("dissolved");
            assert!((leaving - 19.07).abs() < off, "{db}: {leaving}");
        }
    }

    /// What an acid gives off on its way into much water stands in the neat
    /// liquid's price, on every database, and the dissolved acid's is as ever.
    #[test]
    fn a_neat_weak_acid_carries_its_heat_of_solution() {
        for (key, evolved) in [
            ("CH3COOH", 0.46),
            ("formic_acid", 1.28),
            ("propanoic_acid", -1.27),
            ("butanoic_acid", -0.74),
        ] {
            let neat = species_enthalpy(key, Phase::Liquid, DB).expect("priced");
            let dissolved = species_enthalpy(key, Phase::Aqueous, DB).expect("priced");
            let found = neat - dissolved;
            assert!((found - evolved).abs() < 0.01, "{key}: {found}");
        }
    }

    /// The reaction this module was written for, and the number the world
    /// already knows: +25 to +30 kJ/mol endothermic.
    #[test]
    fn the_volcano_is_endothermic_and_the_right_size() {
        let before = [
            portion("NaHCO3", 0.02, Phase::Solid),
            portion("CH3COOH", 0.02, Phase::Liquid),
        ];
        let after = [
            portion("Na+", 0.02, Phase::Aqueous),
            portion("CH3COO-", 0.02, Phase::Aqueous),
        ];
        let q = heat_released_j(&before, 0.0, &after, 0.0, &[("CO2".into(), 0.02)], DB)
            .expect("priced");
        let kj_per_mol = -q / 1000.0 / 0.02;
        // The whole reaction now, dissolution included, against the
        // literature's +25 to +30 for baking soda and vinegar. Pinned to
        // the BAND rather than to our own figure, so a correction to the
        // registry's enthalpy of dissolution (its +16.7 is flagged as not
        // reproducible) moves the answer without breaking the test.
        assert!(
            (25.0..=30.0).contains(&kj_per_mol),
            "expected +25..30 kJ/mol endothermic, got {kj_per_mol}"
        );
    }

    /// A spectator nobody can price must not silence a reaction it took no
    /// part in — it is on both sides and cancels.
    #[test]
    fn an_unpriceable_spectator_that_does_not_move_is_harmless() {
        let before = [
            portion("Na+", 0.1, Phase::Aqueous),
            portion("glitter", 1.0, Phase::Solid),
        ];
        let after = [
            portion("Na+", 0.1, Phase::Aqueous),
            portion("Cl-", 0.1, Phase::Aqueous),
            portion("glitter", 1.0, Phase::Solid),
        ];
        assert!(heat_released_j(&before, 0.1, &after, 0.0, &[], DB).is_ok());
    }

    /// But one that MOVES stops the balance, by name, rather than being
    /// charged the nearest number that happens to be to hand.
    #[test]
    fn something_unpriceable_that_moves_declines_by_name() {
        let before = [portion("glitter", 1.0, Phase::Solid)];
        let after = [portion("glitter", 0.5, Phase::Solid)];
        let err = heat_released_j(&before, 0.0, &after, 0.0, &[], DB).expect_err("declines");
        assert_eq!(err.species, "glitter");
    }

    /// The basis must not be able to collapse to all-zeros.
    ///
    /// Every fallback in `aqueous_enthalpy` ends at "it is a master
    /// species, so it is zero" — which is correct, and is also what a
    /// BROKEN PARSE looks like. If `species_delta_h_kj` came back empty,
    /// HCO3- would not be found as a species, would be found as
    /// Alkalinity's master, and would price at 0.0 instead of -14.6. Every
    /// test above would still pass except the two that pin numbers, and
    /// every heat in the bench would quietly go to zero without a single
    /// refusal, because zero is a number and the balance would sum it
    /// happily.
    ///
    /// So assert the corpus is really there before trusting anything drawn
    /// from it: a population of enthalpies, and non-zero ones at that.
    #[test]
    fn the_basis_is_populated_and_not_silently_zero() {
        let idx = derived::index_for(DB);
        assert!(
            idx.species_delta_h_kj.len() > 100,
            "only {} species enthalpies parsed — suspect the parser, not the file",
            idx.species_delta_h_kj.len()
        );
        let nonzero = idx
            .species_delta_h_kj
            .values()
            .filter(|v| **v != 0.0)
            .count();
        assert!(nonzero > 100, "only {nonzero} of them are non-zero");
        let phases = idx
            .phases
            .values()
            .filter(|p| p.delta_h_kj.is_some_and(|d| d != 0.0))
            .count();
        assert!(phases > 50, "only {phases} phase enthalpies");
        // And the three the carbonate and neutralisation answers actually
        // rest on, by name and value — a populated map is not the same as
        // a map containing what this module reads out of it.
        assert!((aqueous_enthalpy("HCO3-", DB).unwrap() + 14.6).abs() < 1e-9);
        assert!((aqueous_enthalpy("OH-", DB).unwrap() - 55.81).abs() < 1e-9);
        assert!(
            (species_enthalpy("CO2", Phase::Gas, DB).unwrap() + 4.06).abs() < 1e-9,
            "the CO2(g) phase enthalpy"
        );
    }

    /// Every row prices, and a solid prices as its ions LESS its enthalpy
    /// of dissolution — both terms, once each. If the dissolution ever
    /// leaves this number it becomes an event-driven second path, and the
    /// same reaction then costs different amounts depending on which
    /// solver consumed the solid.
    ///
    /// Compared against the products directly rather than against the
    /// same key priced as aqueous, because those are not always the same
    /// substance: minteq.v4 defines an aqueous ION PAIR called `NaHCO3`
    /// (`Na+ + H+ + CO3-2 = NaHCO3`, -28.33 kJ/mol) which is a different
    /// thing from dissolved sodium bicarbonate, and comparing the two
    /// would be comparing a salt with a complex that shares its name.
    #[test]
    fn a_solid_prices_as_its_ions_less_its_dissolution() {
        for (key, products) in DISSOCIATION {
            let expected: f64 = products
                .iter()
                .map(|(product, n)| {
                    aqueous_enthalpy(product, DB)
                        .unwrap_or_else(|| panic!("{key}: no h for product {product}"))
                        * n
                })
                .sum();
            // The rows below the solids arrive ALREADY dissolved and have
            // no dissolution to charge — they only have to price in
            // solution, as the sum of what they are.
            let Some(dissolution) =
                species::lookup(&SpeciesId::new(key)).and_then(|d| d.dissolution_enthalpy_kj)
            else {
                let aqueous = species_enthalpy(key, Phase::Aqueous, DB).unwrap_or_else(|e| {
                    panic!(
                        "{key} arrives dissolved and does not price: {} ({})",
                        e.species, e.why
                    )
                });
                assert!(
                    (aqueous - expected).abs() < 1e-9,
                    "{key} in solution: priced {aqueous}, its ions come to {expected}"
                );
                continue;
            };
            let solid = species_enthalpy(key, Phase::Solid, DB)
                .unwrap_or_else(|e| panic!("{key} as a solid: {} ({})", e.species, e.why));
            assert!(
                (solid - (expected - dissolution)).abs() < 1e-9,
                "{key}: priced {solid}, expected its ions ({expected}) less \
                 its dissolution ({dissolution})"
            );
            // And it must price in solution too, by whichever route.
            species_enthalpy(key, Phase::Aqueous, DB)
                .unwrap_or_else(|e| panic!("{key} in solution: {} ({})", e.species, e.why));
        }
    }

    /// A neat liquid acid with a reviewed dissolution enthalpy warms the
    /// water it is poured into: liquid -> ions releases -dH_dissolution.
    #[test]
    fn a_neat_liquid_acid_prices_its_dilution_heat() {
        for key in ["HNO3", "H2SO4"] {
            let data = species::lookup_key(key).expect("registry acid");
            assert_eq!(data.standard_phase, Phase::Liquid, "{key}");
            let dissolution = data
                .dissolution_enthalpy_kj
                .unwrap_or_else(|| panic!("{key}: reviewed dissolution enthalpy"));
            assert!(dissolution < 0.0, "{key}: dilution is exothermic");
            let liquid = species_enthalpy(key, Phase::Liquid, DB).expect("liquid prices");
            let aqueous = species_enthalpy(key, Phase::Aqueous, DB).expect("aqueous prices");
            assert!(
                (aqueous - liquid - dissolution).abs() < 1e-9,
                "{key}: liquid {liquid}, aqueous {aqueous}, dissolution {dissolution}"
            );
        }
        // Without the datum a liquid still prices as its ions.
        let hcl_liquid = species_enthalpy("HCl", Phase::Liquid, DB).expect("HCl liquid");
        let hcl_aqueous = species_enthalpy("HCl", Phase::Aqueous, DB).expect("HCl aqueous");
        assert!((hcl_liquid - hcl_aqueous).abs() < 1e-9);
    }

    /// TH-009. Quicklime's hydration comes from ONE database that writes
    /// both phases with the same convention (minteq.v4 Lime and
    /// Portlandite), and is the -65.17 kJ/mol of the standard tables.
    #[test]
    fn lime_hydration_is_reviewed_and_validated_against_its_own_convention() {
        let h = hydration_enthalpy("CaO").expect("validated hydration");
        // -986.09 + 635.09 + 285.83 in the NBS tables (Wagman et al. 1982).
        assert!((h - (-65.17)).abs() < 0.05, "{h}");
        // The same generic rule owns magnesia (minteq.v4 Periclase less
        // Brucite; standard tables -601.6 - 285.8 -> -924.5, i.e. -37.1).
        let mgo = hydration_enthalpy("MgO").expect("periclase hydration");
        assert!((mgo - (-37.1)).abs() < 1.0, "{mgo}");
        // Nothing without a registry hydroxide partner is invented.
        for oxide in ["Na2O", "CaCO3", "SiO2", "glitter"] {
            assert!(hydration_enthalpy(oxide).is_none(), "{oxide}");
        }
    }

    /// TH-009 on every route, including wateq4f which has no Lime phase:
    /// slaking 0.01 mol releases about 0.65 kJ, and dissolving part of the
    /// portlandite adds its own (exothermic) solution heat rather than the
    /// old fallback's lone endothermic precipitation term.
    #[test]
    fn slaking_quicklime_warms_on_every_route() {
        for db in ["wateq4f", "minteq.v4"] {
            let before = [
                portion("water", 5.5509, Phase::Liquid),
                portion("CaO", 0.01, Phase::Solid),
            ];
            let slaked = [
                portion("water", 5.5409, Phase::Liquid),
                portion("Ca(OH)2", 0.01, Phase::Solid),
            ];
            let q = heat_released_j(&before, 0.0, &slaked, 0.0, &[], db).expect("owned");
            assert!((q - 651.7).abs() < 0.5, "{db}: {q} J");
            // The production state: part of the hydroxide dissolved.
            let partly = [
                portion("water", 5.5409, Phase::Liquid),
                portion("Ca(OH)2", 0.007967, Phase::Solid),
                portion("Ca+2", 0.002033, Phase::Aqueous),
            ];
            let q = heat_released_j(&before, 0.0, &partly, 0.004066, &[], db)
                .expect("free hydroxide is supplied by the oxide");
            assert!(q > 651.7 && q < 720.0, "{db}: {q} J");
        }
    }

    /// TH-015. Neutralising 5 mmol of carried hydroxide with strong acid
    /// releases ~55.8 kJ per mole of water formed, ~0.28 kJ here.
    #[test]
    fn carried_hydroxide_neutralised_by_acid_releases_its_heat() {
        for db in ["wateq4f", "minteq.v4"] {
            let mixed = [
                portion("water", 5.5509, Phase::Liquid),
                portion("Na+", 0.005, Phase::Aqueous),
                portion("Cl-", 0.005, Phase::Aqueous),
            ];
            let q = heat_released_j(&mixed, 0.005, &mixed, 1e-7, &[], db).expect("priced");
            assert!(q > 270.0 && q < 285.0, "{db}: {q} J");
        }
    }

    /// Negative: table salt dissolving is small and endothermic (+3.88
    /// kJ/mol), not a reaction heat.
    #[test]
    fn table_salt_dissolution_is_near_zero_and_endothermic() {
        for db in ["wateq4f", "minteq.v4"] {
            let before = [portion("NaCl", 0.01, Phase::Solid)];
            let after = [
                portion("Na+", 0.01, Phase::Aqueous),
                portion("Cl-", 0.01, Phase::Aqueous),
            ];
            let q = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect("priced");
            assert!((q - (-38.8)).abs() < 1e-9, "{db}: {q} J");
        }
    }

    /// Potassium nitrate has no registry enthalpy and no Niter on the
    /// shipped routes; llnl.dat's Niter (`KNO3 = K+ + NO3-`, +35.48 kJ/mol)
    /// is used because both ions are basis species of the routed database.
    /// Dissolving it COOLS the vessel (TH-007), by ~35 kJ/mol.
    #[test]
    fn potassium_nitrate_dissolution_is_priced_from_llnl_niter() {
        for db in ["wateq4f", "minteq.v4", "pitzer"] {
            let before = [
                portion("water", 2.775, Phase::Liquid),
                portion("KNO3", 0.2967, Phase::Solid),
            ];
            let after = [
                portion("water", 2.775, Phase::Liquid),
                portion("K+", 0.2967, Phase::Aqueous),
                portion("NO3-", 0.2967, Phase::Aqueous),
            ];
            let q = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect("priced");
            assert!((q - (-35_479.4 * 0.2967)).abs() < 1e-6, "{db}: {q} J");
            assert_eq!(
                solid_route("KNO3", db).unwrap().route,
                SolidRoute::Reference {
                    source: "llnl.dat",
                    phase: "Niter".into()
                }
            );
        }
    }

    /// Sodium nitrate has no dissolution reaction in any vendored database;
    /// the NBS 1982 formation enthalpies of the solid (-467.85 kJ/mol), Na+
    /// (-240.12) and NO3- (-205.0) give the 22.7 kJ/mol it takes up.
    #[test]
    fn a_solid_without_a_database_reaction_is_priced_by_formation() {
        for db in ["wateq4f", "minteq.v4"] {
            let before = [portion("NaNO3", 0.1, Phase::Solid)];
            let after = [
                portion("Na+", 0.1, Phase::Aqueous),
                portion("NO3-", 0.1, Phase::Aqueous),
            ];
            let q = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect("priced");
            assert!((q + 2273.0).abs() < 10.0, "{db}: {q} J");
        }
    }

    /// Negative: potassium hydrogen phthalate has neither a reviewed dissolution
    /// reaction nor a formation enthalpy here, so a step that dissolves it
    /// declines whole.
    #[test]
    fn an_unsupported_solid_is_refused_whole() {
        for db in ["wateq4f", "minteq.v4"] {
            let before = [portion("KHP", 0.1, Phase::Solid)];
            let after = [
                portion("K+", 0.1, Phase::Aqueous),
                portion("phthalic_acid", 0.1, Phase::Aqueous),
            ];
            let err = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect_err("refused");
            assert_eq!(err.species, "KHP", "{db}");
        }
    }

    /// A trace mover with no reviewed enthalpy anywhere is bounded, not
    /// allowed to veto the salt's own heat: 8 g of copper sulfate in 500 mL
    /// precipitates 5.5e-5 mol of antlerite. Its worst case on the route
    /// (Σ|Δn| × the largest phase |ΔH|) is a few tens of joules, so with a
    /// thermometer-sized tolerance the priced heat is charged; the strict
    /// ledger and a non-trace mover still refuse.
    #[test]
    fn a_trace_unpriced_mover_is_bounded_and_a_large_one_is_not() {
        let db = "wateq4f";
        let before = [portion("CuSO4", 0.05, Phase::Solid)];
        let trace = 5.5e-5;
        let after = [
            portion("Cu+2", 0.05 - 3.0 * trace, Phase::Aqueous),
            portion("SO4-2", 0.05 - trace, Phase::Aqueous),
            portion("antlerite", trace, Phase::Solid),
        ];
        let clean = [
            portion("Cu+2", 0.05, Phase::Aqueous),
            portion("SO4-2", 0.05, Phase::Aqueous),
        ];
        let strict = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect_err("strict");
        assert_eq!(strict.species, "antlerite");

        let quote = heat_quote(&before, 0.0, &after, 0.0, &[], db).expect("quoted");
        assert_eq!(quote.unpriced.as_ref().unwrap().species, "antlerite");
        let bound_j = quote.unpriced_bound_j;
        assert!(bound_j > 0.0 && bound_j < 15.0, "bound {bound_j} J");
        let family = unpriced_ceiling_kj("antlerite", db);
        assert!(
            family > 0.0 && family < largest_phase_enthalpy_kj(db),
            "copper-and-sulfur phases bound antlerite more tightly than the file: {family}"
        );
        let q = quote.released_j;
        let full = heat_released_j(&before, 0.0, &clean, 0.0, &[], db).expect("priced");
        assert!(q > 0.0, "copper sulfate dissolving warms: {q} J");
        assert!((q - full).abs() < full.abs() * 0.05, "{q} vs {full}");

        let lots = [
            portion("Cu+2", 0.02, Phase::Aqueous),
            portion("SO4-2", 0.04, Phase::Aqueous),
            portion("antlerite", 0.01, Phase::Solid),
        ];
        let lots = heat_quote(&before, 0.0, &lots, 0.0, &[], db).expect("quoted");
        assert!(
            lots.unpriced_bound_j > 2090.0 * 0.1,
            "a material mover is not a trace"
        );
    }

    /// Blue crystals: chalcanthite is priced from the routed database's own
    /// Chalcanthite with its five waters balanced, so crystallising it from
    /// copper sulfate solution releases heat instead of declining.
    #[test]
    fn chalcanthite_crystallisation_stays_priced_on_both_routes() {
        for db in ["wateq4f", "minteq.v4"] {
            let solution = [
                portion("water", 5.0, Phase::Liquid),
                portion("Cu+2", 0.01, Phase::Aqueous),
                portion("SO4-2", 0.01, Phase::Aqueous),
            ];
            let crystals = [
                portion("water", 4.95, Phase::Liquid),
                portion("chalcanthite", 0.01, Phase::Solid),
            ];
            let route = solid_route("chalcanthite", db).expect("priced").route;
            assert_eq!(
                route,
                SolidRoute::Reference {
                    source: if db == "wateq4f" {
                        "wateq4f"
                    } else {
                        "minteq.v4"
                    },
                    phase: "Chalcanthite".into()
                },
                "{db}"
            );
            // Endothermic dissolution (+6.0 kJ/mol) means crystallising
            // releases about 60 J here, whatever the ion-pair basis.
            let q = heat_released_j(&solution, 0.0, &crystals, 0.0, &[], db).expect("priced");
            assert!(q > 0.0 && q < 200.0, "{db}: {q} J");
        }
    }

    /// Hydrates and hydroxides written with left-hand protons now balance
    /// over every term: gypsum and brucite are owned on the default route.
    #[test]
    fn hydrates_and_proton_written_hydroxides_balance_every_term() {
        for key in ["gypsum", "epsomite", "Mg(OH)2", "SiO2", "MgO"] {
            assert!(
                species_enthalpy(key, Phase::Solid, "wateq4f").is_ok(),
                "{key}: {:?}",
                solid_route(key, "wateq4f")
            );
        }
        // Brucite consumes two protons: it is a hydroxide supplier.
        assert!((hydroxide_equivalents("Mg(OH)2", "wateq4f") - 2.0).abs() < 1e-12);
        assert!((hydroxide_equivalents("MgO", "wateq4f") - 2.0).abs() < 1e-12);
        assert_eq!(hydroxide_equivalents("KNO3", "wateq4f"), 0.0);
    }

    /// Boundary: an exact-zero `delta_h` is a placeholder, not a datum, and
    /// a species the routed database prices by a reaction the source does
    /// not also write (Fe+3 is not a wateq4f basis species) is not mixed.
    #[test]
    fn placeholders_and_unlinked_conventions_are_refused() {
        let zero = solid_route("octacalcium_phosphate", "minteq.v4").expect_err("placeholder");
        assert_eq!(
            zero.why,
            "the reviewed phase states an exact-zero enthalpy placeholder"
        );
        // The reference phase of iron(III) chloride has iron on another
        // convention than the route; its formation heats price it instead.
        assert_eq!(
            solid_route("FeCl3", "wateq4f").unwrap().route,
            SolidRoute::Formation
        );
        // Elemental solids are owned by displacement, never by this path.
        assert!(solid_route("Zn", "wateq4f").is_err());
    }

    /// A bulk salt without a database phase is priced by Hess's law, and only
    /// where solid and ions all have a value.
    #[test]
    fn formation_enthalpies_price_a_bulk_salt() {
        // Heat of dissolving to the ideal ions, kJ/mol, by hand from the
        // same tables.
        for (salt, ions, expected) in [
            ("LiCl", vec![("Li+", 1.0), ("Cl-", 1.0)], -37.04),
            ("BaCl2·2H2O", vec![("Ba+2", 1.0), ("Cl-", 2.0)], 16.51),
            ("NH4Br", vec![("NH4+", 1.0), ("Br-", 1.0)], 16.77),
            ("FeCl3·6H2O", vec![("Fe+3", 1.0), ("Cl-", 3.0)], -41.16),
        ] {
            let priced = solid_route(salt, "wateq4f").unwrap();
            assert_eq!(priced.route, SolidRoute::Formation, "{salt}");
            let dissolved: f64 = ions
                .iter()
                .map(|(ion, n)| n * aqueous_enthalpy(ion, "wateq4f").unwrap())
                .sum();
            let heat = dissolved - priced.enthalpy_kj;
            assert!((heat - expected).abs() < 0.02, "{salt}: {heat}");
        }
        // No formation enthalpy, no price.
        assert!(solid_route("K2MnO4", "wateq4f").is_err());
    }

    /// A database that keeps an oxidation state on a zero of its own, or
    /// prints a wrong unit, would charge a wrong heat without a word. So
    /// every redox species it prices is held against the NBS tables.
    #[test]
    fn redox_species_agree_with_the_nbs_tables() {
        use kerotakis_core::{formation, stoich};
        let oxygens = |key: &str| {
            let formula = stoich::parse_formula(species::lookup_key(key).unwrap().formula).unwrap();
            formula.counts.get("O").copied().unwrap_or(0.0)
        };
        let formed = |key: &str| formation::enthalpy_kj(key, Phase::Aqueous).unwrap();
        let mut compared = 0;
        for db in derived::DB_TAGS {
            for (key, ion, n) in [
                ("Fe+3", "Fe+2", 1.0),
                ("Cu+1", "Cu+2", 1.0),
                ("MnO4-", "Mn+2", 1.0),
                ("Cr2O7-2", "CrO4-2", 2.0),
                ("Cr+3", "CrO4-2", 1.0),
                ("NO2-", "NO3-", 1.0),
                ("HS-", "SO4-2", 1.0),
                ("SO3-2", "SO4-2", 1.0),
                ("HSO3-", "SO4-2", 1.0),
                ("SO2", "SO4-2", 1.0),
                ("S2O3-2", "SO4-2", 2.0),
                ("S4O6-2", "SO4-2", 4.0),
                ("ClO-", "Cl-", 1.0),
                ("HClO", "Cl-", 1.0),
                ("Cl2", "Cl-", 2.0),
                ("Br2", "Br-", 2.0),
                ("I2", "I-", 2.0),
            ] {
                let price = |k| species_enthalpy(k, Phase::Aqueous, db).ok();
                let (Some(have), Some(base)) = (price(key), price(ion)) else {
                    continue;
                };
                let waters = oxygens(key) - n * oxygens(ion);
                let want = formed(key) - n * formed(ion) + waters * 285.83;
                assert!(
                    (have - n * base - want).abs() < 8.0,
                    "{db} {key}: {:.1}, NBS {want:.1} kJ/mol",
                    have - n * base
                );
                compared += 1;
            }
        }
        assert!(compared > 25, "{compared}");
    }

    /// Manganese dioxide goes into solution only by redox, so its price comes
    /// from formation enthalpies on the manganese(II) of each database.
    #[test]
    fn manganese_dioxide_is_priced_beside_permanganate() {
        // MnO2 + 4 H+ + 2 e- -> Mn+2 + 2 H2O: -220.75 - 571.66 + 520.03 kJ.
        for db in ["minteq.v4", "wateq4f"] {
            let ion = species_enthalpy("Mn+2", Phase::Aqueous, db).unwrap();
            let solid = species_enthalpy("MnO2", Phase::Solid, db).unwrap();
            assert!((ion - solid + 272.38).abs() < 0.01, "{db}: {}", ion - solid);
        }
        // The two scales meet: 2 MnO4- + 3 Mn+2 + 2 H2O -> 5 MnO2 + 4 H+.
        let h = |key, phase| species_enthalpy(key, phase, "minteq.v4").unwrap();
        let heat = 5.0 * h("MnO2", Phase::Solid)
            - 2.0 * h("MnO4-", Phase::Aqueous)
            - 3.0 * h("Mn+2", Phase::Aqueous);
        let hess = 5.0 * -520.03 + 2.0 * 541.4 + 3.0 * 220.75 + 2.0 * 285.83;
        assert!((heat - hess).abs() < 3.0, "{heat} against {hess}");
    }

    /// Hydroxide that a reaction made is priced; hydroxide that only balances
    /// ions poured without their partner is not.
    #[test]
    fn hydroxide_from_a_reaction_is_priced_and_from_bare_ions_is_not() {
        let portion = |key: &str, moles, phase| Portion {
            species: SpeciesId::new(key),
            moles: Moles(moles),
            phase,
        };
        let aq = |key, moles| portion(key, moles, Phase::Aqueous);
        let before = [
            aq("Na+", 0.006),
            aq("SO3-2", 0.003),
            aq("K+", 0.002),
            aq("MnO4-", 0.002),
        ];
        let after = [
            aq("Na+", 0.006),
            aq("SO4-2", 0.003),
            aq("K+", 0.002),
            portion("MnO2", 0.002, Phase::Solid),
        ];
        let quote = heat_quote(&before, 0.0, &after, 0.002, &[], "minteq.v4").unwrap();
        assert!(quote.unpriced.is_none(), "{:?}", quote.unpriced);
        // 476.4 kJ per permanganate from the formation enthalpies.
        assert!(
            (quote.released_j - 953.0).abs() < 10.0,
            "{}",
            quote.released_j
        );
        let bare = [aq("Na+", 0.002)];
        assert!(heat_quote(&bare, 0.0, &bare, 0.002, &[], "minteq.v4").is_err());
    }
}
