//! Curated condensed-fuel rows, limiting oxygen concentrations, and gas autoignition tables.

use super::{gas_fuel, METAL_FUELS};
use crate::vessel::Vessel;

/// The oxygen mole fraction below which an ordinary diffusion flame in
/// air can no longer sustain itself.
///
/// The number every classroom repeats — "the candle burned all the
/// oxygen" — is wrong, and wrong in a way that is easy to show: a candle
/// in a sealed jar goes out while roughly four fifths of the oxygen is
/// still in there. The limiting oxygen concentration for a hydrocarbon
/// diffusion flame in nitrogen sits near 16 vol%, well above zero,
/// because the flame needs a reaction rate that beats its own heat loss.
///
/// Editorial judgement (Kerotakis): 0.16 is a single teaching value
/// standing in for a quantity that genuinely depends on fuel, geometry,
/// wick size, orientation and diluent. Carbon dioxide is a better
/// smotherer than nitrogen at equal dilution because it carries more
/// heat away per mole, and this constant does not distinguish them.
pub const LIMITING_OXYGEN_FRACTION: f64 = 0.16;

/// Measured limiting oxygen concentrations (nitrogen diluent, 25 °C,
/// 1 atm) for the volatile curated fuels, as a mole fraction.
///
/// NFPA 69 Annex C, Table C.1(a), original nitrogen-diluent column
/// (legacy determinations, not the adjusted process design values).
/// https://docinfofiles.nfpa.org/files/AboutTheCodes/69/69_FDR_F2023.pdf
/// A premixed vapour limit approximates extinction over the liquid here.
/// The evolving CO2 and steam mixture is not a pure nitrogen diluent.
/// A fuel without a row keeps [`LIMITING_OXYGEN_FRACTION`].
pub const MEASURED_LIMITING_OXYGEN: &[(&str, f64)] = &[
    ("ethanol", 0.105),
    ("methanol", 0.100),
    ("propanone", 0.115),
    ("hexane", 0.119),
];

/// The oxygen fraction below which this curated fuel's flame goes out.
pub fn limiting_oxygen_fraction(fuel: &str) -> f64 {
    MEASURED_LIMITING_OXYGEN
        .iter()
        .find(|(key, _)| *key == fuel)
        .map_or(LIMITING_OXYGEN_FRACTION, |(_, f)| *f)
}

/// One curated fuel, burned completely.
#[derive(Debug, Clone, Copy)]
pub struct Fuel {
    /// Registry species key.
    pub species: &'static str,
    /// Moles of O₂ consumed per mole of fuel.
    pub oxygen: f64,
    /// Moles of CO₂ produced per mole of fuel.
    pub carbon_dioxide: f64,
    /// Moles of H₂O produced per mole of fuel.
    pub water: f64,
    /// Heat released per mole of fuel burned, J/mol, as a positive
    /// number. (−ΔH°c, so the sign convention is "this much comes out".)
    pub heat_j_per_mol: f64,
    /// The temperature at which this fuel catches, K.
    pub autoignition_k: f64,
    /// Balance-checked by `every_curated_fuel_balances`.
    pub equation: &'static str,
    pub provenance: &'static str,
}

