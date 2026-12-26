//! EXP-31: the four classic gas tests — pop, glowing splint, limewater,
//! damp litmus — as observation verbs over a vessel's headspace.

use crate::ops::Event;
use crate::phrase::{Phrase, Slot};
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::{Headspace, Vessel, VesselId};

/// The four classical bench gas tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GasTest {
    Pop,
    GlowingSplint,
    Limewater,
    /// Red paper: shows alkaline gases.
    DampLitmus,
    /// Blue paper: shows acid gases, and chlorine by losing its colour.
    DampBlueLitmus,
}

impl GasTest {
    /// The registry key this test looks for in the headspace. The litmus papers
    /// look for no one gas ([`crate::damp_paper`]).
    pub fn target_species(self) -> Option<&'static str> {
        match self {
            GasTest::Pop => Some("H2"),
            GasTest::GlowingSplint => Some("O2"),
            GasTest::Limewater => Some("CO2"),
            GasTest::DampLitmus | GasTest::DampBlueLitmus => None,
        }
    }
}

impl std::fmt::Display for GasTest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GasTest::Pop => write!(f, "pop test"),
            GasTest::GlowingSplint => write!(f, "glowing splint"),
            GasTest::Limewater => write!(f, "limewater"),
            GasTest::DampLitmus => write!(f, "damp red litmus"),
            GasTest::DampBlueLitmus => write!(f, "damp blue litmus"),
        }
    }
}

// LEL of hydrogen in air is 4% by volume (NFPA 2, Hydrogen Technologies
// Code; also the CRC Handbook 97th ed.). NFPA 2 is the reference a safety
// case would actually cite, so it leads.
pub const H2_IGNITION_FLOOR: f64 = 0.04;

// A glowing splint relights in oxygen-enriched atmospheres. The
// threshold is well above normal air (~21%); ~25% O₂ by mole fraction
// is the accepted enrichment level at which a glowing splint relights
// (CLEAPSS / Nuffield practical chemistry).
pub const O2_RELIGHT_FLOOR: f64 = 0.25;

// CO₂ above trace turns limewater milky. Any non-negligible mole
// fraction suffices; 0.1% is well above instrument noise and below
// the atmospheric 0.04%.
pub const CO2_TRACE_FLOOR: f64 = 0.001;

// Alkaline gas from which damp red litmus is said to turn, atm. Same floor
// as CO₂, and like it a convention: the balance in the paper leaves out the
// alkali that the dye itself takes up, and no measured limit is at hand.
pub const ALKALINE_GAS_FLOOR: f64 = 0.001;

// Curated Ca(OH)₂ consumed per mole of CO₂ in the limewater test.
// The real reaction is CO₂ + Ca(OH)₂ → CaCO₃↓ + H₂O, 1:1
// stoichiometry. We consume a fixed small aliquot representing the
// limewater's capacity rather than modelling the solution.
const LIMEWATER_CA_OH_2_MOLES: f64 = 0.001;

fn gas_mole_fraction(vessel: &Vessel, species_key: &str) -> f64 {
    let total = vessel.gas_moles().0;
    if total <= 0.0 {
        return 0.0;
    }
    let id = SpeciesId::new(species_key);
    let species_moles: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species == id)
        .map(|p| p.moles.0)
        .sum();
    species_moles / total
}

fn gas_moles_of(vessel: &Vessel, species_key: &str) -> f64 {
    let id = SpeciesId::new(species_key);
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas && p.species == id)
        .map(|p| p.moles.0)
        .sum()
}

fn dense_gas_moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .dense_gas
        .iter()
        .filter(|layer| layer.species.0 == key)
        .map(|layer| layer.moles.0)
        .sum()
}

