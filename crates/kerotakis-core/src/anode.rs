//! Potential-ordered selection of the anode reactions in a wet cell.
//!
//! The cell is driven at an imposed current. Every oxidation the electrode
//! could carry — the electrode metal dissolving, iodide, bromide,
//! iron(II), hexacyanoferrate(II), chloride, water — is written as a
//! [`PartialReaction`]: a Nernst potential at the solution's activities and
//! pH, a kinetic law on that surface, and for a dissolved reductant the
//! current its diffusion can sustain. [`CurrentBalanceSolver`] then finds
//! the ONE electrode potential at which the partial currents add up to the
//! imposed current, and the charge is shared accordingly. Nothing here
//! chooses a winner: a trace of chloride takes what diffusion brings it and
//! water carries the rest, a brine gives chlorine, and an active metal
//! dissolves far below either.
//!
//! ## What is measured, what is estimated
//!
//! Every number is in one of the tables below with its [`Basis`]. The
//! standard potentials are the ones this crate already ships. Chlorine and
//! bromine on graphite and iron's passivity limits are quoted from abstracts
//! or secondary accounts whose originals are still to be checked. The
//! diffusivities of chloride and bromide are sourced. The oxygen exchange currents, most metal exchange currents,
//! the electrode area and the diffusion-layer thickness are ESTIMATES and
//! say so; they are order-of-magnitude choices. Kinetically controlled currents
//! below [`RESOLVED_SHARE`] of the total are therefore not reported.
//!
//! ## Boundaries
//!
//! The pH is the bulk pH: the acid that water oxidation leaves at an
//! unbuffered anode is not resolved, which overstates oxygen against
//! chlorine in dilute neutral chloride. No cell voltage is claimed. A
//! passive film's leakage current is neglected.

use crate::butler_volmer::ButlerVolmerParams;
use crate::electrochemistry::{
    limiting_current_density_si, CurrentBalanceSolver, ElectrodeKineticModel, PartialReaction,
    TafelDirection,
};
use crate::species::Phase;
use crate::vessel::Vessel;

const TRACE: f64 = 1e-12;

/// Where a parameter comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// Read in the named dataset or publication itself.
    Sourced(&'static str),
    /// A published value read only in an abstract, an excerpt or a secondary
    /// account. The original has not been checked.
    Quoted(&'static str),
    /// An order-of-magnitude choice of this model. The text says what it
    /// rests on; it is not a measurement.
    Estimate(&'static str),
}

/// Immersed electrode area, m².
pub const ELECTRODE_AREA_M2: f64 = 1.0e-3;
pub const ELECTRODE_AREA_BASIS: Basis = Basis::Estimate(
    "10 cm² of immersed electrode; the bench asks for a current and no electrode geometry",
);

/// Nernst diffusion-layer thickness, m.
pub const DIFFUSION_LAYER_M: f64 = 1.0e-4;
pub const DIFFUSION_LAYER_BASIS: Basis = Basis::Estimate(
    "0.1 mm, the usual order of magnitude for a gassing or gently convecting beaker electrode",
);

/// The transport geometry of one anode. The bench asks for a current only, so
/// every number in it is an estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnodeGeometry {
    pub area_m2: f64,
    pub diffusion_layer_m: f64,
}

/// An electrode standing in a beaker.
pub const IMMERSED: AnodeGeometry = AnodeGeometry {
    area_m2: ELECTRODE_AREA_M2,
    diffusion_layer_m: DIFFUSION_LAYER_M,
};

/// A wire, coin or rod pressed on damp paper.
pub const PAPER_CONTACT: AnodeGeometry = AnodeGeometry {
    area_m2: 1.0e-4,
    diffusion_layer_m: 1.0e-4,
};
pub const PAPER_CONTACT_BASIS: Basis = Basis::Estimate(
    "1 cm² of contact and 0.1 mm of soaked paper beneath it to diffuse through; migration in the wick, which brings anions faster, is left out",
);

/// Least activity an absent product ion is given in the Nernst equation.
const ION_ACTIVITY_FLOOR: f64 = 1.0e-6;
pub const ION_ACTIVITY_FLOOR_BASIS: Basis = Basis::Estimate(
    "the 1e-6 activity convention of corrosion (Pourbaix) diagrams; a convention, not a datum",
);

/// Smallest share of the current this model reports for a reaction whose rate
/// is set by its kinetics. Several exchange currents are order-of-magnitude
/// estimates, so a smaller kinetic current is not a prediction; its charge
/// goes to the reactions that are resolved. A solute that diffusion brings
/// to the electrode as fast as it reacts is kept however small its share.
pub const RESOLVED_SHARE: f64 = 0.01;

/// A product halogen oxidises a dissolved reductant whose standard potential
/// lies at least this far below its own: for two electrons that is
/// log K > 6.7 at 25 °C, conversion to the last trace.
const FOLLOW_UP_MARGIN_V: f64 = 0.2;

/// E°(O₂,H⁺/H₂O), V.
const E0_O2_WATER_V: f64 = 1.229;
pub const E0_O2_WATER_BASIS: Basis = Basis::Sourced(
    "O2(g) + 4 H+ + 4 e- = 2 H2O(l), 1.2291 V at 298.15 K: S. G. Bratsch, J. Phys. Chem. Ref. Data 18 (1989) 1, Table 1, p. 14, doi:10.1063/1.555839",
);

/// What conducts the current into the solution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnodeSurface {
    /// Carbon, the inert electrode of the kit.
    Carbon,
    /// Any metal: what is left to oxidise solutes on it is its oxide.
    OxidisedMetal,
}