/// The curated fuels, each one a substance NASA CEA cannot name.
///
/// The first three are deliberate: every entry has to justify itself
/// against the alternative of saying nothing, and each of them is
/// something a kitchen holds and a child burns — the candle, the paper,
/// the sugar. The last two are the diesel surrogate, and they are here
/// for the same structural reason rather than a kitchen one: `thermo.inp`
/// has no n-alkane above C10, so a C12/C16 diesel cut cannot reach the
/// equilibrium solver at all.
///
/// The first three are solids and the rest are liquids, which is why
/// the burn withdraws its fuel from whatever phase holds it rather than
/// from `Phase::Solid`. The four liquid solvents (ethanol, methanol,
/// propanone, hexane; 2026-11-12) are here because NASA CEA names them
/// only as gases: a spirit burner's liquid is this table's.
pub const FUELS: &[Fuel] = &[
    Fuel {
        species: "paraffin",
        // C25H52 + 38 O2 -> 25 CO2 + 26 H2O
        oxygen: 38.0,
        carbon_dioxide: 25.0,
        water: 26.0,
        // 46.0 MJ/kg x 0.352691 kg/mol. Paraffin wax is quoted at
        // 43-47 MJ/kg depending on blend; the mid value is used and the
        // spread is smaller than the difference between one candle and
        // another.
        heat_j_per_mol: 16_224_000.0,
        // Wax does not burn as a solid: the wick draws liquid wax up,
        // the heat vaporises it, and the VAPOUR burns. 473 K is the
        // autoignition temperature of paraffin vapour in air. The bench
        // has no wick and no melt pool, so this threshold stands in for
        // the whole of that mechanism.
        autoignition_k: 473.0,
        equation: "C25H52 + 38 O2 -> 25 CO2 + 26 H2O",
        provenance: "Complete combustion of the registry's representative long-chain alkane. Heat of combustion from the standard 46 MJ/kg figure for paraffin wax scaled by the C25H52 molar mass; autoignition near 473 K is the vapour value quoted for paraffinic hydrocarbons. Editorial judgement (Kerotakis): a real candle burns its vapour at a wick, in a melt pool, with a luminous soot-emitting flame, and none of the three is modelled here — this is the heat and the products, not the flame",
    },
    Fuel {
        species: "cellulose",
        // C6H10O5 + 6 O2 -> 6 CO2 + 5 H2O, per anhydroglucose unit.
        oxygen: 6.0,
        carbon_dioxide: 6.0,
        water: 5.0,
        // 17.3 MJ/kg x 0.16214 kg/mol, the standard value for cellulose
        // and the reason paper carries roughly a third of the energy of
        // the same mass of wax.
        heat_j_per_mol: 2_810_000.0,
        // 506 K is the auto-ignition temperature of paper, and it is
        // 451 degrees Fahrenheit. The novel's title is a real number.
        autoignition_k: 506.0,
        equation: "C6H10O5 + 6 O2 -> 6 CO2 + 5 H2O",
        provenance: "Complete combustion of cellulose per anhydroglucose unit, the repeat unit the registry installs. Heat of combustion 17.3 MJ/kg is the standard cellulose value; autoignition near 506 K is the long-quoted figure for paper. Editorial judgement (Kerotakis): real burning paper chars first and leaves ash, and pyrolysis to volatiles is the actual mechanism — the model goes straight to carbon dioxide and water, so it releases the right heat and leaves nothing behind, which a real sheet never does",
    },
    Fuel {
        species: "sucrose",
        // C12H22O11 + 12 O2 -> 12 CO2 + 11 H2O
        oxygen: 12.0,
        carbon_dioxide: 12.0,
        water: 11.0,
        // 16.5 MJ/kg x 0.342296 kg/mol, and the same number a
        // nutrition label reports as 3.94 kcal/g.
        heat_j_per_mol: 5_640_000.0,
        // Sugar caramelises far below this and burns above it; the
        // brown stage in between is chemistry this model does not have.
        autoignition_k: 683.0,
        equation: "C12H22O11 + 12 O2 -> 12 CO2 + 11 H2O",
        provenance: "Complete combustion of sucrose, whose heat of combustion is the same number nutrition labels carry as 3.94 kcal per gram. Editorial judgement (Kerotakis): between melting and burning, sugar caramelises and then chars through a family of reactions this table does not contain, so the model offers only the two ends — unchanged below 683 K, fully burned above it with enough air. The black snake is not in here",
    },
    Fuel {
        species: "dodecane",
        // C12H26 + 18.5 O2 -> 12 CO2 + 13 H2O
        oxygen: 18.5,
        carbon_dioxide: 12.0,
        water: 13.0,
        // -ΔH°c from the commonly tabulated standard formation
        // enthalpies: 12 CO2(g) at -393.51 and 13 H2O(l) at -285.83
        // against C12H26(l) at -350.9 kJ/mol gives 8087 kJ/mol, which is
        // 47.5 MJ/kg — the figure a fuel table quotes for diesel.
        heat_j_per_mol: 8_087_000.0,
        autoignition_k: 476.0,
        equation: "C12H26 + 18.5 O2 -> 12 CO2 + 13 H2O",
        provenance: "Complete combustion of n-dodecane, the light half of the registry's diesel surrogate. Heat of combustion is the difference of the commonly tabulated standard formation enthalpies (12 CO2(g) −393.51, 13 H2O(l) −285.83, C12H26(l) −350.9 kJ/mol → 8087 kJ/mol, 47.5 MJ/kg), so the arithmetic is checkable rather than quoted. Autoignition near 476 K is the commonly tabulated value for n-dodecane, and commercial diesel is tabulated at about 483 K — pending-review lane: the primary sources (Zabetakis, U.S. Bureau of Mines Bulletin 627, 1965; CRC) were not re-read for this row and no page is cited. Editorial judgement (Kerotakis): the products are carbon dioxide and liquid-basis water with no soot, and a real diesel flame is a sooting spray flame whose whole character is the soot",
    },
    Fuel {
        species: "hexadecane",
        // C16H34 + 24.5 O2 -> 16 CO2 + 17 H2O
        oxygen: 24.5,
        carbon_dioxide: 16.0,
        water: 17.0,
        // 16 CO2(g) at -393.51 and 17 H2O(l) at -285.83 against
        // C16H34(l) at -456.1 kJ/mol: 10699 kJ/mol, or 47.2 MJ/kg.
        heat_j_per_mol: 10_699_000.0,
        autoignition_k: 478.0,
        equation: "C16H34 + 24.5 O2 -> 16 CO2 + 17 H2O",
        provenance: "Complete combustion of n-hexadecane — cetane, the fuel the cetane scale is defined against. Heat of combustion is the difference of the commonly tabulated standard formation enthalpies (16 CO2(g) −393.51, 17 H2O(l) −285.83, C16H34(l) −456.1 kJ/mol → 10699 kJ/mol, 47.2 MJ/kg). Autoignition near 478 K is the commonly tabulated value — pending-review lane: no primary page is cited. Editorial judgement (Kerotakis): this row is what makes th-048's answer computed rather than asserted, because 478 K sits below hexane's 498 K in GAS_AUTOIGNITION and the two tables are compared by a test rather than by prose",
    },
    Fuel {
        species: "ethanol",
        // C2H5OH + 3 O2 -> 2 CO2 + 3 H2O
        oxygen: 3.0,
        carbon_dioxide: 2.0,
        water: 3.0,
        heat_j_per_mol: 1_366_910.0,
        autoignition_k: 636.15,
        equation: "C2H5OH + 3 O2 -> 2 CO2 + 3 H2O",
        provenance: "Complete combustion of liquid ethanol, the spirit-burner fuel. -ΔH°c = 1366.91 kJ/mol computed from NBS Circular 500 (Rossini et al. 1952, Series I, a public-domain U.S. Government work, values read from the page images): CO2(g) -94.0518 kcal = -393.51 kJ/mol, H2O(l) -68.3174 kcal = -285.84 kJ/mol, C2H5OH(l) -66.356 kcal = -277.63 kJ/mol. NASA CEA names only gaseous ethanol, so the liquid in an open dish is burned here; autoignition is the GAS_AUTOIGNITION row (Zabetakis 1965, pending page review)",
    },
    Fuel {
        species: "methanol",
        // CH3OH + 1.5 O2 -> CO2 + 2 H2O
        oxygen: 1.5,
        carbon_dioxide: 1.0,
        water: 2.0,
        heat_j_per_mol: 726_620.0,
        autoignition_k: 658.15,
        equation: "CH3OH + 1.5 O2 -> CO2 + 2 H2O",
        provenance: "Complete combustion of liquid methanol. -ΔH°c = 726.62 kJ/mol computed from NBS Circular 500 (Rossini et al. 1952, Series I, a public-domain U.S. Government work, values read from the page images): CO2(g) -94.0518 kcal = -393.51 kJ/mol, H2O(l) -68.3174 kcal = -285.84 kJ/mol, CH3OH(l) -57.02 kcal = -238.57 kJ/mol. Autoignition is the GAS_AUTOIGNITION row (Zabetakis 1965, pending page review)",
    },
    Fuel {
        species: "propanone",
        // CH3COCH3 + 4 O2 -> 3 CO2 + 3 H2O
        oxygen: 4.0,
        carbon_dioxide: 3.0,
        water: 3.0,
        heat_j_per_mol: 1_788_620.0,
        autoignition_k: 738.15,
        equation: "CH3COCH3 + 4 O2 -> 3 CO2 + 3 H2O",
        provenance: "Complete combustion of liquid acetone. -ΔH°c = 1788.62 kJ/mol computed from CO2(g) and H2O(l) as in NBS Circular 500 (Rossini et al. 1952, Series I, a public-domain U.S. Government work, values read from the page images), and propanone(l) -249.4 kJ/mol (Wiberg, Crocker & Morgan 1991, as quoted by the NIST Chemistry WebBook; Circular 500 stops at two-carbon compounds). Autoignition is the GAS_AUTOIGNITION row (Zabetakis 1965, pending page review)",
    },
    Fuel {
        species: "hexane",
        // C6H14 + 9.5 O2 -> 6 CO2 + 7 H2O
        oxygen: 9.5,
        carbon_dioxide: 6.0,
        water: 7.0,
        heat_j_per_mol: 4_163_170.0,
        autoignition_k: 498.15,
        equation: "C6H14 + 9.5 O2 -> 6 CO2 + 7 H2O",
        provenance: "Complete combustion of liquid n-hexane, the registry petrol surrogate. -ΔH°c = 4163.17 kJ/mol computed from CO2(g) and H2O(l) as in NBS Circular 500 (Rossini et al. 1952, Series I, a public-domain U.S. Government work, values read from the page images), and C6H14(l) -198.7 kJ/mol (Good & Smith 1969, as quoted by the NIST Chemistry WebBook, whose combustion average is 4163 ± 20). Autoignition is the GAS_AUTOIGNITION row (Zabetakis 1965, pending page review)",
    },
    // Sweep E (e24, 2026-12-02): every CHO solid or liquid fuel is one row:
    // the stoichiometry is CxHyOz + (x + y/4 − z/2) O2 → x CO2 + y/2 H2O
    // (checked against the registry formula by `every_curated_fuel_balances`
    // and `cho_rows_follow_the_generic_stoichiometry`), the heat is the
    // measured standard enthalpy of combustion.
    Fuel {
        species: "glucose",
        oxygen: 6.0,
        carbon_dioxide: 6.0,
        water: 6.0,
        heat_j_per_mol: 2_803_000.0,
        autoignition_k: 683.0,
        equation: "C6H12O6 + 6 O2 -> 6 CO2 + 6 H2O",
        provenance: "Complete combustion of α-D-glucose. -ΔH°c(cr) = 2803 kJ/mol, NIST Chemistry WebBook condensed-phase thermochemistry for α-D-glucose (primary: bomb calorimetry, as quoted there; secondary-quoted tier). Autoignition: ESTIMATE, taken equal to the sucrose row's 683 K (same carbohydrate class, which caramelises and chars before it burns); no primary autoignition value for crystalline glucose was found",
    },
    Fuel {
        species: "fructose",
        oxygen: 6.0,
        carbon_dioxide: 6.0,
        water: 6.0,
        heat_j_per_mol: 2_810_000.0,
        autoignition_k: 683.0,
        equation: "C6H12O6 + 6 O2 -> 6 CO2 + 6 H2O",
        provenance: "Complete combustion of β-D-fructose. -ΔH°c(cr) = 2810 kJ/mol, NIST Chemistry WebBook condensed-phase thermochemistry (secondary-quoted tier). Autoignition: ESTIMATE, taken equal to the sucrose row's 683 K (same carbohydrate class); no primary value was found",
    },
    Fuel {
        species: "ethyl_acetate",
        oxygen: 5.0,
        carbon_dioxide: 4.0,
        water: 4.0,
        heat_j_per_mol: 2_238_000.0,
        autoignition_k: 699.15,
        equation: "C4H8O2 + 5 O2 -> 4 CO2 + 4 H2O",
        provenance: "Complete combustion of liquid ethyl acetate. -ΔH°c(l) = 2238 kJ/mol, NIST Chemistry WebBook (secondary-quoted tier). Autoignition 426 °C as commonly tabulated from Zabetakis, U.S. Bureau of Mines Bulletin 627 (1965) — pending-review lane, page not cited",
    },
    Fuel {
        species: "propan_1_ol",
        oxygen: 4.5,
        carbon_dioxide: 3.0,
        water: 4.0,
        heat_j_per_mol: 2_021_310.0,
        autoignition_k: 644.26,
        equation: "C3H7OH + 4.5 O2 -> 3 CO2 + 4 H2O",
        provenance: "Complete combustion of liquid 1-propanol. -ΔH°c(l) = 2021.31 kJ/mol, NIST Chemistry WebBook (Mosselman and Dekker 1975; secondary-quoted tier). Autoignition 700 °F: U.S. Coast Guard CHRIS sheet PAL (June 1999, public domain)",
    },
    Fuel {
        species: "isopropanol",
        oxygen: 4.5,
        carbon_dioxide: 3.0,
        water: 4.0,
        heat_j_per_mol: 2_005_800.0,
        autoignition_k: 672.04,
        equation: "(CH3)2CHOH + 4.5 O2 -> 3 CO2 + 4 H2O",
        provenance: "Complete combustion of liquid 2-propanol, rubbing alcohol. -ΔH°c(l) = 2005.8 kJ/mol, NIST Chemistry WebBook (Snelson and Skinner 1961; secondary-quoted tier). Autoignition 750 °F: U.S. Coast Guard CHRIS sheet IPA (June 1999, public domain)",
    },
    Fuel {
        species: "butan_1_ol",
        oxygen: 6.0,
        carbon_dioxide: 4.0,
        water: 5.0,
        heat_j_per_mol: 2_670_000.0,
        autoignition_k: 616.48,
        equation: "C4H9OH + 6 O2 -> 4 CO2 + 5 H2O",
        provenance: "Complete combustion of liquid 1-butanol. -ΔH°c(l) = 2670.0 kJ/mol, NIST Chemistry WebBook (average of ten values, +-20; secondary-quoted tier). Autoignition 650 °F: U.S. Coast Guard CHRIS sheet BAN (June 1999, public domain)",
    },
    Fuel {
        species: "butan_2_ol",
        oxygen: 6.0,
        carbon_dioxide: 4.0,
        water: 5.0,
        heat_j_per_mol: 2_660_600.0,
        autoignition_k: 679.26,
        equation: "C2H5CH(OH)CH3 + 6 O2 -> 4 CO2 + 5 H2O",
        provenance: "Complete combustion of liquid 2-butanol. -ΔH°c(l) = 2660.6 kJ/mol, NIST Chemistry WebBook (Skinner and Snelson 1960; Chao and Rossini 1965; secondary-quoted tier). Autoignition 763 °F: U.S. Coast Guard CHRIS sheet BAS (June 1999, public domain)",
    },
    Fuel {
        species: "tert_butanol",
        oxygen: 6.0,
        carbon_dioxide: 4.0,
        water: 5.0,
        heat_j_per_mol: 2_644_000.0,
        autoignition_k: 753.15,
        equation: "(CH3)3COH + 6 O2 -> 4 CO2 + 5 H2O",
        provenance: "Complete combustion of liquid 2-methylpropan-2-ol. -ΔH°c(l) = 2644.0 kJ/mol, NIST Chemistry WebBook (Skinner and Snelson 1960; secondary-quoted tier). Autoignition 896 °F: U.S. Coast Guard CHRIS sheet BAT (June 1999, public domain)",
    },
    Fuel {
        species: "pentan_1_ol",
        oxygen: 7.5,
        carbon_dioxide: 5.0,
        water: 6.0,
        heat_j_per_mol: 3_330_910.0,
        autoignition_k: 633.15,
        equation: "C5H11OH + 7.5 O2 -> 5 CO2 + 6 H2O",
        provenance: "Complete combustion of liquid 1-pentanol. -ΔH°c(l) = 3330.91 kJ/mol, NIST Chemistry WebBook (Mosselman and Dekker 1975; secondary-quoted tier). Autoignition 680 °F: U.S. Coast Guard CHRIS sheet AAN (June 1999, public domain)",
    },
];

