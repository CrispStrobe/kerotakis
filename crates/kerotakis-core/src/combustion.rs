//! KID-12: burning the solids a kitchen actually has, and letting a
//! flame run out of air.
//!
//! Combustion on this bench was, until now, whatever NASA CEA could
//! reach: hand it a hot charge of species the thermochemical data names,
//! and Gibbs minimisation finds the flame. That covers hydrogen, methane,
//! ethanol, magnesium — and it covers none of the three things a child
//! actually sets fire to. `thermo.inp` has no long-chain solid paraffin
//! (its C-numbers stop at naphthalene and n-decyl), no cellulose and no
//! sucrose, and `charge()` declines the WHOLE vessel the moment one
//! species is outside the dataset. So a candle, a sheet of paper and a
//! spoonful of sugar all reached `NotYetModeled` — the honest answer,
//! and a very thin one for the three commonest fires in a house.
//!
//! This module is the curated complement, and it is deliberately small:
//! a table of complete-combustion stoichiometries with a measured heat of
//! combustion each, an autoignition temperature each, and one piece of
//! real physics on top — **a flame needs a minimum oxygen fraction, not
//! merely some oxygen.** That last part is the whole reason the module
//! earns its place, because it is what the classic demonstrations are
//! about:
//!
//! * A candle under a jar goes out **with most of the oxygen still
//!   there** (about 16% of the jar, not 0%). Every child is told the
//!   flame "used up the oxygen"; it did not, and this model says so.
//! * Carbon dioxide poured over a flame puts it out **by dilution**,
//!   without touching the fuel and without reacting with anything. That
//!   is a fire extinguisher, and here it is one line of arithmetic
//!   rather than a special case.
//! * A nitrogen-swept vessel will not light at all.
//!
//! ## What this claims and what it does not
//!
//! It claims: complete combustion to carbon dioxide and water, the heat
//! that releases, the oxygen it consumes, and whether the surrounding gas
//! can still support a flame. It does **not** claim flame temperature
//! (CEA owns that where it has the data), soot, smoke, char, carbon
//! monoxide from incomplete burning, flame spread, a burn *rate*, or
//! anything about a wick. One `ignite` burns what the air allows, all at
//! once; the clock is not modelled. Where NASA data exists, CEA runs
//! first and this solver never sees the vessel — the table below is only
//! for fuels the dataset does not carry.
//!
//! ## Diesel arrived the same way (th-048)
//!
//! The table stopped being three kitchen solids when the corpus asked why
//! diesel and petrol need different ignition conditions. Petrol's
//! surrogate is hexane, which `thermo.inp` HAS, so petrol burns through
//! CEA and never reaches this file. Diesel's surrogate is a C12/C16
//! n-alkane pair, and `thermo.inp`'s saturated chains stop at n-octane
//! and the n-decyl radical — so diesel lands here, exactly as the candle
//! and the paper did, and for exactly the same reason.
//!
//! That routing split is not an accident of data coverage; it is the
//! answer. `burnable` fires the moment a vessel is above a fuel's
//! autoignition temperature with a boundary to burn against, and the
//! diesel surrogates' 476 K and 478 K are below the petrol surrogate's
//! 498 K. Warm a sealed flask of each to 490 K without a spark and the
//! diesel goes; the petrol is answered by `Event::BelowAutoignition` and
//! sits there. That is compression ignition, computed rather than
//! narrated. What this file does NOT carry is the flash point, which is
//! the other half of the real difference and the half that runs the other
//! way — see the `fuel/diesel` recipe's own lot assumptions.

