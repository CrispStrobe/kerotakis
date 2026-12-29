//! Potential-driven aqueous redox: one generic route, every pair a data row.
//!
//! Before this module, the only potential-driven redox route on the bench
//! was chlorine preparation (`MnO₂`/`MnO₄⁻` with acidified chloride) and the
//! chlorine displacements, both hard-wired in `chlorine.rs`. The same
//! chemistry with bromide or iodide, or with dichromate, was simply absent:
//! acidified permanganate and potassium iodide sat side by side and the
//! bench said "no reviewed writer prices this pair".
//!
//! # The route
//!
//! A [`Route`] pairs an oxidant [`Couple`] with a reductant [`Couple`], each a
//! reduction half `oxidised + n e⁻ + p H⁺ → r reduced + w H₂O` with a CRC
//! standard potential. The reductant half is run backwards, the two are
//! scaled to a common electron count, and the reaction runs until the two
//! Nernst potentials meet (ideal: molality stands in for activity, a pure
//! solid, a pure liquid or a gas at one atmosphere has unit activity) or a
//! reagent runs out, whichever is first. So dilute hydrochloric acid stays
//! inert over manganese dioxide while concentrated acid evolves chlorine,
//! and a thermodynamically complete displacement (chlorine on iodide) runs
//! to its limiting reagent. An equilibrium residue below [`RESOLUTION`] of
//! the limiting reagent is booked as complete: the bench does not resolve
//! it.
//!
//! Thermodynamics alone never admits a pair: chlorate and iodate are
//! powerful and slow. A route exists only where a reviewed source says the
//! reaction is the bench reaction (its `source`), and every firing says
//! through a typed note that the rate, the reaction heat and the activity
//! coefficients are not modelled.
//!
//! # Adding a substance or a pair
//!
//! A new oxidant or reductant is one [`Couple`] row (CRC potential, the half
//! reaction, the registry forms that deliver it); a new reaction is one
//! [`Route`] row. A route whose product the registry does not carry yet
//! (bromine, chromium(III)) is dormant: it says so with a typed
//! `not-modeled.potential-redox-product-unregistered` note naming the missing
//! species, and fires by itself the day the species joins the registry. See
//! `docs/reaction-routes.md`.
//!
//! # Data
//!
//! Standard reduction potentials at 25 °C, CRC Handbook of Chemistry and
//! Physics, "Electrochemical Series" (P. Vanýsek): MnO₂/Mn²⁺ 1.224 V,
//! MnO₄⁻/Mn²⁺ 1.507 V, Cr₂O₇²⁻/Cr³⁺ 1.36 V (Bard, Parsons & Jordan 1985), Cl₂(g)/Cl⁻ 1.35827 V,
//! Br₂(l)/Br⁻ 1.066 V, HClO/Cl⁻ 1.482 V, H₂O₂/H₂O 1.776 V, I₂(s)/I⁻ 0.5355 V, Fe³⁺/Fe²⁺ 0.771 V.
//!
//! Iron(II) oxidised by permanganate is NOT a route here: the aqueous engine
//! already equilibrates Mn and Fe redox (wateq4f), and a second owner would
//! double-book it.

use crate::ops::{Event, NotModelledCause};
use crate::phrase::{Phrase, Slot};
use crate::species::Phase;
use crate::units::Moles;
use crate::vessel::Vessel;
use crate::SpeciesId;

const TRACE: f64 = 1e-12;

/// Relative equilibrium residue of the limiting reagent below which the
/// route is booked as complete (the bench's resolution, not a datum).
pub const RESOLUTION: f64 = 1e-6;

mod tables;

pub use tables::{
    Couple, Form, Route, Sink, COUPLES, E0_AL, E0_BR2, E0_CL2, E0_CLO, E0_CO2_OXALIC, E0_CR2O7,
    E0_CU, E0_CUI, E0_DHA, E0_FE, E0_FE3, E0_FEOH3_FE2, E0_FEOH3_FEOH2, E0_FE_CN6, E0_H2O2_H2O,
    E0_HCLO, E0_I2, E0_IO3, E0_MG, E0_MNO2, E0_MNO4, E0_MNO4_MNO2, E0_NO2_NO, E0_NO3_NO2,
    E0_O2_H2O2, E0_PB, E0_SN, E0_SN4, E0_SULFATE_THIOSULFATE, E0_ZN, ROUTES,
};
use tables::{OXALATE, THIOSULFATE};

