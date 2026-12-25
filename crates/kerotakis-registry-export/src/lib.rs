//! Build-only conversion of the handwritten seed registry into DATA-001's
//! reviewable source-record contract.
//!
//! This crate is intentionally not a dependency of any simulation or app
//! crate. Its output remains an oracle-side review artefact until each legacy
//! provenance statement has been cleared into the runtime source lane.

use std::collections::{BTreeMap, BTreeSet};

use kerotakis_core::{
    heat_capacity::CpForm,
    i18n::Locale,
    species::{Colour, Phase as LegacyPhase, SpeciesData, REGISTRY},
    spectrum::BAND_NM,
    stoich::parse_formula,
};
use kerotakis_data::{
    Applicability, CompositionRecord, CultureMetabolism, Dimension, ElementAmount, Evidence,
    FractionRange, HeatCapacityForm, HeatCapacityInterval, HeatCapacityPolynomialRecord,
    IdentityRecord, Interval, MaterialBasis, MaterialComponent, MaterialConfidence,
    MaterialExpansionPolicy, MaterialGeometry, MaterialPhysicalForm, MaterialRecipe, MaterialRole,
    Method, ModelParameterRecord, ModelSubject, NumericRecord, OpticalRecord, Phase, PhaseProperty,
    PhaseThermodynamicRecord, PieceShape, RegistryDocument, SourceLane, SourceRecord,
    SpectralSample, Uncertainty, Unit,
};

const IMPORT_METHOD: &str = "verbatim export from kerotakis_core::species::REGISTRY";

/// IUPAC/CIAAW 2021 standard atomic weights, written as the interval each
/// entry actually is.
///
/// Every species citation in this registry that carries a molar mass says
/// the same thing — "M from IUPAC/CIAAW 2021 atomic weights" — and until
/// 2026-09-15 not one of those records said what that implied about its own
/// precision. It implies something specific and published. For an element
/// whose isotopic composition varies measurably between normal terrestrial
/// materials, CIAAW does not publish a value with an error bar at all: it
/// publishes an INTERVAL, and the number everyone quotes is a conventional
/// representative of it. Hydrogen, carbon, oxygen and chlorine are four such
/// elements. Sodium is mononuclidic and gets a value with a stated
/// uncertainty instead — 22.98976928(2) — written here as the interval that
/// uncertainty describes, so one propagation rule covers both without
/// pretending the two are the same kind of claim.
///
/// THIS TABLE IS THE UNIT OF PURCHASE. Five rows are here because they are
/// the elements the colligative family needs: H, C and O for water and
/// sucrose, Na and Cl for the brine. The reach of the pass is then whatever
/// those five rows happen to cover, and that is MEASURED in
/// `docs/registry-uncertainty-and-measurement.md` rather than estimated.
/// Adding an element is one row, and the schema validator checks every molar
/// mass the new row reaches, so extending this table cannot quietly attach a
/// band that excludes the value it is attached to.
///
/// `(element, lower, upper)` in g/mol.
const ATOMIC_WEIGHT_INTERVALS: &[(&str, f64, f64)] = &[
    ("C", 12.0096, 12.0116),
    ("Cl", 35.446, 35.457),
    ("H", 1.00784, 1.00811),
    ("Na", 22.989_769_26, 22.989_769_30),
    ("O", 15.999_03, 15.999_77),
];

/// Molar mass of an electron, g/mol. CODATA knows it to a relative 1e-10,
/// which is far below anything the table above resolves, so it enters as a
/// constant rather than as a sixth interval.
const ELECTRON_MOLAR_MASS: f64 = 0.000_548_579_909;

/// What a molar mass with a propagated interval claims about itself.
const MOLAR_MASS_METHOD: &str = "sum of the IUPAC/CIAAW 2021 standard atomic weights over the formula unit. The interval is CIAAW's own - the isotopic variation of normal terrestrial materials, which is a spread across real samples rather than an error in anybody's measurement - propagated through the same sum by interval arithmetic and not in quadrature, and widened by one electron mass per unit of charge because this registry stores the formula sum rather than the ion mass. NOTHING HERE IS MEASURED AND NOTHING MEASURED IS CLAIMED: the atomic weights are measured, by CIAAW's cited evaluations and not by this project, and the sum is arithmetic. The validator requires the value to lie inside the interval, so this record is checked by the claim it carries";

/// Molar masses this pass deliberately does NOT give a propagated interval,
/// and why.
///
/// A skip here is DECLARED rather than silent. `molar_mass_interval` refuses
/// to attach an interval that excludes its own value and refuses just as
/// firmly to widen one until it fits, so a value outside its own derivation
/// fails the export unless it is named below. That is the point: the
/// propagation is a check as well as a claim, and these five rows are what
/// the check found on the day it was written.
///
/// None of them is repaired here. Sourcing a number and changing one are
/// separate decisions — the rule this registry already applies to the
/// dissolution tranche's KMnO4 and NaHCO3 rows — and rounding 34.01 up to
/// 34.0147 would be the second decision taken quietly under cover of the
/// first.
const MOLAR_MASS_INTERVAL_DECLINED: &[(&str, &str)] = &[
    (
        "H2O2",
        "34.01 against a propagated [34.013740, 34.015760]. Quoted to four \
         significant figures where the derivation carries six, so the stored \
         value sits 0.0037 g/mol BELOW the lowest molar mass hydrogen \
         peroxide can have. Not a typo and not a different substance: a \
         rounding coarser than the quantity it rounds, which is exactly what \
         a propagated interval is good at finding and exactly what a record \
         cannot claim a band for.",
    ),
    (
        "O2",
        "31.998 against [31.998060, 31.999540]. The same finding as H2O2 and \
         six times smaller: 6e-5 g/mol below the interval, a fifth of the \
         last digit quoted.",
    ),
    (
        "Na+",
        "22.99 against [22.989220, 22.989770]. The same finding again, in \
         the other direction, and the sharpest case because sodium is \
         mononuclidic: CIAAW knows its atomic weight to 2e-8, so the interval \
         here is almost entirely the electron allowance, and 22.99 is two \
         decimal places where the derivation supports seven.",
    ),
    (
        "catalase",
        "240000 g/mol against a formula of `C`. The formula is a placeholder \
         for a protein this bench counts but does not build, so the molar \
         mass is the protein's and the formula is not its derivation. No \
         interval propagated from a single carbon says anything about it.",
    ),
    (
        "amylase",
        "55000 g/mol against a formula of `C`. As catalase: a placeholder \
         formula, and a molar mass that does not come from it.",
    ),
    (
        "casein",
        "20000 g/mol against a placeholder formula of `C`. A polydisperse \
         milk protein has no single molecular formula; the macromolecular \
         dose mass is editorial and does not come from one carbon atom.",
    ),
];
const LEGACY_LICENCE: &str = "LicenseRef-Kerotakis-Legacy-Provenance-Review-Required";
const ISOPROPANOL_SOURCE: &str = "us-federal/isopropanol-chris";
const ISOPROPANOL_CITATION: &str = "PubChem CID 3776 identity crosswalk plus U.S. Coast Guard CHRIS isopropanol liquid density (0.785 at 68 F) and liquid heat capacity (0.605 BTU/lb-F at 70 F); molar heat capacity converted to SI; retrieved 2026-08-27";
const SUCROSE_SOURCE: &str = "kerotakis/sucrose-teaching-properties-v1";
const SUCROSE_CITATION: &str = "PubChem CID 5988 identity crosswalk; Kerotakis room-temperature teaching approximations: crystal density 1.59 g/mL, conservative aqueous solubility 200 g/100 mL water, and 484 J/(mol.K) solid heat capacity estimated by Kopp's rule. These are explicit editorial parameters, not redistributed NIST SRD data; retrieved 2026-08-27";
const IRON_III_OXIDE_SOURCE: &str = "us-federal/nasa-cea-hematite";
const IRON_III_OXIDE_CITATION: &str = "PubChem CID 14833 identity crosswalk; NASA CEA thermo.inp Fe2O3(cr) record cites Pankratz (1983) for hematite thermochemistry. Room-temperature density 5.24 g/mL and reddish-brown appearance are explicit teaching properties; retrieved 2026-08-27";
const EPSOMITE_SOURCE: &str = "us-federal/usgs-epsomite";
const EPSOMITE_CITATION: &str = "PubChem CID 24843 identity crosswalk for magnesium sulfate heptahydrate; USGS PHREEQC wateq4f.dat Epsomite phase supplies MgSO4:7H2O dissolution stoichiometry. Density 1.68 g/mL and 360 J/(mol.K) heat capacity are explicit room-temperature teaching approximations; dissolution enthalpy remains unclaimed; retrieved 2026-08-27";
/// EXP-33, re-sourced 2026-11-11 (reviewed-transition-points lane).
/// Transition temperatures get their own source record rather than riding
/// each species' molar-mass citation, because the melting-point apparatus
/// prints THIS line and a reader who wants to check the number must land
/// on the measurement it came from. The withdrawn editorial tranche
/// `kerotakis/phase-transitions-v1` is gone: every species now has one
/// `literature/transition-points/<species>` record naming the primary
/// measurement (with DOI) or public-domain government table behind each of
/// its values, and a species nobody could source carries no value at all.
/// The citations live in one reviewed data file so that the exporter and
/// `tools/transition_point_coverage.py` read the same text.
const TRANSITION_SOURCES_JSON: &str =
    include_str!("../../../data/registry/transition-points-reviewed-20261111.json");

