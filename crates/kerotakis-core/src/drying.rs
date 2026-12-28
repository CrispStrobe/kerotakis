//! An open vessel dries: its liquids leave by the surface into the room's air.
//!
//! Each volatile liquid goes by the pressure it has over the mixture
//! ([`crate::gas_boundary`]), less what the room's air already holds of it,
//! through two layers of air in series:
//!
//! * the column between the surface and the rim, which is still unless the
//!   gas at its foot is the lighter one and the column wide enough to turn over
//!   (Hollands's relation for layers, with the onset Buell and Catton worked out
//!   for upright cylinders with conducting walls);
//! * the air above the mouth, which the vapour itself sets moving, up or down.
//!   Dollet and Boulogne weighed discs of water of many sizes at half
//!   humidity: `Sh = (π/2)(0.31 Gr^0.18 + 0.48)` times pure diffusion.
//!
//! The heat of vaporisation comes from the liquid and the room makes it good
//! through the glass, so a beaker settles a little below the room's
//! temperature. A solution dries more slowly the stronger it gets and stops
//! where its own vapour is no more than the room's; what the water that is left
//! cannot hold crystallises on the way ([`crate::solubility`]).
//!
//! The same two layers bring water in where the vapour in the vessel is thinner
//! than the room's: into a strong solution, onto a salt whose saturated solution
//! is that dry (it counts as one from the first drop on), into a beaker colder
//! than the dew point. The salt is taken to cover the bottom.
//!
//! A dry salt that would not flow away still goes to the crystal that stands
//! beside such air, where the steam over its crystals was measured
//! ([`crate::phase_route`]): white copper sulfate turns blue, sodium
//! phosphate crumbles. It goes as fast as the air brings or takes the water; a
//! crust or a slow crystal may hold it up longer.
//!
//! Not modelled: draughts; water taken by a reaction (quicklime); a dry salt under an organic liquid; a layer that floats on another liquid,
//! which counts as leaving the one below it open; gases dissolved in the
//! water, which the film clocks own; and what dries while the contents still
//! have a melting, freezing or boiling point between them and the room's
//! temperature.
//!
//! # Sources
//!
//! * B. Dollet, F. Boulogne, "Natural convection above circular disks of
//!   evaporating liquids", arXiv:1704.03243.
//! * K. G. T. Hollands, Int. J. Heat Mass Transfer 27 (1984) 466, and
//!   J. C. Buell, I. Catton, J. Heat Transfer 105 (1983) 255: not read; both as
//!   programmed in the `ht` library. The onset is a fit of ours to its values,
//!   within 9 % for columns from a quarter to two and a half times as high as
//!   wide.
//! * E. N. Fuller, P. D. Schettler, J. C. Giddings, Ind. Eng. Chem. 58 (1966)
//!   19, for diffusivities: not read; as taught in H. S. Fogler's and
//!   R. S. Subramanian's course pages.
//! * T. R. Marrero, E. A. Mason, J. Phys. Chem. Ref. Data 1 (1972) 3, for
//!   water in air.
//! * ISO 554 for the room: its first standard atmosphere has 50 % humidity.

use crate::co_boiling::Volatile;
use crate::constants::GAS_CONSTANT;
use crate::ops::{Event, VapourPath};
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::Vessel;

/// Relative humidity of the room.
pub const ROOM_HUMIDITY: f64 = 0.5;

const GRAVITY: f64 = 9.81;
const AIR_G_PER_MOL: f64 = 28.97;
/// Kinematic viscosity of air at 25 °C, m²/s, and its Prandtl number.
const AIR_VISCOSITY: f64 = 1.5e-5;
const PRANDTL: f64 = 0.71;
/// Oil floating this deep or deeper covers the water, m.
const OIL_COVERS_M: f64 = 1e-3;
/// Below this nothing is booked, mol.
const TRACE: f64 = 1e-9;

/// Diffusivity in air at 1 atm, m²/s.
fn diffusivity(key: &str, t: f64) -> f64 {
    if key == "water" {
        return 1.87e-10 * t.powf(2.072);
    }
    let Some(data) = species::lookup_key(key) else {
        return 1e-5;
    };
    let atom = |element: &str| match element {
        "C" => 16.5,
        "H" => 1.98,
        "O" => 5.48,
        "N" => 5.69,
        "S" => 17.0,
        // No value was read for the heavier halogens; it counts for little.
        _ => 19.5,
    };
    let volume: f64 = crate::stoich::parse_formula(data.formula)
        .map(|formula| formula.counts.iter().map(|(e, n)| atom(e) * n).sum())
        .unwrap_or(100.0);
    let masses = 1.0 / data.molar_mass + 1.0 / AIR_G_PER_MOL;
    1e-7 * t.powf(1.75) * masses.sqrt() / (volume.cbrt() + 20.1_f64.cbrt()).powi(2)
}

/// How many times faster than by diffusion a layer of air `height` m high in a
/// pipe `width` m wide carries vapour up, at a Rayleigh number on its height.
fn turning_over(rayleigh: f64, height: f64, width: f64) -> f64 {
    let slender = height / width;
    let onset = 1708.0 * (1.0 + 1.596 * slender.powi(2) + 1.985 * slender.powi(4));
    if rayleigh.is_nan() || rayleigh <= onset {
        return 1.0;
    }
    let walls = 1.0 - (-0.95 * ((rayleigh / onset).cbrt() - 1.0)).exp();
    1.0 + 1.40 * (1.0 - onset / rayleigh) + ((rayleigh / 5803.0).cbrt() - 1.0).max(0.0) * walls
}

/// The mouth of a vessel and how far below it the liquid stands, m.
#[derive(Debug, Clone, Copy)]
struct Mouth {
    width: f64,
    diffusion_m: f64,
    below: f64,
}

// Keep the initial volume and profile outside the evaporation substeps.
// Dividing the whole volume by a narrow bore would put the surface above the rim.
/// The mouth once so many litres have come in, or less than nothing gone.
fn mouth_at(vessel: &Vessel, area: f64) -> impl Fn(f64) -> Mouth {
    let liters = vessel.liquid_volume().0;
    let custom = crate::foam::custom_flask(&vessel.label);
    let glass = crate::clock::glassware_thermal(&vessel.label);
    move |come| {
        let filled = (liters + come).max(0.0);
        if let Some(profile) = &custom {
            let (width, below) = profile.opening(filled);
            Mouth {
                width,
                below,
                diffusion_m: profile.air_path_m(below),
            }
        } else {
            let below = (glass.height_m - filled / 1000.0 / area).max(0.0);
            Mouth {
                width: glass.diameter_m,
                below,
                diffusion_m: below,
            }
        }
    }
}

impl Mouth {
    /// The air's part of the way out, as metres of still air for a vapour of
    /// diffusivity `d`; `lift` is by how much of itself the gas at the liquid
    /// is lighter than the room's air, negative where it is heavier.
    fn still_air_m(self, d: f64, t: f64, lift: f64) -> f64 {
        let viscosity = AIR_VISCOSITY * (t / 298.15).powf(1.75);
        let radius = self.width / 2.0;
        let grashof = GRAVITY * lift.abs() * radius.powi(3) / viscosity.powi(2);
        let moved = std::f64::consts::FRAC_PI_2 * (0.31 * grashof.powf(0.18) + 0.48);
        // Diffusion alone from a disc: 4 D R Δc over its area.
        let above = std::f64::consts::PI * radius / 4.0 / moved.max(1.0);
        let rayleigh = GRAVITY * lift.max(0.0) * self.below.powi(3) / viscosity.powi(2) * PRANDTL;
        let column = if self.below > 0.0 {
            self.diffusion_m / turning_over(rayleigh, self.below, self.width)
        } else {
            0.0
        };
        // Both relations were measured for one vapour. Another one crosses the
        // moving air as the cube root of its Schmidt number has it.
        let water = diffusivity("water", t);
        above * (d / water).cbrt() + column
    }
}