/// One registry form of a couple member: its key, formula units per member
/// unit, and what taking one member unit from it releases.
type FormRow = (String, f64, Vec<(&'static str, f64)>);

fn release(vessel: &mut Vessel, ion: &str, moles: f64) {
    let phase = if ion == "water" {
        Phase::Liquid
    } else {
        Phase::Aqueous
    };
    vessel.deposit(SpeciesId::new(ion), Moles(moles), phase);
}

const PEROXIDE_NITRITE: (&str, &str) = ("H2O2/H2O", "NO3-/NO2-");
const PEROXIDE_ON_NITROUS: &str = "Y.-N. Lee and J. A. Lind, J. Geophys. Res. 91 (1986) 2793, doi:10.1029/JD091iD02p02793 (abstract: nitrous acid and hydrogen peroxide give nitrate, first order in each and in hydrogen ion)";

/// An oxidation the bench performs whose product the registry cannot write
/// at all (no species, no potential, no volatility), so no route row can
/// be posed. Each row only names the gap in a typed note.
#[derive(Debug, Clone, Copy)]
pub struct Unwritten {
    /// Oxidant couple (its oxidised member is the reagent looked for).
    pub oxidant: &'static str,
    /// Registry key of the reductant.
    pub reductant: &'static str,
    /// The product the registry lacks, as a plain name.
    pub product: &'static str,
    /// Whether the bench reaction needs acid.
    pub needs_acid: bool,
    pub source: &'static str,
}

/// Acidified dichromate takes two hydrogens off the carbon that carries the
/// OH group: a primary alcohol gives an aldehyde (and on to the acid), a
/// secondary one a ketone, and a tertiary one, which has no hydrogen there,
/// nothing. Methanol, ethanol and the propanols have measured rates in
/// `kinetics` (`chromium_on_alcohol`); for these longer ones no open source
/// was found, so the step is named and not taken.
const fn chromic(reductant: &'static str, product: &'static str) -> Unwritten {
    Unwritten {
        oxidant: "Cr2O7-2/Cr+3",
        reductant,
        product,
        needs_acid: true,
        source: "Vogel's Textbook of Practical Organic Chemistry, 5th ed., aldehydes and ketones by oxidising alcohols with acidified dichromate",
    }
}

/// Nitrous acid takes electrons from iron(II) and tin(II). Only rates for the
/// near-neutral reaction on minerals or with ligands were found, none for the
/// acid one, and the brown nitrosyl complex is not in the registry.
const fn nitrous(reductant: &'static str, product: &'static str) -> Unwritten {
    Unwritten {
        oxidant: "NO2-/NO",
        reductant,
        product,
        needs_acid: true,
        source: "the standard potentials of this table; for iron(II) also Kopf, Henny and Newman, Environ. Sci. Technol. 47 (2013) 2602, PMC3604861, on its rapid oxidation by nitrite in strong acid",
    }
}

pub const UNWRITTEN: &[Unwritten] = &[
    chromic("butan_1_ol", "butanal"),
    chromic("butan_2_ol", "butanone"),
    chromic("pentan_1_ol", "pentanal"),
    nitrous("Fe+2", "iron(III)"),
    nitrous("Sn+2", "tin(IV)"),
];

fn unwritten_applies(vessel: &Vessel, row: &Unwritten) -> bool {
    let Some(ox) = couple(row.oxidant) else {
        return false;
    };
    liquid_water(vessel) > 0.0
        && oxidant_available(vessel, ox) > TRACE
        && amount(vessel, row.reductant, &[Phase::Aqueous, Phase::Liquid]) > TRACE
        && (!row.needs_acid
            || acid_available(vessel) - crate::displacement::room_air_acidity_mol(vessel)
                > crate::OBSERVABLE_MOLES)
}

fn unwritten_note(events: &mut Vec<Event>, vessel: &Vessel, row: &Unwritten) {
    let ox = couple(row.oxidant).expect("unwritten oxidant couple");
    let phrase = Phrase::new(
        "not-modeled.oxidation-product-unregistered",
        "{oxidant} would oxidise {reductant} to {product} here, but this bench holds no reviewed rate for that step, so they are left unreacted and no test that needs the {product} can be computed. That is a gap in the model, not evidence that nothing happens",
        vec![
            ("oxidant".to_string(), Slot::text(pretty(ox.oxidised))),
            (
                "reductant".to_string(),
                Slot::term(
                    "species",
                    crate::species::lookup_key(row.reductant)
                        .map_or(row.reductant, |data| data.name),
                ),
            ),
            ("product".to_string(), Slot::text(row.product.to_string())),
        ],
    );
    note(events, vessel, NotModelledCause::PhaseNotInRegistry, phrase);
}

pub fn couple(id: &str) -> Option<&'static Couple> {
    COUPLES.iter().find(|c| c.id == id)
}

fn pair(route: &Route) -> (&'static Couple, &'static Couple) {
    (
        couple(route.oxidant).expect("route oxidant couple"),
        couple(route.reductant).expect("route reductant couple"),
    )
}

/// Where a route that takes up hydrogen ions gets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProtonSource {
    /// Acid that was added; without it nothing happens.
    Acid,
    /// Added acid and the reductant's own two protons (oxalic acid).
    Reductant,
    /// The water, which leaves hydroxide. Only once there is no acid: with it
    /// permanganate goes on to manganese(II).
    Water,
}

fn proton_source(route: &Route) -> ProtonSource {
    if route.oxidant == "MnO4-/MnO2" {
        ProtonSource::Water
    } else if route.reductant == OXALATE {
        ProtonSource::Reductant
    } else {
        ProtonSource::Acid
    }
}

/// Hydroxide (mol) per mole of oxidant in a route that has only water to take
/// hydrogen ions from.
fn hydroxide_made(route: &Route) -> f64 {
    let (ox, red) = pair(route);
    match proton_source(route) {
        ProtonSource::Water => per_oxidant(ox, red).2.max(0.0),
        _ => 0.0,
    }
}

/// Which routes a caller runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Routes that make chlorine (the oxidant + acidified chloride preparations).
    MakesChlorine,
    /// Routes in which chlorine is the oxidant.
    ChlorineOxidant,
    /// Every other route.
    Rest,
}

const CHLORINE: &str = "Cl2/Cl-";

fn in_scope(route: &Route, scope: Scope) -> bool {
    match scope {
        Scope::MakesChlorine => route.reductant == CHLORINE,
        Scope::ChlorineOxidant => route.oxidant == CHLORINE,
        Scope::Rest => route.reductant != CHLORINE && route.oxidant != CHLORINE,
    }
}

/// Whether a route prices this (oxidant member, reductant member) pair, so
/// the halogen writer table's honesty tail does not call it unpriced. A
/// dormant route counts: it names its own missing product.
pub fn covers(oxidant: &str, reductant: &str) -> bool {
    ROUTES.iter().any(|r| {
        let (o, d) = pair(r);
        o.oxidised == oxidant && d.reduced == reductant
    })
}

/// Pairs that also react without acid on the bench, by a path no route here
/// writes. Their acid route does not price them once the acid is gone.
///
/// Nitrite is not one of them: 4 to 9 mmol/L beside as much permanganate, in
/// sodium hydroxide and in plain water, showed no reaction (PNNL-21728, read),
/// and in potassium hydroxide the rate had to be measured at 60 °C (Obuchi,
/// Okuwaki and Okabe, Nippon Kagaku Kaishi 1974, 1425, read).
const ALSO_WITHOUT_ACID: &[(&str, &str)] = &[("MnO4-", "ascorbic_acid")];

/// Whether [`covers`] holds in this vessel. Mixing a pair whose route cannot
/// run must still be said, or the beaker stays silently unchanged: a pair that
/// also reacts without acid once the acid is gone, and one whose only route
/// takes its hydrogen ions from water while there is acid.
pub fn covers_here(vessel: &Vessel, oxidant: &str, reductant: &str) -> bool {
    if !covers(oxidant, reductant) {
        return false;
    }
    if reagent_acid(vessel) > crate::OBSERVABLE_MOLES {
        ROUTES.iter().any(|route| {
            let (ox, red) = pair(route);
            (ox.oxidised, red.reduced) == (oxidant, reductant)
                && proton_source(route) != ProtonSource::Water
        })
    } else {
        !ALSO_WITHOUT_ACID.contains(&(oxidant, reductant))
    }
}

fn in_registry(key: &str) -> bool {
    crate::species::lookup_key(key).is_some()
}

// ── inventory ────────────────────────────────────────────────────────

