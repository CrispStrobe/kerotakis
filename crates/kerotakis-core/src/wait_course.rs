//! How warm a vessel is in the course of a timed step.
//!
//! The clocks run before the solve: when a rate at a metal is asked for, the room
//! and the slow reactions have had the whole step, and the vessel stands where they
//! left it. What a metal does in that time depends on the temperatures in between.
//! They run from where the step began to where the clocks ended, as fast as the room
//! evens out a difference, with what the open surface cools and what the reaction
//! itself warms:
//!
//! `C dT/dt = q(t) - g (T - T_room)`, less the evaporation,
//!
//! where `q` comes from the rate that is being followed. The warmth only sets a
//! rate; the solve that follows owns every joule.

use crate::drying::{Airing, Surface};
use crate::vessel::{ThermalMode, Vessel};

/// The reaction warms the vessel by no more than this in one step, K.
const STEP_K: f64 = 0.1;

/// Part of the time the room needs to even out a difference, in one step.
const STEP_OF_FADING: f64 = 0.02;

/// A solution does not get warmer than this by a reaction in it, K.
const BOILS_K: f64 = 373.15;

/// Over so many kelvin a stretch of the step dries as if at one temperature.
const STRETCH_K: f64 = 1.0;

/// And over no more than this part of the step.
const STRETCH_OF_STEP: f64 = 0.05;

/// Less warmth than this does not change a rate that could be seen, K.
pub(crate) const FELT_K: f64 = 0.01;

/// The heat of what dissolved oxidants did to metals, as a trial solve of the
/// step found it.
#[derive(Default)]
pub(crate) struct ReleasedHeat {
    joules: f64,
    /// Oxidant and the moles of it that reached metal in the trial.
    reached: Vec<(&'static str, f64)>,
}

impl ReleasedHeat {
    pub(crate) fn new(joules: f64, reach: &[(&'static str, &'static str, f64)]) -> Self {
        let mut reached: Vec<(&'static str, f64)> = Vec::new();
        for &(oxidant, _, moles) in reach {
            match reached.iter_mut().find(|(o, _)| *o == oxidant) {
                Some((_, total)) => *total += moles,
                None => reached.push((oxidant, moles)),
            }
        }
        Self { joules, reached }
    }

    /// The heat (J) released while a mole of this oxidant reaches metal. Two
    /// oxidants at work together share one vessel, so each is given all of it.
    pub(crate) fn per_mole(&self, oxidant: &str) -> f64 {
        self.reached
            .iter()
            .find(|(o, moles)| *o == oxidant && *moles > 0.0)
            .map_or(0.0, |(_, moles)| self.joules / moles)
    }
}

/// A step that takes time, for what happens at the solids in it.
pub(crate) struct Timed {
    pub(crate) seconds: f64,
    pub(crate) tip_speed_m_s: f64,
    /// Where the vessel stood before any clock ran, K.
    pub(crate) began_k: f64,
    pub(crate) heat: ReleasedHeat,
}

pub(crate) struct Course {
    seconds: f64,
    began_k: f64,
    /// Where the clocks left the vessel.
    ended_k: f64,
    /// The surface that dries meanwhile.
    surface: Option<Surface>,
    /// J/K, or none where a bath holds the temperature.
    capacity: Option<f64>,
    /// Share of a difference that the glass evens out in a second.
    glass: f64,
    elapsed: f64,
    /// What the reaction has warmed less what the surface has cooled, K.
    warmed: f64,
    /// What the reaction alone has warmed, and would have without a room, K.
    reaction_k: f64,
    released_k: f64,
    /// The stretches so far as the reaction had the vessel, and where the one
    /// under way began, s and K. What dries in them is not in them.
    stretches: Vec<Airing>,
    since: (f64, f64),
}

impl Course {
    pub(crate) fn of(vessel: &Vessel, step: &Timed) -> Self {
        let capacity = vessel.heat_capacity();
        let capacity = (matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && capacity > 0.0)
            .then_some(capacity);
        // Only a step the clock noted has the room in it: a stirred beaker is not
        // cooled by it.
        let conductance = vessel
            .airings
            .iter()
            .filter_map(|airing| airing.room)
            .map(|(conductance, _)| conductance)
            .next_back();
        Self {
            seconds: step.seconds,
            began_k: step.began_k,
            ended_k: vessel.temperature.0,
            // What dries is the clock's too.
            surface: conductance.and_then(|_| Surface::of(vessel)),
            glass: capacity.zip(conductance).map_or(0.0, |(c, g)| g / c),
            capacity,
            elapsed: 0.0,
            warmed: 0.0,
            reaction_k: 0.0,
            released_k: 0.0,
            stretches: Vec::new(),
            since: (0.0, step.began_k),
        }
    }

