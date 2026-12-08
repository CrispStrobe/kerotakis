//! Direct synthesis of a metal sulfide from the metal and sulfur, table-driven
//! by metal.
//!
//! The 2026-12-01 sweep (D6 in `docs/reaction-sweep-gaps-20261120.md`) heated
//! iron filings and sulfur together in a crucible. The classroom answer is
//! iron(II) sulfide, glowing through the mixture once it is lit. The bench
//! answered with what the open-air Gibbs route could reach: the iron burnt to
//! Fe3O4 in room air, the sulfur to SO2, and an adiabatic 2790 K. The metal
//! and the sulfur never met.
//!
//! The rule a chemist uses is one row per metal: what sulfide it makes, from
//! what temperature the mixture ignites, and how much heat the reaction
//! gives. That is what [`ROWS`] stores. A heated dry charge holding a row's
//! metal and sulfur reacts at or above the row's cited ignition temperature,
//! runs the limiting reagent to the sulfide at once and books the cited
//! formation enthalpy as heat. It runs before the open-air route (the curated
//! equilibrator stands ahead of `kerotakis_cea` in the solver stack), and the
//! open-air route stands down for a charge holding a row's metal together
//! with sulfur, or a row's sulfide ([`holds_synthesis_charge`]): left to
//! itself it would burn the pair in air, or roast the fresh sulfide, which is
//! not what a crucible over a burner does on a lesson timescale.
//!
//! A row whose sulfide is not a registry species is refused with a typed note
//! rather than given an invented product, and its charge is still held from
//! the open-air route. A metal with no row keeps the old behaviour.
//!
//! What is claimed: the product and stoichiometry, the cited ignition (or
//! reaction-onset) temperature, and the standard formation enthalpy at
//! 298.15 K. What is NOT claimed: a rate (the reaction runs to the limiting
//! reagent at once), the temperature dependence of the enthalpy, sulfur
//! vapour losses, non-stoichiometric sulfides (Fe1-xS) and polysulfides,
//! and the roasting of the sulfide in air (held, not modelled).

use crate::ops::{Event, NotModelledCause};
use crate::phrase::{Phrase, Slot};
use crate::species::{self, Phase};
use crate::units::{Kelvin, Moles};
use crate::vessel::Vessel;
use crate::SpeciesId;

const TRACE: f64 = 1e-12;

/// The sulfur key on the bench.
pub const SULFUR: &str = "S";

/// One metal: the sulfide it makes with sulfur when the mixture is lit.
#[derive(Clone, Copy, Debug)]
pub struct SynthesisRow {
    /// Registry key of the metal.
    pub metal: &'static str,
    /// Registry key of the sulfide (it may be absent from the registry;
    /// then the row refuses with a typed note).
    pub sulfide: &'static str,
    /// Moles of metal per mole of sulfide (`Cu2S`: 2). One sulfur per
    /// sulfide throughout.
    pub metal_per_sulfide: f64,
    /// Ignition or reaction-onset temperature of the mixture, K.
    pub ignition_k: f64,
    pub ignition_source: &'static str,
    /// Standard enthalpy of formation of the sulfide at 298.15 K from the
    /// metal and rhombic sulfur, J/mol (negative: heat given to the vessel).
    pub formation_j_per_mol: f64,
    pub enthalpy_source: &'static str,
}