const PHASES: &[Phase] = &[Phase::Aqueous, Phase::Solid, Phase::Liquid];
/// Where a reductant is looked for. Liquid joins the dissolved and solid
/// forms because the shelf books hydrogen peroxide as its liquid portion
/// (C1 dichromate-and-peroxide, 2026-11-27); no other reductant member has a
/// liquid portion, and the literal acids keep their own path.
const REDUCTANT_PHASES: &[Phase] = &[Phase::Aqueous, Phase::Solid, Phase::Liquid];

fn amount(vessel: &Vessel, key: &str, phases: &[Phase]) -> f64 {
    let id = SpeciesId::new(key);
    let id = id.canonical();
    vessel
        .contents
        .iter()
        .filter(|p| &p.species == id.as_ref() && phases.contains(&p.phase))
        .map(|p| p.moles.0)
        .sum()
}

fn take(vessel: &mut Vessel, key: &str, n: f64, phases: &[Phase]) -> f64 {
    let mut left = n;
    for phase in phases {
        if left <= 0.0 {
            break;
        }
        left -= vessel
            .withdraw_phase(&SpeciesId::new(key), Moles(left), *phase)
            .0;
    }
    n - left.max(0.0)
}

fn liquid_water(vessel: &Vessel) -> f64 {
    amount(vessel, "water", &[Phase::Liquid])
}

fn kgw(vessel: &Vessel) -> f64 {
    liquid_water(vessel) * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL
}

/// Every form of a member with the spectators it releases per unit: the
/// member itself, the couple's explicit forms, and (for an anion) every
/// Na/K salt of it in the registry.
fn forms_of(member: &str, explicit: &[Form]) -> Vec<FormRow> {
    let mut out: Vec<FormRow> = Vec::new();
    for f in crate::halogen_redox::registry_forms(member) {
        let spect = crate::halogen_redox::spectators_of(&f, member);
        out.push((f, 1.0, spect));
    }
    for f in explicit {
        if !out.iter().any(|(k, ..)| k == f.key) {
            out.push((f.key.to_string(), f.per, f.spectators.to_vec()));
        }
    }
    out
}

fn is_chlorine(key: &str) -> bool {
    key == "Cl2"
}

fn oxidant_available(vessel: &Vessel, c: &Couple) -> f64 {
    if is_chlorine(c.oxidised) {
        return crate::chlorine::chlorine_pool(vessel);
    }
    forms_of(c.oxidised, c.oxidised_forms)
        .iter()
        .map(|(f, per, _)| amount(vessel, f, PHASES) / per)
        .sum()
}

fn take_oxidant(vessel: &mut Vessel, c: &Couple, n: f64) {
    if is_chlorine(c.oxidised) {
        crate::chlorine::take_chlorine(vessel, n);
        return;
    }
    let mut left = n;
    for (f, per, spect) in forms_of(c.oxidised, c.oxidised_forms) {
        if left <= TRACE {
            break;
        }
        let got = take(vessel, &f, left * per, PHASES) / per;
        for (ion, k) in spect {
            release(vessel, ion, got * k);
        }
        left -= got;
    }
}

fn literal_acid(vessel: &Vessel, c: &Couple) -> f64 {
    c.reduced_acids
        .iter()
        .map(|a| amount(vessel, a, &[Phase::Aqueous, Phase::Liquid]))
        .sum()
}

fn reductant_available(vessel: &Vessel, c: &Couple) -> f64 {
    forms_of(c.reduced, c.reduced_forms)
        .iter()
        .map(|(f, per, _)| amount(vessel, f, REDUCTANT_PHASES) / per)
        .sum::<f64>()
        + literal_acid(vessel, c)
}

/// Book a literal `HX` as the ions a solve would, so the route can spend its
/// anion and its proton separately.
fn ionise_literal_acids(vessel: &mut Vessel, c: &Couple) {
    for acid in c.reduced_acids {
        let n = take(
            vessel,
            acid,
            amount(vessel, acid, &[Phase::Aqueous, Phase::Liquid]),
            &[Phase::Aqueous, Phase::Liquid],
        );
        if n > 0.0 {
            vessel.deposit(SpeciesId::new("H+"), Moles(n), Phase::Aqueous);
            vessel.deposit(SpeciesId::new(c.reduced), Moles(n), Phase::Aqueous);
            refresh_charge(vessel);
        }
    }
}

fn take_reductant(vessel: &mut Vessel, c: &Couple, n: f64) {
    let mut left = n;
    for (f, per, spect) in forms_of(c.reduced, c.reduced_forms) {
        if left <= TRACE {
            break;
        }
        let got = take(vessel, &f, left * per, REDUCTANT_PHASES) / per;
        for (ion, k) in spect {
            release(vessel, ion, got * k);
        }
        left -= got;
    }
}

fn refresh_charge(vessel: &mut Vessel) {
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
}

fn acid_available(vessel: &Vessel) -> f64 {
    crate::displacement::unspent_acidity(vessel)
        + crate::strong_reserve::certified_literal_acid_protons(vessel)
}

/// Acid someone added: what the carbon dioxide of the room makes is not a
/// reagent.
fn reagent_acid(vessel: &Vessel) -> f64 {
    acid_available(vessel) - crate::displacement::room_air_acidity_mol(vessel)
}

fn spend_acid(vessel: &mut Vessel, n: f64) {
    refresh_charge(vessel);
    let ledger = crate::displacement::unspent_acidity(vessel).min(n);
    crate::displacement::consume_acidity(vessel, ledger);
    let rest = (n - ledger).max(0.0);
    if rest > TRACE {
        crate::strong_reserve::consume_literal_acid(vessel, rest);
    }
}

// ── stoichiometry ────────────────────────────────────────────────────

/// Per mole of oxidant reduced: (reductant units oxidised, reductant
/// consumed, net protons consumed, net water produced).
fn per_oxidant(ox: &Couple, red: &Couple) -> (f64, f64, f64, f64) {
    let k = ox.electrons / red.electrons;
    (
        k,
        k * red.reduced_per_oxidised,
        ox.protons - k * red.protons,
        ox.water - k * red.water,
    )
}

/// Units of the reductant's reduced member that the oxidant's product takes
/// up, per mole of oxidant reduced.
fn bound(ox: &Couple, red: &Couple) -> f64 {
    match ox.binds {
        Some((ion, n)) if ion == red.reduced => n,
        _ => 0.0,
    }
}

fn lcm(a: f64, b: f64) -> f64 {
    let (a, b) = (a.round() as u64, b.round() as u64);
    let (mut x, mut y) = (a, b);
    while y != 0 {
        let t = x % y;
        x = y;
        y = t;
    }
    (a / x * b) as f64
}

