//! Apparatus models — powered heat sources, condensers, separating funnels,
//! and recrystallization vessels (APP-001 through APP-005).
//!
//! Each apparatus is a state machine that operates on one or more vessels
//! with explicit energy and mass accounting.

use crate::species::{Phase, SpeciesId};
use crate::units::{Joules, Kelvin, Moles, Seconds, Watts};
use crate::vessel::Vessel;
use serde::{Deserialize, Serialize};

/// A heat source with explicit power, heat loss, and a temperature
/// ceiling (APP-001).
///
/// The ceiling is the physics this bench was missing. Energy crosses into
/// a vessel only while the vessel is colder than the thing heating it, so
/// nothing on a burner ends up hotter than the burner's own flame. Without
/// that bound, `heat v1 40kJ` on ten grams of chalk was arithmetic and
/// nothing else — 40 kJ divided by 8.2 J/K put the crucible at 4913 °C,
/// three times the hottest laboratory flame and hot enough that the Gibbs
/// minimiser, correctly, then reported carbon monoxide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatSource {
    /// What the source is called, for the log.
    pub name: String,
    /// Power input in watts (J/s).
    pub power: Watts,
    /// Heat loss coefficient to surroundings, W/K. Loss = h·(T - T_ambient).
    #[serde(default)]
    pub heat_loss_w_per_k: f64,
    /// Ambient temperature for heat loss calculation.
    #[serde(default = "ambient_default")]
    pub ambient: Kelvin,
    /// The hottest this source can drive a vessel, K. Beyond it the source
    /// is no longer the warmer body and nothing more flows.
    pub ceiling: Kelvin,
    /// Where the ceiling and the power come from.
    pub provenance: String,
}

fn ambient_default() -> Kelvin {
    Kelvin::STANDARD
}

/// Hottest point of a Bunsen flame with the air collar open, K (1500 °C).
///
/// Source: A. Agliolo Gallitto, V. Pace, R. Zingales (Dept. of Physics and
/// Chemistry, University of Palermo), "Multidisciplinary learning at the
/// University scientific museums: the Bunsen burner", arXiv:1712.08737,
/// Fig. 3 caption: "the hottest zone of the flame can reach a temperature
/// of about 1500°C". Corroborated by L. Nichols, "1.4D: Bunsen Burners",
/// Organic Chemistry Lab Techniques, Chemistry LibreTexts: "they can reach
/// temperatures of approximately 1500° C", with "the tip of the blue cone"
/// named as the hottest part.
///
/// Published figures do disagree: Arizona State University EHS's burner
/// safety sheet gives 1200 °C for the same point. 1500 °C is taken as the
/// ceiling because a ceiling should be the best the equipment can do, and
/// it stays well under the hard physical bound — the adiabatic flame
/// temperature of stoichiometric methane in air is 2224 K = 1951 °C
/// (Marzouk, Eng. Technol. Appl. Sci. Res. 13(4) 2023, 11437–11444,
/// doi:10.48084/etasr.6132) — as a real burner must, running lean and
/// losing heat to the room and the tripod.
pub const BUNSEN_CEILING_K: f64 = 1773.15;

/// Maximum temperature in a paraffin candle flame, K (1400 °C).
///
/// Source: A. Hamins, M. Bundy (NIST) and S. E. Dillon, "Characterization
/// of Candle Flames", Journal of Fire Protection Engineering 15 (2005)
/// 265–285, Table 1 "Properties of paraffin candle wax from the
/// literature", row "Maximum flame temperature 1400 °C", citing Gaydon &
/// Wolfhard, "Flames: Their Structure, Radiation and Temperature", 4th ed.
/// 1979. The same figure is used as the candle flame temperature by
/// Sunderland et al., Proc. Combust. Inst. 33 (2011) 2489–2496.
///
/// The often-quoted ~1000 °C for the luminous yellow zone — where anything
/// a learner holds in a candle actually sits — is deliberately NOT used:
/// no primary source for it could be opened, and a number without one is
/// not provenance. The maximum is therefore generous to the candle, and
/// the gap is a known overestimate rather than a hidden one.
pub const CANDLE_CEILING_K: f64 = 1673.15;

/// Maximum surface set point of a laboratory hot plate, K (550 °C).
///
/// Source: published specifications for general-purpose digital laboratory
/// hotplates and hotplate stirrers, whose top set point runs from 380 °C
/// (500 W, ceramic-coated top) to 550 °C (1000 W, glass-ceramic top), with
/// over-temperature cut-outs at 420 °C and 580 °C respectively. Quoted as a
/// class figure rather than any one product's: 550 °C is the top of the
/// range a school or teaching laboratory would own.
pub const HOT_PLATE_CEILING_K: f64 = 823.15;

impl HeatSource {
    /// A bare power source with no named flame. The ceiling is the
    /// laboratory burner's, because that is what the bench reaches for
    /// when a script says `heat` and names nothing.
    pub fn new(power: Watts) -> Self {
        Self {
            name: "unnamed heat source".to_string(),
            power,
            heat_loss_w_per_k: 0.0,
            ambient: Kelvin::STANDARD,
            ceiling: Kelvin(BUNSEN_CEILING_K),
            provenance: "ceiling: laboratory Bunsen burner, air collar open".to_string(),
        }
    }

    /// The bench default: a laboratory burner with the collar open.
    ///
    /// `heat v1 40kJ` names no apparatus, and a script that names none is
    /// standing at a school bench, where the thing under the tripod is a
    /// Bunsen burner. Making the default explicit is the point: the old
    /// implicit answer was "a source of unbounded temperature", which is
    /// not equipment anyone owns.
    pub fn bunsen_burner() -> Self {
        Self {
            name: "Bunsen burner".to_string(),
            // A standard laboratory burner on mains natural gas.
            power: Watts(1500.0),
            heat_loss_w_per_k: 0.0,
            ambient: Kelvin::STANDARD,
            ceiling: Kelvin(BUNSEN_CEILING_K),
            provenance: "Agliolo Gallitto, Pace & Zingales, arXiv:1712.08737 — the hottest zone of a Bunsen flame reaches about 1500 °C"
                .to_string(),
        }
    }

    /// A paraffin candle.
    pub fn candle() -> Self {
        Self {
            name: "candle".to_string(),
            power: Watts(80.0),
            heat_loss_w_per_k: 0.0,
            ambient: Kelvin::STANDARD,
            ceiling: Kelvin(CANDLE_CEILING_K),
            provenance: "Hamins, Bundy & Dillon, J. Fire Prot. Eng. 15 (2005) 265–285, Table 1 — maximum paraffin candle flame temperature 1400 °C"
                .to_string(),
        }
    }

