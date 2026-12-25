//! Reviewed reference-temperature ligand slice shared by aqueous databases.
//!
//! Native mass action, charge balance and activity corrections compute the
//! distribution for arbitrary totals. These are not scenario-specific yields.
//! See data/thermo/usbm-ic9429-complexes.dat and its provenance review. The
//! source supplies 25 C constants only: callers must disclose that temperature
//! derivatives, reaction heat, rates and complex spectra remain unknown. The
//! copper ammines come from the NBS tables instead, which add a heat.

pub const SOURCE_ID: &str = "usbm-ic9429-complexes-25c";
pub const REFERENCE_TEMPERATURE_K: f64 = 298.15;
pub const EXTENSION: &[u8] = include_bytes!("../../../data/thermo/usbm-ic9429-complexes.dat");

/// Complexes borrowed (log K only) from shipped-but-unrouted databases:
/// cadmium ammines from llnl.dat. Appended to every ligand route.
pub const BORROWED: &[u8] = include_bytes!("../../../data/thermo/shipped-complex-borrows.dat");

/// The minteq.v4-only part: the ligands are pseudo-elements defined on that
/// route alone (Thiosulfate, Cyanide) or introduced here (the conserved
/// hexacyanoferrate(II)/(III) anions and their salts).
pub const BORROWED_MINTEQ: &[u8] =
    include_bytes!("../../../data/thermo/shipped-complex-borrows-minteq.dat");

/// Two nickel(II) ammines, from the NBS tables.
pub const NICKEL_AMMINES: &[u8] = include_bytes!("../../../data/thermo/nbs-nickel-ammines.dat");
/// Zinc ammines, from the NBS tables; their heats stand in `ligand_heats`.
pub const ZINC_AMMINES: &[u8] = include_bytes!("../../../data/thermo/nbs-zinc-ammines.dat");
/// Copper(II) ammines with their heats, from the NBS tables; replaces the
/// copper rows of [`EXTENSION`].
pub const COPPER_AMMINES: &[u8] = include_bytes!("../../../data/thermo/nbs-copper-ammines.dat");

/// Oxalate, its metal complexes and sparingly soluble salts, on the
/// minteq.v4 route, from National Bureau of Standards data.
pub const OXALATE: &[u8] = include_bytes!("../../../data/thermo/oxalate-minteq.dat");

/// The oxalate constants the NBS data lack, each a cited value at 25 °C.
///
/// First acid step: log K1 -1.401, -0.7 kJ/mol, at infinite dilution
/// (J. Chem. Eng. Data 1998, doi:10.1021/je970195z, abstract), added to the
/// second step of [`OXALATE`]. Iron, aluminium and the calcium ion pair:
/// Nawab, Yang and Honaker (2021), accepted manuscript OSTI 1977455, table 3,
/// which does not state its ionic strength; used as zero. The iron(II) solid
/// is written as the dihydrate, the form that comes out of water.
/// Oxalic acid dihydrate: Seidell's solubilities of the acid from 0 to 90 °C
/// (`data/solutions/solubility-v1.toml`), solved on this route and fitted. At
/// 25 °C that is -5.65; the 11.8 g in 100 mL of Apelblat and Manzurola (1987)
/// had given -5.64.
/// The second calcium and nickel complexes, the third of iron(II) and those of
/// magnesium (first), strontium and lead: the vendored sit.dat (ThermoChimie).
pub const OXALATE_CITED: &[u8] = b"
SOLUTION_SPECIES
    2 H+ + Oxalate-2 = H2(Oxalate)
        log_k 5.667
        delta_h 7.4 kJ
    Fe+3 + Oxalate-2 = Fe(Oxalate)+
        log_k 9.15
    Fe+3 + 2 Oxalate-2 = Fe(Oxalate)2-
        log_k 15.45
    Fe+3 + 3 Oxalate-2 = Fe(Oxalate)3-3
        log_k 19.83
    Fe+2 + Oxalate-2 = Fe(Oxalate)
        log_k 3.97
    Fe+2 + 2 Oxalate-2 = Fe(Oxalate)2-2
        log_k 5.90
    Al+3 + Oxalate-2 = Al(Oxalate)+
        log_k 7.73
    Al+3 + 2 Oxalate-2 = Al(Oxalate)2-
        log_k 13.41
    Al+3 + 3 Oxalate-2 = Al(Oxalate)3-3
        log_k 17.09
    Ca+2 + Oxalate-2 = Ca(Oxalate)
        log_k 3.19
    Ca+2 + 2 Oxalate-2 = Ca(Oxalate)2-2
        log_k 4.02
    Mg+2 + Oxalate-2 = Mg(Oxalate)
        log_k 3.56
    Sr+2 + Oxalate-2 = Sr(Oxalate)
        log_k 2.54
    Sr+2 + 2 Oxalate-2 = Sr(Oxalate)2-2
        log_k 3.0
    Pb+2 + Oxalate-2 = Pb(Oxalate)
        log_k 5.85
    Pb+2 + 2 Oxalate-2 = Pb(Oxalate)2-2
        log_k 8.05
    Fe+2 + 3 Oxalate-2 = Fe(Oxalate)3-4
        log_k 5.22
    Ni+2 + 2 Oxalate-2 = Ni(Oxalate)2-2
        log_k 7.64
PHASES
Oxalic_acid_dihydrate
        H2(Oxalate):2H2O = Oxalate-2 + 2 H+ + 2 H2O
        log_k -5.65
        delta_h 29.9 kJ
        -analytical_expression 58.1467 0 -4061.453 -20.27729
