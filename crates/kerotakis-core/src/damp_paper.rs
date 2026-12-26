//! Damp test paper held in a gas: the pH of the water in the paper.
//!
//! A strip of damp litmus is a very small solution of its own. Whatever gas
//! reaches it dissolves, and the acids and bases among the gases set the pH of
//! that water; the dye then shows the pH as it does in a beaker
//! ([`crate::indicator`]). So there is one rule for every gas and no list of
//! gases that "turn litmus red".
//!
//! **What dissolves and how acidic it is** comes from one table. For each gas
//! [`GASES`] keeps the formation data of the gas, of the dissolved molecule and
//! of its ion, and the solubility and the acid constant follow from their
//! differences. A gas that is wholly ionised in water (hydrogen chloride) has
//! no dissolved molecule there: its solubility is the product of its ions.
//!
//! **How much arrives** is limited too. Over dilute hydrochloric acid stands so
//! little hydrogen chloride that equilibrium would take hours. The paper takes
//! up no more than diffuses to it through still air in [`HELD_S`] seconds.
//!
//! Activities are concentrations here, the paper is at 25 °C, and the alkali or
//! acid the dye itself needs is not counted.

use crate::constants::GAS_CONSTANT;
use crate::gas_boundary::ROOM_AIR_CO2;
use crate::species::{Phase, SpeciesId};
use crate::vessel::{Headspace, Vessel};

const ROOM_K: f64 = 298.15;

/// Formation (Gibbs energy, enthalpy) at 25 °C, kJ/mol.
type Formation = (f64, f64);

/// Wagman et al., The NBS Tables of Chemical Thermodynamic Properties, J. Phys.
/// Chem. Ref. Data 11 (1982) Suppl. 2: every row of [`GASES`] and these two.
const WATER: Formation = (-237.129, -285.830);
const HYDROXIDE: Formation = (-157.244, -229.994);

enum In {
    /// Stays a molecule first, then gives a proton away.
    Acid { molecule: Formation, ion: Formation },
    /// Goes into its ions altogether.
    StrongAcid { ion: Formation, anion: &'static str },
    /// Stays a molecule first, then takes a proton up.
    Base { molecule: Formation, ion: Formation },
    /// Two of nitrogen dioxide make a nitric and a nitrous acid with the water
    /// ([`crate::nitrogen_oxides`]).
    NitrogenDioxide,
    /// Becomes sulfuric acid, all of it.
    SulfurTrioxide,
}

struct TestGas {
    /// Its keys on this bench: as a gas, and as the dissolved molecule.
    keys: &'static [&'static str],
    name: &'static str,
    gas: Formation,
    /// Water that joins the molecule in the formula of its ion.
    waters: f64,
    water: In,
}