/// Moles a second of each liquid out through the mouth, less than nothing where
/// water comes in from the room, and what acid beside the water would see: moles
/// a second of water, were the room dry.
struct Flow {
    leaving: Vec<f64>,
    water_into_dry_air: f64,
    /// Pressure of the water's vapour, atm.
    water_atm: f64,
}

/// Pressure of the water's vapour in the room, atm.
fn room_water_atm(room_k: f64) -> f64 {
    ROOM_HUMIDITY * crate::solve::water_saturation_kpa(room_k).unwrap_or(0.0)
        / crate::dryness::ATMOSPHERE_KPA
}

fn flow(liquids: &[Volatile], t: f64, room_k: f64, activity: f64, mouth: Mouth) -> Flow {
    let vapours = crate::gas_boundary::vapours_atm(liquids, t, activity);
    let room_water = room_water_atm(room_k);
    // Near the boil the vapour drives itself out; at it, boiling owns it.
    let sum = vapours.iter().sum::<f64>();
    let fill = if sum > 0.97 { 0.97 / sum } else { 1.0 };
    let mass = |key: &str| species::lookup_key(key).map_or(AIR_G_PER_MOL, |d| d.molar_mass);
    let mut there = AIR_G_PER_MOL;
    for (liquid, vapour) in liquids.iter().zip(&vapours) {
        there += vapour * fill * (mass(liquid.key) - AIR_G_PER_MOL);
    }
    let room = AIR_G_PER_MOL + room_water * (mass("water") - AIR_G_PER_MOL);
    let lift = 1.0 - there / t / (room / room_k);
    let film_k = 0.5 * (t + room_k);
    let moles_per_m3 = crate::constants::STANDARD_ATMOSPHERE / (GAS_CONSTANT * film_k);
    let area = std::f64::consts::PI * mouth.width.powi(2) / 4.0;
    // The vapours push the air aside: Stefan's logarithm over the difference.
    let total = sum * fill;
    let push = if total > 1e-6 {
        -(-total).ln_1p() / total
    } else {
        1.0
    };
    let mut out = Flow {
        leaving: Vec::with_capacity(liquids.len()),
        water_into_dry_air: 0.0,
        water_atm: 0.0,
    };
    for (liquid, vapour) in liquids.iter().zip(&vapours) {
        let d = diffusivity(liquid.key, film_k);
        let through = area * moles_per_m3 * push * d / mouth.still_air_m(d, film_k, lift);
        let mut over = vapour * fill;
        if liquid.key == "water" {
            out.water_into_dry_air = through * over;
            out.water_atm = over;
            over -= room_water;
        }
        out.leaving.push(through * over);
    }
    out
}

/// What is in a vessel, taken apart into ions and water: the salts and hydrates
/// that lie there as crystals with those that are dissolved. With any amount of
/// water, what that cannot hold comes out again, so a dry salt reads as its own
/// saturated solution.
struct Melted {
    vessel: Vessel,
    /// Its water, that of the crystals included, mol.
    water: f64,
    /// Less than this is read as this much, mol: the last drop between crystals.
    drop: f64,
    /// What its salts hold as their wettest crystals, mol.
    full: f64,
}

/// Share of a dry salt's moles that a first drop of water has.
const FIRST_DROP: f64 = 0.01;

/// Share of a salt that lies there as a crystal in any case.
const SEED: f64 = 1e-6;

impl Melted {
    fn of(vessel: &Vessel) -> Self {
        let mut apart = Vessel::new(vessel.id, &vessel.label);
        let (mut water, mut salt, mut full) = (0.0, 0.0, 0.0);
        for portion in &vessel.contents {
            let moles = portion.moles.0;
            let key = portion.species.0.as_str();
            if portion.phase == Phase::Liquid && key == "water" {
                water += moles;
            } else if portion.phase == Phase::Aqueous {
                apart.deposit(portion.species.clone(), portion.moles, Phase::Aqueous);
            } else if portion.phase == Phase::Solid {
                let Some(ions) = species::lookup_key(key)
                    .and_then(|data| crate::electrolyte::ions_of(data.formula.split('·').next()?))
                else {
                    continue;
                };
                for (ion, count) in crate::electrolyte::counted(ions) {
                    apart.deposit(SpeciesId::new(ion), Moles(moles * count), Phase::Aqueous);
                }
                water += moles * crate::solubility::crystal_water(key);
                salt += moles;
                // Its crystals are there to grow on.
                let crystal = crate::solubility::rows_for_melts()
                    .find(|row| row.is_a_form(key))
                    .map_or(key, |row| &row.crystal);
                apart.deposit(SpeciesId::new(crystal), Moles(SEED * moles), Phase::Solid);
                full += moles * crate::phase_route::most_waters(key);
            }
        }
        Self {
            vessel: apart,
            water,
            drop: FIRST_DROP * salt,
            full,
        }
    }

    /// ln of the water's activity with `more` moles of water in it at `t`, or
    /// nothing where no measurement tells.
    fn read(&self, more: f64, t: f64) -> Option<f64> {
        let water = (self.water + more).max(self.drop);
        // With less than its crystals hold nothing is liquid. It wets as soon as
        // the solution beside the wettest of them would draw water.
        self.read_whole(water, t)
            .or_else(|| self.read_whole(self.full + self.drop, t))
    }

    fn read_whole(&self, water: f64, t: f64) -> Option<f64> {
        let mut vessel = self.vessel.clone();
        vessel.deposit(SpeciesId::new("water"), Moles(water), Phase::Liquid);
        vessel.temperature = Kelvin(t);
        crate::solubility::crystallise_by_the_curves(&mut vessel);
        let solutes = crate::electrolyte::Solutes::of(&vessel)?;
        let reading = solutes.activity_at(solutes.water(), t)?;
        Some(reading.ln_water_activity)
    }
}

/// The water's activity as a solution dries or takes up water.
struct Strength {
    start: f64,
    read_at_start: f64,
    particles: f64,
    water: f64,
    /// The vessel, where something is dissolved in it.
    solution: Option<Vessel>,
    /// The last reading: water left, mol, and the activity there.
    last: (f64, f64),
    /// The crystals and the solution as one, once water comes in.
    melted: Option<Melted>,
    acid: Option<crate::electrolyte::LoneAcid>,
}

impl Strength {
    /// An acid alone with its water was measured at every strength.
    fn of_acid(vessel: &Vessel, water: f64) -> Option<Self> {
        let acid = crate::electrolyte::LoneAcid::of(vessel)?;
        let ln = acid.ln_water_activity(water, vessel.temperature.0);
        Some(Self {
            start: ln.exp(),
            read_at_start: ln,
            particles: 0.0,
            water,
            solution: Some(vessel.clone()),
            last: (water, ln.exp()),
            melted: None,
            acid: Some(acid),
        })
    }

    fn of(vessel: &Vessel, water: f64) -> Self {
        if let Some(acid) = Self::of_acid(vessel, water).filter(|_| water > 0.0) {
            return acid;
        }
        let start = crate::solve::vessel_water_activity(vessel).max(1e-6);
        let particles = if start > 0.0 && start < 1.0 {
            water * (1.0 / start - 1.0)
        } else {
            0.0
        };
        let mut out = Self {
            start,
            read_at_start: 0.0,
            particles,
            water,
            solution: (particles > 0.0).then(|| vessel.clone()),
            last: (water, start),
            melted: None,
            acid: None,
        };
        out.read_at_start = out.read(water, vessel.temperature.0);
        out
    }