use crate::ops::Event;
use crate::solve::{Equilibrator, SolveError, SolverRouteKind};
use crate::species::Phase;
use crate::units::{Kelvin, Moles};
use crate::vessel::{Headspace, Provenance, Vessel};
use crate::SpeciesId;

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
/// Source: NFPA 69, Standard on Explosion Prevention Systems (2019),
/// Annex C, Table C.1(a), which reproduces the U.S. Bureau of Mines
/// determinations (Zabetakis, Bulletin 627, 1965). Tier: secondary
/// quoted. These are premixed-vapour limits; a spirit burner's liquid
/// evaporates into the closed gas before and while it burns, so the
/// vapour limit, not the candle-wick teaching value, is what ends it.
/// A fuel without a row keeps [`LIMITING_OXYGEN_FRACTION`].
pub const MEASURED_LIMITING_OXYGEN: &[(&str, f64)] = &[
    ("ethanol", 0.105),
    ("methanol", 0.100),
    ("propanone", 0.115),
    ("hexane", 0.120),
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

/// Fuels standing in this vessel with oxygen to hand — an O₂ portion, or
/// an open headspace on the room's air — while the vessel is below their
/// autoignition temperature. Each is returned with that temperature. A
/// spark (`ignite`) takes the vessel to 1200 K, above every row here, so
/// a sparked mixture is never on this list.
pub fn unsparked_fuels(vessel: &Vessel) -> Vec<(SpeciesId, f64)> {
    let oxygen = vessel.moles_of(&SpeciesId::new("O2")).0 > crate::OBSERVABLE_MOLES
        || matches!(vessel.headspace, crate::vessel::Headspace::Open);
    if !oxygen {
        return Vec::new();
    }
    GAS_AUTOIGNITION
        .iter()
        .filter(|row| vessel.temperature.0 < row.autoignition_k)
        .filter(|row| vessel.moles_of(&SpeciesId::new(row.species)).0 > crate::OBSERVABLE_MOLES)
        .map(|row| (SpeciesId::new(row.species), row.autoignition_k))
        .collect()
}

/// The oxygen mole fraction of the room's air.
///
/// An open vessel is not a ledger: its headspace is the room, and the
/// room is not tracked. Reporting an open beaker's oxygen fraction as
/// zero because no O₂ portion was ever deposited would be a false
/// reading, and it is the reading `moles_of("O2") / gas_moles()` gives.
/// The same 0.21 that `compartment.rs` fills standard air with.
pub const ROOM_OXYGEN_FRACTION: f64 = 0.21;

/// The oxygen fraction of the gas a flame in this vessel would meet.
///
/// One reading, two boundaries. A closed vessel owns its gas, so the
/// fraction is its own — and that is the number `FlameStarved` reports
/// when a jar puts a candle out. An open or swept vessel does not: the
/// open one draws on the room, and the swept one is a nitrogen purge
/// with none coming.
pub fn oxygen_fraction(vessel: &Vessel) -> f64 {
    match air(vessel) {
        Air::Room => ROOM_OXYGEN_FRACTION,
        Air::Inert => 0.0,
        Air::Owned { oxygen, total } => {
            if total > 0.0 {
                oxygen / total
            } else {
                0.0
            }
        }
    }
}

/// The most flammable thing standing in this vessel, and the temperature
/// it would light itself at.
#[derive(Debug, Clone, PartialEq)]
pub struct IgnitionCandidate {
    /// The species a flame would have taken.
    pub fuel: SpeciesId,
    /// How much of it is there.
    pub moles: Moles,
    /// Its autoignition temperature in air, K.
    pub autoignition_k: f64,
}

/// The candidate a flame held to this vessel would have taken, if any.
///
/// "Most flammable" is the lowest autoignition temperature among the
/// species actually present, and both tables are read: `GAS_AUTOIGNITION`
/// for the vapours the equilibrium solver gates, `FUELS` for the curated
/// solids and liquids NASA CEA cannot name. Reading only one of them
/// would have called a candle unburnable in exactly the vessels the
/// curated table exists for.
///
/// This is a reading of the vessel, not a prediction: it says what is
/// there and what that thing needs, and nothing about whether a solver
/// would burn it.
pub fn ignition_candidate(vessel: &Vessel) -> Option<IgnitionCandidate> {
    let present = |species: &str, autoignition_k: f64| {
        let moles = vessel.moles_of(&SpeciesId::new(species));
        (moles.0 > crate::OBSERVABLE_MOLES).then(|| IgnitionCandidate {
            fuel: SpeciesId::new(species),
            moles,
            autoignition_k,
        })
    };
    GAS_AUTOIGNITION
        .iter()
        .filter_map(|row| present(row.species, row.autoignition_k))
        .chain(
            FUELS
                .iter()
                .filter_map(|fuel| present(fuel.species, fuel.autoignition_k)),
        )
        // Lowest autoignition temperature wins: the thing that would have
        // caught first is the thing the flame was offered. Ties cannot
        // happen between the two tables as they stand, and `min_by` keeps
        // the first if they ever do, which is table order and stable.
        .min_by(|a, b| {
            a.autoignition_k
                .partial_cmp(&b.autoignition_k)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// What the vessel's boundary offers a flame.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Air {
    /// Open to the room: the flame draws as much air as it needs. This
    /// is the same assumption CEA's `charge()` makes for an open vessel,
    /// where the atmosphere supplies oxygen up to the stoichiometric
    /// demand — being consistent with it matters more than either
    /// choice.
    Room,
    /// A closed boundary owns its gas, so the flame has exactly this
    /// much oxygen inside this much gas — and it goes out when the
    /// fraction falls too far, not when the oxygen runs out.
    Owned { oxygen: f64, total: f64 },
    /// A nitrogen purge. There is no oxygen and none is coming.
    Inert,
}

fn air(vessel: &Vessel) -> Air {
    match vessel.headspace {
        Headspace::Open => Air::Room,
        Headspace::Swept { .. } => Air::Inert,
        Headspace::Sealed { .. } | Headspace::PressureControlled { .. } => Air::Owned {
            oxygen: vessel
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Gas && p.species.0 == "O2")
                .map(|p| p.moles.0)
                .sum(),
            total: vessel.gas_moles().0,
        },
    }
}

/// How much fuel a closed vessel's gas can burn before the oxygen
/// fraction reaches the limit.
///
/// Burning ξ moles of fuel takes `a·ξ` oxygen out of the gas and puts
/// `(c + w)·ξ` back in, so both the oxygen and the total move. Solving
///
/// ```text
///   (O₂ − aξ) / (T + (c + w − a)ξ) = f
/// ```
///
/// for ξ gives the extent at which the flame reaches the limiting
/// fraction. A vessel that is ALREADY below the limit returns zero or
/// less: that is the carbon-dioxide extinguisher, and it needs no
/// special case.
#[cfg(test)]
fn oxygen_limited_extent(fuel: &Fuel, oxygen: f64, total: f64) -> f64 {
    let f = limiting_oxygen_fraction(fuel.species);
    let swell = fuel.carbon_dioxide + fuel.water - fuel.oxygen;
    let denominator = fuel.oxygen + f * swell;
    if denominator <= 0.0 {
        return (oxygen / fuel.oxygen).max(0.0);
    }
    ((oxygen - f * total) / denominator).max(0.0)
}

/// Burning as a solver: it runs where a curated fuel is above its
/// autoignition temperature and there is a boundary to burn against.
#[derive(Debug, Default, Clone, Copy)]
pub struct CombustionEquilibrator;

/// Whether this vessel holds liquid water. Combustion declines those to
/// the aqueous engine, exactly as `cea-thermal` does: a vessel with a
/// solution in it is not a fire, and two solvers must not both own it.
fn has_liquid_water(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
}

fn burnable(vessel: &Vessel) -> Vec<(&'static Fuel, f64)> {
    if has_liquid_water(vessel) || vessel.label == "tea_light" || crate::paper::is_paper(vessel) {
        return Vec::new();
    }
    let sugar_barrier = vessel.ignition
        && vessel.thermal_state.sugar_ignition_barrier
        && crate::material::charring_catalyst_fraction(vessel).is_none();
    FUELS
        .iter()
        .filter(|fuel| vessel.temperature.0 >= fuel.autoignition_k)
        .filter(|fuel| !(sugar_barrier && fuel.species == "sucrose"))
        .filter_map(|fuel| {
            let moles = vessel.moles_of(&SpeciesId::new(fuel.species)).0;
            (moles > crate::OBSERVABLE_MOLES).then_some((fuel, moles))
        })
        .collect()
}

impl Equilibrator for CombustionEquilibrator {
    fn name(&self) -> &'static str {
        "curated-combustion"
    }

    /// Curated, because `SolverRouteKind` records PROVENANCE — where the
    /// numbers this road runs on came from — and every one of them is a
    /// curated table in this file. [`FUELS`] holds the fuels, their
    /// stoichiometries, their heats of combustion and their autoignition
    /// temperatures, each with a `provenance` string; [`GAS_AUTOIGNITION`]
    /// holds the same for the gases. The arithmetic that shares the oxygen
    /// out and turns moles into joules does not make the road a computed
    /// one, any more than an extent over a curated stoichiometry makes
    /// `curated-reactions` computed.
    ///
    /// Until 2026-09-13 this solver declared nothing and took the trait
    /// default, `Computed` — not a decision, an omission, and the one that
    /// made the pair with `PhaseRouteEquilibrator` look like an
    /// inconsistency. `PLAN.md`'s boil-route question settled the rule on
    /// 2026-09-11 and named this the mislabelled half;
    /// `direct_model_routes.rs::route_kinds_record_where_the_numbers_came_from`
    /// asserts both halves together so neither can flip in silence.
    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Curated
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        !burnable(vessel).is_empty()
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let fuels = burnable(vessel);
        if fuels.is_empty() {
            return Ok(Vec::new());
        }
        // An oxidiser salt beside the fuel gives up its oxygen first, from
        // its cited onset (potassium chlorate and sugar); a closed vessel's
        // flame then burns in that oxygen. See
        // `salt_decomposition::release_beside_curated_fuel`.
        let mut released = Vec::new();
        crate::salt_decomposition::release_beside_curated_fuel(vessel, &mut released);
        crate::nitrate_decomposition::release_beside_curated_fuel(vessel, &mut released);
        let fuels = burnable(vessel);
        let air_at_start = air(vessel);
        let (burned, released_j) = burn_condensed(vessel, &fuels, air_at_start);
        let mut events = released;
        events.extend(burned);
        if released_j <= 0.0 {
            return Ok(events);
        }
        let heat_stays = matches!(air_at_start, Air::Owned { .. });
        book_heat(
            vessel,
            released_j,
            heat_stays,
            curated_provenance(),
            &mut events,
        );
        Ok(events)
    }
}

