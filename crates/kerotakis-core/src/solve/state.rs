//! Solvent phase transitions: freezing, boiling, condensation, and retained brine.

use super::honesty::stranded_solutes;
use super::phase::AT_THE_BOIL_K;
use super::*;

/// Freezing and boiling: the solvent is allowed to stop being a liquid.
///
/// Runs *after* the aqueous engine, because where a solution freezes
/// depends on what is dissolved in it, and only the speciation knows how
/// many particles that is. If the vessel turns out to be outside its
/// liquid range, the aqueous answer is **invalidated**. A block of ice does
/// not have a pH; when liquid remains, [`PhaseEquilibrator`] re-runs the
/// chemistry solver against that smaller solvent compartment before the
/// state is exposed. Pure ice removal stops at the explicit low-temperature
/// boundary where salt crystallisation and a solute-specific phase diagram
/// would be required.
pub struct StateEquilibrator;

/// The solvent. Every transition here is water's; a non-aqueous solvent is
/// a separate problem and says so rather than borrowing water's constants.
pub(super) const SOLVENT: &str = "water";
/// Diagnostic tolerance for labeling a settled aqueous/ice boundary, K.
///
/// This matches the aqueous temperature iteration's resolution. It does not
/// authorize a temperature projection or skip a real water-phase transfer:
/// the phase pass must spend that energy, and chemistry must characterize
/// the resulting inventory before the coupled loop can finish.
pub const PHASE_COUPLED_TEMPERATURE_TOLERANCE_K: f64 = 0.05;

/// Physical transfer resolution, matching the retained-portion numerical floor.
/// OBSERVABLE_MOLES is a display threshold; using it here suppresses real
/// microtransfers and can leave coexistence several microkelvin off its root.
pub(super) const PHASE_TRANSFER_RESOLUTION_MOLES: f64 = 1e-12;
/// The smallest transfer a pass proposes. The heat balance passes over changes
/// of 1e-12 mol, and the heat of a salt freezes a few times as much water, so
/// anything finer is that residue.
const PHASE_PROPOSAL_MOLES: f64 = 1e-11;

/// Where the vessel lands once a phase change has finished and there is
/// energy left over, K.
///
/// Spent AFTER the transfer, so it is spent over the phase the vessel is now
/// in. `before` is the fallback for a vessel that has nothing left to warm —
/// an open flask boiled dry — where dividing by what remains would turn a
/// rounding error into thousands of kelvin.
fn settle_from(vessel: &Vessel, threshold: f64, joules: f64, before: f64) -> f64 {
    if vessel.heat_capacity() > 1e-9 {
        // Integrated over the contents the vessel has now: the leftover is
        // spent against the real curve rather than divided by one value of
        // it.
        vessel.temperature_after_from(threshold, joules)
    } else {
        threshold + joules / before
    }
}

/// The liquidus a brine reaches once `freezing` moles of its solvent have
/// left as pure ice: the same solvent activity, re-evaluated at the molality
/// the smaller liquid compartment then has.
///
/// Pure ice is what leaves, so the particles all stay behind and their
/// molality rises by exactly the ratio of the water. φ is what carries
/// across that, which is why [`crate::states::SolventActivity`] is held as
/// an osmotic coefficient rather than as a water activity.
fn liquidus_after_freezing(
    freezing: f64,
    liquid_moles: f64,
    particle_moles: f64,
    activity: crate::states::SolventActivity,
    pressure_kpa: f64,
) -> f64 {
    // A pure solvent's liquidus remains defined when its last liquid freezes.
    if particle_moles <= 0.0 {
        return crate::states::transitions_with(activity, 0.0, pressure_kpa)
            .0
            .freezing_k;
    }
    let liquid_kg = (liquid_moles - freezing) * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
    if liquid_kg <= 0.0 {
        return f64::NEG_INFINITY;
    }
    crate::states::transitions_with(activity, particle_moles / liquid_kg, pressure_kpa)
        .0
        .freezing_k
}

/// Ice melts into any solution above the lowest point of its salt, also into
/// one too strong for the activity model.
fn melting_floor(vessel: &Vessel, freezing: bool) -> f64 {
    crate::cryohydrate::floor_k(vessel)
        .filter(|_| !freezing)
        .unwrap_or(f64::NEG_INFINITY)
}

/// All admitted phase transfers use the same fusion authority as the liquidus,
/// down to where the solution's freezing curve ends.
fn water_fusion_enthalpy_at(temperature: f64, activity: crate::states::SolventActivity) -> f64 {
    crate::water_fusion::enthalpy_down_to(temperature, activity.coldest_k()).unwrap_or(f64::NAN)
}

/// Arithmetic uncertainty of the capped energy comparison, not permission to
/// discard heat. NASA9's large alternating terms require an absolute coefficient
/// scale; net sensible/latent heat alone would understate their cancellation.
fn cap_energy_roundoff_j(
    vessel: &Vessel,
    freezing: f64,
    liquid_moles: f64,
    particle_moles: f64,
    activity: crate::states::SolventActivity,
    temperature: f64,
) -> f64 {
    let absolute_cp = |data: &species::SpeciesData, phase, t0, t1| {
        crate::states::heat_capacity_curve(data, phase)
            .and_then(|curve| curve.absolute_cp_bound(t0, t1))
            .unwrap_or_else(|| {
                crate::states::constant_heat_capacity_in(data.key, phase, data.heat_capacity).abs()
            })
    };
    let now = vessel.temperature.0;
    let reference = crate::states::WATER_FREEZING_K;
    let water = species::lookup(&SpeciesId::new(SOLVENT)).expect("registered water solvent");
    let phase_cp = absolute_cp(water, Phase::Liquid, temperature, reference)
        + absolute_cp(water, Phase::Solid, temperature, reference);
    let latent_scale =
        crate::states::WATER_H_FUS.abs() + (temperature - reference).abs() * phase_cp;
    let mut sensible_cp = crate::plastics::unresolved_heat_capacity(vessel).abs();
    let mut segments = 0;
    for portion in &vessel.contents {
        if let Some(data) = species::lookup(&portion.species) {
            let cv = if portion.phase == Phase::Gas && vessel.is_sealed() {
                crate::constants::GAS_CONSTANT
            } else {
                0.0
            };
            sensible_cp += portion.moles.0.abs()
                * (absolute_cp(
                    data,
                    portion.phase,
                    now.min(temperature),
                    now.max(reference),
                ) + cv);
            segments += crate::states::heat_capacity_curve(data, portion.phase)
                .map_or(1, |curve| curve.intervals.len());
        }
    }
    // Includes each primitive's <64 arithmetic operations, endpoint clamps,
    // fusion subtraction and actual inventory/interval summations. ln1p's
    // integrated absolute scale is bounded by |span|/min(T), as in the Cp
    // envelope. This is a conservative floating-point guard, not calibration.
    let operations = (256 + 16 * segments) as f64;
    let gamma = operations * f64::EPSILON / (1.0 - operations * f64::EPSILON);
    let scale = (temperature - now).abs() * sensible_cp + freezing.abs() * latent_scale;
    let remaining = liquid_moles - freezing;
    if remaining <= 0.0 {
        return f64::INFINITY;
    }
    // The subtraction forming the cap is conditioned by INITIAL water, not
    // merely by the small transferred amount. Propagate it through molality
    // and the liquidus: |dT/d ln L| <= T² R/Hfus * phi*particles/L.
    // For Raoult, particles/(L+particles) <= particles/L.
    let input_gamma = 64.0 * f64::EPSILON;
    let amount_error = input_gamma * (liquid_moles.abs() + remaining.abs());
    let log_activity_scale =
        activity.osmotic_coefficient.unwrap_or(1.0).abs() * particle_moles.abs() / remaining;
    let temperature_error = input_gamma * temperature.abs()
        + crate::water_fusion::temperature_sensitivity_down_to(temperature, activity.coldest_k())
            .unwrap_or(f64::INFINITY)
            * log_activity_scale
            * (input_gamma + amount_error / remaining);
    gamma * scale
        + amount_error * latent_scale
        + temperature_error * (sensible_cp + freezing.abs() * phase_cp)
}

