//! Honesty pass: explicit boundary reporting for unmodelled states and regimes.

use super::phase::AT_THE_BOIL_K;
use super::state::SOLVENT;
use super::*;

fn curated_solid_product(species: &SpeciesId) -> bool {
    crate::curated::REACTIONS.iter().any(|r| {
        r.products
            .iter()
            .any(|(key, _, phase)| *key == species.0 && *phase == Phase::Solid)
    })
}

/// The honesty pass, last in every stack: any state no chemistry solver has
/// characterised is said out loud rather than silently ignored or faked.
///
/// A vessel whose `solution` is set was handled by an aqueous solver, so a
/// solid coexisting with liquid there is a real computed state (a
/// precipitate), not a gap.
/// Pairing requirement (CAP-23): this pass stands aside for solids the
/// non-aqueous rung has a curated verdict for, so any stack that
/// carries it must carry `nonaqueous::NonAqueousEquilibrator` earlier —
/// otherwise a covered pair gets neither the verdict nor the apology.
/// All three production stacks and the engine test stack do.
/// The temperature above which the aqueous model is not asked at all.
///
/// The shipped USGS databases express their equilibrium constants as
/// analytic functions of temperature whose fitted ranges end, at the
/// most generous, around 300 °C (PHREEQC v3 manual, description of the
/// -analytic ranges; phreeqc.dat and wateq4f.dat are mostly fitted to
/// 100 °C and extended by those expressions). Invoking the engine
/// beyond that produced raw convergence errors on superheated water
/// (curiosity th-022) — an absence of a model surfacing as a crash.
/// Above this ceiling the aqueous engine stands aside and the honesty
/// pass names the boundary instead.
pub const AQUEOUS_MODEL_CEILING_K: f64 = 573.15;

/// What the SOLVENT'S OWN STATE says about whether this vessel has an
/// aqueous solution to characterise at all.
///
/// PLAN P3s, the last of the four: *"a frozen or boiling vessel is a state
/// the aqueous solver does not model, and must say so rather than keep
/// answering."* The first three items of that cluster gave the bench a
/// state model; this one makes the state model's verdict reach the
/// readouts. Without it the withdrawal is silent, and silence is what the
/// −7.95 °C bug was made of: `StateEquilibrator` clears `vessel.solution`
/// on every transition, `partition` counts only liquid water toward `kgw`,
/// and between them a frozen beaker simply stops having a pH — with no
/// sentence anywhere saying that ice is why.
///
/// Boiling is the case that survived all of that, and it needs the
/// argument spelled out because a boiling solution plainly *has* a pH.
/// What it does not have is a **settled** one. Solvent is leaving the
/// vessel while the reading is taken, so every molality the engine solved
/// for is the molality of a solution that is concentrating as you look at
/// it; PHREEQC was handed a composition that had already changed by the
/// time it answered. The honest report is the transition — the plateau,
/// the elevation, the steam — and not a pH quoted to two decimals off a
/// composition with a stopwatch running on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolventState {
    /// Liquid water below its boiling point, or at rest there with its
    /// chemistry answered: the aqueous engines' home ground, and the only
    /// state that reports a solution.
    Settled,
    /// The solvent is in a state that has no solution to report — ice, or
    /// on the boil — but nothing is dissolved in it anyway, so there is
    /// nothing being withheld and nothing to apologise for.
    ///
    /// This variant is the difference between an honesty pass and a
    /// nagging one. A kettle of pure water at 100 °C is in exactly the
    /// state [`SolventState::Boiling`] describes, and telling its user
    /// that no settled pH is reported for the nothing dissolved in it
    /// would be the "noise dressed as honesty" this module keeps warning
    /// itself about. The `StateChanged` event the boil already emits is
    /// the whole story there.
    Pure,
    /// Every drop of the solvent this vessel holds is ice.
    Frozen,
    /// Liquid solvent standing at or above its own (colligatively shifted,
    /// pressure-shifted) boiling point.
    Boiling,
    /// No solvent here.
    ///
    /// Deliberately **not** "the solvent boiled away and left its ions
    /// stranded", though that state exists and is worth naming. A vessel
    /// holding aqueous-filed matter and no water looks identical to one
    /// whose solvent left, and is not always the same thing: a kneaded
    /// dough holds its water in the flour matrix and pours none into the
    /// beaker, so a fermentation product filed aqueous beside it would
    /// trip that test with nothing wrong. Naming it safely needs the one
    /// fact a snapshot cannot carry — that the water *left* — so the
    /// claim is made by the two passes that removed it (`evaporate`, and
    /// the boiling branch of [`StateEquilibrator`]) and the sentence they
    /// share is [`stranded_solutes`].
    Absent,
}

impl SolventState {
    /// The sentence the bench owes a reader, and the cause to file it
    /// under. `None` where there is nothing to apologise for.
    ///
    pub fn boundary(self) -> Option<(Phrase, crate::ops::NotModelledCause)> {
        match self {
            Self::Settled | Self::Pure | Self::Absent => None,
            Self::Frozen => Some((
                Phrase::bare(
                    "not-modeled.ice-is-not-a-solution",
                    "the water in this vessel is ice, and ice is not a solution: pH, ionic strength and speciation all describe particles dissolved in a liquid, so none of them is reported while the solvent is frozen",
                ),
                crate::ops::NotModelledCause::NoSolution,
            )),
            Self::Boiling => Some((
                Phrase::bare(
                    "not-modeled.boiling-is-not-settled",
                    "the water is at the boil and leaving as steam, so what is dissolved in the rest is concentrating while you look at it: this bench reports the transition rather than a settled pH for a composition that is still changing",
                ),
                crate::ops::NotModelledCause::ModelBoundary,
            )),
        }
    }
}

