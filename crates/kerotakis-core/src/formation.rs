//! Standard enthalpies of formation, one lookup for every heat by Hess's law.
//!
//! [`FORMATION_ENTHALPIES`] holds dissolved species, gases and the elements;
//! solids and liquids of the bulk registry bring their own value (column
//! `dhf`). Each number is a single cited fact. Only values of one evaluation
//! may be combined, since the evaluations differ by several kJ/mol for the
//! same ion (Al3+: -531 in the NBS tables, -538.4 in CODATA), so the table
//! and the `dhf` column both follow the NBS tables. The sugars are the one
//! exception, and their combustion heat dwarfs the difference.

use crate::species::{self, Phase};

/// A standard enthalpy of formation at 298.15 K.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormationEnthalpy {
    pub species: &'static str,
    pub phase: Phase,
    pub kj_per_mol: f64,
    pub source: &'static str,
}

const NBS: &str = "NBS Tables of Chemical Thermodynamic Properties, doi:10.18434/M32124";
/// Read from the page images, tables 28(1) and 28(3); at 4.184 J/cal.
const TN_270_3: &str = "D. D. Wagman et al., Selected Values of Chemical Thermodynamic Properties, NBS Technical Note 270-3 (1968), a United States Government work, https://archive.org/details/selectedvaluesof2703wagm";
const ELEMENT: &str = "zero: the element in its reference state";

const fn row(
    species: &'static str,
    phase: Phase,
    kj_per_mol: f64,
    source: &'static str,
) -> FormationEnthalpy {
    FormationEnthalpy {
        species,
        phase,
        kj_per_mol,
        source,
    }
}

const fn aq(species: &'static str, kj_per_mol: f64) -> FormationEnthalpy {
    row(species, Phase::Aqueous, kj_per_mol, NBS)
}

/// Water vapour, kJ/mol (NBS).
pub const STEAM_ENTHALPY_KJ: f64 = -241.818;
pub const STEAM_GIBBS_KJ: f64 = -228.572;

/// Gibbs energies of formation of solids at 298.15 K, kJ/mol (NBS): hydrates
/// and what is left of them when they are dry. Together with the enthalpies
/// they tell at what temperature the water leaves (`phase_route`).
const SOLID_GIBBS: &[(&str, f64)] = &[
    ("Na2HPO4·12H2O", -4467.8),
    ("Na2HPO4", -1608.2),
    ("Na2S2O3·5H2O", -2229.8),
    ("Na2S2O3", -1028.0),
    ("Na2B4O7·10H2O", -5516.0),
    ("Na2B4O7", -3096.0),
    ("Na2CO3·10H2O", -3427.66),
    ("Na2CO3·H2O", -1285.31),
    ("Na2CO3", -1044.44),
    ("Na2SO4·10H2O", -3646.85),
    ("Na2SO4", -1270.16),
    ("Mg(NO3)2·6H2O", -2080.3),
    ("Mg(NO3)2", -589.4),
    ("epsomite", -2871.5),
    ("MgSO4·6H2O", -2631.8),
    ("MgSO4·H2O", -1428.7),
    ("MgSO4", -1170.6),
    ("Ca(NO3)2·4H2O", -1713.15),
    ("Ca(NO3)2", -743.07),
    ("SrCl2·6H2O", -2240.92),
    ("SrCl2·2H2O", -1281.8),
    ("SrCl2·H2O", -1036.3),
    ("SrCl2", -781.1),
    ("BaCl2·2H2O", -1296.32),
    ("BaCl2", -810.4),
    ("ZnSO4·7H2O", -2562.67),
    ("ZnSO4·6H2O", -2324.44),
    ("ZnSO4·H2O", -1131.99),
    ("ZnSO4", -871.5),
    ("chalcanthite", -1879.745),
    ("CuSO4·3H2O", -1399.96),
    ("CuSO4·H2O", -918.11),
    ("CuSO4", -661.8),
    ("CuCl2·2H2O", -655.9),
    ("CuCl2", -175.7),
    ("FeSO4·7H2O", -2509.87),
    ("FeSO4", -820.8),
    ("NiSO4·7H2O", -2461.83),
    ("NiSO4·6H2O", -2224.61),
    // From steam measured over it and the crystal with six (C. W. DeKock, U.S.
    // Bureau of Mines Information Circular 8910 (1982), table 35). The heat in
    // the NBS tables, -2104.1, would leave none with six at 25 C. With one
    // water the entropy is an estimate there, so only the heat is used.
    ("NiSO4·4H2O", -1746.87),
    ("NiSO4", -759.7),
    ("NiCl2·6H2O", -1713.19),
    ("NiCl2·4H2O", -1234.9),
    // Not the -760.1 of the tables. Steam over it and the crystal with four
    // waters was measured at five temperatures (International Critical Tables
    // VII, p. 283), which gives -753.1 to -753.8; its steam over the dry salt
    // at 100 C, 0.164 atm, gives -751.9.
    ("NiCl2·2H2O", -753.4),
    ("NiCl2", -259.032),
    ("CoSO4·7H2O", -2473.42),
    ("CoSO4·6H2O", -2235.36),
    // One water: only the heat is known. The Gibbs energy that circular
    // prints, -239.762 kcal/mol, does not follow from its heat and entropy.
    ("CoSO4", -782.3),
    ("CoCl2·6H2O", -1725.2),
    ("CoCl2·2H2O", -764.7),
    ("CoCl2", -269.8),
    ("LiCl·H2O", -631.80),
    ("LiCl", -384.37),
    ("MnCl2·4H2O", -1423.6),
    ("MnCl2·2H2O", -942.1),
    ("MnCl2", -440.5),
    ("KAl(SO4)2·12H2O", -5141.0),
    ("KAl(SO4)2", -2240.0),
    ("NH4Al(SO4)2·12H2O", -4937.20),
    ("NH4Al(SO4)2", -2038.2),
    ("NaCH3COO·3H2O", -1328.6),
    ("NaOAc", -607.18),
];

