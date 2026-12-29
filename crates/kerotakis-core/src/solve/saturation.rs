//! Solubility limits, common-ion saturation capacity, and solid/liquid rephasing.

use super::state::SOLVENT;
use super::*;

/// Times saturation past which a solution crystallises in an ordinary
/// beaker without a seed. An editorial bound, not a nucleation rate: hot
/// sugar syrup cooled to room temperature stays below it (2.4) and waits
/// for its string, while borax or benzoic acid cooled from the boil is far
/// above it and comes out by itself, as it does in every kitchen and
/// school laboratory.
const UNSEEDED_LIMIT: f64 = 3.0;

/// KID-7: which way a saturated solute is moving, and whether it is stuck.
#[derive(Debug, Clone, PartialEq)]
pub enum SaturationMove {
    /// Solid going into solution: there is room for it.
    Dissolve(SpeciesId, Moles),
    /// Solution coming back out onto a seed: the water can no longer hold it
    /// and there is already a crystal of the same solute for it to grow on.
    Crystallise(SpeciesId, Moles),
    /// More in solution than the water can hold, and nothing to build on.
    ///
    /// This is not an error and not a rounding artefact: it is the state a
    /// cooled sugar syrup is actually in, and the reason rock candy needs a
    /// string. Reported rather than silently precipitated, because
    /// precipitating it would erase the experiment.
    Supersaturated {
        species: SpeciesId,
        dissolved: Moles,
        capacity: Moles,
    },
    /// A bounded LIQUID past its solubility: the excess is its own liquid
    /// layer again (bromine under bromine water). Liquids do not
    /// supersaturate, so this is bookkeeping, not an event.
    Separate(SpeciesId, Moles),
}

/// Reviewed solubility, mol/L, above which what a salt of a metal and an
/// oxyanion has already put into solution is counted against its capacity.
const OXYSALT_LEDGER_MOLAR: f64 = 0.25;

/// How much of a salt such as `K2Cr2O7` or `KMnO4` stands dissolved as its
/// ions: the scarcer of its cation and of the central element of its anion,
/// each per formula unit. The anion's element is counted in every dissolved
/// oxyanion that holds it in the salt's own oxidation state, because the
/// solution turns part of a dichromate into chromate and hydrogen chromate
/// and that part still came from the salt. `None` where the formula is not
/// one metal, one other element and oxygen, or where neither is dissolved.
fn dissolved_oxysalt_moles(vessel: &Vessel, salt: &crate::stoich::Formula) -> Option<f64> {
    if salt.charge != 0.0 || salt.counts.len() != 3 || !salt.counts.contains_key("O") {
        return None;
    }
    let dissolved: Vec<(crate::stoich::Formula, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > 0.0)
        .filter_map(|p| {
            let data = species::lookup(&p.species)?;
            let ion = crate::stoich::parse_formula(data.formula).ok()?;
            (ion.charge != 0.0).then_some((ion, p.moles.0))
        })
        .collect();
    let (cation, charge) = salt.counts.keys().filter(|el| *el != "O").find_map(|el| {
        dissolved
            .iter()
            .find(|(ion, _)| {
                ion.charge > 0.0 && ion.counts.len() == 1 && ion.counts.get(el) == Some(&1.0)
            })
            .map(|(ion, _)| (el.clone(), ion.charge))
    })?;
    let central = salt
        .counts
        .keys()
        .find(|el| *el != "O" && **el != cation)?
        .clone();
    let state = (2.0 * salt.counts["O"] - charge * salt.counts[&cation]) / salt.counts[&central];
    let of =
        |formula: &crate::stoich::Formula, el: &str| formula.counts.get(el).copied().unwrap_or(0.0);
    let metal: f64 = dissolved
        .iter()
        .filter(|(ion, _)| ion.counts.len() == 1)
        .map(|(ion, n)| of(ion, &cation) * n)
        .sum();
    let anion: f64 = dissolved
        .iter()
        .filter(|(ion, _)| {
            let n = of(ion, &central);
            n > 0.0
                && of(ion, "O") > 0.0
                && ((ion.charge + 2.0 * of(ion, "O") - of(ion, "H")) / n - state).abs() < 1e-9
        })
        .map(|(ion, n)| of(ion, &central) * n)
        .sum();
    (anion > 0.0).then(|| (metal / salt.counts[&cation]).min(anion / salt.counts[&central]))
}