    /// ln of the activity with `water` moles left at `t`, by the boiling
    /// points measured or, without, by Raoult's law.
    fn read(&self, water: f64, t: f64) -> f64 {
        let Some(mut vessel) = self.solution.clone() else {
            return 0.0;
        };
        for portion in &mut vessel.contents {
            if portion.species.0 == "water" && portion.phase == Phase::Liquid {
                portion.moles.0 *= water / self.water;
            }
        }
        vessel.temperature = Kelvin(t);
        crate::solubility::crystallise_by_the_curves(&mut vessel);
        crate::electrolyte::Solutes::of(&vessel)
            .and_then(|solutes| solutes.activity_at(solutes.water(), t))
            .map_or_else(
                || -(self.particles / water.max(1e-12)).ln_1p(),
                |reading| reading.ln_water_activity,
            )
    }

    /// A dry salt that lies open: nothing where the room is too dry for it. Or an
    /// acid without water.
    fn of_crystals(vessel: &Vessel, seed: f64) -> Option<Self> {
        if let Some(acid) = Self::of_acid(vessel, seed) {
            return Some(acid);
        }
        let melted = Melted::of(vessel);
        if melted.drop <= 0.0 {
            return None;
        }
        let room_k = crate::clock::ROOM_TEMPERATURE.0;
        let start = melted.read(0.0, room_k)?.exp();
        (start < ROOM_HUMIDITY).then(|| Self {
            start,
            read_at_start: start.ln(),
            particles: 0.0,
            water: seed,
            solution: Some(vessel.clone()),
            last: (seed, start),
            melted: Some(melted),
            acid: None,
        })
    }

    /// The activity with `more` moles than there were as it began.
    fn with_more(&mut self, more: f64, t: f64) -> f64 {
        if self.melted.is_none() {
            let vessel = self.solution.as_ref().expect("asked for with a solution");
            let melted = Melted::of(vessel);
            self.read_at_start = melted.read(0.0, vessel.temperature.0).unwrap_or(0.0);
            self.melted = Some(melted);
        }
        let melted = self.melted.as_ref().expect("just made");
        let water = self.water + more;
        let all = melted.water.max(melted.drop);
        if (water - self.last.0).abs() > 0.005 * (all + more) || self.last.0 <= self.water {
            // Without a measurement, by Raoult's law.
            let ln = melted.read(more, t).map_or_else(
                || -(self.particles / water.max(1e-12)).ln_1p(),
                |now| self.start.max(1e-6).ln() + now - self.read_at_start,
            );
            self.last = (water, ln.exp().clamp(0.0, 1.0));
        }
        self.last.1
    }

    /// The activity with that much water, which it need not come to.
    fn look_ahead(&mut self, water: f64, t: f64) -> f64 {
        let last = self.last;
        let activity = self.at(water, t);
        self.last = last;
        activity
    }

    /// Moles of water that a solution or a wet salt has to share out.
    fn whole_water(&self, water: f64) -> f64 {
        if let Some(acid) = &self.acid {
            return water.max(FIRST_DROP * acid.moles);
        }
        self.melted.as_ref().map_or(water, |melted| {
            (melted.water + water - self.water).max(melted.drop)
        })
    }

    fn at(&mut self, water: f64, t: f64) -> f64 {
        if self.solution.is_none() || water <= 0.0 {
            return self.start;
        }
        if let Some(acid) = &self.acid {
            return acid.ln_water_activity(water, t).exp();
        }
        if water > self.water {
            return self.with_more(water - self.water, t);
        }
        // A fiftieth of the water changes the activity by less than counts. Where
        // some comes back the solution is near its rest, and there it does.
        if water < 0.98 * self.last.0 || water > 1.002 * self.last.0 {
            let ln = self.start.ln() + self.read(water, t) - self.read_at_start;
            self.last = (water, ln.exp().clamp(0.0, 1.0));
        }
        self.last.1
    }
}

/// Share of a liquid that may go in one step of the clock before its strength is
/// read again.
const TURNOVER: f64 = 0.05;

/// The shortest step of a stretch is this part of it.
const FINEST: f64 = 960.0;

/// Colder by this much, a solution has other equilibria.
const SETTLES_AGAIN_K: f64 = 0.01;

/// Over so many kelvin the pressure of a vapour is taken as straight.
const STRAIGHT_K: f64 = 2.0;

/// The open surface of a vessel as it stands, for the heat that evaporation takes
/// at any temperature while a rate is followed.
pub(crate) struct Surface {
    liquids: Vec<Volatile>,
    activity: f64,
    mouth: Mouth,
}

impl Surface {
    /// None where nothing evaporates into the room.
    pub(crate) fn of(vessel: &Vessel) -> Option<Self> {
        if !matches!(vessel.headspace, crate::vessel::Headspace::Open) {
            return None;
        }
        let mut liquids = crate::co_boiling::volatiles(vessel);
        let area = crate::clock::free_surface_area_m2(&vessel.label);
        if crate::material::floating_oil_l(vessel) / 1000.0 / area >= OIL_COVERS_M {
            liquids.retain(|liquid| liquid.key != "water");
        }
        (!liquids.is_empty()).then(|| Self {
            activity: crate::solve::vessel_water_activity(vessel),
            mouth: mouth_at(vessel, area)(0.0),
            liquids,
        })
    }

    /// The heat (W) that leaves with the vapour at this temperature.
    pub(crate) fn watts(&self, t: f64) -> f64 {
        let room = crate::clock::ROOM_TEMPERATURE.0;
        let leaving = flow(&self.liquids, t, room, self.activity, self.mouth).leaving;
        (self.liquids.iter().zip(leaving))
            .map(|(liquid, moles)| moles * latent_j(liquid.key, t))
            .sum()
    }
}

fn latent_j(key: &str, t: f64) -> f64 {
    if key == "water" {
        crate::solve::water_vaporisation_j(t, false)
    } else {
        crate::co_boiling::latent_j(key)
    }
}

/// A segment of the passive temperature path. The local heat balance
/// relaxes exponentially, even over long waits. A straight line between
/// endpoints would underestimate the initial cooling.
struct Stretch {
    start_s: f64,
    from_k: f64,
    gap_k: f64,
    per_second: f64,
}

/// Difference between passive cooling with and without surface exchange.
/// Rates see this difference on top of the ODE's own room and reaction
/// heat. Only dry_after_step commits vapour, latent heat and events.
#[derive(Default)]
pub(crate) struct SurfaceCooling {
    path: Vec<Stretch>,
    from_k: f64,
    room_per_second: f64,
    duration_s: f64,
}

impl SurfaceCooling {
    pub(crate) fn predict(vessel: &Vessel, conductance: f64, seconds: f64) -> Self {
        let t = vessel.temperature.0;
        if conductance <= 0.0
            || !matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
            || !matches!(vessel.headspace, crate::vessel::Headspace::Open)
            || !(273.15..373.15).contains(&t)
            || !vessel
                .contents
                .iter()
                .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 0.0)
        {
            return Self::default();
        }
        let capacity = vessel.heat_capacity();
        if capacity <= 0.0 {
            return Self::default();
        }
        let airing = Airing {
            seconds,
            from_k: t,
            room: Some((conductance, crate::clock::ROOM_TEMPERATURE.0)),
        };
        let mut path = Vec::new();
        dry_with_path(
            &mut vessel.clone(),
            &airing,
            0.0,
            &mut Vec::new(),
            Some(&mut path),
        );
        Self {
            path,
            from_k: t,
            room_per_second: conductance / capacity,
            duration_s: seconds,
        }
    }

    pub(crate) fn at(&self, seconds: f64) -> f64 {
        if self.path.is_empty() || seconds <= 0.0 {
            return 0.0;
        }
        let time = seconds.min(self.duration_s);
        let index = self.path.partition_point(|part| part.start_s <= time);
        let part = &self.path[index.saturating_sub(1)];
        let room = crate::clock::ROOM_TEMPERATURE.0;
        let plain = room + (self.from_k - room) * (-self.room_per_second * time).exp();
        let change = part.gap_k * -(-part.per_second * (time - part.start_s)).exp_m1();
        plain - (part.from_k + change)
    }
}