/// Solve coexistence and energy together in the amount of pure water moved.
/// `freezing` selects liquid -> ice; melting uses the same residual with
/// the sign reversed. Solute particles stay in the liquid compartment.
///
/// At a candidate liquidus T, the initial inventory costs its full integrated
/// sensible heat to reach T. Moving x moles then changes phase enthalpy by
/// -x*ΔH_fus(T) for freezing, or +x*ΔH_fus(T) for melting. Their sum must be
/// zero. No trial material mutation, synthetic heat or constant-Cp temperature
/// approximation enters the crossing. The bracket is the available phase,
/// limited only by the declared brine model boundary.
fn self_consistent_phase_transfer(
    vessel: &Vessel,
    allowed: f64,
    freezing: bool,
    liquid_moles: f64,
    particle_moles: f64,
    activity: crate::states::SolventActivity,
    pressure_kpa: f64,
) -> f64 {
    if allowed.is_nan() || allowed <= 0.0 {
        return allowed.max(0.0);
    }
    let direction = if freezing { 1.0 } else { -1.0 };
    let floor = melting_floor(vessel, freezing);
    let gap = |amount: f64| {
        let transfer = direction * amount;
        let temperature = liquidus_after_freezing(
            transfer,
            liquid_moles,
            particle_moles,
            activity,
            pressure_kpa,
        )
        .max(floor);
        direction
            * (vessel.energy_between(vessel.temperature.0, temperature)
                - transfer * water_fusion_enthalpy_at(temperature, activity))
    };
    if gap(allowed) >= 0.0 {
        return allowed;
    }
    if gap(0.0) <= 0.0 {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, allowed);
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if gap(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Where this vessel's water freezes and boils, and which model set the
/// boiling point.
///
/// Exactly what [`StateEquilibrator`] asks itself before it decides whether
/// anything has changed state, and therefore exactly the plateau that
/// arrives in `state_changed.at` when something does. Public because the
/// scene has to carry the same number as a STANDING value: a vessel sitting
/// at 350 K under a partial vacuum is boiling, and a renderer that only
/// hears about it at the moment of transition has to fall back on pure
/// water at one atmosphere in between.
pub fn vessel_transitions(
    vessel: &Vessel,
) -> (crate::states::Transitions, crate::states::BoilingRoute) {
    let (speciated, unspeciated) = dissolved_particles(vessel);
    let activity = solvent_activity_of(vessel, speciated, unspeciated);
    let particles = speciated + unspeciated;
    let pressure_kpa = vessel.pressure.0 / 1000.0;
    let (cold, measured) = crate::cryohydrate::guide(vessel, activity, particles);
    if vessel.temperature.0 <= crate::states::WATER_FREEZING_K {
        let (mut t, route) = crate::states::transitions_with(cold, measured, pressure_kpa);
        if let Some(freezing_k) = crate::cold_brine::freezing_k(vessel) {
            t.freezing_k = freezing_k;
        }
        BoilingCurve::of(vessel, &t).apply(&mut t);
        return (t, route);
    }
    let (mut t, route) = crate::states::transitions_with(activity, particles, pressure_kpa);
    BoilingCurve::of(vessel, &t).apply(&mut t);
    t.freezing_k = cold.freezing_k(measured);
    (t, route)
}

/// Where the bench hands the boiling point over from the solvent-activity
/// model to boiling points measured on the dissolved ions.
///
/// Raoult's law is kept while the solution is dilute, an ion-interaction
/// answer while its ionic strength is one its fit was made for. Between the
/// two ends the answer moves over smoothly, so that boiling a solution down
/// crosses no step.
const MEASURED_BOILING_FROM: (f64, f64) = (0.5, 1.0);
const MEASURED_BOILING_FROM_PITZER: (f64, f64) = (6.0, 9.0);

/// How the boiling point of this vessel's water depends on how much of the
/// water is left.
struct BoilingCurve {
    solvent: crate::states::SolventActivity,
    /// Dissolved particles, mol.
    particles: f64,
    solutes: Option<crate::electrolyte::Solutes>,
    pressure_shift: f64,
    water: f64,
    /// What leaves with the steam, and the course that takes.
    leaving: Option<crate::steam::Solution>,
    course: std::cell::OnceCell<crate::steam::Course>,
    /// The vessel, where something in it can reach the end of its solubility.
    salts: Option<Vessel>,
}

/// Rounds in which the boiling point and what is dissolved there settle.
const SATURATION_ROUNDS: usize = 4;

/// The solution once some of its water has boiled away.
struct Held<'a> {
    solutes: Option<std::borrow::Cow<'a, crate::electrolyte::Solutes>>,
    /// Dissolved particles, mol.
    particles: f64,
    /// Liquid water, less what went into crystals, mol.
    water: f64,
    crystals: Vec<crate::solubility::Crystals>,
}

impl Held<'_> {
    fn less(&mut self, key: &str, moles: f64) {
        if moles > 0.0 {
            self.particles = (self.particles - moles).max(0.0);
            if let Some(solutes) = &mut self.solutes {
                solutes.to_mut().less(key, moles);
            }
        }
    }
}

pub(super) fn liquid_solvent_moles(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum()
}

/// One reading of a [`BoilingCurve`].
#[derive(Clone, Copy)]
struct Boil {
    k: f64,
    elevation: f64,
    /// Read from boiling points measured at this concentration.
    measured: bool,
    /// Inside the range of whichever model answered.
    within: bool,
}

impl BoilingCurve {
    fn of(vessel: &Vessel, t: &crate::states::Transitions) -> Self {
        let water = liquid_solvent_moles(vessel);
        let dissolves = |row: &crate::solubility::Row| row.dissolved_moles(vessel) > 1e-9;
        let salts = crate::solubility::rows().iter().any(dissolves);
        Self {
            solvent: t.solvent,
            particles: t.solute_molality * water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL,
            solutes: crate::electrolyte::Solutes::of(vessel),
            pressure_shift: t.pressure_shift_k,
            water,
            leaving: crate::steam::Solution::of(vessel),
            course: std::cell::OnceCell::new(),
            salts: salts.then(|| vessel.clone()),
        }
    }

    fn pure(&self) -> bool {
        self.particles <= 0.0 && self.solutes.is_none()
    }

    /// The boiling point with `water` moles left.
    fn at(&self, water: f64) -> Boil {
        let Some(on_the_way) = self.on_the_way(water) else {
            return self.of_water(water, &[]);
        };
        let mut boil = self.of_water(water, &on_the_way.gone);
        boil.k -= on_the_way.lowered;
        boil.elevation -= on_the_way.lowered;
        boil
    }

    /// Where the solution has got to with `water` moles left, if anything
    /// leaves it but water.
    fn on_the_way(&self, water: f64) -> Option<crate::steam::Point> {
        let leaving = self.leaving.as_ref()?;
        let course = self
            .course
            .get_or_init(|| leaving.course(&|water, gone| self.raised(water, gone)));
        Some(course.at(water))
    }

    fn raised(&self, water: f64, gone: &[f64]) -> crate::steam::Raised {
        let boil = self.of_water(water, gone);
        let held = self.held(water, gone, boil.k);
        crate::steam::Raised {
            dissolved: boil.elevation,
            pressure: self.pressure_shift,
            crystallised: held
                .crystals
                .iter()
                .filter_map(|out| Some((out, crate::solubility::row_for(&out.solid.0)?)))
                .flat_map(|(out, row)| {
                    row.ions
                        .iter()
                        .map(|(ion, count)| (ion.clone(), out.moles.0 * count))
                })
                .collect(),
        }
    }

    /// What `steam` moles of the water take with them.
    fn carried(&self, steam: f64) -> crate::steam::Carried {
        self.leaving
            .as_ref()
            .map_or_else(Default::default, |leaving| {
                leaving.carried(steam, &|water, gone| self.raised(water, gone))
            })
    }