Humboldtine
        Fe(Oxalate):2H2O = Fe+2 + Oxalate-2 + 2 H2O
        log_k -6.69
";

/// Crystals of the aromatic acids minteq.v4 has the ions of.
///
/// Each is the measured solubility of the acid in water
/// (`data/solutions/solubility-v1.toml`), less the part that database's own
/// protonation constant ionises there, times that constant. The curve is a
/// fit to all the temperatures of the row and lies within 6 % of each. The
/// heat at 25 C is the calorimetric heat of solution of the acid
/// (International Critical Tables, vol. V, 1929) less that of its protonation.
///
/// Aspirin has one temperature and a slope: 0.0221 mol/kg at 25 C, falling and
/// rising by 22.9 kJ/mol (Danil de Namor and others, Int. J. Mol. Sci. 23
/// (2022) 11750, the slope quoted there from Apelblat). At 25 C 0.0027 of the
/// 0.0221 is ions, which leaves the molecule 24.3 kJ/mol.
pub const AROMATIC_ACIDS: &[u8] = b"
PHASES
Benzoic_acid
        H(Benzoate) = Benzoate- + H+
        log_k -5.780
        delta_h 27.7 kJ
        -analytical_expression -121.4472 0 4062.923 41.23752
Salicylic_acid
        H2(Salicylate) = Salicylate-2 + 2 H+
        log_k -18.718
        delta_h 65.4 kJ
        -analytical_expression -96.3302 0 313.627 30.94043
Aspirin
        H(Acetylsalicylate) = Acetylsalicylate- + H+
        log_k -5.20
        delta_h 24.3 kJ
Phthalic_acid
        H2(Phthalate) = Phthalate-2 + 2 H+
        log_k -9.807
        delta_h 15.5 kJ
        -analytical_expression -147.1597 0 5131.936 48.55259
";

/// Crystals of the phenols, and aniline as the liquid beside water, by the same
/// rule: the measured solubility of the molecule times its own constant.
///
/// Phenol: the water layer between 10 and 65 C (Seidell 1919, p. 479) within
/// 9 %; its heat of solution is the calorimetric one (International Critical
/// Tables, vol. V). Above 68 C it mixes with water, which this does not say.
/// Paracetamol: 0 to 30 C within 0.3 % (Granberg and Rasmuson, J. Chem. Eng.
/// Data 44 (1999) 1391). 2-Naphthol: 0.74 g/L at 25.1 C, and 0.44 and 0.876 at
/// 12.5 and 29.5 C, which make its 29 kJ/mol (Seidell 1919, p. 447); the crystal
/// in dilute soda lye gives off 9.2 kJ/mol (Berthelot 1897). Vanillin: 10 g/kg near 25 C (Dehn 1917, in
/// Seidell, p. 744) and the calorimetric heat. Aniline: 10 to 100 C within 2 %,
/// the row of `water-immiscible-v1.toml`.
pub const PHENOLS_AND_ANILINE: &[u8] = b"
PHASES
Phenol(s)
        H(Phenolate) = Phenolate- + H+
        log_k -10.038
        delta_h 34.7 kJ
        -analytical_expression -308.4153 0 11947.639 104.38925
2-Naphthol(s)
        H(Naphtholate) = Naphtholate- + H+
        log_k -11.798
        delta_h 48.1 kJ
Vanillin(s)
        H(Vanillinate) = Vanillinate- + H+
        log_k -8.562
        delta_h 40.2 kJ
Paracetamol(s)
        H(Paracetamolate) = Paracetamolate- + H+
        log_k -10.507
        delta_h 47.0 kJ
        -analytical_expression -97.6688 0 1792.024 32.79590
Aniline(l)
        Aniline = Aniline
        log_k -0.407
        delta_h 2.8 kJ
        -analytical_expression -64.5442 0 2729.211 22.22056
";

/// The gel that acid throws out of water glass: the amorphous silica of
/// `wateq4f.dat`, whose constant and temperature term the other two files have
/// too. It holds far more water than this in the beaker; the two molecules
/// written are those that make one of silicic acid.
pub const SILICA_GEL: &[u8] = b"
PHASES
Silica_gel(fresh)
        SiO2:2H2O = H4SiO4
        log_k -2.71
        delta_h 14.0 kJ
        -analytical_expression -0.26 0 -731 0 0
";

pub const BORROWED_SOURCE_ID: &str = "shipped-complex-borrows";

/// Translate exact native pseudo-component names to physical species names.
///
/// Thiocyanate is an independently conserved ligand in the native database,
/// not a chemical element. Public reports must expose its actual formula so
/// downstream composition and spectral-coverage checks can identify it.
pub fn native_to_physical(name: &str) -> &str {
    PHYSICAL_NAMES
        .iter()
        .find(|(native, _)| *native == name)
        .map_or(name, |(_, physical)| physical)
}

/// The database's own name for a species of a public report.
pub fn physical_to_native(name: &str) -> &str {
    PHYSICAL_NAMES
        .iter()
        .find(|(_, physical)| *physical == name)
        .map_or(name, |(native, _)| native)
}

