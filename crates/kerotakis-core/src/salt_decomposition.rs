//! Thermal decomposition of dry oxy-salts that are not nitrates: one row per
//! salt, naming its cited products, onset and reaction enthalpy.
//!
//! The 2026-12-01 sweep (D1, D8 in `docs/reaction-sweep-gaps-20261120.md`)
//! found two faces of one gap. Copper(II) sulfate heated in a crucible went
//! to CuO and SO2 through the Gibbs route with no oxygen reported, so one O
//! atom per formula unit vanished from what the learner was told; potassium
//! chlorate, the classic oxygen preparation, was not a substance at all.
//! [`crate::nitrate_decomposition`] already holds the rule for nitrates by
//! cation class. This module is its sibling for salts whose products are
//! given salt by salt in the reviewed literature: a row states the products
//! with their stoichiometry, and a salt with no row is not decomposed here.
//!
//! Sources (United States Government works in the public domain):
//! K. H. Stern and E. L. Weise, *High Temperature Properties and
//! Decomposition of Inorganic Salts. Part 1. Sulfates*, NSRDS-NBS 7 (1966),
//! <https://nvlpubs.nist.gov/nistpubs/Legacy/NSRDS/nbsnsrds7.pdf> (read
//! 2026-12-01, sha256
//! 4cd69370379dea39e1079bbfffb9ac7d09d159b539d639eeedca80a639b0cd94); and
//! K. H. Stern, *High Temperature Properties and Decomposition of Inorganic
//! Salts, Part 4. Oxy-Salts of the Halogens*, J. Phys. Chem. Ref. Data 3
//! (1974) 481, doi:10.1063/1.3253144, NIST reprint
//! <https://srd.nist.gov/jpcrdreprint/1.3253144.pdf> (read 2026-12-01,
//! sha256 be23e317cf084562747c44178048587eb09d091b9502695b9c2fc099c174acf0).
//!
//! What is claimed: the overall products and stoichiometry of each row,
//! beginning at the cited onset (or the cited catalysed onset where the
//! named catalyst is in the vessel), paid for or released with the cited
//! standard reaction enthalpy. What is NOT claimed: rates (the decomposition
//! runs as far as the heat allows, at once), intermediates (copper
//! oxysulfate CuO·CuSO4; potassium perchlorate from chlorate
//! disproportionation), and the SO3 = SO2 + 1/2 O2 equilibrium as a function of
//! temperature. How far a salt goes on the heat at hand is [`crate::roasting`]'s.
//!
//! Every row, here and in the nitrate table, is held to atom balance by
//! [`balanced`]: by a test over the tables, and again at run time before
//! any amount moves.

use crate::ops::Event;
use crate::roasting::{self, Roast};
use crate::species::{self, Phase};
use crate::units::Moles;
use crate::vessel::Vessel;
use crate::SpeciesId;

const TRACE: f64 = 1e-12;

/// Where a row's onset comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Onset {
    /// A temperature cited in the row's `source`, K.
    Cited(f64),
    /// The registry's reviewed `decomposition_k` for the salt.
    Registry,
    /// The temperature where ΔrG = 0 at one bar of gas, from the row's own
    /// heat and this reaction entropy, J/(mol K), but at least `floor_k`,
    /// where the solid reacts within a lesson.
    Equilibrium { entropy_j: f64, floor_k: f64 },
}

/// A substance that lowers the onset when it shares the charge.
#[derive(Clone, Copy, Debug)]
pub struct Catalyst {
    /// Registry key of the catalyst; it is not consumed.
    pub key: &'static str,
    /// The cited onset with the catalyst present, K.
    pub onset_k: f64,
}

/// One salt: what it becomes, from where, at what price.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub salt: &'static str,
    /// Condensed residues, `(registry key, moles per mole of salt)`.
    pub residues: &'static [(&'static str, f64)],
    /// Gases, `(registry key, moles per mole of salt)`.
    pub gases: &'static [(&'static str, f64)],
    pub onset: Onset,
    pub catalyst: Option<Catalyst>,
    /// Standard reaction enthalpy at 298.15 K per mole of salt, J
    /// (positive: endothermic, heat taken from the vessel; negative:
    /// exothermic, heat released into it).
    pub heat_j_per_mol: f64,
    pub source: &'static str,
}