/// Kinetics of one reaction on one kind of surface. `j0` refers to the
/// reductant at `reference_molal` and is first order in it.
#[derive(Debug, Clone, Copy)]
pub struct KineticRow {
    pub route: AnodeRoute,
    pub surface: AnodeSurface,
    pub j0_a_per_m2: f64,
    pub reference_molal: f64,
    /// Anodic transfer coefficient: slope = 2.303 RT / (alpha F).
    pub alpha: f64,
    pub basis: Basis,
}

/// A reaction the anode can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnodeRoute {
    Metal,
    Ferrocyanide,
    Iodide,
    /// Dissolved iron(II), to iron(III).
    Ferrous,
    Bromide,
    Chloride,
    Water,
}

/// A dissolved reductant the anode can oxidise, by one electron per ion.
struct Solute {
    route: AnodeRoute,
    ion: &'static str,
    e0_v: f64,
    diffusivity_m2_per_s: f64,
    #[allow(dead_code)] // provenance, read by the table test
    diffusivity_basis: Basis,
}

const PHREEQC_DW: &str = "tracer diffusion coefficient at 25 °C (-dw) in the vendored USGS phreeqc.dat, vendor/iphreeqc/database/phreeqc.dat";

const SOLUTES: &[Solute] = &[
    Solute {
        route: AnodeRoute::Ferrocyanide,
        ion: "Fe(CN)6-4",
        e0_v: crate::potential_redox::E0_FE_CN6,
        diffusivity_m2_per_s: 7.2e-10,
        diffusivity_basis: Basis::Estimate(
            "the value 7.2e-6 cm²/s reported for the oxidised partner [Fe(CN)6]3- in 3 M KCl (https://arxiv.org/pdf/1810.02187) used for [Fe(CN)6]4-",
        ),
    },
    Solute {
        route: AnodeRoute::Iodide,
        ion: "I-",
        e0_v: crate::potential_redox::E0_I2,
        diffusivity_m2_per_s: 2.09e-9,
        diffusivity_basis: Basis::Estimate("set equal to bromide's"),
    },
    Solute {
        route: AnodeRoute::Ferrous,
        ion: "Fe+2",
        e0_v: crate::potential_redox::E0_FE3,
        diffusivity_m2_per_s: 0.719e-9,
        diffusivity_basis: Basis::Sourced(PHREEQC_DW),
    },
    Solute {
        route: AnodeRoute::Bromide,
        ion: "Br-",
        e0_v: crate::potential_redox::E0_BR2,
        diffusivity_m2_per_s: 2.09e-9,
        diffusivity_basis: Basis::Sourced(PHREEQC_DW),
    },
    Solute {
        route: AnodeRoute::Chloride,
        ion: "Cl-",
        e0_v: crate::potential_redox::E0_CL2,
        diffusivity_m2_per_s: 2.033e-9,
        diffusivity_basis: Basis::Sourced(PHREEQC_DW),
    },
];

const CHLORINE_ON_GRAPHITE: &str = "0.12 mA/cm² of REAL surface, used here per geometric area (new graphite, 4 M NaCl + 1 M HCl, 25 °C), Heyrovsky transfer coefficient 0.5: L. J. J. Janssen and J. G. Hoogland, The electrolysis of an acidic NaCl solution with a graphite anode, Electrochim. Acta 15 (1970), abstract at https://research.tue.nl/en/publications/the-electrolysis-of-an-acidic-nacl-solution-with-a-graphite-anode-2/ ; first order in chloride: J. Electrochem. Soc. 121 (1974) 749, doi:10.1149/1.2401903 (abstract)";
const BROMINE_ON_GRAPHITE: &str = "geometric 0.2 mA/cm² (4 M NaBr, 0.1 M Br2, 25 °C), Heyrovsky transfer coefficient 0.5: L. J. J. Janssen and J. G. Hoogland, Electrochim. Acta 15 (1970) 1677-1683, abstract at https://research.tue.nl/en/publications/mechanism-of-bromine-evolution-at-a-graphite-electrode/ ; first order in bromide is assumed";
const FAST_COUPLE: &str = "a fast couple whose current is set by diffusion here; the outcome does not depend on this number within a factor of a hundred";
const GRAPHITE_ON_METAL: &str =
    "the graphite value, because no value on an oxide-covered metal was found";

