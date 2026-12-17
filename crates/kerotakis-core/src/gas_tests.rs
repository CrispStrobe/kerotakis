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
    DampLitmus,
}

impl GasTest {
    /// The registry key this test looks for in the headspace.
    pub fn target_species(self) -> &'static str {
        match self {
            GasTest::Pop => "H2",
            GasTest::GlowingSplint => "O2",
            GasTest::Limewater => "CO2",
            GasTest::DampLitmus => "NH3",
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

// NH₃ above trace turns damp red litmus blue. Same floor as CO₂.
pub const NH3_TRACE_FLOOR: f64 = 0.001;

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
                GasTest::DampLitmus => {}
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
        let reason = Phrase::new(
            "not-modeled.boundary-does-not-retain-gas",
            "the vessel's boundary does not retain gas — \
             seal it first, then run the {test}",
            vec![("test".to_string(), Slot::term("gas-test", test.to_string()))],
        );
        events.push(Event::not_modeled(
            vessel_id,
            crate::ops::NotModelledCause::BoundaryMismatch,
            reason,
        ));
        return events;
    }

    // A dissolved gas the headspace has no path from must not be reported
    // as absent.
    //
    // Damp litmus was the live case. `NH3` in this registry is *ammonia
    // solution* — household ammonia, standard phase Liquid — and there is
    // no gaseous ammonia species, so `add v1 NH3` puts 0.01 mol in the
    // liquid. Until `volatility.rs` existed nothing moved it into the
    // headspace, and the test answered "litmus stays red — NH₃ mole
    // fraction 0.00% is below the detection floor": a confident negative
    // about a gas the bench never had a way to put in the headspace, and
    // the opposite of the chemistry (holding damp red litmus over the
    // bottle is the school demonstration). `smell v1` on the same vessel
    // meanwhile reported "sharp, pungent ammonia", because `senses::waft`
    // reads the liquid directly. Two paths, one physical fact, two answers.
    //
    // Today `volatility::HeadspacePartitionEquilibrator` moves any
    // dissolved species with a reviewed Henry's-law coefficient to its
    // equilibrium share of an owned headspace, so the litmus reads what the
    // nose smells and `dissolved_ammonia_reaches_the_litmus` pins the
    // agreement. This guard stays as the net under it: a species with no
    // coefficient, held only in the liquid, must still not be called
    // absent. All three must hold: the registry does not carry the target
    // as a gas, none is in the headspace, and some IS present dissolved. A
    // vessel with no ammonia at all still reads negative, because that is
    // a true statement about the world rather than a gap in the model.
    //
    // Keyed on the registry's own `standard_phase` rather than a list kept
    // here, so a gaseous ammonia added later opens this path by existing
    // rather than by someone remembering to edit two places.
    let target = test.target_species();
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
        GasTest::DampLitmus => dispatch_litmus(vessel, vessel_id, &mut events),
    }

    events
}

/// The floor each test needs in the gas it meets (mole fraction at 1 atm).
fn floor(test: GasTest) -> f64 {
    match test {
        GasTest::Pop => H2_IGNITION_FLOOR,
        GasTest::GlowingSplint => O2_RELIGHT_FLOOR,
        GasTest::Limewater => CO2_TRACE_FLOOR,
        GasTest::DampLitmus => NH3_TRACE_FLOOR,
    }
}

/// An open vessel keeps no headspace, but a test held at its mouth still
/// meets gas: the gas streaming out of it while it bubbles
/// ([`crate::gas_boundary::mouth_fraction`]), or — for damp litmus — the
/// vapour in equilibrium with a dissolved volatile
/// ([`crate::gas_boundary::vapour_over_solution_atm`]), which is the
/// classroom test of holding damp red litmus over ammonia solution.
/// `None` when neither exists: then there is nothing to test.
fn open_vessel_reading(vessel: &Vessel, id: VesselId, test: GasTest) -> Option<Event> {
    let target = test.target_species();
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
            (GasTest::DampLitmus, true) => format!(
                "damp red litmus turns blue — the gas bubbling out is {:.1}% NH₃",
                frac * 100.0
            ),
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
    if test == GasTest::DampLitmus {
        if let Some(p) = crate::gas_boundary::vapour_over_solution_atm(vessel, target) {
            let positive = p >= threshold;
            return Some(Event::GasTested {
                vessel: id,
                test,
                positive,
                notes: if positive {
                    format!(
                        "damp red litmus held over the solution turns blue — dissolved NH₃ \
                         keeps {:.2}% NH₃ in the air at its surface (Henry's law)",
                        p * 100.0
                    )
                } else {
                    format!(
                        "litmus stays red — the dissolved NH₃ keeps only {:.3}% NH₃ at the \
                         surface, below the {:.1}% detection floor",
                        p * 100.0,
                        threshold * 100.0
                    )
                },
            });
        }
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
                "the glowing wooden stick or splint flares up brightly and bursts into flame in the oxygen — O₂ mole fraction {:.1}% (above the {:.0}% enrichment threshold)",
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

fn dispatch_litmus(vessel: &Vessel, id: VesselId, events: &mut Vec<Event>) {
    let frac = gas_mole_fraction(vessel, "NH3");
    if frac >= NH3_TRACE_FLOOR {
        events.push(Event::GasTested {
            vessel: id,
            test: GasTest::DampLitmus,
            positive: true,
            notes: format!(
                "damp red litmus turns blue — NH₃ detected \
                 (mole fraction {:.1}%)",
                frac * 100.0
            ),
        });
    } else {
        events.push(Event::GasTested {
            vessel: id,
            test: GasTest::DampLitmus,
            positive: false,
            notes: format!(
                "litmus stays red — NH₃ mole fraction {:.2}% \
                 is below the {:.1}% detection floor",
                frac * 100.0,
                NH3_TRACE_FLOOR * 100.0
            ),
        });
    }
}