/// `(species, source id, citation, licence, origin, revision, retrieved)`
/// for every reviewed transition row, in file order.
fn transition_sources() -> Vec<[String; 7]> {
    let doc: serde_json::Value = serde_json::from_str(TRANSITION_SOURCES_JSON)
        .expect("transition-points-reviewed-20261111.json parses");
    let field = |row: &serde_json::Value, name: &str| -> String {
        row[name]
            .as_str()
            .unwrap_or_else(|| panic!("transition source row lacks `{name}`: {row}"))
            .to_string()
    };
    doc["rows"]
        .as_array()
        .expect("`rows` array")
        .iter()
        .map(|row| {
            [
                field(row, "species"),
                field(row, "source_id"),
                field(row, "citation"),
                field(row, "licence"),
                field(row, "origin"),
                field(row, "revision"),
                field(row, "retrieved"),
            ]
        })
        .collect()
}

/// The reviewed source id behind a species' transition values.
fn transition_source_id(species: &str) -> Result<String, String> {
    transition_sources()
        .into_iter()
        .find(|row| row[0] == species)
        .map(|row| row[1].clone())
        .ok_or_else(|| {
            format!(
                "{species}: carries transition temperatures but has no reviewed source row in \
                 data/registry/transition-points-reviewed-20261111.json"
            )
        })
}
const CHALCANTHITE_SOURCE: &str = "us-federal/usgs-chalcanthite";
/// The dissolution enthalpies get their own source record for the same
/// reason the transition temperatures do: an enthalpy of dissolution is a
/// different claim with a different origin from a molar mass, and a heat
/// balance built on it will print it. Three of the seventeen used to ride a
/// species citation that did not mention them at all.
const DISSOLUTION_SOURCE: &str = "kerotakis/dissolution-enthalpies-v1";
const DISSOLUTION_CITATION: &str = "Kerotakis curated dissolution-enthalpy tranche v1: molar enthalpy of dissolution in water at 298.15 K and infinite dilution, in kJ/mol, positive = endothermic. These values used to ride each species' molar-mass citation, which for three of them said nothing about the enthalpy at all; they are separated here for the same reason the phase-transition tranche was, because an enthalpy of dissolution is a different claim with a different origin from a molar mass, and a heat balance built on it will print it. Fourteen of the seventeen values are consistent with the difference of the standard formation enthalpies commonly tabulated for the aqueous ions and the solid; each row's own `notes` field states that arithmetic explicitly so a reviewer can check it rather than take it on trust. Four of those rows already carried their derivation or a CRC Handbook 97th ed. citation in the species' own provenance line (KOH, NH4Cl, Na2SO4, NH4NO3, plus the NBS/Wagman derivations recorded for ZnSO4 and Pb(NO3)2) and are unchanged in substance. TWO ROWS ARE UNRESOLVED AND ARE NOT SILENTLY FIXED HERE: potassium permanganate's +16.2 kJ/mol reproduces from nothing the reviewer could find and is roughly 27 kJ/mol away from the commonly tabulated heat of solution near +43.6, which is not a sign, unit or hydrate difference; sodium bicarbonate's +16.7 matches neither the formation-enthalpy difference (about +18.7) nor the commonly tabulated figure (about +17.5). Both values are LEFT AS THEY STAND, because changing a number is a separate decision from sourcing one, and both are flagged by name for that decision. The vendored PHREEQC databases were checked as a candidate source and are deliberately NOT cited: Halite's delta_h is 3.84 kJ in wateq4f.dat and 3.7 kJ in minteq.v4.dat against this table's 3.88; Thenardite's is -2.39 kJ and -9.12 kJ in the two files, which disagree with each other; Portlandite's dissolution is written with two protons so its delta_h is the enthalpy of a different reaction entirely; and Chalcanthite is the pentahydrate while this table's copper sulfate is anhydrous. Where a database row IS the better source for a future value it should be cited as the file and reaction line, and none of these seventeen is that case. As with the phase-transition tranche, this is NOT a transcription from a positively identified copy of any single handbook edition, and no edition-level provenance is claimed. THE TWO INTENDED PRIMARY REFERENCES THIS LINE NAMED ARE NOT EQUIVALENT AND ARE NO LONGER TREATED AS IF THEY WERE. The NBS/Wagman 1982 tables (NBS Technical Note 270 / J. Phys. Chem. Ref. Data 11 Suppl. 2) are a United States Government work and carry no avoid-row problem, and the fourteen rows whose `notes` field shows the formation-enthalpy arithmetic rest on them and are unaffected. The CRC Handbook of Chemistry and Physics, 97th ed. is on PLAN.md's commercial row, and the three rows that rest on it alone - KOH, NH4Cl and Na2SO4, each named in its own note - lose that support here rather than keep it. NO PRIMARY REFERENCE IS CLAIMED FOR THESE VALUES, AND THE ONE THIS LINE USED TO NAME HAS BEEN WITHDRAWN. PLAN.md's provenance audit puts the CRC Handbook of Chemistry and Physics on the commercial row and the NIST WebBook and JANAF-online on the do-not-redistribute row, and states the remedy for an avoid-row source: the claim stops and the prose stays as commentary. Naming a reference the project may not ship from as the source behind a shipped number is a claim, not a citation, and so is saying the number agrees with it. Both are gone. What a row here needs and does not have is its own primary measurement with a DOI, in the shape `literature/hartley-campbell-iodine-water` already uses in this registry; a cleared vendored source such as vendor/nasa-cea/thermo.inp is the acceptable second choice. Until a row has one of those it is supported by this paragraph and nothing else. Withdrawn 2026-09-13. Compiled 2026-09-05";
const DISSOLUTION_METHOD: &str = "curated dissolution-enthalpy tranche; the row's own note states the arithmetic or the handbook the value is claimed from, and flags it where neither holds";
/// Per-row provenance: the arithmetic a reviewer can check, or the reason
/// there is none. Keyed by registry species key; a value without a row here
/// exports no note, which is a state the tranche does not currently have.
const DISSOLUTION_NOTES: &[(&str, &str)] = &[
    ("NaCl", "+3.88 kJ/mol. Consistent with the difference of the commonly tabulated standard formation enthalpies: Na+(aq) about -240.1 and Cl-(aq) about -167.2 against NaCl(s) about -411.2 kJ/mol. Not the vendored Halite delta_h, which is 3.84 kJ in wateq4f.dat and 3.7 kJ in minteq.v4.dat."),
    ("AgNO3", "+22.6 kJ/mol. Consistent with Ag+(aq) about +105.6 and NO3-(aq) about -207.4 against AgNO3(s) about -124.4 kJ/mol. The species' own citation did not mention this value at all before this tranche."),
    ("AgIO3", "+55.2 kJ/mol: NBS Technical Note 270-4 (1969), table 37(4), aqueous standard state -27.7 against the crystal at -40.9 kcal/mol."),
    ("AgCl", "+65.7 kJ/mol, and this is a lattice-to-ion enthalpy rather than anything a beaker measures: silver chloride is insoluble, so no bench observation corresponds to it. Consistent with Ag+(aq) about +105.6 and Cl-(aq) about -167.2 against AgCl(s) about -127.0 kJ/mol. The species' own citation did not mention this value at all before this tranche."),
    ("Ca(OH)2", "-16.7 kJ/mol. Consistent with Ca+2(aq) about -542.8 and two OH-(aq) at about -230.0 against Ca(OH)2(s) about -986.1 kJ/mol. Deliberately NOT the vendored Portlandite delta_h: PHREEQC writes that dissolution with two protons, so its -31 kcal (wateq4f.dat) / -128.62 kJ (minteq.v4.dat) is the enthalpy of a different reaction."),
    ("NaOH", "-44.5 kJ/mol, the exotherm a lye solution actually shows. Consistent with Na+(aq) about -240.1 and OH-(aq) about -230.0 against NaOH(s) about -425.6 kJ/mol."),
    ("NaOAc", "-17.3 kJ/mol. Consistent with Na+(aq) about -240.1 and CH3COO-(aq) about -486.0 against NaOAc(s) about -708.8 kJ/mol."),
    ("NaHCO3", "+16.7 kJ/mol, UNRESOLVED. The formation-enthalpy difference gives about +18.7 and the commonly tabulated heat of solution is about +17.5, so this value matches neither. It is left as it stands rather than replaced, because sourcing a number and changing it are separate decisions; a reviewer should settle this row."),
    ("KCl", "+17.2 kJ/mol. Consistent with K+(aq) about -252.4 and Cl-(aq) about -167.2 against KCl(s) about -436.7 kJ/mol."),
    ("CaCl2", "-82.8 kJ/mol for the ANHYDROUS salt, which is what this registry entry is. Consistent to within the spread of tabulated solid enthalpies with Ca+2(aq) about -542.8 and two Cl-(aq) at about -167.2 against CaCl2(s) about -795 to -796 kJ/mol. The dihydrate and hexahydrate sold as road salt dissolve far less exothermically, and neither is this row."),
    ("CuSO4", "-73.1 kJ/mol for the ANHYDROUS salt. Consistent with Cu+2(aq) about +64.8 and SO4-2(aq) about -909.3 against CuSO4(s) about -771.4 kJ/mol. The vendored Chalcanthite delta_h is not this number and is not meant to be: that phase is the pentahydrate, which dissolves endothermically."),
    ("KMnO4", "+16.2 kJ/mol, UNRESOLVED AND PROBABLY WRONG. The formation-enthalpy difference gives about +43 and the commonly tabulated heat of solution is about +43.6 kJ/mol; the gap is not a sign error, a unit error or a hydrate difference. The value is LEFT AS IT STANDS because changing a number is a separate decision from sourcing one, and this row is flagged for that decision as loudly as a data field can flag anything."),
    ("ZnSO4", "-80.4 kJ/mol, derived in the species' own citation from NBS/Wagman 1982 formation enthalpies: ZnSO4(s) -982.8, Zn+2(aq) -153.9, SO4-2(aq) -909.3 kJ/mol. Unchanged in substance by this tranche; recorded here so the row carries its own source."),
    ("Pb(NO3)2", "+35.4 kJ/mol, derived in the species' own citation from NBS/Wagman 1982 formation enthalpies: Pb(NO3)2(s) -451.9, Pb+2(aq) -1.7, NO3-(aq) -207.4 kJ/mol. Unchanged in substance by this tranche."),
    ("KOH", "-57.6 kJ/mol. THE HANDBOOK CITATION THIS ROW CARRIED IS WITHDRAWN (2026-09-13): the CRC Handbook is on PLAN.md's commercial row and may not stand behind a shipped number. What survives is the check anyone can run, and it is the row's whole support: the value is consistent with K+(aq) about -252.4 and OH-(aq) about -230.0 against KOH(s) about -424.8 kJ/mol, formation enthalpies that come from the NBS/Wagman 1982 tables, which are a United States Government work. The arithmetic is the citation now."),
    ("NH4Cl", "+14.78 kJ/mol at infinite dilution. THE HANDBOOK CITATION THIS ROW CARRIED IS WITHDRAWN (2026-09-13): the CRC Handbook is on PLAN.md's commercial row. This is the one row here quoted to two decimal places and the precision was the handbook's, so the withdrawal costs it more than the others: with the citation gone there is nothing left that justifies the second decimal, and a reviewer should either find this row a primary measurement with a DOI or cut it back to +14.8. It is left at +14.78 because changing a number is a separate decision from sourcing one, which is the rule the rest of this tranche already follows."),
    ("Na2SO4", "-2.43 kJ/mol for the anhydrous salt at infinite dilution. THE HANDBOOK CITATION THIS ROW CARRIED IS WITHDRAWN (2026-09-13): the CRC Handbook is on PLAN.md's commercial row. The vendored Thenardite delta_h was examined again as the replacement and still is not one: it is -2.39 kJ in wateq4f.dat and -9.12 kJ in minteq.v4.dat, and two vendored files that disagree by a factor of four cannot between them support a number to two decimal places. wateq4f.dat's -2.39 is close enough to be tempting, which is the reason to say plainly that picking the closer of two disagreeing files is choosing an answer, not sourcing one. This row now rests on nothing."),
    ("NH4NO3", "+25.7 kJ/mol, the cold-pack number, and one of the most strongly endothermic dissolutions a kitchen can produce. Stated in the species' own citation and recorded here so the row carries its own source."),
];
/// The electrical claim a wire is chosen for. It gets its own source
/// record for the same reason the transition temperatures and the
/// dissolution enthalpies got theirs: a resistivity is a different claim
/// with a different origin from a molar mass, and the meter that prints it
/// must be able to print the book behind it.
const RESISTIVITY_SOURCE: &str = "kerotakis/electrical-resistivity-v1";
const FERMENTATION_RATE_CITATION: &str = "Kerotakis fermentation-rate calibration v1: the first-order rate constants of the four declared cultures in kerotakis/material-recipes-v1, and what they rest on. THE CONSTANTS ARE FITTED, NOT MEASURED, and that is the first thing this row says because it is the thing a reader will otherwise get wrong. MaterialRole::FermentationCulture holds a rate PER GRAM OF CULTURE PER LITRE OF LIQUID, and no measurement of that quantity exists for any of these materials: not one of them names a strain, a product form or a cell count for a specific activity to belong to, and the yoghurt recipe says so in its own words - 'NO SPECIES AND NO STRAIN IS NAMED'. What the literature measures is a fermentation - a dose, a temperature, a time and an extent - and each constant below is what makes this engine's rate law reproduce one published measurement of one. The dose it is quoted against is DECLARED, in exactly the sense kerotakis_core::fermentation::REFERENCE_VOLUME_LITRES is declared, and the timescale is cited. Confusing the two would turn a fitted constant into a claimed activity. THE RATE LAW, written out so the arithmetic below can be checked: a culture contributes k = rate * active * (1 L) / litres, where `active` is the weighed grams times a hydration factor times exp(-((T - optimum)/width)^2) and `litres` is the vessel's liquid volume; the extent over a step is 1 - exp(-k*t) and is spent as a fraction of the substrate present. THE LACTIC ANCHOR is two open-access papers, both read on 2026-09-16 through the Europe PMC REST full-text service (https://www.ebi.ac.uk/europepmc/webservices/rest/PMCxxxxxxx/fullTextXML), because neither publisher's own site would answer an automated request. THE TIME comes from M. Kim, S. Oh and J.-Y. Imm, 'Buffering Capacity of Dairy Powders and Their Effect on Yoghurt Quality', Korean Journal for Food Science of Animal Resources 38(2) (2018) 273-281, doi:10.5851/kosfa.2018.38.2.273, PMC5960825, CC BY-NC: milk carrying a commercial starter at 0.06% was held in a 42 degC water bath, and the control yoghurt reached pH 4.5 in EIGHT HOURS - the paper's own sentence is that for the high-buffering treatment 'the time to reach pH 4.5 was increased from 8 to 12 h'. THE EXTENT comes from A. Jankowska, M. Wachowska, A. Dabrowska, M. Bielecka, J. Warechowski and A. Potas, 'Evaluation of the Fermentation Profiles and Quality Attributes of Yogurts Made from Cow, Goat, and Mixed Milk', Foods 15(2) (2026) 314, doi:10.3390/foods15020314, PMC12841329, CC BY 4.0: milk was fermented at 43 degC to pH 4.6, and Table 1 gives cow milk 6.06% lactose against 5.69% in the yogurt made from it, so 6.106% of the lactose was converted. THE LACTIC ARITHMETIC. 43 degC is the yoghurt recipe's declared optimum, where the temperature envelope is exactly 1; Kim's 42 degC sits 0.4% below it on that envelope, which is well inside the rounding of everything else here, so the two papers are treated as one point. The declared dose is the one every bench script pours - one gram of culture in 100 mL of the whole-milk recipe, whose liquid volume is 100 mL x 1.03 g/mL x 0.87 water = 89.61 g = 0.08961 L. Then k = -ln(1 - 0.06106) / 28800 s = 2.1875e-6 per second, and rate = k x 0.08961 L / 1 g = 1.96e-7 per second per gram per litre. FED BACK THROUGH THE ENGINE IT LANDS 0.2% LOW, and the two halves of that are named rather than absorbed: the constant is quoted to three figures, which is already more than the cited inputs support, and the 0.08961 L above is the WATER 100 mL of milk carries, by mass, where the bench's own liquid volume is a shade larger because the serum ions occupy space too. Neither is worth a fourth figure on a number fitted from two three-figure measurements, and `crates/kerotakis-core/tests/fermentation.rs` pins the pair to half a per cent with that reasoning written beside the tolerance. It replaces 0.00001, which was an editorial classroom timescale with nothing behind it, and it is 51 times smaller. THE ALCOHOLIC ANCHOR is one open-access paper read the same day and the same way: J. Pagliardini, G. Hubmann, S. Alfenore, E. Nevoigt, C. Bideaux and S. E. Guillouet, 'The metabolic costs of improving ethanol yield by reducing glycerol formation capacity under anaerobic conditions in Saccharomyces cerevisiae', Microbial Cell Factories 12 (2013) 29, doi:10.1186/1475-2859-12-29, PMC3639890, CC BY 2.0. Its sentence 'The maximum specific ethanol production rates were reduced by 57% and 85% in TEFmut7 and TEFmut2, respectively compared to the wild type (1.5 g ethanol g DCW-1 h-1)' gives the wild-type CEN.PK113-7D figure, measured in anaerobic fed-batch culture at 30 degC. THE ALCOHOLIC ARITHMETIC. One gram of dry yeast is taken as one gram of dry cell weight, and the declared substrate is the classroom lesson's own, 100 g/L of sucrose, in one litre at 30 degC. 1.5 g of ethanol is 0.032561 mol, which on the balanced route C12H22O11 + H2O -> 4 C2H5OH + 4 CO2 is 0.0081402 mol of sucrose out of 0.29215 mol present, an extent of 0.027864 in one hour; k = -ln(1 - 0.027864)/3600 = 7.8497e-6 per second, the 30 degC envelope for a 35 degC optimum of width 18 K is 0.92574, and rate = 7.8497e-6 / 0.92574 = 8.48e-6 per second per gram per litre. It replaces 0.0002 and is 23.6 times smaller. WHAT THE FITS DO NOT BUY, stated once for all four constants. (1) ONE POINT, NOT A CURVE. This rate law is first order in the culture and first order in the substrate and the real ones are neither: lactic cultures and yeasts GROW, so a real rate rises with time, and their sugar uptake is saturated, so a real rate does not fall as the sugar does. Each constant makes the model pass through one published point; the shape of the curve through it is not claimed, and an extent read at any other time is an extrapolation. (2) NO STOP. There is no inhibition by the acid or the alcohol the culture itself makes, so the modelled extent goes to one. Real yoghurt halts near pH 4.4-4.6 because the organisms poison themselves; wait long enough on this bench and all of the lactose is converted at a pH no yoghurt has ever had. (3) LINEAR IN THE DOSE. Kim's inoculum was 0.06% of a named commercial freeze-dried powder - seventeen times lighter in grams than the gram this bench spoons into 100 mL, and by the usual cell counts some tens of times richer in organisms than that gram would be as live yoghurt. The fit reconciles them by declaring the dose rather than converting it, so an engine answer is linear in the dose where reality is closer to logarithmic in it. (4) THE ALCOHOLIC CONSTANT IS AN UPPER BOUND TWICE OVER: 1.5 g/gDCW/h is a maximum for a laboratory strain growing in mineral medium in a fermenter rather than for rehydrated supermarket yeast in cold sugar water, and one gram of active dry yeast is not one gram of viable cells. Both approximations push the same way. (5) pH WAS DELIBERATELY NOT FITTED, and fitting it would have been the error this whole tranche exists to avoid. A computed fermented-milk pH carries a second, independent defect: whole_milk resolves the serum minerals and, since 2026-09-18, the colloidal calcium phosphate, but not casein - and the caseins are about 35% of milk's buffer capacity on the ranking that follows: soluble minerals 40%, caseins 35%, CCP 20%, whey proteins 5%. THAT SPLIT IS CITED AT ONE REMOVE AND THE REMOVE IS STATED: it is F. Salaun, B. Mietton and F. Gaucheron, 'Buffering capacity of dairy products', International Dairy Journal 15(2) (2005) 95-109, doi:10.1016/j.idairyj.2004.06.007, AND THAT PAPER WAS NOT READ - sciencedirect.com answers an automated request for it with HTTP 403. What was read is Kim et al. 2018 quoting it and naming it as the source, in the sentence 'The relative contribution of milk constituents for the BC is ranked as follows: soluble minerals (40%), caseins (35%), CCP (20%), and whey proteins (5%)'. No shipped number is derived from it; it carries a BOUNDARY. That boundary was 'a computed pH is a LOWER bound at any acid dose' while neither the caseins nor the CCP were here; since the CCP was booked on 2026-09-18 it is narrower and stranger - above pH 5 the recipe now has the buffer that matters, with the amount of colloid uncertain by 40% which is 0.47 of a pH unit at a yoghurt's acidity, and below pH 5 the colloid is spent and it is a lower bound again and a worse one, because nothing is left to resist. Kim et al. also report that casein micelles peak in buffer capacity at pH 5.2, which is inside the interval a fermentation crosses, so the missing constituents carry more than their global share exactly where it matters. WHAT THAT PERCENTAGE IS NOT IS A CORRECTION FACTOR: crates/kerotakis-phreeqc/tests/lactate_speciation.rs measured what the absence actually cost - 0.66 of a pH unit at a real yoghurt's acidity, which is less than a flat reading of the 60% predicts - and docs/milk-buffer-and-the-fermentation-rate.md says why the two are not in conflict and what the 2026-09-18 half of the repair changed. A rate fitted to make pH 4.5 appear would have cancelled a rate error against a buffer error and left both in place. The rate is fitted against an extent, which is a rate; the pH is reported as an output. WHAT IS STILL EDITORIAL. The acetic and heterolactic constants are the lactic fit CARRIED ACROSS, not fitted: no measurement of an acetification or a sourdough rate per gram of culture was found, and each role's rate_evidence says Editorial rather than Derived so that the difference is data and not prose. The three optimum temperatures and the three envelope widths are unchanged and remain editorial. Compiled 2026-09-16";
const RESISTIVITY_CITATION: &str = "Kerotakis curated electrical-resistivity tranche v1: bulk DC electrical resistivity of the pure solid at 293.15 K (20 C), in ohm.m. THE PROVENANCE LANE OF THIS TRANCHE IS PENDING REVIEW AND THE VALUES ARE RECORDED AS COMMONLY TABULATED. NO PRIMARY REFERENCE IS CLAIMED FOR THESE VALUES, AND THE ONE THIS LINE USED TO NAME HAS BEEN WITHDRAWN. PLAN.md's provenance audit puts the CRC Handbook of Chemistry and Physics on the commercial row and the NIST WebBook and JANAF-online on the do-not-redistribute row, and states the remedy for an avoid-row source: the claim stops and the prose stays as commentary. Naming a reference the project may not ship from as the source behind a shipped number is a claim, not a citation, and so is saying the number agrees with it. Both are gone. This line named the CRC Handbook table 'Electrical Resistivity of Pure Metals' as the intended primary reference and said these numbers agreed with it to the precision quoted; that is exactly the form the rule forbids, and it is withdrawn rather than reworded. What a row here needs and does not have is its own primary measurement with a DOI, in the shape `literature/hartley-campbell-iodine-water` already uses in this registry; a cleared vendored source such as vendor/nasa-cea/thermo.inp is the acceptable second choice. Until a row has one of those it is supported by this paragraph and nothing else. No vendored file on this disk carries a bulk DC resistivity, so this tranche has neither of the two acceptable supports and is the weakest in the registry. Withdrawn 2026-09-13. The values themselves are physical constants of the pure elements rather than anyone's compilation, and they are quoted only to the three or four figures that a room-temperature handbook column carries; no temperature coefficient, no purity dependence and no cold-worked or alloyed value is claimed, and each row's own `notes` field states what it does not cover. Graphite is the one row that is an order of magnitude rather than a measurement, and its note says so: graphite is strongly anisotropic and its resistivity depends on the grade, so the value here describes a polycrystalline bench rod and nothing finer. Compiled 2026-09-05";
const RESISTIVITY_METHOD: &str = "curated electrical-resistivity tranche, provenance lane pending review; the row's own note states what the value does not cover";