/// Read the solvent's state off a vessel.
///
/// The boiling test uses the vessel's OWN transition — [`vessel_transitions`],
/// the same call `StateEquilibrator` makes — rather than 373.15 K, so a
/// pressure cooker and a salted pan are judged on their own plateau and a
/// flask under vacuum is called boiling at 60 °C when it really is.
pub fn solvent_state(vessel: &Vessel) -> SolventState {
    let solvent = SpeciesId::new(SOLVENT);
    let mut liquid = 0.0;
    let mut ice = 0.0;
    let mut dissolved = false;
    for p in &vessel.contents {
        if p.species == solvent {
            match p.phase {
                Phase::Liquid | Phase::Aqueous => liquid += p.moles.0,
                Phase::Solid => ice += p.moles.0,
                Phase::Gas => {}
            }
        } else if p.phase == Phase::Aqueous {
            dissolved = true;
        }
    }
    // Is there anything here whose pH, ionic strength or speciation a
    // reader could be waiting for? A standing `solution` counts even when
    // no portion is filed aqueous, because that is the answer being
    // withheld.
    // Nor is it another matter that the salt came out with the ice.
    let characterisable =
        dissolved || vessel.solution.is_some() || crate::cryohydrate::is_frozen_solid(vessel);
    if liquid > crate::OBSERVABLE_MOLES {
        // At or above the plateau. The settle in `StateEquilibrator` puts
        // a boiling vessel EXACTLY on `boiling_k`, so this has to admit
        // equality or the state it just computed would not be readable.
        let (t, _) = vessel_transitions(vessel);
        // A SEALED vessel at its own raised boiling point is not this
        // case, and the distinction is the whole argument rather than a
        // detail. What disqualifies an open beaker on the boil is that it
        // is losing mass to the room while the reading is taken, so the
        // aqueous engine — which solves a closed system — was handed a
        // composition that had already changed. Under a lid the steam
        // stays, the pressure it raises lifts the boiling point until the
        // two agree, and liquid and vapour at coexistence in a closed
        // vessel is an equilibrium the engine is entitled to solve. It
        // keeps its pH.
        //
        // Nor is an open one whose heat is spent: what the steam left was
        // asked again (`settle_after_boiling`), the boil withdrew the answer
        // before it, and an answer that stands belongs to what is there.
        let answered =
            vessel.solution.is_some() && vessel.temperature.0 <= t.boiling_k + 2.0 * AT_THE_BOIL_K;
        if answered {
            return SolventState::Settled;
        }
        if vessel.temperature.0 >= t.boiling_k - 1e-9 && !vessel.owns_headspace_gas() {
            return if characterisable {
                SolventState::Boiling
            } else {
                SolventState::Pure
            };
        }
        return SolventState::Settled;
    }
    if ice > crate::OBSERVABLE_MOLES {
        return if characterisable {
            SolventState::Frozen
        } else {
            SolventState::Pure
        };
    }
    SolventState::Absent
}

/// The sentence for dissolved matter whose solvent has left, by name.
///
/// Shared by the two passes entitled to say it — `evaporate`, and the
/// boiling branch of [`StateEquilibrator`] — so that a beaker taken to
/// dryness by a burner gets the same words as one dried on a hotplate.
/// Which verb reached the state is not the reader's problem; that it is a
/// state no beaker can be in is.
pub fn stranded_solutes(names: &[&str]) -> Phrase {
    Phrase::new(
        "not-modeled.stranded-solutes",
        "the last of the water is gone and {names} are still shown as dissolved, \
         which is not a state a beaker can be in. What they crystallise into \
         is not decidable from the ions alone, so the bench will not guess at \
         the solids",
        vec![(
            // The reader's list grammar, not an English comma: these are
            // registry display names, so each one is a TERM the catalogue
            // can answer and the join between them is two catalogue rows
            // rather than a `", "` in the Rust.
            "names".to_string(),
            Slot::terms("species", names.iter().copied()),
        )],
    )
}

/// A solid portion of a substance that is a liquid at standard conditions,
/// standing below its curated melting point: frozen, not unreacted.
fn frozen_liquid(vessel: &Vessel, species: &SpeciesId) -> bool {
    species::lookup(species).is_some_and(|data| {
        data.standard_phase == Phase::Liquid
            && data
                .transitions
                .and_then(|t| t.melting_reading())
                .is_some_and(|(melting_k, _)| vessel.temperature.0 < melting_k)
    })
}