/// Burn the curated condensed fuels against whatever the boundary offers,
/// returning the events and the heat released, J. Shared by the solver
/// route and the spark route ([`flame_at_spark`]).
fn burn_condensed(
    vessel: &mut Vessel,
    fuels: &[(&'static Fuel, f64)],
    air_at_start: Air,
) -> (Vec<Event>, f64) {
    let mut air = air_at_start;
    let mut events = Vec::new();
    let mut released_j = 0.0;
    let mut starved: Option<(SpeciesId, f64, f64)> = None;
    let charring_catalyst = crate::material::charring_catalyst_fraction(vessel);
    let soot_collector = crate::material::soot_collector(vessel).is_some();

    for &(fuel, present) in fuels {
        let carbohydrate = matches!(
            fuel.species,
            "sucrose" | "glucose" | "fructose" | "cellulose"
        );
        let char_share = if carbohydrate {
            charring_catalyst.unwrap_or(0.0)
        } else if fuel.species == "paraffin" && soot_collector {
            // A few percent of the carbon of a luminous paraffin diffusion
            // flame deposits as soot on a cool surface held in it.
            0.02
        } else {
            0.0
        };
        let oxygen_per_mol = (fuel.oxygen - char_share * fuel.carbon_dioxide).max(0.0);
        let co2_per_mol = (1.0 - char_share) * fuel.carbon_dioxide;
        let extent = match air {
            Air::Room => present,
            Air::Inert => 0.0,
            Air::Owned { oxygen, total } => {
                let f = LIMITING_OXYGEN_FRACTION;
                let swell = co2_per_mol + fuel.water - oxygen_per_mol;
                let denominator = oxygen_per_mol + f * swell;
                let limit = if denominator <= 0.0 {
                    (oxygen / oxygen_per_mol.max(1e-12)).max(0.0)
                } else {
                    ((oxygen - f * total) / denominator).max(0.0)
                };
                limit.min(present)
            }
        };
        if extent <= crate::OBSERVABLE_MOLES {
            // Nothing of this fuel burned, and the reason is the air.
            // Report the fraction the flame actually met.
            let fraction = match air {
                Air::Room => 1.0,
                Air::Inert => 0.0,
                Air::Owned { oxygen, total } => {
                    if total > 0.0 {
                        oxygen / total
                    } else {
                        0.0
                    }
                }
            };
            starved.get_or_insert((SpeciesId::new(fuel.species), 0.0, fraction));
            continue;
        }

        let id = SpeciesId::new(fuel.species);
        let oxygen_used = extent * oxygen_per_mol;
        let carbon_dioxide = extent * co2_per_mol;
        let steam = extent * fuel.water;
        let char_moles = extent * char_share * fuel.carbon_dioxide;

        // Whatever phase holds it: the three kitchen fuels are solids,
        // the two diesel surrogates are liquids, and a fuel that
        // burned has left the vessel either way. Taking it from
        // `Phase::Solid` alone would have burned the diesel without
        // consuming it, and the ledger would have carried it forever.
        vessel.withdraw_phases(
            &id,
            Moles(extent),
            &[Phase::Solid, Phase::Liquid, Phase::Aqueous],
        );
        let remaining = vessel.moles_of(&id);
        if char_moles > crate::OBSERVABLE_MOLES {
            vessel.deposit(SpeciesId::new("C"), Moles(char_moles), Phase::Solid);
            if carbohydrate {
                vessel.thermal_state.sucrose_charred = true;
            }
        }
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: if char_moles > crate::OBSERVABLE_MOLES {
                format!("{} + solid carbon char", fuel.equation)
            } else {
                fuel.equation.to_string()
            },
        });
        events.push(Event::Consumed {
            vessel: vessel.id,
            species: id.clone(),
            moles: Moles(extent),
            remaining: Some(remaining),
        });

        match air {
            Air::Room | Air::Inert => {
                // An open vessel exchanges with the room: the oxygen
                // came from outside the ledger and the products leave
                // it again. Nothing about the room is tracked, which
                // is why a candle in the open never runs out of air.
                // Through the one gas boundary, like every other route
                // that makes a gas (`gas_boundary::release`), so CO2 and
                // steam meet the same owner table as peroxide's oxygen.
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("CO2"),
                    Moles(carbon_dioxide),
                    &mut events,
                );
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("water"),
                    Moles(steam),
                    &mut events,
                );
            }
            Air::Owned { oxygen, total } => {
                let taken =
                    vessel.withdraw_phase(&SpeciesId::new("O2"), Moles(oxygen_used), Phase::Gas);
                events.push(Event::Consumed {
                    vessel: vessel.id,
                    species: SpeciesId::new("O2"),
                    moles: taken,
                    remaining: Some(vessel.moles_of(&SpeciesId::new("O2"))),
                });
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("CO2"),
                    Moles(carbon_dioxide),
                    &mut events,
                );
                crate::gas_boundary::release(
                    vessel,
                    SpeciesId::new("water"),
                    Moles(steam),
                    &mut events,
                );
                let oxygen_left = (oxygen - taken.0).max(0.0);
                let total_left = total - taken.0 + carbon_dioxide + steam;
                air = Air::Owned {
                    oxygen: oxygen_left,
                    total: total_left,
                };
                if extent < present {
                    // The flame stopped while fuel was still there:
                    // the jar, not the candle, ended this.
                    let fraction = if total_left > 0.0 {
                        oxygen_left / total_left
                    } else {
                        0.0
                    };
                    starved.get_or_insert((id.clone(), extent, fraction));
                }
            }
        }

        released_j += crate::reaction_heat::fuel_heat_released_j(fuel, extent) * (1.0 - char_share);
    }

    if let Some((fuel, burned, oxygen_fraction)) = starved {
        events.push(Event::FlameStarved {
            vessel: vessel.id,
            fuel,
            burned: Moles(burned),
            oxygen_fraction,
        });
    }

    (events, released_j)
}

/// Where a flame's heat goes.
///
/// In an OPEN vessel the products leave, and they leave hot: the energy
/// goes up with the exhaust, which is why a candle does not heat its own
/// candlestick to the flame temperature. Booking that heat into whatever
/// happens to be left in the beaker produced a 6000 °C beaker in the
/// curiosity corpus — the arithmetic was right and the physics was absent.
/// So an open burn reports its energy and warms nothing; only a closed
/// boundary, which keeps its own hot gas, can be warmed by it.
fn book_heat(
    vessel: &mut Vessel,
    released_j: f64,
    heat_stays: bool,
    provenance: Provenance,
    events: &mut Vec<Event>,
) {
    if heat_stays
        && matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
        && vessel.heat_capacity() > 0.0
    {
        let from = vessel.temperature;
        let to = Kelvin(vessel.temperature_after(released_j));
        vessel.temperature = to;
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from,
            to,
        });
    }
    events.push(Event::ThermalEquilibrium {
        vessel: vessel.id,
        temperature: vessel.temperature,
        reaction_energy_j: Some(released_j),
        holds_nothing: vessel.contents.is_empty(),
        provenance,
    });
}

fn curated_provenance() -> Provenance {
    Provenance::new(
        "curated combustion (Kerotakis)",
        // A bare id, and there is nothing in it to translate.
        "kerotakis:combustion:curated-fuels-v1",
        // A whole English sentence, on a field a reader sees. The
        // oxygen fraction is a NUMBER: German writes 0,16.
        crate::phrase::Phrase::new(
            "provenance.model.curated-complete-combustion",
            "complete combustion to CO2 and H2O at a tabulated heat of combustion, with a limiting oxygen fraction of {fraction} for a closed boundary",
            vec![(
                "fraction".to_string(),
                crate::phrase::Slot::number("0.16"),
            )],
        ),
        FUELS
            .iter()
            .map(|fuel| format!("{}: {}", fuel.species, fuel.equation))
            .collect(),
        crate::phrase::Phrase::bare(
            "routing.curated-fuel-table",
            "NASA CEA carries no thermochemistry for this fuel, so the curated table answered instead of the vessel reaching the model boundary",
        ),
    )
}

// ── The spark itself (C1 audit, closed-vessel combustion) ──────────────
//
// `ignite` used to mean "take the WHOLE vessel to 1200 K and let the
// solvers decide". That is a fair stand-in for a match held to a dry
// spoonful of sugar, and the wrong physics everywhere else:
//
// * a jar over water, or a beaker whose headspace holds the hydrogen and
//   oxygen an electrolysis made, had its LIQUID raised to 1200 K — so the
//   water boiled away and the gas, which is what a match actually lights,
//   never burned (the aqueous engine owns any vessel with liquid water);
// * the equilibrium engine declines sealed and pressure-controlled
//   boundaries, so magnesium in a closed jar of oxygen only melted;
// * a candle sealed in a jar started from 1200 K and kept every joule in
//   its gas, which is how a 1 g candle burst a 500 mL jar.
//
// A spark heats a few cubic millimetres, not the vessel. So where the
// vessel is closed, or holds liquid water, or holds a gaseous fuel, the
// flame is resolved HERE, at the vessel's own temperature: premixed fuel
// gas burns if — and only if — the mixture is inside its flammability
// limits, condensed curated fuels burn until the closed gas falls to the
// limiting oxygen fraction, and a reactive metal burns the oxygen it is
// given. Heat comes from tabulated standard enthalpies of formation.