const GASES: &[TestGas] = &[
    TestGas {
        keys: &["NH3"],
        name: "NH₃",
        gas: (-16.45, -46.11),
        waters: 0.0,
        water: In::Base {
            molecule: (-26.50, -80.29),
            ion: (-79.31, -132.51),
        },
    },
    TestGas {
        keys: &["CO2"],
        name: "CO₂",
        gas: (-394.359, -393.509),
        waters: 1.0,
        water: In::Acid {
            molecule: (-385.98, -413.80),
            ion: (-586.77, -691.99),
        },
    },
    TestGas {
        keys: &["SO2"],
        name: "SO₂",
        gas: (-300.194, -296.830),
        waters: 1.0,
        water: In::Acid {
            molecule: (-300.676, -322.980),
            ion: (-527.73, -626.22),
        },
    },
    TestGas {
        keys: &["hydrogen_sulfide", "H2S(aq)"],
        name: "H₂S",
        gas: (-33.56, -20.63),
        waters: 0.0,
        water: In::Acid {
            molecule: (-27.83, -39.7),
            ion: (12.08, -17.6),
        },
    },
    TestGas {
        keys: &["CH3COOH"],
        name: "CH₃COOH",
        gas: (-374.0, -432.25),
        waters: 0.0,
        water: In::Acid {
            molecule: (-396.46, -485.76),
            ion: (-369.31, -486.01),
        },
    },
    TestGas {
        keys: &["HF"],
        name: "HF",
        gas: (-273.2, -271.1),
        waters: 0.0,
        water: In::Acid {
            molecule: (-296.82, -320.08),
            ion: (-278.79, -332.63),
        },
    },
    TestGas {
        keys: &["HCl"],
        name: "HCl",
        gas: (-95.299, -92.307),
        waters: 0.0,
        water: In::StrongAcid {
            ion: (-131.228, -167.159),
            anion: "Cl-",
        },
    },
    TestGas {
        keys: &["HBr"],
        name: "HBr",
        gas: (-53.45, -36.40),
        waters: 0.0,
        water: In::StrongAcid {
            ion: (-103.96, -121.55),
            anion: "Br-",
        },
    },
    TestGas {
        keys: &["HI"],
        name: "HI",
        gas: (1.70, 26.48),
        waters: 0.0,
        water: In::StrongAcid {
            ion: (-51.57, -55.19),
            anion: "I-",
        },
    },
    TestGas {
        keys: &["HNO3"],
        name: "HNO₃",
        gas: (-74.72, -135.06),
        waters: 0.0,
        water: In::StrongAcid {
            ion: crate::nitrogen_oxides::NBS_NO3_ION,
            anion: "NO3-",
        },
    },
    TestGas {
        keys: &["NO2"],
        name: "NO₂",
        gas: crate::nitrogen_oxides::NBS_NO2_G,
        waters: 0.0,
        water: In::NitrogenDioxide,
    },
    TestGas {
        keys: &["SO3"],
        name: "SO₃",
        gas: (-371.06, -395.72),
        waters: 1.0,
        water: In::SulfurTrioxide,
    },
];

/// HSO4- and SO4-2, from the same table.
const HYDROGEN_SULFATE: Formation = (-755.91, -887.34);
const SULFATE: Formation = (-744.53, -909.27);

/// Nitrogen dioxide reacts with itself in water, so its rate falls with the
/// square of its pressure. Above this (atm) arrival is what limits it; below,
/// the bench has no rate and does not judge the paper. ESTIMATE.
const NITROGEN_DIOXIDE_FROM_ATM: f64 = 1e-4;

const CHLORINE: &str = "Cl2";

/// Water in a square metre of damp paper, L. ESTIMATE: about the paper's own
/// weight, 0.1 kg/m2.
const PAPER_WATER_L_PER_M2: f64 = 0.1;
/// Still air the gas diffuses through to the paper, m. ESTIMATE.
const STILL_AIR_M: f64 = 5e-3;
/// ESTIMATE for all these gases in air, m2/s; ammonia is somewhat faster and
/// acetic acid somewhat slower.
const DIFFUSIVITY_M2_PER_S: f64 = 1.5e-5;
/// How long the paper is held there, s.
const HELD_S: f64 = 30.0;

/// `exp(-dG/RT)` at `t`, from the reaction's values at 25 °C.
fn constant(reaction: Formation, t: f64) -> f64 {
    let (g, h) = reaction;
    (-1e3 / GAS_CONSTANT * (g / ROOM_K + h * (1.0 / t - 1.0 / ROOM_K))).exp()
}

fn minus(a: Formation, b: Formation) -> Formation {
    (a.0 - b.0, a.1 - b.1)
}

impl TestGas {
    /// mol/L of the molecule per atm, or (mol/L)² of its ions per atm.
    fn solubility(&self, t: f64) -> f64 {
        let dissolved = match &self.water {
            In::Acid { molecule, .. } | In::Base { molecule, .. } => *molecule,
            In::StrongAcid { ion, .. } => *ion,
            // Nothing of them stays in water to come back out.
            In::NitrogenDioxide | In::SulfurTrioxide => return f64::INFINITY,
        };
        constant(minus(dissolved, self.gas), t)
    }

