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

/// CRC "Electrochemical Series" standard potentials, V (see module notes).
pub const E0_MNO2: f64 = 1.224;
pub const E0_MNO4: f64 = 1.507;
/// Dichromate/chromium(III): 1.36 V, A. J. Bard, R. Parsons and J. Jordan
/// (eds.), Standard Potentials in Aqueous Solution (IUPAC, Marcel Dekker,
/// 1985), as tabulated in Vanýsek's CRC Electrochemical Series. Some later
/// CRC printings give 1.232 V and older textbooks 1.33 V; the critically
/// evaluated IUPAC compilation is the primary source chosen (2026-11-25).
/// The step between the two above: (5 x 1.507 - 2 x 1.224) / 3.
pub const E0_MNO4_MNO2: f64 = (5.0 * E0_MNO4 - 2.0 * E0_MNO2) / 3.0;
/// Carbon dioxide at one bar to oxalic acid: free energies of formation
/// -394.359 (CO2, gas), -698.34 (HC2O4-) and p*K*a 1.25, kJ/mol.
pub const E0_CO2_OXALIC: f64 = -0.431;
pub const E0_CR2O7: f64 = 1.36;
pub const E0_CL2: f64 = 1.358_27;
pub const E0_BR2: f64 = 1.066;
pub const E0_I2: f64 = 0.5355;
pub const E0_FE3: f64 = 0.771;
pub const E0_HCLO: f64 = 1.482;
/// ClO⁻ + 2 H⁺ + 2 e⁻ → Cl⁻ + H₂O, the value `halogen_redox::HALVES` derives.
pub const E0_CLO: f64 = 1.7186;
/// Volts per decade at 25 °C, to turn the database's constants into potentials.
const VOLT_PER_LOG_K: f64 = 0.059_16;
/// minteq.v4: Fe³⁺ + e⁻ = Fe²⁺, `Ferrihydrite` + 3 H⁺ and `Fe(OH)2` + 2 H⁺.
/// The solver takes the same three, so a route and the next solve agree on
/// which iron is stable.
const LOG_K_FE3: f64 = 13.032;
const LOG_K_FERRIHYDRITE: f64 = 3.191;
const LOG_K_FEOH2: f64 = 13.564;
/// Fe(OH)₃ + 3 H⁺ + e⁻ → Fe²⁺ + 3 H₂O.
pub const E0_FEOH3_FE2: f64 = VOLT_PER_LOG_K * (LOG_K_FE3 + LOG_K_FERRIHYDRITE);
/// Fe(OH)₃ + H⁺ + e⁻ → Fe(OH)₂ + H₂O.
pub const E0_FEOH3_FEOH2: f64 = VOLT_PER_LOG_K * (LOG_K_FE3 + LOG_K_FERRIHYDRITE - LOG_K_FEOH2);
/// O₂(g) + 2 H⁺ + 2 e⁻ → H₂O₂: 0.695 V, CRC Electrochemical Series
/// (Vanýsek). Hydrogen peroxide is the REDUCTANT of this couple: oxidised to
/// oxygen by an oxidant stronger than itself (acidified dichromate).
pub const E0_O2_H2O2: f64 = 0.695;
/// H₂O₂ + 2 H⁺ + 2 e⁻ → 2 H₂O: 1.776 V, CRC Electrochemical Series
/// (Vanýsek). Hydrogen peroxide as the OXIDANT (G-D7): it oxidises any
/// routed reductant couple below it, iron(II) in acid first. Its iodide
/// reaction is NOT a route: the kinetic rate laws own it (kinetics.rs).
pub const E0_H2O2_H2O: f64 = 1.776;
/// [Fe(CN)₆]³⁻ + e⁻ ⇌ [Fe(CN)₆]⁴⁻ (CRC Electrochemical Series, Vanýsek).
/// Below Fe³⁺/Fe²⁺ (0.771 V): hexacyanoferrate(III) does NOT oxidise free
/// iron(II) on potentials alone; Turnbull's blue forms only because Prussian
/// blue precipitates (see `Sink`).
pub const E0_FE_CN6: f64 = 0.358;
/// 2 IO₃⁻ + 12 H⁺ + 10 e⁻ → I₂ + 6 H₂O (CRC Electrochemical Series, Vanýsek).
pub const E0_IO3: f64 = 1.195;
/// Cu²⁺ + I⁻ + e⁻ → CuI(s), derived: Cu²⁺/Cu⁺ 0.153 V (CRC Electrochemical
/// Series) + 0.059 16 V × 11.896, from Ksp(CuI) 1.27e-12 (CRC solubility
/// products). Copper(II) oxidises iodide only because the iodide is insoluble.
pub const E0_CUI: f64 = 0.857;
/// Two sulfate to one thiosulfate, the value of `halogen_redox::HALVES`.
pub const E0_SULFATE_THIOSULFATE: f64 = 0.2843;
/// Dehydroascorbic acid + 2 H⁺ + 2 e⁻ → ascorbic acid (CRC Electrochemical
/// Series), the value `halogen_redox::HALVES` uses.
pub const E0_DHA: f64 = 0.390;
/// NO₂⁻ + 2 H⁺ + e⁻ → NO(g) + H₂O and NO₃⁻ + 2 H⁺ + 2 e⁻ → NO₂⁻ + H₂O, from
/// the NBS free energies `nitrogen_oxides` lets nitrous acid decompose by.
pub const E0_NO2_NO: f64 = 1.226_9;
pub const E0_NO3_NO2: f64 = 0.832_2;
/// Metal couples (CRC Electrochemical Series), as in `displacement::SERIES`.
pub const E0_CU: f64 = 0.3419;
pub const E0_PB: f64 = -0.1262;
pub const E0_SN: f64 = -0.1375;
/// Tin(IV)/tin(II); the NBS free energies (2.5 and -27.2 kJ/mol) give 0.154 V.
pub const E0_SN4: f64 = 0.151;
pub const E0_FE: f64 = -0.447;
pub const E0_ZN: f64 = -0.7618;
pub const E0_MG: f64 = -2.372;
pub const E0_AL: f64 = crate::amphoteric::ALUMINIUM.e0_volts;

/// One registry form that delivers a couple member, and the spectator ions
/// it releases per unit of the member.
#[derive(Debug, Clone, Copy)]
pub struct Form {
    pub key: &'static str,
    /// Formula units of this form per unit of the couple member: 2 for
    /// hydrogen chromate standing in for dichromate
    /// (2 HCrO₄⁻ = Cr₂O₇²⁻ + H₂O), 1 for a salt of the member itself.
    pub per: f64,
    /// Released per unit of the MEMBER taken (water as a liquid, every
    /// other spectator as a dissolved ion).
    pub spectators: &'static [(&'static str, f64)],
}

