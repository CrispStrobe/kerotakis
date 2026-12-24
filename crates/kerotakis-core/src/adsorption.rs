//! BRD-032: a dye held on activated charcoal, by a Langmuir isotherm.
//!
//! This module exists because of a trap, and the trap is worth stating
//! before the model. The corpus asks whether activated charcoal removes a
//! food dye from water. Adding the charcoal as a species and stopping
//! there would let the script PARSE and then answer WRONGLY: `filter`
//! keeps solids and pours the solution, so the carbon would come out and
//! every last molecule of dye would go through with the water. A
//! confident wrong answer about what removes a dye is worse than
//! `unknown-species`, which at least says the bench does not know. So the
//! row only moves when the adsorption actually happens.
//!
//! # What is claimed
//!
//! One equilibrium, on one pair, in the smallest shape that is honest:
//!
//! ```text
//!     q = q_max · K·C / (1 + K·C)
//! ```
//!
//! `q` is milligrams of dye held per gram of carbon, `C` the milligrams
//! per litre still dissolved, `q_max` the monolayer capacity and `K` the
//! Langmuir affinity. Total dye is conserved: what is not on the carbon
//! is in the water, and the split is the root of the mass balance, solved
//! by bisection because the function is monotone in `C`.
//!
//! # What is NOT claimed
//!
//! No rate. Langmuir is an equilibrium isotherm and this applies it as
//! one, so the bench reaches the final split in the step the carbon is
//! added and `wait` does not change it — a real column takes minutes to
//! hours, and none of that is here. No pore-size distribution, no
//! specific surface area, no competitive adsorption between two dyes, no
//! pH dependence (a real dye's uptake moves strongly with pH), no
//! temperature dependence, and no hysteresis. The isotherm is reversible:
//! dilute the beaker and the dye comes back off, which is what a Langmuir
//! equilibrium says and is more than most classroom demonstrations show.
//!
//! Deliberately NOT the PHREEQC surface machinery in `vessel::SurfaceSites`.
//! That is a hydrous-ferric-oxide model with a closed sorbate enum, whose
//! bound ions re-enter the aqueous element totals; no shipped database
//! speciates an azo dye, so routing one through it would be borrowing a
//! thermodynamic claim nobody made.

use crate::ops::Event;
use crate::solve::{Equilibrator, SolveError, SolverRouteKind};
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::{AdsorbedAmount, Vessel};

/// One curated sorbent/sorbate pair.
pub struct Isotherm {
    /// Registry key of the solid that does the holding.
    pub sorbent: &'static str,
    /// Registry key of the species held.
    pub sorbate: &'static str,
    /// Monolayer capacity, milligrams of sorbate per gram of sorbent.
    pub capacity_mg_per_g: f64,
    /// Langmuir affinity, litres per milligram.
    pub affinity_l_per_mg: f64,
    /// What this row does not claim.
    pub boundary: &'static str,
    pub source: &'static str,
}

/// Hand-curated pairs. One, for now, and the shape says why a second is a
/// data change rather than a code change.
pub const ISOTHERMS: &[Isotherm] = &[Isotherm {
    sorbent: "activated_charcoal",
    sorbate: "methyl_orange",
    // PENDING REVIEW. Reported monolayer capacities for methyl orange on
    // powdered activated carbon are spread over most of an order of
    // magnitude — the number depends on the activation, the pore size and
    // the pH far more than on the dye — and 200 mg/g sits in the middle
    // of the range that is commonly tabulated for a laboratory-grade
    // powdered carbon. It is recorded as commonly tabulated and is
    // flagged for reviewer confirmation against a positively identified
    // source; nothing finer than "this order of magnitude" is claimed.
    capacity_mg_per_g: 200.0,
    // Also pending review, and in some ways the softer of the two: the
    // affinity decides the SHAPE of the curve at low concentration, where
    // no classroom experiment measures it. 0.05 L/mg puts the knee of the
    // isotherm well below the concentrations a demonstration uses, which
    // is the qualitative fact the number is here to carry.
    affinity_l_per_mg: 0.05,
    boundary: "an equilibrium and not a rate: the split is reached in the step the carbon meets the dye, and `wait` does not move it, while a real column takes minutes to hours. The capacity is a monolayer on a nominal carbon and does not resolve pore size, activation or specific area; there is no pH term, though a real azo dye's uptake moves strongly with pH; and there is no competition, so a second dye in the same beaker would be adsorbed as if it were alone",
    source: "Langmuir monolayer adsorption of methyl orange on powdered activated carbon. BOTH PARAMETERS ARE RECORDED AS COMMONLY TABULATED AND THEIR PROVENANCE LANE IS PENDING REVIEW: published monolayer capacities for this pair range over most of an order of magnitude with the carbon's activation and the solution pH, 200 mg/g is a mid-range laboratory-grade value, and the affinity is chosen so the knee of the isotherm sits below classroom concentrations. Neither is a transcription from a positively identified paper and no such provenance is claimed; both are flagged for reviewer confirmation",
}];