    /// The acid constant of the molecule, or of the ion a base becomes.
    fn acid_constant(&self) -> f64 {
        let hydrated = |molecule: &Formation| {
            (
                molecule.0 + self.waters * WATER.0,
                molecule.1 + self.waters * WATER.1,
            )
        };
        match &self.water {
            In::Acid { molecule, ion } => constant(minus(*ion, hydrated(molecule)), ROOM_K),
            In::Base { molecule, ion } => constant(minus(hydrated(molecule), *ion), ROOM_K),
            In::StrongAcid { .. } => f64::INFINITY,
            In::NitrogenDioxide => crate::nitrogen_oxides::nitrous_acid_ka(ROOM_K),
            In::SulfurTrioxide => constant(minus(SULFATE, HYDROGEN_SULFATE), ROOM_K),
        }
    }

    /// Charge (mol/L) this gas at `atm` brings into water with `h` mol/L of
    /// hydrogen ions.
    fn charge(&self, atm: f64, h: f64) -> f64 {
        let most = delivered(atm);
        let dissolved = self.solubility(ROOM_K) * atm;
        let ka = self.acid_constant();
        match self.water {
            In::Acid { .. } => -(dissolved * (1.0 + ka / h)).min(most) * ka / (h + ka),
            In::Base { .. } => (dissolved * (1.0 + h / ka)).min(most) * h / (h + ka),
            In::StrongAcid { .. } => -(dissolved / h).min(most),
            In::NitrogenDioxide => {
                // As much nitrite as nitrate, both held back by the acid.
                let balance = crate::nitrogen_oxides::constant(
                    crate::nitrogen_oxides::absorption_kj(),
                    ROOM_K,
                );
                let each = (atm * (balance * (h + ka)).sqrt() / h).min(most / 2.0);
                -each * (1.0 + ka / (h + ka))
            }
            In::SulfurTrioxide => -most * (1.0 + ka / (h + ka)),
        }
    }

    /// Its pressure (atm) over the vessel's own liquid. In a closed vessel that
    /// is no more than all of it would have as a gas.
    fn over_liquid(&self, vessel: &Vessel) -> f64 {
        let pressure = self.in_equilibrium(vessel);
        let Some(room) = vessel.headspace_volume().map(|v| v.0) else {
            return pressure;
        };
        let source: f64 = match &self.water {
            In::StrongAcid { anion, .. } => condensed(vessel, anion),
            _ => self.keys.iter().map(|key| condensed(vessel, key)).sum(),
        };
        pressure.min(source * crate::volatility::R_LITRE_ATM * vessel.temperature.0 / room)
    }

    fn in_equilibrium(&self, vessel: &Vessel) -> f64 {
        let volume = vessel.solvent_volume().0;
        let molecules: f64 = self.keys.iter().map(|key| condensed(vessel, key)).sum();
        if volume <= 0.0 {
            // No water: the liquid itself, if it is one.
            return if molecules > 0.0 {
                self.keys
                    .iter()
                    .find_map(|key| {
                        crate::dryness::pure_vapour_pressure_kpa(key, vessel.temperature.0)
                    })
                    .map_or(0.0, |kpa| kpa / crate::dryness::ATMOSPHERE_KPA)
            } else {
                0.0
            };
        }
        let solubility = self.solubility(vessel.temperature.0);
        match &self.water {
            In::StrongAcid { anion, .. } => {
                // Too strong for the solver to give a pH: the ions as they are.
                let hydrogen = vessel
                    .solution
                    .as_ref()
                    .map(|s| s.ph)
                    .filter(|ph| ph.is_finite())
                    .map_or_else(|| condensed(vessel, "H+") / volume, |ph| 10f64.powf(-ph));
                hydrogen * condensed(vessel, anion) / volume / solubility
            }
            _ => molecules / volume / solubility,
        }
    }
}