pub fn dispatch(vessel: &mut Vessel, vessel_id: VesselId, test: GasTest) -> Vec<Event> {
    let mut events = Vec::new();

    let Some(target) = test.target_species() else {
        if matches!(vessel.headspace, Headspace::Open) || vessel.owns_headspace_gas() {
            events.push(litmus_reading(vessel, vessel_id, test));
        } else {
            events.push(gas_not_kept(vessel_id, test));
        }
        return events;
    };

    if matches!(vessel.headspace, Headspace::Open) {
        if dense_gas_moles(vessel, "CO2") > 1e-7 {
            match test {
                GasTest::GlowingSplint => {
                    events.push(Event::GasTested {
                        vessel: vessel_id,
                        test,
                        positive: false,
                        notes: "a burning splint lowered into the dense carbon dioxide layer goes out — the gas does not support combustion and displaces the air".to_string(),
                    });
                    return events;
                }
                GasTest::Limewater => {
                    events.push(Event::GasTested {
                        vessel: vessel_id,
                        test,
                        positive: true,
                        notes: "limewater turns milky — the poured dense carbon dioxide layer is detected; CO2 + Ca(OH)2 -> CaCO3 + H2O".to_string(),
                    });
                    return events;
                }
                GasTest::Pop => {
                    events.push(Event::GasTested {
                        vessel: vessel_id,
                        test,
                        positive: false,
                        notes: "no pop — the dense layer is carbon dioxide, not hydrogen"
                            .to_string(),
                    });
                    return events;
                }
                GasTest::DampLitmus | GasTest::DampBlueLitmus => {}
            }
        }
        if let Some(event) = open_vessel_reading(vessel, vessel_id, test) {
            events.push(event);
            return events;
        }
        // Worded for any open vessel, gas or no gas: heating KMnO4 that
        // this bench does not decompose (sweep D, G-D1) was told its gas
        // "left as it formed" when none had formed.
        //
        // The test's NAME is a word — Knallgasprobe — so it is a term
        // and the sentence is a clause, which is the whole of I18N-10.
        let reason = Phrase::new(
            "not-modeled.gas-already-gone",
            "nothing to test — an open vessel keeps no gas, any that forms leaves as it forms; \
             collect over a sealed vessel first, then run the {test}",
            vec![("test".to_string(), Slot::term("gas-test", test.to_string()))],
        );
        events.push(Event::not_modeled(
            vessel_id,
            crate::ops::NotModelledCause::NothingToActOn,
            reason,
        ));
        return events;
    }

    if !vessel.owns_headspace_gas() {
        events.push(gas_not_kept(vessel_id, test));
        return events;
    }

    // A dissolved gas the headspace has no path from must not be reported
    // as absent.
    //
    // `volatility::HeadspacePartitionEquilibrator` moves any dissolved species
    // with a reviewed Henry's-law coefficient to its share of an owned
    // headspace. This guard is the net under it: a species with no coefficient,
    // held only in the liquid, must not be called absent. A vessel with none at
    // all still reads negative, which is true.
    //
    // Keyed on the registry's own `standard_phase` rather than a list kept here.
    let carried_as_gas = species::lookup_key(target)
        .map(|data| data.standard_phase == Phase::Gas)
        .unwrap_or(false);
    if !carried_as_gas && gas_moles_of(vessel, target) <= 0.0 {
        let dissolved: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.species == SpeciesId::new(target) && p.phase != Phase::Gas)
            .map(|p| p.moles.0)
            .sum();
        if dissolved > 0.0 {
            let reason = Phrase::new(
                "not-modeled.no-henry-path-to-headspace",
                "the {test} reads the headspace, and this bench has no path from \
                 dissolved {target} into it (no reviewed Henry's-law coefficient) — \
                 {dissolved} mol is present in the liquid, and `smell` reports it \
                 from there, but the headspace the test reads stays empty",
                vec![
                    ("test".to_string(), Slot::term("gas-test", test.to_string())),
                    // A registry key, which is a name and not a word.
                    ("target".to_string(), Slot::text(target)),
                    (
                        "dissolved".to_string(),
                        Slot::number(format!("{dissolved:.4}")),
                    ),
                ],
            );
            events.push(Event::not_modeled(
                vessel_id,
                crate::ops::NotModelledCause::NoTransportPath,
                reason,
            ));
            return events;
        }
    }

    match test {
        GasTest::Pop => dispatch_pop(vessel, vessel_id, &mut events),
        GasTest::GlowingSplint => dispatch_splint(vessel, vessel_id, &mut events),
        GasTest::Limewater => dispatch_limewater(vessel, vessel_id, &mut events),
        GasTest::DampLitmus | GasTest::DampBlueLitmus => {}
    }

    events
}

/// The floor each test needs in the gas it meets (mole fraction at 1 atm).
fn floor(test: GasTest) -> f64 {
    match test {
        GasTest::Pop => H2_IGNITION_FLOOR,
        GasTest::GlowingSplint => O2_RELIGHT_FLOOR,
        GasTest::Limewater => CO2_TRACE_FLOOR,
        GasTest::DampLitmus | GasTest::DampBlueLitmus => 0.0,
    }
}