pub const ROWS: &[Row] = &[
    Row {
        salt: "CuSO4",
        residues: &[("CuO", 1.0)],
        gases: &[("SO2", 1.0), ("O2", 0.5)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 317_860.0,
        source: "Stern & Weise, NSRDS-NBS 7 (1966), Copper, p. 12-13: 'Decomposition of CuSO4', reaction (2) CuSO4(c) = CuO(c) + SO2(g) + 1/2 O2(g), ΔH°298.15 = 317.86 kJ (75.97 kcal); the equilibrium pressures of their table C put SO2 and O2 above SO3 at every temperature from 900 K, so the overall gases are SO2 + 1/2 O2 (reaction (1), CuO + SO3, ΔH° 219.45 kJ, is the minor channel and is not booked separately). Onset: the registry's reviewed decomposition point for CuSO4 (873 K, doi:10.1016/0040-6031(75)80038-4); Stern & Weise report kinetic studies between 1053 and 1133 K and equilibrium decomposition pressures measured from 948 K",
    },
    Row {
        salt: "KClO3",
        residues: &[("KCl", 1.0)],
        gases: &[("O2", 1.5)],
        onset: Onset::Cited(753.15),
        catalyst: Some(Catalyst {
            key: "MnO2",
            onset_k: 623.15,
        }),
        heat_j_per_mol: -45_410.0,
        source: "Overall products: Stern, J. Phys. Chem. Ref. Data 3 (1974) 481, p. 482 'Chlorates': ClO3- = Cl- + 3/2 O2 (with the disproportionation 4 ClO3- = 3 ClO4- + Cl- alongside, whose perchlorate at higher temperature again gives the chloride and oxygen), and p. 495-496 (KClO3, KClO4): 'since KCl and O2 are formed irreversibly'. Enthalpy from Stern's Table 2.80 formation enthalpies, KClO3 -391.27 and KCl -436.68 kJ/mol (ref. 11b, NBS TN 270), so KClO3 = KCl + 3/2 O2 is -45.41 kJ (exothermic). Onsets: M. A. Martins, L. Fernandes, S. C. Mojumdar, 'Catalysed thermal decomposition of KClO3 and carbon gasification', J. Therm. Anal. Calorim. 119 (2015) 831-835, doi:10.1007/s10973-014-3907-z (abstract): MnO2 lowers the decomposition temperature of KClO3 from 480 to 350 °C; HSDB (PubChem CID 6426889) 'decomposes on heating above 400 °C' agrees with the uncatalysed figure being above 400 °C",
    },
    // Dry powder only. The aqueous route owns a suspended precipitate.
    Row {
        salt: "Cu(OH)2",
        residues: &[("CuO", 1.0)],
        gases: &[("water", 1.0)],
        onset: Onset::Cited(430.15),
        catalyst: None,
        heat_j_per_mol: 47_697.6,
        source: "Endoh, Doi and Kato (1973), doi:10.1246/nikkashi.1973.2283, process (a) at 1 atm: Cu(OH)2 to CuO and water at 157 °C, 11.4 kcal/mol (4184 J/kcal). The reported transition is used as a single threshold. No rate or particle size dependence is inferred.",
    },
    // Corpus n31 (2026-12-04): basic copper carbonate did nothing in a
    // crucible because it had no row. Same claim shape as the rows above.
    Row {
        salt: "Cu2(OH)2CO3",
        residues: &[("CuO", 2.0)],
        gases: &[("CO2", 1.0), ("water", 1.0)],
        onset: Onset::Cited(563.15),
        catalyst: None,
        heat_j_per_mol: 101_473.0,
        source: "Products: malachite and azurite 'both decompose forming H2O, CO2, and CuO' (A. M. Brown, K. J. D. Mackenzie, G. J. Gainsford, Thermochim. Acta 1984, as quoted by the Wikipedia 'Basic copper carbonate' article, read 2026-12-04). Onset 290 C (563 K, 'decomposes'), the same article's infobox (secondary-quoted, no primary opened). Enthalpy from the NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2): Cu2(OH)2CO3 malachite -1051.4, CuO -157.3, CO2(g) -393.509, H2O(g) -241.818 kJ/mol, so Cu2(OH)2CO3 = 2 CuO + CO2 + H2O(g) is +101.473 kJ (endothermic)",
    },
    // Sweep-D (2026-12-02): an oxide, not an oxy-salt, but the same claim
    // shape — cited products, cited onset, cited enthalpy — so it is a row
    // here rather than a new mechanism.
    Row {
        salt: "Ag2O",
        residues: &[("Ag", 2.0)],
        gases: &[("O2", 0.5)],
        onset: Onset::Cited(623.15),
        catalyst: None,
        heat_j_per_mol: 31_050.0,
        source: "Products and onset: P. J. Herley and E. G. Prout, 'The Thermal Decomposition of Silver Oxide', J. Am. Chem. Soc. 82 (1960) 1540-1543, doi:10.1021/ja01492a006, as quoted by the Wikipedia 'Silver oxide' infobox (read 2026-12-02: 'decomposes from >= 350 C'): 2 Ag2O = 4 Ag + O2. Enthalpy: the reverse of the standard formation enthalpy of Ag2O(cr), -31.05 kJ/mol, Wagman et al., NBS tables, J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2, PDF page 168 (Ag and O2 are elements in their standard states), so Ag2O = 2 Ag + 1/2 O2 is +31.05 kJ (endothermic)",
    },
    // Salts and hydroxides that lose one gas-forming part and leave the oxide
    // or the simpler salt. FeCO3 is written without air.
    Row {
        salt: "KHCO3",
        residues: &[("K2CO3", 0.5)],
        gases: &[("water", 0.5), ("CO2", 0.5)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 70_027.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: KHCO3 -963.2, K2CO3 -1151.02, H2O(g) -241.818, CO2(g) -393.509. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "NH4HCO3",
        residues: &[],
        gases: &[("NH3", 1.0), ("water", 1.0), ("CO2", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 167_963.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: NH4HCO3 -849.4, NH3(g) -46.11, H2O(g) -241.818, CO2(g) -393.509. Onset: the registry's reviewed decomposition point.",
    },
    // Hartshorn. Water dissolves it first; what then leaves is the solution's
    // to say.
    Row {
        salt: "(NH4)2CO3",
        residues: &[],
        gases: &[("NH3", 2.0), ("water", 1.0), ("CO2", 1.0)],
        onset: Onset::Cited(333.15),
        catalyst: None,
        heat_j_per_mol: 214_600.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: NH4+(aq) -132.51, CO3-2(aq) -677.14, NH3(g) -46.11, H2O(g) -241.818, CO2(g) -393.509. The tables have no value for the solid, and this bench charges nothing for dissolving it, so its ions stand for it and the heat of solution is left out of both. Onset: 60 C, the temperature by which hartshorn is commonly said to be gone, a classroom figure and no measured point.",
    },
    Row {
        salt: "Na2C2O4",
        residues: &[("Na2CO3", 1.0)],
        gases: &[("CO", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 76_795.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Na2C2O4 -1318, Na2CO3 -1130.68, CO(g) -110.525. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "CaC2O4",
        residues: &[("CaCO3", 1.0)],
        gases: &[("CO", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 43_155.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: CaC2O4 -1360.6, CaCO3 -1206.92, CO(g) -110.525. Onset: the mean of seven laboratories in a round robin of the National Institute of Standards and Technology (2022), 728 K in nitrogen at 10 K/min; in air the carbon monoxide can burn.",
    },
    Row {
        salt: "K2C2O4",
        residues: &[("K2CO3", 1.0)],
        gases: &[("CO", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 85_255.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: K2C2O4 -1346.8, K2CO3 -1151.02, CO(g) -110.525. Onset: the registry's decomposition point; the salt changes its crystal form on the way, and that heat is not shown.",
    },
    Row {
        salt: "MnC2O4",
        residues: &[("MnO", 1.0)],
        gases: &[("CO", 1.0), ("CO2", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 139_546.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: MnC2O4 -1028.8, MnO -385.22, CO(g) -110.525, CO2(g) -393.509. Onset: the registry's decomposition point. In air the oxide takes up oxygen afterwards.",
    },
    Row {
        salt: "Al2(SO4)3",
        residues: &[("Al2O3", 1.0)],
        gases: &[("SO2", 3.0), ("O2", 1.5)],
        onset: Onset::Equilibrium { entropy_j: 864.0, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 874_650.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Al2(SO4)3 -3440.84, Al2O3 -1675.7, SO2(g) -296.83. Onset: where the gas reaches one bar, from the same tables' entropies.",
    },
    Row {
        salt: "KAl(SO4)2",
        residues: &[("K2SO4", 0.5), ("Al2O3", 0.5)],
        gases: &[("SO2", 1.5), ("O2", 0.75)],
        onset: Onset::Equilibrium { entropy_j: 434.8, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 468_210.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: KAl(SO4)2 -2470.2, K2SO4 -1437.79, Al2O3 -1675.7, SO2(g) -296.83. Onset: where the gas reaches one bar, from the same tables' entropies; potassium sulfate keeps its own sulfur.",
    },
    Row {
        salt: "NH4Al(SO4)2",
        residues: &[("Al2O3", 0.5)],
        gases: &[("NH3", 1.0), ("water", 0.5), ("SO2", 2.0), ("O2", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 797.6, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 753_671.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: NH4Al(SO4)2 -2352.2, Al2O3 -1675.7, NH3(g) -46.11, H2O(g) -241.818, SO2(g) -296.83. Onset: where the gases reach one bar, from the same tables' entropies. In truth ammonia and sulfuric acid leave before the rest; this is the sum of the steps.",
    },
    Row {
        salt: "KClO4",
        residues: &[("KCl", 1.0)],
        gases: &[("O2", 2.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: -3_997.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: KClO4 -432.75, KCl -436.747. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "MgSO4",
        residues: &[("MgO", 1.0)],
        gases: &[("SO2", 1.0), ("O2", 0.5)],
        onset: Onset::Equilibrium { entropy_j: 286.1, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 386_370.0,
        source: "Stern & Weise, NSRDS-NBS 7 (1966), Magnesium, p. 20: 'MgSO4 begins to decompose below the melting point, directly to MgO without an oxysulfate intermediate'; it melts at 1400 K, and its gases were measured from 1144 to 1463 K. NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: MgSO4 -1284.9, MgO -601.70, SO2(g) -296.83. Onset: where the gas reaches one bar, from the same tables' entropies.",
    },
    // The last step of the dichromate volcano's chemistry, by itself: dark
    // red crystals leave a green powder.
    Row {
        salt: "CrO3",
        residues: &[("Cr2O3", 0.5)],
        gases: &[("O2", 0.75)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 19_650.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: CrO3 -589.5, Cr2O3 -1139.7. Onset: the registry's reviewed decomposition point. Oxides between the two (Cr3O8, Cr2O5, CrO2) form on the way and are not shown; the crystals melt at 197 C, and no heat of melting is sourced here.",
    },
    Row {
        salt: "ZnSO4",
        residues: &[("ZnO", 1.0)],
        gases: &[("SO2", 1.0), ("O2", 0.5)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 337_690.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: ZnSO4 -982.8, ZnO -348.28, SO2(g) -296.83. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "NiSO4",
        residues: &[("NiO", 1.0)],
        gases: &[("SO2", 1.0), ("O2", 0.5)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 336_380.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: NiSO4 -872.91, NiO -239.7, SO2(g) -296.83. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "CoSO4",
        residues: &[("CoO", 1.0)],
        gases: &[("SO2", 1.0), ("O2", 0.5)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 353_530.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: CoSO4 -888.3, CoO -237.94, SO2(g) -296.83. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "Pb(OH)2",
        residues: &[("PbO", 1.0)],
        gases: &[("water", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 55_092.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Pb(OH)2 -515.9, PbO -218.99, H2O(g) -241.818. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "PbCO3",
        residues: &[("PbO", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 86_601.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: PbCO3 -699.1, PbO -218.99, CO2(g) -393.509. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "BaCO3",
        residues: &[("BaO", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 172.1, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 269_291.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: BaCO3 -1216.3, BaO -553.5, CO2(g) -393.509. Onset: where the gas reaches one bar, from the same tables' entropies.",
    },
    Row {
        salt: "CaMg(CO3)2",
        residues: &[("CaCO3", 1.0), ("MgO", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 178.4, floor_k: 973.15 },
        catalyst: None,
        heat_j_per_mol: 124_171.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: CaCO3·MgCO3 (dolomite) -2326.3, CaCO3 -1206.92, MgO -601.70, CO2(g) -393.509. The calcite left gives its own carbon dioxide at a higher temperature. Onset: where the gas reaches one bar, from the same tables' entropies, but not below about 700 °C, where crushed dolomite is seen to begin (Estimate).",
    },
    Row {
        salt: "MnCO3",
        residues: &[("MnO", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 187.7, floor_k: 573.15 },
        catalyst: None,
        heat_j_per_mol: 115_371.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: MnCO3 -894.1, MnO -385.22, CO2(g) -393.509. Onset: where the gas reaches one bar, from the same tables' entropies, but not below the usual temperature for this kind of solid (Estimate).",
    },
    Row {
        salt: "CoCO3",
        residues: &[("CoO", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Cited(573.15),
        catalyst: None,
        heat_j_per_mol: 81_551.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: CoCO3 -713, CoO -237.94, CO2(g) -393.509. Onset: the usual temperature for this kind of solid (Estimate); the tables give no entropy for it.",
    },
    Row {
        salt: "FeCO3",
        residues: &[("Fe3O4", 1.0 / 3.0)],
        gases: &[("CO2", 2.0 / 3.0), ("CO", 1.0 / 3.0)],
        onset: Onset::Equilibrium { entropy_j: 164.3, floor_k: 573.15 },
        catalyst: None,
        heat_j_per_mol: 68_589.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: FeCO3 -740.57, Fe3O4 -1118.4, CO2(g) -393.509, CO(g) -110.525. Onset: where the gas reaches one bar, from the same tables' entropies, but not below the usual temperature for this kind of solid (Estimate).",
    },
    Row {
        salt: "Ag2CO3",
        residues: &[("Ag2O", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 167.6, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 81_241.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Ag2CO3 -505.8, Ag2O -31.05, CO2(g) -393.509. Onset: where the gas reaches one bar, from the same tables' entropies.",
    },
    Row {
        salt: "Zn(OH)2",
        residues: &[("ZnO", 1.0)],
        gases: &[("water", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 151.3, floor_k: 398.15 },
        catalyst: None,
        heat_j_per_mol: 51_812.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Zn(OH)2 -641.91, ZnO -348.28, H2O(g) -241.818. Onset: where the gas reaches one bar, from the same tables' entropies, but not below the usual temperature for this kind of solid (Estimate).",
    },
    Row {
        salt: "Co(OH)2",
        residues: &[("CoO", 1.0)],
        gases: &[("water", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 162.8, floor_k: 398.15 },
        catalyst: None,
        heat_j_per_mol: 59_942.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Co(OH)2 -539.7, CoO -237.94, H2O(g) -241.818. Onset: where the gas reaches one bar, from the same tables' entropies, but not below the usual temperature for this kind of solid (Estimate).",
    },
    Row {
        salt: "Ni(OH)2",
        residues: &[("NiO", 1.0)],
        gases: &[("water", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 138.8, floor_k: 398.15 },
        catalyst: None,
        heat_j_per_mol: 48_182.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Ni(OH)2 -529.7, NiO -239.7, H2O(g) -241.818. Onset: where the gas reaches one bar, from the same tables' entropies, but not below the usual temperature for this kind of solid (Estimate).",
    },
    // What the nitrates of sodium and potassium leave first.
    Row {
        salt: "KNO2",
        residues: &[("K2O", 0.5)],
        gases: &[("N2", 0.5), ("O2", 0.75)],
        onset: Onset::Cited(1073.15),
        catalyst: None,
        heat_j_per_mol: 189_070.0,
        source: "K. H. Stern, J. Phys. Chem. Ref. Data 1 (1972) 747, p. 763: 'Above 800 C the reaction 2 KNO2 = K2O + N2 + 3/2 O2 goes to completion'; from 650 to 750 C nitrite and nitrate stand side by side, which is not shown. Enthalpy from the NBS tables (Wagman et al. 1982), formation enthalpies in kJ/mol: KNO2 -369.82, K2O -361.5.",
    },
    Row {
        salt: "NaNO2",
        residues: &[("Na2O", 0.5)],
        gases: &[("N2", 0.5), ("O2", 0.75)],
        onset: Onset::Cited(1023.15),
        catalyst: None,
        heat_j_per_mol: 151_540.0,
        source: "K. H. Stern, J. Phys. Chem. Ref. Data 1 (1972) 747, pp. 767-768: from 600 to 750 C nitrite and nitrate stand side by side, which is not shown; the nitrite goes to Na2O, N2 and O2 (reaction 6). It is taken to go where that range ends. Enthalpy from the NBS tables (Wagman et al. 1982), formation enthalpies in kJ/mol: NaNO2 -358.65, Na2O -414.22.",
    },
    // Melts in its own water before; `acid_nitrates` holds the melt.
    Row {
        salt: "Cu(NO3)2·3H2O",
        residues: &[("Cu2(OH)3NO3", 0.5)],
        gases: &[("HNO3", 1.5), ("water", 1.5)],
        onset: Onset::Cited(443.15),
        catalyst: None,
        heat_j_per_mol: 221_600.0,
        source: "Smithsonian Physical Tables, 7th ed. (1920), melting and boiling points of inorganic compounds: melts at 114.5 C, at 170 C 'decomposes'. The basic nitrate as product: Y. Nishiwaki and M. Kumasaki, Sci. Tech. Energetic Materials 81 (2020) 76, p. 78. Some of the acid leaves as NO2, which is not shown. Enthalpy from formation enthalpies in kJ/mol: the crystal -1217.1, HNO3(g) -135.06, H2O(g) -241.818 (NBS tables, Wagman et al. 1982), the basic nitrate -860.4, from its ions there and the -72.59 for dissolving it in acid that wateq4f.dat and minteq.v4.dat carry.",
    },
    Row {
        salt: "Cu2(OH)3NO3",
        residues: &[("CuO", 2.0)],
        gases: &[("NO2", 1.0), ("O2", 0.25), ("water", 1.5)],
        onset: Onset::Cited(488.15),
        catalyst: None,
        heat_j_per_mol: 216_200.0,
        source: "Y. Nishiwaki and M. Kumasaki, 'Degradation mechanism of BCN in GN/BCN/water system', Sci. Tech. Energetic Materials 81 (2020) 76, https://www.jes.or.jp/mag_eng/stem/Vol.81/documents/Vol.81,No.3,p.76-81.pdf: equation 3, and table 2: warmed by 5 K a minute in nitrogen it loses weight from 215 C, fastest at 228. Enthalpy from formation enthalpies in kJ/mol: the basic nitrate -860.4 (see the row above), CuO -157.3, NO2 33.18, H2O(g) -241.818 (NBS tables).",
    },
    // Melts in its own water before; `acid_nitrates` holds the melt.
    Row {
        salt: "Fe(NO3)3·9H2O",
        residues: &[("Fe2O3", 0.5)],
        gases: &[("HNO3", 3.0), ("water", 7.5)],
        onset: Onset::Cited(423.15),
        catalyst: None,
        heat_j_per_mol: 654_385.0,
        source: "E. M. Vander Wall, 'Thermal decomposition of hydrated iron, chromium, and nickel nitrates and their mixtures', IDO-14597 (Phillips Petroleum for the US Atomic Energy Commission, 1962), https://www.osti.gov/servlets/purl/4741955, figure 1: warmed by 1.1 K a minute it loses weight fastest between 125 and 165 C, and 80.2 per cent in all (Fe2O3 is 80.2). The acid is taken from aluminium nitrate, where it was measured. Enthalpy from the NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: the crystal -3285.3, Fe2O3 -824.2, HNO3(g) -135.06, H2O(g) -241.818.",
    },
    // Melts in its own water before; `acid_nitrates` holds the melt.
    Row {
        salt: "Al(NO3)3·9H2O",
        residues: &[("Al2O3", 0.5)],
        gases: &[("HNO3", 3.0), ("water", 7.5)],
        onset: Onset::Cited(423.15),
        catalyst: None,
        heat_j_per_mol: 700_395.0,
        source: "E. M. Vander Wall, 'Thermal decomposition of hydrated iron, chromium, and nickel nitrates and their mixtures', IDO-14597 (Phillips Petroleum for the US Atomic Energy Commission, 1962), https://www.osti.gov/servlets/purl/4741955, figure 3: warmed by 1.0 K a minute it loses weight fastest between 130 and 170 C, and 86.1 per cent in all (Al2O3 is 86.4). Gases: A. Adams and P. A. Romans, Bureau of Mines RI 9146 (1987), 84.2 per cent of the nitrogen as HNO3, the rest as NO2, NO and N2O. Enthalpy from the NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: the crystal -3757.06, Al2O3 -1675.7, HNO3(g) -135.06, H2O(g) -241.818.",
    },
    // Melts in its own water before; `acid_nitrates` holds the melt.
    Row {
        salt: "Cr(NO3)3·9H2O",
        residues: &[("Cr2O3", 0.5)],
        gases: &[("HNO3", 3.0), ("water", 7.5)],
        onset: Onset::Cited(423.15),
        catalyst: None,
        heat_j_per_mol: 726_900.0,
        source: "E. M. Vander Wall, 'Thermal decomposition of hydrated iron, chromium, and nickel nitrates and their mixtures', IDO-14597 (Phillips Petroleum for the US Atomic Energy Commission, 1962), https://www.osti.gov/servlets/purl/4741955, figure 2: warmed by 1.0 K a minute it loses weight fastest between 120 and 170 C, and 81.2 per cent in all (Cr2O3 is 81.0). A mixed oxide, CrO2.2, that lasts from 270 to 390 C is not shown. Gases as for aluminium nitrate, where they were measured. Enthalpy (Estimate): the tables have none for the crystal. From the ion, (Cr(H2O)6)+3 -1999.1, with nitrate -205.0 and water -285.83, less 44 kJ/mol for dissolving it, halfway between the nitrates of iron (49.3) and aluminium (38.6); then Cr2O3 -1139.7, HNO3(g) -135.06, H2O(g) -241.818.",
    },
    Row {
        salt: "Al(OH)3",
        residues: &[("Al2O3", 0.5)],
        gases: &[("water", 1.5)],
        onset: Onset::Cited(398.15),
        catalyst: None,
        heat_j_per_mol: 75_423.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Al(OH)3 -1276, Al2O3 -1675.7, H2O(g) -241.818. Onset: the usual temperature for this kind of solid (Estimate); the tables give no entropy for it.",
    },
    Row {
        salt: "Cr(OH)3",
        residues: &[("Cr2O3", 0.5)],
        gases: &[("water", 1.5)],
        onset: Onset::Cited(398.15),
        catalyst: None,
        heat_j_per_mol: 131_423.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Cr(OH)3 -1064, Cr2O3 -1139.7, H2O(g) -241.818. Onset: the usual temperature for this kind of solid (Estimate); the tables give no entropy for it.",
    },
    Row {
        salt: "Na2S2O5",
        residues: &[("Na2SO3", 1.0)],
        gases: &[("SO2", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 80_570.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Na2S2O5 -1478.2, Na2SO3 -1100.8, SO2(g) -296.83. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "NH4Br",
        residues: &[],
        gases: &[("NH3", 1.0), ("HBr", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 188_320.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: NH4Br -270.83, NH3(g) -46.11, HBr(g) -36.4. Onset: the registry's reviewed decomposition point.",
    },
    Row {
        salt: "(NH4)2HPO4",
        residues: &[("NH4H2PO4", 1.0)],
        gases: &[("NH3", 1.0)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: 75_730.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: (NH4)2HPO4 -1566.91, NH4H2PO4 -1445.07, NH3(g) -46.11. Onset: the registry's reviewed decomposition point.",
    },
    // Hydrogen sulfates give up water and persulfates oxygen; both leave the
    // pyrosulfate, which gives up sulfur trioxide when much hotter. Water takes
    // the pyrosulfate back to the hydrogen sulfate (`oxide_hydration`).
    Row {
        salt: "KHSO4",
        residues: &[("K2S2O7", 0.5)],
        gases: &[("water", 0.5)],
        onset: Onset::Equilibrium { entropy_j: 83.9, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 46_391.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: KHSO4 -1160.6, K2S2O7 -1986.6, H2O(g) -241.818. Onset: where the gas reaches one bar, from the same tables' entropies.",
    },
    Row {
        salt: "NaHSO4",
        residues: &[("Na2S2O7", 0.5)],
        gases: &[("water", 0.5)],
        onset: Onset::Equilibrium { entropy_j: 82.5, floor_k: 553.15 },
        catalyst: None,
        heat_j_per_mol: 42_041.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: NaHSO4 -1125.5, Na2S2O7 -1925.1, H2O(g) -241.818. Onset: where the gas reaches one bar, from the same tables' entropies, but not below 280 °C, where it is made in practice (W. A. Noyes, A Textbook of Chemistry, 1913, p. 186, as quoted by Wikipedia, 'Sodium pyrosulfate', read 2026-12-25).",
    },
    Row {
        salt: "K2S2O8",
        residues: &[("K2S2O7", 1.0)],
        gases: &[("O2", 0.5)],
        onset: Onset::Registry,
        catalyst: None,
        heat_j_per_mol: -70_500.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: K2S2O8 -1916.1, K2S2O7 -1986.6. Onset: the registry's decomposition point.",
    },
    Row {
        salt: "K2S2O7",
        residues: &[("K2SO4", 1.0)],
        gases: &[("SO3", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 177.1, floor_k: 873.15 },
        catalyst: None,
        heat_j_per_mol: 153_090.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: K2S2O7 -1986.6, K2SO4 -1437.79, SO3(g) -395.72. Onset: where the gas reaches one bar, from the same tables' entropies, but not below 600 °C (Hinds, Inorganic Chemistry, 1908, as quoted by Wikipedia, 'Potassium pyrosulfate', read 2026-12-25).",
    },
    Row {
        salt: "Na2S2O7",
        residues: &[("Na2SO4", 1.0)],
        gases: &[("SO3", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 204.2, floor_k: 733.15 },
        catalyst: None,
        heat_j_per_mol: 142_300.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: Na2S2O7 -1925.1, Na2SO4 -1387.08, SO3(g) -395.72. Onset: where the gas reaches one bar, from the same tables' entropies, but not below 460 °C (Wikipedia, 'Sodium pyrosulfate', read 2026-12-25).",
    },
    Row {
        salt: "SrCO3",
        residues: &[("SrO", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Equilibrium { entropy_j: 171.0, floor_k: 298.15 },
        catalyst: None,
        heat_j_per_mol: 234_591.0,
        source: "NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2), formation enthalpies in kJ/mol: SrCO3 -1220.1, SrO -592.0, CO2(g) -393.509. Onset: where the gas reaches one bar, from the same tables' entropies.",
    },
    Row {
        salt: "NiCO3",
        residues: &[("NiO", 1.0)],
        gases: &[("CO2", 1.0)],
        onset: Onset::Cited(573.15),
        catalyst: None,
        heat_j_per_mol: 56_341.0,
        source: "The solid this bench holds is the precipitated one of the databases (log K -6.87): minteq.v4 gives -41.589 kJ/mol for its dissolution, and with Ni2+ -54.0 and CO3-2 -677.14 of the NBS tables (Wagman et al., J. Phys. Chem. Ref. Data 11 (1982) Suppl. 2) that is a formation enthalpy of -689.55 kJ/mol; NiO -239.7, CO2(g) -393.509. The entropy that goes with it and the tables' Gibbs energies, 167 J/(mol K), is a carbonate's. Crystalline gaspeite is another solid (-713.4 kJ/mol). Onset: the usual temperature for this kind of solid (Estimate).",
    },
];

/// Element counts of a registry key's formula, or `None`.
fn counts(key: &str) -> Option<std::collections::BTreeMap<String, f64>> {
    let data = species::lookup_key(key)?;
    let f = crate::stoich::parse_formula(data.formula).ok()?;
    Some(f.counts)
}

/// Whether `lhs` and `rhs` (each `(formula, moles)`) carry the same atoms,
/// element by element, to 1e-12 mol. Formulas are parsed as written, so
/// this can hold a row whose species are not (yet) registry keys.
pub fn balanced(lhs: &[(&str, f64)], rhs: &[(&str, f64)]) -> bool {
    let tally = |side: &[(&str, f64)]| {
        let mut out: std::collections::BTreeMap<String, f64> = Default::default();
        for (formula, n) in side {
            let Ok(f) = crate::stoich::parse_formula(formula) else {
                return None;
            };
            for (el, c) in f.counts {
                *out.entry(el).or_insert(0.0) += c * n;
            }
        }
        out.retain(|_, n| n.abs() > 1e-12);
        Some(out)
    };
    let (Some(l), Some(r)) = (tally(lhs), tally(rhs)) else {
        return false;
    };
    l.len() == r.len()
        && l.iter()
            .all(|(el, n)| (r.get(el).copied().unwrap_or(0.0) - n).abs() < 1e-12)
}

fn formula_of(key: &str) -> Option<&'static str> {
    species::lookup_key(key).map(|d| d.formula)
}

/// Whether a row's equation balances, read through the registry formulas.
pub fn row_balances(row: &Row) -> bool {
    let Some(salt) = formula_of(row.salt) else {
        return false;
    };
    let mut rhs: Vec<(&str, f64)> = Vec::new();
    for (key, n) in row.residues.iter().chain(row.gases) {
        let Some(f) = formula_of(key) else {
            return false;
        };
        rhs.push((f, *n));
    }
    counts(row.salt).is_some() && balanced(&[(salt, 1.0)], &rhs)
}

/// The onset that applies in this vessel: the catalysed one when its
/// catalyst is present in any condensed phase.
pub fn onset_k(row: &Row, vessel: &Vessel) -> Option<f64> {
    if let Some(c) = row.catalyst {
        let id = SpeciesId::new(c.key);
        let id = id.canonical();
        if vessel
            .contents
            .iter()
            .any(|p| &p.species == id.as_ref() && p.phase != Phase::Gas && p.moles.0 > TRACE)
        {
            return Some(c.onset_k);
        }
    }
    match row.onset {
        Onset::Cited(k) => Some(k),
        Onset::Equilibrium { entropy_j, floor_k } => {
            Some((row.heat_j_per_mol / entropy_j).max(floor_k))
        }
        Onset::Registry => {
            species::lookup_key(row.salt)?
                .transitions
                .as_ref()?
                .decomposition_k
        }
    }
}

/// The written equation, with the smallest whole-number coefficients.
pub fn equation(row: &Row) -> String {
    let all: Vec<f64> = std::iter::once(1.0)
        .chain(row.residues.iter().chain(row.gases).map(|(_, n)| *n))
        .collect();
    let k = (1..=8)
        .map(f64::from)
        .find(|k| all.iter().all(|t| ((t * k) - (t * k).round()).abs() < 1e-9))
        .unwrap_or(1.0);
    let term = |c: f64, key: &str, gas: bool| -> String {
        let n = (c * k).round();
        let lead = if n == 1.0 {
            String::new()
        } else {
            format!("{n} ")
        };
        format!(
            "{lead}{}{}",
            crate::ionic::subscript(
                species::lookup_key(key).map_or(key, |data| data.formula.trim_end_matches("(aq)"))
            ),
            if gas { "↑" } else { "" }
        )
    };
    let rhs: Vec<String> = row
        .residues
        .iter()
        .map(|(key, n)| term(*n, key, false))
        .chain(row.gases.iter().map(|(key, n)| term(*n, key, true)))
        .collect();
    format!("{} →Δ {}", term(1.0, row.salt, false), rhs.join(" + "))
}

/// Whether the vessel holds liquid water: then the salt is in solution and
/// the aqueous engine owns it.
fn wet(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > TRACE)
}

/// Undissolved salt: the solid, or its own melt.
fn dry_moles(vessel: &Vessel, key: &str) -> f64 {
    let id = SpeciesId::new(key);
    let id = id.canonical();
    vessel
        .contents
        .iter()
        .filter(|p| &p.species == id.as_ref() && matches!(p.phase, Phase::Solid | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

/// The salts that are hot enough and present.
fn candidates(vessel: &Vessel, beside_fuel: bool) -> Vec<(&'static Row, f64, f64)> {
    // Beside a fuel the salt is an oxidiser in a combustion, which the
    // Gibbs route owns; this table is the salt heated on its own. The one
    // exception is [`release_beside_curated_fuel`], called by the curated
    // combustion route for fuels the Gibbs route cannot name.
    if wet(vessel) || (!beside_fuel && crate::combustion::holds_fuel(vessel)) {
        return Vec::new();
    }
    ROWS.iter()
        .filter_map(|row| {
            let moles = dry_moles(vessel, row.salt);
            if moles <= TRACE || crate::acid_nitrates::melts_first(vessel, row.salt) {
                return None;
            }
            let onset = onset_k(row, vessel)?;
            (vessel.temperature.0 >= onset).then_some((row, moles, onset))
        })
        .collect()
}

fn roast(row: &'static Row, onset_k: f64) -> Roast<'static> {
    Roast {
        salt: row.salt,
        beside: &[],
        residues: row.residues,
        gases: row.gases,
        onset_k,
        heat_j_per_mol: row.heat_j_per_mol,
    }
}

/// The row of this salt.
pub(crate) fn row_for(salt: &str) -> Option<&'static Row> {
    ROWS.iter().find(|row| row.salt == salt)
}

/// Whether any salt would decompose on this solve.
pub fn fires(vessel: &Vessel) -> bool {
    candidates(vessel, false).iter().any(|(row, moles, onset)| {
        row_balances(row) && roasting::outcome(vessel, &roast(row, *onset), *moles).moles > TRACE
    })
}

fn gas(vessel: &mut Vessel, events: &mut Vec<Event>, key: &str, moles: f64) {
    if moles <= TRACE {
        return;
    }
    let species = SpeciesId::new(key);
    let n = Moles(moles);
    if vessel.retain_gas(species.clone(), n) {
        events.push(Event::GasContained {
            vessel: vessel.id,
            species,
            moles: n,
        });
    } else {
        events.push(Event::GasEvolved {
            vessel: vessel.id,
            species,
            moles: n,
        });
    }
}

/// Decompose every hot dry salt with a row, as far as the heat above its
/// onset pays for (endothermic) or completely (exothermic). Returns whether
/// anything happened.
pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    apply_with(vessel, events, false)
}

/// The same decomposition, beside a fuel: for the curated combustion route
/// ([`crate::combustion::CombustionEquilibrator`]), which burns the fuels
/// NASA CEA has no record for (sugar, paraffin, paper). Potassium chlorate
/// and sugar is the classic case: the Gibbs route cannot take the charge
/// (no sucrose record, and no chlorate record either), so the curated route
/// burns the sugar, and this releases the salt's oxygen FIRST, from its
/// cited onset, so that a closed vessel's flame burns in it rather than
/// starving beside an untouched oxidiser. In an open vessel the oxygen
/// leaves with the exhaust exactly as the room's would. Same rows, same
/// onsets, same atom-balance check, same cited enthalpy.
pub fn release_beside_curated_fuel(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    apply_with(vessel, events, true)
}

fn apply_with(vessel: &mut Vessel, events: &mut Vec<Event>, beside_fuel: bool) -> bool {
    let mut progressed = false;
    for (row, moles, onset) in candidates(vessel, beside_fuel) {
        // The atom-balance assertion: a row that does not balance through
        // the registry formulas moves nothing. `every_row_balances` keeps
        // this unreachable; the check is here so an edit to a formula can
        // never turn into matter appearing or vanishing on the bench.
        let balanced = row_balances(row);
        debug_assert!(balanced, "{} does not balance", row.salt);
        if !balanced {
            continue;
        }
        let roast = roast(row, onset);
        let end = roasting::outcome(vessel, &roast, moles);
        if end.moles <= TRACE {
            continue;
        }
        let taken = roasting::swap(vessel, &roast, end.moles);
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: equation(row),
        });
        events.push(Event::Consumed {
            vessel: vessel.id,
            species: SpeciesId::new(row.salt),
            moles: Moles(taken),
            remaining: Some(Moles(dry_moles(vessel, row.salt))),
        });
        for (key, n) in row.gases {
            gas(vessel, events, key, taken * n);
        }
        roasting::settle(vessel, events, end.kelvin);
        progressed = true;
    }
    progressed
}

/// Margin above a registry decomposition point before a solid still
/// standing there is said to be unmodelled, K: a heat-limited row leaves
/// its salt AT the onset, and that is a decomposition in progress, not a
/// missing one.
const UNSOURCED_MARGIN_K: f64 = 1.0;

/// Above this no organic salt is expected whole, K. Editorial, and the
/// notice says only that: the most lasting oxalates and acetates of the
/// alkali metals go between 400 and 570 °C.
const NO_ORGANIC_SALT_K: f64 = 873.15;

/// Whether a solid is an organic salt: a metal or ammonium with carbon that
/// carries hydrogen, or with an oxalate, but no carbonate. Sugar and wax are
/// fuels, and the flame has its own words for them.
fn is_organic_salt(data: &species::SpeciesData) -> bool {
    let Ok(formula) = crate::stoich::parse_formula(data.formula) else {
        return false;
    };
    let atoms = |element: &str| formula.counts.get(element).copied().unwrap_or(0.0);
    let of_molecules = ["C", "H", "O", "N", "S", "P", "F", "Cl", "Br", "I"];
    let salt = data.formula.contains("NH4")
        || formula
            .counts
            .keys()
            .any(|element| !of_molecules.contains(&element.as_str()));
    salt && !data.formula.contains("CO3")
        && atoms("C") >= 1.0
        && (atoms("H") > 0.0 || data.formula.contains("C2O4"))
}

/// Solids with a decomposition point that the thermal engine takes apart on
/// its own, out of formation enthalpies and entropies. `kerotakis-cea` holds
/// this list against its data.
pub const BY_THE_THERMAL_ENGINE: &[&str] = &["Ca(OH)2", "FeSO4"];

/// Whether some route of this bench takes `key` apart on heating: a row
/// here, the nitrate rule, the thermal engine, or a curated thermal row whose
/// only reactant is the salt (2 NaHCO3 ->Δ ...).
pub fn has_decomposition_route(key: &str) -> bool {
    ROWS.iter().any(|row| row.salt == key)
        || BY_THE_THERMAL_ENGINE.contains(&key)
        || crate::nitrate_decomposition::decomposition(key).is_some()
        || crate::curated::REACTIONS.iter().any(|reaction| {
            reaction.min_temp_k.is_some()
                && reaction.reactants.len() == 1
                && reaction.reactants[0].0 == key
        })
}

/// One typed refusal per dry solid standing above the registry's reviewed
/// decomposition point when no route here can take it apart (sweep D,
/// G-D1, 2026-12-02).
///
/// Potassium permanganate heated in a crucible stayed KMnO4 to 1500 °C with
/// no word said: its products (K2MnO4 + MnO2 + O2) need a manganate(VI)
/// row whose solid enthalpy of formation is not in the NBS tables (only
/// K2MnO4 in KOH solution is), so there is no cited reaction enthalpy for a
/// row. The honest answer until one is reviewed is this sentence — the
/// decomposition twin of the hydrate notice in
/// [`crate::melting_range::unmodelled_dehydrations`]. Called by the honesty
/// pass, which runs after every route, so a salt some later route takes
/// apart is never reported.
pub fn unsourced_decompositions(vessel: &Vessel) -> Vec<Event> {
    if wet(vessel) {
        return Vec::new();
    }
    let now = vessel.temperature.0;
    let mut seen: Vec<&str> = Vec::new();
    let mut events = Vec::new();
    for portion in &vessel.contents {
        if !matches!(portion.phase, Phase::Solid | Phase::Liquid) || portion.moles.0 <= TRACE {
            continue;
        }
        let key = portion.species.0.as_str();
        if seen.contains(&key) || has_decomposition_route(key) {
            continue;
        }
        let Some(data) = species::lookup(&portion.species) else {
            continue;
        };
        // Hydrates have their own notice.
        if crate::phase_route::split_hydrate(data.formula).is_some() {
            continue;
        }
        let Some(k) = data.transitions.as_ref().and_then(|t| t.decomposition_k) else {
            if now >= NO_ORGANIC_SALT_K && portion.phase == Phase::Solid && is_organic_salt(data) {
                seen.push(key);
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::NoReviewedDatum,
                    crate::phrase::Phrase::new(
                        "not-modeled.organic-salt-at-red-heat",
                        "{name} heated above {limit} °C: no organic salt stays whole at that heat, and this bench has no reviewed decomposition for this one, so the solid shown is not a prediction that it survives",
                        vec![
                            (
                                "name".to_string(),
                                crate::phrase::Slot::term("species", species::english_name(key)),
                            ),
                            (
                                "limit".to_string(),
                                crate::phrase::Slot::number(format!(
                                    "{:.0}",
                                    NO_ORGANIC_SALT_K - 273.15
                                )),
                            ),
                        ],
                    ),
                ));
            }
            continue;
        };
        if now < k + UNSOURCED_MARGIN_K {
            continue;
        }
        seen.push(key);
        events.push(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::NoReviewedDatum,
            crate::phrase::Phrase::new(
                "not-modeled.decomposition-unsourced",
                "{name} heated above its decomposition temperature ({decomposition} °C): this bench has no reviewed products and reaction enthalpy for its decomposition, so the solid shown is not a prediction that it survives the heat",
                vec![
                    (
                        "name".to_string(),
                        crate::phrase::Slot::term("species", species::english_name(key)),
                    ),
                    (
                        "decomposition".to_string(),
                        crate::phrase::Slot::number(format!("{:.0}", k - 273.15)),
                    ),
                ],
            ),
        ));
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Kelvin;
    use crate::VesselId;

    #[test]
    fn every_thermal_decomposition_row_balances() {
        for row in ROWS {
            assert!(row_balances(row), "{} does not balance", row.salt);
        }
        // The nitrate table is held to the same rule through the same
        // function, so both tables answer to one assertion.
        for row in crate::nitrate_decomposition::ONSETS {
            let d = crate::nitrate_decomposition::decomposition(row.nitrate)
                .unwrap_or_else(|| panic!("{} has no decomposition", row.nitrate));
            let salt = formula_of(row.nitrate).unwrap();
            assert!(
                crate::nitrate_decomposition::balances(&d, salt),
                "{} does not balance",
                row.nitrate
            );
        }
    }

    #[test]
    fn balance_catches_a_lost_oxygen() {
        // The 2026-12-01 bug, as an equation: CuSO4 -> CuO + SO2.
        assert!(!balanced(&[("CuSO4", 1.0)], &[("CuO", 1.0), ("SO2", 1.0)]));
        assert!(balanced(
            &[("CuSO4", 1.0)],
            &[("CuO", 1.0), ("SO2", 1.0), ("O2", 0.5)]
        ));
        assert!(balanced(&[("KClO3", 2.0)], &[("KCl", 2.0), ("O2", 3.0)]));
        assert!(!balanced(&[("KClO3", 1.0)], &[("KCl", 1.0), ("O2", 1.0)]));
    }

    /// The heat written in a row is the one the formation enthalpies give,
    /// wherever the registry knows them all.
    #[test]
    fn each_heat_agrees_with_the_formation_enthalpies() {
        let of = |key: &str, phase| match (key, phase) {
            ("water", Phase::Gas) => Some(crate::formation::STEAM_ENTHALPY_KJ),
            ("O2", Phase::Gas) => Some(0.0),
            _ => crate::formation::enthalpy_kj(key, phase),
        };
        let mut checked = Vec::new();
        for row in ROWS {
            let sum = |side: &[(&str, f64)], phase| {
                side.iter()
                    .map(|(key, n)| Some(n * of(key, phase)?))
                    .sum::<Option<f64>>()
            };
            let (Some(salt), Some(left), Some(gas)) = (
                of(row.salt, Phase::Solid),
                sum(row.residues, Phase::Solid),
                sum(row.gases, Phase::Gas),
            ) else {
                continue;
            };
            let heat = (left + gas - salt) * 1000.0;
            assert!(
                (heat - row.heat_j_per_mol).abs() < 1500.0,
                "{}: {heat} against {}",
                row.salt,
                row.heat_j_per_mol
            );
            checked.push(row.salt);
        }
        for salt in ["KHSO4", "NaHSO4", "K2S2O8", "SrCO3"] {
            assert!(checked.contains(&salt), "{salt} not checked: {checked:?}");
        }
    }

    #[test]
    fn persulfate_leaves_pyrosulfate_and_then_sulfate() {
        let mut v = hot("K2S2O8", 0.01, 400.0);
        assert!(apply(&mut v, &mut Vec::new()));
        assert!((v.moles_of(&SpeciesId::new("K2S2O7")).0 - 0.01).abs() < 1e-12);
        assert!(!fires(&v), "the pyrosulfate stays at {}", v.temperature.0);
        v.temperature = Kelvin(1000.0);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events));
        assert!(v.moles_of(&SpeciesId::new("K2SO4")).0 > 0.0);
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "SO3")));
    }

    #[test]
    fn equations_read_as_written() {
        assert_eq!(equation(&ROWS[0]), "2 CuSO₄ →Δ 2 CuO + 2 SO₂↑ + O₂↑");
        assert_eq!(equation(&ROWS[1]), "2 KClO₃ →Δ 2 KCl + 3 O₂↑");
        assert_eq!(
            equation(row_for("(NH4)2CO3").unwrap()),
            "(NH₄)₂CO₃ →Δ 2 NH₃↑ + H₂O↑ + CO₂↑"
        );
    }

    fn hot(key: &str, moles: f64, t: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "crucible");
        v.deposit(SpeciesId::new(key), Moles(moles), Phase::Solid);
        v.temperature = Kelvin(t);
        v
    }

    fn element_total(v: &Vessel, events: &[Event], el: &str) -> f64 {
        let mut total = 0.0;
        for p in &v.contents {
            if let Some(c) = counts(&p.species.0) {
                total += c.get(el).copied().unwrap_or(0.0) * p.moles.0;
            }
        }
        for e in events {
            if let Event::GasEvolved { species, moles, .. } = e {
                total += counts(&species.0).unwrap().get(el).copied().unwrap_or(0.0) * moles.0;
            }
        }
        total
    }

    #[test]
    fn dry_copper_hydroxide_pays_for_one_steam_per_oxide() {
        let below = hot("Cu(OH)2", 0.01, 429.0);
        assert!(!fires(&below));
        let mut wet = hot("Cu(OH)2", 0.01, 500.0);
        wet.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
        assert!(!fires(&wet));
        for start in [433.0, 550.0] {
            let mut v = hot("Cu(OH)2", 0.01, start);
            let mut events = Vec::new();
            assert!(apply(&mut v, &mut events));
            let oxide = v.moles_of(&SpeciesId::new("CuO")).0;
            assert!(oxide > 0.0 && v.temperature.0 < start);
            if start == 433.0 {
                assert!(oxide < 0.01);
            } else {
                assert!((oxide - 0.01).abs() < 1e-12);
            }
            let steam: f64 = events
                .iter()
                .filter_map(Event::left_as_gas)
                .filter(|(_, key, _)| key.0 == "water")
                .map(|(_, _, amount)| amount.0)
                .sum();
            assert!((steam - oxide).abs() < 1e-12);
            for (el, initial) in [("Cu", 0.01), ("H", 0.02), ("O", 0.02)] {
                assert!((element_total(&v, &events, el) - initial).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn copper_sulfate_above_its_onset_keeps_every_oxygen() {
        let mut v = hot("CuSO4", 0.01, 1300.0);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events));
        let cuo = v.moles_of(&SpeciesId::new("CuO")).0;
        assert!(cuo > 0.0 && cuo <= 0.01, "{cuo}");
        for el in ["Cu", "S"] {
            let after = element_total(&v, &events, el);
            assert!((after - 0.01).abs() < 1e-12, "{el}: {after}");
        }
        let o = element_total(&v, &events, "O");
        assert!((o - 0.04).abs() < 1e-12, "O: {o}");
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "O2")));
        // Endothermic: the reaction heat comes out of the vessel. The
        // extent is priced with the heat capacity before the reaction, so
        // the end point can sit a little either side of the onset once
        // CuO has replaced CuSO4; the claim tested is only that it cooled.
        let t = v.temperature.0;
        assert!(t < 1300.0 && t > 298.15, "{t}");
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::TemperatureChanged { .. })));
    }

    #[test]
    fn copper_sulfate_below_its_onset_is_left_alone() {
        let mut v = hot("CuSO4", 0.01, 800.0);
        let mut events = Vec::new();
        assert!(!fires(&v));
        assert!(!apply(&mut v, &mut events));
        assert!(events.is_empty());
        assert_eq!(v.moles_of(&SpeciesId::new("CuSO4")).0, 0.01);
    }

    #[test]
    fn wet_copper_sulfate_belongs_to_the_aqueous_engine() {
        let mut v = hot("CuSO4", 0.01, 1300.0);
        v.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
        assert!(!fires(&v));
    }

    #[test]
    fn manganese_dioxide_lowers_the_chlorate_onset() {
        // 400 °C: above the catalysed 350 °C, below the uncatalysed 480 °C.
        let t = 673.15;
        let bare = hot("KClO3", 0.01, t);
        assert!(!fires(&bare), "KClO3 alone at 400 °C");
        let mut with = hot("KClO3", 0.01, t);
        with.deposit(SpeciesId::new("MnO2"), Moles(0.001), Phase::Solid);
        assert!(fires(&with));
        let mut events = Vec::new();
        assert!(apply(&mut with, &mut events));
        // Exothermic: all of it goes, and the catalyst is untouched.
        assert!(with.moles_of(&SpeciesId::new("KClO3")).0 < 1e-15);
        assert!((with.moles_of(&SpeciesId::new("KCl")).0 - 0.01).abs() < 1e-12);
        assert!((with.moles_of(&SpeciesId::new("MnO2")).0 - 0.001).abs() < 1e-15);
        let o2: f64 = events
            .iter()
            .filter_map(|e| match e {
                Event::GasEvolved { species, moles, .. } if species.0 == "O2" => Some(moles.0),
                Event::GasContained { species, moles, .. } if species.0 == "O2" => Some(moles.0),
                _ => None,
            })
            .sum();
        assert!((o2 - 0.015).abs() < 1e-12, "{o2}");
        assert!(with.temperature.0 > t, "the decomposition releases heat");
    }

    #[test]
    fn chlorate_alone_decomposes_above_480_c() {
        let mut v = hot("KClO3", 0.01, 773.15);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events));
        assert!((v.moles_of(&SpeciesId::new("KCl")).0 - 0.01).abs() < 1e-12);
    }

    #[test]
    fn silver_oxide_above_350_c_leaves_silver_and_oxygen() {
        // Sweep-D: the cited onset is 350 °C; 900 K is above it.
        let mut v = hot("Ag2O", 0.01, 900.0);
        let mut events = Vec::new();
        assert!(fires(&v));
        assert!(apply(&mut v, &mut events));
        let ag = v.moles_of(&SpeciesId::new("Ag")).0;
        let left = v.moles_of(&SpeciesId::new("Ag2O")).0;
        assert!(ag > 0.0, "silver formed");
        assert!((ag + 2.0 * left - 0.02).abs() < 1e-12, "Ag conserved");
        let o = element_total(&v, &events, "O");
        assert!((o - 0.01).abs() < 1e-12, "O: {o}");
        // Endothermic: the heat comes out of the vessel.
        assert!(v.temperature.0 < 900.0);
    }

    #[test]
    fn silver_oxide_below_its_onset_is_left_alone() {
        let v = hot("Ag2O", 0.01, 573.15);
        assert!(!fires(&v));
    }

    #[test]
    fn permanganate_past_its_decomposition_point_is_said_to_be_unmodelled() {
        // Sweep D, G-D1: no row for KMnO4, registry decomposition 250 °C.
        let v = hot("KMnO4", 0.01, 900.0);
        let events = unsourced_decompositions(&v);
        assert_eq!(events.len(), 1, "{events:?}");
        let cold = hot("KMnO4", 0.01, 400.0);
        assert!(unsourced_decompositions(&cold).is_empty());
    }

    #[test]
    fn a_salt_with_a_route_is_never_said_to_be_unmodelled() {
        // CuSO4 has a row; NaHCO3 has a curated thermal row.
        assert!(unsourced_decompositions(&hot("CuSO4", 0.01, 1200.0)).is_empty());
        assert!(unsourced_decompositions(&hot("NaHCO3", 0.01, 360.0)).is_empty());
    }
}