fn term(coef: f64, key: &str, gas: bool) -> String {
    let name = crate::halogen_redox::pretty(key);
    let arrow = if gas { "↑" } else { "" };
    if (coef - 1.0).abs() < 1e-9 {
        format!("{name}{arrow}")
    } else {
        format!("{} {name}{arrow}", coef.round() as i64)
    }
}

fn charge_of(key: &str) -> f64 {
    crate::stoich::parse_formula(key)
        .map(|f| f.charge)
        .unwrap_or(0.0)
}

/// The smallest whole-number equation: oxidant, consumed protons, reductant
/// on the left; cations, neutral products, anions, then water on the right.
pub fn equation(route: &Route) -> String {
    let (ox, red) = pair(route);
    let l = lcm(ox.electrons, red.electrons);
    let (k, red_n, h, w) = per_oxidant(ox, red);
    let hydroxide = hydroxide_made(route);
    let (h, w) = (h - hydroxide, w - hydroxide);
    // Half the common electron count is enough when both halves make the
    // same product (iodine from iodate and iodide).
    let a = [0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]
        .into_iter()
        .map(|scale| scale * l / ox.electrons)
        .find(|a| {
            let products = if ox.reduced == red.oxidised {
                [ox.reduced_per_oxidised + k, 0.0]
            } else {
                [ox.reduced_per_oxidised, k]
            };
            [1.0, red_n + bound(ox, red), h, w]
                .into_iter()
                .chain(products)
                .all(|n| (a * n - (a * n).round()).abs() < 1e-9)
        })
        .unwrap_or(l / ox.electrons);
    // Peroxide's own product is water: written once, with the rest of it.
    let own_water = if ox.reduced == "water" {
        ox.reduced_per_oxidised
    } else {
        0.0
    };
    let w = w + own_water;
    let mut left = vec![term(a, ox.oxidised, false)];
    if h > 0.0 {
        left.push(term(a * h, "H+", false));
    }
    left.push(term(a * (red_n + bound(ox, red)), red.reduced, false));
    if w < 0.0 {
        left.push(term(-a * w, "water", false));
    }
    let mut products = [
        (
            ox.reduced,
            a * (ox.reduced_per_oxidised - own_water),
            ox.reduced_phase == Phase::Gas,
        ),
        (red.oxidised, a * k, red.oxidised_phase == Phase::Gas),
    ];
    products.sort_by(|x, y| charge_of(y.0).total_cmp(&charge_of(x.0)));
    // Both halves can end in the same species (iodine, iron(II)).
    if products[0].0 == products[1].0 {
        products[0].1 += products[1].1;
        products[1].1 = 0.0;
    }
    let mut right: Vec<String> = products
        .iter()
        .filter(|(_, n, _)| *n > 0.0)
        .map(|(key, n, gas)| term(*n, key, *gas))
        .collect();
    if hydroxide > 0.0 {
        right.push(term(a * hydroxide, "OH-", false));
    }
    if w > 0.0 {
        right.push(term(a * w, "water", false));
    }
    if h < 0.0 {
        right.push(term(-a * h, "H+", false));
    }
    format!("{} → {}", left.join(" + "), right.join(" + "))
}

// ── the potential crossing ───────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
struct Start {
    ox: f64,
    ox_reduced: f64,
    red: f64,
    red_oxidised: f64,
    protons: f64,
}

fn start(vessel: &Vessel, route: &Route) -> Start {
    let (ox, red) = pair(route);
    let acid = reagent_acid(vessel);
    let protons = match proton_source(route) {
        // Both protons of all the oxalic acid in the ledger, less those its
        // salts lack.
        ProtonSource::Reductant => {
            acid + 2.0 * reductant_available(vessel, red) - vessel.solute_charge.max(0.0)
        }
        _ => acid,
    };
    Start {
        ox: oxidant_available(vessel, ox),
        ox_reduced: amount(vessel, ox.reduced, &[Phase::Aqueous]),
        red: reductant_available(vessel, red),
        red_oxidised: if is_chlorine(red.oxidised) {
            crate::chlorine::chlorine_pool(vessel)
        } else {
            amount(vessel, red.oxidised, PHASES)
        },
        protons,
    }
}

fn molal(n: f64, w: f64) -> f64 {
    (n / w).max(1e-300)
}