/// Is the only liquid in this vessel the solid's own melt?
///
/// Copper(I) oxide half-melted at 1517 K is one substance in two states,
/// and "copper(I) oxide in contact with liquid: no wired solver models
/// this dissolution" read it as a solid sitting in a solvent (sweep D,
/// G-D2, 2026-12-02). A melt of the same species is not a medium the
/// solid could dissolve in; the melting route already placed both.
fn only_own_melt(vessel: &Vessel, species: &SpeciesId) -> bool {
    let mut any = false;
    for p in &vessel.contents {
        let liquid =
            p.phase == Phase::Liquid || (p.phase == Phase::Aqueous && p.species.0 == SOLVENT);
        if !liquid || p.moles.0 <= crate::OBSERVABLE_MOLES {
            continue;
        }
        if &p.species != species {
            return false;
        }
        any = true;
    }
    any
}

/// Is there a liquid here for a solid to be in contact with?
///
/// Not `any(Phase::Liquid | Phase::Aqueous)`, which is what the honesty
/// pass asked until 2026-09-18 and which stays true after the last of the
/// water has left. An AQUEOUS portion is a solute's filing, not a liquid:
/// when a vessel is taken to dryness the solvent portion goes and the
/// solutes keep the phase they were in — [`stranded_solutes`] is the
/// sentence the bench says about exactly that state, *the last of the
/// water is gone and X is still shown as dissolved* — so `any(…)` was
/// reading "there is a liquid here" off matter dissolved in a solvent that
/// had already left. The transcript printed *"Silbernitrat ist mit einer
/// Flüssigkeit in Kontakt"* after it had printed *"das letzte Wasser ist
/// fort"*, about the same vessel, in the same run.
///
/// The medium is therefore measured as a LIQUID — portions filed
/// `Phase::Liquid`, which is water, ethanol, and anything else poured in,
/// plus the solvent itself where a route has filed it aqueous — and
/// measured against [`crate::OBSERVABLE_MOLES`] rather than against zero,
/// so that this pass and [`solvent_state`] read the same beaker. They did
/// not: `solvent_state` has always used that threshold, so a vessel it
/// called `Absent` was one this predicate called wet.
///
/// It gates all three of the pass's per-solid sentences — the insoluble
/// verdict and both unmodelled-dissolution apologies — because all three
/// are claims about a solid meeting a liquid and none of them is true
/// without one.
pub fn liquid_medium_present(vessel: &Vessel) -> bool {
    let solvent = SpeciesId::new(SOLVENT);
    let liquid: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid || (p.phase == Phase::Aqueous && p.species == solvent))
        .map(|p| p.moles.0)
        .sum();
    liquid > crate::OBSERVABLE_MOLES
}

/// How much of `species` is standing in this vessel in any phase but solid.
///
/// The evidence behind the words *it is still all there*, which until
/// 2026-09-18 were not evidence-based at all: they were the tail of a
/// sentence read out of the solubility table, and a table cannot know what
/// the solve that just ran did with the lump. The transcript that found it
/// printed *0.000001 mol chalk dissolved* and *chalk … is still all there*
/// one line apart, about the same chalk, because [`saturation_moves`] had
/// moved a micromole of it into the aqueous compartment on the reviewed
/// limit — the very limit the sentence beside it was quoting.
///
/// Any phase but solid, rather than the aqueous one alone: what the clause
/// claims is that the SOLID is undiminished, and a portion that has melted
/// or sublimed is as absent from it as one that has dissolved.
fn outside_the_solid(vessel: &Vessel, species: &SpeciesId) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| &p.species == species && p.phase != Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

/// The verdict on a solid whose reviewed solubility is below what a beaker
/// could show — in the words the vessel supports, not the table's.
///
/// Both facts in the transcript were true and both are worth saying: chalk
/// really is practically insoluble, AND a measurable trace of it really did
/// go into solution. Only the clause claiming the lump was untouched was
/// false, and it was false because it was asserted rather than checked. So
/// the check is made here and it picks the sentence.
///
/// **Two keys and not one interpolated clause**, which matters to #667's
/// repetition suppression rather than to the reader: that mechanism holds
/// what STANDS and compares [`Phrase::shape`], and a shape carries the key
/// and the slot kinds. Two keys are two shapes, so the step on which a
/// trace first goes into solution is a change in what is standing and is
/// announced, and the steps after it are an echo and are not.
///
/// **And no amount in the sentence**, deliberately, for the other half of
/// the same mechanism: `Slot::Number` is `#` in a shape, so a sentence
/// carrying a moving measurement would stand while its number went stale.
/// How MUCH went is `Event::Dissolved`'s sentence, which fires on the step
/// it happens; this one is about the standing state of the solid.
/// A reviewed solubility, printed so it is still a number.
///
/// This said `{limit:.4}`, and four decimals is enough for chalk's 0.0013
/// and for nothing sparingly soluble. Every value the 2026-09-21 sourcing
/// pass added lands under it: silver chloride's 0.00015049, barium
/// sulfate's 0.00024739, copper(II) oxide's 0.0000199 and iron(III)
/// hydroxide's 0.0000151 all rendered as **"0.0000 g per 100 mL"** — a
/// sentence citing a measurement and then printing zero, which reads as
/// the engine having no figure rather than having a very small one.
/// Thirteen golden lines said it before any of those arrived, because
/// sulfur already did.
///
/// Two significant figures instead, with the decimals that takes. Two
/// because that is what the underlying measurements carry — Almkvist
/// published 0.155 and 0.146 mg/L and took their mean — and printing more
/// would claim precision nobody measured.
///
/// **Never fewer than four decimals**, though, which the first draft of
/// this got wrong: two significant figures alone turns slaked lime's
/// 0.15633 into "0.16" and gypsum's 0.25395 into "0.25", so a fix for
/// values that printed as nothing would have coarsened every value that
/// printed correctly. The floor keeps those at 0.1563 and 0.2540, exactly
/// as before. Anything at or above a gram keeps the plain two-decimal
/// form a reader expects.
pub(super) fn significant_grams(limit: f64) -> String {
    if !limit.is_finite() || limit <= 0.0 {
        return "0".to_string();
    }
    if limit >= 1.0 {
        return format!("{limit:.2}");
    }
    // The first significant digit sits at this decimal place; keep two of
    // them. Never fewer than the four decimals this printed before, so no
    // value that already read correctly loses a digit: 0.1563 stays
    // 0.1563 rather than becoming 0.16.
    let places = ((-limit.log10().floor()) as usize + 1).max(4);
    format!("{limit:.places$}", places = places.min(12))
}