/// A stretch of time that an open vessel stands in the room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Airing {
    pub seconds: f64,
    /// Where the vessel stood as it began, K.
    pub from_k: f64,
    /// The heat the room gives through the glass, W/K, and the temperature it
    /// draws the vessel to, K; none where the vessel is held at its own.
    pub room: Option<(f64, f64)>,
}

/// What drying did to a vessel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dried {
    Nothing,
    /// Less than a thousandth of the water and a hundredth of a kelvin, and
    /// nothing acid.
    Hardly,
    /// What is dissolved has to settle again.
    Stronger,
}

/// Let what a step left in a vessel dry for as long as it stood there. The
/// reactions had it first: an ester that lye splits within a minute has no day
/// to evaporate. Where both are equally slow, too much reacts and too little
/// dries. The vessel ends as much colder than the step left it as drying makes
/// it.
pub(crate) fn dry_after_step(
    vessel: &mut Vessel,
    airings: &[Airing],
    events: &mut Vec<Event>,
) -> Dried {
    let water = SpeciesId::new("water");
    let settled = vessel.temperature.0;
    let was = vessel.moles_of(&water).0;
    let told = events.len();
    let mut colder = 0.0;
    for airing in airings {
        colder = dry(vessel, airing, colder, events);
    }
    tell_once(events, told);
    vessel.temperature = Kelvin((settled - colder).max(0.0));
    vessel.refresh_pressure();
    if events.len() == told {
        return Dried::Nothing;
    }
    crate::dryness::left_dry(vessel, events);
    let acid = events[told..]
        .iter()
        .filter_map(Event::left_as_gas)
        .any(|(_, species, _)| {
            crate::acid_vapour::acids()
                .iter()
                .any(|a| a.acid == species.0)
        });
    let cooled = (settled - vessel.temperature.0).abs() >= SETTLES_AGAIN_K;
    if acid || cooled || (was - vessel.moles_of(&water).0).abs() > 1e-3 * was {
        Dried::Stronger
    } else {
        Dried::Hardly
    }
}

/// One account of each vapour, however many stretches it left in.
fn tell_once(events: &mut Vec<Event>, told: usize) {
    let mut once: Vec<Event> = Vec::new();
    for event in events.drain(told..) {
        let same = once.iter_mut().find_map(|e| match (e, &event) {
            (
                Event::VapourCarried {
                    species,
                    moles: all,
                    ..
                },
                Event::VapourCarried {
                    species: more,
                    moles,
                    ..
                },
            )
            | (
                Event::GasAbsorbed {
                    species,
                    moles: all,
                    ..
                },
                Event::GasAbsorbed {
                    species: more,
                    moles,
                    ..
                },
            ) if species == more => Some((all, moles.0)),
            _ => None,
        });
        if let Some((all, moles)) = same {
            all.0 += moles;
            continue;
        }
        once.push(event);
    }
    events.append(&mut once);
}

/// Dry crystals take water from the room's air into themselves, or lose it to it,
/// step by step to the form that stands beside air of its humidity, as fast as the
/// air above them carries it. The room makes good the heat, a few hundredths of a watt.
fn crystals_in_air(vessel: &mut Vessel, airing: &Airing, area: f64, events: &mut Vec<Event>) {
    let room_k = crate::clock::ROOM_TEMPERATURE.0;
    let room_atm = room_water_atm(room_k);
    let mut t = vessel.temperature.0;
    let capacity = vessel.heat_capacity();
    if let Some((conductance, towards)) = airing.room.filter(|_| capacity > 0.0) {
        // Its mean over the stretch.
        let x = (conductance * airing.seconds / capacity).max(1e-9);
        t = towards - (t - towards) * (-x).exp_m1() / x;
    }
    let Some(full) = crate::solve::water_saturation_kpa(t)
        .map(|kpa| kpa / crate::dryness::ATMOSPHERE_KPA)
        .filter(|atm| *atm > 0.0)
    else {
        return;
    };
    let mouth = mouth_at(vessel, area)(0.0);
    let mut turning: Vec<SpeciesId> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.moles.0 > TRACE)
        .map(|p| p.species.clone())
        .filter(|s| crate::phase_route::turns_in_air(&s.0, t, room_atm).is_some())
        .collect();
    turning.sort();
    turning.dedup();
    let share = 1.0 / turning.len().max(1) as f64;
    for first in turning {
        let mut from = first;
        let mut left = airing.seconds;
        while let Some(step) = crate::phase_route::turns_in_air(&from.0, t, room_atm) {
            let water = [Volatile {
                key: "water",
                moles: 1.0,
            }];
            let out = share * flow(&water, t, room_k, step.over_atm / full, mouth).leaving[0];
            let units = vessel
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Solid && p.species == from)
                .map(|p| p.moles.0)
                .sum::<f64>();
            // The way the pressures say, or none at all.
            if out * step.waters >= 0.0 || units <= TRACE {
                break;
            }
            let turned = units.min(-out * left / step.waters);
            left -= turned * step.waters / -out;
            vessel.withdraw_phase(&from, Moles(turned), Phase::Solid);
            let to = SpeciesId::new(step.to);
            vessel.deposit(to.clone(), Moles(turned), Phase::Solid);
            let water = SpeciesId::new("water");
            let moles = Moles(turned * step.waters.abs());
            if step.waters > 0.0 {
                events.push(Event::GasAbsorbed {
                    vessel: vessel.id,
                    species: water,
                    moles,
                });
                events.push(Event::Hydrated {
                    vessel: vessel.id,
                    anhydrous: from,
                    hydrate: to.clone(),
                    formula_units: Moles(turned),
                    water: moles,
                });
            } else {
                events.push(Event::Dehydrated {
                    vessel: vessel.id,
                    hydrate: from,
                    anhydrous: to.clone(),
                    formula_units: Moles(turned),
                    water: moles,
                    at: Kelvin(t),
                });
                events.push(Event::VapourCarried {
                    vessel: vessel.id,
                    species: water,
                    moles,
                    path: VapourPath::Surface,
                });
            }
            if turned < units || left <= 0.0 {
                break;
            }
            from = to;
        }
    }
}

/// Let the liquids of an open vessel dry through one stretch, which it begins
/// `colder` than noted. Leaves the vessel at the temperature it ends at, and
/// returns by how much that is colder than it would be had nothing dried.
fn dry(vessel: &mut Vessel, airing: &Airing, colder: f64, events: &mut Vec<Event>) -> f64 {
    dry_with_path(vessel, airing, colder, events, None)
}