/// Gibbs energy at 298.15 K of drying a crystal to the next drier one, kJ/mol,
/// where that step was measured by its steam and the crystal has no Gibbs
/// energy of its own. International Critical Tables VII, p. 294, with the heats
/// of the NBS tables: the reading at 25 C, and for the crystal with two waters
/// those at 129 to 175 C, where it dries. The old readings over "the lowest
/// hydrate" of calcium chloride there name no crystal, and rise with
/// temperature as for 44 kJ/mol where the one with one water takes 72.
const DRYING_STEPS: &[(&str, &str, f64)] = &[
    ("CaCl2·6H2O", "CaCl2·4H2O", 24.81),
    ("CaCl2·4H2O", "CaCl2·2H2O", 26.80),
    ("CaCl2·2H2O", "CaCl2·H2O", 17.12),
];

/// The step of [`DRYING_STEPS`] that a crystal dries by: to what, and its
/// Gibbs energy in kJ/mol.
pub fn drying_step_kj(key: &str) -> Option<(&'static str, f64)> {
    let step = DRYING_STEPS.iter().find(|step| step.0 == key)?;
    Some((step.1, step.2))
}

/// Entropy that a mole of crystal water takes up as it leaves as vapour of one
/// atmosphere, J/(mol K): the mean over the hydrates of [`SOLID_GIBBS`], which
/// span about 132 to 161. Used where no closer pair is known.
pub const CRYSTAL_WATER_TO_STEAM_J_PER_K: f64 = 147.3;

/// Gibbs energy of formation of a solid, kJ/mol.
pub fn gibbs_kj(key: &str) -> Option<f64> {
    SOLID_GIBBS.iter().find(|r| r.0 == key).map(|r| r.1)
}