const PHYSICAL_NAMES: &[(&str, &str)] = &[
    ("Thiocyanate-", "SCN-"),
    ("Fe(Thiocyanate)+2", "Fe(SCN)+2"),
    ("Fe(Thiocyanate)2+", "Fe(SCN)2+"),
    ("Ferrocyanide-4", "Fe(CN)6-4"),
    ("H(Ferrocyanide)-3", "HFe(CN)6-3"),
    ("H2(Ferrocyanide)-2", "H2Fe(CN)6-2"),
    ("Ferricyanide-3", "Fe(CN)6-3"),
    ("Ag(Thiosulfate)-", "Ag(S2O3)-"),
    ("Ag(Thiosulfate)2-3", "Ag(S2O3)2-3"),
    ("Zn(Cyanide)4-2", "Zn(CN)4-2"),
];

/// Native or physical names whose constants belong to this reviewed slice.
pub fn uses_reference_complexes(name: &str) -> bool {
    matches!(
        native_to_physical(name),
        "CuNH3+2"
            | "Cu(NH3)2+2"
            | "Cu(NH3)3+2"
            | "Cu(NH3)4+2"
            | "Cu(NH3)5+2"
            | "Fe(SCN)+2"
            | "Fe(SCN)2+"
    )
}

/// Solids of sulfurous acid's salts, differences of the formation Gibbs
/// energies and enthalpies in the NBS tables, doi:10.18434/M32124. Calcium
/// sulfite without water: the vendored sit.dat, which states no heat.
const SULFITE_SOLIDS: &[u8] = b"
PHASES
Calcium_sulfite
        Ca(Sulfite):0.5H2O = Ca+2 + Sulfite-2 + 0.5 H2O
        log_k -7.11
        delta_h -9.5 kJ
Calcium_sulfite_anhydrous
        Ca(Sulfite) = Ca+2 + Sulfite-2
        log_k -6.5
Silver_sulfite
        Ag2(Sulfite) = 2 Ag+ + Sulfite-2
        log_k -13.82
        delta_h 66.5 kJ
";

/// Boric acid's crystals: log K from the vendored pitzer.dat (its phase
/// `Boric_acid,s`), heat from the NBS tables, doi:10.18434/M32124.
const BORIC_ACID: &[u8] = b"
PHASES
Boric_acid
        H3BO3 = H3BO3
        log_k -0.03
        delta_h 22.0 kJ
";

/// Boric acid and borate join into larger ions in all but dilute solutions,
/// which holds a borax solution near pH 9.2 whatever its strength.
/// wateq4f.dat has none of them; these are the vendored minteq.v4.dat's own,
/// from NIST database 46.4 at zero ionic strength.
pub(crate) const POLYBORATES: &[u8] = b"
SOLUTION_SPECIES
        2 H3BO3 = H5(BO3)2- + H+
        log_k -9.306
        delta_h 8.4 kJ
        -gamma 2.5 0
        3 H3BO3 = H8(BO3)3- + H+
        log_k -7.306
        delta_h 29.4 kJ
        -gamma 2.5 0
";

/// The blue complex of cobalt with chloride, for `sit.dat`.
///
/// The file has its constant (log K -2.09, from solubilities at high strength)
/// but no interaction coefficient of the complex with any cation, so nothing
/// but the limiting law held it back: a sixth of the cobalt was blue in
/// 2.4 mol/L of hydrochloric acid, where the solution is pink. Both numbers
/// here are fitted to the absorption at 688 nm that Y. Yamamoto, M. Tabushi,
/// T. Kitagawa and T. Shigematsu measured in 6, 7.2 and 12 mol/L of the acid
/// (Bull. Inst. Chem. Res. Kyoto Univ. 38 (1960) 313, table 1 and figure 2:
/// 4.3, 14 and 160 L/(mol cm)), taking 600 for the complex itself. They give
/// 6, 12 and 180. Below 4.2 mol/L the paper has no blue band, and the fit
/// less than a thousandth of the cobalt. The heat is the file's.
pub const COBALT_CHLORIDE_SIT: &[u8] = b"
SOLUTION_SPECIES
Co+2 + 4 Cl- = CoCl4-2
        log_k -5.2
        delta_h 22.57 kJ
SIT
-epsilon
CoCl4-2  H+  0.04
";

/// Ammonium hydrogencarbonate, missing in both databases. The heat follows from
/// the formation enthalpies of the NBS tables; the constant given here only
/// starts the search, and `solubility_anchor` sets it from the solubilities
/// H. Dibbits measured (J. prakt. Chem. 1874, in A. Seidell, Solubilities,
/// 2nd ed. 1919).
const AMMONIUM_HYDROGENCARBONATE: &[u8] = b"
PHASES
Teschemacherite
        NH4HCO3 = NH4+ + HCO3-
        log_k 0.4
        delta_h 24.9 kJ
";

/// Iron(II) carbonate as it falls from water: the databases have siderite, far
/// less soluble, which does not nucleate on a bench. Homogeneous nucleation
/// starts about where the amorphous solid saturates, 2.6 log units above
/// siderite's 10^-10.24 (R. Sengupta, N. J. Tosca, S. A. Robinson, accepted
/// manuscript, Geochemical controls on the elemental composition of siderite,
/// line 105). J. J. P. A. Mulders, D. J. Tobler and E. H. Oelkers (accepted
/// manuscript, UCL Discovery 10131249, Table 1) see turbidity after 6 min at
/// index 2.78 and after half a minute at 3.08, 25 °C. The heat is siderite's,
/// from the NBS tables.
const IRON_CARBONATE: &[u8] = b"
PHASES
FeCO3(fresh)
        FeCO3 = Fe+2 + CO3-2
        log_k -7.64
        delta_h -25.7 kJ