/// One row per metal. A new metal is one row.
pub const ROWS: &[SynthesisRow] = &[
    SynthesisRow {
        metal: "Fe",
        sulfide: "FeS",
        metal_per_sulfide: 1.0,
        ignition_k: 523.15,
        ignition_source: "National Institute for Materials Science (NIMS), battery materials group, DSC record 'Fe + S' (https://www.nims.go.jp/group/battery/wadahr/FepSe.htm, read 2026-12-01): 'Sulfidation reaction occurs at 250-450' (°C; peaks at 275 and 390), final product hexagonal FeS. Heating rate and atmosphere are not stated on the page; the onset of that range, 250 °C, is used. Pending review against a primary ignition study",
        formation_j_per_mol: -99_621.04,
        enthalpy_source: "FeS(a) record in the vendored NASA CEA thermo.inp (Pankratz 1987; Chase, NIST-JANAF 4th ed. 1998, pp. 1241-1243): ΔfH°(298.15 K) = -99.62104 kJ/mol",
    },
    SynthesisRow {
        metal: "Zn",
        sulfide: "ZnS",
        metal_per_sulfide: 1.0,
        ignition_k: 772.15,
        ignition_source: "M. A. Mizera, Ignition Temperature Measurements of Metallic Sulfides in SHS Processes, M.Eng. thesis, McGill University 1997 (Library and Archives Canada MQ37274), Table 4 p. 24: quasi-steady-state ignition temperature of stoichiometric Zn + S, 499 ± 19 °C (trials 480-518 °C)",
        formation_j_per_mol: -206_530.0,
        enthalpy_source: "S. Deore and A. Navrotsky, Am. Mineral. 91 (2006) 400-403, oxide-melt solution calorimetry: ΔfH°(sphalerite, 298.15 K) = -206.53 ± 4.03 kJ/mol (value as reported in the paper's abstract; page not re-read). Within the uncertainty of the NBS tables' -206.0 kJ/mol",
    },
    SynthesisRow {
        metal: "Cu",
        sulfide: "Cu2S",
        metal_per_sulfide: 2.0,
        ignition_k: 388.15,
        ignition_source: "NIMS battery materials group, DSC record '2Cu + S' (https://www.nims.go.jp/group/battery/wadahr/Cu2pSe.htm, read 2026-12-01): 'Sulfidation reaction ranges from 115 to 185 °C', first peak at 129 °C overlapping the melting of sulfur, product orthorhombic Cu2S; onset 115 °C used. Heating rate not stated; pending review",
        formation_j_per_mol: -75_730.4,
        enthalpy_source: "Cu2S(a) record in the vendored NASA CEA thermo.inp (Pankratz 1987, p. 101): ΔfH°(298.15 K) = -75.7304 kJ/mol",
    },
    SynthesisRow {
        metal: "Mg",
        sulfide: "MgS",
        metal_per_sulfide: 1.0,
        ignition_k: 795.15,
        ignition_source: "M. A. Mizera, M.Eng. thesis, McGill University 1997 (MQ37274), Table 4 p. 24: quasi-steady-state ignition temperature of stoichiometric Mg + S, 522 ± 20 °C (trials 502-525 °C)",
        formation_j_per_mol: -348_000.0,
        enthalpy_source: "MgS(cr) record in the vendored NASA CEA thermo.inp (Gurvich et al. 1996, pt. 1 p. 424): ΔfH°(298.15 K) = -348.0 kJ/mol",
    },
];

/// The row for `metal`, if it has one.
pub fn row_of(metal: &str) -> Option<&'static SynthesisRow> {
    ROWS.iter().find(|r| r.metal == metal)
}

/// Whether the vessel holds liquid water: then it is a wet-chemistry
/// vessel and this dry route stays out.
fn wet(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > TRACE)
}

/// Condensed (solid or molten) moles of `key`.
fn condensed_moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Solid | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

fn product_known(row: &SynthesisRow) -> bool {
    species::lookup_key(row.sulfide).is_some()
}

/// The rows whose metal and sulfur both stand in this dry vessel.
fn pairs(vessel: &Vessel) -> Vec<&'static SynthesisRow> {
    if wet(vessel) || condensed_moles(vessel, SULFUR) <= TRACE {
        return Vec::new();
    }
    ROWS.iter()
        .filter(|row| condensed_moles(vessel, row.metal) > TRACE)
        .collect()
}

/// Whether the open-air thermal route must stand down for this charge: it
/// is dry and holds a row's metal with sulfur (lit or not), or a row's
/// sulfide. Below ignition the pair simply sits; above it this module owns
/// it; and a fresh sulfide in a crucible is not roasted on a lesson
/// timescale.
pub fn holds_synthesis_charge(vessel: &Vessel) -> bool {
    if wet(vessel) {
        return false;
    }
    !pairs(vessel).is_empty()
        || ROWS
            .iter()
            .any(|row| condensed_moles(vessel, row.sulfide) > TRACE)
}

/// Whether anything would react (or be refused) on this solve.
pub fn fires(vessel: &Vessel) -> bool {
    pairs(vessel)
        .iter()
        .any(|row| vessel.temperature.0 >= row.ignition_k)
}

fn note_once(events: &mut Vec<Event>, vessel: &Vessel, phrase: Phrase) {
    let dup = events.iter().any(|e| match e {
        Event::NotYetModeled {
            reason: Some(r), ..
        } => r.key == phrase.key,
        _ => false,
    });
    if !dup {
        events.push(Event::not_modeled(
            vessel.id,
            NotModelledCause::PhaseNotInRegistry,
            phrase,
        ));
    }
}