/// Below this the split is not worth an event: a tenth of a milligram is
/// under what a school balance resolves.
///
/// It gates the EVENT only, never the matter. An earlier draft also used it
/// to decide whether to move dye at all, and that froze desorption: a
/// 20 mL transport cell holding 0.86 mg on 0.02 g of carbon sits 0.08 mg
/// away from its isotherm after every clean-water pore volume, so each
/// step skipped the move and the bound pool never changed during a flush.
/// Every step's deficit was individually "unobservable" while their sum
/// was the whole question.
const OBSERVABLE_MG: f64 = 0.1;

/// Relative size of a ledger move worth making, against the pair's total
/// sorbate. Far below the bisection's own resolution of a curated
/// parameter, far above the bisection's numerical floor, so a vessel at
/// its isotherm reports nothing to do and the solver loop converges.
const MOVE_RELATIVE: f64 = 1e-9;

/// Absolute floor for the same decision, in moles.
const MOVE_FLOOR_MOL: f64 = 1e-15;

/// Whether moving `delta_moles` between solution and ledger is a real
/// change rather than bisection noise.
fn material_move(delta_moles: f64, total_moles: f64) -> bool {
    delta_moles.abs() > MOVE_FLOOR_MOL.max(MOVE_RELATIVE * total_moles.abs())
}

/// Persistent projection of one stored sorbent/sorbate ledger row.
///
/// These values are deliberately reconstructed from current matter, never
/// from `Event::Adsorbed`: save/restore, filtering and later dilution must all
/// produce the same answer even when the event that established the split is
/// long gone.
#[derive(Debug, Clone, PartialEq)]
pub struct StandingAdsorption {
    pub sorbent: String,
    pub sorbate: String,
    pub held_mg: f64,
    pub still_dissolved_mg: f64,
    pub loading_mg_per_g: Option<f64>,
    pub loading_fraction: Option<f64>,
    pub held_fraction: f64,
    pub boundary: String,
    pub provenance: String,
}

/// Read every supported adsorption split directly from stored vessel matter.
pub fn standing(vessel: &Vessel) -> Vec<StandingAdsorption> {
    vessel
        .adsorbed
        .iter()
        .filter(|entry| entry.moles.0 > 1e-15)
        .filter_map(|entry| {
            let isotherm = ISOTHERMS.iter().find(|row| {
                row.sorbent == entry.sorbent.0.as_str() && row.sorbate == entry.sorbate.0.as_str()
            })?;
            let sorbate = species::lookup(&entry.sorbate)?;
            let held_mg = entry.moles.0 * sorbate.molar_mass * 1_000.0;
            let still_dissolved_mg = vessel
                .contents
                .iter()
                .filter(|portion| {
                    portion.species == entry.sorbate
                        && matches!(portion.phase, Phase::Aqueous | Phase::Liquid)
                })
                .map(|portion| portion.moles.0 * sorbate.molar_mass * 1_000.0)
                .sum::<f64>();
            let grams = sorbent_grams(vessel, &entry.sorbent.0);
            let loading_mg_per_g = (grams > 0.0).then_some(held_mg / grams);
            let loading_fraction = loading_mg_per_g
                .map(|loading| (loading / isotherm.capacity_mg_per_g).clamp(0.0, 1.0));
            let total_mg = held_mg + still_dissolved_mg;
            Some(StandingAdsorption {
                sorbent: entry.sorbent.0.clone(),
                sorbate: entry.sorbate.0.clone(),
                held_mg,
                still_dissolved_mg,
                loading_mg_per_g,
                loading_fraction,
                held_fraction: if total_mg > 0.0 {
                    held_mg / total_mg
                } else {
                    0.0
                },
                boundary: isotherm.boundary.to_string(),
                provenance: isotherm.source.to_string(),
            })
        })
        .collect()
}