";

/// Copper(II) hydroxide as it falls from water. The databases have the aged
/// crystal (log K 8.64); while it is fresh, "for minutes to days", 9.36 describes
/// the solubility best, falling to the oxide's 7.6 with age (L. Hidmi and
/// M. Edwards, Environ. Sci. Technol. 1999, 33, 2607, doi:10.1021/es981121q,
/// abstract). The heat is that of wateq4f's crystal.
const COPPER_HYDROXIDE: &[u8] = b"
PHASES
Cu(OH)2(fresh)
        Cu(OH)2 + 2 H+ = Cu+2 + 2 H2O
        log_k 9.36
        delta_h -63.8 kJ
";

/// The same, in pitzer.dat's spelling; replaces its entry without a heat.
const BORIC_ACID_PITZER: &[u8] = b"
PHASES
Boric_acid
        B(OH)3 = B(OH)3
        log_k -0.03
        delta_h 22.0 kJ
";

/// The two hydrates soda crystallises as, below and above 35 C. pitzer.dat has
/// only the decahydrate, without a heat, so nothing held a warm or strong
/// solution to its saturation. Constants and heats as in the vendored sit.dat,
/// whose constants are those of the paper behind pitzer.dat: C. E. Harvie,
/// N. Moller and J. H. Weare, Geochim. Cosmochim. Acta 1984, 48, 723 (chemical
/// potentials read in C. E. Harvie's thesis, OSTI 6169450, Table 4).
const SODA_HYDRATES_PITZER: &[u8] = b"
PHASES
Natron
        Na2CO3:10H2O = CO3-2 + 2 Na+ + 10 H2O
        log_k -0.825
        delta_h 64.87 kJ
Thermonatrite
        Na2CO3:H2O = CO3-2 + 2 Na+ + H2O
        log_k 0.482
        delta_h -12.04 kJ
";

/// Ammonium and ammonia in concentrated brines; pitzer.dat has no nitrogen.
///
/// Ion pairs and ammonia terms: G. M. Marion et al., Icarus 2012, 220, 932,
/// Tables 1 and 3 (the latter after Clegg and Brimblecombe 1989), read in full.
/// Mixing terms: parameter list of the Extended AIM model, University of East
/// Anglia. The source's coefficients are linear in temperature up to 303 K; the
/// four temperature terms here follow that line and level off above it, because
/// the line itself makes hot ammonium sulfate dissolve without limit.
///
/// Ammonia's own constants are wateq4f's, so both databases share one dilute
/// limit; the critical point of the gas is phreeqc.dat's. The heats of
/// solution are from the NBS formation enthalpies. The solubility products of the chloride and the sulfate are those at
/// which this model saturates at the solubilities measured from 0 to 100 C
/// (Mulder, in A. Seidell, Solubilities, 2nd ed. 1919). The pairs of ammonium
/// with carbonate and borate are missing here, and mixtures made of
/// them stay on the other databases (`activity_range`). Limit: ammonia drives ammonium sulfate out more
/// strongly than this (D'Ans and Schreiner 1910, in Seidell).
const AMMONIUM_PITZER: &[u8] = b"
SOLUTION_MASTER_SPECIES
N          NH4+   0  14.0067  14.0067
N(-3)      NH4+   0  14.0067
SOLUTION_SPECIES
NH4+ = NH4+
        log_k 0
NH4+ = NH3 + H+
        log_k -9.252
        delta_h 12.48 kcal
PHASES
Salammoniac
        NH4Cl = NH4+ + Cl-
        delta_h 14.76 kJ
        -analytic 17.5412 -0.0221143 -2894.99
Mascagnite
        (NH4)2SO4 = 2 NH4+ + SO4-2
        delta_h 6.56 kJ
        -analytic 23.735 -0.0374007 -3737.51
Teschemacherite
        NH4HCO3 = NH4+ + HCO3-
        log_k 0.4
        delta_h 24.9 kJ
NH3(g)
        NH3 = NH3
        log_k 1.77
        delta_h -8.17 kcal
        -T_c 405.6; -P_c 111.3; -Omega 0.25
PITZER
-B0
  NH4+  Cl-  0.0522042 -278.658 -2.96007 0.0101451 -5.65469e-06
  NH4+  HCO3-  -0.038
  NH4+  SO4-2  0.0390901 6727.94 71.4683 -0.244945 0.000136527
-B1
  NH4+  Cl-  0.191352 58807.3 624.686 -2.14101 0.00119335
  NH4+  HCO3-  0.0700095 -23047.5 -244.825 0.839094 -0.000467693
  NH4+  SO4-2  0.664097 181891 1932.15 -6.62212 0.00369103
-C0
  NH4+  Cl-  -0.00301359 345.472 3.66981 -0.0125776 7.01051e-06
  NH4+  SO4-2  -0.000417656 -756.793 -8.03912 0.0275527 -1.53573e-05
-THETA
  NH4+  H+    -0.019
  NH4+  Na+    0.0044
  NH4+  Mg+2   0.0124
-PSI
  NH4+  H+    Cl-   -0.0091
  NH4+  H+    SO4-2 -0.02245
  NH4+  Na+   Cl-   -0.0031
  NH4+  Na+   SO4-2 -0.00326
  NH4+  Mg+2  Cl-   -0.0249
  NH4+  Mg+2  SO4-2 -0.0439