/// The pure-water saturation point, re-read as a solubility product and
/// answered in the solution the beaker actually holds.
///
/// **#699's finding, and the sharper half of it.**
/// `aqueous_solubility_g_per_100_ml` is a saturation point somebody
/// measured **in pure water**. [`saturation_moves`] read it as a fixed
/// capacity and knew nothing else about the beaker, so a solid dissolved
/// the same amount whatever was already in solution. Magnitude was never
/// the problem: `AgCl` at 1.05e-5 mol/L is barely above chalk, and it
/// still broke `codex lint` — *"common-ion-effect: claims 'dissolved:AgCl'
/// does NOT happen, but it did"*. The entry teaches that silver chloride
/// in 0.01 mol/L salt water dissolves nothing a bench could weigh, and the
/// cap dissolved it anyway, because it could not see the chloride.
///
/// For a salt of two monatomic ions the pure-water number IS a solubility
/// product in disguise. `Ksp = Π (ν_i · s0)^ν_i` from the measurement
/// itself, and the amount that can still dissolve into a solution already
/// holding those ions is the `s` that satisfies
/// `Π (c_i + ν_i · s)^ν_i = Ksp`. Nothing is curated and no constant is
/// introduced: the same reviewed figure answers both questions.
///
/// **Deliberately narrow.** Only `MₐXᵦ` where both elements appear in the
/// vessel's own solution as monatomic ions — silver chloride, halite,
/// sylvite. A polyatomic anion (carbonate, sulfate, hydroxide) cannot have
/// its product reconstructed from one mass figure without assuming which
/// species carries it, and guessing that is how a beaker of vinegar would
/// have suppressed chalk on the carbon in the acetate. Those keep the
/// pure-water cap they have always had, which is where nothing is
/// reported broken. Under-suppressing is today's behaviour; over-
/// suppressing would be a new invention.
///
/// `None` where the rule does not apply, and the caller keeps the
/// pure-water capacity.
fn common_ion_capacity(
    vessel: &Vessel,
    formula: &str,
    pure_water_moles: f64,
    litres: f64,
) -> Option<f64> {
    if litres <= 0.0 || pure_water_moles <= 0.0 {
        return None;
    }
    let parsed = crate::stoich::parse_formula(formula).ok()?;
    if let Some(dissolved) = dissolved_oxysalt_moles(vessel, &parsed) {
        // Only for a concentrated solution, where the salt's own ions are
        // the bulk of what is dissolved. The sparingly soluble oxysalts are
        // the aqueous engine's, by their solubility products.
        if pure_water_moles / litres > OXYSALT_LEDGER_MOLAR {
            return Some((pure_water_moles - dissolved).max(0.0));
        }
    }
    if parsed.charge != 0.0 || parsed.counts.len() != 2 {
        return None;
    }
    let stoichiometry: Vec<(String, f64)> = parsed
        .counts
        .iter()
        .map(|(el, n)| (el.clone(), *n))
        .collect();
    if stoichiometry
        .iter()
        .any(|(el, n)| el == "H" || el == "O" || *n <= 0.0)
    {
        return None;
    }
    // What the vessel already holds of each of those elements, counted
    // only where a MONATOMIC ion carries it. Acetate carries carbon and is
    // not carbonate; ammonium carries nitrogen and is not nitrate. An ion
    // that is one atom cannot be mistaken for another salt's anion.
    let present = |element: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|portion| portion.phase == Phase::Aqueous)
            .filter_map(|portion| {
                let data = species::lookup(&portion.species)?;
                let ion = crate::stoich::parse_formula(data.formula).ok()?;
                (ion.charge != 0.0 && ion.counts.len() == 1 && ion.counts.contains_key(element))
                    .then(|| portion.moles.0 * ion.counts.get(element).copied().unwrap_or(0.0))
            })
            .sum()
    };
    let concentrations: Vec<f64> = stoichiometry
        .iter()
        .map(|(el, _)| present(el) / litres)
        .collect();
    if concentrations.iter().all(|c| *c <= 0.0) {
        return None;
    }
    let s0 = pure_water_moles / litres;
    let product = |s: f64| -> f64 {
        stoichiometry
            .iter()
            .zip(concentrations.iter())
            .map(|((_, nu), c)| (c + nu * s).powf(*nu))
            .product::<f64>()
    };
    let ksp = stoichiometry
        .iter()
        .map(|(_, nu)| (nu * s0).powf(*nu))
        .product::<f64>();
    if product(0.0) >= ksp {
        return Some(0.0);
    }
    if product(s0) <= ksp {
        return None;
    }
    // Monotone in `s`, so bisection converges and cannot pick a root that
    // is not there.
    let (mut lo, mut hi) = (0.0f64, s0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if product(mid) < ksp {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi) * litres)
}