    /// What is dissolved in `water` moles of the water, boiling at `k`, once
    /// so much of each thing that leaves is gone and what the rest cannot
    /// hold has crystallised.
    fn held(&self, water: f64, gone: &[f64], k: f64) -> Held<'_> {
        use std::borrow::Cow;
        let mut held = Held {
            solutes: self.solutes.as_ref().map(Cow::Borrowed),
            particles: self.particles,
            water,
            crystals: Vec::new(),
        };
        let mut left = self.salts.clone();
        let leaving = self
            .leaving
            .as_ref()
            .filter(|_| gone.iter().any(|n| *n > 0.0));
        for ((key, hydrogen), moles) in leaving.iter().flat_map(|l| l.leaving()).zip(gone) {
            held.less(key, *moles);
            held.less("H+", hydrogen * moles);
            if let Some(vessel) = &mut left {
                vessel.withdraw_phase(&SpeciesId::new(key), Moles(*moles), Phase::Aqueous);
                let hydrogen = Moles(hydrogen * moles);
                vessel.withdraw_phase(&SpeciesId::new("H+"), hydrogen, Phase::Aqueous);
            }
        }
        let Some(mut vessel) = left else { return held };
        vessel.temperature = Kelvin(k);
        for portion in &mut vessel.contents {
            if portion.species.0 == SOLVENT && portion.phase == Phase::Liquid {
                portion.moles.0 *= water / self.water;
            }
        }
        held.crystals = crate::solubility::crystallise(&mut vessel);
        if !held.crystals.is_empty() {
            held.water = liquid_solvent_moles(&vessel);
            let row = |out: &crate::solubility::Crystals| crate::solubility::row_for(&out.solid.0);
            for (out, row) in held
                .crystals
                .clone()
                .iter()
                .filter_map(|c| Some((c, row(c)?)))
            {
                for (ion, count) in &row.ions {
                    held.less(ion, out.moles.0 * count);
                }
            }
        }
        held
    }

    /// Where the dissolved matter puts the water's own boiling point, with
    /// `water` moles of it left and so much gone of each thing that leaves.
    /// A solution that is saturated boils no hotter for losing more water.
    fn of_water(&self, water: f64, gone: &[f64]) -> Boil {
        let mut k = crate::states::WATER_BOILING_K + self.pressure_shift;
        for _ in 0..SATURATION_ROUNDS {
            let held = self.held(water, gone, k);
            let boil = self.of_solution(&held);
            if held.crystals.is_empty() || (boil.k - k).abs() < 0.01 {
                return boil;
            }
            k = boil.k;
        }
        self.of_solution(&self.held(water, gone, k))
    }

    /// The crystals there are with `water` moles left at `k`, and the heat
    /// they gave back, J.
    fn crystal_heat_j(&self, water: f64, k: f64) -> f64 {
        if self.salts.is_none() {
            return 0.0;
        }
        let gone = self
            .on_the_way(water)
            .map_or(Vec::new(), |point| point.gone);
        let price = |out: &crate::solubility::Crystals| {
            let kj = crate::crystallisation::dissolution_enthalpy_kj(&out.solid.0);
            out.moles.0 * kj.unwrap_or(0.0) * 1000.0
        };
        self.held(water, &gone, k).crystals.iter().map(price).sum()
    }

    fn of_solution(&self, held: &Held<'_>) -> Boil {
        let water = held.water;
        let solutes = held.solutes.as_deref();
        let kg = water.max(1e-12) * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let molality = held.particles / kg;
        // Past its range a fitted activity model is held at the range's edge:
        // a real solution goes on boiling there, only a little hotter. Raoult's
        // law has no fit to leave. It goes on by the share of the water among
        // the particles, or a syrup would boil as if it were a thin solution.
        let strongest = match self.solvent.route() {
            crate::states::ActivityRoute::IonInteraction => self.solvent.ceiling_molality,
            crate::states::ActivityRoute::IdealSolution => f64::INFINITY,
        };
        let modelled = crate::states::boiling_point_from_activity(
            self.solvent.water_activity(molality.min(strongest)),
        ) - crate::states::WATER_BOILING_K;
        let modelled_within = self.solvent.covers(molality);
        let measured = solutes.and_then(|solutes| {
            // The ion model's constants for these acids are for 25 C, and the
            // acid in their steam was measured beside the water in it. Brine
            // with a drop of acid in it stays the ion model's.
            let gives_off = |leaving| crate::steam::Solution::gives_off_a_measured_acid(leaving);
            let acid = if self.leaving.as_ref().is_some_and(gives_off) {
                solutes.acid_share()
            } else {
                0.0
            };
            let ((from, to), strength) = match self.solvent.route() {
                crate::states::ActivityRoute::IonInteraction => {
                    let ((from, to), (acid_from, acid_to)) =
                        (MEASURED_BOILING_FROM_PITZER, MEASURED_BOILING_FROM);
                    let span = (from + acid * (acid_from - from), to + acid * (acid_to - to));
                    (span, solutes.ionic_strength(water))
                }
                crate::states::ActivityRoute::IdealSolution => (
                    MEASURED_BOILING_FROM,
                    solutes.equivalents_per_kg(water) + solutes.molecules_per_kg(water),
                ),
            };
            let share = ((strength - from) / (to - from)).clamp(0.0, 1.0);
            (share > 0.0).then_some(())?;
            let (reading, lean) = solutes.boiling_lean(water)?;
            let rise = crate::states::boiling_point_from_activity(reading.ln_water_activity.exp())
                - crate::states::WATER_BOILING_K;
            // Only what was measured for all the ions says how far it holds.
            let whole = share >= 1.0 && solutes.boiling_activity(water).is_some();
            Some((share * lean, rise, reading.measured, whole))
        });
        let (elevation, measured, within) = match measured {
            Some((share, rise, inside, whole)) => (
                modelled + share * (rise - modelled),
                share >= 1.0 && inside,
                if whole { inside } else { modelled_within },
            ),
            None => (modelled, false, modelled_within),
        };
        Boil {
            k: crate::states::WATER_BOILING_K + elevation + self.pressure_shift,
            elevation,
            measured,
            within,
        }
    }

    /// Put the reading at the vessel's own concentration into `t`.
    fn apply(&self, t: &mut crate::states::Transitions) {
        if self.pure() || self.water <= 0.0 {
            return;
        }
        let now = self.of_water(self.water, &[]);
        let lowered = self.leaving.as_ref().map_or(0.0, |leaving| {
            leaving.lowered(&self.raised(self.water, &[]))
        });
        t.boiling_k = now.k - lowered;
        t.boiling_measured = now.measured;
    }

    /// Why the boiling point with `water` moles left is not a measured one.
    fn out_of_range_reason(&self, water: f64) -> Phrase {
        let kg = water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        match self
            .solutes
            .as_ref()
            .filter(|solutes| solutes.has_ions() && solutes.boiling_activity(water).is_some())
        {
            Some(solutes) => Phrase::new(
                "not-modeled.boiling-beyond-measurements",
                "how high the boiling point of this solution goes. It holds {strength} mol of dissolved charge per kilogram of water, more than the measured boiling points reach, so the bench keeps the last value it can stand for and the real liquid may boil hotter",
                vec![(
                    "strength".to_string(),
                    Slot::number(format!("{:.0}", solutes.equivalents_per_kg(water))),
                )],
            ),
            None => self.solvent.out_of_range_reason(self.particles / kg),
        }
    }

    /// What the solution holds beyond its parts with `water` moles left, on
    /// top of what `booked` had for it with all of them.
    fn heat_with(
        &self,
        water: f64,
        k: f64,
        booked: crate::hmix::SolutionHeat,
    ) -> crate::hmix::SolutionHeat {
        let Some(solutes) = &self.solutes else {
            return booked;
        };
        let gone = self
            .on_the_way(water)
            .map_or(Vec::new(), |point| point.gone);
        let left = self.held(water, &gone, k);
        let now = left
            .solutes
            .as_deref()
            .unwrap_or(solutes)
            .heat_with(left.water);
        let then = solutes.heat_with(self.water);
        crate::hmix::SolutionHeat {
            held_j: booked.held_j + now.held_j - then.held_j,
            capacity_j_per_k: booked.capacity_j_per_k + now.capacity_j_per_k
                - then.capacity_j_per_k,
        }
    }

    /// How much of the water boils away for the energy above the boiling
    /// point to be spent, and the reading of what is left. The rest is
    /// stronger and boils hotter, and drawing water out of a strong solution
    /// costs its heat of dilution again, so the three are found together.
    fn boil_off(&self, vessel: &Vessel, now: f64) -> f64 {
        let held = crate::acid_nitrates::water_held(vessel);
        self.boil_off_all(vessel, now)
            .min((self.water - held).max(0.0))
    }

    /// The heat above the boiling point that is left when `gone` moles have
    /// boiled away, J.
    fn spare_j(&self, vessel: &Vessel, now: f64, gone: f64) -> f64 {
        let booked = vessel.solution_heat();
        let left = self.water - gone;
        let k = self.at(left).k;
        vessel.energy_between(k, now)
            - gone * water_vaporisation_j(k, false)
            - (self.heat_with(left, k, booked).at(k) - booked.at(k))
            + self.crystal_heat_j(left, k)
            - self.on_the_way(left).map_or(0.0, |point| point.heat_j)
    }

    fn boil_off_all(&self, vessel: &Vessel, now: f64) -> f64 {
        if self.pure() {
            let k = self.at(self.water).k;
            return (vessel.energy_between(k, now) / water_vaporisation_j(k, false))
                .min(self.water);
        }
        let spare = |gone: f64| self.spare_j(vessel, now, gone);
        if spare(0.0) <= 0.0 {
            return 0.0;
        }
        let (mut low, mut high) = (0.0, self.water);
        if spare(self.water * (1.0 - 1e-9)) >= 0.0 {
            return self.water;
        }
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            if spare(mid) > 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        // What is dissolved holds on to a trace of water at any heat: too
        // little of it to see, or too little to dissolve anything.
        const A_SOLUTIONS_WATER: f64 = 0.01;
        let gone = 0.5 * (low + high);
        let left = self.water - gone;
        let gases = self.on_the_way(left).map_or_else(Vec::new, |on| on.gone);
        let dissolved = self.held(left, &gases, self.at(left).k).particles;
        if left <= crate::OBSERVABLE_MOLES.max(A_SOLUTIONS_WATER * dissolved) {
            self.water
        } else {
            gone
        }
    }
}

/// Heat to vaporise a mole of water at `t_k`, J: the value at the normal
/// boiling point carried along the two phases' own heat capacities, so that
/// boiling a flask and condensing it again returns every joule. Gas in a
/// rigid flask is warmed at constant volume, as the vessel's ledger does.
pub(crate) fn water_vaporisation_j(t_k: f64, rigid: bool) -> f64 {
    let reference = crate::states::WATER_BOILING_K;
    let Some(water) = species::lookup(&SpeciesId::new(SOLVENT)) else {
        return crate::states::WATER_H_VAP;
    };
    let warmed = |phase| crate::states::enthalpy_between(water, phase, reference, t_k);
    let expansion = if rigid {
        crate::constants::GAS_CONSTANT * (t_k - reference)
    } else {
        0.0
    };
    (crate::states::WATER_H_VAP + warmed(Phase::Gas) - expansion - warmed(Phase::Liquid)).max(1.0)
}

/// What `steam` moles of a vessel's water take with them, boiled off by a
/// hotplate.
pub(crate) fn carried_by_steam(vessel: &Vessel, steam: f64) -> crate::steam::Carried {
    let (t, _) = vessel_transitions(vessel);
    BoilingCurve::of(vessel, &t).carried(steam)
}

/// The boiling point of water in a vessel open to the room, K. `None` when it
/// is closed, holds no liquid water, or lies outside the solvent model.
pub(crate) fn open_water_boils_at(vessel: &Vessel) -> Option<f64> {
    let open = matches!(vessel.headspace, crate::vessel::Headspace::Open);
    let wet = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid && p.moles.0 > 1e-12);
    if !(open && wet) {
        return None;
    }
    let (t, _) = vessel_transitions(vessel);
    (t.within_model_range() && t.boiling_k.is_finite()).then_some(t.boiling_k)
}