fn subscript(formula: &str) -> String {
    formula
        .chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(0x2080 + c as u32 - '0' as u32).unwrap_or(c),
            other => other,
        })
        .collect()
}

/// The written equation, `Fe + S →Δ FeS`.
pub fn equation(row: &SynthesisRow) -> String {
    let lead = if row.metal_per_sulfide == 1.0 {
        String::new()
    } else {
        format!("{} ", row.metal_per_sulfide)
    };
    format!("{lead}{} + S →Δ {}", row.metal, subscript(row.sulfide))
}

/// Withdraw up to `moles` of `key` from its solid, then its melt.
fn withdraw_condensed(vessel: &mut Vessel, key: &str, moles: f64) -> f64 {
    let id = SpeciesId::new(key);
    let mut left = moles;
    for phase in [Phase::Solid, Phase::Liquid] {
        if left <= 0.0 {
            break;
        }
        left -= vessel.withdraw_phase(&id, Moles(left), phase).0;
    }
    moles - left
}

/// Run every lit metal + sulfur pair to its sulfide. Returns whether
/// anything happened.
pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut progressed = false;
    for row in pairs(vessel) {
        if vessel.temperature.0 < row.ignition_k {
            continue;
        }
        if !product_known(row) {
            note_once(
                events,
                vessel,
                Phrase::new(
                    "not-modeled.sulfide-synthesis-product-missing",
                    "{metal} and sulfur are above the temperature where they ignite together ({ignition} K), but the product, {sulfide}, is not a substance this bench can name, so they are left as they are rather than given an invented product or burnt in air",
                    vec![
                        ("metal".to_string(), Slot::term("species", row.metal)),
                        (
                            "ignition".to_string(),
                            Slot::number(format!("{:.0}", row.ignition_k)),
                        ),
                        ("sulfide".to_string(), Slot::text(row.sulfide)),
                    ],
                ),
            );
            continue;
        }
        let metal = condensed_moles(vessel, row.metal);
        let sulfur = condensed_moles(vessel, SULFUR);
        let x = (metal / row.metal_per_sulfide).min(sulfur);
        if x <= TRACE {
            continue;
        }
        let before = vessel.temperature.0;
        let took_metal = withdraw_condensed(vessel, row.metal, x * row.metal_per_sulfide);
        let took_sulfur = withdraw_condensed(vessel, SULFUR, x);
        // Both withdrawals are capped by the amounts just counted; book the
        // sulfide on the smaller, so no atom is created.
        let made = (took_metal / row.metal_per_sulfide).min(took_sulfur);
        vessel.deposit(SpeciesId::new(row.sulfide), Moles(made), Phase::Solid);
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: equation(row),
        });
        events.push(Event::Consumed {
            vessel: vessel.id,
            species: SpeciesId::new(row.metal),
            moles: Moles(took_metal),
            remaining: Some(Moles(condensed_moles(vessel, row.metal))),
        });
        events.push(Event::Consumed {
            vessel: vessel.id,
            species: SpeciesId::new(SULFUR),
            moles: Moles(took_sulfur),
            remaining: Some(Moles(condensed_moles(vessel, SULFUR))),
        });
        // The formation enthalpy is released into the contents.
        let to = vessel.temperature_after(-made * row.formation_j_per_mol);
        if to.is_finite() && to != before {
            vessel.temperature = Kelvin(to);
            events.push(Event::TemperatureChanged {
                vessel: vessel.id,
                from: Kelvin(before),
                to: Kelvin(to),
            });
        }
        progressed = true;
    }
    progressed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_balances_and_is_exothermic() {
        for row in ROWS {
            let f = crate::stoich::parse_formula(row.sulfide).unwrap();
            assert_eq!(f.counts.get("S").copied(), Some(1.0), "{}", row.sulfide);
            assert_eq!(
                f.counts.get(row.metal).copied(),
                Some(row.metal_per_sulfide),
                "{}",
                row.sulfide
            );
            assert_eq!(f.counts.len(), 2, "{}", row.sulfide);
            assert!(row.formation_j_per_mol < 0.0, "{row:?}");
            assert!(row.ignition_k > 298.15, "{row:?}");
            assert!(!row.ignition_source.is_empty() && !row.enthalpy_source.is_empty());
        }
    }

    #[test]
    fn equations_are_written_with_their_coefficients() {
        assert_eq!(equation(row_of("Fe").unwrap()), "Fe + S →Δ FeS");
        assert_eq!(equation(row_of("Cu").unwrap()), "2 Cu + S →Δ Cu₂S");
        assert!(row_of("Al").is_none());
    }
}