fn insoluble_verdict(vessel: &Vessel, species: &SpeciesId, name: &str, limit: f64) -> Phrase {
    let slots = || {
        vec![
            ("name".to_string(), Slot::term("species", name)),
            ("limit".to_string(), Slot::number(significant_grams(limit))),
        ]
    };
    if outside_the_solid(vessel, species) > 0.0 {
        Phrase::new(
            "inert.insoluble-in-water-trace-in-solution",
            "{name} hardly dissolves in water: its reviewed solubility is {limit} g per 100 mL, which is below anything a beaker would show. A trace of it is in solution; the rest is still there",
            slots(),
        )
    } else {
        Phrase::new(
            "inert.insoluble-in-water",
            "{name} does not dissolve in water: its reviewed solubility is {limit} g per 100 mL, which is below anything a beaker would show. It is still all there",
            slots(),
        )
    }
}

pub struct HonestyEquilibrator;

/// Two liquids whose mixing nobody's measurement in this lab describes.
fn no_row_for_the_pair(vessel: &Vessel, reason: Phrase) -> Event {
    Event::not_modeled(
        vessel.id,
        crate::ops::NotModelledCause::NotParameterised,
        reason,
    )
}

impl Equilibrator for HonestyEquilibrator {
    fn name(&self) -> &'static str {
        "honesty"
    }

    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Qualitative
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        // Oxidant/reductant pairs no writer prices are said first, before
        // any early return below: a silent unreacted pair reads as
        // "nothing happens" (halogen_redox::unpriced_notes owns the table).
        let mut events = crate::halogen_redox::unpriced_notes(vessel);
        // A dry solid past its decomposition point that no route took
        // apart (sweep D, G-D1): said here, after every route has run.
        events.extend(crate::salt_decomposition::unsourced_decompositions(vessel));
        events.extend(crate::solubility::waiting_for_a_seed(vessel));
        // What the reader was last told about each solid here, and what
        // will be standing when this pass ends. See `Vessel::honesty_said`:
        // these sentences answer the same question every step and used to
        // answer it out loud every step.
        //
        // Taking it leaves the field EMPTY, which is what every early
        // return below wants: a pass that stopped at the solvent's own
        // boundary is not standing over any solid, so the next pass that
        // does reach the loop says its sentences again.
        let previously_said = std::mem::take(&mut vessel.honesty_said);
        // A sentence another pass owns (the displacement wrapper's
        // `metal-outside-series`) is not this pass's to forget: carry it
        // through every return below, or it is news again every step.
        let carried: Vec<String> = previously_said
            .iter()
            .filter(|shape| crate::displacement::owns_sentence(shape))
            .cloned()
            .chain(
                crate::hmix::unmeasured_mixing(vessel)
                    .into_iter()
                    .map(|reason| {
                        let shape = reason.shape();
                        if !previously_said.contains(&shape) {
                            events.push(no_row_for_the_pair(vessel, reason));
                        }
                        shape
                    }),
            )
            .collect();
        vessel.honesty_said.clone_from(&carried);
        let mut standing: Vec<String> = carried;
        // The solvent's own state is asked FIRST, before the "a solution
        // was characterised, so there is no gap" early return below.
        //
        // That order is the whole point. `StateEquilibrator` withdraws
        // `vessel.solution` the moment it freezes or boils anything, but
        // the phase-coupled loop then runs the chemistry again over
        // whatever liquid is left. For ice that answer means nothing, and an
        // early return would let it stand; for a boil whose heat is spent it
        // is the answer (`solvent_state`).
        if let Some(boundary) = crate::nonaqueous::non_water_matrix_boundary(vessel) {
            events.push(boundary);
            return Ok(events);
        }
        if let Some(solution) = &vessel.solution {
            if solution.ph.is_finite() {
                vessel.last_settled_ph = Some(solution.ph);
            }
        }
        let state = solvent_state(vessel);
        if let Some((reason, cause)) = state.boundary() {
            events.push(Event::not_modeled(vessel.id, cause, reason));
            // And withdraw the reading itself, so `PhMeter::applies` is
            // false and the conductivity meter and the pH badge go with
            // it. Reporting the boundary in prose while the instrument
            // still answers would be the honesty pass contradicting the
            // bench in the same breath.
            vessel.solution = None;
            return Ok(events);
        }
        // The aqueous solver answered on a dataset whose activity model is
        // fitted only to a stated molality, and this solution lies past it
        // (`kerotakis_phreeqc::activity_range`). Same shape as the boundary
        // above: state the reason and withdraw the activity-derived answer,
        // so the pH meter and badge refuse instead of reporting an
        // extrapolated number. Contents are not touched. The provenance
        // check keeps a stale record from another route from withdrawing a
        // valid answer.
        if let Some(reason) = vessel.activity_range_refusal.clone() {
            let routed_here = vessel
                .solution
                .as_ref()
                .and_then(|solution| solution.provenance.as_ref())
                .is_some_and(|provenance| provenance.dataset.contains("pitzer.dat"));
            if routed_here {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
                vessel.solution = None;
                return Ok(events);
            }
        }
        if vessel
            .solution
            .as_ref()
            .is_some_and(|solution| solution.scope == crate::vessel::SolutionScope::Complete)
        {
            return Ok(events);
        }
        let has_liquid = liquid_medium_present(vessel);
        // Water above the aqueous model's temperature ceiling: the engine
        // stood aside on purpose, and the reason has to be spoken —
        // a silent stand-aside reads as "nothing dissolved here".
        if vessel.temperature.0 > AQUEOUS_MODEL_CEILING_K
            && vessel
                .contents
                .iter()
                .any(|p| p.species == SpeciesId::new(SOLVENT) && p.phase != Phase::Solid)
        {
            let reason = Phrase::new(
                "not-modeled.aqueous-temperature-ceiling",
                "the aqueous model's temperature ceiling at {temperature} °C: the shipped thermodynamic databases' temperature expressions end there, so this solution is reported uncharacterised rather than extrapolated",
                vec![(
                    "temperature".to_string(),
                    Slot::number(format!(
                        "{:.0}",
                        Kelvin(AQUEOUS_MODEL_CEILING_K).to_celsius()
                    )),
                )],
            );
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                reason,
            ));
            return Ok(events);
        }
        // Water in the minority beside an organic solvent: the aqueous
        // engine stood aside (CAP-23 rung 3) and the reason is the
        // dielectric environment, which is worth a sentence of its own —
        // but only when something is actually dissolved there. A clean
        // water–ethanol distillate has no ions to speciate, and an
        // apology about ionic speciation over pure solvents is noise
        // dressed as honesty.
        let has_solute = vessel.contents.iter().any(|p| {
            p.species.0 != SOLVENT
                && (p.species.0 == "CH3COOH"
                    || !crate::nonaqueous::KNOWN_SOLVENTS.contains(&p.species.0.as_str()))
                && p.phase != Phase::Gas
        });
        // ...and not when the curated chemistry already answered in this
        // medium: permanganate meeting ethanol reacts by the curated
        // route, whose own water byproduct would otherwise trip this
        // apology right after the answer. The curated product in the
        // vessel is the evidence the medium was handled.
        let curated_answered = vessel
            .contents
            .iter()
            .any(|p| curated_solid_product(&p.species));
        if let Some(x) = crate::nonaqueous::water_fraction_among_solvents(vessel) {
            if has_solute
                && !curated_answered
                && x < crate::nonaqueous::AQUEOUS_WATER_FRACTION_FLOOR
            {
                let reason = Phrase::new(
                    "not-modeled.mostly-organic-solvent",
                    "a mixed solvent that is mostly organic (water is {percent}% of the liquid): the shipped activity models assume water as the solvent, and in this dielectric environment their equilibrium constants do not apply, so ionic speciation here is reported uncharacterised",
                    vec![(
                        "percent".to_string(),
                        Slot::number(format!("{:.0}", x * 100.0)),
                    )],
                );
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
                return Ok(events);
            }
        }
        for p in &vessel.contents {
            // Frozen solvent is not an unmodelled dissolution — the state
            // pass just explained it, and saying "ice in contact with
            // liquid: no solver models this" would be noise dressed as
            // honesty.
            if p.species == SpeciesId::new(SOLVENT) {
                continue;
            }
            if p.phase == Phase::Solid && has_liquid && !only_own_melt(vessel, &p.species) {
                // A pair the non-aqueous rung has a computed verdict for
                // was already answered; an apology after an answer is
                // noise dressed as honesty.
                if let Some(solvent) = crate::nonaqueous::single_organic_solvent(vessel) {
                    if crate::nonaqueous::verdict_exists(&p.species, solvent) {
                        continue;
                    }
                }
                // A solid that a curated reaction produces is not an
                // unmodelled mystery — the reaction just put it there.
                // The water byproduct of the reaction can break
                // single_organic_solvent, so this check is independent.
                if curated_solid_product(&p.species) {
                    continue;
                }
                // A liquid the cold has frozen is not an unmodelled reagent
                // either: a phase route just put it in that state, on a
                // curated melting point, and the apology would read as
                // "nobody has modelled frozen ethanol" in the same breath
                // as the route that froze it.
                if frozen_liquid(vessel, &p.species) {
                    continue;
                }
                if crate::starch_iodine::covers_solid(vessel, &p.species) {
                    continue;
                }
                // Salts melting into one another are `melts`'.
                if crate::melts::melts_with_others(vessel, &p.species.0) {
                    continue;
                }
                // Lumps wait for time to pass (`mineral_rate`).
                if crate::mineral_rate::held_moles(vessel, &p.species.0) >= p.moles.0 {
                    continue;
                }
                if crate::biuret::covers_solid(vessel, &p.species) {
                    continue;
                }
                if crate::reducing_sugar::produced_solid(vessel, &p.species) {
                    continue;
                }
                if crate::haloform::produced_solid(vessel, &p.species) {
                    continue;
                }
                // Starch that amylase is digesting over bench time
                // (`starch_amylase`, 2026-11-11) is wired, not unmodelled.
                if crate::starch_amylase::consumes(vessel, &p.species) {
                    continue;
                }
                // A declared kinetic catalyst is already wired even when
                // this equilibrium rung cannot speciate the salt. The slow
                // clock consumes its catalytic effect and deliberately leaves
                // its inventory unchanged, so an "unmodelled reaction"
                // apology here would contradict the computed result.
                if crate::kinetics::applicable(vessel).iter().any(|reaction| {
                    reaction
                        .catalysts
                        .iter()
                        .any(|catalyst| catalyst.species == p.species.0)
                }) {
                    continue;
                }
                let name = species::lookup(&p.species)
                    .map(|d| d.name)
                    .unwrap_or(p.species.0.as_str());
                // A registry flag describes speciation coverage, not phase
                // transfer. Missing reviewed solubility takes precedence;
                // otherwise describe the remaining solid without claiming
                // it dissolved. The phase owner alone books that transfer.
                // A reviewed solubility of essentially zero is not a gap,
                // it is the answer. "Does sand dissolve overnight?" was
                // reaching `not yet modelled` — the bench declining to say
                // what the registry already knew — and a learner cannot
                // tell that from "nobody has modelled this yet". Where a
                // solubility has been reviewed and is below what a beaker
                // could show, the bench says so and stops refusing.
                // ...but only where nothing else in the bench is about to
                // consume it. Starch is insoluble in cold water AND is what
                // amylase digests, and the first draft of this branch had
                // the bench print "starch does not react" in the same run
                // as `2 (C6H10O5) + H2O ->[amylase] C12H22O11`. A true
                // sentence about dissolution, said where it reads as a
                // claim about reactivity, is a false one.
                if !crate::curated::consumes(vessel, &p.species)
                    && !crate::kinetics::consumes(vessel, &p.species)
                    && !crate::starch_amylase::consumes(vessel, &p.species)
                {
                    if let Some(limit) = species::lookup(&p.species)
                        .and_then(|d| d.aqueous_solubility_at(vessel.temperature.0))
                        .filter(|limit| *limit < 0.01)
                    {
                        let reason = insoluble_verdict(vessel, &p.species, name, limit);
                        // Once, not once per step. The only measurement
                        // in it is a reviewed solubility read out of the
                        // registry, so it cannot move while the sentence
                        // stands — see `Vessel::honesty_said`.
                        let shape = reason.shape();
                        if !previously_said.contains(&shape) {
                            events.push(Event::Inert {
                                vessel: vessel.id,
                                species: p.species.clone(),
                                why: reason.render(Locale::EN),
                                computed: false,
                                spent: None,
                                reason: Some(reason),
                            });
                        }
                        standing.push(shape);
                        continue;
                    }
                }
                if saturated_with(vessel, &p.species) {
                    continue;
                }
                let named = vec![("name".to_string(), Slot::term("species", name))];
                // The sentence is about water; a melt or a spirit is not it.
                let in_water = vessel
                    .contents
                    .iter()
                    .any(|q| q.species.0 == "water" && q.phase == Phase::Liquid);
                let (reason, cause) = if let Some(reason) =
                    organic_solid_without_solubility(&p.species, name)
                {
                    (reason, crate::ops::NotModelledCause::NoReviewedDatum)
                } else if in_water
                    && species::lookup(&p.species).is_some_and(|d| d.dissolves_without_speciation)
                {
                    (
                        Phrase::new(
                            "not-modeled.residual-solid-unspeciated",
                            "Some {name} remains solid here: further dissolution or speciation of this solid is not resolved by a wired engine, so no additional contribution to pH or ionic strength is claimed",
                            named,
                        ),
                        crate::ops::NotModelledCause::NotSpeciated,
                    )
                } else {
                    (
                        Phrase::new(
                            "not-modeled.no-dissolution-solver",
                            "{name} in contact with liquid: no wired solver models this dissolution/reaction",
                            named,
                        ),
                        crate::ops::NotModelledCause::NoSolver,
                    )
                };
                // Same treatment, and it needs it for the same reason:
                // neither of these two recipes carries a measurement at
                // all, so a repeat of one is a repeat of the whole
                // sentence. "Silver nitrate in contact with liquid" was
                // said ten times in one transcript.
                let shape = reason.shape();
                if !previously_said.contains(&shape) {
                    events.push(Event::not_modeled(vessel.id, cause, reason));
                }
                standing.push(shape);
            }
        }
        // What stands now, so the next step can tell news from an echo.
        vessel.honesty_said = standing;
        Ok(events)
    }

    /// ARCH-012: native delta — no mutations, only diagnostic events.
    fn equilibrate_delta(
        &mut self,
        vessel: &Vessel,
    ) -> Result<(crate::delta::StateDelta, Vec<Event>), SolveError> {
        let delta = crate::delta::StateDelta::new("honesty");
        let mut events = crate::halogen_redox::unpriced_notes(vessel);
        // A dry solid past its decomposition point that no route took
        // apart (sweep D, G-D1): said here, after every route has run.
        events.extend(crate::salt_decomposition::unsourced_decompositions(vessel));
        events.extend(crate::solubility::waiting_for_a_seed(vessel));
        events.extend(
            crate::hmix::unmeasured_mixing(vessel)
                .into_iter()
                .filter(|reason| !vessel.honesty_said.contains(&reason.shape()))
                .map(|reason| no_row_for_the_pair(vessel, reason)),
        );

        // Same order and same reason as `equilibrate` above: the solvent's
        // state is asked before a standing answer can short-circuit it.
        // The preview cannot withdraw the reading (it holds the vessel by
        // reference), so it says the sentence and leaves the withdrawal to
        // the pass that owns the mutation.
        if let Some((reason, cause)) = solvent_state(vessel).boundary() {
            events.push(Event::not_modeled(vessel.id, cause, reason));
            return Ok((delta, events));
        }
        if vessel
            .solution
            .as_ref()
            .is_some_and(|solution| solution.scope == crate::vessel::SolutionScope::Complete)
        {
            return Ok((delta, events));
        }

        let has_liquid = liquid_medium_present(vessel);

        for p in &vessel.contents {
            if p.species == SpeciesId::new(SOLVENT) {
                continue;
            }
            if p.phase == Phase::Solid && has_liquid && !only_own_melt(vessel, &p.species) {
                if let Some(solvent) = crate::nonaqueous::single_organic_solvent(vessel) {
                    if crate::nonaqueous::verdict_exists(&p.species, solvent) {
                        continue;
                    }
                }
                if curated_solid_product(&p.species) {
                    continue;
                }
                // A liquid the cold has frozen is not an unmodelled reagent
                // either: a phase route just put it in that state, on a
                // curated melting point, and the apology would read as
                // "nobody has modelled frozen ethanol" in the same breath
                // as the route that froze it.
                if frozen_liquid(vessel, &p.species) {
                    continue;
                }
                if crate::starch_iodine::covers_solid(vessel, &p.species) {
                    continue;
                }
                // Salts melting into one another are `melts`'.
                if crate::melts::melts_with_others(vessel, &p.species.0) {
                    continue;
                }
                // Lumps wait for time to pass (`mineral_rate`).
                if crate::mineral_rate::held_moles(vessel, &p.species.0) >= p.moles.0 {
                    continue;
                }
                if crate::biuret::covers_solid(vessel, &p.species) {
                    continue;
                }
                if crate::reducing_sugar::produced_solid(vessel, &p.species) {
                    continue;
                }
                if crate::haloform::produced_solid(vessel, &p.species) {
                    continue;
                }
                // Starch that amylase is digesting over bench time
                // (`starch_amylase`, 2026-11-11) is wired, not unmodelled.
                if crate::starch_amylase::consumes(vessel, &p.species) {
                    continue;
                }
                if crate::kinetics::applicable(vessel).iter().any(|reaction| {
                    reaction
                        .catalysts
                        .iter()
                        .any(|catalyst| catalyst.species == p.species.0)
                }) {
                    continue;
                }
                let name = species::lookup(&p.species)
                    .map(|d| d.name)
                    .unwrap_or(p.species.0.as_str());
                // A registry flag describes speciation coverage, not phase
                // transfer. Missing reviewed solubility takes precedence;
                // otherwise describe the remaining solid without claiming
                // it dissolved. The phase owner alone books that transfer.
                // A reviewed solubility of essentially zero is not a gap,
                // it is the answer. "Does sand dissolve overnight?" was
                // reaching `not yet modelled` — the bench declining to say
                // what the registry already knew — and a learner cannot
                // tell that from "nobody has modelled this yet". Where a
                // solubility has been reviewed and is below what a beaker
                // could show, the bench says so and stops refusing.
                // ...but only where nothing else in the bench is about to
                // consume it. Starch is insoluble in cold water AND is what
                // amylase digests, and the first draft of this branch had
                // the bench print "starch does not react" in the same run
                // as `2 (C6H10O5) + H2O ->[amylase] C12H22O11`. A true
                // sentence about dissolution, said where it reads as a
                // claim about reactivity, is a false one.
                if !crate::curated::consumes(vessel, &p.species)
                    && !crate::kinetics::consumes(vessel, &p.species)
                    && !crate::starch_amylase::consumes(vessel, &p.species)
                {
                    if let Some(limit) = species::lookup(&p.species)
                        .and_then(|d| d.aqueous_solubility_at(vessel.temperature.0))
                        .filter(|limit| *limit < 0.01)
                    {
                        let reason = insoluble_verdict(vessel, &p.species, name, limit);
                        // The preview holds the vessel by reference, so
                        // it reads what has been said and cannot record
                        // anything: it shows what the pass that owns the
                        // mutation would say, which is the point of a
                        // preview. A caller that ONLY ever previews —
                        // `Orchestrator`, the ARCH-012 path — therefore
                        // still repeats; the live `SolverStack` calls
                        // `equilibrate`, which records.
                        if !vessel.honesty_said.contains(&reason.shape()) {
                            events.push(Event::Inert {
                                vessel: vessel.id,
                                species: p.species.clone(),
                                why: reason.render(Locale::EN),
                                computed: false,
                                spent: None,
                                reason: Some(reason),
                            });
                        }
                        continue;
                    }
                }
                if saturated_with(vessel, &p.species) {
                    continue;
                }
                let named = vec![("name".to_string(), Slot::term("species", name))];
                // The sentence is about water; a melt or a spirit is not it.
                let in_water = vessel
                    .contents
                    .iter()
                    .any(|q| q.species.0 == "water" && q.phase == Phase::Liquid);
                let (reason, cause) = if let Some(reason) =
                    organic_solid_without_solubility(&p.species, name)
                {
                    (reason, crate::ops::NotModelledCause::NoReviewedDatum)
                } else if in_water
                    && species::lookup(&p.species).is_some_and(|d| d.dissolves_without_speciation)
                {
                    (
                        Phrase::new(
                            "not-modeled.residual-solid-unspeciated",
                            "Some {name} remains solid here: further dissolution or speciation of this solid is not resolved by a wired engine, so no additional contribution to pH or ionic strength is claimed",
                            named,
                        ),
                        crate::ops::NotModelledCause::NotSpeciated,
                    )
                } else {
                    (
                        Phrase::new(
                            "not-modeled.no-dissolution-solver",
                            "{name} in contact with liquid: no wired solver models this dissolution/reaction",
                            named,
                        ),
                        crate::ops::NotModelledCause::NoSolver,
                    )
                };
                if !vessel.honesty_said.contains(&reason.shape()) {
                    events.push(Event::not_modeled(vessel.id, cause, reason));
                }
            }
        }

        Ok((delta, events))
    }
}