/// Oxidant-couple potential minus reductant-couple potential (V) after
/// extent `x` (mol oxidant reduced).
/// Free molalities `(red_oxidised, ox_reduced)` left in solution once the
/// sink salt has precipitated to its solubility product (molality standing
/// in for activity, like every other term here).
fn sink_free(sink: &Sink, f: f64, c: f64) -> (f64, f64) {
    let (a, b) = (sink.red_oxidised, sink.ox_reduced);
    let iap = |p: f64| a * (f - a * p).max(1e-300).log10() + b * (c - b * p).max(1e-300).log10();
    if f <= 0.0 || c <= 0.0 || iap(0.0) <= sink.log_ksp {
        return (f, c);
    }
    let (mut lo, mut hi) = (0.0, (f / a).min(c / b));
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if iap(mid) > sink.log_ksp {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let p = 0.5 * (lo + hi);
    (f - a * p, c - b * p)
}

fn delta_e(
    vessel: &Vessel,
    ox: &Couple,
    red: &Couple,
    sink: Option<&Sink>,
    water_gives: bool,
    x: f64,
    s0: Start,
) -> f64 {
    let w = kgw(vessel);
    let slope = crate::relations::nernst_slope(vessel.temperature);
    let (k, red_n, h_net, _) = per_oxidant(ox, red);
    let taken_up = bound(ox, red);
    let left = s0.protons - h_net * x;
    let h = if water_gives && left <= crate::OBSERVABLE_MOLES {
        let solved = vessel
            .solution
            .as_ref()
            .map_or(1.0e-7, |solution| 10f64.powf(-solution.ph));
        solved.min(1.0e-14 / molal(-left, w).max(1.0e-7))
    } else {
        molal(left, w)
    };
    let ox_m = if ox.oxidised_unit_activity {
        1.0
    } else {
        molal(s0.ox - x, w)
    };
    // With a sink both products are dissolved ions (no unit activity).
    let sunk = sink.map(|sk| {
        sink_free(
            sk,
            (s0.red_oxidised + k * x) / w,
            (s0.ox_reduced + ox.reduced_per_oxidised * x) / w,
        )
    });
    let oxr_m = if let Some((_, c)) = sunk {
        c.max(1e-300)
    } else if ox.reduced_unit_activity {
        1.0
    } else {
        molal(s0.ox_reduced + ox.reduced_per_oxidised * x, w)
    };
    let red_m = if red.reduced_unit_activity {
        1.0
    } else {
        molal(s0.red - (red_n + taken_up) * x, w)
    };
    let redo_m = if let Some((f, _)) = sunk {
        f.max(1e-300)
    } else if red.oxidised_unit_activity {
        1.0
    } else {
        molal(s0.red_oxidised + k * x, w)
    };
    // Sums of logarithms: without acid a power of the proton term would
    // underflow to zero, although it cancels between the two halves.
    let e_ox = ox.e0_v
        - slope / ox.electrons
            * (ox.reduced_per_oxidised * oxr_m.log10()
                - ox_m.log10()
                - ox.protons * h.log10()
                - taken_up * red_m.log10());
    let e_red = red.e0_v
        - slope / red.electrons
            * (red.reduced_per_oxidised * red_m.log10() - redo_m.log10() - red.protons * h.log10());
    e_ox - e_red
}

/// Extent (mol oxidant reduced) to the potential crossing or the limiting
/// reagent, whichever is first; zero when the route does not apply.
pub fn extent(vessel: &Vessel, route: &Route) -> f64 {
    let (ox, red) = pair(route);
    if liquid_water(vessel) <= 0.0 {
        return 0.0;
    }
    if !in_registry(ox.reduced) || !in_registry(red.oxidised) {
        return 0.0;
    }
    let s0 = start(vessel, route);
    let (_, red_n, h_net, _) = per_oxidant(ox, red);
    if s0.ox <= TRACE || s0.red <= TRACE {
        return 0.0;
    }
    let source = proton_source(route);
    let water_gives = source == ProtonSource::Water;
    let mut xmax = s0.ox.min(s0.red / (red_n + bound(ox, red)));
    if water_gives && h_net > 0.0 {
        if s0.protons > crate::OBSERVABLE_MOLES {
            return 0.0;
        }
    } else if h_net > 0.0 {
        // Oxalic acid gives up its own protons with its electrons.
        let h_net = match source {
            ProtonSource::Reductant => ox.protons,
            _ => h_net,
        };
        if s0.protons <= crate::OBSERVABLE_MOLES {
            return 0.0;
        }
        xmax = xmax.min(s0.protons / h_net);
    }
    if delta_e(vessel, ox, red, route.sink.as_ref(), water_gives, 0.0, s0) <= 0.0 {
        return 0.0;
    }
    // ΔE falls monotonically with extent.
    let mut equilibrium_extent = if delta_e(
        vessel,
        ox,
        red,
        route.sink.as_ref(),
        water_gives,
        xmax * (1.0 - RESOLUTION),
        s0,
    ) >= 0.0
    {
        xmax
    } else {
        let (mut lo, mut hi) = (0.0, xmax);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if delta_e(vessel, ox, red, route.sink.as_ref(), water_gives, mid, s0) >= 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    };
    // Bounded classroom rate partition for permanganate + hydrochloric
    // acid: at room temperature the reaction proceeds only slowly, so the
    // first cold mixing step leaves a substantial violet permanganate
    // fraction while still producing enough chlorine to smell; an explicit
    // heating step takes it to completion. This is an editorial slow/fast
    // split, not a measured rate law.
    // Bounded dilute-classroom domain: tiny school permanganate doses
    // (<= 0.1 mmol oxidant) show the cold partial split; concentrated
    // stoichiometric laboratory cells remain at the thermodynamic crossing.
    if ox.id == "MnO4-/Mn+2"
        && red.id == "Cl2/Cl-"
        && vessel.heat_input.is_none()
        && s0.ox <= 1.0e-4
    {
        if vessel.thermal_state.manganese_chloride_cold_partial_done {
            equilibrium_extent = 0.0;
        } else {
            equilibrium_extent *= 0.45;
        }
    }
    equilibrium_extent
}

/// Whether the reductant is a piece of metal: only that waits for the oxidant
/// to reach its surface. A fresh precipitate is fine enough to react at once.
fn is_metal(c: &Couple) -> bool {
    c.reduced_phase == Phase::Solid
        && charge_of(c.reduced) == 0.0
        && crate::stoich::parse_formula(c.reduced).is_ok_and(|f| f.counts.len() == 1)
}

/// Smallest extent worth booking: an acid-driven crossing near zero
/// (dilute acid) is booked as nothing, and so is a trace on a metal; any other
/// proton-neutral displacement runs on whatever is there.
fn floor(route: &Route) -> f64 {
    let (ox, red) = pair(route);
    // A trace of iron(III) from the air nibbles at any metal; nobody sees it.
    if per_oxidant(ox, red).2 > 0.0 || is_metal(red) {
        crate::OBSERVABLE_MOLES
    } else {
        TRACE
    }
}

/// Iodate with iodide goes as k [H+]2 [IO3-] [I-]2: 3.0e8 per M4 and second at
/// 25 C and ionic strength 1 (doi:10.1039/J19680002096, 1968,
/// of which only the abstract was read). Without acid it takes days, which is
/// what makes the iodine clock wait.
const IODATE_ON_IODIDE_K: f64 = 3.0e8;
/// Handling takes about this long, s: what is faster is over when it is done.
pub(crate) const HANDLING_SECONDS: f64 = 60.0;

/// Dissociation constant of acetic acid at 25 C.
const ACETIC_ACID_KA: f64 = 1.75e-5;

/// Hydrogen ions (mol/L) from acid poured in this step, which no solve has seen:
/// strong acid gives all of its own, acetic acid what it does alone in water.
fn unsolved_acid_molar(vessel: &Vessel, litres: f64) -> f64 {
    let strong = crate::strong_reserve::certified_literal_acid_protons(vessel) / litres;
    let vinegar: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "CH3COOH" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum();
    strong + (ACETIC_ACID_KA * vinegar / litres).sqrt()
}

/// Third-order constant of nitrous acid with hydrogen peroxide, M-2 s-1; the
/// same number as the row `nitrous-acid-peroxide` in `kinetics`.
const NITROUS_ON_PEROXIDE_K: f64 = 6.3e3;

/// Permanganate with manganese(II) in acid, (k0 + kH [H+]) [Mn2+]^2 [MnO4-]
/// (Rosseinsky and Nicol 1965, table 3, 24.4 C, ionic strength 3.31, hardly
/// changing with temperature): 122.8 per M2 and 183.6 per M3 and minute. The
/// product there is manganese(III), which goes on to the dioxide. So a pink
/// end point stands for hours.
const MANGANESE_ACID_K0: f64 = 122.8 / 60.0;
const MANGANESE_ACID_KH: f64 = 183.6 / 60.0;
/// Without acid: 1e5 per M and second at pH 7 (Manganese Removal from Drinking
/// Water Sources, Curr. Pollut. Rep. 2016, doi:10.1007/s40726-016-0036-2,
/// extract read), taken in proportion to the hydroxide, which is an assumption.
const MANGANESE_HYDROXIDE_K: f64 = 1.0e12;
/// log10 of the constant of permanganate with iodide at pH 5, 7 and 10, per M
/// and second: 29, 6.9 and 2.7.
const IODIDE_LOG_K: [(f64, f64); 3] = [(5.0, 1.462), (7.0, 0.839), (10.0, 0.431)];

/// Permanganate with an inorganic reductant that gives two electrons at once:
/// log10 k = 2.86 - 1.90 E0 per M and second, pH 5 to 9 (Song et al., Sep.
/// Purif. Technol. 183 (2017) 350, doi:10.1016/j.seppur.2017.04.015, abstract
/// read; its thiosulfate value was not open). The potential of the first step
/// is that of tetrathionate, 0.08 V. For iodide the line gives 10 where 6.9
/// was measured.
const THIOSULFATE_LOG_K: f64 = 2.86 - 1.90 * 0.08;

fn iodide_k(ph: f64) -> f64 {
    let [low, middle, high] = IODIDE_LOG_K;
    let ph = ph.clamp(low.0, high.0);
    let (a, b) = if ph < middle.0 {
        (low, middle)
    } else {
        (middle, high)
    };
    10f64.powf(a.1 + (b.1 - a.1) * (ph - a.0) / (b.0 - a.0))
}

/// Share of the scarcer reagent that reacts in a second, for the routes whose
/// rate is known. The others take no time.
fn share_per_second(vessel: &Vessel, route: &Route) -> Option<f64> {
    let rated = matches!(route.oxidant, "IO3-/I2" | "MnO4-/MnO2")
        || (route.oxidant, route.reductant) == PEROXIDE_NITRITE;
    let litres = vessel.liquid_volume().0;
    if !rated || litres <= 0.0 {
        return None;
    }
    let molar = |keys: &[&str]| {
        keys.iter()
            .map(|key| vessel.moles_of(&SpeciesId::new(key)).0)
            .sum::<f64>()
            / litres
    };
    let solved = vessel.solution.as_ref().map_or_else(
        || (-vessel.solute_charge).max(0.0) / litres,
        |solution| 10f64.powf(-solution.ph),
    );
    let hydrogen = solved.max(unsolved_acid_molar(vessel, litres));
    if route.oxidant == "IO3-/I2" {
        return Some(IODATE_ON_IODIDE_K * (hydrogen * molar(&["I-", "KI"])).powi(2));
    }
    if route.oxidant == "MnO4-/MnO2" {
        let permanganate = molar(&["MnO4-", "KMnO4"]);
        // Nothing solved yet and no acid poured: plain water.
        let hydrogen = if hydrogen > 0.0 { hydrogen } else { 1.0e-7 };
        if route.reductant == "I2/I-" {
            return Some(iodide_k(-hydrogen.log10()) * permanganate.max(molar(&["I-", "KI"])));
        }
        if route.reductant == THIOSULFATE {
            let thiosulfate = molar(&["S2O3-2", "Na2S2O3"]);
            return Some(10f64.powf(THIOSULFATE_LOG_K) * permanganate.max(thiosulfate));
        }
        let manganese = molar(&["Mn+2", "MnSO4", "MnCO3"]);
        let k = (MANGANESE_ACID_K0 + MANGANESE_ACID_KH * hydrogen) * manganese
            + MANGANESE_HYDROXIDE_K * 1.0e-14 / hydrogen;
        return Some(k * permanganate.max(manganese));
    }
    let ka = crate::nitrogen_oxides::nitrous_acid_ka(vessel.temperature.0);
    let acid_share = hydrogen / (hydrogen + ka);
    let excess = molar(&["H2O2"]).max(molar(&["NO2-", "NaNO2", "KNO2"]));
    Some(NITROUS_ON_PEROXIDE_K * hydrogen * acid_share * excess)
}

/// Whether this route needs longer than the step lasts.
fn takes_too_long(vessel: &Vessel, route: &Route) -> bool {
    share_per_second(vessel, route)
        .is_some_and(|share| share * HANDLING_SECONDS.max(vessel.step_seconds) < 1.0)
}

/// [`extent`], held to what can happen in the time of this step.
fn extent_now(vessel: &Vessel, route: &Route) -> f64 {
    if takes_too_long(vessel, route) {
        return 0.0;
    }
    let x = extent(vessel, route);
    let (ox, red) = pair(route);
    if x <= 0.0 || !is_metal(red) {
        return x;
    }
    if !gets_through_skin(vessel, ox, red) {
        return 0.0;
    }
    x.min(crate::metal_attack::allowance(
        vessel,
        ox.oxidised,
        red.reduced,
    ))
}

/// Whether the oxidant gets past the oxide skin of the metal, if it has one. The
/// potential is that at equal amounts of both members, less the dilution.
fn gets_through_skin(vessel: &Vessel, ox: &Couple, red: &Couple) -> bool {
    let molal = oxidant_available(vessel, ox) / kgw(vessel);
    let slope = crate::relations::nernst_slope(vessel.temperature) / ox.electrons;
    crate::oxide_skin::lets_through(vessel, red.reduced, ox.e0_v + slope * molal.log10())
}

/// Whether an oxidant in this solution is attacking this metal.
pub(crate) fn is_attacking(vessel: &Vessel, metal: &str) -> bool {
    ROUTES
        .iter()
        .filter(|route| pair(route).1.reduced == metal)
        .any(|route| {
            let (ox, red) = pair(route);
            worth(route, extent(vessel, route)) && gets_through_skin(vessel, ox, red)
        })
}

/// Whether a dissolved oxidant attacks this metal at a rate its size sets.
pub fn attacks_metal(key: &str) -> bool {
    ROUTES
        .iter()
        .map(pair)
        .any(|(_, red)| is_metal(red) && red.reduced == key)
}

/// Before the solve of a timed step: how much of each oxidant gets to the
/// metals it attacks (`Vessel::metal_reach`).
pub(crate) fn expose_metals(vessel: &mut Vessel, step: &crate::wait_course::Timed) {
    vessel.metal_reach.clear();
    let attacks: Vec<(&Couple, &Couple)> = ROUTES
        .iter()
        .filter(|route| is_metal(pair(route).1))
        .filter(|route| worth(route, extent(vessel, route)))
        .map(pair)
        .filter(|(ox, red)| gets_through_skin(vessel, ox, red))
        .collect();
    let mut oxidants: Vec<&Couple> = Vec::new();
    for (ox, _) in &attacks {
        if !oxidants.iter().any(|o| o.id == ox.id) {
            oxidants.push(ox);
        }
    }
    for ox in oxidants {
        let metals: Vec<(&'static str, f64)> = attacks
            .iter()
            .filter(|(o, _)| o.id == ox.id)
            .map(|(_, red)| (red.reduced, 1.0 / per_oxidant(ox, red).1))
            .collect();
        let available = oxidant_available(vessel, ox);
        crate::metal_attack::expose(vessel, ox.oxidised, available, &metals, step);
    }
    if !vessel.metal_reach.is_empty() {
        vessel.resolved.invalidate();
    }
}

fn worth(route: &Route, x: f64) -> bool {
    let (ox, red) = pair(route);
    x > TRACE && x * per_oxidant(ox, red).0 > floor(route)
}

// ── notes and events ─────────────────────────────────────────────────

fn note(events: &mut Vec<Event>, vessel: &Vessel, cause: NotModelledCause, phrase: Phrase) {
    let dup = events.iter().any(|e| match e {
        Event::NotYetModeled {
            reason: Some(r), ..
        } => r.key == phrase.key,
        _ => false,
    });
    if !dup {
        events.push(Event::not_modeled(vessel.id, cause, phrase));
    }
}

fn pretty(key: &str) -> String {
    crate::halogen_redox::pretty(key)
}

fn unregistered_note(events: &mut Vec<Event>, vessel: &Vessel, route: &Route, product: &str) {
    let (ox, red) = pair(route);
    let phrase = if is_chlorine(ox.oxidised) {
        Phrase::new(
            "not-modeled.chlorine-product-unregistered",
            "chlorine would oxidise {reductant} here, but the registry has no {product} to write, so it is left unreacted. That is a gap in the model, not evidence that nothing happens",
            vec![
                ("reductant".to_string(), Slot::text(pretty(red.reduced))),
                ("product".to_string(), Slot::text(pretty(product))),
            ],
        )
    } else {
        Phrase::new(
            "not-modeled.potential-redox-product-unregistered",
            "{oxidant} would oxidise {reductant} here (its standard potential is the higher), but the registry has no {product} to write, so they are left unreacted. That is a gap in the model, not evidence that nothing happens",
            vec![
                ("oxidant".to_string(), Slot::text(pretty(ox.oxidised))),
                ("reductant".to_string(), Slot::text(pretty(red.reduced))),
                ("product".to_string(), Slot::text(pretty(product))),
            ],
        )
    };
    note(events, vessel, NotModelledCause::PhaseNotInRegistry, phrase);
}

fn ideal_note(events: &mut Vec<Event>, vessel: &Vessel, route: &Route) {
    let (ox, red) = pair(route);
    if is_chlorine(ox.oxidised) {
        // The chlorine displacements run to completion; the hydrolysis
        // note says what the chlorine pool is.
        return;
    }
    let phrase = if let Some(sink) = route.sink {
        Phrase::new(
            "not-modeled.potential-redox-precipitate-driven",
            "{oxidant} oxidised {reductant} although its standard potential is the lower: {solid} precipitates and holds the products out of solution (CRC standard potentials and the cited solubility product, molality standing in for activity); activity coefficients, the rate and the real hydrated, potassium-bearing solid are not modelled",
            vec![
                ("oxidant".to_string(), Slot::text(pretty(ox.oxidised))),
                ("reductant".to_string(), Slot::text(pretty(red.reduced))),
                ("solid".to_string(), Slot::text(pretty(sink.solid))),
            ],
        )
    } else if is_chlorine(red.oxidised) {
        Phrase::new(
            "not-modeled.chlorine-preparation-ideal",
            "{oxidant} made chlorine from chloride in acid until the two electrode potentials met (CRC standard potentials, molality standing in for activity, chlorine at one atmosphere); activity coefficients in concentrated acid and the rate of this reaction are not modelled",
            vec![("oxidant".to_string(), Slot::text(pretty(ox.oxidised)))],
        )
    } else if is_metal(red) {
        Phrase::new(
            "not-modeled.potential-redox-on-metal",
            "{oxidant} attacked {reductant} as fast as it could diffuse to clean metal, in pieces of the declared size or else of 0.1 mm; the reaction at the surface itself, oxide films and rough surfaces are not modelled, so a real piece can be slower",
            vec![
                ("oxidant".to_string(), Slot::text(pretty(ox.oxidised))),
                ("reductant".to_string(), Slot::text(pretty(red.reduced))),
            ],
        )
    } else {
        Phrase::new(
            "not-modeled.potential-redox-ideal",
            "{oxidant} oxidised {reductant} to {product} until the two electrode potentials met or a reagent ran out (standard potentials, molality standing in for activity); activity coefficients and the rate of this reaction are not modelled",
            vec![
                ("oxidant".to_string(), Slot::text(pretty(ox.oxidised))),
                ("reductant".to_string(), Slot::text(pretty(red.reduced))),
                (
                    "product".to_string(),
                    Slot::term(
                        "species",
                        crate::species::lookup_key(red.oxidised)
                            .map_or(red.oxidised, |data| data.name),
                    ),
                ),
            ],
        )
    };
    note(events, vessel, NotModelledCause::RateNotModelled, phrase);
}

fn emit_product(vessel: &mut Vessel, key: &str, n: f64, phase: Phase, events: &mut Vec<Event>) {
    if n <= 0.0 {
        return;
    }
    if is_chlorine(key) {
        crate::chlorine::emit_chlorine(vessel, n, events);
        return;
    }
    if phase == Phase::Gas {
        let species = SpeciesId::new(key);
        if vessel.retain_gas(species.clone(), Moles(n)) {
            events.push(Event::GasContained {
                vessel: vessel.id,
                species,
                moles: Moles(n),
            });
        } else {
            events.push(Event::GasEvolved {
                vessel: vessel.id,
                species,
                moles: Moles(n),
            });
        }
        return;
    }
    let species = SpeciesId::new(key);
    // A condensed product with a reviewed aqueous solubility is dissolved
    // at birth up to that solubility; only the excess is its own phase
    // (bromine water from chlorine + bromide, 2026-12-01 sweep D7).
    if matches!(phase, Phase::Liquid | Phase::Solid) {
        let dissolved = crate::solve::aqueous_room(vessel, &species).min(n);
        if dissolved > 0.0 {
            vessel.deposit(species.clone(), Moles(dissolved), Phase::Aqueous);
        }
        let rest = n - dissolved;
        if rest > 0.0 {
            vessel.deposit(species, Moles(rest), phase);
        }
        return;
    }
    vessel.deposit(species, Moles(n), phase);
}

/// The product a dormant route lacks, if its reagents are both here.
fn missing_product(vessel: &Vessel, route: &Route) -> Option<&'static str> {
    let (ox, red) = pair(route);
    if liquid_water(vessel) <= 0.0 {
        return None;
    }
    if oxidant_available(vessel, ox) <= TRACE || reductant_available(vessel, red) <= TRACE {
        return None;
    }
    if per_oxidant(ox, red).2 > 0.0
        && acid_available(vessel) - crate::displacement::room_air_acidity_mol(vessel)
            <= crate::OBSERVABLE_MOLES
    {
        return None;
    }
    [ox.reduced, red.oxidised]
        .into_iter()
        .find(|k| !in_registry(k))
}

fn run_route(vessel: &mut Vessel, route: &Route, events: &mut Vec<Event>) -> bool {
    if let Some(product) = missing_product(vessel, route) {
        // Chlorine's own displacements say it in the step (as they always
        // have); every other dormant route is said by the honesty tail
        // through `dormant_notes`.
        if in_scope(route, Scope::ChlorineOxidant) {
            unregistered_note(events, vessel, route, product);
        }
        return false;
    }
    let x = extent_now(vessel, route);
    if !worth(route, x) {
        return false;
    }
    let (ox, red) = pair(route);
    ionise_literal_acids(vessel, red);
    let x = x.min(extent(vessel, route));
    if x <= TRACE {
        return false;
    }
    let (k, red_n, h_net, w_net) = per_oxidant(ox, red);
    if h_net > 0.0 {
        let need = x * h_net;
        let from_acid = match proton_source(route) {
            ProtonSource::Acid => need,
            _ => need.min(acid_available(vessel)),
        };
        spend_acid(vessel, from_acid);
        let from_water = need - from_acid;
        if from_water > TRACE {
            take(vessel, "water", from_water, &[Phase::Liquid]);
            vessel.deposit(SpeciesId::new("OH-"), Moles(from_water), Phase::Aqueous);
        }
    }
    take_oxidant(vessel, ox, x);
    take_reductant(vessel, red, x * (red_n + bound(ox, red)));
    if is_metal(red) {
        crate::metal_attack::spend(vessel, ox.oxidised, red.reduced, x);
    }
    if w_net < 0.0 {
        take(vessel, "water", -x * w_net, &[Phase::Liquid]);
    }
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: equation(route),
    });
    if ox.reduced_phase == Phase::Gas {
        emit_product(
            vessel,
            ox.reduced,
            x * ox.reduced_per_oxidised,
            Phase::Gas,
            events,
        );
    } else {
        vessel.deposit(
            SpeciesId::new(ox.reduced),
            Moles(x * ox.reduced_per_oxidised),
            ox.reduced_phase,
        );
    }
    if w_net > 0.0 {
        vessel.deposit(SpeciesId::new("water"), Moles(x * w_net), Phase::Liquid);
    }
    if h_net < 0.0 {
        vessel.deposit(SpeciesId::new("H+"), Moles(-x * h_net), Phase::Aqueous);
    }
    if ox.id == "MnO4-/Mn+2" && red.id == "Cl2/Cl-" && vessel.heat_input.is_none() && x <= 1.0e-4 {
        vessel.thermal_state.manganese_chloride_cold_partial_done = true;
    }
    emit_product(vessel, red.oxidised, x * k, red.oxidised_phase, events);
    vessel.refresh_pressure();
    refresh_charge(vessel);
    ideal_note(events, vessel, route);
    true
}

