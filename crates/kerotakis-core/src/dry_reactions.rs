//! Hot dry reactions between a solid and a vapour, decided by formation data.
//!
//! Four classes share one decision:
//!
//! * **A vapour takes the oxygen out of a metal oxide.** Hydrogen leaves as
//!   water, carbon monoxide as carbon dioxide, and an alcohol with a hydrogen
//!   on its carbinol carbon as its aldehyde or ketone and water. A tertiary
//!   alcohol has no such hydrogen and no row.
//! * **Hot charcoal takes it out as well**, leaving as carbon dioxide, or as
//!   carbon monoxide where only that is downhill, as over zinc oxide above
//!   about 990 °C.
//! * **A more active metal takes it over**, solid from solid: zinc,
//!   aluminium or magnesium from the oxides of copper, lead and iron, as in
//!   thermite. Nothing leaves, and the heat stays in the vessel.
//! * **An acid salt drives out a volatile acid.** A hydrogen sulfate heated
//!   dry with a chloride, bromide or nitrate leaves the neutral sulfate, and
//!   the acid goes off as gas.
//!
//! # What decides
//!
//! ΔrG(T) = ΔrH − T·ΔrS from the 298.15 K values in [`FORMATION`], taken as
//! constant with temperature. A cross-check against the full heat-capacity
//! curves (the CEA crate's tests) puts that within 13 kJ/mol up to 1100 K.
//! Copper, lead and iron(III) oxides are reduced; zinc, magnesium and
//! aluminium oxides are not.
//!
//! * In a vessel open to the room the product gases drift off, so a reaction
//!   with ΔrG < 0 at one bar runs on, and one with ΔrG > 0 does not start.
//!   For the acid salts this gives each pair its own temperature: about
//!   100 °C for sodium chloride, 150 °C for sodium bromide.
//! * In a vessel that keeps its gas it stops at the equilibrium quotient.
//! * An alcohol over an oxide hydrogen cannot reduce gives off its hydrogen
//!   instead, so for alcohols the hydrogen row must be downhill as well.
//!
//! The oxide surface must also be hot enough to react within a lesson
//! ([`Oxide::onset_k`]). The surface that counts is the one the vapour first
//! meets: an alcohol dropped on hot oxide is judged at the oxide's
//! temperature before the drop ([`HotContact`]).
//!
//! # What limits it
//!
//! The scarcer reagent, the equilibrium, or the heat: a reaction that takes
//! heat stops when the solids have cooled to the temperature it needs. No
//! rate is claimed, so the amount is an upper bound for a short heating.
//! Two side reactions are left out: hot hydrogen sulfate oxidises a little of
//! the hydrogen bromide to bromine, and alcohols also burn further than the
//! aldehyde over an excess of oxide.