fn condensed(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key)
        .filter(|p| matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

/// The most that reaches the paper's water while it is held there, mol/L.
fn delivered(atm: f64) -> f64 {
    let mol_per_m3 = atm / (crate::volatility::R_LITRE_ATM * ROOM_K) * 1000.0;
    mol_per_m3 * DIFFUSIVITY_M2_PER_S / STILL_AIR_M * HELD_S / PAPER_WATER_L_PER_M2
}

/// pH of the paper's water among these gases.
fn film_ph(gases: &[(&TestGas, f64)]) -> f64 {
    let water = constant(minus(HYDROXIDE, WATER), ROOM_K);
    let (mut acid, mut alkaline) = (-2.0, 16.0);
    for _ in 0..60 {
        let ph = 0.5 * (acid + alkaline);
        let h = 10f64.powf(-ph);
        let charge: f64 =
            h - water / h + gases.iter().map(|(g, atm)| g.charge(*atm, h)).sum::<f64>();
        if charge > 0.0 {
            acid = ph;
        } else {
            alkaline = ph;
        }
    }
    0.5 * (acid + alkaline)
}

/// Pressure (atm) of `key` in the gas of the vessel, streaming from its mouth
/// or lying in it.
fn in_the_gas(vessel: &Vessel, key: &str) -> f64 {
    if matches!(vessel.headspace, Headspace::Open) {
        let layer = vessel
            .dense_gas
            .iter()
            .any(|layer| layer.species.0 == key && layer.moles.0 > 1e-7);
        return if layer {
            1.0
        } else {
            crate::gas_boundary::mouth_fraction(vessel, key).unwrap_or(0.0)
        };
    }
    let total = vessel.gas_moles().0;
    if total <= 0.0 {
        return 0.0;
    }
    let id = SpeciesId::new(key);
    let of: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species == id)
        .map(|p| p.moles.0)
        .sum();
    of / total * vessel.pressure.0 / crate::units::Pascal::ATMOSPHERIC.0
}

/// What a damp strip held in or over the vessel meets.
#[derive(Debug, Clone, PartialEq)]
pub struct Film {
    pub ph: f64,
    /// The gas that does most of it, and its pressure in atm. `None` when only
    /// the room's carbon dioxide is there.
    pub from: Option<(&'static str, f64)>,
    /// Chlorine enough to take the dye's colour away, atm.
    pub chlorine: Option<f64>,
    /// A gas this model cannot judge.
    pub unknown: Option<&'static str>,
}

/// Read the paper's water over this vessel.
pub fn film(vessel: &Vessel) -> Film {
    let gases: Vec<(&TestGas, f64)> = GASES
        .iter()
        .map(|gas| {
            let there = gas
                .keys
                .iter()
                .map(|key| in_the_gas(vessel, key))
                .fold(gas.over_liquid(vessel), f64::max);
            (gas, there)
        })
        .collect();
    let with_the_room: Vec<(&TestGas, f64)> = gases
        .iter()
        .map(|(gas, atm)| {
            (
                *gas,
                if gas.keys == ["CO2"] {
                    atm.max(ROOM_AIR_CO2)
                } else {
                    *atm
                },
            )
        })
        .filter(|(_, atm)| *atm > 0.0)
        .collect();
    let ph = film_ph(&with_the_room);
    let h = 10f64.powf(-ph);
    let alkaline = ph > 7.0;
    let from = gases
        .iter()
        .map(|(gas, atm)| (gas.name, *atm, gas.charge(*atm, h)))
        .filter(|(name, atm, _)| *atm > 0.0 && (*name != "CO₂" || *atm > ROOM_AIR_CO2))
        .filter(|(_, _, charge)| (*charge > 0.0) == alkaline && *charge != 0.0)
        .max_by(|a, b| a.2.abs().total_cmp(&b.2.abs()))
        .map(|(name, atm, _)| (name, atm));
    let chlorine = in_the_gas(vessel, CHLORINE)
        .max(crate::gas_boundary::vapour_over_solution_atm(vessel, CHLORINE).unwrap_or(0.0));
    Film {
        ph,
        from,
        // As much as the acid that would turn the paper bleaches it.
        chlorine: (delivered(chlorine) > 10f64.powf(-litmus().0)).then_some(chlorine),
        unknown: gases
            .iter()
            .find(|(gas, atm)| {
                matches!(gas.water, In::NitrogenDioxide)
                    && *atm < NITROGEN_DIOXIDE_FROM_ATM
                    && delivered(*atm) > 10f64.powf(-litmus().0)
            })
            .map(|(gas, _)| gas.name),
    }
}

/// Where litmus is red below and blue above.
pub fn litmus() -> (f64, f64) {
    crate::indicator::lookup("litmus")
        .expect("litmus is an indicator")
        .transition
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gas(name: &str) -> &'static TestGas {
        GASES.iter().find(|g| g.name == name).unwrap()
    }