/// ΔfH°(H₂O, g, 298.15 K), J/mol. Wagman et al., "The NBS tables of
/// chemical thermodynamic properties", J. Phys. Chem. Ref. Data 11,
/// Suppl. 2 (1982).
const DHF_WATER_GAS: f64 = -241_818.0;
/// ΔfH°(CO₂, g, 298.15 K), J/mol. Wagman et al. (1982).
const DHF_CARBON_DIOXIDE: f64 = -393_509.0;

const WAGMAN_1982: &str = "ΔfH° at 298.15 K from D. D. Wagman et al., The NBS tables of chemical \
    thermodynamic properties, J. Phys. Chem. Ref. Data 11, Suppl. 2 (1982); products taken as \
    CO2(g) and H2O(g), so the heat is the lower heating value";
const ZABETAKIS_LIMITS: &str =
    "Lower and upper flammability limits in air at room temperature and \
    1 atm, upward propagation, from M. G. Zabetakis, Flammability Characteristics of Combustible \
    Gases and Vapors, U.S. Bureau of Mines Bulletin 627 (1965), Table A-1 (hydrogen 4.0–75 vol%, \
    consistent with H. F. Coward and G. W. Jones, Bulletin 503 (1952))";

/// A gaseous fuel a spark can light, with its flammability limits.
#[derive(Debug, Clone, Copy)]
pub struct GasFuel {
    /// Registry species key.
    pub species: &'static str,
    /// Moles of O₂ per mole of fuel for complete combustion.
    pub oxygen: f64,
    /// Moles of CO₂ per mole of fuel.
    pub carbon_dioxide: f64,
    /// Moles of H₂O per mole of fuel.
    pub water: f64,
    /// ΔfH° of the fuel gas at 298.15 K, J/mol (Wagman 1982).
    pub formation_j: f64,
    /// Lower flammability limit in air, mole fraction.
    pub lower_limit: f64,
    /// Upper flammability limit in air, mole fraction.
    pub upper_limit: f64,
    /// Balance-checked by `every_gas_fuel_balances`.
    pub equation: &'static str,
}

impl GasFuel {
    /// Heat released per mole of fuel burned to CO₂(g) and H₂O(g), J.
    pub fn heat_j_per_mol(&self) -> f64 {
        self.formation_j - self.carbon_dioxide * DHF_CARBON_DIOXIDE - self.water * DHF_WATER_GAS
    }
}

/// Gaseous fuels: ΔfH° from Wagman (1982), limits from Zabetakis (1965).
pub const GAS_FUELS: &[GasFuel] = &[
    GasFuel {
        species: "H2",
        oxygen: 0.5,
        carbon_dioxide: 0.0,
        water: 1.0,
        formation_j: 0.0,
        lower_limit: 0.040,
        upper_limit: 0.75,
        equation: "2 H2 + O2 -> 2 H2O",
    },
    GasFuel {
        species: "methane",
        oxygen: 2.0,
        carbon_dioxide: 1.0,
        water: 2.0,
        formation_j: -74_810.0,
        lower_limit: 0.050,
        upper_limit: 0.150,
        equation: "CH4 + 2 O2 -> CO2 + 2 H2O",
    },
    GasFuel {
        species: "CO",
        oxygen: 0.5,
        carbon_dioxide: 1.0,
        water: 0.0,
        formation_j: -110_525.0,
        lower_limit: 0.125,
        upper_limit: 0.74,
        equation: "2 CO + O2 -> 2 CO2",
    },
    GasFuel {
        species: "ethene",
        oxygen: 3.0,
        carbon_dioxide: 2.0,
        water: 2.0,
        formation_j: 52_260.0,
        lower_limit: 0.027,
        upper_limit: 0.36,
        equation: "C2H4 + 3 O2 -> 2 CO2 + 2 H2O",
    },
    GasFuel {
        species: "propane",
        oxygen: 5.0,
        carbon_dioxide: 3.0,
        water: 4.0,
        formation_j: -103_850.0,
        lower_limit: 0.021,
        upper_limit: 0.095,
        equation: "C3H8 + 5 O2 -> 3 CO2 + 4 H2O",
    },
    GasFuel {
        species: "butane",
        oxygen: 6.5,
        carbon_dioxide: 4.0,
        water: 5.0,
        formation_j: -126_150.0,
        lower_limit: 0.018,
        upper_limit: 0.084,
        equation: "2 C4H10 + 13 O2 -> 8 CO2 + 10 H2O",
    },
];

pub fn gas_fuel(species: &str) -> Option<&'static GasFuel> {
    GAS_FUELS.iter().find(|row| row.species == species)
}

/// A metal that burns in oxygen to a single oxide.
#[derive(Debug, Clone, Copy)]
pub struct MetalFuel {
    pub metal: &'static str,
    pub oxide: &'static str,
    /// Moles of O₂ per mole of metal.
    pub oxygen: f64,
    /// Moles of oxide per mole of metal.
    pub oxide_per_metal: f64,
    /// ΔfH° of the oxide at 298.15 K, J/mol (Wagman 1982).
    pub oxide_formation_j: f64,
    pub equation: &'static str,
}

/// Metals the spark route burns inside a closed boundary. Magnesium only:
/// it burns with a self-sustaining flame once lit, and its single oxide
/// is on the shelf. Iron (to Fe₃O₄) waits for that oxide to be
/// registered; it is not substituted with Fe₂O₃.
pub const METAL_FUELS: &[MetalFuel] = &[MetalFuel {
    metal: "Mg",
    oxide: "MgO",
    oxygen: 0.5,
    oxide_per_metal: 1.0,
    oxide_formation_j: -601_700.0,
    equation: "2 Mg + O2 -> 2 MgO",
}];

/// Metals that do not keep burning in air or in oxygen at one atmosphere:
/// their oxide gives too little heat, or none at all. Copper and nickel are
/// what oxygen piping is made of for this reason (ASTM MNL 36, *Safe Use of
/// Oxygen and Oxygen Systems*). An equilibrium calculation cannot know this;
/// it turns copper into its oxide because the oxide is more stable.
const METALS_THAT_DO_NOT_BURN: &[&str] = &["Cu", "Ni", "Ag", "Au", "Pt"];

/// The metal a flame can at most tarnish, when nothing else in this dry
/// vessel could react with it or burn. Gases beside it are only air.
pub fn only_tarnishes(vessel: &Vessel) -> Option<SpeciesId> {
    let mut metal = None;
    for portion in vessel.contents.iter().filter(|p| p.moles.0 > 0.0) {
        let key = portion.species.0.as_str();
        match portion.phase {
            Phase::Solid if METALS_THAT_DO_NOT_BURN.contains(&key) => {
                metal.get_or_insert_with(|| portion.species.clone());
            }
            Phase::Gas if matches!(key, "O2" | "N2" | "CO2" | "water" | "Ar") => {}
            _ => return None,
        }
    }
    metal.filter(|_| vessel.unresolved_materials.is_empty())
}

/// Lower flammability limits in air of the liquid fuels that mix with water
/// (Zabetakis, U.S. Bureau of Mines Bulletin 627, 1965).
const WATER_MISCIBLE_FUEL_LIMITS: &[(&str, f64)] = &[
    ("methanol", 0.067),
    ("ethanol", 0.033),
    ("propanone", 0.026),
];

/// How a water-miscible fuel's vapour stands over its solution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VapourOverSolution {
    /// Rich enough to catch at the vessel's temperature.
    Catches,
    /// Too thin. `gap_k` is the way to the flash point, if there is one
    /// below water's boil.
    TooThin { gap_k: Option<f64> },
}