use crate::ops::{Event, NotModelledCause};
use crate::phrase::Phrase;
use crate::species::{Phase, PhaseTransitions, SpeciesData, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::{Headspace, ThermalMode, Vessel};
use serde::{Deserialize, Serialize};

const TRACE: f64 = 1e-9;
const R_J: f64 = 8.314_462_618;
/// Gas constant in L·bar/(mol·K).
const R_L_BAR: f64 = 0.083_144_626;

/// Standard enthalpy of formation and entropy at 298.15 K.
#[derive(Debug, Clone, Copy)]
pub struct Formation {
    pub key: &'static str,
    pub enthalpy_kj: f64,
    pub entropy_j: f64,
    /// Record name in the vendored NASA CEA `thermo.inp` (or its Robie and
    /// Hemingway supplement), or the citation of a value read elsewhere.
    pub source: &'static str,
}

const fn row(key: &'static str, h: f64, s: f64, source: &'static str) -> Formation {
    Formation {
        key,
        enthalpy_kj: h,
        entropy_j: s,
        source,
    }
}

const TN_270_8: &str = "D. D. Wagman et al., Selected Values of Chemical Thermodynamic Properties, NBS Technical Note 270-8 (1981), a United States Government work; read in the archive.org scan selectedvaluesof2708wagm, converted at 4.184 J/cal";

/// Every value but the two hydrogen sulfates is the vendored NASA CEA record
/// named beside it, evaluated at 298.15 K; a test in the CEA crate holds the
/// two together.
pub const FORMATION: &[Formation] = &[
    row("CuO", -155.64, 42.63, "CuO(cr)"),
    row("Cu2O", -170.71, 92.40, "Cu2O(cr)"),
    row("Cu", 0.0, 33.15, "Cu(cr)"),
    row("Fe2O3", -824.25, 87.40, "Fe2O3(cr)"),
    row("Fe3O4", -1118.38, 146.15, "Fe3O4(cr)"),
    row("Fe", 0.0, 27.32, "Fe(a)"),
    row("PbO", -218.60, 67.84, "PbO(II-r)"),
    row("Pb", 0.0, 64.80, "Pb(cr)"),
    row("ZnO", -350.50, 43.20, "ZnO(cr)"),
    row("Zn", 0.0, 41.63, "Zn(cr)"),
    row("MgO", -601.60, 26.95, "MgO(cr)"),
    row("Mg", 0.0, 32.54, "Mg(cr)"),
    row("Al2O3", -1675.70, 50.92, "AL2O3(a)"),
    row("Al", 0.0, 28.30, "AL(cr)"),
    row("H2", 0.0, 130.68, "H2"),
    row("water", -241.83, 188.83, "H2O"),
    row("C", 0.0, 5.74, "C(gr)"),
    row("CO", -110.54, 197.66, "CO"),
    row("CO2", -393.51, 213.79, "CO2"),
    row("methanol", -200.94, 239.81, "CH3OH"),
    row("formaldehyde", -108.58, 218.76, "HCHO,formaldehy"),
    row("ethanol", -234.95, 280.59, "C2H5OH"),
    row("acetaldehyde", -166.19, 263.95, "CH3CHO,ethanal"),
    row("propan_1_ol", -255.20, 323.37, "C3H8O,1propanol"),
    row("propanal", -186.00, 300.87, "C3H6O,propanal"),
    row("isopropanol", -272.70, 309.23, "C3H8O,2propanol"),
    row("propanone", -217.15, 295.66, "C3H6O,acetone"),
    row("NaCl", -411.26, 72.15, "NaCL(cr)"),
    row("KCl", -436.49, 82.57, "KCL(cr)"),
    row("NaBr", -361.16, 86.93, "NaBr(cr)"),
    row("KBr", -393.45, 95.92, "KBr(cr)"),
    row("NaNO3", -467.70, 116.40, "NaNO3(a)"),
    row("KNO3", -494.00, 132.90, "KNO3(a)"),
    row("Na2SO4", -1387.90, 149.58, "Na2SO4(V)"),
    row("K2SO4", -1437.70, 175.56, "K2SO4(II)"),
    row("HCl", -92.31, 186.90, "HCL"),
    row("HBr", -36.29, 198.70, "HBr"),
    row("HNO3", -133.91, 266.88, "HNO3"),
    // -269.0 kcal/mol and 27.0 cal/(mol K).
    row("NaHSO4", -1125.50, 112.97, TN_270_8),
    // -277.4 kcal/mol and 33.0 cal/(mol K).
    row("KHSO4", -1160.64, 138.07, TN_270_8),
];

pub(crate) fn formation(key: &str) -> Option<&'static Formation> {
    // Charcoal is taken as graphite.
    let key = match key {
        "activated_charcoal" | "graphite" => "C",
        other => other,
    };
    FORMATION.iter().find(|f| f.key == key)
}

/// An oxide written per oxygen atom given up: `per_oxygen` formula units of
/// it leave `metal_per_oxygen` units of `metal` (or of the next oxide down).
#[derive(Debug, Clone, Copy)]
pub struct Oxide {
    pub key: &'static str,
    pub per_oxygen: f64,
    pub metal: &'static str,
    pub metal_per_oxygen: f64,
    /// Surface temperature below which nothing happens within a lesson.
    pub onset_k: f64,
}

/// J. Y. Kim, J. A. Rodriguez, J. C. Hanson, A. I. Frenkel and P. L. Lee,
/// "Reduction of CuO in H2: in situ time-resolved XRD studies", Catalysis
/// Letters (2003), read as a search excerpt only: reduction by hydrogen at
/// atmospheric pressure was observed at 150–300 °C. The lower end is used,
/// for every reductant (Quoted for hydrogen, Estimate for the others).
pub const COPPER_OXIDE_ONSET_K: f64 = 423.15;
/// The other oxides are taken to need 300 °C. Estimate.
pub const OTHER_OXIDE_ONSET_K: f64 = 573.15;

const fn oxide(
    key: &'static str,
    per_oxygen: f64,
    metal: &'static str,
    metal_per_oxygen: f64,
    onset_k: f64,
) -> Oxide {
    Oxide {
        key,
        per_oxygen,
        metal,
        metal_per_oxygen,
        onset_k,
    }
}

pub const OXIDES: &[Oxide] = &[
    oxide("CuO", 1.0, "Cu", 1.0, COPPER_OXIDE_ONSET_K),
    oxide("Cu2O", 1.0, "Cu", 2.0, COPPER_OXIDE_ONSET_K),
    oxide("PbO", 1.0, "Pb", 1.0, OTHER_OXIDE_ONSET_K),
    oxide("Fe2O3", 3.0, "Fe3O4", 2.0, OTHER_OXIDE_ONSET_K),
    oxide("Fe3O4", 0.25, "Fe", 0.75, OTHER_OXIDE_ONSET_K),
    oxide("ZnO", 1.0, "Zn", 1.0, OTHER_OXIDE_ONSET_K),
    oxide("MgO", 1.0, "Mg", 1.0, OTHER_OXIDE_ONSET_K),
    oxide("Al2O3", 1.0 / 3.0, "Al", 2.0 / 3.0, OTHER_OXIDE_ONSET_K),
];

/// Two solids touch only where their grains meet, so charcoal needs red heat
/// where a gas does not. Estimate.
pub const CARBON_ONSET_K: f64 = 773.15;