/// The one table of kinetic parameters for solutes and water.
pub const KINETICS: &[KineticRow] = &[
    KineticRow {
        route: AnodeRoute::Chloride,
        surface: AnodeSurface::Carbon,
        j0_a_per_m2: 1.2,
        reference_molal: 4.0,
        alpha: 0.5,
        basis: Basis::Quoted(CHLORINE_ON_GRAPHITE),
    },
    KineticRow {
        route: AnodeRoute::Bromide,
        surface: AnodeSurface::Carbon,
        j0_a_per_m2: 2.0,
        reference_molal: 4.0,
        alpha: 0.5,
        basis: Basis::Quoted(BROMINE_ON_GRAPHITE),
    },
    KineticRow {
        route: AnodeRoute::Iodide,
        surface: AnodeSurface::Carbon,
        j0_a_per_m2: 100.0,
        reference_molal: 1.0,
        alpha: 0.5,
        basis: Basis::Estimate(FAST_COUPLE),
    },
    KineticRow {
        route: AnodeRoute::Ferrous,
        surface: AnodeSurface::Carbon,
        j0_a_per_m2: 100.0,
        reference_molal: 1.0,
        alpha: 0.5,
        basis: Basis::Estimate(FAST_COUPLE),
    },
    KineticRow {
        route: AnodeRoute::Ferrocyanide,
        surface: AnodeSurface::Carbon,
        j0_a_per_m2: 1000.0,
        reference_molal: 1.0,
        alpha: 0.5,
        basis: Basis::Estimate(FAST_COUPLE),
    },
    KineticRow {
        route: AnodeRoute::Water,
        surface: AnodeSurface::Carbon,
        j0_a_per_m2: 1.0e-7,
        reference_molal: 1.0,
        alpha: 0.5,
        basis: Basis::Estimate(
            "no published exchange current for oxygen on graphite was found; set so low because graphite in strong brine gives chlorine with little oxygen",
        ),
    },
    KineticRow {
        route: AnodeRoute::Chloride,
        surface: AnodeSurface::OxidisedMetal,
        j0_a_per_m2: 1.2,
        reference_molal: 4.0,
        alpha: 0.5,
        basis: Basis::Estimate(GRAPHITE_ON_METAL),
    },
    KineticRow {
        route: AnodeRoute::Bromide,
        surface: AnodeSurface::OxidisedMetal,
        j0_a_per_m2: 2.0,
        reference_molal: 4.0,
        alpha: 0.5,
        basis: Basis::Estimate(GRAPHITE_ON_METAL),
    },
    KineticRow {
        route: AnodeRoute::Iodide,
        surface: AnodeSurface::OxidisedMetal,
        j0_a_per_m2: 100.0,
        reference_molal: 1.0,
        alpha: 0.5,
        basis: Basis::Estimate(FAST_COUPLE),
    },
    KineticRow {
        route: AnodeRoute::Ferrous,
        surface: AnodeSurface::OxidisedMetal,
        j0_a_per_m2: 100.0,
        reference_molal: 1.0,
        alpha: 0.5,
        basis: Basis::Estimate(FAST_COUPLE),
    },
    KineticRow {
        route: AnodeRoute::Ferrocyanide,
        surface: AnodeSurface::OxidisedMetal,
        j0_a_per_m2: 1000.0,
        reference_molal: 1.0,
        alpha: 0.5,
        basis: Basis::Estimate(FAST_COUPLE),
    },
    KineticRow {
        route: AnodeRoute::Water,
        surface: AnodeSurface::OxidisedMetal,
        j0_a_per_m2: 1.0e-6,
        reference_molal: 1.0,
        alpha: 0.986,
        basis: Basis::Estimate(
            "the slope is the ca. 60 mV/decade reported for iron oxyhydroxide films in base (Lyons and Brandon, Phys. Chem. Chem. Phys. 11 (2009), doi:10.1039/b815338h, abstract); the exchange current is an estimate, no published value could be read",
        ),
    },
];

/// Anodic dissolution of an electrode metal. The potential is that of the
/// first ion that forms (iron(II) for iron).
pub struct MetalKineticRow {
    pub metal: &'static str,
    pub j0_a_per_m2: f64,
    pub tafel_slope_v_per_decade: f64,
    pub basis: Basis,
}