/// Whether the vapour over a watery fuel reaches its lower flammability
/// limit, by modified Raoult's law: `x·γ·p° / P` against the limit, with
/// UNIFAC activity coefficients (Liaw et al., J. Loss Prev. Process Ind. 15
/// (2002) 429, predict flash points this way to a few kelvin). `None` when a
/// datum is missing or there is no water, and then dilution decides nothing.
pub fn vapour_over_solution(vessel: &Vessel, fuel: &str) -> Option<VapourOverSolution> {
    let limit = WATER_MISCIBLE_FUEL_LIMITS
        .iter()
        .find(|(key, _)| *key == fuel)?
        .1;
    let liquid = |key: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Liquid | Phase::Aqueous))
            .map(|p| p.moles.0)
            .sum()
    };
    let (n_fuel, n_water) = (liquid(fuel), liquid("water"));
    if n_fuel <= 0.0 || n_water <= 0.0 {
        return None;
    }
    let id = SpeciesId::new(fuel);
    let row = kerotakis_thermo::pack::row_by_inchikey(crate::species::lookup(&id)?.inchikey)?;
    let groups = crate::bench::partition_groups(&id)?;
    let water = crate::bench::water_groups();
    let table = kerotakis_thermo::unifac::approved_table();
    let x = n_fuel / (n_fuel + n_water);
    let richness = |kelvin: f64| -> Option<f64> {
        let gamma = kerotakis_thermo::unifac::try_activity_coefficients(
            &table,
            &[(groups.clone(), x), (water.clone(), 1.0 - x)],
            kelvin,
        )
        .ok()?[0];
        let pure = row.saturation_pressure_kpa(kelvin - 273.15).ok()?;
        Some(x * gamma * pure / crate::states::ATMOSPHERE_KPA / limit)
    };
    let here = vessel.temperature.0;
    if richness(here)? >= 1.0 {
        return Some(VapourOverSolution::Catches);
    }
    let mut gap_k = None;
    for step in 1..=100 {
        let kelvin = here + f64::from(step);
        if kelvin > 373.15 {
            break;
        }
        if richness(kelvin).is_some_and(|r| r >= 1.0) {
            gap_k = Some(f64::from(step));
            break;
        }
    }
    Some(VapourOverSolution::TooThin { gap_k })
}

/// Whether a premixed fuel gas can carry a flame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Flammability {
    /// Inside the limits: a spark lights it.
    Flammable,
    /// Too little fuel: below the (mixture) lower limit.
    Lean { fuel_fraction: f64, limit: f64 },
    /// Too little oxygen per fuel: richer than the upper limit allows.
    Rich { fuel_fraction: f64, limit: f64 },
}

/// Judge a premixed gas against its flammability limits.
///
/// The limits of a fuel MIXTURE are Le Chatelier's rule,
/// `L = 1 / Σ(yᵢ / Lᵢ)` with `yᵢ` each fuel's share of the fuel. The lower
/// limit is a fuel fraction of the whole gas, so inert dilution counts
/// against it. The upper limit is tabulated in AIR; to apply it to a gas
/// that is not air (electrolysis gas, oxygen-enriched jars) it is read as
/// what it physically is — a minimum of oxygen per mole of fuel,
/// `0.2095·(1 − U)/U` — which leaves it exact in air and conservative in
/// oxygen (hydrogen in pure oxygen is flammable to 94%, Zabetakis 1965,
/// against the 93% this reading allows). Editorial reading (Kerotakis).
pub fn flammability(fuels: &[(&GasFuel, f64)], oxygen: f64, total: f64) -> Flammability {
    let fuel_total: f64 = fuels.iter().map(|(_, n)| n).sum();
    if fuel_total <= 0.0 || total <= 0.0 {
        return Flammability::Lean {
            fuel_fraction: 0.0,
            limit: 0.0,
        };
    }
    let mix = |limit: fn(&GasFuel) -> f64| {
        1.0 / fuels
            .iter()
            .map(|(fuel, n)| (n / fuel_total) / limit(fuel))
            .sum::<f64>()
    };
    let lower = mix(|f| f.lower_limit);
    let upper = mix(|f| f.upper_limit);
    let fraction = fuel_total / total;
    if fraction < lower {
        return Flammability::Lean {
            fuel_fraction: fraction,
            limit: lower,
        };
    }
    let oxygen_per_fuel_needed = 0.2095 * (1.0 - upper) / upper;
    if oxygen / fuel_total < oxygen_per_fuel_needed {
        return Flammability::Rich {
            fuel_fraction: fraction,
            limit: upper,
        };
    }
    Flammability::Flammable
}

fn gas_moles_of(vessel: &Vessel, species: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species.0 == species)
        .map(|p| p.moles.0)
        .sum()
}

/// The dataset id the spark route's `ThermalEquilibrium` carries.
pub const SPARK_FLAME_DATASET: &str = "kerotakis:combustion:spark-flame-v1";

fn spark_provenance() -> Provenance {
    Provenance::new(
        "spark flame (Kerotakis)",
        SPARK_FLAME_DATASET,
        crate::phrase::Phrase::bare(
            "provenance.model.spark-flame",
            "a spark lights only what is flammable where it is held: fuel gas inside its flammability limits burns to completion of the scarcer reactant, condensed fuels burn until a closed gas falls to the limiting oxygen fraction, and magnesium burns the oxygen it is given; heats from standard enthalpies of formation",
        ),
        GAS_FUELS
            .iter()
            .map(|f| format!("{}: {} ({WAGMAN_1982}; {ZABETAKIS_LIMITS})", f.species, f.equation))
            .chain(
                METAL_FUELS
                    .iter()
                    .map(|m| format!("{}: {} ({WAGMAN_1982})", m.metal, m.equation)),
            )
            .collect(),
        crate::phrase::Phrase::bare(
            "routing.spark-flame",
            "the spark was resolved where it is held — in the gas or on the fuel — instead of raising the whole vessel to flame temperature",
        ),
    )
}

/// Key of the note that marks a closed flame's temperature and pressure as
/// an adiabatic upper bound; `Bench::vent_if_burst` reads it. Must equal
/// the literal in `wall_loss_note` (kept literal for the locale lint).
pub const CLOSED_FLAME_WALL_LOSS: &str = "not-modeled.closed-flame-wall-loss";

fn wall_loss_note(vessel: crate::VesselId) -> Event {
    Event::not_modeled(
        vessel,
        crate::ops::NotModelledCause::ModelBoundary,
        crate::phrase::Phrase::bare(
            "not-modeled.closed-flame-wall-loss",
            "heat loss from this closed flame to the vessel wall and the room is not modelled: every joule stays in the contents, so the temperature and pressure shown are an adiabatic upper bound; a real jar cools within seconds",
        ),
    )
}

/// Resolve a spark where the old "whole vessel to 1200 K" stand-in is the
/// wrong physics, or return `None` to leave `ignite` on that path (a dry,
/// open vessel with no fuel gas: a match to sugar, a spirit burner).
pub fn flame_at_spark(vessel: &mut Vessel) -> Option<Vec<Event>> {
    let held = oxidisers_below_onset(vessel);
    let mut events = spark_flame(vessel)?;
    // The spark route resolves a closed vessel's flame at the vessel's own
    // temperature. An oxidiser salt beside the fuel (potassium chlorate or
    // nitrate with sugar) would release its oxygen only at its cited
    // onset, and the lab has no sourced local flame temperature at the
    // salt to say whether that onset is reached. So the salt is left as it
    // is, and the bench says which datum is missing rather than burning
    // the fuel as though the salt were not there without comment.
    for (salt, onset) in held {
        events.push(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::NoReviewedDatum,
            crate::phrase::Phrase::new(
                "not-modeled.oxidiser-spark-local-temperature",
                "{species} beside the fuel: a spark heats only a small zone, and the lab has no sourced local flame temperature at the salt to tell whether it reaches the cited {onset} K decomposition onset, so the salt gives up no oxygen here",
                vec![
                    ("species".to_string(), crate::phrase::Slot::text(salt.to_string())),
                    ("onset".to_string(), crate::phrase::Slot::number(format!("{onset:.1}"))),
                ],
            ),
        ));
    }
    Some(events)
}

