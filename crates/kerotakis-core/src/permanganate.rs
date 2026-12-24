//! Permanganate and dissolved organic compounds: which of them have a rate.
//!
//! Permanganate attacks any compound with a C-OH group, but how fast depends
//! on the compound, so a rate is a property of a substrate and not of "a
//! sugar". This table names every registry species of that kind and says
//! where its rate comes from. One with no rate produces a message and no
//! reaction, never silence. That the table is complete is checked against the
//! curated structures by functional group in `kerotakis-org`
//! (`tests/permanganate_substrates.rs`).

use crate::phrase::{Phrase, Slot};
use crate::species::Phase;
use crate::vessel::Vessel;

/// What owns the oxidation of a substrate by permanganate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    /// A `kinetics::REGISTRY` row carrying a measured constant.
    Measured(&'static str),
    /// A `kinetics::REGISTRY` row whose constant is an estimate.
    Estimated(&'static str),
    /// The same, measured near neutral, where manganese dioxide is left.
    ToDioxide(&'static str),
    /// A `potential_redox` route reacts it on contact when there is acid.
    OnContactInAcid,
    /// Nothing on this bench does.
    Unknown,
}

#[derive(Debug, Clone, Copy)]
pub struct Substrate {
    pub species: &'static str,
    pub rate: Rate,
}

const fn row(species: &'static str, rate: Rate) -> Substrate {
    Substrate { species, rate }
}

/// Every registry species with an aliphatic C-OH group.
///
/// Glucose: only constants in ALKALINE permanganate, or with a surfactant or
/// metal-ion catalyst, were found; they are not the uncatalysed reaction in
/// acid. Maltose and lactose: the acid constants found are for mercury(II)
/// catalysis.
pub const SUBSTRATES: &[Substrate] = &[
    row("fructose", Rate::Measured("permanganate-fructose")),
    row("sucrose", Rate::Estimated("permanganate-sucrose")),
    row("glucose", Rate::Unknown),
    row("maltose", Rate::Unknown),
    row("lactose", Rate::Unknown),
    row("ethanol", Rate::ToDioxide("permanganate-ethanol")),
    row("methanol", Rate::ToDioxide("permanganate-methanol")),
    row("propan_1_ol", Rate::Unknown),
    row("isopropanol", Rate::Unknown),
    row("butan_1_ol", Rate::Unknown),
    row("butan_2_ol", Rate::Unknown),
    row("pentan_1_ol", Rate::Unknown),
    row("tert_butanol", Rate::Unknown),
    row("malic_acid", Rate::Unknown),
    row("citric_acid", Rate::Unknown),
    row("C6H5O7-3", Rate::Unknown),
    row("ascorbic_acid", Rate::OnContactInAcid),
    row("dehydroascorbic_acid", Rate::Unknown),
];

/// pH above which a solution is less acidic than the 0.1 mol/L sulfuric acid
/// the rates were measured from. That acid has pH 1.0-1.2, depending on how
/// far its second proton is counted; this is the rounded edge above it.
pub const MEASURED_PH_CEILING: f64 = 1.5;

fn dissolved(vessel: &Vessel, species: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == species && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

/// What the bench has to say about permanganate and the organic compounds
/// dissolved with it, before a clock runs.
pub fn notices(vessel: &Vessel) -> Vec<Phrase> {
    if dissolved(vessel, "MnO4-") < crate::OBSERVABLE_MOLES {
        return Vec::new();
    }
    let ph = vessel.solution.as_ref().map(|s| s.ph);
    let mut notices = Vec::new();
    for substrate in SUBSTRATES {
        if dissolved(vessel, substrate.species) < crate::OBSERVABLE_MOLES {
            continue;
        }
        let name = || {
            (
                "substrate".to_string(),
                Slot::term(
                    "species",
                    crate::species::lookup_key(substrate.species)
                        .map_or(substrate.species, |data| data.name),
                ),
            )
        };
        match substrate.rate {
            Rate::ToDioxide(_) => {
                if ph.is_some_and(|ph| ph <= MEASURED_PH_CEILING) {
                    notices.push(Phrase::new(
                        "not-modeled.permanganate-alcohol-in-acid",
                        "permanganate and {substrate}: the rate was measured at pH 4.6. In strong acid the reaction is faster and goes on to nearly colourless manganese(II) instead of stopping at brown manganese dioxide",
                        vec![name()],
                    ));
                }
                continue;
            }
            Rate::OnContactInAcid if ph.is_some_and(|ph| ph <= MEASURED_PH_CEILING) => continue,
            Rate::Unknown | Rate::OnContactInAcid => {
                notices.push(Phrase::new(
                    "not-modeled.permanganate-rate-unknown",
                    "permanganate and {substrate}: this lab has no measured rate constant for the pair, so they are left side by side. On a bench permanganate does oxidise many compounds with C-OH groups, and it would then lose its colour",
                    vec![name()],
                ));
                continue;
            }
            Rate::Estimated(_) => notices.push(Phrase::new(
                "not-modeled.permanganate-rate-estimated",
                "permanganate and {substrate}: the rate constant is an estimate, taken from measurements with a mercury(II) catalyst at a temperature the source does not state. The uncatalysed reaction is probably slower than shown",
                vec![name()],
            )),
            Rate::Measured(_) => {}
        }
        if ph.is_none_or(|ph| ph > MEASURED_PH_CEILING) {
            notices.push(Phrase::new(
                "not-modeled.permanganate-acidity",
                "permanganate and {substrate}: the rate was measured in 0.1 to 0.5 mol/L sulfuric acid and this solution is less acidic. Without free acid nothing reacts here; with a little, the rate shown is an extrapolation. The neutral and alkaline reaction, which leaves brown manganese dioxide, is not modelled",
                vec![name()],
            ));
        }
    }
    notices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::SpeciesId;
    use crate::units::Moles;
    use crate::vessel::VesselId;

    fn keys(substrate: &str, ph: Option<f64>) -> Vec<String> {
        let mut vessel = Vessel::new(VesselId(0), "beaker");
        vessel.deposit(SpeciesId::new("water"), Moles(5.5), Phase::Liquid);
        vessel.deposit(SpeciesId::new("MnO4-"), Moles(1e-4), Phase::Aqueous);
        vessel.deposit(SpeciesId::new(substrate), Moles(1e-3), Phase::Aqueous);
        vessel.solution = ph.map(|ph| crate::vessel::SolutionInfo {
            solvent_activity: None,
            scope: Default::default(),
            solvent_kg: None,
            particle_molality: None,
            redox: Vec::new(),
            pe: None,
            ph,
            ionic_strength: 0.1,
            species: Vec::new(),
            provenance: None,
        });
        notices(&vessel).into_iter().map(|p| p.key).collect()
    }

    #[test]
    fn every_substrate_reacts_or_says_why_not() {
        for substrate in SUBSTRATES {
            let said = keys(substrate.species, Some(1.0));
            match substrate.rate {
                Rate::Unknown => assert_eq!(said, ["not-modeled.permanganate-rate-unknown"]),
                Rate::Estimated(_) => {
                    assert_eq!(said, ["not-modeled.permanganate-rate-estimated"])
                }
                Rate::Measured(_) => assert!(said.is_empty(), "{said:?}"),
                Rate::ToDioxide(_) => {
                    assert_eq!(said, ["not-modeled.permanganate-alcohol-in-acid"]);
                    assert!(keys(substrate.species, Some(7.0)).is_empty());
                }
                Rate::OnContactInAcid => {
                    assert!(said.is_empty(), "{said:?}");
                    assert_eq!(
                        keys(substrate.species, Some(7.0)),
                        ["not-modeled.permanganate-rate-unknown"]
                    );
                }
            }
        }
        assert!(keys("NaCl", Some(1.0)).is_empty());
    }

    #[test]
    fn a_rate_measured_in_acid_says_so_outside_it() {
        for ph in [Some(3.0), Some(7.0), None] {
            assert_eq!(keys("fructose", ph), ["not-modeled.permanganate-acidity"]);
        }
    }
}