const METAL_ESTIMATE: &str = "order of magnitude only; an active metal dissolves more than half a volt below every competing reaction, so its share does not depend on this number";

pub const METAL_KINETICS: &[MetalKineticRow] = &[
    MetalKineticRow {
        metal: "Fe",
        j0_a_per_m2: 1.0,
        tafel_slope_v_per_decade: 0.070,
        basis: Basis::Sourced(
            "model parameters of Han et al., Materials 11 (2018) 1462, doi:10.3390/ma11081462 (Q345R steel); the same record this crate keeps as han-2018-q345r-fe-dissolution-model, where it is noted that the paper's own total current was not reproduced",
        ),
    },
    MetalKineticRow {
        metal: "Cu",
        j0_a_per_m2: 1.0,
        tafel_slope_v_per_decade: 0.118,
        basis: Basis::Estimate(METAL_ESTIMATE),
    },
    MetalKineticRow {
        metal: "Zn",
        j0_a_per_m2: 1.0,
        tafel_slope_v_per_decade: 0.118,
        basis: Basis::Estimate(METAL_ESTIMATE),
    },
    MetalKineticRow {
        metal: "Al",
        j0_a_per_m2: 1.0,
        tafel_slope_v_per_decade: 0.118,
        basis: Basis::Estimate(METAL_ESTIMATE),
    },
];

// ── Passivity ──────────────────────────────────────────────────────

/// A metal that grows a protective, electron-conducting film, and the
/// conditions the film needs. A metal without a row is treated as active:
/// that is a missing datum, not a claim that it never passivates.
pub struct PassivationRow {
    pub metal: &'static str,
    pub film: &'static str,
    pub minimum_ph: f64,
    pub ph_basis: Basis,
    /// Least film-forming alkalinity, eq/kg water.
    pub minimum_inhibitor_eq: f64,
    pub inhibitor_basis: Basis,
}

pub const PASSIVATION: &[PassivationRow] = &[PassivationRow {
    metal: "Fe",
    film: "iron(III) oxide",
    minimum_ph: 7.0,
    ph_basis: Basis::Quoted(
        "iron passivates above pH 7 without added sulfate: A mechanistic study of iron passivation and transpassive behavior in sulfate solutions using thermo-kinetic diagrams, npj Mater. Degrad. 9 (2025) 119, doi:10.1038/s41529-025-00667-7",
    ),
    minimum_inhibitor_eq: 1.64e-3,
    inhibitor_basis: Basis::Estimate(
        "100 ppm bicarbonate, at which a stable passive film on carbon steel is reported (Itagaki et al., Corrosion Engineering 53 (2004) 434-439, https://www.jstage.jst.go.jp/article/jcorr1991/53/9/53_9_434/_article, abstract); that less is not enough is an assumption",
    ),
}];

/// How much of an aggressive anion one unit of an inhibiting anion holds
/// off, mol/mol for hydroxide and mol/eq for (bi)carbonate alkalinity.
pub struct BreakdownRow {
    pub aggressive: &'static str,
    pub per_hydroxide: f64,
    pub hydroxide_basis: Basis,
    pub per_alkalinity_eq: f64,
    pub alkalinity_basis: Basis,
}

const LARSON: &str = "Larson-Skold ratio (Cl- + SO4 2-)/(alkalinity) in equivalents, 'high tendency' to corrode steel from 1.0: https://www.corrosionpedia.com/definition/6667/larson-skold-index (secondary source; compilations differ). T. E. Larson, Illinois State Water Survey Bulletin 59 (1975), sees protection of steel begin to fall from a ratio of only 0.1 to 0.2 (p. 22) and sulfate tolerated at about twice the ratio of chloride (p. 15)";

pub const BREAKDOWN: &[BreakdownRow] = &[
    BreakdownRow {
        aggressive: "Cl-",
        per_hydroxide: 0.6,
        hydroxide_basis: Basis::Quoted(
            "[Cl-]/[OH-] = 0.6 for steel, Hausmann (1967) as reported in Materials Transactions 62 (2021), https://www.jstage.jst.go.jp/article/matertrans/62/5/62_C-M2021801/_html/-char/en ; later work spans 0.9-2.4 in NaOH (https://eprints.whiterose.ac.uk/120819/1/1-s2.0-S0008884616308511-main.pdf)",
        ),
        per_alkalinity_eq: 1.0,
        alkalinity_basis: Basis::Quoted(LARSON),
    },
    BreakdownRow {
        aggressive: "Br-",
        per_hydroxide: 0.6,
        hydroxide_basis: Basis::Estimate("set equal to chloride"),
        per_alkalinity_eq: 1.0,
        alkalinity_basis: Basis::Estimate("set equal to chloride"),
    },
    BreakdownRow {
        aggressive: "SO4-2",
        per_hydroxide: 10.0,
        hydroxide_basis: Basis::Estimate(
            "derived from one reported point: 0.1 M Na2SO4 delays the passivation of iron to pH 12, i.e. 0.01 M OH- (npj Mater. Degrad. 9 (2025) 119, doi:10.1038/s41529-025-00667-7)",
        ),
        per_alkalinity_eq: 0.5,
        alkalinity_basis: Basis::Quoted(LARSON),
    },
];