/// An open vessel keeps no headspace, but a test held at its mouth still
/// meets the gas streaming out of it while it bubbles
/// ([`crate::gas_boundary::mouth_fraction`]). `None` when there is none.
fn open_vessel_reading(vessel: &Vessel, id: VesselId, test: GasTest) -> Option<Event> {
    let target = test.target_species()?;
    let threshold = floor(test);
    if let Some(frac) = crate::gas_boundary::mouth_fraction(vessel, target) {
        let ml = crate::gas_boundary::evolved_volume_ml(vessel);
        let positive = frac >= threshold;
        let notes = match (test, positive) {
            (GasTest::Pop, true) => format!(
                "squeaky pop at the mouth — the {ml:.1} mL of gas bubbling out is {:.0}% H₂, \
                 above the {:.0}% ignition limit; 2 H₂ + O₂ → 2 H₂O",
                frac * 100.0,
                threshold * 100.0
            ),
            (GasTest::GlowingSplint, true) => format!(
                "the glowing splint relights at the mouth — the {ml:.1} mL of gas bubbling out \
                 is {:.0}% O₂ (above the {:.0}% enrichment threshold)",
                frac * 100.0,
                threshold * 100.0
            ),
            (GasTest::Limewater, true) => format!(
                "limewater turns milky — the {ml:.1} mL of gas bubbling out is {:.1}% CO₂; \
                 CO₂ + Ca(OH)₂ → CaCO₃↓ + H₂O",
                frac * 100.0
            ),
            (GasTest::DampLitmus | GasTest::DampBlueLitmus, _) => return None,
            (_, false) => format!(
                "negative — the {ml:.1} mL of gas bubbling out holds {:.2}% {target}, \
                 below the {:.1}% the {test} needs",
                frac * 100.0,
                threshold * 100.0
            ),
        };
        return Some(Event::GasTested {
            vessel: id,
            test,
            positive,
            notes,
        });
    }
    None
}

fn dispatch_pop(vessel: &mut Vessel, id: VesselId, events: &mut Vec<Event>) {
    let frac = gas_mole_fraction(vessel, "H2");
    if frac < H2_IGNITION_FLOOR {
        events.push(Event::GasTested {
            vessel: id,
            test: GasTest::Pop,
            positive: false,
            notes: format!(
                "no pop — H₂ mole fraction {:.1}% is below the {:.0}% ignition limit",
                frac * 100.0,
                H2_IGNITION_FLOOR * 100.0
            ),
        });
        return;
    }

    // 2 H₂ + O₂ → 2 H₂O. Extent limited by whichever runs out.
    let h2 = gas_moles_of(vessel, "H2");
    let o2 = gas_moles_of(vessel, "O2");
    // Each mole of O₂ reacts with 2 moles of H₂.
    let extent_by_h2 = h2 / 2.0;
    let extent_by_o2 = o2;
    let extent = extent_by_h2.min(extent_by_o2); // moles of O₂ consumed

    let h2_consumed = extent * 2.0;
    let o2_consumed = extent;
    let h2o_produced = extent * 2.0;

    vessel.withdraw_phase(&SpeciesId::new("H2"), Moles(h2_consumed), Phase::Gas);
    vessel.withdraw_phase(&SpeciesId::new("O2"), Moles(o2_consumed), Phase::Gas);
    vessel.deposit(SpeciesId::new("water"), Moles(h2o_produced), Phase::Liquid);
    vessel.refresh_pressure();

    events.push(Event::GasTested {
        vessel: id,
        test: GasTest::Pop,
        positive: true,
        notes: format!(
            "squeaky pop — {:.4} mol H₂ ignited with {:.4} mol O₂, \
             producing {:.4} mol H₂O; 2 H₂ + O₂ → 2 H₂O",
            h2_consumed, o2_consumed, h2o_produced
        ),
    });
}

fn dispatch_splint(vessel: &Vessel, id: VesselId, events: &mut Vec<Event>) {
    let frac = gas_mole_fraction(vessel, "O2");
    if frac >= O2_RELIGHT_FLOOR {
        events.push(Event::GasTested {
            vessel: id,
            test: GasTest::GlowingSplint,
            positive: true,
            notes: format!(
                "the glowing wooden stick or splint relights and flares up brightly in the oxygen — O₂ mole fraction {:.1}% (above the {:.0}% enrichment threshold)",
                frac * 100.0,
                O2_RELIGHT_FLOOR * 100.0
            ),
        });
    } else {
        events.push(Event::GasTested {
            vessel: id,
            test: GasTest::GlowingSplint,
            positive: false,
            notes: format!(
                "the splint does not relight — O₂ mole fraction {:.1}% \
                 is below the {:.0}% enrichment threshold",
                frac * 100.0,
                O2_RELIGHT_FLOOR * 100.0
            ),
        });
    }
}

