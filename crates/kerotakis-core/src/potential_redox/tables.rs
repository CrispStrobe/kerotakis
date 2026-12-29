//! Standard electrode potentials, redox half-couples, and curated aqueous redox routes.

use super::{PEROXIDE_NITRITE, PEROXIDE_ON_NITROUS};
use crate::species::Phase;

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
pub(super) const OXALATE: &str = "CO2/H2C2O4";
pub(super) const THIOSULFATE: &str = "SO4-2/S2O3-2";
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