-LAMBDA
  NH3  NH3    0.014777 -21.12816 0 0 0 4665.1461
  NH3  Na+    0.031
  NH3  K+     0.0454
  NH3  Mg+2   -0.21
  NH3  Ca+2   -0.081
  NH3  Sr+2   -0.041
  NH3  Br-    -0.022
  NH3  OH-    0.103
  NH3  CO3-2  0.18
  NH3  SO4-2  0.14
";

/// Nitrate, phosphate, acetate, formate, citrate, iodide, fluoride,
/// thiocyanate, chlorate and perchlorate in concentrated brines; `pitzer.dat`
/// has none of them. Without them a pinch of any of these moved a
/// whole strong solution to a dilute-water dataset: potassium carbonate of 5
/// mol/kg went from pH 12.6 to 14.2 on a little citric acid.
///
/// Salts: P. M. May, D. Rowland, G. Hefter and E. Königsberger, J. Chem. Eng.
/// Data 2011, 56, 5066 (doi 10.1021/je2009329), as tabulated in the pyEQL
/// property database; the paper itself was not read. Its nitrates agree with
/// the list of the Extended AIM model (University of East Anglia) within 3 %
/// in the activity coefficient to 2 mol/kg. The nitrate mixing terms are that
/// list's. Citrates: fitted by `tools/fit_citrate_pitzer.py` to measured water
/// activities (`data/thermo/citrate-water-activity.csv`); the two acid salts
/// of potassium were not measured and take sodium's values. All hold for 25 C
/// and carry no temperature terms. Molecules of the other acids are ideal.
///
/// Ammonium bromide, which `pitzer.dat` also lacks, is from the same table.
/// The dilute constants are minteq.v4's, those of nitrate and fluoride
/// wateq4f's, so that the datasets share one dilute limit. Which mixtures may
/// use these is decided in `activity_range`.
const ADDED_ANIONS_PITZER: &[u8] = b"
SOLUTION_MASTER_SPECIES
N(5)       NO3-      0  14.0067
P          PO4-3     2  30.9738  30.9738
Acetate    Acetate-  1  59.045   59.045
Formate    Formate-  0  45.018   45.018
Citrate    Citrate-3 2  189.102  189.102
I          I-        0  126.9045 126.9045
F          F-        0  18.9984  18.9984
Thiocyanate Thiocyanate- 0 58.078 58.078
Chlorate   Chlorate- 0  83.4509  83.4509
Perchlorate Perchlorate- 0 99.4503 99.4503
SOLUTION_SPECIES
NH4+ + 3 H2O = NO3- + 10 H+ + 8 e-
        log_k -119.077
        delta_h 187.055 kcal
PO4-3 = PO4-3
        log_k 0
H+ + PO4-3 = HPO4-2
        log_k 12.375
        delta_h -15 kJ
2 H+ + PO4-3 = H2PO4-
        log_k 19.573
        delta_h -18 kJ
3 H+ + PO4-3 = H3PO4
        log_k 21.721
        delta_h -10.1 kJ
Acetate- = Acetate-
        log_k 0
H+ + Acetate- = H(Acetate)
        log_k 4.757
        delta_h 0.41 kJ
Formate- = Formate-
        log_k 0
H+ + Formate- = H(Formate)
        log_k 3.745
        delta_h 0.1674 kJ
Citrate-3 = Citrate-3
        log_k 0
H+ + Citrate-3 = H(Citrate)-2
        log_k 6.396
        delta_h 3.3472 kJ
2 H+ + Citrate-3 = H2(Citrate)-
        log_k 11.157
        delta_h 1.297 kJ
3 H+ + Citrate-3 = H3(Citrate)
        log_k 14.285
        delta_h -2.7614 kJ
I- = I-
        log_k 0
F- = F-
        log_k 0
Thiocyanate- = Thiocyanate-
        log_k 0
Chlorate- = Chlorate-
        log_k 0
Perchlorate- = Perchlorate-
        log_k 0
H+ + F- = HF
        log_k 3.18
        delta_h 3.18 kcal
        -analytical -2.033 0.012645 429.01 0 0
H+ + 2 F- = HF2-
        log_k 3.76
        delta_h 4.55 kcal
PITZER
-B0
  NH4+   Br-          0.05921
  H+     I-           0.2242
  Li+    I-           0.1903
  Na+    I-           0.1261
  K+     I-           0.06468
  NH4+   I-           0.05671
  Mg+2   I-           0.4944
  Ca+2   I-           0.4301
  Sr+2   I-           0.3889
  Ba+2   I-           0.4008
  Na+    Thiocyanate- 0.1048
  K+     Thiocyanate- 0.04159
  K+     Chlorate-    -0.09346
  H+     Perchlorate- 0.1813
  Li+    Perchlorate- 0.1966
  Na+    Perchlorate- 0.0185
  NH4+   Perchlorate- 0.005579
  Mg+2   Perchlorate- 0.4956
  Ca+2   Perchlorate- 0.4638
  Sr+2   Perchlorate- 0.4401
  Ba+2   Perchlorate- 0.3309
  Na+    F-           0.02109
  K+     F-           0.08286
  H+     NO3-      0.111
  Li+    NO3-      0.1343
  Na+    NO3-      0.003614
  K+     NO3-     -0.07733
  NH4+   NO3-     -0.01709
  Mg+2   NO3-      0.3405
  Ca+2   NO3-      0.1683
  Sr+2   NO3-      0.1022
  Ba+2   NO3-     -0.06464
  Na+    PO4-3     0.139
  K+     PO4-3     0.3422
  Na+    HPO4-2   -0.02266
  K+     HPO4-2    0.043
  Na+    H2PO4-   -0.05135
  K+     H2PO4-   -0.1231
  Li+    Acetate-  0.1081
  Na+    Acetate-  0.1382
  K+     Acetate-  0.1556
  Na+    Formate-  0.07486
  Na+    Citrate-3 0.2743
  K+     Citrate-3 0.3001
  Na+    H(Citrate)-2 0.0611
  K+     H(Citrate)-2 0.0611
  Na+    H2(Citrate)- -0.0347
  K+     H2(Citrate)- -0.0347