/// The boiling point of the water in an open vessel that stands above it, K:
/// the heat beyond goes into steam before anything in the water gets as hot.
pub(crate) fn superheated_open_water_boils_at(vessel: &Vessel) -> Option<f64> {
    let open = matches!(vessel.headspace, crate::vessel::Headspace::Open);
    let hot = vessel.temperature.0 > crate::states::WATER_BOILING_K;
    let boils = liquid_solvent_moles(vessel) > crate::OBSERVABLE_MOLES
        && !crate::acid_nitrates::is_boiled_down(vessel);
    if !(open && hot && boils) {
        return None;
    }
    let boiling = vessel_transitions(vessel).0.boiling_k;
    (boiling.is_finite() && vessel.temperature.0 > boiling).then_some(boiling)
}

/// Say that `moles` of water have boiled out of an open vessel, `raised` K above the boiling point of pure water for
/// what is dissolved in it. The water and its latent heat are already booked.
pub(crate) fn book_open_steam(
    vessel: &mut Vessel,
    moles: Moles,
    boiling_k: f64,
    raised: f64,
    events: &mut Vec<Event>,
) {
    if moles.0 <= crate::OBSERVABLE_MOLES {
        return;
    }
    let solvent = SpeciesId::new(SOLVENT);
    events.push(Event::GasEvolved {
        vessel: vessel.id,
        species: solvent.clone(),
        moles,
    });
    events.push(Event::state_changed(
        vessel.id,
        solvent,
        Phase::Liquid,
        Phase::Gas,
        Kelvin(boiling_k),
        raised,
        moles,
    ));
    if let Some(ph) = vessel.solution.as_ref().map(|s| s.ph) {
        if ph.is_finite() {
            vessel.last_settled_ph = Some(ph);
        }
    }
    vessel.solution = None;
}

/// The solvent's activity as the speciation that answered reports it.
///
/// **P3s, 2026-09-11.** The colligative relation used to be ΔT = K·m, and
/// the particle count was never the part that was wrong: at one molal the
/// dilute law read −3.72 °C against a measured −3.4 while counting exactly
/// the two particles a mole of sodium chloride really makes. What was
/// missing is this — the solvent's own activity — and PLAN's P3s item said
/// so from the beginning ("PHREEQC gives us the osmotic coefficient
/// already").
///
/// It is taken **only from an ion-interaction speciation**, and the reason
/// is written out in [`crate::states::SolventActivity`]: `pitzer.dat`
/// computes a solvent activity from fitted virial coefficients, while the
/// Debye–Hückel datasets report PHREEQC's hard-coded `1 − 0.017·Σm`
/// placeholder, which contains no information about what is dissolved. So
/// the activity is believed when the model that produced it is one, and
/// Raoult's law stands in otherwise — declared as ideal rather than dressed
/// up as measured.
///
/// The water activity arrives in the ordinary species distribution, as the
/// `H2O` row's activity: it has been on the wire and in the replay cache
/// all along, so native and wasm read one number and no new plumbing was
/// needed to reach it.
pub fn vessel_solvent_activity(vessel: &Vessel) -> crate::states::SolventActivity {
    let (speciated, unspeciated) = dissolved_particles(vessel);
    solvent_activity_of(vessel, speciated, unspeciated)
}

/// The activity of the water in a vessel with all that is dissolved in it. It
/// is asked for with every pose of a solution, so it stays clear of the
/// boiling point, which works out what the steam carries off.
pub(crate) fn vessel_water_activity(vessel: &Vessel) -> f64 {
    let (speciated, unspeciated) = dissolved_particles(vessel);
    let model = solvent_activity_of(vessel, speciated, unspeciated);
    let mut activity = model.water_activity(speciated + unspeciated);
    // A solution too strong for the solver leaves no count of its particles,
    // and Raoult's law is far off in one: there the vapour measured over it says
    // more.
    if matches!(model.route(), crate::states::ActivityRoute::IdealSolution) {
        let measured = crate::electrolyte::Solutes::of(vessel).and_then(|solutes| {
            let water = solutes.water();
            let strength = solutes.equivalents_per_kg(water) + solutes.molecules_per_kg(water);
            (speciated <= 0.0 || strength >= MEASURED_BOILING_FROM.1)
                .then(|| solutes.activity_at(water, vessel.temperature.0))
                .flatten()
        });
        if let Some(reading) = measured {
            activity = reading.ln_water_activity.exp();
        }
    }
    if activity.is_finite() {
        activity.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// [`vessel_solvent_activity`] for a caller that has already counted the
/// particles — the whole of the hot path has, and counting them twice per
/// step to ask two questions about the same solution is the kind of waste
/// `OPT-5` exists to keep out.
fn solvent_activity_of(
    vessel: &Vessel,
    speciated: f64,
    unspeciated: f64,
) -> crate::states::SolventActivity {
    let ideal = crate::states::SolventActivity::ideal();
    let Some(info) = vessel.solution.as_ref() else {
        return ideal;
    };
    // A second speciation, made on an ion-interaction dataset for this one
    // number because the dataset that answered the chemistry could not
    // supply it, is believed on exactly the same terms as a first one — and
    // it carries its OWN molality and ionic strength, because those are the
    // state its a_w belongs to. Reading it first is what makes a tenth-molal
    // brine a modelled solution rather than an ideal one; see
    // `crate::states::SolventActivity` for when it is asked for.
    //
    // φ is then applied at the bench's OWN particle count, which is the
    // census `dissolved_particles` takes from the dataset that answered the
    // chemistry, not from the one that answered the activity. That is
    // deliberate and it is the same thing `with_unspeciated` does for a
    // sugar: φ is a ratio between a real solvent and an ideal one, and it
    // is far less sensitive to which speciation counted the ions than a_w
    // itself is. For the case this exists for the two counts agree anyway —
    // neither dataset pairs Na+ with Cl-. A solution where they disagreed
    // materially would be one with substantial complexation, and those are
    // concentrated enough to route to `pitzer` for the chemistry in the
    // first place, where no second solve happens at all.
    if let Some(second) = info.solvent_activity.as_ref() {
        return crate::states::SolventActivity::from_speciation(
            second.water_activity,
            second.particle_molality,
            second.ionic_strength,
        )
        .with_unspeciated(speciated, unspeciated);
    }
    let ion_interaction = info.provenance.as_ref().is_some_and(|provenance| {
        provenance
            .model
            .starts_with(crate::states::ION_INTERACTION_MODEL_PREFIX)
    });
    if !ion_interaction {
        return ideal;
    }
    let Some(water) = info.species.iter().find(|species| species.name == "H2O") else {
        return ideal;
    };
    // φ belongs to the molality the speciation itself solved at, which is
    // the speciated particles alone — a sucrose no database carries was
    // never in the solve that produced this activity and must not be
    // divided into it.
    crate::states::SolventActivity::from_speciation(water.activity, speciated, info.ionic_strength)
        .with_unspeciated(speciated, unspeciated)
}

/// Dissolved particles, split by whether an aqueous engine counted them:
/// `(speciated, unspeciated)`, both mol per kg of the vessel's liquid water.
pub(super) fn dissolved_particles(vessel: &Vessel) -> (f64, f64) {
    let speciated: f64 = vessel.solution.as_ref().map_or(0.0, |info| {
        info.particle_molality.unwrap_or_else(|| {
            info.species
                .iter()
                .filter(|species| species.name != "H2O")
                .map(|species| species.molality)
                .sum()
        })
    });
    // A colligative property counts particles, and the commonest particle
    // a kitchen dissolves is one no aqueous engine lists: sucrose is a
    // non-electrolyte, so there is no PHREEQC species for it and the
    // speciation that reports the ionic strength cannot report it either.
    // Reading that silence as "no solute" made 20 g of sugar in 100 mL boil
    // at exactly 100.0 °C — the one temperature a sugar solution does not
    // boil at — while the engine already held every constant needed to say
    // 100.3 °C.
    //
    // Only species the registry itself marks as dissolving without
    // speciation are added, which is the registry's own statement that no
    // engine has already counted them; a flag left set after an engine
    // gains the species would double-count it, and belongs fixed in the
    // data rather than guessed at here.
    let solvent = SpeciesId::new(SOLVENT);
    let water_kg = vessel
        .contents
        .iter()
        .filter(|p| p.species == solvent && p.phase == Phase::Liquid)
        .map(|p| p.moles.0 * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL)
        .sum::<f64>();
    if water_kg <= 0.0 {
        return (speciated, 0.0);
    }
    let water_ml = species::lookup(&solvent)
        .map(|water| {
            water
                .liters_from_moles(Moles(
                    water_kg / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL,
                ))
                .0
                * 1000.0
        })
        .unwrap_or(0.0);
    let unspeciated: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species != solvent)
        .filter_map(|p| {
            let data = species::lookup(&p.species)?;
            if !data.dissolves_without_speciation {
                return None;
            }
            // Only what actually went into solution counts. Sugar past its
            // solubility is sitting on the bottom of the beaker, and a
            // crystal on the bottom raises nothing.
            let dissolved = match data.aqueous_solubility_at(vessel.temperature.0) {
                Some(limit) => p.moles.0.min(limit * water_ml / 100.0 / data.molar_mass),
                None => p.moles.0,
            };
            Some(dissolved / water_kg)
        })
        .sum();
    // No engine answers for a liquid far above its boiling point, where a
    // burner's heat has put it before the steam takes that off again. What is
    // dissolved there is still in the inventory, ion by ion, or as a whole
    // salt that no engine has split yet.
    let too_hot = vessel.temperature.0 > crate::states::WATER_BOILING_K;
    let speciated = if vessel.solution.is_some() || !too_hot {
        speciated
    } else {
        let booked = |p: &&crate::vessel::Portion| {
            p.phase == Phase::Aqueous
                && p.species != solvent
                && species::lookup(&p.species).is_none_or(|d| !d.dissolves_without_speciation)
        };
        let moles: f64 = vessel
            .contents
            .iter()
            .filter(booked)
            .map(|p| {
                let ions = crate::solubility::row_for(&p.species.0)
                    .map_or(1.0, |row| row.ions.iter().map(|(_, n)| n).sum());
                p.moles.0 * ions
            })
            .sum();
        moles / water_kg
    };
    (speciated, unspeciated)
}

pub(crate) fn water_saturation_kpa(t_k: f64) -> Option<f64> {
    crate::states::solvent_row()?
        .saturation_pressure_kpa(Kelvin(t_k).to_celsius())
        .ok()
}

/// The cold end of the vapour pressure curve of water, K.
fn coldest_saturation_k() -> Option<f64> {
    let (cold_c, _) = crate::states::solvent_row()?
        .vapour_pressure
        .as_ref()?
        .correlation
        .valid_range()?;
    Some(
        Kelvin::from_celsius(cold_c)
            .0
            .max(crate::states::WATER_FREEZING_K)
            + 1e-6,
    )
}

/// Where water heated in a rigid closed vessel comes to rest, K.
///
/// The steam cannot leave, so heat above the resting temperature makes just
/// enough of it that its own pressure is the saturation pressure there:
/// `(n + q(T)/ΔHvap(T))·R·T/V = p_sat(T)`. Trapped air adds to the gauge and
/// changes nothing here. `now` comes back when the steam already holds the
/// water. `None` when the vessel is not rigid and closed, is not above water's
/// one-atmosphere boiling point, or would settle above the saturation fits.
/// The same balance on the way down is [`condense`].
fn closed_boil_k(
    vessel: &Vessel,
    solvent: &SpeciesId,
    liquid_moles: f64,
    now: f64,
    elevation_k: f64,
) -> Option<f64> {
    let crate::vessel::Headspace::Sealed { volume } = vessel.headspace else {
        return None;
    };
    let normal = crate::states::WATER_BOILING_K + elevation_k;
    let steam = steam_moles(vessel, solvent);
    if !(volume.0 > 0.0 && now > normal) {
        return None;
    }
    // kPa of steam beyond what holds the water, falling with temperature.
    let excess = |t: f64| {
        let made =
            (vessel.energy_between(t, now) / water_vaporisation_j(t, true)).min(liquid_moles);
        let pressure = (steam + made) * crate::constants::GAS_CONSTANT * t / volume.0;
        water_saturation_kpa(t - elevation_k).map(|held| pressure - held)
    };
    let mut high = now;
    match excess(high) {
        Some(over) if over >= 0.0 => return Some(now),
        Some(_) => {}
        None => {
            let (_, limit_c) = crate::states::solvent_row()?
                .vapour_pressure
                .as_ref()?
                .correlation
                .valid_range()?;
            high = Kelvin::from_celsius(limit_c).0 + elevation_k - 1e-6;
            if high >= now || excess(high)? >= 0.0 {
                return None;
            }
        }
    }
    let mut low = normal;
    if excess(low)? <= 0.0 {
        return Some(low);
    }
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if excess(mid)? > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    Some(0.5 * (low + high))
}

fn steam_moles(vessel: &Vessel, solvent: &SpeciesId) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species == *solvent && p.phase == Phase::Gas)
        .map(|p| p.moles.0)
        .sum()
}