    /// A laboratory stirring hot plate.
    pub fn hot_plate() -> Self {
        Self {
            name: "hot plate".to_string(),
            power: Watts(600.0),
            heat_loss_w_per_k: 0.0,
            ambient: Kelvin::STANDARD,
            ceiling: Kelvin(HOT_PLATE_CEILING_K),
            provenance: "published laboratory hotplate specifications — top set point 380–550 °C for general-purpose digital models"
                .to_string(),
        }
    }

    /// Look a source up by the word a script or a client uses for it.
    pub fn by_name(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "burner" | "bunsen" | "bunsenburner" | "bunsen-burner" | "brenner"
            | "bunsenbrenner" => Some(Self::bunsen_burner()),
            "candle" | "kerze" => Some(Self::candle()),
            "hotplate" | "hot-plate" | "plate" | "heizplatte" | "kochplatte" => {
                Some(Self::hot_plate())
            }
            _ => None,
        }
    }

    pub fn with_loss(mut self, h: f64, ambient: Kelvin) -> Self {
        self.heat_loss_w_per_k = h;
        self.ambient = ambient;
        self
    }

    /// Net power into the vessel at the given temperature.
    ///
    /// Zero once the vessel has reached the source: heat does not flow
    /// from the colder body to the warmer one, so a burner stops
    /// delivering when the crucible is as hot as its flame.
    pub fn net_power(&self, vessel_temp: Kelvin) -> f64 {
        if vessel_temp.0 >= self.ceiling.0 {
            return 0.0;
        }
        self.power.0 - self.heat_loss_w_per_k * (vessel_temp.0 - self.ambient.0)
    }

    /// How much energy this source can still put into `vessel` before the
    /// vessel is as hot as the source, J. Zero when it has already reached
    /// the ceiling.
    ///
    /// This replaced a `headroom_j(now, cp)` that took one heat capacity and
    /// multiplied it by the whole span. Over the distance between a bench
    /// and a burner flame `Cp` is not one number, and that form charged a
    /// crucible its room-temperature price all the way to 1500 °C.
    pub fn headroom_for(&self, vessel: &Vessel) -> f64 {
        if vessel.heat_capacity() <= 0.0 {
            return 0.0;
        }
        vessel
            .energy_between(vessel.temperature.0, self.ceiling.0)
            .max(0.0)
    }

    /// Apply the heat source to a vessel for a duration.
    /// Returns (energy_in, energy_lost, final_temperature).
    pub fn apply(&self, vessel: &mut Vessel, duration: Seconds) -> (Joules, Joules, Kelvin) {
        let cp = vessel.heat_capacity();
        if cp <= 0.0 || duration.0 <= 0.0 {
            return (Joules(0.0), Joules(0.0), vessel.temperature);
        }

        let from = vessel.temperature;
        // Simple Euler integration for T(t) = T_0 + (P_net / Cp) * dt
        // For better accuracy with heat loss, use the analytical solution:
        // T(t) = T_ambient + (T_0 - T_ambient + P/h) * exp(-h*t/Cp) - P/h
        // when h > 0.
        let h = self.heat_loss_w_per_k;
        let p = self.power.0;
        let dt = duration.0;

        let final_temp = if h > 1e-15 {
            // Analytical solution for dT/dt = (P - h*(T - T_amb)) / Cp
            let t_amb = self.ambient.0;
            // The (p / h) terms below are the approach to the equilibrium
            // temperature t_amb + p/h.
            t_amb + (from.0 - t_amb) * (-h * dt / cp).exp() + (p / h) * (1.0 - (-h * dt / cp).exp())
        } else {
            // No heat loss: linear temperature rise
            from.0 + p * dt / cp
        };

        // Absolute zero below, the source's own temperature above: a
        // vessel cannot be driven past the thing heating it however long
        // the burner is left under it.
        let final_temp = final_temp.clamp(0.0, self.ceiling.0.max(from.0));
        let energy_in = Joules(p * dt);
        // What the vessel kept is the area under its own heat capacity over
        // the rise, not the rectangle: a crucible warmed 1200 K holds
        // noticeably more than its bench-temperature capacity times the
        // span, and the difference used to be booked as loss.
        let energy_lost = Joules(energy_in.0 - vessel.energy_between(from.0, final_temp));

        vessel.temperature = Kelvin(final_temp);
        vessel.refresh_pressure();

        (energy_in, energy_lost, Kelvin(final_temp))
    }
}

impl Default for HeatSource {
    fn default() -> Self {
        Self::bunsen_burner()
    }
}

/// A simple condenser that collects vapour from a boiling vessel (APP-002).
///
/// Takes vapour composition from a bubble-point calculation and deposits
/// the condensed liquid into a receiver vessel.
#[derive(Debug, Clone)]
pub struct Condenser {
    /// Fraction of vapour that is successfully condensed (0..=1).
    pub efficiency: f64,
}

impl Default for Condenser {
    fn default() -> Self {
        Self { efficiency: 1.0 }
    }
}

impl Condenser {
    /// Distill: remove vapour from the source vessel according to the
    /// given vapour composition, condense it, and deposit into the receiver.
    ///
    /// `vapour_moles` is the total moles of vapour to remove.
    /// `y` is the vapour composition (mole fractions, must sum to ~1).
    /// `species` maps each component index to its SpeciesId.
    ///
    /// Returns the total moles transferred.
    pub fn distill(
        &self,
        source: &mut Vessel,
        receiver: &mut Vessel,
        vapour_moles: f64,
        y: &[f64],
        species: &[SpeciesId],
    ) -> Moles {
        let mut total = 0.0;
        for (i, sid) in species.iter().enumerate() {
            let n = vapour_moles * y[i] * self.efficiency;
            if n > 1e-15 {
                source.withdraw(sid, Moles(n));
                receiver.deposit(sid.clone(), Moles(n), Phase::Liquid);
                total += n;
            }
        }
        Moles(total)
    }
}

/// A single ideal stage for distillation (APP-003).
///
/// An ideal stage achieves thermodynamic equilibrium between liquid and vapour.
/// Multiple stages in series with reflux model a distillation column.
#[derive(Debug, Clone)]
pub struct IdealStage {
    /// Liquid holdup in moles (how much liquid sits on this tray).
    pub holdup: f64,
}

