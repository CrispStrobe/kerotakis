//! Solid dissolution stoichiometry, pricing routes, and hydroxide-equivalent lookups.

use super::*;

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

pub(super) fn curated_solid(key: &str, db_tag: &str) -> Option<Result<f64, Unpriced>> {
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
pub(super) const EVALUATIONS_KJ: f64 = 20.0;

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
pub(super) fn formation_solid(key: &str, db_tag: &str) -> Option<f64> {
    formation_neat(key, Phase::Solid, db_tag)
}

/// The same for any neat reagent, solid or liquid.
pub(super) fn formation_neat(key: &str, phase: Phase, db_tag: &str) -> Option<f64> {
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
pub(super) fn measured_solid(key: &str, db_tag: &str) -> Option<f64> {
    let heat = species::lookup_key(key)?.dissolution_enthalpy_kj?;
    Some(dissolved_salt(key, db_tag)? - heat)
}

/// The ions a salt goes into solution as, one per dissolved element, and the
/// waters formed. `None` unless atoms and charge balance with protons alone.
pub(super) fn ions_of(key: &str) -> Option<(Vec<(&'static str, f64)>, f64)> {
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

pub(super) fn charge_of(ions: &[(&'static str, f64)]) -> f64 {
    ions.iter()
        .filter_map(|(ion, n)| {
            let formula = species::lookup_key(ion)?.formula;
            Some(n * kerotakis_core::stoich::parse_formula(formula).ok()?.charge)
        })
        .sum()
}

/// A salt already in solution but named whole: the sum of its ions.
pub(super) fn dissolved_salt(key: &str, db_tag: &str) -> Option<f64> {
    let (ions, _) = ions_of(key)?;
    ions.iter()
        .map(|(ion, n)| Some(n * aqueous_enthalpy(ion, db_tag)?))
        .sum()
}

/// A molecule that goes into water whole, such as solid iodine or chlorine
/// gas: its dissolved price less the heat of dissolving.
pub(super) fn formation_molecule(key: &str, phase: Phase, db_tag: &str) -> Option<f64> {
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
pub(super) fn elemental_metal(key: &str, db_tag: &str) -> Option<f64> {
    let couple = kerotakis_core::displacement::displacing_couple(key)?;
    let ion = aqueous_enthalpy(couple.oxidised, db_tag)?;
    Some(couple.oxidised_per_reduced * (ion - couple.dfh_oxidised_kj))
}

/// The basis ion each element is counted in when a dissolved species is priced
/// from formation enthalpies.
pub(super) const REFERENCE_IONS: &[(&str, &str)] = &[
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
pub(super) fn formation_by_redox(key: &str, phase: Phase, db_tag: &str) -> Option<f64> {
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