/// The fuel table entry for a species key, if it has one.
pub fn fuel_of(species: &str) -> Option<&'static Fuel> {
    FUELS.iter().find(|fuel| fuel.species == species)
}

/// Elemental fuels an oxidiser salt burns with: charcoal and graphite,
/// sulfur, and the reactive metals of flash powders. The compound fuels are
/// [`FUELS`], [`GAS_FUELS`] and [`METAL_FUELS`]; a new elemental fuel is one
/// key here.
pub const ELEMENTAL_FUELS: &[&str] = &["C", "graphite", "activated_charcoal", "S", "Mg", "Al"];

/// Whether `species` is something an oxidiser burns: a curated fuel, a fuel
/// gas, a metal fuel or an elemental fuel.
pub fn is_fuel(species: &str) -> bool {
    fuel_of(species).is_some()
        || gas_fuel(species).is_some()
        || METAL_FUELS.iter().any(|m| m.metal == species)
        || ELEMENTAL_FUELS.contains(&species)
}

/// Whether the vessel holds any fuel ([`is_fuel`]) above a trace. An
/// oxidiser salt heated with one is a combustion (the Gibbs route's), and
/// heated alone a decomposition (`crate::nitrate_decomposition`).
pub fn holds_fuel(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.moles.0 > 1e-12 && is_fuel(&p.species.0))
}