/// The declared surface state of a metal anode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SurfaceState {
    /// Bare metal: it dissolves at its own potential.
    Active,
    /// Covered by the named film, which conducts electrons and holds the
    /// metal back. `attack` (< 1) is how much of the tolerated aggressive
    /// anion is present.
    Passive { film: &'static str, attack: f64 },
}

fn aqueous(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

fn water_kg(vessel: &Vessel) -> f64 {
    aqueous(vessel, "water") * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL
}

fn bulk_ph(vessel: &Vessel) -> f64 {
    vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite())
        .unwrap_or(7.0)
}

/// Molality of an ion: the inventory, or the speciation where that knows
/// more of it.
fn molality(vessel: &Vessel, key: &str, kg: f64) -> f64 {
    let listed = vessel
        .solution
        .iter()
        .flat_map(|s| s.species.iter())
        .filter(|s| s.name == key)
        .map(|s| s.molality)
        .fold(0.0, f64::max);
    (aqueous(vessel, key) / kg).max(listed)
}

/// Activity coefficient from the last speciation, 1 where there is none.
fn activity_coefficient(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .solution
        .iter()
        .flat_map(|s| s.species.iter())
        .find(|s| s.name == key && s.molality > 0.0 && s.activity > 0.0)
        .map_or(1.0, |s| s.activity / s.molality)
}

/// Whether the solution keeps this metal passive under anodic current.
///
/// The film needs a pH at which the oxide is stable, enough film-forming
/// alkalinity, and less aggressive anion than that alkalinity can hold off.
/// The inhibitors' tolerances add, and so do the aggressive anions' shares;
/// that additivity is an assumption, each pair on its own is in the table.
pub fn surface_state(vessel: &Vessel, metal: &str) -> SurfaceState {
    let kg = water_kg(vessel);
    let Some(row) = PASSIVATION.iter().find(|row| row.metal == metal) else {
        return SurfaceState::Active;
    };
    let ph = bulk_ph(vessel);
    if kg <= 0.0 || ph < row.minimum_ph {
        return SurfaceState::Active;
    }
    let hydroxide = 10f64.powf(ph - 14.0);
    let alkalinity = molality(vessel, "HCO3-", kg)
        + molality(vessel, "NaHCO3", kg)
        + 2.0 * (molality(vessel, "CO3-2", kg) + molality(vessel, "Na2CO3", kg));
    if hydroxide + alkalinity < row.minimum_inhibitor_eq {
        return SurfaceState::Active;
    }
    let attack: f64 = BREAKDOWN
        .iter()
        .map(|b| {
            molality(vessel, b.aggressive, kg)
                / (b.per_hydroxide * hydroxide + b.per_alkalinity_eq * alkalinity)
        })
        .sum();
    if attack < 1.0 {
        SurfaceState::Passive {
            film: row.film,
            attack,
        }
    } else {
        SurfaceState::Active
    }
}

// ── Current sharing ────────────────────────────────────────────────

/// The electrode metal offered to the anode: its key, the moles there are
/// and the electrons each atom gives up in the product that is booked.
#[derive(Debug, Clone, Copy)]
pub struct MetalStock {
    pub key: &'static str,
    pub moles: f64,
    pub electrons: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnodeShare {
    pub route: AnodeRoute,
    /// Moles of electrons this route delivered.
    pub electrons: f64,
}

/// Oxidation of a dissolved reductant by a halogen made at the anode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowUp {
    pub oxidant: AnodeRoute,
    pub reductant: AnodeRoute,
    pub electrons: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnodeOutcome {
    /// What crossed the electrode, largest first. Sums to the charge passed.
    pub electrode: Vec<AnodeShare>,
    /// Reactions of the products in the undivided cell.
    pub follow_ups: Vec<FollowUp>,
    pub state: SurfaceState,
}

impl AnodeOutcome {
    pub fn electrode_electrons(&self, route: AnodeRoute) -> f64 {
        self.electrode
            .iter()
            .filter(|share| share.route == route)
            .map(|share| share.electrons)
            .sum()
    }