pub const FORMATION_ENTHALPIES: &[FormationEnthalpy] = &[
    row(
        crate::kinetics::PROTON,
        Phase::Aqueous,
        0.0,
        "zero by the aqueous-ion convention",
    ),
    row("water", Phase::Liquid, -285.830, NBS),
    aq("OH-", -229.994),
    aq("H2O2", -191.17),
    aq("H4SiO4", -1468.6),
    // Cations.
    aq("Li+", -278.49),
    aq("Na+", -240.12),
    aq("K+", -252.38),
    aq("NH4+", -132.51),
    aq("Mg+2", -466.85),
    aq("Ca+2", -542.83),
    aq("Sr+2", -545.80),
    aq("Ba+2", -537.64),
    aq("Al+3", -531.0),
    aq("Mn+2", -220.75),
    aq("Fe+2", -89.1),
    aq("Fe+3", -48.5),
    aq("Co+2", -58.2),
    aq("Ni+2", -54.0),
    aq("Cu+2", 64.77),
    aq("Ag+", 105.579),
    aq("Zn+2", -153.89),
    aq("Pb+2", -1.7),
    // In 3 mol/L perchlorate; the tables have no value at infinite dilution.
    aq("Sn+2", -8.8),
    aq("Sn+4", 30.5),
    // Anions.
    aq("F-", -332.63),
    aq("HF", -320.08),
    aq("Cl-", -167.159),
    aq("Br-", -121.55),
    aq("I-", -55.19),
    aq("HS-", -17.6),
    aq("S-2", 33.1),
    aq("SO3-2", -635.5),
    aq("SO4-2", -909.27),
    // The table's erratum; the first printing has -648.5.
    aq("S2O3-2", -652.3),
    aq("NO2-", -104.6),
    aq("NO3-", -205.0),
    aq("PO4-3", -1277.4),
    aq("HPO4-2", -1292.14),
    aq("H2PO4-", -1296.29),
    aq("CO3-2", -677.14),
    aq("HCO3-", -691.99),
    aq("CH3COO-", -486.01),
    aq("SCN-", 76.44),
    row("KSCN", Phase::Solid, -200.16, NBS),
    aq("H3BO3", -1072.32),
    // B(OH)4- at -1344.03, less the water it is written with.
    row("H2BO3-", Phase::Aqueous, -1058.20, TN_270_3),
    aq("CrO4-2", -881.15),
    aq("Cr2O7-2", -1490.3),
    // Not in the NBS tables: the chromate reaction of llnl.dat on their value
    // for chromate.
    row(
        "Cr+3",
        Phase::Aqueous,
        -238.5,
        "llnl.dat (PHREEQC): 5 H+ + CrO4-2 = Cr+3 + 2.5 H2O + 0.75 O2, -81.03 kJ, and 2 H2O = O2 + 4 H+ + 4 e-, 559.54 kJ",
    ),
    aq("MnO4-", -541.4),
    aq("HSO3-", -626.22),
    aq("Fe(CN)6-4", 455.6),
    // Molecules in water. The bench books peroxide as a liquid even where it
    // is a few percent of a solution, so it carries the dissolved value; the
    // neat liquid is at -187.78.
    row("H2O2", Phase::Liquid, -191.17, NBS),
    aq("SO2", -322.980),
    aq("I2", 22.6),
    aq("Br2", -2.59),
    aq("Cl2", -23.4),
    aq("HClO", -120.9),
    aq("ClO-", -107.1),
    aq("ClO3-", -103.97),
    aq("ClO4-", -129.33),
    aq("IO3-", -221.3),
    aq("S4O6-2", -1224.2),
    aq("Cu+1", 71.67),
    aq("Fe(CN)6-3", 561.9),
    // Salts the ledger names whole although they are dissolved: the sum of
    // their ions.
    row("Fe(OH)2", Phase::Solid, -569.0, NBS),
    row("MnO2", Phase::Solid, -520.03, NBS),
    row("Fe(OH)3", Phase::Solid, -823.0, NBS),
    // Siderite; the tables have no value for the fresh precipitate.
    row("FeCO3", Phase::Solid, -740.57, NBS),
    row("H2C2O4", Phase::Solid, -827.2, NBS),
    // The ion's -825.1 and the two proton steps of the minteq.v4 extension.
    aq("H2C2O4", -817.7),
    aq("CO2(aq)", -413.80),
    aq("KI", -307.57),
    aq("KIO3", -473.6),
    aq("NaHSO4", -1127.46),
    // Salts of the core registry that no vendored database prices.
    row("NaOAc", Phase::Solid, -708.81, NBS),
    row("MgSO4", Phase::Solid, -1284.9, NBS),
    row("epsomite", Phase::Solid, -3388.71, NBS),
    row("CuSO4", Phase::Solid, -771.36, NBS),
    row("chalcanthite", Phase::Solid, -2279.65, NBS),
    row("CaSO4", Phase::Solid, -1434.11, NBS),
    row("gypsum", Phase::Solid, -2022.63, NBS),
    row("BaCl2", Phase::Solid, -858.6, NBS),
    row("ZnSO4", Phase::Solid, -982.8, NBS),
    row("CuCl2", Phase::Solid, -220.1, NBS),
    row("FeSO4", Phase::Solid, -928.4, NBS),
    row("FeCl3", Phase::Solid, -399.49, NBS),
    row("Na2B4O7", Phase::Solid, -3291.1, NBS),
    row("H3BO3", Phase::Solid, -1094.33, TN_270_3),
    // The microcrystalline beta form, which heating in air gives.
    row("bassanite", Phase::Solid, -1574.65, NBS),
    row("Na2CO3", Phase::Solid, -1130.68, NBS),
    row("Na2SO4", Phase::Solid, -1387.08, NBS),
    row("CoCl2", Phase::Solid, -312.5, NBS),
    row("CaCl2", Phase::Solid, -795.8, NBS),
    row("KI", Phase::Solid, -327.9, NBS),
    row("KIO3", Phase::Solid, -501.37, NBS),
    row("KNO2", Phase::Solid, -369.82, NBS),
    row("NaNO2", Phase::Solid, -358.65, NBS),
    row("NaNO3", Phase::Solid, -467.85, NBS),
    row("Na2S", Phase::Solid, -364.8, NBS),
    row("Na2SO3", Phase::Solid, -1100.8, NBS),
    row("Na2S2O3", Phase::Solid, -1123.0, NBS),
    row("NaHSO4", Phase::Solid, -1125.5, NBS),
    row("Ba(OH)2", Phase::Solid, -944.7, NBS),
    row("KHSO4", Phase::Solid, -1160.6, NBS),
    // The registry's salt is the trihydrate the bottle holds, though its key
    // does not say so.
    row("K4Fe(CN)6", Phase::Solid, -1466.5, NBS),
    row("K3Fe(CN)6", Phase::Solid, -249.8, NBS),
    row("bischofite", Phase::Solid, -2499.02, NBS),
    row("NaOH", Phase::Solid, -425.609, NBS),
    row("KOH", Phase::Solid, -424.764, NBS),
    row("H2SO4", Phase::Liquid, -813.989, NBS),
    row("H3PO4", Phase::Liquid, -1266.9, NBS),
    row("KClO3", Phase::Solid, -397.73, NBS),
    row("Cu(NO3)2", Phase::Solid, -302.9, NBS),
    row("cobalt_nitrate_hexahydrate", Phase::Solid, -2211.2, NBS),
    // Solids that kinetic rows form.
    row("Fe2O3", Phase::Solid, -824.2, NBS),
    row("Zn(OH)2", Phase::Solid, -642.2, "NBS tables, precipitated zinc hydroxide, doi:10.18434/M32124"),
    row("Cu(OH)2", Phase::Solid, -449.8, NBS),
    row("Prussian_blue", Phase::Solid, 1184.0, NBS),
    // Gases and elements.
    row("CO2", Phase::Gas, -393.509, NBS),
    row("SO2", Phase::Gas, -296.830, NBS),
    row("S", Phase::Solid, 0.0, ELEMENT),
    row("I2", Phase::Solid, 0.0, ELEMENT),
    row("Fe", Phase::Solid, 0.0, ELEMENT),
    row("Cu", Phase::Solid, 0.0, ELEMENT),
    row("Zn", Phase::Solid, 0.0, ELEMENT),
    row("Al", Phase::Solid, 0.0, ELEMENT),
    row("O2", Phase::Gas, 0.0, ELEMENT),
    row("Cl2", Phase::Gas, 0.0, ELEMENT),
    row("H2", Phase::Gas, 0.0, ELEMENT),
    row("N2", Phase::Gas, 0.0, ELEMENT),
    // The dissolved sugars carry the value of the CRYSTAL: their enthalpy of
    // solution, a few kJ/mol against thousands, is neglected.
    row(
        "sucrose",
        Phase::Aqueous,
        -2221.2,
        "crystal; Clarke & Stegeman 1939, NIST WebBook, https://webbook.nist.gov/cgi/cbook.cgi?ID=C57501&Mask=2",
    ),
    row(
        "fructose",
        Phase::Aqueous,
        -1265.6,
        "crystal; Clarke & Stegeman 1939 as evaluated by Cox & Pilcher 1970, NIST WebBook, https://webbook.nist.gov/cgi/cbook.cgi?ID=C57487&Mask=2",
    ),
];