/// The two latent heats the solvent's own transitions run on.
///
/// THESE ARE THE HALF THAT MATTERS, by two and a half orders of magnitude.
/// The freezing depression goes as 1/dH_fus, so one per cent here is one per
/// cent on the answer - 88 per cent of the tightest model band in
/// `validation/cases/colligative.toml` - against the 0.007 per cent water's
/// molar mass contributes through its published interval. They are the
/// largest colligative inputs on the bench and until today neither was a
/// registry record at all. `states.rs` carried them as bare
/// Rust constants, so neither could hold an uncertainty in a schema that
/// has one, and the term that dominates every band in
/// `validation/cases/colligative.toml` was the one term the registry could
/// say nothing about: the freezing depression goes as 1/dH_fus, so one per
/// cent there is one per cent on the answer, against the 0.007 per cent a
/// molar mass contributes.
///
/// THE TWO HALVES HAVE DIFFERENT SOURCES AND THAT IS THE POINT. Fusion was
/// already sourced in prose to the vendored NASA CEA file and needed only a
/// record. Vaporisation had NO SOURCE AT ALL - its own comment in
/// `states.rs` said so in capitals - and it has one here for the first
/// time, a public-domain NBS determination read on 2026-09-15.
///
/// Water is deliberately absent from `phase_route::FUSION_ENTHALPIES` and
/// has to stay absent, because `solve::StateEquilibrator` owns the
/// solvent's transitions. This tranche is where the solvent's own numbers
/// live instead, and `crates/kerotakis-core/build.rs` generates the
/// constants `states.rs` uses straight out of these records.
const LATENT_HEAT_VAPORISATION_SOURCE: &str =
    "literature/osborne-stimson-ginnings-water-vaporisation";