/// What takes up one oxygen atom, and what it becomes.
#[derive(Debug, Clone, Copy)]
pub struct Reductant {
    pub key: &'static str,
    pub product: &'static str,
    /// An alcohol gives its carbonyl compound and one water.
    pub alcohol: bool,
    /// Moles of it, and of its product, per oxygen atom.
    pub per_oxygen: (f64, f64),
    pub phase: Phase,
}

const fn reductant(key: &'static str, product: &'static str, alcohol: bool) -> Reductant {
    Reductant {
        key,
        product,
        alcohol,
        per_oxygen: (1.0, 1.0),
        phase: Phase::Gas,
    }
}

const fn carbon(key: &'static str, product: &'static str, per_oxygen: (f64, f64)) -> Reductant {
    Reductant {
        key,
        product,
        alcohol: false,
        per_oxygen,
        phase: Phase::Solid,
    }
}

pub const REDUCTANTS: &[Reductant] = &[
    reductant("H2", "water", false),
    reductant("CO", "CO2", false),
    reductant("methanol", "formaldehyde", true),
    reductant("ethanol", "acetaldehyde", true),
    reductant("propan_1_ol", "propanal", true),
    reductant("isopropanol", "propanone", true),
    carbon("C", "CO2", (0.5, 0.5)),
    carbon("activated_charcoal", "CO2", (0.5, 0.5)),
    carbon("graphite", "CO2", (0.5, 0.5)),
    carbon("C", "CO", (1.0, 1.0)),
    carbon("activated_charcoal", "CO", (1.0, 1.0)),
    carbon("graphite", "CO", (1.0, 1.0)),
];

/// A metal that takes the oxygen out of another metal's oxide: how much of it
/// takes up one oxygen atom, the oxide it becomes and how much of that.
#[derive(Debug, Clone, Copy)]
pub struct MetalReductant {
    pub key: &'static str,
    pub per_oxygen: f64,
    pub oxide: &'static str,
    pub oxide_per_oxygen: f64,
    /// Temperature below which the pair does not start. Solid grains under
    /// their skins of oxide meet only at points, so the metal has to melt;
    /// iron, which does not, needs red heat. Estimate.
    pub onset_k: f64,
}

/// Ordered with the most active first: where two are present, the one that
/// holds oxygen tighter gets it.
pub const METAL_REDUCTANTS: &[MetalReductant] = &[
    metal("Mg", 1.0, "MgO", 1.0, 923.15),
    metal("Al", 2.0 / 3.0, "Al2O3", 1.0 / 3.0, 933.47),
    metal("Zn", 1.0, "ZnO", 1.0, 692.68),
    metal("Fe", 0.75, "Fe3O4", 0.25, CARBON_ONSET_K),
];

const fn metal(
    key: &'static str,
    per_oxygen: f64,
    oxide: &'static str,
    oxide_per_oxygen: f64,
    onset_k: f64,
) -> MetalReductant {
    MetalReductant {
        key,
        per_oxygen,
        oxide,
        oxide_per_oxygen,
        onset_k,
    }
}

/// The oxides a metal is let loose on, each down to its metal in one go: the
/// step through magnetite is not seen in a reaction that runs white-hot.
/// Zinc oxide and the oxides above it are left out, because their metals
/// would boil or need more heat than a crucible gets.
pub const METAL_OXIDES: &[Oxide] = &[
    oxide("CuO", 1.0, "Cu", 1.0, COPPER_OXIDE_ONSET_K),
    oxide("Cu2O", 1.0, "Cu", 2.0, COPPER_OXIDE_ONSET_K),
    oxide("PbO", 1.0, "Pb", 1.0, OTHER_OXIDE_ONSET_K),
    oxide("Fe2O3", 1.0 / 3.0, "Fe", 2.0 / 3.0, OTHER_OXIDE_ONSET_K),
    oxide("Fe3O4", 0.25, "Fe", 0.75, OTHER_OXIDE_ONSET_K),
];

/// Hydrogen salt of a non-volatile acid and the neutral salt it leaves.
pub const ACID_SALTS: &[(&str, &str)] = &[("NaHSO4", "Na2SO4"), ("KHSO4", "K2SO4")];

/// Salt of a volatile acid, the acid, and the sulfate of the same metal.
/// Iodide is left out: hot hydrogen sulfate oxidises it rather than only
/// displacing it, and no reviewed split is available.
pub const VOLATILE_ACID_SALTS: &[(&str, &str, &str)] = &[
    ("NaCl", "HCl", "Na2SO4"),
    ("KCl", "HCl", "K2SO4"),
    ("NaBr", "HBr", "Na2SO4"),
    ("KBr", "HBr", "K2SO4"),
    ("NaNO3", "HNO3", "Na2SO4"),
    ("KNO3", "HNO3", "K2SO4"),
];

/// Hot solid that a cooler reagent has just been added to: its temperature
/// and mean heat capacity above the lowest onset, before the two shared their
/// heat. Holds for one reaction in the step of the addition.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HotContact {
    pub temperature_k: f64,
    pub heat_capacity_j_per_k: f64,
}