/// Dry oxidiser salts with a decomposition row (`salt_decomposition`,
/// `nitrate_decomposition`) present beside a fuel and below the onset that
/// applies in this vessel: `(registry key, onset K)`.
pub fn oxidisers_below_onset(vessel: &Vessel) -> Vec<(&'static str, f64)> {
    if !holds_fuel(vessel) || has_liquid_water(vessel) {
        return Vec::new();
    }
    let dry = |key: &str| {
        vessel
            .contents
            .iter()
            .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Solid | Phase::Liquid))
            .map(|p| p.moles.0)
            .sum::<f64>()
            > crate::OBSERVABLE_MOLES
    };
    let t = vessel.temperature.0;
    let salts = crate::salt_decomposition::ROWS.iter().filter_map(|row| {
        let onset = crate::salt_decomposition::onset_k(row, vessel)?;
        (dry(row.salt) && t < onset).then_some((row.salt, onset))
    });
    let nitrates = crate::nitrate_decomposition::ONSETS
        .iter()
        .filter_map(|row| {
            let onset = crate::nitrate_decomposition::decomposition(row.nitrate)?.onset_k;
            (dry(row.nitrate) && t < onset).then_some((row.nitrate, onset))
        });
    salts.chain(nitrates).collect()
}

fn spark_flame(vessel: &mut Vessel) -> Option<Vec<Event>> {
    let closed = matches!(
        vessel.headspace,
        Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
    );
    let open = matches!(vessel.headspace, Headspace::Open);
    if !closed && !open {
        return None;
    }
    let wet = has_liquid_water(vessel);
    let gases: Vec<(&'static GasFuel, f64)> = GAS_FUELS
        .iter()
        .map(|f| (f, gas_moles_of(vessel, f.species)))
        .filter(|(_, n)| *n > crate::OBSERVABLE_MOLES)
        .collect();
    let mut condensed: Vec<(&'static Fuel, f64)> = FUELS
        .iter()
        .map(|f| (f, vessel.moles_of(&SpeciesId::new(f.species)).0))
        .filter(|(_, n)| *n > crate::OBSERVABLE_MOLES)
        .collect();
    // A fuel under its flash point does not light, whatever is held to it.
    let mut too_thin: Option<(SpeciesId, f64, Option<f64>)> = None;
    condensed.retain(|(fuel, moles)| {
        let Some(VapourOverSolution::TooThin { gap_k }) =
            vapour_over_solution(vessel, fuel.species)
        else {
            return true;
        };
        too_thin.get_or_insert((SpeciesId::new(fuel.species), *moles, gap_k));
        false
    });
    let metals: Vec<(&'static MetalFuel, f64)> = METAL_FUELS
        .iter()
        .map(|m| {
            let n = vessel
                .contents
                .iter()
                .filter(|p| p.species.0 == m.metal && p.phase == Phase::Solid)
                .map(|p| p.moles.0)
                .sum::<f64>();
            (m, n)
        })
        .filter(|(_, n)| closed && *n > crate::OBSERVABLE_MOLES)
        .collect();
    // A dry open vessel stays on the equilibrium road: NASA CEA owns a
    // methane or butane flame in the room's air and computes its flame
    // temperature. Only where that road is closed (a closed boundary) or
    // wrong (liquid water, which it would boil) does the spark resolve here.
    if gases.is_empty() && condensed.is_empty() && metals.is_empty() {
        if let Some((fuel, moles, gap_k)) = too_thin {
            return Some(vec![Event::DidNotIgnite {
                vessel: vessel.id,
                reason: crate::ops::DidNotIgniteReason::VapourTooThin,
                fuel: Some(fuel),
                fuel_moles: Some(Moles(moles)),
                oxygen_fraction: Some(oxygen_fraction(vessel)),
                gap_k,
            }]);
        }
    }
    let ours = (closed && (!gases.is_empty() || !condensed.is_empty() || !metals.is_empty()))
        || (wet && (!gases.is_empty() || !condensed.is_empty()));
    if !ours {
        return None;
    }

    let id = vessel.id;
    let mut events = Vec::new();
    let mut released_j = 0.0;
    let mut burned: Option<SpeciesId> = None;
    let mut refused: Option<(SpeciesId, Flammability)> = None;

    // 1. Premixed fuel gas.
    if !gases.is_empty() {
        let (oxygen, total) = if closed {
            (gas_moles_of(vessel, "O2"), vessel.gas_moles().0)
        } else {
            (f64::INFINITY, f64::INFINITY)
        };
        // An open vessel's fuel gas meets the room at its mouth: it burns
        // as it leaves, whatever its own composition (the "pop" of a test
        // tube of hydrogen). A closed one is judged as the mixture it is.
        let verdict = if closed {
            flammability(&gases, oxygen, total)
        } else {
            Flammability::Flammable
        };
        if verdict == Flammability::Flammable {
            let demand: f64 = gases.iter().map(|(f, n)| f.oxygen * n).sum();
            let share = if closed && demand > oxygen {
                oxygen / demand
            } else {
                1.0
            };
            let mut oxygen_used = 0.0;
            let mut co2 = 0.0;
            let mut steam = 0.0;
            for &(fuel, present) in &gases {
                let extent = present * share;
                let species = SpeciesId::new(fuel.species);
                vessel.withdraw_phase(&species, Moles(extent), Phase::Gas);
                events.push(Event::ReactionOccurred {
                    vessel: id,
                    equation: fuel.equation.to_string(),
                });
                events.push(Event::Consumed {
                    vessel: id,
                    species: species.clone(),
                    moles: Moles(extent),
                    remaining: Some(vessel.moles_of(&species)),
                });
                oxygen_used += extent * fuel.oxygen;
                co2 += extent * fuel.carbon_dioxide;
                steam += extent * fuel.water;
                released_j += extent * fuel.heat_j_per_mol();
                burned.get_or_insert(species);
            }
            book_products(vessel, closed, oxygen_used, co2, steam, &mut events);
        } else {
            refused = Some((SpeciesId::new(gases[0].0.species), verdict));
        }
    }

    // 2. Reactive metals in a closed jar of oxygen.
    for &(metal, present) in &metals {
        let oxygen = gas_moles_of(vessel, "O2");
        let extent = present.min(oxygen / metal.oxygen);
        if extent <= crate::OBSERVABLE_MOLES {
            continue;
        }
        let species = SpeciesId::new(metal.metal);
        vessel.withdraw_phase(&species, Moles(extent), Phase::Solid);
        let taken = vessel.withdraw_phase(
            &SpeciesId::new("O2"),
            Moles(extent * metal.oxygen),
            Phase::Gas,
        );
        let oxide = extent * metal.oxide_per_metal;
        vessel.deposit(SpeciesId::new(metal.oxide), Moles(oxide), Phase::Solid);
        events.push(Event::ReactionOccurred {
            vessel: id,
            equation: metal.equation.to_string(),
        });
        events.push(Event::Consumed {
            vessel: id,
            species: species.clone(),
            moles: Moles(extent),
            remaining: Some(vessel.moles_of(&species)),
        });
        events.push(Event::Consumed {
            vessel: id,
            species: SpeciesId::new("O2"),
            moles: taken,
            remaining: Some(vessel.moles_of(&SpeciesId::new("O2"))),
        });
        released_j += -metal.oxide_formation_j * oxide;
        burned.get_or_insert(species);
    }

    // 3. Condensed curated fuels: the candle over water, the sealed jar.
    if !condensed.is_empty() && (closed || wet) {
        let (more, heat) = burn_condensed(vessel, &condensed, air(vessel));
        if heat > 0.0 {
            burned.get_or_insert(SpeciesId::new(condensed[0].0.species));
        }
        events.extend(more);
        released_j += heat;
    }

    if released_j <= 0.0 && refused.is_none() && closed && gas_moles_of(vessel, "O2") <= 0.0 {
        // A closed boundary with no oxygen in it at all: name the fuel
        // that could not light, so the absence is not read as "it cannot
        // burn" (a FlameStarved at zero extent says the same of a candle).
        let fuel = condensed
            .first()
            .map(|(f, _)| SpeciesId::new(f.species))
            .or_else(|| metals.first().map(|(m, _)| SpeciesId::new(m.metal)));
        if let Some(fuel) = fuel {
            let moles = vessel.moles_of(&fuel);
            events.push(Event::DidNotIgnite {
                vessel: id,
                reason: crate::ops::DidNotIgniteReason::NoOxygen,
                fuel: Some(fuel),
                fuel_moles: Some(moles),
                oxygen_fraction: Some(0.0),
                gap_k: None,
            });
        }
        return Some(events);
    }
    if released_j <= 0.0 {
        // Nothing caught. Say which absence this is, in the reading the
        // learner can check: the fuel gas is there and out of its limits.
        if let Some((fuel, verdict)) = refused {
            let moles = vessel.moles_of(&fuel);
            let oxygen_fraction = oxygen_fraction(vessel);
            let (fraction, limit, key, en) = match verdict {
                Flammability::Lean { fuel_fraction, limit } => (
                    fuel_fraction,
                    limit,
                    "not-modeled.gas-mixture-too-lean",
                    "the fuel gas is {fraction}% of the gas, below its lower flammability limit of {limit}%: a spark makes a small flash at most, and no flame travels through a mixture this lean",
                ),
                Flammability::Rich { fuel_fraction, limit } => (
                    fuel_fraction,
                    limit,
                    "not-modeled.gas-mixture-too-rich",
                    "the fuel gas is {fraction}% of the gas, with too little oxygen for its upper flammability limit of {limit}% in air: it cannot burn inside this vessel, only where it meets the air outside",
                ),
                Flammability::Flammable => unreachable!("a flammable verdict burns"),
            };
            events.push(Event::not_modeled(
                id,
                crate::ops::NotModelledCause::ModelBoundary,
                crate::phrase::Phrase::new(
                    key,
                    en,
                    vec![
                        (
                            "fraction".to_string(),
                            crate::phrase::Slot::number(format!("{:.1}", fraction * 100.0)),
                        ),
                        (
                            "limit".to_string(),
                            crate::phrase::Slot::number(format!("{:.1}", limit * 100.0)),
                        ),
                    ],
                ),
            ));
            events.push(Event::DidNotIgnite {
                vessel: id,
                reason: if matches!(verdict, Flammability::Rich { .. }) {
                    crate::ops::DidNotIgniteReason::NoOxygen
                } else {
                    crate::ops::DidNotIgniteReason::NotModelled
                },
                fuel: Some(fuel),
                fuel_moles: Some(moles),
                oxygen_fraction: Some(oxygen_fraction),
                gap_k: None,
            });
        }
        return Some(events);
    }

    let flame = burned
        .as_ref()
        .and_then(crate::species::lookup)
        .and_then(|d| d.flame_colour)
        .or_else(|| {
            // Editorial bounded flame-appearance rows for volatile fuels
            // whose small clean premixed flame is blue even though the
            // registry optical table carries no measured emission colour.
            // The class words are classroom observations, not measured
            // spectra or flame temperatures.
            burned
                .as_ref()
                .filter(|sp| matches!(sp.0.as_str(), "ethanol" | "methanol"))
                .map(|_| "blue")
        })
        .map(str::to_string);
    events.insert(
        0,
        Event::Ignited {
            vessel: id,
            flame,
            energy_j: Some(released_j),
        },
    );
    book_heat(vessel, released_j, closed, spark_provenance(), &mut events);
    if closed {
        events.push(wall_loss_note(id));
    }
    Some(events)
}

/// Put a gas burn's products where the boundary keeps them.
fn book_products(
    vessel: &mut Vessel,
    closed: bool,
    oxygen_used: f64,
    co2: f64,
    steam: f64,
    events: &mut Vec<Event>,
) {
    let id = vessel.id;
    if closed {
        let taken = vessel.withdraw_phase(&SpeciesId::new("O2"), Moles(oxygen_used), Phase::Gas);
        events.push(Event::Consumed {
            vessel: id,
            species: SpeciesId::new("O2"),
            moles: taken,
            remaining: Some(vessel.moles_of(&SpeciesId::new("O2"))),
        });
        for (species, moles) in [("CO2", co2), ("water", steam)] {
            if moles > 0.0 {
                vessel.deposit(SpeciesId::new(species), Moles(moles), Phase::Gas);
                events.push(Event::GasContained {
                    vessel: id,
                    species: SpeciesId::new(species),
                    moles: Moles(moles),
                });
            }
        }
    } else {
        for (species, moles) in [("CO2", co2), ("water", steam)] {
            if moles > 0.0 {
                events.push(Event::GasEvolved {
                    vessel: id,
                    species: SpeciesId::new(species),
                    moles: Moles(moles),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every equation in the table conserves C, H and O. A heat of
    /// combustion attached to an unbalanced equation would be a number
    /// with nothing behind it.
    #[test]
    fn sugars_burn_with_their_food_energy() {
        // A nutrition label's 3.75 kcal/g (15.7 kJ/g) for glucose; the
        // combustion rows must land within 2 % of it, per gram.
        for key in ["glucose", "fructose"] {
            let fuel = fuel_of(key).expect("CHO fuel row");
            let m = crate::species::lookup(&SpeciesId::new(key))
                .expect("registry sugar")
                .molar_mass;
            let kj_per_g = fuel.heat_j_per_mol / m / 1000.0;
            assert!((kj_per_g - 15.6).abs() < 0.35, "{key}: {kj_per_g} kJ/g");
            // CxHyOz + (x + y/4 − z/2) O2: 6 + 3 − 3 = 6.
            assert_eq!(fuel.oxygen, 6.0);
        }
    }

    #[test]
    fn every_curated_fuel_balances() {
        for fuel in FUELS {
            let s = crate::species::lookup(&SpeciesId::new(fuel.species))
                .unwrap_or_else(|| panic!("{} must be an installed species", fuel.species));
            let formula = s.formula;
            // Read the counts straight off the formula string: the table
            // must agree with the species it names, not with itself.
            let count = |element: &str| -> f64 {
                let mut total = 0.0;
                let bytes: Vec<char> = formula.chars().collect();
                let mut i = 0;
                while i < bytes.len() {
                    let start = i;
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_lowercase() {
                        i += 1;
                    }
                    let symbol: String = bytes[start..i].iter().collect();
                    let digits_start = i;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                    let n: f64 = if i > digits_start {
                        bytes[digits_start..i]
                            .iter()
                            .collect::<String>()
                            .parse()
                            .expect("digits")
                    } else {
                        1.0
                    };
                    if symbol == element {
                        total += n;
                    }
                }
                total
            };
            assert_eq!(
                count("C"),
                fuel.carbon_dioxide,
                "carbon in {}",
                fuel.species
            );
            assert_eq!(count("H"), fuel.water * 2.0, "hydrogen in {}", fuel.species);
            assert_eq!(
                count("O") + fuel.oxygen * 2.0,
                fuel.carbon_dioxide * 2.0 + fuel.water,
                "oxygen in {}",
                fuel.species
            );
        }
    }

    /// th-048's answer, pinned across the two tables that hold it.
    ///
    /// "Diesel self-ignites at a lower temperature than petrol" is a
    /// comparison between a `FUELS` row and a `GAS_AUTOIGNITION` row,
    /// because the two fuels route to different solvers — and a claim
    /// that lives in two tables is exactly the kind that drifts apart
    /// silently. Both diesel surrogates must stay below the petrol
    /// surrogate, or the corpus row is answering with the wrong sign.
    #[test]
    fn the_diesel_surrogate_self_ignites_below_the_petrol_surrogate() {
        let petrol = gas_autoignition("hexane")
            .expect("hexane is the registry's petrol surrogate and carries an autoignition row");
        for key in ["dodecane", "hexadecane"] {
            let diesel = fuel_of(key).unwrap_or_else(|| panic!("{key} is a curated fuel"));
            assert!(
                diesel.autoignition_k < petrol.autoignition_k,
                "{key} autoignites at {} K, which is not below the petrol surrogate's {} K",
                diesel.autoignition_k,
                petrol.autoignition_k
            );
        }
    }

    /// A curated fuel must be a species the shelf actually has, in the
    /// phase the burn withdraws from. The three kitchen fuels are solids
    /// and the two diesel surrogates are liquids; nothing here may be a
    /// gas, because a gas fuel with a NASA record would never reach this
    /// solver and one without a record has no thermochemistry at all.
    #[test]
    fn every_curated_fuel_is_a_condensed_registry_species() {
        for fuel in FUELS {
            let s = crate::species::lookup(&SpeciesId::new(fuel.species))
                .unwrap_or_else(|| panic!("{} must be an installed species", fuel.species));
            assert!(
                matches!(s.standard_phase, Phase::Solid | Phase::Liquid),
                "{} is {:?}, not a condensed fuel",
                fuel.species,
                s.standard_phase
            );
        }
    }

    /// The extinguisher, as arithmetic: a jar whose oxygen fraction is
    /// already under the limit burns nothing at all, however much oxygen
    /// it holds in absolute terms.
    #[test]
    fn a_diluted_jar_burns_nothing_even_with_oxygen_in_it() {
        let fuel = fuel_of("paraffin").expect("paraffin is a curated fuel");
        // 1 mol of oxygen is a great deal of oxygen — inside 10 mol of
        // carbon dioxide it is 9%, and no candle burns in that.
        assert_eq!(oxygen_limited_extent(fuel, 1.0, 11.0), 0.0);
        // The same oxygen in ordinary air does burn.
        assert!(oxygen_limited_extent(fuel, 1.0, 5.0) > 0.0);
    }

    /// A sealed jar leaves most of its oxygen behind — the point of the
    /// demonstration, and the opposite of what the phrase "it used up
    /// the oxygen" says.
    #[test]
    fn a_sealed_jar_stops_with_oxygen_to_spare() {
        let fuel = fuel_of("paraffin").expect("paraffin is a curated fuel");
        // A 1 L jar of room air holds about 0.041 mol of gas, of which
        // 0.0086 mol is oxygen.
        let oxygen = 0.0086;
        let total = 0.041;
        let extent = oxygen_limited_extent(fuel, oxygen, total);
        let left = oxygen - extent * fuel.oxygen;
        assert!(left > 0.0, "the flame must not consume the last oxygen");
        assert!(
            left / oxygen > 0.7,
            "most of the oxygen is still there: {left} of {oxygen}"
        );
    }

    /// Every gas fuel row conserves C, H and O, and its heat matches the
    /// lower heating values derived from Wagman (1982).
    #[test]
    fn every_gas_fuel_balances_and_carries_its_sourced_heat() {
        for fuel in GAS_FUELS {
            let s = crate::species::lookup(&SpeciesId::new(fuel.species))
                .unwrap_or_else(|| panic!("{} must be an installed species", fuel.species));
            let f = crate::stoich::parse_formula(s.formula).expect("formula");
            let count = |e: &str| f.counts.get(e).copied().unwrap_or(0.0);
            assert_eq!(count("C"), fuel.carbon_dioxide, "C in {}", fuel.species);
            assert_eq!(count("H"), 2.0 * fuel.water, "H in {}", fuel.species);
            assert_eq!(
                count("O") + 2.0 * fuel.oxygen,
                2.0 * fuel.carbon_dioxide + fuel.water,
                "O in {}",
                fuel.species
            );
        }
        let heat = |k: &str| gas_fuel(k).unwrap().heat_j_per_mol();
        assert!((heat("H2") - 241_818.0).abs() < 1.0);
        assert!((heat("methane") - 802_335.0).abs() < 1.0);
        assert!((heat("CO") - 282_984.0).abs() < 1.0);
    }

    /// Zabetakis (1965): hydrogen in air burns from 4% to 75%.
    #[test]
    fn hydrogen_in_air_is_judged_against_its_flammability_limits() {
        let h2 = gas_fuel("H2").unwrap();
        let air = |x: f64| flammability(&[(h2, x)], 0.2095 * (1.0 - x), 1.0);
        assert!(matches!(air(0.03), Flammability::Lean { .. }));
        assert_eq!(air(0.05), Flammability::Flammable);
        assert_eq!(air(0.30), Flammability::Flammable);
        assert_eq!(air(0.74), Flammability::Flammable);
        assert!(matches!(air(0.77), Flammability::Rich { .. }));
        // Electrolysis gas, 2:1, is flammable; nitrogen dilution to 3%
        // hydrogen is not.
        assert_eq!(
            flammability(&[(h2, 2.0)], 1.0, 3.0),
            Flammability::Flammable
        );
        assert!(matches!(
            flammability(&[(h2, 0.03)], 0.015, 1.0),
            Flammability::Lean { .. }
        ));
        // No oxygen at all: too rich, whatever the fraction.
        assert!(matches!(
            flammability(&[(h2, 0.1)], 0.0, 1.0),
            Flammability::Rich { .. }
        ));
    }

    /// Le Chatelier: a methane/hydrogen fuel blend's lower limit lies
    /// between the two pure limits.
    /// Flash points of ethanol-water: 49 degrees C at 10 % by volume, 36 at
    /// 20 % and 26 at 40 % (Engineering ToolBox compilation; Liaw 2002 gives
    /// the same curve). Vodka does not light in a cold glass, and 60 % does.
    #[test]
    fn diluted_alcohol_lights_only_above_its_flash_point() {
        let glass = |percent: f64, celsius: f64| {
            let mut v = Vessel::new(crate::VesselId(0), "beaker");
            v.deposit(
                SpeciesId::new("water"),
                Moles((100.0 - percent) / 18.07),
                Phase::Liquid,
            );
            v.deposit(
                SpeciesId::new("ethanol"),
                Moles(percent / 58.4),
                Phase::Liquid,
            );
            v.temperature = Kelvin(celsius + 273.15);
            vapour_over_solution(&v, "ethanol").expect("ethanol over water")
        };
        // UNIFAC reads the dilute end about 8 K low (41 for 49 degrees C).
        for (percent, flash, within) in [(10.0, 49.0, 9.0), (20.0, 36.0, 5.0), (40.0, 26.0, 5.0)] {
            let VapourOverSolution::TooThin { gap_k: Some(gap) } = glass(percent, 15.0) else {
                panic!("{percent} % at 15 degrees C is under its flash point");
            };
            assert!(
                (15.0 + gap - flash).abs() < within,
                "{percent} %: {}",
                15.0 + gap
            );
        }
        assert_eq!(glass(60.0, 25.0), VapourOverSolution::Catches);
        assert_eq!(
            glass(0.5, 25.0),
            VapourOverSolution::TooThin { gap_k: None }
        );
    }

    #[test]
    fn a_metal_that_cannot_keep_burning_is_named_only_when_it_is_alone() {
        let mut v = Vessel::new(crate::VesselId(0), "beaker");
        v.deposit(SpeciesId::new("Cu"), Moles(0.02), Phase::Solid);
        assert_eq!(only_tarnishes(&v), Some(SpeciesId::new("Cu")));
        // Copper with sulfur does react when lit.
        v.deposit(SpeciesId::new("S"), Moles(0.02), Phase::Solid);
        assert_eq!(only_tarnishes(&v), None);
    }

    #[test]
    fn a_fuel_blend_uses_le_chateliers_rule() {
        let h2 = gas_fuel("H2").unwrap();
        let ch4 = gas_fuel("methane").unwrap();
        // 50/50 blend: L = 1/(0.5/0.04 + 0.5/0.05) = 4.44%.
        match flammability(&[(h2, 0.021), (ch4, 0.021)], 0.2, 1.0) {
            Flammability::Lean { limit, .. } => assert!((limit - 0.04444).abs() < 1e-4),
            other => panic!("4.2% of a 50/50 blend is lean, got {other:?}"),
        }
        assert_eq!(
            flammability(&[(h2, 0.025), (ch4, 0.025)], 0.2, 1.0),
            Flammability::Flammable
        );
    }
}