    /// The temperature now, K.
    pub(crate) fn now(&self) -> f64 {
        self.at(self.warmed)
    }

    fn at(&self, warmed: f64) -> f64 {
        // Share of the way from the beginning to the end that is still to go.
        let whole = self.glass * self.seconds;
        let left = (self.seconds - self.elapsed).max(0.0);
        let to_go = if whole > 1e-9 {
            (-self.glass * self.elapsed).exp() * (-self.glass * left).exp_m1() / (-whole).exp_m1()
        } else {
            left / self.seconds
        };
        let plain = self.ended_k + (self.began_k - self.ended_k) * to_go;
        (plain + warmed).min(BOILS_K.max(plain))
    }

    /// The mean of where the clocks began and ended, K.
    pub(crate) fn halfway(&self) -> f64 {
        0.5 * (self.began_k + self.ended_k)
    }

    /// The longest step over which one temperature will do, while the reaction
    /// gives off this much, W.
    pub(crate) fn step(&self, watts: f64) -> f64 {
        let mut step = f64::INFINITY;
        if self.glass > 0.0 {
            // It evens out ever more slowly.
            step = STEP_OF_FADING / self.glass * (1.0 + 0.1 * self.elapsed * self.glass);
        }
        let watts = watts.abs().max(self.drying_w());
        match self.capacity {
            Some(capacity) if watts > 0.0 => step.min(STEP_K * capacity / watts),
            _ => step,
        }
    }

    fn drying_w(&self) -> f64 {
        self.surface.as_ref().map_or(0.0, |s| s.watts(self.now()))
    }

    /// Share of the heat the reaction gave off that is still in the vessel at the
    /// end of the step; none if it gave off nothing.
    pub(crate) fn heat_kept(&self) -> Option<f64> {
        let rest = (self.seconds - self.elapsed).max(0.0);
        (self.released_k != 0.0)
            .then(|| self.reaction_k * (-self.glass * rest).exp() / self.released_k)
    }

    /// How the open vessel stood in the room, for what dries in it; nothing if the
    /// reaction gave off no heat or no room is there.
    pub(crate) fn airings(&self) -> Option<Vec<Airing>> {
        let conductance = self.glass * self.capacity?;
        if self.released_k == 0.0 || conductance <= 0.0 {
            return None;
        }
        let mut stretches = self.stretches.clone();
        let (since, _) = self.since;
        if since < self.elapsed {
            stretches.push(self.stretch(conductance));
        }
        let rest = self.seconds - self.elapsed;
        if rest > 0.0 {
            stretches.push(Airing {
                seconds: rest,
                from_k: self.at(self.reaction_k),
                room: Some((conductance, crate::clock::ROOM_TEMPERATURE.0)),
            });
        }
        Some(stretches)
    }

    /// The stretch under way, held at the middle of its two ends.
    fn stretch(&self, conductance: f64) -> Airing {
        let (since, from_k) = self.since;
        let mean = 0.5 * (from_k + self.at(self.reaction_k));
        Airing {
            seconds: self.elapsed - since,
            from_k: mean,
            room: Some((conductance, mean)),
        }
    }