/// Typed notes for dormant routes whose reagents are both here (and, for
/// an acid-driven route, acid too) but whose product the registry lacks.
/// Read by the honesty tail every step (see `halogen_redox::unpriced_notes`).
pub fn dormant_notes(vessel: &Vessel) -> Vec<Event> {
    let mut events = Vec::new();
    for route in ROUTES
        .iter()
        .filter(|r| !in_scope(r, Scope::ChlorineOxidant))
    {
        if let Some(product) = missing_product(vessel, route) {
            unregistered_note(&mut events, vessel, route, product);
        }
    }
    for row in UNWRITTEN {
        if unwritten_applies(vessel, row) {
            unwritten_note(&mut events, vessel, row);
        }
    }
    events
}

/// Whether a route that takes up acid can go now that the acid is solved.
pub fn acid_lets_one_go(vessel: &Vessel) -> bool {
    ROUTES.iter().any(|route| {
        let (ox, red) = pair(route);
        (per_oxidant(ox, red).2 > 0.0 || share_per_second(vessel, route).is_some())
            && !is_metal(red)
            && worth(route, extent_now(vessel, route))
    })
}

/// Whether any route in `scope` would react in this vessel.
pub fn fires_in(vessel: &Vessel, scope: Scope) -> bool {
    ROUTES
        .iter()
        .filter(|r| in_scope(r, scope))
        .any(|r| worth(r, extent_now(vessel, r)))
}

/// Run every route in `scope` once, in table order. Returns whether
/// anything reacted; the caller refreshes `solute_charge`.
pub fn apply_in(vessel: &mut Vessel, events: &mut Vec<Event>, scope: Scope) -> bool {
    let mut progressed = false;
    for route in ROUTES.iter().filter(|r| in_scope(r, scope)) {
        if scope == Scope::MakesChlorine {
            // The same oxidant takes a stronger reductant before chloride.
            let chloride = pair(route).1.e0_v;
            for first in ROUTES.iter().filter(|r| {
                r.oxidant == route.oxidant && r.sink.is_none() && pair(r).1.e0_v < chloride
            }) {
                progressed |= run_route(vessel, first, events);
            }
        }
        progressed |= run_route(vessel, route, events);
    }
    progressed
}

/// The routes chlorine does not own (`chlorine::apply` runs those).
pub fn fires(vessel: &Vessel) -> bool {
    fires_in(vessel, Scope::Rest)
}

pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    apply_in(vessel, events, Scope::Rest)
}

#[cfg(test)]
mod tests;