-B1
  NH4+   Br-          0.2153
  H+     I-           0.4685
  Li+    I-           0.478
  Na+    I-           0.317
  K+     I-           0.3112
  NH4+   I-           0.2893
  Mg+2   I-           1.834
  Ca+2   I-           1.878
  Sr+2   I-           2.001
  Ba+2   I-           1.881
  Na+    Thiocyanate- 0.3242
  K+     Thiocyanate- 0.2291
  K+     Chlorate-    0.2435
  H+     Perchlorate- 0.276
  Li+    Perchlorate- 0.4182
  Na+    Perchlorate- 0.286
  NH4+   Perchlorate- -0.1015
  Mg+2   Perchlorate- 2.097
  Ca+2   Perchlorate- 1.716
  Sr+2   Perchlorate- 1.456
  Ba+2   Perchlorate- 1.729
  Na+    F-           0.2183
  K+     F-           0.2004
  H+     NO3-      0.3805
  Li+    NO3-      0.3339
  Na+    NO3-      0.2062
  K+     NO3-      0.04925
  NH4+   NO3-      0.09198
  Mg+2   NO3-      1.672
  Ca+2   NO3-      1.65
  Sr+2   NO3-      1.54
  Ba+2   NO3-      0.8598
  Na+    PO4-3     5.419
  K+     PO4-3     5.452
  Na+    HPO4-2    1.249
  K+     HPO4-2    1.147
  Na+    H2PO4-    0.05496
  K+     H2PO4-    0.09124
  Li+    Acetate-  0.257
  Na+    Acetate-  0.3317
  K+     Acetate-  0.3328
  Na+    Formate-  0.3067
  Na+    Citrate-3 5.4
  K+     Citrate-3 6.5896
  Na+    H(Citrate)-2 1.2
  K+     H(Citrate)-2 1.2
  Na+    H2(Citrate)- 0.05
  K+     H2(Citrate)- 0.05
-C0
  NH4+   Br-          -0.00379
  H+     I-           0.004286
  Li+    I-           0.00554
  Na+    I-           0.00026
  K+     I-           -0.00213
  NH4+   I-           -0.00311
  Mg+2   I-           0.00733
  Ca+2   I-           0.001749
  Sr+2   I-           0.006908
  Ba+2   I-           -0.00843
  Na+    Thiocyanate- -0.0018
  K+     Thiocyanate- -0.00254
  K+     Chlorate-    -0.00176
  H+     Perchlorate- 0.006718
  Li+    Perchlorate- 0.000636
  Na+    Perchlorate- 0.002029
  NH4+   Perchlorate- -0.00635
  Mg+2   Perchlorate- 0.009471
  Ca+2   Perchlorate- -0.00706
  Sr+2   Perchlorate- -0.01511
  Ba+2   Perchlorate- -0.01883
  Na+    F-           -0.001
  K+     F-           0.000505
  H+     NO3-     -0.00424
  Li+    NO3-     -0.00433
  Na+    NO3-     -0.0000518
  K+     NO3-      0.005547
  NH4+   NO3-      0.000419
  Mg+2   NO3-     -0.00901
  Ca+2   NO3-     -0.00687
  Sr+2   NO3-     -0.00732
  Ba+2   NO3-      0.04046
  Na+    PO4-3    -0.04454
  K+     PO4-3    -0.09154
  Na+    HPO4-2    0.00752
  K+     HPO4-2    0.001486
  Na+    H2PO4-    0.007441
  K+     H2PO4-    0.02453
  Li+    Acetate- -0.0042
  Na+    Acetate- -0.00496
  K+     Acetate- -0.00533
  Na+    Formate- -0.00327
  Na+    Citrate-3 -0.0275
  K+     Citrate-3 -0.0186
-THETA
  NO3-   SO4-2     0.0926
  NO3-   Cl-       0.016
-PSI
  H+     NH4+  NO3-  -0.01
  H+     Na+   NO3-  -0.003
  H+     K+    NO3-  -0.01
  Na+    K+    NO3-  -0.0012
  SO4-2  NO3-  Na+    0.0066
  SO4-2  NO3-  K+    -0.0046
  NO3-   Cl-   Na+   -0.006
  NO3-   Cl-   K+    -0.006
  NO3-   Cl-   Ca+2  -0.017
-LAMBDA
  NH3  NO3-  -0.01
  H3(Citrate) H3(Citrate) 0.0731
  H3(Citrate) Na+ 0.0439
  H3(Citrate) NO3- -0.0273
  H3(Citrate) SO4-2 -0.0581
";

pub fn append_pitzer(database: &[u8]) -> Vec<u8> {
    insert_before_end(
        database,
        &[
            BORIC_ACID_PITZER,
            SODA_HYDRATES_PITZER,
            AMMONIUM_PITZER,
            ADDED_ANIONS_PITZER,
            OXIDANTS_PITZER,
            SILICA_GEL,
        ],
    )
}