    /// Electrons a route has given up once the products have reacted.
    pub fn net_electrons(&self, route: AnodeRoute) -> f64 {
        let mut net = self.electrode_electrons(route);
        for step in &self.follow_ups {
            if step.oxidant == route {
                net -= step.electrons;
            }
            if step.reductant == route {
                net += step.electrons;
            }
        }
        net.max(0.0)
    }
}

/// Couples whose oxidised partner stays dissolved beside the electrode; the
/// others make a halogen.
fn one_electron_couple(route: AnodeRoute) -> bool {
    matches!(route, AnodeRoute::Ferrocyanide | AnodeRoute::Ferrous)
}

struct Candidate {
    route: AnodeRoute,
    /// Moles of electrons still available from this route.
    stock: f64,
    delivered: f64,
    /// What its diffusion limit would have carried in the same time.
    transportable: f64,
}

fn metal_equilibrium_v(vessel: &Vessel, metal: &str, slope: f64, kg: f64) -> Option<f64> {
    let couple = match metal {
        "Al" => &crate::amphoteric::ALUMINIUM,
        other => crate::displacement::couple_of_metal(other)?,
    };
    let activity = (molality(vessel, couple.oxidised, kg)
        * activity_coefficient(vessel, couple.oxidised))
    .max(ION_ACTIVITY_FLOOR);
    Some(couple.e0_volts + slope / couple.electrons * activity.log10())
}

/// Partial current and diffusion limit, A/m², of every candidate at the
/// common potential that carries `target` A/m². Reverse currents are suppressed: the products of
/// an anode are not reduced on it while it is driven.
fn partial_currents(
    vessel: &Vessel,
    metal: Option<MetalStock>,
    surface: AnodeSurface,
    candidates: &[Candidate],
    target: f64,
    geometry: AnodeGeometry,
    oxidised_partner: impl Fn(AnodeRoute) -> f64,
) -> Option<Vec<(f64, f64)>> {
    let kg = water_kg(vessel);
    let temperature = vessel.temperature.0;
    let slope = crate::relations::nernst_slope(vessel.temperature);
    let mut reactions = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let (equilibrium, kinetics, limit) = if candidate.route == AnodeRoute::Metal {
            let key = metal?.key;
            let row = METAL_KINETICS.iter().find(|row| row.metal == key)?;
            (
                metal_equilibrium_v(vessel, key, slope, kg)?,
                ElectrodeKineticModel::DirectionalTafel {
                    direction: TafelDirection::Anodic,
                    exchange_current_density_a_per_m2: row.j0_a_per_m2,
                    tafel_slope_v_per_decade: row.tafel_slope_v_per_decade,
                    electrons_per_extent: 1.0,
                },
                None,
            )
        } else {
            let row = KINETICS
                .iter()
                .find(|row| row.route == candidate.route && row.surface == surface)?;
            let (equilibrium, scale, limit) =
                match SOLUTES.iter().find(|s| s.route == candidate.route) {
                    Some(solute) => {
                        let molal = candidate.stock.max(TRACE * 1e-6) / kg;
                        let activity = molal * activity_coefficient(vessel, solute.ion);
                        // X₂ + 2 e⁻ = 2 X⁻ against X₂ at unit activity, or the
                        // one-electron couple against its dissolved partner.
                        let oxidised = if one_electron_couple(solute.route) {
                            ((oxidised_partner(solute.route) + candidate.delivered) / kg)
                                .max(ION_ACTIVITY_FLOOR)
                        } else {
                            1.0
                        };
                        (
                            solute.e0_v - slope * (activity / oxidised).log10(),
                            molal / row.reference_molal,
                            // mol/kg water read as mol/L; 1000 L/m³.
                            Some(limiting_current_density_si(
                                1.0,
                                solute.diffusivity_m2_per_s,
                                1000.0 * molal,
                                geometry.diffusion_layer_m,
                            )),
                        )
                    }
                    None => (E0_O2_WATER_V - slope * bulk_ph(vessel), 1.0, None),
                };
            (
                equilibrium,
                ElectrodeKineticModel::ButlerVolmer {
                    parameters: ButlerVolmerParams {
                        j0: row.j0_a_per_m2 * scale,
                        alpha_a: row.alpha,
                        alpha_c: row.alpha,
                        n: 1.0,
                    },
                },
                limit,
            )
        };
        reactions.push(PartialReaction {
            id: "anode",
            parameter_record_id: None,
            equilibrium_potential_v: equilibrium,
            kinetics,
            reactive_area_ratio: 1.0,
            film_resistance_ohm_m2: 0.0,
            limiting_current_anodic_a_per_m2: limit,
            limiting_current_cathodic_a_per_m2: Some(1e-15),
        });
    }
    let solver = CurrentBalanceSolver {
        maximum_potential_v: 10.0,
        relative_current_tolerance: 1e-10,
        ..CurrentBalanceSolver::default()
    };
    let balance = solver
        .solve_for_current_density(&reactions, temperature, target)
        .ok()?;
    Some(
        balance
            .partial_currents
            .iter()
            .zip(&reactions)
            .map(|(p, reaction)| {
                (
                    p.current_density_a_per_m2.max(0.0),
                    reaction
                        .limiting_current_anodic_a_per_m2
                        .unwrap_or(f64::INFINITY),
                )
            })
            .collect(),
    )
}