/// Remember the state of a hot solid just before something is added to it.
pub fn note_hot_contact(vessel: &mut Vessel) {
    let hot_solid = vessel.temperature.0 > COPPER_OXIDE_ONSET_K
        && vessel
            .contents
            .iter()
            .any(|p| p.phase == Phase::Solid && p.moles.0 > TRACE);
    let t = vessel.temperature.0;
    vessel.thermal_state.hot_contact = hot_solid.then(|| HotContact {
        temperature_k: t,
        heat_capacity_j_per_k: vessel.energy_between(COPPER_OXIDE_ONSET_K, t)
            / (t - COPPER_OXIDE_ONSET_K).max(1e-9),
    });
}

/// One balanced reaction; reactants carry negative coefficients.
#[derive(Debug, Clone)]
pub struct Reaction {
    pub terms: Vec<(&'static str, f64, Phase)>,
}

impl Reaction {
    /// ΔrH, kJ, and ΔrS, J/K, per unit of reaction.
    pub fn enthalpy_entropy(&self) -> (f64, f64) {
        self.terms.iter().fold((0.0, 0.0), |(h, s), (key, n, _)| {
            let f = formation(key).expect("dry reaction species has formation data");
            (h + n * f.enthalpy_kj, s + n * f.entropy_j)
        })
    }

    /// ΔrG°(T), kJ.
    pub fn gibbs_kj(&self, t: f64) -> f64 {
        let (h, s) = self.enthalpy_entropy();
        h - t * s / 1000.0
    }

    fn equation(&self) -> String {
        let scale = [1.0, 2.0, 3.0, 4.0, 6.0]
            .into_iter()
            .find(|s| {
                self.terms
                    .iter()
                    .all(|(_, n, _)| ((s * n) - (s * n).round()).abs() < 1e-9)
            })
            .unwrap_or(1.0);
        let side = |sign: f64| {
            self.terms
                .iter()
                .filter(|(_, n, _)| n * sign > 0.0)
                .map(|(key, n, phase)| {
                    let formula = crate::species::lookup_key(key).map_or(*key, |d| d.formula);
                    // The registry spells some salts in Hill order.
                    let formula = if key.contains('_') || formula_is_name(key) {
                        formula
                    } else {
                        key
                    };
                    let count = (n * sign * scale).round() as i64;
                    let arrow = if sign > 0.0 && *phase == Phase::Gas {
                        "↑"
                    } else {
                        ""
                    };
                    let text = crate::halogen_redox::pretty(formula);
                    if count == 1 {
                        format!("{text}{arrow}")
                    } else {
                        format!("{count} {text}{arrow}")
                    }
                })
                .collect::<Vec<_>>()
                .join(" + ")
        };
        format!("{} → {}", side(-1.0), side(1.0))
    }
}

/// Keys that are words (`water`, `ethanol`) rather than formulas.
fn formula_is_name(key: &str) -> bool {
    key.starts_with(|c: char| c.is_ascii_lowercase())
}

pub fn reduction(oxide: &Oxide, r: &Reductant) -> Reaction {
    let mut terms = vec![
        (r.key, -r.per_oxygen.0, r.phase),
        (oxide.key, -oxide.per_oxygen, Phase::Solid),
        (oxide.metal, oxide.metal_per_oxygen, Phase::Solid),
        (r.product, r.per_oxygen.1, Phase::Gas),
    ];
    if r.alcohol {
        terms.push(("water", 1.0, Phase::Gas));
    }
    Reaction { terms }
}

/// One metal taking the oxygen of another's oxide, per oxygen atom.
pub fn metal_reduction(oxide: &Oxide, m: &MetalReductant) -> Reaction {
    Reaction {
        terms: vec![
            (m.key, -m.per_oxygen, Phase::Solid),
            (oxide.key, -oxide.per_oxygen, Phase::Solid),
            (oxide.metal, oxide.metal_per_oxygen, Phase::Solid),
            (m.oxide, m.oxide_per_oxygen, Phase::Solid),
        ],
    }
}

pub fn displacement(
    salt: (&'static str, &'static str, &'static str),
    acid_salt: (&'static str, &'static str),
) -> Reaction {
    let mut terms = vec![
        (salt.0, -1.0, Phase::Solid),
        (acid_salt.0, -1.0, Phase::Solid),
        (salt.1, 1.0, Phase::Gas),
    ];
    if salt.2 == acid_salt.1 {
        terms.push((salt.2, 1.0, Phase::Solid));
    } else {
        terms.push((acid_salt.1, 0.5, Phase::Solid));
        terms.push((salt.2, 0.5, Phase::Solid));
    }
    Reaction { terms }
}

fn held(vessel: &Vessel, key: &str, phases: &[Phase]) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && phases.contains(&p.phase))
        .map(|p| p.moles.0)
        .sum()
}

/// Where a reactant written in `phase` may be standing. A salt may be its
/// own melt; an alcohol poured on is still booked as a liquid.
fn phases_of(phase: Phase) -> &'static [Phase] {
    match phase {
        Phase::Gas => &[Phase::Gas, Phase::Liquid],
        _ => &[Phase::Solid, Phase::Liquid],
    }
}