/// Chromate, nitrite and the two hexacyanoferrates in concentrated brines.
/// Without them 0.02 mol/kg of potassium chromate moved strong potash to a
/// dataset for dilute water, 2 pH units and 38 degrees away.
///
/// Salts: May et al. 2011 as tabulated in pyEQL, see [`ADDED_ANIONS_PITZER`].
/// Protonations and heats are minteq.v4's (chromate, nitrite) and those of
/// `shipped-complex-borrows-minteq.dat` (hexacyanoferrates) and
/// `shipped-complex-borrows.dat` (nitrous acid); their ion pairs
/// with sodium and potassium stay out, being part of the coefficients.
const OXIDANTS_PITZER: &[u8] = b"
SOLUTION_MASTER_SPECIES
Cr         CrO4-2    1  Cr       51.996
Cr(6)      CrO4-2    1  Cr
N(3)       NO2-      0  14.0067
Ferrocyanide Ferrocyanide-4 0 211.95 211.95
Ferricyanide Ferricyanide-3 0 211.95 211.95
SOLUTION_SPECIES
CrO4-2 = CrO4-2
        log_k 0
CrO4-2 + H+ = HCrO4-
        log_k 6.51
        delta_h 2 kJ
CrO4-2 + 2 H+ = H2CrO4
        log_k 6.4188
        delta_h 39 kJ
2 CrO4-2 + 2 H+ = Cr2O7-2 + H2O
        log_k 14.56
        delta_h -15 kJ
CrO4-2 + Cl- + 2 H+ = CrO3Cl- + H2O
        log_k 7.3086
        delta_h 0 kJ
CrO4-2 + SO4-2 + 2 H+ = CrO3SO4-2 + H2O
        log_k 8.9937
        delta_h 0 kJ
NH4+ + 2 H2O = NO2- + 8 H+ + 6 e-
        log_k -90.507
        delta_h 143.295 kcal
NO2- + H+ = HNO2
        log_k 3.2206
        delta_h -14.782 kJ
Ferrocyanide-4 = Ferrocyanide-4
        log_k 0
H+ + Ferrocyanide-4 = H(Ferrocyanide)-3
        log_k 4.31
2 H+ + Ferrocyanide-4 = H2(Ferrocyanide)-2
        log_k 6.71
Ferricyanide-3 = Ferricyanide-3
        log_k 0
PITZER
-B0
  Na+    CrO4-2         0.06437
  K+     CrO4-2         0.0758
  Li+    NO2-           0.1283
  Na+    NO2-           0.05978
  K+     NO2-           0.01526
  K+     Ferrocyanide-4 0.6452
  K+     Ferricyanide-3 0.3531
-B1
  Na+    CrO4-2         1.544
  K+     CrO4-2         1.177
  Li+    NO2-           0.382
  Na+    NO2-           0.144
  K+     NO2-           0.007462
  K+     Ferrocyanide-4 8.844
  K+     Ferricyanide-3 3.903
-C0
  Na+    CrO4-2         0.009028
  K+     CrO4-2         -0.00079
  Li+    NO2-           -0.00447
  Na+    NO2-           -0.00422
  K+     NO2-           -0.00078
  K+     Ferrocyanide-4 -0.1768
  K+     Ferricyanide-3 -0.05288
";

/// Acids of which a brine may hold a little, with the constants they have on
/// minteq.v4 (oxalate: [`OXALATE`], [`OXALATE_CITED`]; iodate: `lib.rs`).
/// No interaction coefficients are known for them, so `activity_range` lets
/// them in up to 0.1 mol/kg: the brine keeps the model made for it, and only
/// the split of the small acid itself is approximate.
pub const TRACE_ACIDS_PITZER: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Oxalate   Oxalate-2   2   88.018   88.018
    Tartarate Tartarate-2 0  148.072  148.072
    Iodate    Iodate-     0  174.9026 174.9026
    S(-2)     H2S         0  32.064
SOLUTION_SPECIES
    SO4-2 + 10 H+ + 8 e- = H2S + 4 H2O
        log_k 40.644
        delta_h -65.44 kcal
    H2S = HS- + H+
        log_k -6.994
        delta_h 5.3 kcal
    HS- = S-2 + H+
        log_k -17.3
        delta_h 49.4 kJ
    Oxalate-2 = Oxalate-2
        log_k 0
    H+ + Oxalate-2 = H(Oxalate)-
        log_k 4.266
        delta_h 6.7 kJ
    2 H+ + Oxalate-2 = H2(Oxalate)
        log_k 5.667
        delta_h 7.4 kJ
    Tartarate-2 = Tartarate-2
        log_k 0
    H+ + Tartarate-2 = H(Tartarate)-
        log_k 4.366
        delta_h -0.7531 kJ
    2 H+ + Tartarate-2 = H2(Tartarate)
        log_k 7.402
        delta_h -3.6819 kJ
    Iodate- = Iodate-
        log_k 0
    H+ + Iodate- = H(Iodate)
        log_k 0.806
        delta_h 9.868 kJ
";

/// Append before the final END; bytes after END are not read by PHREEQC.
pub fn append_to(database: &[u8]) -> Vec<u8> {
    insert_before_end(
        &super::hydroxide_heats::complete(database),
        &[
            EXTENSION,
            COPPER_AMMINES,
            ZINC_AMMINES,
            BORROWED,
            BORIC_ACID,
            IRON_CARBONATE,
            COPPER_HYDROXIDE,
            AMMONIUM_HYDROGENCARBONATE,
            SILICA_GEL,
        ],
    )
}