/// The current, A, that diffusion can sustain by oxidising all dissolved
/// halides at the estimated electrode.
pub fn halide_transport_limit_a(vessel: &Vessel) -> f64 {
    let kg = water_kg(vessel);
    if kg <= 0.0 {
        return 0.0;
    }
    SOLUTES
        .iter()
        .filter(|s| !one_electron_couple(s.route))
        .map(|s| {
            limiting_current_density_si(
                1.0,
                s.diffusivity_m2_per_s,
                1000.0 * aqueous(vessel, s.ion) / kg,
                DIFFUSION_LAYER_M,
            )
        })
        .sum::<f64>()
        * ELECTRODE_AREA_M2
}

/// Share `electrons` moles of charge, passed at `amps`, among everything
/// the anode can oxidise.
///
/// The run is stepped: no solute loses more than a twentieth of what is
/// left in one step, so its falling concentration moves the potential and
/// its limiting current as it is used up.
pub fn share_current(
    vessel: &Vessel,
    metal: Option<MetalStock>,
    surface: AnodeSurface,
    geometry: AnodeGeometry,
    amps: f64,
    electrons: f64,
) -> AnodeOutcome {
    let state = metal.map_or(SurfaceState::Active, |m| surface_state(vessel, m.key));
    let ferricyanide = aqueous(vessel, "Fe(CN)6-3");
    let ferric = aqueous(vessel, "Fe+3");
    let partner = |route| match route {
        AnodeRoute::Ferrocyanide => ferricyanide,
        AnodeRoute::Ferrous => ferric,
        _ => 0.0,
    };
    let mut candidates = Vec::new();
    if let Some(m) = metal.filter(|m| m.moles > TRACE && state == SurfaceState::Active) {
        candidates.push(Candidate {
            route: AnodeRoute::Metal,
            stock: m.moles * m.electrons,
            delivered: 0.0,
            transportable: 0.0,
        });
    }
    for solute in SOLUTES {
        let stock = aqueous(vessel, solute.ion);
        if stock > TRACE {
            candidates.push(Candidate {
                route: solute.route,
                stock,
                delivered: 0.0,
                transportable: 0.0,
            });
        }
    }
    candidates.push(Candidate {
        route: AnodeRoute::Water,
        // 2 H₂O → O₂ + 4 H⁺ + 4 e⁻.
        stock: 2.0 * aqueous(vessel, "water"),
        delivered: 0.0,
        transportable: 0.0,
    });

    let target = amps / geometry.area_m2;
    let mut remaining = electrons;
    let mut live: Vec<Candidate> = candidates;
    let mut spent: Vec<Candidate> = Vec::new();
    while remaining > electrons * 1e-14 {
        // Used-up reductants leave; water is always there to finish.
        let mut i = 0;
        while i < live.len() {
            if live[i].route != AnodeRoute::Water && live[i].stock <= TRACE {
                spent.push(live.remove(i));
            } else {
                i += 1;
            }
        }
        let currents = if live.len() == 1 {
            vec![(1.0, f64::INFINITY)]
        } else {
            partial_currents(vessel, metal, surface, &live, target, geometry, partner)
                .unwrap_or_else(|| {
                    debug_assert!(false, "the anode current balance did not solve");
                    live.iter()
                        .map(|c| {
                            (
                                f64::from(u8::from(c.route == AnodeRoute::Water)),
                                f64::INFINITY,
                            )
                        })
                        .collect()
                })
        };
        let total: f64 = currents.iter().map(|(current, _)| current).sum();
        let mut step = if live.len() == 1 {
            remaining
        } else {
            remaining.min(electrons / 32.0)
        };
        for (candidate, (current, _)) in live.iter().zip(&currents) {
            let share = current / total;
            let usable = match candidate.route {
                AnodeRoute::Water => continue,
                AnodeRoute::Metal => candidate.stock,
                _ => (candidate.stock / 20.0).max(TRACE.min(candidate.stock)),
            };
            if share > 0.0 {
                step = step.min(usable / share);
            }
        }
        for (candidate, (current, limit)) in live.iter_mut().zip(&currents) {
            let moved = (step * current / total).min(candidate.stock.max(0.0));
            candidate.stock -= moved;
            candidate.delivered += moved;
            candidate.transportable += step * limit / total;
        }
        remaining -= step;
    }
    live.append(&mut spent);

    // Rounding, and any charge a stock could not cover, goes to water.
    let delivered: f64 = live.iter().map(|c| c.delivered).sum();
    if let Some(water) = live.iter_mut().find(|c| c.route == AnodeRoute::Water) {
        water.delivered = (water.delivered + electrons - delivered).max(0.0);
    }

    drop_unresolved(&mut live, electrons);
    let follow_ups = follow_up(&mut live);
    let mut electrode: Vec<AnodeShare> = live
        .iter()
        .filter(|c| c.delivered > TRACE)
        .map(|c| AnodeShare {
            route: c.route,
            electrons: c.delivered,
        })
        .collect();
    electrode.sort_by(|a, b| b.electrons.total_cmp(&a.electrons));
    AnodeOutcome {
        electrode,
        follow_ups,
        state,
    }
}