fn limiting(vessel: &Vessel, rx: &Reaction) -> f64 {
    rx.terms
        .iter()
        .filter(|(_, n, _)| *n < 0.0)
        .map(|(key, n, phase)| held(vessel, key, phases_of(*phase)) / -n)
        .fold(f64::INFINITY, f64::min)
}

/// How far the reaction goes before its gases stand at their equilibrium
/// quotient, or all the way (or not at all) where they can drift off.
fn equilibrium_extent(vessel: &Vessel, rx: &Reaction, t: f64, limit: f64) -> f64 {
    let gibbs = rx.gibbs_kj(t);
    let volume = match vessel.headspace {
        Headspace::Sealed { volume } | Headspace::PressureControlled { volume, .. }
            if vessel.owns_headspace_gas() =>
        {
            volume.0
        }
        _ => return if gibbs < 0.0 { limit } else { 0.0 },
    };
    let ln_k = -gibbs * 1000.0 / (R_J * t);
    let bar_per_mole = R_L_BAR * t / volume.max(1e-6);
    let ln_q = |x: f64| {
        rx.terms
            .iter()
            .filter(|(_, _, phase)| *phase == Phase::Gas)
            .map(|(key, n, phase)| {
                let moles = (held(vessel, key, phases_of(*phase)) + n * x).max(1e-30);
                n * (moles * bar_per_mole).ln()
            })
            .sum::<f64>()
    };
    if ln_q(limit) <= ln_k {
        return limit;
    }
    let (mut lo, mut hi) = (0.0, limit);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if ln_q(mid) <= ln_k {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

struct Planned {
    reaction: Reaction,
    extent: f64,
    /// Heat taken up per unit of reaction as the reagents stand, J.
    heat_j: f64,
    copper: bool,
    /// It leaves a metal, not a lower oxide or a salt.
    metal: bool,
    /// Solids into solids: no gas carries heat away.
    between_solids: bool,
}

/// The extent the available heat allows, for a reaction that takes heat.
fn heat_extent(vessel: &Vessel, heat_j: f64, floor_k: f64, contact: Option<HotContact>) -> f64 {
    if heat_j <= 0.0 || !matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
        return f64::INFINITY;
    }
    let available = match contact {
        Some(c) => c.heat_capacity_j_per_k * (c.temperature_k - floor_k),
        None => vessel.energy_between(floor_k, vessel.temperature.0),
    };
    available.max(0.0) / heat_j
}

fn planned_reduction(vessel: &Vessel, oxide: &Oxide, r: &Reductant) -> Option<Planned> {
    let rx = reduction(oxide, r);
    let limit = limiting(vessel, &rx);
    if limit <= TRACE {
        return None;
    }
    // A hot solid meets the vapour at its own temperature, not at the mean
    // the bench settles to once the liquid has been stirred into it.
    let contact = vessel
        .thermal_state
        .hot_contact
        .filter(|c| c.temperature_k > vessel.temperature.0);
    let t = contact.map_or(vessel.temperature.0, |c| c.temperature_k);
    let onset_k = match r.phase {
        Phase::Solid => oxide.onset_k.max(CARBON_ONSET_K),
        _ => oxide.onset_k,
    };
    if t < onset_k {
        return None;
    }
    if r.alcohol && reduction(oxide, &REDUCTANTS[0]).gibbs_kj(t) > 0.0 {
        return None;
    }
    let mut extent = equilibrium_extent(vessel, &rx, t, limit);
    let mut heat_j = rx.enthalpy_entropy().0 * 1000.0;
    if held(vessel, r.key, &[Phase::Gas]) < extent {
        heat_j += crate::dryness::heat_of_vaporisation_j(r.key).unwrap_or(0.0);
    }
    extent = extent.min(heat_extent(vessel, heat_j, onset_k, contact));
    (extent > TRACE).then_some(Planned {
        reaction: rx,
        extent,
        heat_j,
        copper: oxide.metal == "Cu",
        metal: crate::displacement::is_elemental_metal(oxide.metal),
        between_solids: false,
    })
}

fn planned_metal_reduction(vessel: &Vessel, oxide: &Oxide, m: &MetalReductant) -> Option<Planned> {
    // Once lit, the reaction carries itself through the charge.
    let hot = vessel.ignition || vessel.temperature.0 >= m.onset_k.max(oxide.onset_k);
    if m.key == oxide.metal || !hot || held(vessel, "water", &[Phase::Liquid]) > TRACE {
        return None;
    }
    let rx = metal_reduction(oxide, m);
    let extent = limiting(vessel, &rx);
    if extent <= TRACE || rx.gibbs_kj(vessel.temperature.0) >= 0.0 {
        return None;
    }
    Some(Planned {
        heat_j: rx.enthalpy_entropy().0 * 1000.0,
        reaction: rx,
        extent,
        copper: oxide.metal == "Cu",
        metal: crate::displacement::is_elemental_metal(oxide.metal),
        between_solids: true,
    })
}

fn planned_displacement(
    vessel: &Vessel,
    salt: (&'static str, &'static str, &'static str),
    acid_salt: (&'static str, &'static str),
) -> Option<Planned> {
    let rx = displacement(salt, acid_salt);
    let limit = limiting(vessel, &rx);
    if limit <= TRACE {
        return None;
    }
    let t = vessel.temperature.0;
    let (h, s) = rx.enthalpy_entropy();
    let heat_j = h * 1000.0;
    // The temperature at which the acid gas reaches one bar. A vessel that
    // keeps its gas may go on reacting below it, down to the room.
    let floor = if vessel.owns_headspace_gas() {
        Kelvin::STANDARD.0
    } else {
        heat_j / s
    };
    let extent =
        equilibrium_extent(vessel, &rx, t, limit).min(heat_extent(vessel, heat_j, floor, None));
    (extent > TRACE).then_some(Planned {
        reaction: rx,
        extent,
        heat_j,
        copper: false,
        metal: false,
        between_solids: false,
    })
}

/// The first reaction that can run in this vessel now. Reductions first; the
/// acid salts need a dry vessel, because in water both salts are only ions.
fn next(vessel: &Vessel) -> Option<Planned> {
    if vessel.temperature.0 < COPPER_OXIDE_ONSET_K
        && !vessel.ignition
        && vessel.thermal_state.hot_contact.is_none()
        && !ACID_SALTS
            .iter()
            .any(|(key, _)| held(vessel, key, &[Phase::Solid, Phase::Liquid]) > TRACE)
    {
        return None;
    }
    let reduced = OXIDES
        .iter()
        .flat_map(|o| REDUCTANTS.iter().map(move |r| (o, r)))
        .find_map(|(o, r)| planned_reduction(vessel, o, r))
        .or_else(|| {
            METAL_REDUCTANTS
                .iter()
                .flat_map(|m| METAL_OXIDES.iter().map(move |o| (o, m)))
                .find_map(|(o, m)| planned_metal_reduction(vessel, o, m))
        });
    if reduced.is_some() || held(vessel, "water", &[Phase::Liquid]) > TRACE {
        return reduced;
    }
    VOLATILE_ACID_SALTS
        .iter()
        .flat_map(|s| ACID_SALTS.iter().map(move |a| (*s, *a)))
        .find_map(|(s, a)| planned_displacement(vessel, s, a))
}

pub fn fires(vessel: &Vessel) -> bool {
    next(vessel).is_some()
}

pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut moved = false;
    let mut burnt = 0.0;
    // A row can fire once per oxide step or salt pair; the bound only stops
    // a sealed vessel from creeping on in ever smaller corrections.
    for _ in 0..16 {
        let Some(plan) = next(vessel) else { break };
        moved = true;
        // The solid has now met the liquid and spent its heat on it.
        vessel.thermal_state.hot_contact = None;
        for (key, n, phase) in &plan.reaction.terms {
            let id = SpeciesId::new(key);
            let moles = Moles(n.abs() * plan.extent);
            if *n < 0.0 {
                let mut need = moles.0;
                for from in phases_of(*phase) {
                    need -= vessel.withdraw_phase(&id, Moles(need), *from).0;
                    if need <= 0.0 {
                        break;
                    }
                }
            } else if *phase == Phase::Gas {
                crate::gas_boundary::release(vessel, id, moles, events);
            } else {
                vessel.deposit(id, moles, *phase);
            }
        }
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: plan.reaction.equation(),
        });
        if let Some(start) = vessel.step_start.as_mut() {
            start.metal_made |= plan.metal;
        }
        if plan.copper {
            vessel.thermal_state.copper_reduced_from_oxide = true;
        }
        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && vessel.heat_capacity() > 0.0 {
            let released = -plan.heat_j * plan.extent;
            // Lit, the charge glows of itself and the crucible takes the heat
            // up: the spark warmed a spot, not the vessel.
            if plan.between_solids && vessel.ignition {
                if let Some(cold) = vessel.lit_from.take() {
                    vessel.temperature = cold;
                }
                burnt += released;
            }
            let from = vessel.temperature;
            let to = Kelvin(vessel.temperature_after(released));
            if (to.0 - from.0).abs() > 1e-6 {
                vessel.temperature = to;
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from,
                    to,
                });
            }
        }
    }
    if burnt > 0.0 {
        events.push(Event::ThermalEquilibrium {
            vessel: vessel.id,
            temperature: vessel.temperature,
            reaction_energy_j: Some(burnt),
            holds_nothing: false,
            provenance: crate::vessel::Provenance::new(
                "Dry reactions (Kerotakis)",
                "NASA CEA thermo.inp",
                Phrase::bare(
                    "provenance.model.dry-reaction",
                    "formation enthalpies at 25 °C; the crucible and its charge share the heat",
                ),
                Vec::new(),
                Phrase::bare(
                    "routing.dry-reaction",
                    "one metal takes the oxygen of another's oxide, solid from solid",
                ),
            ),
        });
    }
    if moved {
        events.push(Event::not_modeled(
            vessel.id,
            NotModelledCause::ModelBoundary,
            Phrase::bare(
                "not-modeled.dry-reaction-extent",
                "whether this dry reaction runs is decided by formation enthalpies and entropies at 25 °C, taken as constant with temperature; it is booked as far as the scarcer reagent, the equilibrium or the heat allows, with no rate, so a short heating may convert less",
            ),
        ));
    }
    // The meeting is over with this step, whatever came of it.
    vessel.thermal_state.hot_contact = None;
    moved
}