/// Steam a closed vessel's water takes back at `t_k`, mol, or `None` when
/// there is none to take or the vessel keeps no headspace.
///
/// In a flask of fixed volume the water vapour may stand at its saturation
/// pressure; under a piston it may hold that share of the total pressure,
/// which is no limit at all above the boiling point.
fn condensing_moles(
    vessel: &Vessel,
    solvent: &SpeciesId,
    t_k: f64,
    elevation_k: f64,
) -> Option<f64> {
    let steam = steam_moles(vessel, solvent);
    if steam <= 0.0 {
        return None;
    }
    // Colder than the curve reaches there is less still to hold up; none is no
    // reason to keep the steam.
    let held = water_saturation_kpa((t_k - elevation_k).max(coldest_saturation_k()?))?;
    let allowed = match vessel.headspace {
        crate::vessel::Headspace::Sealed { volume } if volume.0 > 0.0 => {
            held * volume.0 / (crate::constants::GAS_CONSTANT * t_k)
        }
        crate::vessel::Headspace::PressureControlled { pressure, .. } => {
            let total = pressure.0 / 1000.0;
            if held >= total {
                return None;
            }
            (vessel.gas_moles().0 - steam).max(0.0) * held / (total - held)
        }
        _ => return None,
    };
    (steam > allowed).then_some(steam - allowed)
}

/// Steam under a lid that its water no longer holds up turns back to liquid.
///
/// The heat of vaporisation it returns warms the vessel, so the amount and
/// the temperature are one balance: `q(T) = n(T)·ΔHvap(T)`, with `n(T)` the
/// steam above saturation at `T`. A vessel held by a bath stays where the bath
/// is and gives that heat away.
fn condense(vessel: &mut Vessel) -> Option<Event> {
    let solvent = SpeciesId::new(SOLVENT);
    let now = vessel.temperature.0;
    if steam_moles(vessel, &solvent) <= 0.0 {
        return None;
    }
    let wet = vessel
        .contents
        .iter()
        .any(|p| p.species == solvent && p.phase == Phase::Liquid);
    let elevation = if wet {
        vessel_transitions(vessel).0.boiling_elevation()
    } else {
        0.0
    };
    let rigid = matches!(vessel.headspace, crate::vessel::Headspace::Sealed { .. });
    let amount = |t: f64| condensing_moles(vessel, &solvent, t, elevation).unwrap_or(0.0);
    let settled = if matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic) {
        // Heat the condensing steam gives beyond what warming to `t` takes.
        let spare =
            |t: f64| amount(t) * water_vaporisation_j(t, rigid) - vessel.energy_between(now, t);
        if spare(now) <= 0.0 {
            return None;
        }
        let (mut low, mut step) = (now, 1.0);
        let mut high = loop {
            let trial = low + step;
            if spare(trial) <= 0.0 {
                break trial;
            }
            (low, step) = (trial, step * 2.0);
        };
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            if spare(mid) > 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        0.5 * (low + high)
    } else {
        now
    };
    let condensed = amount(settled);
    if condensed <= crate::OBSERVABLE_MOLES {
        return None;
    }
    vessel.withdraw_phase(&solvent, Moles(condensed), Phase::Gas);
    vessel.deposit(solvent.clone(), Moles(condensed), Phase::Liquid);
    vessel.temperature = Kelvin(settled);
    vessel.refresh_pressure();
    // The water grew, so whatever was solved for described less of it.
    vessel.solution = None;
    Some(Event::state_changed(
        vessel.id,
        solvent,
        Phase::Gas,
        Phase::Liquid,
        Kelvin(settled),
        0.0,
        Moles(condensed),
    ))
}

/// Let water that has just lost its lid boil down to the boiling point.
pub(crate) fn flash_after_burst(vessel: &mut Vessel) -> Vec<Event> {
    StateEquilibrator.equilibrate(vessel).unwrap_or_default()
}

fn condensed_inventory(vessel: &Vessel) -> impl Iterator<Item = &crate::vessel::Portion> {
    vessel
        .contents
        .iter()
        .filter(|portion| portion.phase != Phase::Gas)
}

pub(super) fn retained_brine_notice(vessel: &mut Vessel) -> Option<Event> {
    let retained = vessel.retained_brine.as_ref()?;
    if vessel.temperature <= retained.cap
        && vessel.pressure == retained.pressure
        && vessel.solute_charge == retained.solute_charge
        && vessel.unresolved_materials == retained.unresolved
        && condensed_inventory(vessel).eq(&retained.condensed)
    {
        return Some(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::ModelBoundary,
            retained.reason.clone(),
        ));
    }
    vessel.retained_brine = None;
    None
}

fn retain_brine(vessel: &mut Vessel, cap: Kelvin, boundary: Phrase) -> Event {
    vessel.invalidate_aqueous_diagnostics();
    let reason = Phrase::new(
        BRINE_RETAINED_AT_BOUNDARY,
        "pure ice was removed and the residual brine retained, but further cooling meets {boundary}",
        vec![("boundary".to_string(), Slot::phrase(boundary))],
    );
    vessel.retained_brine = Some(crate::vessel::RetainedBrine {
        cap,
        pressure: vessel.pressure,
        condensed: condensed_inventory(vessel).cloned().collect(),
        unresolved: vessel.unresolved_materials.clone(),
        solute_charge: vessel.solute_charge,
        reason: reason.clone(),
    });
    Event::not_modeled(
        vessel.id,
        crate::ops::NotModelledCause::ModelBoundary,
        reason,
    )
}