fn dispatch_limewater(vessel: &mut Vessel, id: VesselId, events: &mut Vec<Event>) {
    let frac = gas_mole_fraction(vessel, "CO2");
    if frac < CO2_TRACE_FLOOR {
        events.push(Event::GasTested {
            vessel: id,
            test: GasTest::Limewater,
            positive: false,
            notes: format!(
                "limewater stays clear — CO₂ mole fraction {:.2}% \
                 is below the {:.1}% detection floor",
                frac * 100.0,
                CO2_TRACE_FLOOR * 100.0
            ),
        });
        return;
    }

    // CO₂ + Ca(OH)₂ → CaCO₃↓ + H₂O (curated, 1:1 stoichiometry).
    // Consume a fixed small aliquot of CO₂ that the limewater reacts with.
    let co2_available = gas_moles_of(vessel, "CO2");
    let co2_consumed = co2_available.min(LIMEWATER_CA_OH_2_MOLES);

    vessel.withdraw_phase(&SpeciesId::new("CO2"), Moles(co2_consumed), Phase::Gas);
    // The Ca(OH)₂ and CaCO₃ are in the limewater (a separate solution
    // held up to the tube mouth); we don't model the limewater vessel
    // explicitly — we consume a curated amount of CO₂ and state the
    // reaction honestly.
    vessel.refresh_pressure();

    events.push(Event::GasTested {
        vessel: id,
        test: GasTest::Limewater,
        positive: true,
        notes: format!(
            "limewater turns milky — CO₂ detected (mole fraction {:.1}%); \
             {:.4} mol CO₂ consumed; CO₂ + Ca(OH)₂ → CaCO₃↓ + H₂O \
             (curated stoichiometry, limewater not modelled as a vessel)",
            frac * 100.0,
            co2_consumed
        ),
    });
}

/// Damp litmus held in the gas of the vessel, at its mouth or over its liquid:
/// the pH of the water in the paper decides ([`crate::damp_paper`]).
fn litmus_reading(vessel: &Vessel, id: VesselId, test: GasTest) -> Event {
    let film = crate::damp_paper::film(vessel);
    if let Some(gas) = film.unknown {
        return Event::not_modeled(
            id,
            crate::ops::NotModelledCause::ModelBoundary,
            Phrase::new(
                "not-modeled.gas-reacts-with-damp-paper",
                "{gas} reacts with the water in the damp paper, and this bench has no \
                 model of how much acid that makes in the moment the paper is held there",
                vec![("gas".to_string(), Slot::text(gas))],
            ),
        );
    }
    let (red_below, blue_above) = crate::damp_paper::litmus();
    let red_paper = test == GasTest::DampLitmus;
    let started = if red_paper { "red" } else { "blue" };
    let trace = red_paper
        && film
            .from
            .is_some_and(|(_, atm)| atm < ALKALINE_GAS_FLOOR && film.ph > blue_above);
    let turned = if red_paper {
        film.ph > blue_above && !trace
    } else {
        film.ph < red_below
    };
    let from = film.from.map_or_else(
        || "only the room's air reaches it".to_string(),
        |(gas, atm)| format!("{gas} at {} reaches it", share(atm)),
    );
    let ph = film.ph;
    let (positive, notes) = if let Some(chlorine) = film.chlorine {
        (
            !red_paper,
            format!(
                "damp {started} litmus loses its colour and turns white — Cl₂ at {} bleaches the dye",
                share(chlorine)
            ),
        )
    } else if turned {
        let (colour, kind) = if red_paper {
            ("blue", "alkaline")
        } else {
            ("red", "acid")
        };
        (
            true,
            format!(
                "damp {started} litmus turns {colour} — {from} and makes the water in the paper {kind}, pH {ph:.1}"
            ),
        )
    } else if trace {
        (
            false,
            format!(
                "litmus stays red — {from}, too little to count on a change: this bench reports one from {}",
                share(ALKALINE_GAS_FLOOR)
            ),
        )
    } else {
        let other = if red_paper && ph < red_below {
            "; damp blue litmus shows this acid"
        } else if !red_paper && ph > blue_above {
            "; damp red litmus shows this alkali"
        } else {
            ""
        };
        (
            false,
            format!(
                "litmus stays {started} — {from}, and the water in the paper is at pH {ph:.1}{other}"
            ),
        )
    };
    Event::GasTested {
        vessel: id,
        test,
        positive,
        notes,
    }
}

/// A partial pressure in the words of the gas tests: a share of 1 atm.
fn share(atm: f64) -> String {
    let percent = atm * 100.0;
    if percent >= 1.0 {
        format!("{percent:.0}% of an atmosphere")
    } else if percent >= 0.01 {
        format!("{percent:.2}% of an atmosphere")
    } else {
        format!("{:.1} millionths of an atmosphere", atm * 1e6)
    }
}

fn gas_not_kept(id: VesselId, test: GasTest) -> Event {
    Event::not_modeled(
        id,
        crate::ops::NotModelledCause::BoundaryMismatch,
        Phrase::new(
            "not-modeled.boundary-does-not-retain-gas",
            "the vessel's boundary does not retain gas — \
             seal it first, then run the {test}",
            vec![("test".to_string(), Slot::term("gas-test", test.to_string()))],
        ),
    )
}