/// BRD-041 routing: the autoignition temperature of a fuel the registry
/// names, in air near one atmosphere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasAutoignition {
    pub species: &'static str,
    pub autoignition_k: f64,
    pub provenance: &'static str,
}

const ZABETAKIS: &str =
    "Autoignition temperature in air, as commonly tabulated from M. G. Zabetakis, \
    Flammability Characteristics of Combustible Gases and Vapors, U.S. Bureau of Mines Bulletin \
    627 (1965). Pending-review lane: the bulletin was not re-read for this row, so the value is \
    the standard tabulated one and the page is not cited";

/// The fuels the thermal solver must not burn without a spark below these
/// temperatures. Equilibrium would burn methane and air the moment they
/// were warm; a real mixture sits there until a spark or its autoignition
/// temperature, and this table is where the bench says so.
pub const GAS_AUTOIGNITION: &[GasAutoignition] = &[
    GasAutoignition {
        species: "H2",
        autoignition_k: 773.15,
        provenance: ZABETAKIS,
    },
    GasAutoignition {
        species: "methane",
        autoignition_k: 810.15,
        provenance: ZABETAKIS,
    },
    GasAutoignition {
        species: "propane",
        autoignition_k: 743.15,
        provenance: ZABETAKIS,
    },
    GasAutoignition {
        species: "butane",
        autoignition_k: 678.15,
        provenance: ZABETAKIS,
    },
    GasAutoignition {
        species: "CO",
        autoignition_k: 882.15,
        provenance: ZABETAKIS,
    },
    GasAutoignition {
        species: "ethanol",
        autoignition_k: 636.15,
        provenance: ZABETAKIS,
    },
    GasAutoignition {
        species: "methanol",
        autoignition_k: 658.15,
        provenance: ZABETAKIS,
    },
    GasAutoignition {
        species: "propanone",
        autoignition_k: 738.15,
        provenance: ZABETAKIS,
    },
    // Hexane is also the registry's petrol surrogate (`fuel/petrol`), so
    // this row is the number th-048 compares the diesel surrogate against.
    // No `diesel` row is added beside it, and the absence is deliberate:
    // `unsparked_fuels` is read only by `kerotakis_cea`'s equilibrator,
    // which declines any vessel holding a species NASA CEA cannot name —
    // and it cannot name a C12 or C16 alkane. A diesel row here would
    // never be reached. The live diesel autoignition temperatures are in
    // `FUELS` above, where `burnable` reads them, and
    // `the_diesel_surrogate_self_ignites_below_the_petrol_surrogate` pins
    // the comparison across the two tables.
    GasAutoignition {
        species: "hexane",
        autoignition_k: 498.15,
        provenance: ZABETAKIS,
    },
];

pub fn gas_autoignition(species: &str) -> Option<&'static GasAutoignition> {
    GAS_AUTOIGNITION.iter().find(|row| row.species == species)
}