const LATENT_HEAT_VAPORISATION_CITATION: &str = "N. S. Osborne, H. F. Stimson and D. C. Ginnings, 'Measurements of heat capacity and heat of vaporization of water in the range 0 degrees to 100 degrees C', Journal of Research of the National Bureau of Standards 23 (1939) 197-260, RP1228, doi:10.6028/jres.023.008; retrieved 2026-09-15 from https://nvlpubs.nist.gov/nistpubs/jres/23/jresv23n2p197_A1b.pdf. IT IS PRIMARY JOURNAL LITERATURE WITH A DOI, which is the `primary-literature` route of provenance/upstreams.toml rather than a compilation row - the shape this registry's `literature/hartley-campbell-iodine-water` already uses, and the shape #608 said a row here would need. Kerotakis transcribes one printed number and redistributes no source text or table. IT IS ALSO PUBLIC DOMAIN TWICE OVER: the journal is the NBS Technical Series, works by NIST employees are not subject to copyright in the United States under 17 U.S.C. 105, and the `nbs-thermochemical` row records NIST's own statement to that effect for exactly this series - so neither the Feist argument nor the government-work argument has to carry it alone. WHAT THE PAPER PRINTS. Table 13, 'Formulation of data on heat of vaporization', row 100 degrees C, column 'Heat of vaporization, L': 2256.30 international joules per gram. The row is identified beyond doubt by its last column, the specific volume of the saturated vapour, 1673.0 cm3/g. The table is internally checkable and the check passes: the paper defines gamma = L + beta, prints gamma(calculated) = 2257.71 and beta = 1.408 on the same row, and 2257.71 - 1.408 = 2256.30. THE ARITHMETIC TO J/MOL, which is this bench's unit. The paper states its own electrical-unit conversion, 1 international joule = 1.00019 absolute joules, giving 2256.73 J/g; multiplied by the registry's own molar mass of water, 18.015 g/mol, that is 40655 J/mol. Rounded to the four significant figures this constant has always carried, 40650 J/mol - so the value does not move, and it is now the source's rather than nobody's. THE MEASUREMENT IS 152 VAPORIZATION EXPERIMENTS in a calorimeter built for this determination, formulated together with the 1930-32 and 1937 NBS series at one quarter and one half weight; this is the determination modern steam tables still rest on. WHAT IT IS NOT: it is not an evaluation, not a compilation, and not a value at any temperature other than the normal boiling point. Read 2026-09-15";
const LATENT_HEAT_VAPORISATION_METHOD: &str = "the measured heat of vaporization at 100 degrees C printed in Table 13 of the cited determination, converted from international joules per gram to J/mol by the paper's own 1.00019 factor and this registry's molar mass of water, then rounded to the four significant figures the bench carries. `measured` names the cited experiment rather than anything this project did: the number came out of Osborne, Stimson and Ginnings's calorimeter, and the two multiplications are arithmetic on top of it. The paper was opened and read for a band and QUOTES NONE, which is why this record is `not_reported` and not `unestablished`: the authors decline explicitly, in the sentence 'this agreement must not be taken as an estimate of the accuracy of the results, since it takes no account of unknown systematic errors, which may well be larger than the accidental errors'. A band for this quantity therefore needs a modern evaluation, not a closer reading of this paper";
const LATENT_HEAT_FUSION_METHOD: &str = "H(H2O(L), 273.15 K) - H(H2O(cr), 273.15 K) from the vendored NASA CEA thermo.inp, which comes to 6009.9 J/mol and is rounded to the four significant figures this constant carries. The two records are 'Ice. Gordon,1982.' and 'Liquid. Cox,1989. Haar,1984. Keenan,1984. Stimson,1969.', named here so a reader lands on the evaluation rather than on this sentence. The derivation is not a claim on trust: kerotakis-cea's `latent_heats_are_the_vendored_file` re-derives it from the shipped file on every run and fails if it moves by more than 1 J/mol. UNESTABLISHED AND NOT NOT_REPORTED, and the difference from the vaporisation record beside it is deliberate: thermo.inp does not PRINT an enthalpy of fusion at all - the value is a difference of two fitted polynomials - so there is no quantity in that file for it to have quoted a band on, and saying the source was read and reported none would be a finding about a claim the source never made. Nobody has established what band this difference carries";
/// `(species key, record id prefix, which latent heat, J/mol)`.
///
/// One row per latent heat, keyed by species so the tranche can grow; today
/// it is water twice, because water is the only substance whose transitions
/// `states.rs` owns.
const LATENT_HEATS: &[(&str, &str, LatentHeatKind, f64)] = &[
    (
        "water",
        "enthalpy-of-fusion",
        LatentHeatKind::Fusion,
        6010.0,
    ),
    (
        "water",
        "enthalpy-of-vaporisation",
        LatentHeatKind::Vaporisation,
        40650.0,
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum LatentHeatKind {
    Fusion,
    Vaporisation,
}
/// The heat capacities that stop being constants.
///
/// This tranche gets its own source for the same reason the transition and
/// resistivity tranches got theirs, and one more besides: it is the only
/// runtime-lane data in the registry that is not ours at all. It is NASA's
/// file, already vendored for the equilibrium solver, read a second time.
const HEAT_CAPACITY_CURVE_SOURCE: &str = "us-federal/nasa-cea-thermo-inp-v1";
const HEAT_CAPACITY_CURVE_CITATION: &str = "NASA Chemical Equilibrium with Applications (CEA) thermodynamic database, thermo.inp, vendored at vendor/nasa-cea/thermo.inp and documented by NASA TP-2002-211556 (McBride, Zehe and Gordon, \"NASA Glenn Coefficients for Calculating Thermodynamic Properties of Individual Species\"). Copyright (c) United States Government as represented by the Administrator of NASA, licensed under Apache-2.0; the file is already vendored and read by kerotakis-cea, and these records are the same bytes read a second time rather than a second compilation. Each record carries its own literature reference verbatim - Gurvich, Chase (JANAF), Pankratz, Cox - and that line is kept on every interval so the reader lands on the table the coefficients came from, not on this envelope. The NASA-9 form is Cp/R = a1/T^2 + a2/T + a3 + a4*T + a5*T^2 + a6*T^3 + a7*T^4 with T in kelvin, and only a1..a7 are transcribed: the two integration constants b1 and b2 fix absolute enthalpy and entropy, which this tranche does not claim, because a bench that only needs a sensible-heat difference should not carry a formation enthalpy it never checks. What each row DOES claim is a molar heat capacity as a function of temperature over a stated interval; what it does not claim is any value outside that interval, any enthalpy of a phase or crystal transition, and any property of a real impure sample. The 298.15 K value of every curve is pinned against the constant heat capacity the registry already carried for that species, and agrees with it to better than 3 percent throughout - which is the check that these are the same substances and not merely the same names. Transcribed 2026-09-07";

/// The same claim for a named OBJECT rather than a pure substance.
///
/// It is a separate tranche and not an extension of the one above,
/// because it is a different kind of number. A metal's resistivity is a
/// constant of the metal; a fired porcelain body has no such constant,
/// and the row that gives it one has to say so. The citation therefore
/// travels INSIDE the recipe role rather than in a source record, for
/// the reason `corrosion::Barrier` carries its own source: the meter
/// prints the number, so it must be able to print the book, and the
/// runtime holds recipes without holding the source records.
const UV_ATTENUATION_CITATION: &str = "Kerotakis curated UV-attenuation tranche v1: the transmitted fraction of ultraviolet light through a named sun-protection material at the 2.0 mg/cm2 film the SPF test is defined at, per band. THE PROVENANCE LANE OF THIS TRANCHE IS PENDING REVIEW AND THE VALUES ARE TEACHING FIGURES. The sun protection factor is defined as an erythemal dose ratio (ISO 24444 / the earlier COLIPA method) that the UV-B band dominates, so a labelled SPF of 30 is read here as transmitting 1/30 of UV-B; a broad-spectrum claim requires a UV-A protection factor of at least a third of the SPF, and 10 is the figure a broad-spectrum SPF 30 label implies. These are label-class factors for a teaching object, not a measured spectrum of any product, no edition of any standard was opened for this row, and it is flagged for reviewer confirmation. The mechanism is stated in words because it is two mechanisms: mineral filters (zinc oxide, titanium dioxide) scatter and absorb, organic filters absorb, and a Beer-Lambert absorbance would misdescribe the first. Compiled 2026-09-05";
const MATERIAL_RESISTIVITY_CITATION: &str = "Kerotakis curated material-resistivity tranche v1: room-temperature bulk DC volume resistivity of the named object, in ohm.m, with the span its class of material covers. THE PROVENANCE LANE OF THIS TRANCHE IS PENDING REVIEW AND THE VALUES ARE RECORDED AS COMMONLY TABULATED. General materials-science and electrical-engineering reference tables for insulators and semiconductors are the intended primary reference, this is NOT a transcription from a positively identified copy of any single edition, no edition-level provenance is claimed, and every row is flagged for reviewer confirmation against a positively identified copy before any stronger claim is made - exactly as the pure-solid electrical-resistivity tranche is. What separates these rows from that one is that an insulator's resistivity is not a constant of the substance the way a metal's is: it moves by orders of magnitude with composition, temperature and surface condition, and a semiconductor's is set by a dopant concentration no recipe here states. Every row therefore carries the span its class covers beside the single value the meter reads, and every row's own boundary states what the number does not cover. Compiled 2026-09-05";
/// The one property that separates the two families of plastic.
///
/// Its own tranche for the same reason the resistivity rows are:
/// these are temperatures of an OBJECT, they belong to no species
/// record, and the row that quotes one has to carry the book. A
/// polymer transition is also grade-dependent in a way a melting
/// point is not, which every row here says.
const POLYMER_HEAT_CITATION: &str = "Kerotakis curated polymer heat-response tranche v1: the softening (crystalline melt or flow) and decomposition temperatures of the two families of plastic, in K at 101.325 kPa, with a room-temperature specific heat capacity in J/(g.K). THE PROVENANCE LANE OF THIS TRANCHE IS PENDING REVIEW AND THE VALUES ARE RECORDED AS COMMONLY TABULATED. Polymer handbooks and general materials references are the intended primary source, this is NOT a transcription from a positively identified copy of any single edition, no edition-level provenance is claimed, and every row is flagged for reviewer confirmation against a positively identified copy before any stronger claim is made - exactly as the phase-transition and electrical-resistivity tranches are. Polymer transition temperatures are grade-dependent by nature: molecular weight, crystallinity, plasticiser content and degree of cure each move them by tens of kelvin, so these are class figures for a teaching object rather than a specification for any material that could be bought. Compiled 2026-09-05";
/// What is inside a sealed cell, and what moves while it discharges.
///
/// Its own tranche again, and for the sharpest version of the same
/// reason: this one is a REACTION rather than a property, it is
/// written down rather than run, and a reader who wants to check it
/// has to be able to land on where it came from.
const SEALED_CELL_CITATION: &str = "Kerotakis curated sealed-cell tranche v1: the discharge reaction and nominal open-circuit voltage of a familiar primary cell. THE PROVENANCE LANE OF THIS TRANCHE IS PENDING REVIEW AND THE VALUES ARE RECORDED AS COMMONLY TABULATED. The alkaline zinc/manganese-dioxide cell's overall discharge is written Zn + 2 MnO2 -> ZnO + Mn2O3 in the general accounts, with a nominal 1.5 V open circuit; the real cathode reaction proceeds through MnOOH by a homogeneous proton insertion rather than in one step, which is why the cell's voltage slopes down through discharge instead of holding, and the single equation here is the overall one rather than the mechanism. Battery-chemistry references and manufacturers' general technical literature are the intended primary source, this is NOT a transcription from a positively identified copy of any single edition, no edition-level provenance is claimed, and the row is flagged for reviewer confirmation before any stronger claim is made. NO BRAND IS NAMED OR IMPLIED: the object is described by its chemistry. Compiled 2026-09-05";
/// `(species key, resistivity in ohm.m at 293.15 K, what the row does not claim)`.
///
/// Seven rows, and the gap in them is the point: the registry carries no
/// elemental silicon, so the semiconductor case is absent rather than
/// approximated. Doped silicon needs a carrier-density model this bench
/// does not have, and the intrinsic value alone would answer no question
/// anyone asked.
const RESISTIVITY: &[(&str, f64, &str)] = &[
    (
        "Ag",
        1.587e-8,
        "Silver is the least resistive metal known at room temperature, and only about 5% below copper - which is why wire is copper and not silver: the metal is thirty to a hundred times the price for a twentieth less resistance. Price is not a property this registry records, and this row does not claim it.",
    ),
    (
        "Cu",
        1.678e-8,
        "Annealed copper of ordinary commercial purity. Hard-drawn copper reads a percent or two higher and alloyed copper much higher; neither is this row.",
    ),
    (
        "Al",
        2.65e-8,
        "About 58% more resistive than copper by volume, but under a third of its density - which is why overhead transmission line is aluminium and house wiring is not. This row records the resistivity only; the per-mass comparison is arithmetic a reader can do with the density row beside it.",
    ),
    (
        "Mg",
        4.39e-8,
        "Pure magnesium. This bench's magnesium is ribbon, which is an alloy of unstated composition, and an alloy's resistivity is not its parent metal's.",
    ),
    (
        "Zn",
        5.9e-8,
        "Pure zinc. Galvanised steel is a zinc coating on iron and conducts as neither.",
    ),
    (
        "Fe",
        9.71e-8,
        "Pure iron, about 5.8 times copper's resistivity - the whole of the answer to why wire is not made of it. Steel is higher again, and rust is not a conductor at all; neither is this row.",
    ),
    (
        "graphite",
        1e-5,
        "AN ORDER OF MAGNITUDE, NOT A MEASUREMENT. Graphite is strongly anisotropic - roughly 4e-7 ohm.m along the basal plane and some thousands of times more across it - and commercial grades differ widely. This value describes a polycrystalline bench rod or pencil lead, and is recorded so the meter can say 'a conductor, but a poor one beside a metal' rather than nothing. It supports no comparison finer than that.",
    ),
];
const SILICA_SOURCE: &str = "us-federal/pubchem-silica";
const SILICA_CITATION: &str = "PubChem CID 24261 silica identity crosswalk. Quartz-like room-temperature teaching properties use molar mass 60.084 g/mol, density 2.65 g/mL and heat capacity 44.6 J/(mol.K); polymorph, grain coatings and natural-sand impurities remain separate material assumptions; retrieved 2026-08-27";

// Bootstrap a new data-driven species exactly once. After the generated source
// document is checked in, core's build script includes it in REGISTRY and the
// normal export loop reproduces the same record.
const ISOPROPANOL_SEED: SpeciesData = SpeciesData {
    key: "isopropanol",
    name: "isopropanol",
    formula: "C3H8O",
    inchikey: "KFZMGEQAYNKOFK-UHFFFAOYSA-N",
    molar_mass: 60.096,
    heat_capacity: 152.2,
    heat_capacity_polys: &[],
    density: 0.785,
    standard_phase: LegacyPhase::Liquid,
    appearance: Some("colourless"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: false,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: ISOPROPANOL_CITATION,
};

const SUCROSE_SEED: SpeciesData = SpeciesData {
    key: "sucrose",
    name: "sucrose",
    formula: "C12H22O11",
    inchikey: "CZMRCDWAGMRECN-SFOFJGFUSA-N",
    molar_mass: 342.2965,
    heat_capacity: 484.0,
    heat_capacity_polys: &[],
    density: 1.59,
    standard_phase: LegacyPhase::Solid,
    appearance: Some("white"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: true,
    aqueous_solubility_g_per_100_ml: Some(200.0),
    aqueous_solubility_g_per_100_ml_at_100c: Some(487.0),
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: SUCROSE_CITATION,
};

const IRON_III_OXIDE_SEED: SpeciesData = SpeciesData {
    key: "Fe2O3",
    name: "iron(III) oxide (hematite)",
    formula: "Fe2O3",
    inchikey: "JEIPFZHSYJVQDO-UHFFFAOYSA-N",
    molar_mass: 159.687,
    heat_capacity: 103.9,
    heat_capacity_polys: &[],
    density: 5.24,
    standard_phase: LegacyPhase::Solid,
    appearance: Some("reddish brown"),
    flame_colour: None,
    colour: Some(Colour {
        r: 145,
        g: 66,
        b: 54,
        strength: 0.0,
    }),
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: false,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: IRON_III_OXIDE_CITATION,
};

const EPSOMITE_SEED: SpeciesData = SpeciesData {
    key: "epsomite",
    name: "magnesium sulfate heptahydrate (epsomite)",
    formula: "MgSO4·7H2O",
    inchikey: "WRUGWIBCXHJTDG-UHFFFAOYSA-L",
    molar_mass: 246.471,
    heat_capacity: 360.0,
    heat_capacity_polys: &[],
    density: 1.68,
    standard_phase: LegacyPhase::Solid,
    appearance: Some("colourless to white crystals"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: false,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: EPSOMITE_CITATION,
};

const SILICA_SEED: SpeciesData = SpeciesData {
    key: "SiO2",
    name: "silicon dioxide (quartz)",
    formula: "SiO2",
    inchikey: "VYPSYNLAJGMNEJ-UHFFFAOYSA-N",
    molar_mass: 60.084,
    heat_capacity: 44.6,
    heat_capacity_polys: &[],
    density: 2.65,
    standard_phase: LegacyPhase::Solid,
    appearance: Some("colourless to white grains"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: false,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: SILICA_CITATION,
};

/// Export every current declaration without changing or replacing the runtime
/// registry. All legacy sources remain build-oracle material pending explicit
/// licence and provenance review.
pub fn export_current_registry() -> Result<RegistryDocument, String> {
    let mut document = RegistryDocument::empty();
    for species in REGISTRY {
        export_species(&mut document, species)?;
    }
    if !REGISTRY.iter().any(|species| species.key == "isopropanol") {
        export_species(&mut document, &ISOPROPANOL_SEED)?;
    }
    if !REGISTRY.iter().any(|species| species.key == "sucrose") {
        export_species(&mut document, &SUCROSE_SEED)?;
    }
    if !REGISTRY.iter().any(|species| species.key == "Fe2O3") {
        export_species(&mut document, &IRON_III_OXIDE_SEED)?;
    }
    if !REGISTRY.iter().any(|species| species.key == "epsomite") {
        export_species(&mut document, &EPSOMITE_SEED)?;
    }
    if !REGISTRY.iter().any(|species| species.key == "SiO2") {
        export_species(&mut document, &SILICA_SEED)?;
    }
    // EXP-33: one source record per reviewed species, pushed only if a
    // transition value actually cites it — an orphan source is a claim
    // nobody made.
    for [_, id, citation, licence, origin, revision, retrieved] in transition_sources() {
        if document
            .phase_thermodynamics
            .iter()
            .any(|record| record.quantity.source_id == id)
        {
            document.sources.push(SourceRecord {
                id,
                citation,
                licence,
                lane: SourceLane::Runtime,
                origin: Some(origin),
                revision: Some(revision),
                retrieved: Some(retrieved),
            });
        }
    }
    // Same guard as the transition tranche above: an orphan source record is
    // a claim nobody made.
    if document
        .phase_thermodynamics
        .iter()
        .any(|record| record.quantity.source_id == DISSOLUTION_SOURCE)
    {
        document.sources.push(SourceRecord {
            id: DISSOLUTION_SOURCE.to_string(),
            citation: DISSOLUTION_CITATION.to_string(),
            licence: "CC-BY-4.0".to_string(),
            lane: SourceLane::Runtime,
            origin: Some("crates/kerotakis-registry-export/src/lib.rs".to_string()),
            revision: Some("v1".to_string()),
            retrieved: Some("2026-09-05".to_string()),
        });
    }
    // The vaporisation half of the latent-heat tranche, and the same guard.
    // The fusion half cites the NASA CEA source pushed below, which already
    // exists for the heat-capacity curves; this row is the one new reading.
    if document
        .phase_thermodynamics
        .iter()
        .any(|record| record.quantity.source_id == LATENT_HEAT_VAPORISATION_SOURCE)
    {
        document.sources.push(SourceRecord {
            id: LATENT_HEAT_VAPORISATION_SOURCE.to_string(),
            citation: LATENT_HEAT_VAPORISATION_CITATION.to_string(),
            licence: "LicenseRef-US-Public-Domain".to_string(),
            lane: SourceLane::Runtime,
            origin: Some(
                "https://nvlpubs.nist.gov/nistpubs/jres/23/jresv23n2p197_A1b.pdf".to_string(),
            ),
            revision: Some(
                "J. Res. NBS 23 (1939) 197-260, RP1228, doi:10.6028/jres.023.008, Table 13"
                    .to_string(),
            ),
            retrieved: Some("2026-09-15".to_string()),
        });
    }
    // Same guard again. This tranche's lane is pending review, and the
    // citation says so in prose rather than in a lane the schema does not
    // have: `SourceLane` has no pending-review variant, so the caveat that
    // `kerotakis-thermo`'s `RightsLane::PrimaryLiteratureCoefficientsPendingReview`
    // carries as a type is carried here as the first sentence a reviewer reads.
    if document
        .phase_thermodynamics
        .iter()
        .any(|record| record.quantity.source_id == RESISTIVITY_SOURCE)
    {
        document.sources.push(SourceRecord {
            id: RESISTIVITY_SOURCE.to_string(),
            citation: RESISTIVITY_CITATION.to_string(),
            licence: "CC-BY-4.0".to_string(),
            lane: SourceLane::Runtime,
            origin: Some("crates/kerotakis-registry-export/src/lib.rs".to_string()),
            revision: Some("v1".to_string()),
            retrieved: Some("2026-09-05".to_string()),
        });
    }
    // Same guard again. This one is not ours: it is NASA's file, Apache-2.0,
    // already vendored for the equilibrium solver and read a second time.
    if !document.heat_capacity_polynomials.is_empty()
        || document
            .phase_thermodynamics
            .iter()
            .any(|record| record.quantity.source_id == HEAT_CAPACITY_CURVE_SOURCE)
    {
        document.sources.push(SourceRecord {
            id: HEAT_CAPACITY_CURVE_SOURCE.to_string(),
            citation: HEAT_CAPACITY_CURVE_CITATION.to_string(),
            licence: "Apache-2.0".to_string(),
            lane: SourceLane::Runtime,
            origin: Some("vendor/nasa-cea/thermo.inp".to_string()),
            revision: Some("NASA TP-2002-211556".to_string()),
            retrieved: Some("2026-09-07".to_string()),
        });
    }
    export_material_recipes(&mut document);
    // These records were authored in the source contract, not inherited from
    // the handwritten seed. Re-exporting generated SpeciesData must not turn
    // their derivation evidence into a fictitious legacy import.
    let reviewed: RegistryDocument = serde_json::from_str(include_str!(
        "../../../data/registry/registry-source-v1.json"
    ))
    .map_err(|error| error.to_string())?;
    // A source of the contract that nothing above has written is one whose
    // records were reviewed there. Runtime SpeciesData carries their numbers
    // but not their sources, conditions or methods.
    let written: BTreeSet<&str> = document.sources.iter().map(|s| s.id.as_str()).collect();
    let own: BTreeSet<String> = reviewed
        .sources
        .iter()
        .map(|source| source.id.clone())
        .filter(|id| !id.starts_with("legacy/") && !written.contains(id.as_str()))
        .collect();
    let mut cited = BTreeSet::new();
    keep_reviewed(
        &mut document.identities,
        &reviewed.identities,
        |r| &r.id,
        &own,
        &mut cited,
    )?;
    keep_reviewed(
        &mut document.compositions,
        &reviewed.compositions,
        |r| &r.id,
        &own,
        &mut cited,
    )?;
    keep_reviewed(
        &mut document.phase_thermodynamics,
        &reviewed.phase_thermodynamics,
        |r| &r.id,
        &own,
        &mut cited,
    )?;
    keep_reviewed(
        &mut document.optical,
        &reviewed.optical,
        |r| &r.id,
        &own,
        &mut cited,
    )?;
    keep_reviewed(
        &mut document.model_parameters,
        &reviewed.model_parameters,
        |r| &r.id,
        &own,
        &mut cited,
    )?;
    // Absent source parameters mean unknown/default, not measured zero. Do
    // not invent a legacy observation when exporting that default.
    for record in document
        .identities
        .iter()
        .filter(|r| own.contains(&r.evidence.source_id))
    {
        let legacy = format!("legacy/{}", record.id);
        document.sources.retain(|source| source.id != legacy);
        document
            .model_parameters
            .retain(|parameter| parameter.quantity.source_id != legacy);
    }
    // An orphan source record is a claim nobody made.
    document.sources.extend(
        reviewed
            .sources
            .into_iter()
            .filter(|source| cited.contains(&source.id)),
    );
    // LAST, deliberately: after the reviewed overlay rather than inside the
    // per-species export. Nine molar masses arrive from the aqueous basis
    // and would otherwise be rebuilt and thrown away, and a pass that runs
    // over the finished document gives every molar mass the same treatment
    // however it got here.
    apply_molar_mass_intervals(&mut document)?;
    document.validate().map_err(|error| error.to_string())?;
    Ok(document)
}

/// Put the reviewed record in place of the exported one of the same id, where
/// it cites one of `own`; one the runtime table has no field for is added.
/// `cited` collects the sources those records name.
fn keep_reviewed<T: Clone + serde::Serialize>(
    exported: &mut Vec<T>,
    reviewed: &[T],
    id: impl Fn(&T) -> &str,
    own: &BTreeSet<String>,
    cited: &mut BTreeSet<String>,
) -> Result<(), String> {
    for record in reviewed {
        let value = serde_json::to_value(record).map_err(|error| error.to_string())?;
        let mut names = Vec::new();
        source_ids(&value, &mut names);
        names.retain(|name| own.contains(name));
        if names.is_empty() {
            continue;
        }
        cited.extend(names);
        match exported.iter_mut().find(|other| id(other) == id(record)) {
            Some(other) => *other = record.clone(),
            None => exported.push(record.clone()),
        }
    }
    Ok(())
}

fn source_ids(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(fields) => {
            for (key, field) in fields {
                match field.as_str() {
                    Some(name) if key == "source_id" => out.push(name.to_string()),
                    _ => source_ids(field, out),
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|item| source_ids(item, out)),
        _ => {}
    }
}

/// Give every molar mass the interval its own derivation implies, where the
/// atomic-weight table reaches it.
///
/// This is the first uncertainty in the registry that is neither `exact` nor
/// absent, and it is the shape a registry uncertainty should be: computed
/// from a published band by a stated rule, checked against the value it is
/// attached to, and extended by adding a row to a table rather than by
/// typing numbers into records.
fn apply_molar_mass_intervals(document: &mut RegistryDocument) -> Result<(), String> {
    let compositions: BTreeMap<String, (BTreeMap<String, f64>, f64)> = document
        .compositions
        .iter()
        .map(|record| {
            (
                record.species_id.clone(),
                (
                    record
                        .elements
                        .iter()
                        .map(|amount| (amount.element.clone(), amount.count.value))
                        .collect(),
                    record.net_charge.value,
                ),
            )
        })
        .collect();
    for record in document
        .phase_thermodynamics
        .iter_mut()
        .filter(|record| record.property == PhaseProperty::MolarMass)
    {
        let Some((counts, charge)) = compositions.get(&record.species_id) else {
            continue;
        };
        let Some((lower, upper)) =
            molar_mass_interval(&record.species_id, counts, *charge, record.quantity.value)?
        else {
            continue;
        };
        record.quantity.uncertainty = Uncertainty::Interval { lower, upper };
        // Replace ONLY the blanket export stamp. A record that already
        // carries a reviewed derivation - the nine aqueous-basis masses say
        // which arithmetic produced them - knows something this pass does
        // not, and trading a specific claim for a general one would be a
        // loss even though the general one is true.
        if matches!(&record.quantity.method, Method::Imported(detail) if detail == IMPORT_METHOD) {
            record.quantity.method = Method::Derived(MOLAR_MASS_METHOD.to_string());
        }
    }
    Ok(())
}

/// The interval a formula unit's molar mass lies in, or `None` where nothing
/// can be said.
///
/// `None` means the atomic-weight table does not reach this formula, or the
/// species is named in [`MOLAR_MASS_INTERVAL_DECLINED`]. An `Err` means the
/// value lies outside its own derivation and nobody has said so yet, which
/// is a finding and must not be absorbed silently.
fn molar_mass_interval(
    key: &str,
    counts: &BTreeMap<String, f64>,
    charge: f64,
    value: f64,
) -> Result<Option<(f64, f64)>, String> {
    if counts.is_empty() {
        return Ok(None);
    }
    let mut lower = 0.0_f64;
    let mut upper = 0.0_f64;
    for (element, count) in counts {
        let Some((_, element_lower, element_upper)) = ATOMIC_WEIGHT_INTERVALS
            .iter()
            .find(|(symbol, _, _)| symbol == element)
        else {
            return Ok(None);
        };
        lower += element_lower * count;
        upper += element_upper * count;
    }
    // An ion's molar mass differs from the sum of its neutral atoms by the
    // electrons it gained or lost, and this registry does not carry them: it
    // stores the formula sum, so that a dissociation closes its mass balance
    // exactly. H2O -> H+ + OH- is 1.008 + 17.007 = 18.015 on that convention
    // and misses by 2e-4 on the physical one. Both readings are defensible
    // and a molar mass record should not have to pick between them, so the
    // band is widened to hold both rather than asserting either.
    lower -= charge.max(0.0) * ELECTRON_MOLAR_MASS;
    upper += (-charge).max(0.0) * ELECTRON_MOLAR_MASS;
    // Quote no finer than the table is quoted, and round OUTWARD: flooring
    // the lower bound and ceiling the upper one can only ever weaken the
    // claim, which is the safe direction for a band to be wrong in.
    let lower = (lower * 1e6).floor() / 1e6;
    let upper = (upper * 1e6).ceil() / 1e6;
    if value < lower || value > upper {
        if MOLAR_MASS_INTERVAL_DECLINED.iter().any(|(k, _)| *k == key) {
            return Ok(None);
        }
        return Err(format!(
            "{key}: molar mass {value} lies outside [{lower}, {upper}], the \
             interval propagated from CIAAW 2021 atomic weights over its \
             own formula. Either the value is quoted more coarsely than \
             its derivation supports or it is wrong, and this pass will do \
             neither of the two things that would hide it: it will not \
             widen the band until the value fits, and it will not change \
             the value. Add a row to MOLAR_MASS_INTERVAL_DECLINED saying \
             which it is."
        ));
    }
    Ok(Some((lower, upper)))
}

mod materials;
mod species_export;

use materials::export_material_recipes;
use species_export::export_species;