/// Whether a solid lies under as much of itself as its measured solubility
/// lets into the water: that dissolution is modelled, and finished.
fn saturated_with(vessel: &Vessel, species: &SpeciesId) -> bool {
    let Some(data) = species::lookup(species) else {
        return false;
    };
    // Beside a melt of this salt, how much of it stays solid is worked out.
    crate::own_water::settles(vessel, data.key)
        || crate::cold_brine::settles(vessel, data.key)
        || crate::solubility::is_molecule(data.key)
            && !data.dissolves_without_speciation
            && vessel
                .contents
                .iter()
                .any(|p| p.species == *species && p.phase == Phase::Aqueous && p.moles.0 > 0.0)
}

/// D3-AN-004: an organic molecular solid the bench has no reviewed aqueous
/// solubility for is not "unmodelled by any solver" — the dissolution
/// route exists and is the same one every other solid takes; what is
/// missing is the one number it needs. Said as that, typed, so a database
/// row is visibly what would fix it (`organic_solid_solubility`).
fn organic_solid_without_solubility(species: &SpeciesId, name: &str) -> Option<Phrase> {
    let data = species::lookup(species)?;
    if !crate::organic_solid_solubility::is_organic_molecular(data)
        || data
            .aqueous_solubility_at(crate::units::Kelvin::STANDARD.0)
            .is_some()
    {
        return None;
    }
    Some(Phrase::new(
        "not-modeled.organic-solid-no-solubility",
        "{name} stays an undissolved solid: the dissolution route has no reviewed aqueous solubility for it, so none of it is counted as dissolved",
        vec![("name".to_string(), Slot::term("species", name))],
    ))
}