/// The minteq.v4-only borrows (after [`append_to`]).
pub fn append_minteq_borrows(database: &[u8]) -> Vec<u8> {
    insert_before_end(
        database,
        &[
            BORROWED_MINTEQ,
            NICKEL_AMMINES,
            OXALATE,
            OXALATE_CITED,
            AROMATIC_ACIDS,
            PHENOLS_AND_ANILINE,
            SULFITE_SOLIDS,
        ],
    )
}

pub(crate) fn insert_before_end(database: &[u8], blocks: &[&[u8]]) -> Vec<u8> {
    let insert_at = super::databases::find_last_end(database).unwrap_or(database.len());
    let mut bytes =
        Vec::with_capacity(database.len() + blocks.iter().map(|b| b.len() + 1).sum::<usize>());
    bytes.extend_from_slice(&database[..insert_at]);
    for block in blocks {
        bytes.push(b'\n');
        bytes.extend_from_slice(block);
    }
    bytes.extend_from_slice(&database[insert_at..]);
    bytes
}

/// True only at the measured reference temperature (numerical tolerance, not
/// an invented experimental validity interval).
pub fn temperature_covered(temperature_k: f64) -> bool {
    temperature_k.is_finite() && (temperature_k - REFERENCE_TEMPERATURE_K).abs() < 1e-8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_aliases_are_exact_and_preserve_reference_coverage() {
        for (native, physical) in [
            ("Thiocyanate-", "SCN-"),
            ("Fe(Thiocyanate)+2", "Fe(SCN)+2"),
            ("Fe(Thiocyanate)2+", "Fe(SCN)2+"),
        ] {
            assert_eq!(native_to_physical(native), physical);
            assert_eq!(native_to_physical(physical), physical);
            assert_eq!(
                uses_reference_complexes(native),
                uses_reference_complexes(physical)
            );
        }
        for name in ["Fe(SCN)+2", "Fe(SCN)2+", "Cu(NH3)4+2"] {
            assert!(uses_reference_complexes(name));
        }
        for name in [
            "Thiocyanate",
            "SCN-",
            "Fe(Thiocyanate)3",
            "XThiocyanate-",
            "Cu+2",
        ] {
            assert_eq!(native_to_physical(name), name);
            assert!(!uses_reference_complexes(name));
        }
    }

    /// g per 100 g of water: Mulder, in A. Seidell, Solubilities, 2nd ed. 1919.
    #[cfg(feature = "engine")]
    #[test]
    fn ammonium_salts_saturate_where_they_were_measured() {
        type Row = (&'static str, f64, [(f64, f64); 5]);
        let cases: [Row; 2] = [
            (
                "Salammoniac",
                53.49,
                [
                    (0., 29.4),
                    (20., 37.2),
                    (40., 45.8),
                    (60., 55.2),
                    (100., 77.3),
                ],
            ),
            (
                "Mascagnite",
                132.14 / 2.0,
                [
                    (0., 70.6),
                    (20., 75.4),
                    (40., 81.),
                    (60., 88.),
                    (100., 103.3),
                ],
            ),
        ];
        let database = crate::databases::pitzer();
        for (phase, grams_per_nitrogen, points) in cases {
            for (celsius, measured) in points {
                let mut engine = crate::Phreeqc::with_database(database).unwrap();
                engine
                    .run(&format!(
                        "SOLUTION 1\n temp {celsius}\nEQUILIBRIUM_PHASES 1\n {phase} 0 20\n\
                         SELECTED_OUTPUT\n -reset false\n -totals N(-3)\nEND\n"
                    ))
                    .unwrap();
                let rows = engine.selected_output();
                let molality: f64 = rows
                    .last()
                    .and_then(|row| row.iter().rev().find_map(|cell| cell.trim().parse().ok()))
                    .expect("a number");
                let grams = molality * grams_per_nitrogen / 10.0;
                assert!(
                    (grams / measured - 1.0).abs() < 0.03,
                    "{phase} at {celsius} C: {grams:.1} g, measured {measured}"
                );
            }
        }
    }

    #[test]
    fn extension_precedes_end_and_claims_no_heat_for_the_usbm_complexes() {
        for ending in ["END\n", "END", "  END\r\n"] {
            let source = format!("SOLUTION_SPECIES\nH+ = H+\n log_k 0\n{ending}");
            let text = String::from_utf8(append_to(source.as_bytes())).unwrap();
            assert!(text.find("Cu(NH3)4+2").unwrap() < text.rfind("END").unwrap());
            assert!(!String::from_utf8_lossy(EXTENSION).contains("delta_h"));
            let stated: usize = [
                COPPER_AMMINES,
                ZINC_AMMINES,
                BORROWED,
                BORIC_ACID,
                IRON_CARBONATE,
                COPPER_HYDROXIDE,
                AMMONIUM_HYDROGENCARBONATE,
                SILICA_GEL,
            ]
            .iter()
            .map(|block| String::from_utf8_lossy(block).matches("delta_h").count())
            .sum();
            assert_eq!(text.matches("delta_h").count(), stated);
        }
        assert!(temperature_covered(298.15));
        for t in [298.0, 300.0, f64::NAN, f64::INFINITY] {
            assert!(!temperature_covered(t));
        }
    }
}