#[allow(clippy::too_many_arguments)]
const fn vapour_species(
    key: &'static str,
    formula: &'static str,
    molar_mass: f64,
    heat_capacity: f64,
    transitions: Option<PhaseTransitions>,
    standard_phase: Phase,
    density: f64,
    provenance: &'static str,
) -> SpeciesData {
    SpeciesData {
        key,
        name: key,
        formula,
        inchikey: "",
        molar_mass,
        heat_capacity,
        heat_capacity_polys: &[],
        density,
        standard_phase,
        appearance: Some("colourless"),
        flame_colour: None,
        colour: None,
        spectrum: None,
        dissolution_enthalpy_kj: None,
        dissolves_without_speciation: true,
        aqueous_solubility_g_per_100_ml: None,
        aqueous_solubility_g_per_100_ml_at_100c: None,
        forms_only_above_k: None,
        magnetic: false,
        transitions,
        electrical_resistivity: None,
        provenance,
    }
}

const fn boils(k: f64, source: &'static str) -> Option<PhaseTransitions> {
    Some(PhaseTransitions {
        melting_k: None,
        boiling_k: Some(k),
        sublimation_k: None,
        decomposition_k: None,
        dehydration_k: None,
        source,
        boundary: None,
    })
}

/// The aldehydes a primary alcohol leaves. Molar masses from CIAAW 2021;
/// ideal-gas heat capacities are the vendored NASA CEA records at 298.15 K.
pub static PRODUCT_SPECIES: &[SpeciesData] = &[
    vapour_species(
        "formaldehyde",
        "HCHO",
        30.026,
        35.39,
        None,
        Phase::Gas,
        0.001_227,
        "formaldehyde, HCHO (PubChem CID 712, InChIKey WSFSSNUMVMOOMR-UHFFFAOYSA-N); molar mass from CIAAW 2021 atomic weights; ideal-gas Cp from the vendored NASA CEA record HCHO,formaldehy; density of the ideal gas at 25 °C and 1 bar. Made only by methanol over a hot oxide; its hydration in water and its polymers are not modelled",
    ),
    vapour_species(
        "acetaldehyde",
        "CH3CHO",
        44.053,
        55.32,
        boils(293.6, "U.S. Coast Guard CHRIS manual AAD (June 1999), section 9.3: 68.7 °F = 20.4 °C"),
        Phase::Gas,
        0.001_777,
        "acetaldehyde, CH3CHO (PubChem CID 177, InChIKey IKHGUXGNUITLKF-UHFFFAOYSA-N); molar mass from CIAAW 2021 atomic weights; ideal-gas Cp from the vendored NASA CEA record CH3CHO,ethanal; density of the ideal gas at 25 °C and 1 bar. Made only by ethanol over a hot oxide",
    ),
    vapour_species(
        "propanal",
        "CH3CH2CHO",
        58.080,
        84.47,
        boils(321.2, "U.S. Coast Guard CHRIS manual PAD (June 1999), section 9.3: 118.4 °F = 48.0 °C"),
        Phase::Gas,
        0.002_343,
        "propanal, CH3CH2CHO (PubChem CID 527, InChIKey NBBJYMSMWIIQGU-UHFFFAOYSA-N); molar mass from CIAAW 2021 atomic weights; ideal-gas Cp from the vendored NASA CEA record C3H6O,propanal. Booked as the vapour it leaves the hot oxide as; no liquid is claimed",
    ),
];

