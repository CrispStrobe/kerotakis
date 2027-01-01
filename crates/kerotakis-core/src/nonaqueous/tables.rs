//! Reviewed non-aqueous solubility and solvent-inertness tables.

/// Machine-readable support status; never infer provenance from source prose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolubilityProvenance {
    Withdrawn,
    /// A qualitative teaching estimate, not a measured numerical solubility.
    EditorialEstimate,
    /// A measured solubility with its source.
    Measured,
}

pub struct OrganicSolubility {
    pub solute: &'static str,
    pub solvent: &'static str,
    pub g_per_100ml: f64,
    pub source: &'static str,
    pub provenance: SolubilityProvenance,
}

pub const ORGANIC_SOLUBILITY: &[OrganicSolubility] = &[
    // ── ethanol ─────────────────────────────────────────────────────
    OrganicSolubility {
        solute: "NaCl",
        solvent: "ethanol",
        g_per_100ml: 0.065,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaCl in ethanol 0.065 g/100 mL (25 °C)",
    },
    OrganicSolubility {
        solute: "KCl",
        solvent: "ethanol",
        g_per_100ml: 0.03,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: KCl sparingly soluble in ethanol, ~0.03 g/100 mL",
    },
    OrganicSolubility {
        solute: "AgCl",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: AgCl insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "AgNO3",
        solvent: "ethanol",
        g_per_100ml: 2.1,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: AgNO3 in ethanol 2.1 g/100 mL (25 °C)",
    },
    OrganicSolubility {
        solute: "Pb(NO3)2",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Pb(NO3)2 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "NaOH",
        solvent: "ethanol",
        g_per_100ml: 13.9,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaOH in ethanol 13.9 g/100 mL",
    },
    OrganicSolubility {
        solute: "CaCO3",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaCO3 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "CaCl2",
        solvent: "ethanol",
        g_per_100ml: 25.8,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaCl2 in ethanol 25.8 g/100 mL (25 °C)",
    },
    OrganicSolubility {
        solute: "NaOAc",
        solvent: "ethanol",
        g_per_100ml: 5.3,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaOAc in ethanol ~5.3 g/100 mL",
    },
    OrganicSolubility {
        solute: "MgSO4",
        solvent: "ethanol",
        g_per_100ml: 1.2,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: MgSO4 slightly soluble in ethanol, ~1.2 g/100 mL",
    },
    OrganicSolubility {
        solute: "S",
        solvent: "ethanol",
        g_per_100ml: 0.066,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: sulfur in ethanol ~0.066 g/100 mL (25 °C)",
    },
    OrganicSolubility {
        solute: "NaHCO3",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaHCO3 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "Na2CO3",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Na2CO3 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "Na2SO3",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Na2SO3 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "Na2S2O3",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Na2S2O3 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "FeSO4",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: FeSO4 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "CuSO4",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CuSO4 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "ZnSO4",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: ZnSO4 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "MnO2",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: MnO2 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "Ca(OH)2",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Ca(OH)2 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "Cu(OH)2",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Cu(OH)2 insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "MgO",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: MgO insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "CaO",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaO practically insoluble in ethanol at 25 °C",
    },
    OrganicSolubility {
        solute: "gypsum",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaSO4·2H2O insoluble in ethanol ('i')",
    },
    OrganicSolubility {
        solute: "C",
        solvent: "ethanol",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: graphite insoluble in organic solvents ('i')",
    },
    // bio-091: the leaf-pigment extraction. This is the one row in this
    // table with no handbook number behind it, and the source line says so
    // rather than borrowing the CRC's authority for a figure the CRC does
    // not print. Ethanol is the standard bench solvent for chlorophyll for
    // exactly this reason, and 2 g/100 mL stands for "freely soluble" at the
    // right order of magnitude — no more than that.
    OrganicSolubility {
        solute: "chlorophyll",
        solvent: "ethanol",
        g_per_100ml: 2.0,
        provenance: SolubilityProvenance::EditorialEstimate,
        source: "Editorial judgement (Kerotakis): no general reference tabulates a chlorophyll solubility, because an extract is a mixture of chlorophyll a, chlorophyll b and allomers that degrade in solution. Ethanol is nevertheless the standard solvent for extracting leaf pigment, and 2 g/100 mL is an order-of-magnitude teaching figure standing for 'freely soluble'. The verdict is the claim; the digit is not",
    },
    // ── hexane ──────────────────────────────────────────────────────
    // The measurement the iodine distribution coefficient is derived from
    // (`apparatus::PARTITION_COEFFICIENTS`), so hexane alone and hexane above
    // water saturate alike.
    OrganicSolubility {
        solute: "I2",
        solvent: "hexane",
        g_per_100ml: 0.880,
        provenance: SolubilityProvenance::Measured,
        source: "mole fraction 0.00456 in n-hexane at 25 °C (molar volume 131.6 cm3/mol, 0.0347 mol/L): Hildebrand & Scott, The Solubility of Nonelectrolytes, 3rd ed. (1950), p. 274, Table 1",
    },
    OrganicSolubility {
        solute: "NaCl",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaCl insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "KCl",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: KCl insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "AgCl",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: AgCl insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "AgNO3",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: AgNO3 insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "Pb(NO3)2",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Pb(NO3)2 insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "NaOH",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaOH insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "CaCO3",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaCO3 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "CaCl2",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaCl2 insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "NaOAc",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaOAc insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "MgSO4",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: MgSO4 insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "S",
        solvent: "hexane",
        g_per_100ml: 0.05,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: sulfur slightly soluble in hexane, ~0.05 g/100 mL",
    },
    OrganicSolubility {
        solute: "NaHCO3",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaHCO3 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "Na2CO3",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Na2CO3 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "FeSO4",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: FeSO4 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "CuSO4",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CuSO4 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "ZnSO4",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: ZnSO4 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "MnO2",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: MnO2 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "CaO",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaO insoluble in hydrocarbons ('i')",
    },
    OrganicSolubility {
        solute: "MgO",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: MgO insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "Ca(OH)2",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Ca(OH)2 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "Cu(OH)2",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: Cu(OH)2 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "CuO",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CuO insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "C",
        solvent: "hexane",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: graphite insoluble in organic solvents ('i')",
    },
    // ── propanone (acetone) ─────────────────────────────────────────
    OrganicSolubility {
        solute: "NaCl",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaCl insoluble in acetone ('i')",
    },
    OrganicSolubility {
        solute: "KCl",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: KCl insoluble in acetone ('i')",
    },
    OrganicSolubility {
        solute: "AgNO3",
        solvent: "propanone",
        g_per_100ml: 0.44,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: AgNO3 in acetone ~0.44 g/100 mL (20 °C)",
    },
    OrganicSolubility {
        solute: "CaCl2",
        solvent: "propanone",
        g_per_100ml: 33.3,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaCl2 very soluble in acetone, ~33.3 g/100 mL",
    },
    OrganicSolubility {
        solute: "CaCO3",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaCO3 insoluble in acetone ('i')",
    },
    OrganicSolubility {
        solute: "NaOH",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaOH insoluble in acetone ('i')",
    },
    OrganicSolubility {
        solute: "MgSO4",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: MgSO4 insoluble in acetone ('i')",
    },
    OrganicSolubility {
        solute: "CuSO4",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CuSO4 insoluble in acetone ('i')",
    },
    OrganicSolubility {
        solute: "S",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: sulfur insoluble in acetone ('i')",
    },
    OrganicSolubility {
        solute: "C",
        solvent: "propanone",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: graphite insoluble in organic solvents ('i')",
    },
    // ── ethyl_acetate ───────────────────────────────────────────────
    OrganicSolubility {
        solute: "NaCl",
        solvent: "ethyl_acetate",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaCl insoluble in ethyl acetate ('i')",
    },
    OrganicSolubility {
        solute: "CaCO3",
        solvent: "ethyl_acetate",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CaCO3 insoluble in organic solvents ('i')",
    },
    OrganicSolubility {
        solute: "S",
        solvent: "ethyl_acetate",
        g_per_100ml: 1.8,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: sulfur in ethyl acetate ~1.8 g/100 mL",
    },
    OrganicSolubility {
        solute: "CuSO4",
        solvent: "ethyl_acetate",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: CuSO4 insoluble in ethyl acetate ('i')",
    },
    OrganicSolubility {
        solute: "NaOH",
        solvent: "ethyl_acetate",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: NaOH insoluble in ethyl acetate ('i')",
    },
    OrganicSolubility {
        solute: "C",
        solvent: "ethyl_acetate",
        g_per_100ml: 0.0,
        provenance: SolubilityProvenance::Withdrawn,
        source: "NO SOURCE IS CLAIMED; withdrawn 2026-09-13, see OrganicSolubility. The magnitude: graphite insoluble in organic solvents ('i')",
    },
];