fn dry_with_path(
    vessel: &mut Vessel,
    airing: &Airing,
    colder: f64,
    events: &mut Vec<Event>,
    mut path: Option<&mut Vec<Stretch>>,
) -> f64 {
    let Airing {
        seconds,
        from_k,
        room,
    } = *airing;
    vessel.temperature = Kelvin((from_k - colder).max(0.0));
    if !(seconds > 0.0 && seconds.is_finite())
        || !matches!(vessel.headspace, crate::vessel::Headspace::Open)
    {
        return colder;
    }
    let mut liquids = crate::co_boiling::volatiles(vessel);
    let area = crate::clock::free_surface_area_m2(&vessel.label);
    if crate::material::floating_oil_l(vessel) / 1000.0 / area >= OIL_COVERS_M {
        liquids.retain(|liquid| liquid.key != "water");
    }
    let mut of_crystals = None;
    if liquids.is_empty() {
        // Nothing here cools by drying: the path is the room's alone.
        if path.is_some() {
            return colder;
        }
        of_crystals = Strength::of_crystals(vessel, TRACE);
        if of_crystals.is_none() {
            crystals_in_air(vessel, airing, area, events);
            return colder;
        }
        // Warm it gives water off: it begins to draw some once it has cooled.
        let start = of_crystals.as_ref().map_or(1.0, |strength| strength.start);
        let draws = |t: f64| {
            crate::solve::water_saturation_kpa(t).is_some_and(|kpa| {
                start * kpa / crate::dryness::ATMOSPHERE_KPA
                    < room_water_atm(crate::clock::ROOM_TEMPERATURE.0)
            })
        };
        let warm = vessel.temperature.0;
        if !draws(warm) {
            let capacity = vessel.heat_capacity();
            let Some((conductance, towards)) =
                room.filter(|&(_, towards)| capacity > 0.0 && towards < warm && draws(towards))
            else {
                return colder;
            };
            let (mut cool, mut hot) = (towards, warm);
            for _ in 0..40 {
                let middle = 0.5 * (cool + hot);
                if draws(middle) {
                    cool = middle;
                } else {
                    hot = middle;
                }
            }
            let wait = capacity / conductance * ((warm - towards) / (cool - towards)).ln();
            if !(wait.is_finite() && wait < seconds) {
                return colder * (-conductance * seconds / capacity).exp();
            }
            let still_colder = colder * (-conductance * wait / capacity).exp();
            let rest = Airing {
                seconds: seconds - wait,
                from_k: cool + still_colder,
                room,
            };
            return dry(vessel, &rest, still_colder, events);
        }
        liquids.push(Volatile {
            key: "water",
            moles: TRACE,
        });
    }
    let began: Vec<f64> = liquids.iter().map(|l| l.moles).collect();
    let water = liquids.iter().position(|l| l.key == "water");
    let mut strength =
        of_crystals.unwrap_or_else(|| Strength::of(vessel, water.map_or(0.0, |at| began[at])));
    let litres = |liquids: &[Volatile]| -> f64 {
        liquids
            .iter()
            .filter_map(|l| {
                let data = species::lookup_key(l.key)?;
                Some(l.moles * data.molar_mass / data.density / 1000.0)
            })
            .sum()
    };
    let heat_capacity = |liquid: &Volatile, t: f64| {
        species::lookup_key(liquid.key).map_or(0.0, |d| {
            crate::states::heat_capacity_at(d, Phase::Liquid, t)
        })
    };
    let mixed = liquids.len() > 1;
    let acids = crate::steam::Solution::acids_by_the_surface(vessel);
    let full = litres(&liquids);
    let opening = mouth_at(vessel, area);
    let mut t = vessel.temperature.0;
    let mut capacity = vessel.heat_capacity();
    // The same vessel, had nothing dried.
    let mut plain = from_k;
    if let Some((conductance, towards)) = room.filter(|_| capacity > 0.0) {
        plain = towards + (plain - towards) * (-conductance * seconds / capacity).exp();
    }
    let mut left = seconds;
    // Water that went into dry air, its temperature and its pressure.
    let (mut dry_water, mut warmth, mut pressed) = (0.0, 0.0, 0.0);
    while left > 0.0 && liquids.iter().any(|l| l.moles > 0.0) {
        let mouth = opening(litres(&liquids) - full);
        let activity = strength.at(water.map_or(0.0, |at| liquids[at].moles), t);
        let room_k = crate::clock::ROOM_TEMPERATURE.0;
        let heat = |flow: &Flow, t: f64| -> f64 {
            flow.leaving
                .iter()
                .zip(&liquids)
                .map(|(rate, l)| rate * latent_j(l.key, t))
                .sum()
        };
        let now = flow(&liquids, t, room_k, activity, mouth);
        let mut dt = left.min(seconds / 48.0);
        // Something hot, or a solution that grows stronger, is not the same for
        // that long.
        if mixed || strength.solution.is_some() {
            let turnover = liquids
                .iter()
                .zip(&now.leaving)
                .filter(|(l, rate)| **rate != 0.0 && l.moles > 0.0)
                .map(|(l, rate)| {
                    let shared = if l.key == "water" {
                        strength.whole_water(l.moles)
                    } else {
                        l.moles
                    };
                    TURNOVER * shared / rate.abs()
                })
                .fold(f64::INFINITY, f64::min);
            dt = dt.min(turnover.max(seconds / FINEST));
        }
        // Nor may it run past the strength at which water neither leaves nor
        // comes.
        if let Some(at) = water.filter(|_| strength.solution.is_some()) {
            let there = liquids[at].moles;
            let turns = |dt: f64, strength: &mut Strength| {
                let then = there - now.leaving[at] * dt;
                let activity = strength.look_ahead(then, t);
                then > 0.0
                    && flow(&liquids, t, room_k, activity, mouth).leaving[at] * now.leaving[at]
                        < 0.0
            };
            while dt > seconds / FINEST && turns(dt, &mut strength) {
                dt *= 0.5;
            }
        }
        let mut to = t;
        let mut rates = now;
        if let Some((conductance, towards)) = room.filter(|_| capacity > 0.0) {
            // The balance of heat is stiff over a day: solved for a short
            // stretch as if it were straight, it still ends at its rest.
            let taken = heat(&rates, t);
            let colder = flow(&liquids, t - 0.5, room_k, activity, mouth);
            let steep = ((taken - heat(&colder, t - 0.5)) / 0.5).max(0.0);
            let pull = (conductance + steep).max(1e-12);
            dt = dt.max((0.5 * capacity / pull).min(left));
            let gap = (conductance * (towards - t) - taken) / pull;
            if gap.abs() > STRAIGHT_K {
                dt = dt.min(-(-STRAIGHT_K / gap.abs()).ln_1p() * capacity / pull);
            }
            if let Some(series) = &mut path {
                series.push(Stretch {
                    start_s: seconds - left,
                    from_k: t,
                    gap_k: gap,
                    per_second: pull / capacity,
                });
            }
            let x = pull * dt / capacity;
            to = t + gap * -(-x).exp_m1();
            let mean = t + gap * (1.0 + (-x).exp_m1() / x);
            rates = flow(&liquids, mean, room_k, activity, mouth);
            warmth += rates.water_into_dry_air * dt * mean;
        } else {
            warmth += rates.water_into_dry_air * dt * t;
        }
        // Not past the end of a liquid, nor far along a changing mixture.
        dry_water += rates.water_into_dry_air * dt;
        pressed += rates.water_into_dry_air * dt * rates.water_atm;
        for (liquid, rate) in liquids.iter_mut().zip(&rates.leaving) {
            let gone = (rate * dt).min(liquid.moles);
            liquid.moles -= gone;
            capacity -= gone * heat_capacity(liquid, t);
        }
        t = to;
        left -= dt;
    }
    // Once all is gone, the room warms what is left.
    if let Some((conductance, towards)) = room.filter(|_| left > 0.0) {
        let glass = crate::clock::wall_heat_capacity_j_per_k(&vessel.label);
        let capacity = if capacity > 1e-6 { capacity } else { glass };
        if let Some(series) = &mut path {
            series.push(Stretch {
                start_s: seconds - left,
                from_k: t,
                gap_k: towards - t,
                per_second: conductance / capacity,
            });
        }
        t = towards + (t - towards) * (-conductance * left / capacity).exp();
    }
    if path.is_some() {
        return plain - t;
    }
    for (liquid, was) in liquids.iter().zip(&began) {
        let gone = was - liquid.moles;
        let species = SpeciesId::new(liquid.key);
        if gone < -TRACE {
            vessel.deposit(species.clone(), Moles(-gone), Phase::Liquid);
            events.push(Event::GasAbsorbed {
                vessel: vessel.id,
                species,
                moles: Moles(-gone),
            });
            continue;
        }
        if gone <= TRACE {
            continue;
        }
        let moles = vessel.withdraw_phase(&species, Moles(gone), Phase::Liquid);
        events.push(Event::VapourCarried {
            vessel: vessel.id,
            species,
            moles,
            path: VapourPath::Surface,
        });
    }
    vessel.temperature = Kelvin(t.max(0.0));
    if let (Some(solution), true) = (acids, dry_water > 0.0) {
        // Not more than the solution was, whose strength is read as that much
        // of its water goes.
        let beside = dry_water.min(0.9 * strength.water);
        let carried =
            solution.carried_below_the_boil(beside, warmth / dry_water, pressed / dry_water);
        events.extend(carried.leave(vessel));
    }
    if mixed {
        // The room has long made good the heat of parting; this keeps the
        // account of what is still mixed.
        crate::hmix::excess_taken_from(vessel);
    }
    vessel.refresh_pressure();
    plain - t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::VesselId;

    const DAY: f64 = 86_400.0;

    fn beaker(contents: &[(&str, f64, Phase)]) -> Vessel {
        let mut vessel = Vessel::new(VesselId(1), "beaker");
        for (key, moles, phase) in contents {
            vessel.deposit(SpeciesId::new(key), Moles(*moles), *phase);
        }
        vessel.temperature = crate::clock::ROOM_TEMPERATURE;
        vessel
    }

    fn airing(vessel: &Vessel, seconds: f64) -> Airing {
        let glass = crate::clock::ambient_conductance_w_per_k(&vessel.label);
        Airing {
            seconds,
            from_k: vessel.temperature.0,
            room: Some((glass, crate::clock::ROOM_TEMPERATURE.0)),
        }
    }

    fn dried(vessel: &mut Vessel, seconds: f64) -> f64 {
        let was = vessel.moles_of(&SpeciesId::new("water")).0;
        let airing = airing(vessel, seconds);
        dry(vessel, &airing, 0.0, &mut Vec::new());
        was - vessel.moles_of(&SpeciesId::new("water")).0
    }

    #[test]
    fn cooling_for_rates_tracks_the_surface_without_spending_water_twice() {
        let mut vessel = beaker(&[("water", 12.0, Phase::Liquid)]);
        let g = crate::clock::ambient_conductance_w_per_k(&vessel.label);
        let before = vessel.clone();
        let cooling = SurfaceCooling::predict(&vessel, g, 120.0);
        assert!(cooling.at(120.0) > 0.0);
        assert_eq!(vessel.temperature, before.temperature);
        assert!(dried(&mut vessel, 120.0) > 0.0);
        let actual = before.temperature.0 - vessel.temperature.0;
        assert!((actual - cooling.at(120.0)).abs() < 1e-4);
        vessel.thermal_mode = crate::vessel::ThermalMode::Thermostatted(vessel.temperature);
        assert_eq!(SurfaceCooling::predict(&vessel, g, 120.0).at(120.0), 0.0);
    }

    #[test]
    fn rates_follow_the_drying_path_through_hot_and_cold_waits() {
        for c in [5.0, 52.0] {
            let mut v = beaker(&[
                ("water", 2.77, Phase::Liquid),
                ("ethanol", 0.003, Phase::Liquid),
            ]);
            v.temperature = Kelvin(273.15 + c);
            let before = serde_json::to_string(&v).unwrap();
            let g = crate::clock::ambient_conductance_w_per_k(&v.label);
            let forecast = SurfaceCooling::predict(&v, g, 600.0);
            assert_eq!(forecast.at(0.0), 0.0);
            assert_eq!(serde_json::to_string(&v).unwrap(), before);
            for seconds in [60.0, 300.0, 600.0] {
                let mut sample = v.clone();
                let a = airing(&sample, seconds);
                let actual = dry(&mut sample, &a, 0.0, &mut Vec::new());
                let expected = forecast.at(seconds);
                assert!(
                    (actual - expected).abs() < 0.015,
                    "{c} {seconds} {expected} {actual}"
                );
            }
            // The cold sample warms towards the dew point. Condensation
            // and evaporation can nearly cancel over the full ten minutes.
            let mut final_sample = v.clone();
            let final_drop = dry(&mut final_sample, &airing(&v, 600.0), 0.0, &mut Vec::new());
            assert!((forecast.at(600.0) - final_drop).abs() < 1e-10);
            if c < 25.0 {
                assert!(forecast.at(60.0) < 0.0, "{}", forecast.at(60.0));
            } else {
                assert!(forecast.at(600.0) > 0.02);
            }
            v.headspace = crate::vessel::Headspace::Sealed {
                volume: crate::units::Liters(1.0),
            };
            assert_eq!(SurfaceCooling::predict(&v, g, 600.0).at(600.0), 0.0);
        }
    }

    /// Water in air at 25 °C has 0.25 cm²/s, ethanol 0.12 and acetone 0.11.
    #[test]
    fn heavy_vapours_spread_more_slowly() {
        for (key, cm2) in [("water", 0.25), ("ethanol", 0.12), ("propanone", 0.11)] {
            assert!(species::lookup_key(key).is_some(), "{key}");
            let d = diffusivity(key, 298.15) * 1e4;
            assert!((d / cm2 - 1.0).abs() < 0.1, "{key}: {d}");
        }
    }

    /// Sparrow and co-workers weighed pans of water cooler than the room, full
    /// to the rim: Sh = 0.764 Sc^(1/3) Ra^0.205 on the diameter, for Ra from
    /// 2·10⁴ to 6·10⁵ (as given by Bower and Saylor 2009). Other pans in another
    /// room than the relation used here comes from.
    #[test]
    fn full_pans_dry_as_others_have_weighed_them() {
        for (width, lift) in [(0.089, -0.004), (0.15, -0.004), (0.18, -0.003)] {
            let t = 295.0;
            let d = diffusivity("water", t);
            let nu = AIR_VISCOSITY * (t / 298.15_f64).powf(1.75);
            let ra = GRAVITY * -lift * width * width * width / nu.powi(2) * PRANDTL;
            assert!((2e4..6e5).contains(&ra), "{ra}");
            let measured = width / (0.764 * (nu / d).cbrt() * ra.powf(0.205));
            let mouth = Mouth {
                width,
                below: 0.0,
                diffusion_m: 0.0,
            };
            let ours = mouth.still_air_m(d, t, lift);
            assert!(
                (0.55..1.2).contains(&(ours / measured)),
                "{ours} {measured}"
            );
        }
    }

    /// Below the rim the air has to be crossed first, at most by diffusion.
    #[test]
    fn a_narrow_column_stays_still_and_a_wide_one_turns_over() {
        assert_eq!(turning_over(1e5, 0.10, 0.016), 1.0);
        assert!(turning_over(1e5, 0.05, 0.10) > 2.0);
    }

    #[test]
    fn a_beaker_of_water_loses_a_gram_or_two_a_day_and_stays_near_the_room() {
        let mut vessel = beaker(&[("water", 5.55, Phase::Liquid)]);
        let grams = crate::constants::WATER_MOLAR_MASS_G_PER_MOL * dried(&mut vessel, DAY);
        assert!((0.5..3.0).contains(&grams), "{grams}");
        // Air of 25 °C and 50 % has its wet bulb at 18 °C.
        let c = vessel.temperature.0 - 273.15;
        assert!((18.0..25.0).contains(&c), "{c}");
    }

    #[test]
    fn a_day_is_the_sum_of_its_hours() {
        let start = [
            ("water", 2.0, Phase::Liquid),
            ("ethanol", 0.5, Phase::Liquid),
        ];
        let (mut once, mut hourly) = (beaker(&start), beaker(&start));
        let long = dried(&mut once, DAY);
        let short: f64 = (0..24).map(|_| dried(&mut hourly, DAY / 24.0)).sum();
        assert!((long / short - 1.0).abs() < 0.03, "{long} {short}");
        let spirit = |v: &Vessel| v.moles_of(&SpeciesId::new("ethanol")).0;
        assert!((spirit(&once) - spirit(&hourly)).abs() < 0.01);
    }

    #[test]
    fn spirit_loses_its_alcohol_first() {
        let mut vessel = beaker(&[
            ("water", 2.0, Phase::Liquid),
            ("ethanol", 0.5, Phase::Liquid),
        ]);
        let water = dried(&mut vessel, DAY) / 2.0;
        let ethanol = 1.0 - vessel.moles_of(&SpeciesId::new("ethanol")).0 / 0.5;
        assert!(ethanol > 3.0 * water, "{ethanol} {water}");
    }

    /// Over its saturated solution salt holds 75 % humidity and magnesium
    /// chloride 33 % (Greenspan 1977): in a room of 50 % one dries up and the
    /// other does not.
    #[test]
    fn salt_dries_up_and_magnesium_chloride_stays_wet() {
        let salt = [
            ("water", 0.5, Phase::Liquid),
            ("Na+", 0.01, Phase::Aqueous),
            ("Cl-", 0.01, Phase::Aqueous),
        ];
        let mut vessel = beaker(&salt);
        dried(&mut vessel, 60.0 * DAY);
        assert!(vessel.moles_of(&SpeciesId::new("water")).0 < 1e-6);
        let mut vessel = beaker(&[
            ("water", 0.5, Phase::Liquid),
            ("Mg+2", 0.02, Phase::Aqueous),
            ("Cl-", 0.04, Phase::Aqueous),
        ]);
        dried(&mut vessel, 60.0 * DAY);
        let left = vessel.moles_of(&SpeciesId::new("water")).0;
        assert!((0.05..0.35).contains(&left), "{left}");
        // At rest: nothing more goes.
        assert!(dried(&mut vessel, 10.0 * DAY) < 0.05 * left);
    }

    /// A film of water is gone within hours, and by the next day the glass has
    /// the room's temperature again.
    #[test]
    fn a_vessel_that_dried_up_warms_again() {
        let mut vessel = beaker(&[("water", 0.02, Phase::Liquid), ("SiO2", 0.1, Phase::Solid)]);
        dried(&mut vessel, DAY);
        assert_eq!(vessel.moles_of(&SpeciesId::new("water")).0, 0.0);
        let below = crate::clock::ROOM_TEMPERATURE.0 - vessel.temperature.0;
        assert!(below.abs() < 0.01, "{below}");
    }

    /// A hot solution, a solution that turns to crystals: one long wait is worth
    /// many short ones.
    #[test]
    fn long_waits_do_not_run_ahead_of_themselves() {
        let left = |salt: [(&str, f64); 2], kelvin: f64, waits: usize, days: f64| {
            let mut vessel = beaker(&[
                ("water", 0.2767, Phase::Liquid),
                (salt[0].0, salt[0].1, Phase::Aqueous),
                (salt[1].0, salt[1].1, Phase::Aqueous),
            ]);
            vessel.temperature = Kelvin(kelvin);
            for _ in 0..waits {
                dried(&mut vessel, days * DAY / waits as f64);
                // What the aqueous engine does after each wait.
                crate::solubility::crystallise_by_the_curves(&mut vessel);
            }
            vessel.moles_of(&SpeciesId::new("water")).0
        };
        let bittern = [("Mg+2", 0.01), ("Cl-", 0.02)];
        let (one, many) = (
            left(bittern, 370.0, 1, 40.0),
            left(bittern, 370.0, 120, 40.0),
        );
        assert!((0.09..0.19).contains(&many), "{many}");
        assert!((one / many - 1.0).abs() < 0.03, "{one} {many}");
        let brine = [("Na+", 0.0171), ("Cl-", 0.0171)];
        let (one, many) = (left(brine, 298.15, 1, 4.0), left(brine, 298.15, 96, 4.0));
        let gone = |left: f64| 0.2767 - left;
        assert!((gone(one) / gone(many) - 1.0).abs() < 0.03, "{one} {many}");
        assert_eq!(left(brine, 298.15, 1, 20.0), 0.0);
        assert_eq!(left(brine, 298.15, 40, 20.0), 0.0);
    }

    #[test]
    fn a_lid_keeps_the_water_in() {
        let mut vessel = beaker(&[("water", 1.0, Phase::Liquid)]);
        vessel.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(0.2),
        };
        assert_eq!(dried(&mut vessel, DAY), 0.0);
    }

    #[test]
    fn what_leaves_is_told() {
        let mut vessel = beaker(&[
            ("water", 1.0, Phase::Liquid),
            ("propanone", 0.1, Phase::Liquid),
        ]);
        let mut events = Vec::new();
        let airing = airing(&vessel, 3600.0);
        dry(&mut vessel, &airing, 0.0, &mut events);
        for key in ["water", "propanone"] {
            let told: f64 = events
                .iter()
                .filter_map(Event::left_as_gas)
                .filter(|(_, species, _)| species.0 == key)
                .map(|(_, _, moles)| moles.0)
                .sum();
            let was = if key == "water" { 1.0 } else { 0.1 };
            let left = vessel.moles_of(&SpeciesId::new(key)).0;
            assert!(told > 0.0 && (was - left - told).abs() < 1e-12, "{key}");
        }
    }

    /// Per cent of humidity over the saturated solutions at 25 °C: L. Greenspan,
    /// J. Res. Natl. Bur. Stand. 81A (1977) 89, table 2. The bench has none of
    /// them: it has solubilities, boiling points, heats of dilution and pressures
    /// over weaker solutions. Calcium chloride is not in that table.
    #[test]
    fn saturated_salts_hold_the_air_as_dry_as_measured() {
        for (key, measured, within) in [
            ("KOH", 8.23, 2.0),
            ("LiBr", 6.37, 2.0),
            ("LiCl", 11.30, 4.0),
            ("MgCl2", 32.78, 7.5),
            ("NaI", 38.17, 7.0),
            ("K2CO3", 43.16, 2.0),
            ("Mg(NO3)2", 52.89, 6.5),
            ("KI", 68.86, 2.0),
            ("SrCl2", 70.85, 6.0),
            ("NaNO3", 74.25, 2.5),
            ("NaCl", 75.29, 1.0),
            ("NH4Cl", 78.57, 1.0),
            ("(NH4)2SO4", 80.99, 3.0),
            ("KCl", 84.34, 1.0),
            ("KNO3", 93.58, 2.0),
        ] {
            let ln = Melted::of(&beaker(&[(key, 0.1, Phase::Solid)]))
                .read(0.0, 298.15)
                .unwrap();
            let over = 100.0 * ln.exp();
            assert!((over - measured).abs() < within, "{key}: {over}");
        }
    }

    #[test]
    fn what_is_drier_than_the_room_draws_water_from_it() {
        for (key, moles, wet) in [
            ("NaOH", 0.1, true),
            ("CaCl2", 0.09, true),
            ("K2CO3", 0.04, true),
            ("NaCl", 0.17, false),
            ("KNO3", 0.1, false),
            ("CaCO3", 0.1, false),
        ] {
            let mut vessel = beaker(&[(key, moles, Phase::Solid)]);
            let taken = -dried(&mut vessel, 86400.0);
            assert!(vessel.moles_of(&SpeciesId::new("water")).0 >= 0.0);
            // Some tenths of a gram a day, as much as a beaker of water loses.
            let expected = if wet { 0.002..0.08 } else { 0.0..1e-12 };
            assert!(expected.contains(&taken), "{key}: {taken}");
        }
    }

    #[test]
    fn it_stops_where_its_vapour_is_the_rooms() {
        let mut vessel = beaker(&[("NaOH", 0.02, Phase::Solid)]);
        let taken = -dried(&mut vessel, 200.0 * 86400.0);
        let more = Melted::of(&beaker(&[("NaOH", 0.02, Phase::Solid)]));
        let over = more.read(taken, 298.15).unwrap().exp();
        assert!((over - ROOM_HUMIDITY).abs() < 0.01, "{over}");
    }

    #[test]
    fn a_strong_solution_draws_water_and_a_weak_one_loses_it() {
        let lye = |water: f64| {
            beaker(&[
                ("water", water, Phase::Liquid),
                ("Na+", 0.5, Phase::Aqueous),
                ("OH-", 0.5, Phase::Aqueous),
            ])
        };
        assert!(dried(&mut lye(1.5), 3600.0) < 0.0);
        assert!(dried(&mut lye(20.0), 3600.0) > 0.0);
    }

    #[test]
    fn taper_changes_resistance_in_both_directions() {
        let label = "flask_p_pet_3_0x60_120x60_150x20_180x20";
        let glass = crate::foam::custom_flask(label).unwrap();
        // 30 mm neck + 30/3 mm shoulder + 90/9 mm body.
        assert!((glass.air_path_m(0.150) - 0.050).abs() < 1e-12);
        assert!((glass.air_path_m(0.045) - 0.0375).abs() < 1e-12);
        assert!((glass.air_path_m(0.010) - 0.010).abs() < 1e-12);
        assert_eq!(glass.air_path_m(0.0), 0.0);
        let mut vessel = beaker(&[("water", 5.0, Phase::Liquid)]);
        vessel.label = label.into();
        let area = crate::clock::free_surface_area_m2(label);
        let litres = vessel.liquid_volume().0;
        let opening = mouth_at(&vessel, area);
        let full = opening(0.0);
        assert!(opening(-0.5 * litres).diffusion_m > full.diffusion_m);
        assert!(full.diffusion_m < full.below);
        for (celsius, direction) in [(5.0, -1.0), (35.0, 1.0)] {
            let mut sample = vessel.clone();
            sample.temperature = Kelvin(celsius + 273.15);
            assert!(dried(&mut sample, 60.0) * direction > 0.0);
        }
    }

    #[test]
    fn water_condenses_into_a_beaker_colder_than_the_dew_point() {
        let loses = |celsius: f64| {
            let mut vessel = beaker(&[("water", 5.0, Phase::Liquid)]);
            vessel.temperature = Kelvin(celsius + 273.15);
            let airing = Airing {
                seconds: 60.0,
                from_k: vessel.temperature.0,
                room: None,
            };
            let before = vessel.moles_of(&SpeciesId::new("water")).0;
            dry(&mut vessel, &airing, 0.0, &mut Vec::new());
            before - vessel.moles_of(&SpeciesId::new("water")).0
        };
        // At 25 °C and half humidity it lies at 13.9 °C.
        assert!(loses(12.0) < 0.0 && loses(16.0) > 0.0);
    }

    #[test]
    fn a_lid_keeps_the_rooms_water_out() {
        let mut vessel = beaker(&[("CaCl2", 0.09, Phase::Solid)]);
        vessel.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(0.2),
        };
        assert_eq!(dried(&mut vessel, 86400.0), 0.0);
    }

    /// Between the strengths in the table, against Greenewalt's own printed
    /// pressures at 25 C (International Critical Tables III, p. 303).
    #[test]
    fn acid_holds_its_water_as_measured() {
        for (percent, mmhg, off) in [
            (90.0, 0.00765, 0.02),
            (80.0, 0.124, 0.02),
            (60.0, 3.97, 0.02),
            (45.0, 10.9, 0.05),
            (25.0, 19.4, 0.03),
        ] {
            let water = (100.0 - percent) / crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
            let vessel = beaker(&[
                ("water", water, Phase::Liquid),
                ("H2SO4", percent / 98.079, Phase::Liquid),
            ]);
            let acid = crate::electrolyte::LoneAcid::of(&vessel).unwrap();
            let over = acid.ln_water_activity(water, 298.15).exp() * 23.76;
            assert!((over / mmhg - 1.0).abs() < off, "{percent}: {over} {mmhg}");
        }
    }

    /// Strong acid draws water until its vapour is the room's, near 43 %, and
    /// thin acid dries to the same strength.
    #[test]
    fn strong_acid_and_thin_acid_meet() {
        for water in [0.0, 0.05, 30.0] {
            let mut vessel = beaker(&[
                ("water", water, Phase::Liquid),
                ("H2SO4", 0.1, Phase::Liquid),
            ]);
            dried(&mut vessel, 400.0 * DAY);
            let grams = crate::constants::WATER_MOLAR_MASS_G_PER_MOL
                * vessel.moles_of(&SpeciesId::new("water")).0;
            let percent = 980.79 / (9.8079 + grams);
            assert!((41.5..44.5).contains(&percent), "{water}: {percent}");
        }
    }

    /// Pure acid and acid with a little water in it draw much the same, some
    /// hundredths of a mole a day: what a beaker of water loses.
    #[test]
    fn a_first_drop_does_not_fill_the_beaker() {
        let drawn = |water: f64| {
            let mut vessel = beaker(&[
                ("water", water, Phase::Liquid),
                ("H2SO4", 0.374, Phase::Liquid),
            ]);
            -dried(&mut vessel, 2.0 * DAY)
        };
        let (pure, wet) = (drawn(0.0), drawn(0.1));
        assert!((0.05..0.2).contains(&pure), "{pure}");
        assert!((pure / wet - 1.0).abs() < 0.1, "{pure} {wet}");
    }

    /// White copper sulfate turns blue within days, a crumbling phosphate loses all
    /// its water, blue vitriol and salt lie as they are, and a lid stops all of it.
    #[test]
    fn crystals_go_with_the_air() {
        let after = |key: &str, days: f64, lid: bool| {
            let mut vessel = beaker(&[(key, 0.01, Phase::Solid)]);
            if lid {
                vessel.headspace = crate::vessel::Headspace::Sealed {
                    volume: crate::units::Liters(0.2),
                };
            }
            dried(&mut vessel, days * DAY);
            move |key: &str| vessel.moles_of(&SpeciesId::new(key)).0
        };
        let hour = after("CuSO4", 1.0 / 24.0, false)("CuSO4·H2O");
        assert!((1e-4..0.005).contains(&hour), "{hour}");
        for (put_in, days, lid, found) in [
            ("CuSO4", 30.0, false, "chalcanthite"),
            ("CuSO4", 30.0, true, "CuSO4"),
            ("chalcanthite", 300.0, false, "chalcanthite"),
            ("Na2HPO4·12H2O", 60.0, false, "Na2HPO4"),
            ("NaCl", 60.0, false, "NaCl"),
        ] {
            let left = after(put_in, days, lid)(found);
            assert!((left - 0.01).abs() < 1e-9, "{put_in}: {left} {found}");
        }
    }

    /// Whether a salt that flows away has begun to take water into its crystals or
    /// not, it goes on.
    #[test]
    fn a_little_crystal_water_does_not_keep_a_salt_dry() {
        let drawn = |hydrate: f64| {
            let mut vessel = beaker(&[
                ("MgCl2", 0.05 - hydrate, Phase::Solid),
                ("bischofite", hydrate, Phase::Solid),
            ]);
            -dried(&mut vessel, 5.0 * DAY)
        };
        let (dry, begun) = (drawn(0.0), drawn(0.0005));
        assert!(
            begun > 0.05 && (begun / dry - 1.0).abs() < 0.2,
            "{dry} {begun}"
        );
    }

    /// A salt still warm from its first drop of water waits until it has cooled.
    #[test]
    fn a_warm_salt_draws_water_once_it_is_cool() {
        let drawn = |kelvin: f64| {
            let mut vessel = beaker(&[("CaCl2", 0.05, Phase::Solid)]);
            vessel.temperature = Kelvin(kelvin);
            -dried(&mut vessel, 2.0 * DAY)
        };
        let (cool, warm) = (drawn(298.15), drawn(360.0));
        assert!(
            warm > 0.04 && (warm / cool - 1.0).abs() < 0.05,
            "{cool} {warm}"
        );
    }
}