/// Result of a separatory-funnel extraction (APP-004).
#[derive(Debug, Clone)]
pub struct ExtractionResult {
    /// Moles of solute in the aqueous phase after extraction.
    pub aqueous_moles: f64,
    /// Moles of solute in the organic phase after extraction.
    pub organic_moles: f64,
    /// Extraction efficiency (fraction removed from aqueous).
    pub efficiency: f64,
}

/// One experimentally reviewed distribution coefficient for a named
/// solute/solvent pair. `K` is always concentration in `organic_solvent`
/// divided by concentration in `aqueous_solvent`; carrying that direction
/// beside the number prevents the reciprocal from silently entering a
/// calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartitionCoefficient {
    pub solute: &'static str,
    pub organic_solvent: &'static str,
    pub aqueous_solvent: &'static str,
    pub k_organic_over_aqueous: f64,
    /// Heat of the passage into the organic liquid, J/mol, that moves `K` with
    /// temperature (van't Hoff).
    pub heat_j_per_mol: f64,
    /// Carboxylic acids and phenols join in pairs in an organic liquid, which
    /// adds this times the square of the concentration in the water, L/mol.
    pub pairs_l_per_mol: f64,
    pub pairs_heat_j_per_mol: f64,
    /// The molecule's name in the aqueous engine, where the bench books it
    /// under one key with its ions. Only the molecule crosses, never an ion.
    pub undissociated: Option<&'static str>,
    pub reference_temperature_k: f64,
    pub temperature_tolerance_k: f64,
    pub source: &'static str,
}

impl PartitionCoefficient {
    fn moved(&self, constant: f64, heat: f64, kelvin: f64) -> f64 {
        constant * crate::iodine_chemistry::vant_hoff(heat, self.reference_temperature_k, kelvin)
    }

    pub fn k_at(&self, kelvin: f64) -> f64 {
        self.moved(self.k_organic_over_aqueous, self.heat_j_per_mol, kelvin)
    }

    pub fn pairs_at(&self, kelvin: f64) -> f64 {
        self.moved(self.pairs_l_per_mol, self.pairs_heat_j_per_mol, kelvin)
    }
}