/// Metal–solvent pairs where the computed answer is "no reaction at
/// bench conditions", with the reason a learner can check. KMnO4 is
/// deliberately NOT here and NOT in the solubility table: permanganate
/// in ethanol reacts (the classic oxidation the safety screen warns
/// about) — that entry belongs to the curated-reaction rung, and
/// tabulating it as inert or merely soluble would be a lie.
pub const INERT_IN_SOLVENT: &[(&str, &str, &str)] = &[
    // ── ethanol ─────────────────────────────────────────────────────
    (
        "Zn",
        "ethanol",
        "the activity series needs a proton source or an aqueous couple; \
         dry ethanol at bench temperature offers neither at an observable rate",
    ),
    (
        "Fe",
        "ethanol",
        "no aqueous couple and no acid: iron sits in dry ethanol unchanged",
    ),
    (
        "Cu",
        "ethanol",
        "copper is below hydrogen in the series and dry ethanol offers \
         nothing to oxidise it",
    ),
    (
        "Mg",
        "ethanol",
        "magnesium ethoxide forms only at reflux with a catalyst; at bench \
         temperature the ribbon sits unchanged",
    ),
    (
        "Pb",
        "ethanol",
        "no aqueous couple and no acid: lead sits in dry ethanol unchanged",
    ),
    (
        "Ag",
        "ethanol",
        "silver is noble against everything this solvent can offer",
    ),
    (
        "MnO2",
        "ethanol",
        "manganese dioxide is an insoluble oxide; it sits as a brown-black \
         precipitate in ethanol unchanged",
    ),
    (
        "CuO",
        "ethanol",
        "copper(II) oxide is an insoluble solid oxide at bench temperature; \
         it sits unchanged in cold ethanol, while hot ethanol contact follows \
         the separate explicit solid-contact reduction route",
    ),
    // ── hexane ──────────────────────────────────────────────────────
    (
        "Zn",
        "hexane",
        "hexane is non-polar and aprotic; no redox or acid-base pathway \
         to attack zinc at bench conditions",
    ),
    (
        "Fe",
        "hexane",
        "iron is inert in dry hydrocarbons — no water, no acid, no oxidant",
    ),
    (
        "Cu",
        "hexane",
        "copper is inert in dry hydrocarbons — no oxidant present",
    ),
    (
        "Mg",
        "hexane",
        "magnesium is inert in dry hydrocarbons — no protic or Lewis-acid pathway",
    ),
    (
        "Pb",
        "hexane",
        "lead is inert in dry hydrocarbons at bench temperature",
    ),
    (
        "Ag",
        "hexane",
        "silver is noble and hexane offers nothing to oxidise it",
    ),
    // ── propanone (acetone) ─────────────────────────────────────────
    (
        "Zn",
        "propanone",
        "dry acetone is aprotic; no acid-base or redox pathway attacks \
         zinc at bench temperature",
    ),
    (
        "Fe",
        "propanone",
        "iron sits in dry acetone unchanged — no aqueous couple, no acid",
    ),
    (
        "Cu",
        "propanone",
        "copper is below hydrogen and dry acetone offers nothing to oxidise it",
    ),
    (
        "Mg",
        "propanone",
        "magnesium is inert in dry acetone at bench temperature",
    ),
    (
        "Pb",
        "propanone",
        "lead is inert in dry acetone — no aqueous couple, no acid",
    ),
    (
        "Ag",
        "propanone",
        "silver is noble against everything acetone can offer",
    ),
    // ── ethyl_acetate ───────────────────────────────────────────────
    (
        "Zn",
        "ethyl_acetate",
        "dry ethyl acetate is aprotic; no pathway attacks zinc at bench \
         temperature",
    ),
    (
        "Fe",
        "ethyl_acetate",
        "iron sits in dry ethyl acetate unchanged — no aqueous couple, no acid",
    ),
    (
        "Cu",
        "ethyl_acetate",
        "copper is inert in dry ethyl acetate — no oxidant present",
    ),
    (
        "Mg",
        "ethyl_acetate",
        "magnesium is inert in dry ethyl acetate at bench temperature",
    ),
    (
        "Pb",
        "ethyl_acetate",
        "lead is inert in dry ethyl acetate — no aqueous couple, no acid",
    ),
    (
        "Ag",
        "ethyl_acetate",
        "silver is noble against everything ethyl acetate can offer",
    ),
];