const fn form(key: &'static str, spectators: &'static [(&'static str, f64)]) -> Form {
    Form {
        key,
        per: 1.0,
        spectators,
    }
}

const fn form_per(key: &'static str, per: f64, spectators: &'static [(&'static str, f64)]) -> Form {
    Form {
        key,
        per,
        spectators,
    }
}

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

/// A reduction half `oxidised + electrons e⁻ + protons H⁺ →
/// reduced_per_oxidised reduced + water H₂O`.
#[derive(Debug, Clone, Copy)]
pub struct Couple {
    pub id: &'static str,
    pub oxidised: &'static str,
    /// Registry forms of the oxidised member besides the member itself and
    /// its Na/K salts (which are found in the registry).
    pub oxidised_forms: &'static [Form],
    pub oxidised_phase: Phase,
    /// Pure solid, pure liquid or gas at one atmosphere.
    pub oxidised_unit_activity: bool,
    pub reduced: &'static str,
    pub reduced_per_oxidised: f64,
    pub reduced_forms: &'static [Form],
    /// Literal acids `H_k X` booked as the molecule that deliver the
    /// reduced anion AND its protons (hydrochloric acid for chloride).
    pub reduced_acids: &'static [&'static str],
    pub reduced_phase: Phase,
    pub reduced_unit_activity: bool,
    /// An ion the reduced member takes up per unit formed (iodide in CuI). It
    /// must be the reduced member of every reductant this couple is routed to.
    pub binds: Option<(&'static str, f64)>,
    pub electrons: f64,
    pub protons: f64,
    pub water: f64,
    pub e0_v: f64,
    pub source: &'static str,
}

const CRC: &str = "CRC Handbook of Chemistry and Physics, Electrochemical Series (P. Vanýsek)";

const HALF_TABLE: &str =
    "halogen_redox::HALVES (derived from the solver's databases, docs/halogen-redox-coverage)";
const MINTEQ: &str = "minteq.v4.dat: Fe+3/Fe+2, Ferrihydrite and Fe(OH)2";

pub const COUPLES: &[Couple] = &[
    Couple {
        id: "MnO2/Mn+2",
        oxidised: "MnO2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Solid,
        oxidised_unit_activity: true,
        reduced: "Mn+2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[
            form("MnSO4", &[("SO4-2", 1.0)]),
            form("MnCO3", &[("CO3-2", 1.0)]),
        ],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 4.0,
        water: 2.0,
        e0_v: E0_MNO2,
        source: CRC,
    },
    Couple {
        id: "MnO4-/Mn+2",
        oxidised: "MnO4-",
        oxidised_forms: &[form("KMnO4", &[("K+", 1.0)])],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Mn+2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 5.0,
        protons: 8.0,
        water: 4.0,
        e0_v: E0_MNO4,
        source: CRC,
    },
    Couple {
        id: "MnO4-/MnO2",
        oxidised: "MnO4-",
        oxidised_forms: &[form("KMnO4", &[("K+", 1.0)])],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "MnO2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 3.0,
        protons: 4.0,
        water: 2.0,
        e0_v: E0_MNO4_MNO2,
        source: CRC,
    },
    Couple {
        id: OXALATE,
        oxidised: "CO2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Gas,
        oxidised_unit_activity: true,
        reduced: "H2C2O4",
        reduced_per_oxidised: 0.5,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 1.0,
        protons: 1.0,
        water: 0.0,
        e0_v: E0_CO2_OXALIC,
        source: NBS_OXALIC,
    },
    Couple {
        id: THIOSULFATE,
        oxidised: "SO4-2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "S2O3-2",
        reduced_per_oxidised: 0.5,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 4.0,
        protons: 5.0,
        water: 2.5,
        e0_v: E0_SULFATE_THIOSULFATE,
        source: HALF_TABLE,
    },
    Couple {
        id: "Cr2O7-2/Cr+3",
        oxidised: "Cr2O7-2",
        // A solve books chromium(VI) on minteq.v4's own species; in the
        // acid this couple needs, most of it is hydrogen chromate, which is
        // dichromate by 2 HCrO₄⁻ = Cr₂O₇²⁻ + H₂O (the database's own
        // dimerisation), so it is the same oxidant (2026-11-26).
        oxidised_forms: &[
            form("K2Cr2O7", &[("K+", 2.0)]),
            form_per("HCrO4-", 2.0, &[("water", 1.0)]),
        ],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Cr+3",
        reduced_per_oxidised: 2.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 6.0,
        protons: 14.0,
        water: 7.0,
        e0_v: E0_CR2O7,
        source: CRC,
    },
    Couple {
        id: "Cl2/Cl-",
        oxidised: "Cl2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Gas,
        oxidised_unit_activity: true,
        reduced: "Cl-",
        reduced_per_oxidised: 2.0,
        reduced_forms: &[],
        reduced_acids: &["HCl"],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_CL2,
        source: CRC,
    },
    Couple {
        id: "Br2/Br-",
        oxidised: "Br2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Liquid,
        oxidised_unit_activity: true,
        reduced: "Br-",
        reduced_per_oxidised: 2.0,
        reduced_forms: &[],
        reduced_acids: &["HBr"],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_BR2,
        source: CRC,
    },
    Couple {
        id: "I2/I-",
        oxidised: "I2",
        oxidised_forms: &[],
        // Written dissolved, as the chlorine displacement always wrote it;
        // the iodine/triiodide equilibrium takes it from there.
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: true,
        reduced: "I-",
        reduced_per_oxidised: 2.0,
        reduced_forms: &[],
        reduced_acids: &["HI"],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_I2,
        source: CRC,
    },
    Couple {
        id: "HClO/Cl-",
        oxidised: "HClO",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Cl-",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 1.0,
        water: 1.0,
        e0_v: E0_HCLO,
        source: CRC,
    },
    Couple {
        id: "Fe+3/Fe+2",
        oxidised: "Fe+3",
        oxidised_forms: &[
            form("FeCl3", &[("Cl-", 3.0)]),
            form_per("Fe2(SO4)3", 0.5, &[("SO4-2", 1.5)]),
        ],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Fe+2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[form("FeSO4", &[("SO4-2", 1.0)])],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 1.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_FE3,
        source: CRC,
    },
    Couple {
        id: "ClO-/Cl-",
        oxidised: "ClO-",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Cl-",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 2.0,
        water: 1.0,
        e0_v: E0_CLO,
        source: HALF_TABLE,
    },
    Couple {
        id: "NO2-/NO",
        oxidised: "NO2-",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "NO",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Gas,
        reduced_unit_activity: true,
        binds: None,
        electrons: 1.0,
        protons: 2.0,
        water: 1.0,
        e0_v: E0_NO2_NO,
        source: NBS_NITROGEN,
    },
    Couple {
        id: "NO3-/NO2-",
        oxidised: "NO3-",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "NO2-",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 2.0,
        water: 1.0,
        e0_v: E0_NO3_NO2,
        source: NBS_NITROGEN,
    },
    // Iron(II) without acid: what forms is the hydroxide, and no proton is spent.
    Couple {
        id: "Fe(OH)3/Fe(OH)2",
        oxidised: "Fe(OH)3",
        oxidised_forms: &[],
        oxidised_phase: Phase::Solid,
        oxidised_unit_activity: true,
        reduced: "Fe(OH)2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 1.0,
        protons: 1.0,
        water: 1.0,
        e0_v: E0_FEOH3_FEOH2,
        source: MINTEQ,
    },
    Couple {
        id: "Fe(OH)3/Fe+2",
        oxidised: "Fe(OH)3",
        oxidised_forms: &[],
        oxidised_phase: Phase::Solid,
        oxidised_unit_activity: true,
        reduced: "Fe+2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[form("FeSO4", &[("SO4-2", 1.0)])],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 1.0,
        protons: 3.0,
        water: 3.0,
        e0_v: E0_FEOH3_FE2,
        source: MINTEQ,
    },
    Couple {
        id: "Fe(CN)6-3/Fe(CN)6-4",
        oxidised: "Fe(CN)6-3",
        // K3[Fe(CN)6] and any other Na/K salt are found in the registry.
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Fe(CN)6-4",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 1.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_FE_CN6,
        source: CRC,
    },
    Couple {
        id: "H2O2/H2O",
        oxidised: "H2O2",
        oxidised_forms: &[],
        // Booked as its liquid by the shelf; the oxidant pool reads every
        // condensed phase (`PHASES`).
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "water",
        reduced_per_oxidised: 2.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Liquid,
        // The solvent: unit activity.
        reduced_unit_activity: true,
        binds: None,
        electrons: 2.0,
        protons: 2.0,
        water: 0.0,
        e0_v: E0_H2O2_H2O,
        source: CRC,
    },
    Couple {
        id: "O2/H2O2",
        oxidised: "O2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Gas,
        oxidised_unit_activity: true,
        reduced: "H2O2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        // The shelf books peroxide as its liquid; the reductant pool reads
        // every condensed phase (`REDUCTANT_PHASES`).
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 2.0,
        water: 0.0,
        e0_v: E0_O2_H2O2,
        source: CRC,
    },
    Couple {
        id: "IO3-/I2",
        oxidised: "IO3-",
        oxidised_forms: &[form("KIO3", &[("K+", 1.0)])],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "I2",
        reduced_per_oxidised: 0.5,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: true,
        binds: None,
        electrons: 5.0,
        protons: 6.0,
        water: 3.0,
        e0_v: E0_IO3,
        source: CRC,
    },
    Couple {
        id: "Cu+2/CuI",
        oxidised: "Cu+2",
        oxidised_forms: &[
            form("CuSO4", &[("SO4-2", 1.0)]),
            form("CuCl2", &[("Cl-", 2.0)]),
            form("Cu(NO3)2", &[("NO3-", 2.0)]),
        ],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "CuI",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: Some(("I-", 1.0)),
        electrons: 1.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_CUI,
        source: CUPROUS_IODIDE,
    },
    Couple {
        id: "dehydroascorbic_acid/ascorbic_acid",
        oxidised: "dehydroascorbic_acid",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "ascorbic_acid",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 2.0,
        water: 0.0,
        e0_v: E0_DHA,
        source: CRC,
    },
    Couple {
        id: "Cu+2/Cu",
        oxidised: "Cu+2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Cu",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_CU,
        source: CRC,
    },
    Couple {
        id: "Pb+2/Pb",
        oxidised: "Pb+2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Pb",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_PB,
        source: CRC,
    },
    Couple {
        id: "Sn+4/Sn+2",
        oxidised: "Sn+4",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Sn+2",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[form("SnCl2", &[("Cl-", 2.0)])],
        reduced_acids: &[],
        reduced_phase: Phase::Aqueous,
        reduced_unit_activity: false,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_SN4,
        source: CRC,
    },
    Couple {
        id: "Sn+2/Sn",
        oxidised: "Sn+2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Sn",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_SN,
        source: CRC,
    },
    Couple {
        id: "Fe+2/Fe",
        oxidised: "Fe+2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Fe",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_FE,
        source: CRC,
    },
    Couple {
        id: "Zn+2/Zn",
        oxidised: "Zn+2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Zn",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_ZN,
        source: CRC,
    },
    Couple {
        id: "Mg+2/Mg",
        oxidised: "Mg+2",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Mg",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 2.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_MG,
        source: CRC,
    },
    Couple {
        id: "Al+3/Al",
        oxidised: "Al+3",
        oxidised_forms: &[],
        oxidised_phase: Phase::Aqueous,
        oxidised_unit_activity: false,
        reduced: "Al",
        reduced_per_oxidised: 1.0,
        reduced_forms: &[],
        reduced_acids: &[],
        reduced_phase: Phase::Solid,
        reduced_unit_activity: true,
        binds: None,
        electrons: 3.0,
        protons: 0.0,
        water: 0.0,
        e0_v: E0_AL,
        source: CRC,
    },
];

/// One reaction: the oxidant couple's oxidised member takes electrons from
/// the reductant couple's reduced member.
#[derive(Debug, Clone, Copy)]
pub struct Route {
    pub oxidant: &'static str,
    pub reductant: &'static str,
    /// Why this is the bench reaction (thermodynamics alone admits nothing).
    pub source: &'static str,
    /// An insoluble salt of the two PRODUCTS that holds them out of
    /// solution, so the crossing is computed on their free molalities. Only
    /// for a route whose bench reaction is driven by that precipitate.
    pub sink: Option<Sink>,
}

/// A product salt `(red.oxidised)_a (ox.reduced)_b` with a cited solubility
/// product. The route books only the electron transfer; the equilibrium
/// solver precipitates the salt from its own database phase, which must
/// carry the same constant.
#[derive(Debug, Clone, Copy)]
pub struct Sink {
    /// Registry key of the solid (named in the note).
    pub solid: &'static str,
    /// Reductant-couple oxidised member per formula unit.
    pub red_oxidised: f64,
    /// Oxidant-couple reduced member per formula unit.
    pub ox_reduced: f64,
    /// log10 Ksp, 25 °C, ionic strength zero.
    pub log_ksp: f64,
    pub source: &'static str,
}

/// Prussian blue Fe₄[Fe(CN)₆]₃, log Ksp −40.48: the constant the minteq.v4
/// slice `shipped-complex-borrows` carries for its phase `Prussian_blue`.
const PRUSSIAN_BLUE: Sink = Sink {
    solid: "Prussian_blue",
    red_oxidised: 4.0,
    ox_reduced: 3.0,
    log_ksp: -40.48,
    source: "Patnaik, Dean's Analytical Chemistry Handbook, 2nd ed. (McGraw-Hill 2004), solubility-product table: Fe4[Fe(CN)6]3 Ksp 3.3e-41",
};

const PREP: &str = "Greenwood & Earnshaw, Chemistry of the Elements, 2nd ed., §17.2.3 (laboratory preparation of the halogens by oxidising the halide in acid)";
const DISPLACE: &str = "Greenwood & Earnshaw, Chemistry of the Elements, 2nd ed., §17.3 (each halogen displaces the heavier halides from solution)";
const IODOMETRY: &str = "Vogel's Textbook of Quantitative Chemical Analysis, 6th ed., iodometric standardisations (dichromate, permanganate on acidified iodide)";
const HYPOCHLOROUS: &str = "Greenwood & Earnshaw, Chemistry of the Elements, 2nd ed., §17.2.6 (hypochlorous acid as a rapid oxidant in acid solution)";
/// Acidified dichromate and hydrogen peroxide. The first product is the blue
/// peroxo species CrO(O₂)₂, which in aqueous acid decomposes within seconds
/// to green chromium(III) and oxygen; the net reaction is the one booked.
/// The blue intermediate is NOT represented (no registry species, no rate).
const PEROXIDE_ON_DICHROMATE: &str = "Greenwood & Earnshaw, Chemistry of the Elements, 2nd ed., §23.3.4 (peroxo compounds of chromium: acidified dichromate with hydrogen peroxide gives blue CrO(O2)2, which decomposes in aqueous acid to Cr(III) and O2); the blue intermediate is not represented";
/// Turnbull's blue: iron(II) with hexacyanoferrate(III) gives the same
/// product as iron(III) with hexacyanoferrate(II), by electron transfer
/// followed by precipitation.
const TURNBULL: &str = "Greenwood & Earnshaw, Chemistry of the Elements, 2nd ed., §25.3.3 (Prussian blue and Turnbull's blue are the same compound: Fe(II) with [Fe(CN)6]3- gives Fe(III) and [Fe(CN)6]4- by electron transfer)";
/// Hydrogen peroxide oxidises iron(II) to iron(III) in acid (G-D7).
const PEROXIDE_ON_IRON: &str = "Greenwood & Earnshaw, Chemistry of the Elements, 2nd ed., §14.5.4 and §25.3.2 (hydrogen peroxide in acid solution oxidises Fe(II) to Fe(III), E° H2O2/H2O 1.776 V against Fe3+/Fe2+ 0.771 V); Vogel's Textbook of Quantitative Chemical Analysis, 6th ed. (iron(II) oxidised with hydrogen peroxide before iron(III) determinations)";
/// Without acid the iron(III) comes down as hydroxide.
const PEROXIDE_ON_IRON_HYDROXIDE: &str = "W. H. Koppenol, Dalton Trans. 2022, doi:10.1039/D2DT03168J (54 per molar and second at 25 C in acid, so seconds to minutes on the bench; faster near neutral)";
const CHLORINE_ON_IRON: &str = "Health Canada, Guidelines for Canadian Drinking Water Quality: Iron, section 5 (free chlorine takes 2 mg/L of iron(II) below 0.1 mg/L in 6 to 8 seconds at pH 6.5 and 25 C, faster at higher pH, after Knocke et al. 1990; 0.64 mg of chlorine per mg of iron)";
const DICHROMATOMETRY: &str = "Vogel's Textbook of Quantitative Chemical Analysis, 6th ed., titrations with potassium dichromate (iron(II) in acid)";

const CUPROUS_IODIDE: &str = "derived from CRC Handbook of Chemistry and Physics: Electrochemical Series (Cu2+/Cu+ 0.153 V) and solubility products (CuI, Ksp 1.27e-12)";
const OXALATE: &str = "CO2/H2C2O4";
const THIOSULFATE: &str = "SO4-2/S2O3-2";
/// Read. In acid the product is a mixture of sulfate and tetrathionate for
/// which no yields were found, so there is no route there.
const PERMANGANATE_ON_THIOSULFATE: &str = "Satapathy et al., Asian J. Chem. (received 2010, AJC-9026), preparation of manganese dioxide in neutral water: 8 MnO4- + 3 S2O3-2 + 2 H+ to 8 MnO2 + 6 SO4-2 + H2O";
const NBS_OXALIC: &str =
    "NBS tables of chemical thermodynamic properties (Wagman et al. 1982), free energies of formation";
const PERMANGANATE_ON_OXALIC: &str = "Vogel's Textbook of Quantitative Chemical Analysis, 6th ed., standardisation of permanganate with sodium oxalate in sulfuric acid";
const PERMANGANATE_ON_MANGANESE: &str = "D. R. Rosseinsky and M. J. Nicol, Trans. Faraday Soc. 61 (1965) 2718, doi:10.1039/TF9656102718 (read), in acid; 3 Mn2+ + 2 MnO4- to 5 MnO2 near pH 7: Ilavsky, Barlokova and Prosnansky, Water 17 (2025) 1226";
const PERMANGANATE_ON_IODIDE: &str = "Kinetic and mechanistic aspects of the reactions of iodide and hypoiodous acid with permanganate, Environ. Sci. Technol. 2016, doi:10.1021/acs.est.6b00320 (extract of the abstract read)";
const DUSHMAN: &str = "G. Schmitz, Kinetics and mechanism of the iodate-iodide reaction and other related reactions, Phys. Chem. Chem. Phys. 1999, 1, 1909";
const NBS_NITROGEN: &str = "NBS tables of chemical thermodynamic properties (Wagman et al. 1982), free energies of formation as in nitrogen_oxides";
/// Abstracts read. Both are quick in acid; without it neither is seen.
const NITROUS_ON_IODIDE: &str =
    "Mechanism of the nitrite-iodide reaction, Inorg. Chim. Acta 1976 (abstract)";
const NITROUS_ON_ASCORBIC: &str = "J. Chem. Soc., Perkin Trans. 2 1995, 1251, doi:10.1039/P29950001251 (abstract: ascorbic acid and nitrous acid in 0.01-0.1 mol/L acid give nitric oxide)";
const PERMANGANATE_ON_NITRITE: &str = "Vogel's Textbook of Quantitative Chemical Analysis, 6th ed., determination of nitrites with permanganate";
const CHROMIUM_ON_NITROUS: &str =
    "The oxidation of nitrous acid by chromium(VI), J. Inorg. Nucl. Chem. 1971 (abstract)";
/// One to one, 7.4e3 L/(mol s) at pH 7.2 and 25 °C.
const CHLORINE_ON_NITRITE: &str = "Oxidative modification and nitration of human low-density lipoproteins by the reaction of hypochlorous acid with nitrite (abstract); Kinetics of oxidation of nitrite by aqueous chlorine, Aust. J. Chem. 1973, 26, 1857 (abstract)";
const COPPER_IODOMETRY: &str = "Vogel's Textbook of Quantitative Chemical Analysis, 6th ed., iodometric determination of copper";
/// The source calls the reaction in acid sluggish: the note that the rate is
/// not modelled matters here.
const PERMANGANATE_ON_ASCORBIC: &str = "Hammam & Idriss, Periodica Polytechnica Chemical Engineering 1981 (permanganate as the common titrant of ascorbic acid, oxidised to dehydroascorbic acid)";
const IRON_ON_ASCORBIC: &str = "The detection of a complex intermediate in the oxidation of ascorbic acid by ferric ion, J. Chem. Soc., Dalton Trans. 1972, 1667";
const IRON_ON_COPPER: &str = "Application of ferric chloride both as oxidant and complexant to enhance the dissolution of metallic copper, Hydrometallurgy 2010, doi:10.1016/j.hydromet.2010.07.013";
/// Abstract read: fast in chloride, through mixed chloride complexes.
const IRON_ON_TIN_TWO: &str = "Kinetics of the iron(III)-tin(II) reaction in chloride solution, J. Chem. Soc., Faraday Trans. 1 1975, 71, 1413 (abstract)";
const IODINE_ON_TIN_TWO: &str = "Mettler Toledo titration application M291 (tin(II) titrated directly with iodine in hydrochloric acid under carbon dioxide)";
const TITRANT_ON_TIN_TWO: &str = "Iron assay practice (laboratory text, extract read): the excess of tin(II) chloride is destroyed with mercury(II) chloride before the dichromate or permanganate titration, because it would use up the titrant";
/// Bromine and chlorine: admitted by their potentials.
const HALOGEN_ON_TIN_TWO: &str = "CRC Handbook of Chemistry and Physics, Electrochemical Series: bromine and chlorine are stronger oxidants than iodine, which titrates tin(II) quantitatively (Mettler Toledo titration application M291)";
/// Less noble metals than copper: admitted by their potentials.
const IRON_ON_METAL: &str = "CRC Handbook of Chemistry and Physics, Electrochemical Series: every metal below copper reduces iron(III) by a larger margin than copper, which does so on the bench";

/// Every route, in the order they run: the strong oxidants on tin(II), which
/// chloride does not compete with, halogen preparations, then the
/// chlorine displacements strongest reductant first, then the rest.
pub const ROUTES: &[Route] = &[
    Route {
        oxidant: "MnO4-/Mn+2",
        reductant: "Sn+4/Sn+2",
        source: TITRANT_ON_TIN_TWO,
        sink: None,
    },
    Route {
        oxidant: "Cr2O7-2/Cr+3",
        reductant: "Sn+4/Sn+2",
        source: TITRANT_ON_TIN_TWO,
        sink: None,
    },
    Route {
        oxidant: "MnO2/Mn+2",
        reductant: "Cl2/Cl-",
        source: PREP,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/Mn+2",
        reductant: "Cl2/Cl-",
        source: PREP,
        sink: None,
    },
    Route {
        oxidant: "Cr2O7-2/Cr+3",
        reductant: "Cl2/Cl-",
        source: PREP,
        sink: None,
    },
    Route {
        oxidant: "Cl2/Cl-",
        reductant: "Sn+4/Sn+2",
        source: HALOGEN_ON_TIN_TWO,
        sink: None,
    },
    Route {
        oxidant: "Cl2/Cl-",
        reductant: "I2/I-",
        source: DISPLACE,
        sink: None,
    },
    Route {
        oxidant: "Cl2/Cl-",
        reductant: "Fe+3/Fe+2",
        source: DISPLACE,
        sink: None,
    },
    Route {
        oxidant: "Cl2/Cl-",
        reductant: "Br2/Br-",
        source: DISPLACE,
        sink: None,
    },
    Route {
        oxidant: "MnO2/Mn+2",
        reductant: "Br2/Br-",
        source: PREP,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/Mn+2",
        reductant: "Br2/Br-",
        source: PREP,
        sink: None,
    },
    Route {
        oxidant: "Cr2O7-2/Cr+3",
        reductant: "Br2/Br-",
        source: PREP,
        sink: None,
    },
    Route {
        oxidant: "MnO2/Mn+2",
        reductant: "I2/I-",
        source: PREP,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/Mn+2",
        reductant: "I2/I-",
        source: IODOMETRY,
        sink: None,
    },
    Route {
        oxidant: "Cr2O7-2/Cr+3",
        reductant: "I2/I-",
        source: IODOMETRY,
        sink: None,
    },
    Route {
        oxidant: "HClO/Cl-",
        reductant: "Fe+3/Fe+2",
        source: HYPOCHLOROUS,
        sink: None,
    },
    Route {
        oxidant: "Br2/Br-",
        reductant: "Sn+4/Sn+2",
        source: HALOGEN_ON_TIN_TWO,
        sink: None,
    },
    Route {
        oxidant: "Br2/Br-",
        reductant: "I2/I-",
        source: DISPLACE,
        sink: None,
    },
    Route {
        oxidant: "Br2/Br-",
        reductant: "Fe+3/Fe+2",
        source: DISPLACE,
        sink: None,
    },
    Route {
        oxidant: "Cr2O7-2/Cr+3",
        reductant: "Fe+3/Fe+2",
        source: DICHROMATOMETRY,
        sink: None,
    },
    Route {
        oxidant: "Cr2O7-2/Cr+3",
        reductant: "O2/H2O2",
        source: PEROXIDE_ON_DICHROMATE,
        sink: None,
    },
    Route {
        oxidant: "H2O2/H2O",
        reductant: "Fe+3/Fe+2",
        source: PEROXIDE_ON_IRON,
        sink: None,
    },
    Route {
        oxidant: "H2O2/H2O",
        reductant: "Fe(OH)3/Fe(OH)2",
        source: PEROXIDE_ON_IRON_HYDROXIDE,
        sink: None,
    },
    Route {
        oxidant: "H2O2/H2O",
        reductant: "Fe(OH)3/Fe+2",
        source: PEROXIDE_ON_IRON_HYDROXIDE,
        sink: None,
    },
    Route {
        oxidant: "HClO/Cl-",
        reductant: "Fe(OH)3/Fe(OH)2",
        source: CHLORINE_ON_IRON,
        sink: None,
    },
    Route {
        oxidant: "HClO/Cl-",
        reductant: "Fe(OH)3/Fe+2",
        source: CHLORINE_ON_IRON,
        sink: None,
    },
    Route {
        oxidant: "ClO-/Cl-",
        reductant: "Fe(OH)3/Fe(OH)2",
        source: CHLORINE_ON_IRON,
        sink: None,
    },
    Route {
        oxidant: "ClO-/Cl-",
        reductant: "Fe(OH)3/Fe+2",
        source: CHLORINE_ON_IRON,
        sink: None,
    },
    Route {
        oxidant: "Fe(CN)6-3/Fe(CN)6-4",
        reductant: "Fe+3/Fe+2",
        source: TURNBULL,
        sink: Some(PRUSSIAN_BLUE),
    },
    Route {
        oxidant: "IO3-/I2",
        reductant: "I2/I-",
        source: DUSHMAN,
        sink: None,
    },
    Route {
        oxidant: "Cu+2/CuI",
        reductant: "I2/I-",
        source: COPPER_IODOMETRY,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/Mn+2",
        reductant: "dehydroascorbic_acid/ascorbic_acid",
        source: PERMANGANATE_ON_ASCORBIC,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "dehydroascorbic_acid/ascorbic_acid",
        source: IRON_ON_ASCORBIC,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Sn+4/Sn+2",
        source: IRON_ON_TIN_TWO,
        sink: None,
    },
    Route {
        oxidant: "I2/I-",
        reductant: "Sn+4/Sn+2",
        source: IODINE_ON_TIN_TWO,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Cu+2/Cu",
        source: IRON_ON_COPPER,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Pb+2/Pb",
        source: IRON_ON_METAL,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Sn+2/Sn",
        source: IRON_ON_METAL,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Fe+2/Fe",
        source: IRON_ON_METAL,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Zn+2/Zn",
        source: IRON_ON_METAL,
        sink: None,
    },
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Mg+2/Mg",
        source: IRON_ON_METAL,
        sink: None,
    },
    // Only where a halide has opened the skin (`oxide_skin`).
    Route {
        oxidant: "Fe+3/Fe+2",
        reductant: "Al+3/Al",
        source: IRON_ON_METAL,
        sink: None,
    },
    Route {
        oxidant: "NO2-/NO",
        reductant: "I2/I-",
        source: NITROUS_ON_IODIDE,
        sink: None,
    },
    Route {
        oxidant: "NO2-/NO",
        reductant: "dehydroascorbic_acid/ascorbic_acid",
        source: NITROUS_ON_ASCORBIC,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/Mn+2",
        reductant: "NO3-/NO2-",
        source: PERMANGANATE_ON_NITRITE,
        sink: None,
    },
    Route {
        oxidant: "Cr2O7-2/Cr+3",
        reductant: "NO3-/NO2-",
        source: CHROMIUM_ON_NITROUS,
        sink: None,
    },
    Route {
        oxidant: "HClO/Cl-",
        reductant: "NO3-/NO2-",
        source: CHLORINE_ON_NITRITE,
        sink: None,
    },
    Route {
        oxidant: "Cl2/Cl-",
        reductant: "NO3-/NO2-",
        source: CHLORINE_ON_NITRITE,
        sink: None,
    },
    Route {
        oxidant: PEROXIDE_NITRITE.0,
        reductant: PEROXIDE_NITRITE.1,
        source: PEROXIDE_ON_NITROUS,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/Mn+2",
        reductant: OXALATE,
        source: PERMANGANATE_ON_OXALIC,
        sink: None,
    },
    // Some seventy times faster than iodide, so before it.
    Route {
        oxidant: "MnO4-/MnO2",
        reductant: THIOSULFATE,
        source: PERMANGANATE_ON_THIOSULFATE,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/MnO2",
        reductant: "I2/I-",
        source: PERMANGANATE_ON_IODIDE,
        sink: None,
    },
    Route {
        oxidant: "MnO4-/MnO2",
        reductant: "MnO2/Mn+2",
        source: PERMANGANATE_ON_MANGANESE,
        sink: None,
    },
];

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
pub(crate) fn expose_metals(vessel: &mut Vessel, seconds: f64, tip_speed_m_s: f64) {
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
        crate::metal_attack::expose(
            vessel,
            ox.oxidised,
            available,
            &metals,
            seconds,
            tip_speed_m_s,
        );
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
mod tests {
    use super::*;

    fn route(o: &str, r: &str) -> &'static Route {
        ROUTES
            .iter()
            .find(|x| x.oxidant == o && x.reductant == r)
            .unwrap()
    }

    fn formula(key: &str) -> crate::stoich::Formula {
        let text = if key == "water" {
            "H2O"
        } else {
            crate::species::lookup_key(key)
                .map(|d| d.formula)
                .unwrap_or(key)
        };
        crate::stoich::parse_formula(text).unwrap()
    }

    #[test]
    fn every_route_closes_atoms_and_charge() {
        for r in ROUTES {
            let (ox, red) = pair(r);
            let (k, red_n, h, w) = per_oxidant(ox, red);
            let mut el: std::collections::BTreeMap<String, f64> = Default::default();
            let mut q = 0.0;
            let mut add = |key: &str, n: f64| {
                let f = formula(key);
                for (e, c) in f.counts {
                    *el.entry(e).or_default() += n * c;
                }
                q += n * f.charge;
            };
            if let Some((ion, _)) = ox.binds {
                assert_eq!(ion, red.reduced, "{}", equation(r));
            }
            add(ox.oxidised, -1.0);
            add(red.reduced, -red_n - bound(ox, red));
            add("H+", -h);
            add(ox.reduced, ox.reduced_per_oxidised);
            add(red.oxidised, k);
            add("water", w);
            assert!(q.abs() < 1e-9, "{}: charge {q}", equation(r));
            assert!(
                el.values().all(|v| v.abs() < 1e-9),
                "{}: {el:?}",
                equation(r)
            );
            // Not every route is downhill at standard state: MnO₂ and
            // dichromate make chlorine only from concentrated acid, which is
            // what the Nernst crossing decides.
        }
    }

    #[test]
    fn nitrogen_potentials_are_the_free_energies_of_the_decomposition() {
        use crate::nitrogen_oxides::{NBS_NO2_ION, NBS_NO3_ION, NBS_NO_G, NBS_WATER_L};
        let faraday = 96.485_33;
        let nitrous = -(NBS_NO_G.0 + NBS_WATER_L.0 - NBS_NO2_ION.0) / faraday;
        let nitrate = -(NBS_NO2_ION.0 + NBS_WATER_L.0 - NBS_NO3_ION.0) / (2.0 * faraday);
        assert!((nitrous - E0_NO2_NO).abs() < 1e-4, "{nitrous}");
        assert!((nitrate - E0_NO3_NO2).abs() < 1e-4, "{nitrate}");
    }

    #[test]
    fn equations_read_like_the_textbook() {
        assert_eq!(
            equation(route("MnO2/Mn+2", "Cl2/Cl-")),
            "MnO₂ + 4 H⁺ + 2 Cl⁻ → Mn²⁺ + Cl₂↑ + 2 H₂O"
        );
        assert_eq!(
            equation(route("MnO4-/Mn+2", "Cl2/Cl-")),
            "2 MnO₄⁻ + 16 H⁺ + 10 Cl⁻ → 2 Mn²⁺ + 5 Cl₂↑ + 8 H₂O"
        );
        assert_eq!(
            equation(route("Cl2/Cl-", "Fe+3/Fe+2")),
            "Cl₂ + 2 Fe²⁺ → 2 Fe³⁺ + 2 Cl⁻"
        );
        assert_eq!(
            equation(route("Cl2/Cl-", "I2/I-")),
            "Cl₂ + 2 I⁻ → I₂ + 2 Cl⁻"
        );
        assert_eq!(
            equation(route("Cl2/Cl-", "Br2/Br-")),
            "Cl₂ + 2 Br⁻ → Br₂ + 2 Cl⁻"
        );
        assert_eq!(
            equation(route("Cr2O7-2/Cr+3", "Fe+3/Fe+2")),
            "Cr₂O₇²⁻ + 14 H⁺ + 6 Fe²⁺ → 2 Cr³⁺ + 6 Fe³⁺ + 7 H₂O"
        );
        assert_eq!(
            equation(route("HClO/Cl-", "Fe+3/Fe+2")),
            "HClO + H⁺ + 2 Fe²⁺ → 2 Fe³⁺ + Cl⁻ + H₂O"
        );
        assert_eq!(
            equation(route("MnO4-/Mn+2", "I2/I-")),
            "2 MnO₄⁻ + 16 H⁺ + 10 I⁻ → 2 Mn²⁺ + 5 I₂ + 8 H₂O"
        );
        assert_eq!(
            equation(route("IO3-/I2", "I2/I-")),
            "IO₃⁻ + 6 H⁺ + 5 I⁻ → 3 I₂ + 3 H₂O"
        );
        assert_eq!(
            equation(route("Cu+2/CuI", "I2/I-")),
            "2 Cu²⁺ + 4 I⁻ → 2 CuI + I₂"
        );
        assert_eq!(
            equation(route("Fe+3/Fe+2", "Fe+2/Fe")),
            "2 Fe³⁺ + Fe → 3 Fe²⁺"
        );
    }

    #[test]
    fn covered_pairs_are_the_table_rows() {
        assert!(covers("Cl2", "I-"));
        assert!(covers("MnO4-", "I-"));
        assert!(covers("Cr2O7-2", "Fe+2"));
        assert!(!covers("MnO4-", "Fe+2"), "the aqueous engine owns it");
        assert!(!covers("I2", "Fe+2"));
        assert!(!covers("I2", "Cl-"));
        assert!(covers("H2O2", "Fe+2"));
        assert!(
            !covers("H2O2", "I-"),
            "the kinetic rate laws own peroxide/iodide"
        );
    }

    /// G-D7 (2026-12-02 sweep d28): 2 mmol H2O2 (booked as its shelf
    /// liquid) in 50 mL of sulfuric acid with 2 mmol FeSO4 oxidises the
    /// iron(II): H2O2 + 2 H+ + 2 Fe2+ -> 2 Fe3+ + 2 H2O, limited by Fe2+.
    #[test]
    fn acidified_peroxide_oxidises_iron_two() {
        assert_eq!(
            equation(route("H2O2/H2O", "Fe+3/Fe+2")),
            "H₂O₂ + 2 H⁺ + 2 Fe²⁺ → 2 Fe³⁺ + 2 H₂O"
        );
        let mut v = water_beaker(2.767);
        v.deposit(SpeciesId::new("Fe+2"), Moles(0.002), Phase::Aqueous);
        // Sulfuric acid as a solve leaves it: sulfate with its protons
        // carried by the charge imbalance (`unspent_acidity`).
        v.deposit(SpeciesId::new("SO4-2"), Moles(0.004), Phase::Aqueous);
        v.deposit(SpeciesId::new("H2O2"), Moles(0.002), Phase::Liquid);
        refresh_charge(&mut v);
        let mut events = Vec::new();
        assert!(fires_in(&v, Scope::Rest));
        assert!(apply_in(&mut v, &mut events, Scope::Rest));
        let fe3 = phase_moles(&v, "Fe+3", Phase::Aqueous);
        assert!((fe3 - 0.002).abs() < 1e-6, "Fe3+ = {fe3}");
        assert!(phase_moles(&v, "Fe+2", Phase::Aqueous) < 1e-6);
        let left = phase_moles(&v, "H2O2", Phase::Liquid) + phase_moles(&v, "H2O2", Phase::Aqueous);
        assert!(
            (left - 0.001).abs() < 1e-6,
            "half the peroxide spent: {left}"
        );
    }

    /// Without acid the iron ends as hydroxide, whatever the oxidant: two
    /// irons to each peroxide or hypochlorite, and no proton is spent.
    #[test]
    fn iron_two_goes_to_the_hydroxide_without_acid() {
        assert_eq!(
            equation(route("H2O2/H2O", "Fe(OH)3/Fe(OH)2")),
            "H₂O₂ + 2 Fe(OH)₂ → 2 Fe(OH)₃"
        );
        assert_eq!(
            equation(route("ClO-/Cl-", "Fe(OH)3/Fe(OH)2")),
            "ClO⁻ + 2 Fe(OH)₂ + H₂O → 2 Fe(OH)₃ + Cl⁻"
        );
        assert_eq!(
            equation(route("HClO/Cl-", "Fe(OH)3/Fe+2")),
            "HClO + 2 Fe²⁺ + 5 H₂O → 2 Fe(OH)₃ + Cl⁻ + 5 H⁺"
        );
        for (oxidant, phase) in [("H2O2", Phase::Liquid), ("ClO-", Phase::Aqueous)] {
            for (given, made) in [(0.0005, 0.001), (0.002, 0.002)] {
                let mut v = water_beaker(2.767);
                v.deposit(SpeciesId::new("Fe(OH)2"), Moles(0.002), Phase::Solid);
                v.deposit(SpeciesId::new(oxidant), Moles(given), phase);
                refresh_charge(&mut v);
                let before = v.solute_charge;
                assert!(apply_in(&mut v, &mut Vec::new(), Scope::Rest));
                refresh_charge(&mut v);
                let brown = phase_moles(&v, "Fe(OH)3", Phase::Solid)
                    + phase_moles(&v, "Fe(OH)3", Phase::Aqueous);
                assert!((brown - made).abs() < 1e-9, "{oxidant}: {brown}");
                assert!((v.solute_charge - before).abs() < 1e-12);
            }
        }
    }

    /// Only metal waits for the oxidant to reach its surface.
    #[test]
    fn a_precipitate_is_not_a_piece_of_metal() {
        assert!(attacks_metal("Cu") && attacks_metal("Fe"));
        assert!(!attacks_metal("Fe(OH)2"));
    }

    /// Negative: with no acid beyond room air the proton-consuming route
    /// does not fire.
    #[test]
    fn peroxide_on_iron_needs_acid() {
        let mut v = water_beaker(2.767);
        v.deposit(SpeciesId::new("Fe+2"), Moles(0.002), Phase::Aqueous);
        v.deposit(SpeciesId::new("SO4-2"), Moles(0.002), Phase::Aqueous);
        v.deposit(SpeciesId::new("H2O2"), Moles(0.002), Phase::Liquid);
        refresh_charge(&mut v);
        assert_eq!(extent(&v, route("H2O2/H2O", "Fe+3/Fe+2")), 0.0);
    }

    fn water_beaker(water_mol: f64) -> Vessel {
        let mut v = Vessel::new(crate::VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(water_mol), Phase::Liquid);
        v
    }

    fn phase_moles(v: &Vessel, key: &str, phase: Phase) -> f64 {
        v.contents
            .iter()
            .filter(|p| p.species.0 == key && p.phase == phase)
            .map(|p| p.moles.0)
            .sum()
    }

    /// D7 (2026-12-01 sweep): 1 mmol Br2 displaced into 50 mL of water is
    /// far below its 33.6 g/L solubility, so it is bromine WATER — aqueous,
    /// and coloured by the cited Br2(aq) row — not a separate liquid layer.
    #[test]
    fn displaced_bromine_below_its_solubility_is_bromine_water() {
        let mut v = water_beaker(2.775); // ~50 mL
        v.deposit(SpeciesId::new("K+"), Moles(0.002), Phase::Aqueous);
        v.deposit(SpeciesId::new("Br-"), Moles(0.002), Phase::Aqueous);
        v.deposit(SpeciesId::new("Cl2"), Moles(0.001), Phase::Aqueous);
        refresh_charge(&mut v);
        let mut events = Vec::new();
        assert!(apply_in(&mut v, &mut events, Scope::ChlorineOxidant));
        let aq = phase_moles(&v, "Br2", Phase::Aqueous);
        assert!((aq - 0.001).abs() < 1e-6, "Br2(aq) = {aq}");
        assert!(phase_moles(&v, "Br2", Phase::Liquid) < 1e-12);
        let a = crate::solution_optics::absorbance(&v, crate::spectrum::BEAKER_PATH_CM);
        let c = crate::spectrum::transmitted_colour(&a);
        assert!(c.r > c.b, "bromine water is yellow-orange: {c:?}");
    }

    /// Negative: bromine beyond its solubility keeps the excess as its own
    /// liquid layer, with exactly the saturated amount dissolved.
    #[test]
    fn bromine_past_its_solubility_separates_the_excess() {
        let mut v = water_beaker(2.775);
        let mut events = Vec::new();
        emit_product(&mut v, "Br2", 0.05, Phase::Liquid, &mut events);
        let room = crate::solve::aqueous_room(&water_beaker(2.775), &SpeciesId::new("Br2"));
        assert!(
            room > 0.008 && room < 0.013,
            "50 mL holds ~10.5 mmol Br2: {room}"
        );
        let aq = phase_moles(&v, "Br2", Phase::Aqueous);
        let liquid = phase_moles(&v, "Br2", Phase::Liquid);
        assert!((aq - room).abs() < 1e-12, "{aq} vs {room}");
        assert!((aq + liquid - 0.05).abs() < 1e-12, "bromine conserved");
        assert!(liquid > 0.03);
    }

    /// Negative: with no water, or for a product with no reviewed
    /// solubility, the product keeps its own phase as before.
    #[test]
    fn no_water_or_no_solubility_row_keeps_the_product_phase() {
        let mut dry = Vessel::new(crate::VesselId(0), "beaker");
        let mut events = Vec::new();
        emit_product(&mut dry, "Br2", 0.001, Phase::Liquid, &mut events);
        assert_eq!(phase_moles(&dry, "Br2", Phase::Aqueous), 0.0);
        assert!((phase_moles(&dry, "Br2", Phase::Liquid) - 0.001).abs() < 1e-15);
        assert_eq!(
            crate::solve::aqueous_room(&water_beaker(2.775), &SpeciesId::new("no-such-species")),
            0.0
        );
    }

    /// Iodide's constant passes through its three measured points and stays at
    /// the ends beyond them.
    #[test]
    fn iodide_constant_follows_its_measured_points() {
        for (ph, k) in [
            (5.0, 29.0),
            (7.0, 6.9),
            (10.0, 2.7),
            (2.0, 29.0),
            (13.0, 2.7),
        ] {
            assert!((iodide_k(ph) / k - 1.0).abs() < 0.01, "pH {ph}");
        }
    }

    /// The dioxide's potential closes the cycle of the two measured beside it.
    #[test]
    fn manganese_potentials_close_their_cycle() {
        let direct = 5.0 * E0_MNO4;
        assert!((3.0 * E0_MNO4_MNO2 + 2.0 * E0_MNO2 - direct).abs() < 1e-12);
        assert!((1.68..1.71).contains(&E0_MNO4_MNO2));
    }

    #[test]
    fn a_route_without_acid_writes_hydroxide() {
        let route = ROUTES
            .iter()
            .find(|r| r.oxidant == "MnO4-/MnO2" && r.reductant == "I2/I-")
            .unwrap();
        assert_eq!(
            equation(route),
            "2 MnO₄⁻ + 6 I⁻ + 4 H₂O → 2 MnO₂ + 3 I₂ + 8 OH⁻"
        );
    }

    #[test]
    fn neutral_permanganate_takes_thiosulfate_to_sulfate() {
        let route = route("MnO4-/MnO2", THIOSULFATE);
        assert_eq!(
            equation(route),
            "8 MnO₄⁻ + 3 S₂O₃²⁻ + H₂O → 8 MnO₂ + 6 SO₄²⁻ + 2 OH⁻"
        );
        // The line the rate comes from, against the measured iodide constant.
        let iodide = 10f64.powf(2.86 - 1.90 * 0.985);
        assert!((0.5..2.0).contains(&(iodide / iodide_k(7.0))));
    }

    #[test]
    fn a_pair_without_a_route_in_this_medium_is_still_named() {
        let mut vessel = Vessel::new(crate::vessel::VesselId(1), "beaker");
        vessel.deposit(SpeciesId::new("water"), Moles(5.5), Phase::Liquid);
        assert!(covers_here(&vessel, "MnO4-", "S2O3-2"));
        assert!(covers_here(&vessel, "MnO4-", "NO2-"));
        assert!(!covers_here(&vessel, "MnO4-", "ascorbic_acid"));
        // Sulfuric acid as the bench holds it: its sulfate, and the charge.
        vessel.deposit(SpeciesId::new("SO4-2"), Moles(0.005), Phase::Aqueous);
        vessel.solute_charge = crate::displacement::solute_charge(&vessel);
        assert!(!covers_here(&vessel, "MnO4-", "S2O3-2"));
        assert!(covers_here(&vessel, "MnO4-", "NO2-"));
        assert!(covers_here(&vessel, "MnO4-", "ascorbic_acid"));
    }
}