impl Equilibrator for StateEquilibrator {
    fn settles_ice(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "states"
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        if let Some(notice) = retained_brine_notice(vessel) {
            return Ok(vec![notice]);
        }
        if crate::cryohydrate::settled(vessel) {
            return Ok(Vec::new());
        }
        let mut events = Vec::new();
        let solvent = SpeciesId::new(SOLVENT);
        if let Some(condensed) = condense(vessel) {
            events.push(condensed);
        }

        // Particle count, not solute identity: colligative properties do
        // not care what is dissolved. Taken from the solved speciation
        // where there is one, so ion pairs are counted as the single
        // particles they are rather than as the ions they came from.
        let (speciated, unspeciated) = dissolved_particles(vessel);
        let counted = speciated + unspeciated;
        // …and the count is no longer the whole of it. The relation the
        // temperatures come out of runs on the SOLVENT's activity, which
        // the same speciation reports (P3s, 2026-09-11); the count is what
        // that activity is evaluated at.
        let warm = solvent_activity_of(vessel, speciated, unspeciated);
        // Ice goes by what was measured on the cold solution, where something
        // was; steam by the activity.
        let icy = vessel.temperature.0 <= crate::states::WATER_FREEZING_K
            || vessel
                .contents
                .iter()
                .any(|p| p.species.0 == SOLVENT && p.phase == Phase::Solid);
        let (activity, solute_molality) = if icy {
            crate::cryohydrate::guide(vessel, warm, counted)
        } else {
            (warm, counted)
        };
        // BRD-032: the vessel's own pressure, routed through the BRD-031
        // pack by the solvent's InChIKey rather than by its name. An open
        // beaker reports exactly one atmosphere, takes the curated normal
        // boiling point, and is bit-for-bit what it was before this line.
        let pressure_kpa = vessel.pressure.0 / 1000.0;
        let (mut t, boiling_route) =
            crate::states::transitions_with(activity, solute_molality, pressure_kpa);
        let curve = BoilingCurve::of(vessel, &t);
        curve.apply(&mut t);
        let now = vessel.temperature.0;
        // No solution of one salt freezes below the point where that salt
        // crystallises with the ice, whatever the activity model says of it.
        if let Some(floor) = crate::cryohydrate::floor_k(vessel) {
            t.freezing_k = t.freezing_k.max(floor);
        }

        let liquid_water = vessel
            .contents
            .iter()
            .any(|p| p.species == solvent && p.phase == Phase::Liquid);
        let frozen_water = vessel
            .contents
            .iter()
            .any(|p| p.species == solvent && p.phase == Phase::Solid);

        // Latent heat. A phase change absorbs or releases energy at a
        // constant temperature, which is why a glass of ice water sits at
        // 0 °C until the last ice has gone. Without this the bench simply
        // kept subtracting sensible heat: taking 40 kJ out of 100 mL of
        // water reported −71 °C, when in reality the water reaches 0 °C and
        // then *stays there*, converting the rest of that energy into ice.
        // The plateau is the observation the heating curve is built on.
        //
        // The energy crossing uses each retained phase's integrated Cp.
        // The initial total Cp is only a fallback for an empty final vessel.
        let liquid_moles: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.species == solvent && p.phase == Phase::Liquid)
            .map(|p| p.moles.0)
            .sum();
        let frozen_moles: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.species == solvent && p.phase == Phase::Solid)
            .map(|p| p.moles.0)
            .sum();
        let cp = vessel.heat_capacity().max(1e-9);

        // Ice, salt and solution stand together at one temperature: below it
        // ice and salt crystallise, above it they dissolve into each other.
        let particles =
            solute_molality * liquid_moles * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let freezes_at = |ice: f64| {
            liquidus_after_freezing(ice, liquid_moles, particles, activity, pressure_kpa)
        };
        if let Some(settled) = crate::cryohydrate::settle(vessel, freezes_at) {
            if settled.salt_mol > crate::OBSERVABLE_MOLES {
                events.push(Event::Precipitated {
                    vessel: vessel.id,
                    species: SpeciesId::new(settled.salt),
                    moles: Moles(settled.salt_mol),
                    dry: false,
                });
            } else if settled.salt_mol < -crate::OBSERVABLE_MOLES {
                events.push(Event::Dissolved {
                    vessel: vessel.id,
                    species: SpeciesId::new(settled.salt),
                    moles: Moles(-settled.salt_mol),
                });
            }
            let (from, to) = if settled.ice_mol < 0.0 {
                (Phase::Solid, Phase::Liquid)
            } else {
                (Phase::Liquid, Phase::Solid)
            };
            if settled.ice_mol != 0.0 {
                events.push(Event::state_changed(
                    vessel.id,
                    solvent.clone(),
                    from,
                    to,
                    Kelvin(settled.floor_k),
                    settled.floor_k - crate::states::WATER_FREEZING_K,
                    Moles(settled.ice_mol.abs()),
                ));
            }
            vessel.solution = None;
            return Ok(events);
        }

        // Past the stated range of the model that supplied the activity,
        // no transition is claimed at all. A solution this concentrated
        // still HAS a freezing point and a boiling point; what it does not
        // have is one this bench can compute, and an extrapolated
        // ion-interaction fit reads as authoritatively as a fitted one,
        // which is what makes the silence worth more than the number.
        //
        // Only where a transition would otherwise fire, so a syrup standing
        // at room temperature is not lectured about a boundary it is
        // nowhere near.
        //
        // MELTING is deliberately not gated. Refusing to freeze leaves
        // liquid water below an uncertain freezing point, which is a
        // supercooled state and at least a physical one; refusing to melt
        // would leave ice sitting at room temperature, which is not. The
        // liquidus it melts at is the same uncertain number either way, so
        // the asymmetry is about which wrong answer is recoverable.
        // Where the freezing point cannot be told, it is still below that of
        // pure water: no ice lies in any solution above it.
        let pure_k = crate::states::WATER_FREEZING_K;
        if !t.freezing_k.is_finite() && frozen_water && now > pure_k {
            let spare_j = vessel.energy_between(pure_k, now);
            let latent_j = crate::states::WATER_H_FUS;
            let melting = frozen_moles.min(spare_j / latent_j);
            let melted = vessel.withdraw_phase(&solvent, Moles(melting), Phase::Solid);
            vessel.deposit(solvent.clone(), melted, Phase::Liquid);
            let left_j = spare_j - melted.0 * latent_j;
            vessel.temperature = Kelvin(settle_from(vessel, pure_k, left_j, cp));
            events.push(Event::state_changed(
                vessel.id,
                solvent,
                Phase::Solid,
                Phase::Liquid,
                Kelvin(pure_k),
                0.0,
                melted,
            ));
            vessel.solution = None;
            return Ok(events);
        }
        // NaN denotes an unadmitted root, not a pure-water fallback. Do
        // not allow IEEE comparisons to silently skip its model refusal.
        if !t.freezing_k.is_finite()
            && (frozen_water || (liquid_water && now <= crate::states::BRINE_MODEL_MIN_K))
        {
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.partial-freezing-cap",
                    "the partial-freezing model boundary at {temperature} °C: further cooling needs salt crystallisation and a solute-specific eutectic phase diagram",
                    vec![("temperature".to_string(), Slot::number(format!(
                        "{:.1}", Kelvin(crate::states::BRINE_MODEL_MIN_K).to_celsius()
                    )))],
                ),
            ));
            return Ok(events);
        }
        let closed_boil = if liquid_water {
            closed_boil_k(vessel, &solvent, liquid_moles, now, t.boiling_elevation())
        } else {
            None
        };
        // Ice in the vessel melts before anything boils.
        let melts = frozen_water && now > t.freezing_k;
        // A solution whose chemistry has just been settled at the boil may
        // stand a hair above it.
        let settled = vessel.solution.is_some() && !curve.pure();
        let boils_from = t.boiling_k + if settled { AT_THE_BOIL_K } else { 0.0 };
        let boils = liquid_water
            && !melts
            && closed_boil.map_or(now >= boils_from, |settled| settled < now);
        // Boiling is not refused past the range. Liquid water above its
        // boiling point is energy delivered and never spent, so it boils at
        // the last temperature the model stands for, and the boundary is
        // named beside it.
        if liquid_water && now < t.freezing_k && !t.within_model_range() {
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                t.solvent.out_of_range_reason(solute_molality),
            ));
            return Ok(events);
        }

        if liquid_water && now < t.freezing_k {
            if solute_molality > 0.0
                && t.freezing_k <= activity.coldest_k()
                && activity.lowest.is_none()
                && activity.measured.is_none()
                && now <= crate::states::BRINE_MODEL_MIN_K
            {
                let reason = Phrase::new(
                    "not-modeled.partial-freezing-boundary",
                    "the partial-freezing model boundary at {temperature} °C: below this point salt crystallisation and a solute-specific eutectic phase diagram are required, so the bench will not extrapolate a colligative relation whose solvent activity it can no longer place",
                    vec![(
                        "temperature".to_string(),
                        Slot::number(format!(
                            "{:.1}",
                            Kelvin(crate::states::BRINE_MODEL_MIN_K).to_celsius()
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
            // Energy that would have to leave to get this cold, spent on
            // freezing instead.
            let excess_j = vessel.energy_between(now, t.freezing_k);
            // Keep enough liquid water to stay inside the explicit brine
            // boundary. Solutes remain in the liquid compartment, so their
            // particle amount is current molality times current solvent kg.
            let liquid_kg = liquid_moles * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            let particle_moles = solute_molality * liquid_kg;
            // Two caps, and which one bites decides which sentence the
            // refusal carries. The eutectic one is about the PHASE DIAGRAM
            // below 252 K; the activity one is about the solvent model
            // running out of fitted range. Telling a freeze-concentrated
            // syrup about salt crystallisation would be the wrong reason
            // confidently given.
            let coldest = activity.end_k();
            let eutectic_cap = t.solvent.particle_molality_freezing_at(coldest);
            let activity_cap = t.solvent.ceiling_molality;
            let ceiling = eutectic_cap.min(activity_cap);
            let boundary_reason = if activity_cap < eutectic_cap || activity.measured.is_some() {
                t.solvent.out_of_range_reason(activity_cap)
            } else {
                Phrase::new(
                    "not-modeled.partial-freezing-cap",
                    "the partial-freezing model boundary at {temperature} °C: further cooling needs salt crystallisation and a solute-specific eutectic phase diagram",
                    vec![(
                        "temperature".to_string(),
                        Slot::number(format!(
                            "{:.1}",
                            Kelvin(crate::states::BRINE_MODEL_MIN_K).to_celsius()
                        )),
                    )],
                )
            };
            let minimum_liquid_moles = if particle_moles > 0.0 {
                particle_moles / ceiling / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL
            } else {
                0.0
            };
            let maximum_freezing = (liquid_moles - minimum_liquid_moles).max(0.0);
            // Where the curve ends at a measured point, what lies beyond it has
            // been settled above.
            let bounded = particle_moles > 0.0 && activity.lowest.is_none();
            if bounded && maximum_freezing < liquid_moles {
                // The thermodynamic cap is DEFINED at 252 K; re-forming
                // a_w from subtracted water could round it below that
                // domain. This endpoint is not an inverted/clamped root.
                let cap_temperature = if eutectic_cap <= activity_cap {
                    coldest
                } else {
                    crate::states::transitions_with(activity, ceiling, pressure_kpa)
                        .0
                        .freezing_k
                };
                let residual = vessel.energy_between(now, cap_temperature)
                    - maximum_freezing * water_fusion_enthalpy_at(cap_temperature, activity);
                let uncertainty = cap_energy_roundoff_j(
                    vessel,
                    maximum_freezing,
                    liquid_moles,
                    particle_moles,
                    activity,
                    cap_temperature,
                );
                // An unresolvable comparison is still refused before any
                // mutation: never turn arithmetic noise into an energy sink.
                if !residual.is_finite() || !uncertainty.is_finite() {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::ModelBoundary,
                        boundary_reason.clone(),
                    ));
                    return Ok(events);
                }
                // A positive endpoint residual: the delivered cooling is more
                // than freezing down to the boundary can absorb. Refusing it
                // used to leave the WHOLE liquid supercooled — 1 mol/kg
                // sucrose reached −81.6 °C with no ice at all, which no real
                // solution does. Ice forms as far as the boundary allows
                // (that is the computed part: liquidus, latent heat, energy
                // all close there), and only the remainder is spent as
                // sensible cooling of the ice and the retained brine below
                // the boundary, with the boundary named. Energy is
                // conserved exactly; the uncertain part is said to be
                // uncertain rather than replaced by an impossible state.
                if residual > 0.0 {
                    if maximum_freezing <= PHASE_PROPOSAL_MOLES {
                        events.push(Event::not_modeled(
                            vessel.id,
                            crate::ops::NotModelledCause::ModelBoundary,
                            boundary_reason.clone(),
                        ));
                        return Ok(events);
                    }
                    for p in vessel.contents.iter_mut() {
                        if p.species == solvent && p.phase == Phase::Liquid {
                            p.moles = Moles((p.moles.0 - maximum_freezing).max(0.0));
                        }
                    }
                    vessel.contents.retain(|p| {
                        p.species != solvent || p.phase != Phase::Liquid || p.moles.0 > 1e-12
                    });
                    vessel.deposit(solvent.clone(), Moles(maximum_freezing), Phase::Solid);
                    let below = settle_from(vessel, cap_temperature, -residual, cp).max(0.0);
                    vessel.temperature = Kelvin(below);
                    events.push(Event::state_changed(
                        vessel.id,
                        solvent.clone(),
                        Phase::Liquid,
                        Phase::Solid,
                        Kelvin(t.freezing_k),
                        -t.freezing_depression(),
                        Moles(maximum_freezing),
                    ));
                    vessel.solution = None;
                    events.push(retain_brine(
                        vessel,
                        Kelvin(cap_temperature),
                        boundary_reason,
                    ));
                    return Ok(events);
                }
            }
            let freezing = self_consistent_phase_transfer(
                vessel,
                maximum_freezing,
                true,
                liquid_moles,
                particle_moles,
                activity,
                pressure_kpa,
            );
            let reached_boundary = bounded
                && maximum_freezing < liquid_moles - 1e-12
                && freezing >= maximum_freezing - 1e-12;

            if freezing <= PHASE_PROPOSAL_MOLES {
                if reached_boundary {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::ModelBoundary,
                        boundary_reason.clone(),
                    ));
                }
                return Ok(events);
            }

            for p in vessel.contents.iter_mut() {
                if p.species == solvent && p.phase == Phase::Liquid {
                    p.moles = Moles((p.moles.0 - freezing).max(0.0));
                }
            }
            // Prune only the source water phase this transfer depleted.
            // All other phases and reagent stock retain their owned amounts.
            vessel
                .contents
                .retain(|p| p.species != solvent || p.phase != Phase::Liquid || p.moles.0 > 1e-12);
            vessel.deposit(solvent.clone(), Moles(freezing), Phase::Solid);

            let settled = if reached_boundary {
                // The liquidus of the brine the cap stopped at, not the
                // declared temperature itself: the two are the same number
                // when the eutectic cap is what bit (it is defined by
                // inverting this relation at 252 K), and they are not when
                // the solvent model's own range ran out first, which is a
                // warmer place to stop.
                Kelvin(if eutectic_cap <= activity_cap {
                    coldest
                } else {
                    crate::states::transitions_with(activity, ceiling, pressure_kpa)
                        .0
                        .freezing_k
                })
            } else if freezing < liquid_moles - 1e-12 {
                // Coexistence defines the temperature, and the bisection
                // above chose `freezing` so that this is also where the
                // energy balance puts it. Under the dilute law this was
                // `t.freezing_k`, the plateau the pass started from; it is
                // now the plateau the pass arrives at, which is the same
                // number whenever the liquidus did not move.
                Kelvin(liquidus_after_freezing(
                    freezing,
                    liquid_moles,
                    particle_moles,
                    activity,
                    pressure_kpa,
                ))
            } else {
                // All of it froze; what is left over chills the ICE, at
                // ice's own heat capacity. The deposit above has already
                // happened, so re-reading the vessel is re-reading the
                // phase: 37.7 J/(mol·K) rather than liquid water's 75.3,
                // which is the difference between −39 °C and −78 °C for a
                // beaker cooled with 60 kJ.
                let leftover =
                    excess_j - freezing * water_fusion_enthalpy_at(t.freezing_k, activity);
                // Absolute zero is still the floor. `cool` clamps there and
                // says how much it could not remove; re-deriving the deficit
                // from the clamped temperature can ask for more than the
                // ice has, and a negative kelvin is not an answer.
                Kelvin(settle_from(vessel, t.freezing_k, -leftover, cp).max(0.0))
            };
            vessel.temperature = settled;

            events.push(Event::state_changed(
                vessel.id,
                solvent.clone(),
                Phase::Liquid,
                Phase::Solid,
                Kelvin(t.freezing_k),
                -t.freezing_depression(),
                Moles(freezing),
            ));
            // Ice has no pH. Withdraw the aqueous answer rather than
            // leave a stale one beside a frozen vessel.
            vessel.solution = None;
            if reached_boundary {
                events.push(retain_brine(vessel, settled, boundary_reason));
            }
        } else if frozen_water && now > t.freezing_k {
            // Melting, with the same plateau in reverse — and the same
            // solve, for the same reason and with the same asymmetry if it
            // is left out.
            //
            // Melting DILUTES: the liquidus rises as the ice returns, while
            // the vessel cools as latent heat is absorbed. Sized against the
            // plateau it started from, a melt overshoots past the plateau it
            // creates, and the next pass freezes the water back — which is
            // the freezing branch's failure wearing the other sign. Nothing
            // in the corpus rang this way, because the coupled loop reaches
            // coexistence from the freezing side; leaving one direction
            // solved and the other stepped would be a bug waiting for the
            // first vessel that arrives from above.
            let available_j = vessel.energy_between(t.freezing_k, now);
            let liquid_kg = liquid_moles * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            let particle_moles = solute_molality * liquid_kg;
            let floor = melting_floor(vessel, false);
            let melting = self_consistent_phase_transfer(
                vessel,
                frozen_moles,
                false,
                liquid_moles,
                particle_moles,
                activity,
                pressure_kpa,
            );

            if melting <= PHASE_PROPOSAL_MOLES {
                return Ok(events);
            }
            for p in vessel.contents.iter_mut() {
                if p.species == solvent && p.phase == Phase::Solid {
                    p.moles = Moles((p.moles.0 - melting).max(0.0));
                }
            }
            vessel
                .contents
                .retain(|p| p.species != solvent || p.phase != Phase::Solid || p.moles.0 > 1e-12);
            vessel.deposit(solvent.clone(), Moles(melting), Phase::Liquid);

            let settled = if melting < frozen_moles - 1e-12 {
                // Coexistence again, and again the solve above chose
                // `melting` so that the energy balance agrees with it.
                Kelvin(
                    liquidus_after_freezing(
                        -melting,
                        liquid_moles,
                        particle_moles,
                        activity,
                        pressure_kpa,
                    )
                    .max(floor),
                )
            } else {
                // The same correction as the freezing branch: what is left
                // once the last of the ice has gone warms LIQUID water.
                Kelvin(settle_from(
                    vessel,
                    t.freezing_k,
                    available_j - melting * water_fusion_enthalpy_at(t.freezing_k, activity),
                    cp,
                ))
            };
            vessel.temperature = settled;

            events.push(Event::state_changed(
                vessel.id,
                solvent.clone(),
                Phase::Solid,
                Phase::Liquid,
                Kelvin(t.freezing_k),
                -t.freezing_depression(),
                Moles(melting),
            ));
            // The solvent mass changed; molalities and activities describe
            // the old brine until the phase-coupled solver re-runs chemistry.
            vessel.solution = None;
        } else if boils {
            // Open or held at one pressure, water boils at that pressure's
            // boiling point. Shut in a fixed space, it boils until its own
            // steam holds it, at the temperature `closed_boil_k` solves for.
            let mut open_boiling = 0.0;
            let mut carried = crate::steam::Carried::default();
            if closed_boil.is_none() {
                open_boiling = curve.boil_off(vessel, now);
                carried = curve.carried(open_boiling);
            }
            // The last trace of a solution that boils dry holds on to any
            // temperature; what was seen to boil is what went before it.
            let rest = curve.at((liquid_moles - open_boiling).max(liquid_moles * 1e-2));
            let boiling_k = closed_boil.unwrap_or(rest.k);
            let latent_per_mole = water_vaporisation_j(boiling_k, closed_boil.is_some());
            // KID-6: the plateau at the top of the heating curve.
            //
            // Freezing and melting above have paid latent heat since they
            // were written; boiling announced the transition, left the water
            // liquid, and let the temperature run wherever the energy put
            // it. Heating juice on paper reached **670 °C with liquid water
            // still in the ledger** — a state the lv3 register named
            // honestly and the lv1 register reported as "the water is
            // boiling — look at the steam!" beside a mass that had not
            // moved. Pure water escaped this because it routes to the CEA
            // minimiser above 250 °C and gets vaporised there; anything with
            // a solute in it stayed on the aqueous path and simply cooked.
            //
            // Same arithmetic as the melting branch, in the other direction:
            // the energy above the boiling point buys vapour, and the
            // temperature holds at the boiling point until it has bought all
            // of it.
            let available_j = vessel.energy_between(boiling_k, now);
            let boiling = if closed_boil.is_some() {
                (available_j / latent_per_mole).min(liquid_moles)
            } else {
                open_boiling
            };
            let latent_total = liquid_moles * latent_per_mole;
            let crystals_j = curve.crystal_heat_j(liquid_moles * 1e-9, boiling_k);
            let boiled_dry = boiling >= liquid_moles;
            // Water that belongs to an acid stays, and is heated.
            let beyond = if closed_boil.is_none() && !boiled_dry {
                let held = crate::acid_nitrates::water_held(vessel);
                let stopped = held > 0.0 && liquid_moles - boiling <= held * (1.0 + 1e-9);
                stopped.then(|| curve.spare_j(vessel, now, boiling).max(0.0))
            } else {
                None
            };

            if boiling <= crate::OBSERVABLE_MOLES {
                return Ok(events);
            }
            events.extend(carried.leave(vessel));
            if !boiled_dry {
                // What concentrating the solution cost was part of the
                // balance above, so the ledger moves with it.
                let left =
                    curve.heat_with(liquid_moles - boiling, boiling_k, vessel.solution_heat());
                vessel.set_solution_heat(left);
                vessel.temperature = Kelvin(boiling_k);
            } else {
                vessel.temperature = Kelvin(boiling_k);
                vessel.fold_solution_heat();
            }
            for p in vessel.contents.iter_mut() {
                if p.species == solvent && p.phase == Phase::Liquid {
                    let left = if boiled_dry { 0.0 } else { p.moles.0 - boiling };
                    p.moles = Moles(left.max(0.0));
                }
            }
            vessel
                .contents
                .retain(|p| p.species != solvent || p.phase != Phase::Liquid || p.moles.0 > 1e-12);
            // What the water that is left cannot hold has come out of it.
            if !boiled_dry && curve.salts.is_some() {
                for out in crate::solubility::crystallise(vessel) {
                    events.push(out.event(vessel.id));
                }
            }
            // Sealed, the steam is headspace and the pressure says so; open,
            // it leaves the room and the balance notices. Either way the
            // matter is accounted for rather than left behind as a liquid
            // that is somehow above its boiling point.
            if vessel.retain_gas(solvent.clone(), Moles(boiling)) {
                events.push(Event::GasContained {
                    vessel: vessel.id,
                    species: solvent.clone(),
                    moles: Moles(boiling),
                });
            } else {
                events.push(Event::GasEvolved {
                    vessel: vessel.id,
                    species: solvent.clone(),
                    moles: Moles(boiling),
                });
            }

            // What is left once the last of the water has gone is spread
            // over whatever the vessel still holds — the steam, if the
            // flask is sealed, or the solute left behind. A vessel boiled
            // dry and open holds nothing, and `settle_from` then falls back
            // to the pre-transition figure: that under-reports the final
            // temperature, and never the plateau itself, which is the
            // observation the curve is for.
            //
            // Heat from a reaction reaches the steam as well: it leaves as
            // hot as what stays behind. A burner boils the water off first
            // and only then heats the residue.
            let settled = if let Some(beyond) = beyond {
                Kelvin(settle_from(vessel, boiling_k, beyond, cp))
            } else if !boiled_dry {
                Kelvin(boiling_k)
            } else {
                let steam_left = matches!(vessel.headspace, crate::vessel::Headspace::Open);
                let shares = steam_left && vessel.heat_input.is_none();
                if shares {
                    vessel.deposit(solvent.clone(), Moles(boiling), Phase::Gas);
                }
                let k = settle_from(
                    vessel,
                    boiling_k,
                    available_j - latent_total - carried.heat_j + crystals_j,
                    cp,
                );
                if shares {
                    vessel.withdraw_phase(&solvent, Moles(boiling), Phase::Gas);
                }
                Kelvin(k)
            };
            vessel.temperature = settled;

            // The steam that holds a closed vessel's water sets its boiling
            // point; the trapped air does not.
            let (pressure_kpa, shifted_by, boiling_route) = match closed_boil {
                Some(settled) => (
                    water_saturation_kpa(settled - t.boiling_elevation()).unwrap_or(pressure_kpa),
                    settled - t.boiling_elevation() - crate::states::WATER_BOILING_K,
                    crate::states::BoilingRoute::ClearedCorrelation,
                ),
                None => (pressure_kpa, t.boiling_pressure_shift(), boiling_route),
            };
            if boiling_route != crate::states::BoilingRoute::NormalBoilingPoint {
                events.push(Event::BoilingPointRouted {
                    vessel: vessel.id,
                    species: solvent.clone(),
                    pressure_kpa,
                    boiling: Kelvin(boiling_k),
                    shifted_by,
                    route: boiling_route,
                    model: crate::states::solvent_row()
                        .and_then(|row| row.saturation_model())
                        .unwrap_or("no cleared correlation")
                        .to_owned(),
                });
            }
            events.push(Event::state_changed(
                vessel.id,
                solvent.clone(),
                Phase::Liquid,
                Phase::Gas,
                Kelvin(boiling_k),
                if closed_boil.is_some() {
                    t.boiling_elevation()
                } else {
                    rest.elevation
                },
                Moles(boiling),
            ));
            // Boiled dry, there is no solution left to wonder about.
            if !rest.within && !boiled_dry {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    curve.out_of_range_reason((liquid_moles - boiling).max(liquid_moles * 1e-9)),
                ));
            }
            // The solvent mass changed, so every molality and activity the
            // aqueous engine solved for describes water that has left.
            if let Some(solution) = &vessel.solution {
                if solution.ph.is_finite() {
                    vessel.last_settled_ph = Some(solution.ph);
                }
            }
            vessel.solution = None;

            // Boiled DRY, not merely boiling. Said here and not in the
            // honesty pass because here there is evidence: this branch
            // just removed the water, so "no water, and something is
            // still filed as dissolved" cannot be confused with a vessel
            // that never had any. `evaporate` says the same sentence for
            // the same reason, and they share it (`stranded_solutes`)
            // rather than each composing their own.
            let dry = !vessel
                .contents
                .iter()
                .any(|p| p.species == solvent && p.phase == Phase::Liquid)
                && !vessel.contents.iter().any(|p| p.phase == Phase::Liquid);
            if dry {
                // The decidable residue is booked first (`dryness`); only
                // what remains is named stranded.
                let residue = crate::dryness::crystallise_to_dryness(vessel);
                events.extend(residue.events);
                events.extend(crate::dryness::residue_heat_capacity_event(vessel));
                let stranded = residue.stranded;
                if !stranded.is_empty() {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::NoSolver,
                        stranded_solutes(&stranded),
                    ));
                }
            }
        }

        Ok(events)
    }
}