/// Standard enthalpy of formation of a species in a phase, kJ/mol, or `None`
/// where no value is sourced.
pub fn enthalpy_kj(key: &str, phase: Phase) -> Option<f64> {
    if let Some(found) = FORMATION_ENTHALPIES
        .iter()
        .find(|row| row.species == key && row.phase == phase)
    {
        return Some(found.kj_per_mol);
    }
    species::lookup_key(key)
        .filter(|data| data.standard_phase == phase)
        .and_then(|_| crate::precision::formation_enthalpy_kj(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_names_a_registry_species_once() {
        for (i, row) in FORMATION_ENTHALPIES.iter().enumerate() {
            assert!(
                row.species == crate::kinetics::PROTON
                    || species::lookup_key(row.species).is_some(),
                "{}",
                row.species
            );
            assert!(
                !FORMATION_ENTHALPIES[..i]
                    .iter()
                    .any(|other| other.species == row.species && other.phase == row.phase),
                "{} twice",
                row.species
            );
        }
    }

    /// Neutralisation, -55.84 kJ/mol, and the hydration of a crystal's ions.
    #[test]
    fn differences_of_the_table_are_measured_heats() {
        let water = enthalpy_kj("water", Phase::Liquid).unwrap();
        let hydroxide = enthalpy_kj("OH-", Phase::Aqueous).unwrap();
        assert!((water - hydroxide + 55.84).abs() < 0.01);
        assert_eq!(enthalpy_kj("NaI", Phase::Solid), Some(-287.78));
        // A solid's value is not lent to its dissolved form.
        assert_eq!(enthalpy_kj("NaI", Phase::Aqueous), None);
    }
}