/// Grams of a sorbent solid actually lying in the vessel.
fn sorbent_grams(vessel: &Vessel, key: &str) -> f64 {
    let id = SpeciesId::new(key);
    let Some(data) = species::lookup(&id) else {
        return 0.0;
    };
    vessel
        .contents
        .iter()
        .filter(|p| p.species == id && p.phase == Phase::Solid)
        .map(|p| p.moles.0 * data.molar_mass)
        .sum()
}

/// Total sorbate in the vessel, dissolved plus already bound, in moles.
fn total_sorbate(vessel: &Vessel, key: &str) -> f64 {
    let id = SpeciesId::new(key);
    let dissolved: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species == id && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum();
    dissolved + vessel.adsorbed_moles(&id).0
}

/// Milligrams held per gram of carbon at an equilibrium concentration of
/// `c_mg_per_l` milligrams per litre.
fn langmuir(isotherm: &Isotherm, c_mg_per_l: f64) -> f64 {
    let k_c = isotherm.affinity_l_per_mg * c_mg_per_l.max(0.0);
    isotherm.capacity_mg_per_g * k_c / (1.0 + k_c)
}

/// The equilibrium split: **milligrams** of sorbate left in solution —
/// a MASS, not a concentration — given the total present and the carbon
/// available.
///
/// The distinction is not pedantry. The bisection below solves for `C` in
/// mg per litre, and an earlier draft returned that number to a caller
/// that subtracted it from a mass. With a hundred millilitres in the
/// beaker the two differ by exactly a factor of ten, which is small
/// enough to look plausible in one test and large enough that a saturated
/// carbon computed a NEGATIVE loading and silently adsorbed nothing at
/// all. The unit is in the name, in this sentence, and in a test.
///
/// `f(C) = C·V + q(C)·m − total` is strictly increasing in `C` and
/// changes sign between 0 and `total/V`, so bisection finds the root
/// without a derivative and cannot diverge. Fifty halvings take the
/// bracket below a part in 10^15 of its width, which is far finer than
/// either curated parameter deserves.
fn dissolved_mg_at_equilibrium(isotherm: &Isotherm, total_mg: f64, litres: f64, grams: f64) -> f64 {
    if litres <= 0.0 {
        return 0.0;
    }
    let residual = |c: f64| c * litres + langmuir(isotherm, c) * grams - total_mg;
    let (mut low, mut high) = (0.0, total_mg / litres);
    // Only reachable with no sorbent at all, where `q(C)·m` is zero and
    // the balance is met exactly at the top of the bracket: everything
    // stays in solution.
    if residual(high) <= 0.0 {
        return total_mg;
    }
    for _ in 0..50 {
        let mid = 0.5 * (low + high);
        if residual(mid) > 0.0 {
            high = mid;
        } else {
            low = mid;
        }
    }
    0.5 * (low + high) * litres
}