/// The phase a bounded solute's undissolved part sits in: its own liquid
/// for a species whose standard phase is liquid (bromine), else solid.
pub fn undissolved_phase(data: &species::SpeciesData) -> Phase {
    if data.standard_phase == Phase::Liquid {
        Phase::Liquid
    } else {
        Phase::Solid
    }
}

pub(super) fn undissolved_phase_of(solute: &SpeciesId) -> Phase {
    species::lookup(solute)
        .map(undissolved_phase)
        .unwrap_or(Phase::Solid)
}

/// What the saturation limit says about every solute with a reviewed one.
///
/// Before KID-7 this answered one question — how much more will dissolve —
/// against a single room-temperature number. That made hot water hold no
/// more sugar than cold water, so the one thing every crystal experiment is
/// run to show could not happen. It now reads the limit at the vessel's own
/// temperature and answers in both directions.
pub fn saturation_moves(vessel: &Vessel) -> Vec<SaturationMove> {
    // Ice, crystals and solution of a cold brine are settled together.
    if crate::cold_brine::owns(vessel) {
        return Vec::new();
    }
    let water_moles = vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Liquid)
        .map(|portion| portion.moles.0)
        .sum::<f64>();
    if water_moles <= 0.0 {
        return Vec::new();
    }
    let water_ml = species::lookup_key(SOLVENT)
        .map(|water| water.liters_from_moles(Moles(water_moles)).0 * 1000.0)
        .unwrap_or(0.0);
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for portion in &vessel.contents {
        if !matches!(portion.phase, Phase::Solid | Phase::Liquid | Phase::Aqueous) {
            continue;
        }
        let Some(data) = species::lookup(&portion.species) else {
            continue;
        };
        // The undissolved phase is the species' own condensed phase: a
        // bounded LIQUID (bromine) dissolves from its liquid layer up to
        // its reviewed solubility exactly as a bounded solid does.
        let undissolved = undissolved_phase(data);
        if portion.phase == Phase::Liquid && undissolved != Phase::Liquid {
            continue;
        }
        if !seen.insert(portion.species.clone()) {
            continue;
        }
        // A salt with a measured curve is booked by its ions, and the engine
        // that takes it apart asks that curve itself.
        if crate::solubility::held_by_the_engine(&portion.species.0) {
            continue;
        }
        // Beside ice and its own solution a salt rests: a limit at the
        // temperature that a dose of cold left for the moment is not one.
        if crate::cryohydrate::holds_solid(vessel, &portion.species.0) {
            continue;
        }
        let Some(limit) = data.aqueous_solubility_at(vessel.temperature.0) else {
            continue;
        };
        if limit <= 0.0 {
            // A zero-solubility polymer or solid has no saturation claim to
            // make about a dispersed aqueous portion (gelatinised starch);
            // reporting it as supersaturated against 0 mol is false precision.
            continue;
        }
        let amount = |phase: Phase| {
            vessel
                .contents
                .iter()
                .filter(|p| p.species == portion.species && p.phase == phase)
                .map(|p| p.moles.0)
                .sum::<f64>()
        };
        // Lumps dissolve over time and take no part in an instant move.
        let solid =
            amount(undissolved) - crate::mineral_rate::held_moles(vessel, &portion.species.0);
        let curve = crate::crystallisation::curve_for(&portion.species.0)
            .filter(|curve| curve.runtime_admitted);
        let aqueous = match curve {
            Some(curve) => crate::crystallisation::dissolved_moles(vessel, curve),
            None => amount(Phase::Aqueous),
        };
        let pure_water_capacity = if curve.is_some()
            && crate::thermal_chemistry::teaching_solubility_g_per_100_ml(
                &portion.species.0,
                vessel.temperature.0,
            )
            .is_some()
        {
            // The teaching curve is stated per 100 g water like every
            // solubility curve in `crystallisation`; use the same water mass
            // so the saturation ledger and the cooling solver agree.
            let water_g = water_moles * crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
            limit * water_g / 100.0 / data.molar_mass
        } else {
            limit * water_ml / 100.0 / data.molar_mass
        };
        // The same reviewed figure, answered in THIS solution rather than
        // in the pure water it was measured in.
        let capacity =
            match common_ion_capacity(vessel, data.formula, pure_water_capacity, water_ml / 1000.0)
            {
                // Suppressed below what a beaker could show. The bench has
                // nothing to claim and says nothing: a `Dissolved` event for
                // eleven nanomoles is the false precision `codex lint` caught,
                // and the honesty pass already has the sentence for a solid
                // that is sitting there. Note that this floor is only ever
                // reached by SUPPRESSION — in pure water `None` comes back and
                // the pure-water capacity stands however small it is, so the
                // traces #699 shipped (magnesium hydroxide, cupric oxide) are
                // untouched.
                Some(suppressed) if suppressed < crate::OBSERVABLE_MOLES => continue,
                Some(suppressed) => suppressed,
                None => pure_water_capacity,
            };
        // Iodine in iodide solution: the triiodide-enhanced capacity, the
        // same figure `starch_iodine::iodine_to_dissolve` dissolves to. A
        // liquid layer above the water holds its share of any solute it has a
        // coefficient for beside water that is saturated with it.
        let capacity = if portion.species.0 == "I2" {
            crate::iodine_chemistry::enhanced_capacity(vessel, capacity, water_ml / 1000.0)
        } else {
            capacity * (1.0 + crate::layers::capacity_ratio(vessel, &portion.species))
        };
        if aqueous > capacity + 1e-12 && undissolved == Phase::Liquid {
            // A liquid does not supersaturate: the excess is its own layer.
            out.push(SaturationMove::Separate(
                portion.species.clone(),
                Moles(aqueous - capacity),
            ));
            continue;
        }
        if aqueous > capacity + 1e-12 {
            // A seed is a crystal of the same solute already in the vessel.
            // Without one the solution stays where it is and says so; with
            // one it grows, which is the whole of rock candy. Far enough
            // past its limit it needs no crystal: dust and glass will do.
            if solid > 1e-12 || aqueous > UNSEEDED_LIMIT * capacity {
                out.push(SaturationMove::Crystallise(
                    portion.species.clone(),
                    Moles(aqueous - capacity),
                ));
            } else {
                out.push(SaturationMove::Supersaturated {
                    species: portion.species.clone(),
                    dissolved: Moles(aqueous),
                    capacity: Moles(capacity),
                });
            }
            continue;
        }
        let mut dissolves = solid.min((capacity - aqueous).max(0.0));
        // What its own chill would push out again never goes in.
        if let Some(curve) = curve {
            if let Some(room) =
                crate::crystallisation::dissolvable_moles_chilled(vessel, curve.salt, solid)
            {
                dissolves = dissolves.min(room);
            }
        } else if dissolves > 1e-15 {
            dissolves = crate::crystallisation::dissolving_until_chilled(
                vessel,
                data.key,
                dissolves,
                |kelvin, moles| {
                    data.aqueous_solubility_at(kelvin)
                        .is_some_and(|then| aqueous + moles <= capacity * then / limit)
                },
            );
        }
        if dissolves > 1e-15 {
            out.push(SaturationMove::Dissolve(
                portion.species.clone(),
                Moles(dissolves),
            ));
        }
    }
    out
}