/// Chlorine or bromine made at the anode of an undivided cell oxidises
/// whatever better reductant is still dissolved. Strongest oxidant first,
/// easiest reductant first, by standard potential.
fn follow_up(live: &mut [Candidate]) -> Vec<FollowUp> {
    let mut steps = Vec::new();
    for oxidant in SOLUTES.iter().rev() {
        if one_electron_couple(oxidant.route) {
            continue;
        }
        let Some(mut product) = live
            .iter()
            .find(|c| c.route == oxidant.route)
            .map(|c| c.delivered)
        else {
            continue;
        };
        for reductant in SOLUTES {
            if oxidant.e0_v - reductant.e0_v < FOLLOW_UP_MARGIN_V {
                continue;
            }
            let Some(target) = live.iter_mut().find(|c| c.route == reductant.route) else {
                continue;
            };
            let moved = product.min(target.stock.max(0.0));
            if moved > TRACE {
                target.stock -= moved;
                product -= moved;
                steps.push(FollowUp {
                    oxidant: oxidant.route,
                    reductant: reductant.route,
                    electrons: moved,
                });
            }
        }
    }
    steps
}

/// Hand the charge of a kinetic route below [`RESOLVED_SHARE`] to the largest
/// route that still has the reductant to carry it.
fn drop_unresolved(live: &mut [Candidate], electrons: f64) {
    let floor = RESOLVED_SHARE * electrons;
    for from in 0..live.len() {
        let charge = live[from].delivered;
        let by_diffusion = charge > 0.5 * live[from].transportable;
        if charge <= 0.0 || charge >= floor || by_diffusion {
            continue;
        }
        let to = (0..live.len())
            .filter(|&i| live[i].delivered >= floor && live[i].stock >= charge)
            .max_by(|&a, &b| live[a].delivered.total_cmp(&live[b].delivered));
        if let Some(to) = to {
            live[from].delivered = 0.0;
            live[from].stock += charge;
            live[to].delivered += charge;
            live[to].stock -= charge;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basis_text(basis: Basis) -> &'static str {
        match basis {
            Basis::Sourced(text) | Basis::Quoted(text) | Basis::Estimate(text) => text,
        }
    }

    #[test]
    fn every_published_value_names_where_it_can_be_read() {
        let mut all = vec![
            ELECTRODE_AREA_BASIS,
            DIFFUSION_LAYER_BASIS,
            PAPER_CONTACT_BASIS,
            ION_ACTIVITY_FLOOR_BASIS,
            E0_O2_WATER_BASIS,
        ];
        all.extend(KINETICS.iter().map(|r| r.basis));
        all.extend(METAL_KINETICS.iter().map(|r| r.basis));
        all.extend(SOLUTES.iter().map(|r| r.diffusivity_basis));
        for row in PASSIVATION {
            all.extend([row.ph_basis, row.inhibitor_basis]);
        }
        for row in BREAKDOWN {
            all.extend([row.hydroxide_basis, row.alkalinity_basis]);
        }
        for basis in all {
            let text = basis_text(basis);
            assert!(!text.is_empty());
            if let Basis::Sourced(text) | Basis::Quoted(text) = basis {
                assert!(
                    ["https://", "doi:", "vendor/"]
                        .iter()
                        .any(|m| text.contains(m)),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn every_solute_has_kinetics_on_both_surfaces() {
        for route in SOLUTES.iter().map(|s| s.route).chain([AnodeRoute::Water]) {
            for surface in [AnodeSurface::Carbon, AnodeSurface::OxidisedMetal] {
                assert_eq!(
                    KINETICS
                        .iter()
                        .filter(|r| r.route == route && r.surface == surface)
                        .count(),
                    1
                );
            }
        }
    }

    #[test]
    fn solutes_are_listed_by_rising_potential() {
        assert!(SOLUTES.windows(2).all(|p| p[0].e0_v < p[1].e0_v));
    }
}