/// Bring every curated pair in this vessel to its isotherm, moving the
/// difference between the solution and the bound ledger.
pub fn equilibrate(vessel: &mut Vessel) -> Vec<Event> {
    let mut events = Vec::new();
    let litres = vessel.solvent_volume().0;
    for isotherm in ISOTHERMS {
        let sorbate_id = SpeciesId::new(isotherm.sorbate);
        let Some(sorbate) = species::lookup(&sorbate_id) else {
            continue;
        };
        let grams = sorbent_grams(vessel, isotherm.sorbent);
        let total_moles = total_sorbate(vessel, isotherm.sorbate);
        if total_moles <= 0.0 {
            continue;
        }
        let total_mg = total_moles * sorbate.molar_mass * 1_000.0;
        // No carbon, or no water for the dye to be in: everything the
        // ledger holds is released, everything dissolved stays dissolved.
        let bound_target_mg = if grams <= 0.0 || litres <= 0.0 {
            // With no liquid there is nothing to desorb INTO, so what is
            // already held stays held; with no carbon there is nothing to
            // hold it and it all returns.
            if grams <= 0.0 {
                0.0
            } else {
                vessel.adsorbed_moles(&sorbate_id).0 * sorbate.molar_mass * 1_000.0
            }
        } else {
            let dissolved_mg = dissolved_mg_at_equilibrium(isotherm, total_mg, litres, grams);
            (total_mg - dissolved_mg).max(0.0)
        };
        let bound_target = bound_target_mg / (sorbate.molar_mass * 1_000.0);
        let bound_now = vessel.adsorbed_moles(&sorbate_id).0;
        let delta = bound_target - bound_now;
        if !material_move(delta, total_moles) {
            continue;
        }
        if delta > 0.0 {
            let taken = vessel.withdraw(&sorbate_id, Moles(delta));
            if taken.0 <= 0.0 {
                continue;
            }
            bind(vessel, isotherm.sorbent, &sorbate_id, taken.0);
        } else {
            let released = release(vessel, isotherm.sorbent, &sorbate_id, -delta);
            if released <= 0.0 {
                continue;
            }
            vessel.deposit(sorbate_id.clone(), Moles(released), Phase::Aqueous);
        }
        vessel.resolved.invalidate();
        // Matter moved above; only the announcement is gated by what a
        // balance could see.
        if delta.abs() * sorbate.molar_mass * 1_000.0 < OBSERVABLE_MG {
            continue;
        }
        let held = vessel.adsorbed_moles(&sorbate_id).0;
        events.push(Event::Adsorbed {
            vessel: vessel.id,
            sorbate: sorbate_id.clone(),
            sorbent: SpeciesId::new(isotherm.sorbent),
            held: Moles(held),
            loading_mg_per_g: if grams > 0.0 {
                held * sorbate.molar_mass * 1_000.0 / grams
            } else {
                0.0
            },
            still_dissolved: vessel.moles_of(&sorbate_id),
            boundary: isotherm.boundary.to_string(),
        });
    }
    events
}

fn bind(vessel: &mut Vessel, sorbent: &str, sorbate: &SpeciesId, moles: f64) {
    let sorbent_id = SpeciesId::new(sorbent);
    if let Some(entry) = vessel
        .adsorbed
        .iter_mut()
        .find(|entry| entry.sorbent == sorbent_id && &entry.sorbate == sorbate)
    {
        entry.moles = Moles(entry.moles.0 + moles);
    } else {
        vessel.adsorbed.push(AdsorbedAmount {
            sorbent: sorbent_id,
            sorbate: sorbate.clone(),
            moles: Moles(moles),
        });
    }
}

fn release(vessel: &mut Vessel, sorbent: &str, sorbate: &SpeciesId, moles: f64) -> f64 {
    let sorbent_id = SpeciesId::new(sorbent);
    let mut released = 0.0;
    for entry in vessel.adsorbed.iter_mut() {
        if entry.sorbent == sorbent_id && &entry.sorbate == sorbate {
            let take = entry.moles.0.min(moles - released);
            entry.moles = Moles(entry.moles.0 - take);
            released += take;
        }
    }
    vessel.adsorbed.retain(|entry| entry.moles.0 > 1e-15);
    released
}