pub(crate) fn species_data(key: &str) -> Option<&'static SpeciesData> {
    PRODUCT_SPECIES.iter().find(|species| species.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Liters;
    use crate::VesselId;

    fn vessel(t: f64, contents: &[(&str, f64, Phase)]) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "tube");
        v.temperature = Kelvin(t);
        for (key, n, phase) in contents {
            v.deposit(SpeciesId::new(key), Moles(*n), *phase);
        }
        v
    }

    fn all(v: &Vessel, key: &str) -> f64 {
        held(
            v,
            key,
            &[Phase::Solid, Phase::Liquid, Phase::Gas, Phase::Aqueous],
        )
    }

    fn evolved(events: &[Event], key: &str) -> f64 {
        events
            .iter()
            .map(|e| match e {
                Event::GasEvolved { species, moles, .. } if species.0 == key => moles.0,
                _ => 0.0,
            })
            .sum()
    }

    fn atoms(v: &Vessel, events: &[Event]) -> std::collections::BTreeMap<String, f64> {
        let mut out = std::collections::BTreeMap::new();
        let mut count = |key: &str, n: f64| {
            let f = crate::stoich::parse_formula(crate::species::lookup_key(key).unwrap().formula);
            for (el, m) in f.unwrap().counts {
                *out.entry(el).or_insert(0.0) += n * m;
            }
        };
        for p in &v.contents {
            count(&p.species.0, p.moles.0);
        }
        for e in events {
            if let Event::GasEvolved { species, moles, .. } = e {
                count(&species.0, moles.0);
            }
        }
        out
    }

    #[test]
    fn alcohol_on_hot_oxide_gives_its_own_carbonyl_and_keeps_every_atom() {
        for (alcohol, carbonyl) in [
            ("methanol", "formaldehyde"),
            ("ethanol", "acetaldehyde"),
            ("propan_1_ol", "propanal"),
            ("isopropanol", "propanone"),
        ] {
            let mut v = vessel(900.0, &[("CuO", 0.01, Phase::Solid)]);
            note_hot_contact(&mut v);
            v.temperature = Kelvin(350.0);
            v.deposit(SpeciesId::new(alcohol), Moles(0.05), Phase::Liquid);
            let before = atoms(&v, &[]);
            let mut events = Vec::new();
            assert!(apply(&mut v, &mut events), "{alcohol}");
            let copper = all(&v, "Cu");
            assert!(copper > 1e-3, "{alcohol}: {copper}");
            assert!((evolved(&events, carbonyl) - copper).abs() < 1e-9);
            for (el, n) in atoms(&v, &events) {
                assert!((n - before[&el]).abs() < 1e-9, "{alcohol} {el}");
            }
        }
    }

    #[test]
    fn tightly_held_oxygen_tertiary_alcohol_and_a_cool_surface_all_refuse() {
        for (oxide, vapour, t) in [
            ("MgO", "ethanol", 1200.0),
            ("ZnO", "ethanol", 1200.0),
            ("Al2O3", "methanol", 1200.0),
            ("MgO", "H2", 1200.0),
            ("CuO", "tert_butanol", 900.0),
            ("CuO", "ethanol", 351.0),
        ] {
            let v = vessel(
                t,
                &[(oxide, 0.01, Phase::Solid), (vapour, 0.05, Phase::Gas)],
            );
            assert!(!fires(&v), "{oxide} + {vapour} at {t} K");
        }
    }

    #[test]
    fn the_heat_in_the_solid_limits_what_a_cold_alcohol_can_reduce() {
        let copper = |t: f64| {
            let mut v = vessel(t, &[("CuO", 0.02, Phase::Solid)]);
            note_hot_contact(&mut v);
            v.temperature = Kelvin(340.0);
            v.deposit(SpeciesId::new("methanol"), Moles(0.1), Phase::Liquid);
            apply(&mut v, &mut Vec::new());
            all(&v, "Cu")
        };
        let (cool, warm) = (copper(450.0), copper(550.0));
        assert!(
            cool > 0.0 && warm > 2.0 * cool && warm < 0.02,
            "{cool} {warm}"
        );
    }

    #[test]
    fn a_closed_vessel_stops_at_the_equilibrium_quotient() {
        // Magnetite and hydrogen stand near balance: neither all nor none.
        let mut v = vessel(
            900.0,
            &[("Fe3O4", 0.01, Phase::Solid), ("H2", 0.01, Phase::Gas)],
        );
        v.thermal_mode = ThermalMode::Thermostatted(Kelvin(900.0));
        v.headspace = Headspace::Sealed {
            volume: Liters(1.0),
        };
        assert!(apply(&mut v, &mut Vec::new()));
        let (steam, hydrogen) = (all(&v, "water"), all(&v, "H2"));
        let rx = reduction(&OXIDES[4], &REDUCTANTS[0]);
        let k = (-rx.gibbs_kj(900.0) * 1000.0 / (R_J * 900.0)).exp();
        assert!(
            (steam / hydrogen / k - 1.0).abs() < 1e-3,
            "{steam} {hydrogen} {k}"
        );
        assert!(!fires(&v), "settled");
    }

    #[test]
    fn each_acid_salt_pair_starts_at_its_own_temperature_and_only_dry() {
        let pair = |salt: &'static str, t: f64| {
            vessel(
                t,
                &[(salt, 0.01, Phase::Solid), ("NaHSO4", 0.02, Phase::Solid)],
            )
        };
        assert!(!fires(&pair("NaCl", 365.0)) && fires(&pair("NaCl", 380.0)));
        assert!(!fires(&pair("NaBr", 410.0)) && fires(&pair("NaBr", 430.0)));
        assert!(!fires(&pair("KBr", 440.0)) && fires(&pair("KBr", 480.0)));
        let mut wet = pair("NaCl", 380.0);
        wet.deposit(SpeciesId::new("water"), Moles(0.1), Phase::Liquid);
        assert!(!fires(&wet));

        let mut v = pair("KBr", 900.0);
        v.thermal_mode = ThermalMode::Thermostatted(Kelvin(900.0));
        let before = atoms(&v, &[]);
        let mut events = Vec::new();
        apply(&mut v, &mut events);
        assert!((evolved(&events, "HBr") - 0.01).abs() < 1e-9);
        assert!((all(&v, "Na2SO4") - 0.005).abs() < 1e-9);
        for (el, n) in atoms(&v, &events) {
            assert!((n - before[&el]).abs() < 1e-9, "{el}");
        }
    }
}