    /// The table must give back what other sources measured.
    #[test]
    fn solubilities_and_acid_constants_are_the_measured_ones() {
        for (name, key) in [
            ("NH₃", "NH3"),
            ("CO₂", "CO2"),
            ("SO₂", "SO2"),
            ("H₂S", "H2S"),
        ] {
            let henry = crate::properties::henry_lookup(key).unwrap();
            for t in [283.15, 298.15, 323.15] {
                let measured = crate::properties::henry_at_t(henry, t).value;
                let ratio = gas(name).solubility(t) / measured;
                assert!((0.9..1.12).contains(&ratio), "{name} at {t}: {ratio}");
            }
        }
        // The vendored wateq4f.dat and minteq.v4.dat.
        for (name, pka) in [
            ("NH₃", 9.252),
            ("H₂S", 6.994),
            ("CO₂", 6.352),
            ("CH₃COOH", 4.757),
        ] {
            let found = -gas(name).acid_constant().log10();
            assert!((found - pka).abs() < 0.06, "{name}: {found}");
        }
    }

    #[test]
    fn air_alone_leaves_litmus_as_it_is() {
        let ph = film_ph(&[(gas("CO₂"), ROOM_AIR_CO2)]);
        // Rain in clean air.
        assert!((ph - 5.6).abs() < 0.1, "{ph}");
        assert!(ph > litmus().0 && ph < litmus().1);
    }

    #[test]
    fn more_gas_never_turns_the_paper_back() {
        for g in GASES {
            let base = matches!(g.water, In::Base { .. });
            let mut last = film_ph(&[]);
            for step in 0..90 {
                let ph = film_ph(&[(g, 10f64.powf(-9.0 + f64::from(step) / 10.0))]);
                assert!(
                    if base {
                        ph >= last - 1e-9
                    } else {
                        ph <= last + 1e-9
                    },
                    "{}",
                    g.name
                );
                last = ph;
            }
            assert!(
                if base {
                    last > litmus().1
                } else {
                    last < litmus().0
                },
                "{}: {last}",
                g.name
            );
        }
    }

    #[test]
    fn brown_gas_and_sulfur_trioxide_are_acids_on_wet_paper() {
        // Visibly brown: a hundredth of an atmosphere. All that arrives becomes
        // half nitric, half nitrous acid, and that is 0.18 mol/L of the strong one.
        let ph = film_ph(&[(gas("NO₂"), 0.01)]);
        assert!((ph - 0.73).abs() < 0.05, "{ph}");
        // Sulfuric acid gives one proton whole and the second in part.
        let arrives = delivered(1e-4);
        let h = 10f64.powf(-film_ph(&[(gas("SO₃"), 1e-4)]));
        assert!(h > arrives && h < 2.0 * arrives, "{h}");
        let second = -gas("SO₃").acid_constant().log10();
        assert!((second - 1.99).abs() < 0.03, "{second}");
    }

    #[test]
    fn a_closed_vessel_holds_no_more_gas_than_there_is() {
        use crate::units::{Liters, Moles};
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "flask");
        vessel.deposit(SpeciesId::new("NH3"), Moles(1e-6), Phase::Liquid);
        assert!(gas("NH₃").over_liquid(&vessel) > 0.5);
        vessel.headspace = Headspace::Sealed {
            volume: Liters(0.5),
        };
        // 1e-6 mol in half a litre at 25 °C.
        let atm = gas("NH₃").over_liquid(&vessel);
        assert!((atm - 4.9e-5).abs() < 1e-6, "{atm}");
    }

    #[test]
    fn a_trace_of_hydrogen_chloride_does_not_arrive_in_time() {
        // Equilibrium alone would make a millionth of an atmosphere strongly acid.
        let atm = 1e-7;
        assert!(gas("HCl").solubility(ROOM_K) * atm > 0.1);
        assert!(film_ph(&[(gas("HCl"), atm)]) > litmus().0);
    }
}