/// Reviewed teaching-scale liquid/liquid data that cannot honestly be made
/// from the organic-group model. Facts and identifiers only; no third-party
/// implementation or source text is vendored.
pub const PARTITION_COEFFICIENTS: &[PartitionCoefficient] = &[PartitionCoefficient {
    solute: "I2",
    organic_solvent: "hexane",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 26.0,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 298.15,
    // One constant for 10 to 40 C, because the two heats of solution nearly
    // cancel. In hexane: 25 kJ/mol, the 15 kJ/mol of melting plus the
    // 10.0 kJ/mol of mixing that x = 0.00456 against the ideal 0.258 states
    // (regular solution, Hildebrand & Scott). In water: 23 kJ/mol, the slope of
    // the measured solubilities from 18 to 35 C (Seidell 1919, in
    // `data/solutions/solubility-v1.toml`). The 2 kJ/mol between them move
    // K by 4 % over 15 K.
    temperature_tolerance_k: 15.0,
    source: "K = 26.0 (molar, [I2]hexane/[I2]water, 25 °C), DERIVED as the ratio of saturation concentrations, which equals the partition coefficient up to the negligible mutual solubility of hexane and water: I2 mole fraction 0.00456 in n-hexane (molar volume 131.6 cm3/mol) -> 0.0347 M, Hildebrand & Scott, The Solubility of Nonelectrolytes, 3rd ed. (1950), p. 274, Table 1 'Iodine Solutions, 25°C' (as read from archive.org solubilityofnone0000joel); aqueous solubility 0.3393 g/L (1.334e-3 M) at 25 °C: Hartley & Campbell, J. Chem. Soc. Trans. 93 (1908) 741-745, doi:10.1039/CT9089300741. The same ratio for CCl4 gives 88.5 against Jakowkin's measured 89.6 (Z. physik. Chem. 18 (1895) 585, as tabulated by Hildebrand & Scott p. 208), which checks the method; the earlier K = 85 cited an exam question and was the CCl4 value. Neither source gives a temperature model",
}, PartitionCoefficient {
    solute: "I2",
    organic_solvent: "chloroform",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 130.0,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K = 130 (molar, 25 °C), the mean of four pairs from 0.034 to 0.34 mol/L in the chloroform, 126 to 135: Herz & Kurzer (1910), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 333, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "caffeine",
    organic_solvent: "chloroform",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 21.1,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 293.15,
    temperature_tolerance_k: 10.0,
    source: "K = 21.1 (equal volumes, room temperature), the mean of three ratios of 0.0456 to 0.0492 in the water: Marden (1914), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 187, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "CH3COOH",
    organic_solvent: "diethyl_ether",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 0.55,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 291.15,
    temperature_tolerance_k: 10.0,
    source: "K = 0.55 (g per 100 mL, 18 °C, 0.37 g in the water; 0.57 at 13 °C, 0.51 at 27 °C, and 0.62 at twice the strength): de Kolossovsky (1911), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 13, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "benzoic_acid",
    organic_solvent: "benzene",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 1.76,
    heat_j_per_mol: 10900.0,
    pairs_l_per_mol: 1230.0,
    pairs_heat_j_per_mol: -18200.0,
    undissociated: Some("H(Benzoate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 15.0,
    source: "K and the pairs from 12 readings at 10 and 40 °C, met within 2 %: Hendrixon (1897), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 137, https://archive.org/details/2ndsolubilitieso00seiduoft. Nernst's at 20 °C lie within 6 %",
}, PartitionCoefficient {
    solute: "benzoic_acid",
    organic_solvent: "chloroform",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 2.13,
    heat_j_per_mol: 4600.0,
    pairs_l_per_mol: 1530.0,
    pairs_heat_j_per_mol: -22900.0,
    undissociated: Some("H(Benzoate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 15.0,
    source: "K and the pairs from 8 readings at 10 and 40 °C, met within 2 %: Hendrixon (1897), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 137, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "salicylic_acid",
    organic_solvent: "benzene",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 2.89,
    heat_j_per_mol: 2800.0,
    pairs_l_per_mol: 238.0,
    pairs_heat_j_per_mol: -18800.0,
    undissociated: Some("H2(Salicylate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 15.0,
    source: "K and the pairs from 9 readings at 10 and 40 °C, met within 2 %: Hendrixon (1897), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 592, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "salicylic_acid",
    organic_solvent: "chloroform",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 2.26,
    heat_j_per_mol: 1600.0,
    pairs_l_per_mol: 446.0,
    pairs_heat_j_per_mol: -26300.0,
    undissociated: Some("H2(Salicylate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 15.0,
    source: "K and the pairs from 10 readings at 10 and 40 °C, met within 2 %: Hendrixon (1897), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 592, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "phenol",
    organic_solvent: "benzene",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 2.18,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.82,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H(Phenolate)"),
    reference_temperature_k: 293.15,
    temperature_tolerance_k: 10.0,
    source: "K and the pairs from 5 readings up to 0.1 mol/L in the water at 20 °C, met within 1 %: Philip and Bramley (1915), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 482, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "phenol",
    organic_solvent: "toluene",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 1.47,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 3.3,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H(Phenolate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K and the pairs from 6 readings up to 0.53 mol/L in the water at 25 °C, met within 7 %: Herz and Fischer (1905), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 483, https://archive.org/details/2ndsolubilitieso00seiduoft. Stronger solutions pass far more into the toluene than this",
}, PartitionCoefficient {
    solute: "phenol",
    organic_solvent: "chloroform",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 1.4,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 23.8,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H(Phenolate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K and the pairs from 5 readings up to 0.44 mol/L in the water at 25 °C, met within 13 %: Herz and Rathmann (1913), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 483, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "vanillin",
    organic_solvent: "diethyl_ether",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 7.9,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H(Vanillinate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K = 7.9, the mean of three ratios of concentrations at 25 °C, 7.7 to 8.2: Marden (1914), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 744, https://archive.org/details/2ndsolubilitieso00seiduoft. Marden's own coefficients, printed beside them, make 9.3",
}, PartitionCoefficient {
    solute: "naphthol",
    organic_solvent: "chloroform",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 58.0,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H(Naphtholate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K = 58 at 25 °C: Marden (1914), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 447, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "phthalic_acid",
    organic_solvent: "diethyl_ether",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 1.55,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H2(Phthalate)"),
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K = 1.55 for the acid that is not ionised, the mean of four between 1.50 and 1.57 at 25 °C: Chandler (1908), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 491, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "acetanilide",
    organic_solvent: "benzene",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 1.65,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K = 1.65 at 25 °C: Farmer and Warth (1904), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 4, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "acetanilide",
    organic_solvent: "chloroform",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 7.75,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K = 7.75 at 25 °C: Marden (1914), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 4, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "acetanilide",
    organic_solvent: "diethyl_ether",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 2.98,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K = 2.98 at 25 °C: Marden (1914), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 4, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "CH3COOH",
    organic_solvent: "benzene",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 0.014,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0174,
    pairs_heat_j_per_mol: 0.0,
    undissociated: None,
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "K and the pairs from 5 readings from 0.8 to 6.7 mol/L in the water at 25 °C, met within 10 %: Herz and Fischer (1905), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 6, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "formic_acid",
    organic_solvent: "benzene",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 0.0242,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H(Formate)"),
    reference_temperature_k: 293.15,
    temperature_tolerance_k: 10.0,
    source: "K = 0.0242 at room temperature: King and Narracott (1909), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 304, https://archive.org/details/2ndsolubilitieso00seiduoft",
}, PartitionCoefficient {
    solute: "propanoic_acid",
    organic_solvent: "diethyl_ether",
    aqueous_solvent: "water",
    k_organic_over_aqueous: 1.97,
    heat_j_per_mol: 0.0,
    pairs_l_per_mol: 0.0,
    pairs_heat_j_per_mol: 0.0,
    undissociated: Some("H(Propionate)"),
    reference_temperature_k: 291.15,
    temperature_tolerance_k: 10.0,
    source: "K = 1.97 (1.170 g in 100 cc of water, 2.305 in the ether) at 18 °C: de Kolossovsky (1911), in A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (1919), p. 570, https://archive.org/details/2ndsolubilitieso00seiduoft",
}];

/// A partitioning solute that also forms a 1:1 complex `S + L ⇌ SL` that
/// exists ONLY in the aqueous phase (a charged complex such as I3⁻ does not
/// enter a hydrocarbon or chlorocarbon layer). A distribution coefficient
/// is the ratio of the FREE neutral solute in the two phases, so applying
/// it to the analytical aqueous total (free + complexed) overstates the
/// extracted amount whenever the ligand is present. Every row here makes
/// [`extract_free_solute`] distribute only the free solute and
/// re-equilibrate the complex after each stage.
#[derive(Debug, Clone, Copy)]
pub struct AqueousOnlyComplex {
    /// Registry key of the partitioning solute (its analytical pool).
    pub solute: &'static str,
    /// The ligand, for display.
    pub ligand: &'static str,
    /// The aqueous-only complex, for display.
    pub complex: &'static str,
    /// Association constant, L/mol (ideal activities = molarities).
    pub association_k_l_per_mol: f64,
    /// Heat of the association, J/mol, that moves the constant with
    /// temperature (van't Hoff).
    pub association_heat_j_per_mol: f64,
    pub reference_temperature_k: f64,
    pub temperature_tolerance_k: f64,
    /// Moles of dissolved ligand (free + bound) in the vessel.
    pub ligand_moles: fn(&Vessel) -> f64,
    /// Moles of the solute, and as many of the ligand, that something else in
    /// the water holds (starch).
    pub held_moles: fn(&Vessel) -> f64,
    pub source: &'static str,
}

impl AqueousOnlyComplex {
    /// Whether the constant may be used at this temperature.
    pub fn covers(&self, temperature_k: f64) -> bool {
        temperature_k.is_finite()
            && (temperature_k - self.reference_temperature_k).abs() <= self.temperature_tolerance_k
    }

    /// The association constant at a temperature, L/mol.
    pub fn association_k_at(&self, temperature_k: f64) -> f64 {
        self.association_k_l_per_mol
            * crate::iodine_chemistry::vant_hoff(
                self.association_heat_j_per_mol,
                self.reference_temperature_k,
                temperature_k,
            )
    }
}

/// Every reviewed aqueous-only complex of a partitioning solute.
pub const AQUEOUS_ONLY_COMPLEXES: &[AqueousOnlyComplex] = &[AqueousOnlyComplex {
    solute: "I2",
    ligand: "I-",
    complex: "I3-",
    // Palmer, Ramette & Mesmer, J. Solution Chem. 13 (1984) 673,
    // doi:10.1007/BF00650374: K = 698 at 25 °C (the same constant
    // `iodine_chemistry::TRIIODIDE_K` uses for capacity and optics).
    association_k_l_per_mol: crate::iodine_chemistry::TRIIODIDE_K,
    association_heat_j_per_mol: crate::iodine_chemistry::TRIIODIDE_HEAT_J_PER_MOL,
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 15.0,
    ligand_moles: crate::iodine_chemistry::dissolved_iodide,
    held_moles: crate::starch_iodine::complex_moles,
    source: "I2 + I- <=> I3-, K = 698 L/mol at 25 °C: Palmer, Ramette & Mesmer, J. Solution Chem. 13 (1984) 673, doi:10.1007/BF00650374; only free I2 partitions, I3- stays in water",
}];

pub fn aqueous_only_complex(solute: &SpeciesId) -> Option<&'static AqueousOnlyComplex> {
    AQUEOUS_ONLY_COMPLEXES
        .iter()
        .find(|row| row.solute == solute.0)
}

/// Free solute (mol) in one stage: analytical total `total` with dissolved
/// ligand `ligand` in `aqueous_l` facing `organic_l` of fresh solvent.
/// Solves total = a + k a B / (1 + k a) + r a (k = K/V_aq, r = K_D V_org /
/// V_aq) by bisection; the right side is strictly increasing in a.
fn free_solute_in_stage(total: f64, ligand: f64, k: f64, r: f64) -> f64 {
    let held = |a: f64| a + k * a * ligand / (1.0 + k * a) + r * a;
    let (mut lo, mut hi) = (0.0_f64, total);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if held(mid) < total {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo <= total * 1e-16 {
            break;
        }
    }
    0.5 * (lo + hi)
}

/// Staged extraction with fresh equal solvent portions where only the free
/// solute partitions and a 1:1 aqueous-only complex with `ligand_moles`
/// (conserved in the water) re-equilibrates after every stage. With no
/// ligand this is exactly [`extract_repeated`]. Mass balance is exact:
/// aqueous_moles + organic_moles = solute_moles.
pub fn extract_free_solute(
    solute_moles: f64,
    ligand_moles: f64,
    aqueous_volume_l: f64,
    organic_volume_per_stage_l: f64,
    partition_coefficient: f64,
    association_k_l_per_mol: f64,
    stages: usize,
) -> ExtractionResult {
    let ligand = if ligand_moles.is_finite() {
        ligand_moles.max(0.0)
    } else {
        0.0
    };
    if ligand <= 0.0 || !association_k_l_per_mol.is_finite() || association_k_l_per_mol <= 0.0 {
        return extract_repeated(
            solute_moles,
            aqueous_volume_l,
            organic_volume_per_stage_l,
            partition_coefficient,
            stages,
        );
    }
    let one = extract(
        solute_moles,
        aqueous_volume_l,
        organic_volume_per_stage_l,
        partition_coefficient,
    );
    if stages == 0 || one.efficiency == 0.0 {
        return ExtractionResult {
            aqueous_moles: solute_moles.max(0.0),
            organic_moles: 0.0,
            efficiency: 0.0,
        };
    }
    let k = association_k_l_per_mol / aqueous_volume_l;
    let r = partition_coefficient * organic_volume_per_stage_l / aqueous_volume_l;
    let mut remaining = solute_moles;
    let mut last_factor = f64::NAN;
    let mut done = 0usize;
    while done < stages {
        let free = free_solute_in_stage(remaining, ligand, k, r);
        let organic = (r * free).min(remaining);
        let factor = (remaining - organic) / remaining;
        remaining -= organic;
        done += 1;
        // Once the solute is dilute next to the ligand the per-stage
        // fraction is constant (1 / (1 + r / (1 + k B))); finish the
        // remaining stages in closed form instead of iterating millions.
        if (factor - last_factor).abs() <= 1e-13 * factor || remaining <= 0.0 {
            remaining *= factor.powf((stages - done) as f64);
            break;
        }
        last_factor = factor;
    }
    let organic_moles = solute_moles - remaining;
    ExtractionResult {
        aqueous_moles: remaining,
        organic_moles,
        efficiency: organic_moles / solute_moles,
    }
}

/// Liquids that are miscible with water in all proportions at room
/// temperature (CRC Handbook of Chemistry and Physics, aqueous solubility
/// "miscible"). A liquid-labelled portion of one of these in a single liquid
/// phase is dissolved, so extraction owns it as aqueous solute. Every other
/// liquid owner stays unadmitted unless [`PARTLY_MISCIBLE_LIQUIDS`] bounds
/// it as dissolved: a partly miscible liquid such as ethyl acetate above
/// that bound may be a separate layer.
///
/// Acetic acid, propan-1-ol, propan-2-ol and 2-methylpropan-2-ol are listed as miscible
/// in the same CRC aqueous-solubility column.
pub const WATER_MISCIBLE_LIQUIDS: &[&str] = &[
    "ethanol",
    "methanol",
    "propanone",
    "CH3COOH",
    "propan_1_ol",
    "isopropanol",
    "tert_butanol",
];

pub fn is_water_miscible_liquid(species: &SpeciesId) -> bool {
    WATER_MISCIBLE_LIQUIDS.contains(&species.0.as_str())
}

/// A liquid that is only partly miscible with water, with a reviewed lower
/// bound on how much of it one kilogram of water holds dissolved. A
/// liquid-labelled owner at or below that bound is one dissolved solute,
/// so extraction owns it; above the bound a separate liquid layer may
/// exist and the owner stays unadmitted (named, never silently moved).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartlyMiscibleLiquid {
    pub species: &'static str,
    /// Grams of the liquid that 100 g of water is known to dissolve: a
    /// deliberately conservative lower bound of the reported values over
    /// the admitted temperature window, so admission never overstates it.
    pub dissolved_g_per_100_g_water: f64,
    pub reference_temperature_k: f64,
    pub temperature_tolerance_k: f64,
    pub source: &'static str,
}

pub const PARTLY_MISCIBLE_LIQUIDS: &[PartlyMiscibleLiquid] = &[PartlyMiscibleLiquid {
    species: "ethyl_acetate",
    dissolved_g_per_100_g_water: 7.0,
    reference_temperature_k: 298.15,
    temperature_tolerance_k: 10.0,
    source: "ethyl acetate in water about 7.5-8.7 g/100 g between 20 and 30 degrees C: Stephenson & Stuart, J. Chem. Eng. Data 31 (1986) 56-70, doi:10.1021/je00043a019; 7.0 is the conservative admission bound, not a fitted solubility",
}];

/// Moles of a partly miscible liquid that `water_moles` of water holds
/// dissolved at `temperature_k`, or `None` when no reviewed bound applies.
pub fn partly_miscible_dissolved_limit_mol(
    species: &SpeciesId,
    water_moles: f64,
    temperature_k: f64,
) -> Option<f64> {
    let row = PARTLY_MISCIBLE_LIQUIDS
        .iter()
        .find(|row| row.species == species.0)?;
    if !temperature_k.is_finite()
        || (temperature_k - row.reference_temperature_k).abs() > row.temperature_tolerance_k
    {
        return None;
    }
    let molar_mass = crate::species::lookup(species)?.molar_mass;
    let water_molar_mass = crate::species::lookup(&SpeciesId::new("water"))?.molar_mass;
    let limit =
        row.dissolved_g_per_100_g_water / 100.0 * water_moles * water_molar_mass / molar_mass;
    (limit.is_finite() && limit > 0.0).then_some(limit)
}

pub fn partition_coefficient(
    solute: &SpeciesId,
    organic_solvent: &SpeciesId,
    aqueous_solvent: &SpeciesId,
    temperature_k: f64,
) -> Option<&'static PartitionCoefficient> {
    partition_coefficient_row(solute, organic_solvent, aqueous_solvent).filter(|row| {
        temperature_k.is_finite()
            && (temperature_k - row.reference_temperature_k).abs() <= row.temperature_tolerance_k
    })
}

pub fn partition_coefficient_row(
    solute: &SpeciesId,
    organic_solvent: &SpeciesId,
    aqueous_solvent: &SpeciesId,
) -> Option<&'static PartitionCoefficient> {
    PARTITION_COEFFICIENTS.iter().find(|row| {
        row.solute == solute.0
            && row.organic_solvent == organic_solvent.0
            && row.aqueous_solvent == aqueous_solvent.0
    })
}

/// Single-stage liquid-liquid extraction (APP-004).
///
/// Given a partition coefficient K = [solute]_organic / [solute]_aqueous,
/// compute how a solute distributes between two immiscible phases.
pub fn extract(
    solute_moles: f64,
    aqueous_volume_l: f64,
    organic_volume_l: f64,
    partition_coefficient: f64,
) -> ExtractionResult {
    if !solute_moles.is_finite()
        || !aqueous_volume_l.is_finite()
        || !organic_volume_l.is_finite()
        || !partition_coefficient.is_finite()
        || solute_moles <= 0.0
        || aqueous_volume_l <= 0.0
        || organic_volume_l <= 0.0
        || partition_coefficient <= 0.0
    {
        return ExtractionResult {
            aqueous_moles: solute_moles.max(0.0),
            organic_moles: 0.0,
            efficiency: 0.0,
        };
    }
    // At equilibrium: K = (n_org / V_org) / (n_aq / V_aq)
    // n_org + n_aq = n_total
    // n_org = K * V_org / V_aq * n_aq
    // n_total = n_aq * (1 + K * V_org / V_aq)
    let ratio = partition_coefficient * organic_volume_l / aqueous_volume_l;
    let n_aq = solute_moles / (1.0 + ratio);
    let n_org = solute_moles - n_aq;
    ExtractionResult {
        aqueous_moles: n_aq,
        organic_moles: n_org,
        efficiency: n_org / solute_moles,
    }
}

/// Repeated extraction: n stages with equal portions of organic solvent.
/// More efficient than a single extraction with the same total solvent.
pub fn extract_repeated(
    solute_moles: f64,
    aqueous_volume_l: f64,
    organic_volume_per_stage_l: f64,
    partition_coefficient: f64,
    stages: usize,
) -> ExtractionResult {
    if stages == 0 {
        return ExtractionResult {
            aqueous_moles: solute_moles.max(0.0),
            organic_moles: 0.0,
            efficiency: 0.0,
        };
    }
    let one = extract(
        solute_moles,
        aqueous_volume_l,
        organic_volume_per_stage_l,
        partition_coefficient,
    );
    if one.efficiency == 0.0 {
        return one;
    }
    // Every stage sees a fresh, equal solvent portion. The fraction left
    // after one stage is therefore raised to `stages`; this closed form is
    // mathematically identical to a loop but remains fast for thousands or
    // millions of requested stages and avoids accumulated subtraction error.
    let remaining_fraction = (one.aqueous_moles / solute_moles).powf(stages as f64);
    let remaining = solute_moles * remaining_fraction;
    let total_organic = solute_moles - remaining;
    ExtractionResult {
        aqueous_moles: remaining,
        organic_moles: total_organic,
        efficiency: total_organic / solute_moles,
    }
}

/// Repeated extraction when undissolved solute may replenish the aqueous
/// phase up to a reviewed saturation concentration.
///
/// Returns `None` when the requested solvent cannot dissolve the full solid
/// inventory across all stages. That three-phase remainder needs an explicit
/// solid-equilibrium result rather than the dissolved-only result type above.
pub fn extract_repeated_with_aqueous_solubility(
    solute_moles: f64,
    aqueous_volume_l: f64,
    organic_volume_per_stage_l: f64,
    partition_coefficient: f64,
    aqueous_solubility_mol_l: f64,
    stages: usize,
) -> Option<ExtractionResult> {
    if stages == 0 || !aqueous_solubility_mol_l.is_finite() || aqueous_solubility_mol_l <= 0.0 {
        return None;
    }
    let one = extract(
        solute_moles,
        aqueous_volume_l,
        organic_volume_per_stage_l,
        partition_coefficient,
    );
    if one.efficiency == 0.0 {
        return None;
    }
    let aqueous_at_saturation = aqueous_solubility_mol_l * aqueous_volume_l;
    let organic_at_saturation =
        partition_coefficient * aqueous_solubility_mol_l * organic_volume_per_stage_l;
    let total_capacity = aqueous_at_saturation + organic_at_saturation * stages as f64;
    if solute_moles > total_capacity * (1.0 + 1e-12) {
        return None;
    }

    let first_stage_capacity = aqueous_at_saturation + organic_at_saturation;
    let saturated_stages = if solute_moles <= first_stage_capacity {
        0
    } else {
        ((solute_moles - first_stage_capacity) / organic_at_saturation)
            .ceil()
            .min(stages as f64) as usize
    };
    let after_saturated = solute_moles - saturated_stages as f64 * organic_at_saturation;
    let unsaturated_stages = stages - saturated_stages;
    let fraction_left_per_stage = one.aqueous_moles / solute_moles;
    let remaining = after_saturated * fraction_left_per_stage.powf(unsaturated_stages as f64);
    let extracted = solute_moles - remaining;
    Some(ExtractionResult {
        aqueous_moles: remaining,
        organic_moles: extracted,
        efficiency: extracted / solute_moles,
    })
}

/// Recrystallization result (APP-005).
#[derive(Debug, Clone)]
pub struct RecrystallizationResult {
    /// Moles of product recovered as crystals.
    pub recovered_moles: f64,
    /// Moles remaining in the mother liquor.
    pub mother_liquor_moles: f64,
    /// Recovery fraction.
    pub recovery: f64,
    /// Cooling energy removed in joules.
    pub cooling_energy_j: f64,
}

/// Model recrystallization from a saturated solution (APP-005).
///
/// A hot saturated solution is cooled; the difference in solubility between
/// hot and cold determines how much crystallizes out.
pub fn recrystallize(
    dissolved_moles: f64,
    // Unused until the model checks that the hot solution was actually
    // unsaturated; kept in the signature because that check belongs here.
    _solubility_hot_mol_per_l: f64,
    solubility_cold_mol_per_l: f64,
    volume_l: f64,
    solution_cp_j_per_k: f64,
    delta_t_k: f64,
) -> RecrystallizationResult {
    let can_hold_cold = solubility_cold_mol_per_l * volume_l;
    let precipitated = (dissolved_moles - can_hold_cold).max(0.0);
    let cooling_energy = solution_cp_j_per_k * delta_t_k.abs();

    RecrystallizationResult {
        recovered_moles: precipitated,
        mother_liquor_moles: dissolved_moles - precipitated,
        recovery: if dissolved_moles > 0.0 {
            precipitated / dissolved_moles
        } else {
            0.0
        },
        cooling_energy_j: cooling_energy,
    }
}

// ── KIN-012: Batch and plug-flow apparatus models ─────────────────

/// First-order batch reactor conversion: X = 1 - exp(-k*t).
pub fn batch_conversion(rate_constant: f64, time_s: f64) -> f64 {
    1.0 - (-rate_constant * time_s).exp()
}

/// First-order PFR conversion: X = 1 - exp(-k*τ).
/// For first-order reactions, PFR and batch are equivalent.
pub fn pfr_conversion(rate_constant: f64, residence_time_s: f64) -> f64 {
    1.0 - (-rate_constant * residence_time_s).exp()
}

/// First-order CSTR (well-mixed) conversion: X = k*τ / (1 + k*τ).
pub fn cstr_conversion(rate_constant: f64, residence_time_s: f64) -> f64 {
    let kt = rate_constant * residence_time_s;
    kt / (1.0 + kt)
}

/// Result of a reactor design calculation.
#[derive(Debug, Clone)]
pub struct ReactorResult {
    /// Fractional conversion of the limiting reactant.
    pub conversion: f64,
    /// Exit concentration of the limiting reactant, mol/L.
    pub exit_concentration: f64,
    /// Space time (residence time), s.
    pub residence_time_s: f64,
}

/// Design a batch reactor for a first-order reaction.
pub fn batch_reactor(initial_concentration: f64, rate_constant: f64, time_s: f64) -> ReactorResult {
    let x = batch_conversion(rate_constant, time_s);
    ReactorResult {
        conversion: x,
        exit_concentration: initial_concentration * (1.0 - x),
        residence_time_s: time_s,
    }
}

/// Design a PFR for a first-order reaction.
pub fn pfr_reactor(
    initial_concentration: f64,
    rate_constant: f64,
    residence_time_s: f64,
) -> ReactorResult {
    let x = pfr_conversion(rate_constant, residence_time_s);
    ReactorResult {
        conversion: x,
        exit_concentration: initial_concentration * (1.0 - x),
        residence_time_s,
    }
}

/// Design a CSTR for a first-order reaction.
pub fn cstr_reactor(
    initial_concentration: f64,
    rate_constant: f64,
    residence_time_s: f64,
) -> ReactorResult {
    let x = cstr_conversion(rate_constant, residence_time_s);
    ReactorResult {
        conversion: x,
        exit_concentration: initial_concentration * (1.0 - x),
        residence_time_s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::VesselId;

    fn water_vessel(celsius: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.temperature = Kelvin::from_celsius(celsius);
        v.deposit(SpeciesId::new("water"), Moles(5.5), Phase::Liquid);
        v
    }

    // ── APP-001: powered heat source ──────────────────────────────

    #[test]
    fn heat_source_raises_temperature() {
        let mut v = water_vessel(25.0);
        let source = HeatSource::new(Watts(100.0));
        let (energy_in, _, final_t) = source.apply(&mut v, Seconds(10.0));
        assert!(final_t.0 > Kelvin::from_celsius(25.0).0);
        assert!((energy_in.0 - 1000.0).abs() < 1e-10); // 100W * 10s = 1000J
    }

    #[test]
    fn heat_source_with_loss_reaches_equilibrium() {
        let mut v = water_vessel(25.0);
        let source = HeatSource::new(Watts(100.0)).with_loss(10.0, Kelvin::from_celsius(25.0));
        // Equilibrium: P = h * (T_eq - T_amb) → T_eq = T_amb + P/h = 25 + 10 = 35°C
        source.apply(&mut v, Seconds(100000.0)); // very long time
        assert!(
            (v.temperature.to_celsius() - 35.0).abs() < 0.5,
            "should reach ~35°C, got {:.1}",
            v.temperature.to_celsius()
        );
    }

    #[test]
    fn heat_source_zero_duration_no_change() {
        let mut v = water_vessel(25.0);
        let source = HeatSource::new(Watts(1000.0));
        source.apply(&mut v, Seconds(0.0));
        assert!((v.temperature.to_celsius() - 25.0).abs() < 1e-10);
    }

    // ── APP-002: condenser ────────────────────────────────────────

    #[test]
    fn condenser_transfers_matter() {
        let mut source = water_vessel(100.0);
        let mut receiver = Vessel::new(VesselId(1), "receiver");
        receiver.temperature = Kelvin::from_celsius(25.0);

        let condenser = Condenser::default();
        let transferred = condenser.distill(
            &mut source,
            &mut receiver,
            0.5, // 0.5 mol of vapour
            &[1.0],
            &[SpeciesId::new("water")],
        );

        assert!((transferred.0 - 0.5).abs() < 1e-15);
        // Source lost 0.5 mol
        let source_water: f64 = source
            .contents
            .iter()
            .filter(|p| p.species.0 == "water")
            .map(|p| p.moles.0)
            .sum();
        assert!((source_water - 5.0).abs() < 1e-10);
        // Receiver gained 0.5 mol
        let receiver_water: f64 = receiver
            .contents
            .iter()
            .filter(|p| p.species.0 == "water")
            .map(|p| p.moles.0)
            .sum();
        assert!((receiver_water - 0.5).abs() < 1e-10);
    }

    // ── APP-004: extraction ───────────────────────────────────────

    #[test]
    fn single_extraction() {
        let result = extract(0.1, 0.1, 0.1, 10.0);
        // K=10, V_aq=V_org → n_org = 10/(1+10) * 0.1 ≈ 0.0909
        assert!(result.efficiency > 0.9);
        assert!((result.aqueous_moles + result.organic_moles - 0.1).abs() < 1e-12);
    }

    #[test]
    fn repeated_extraction_beats_single() {
        let total_organic = 0.3; // same total solvent
        let single = extract(0.1, 0.1, total_organic, 3.0);
        let repeated = extract_repeated(0.1, 0.1, total_organic / 3.0, 3.0, 3);
        assert!(
            repeated.efficiency > single.efficiency,
            "3 × {:.1} mL should beat 1 × {:.1} mL: {:.4} vs {:.4}",
            total_organic / 3.0 * 1000.0,
            total_organic * 1000.0,
            repeated.efficiency,
            single.efficiency
        );
    }

    #[test]
    fn extraction_conserves_mass() {
        let result = extract_repeated(0.1, 0.1, 0.05, 5.0, 4);
        assert!(
            (result.aqueous_moles + result.organic_moles - 0.1).abs() < 1e-12,
            "mass not conserved: {} + {} ≠ 0.1",
            result.aqueous_moles,
            result.organic_moles
        );
    }

    #[test]
    fn extraction_handles_zero_and_many_stages_without_nan_or_iteration() {
        let zero = extract(0.0, 0.1, 0.1, 5.0);
        assert_eq!(zero.efficiency, 0.0);
        assert!(zero.aqueous_moles.is_finite());

        let none = extract_repeated(0.1, 0.1, 0.05, 5.0, 0);
        assert_eq!(none.aqueous_moles, 0.1);
        assert_eq!(none.efficiency, 0.0);

        let many = extract_repeated(0.1, 0.1, 0.05, 5.0, 1_000_000);
        assert!(many.aqueous_moles >= 0.0);
        assert!((many.organic_moles - 0.1).abs() < 1e-12);
        assert_eq!(many.efficiency, 1.0);
    }

    #[test]
    fn crystalline_reservoir_replenishes_each_stage_with_a_bounded_capacity() {
        let result =
            extract_repeated_with_aqueous_solubility(0.005, 0.036, 0.016, 85.0, 0.001_336_832, 4)
                .expect("four portions can dissolve this loading");
        let dissolved_only = extract_repeated(0.005, 0.036, 0.016, 85.0, 4);
        assert!(result.efficiency < dissolved_only.efficiency);
        assert!((result.aqueous_moles + result.organic_moles - 0.005).abs() < 1e-12);
        assert!(extract_repeated_with_aqueous_solubility(
            0.01,
            0.036,
            0.016,
            85.0,
            0.001_336_832,
            4,
        )
        .is_none());
    }

    // ── APP-005: recrystallization ────────────────────────────────

    #[test]
    fn recrystallization_recovers_excess() {
        let result = recrystallize(
            0.1,   // 0.1 mol dissolved
            1.0,   // hot solubility: 1.0 mol/L
            0.2,   // cold solubility: 0.2 mol/L
            0.1,   // 100 mL of solution
            418.0, // water Cp ≈ 418 J/K for 100 mL
            50.0,  // cooled by 50 K
        );
        // Can hold 0.2 * 0.1 = 0.02 mol cold → precipitate 0.08 mol
        assert!((result.recovered_moles - 0.08).abs() < 1e-12);
        assert!((result.mother_liquor_moles - 0.02).abs() < 1e-12);
        assert!((result.recovery - 0.8).abs() < 1e-12);
        assert!(result.cooling_energy_j > 0.0);
    }

    #[test]
    fn recrystallization_nothing_if_undersaturated() {
        let result = recrystallize(
            0.01, // only 0.01 mol
            1.0,  // hot solubility
            0.5,  // cold solubility
            0.1,  // 100 mL → can hold 0.05 mol cold
            418.0, 50.0,
        );
        assert_eq!(result.recovered_moles, 0.0);
        assert_eq!(result.recovery, 0.0);
    }

    // ── KIN-012: batch and plug-flow reactor models ───────────────

    #[test]
    fn batch_reactor_conversion_increases_with_time() {
        // First-order: X = 1 - exp(-k*t)
        let x1 = batch_conversion(0.1, 1.0);
        let x2 = batch_conversion(0.1, 10.0);
        assert!(x2 > x1);
    }

    #[test]
    fn pfr_conversion_equals_batch_for_first_order() {
        // For first-order reactions, batch and PFR give the same conversion
        // at the same k*tau product.
        let k = 0.1;
        let tau = 10.0;
        let x_batch = batch_conversion(k, tau);
        let x_pfr = pfr_conversion(k, tau);
        assert!(
            (x_batch - x_pfr).abs() < 1e-10,
            "batch {:.6} vs PFR {:.6}",
            x_batch,
            x_pfr
        );
    }

    #[test]
    fn cstr_conversion_less_than_pfr() {
        // For the same residence time, CSTR gives less conversion than PFR
        let k = 0.5;
        let tau = 5.0;
        let x_pfr = pfr_conversion(k, tau);
        let x_cstr = cstr_conversion(k, tau);
        assert!(
            x_cstr < x_pfr,
            "CSTR {:.4} should be less than PFR {:.4}",
            x_cstr,
            x_pfr
        );
    }
}