/// Whether any curated pair in this vessel is away from its isotherm.
pub fn applies(vessel: &Vessel) -> bool {
    let litres = vessel.solvent_volume().0;
    ISOTHERMS.iter().any(|isotherm| {
        let Some(sorbate) = species::lookup(&SpeciesId::new(isotherm.sorbate)) else {
            return false;
        };
        let grams = sorbent_grams(vessel, isotherm.sorbent);
        let total = total_sorbate(vessel, isotherm.sorbate);
        if total <= 0.0 {
            return false;
        }
        let bound_now_mg = vessel.adsorbed_moles(&SpeciesId::new(isotherm.sorbate)).0
            * sorbate.molar_mass
            * 1_000.0;
        // The sorbent has gone — poured into another vessel, or consumed
        // by something else. What it was holding has nothing to hold it,
        // so this rung has work to do even though no adsorption can
        // happen: it has to give the dye back.
        if grams <= 0.0 {
            return material_move(bound_now_mg, total * sorbate.molar_mass * 1_000.0);
        }
        if litres <= 0.0 {
            return false;
        }
        let total_mg = total * sorbate.molar_mass * 1_000.0;
        let bound_target_mg =
            total_mg - dissolved_mg_at_equilibrium(isotherm, total_mg, litres, grams);
        material_move(bound_target_mg - bound_now_mg, total_mg)
    })
}

/// The solver rung. Registered after the aqueous tail, for a reason worth
/// stating: PHREEQC's readback rebuilds `contents` and re-dissolves any
/// `dissolves_without_speciation` solid it finds there, so a rung that
/// moved the dye before the tail ran would have its work undone every
/// step. Running after it, the bound ledger is a field the tail does not
/// touch.
#[derive(Debug, Default, Clone, Copy)]
pub struct AdsorptionEquilibrator;

impl Equilibrator for AdsorptionEquilibrator {
    fn name(&self) -> &'static str {
        "adsorption"
    }

    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Computed
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        applies(vessel)
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        Ok(equilibrate(vessel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The unit bug, pinned. `dissolved_mg_at_equilibrium` returns a MASS,
    /// and the arithmetic that proves it is the mass balance itself: what
    /// is left in solution plus what is on the carbon must be what went
    /// in. A function returning the CONCENTRATION would fail this by
    /// exactly the reciprocal of the volume, which is how the defect hid.
    #[test]
    fn the_split_is_a_mass_and_closes_the_balance() {
        let isotherm = &ISOTHERMS[0];
        let total_mg = 327.334;
        let litres = 0.1;
        for grams in [0.1, 1.0, 5.0, 50.0] {
            let dissolved = dissolved_mg_at_equilibrium(isotherm, total_mg, litres, grams);
            assert!(
                (0.0..=total_mg).contains(&dissolved),
                "{grams} g: {dissolved} mg dissolved out of {total_mg} mg"
            );
            let bound = total_mg - dissolved;
            let concentration = dissolved / litres;
            assert!(
                (bound - langmuir(isotherm, concentration) * grams).abs() < 1e-6,
                "{grams} g: {bound} mg held is not the isotherm's own q({concentration}) x m"
            );
        }
    }

    /// More carbon holds more, and the monolayer is a ceiling.
    #[test]
    fn the_isotherm_is_monotone_and_capped() {
        let isotherm = &ISOTHERMS[0];
        let (total_mg, litres) = (327.334, 0.1);
        let mut previous = f64::INFINITY;
        for grams in [0.1, 0.5, 1.0, 5.0] {
            let dissolved = dissolved_mg_at_equilibrium(isotherm, total_mg, litres, grams);
            assert!(dissolved < previous, "{grams} g left {dissolved} mg");
            previous = dissolved;
            let loading = (total_mg - dissolved) / grams;
            assert!(
                loading <= isotherm.capacity_mg_per_g,
                "{grams} g: {loading} mg/g is over the monolayer"
            );
        }
    }

    /// No carbon is not an edge case to be caught downstream: the split
    /// itself has to say that all of it stays in the water.
    #[test]
    fn with_no_sorbent_everything_stays_dissolved() {
        let isotherm = &ISOTHERMS[0];
        assert_eq!(
            dissolved_mg_at_equilibrium(isotherm, 327.334, 0.1, 0.0),
            327.334
        );
    }
}