/// D3-AN-004: a curated reaction drew `species` straight from its
/// undissolved solid while liquid water was present and no reviewed
/// solubility could have dissolved it first. The reaction is still booked —
/// the stoichiometry is the row's — but it is labelled as a solid-phase
/// step, so it cannot read as a solution reaction the dissolution route
/// had declined to set up.
pub fn solid_phase_reaction_label(species: &SpeciesId, equation: &str) -> Phrase {
    let name = species::lookup(species)
        .map(|d| d.name)
        .unwrap_or(species.0.as_str());
    Phrase::new(
        "not-modeled.solid-phase-reaction",
        "{name} reacted directly from the undissolved solid in {equation}: no reviewed aqueous solubility dissolves it first, so this is booked as a solid-phase step and no dissolution or rate is claimed",
        vec![
            ("name".to_string(), Slot::term("species", name)),
            ("equation".to_string(), Slot::text(equation.to_string())),
        ],
    )
}

/// Whether a curated reactant drawn from solid inventory needs that label:
/// an organic molecular solid, liquid water present, and no reviewed
/// aqueous solubility at the vessel's temperature.
pub fn needs_solid_phase_label(vessel: &Vessel, species: &SpeciesId) -> bool {
    species::lookup(species).is_some_and(|data| {
        crate::organic_solid_solubility::is_organic_molecular(data)
            && data.aqueous_solubility_at(vessel.temperature.0).is_none()
    }) && vessel
        .contents
        .iter()
        .any(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid && p.moles.0 > 0.0)
}