/// Moles of `species` the vessel's liquid water could still dissolve, up to
/// the species' reviewed aqueous solubility (pure-water capacity; iodine
/// takes its triiodide-enhanced capacity, as in [`saturation_moves`]).
/// Zero without liquid water or without a reviewed solubility row, so a
/// product with no row keeps its own phase exactly as before.
///
/// A reaction that MAKES a bounded condensed product in water uses this to
/// book what dissolves as dissolved at birth: 1 mmol of bromine displaced
/// into 50 mL of water (capacity 33.6 g/L, HSDB) is bromine water, not a
/// separate liquid layer (2026-12-01 sweep, D7).
pub(crate) fn aqueous_room(vessel: &Vessel, species: &SpeciesId) -> f64 {
    let water_moles = vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Liquid)
        .map(|portion| portion.moles.0)
        .sum::<f64>();
    if water_moles <= 0.0 {
        return 0.0;
    }
    let Some(data) = species::lookup(species) else {
        return 0.0;
    };
    let Some(limit) = data.aqueous_solubility_at(vessel.temperature.0) else {
        return 0.0;
    };
    let water_ml = species::lookup_key(SOLVENT)
        .map(|water| water.liters_from_moles(Moles(water_moles)).0 * 1000.0)
        .unwrap_or(0.0);
    let pure = limit * water_ml / 100.0 / data.molar_mass;
    let capacity = if species.0 == "I2" {
        crate::iodine_chemistry::enhanced_capacity(vessel, pure, water_ml / 1000.0)
    } else {
        pure * (1.0 + crate::layers::capacity_ratio(vessel, species))
    };
    let dissolved = vessel
        .contents
        .iter()
        .filter(|portion| &portion.species == species && portion.phase == Phase::Aqueous)
        .map(|portion| portion.moles.0)
        .sum::<f64>();
    (capacity - dissolved).max(0.0)
}

pub(super) fn rephase_lots(vessel: &mut Vessel, species: &SpeciesId, moles: Moles) {
    let mut remaining = moles.0;
    let mut split = Vec::new();
    for lot in vessel.lots.iter_mut().filter(|lot| {
        // A lump gives up solid only through `mineral_rate`, which has
        // already charged its lot for it.
        lot.species == *species && lot.phase == Phase::Solid && !crate::mineral_rate::is_lump(lot)
    }) {
        if remaining <= 1e-15 {
            break;
        }
        let moved = remaining.min(lot.moles.0);
        remaining -= moved;
        if moved >= lot.moles.0 - 1e-15 {
            lot.phase = Phase::Aqueous;
            lot.suspended_fraction = None;
        } else {
            lot.moles.0 -= moved;
            let mut aqueous = lot.clone();
            aqueous.moles = Moles(moved);
            aqueous.phase = Phase::Aqueous;
            aqueous.suspended_fraction = None;
            split.push(aqueous);
        }
    }
    vessel.lots.extend(split);
}