    /// Time goes by in which the reaction gives off this much heat.
    pub(crate) fn pass(&mut self, seconds: f64, joules: f64) {
        let drying = self.drying_w() * seconds;
        self.elapsed += seconds;
        let Some(capacity) = self.capacity else {
            return;
        };
        let x = self.glass * seconds;
        let kept = if x > 1e-9 { -(-x).exp_m1() / x } else { 1.0 };
        self.warmed = self.warmed * (-x).exp() + (joules - drying) / capacity * kept;
        self.reaction_k = self.reaction_k * (-x).exp() + joules / capacity * kept;
        self.released_k += joules / capacity;
        let here = self.at(self.reaction_k);
        let (since, from_k) = self.since;
        if (here - from_k).abs() >= STRETCH_K
            || self.elapsed - since >= STRETCH_OF_STEP * self.seconds
        {
            self.stretches.push(self.stretch(self.glass * capacity));
            self.since = (self.elapsed, here);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::{Phase, SpeciesId};
    use crate::units::{Kelvin, Moles};

    fn step(seconds: f64, began_k: f64) -> Timed {
        Timed {
            seconds,
            tip_speed_m_s: 0.0,
            began_k,
            heat: ReleasedHeat::default(),
        }
    }

    fn water(ends_k: f64) -> Vessel {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        vessel.deposit(SpeciesId::new("water"), Moles(5.534), Phase::Liquid);
        vessel.temperature = Kelvin(ends_k);
        // Nothing dries under a lid.
        vessel.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(0.2),
        };
        vessel.airings.push(Airing {
            seconds: 1.0,
            from_k: ends_k,
            room: Some((0.2, 298.15)),
        });
        vessel
    }

    #[test]
    fn a_hot_beaker_cools_as_the_room_has_it() {
        let capacity = water(323.15).heat_capacity();
        let at = |t: f64| 298.15 + 45.0 * (-0.2 * t / capacity).exp();
        let vessel = water(at(1800.0));
        let mut course = Course::of(&vessel, &step(1800.0, 343.15));
        for t in [0.0, 600.0, 1200.0, 1800.0] {
            assert!((course.now() - at(t)).abs() < 0.02, "{t}: {}", course.now());
            course.pass(600.0, 0.0);
        }
    }

    /// Steady heat against the room settles at `q/g` above it.
    #[test]
    fn steady_heat_settles_above_the_room() {
        let mut course = Course::of(&water(343.15), &step(1e5, 343.15));
        for _ in 0..1000 {
            course.pass(100.0, 100.0);
        }
        assert!((course.now() - 348.15).abs() < 0.01, "{}", course.now());
    }

    /// Heat given off evenly is kept as the clock has it, and heat given off at once
    /// has the whole wait to go.
    #[test]
    fn early_heat_is_gone_sooner() {
        let vessel = water(298.15);
        let step = step(2000.0, 298.15);
        let x = 0.2 * 2000.0 / vessel.heat_capacity();
        let mut even = Course::of(&vessel, &step);
        assert_eq!(even.heat_kept(), None);
        for _ in 0..200 {
            even.pass(10.0, 5.0);
        }
        let mut early = Course::of(&vessel, &step);
        early.pass(1.0, 1000.0);
        let close = |a: Option<f64>, b: f64| assert!((a.unwrap() - b).abs() < 1e-3, "{a:?} {b}");
        close(even.heat_kept(), -(-x).exp_m1() / x);
        close(early.heat_kept(), (-x).exp());
        // The stretches fill the wait, and the early heat is in them.
        for course in [even, early] {
            let stretches = course.airings().unwrap();
            let whole: f64 = stretches.iter().map(|a| a.seconds).sum();
            assert!((whole - 2000.0).abs() < 1e-6, "{whole}");
            let hottest = stretches.iter().map(|a| a.from_k).fold(0.0, f64::max);
            assert!(hottest > 299.0, "{hottest}");
        }
    }

    #[test]
    fn a_bath_holds_and_a_stirred_beaker_keeps_its_heat() {
        let mut vessel = water(298.15);
        vessel.airings.clear();
        let step = step(600.0, 298.15);
        let mut stirred = Course::of(&vessel, &step);
        stirred.pass(600.0, 2.0 * vessel.heat_capacity());
        assert!((stirred.now() - 300.15).abs() < 1e-9);
        vessel.thermal_mode = ThermalMode::Thermostatted(Kelvin(298.15));
        let mut bath = Course::of(&vessel, &step);
        bath.pass(600.0, 5000.0);
        assert_eq!(bath.now(), 298.15);
    }

    #[test]
    fn heat_belongs_to_the_oxidant_that_reached_the_metal() {
        let heat = ReleasedHeat::new(300.0, &[("H+", "Zn", 1e-3), ("H+", "Mg", 2e-3)]);
        assert!((heat.per_mole("H+") - 1e5).abs() < 1e-6);
        assert_eq!(heat.per_mole("Cu+2"), 0.0);
        assert_eq!(ReleasedHeat::default().per_mole("H+"), 0.0);
    }
}
