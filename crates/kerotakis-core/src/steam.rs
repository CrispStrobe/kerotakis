//! What steam carries off with it.
//!
//! A bubble at the boil is water vapour at the pressure of the room, and it
//! takes up whatever gas the water around it gives off, in proportion to the
//! gas's partial pressure over the solution. So boiling drives the ammonia
//! out of ammonia water, the sulfur dioxide out of a sulfite in acid, turns
//! a solution of baking soda into one of washing soda, and brings weak and
//! strong hydrochloric acid to the same constant-boiling mixture.
//!
//! What leaves with the water helps it boil: the solution does so where the
//! water and its companions together hold the pressure of the room.
//!
//! # The law
//!
//! Rayleigh's for an open boil: for every mole of steam `dN` there leave
//! `dn = Y dN` moles of a dissolved gas, `Y` being the ratio of the two
//! partial pressures. The gas's is `n / (H V)` by Henry's law, `H` in
//! mol/(L·atm) at the boil and `V` the litres of solution. For ammonia that
//! makes the vapour some 16 times as rich as the liquid, for carbon dioxide
//! several thousand times: the first bubbles take it all. For acids that come
//! apart in water, and for acetic acid, `Y` was measured
//! ([`crate::acid_vapour`]).
//!
//! What boils off is then remade. Two hydrogen carbonates give the next
//! carbon dioxide and leave a carbonate, and the solution turns alkaline as
//! they do, until a bubble finds next to nothing. The acids and bases already
//! in the solution set how far: every pair a proton apart keeps the ratio the
//! solver found for it, moved with the hydrogen ion, and the protons are
//! counted. The steps are implicit, because the gas leaves far faster than
//! the water.
//!
//! # Below the boil
//!
//! Bubbles of another gas are filled with the same vapour, by the partial
//! pressures at the temperature of the liquid: so fizz over strong
//! hydrochloric acid fumes, and takes ammonia out of its water.
//!
//! # Its limits
//!
//! Only gases with a reviewed Henry coefficient
//! ([`crate::properties::HENRY_COEFFICIENTS`]) and acids with a measured
//! vapour leave; formic acid and other volatile solutes stay. A solution
//! without a settled pH gives up the gas it holds as gas, and nothing is
//! remade.

use crate::constants::GAS_CONSTANT;
use crate::ops::Event;
use crate::species::{self, Phase, SpeciesId, BASE_EQUIVALENTS};
use crate::states::{WATER_BOILING_K, WATER_H_VAP};
use crate::stoich::{parse_formula, Formula};
use crate::units::Moles;
use crate::vessel::Vessel;

const SOLVENT: &str = "water";
const TRACE: f64 = 1e-12;

/// Hydrogen ion beside which the water's own does not count, mol/kg.
const COUNTED_ACID: f64 = 1e-4;

/// No solution of the bench boils below this under a room's pressure.
const COLDEST_BOIL_K: f64 = 200.0;

/// The water is let go in this many parts, each a share of what is left.
const PARTS: usize = 64;

/// The size of the first part beside the even ones, and how many parts it
/// takes to grow to them.
const FIRST_PART: f64 = 1e-3;
const GROWING_PARTS: f64 = 20.0;

/// Boiled dry, the last of the water leaves at this share of the first. The
/// drying of the residue takes over there.
const LAST_WATER: f64 = 1e-3;

/// A gas this many times as rich in the first steam as in the solution is
/// gone before the water boils, and has no say in where it does.
const GONE_BEFORE_THE_BOIL: f64 = 100.0;

/// How a dissolved form leaves.
#[derive(Debug, Clone, Copy)]
enum Vapour {
    /// By Henry's law.
    Gas(&'static crate::properties::HenryCoefficient),
    /// As measured over a strong acid: this is its anion, and a hydrogen ion
    /// goes with it.
    Ions(&'static crate::acid_vapour::Acid),
    /// As measured over an acid that stays whole.
    Molecules(&'static crate::acid_vapour::Acid),
}

impl Vapour {
    fn of(key: &str) -> Option<Self> {
        use crate::acid_vapour::acids;
        if let Some(acid) = acids().iter().find(|a| a.anion.as_deref() == Some(key)) {
            return Some(Self::Ions(acid));
        }
        if let Some(acid) = acids().iter().find(|a| a.anion.is_none() && a.acid == key) {
            return Some(Self::Molecules(acid));
        }
        henry_of(key).map(Self::Gas)
    }

    /// Hydrogen ions a mole of it takes along.
    fn takes_hydrogen(self) -> f64 {
        match self {
            Self::Ions(_) => 1.0,
            _ => 0.0,
        }
    }

    /// Heat it takes to drive a mole of it out, J.
    fn leaving_j(self) -> f64 {
        match self {
            Self::Gas(row) => row.c_kelvin * GAS_CONSTANT,
            Self::Ions(acid) | Self::Molecules(acid) => acid.leaving_j,
        }
    }

    fn species(self, key: &str) -> SpeciesId {
        match self {
            Self::Gas(_) => gas_of(key),
            Self::Ions(acid) | Self::Molecules(acid) => SpeciesId::new(&acid.acid),
        }
    }
}

/// One dissolved form of an acid or base.
#[derive(Debug, Clone)]
struct Form {
    key: String,
    formula: Formula,
    /// Protons above the first form found of its family.
    protons: i32,
    vapour: Option<Vapour>,
}

/// What boiling a solution does to it, besides taking its water.
#[derive(Debug, Clone, Default)]
pub struct Carried {
    /// Gases that left, by their registry key, mol.
    pub gases: Vec<(SpeciesId, f64)>,
    /// Heat it took to drive them out, J.
    pub heat_j: f64,
    /// Dissolved forms and how many moles each has gained.
    changes: Vec<(String, f64)>,
    /// Hydrogen ions gained less hydroxide gained, mol.
    acid: f64,
    /// Oxygen the gases and the forms hold more than before, mol.
    oxygen: f64,
    /// pH the solution ends at, where it had one.
    ph: Option<f64>,
}

/// The dissolved acids, bases and gases of a solution.
#[derive(Debug, Clone)]
pub(crate) struct Solution {
    /// Forms that differ by protons alone stand together.
    families: Vec<Vec<Form>>,
    /// Which of them leave with steam: family and place in it.
    leaving: Vec<(usize, usize)>,
    kw: f64,
    /// Free hydrogen ion there is, over what the pH says.
    hydrogen_per_activity: f64,
    /// Whether there was a pH to read the forms at. Without one no form is
    /// remade from another.
    settled: bool,
    litres_per_mole: f64,
    /// Pressure of the room, atm.
    pressure: f64,
    start: State,
    /// Set where bubbles of another gas carry the vapour off below the boil.
    below: Option<Below>,
}

/// A liquid that does not boil.
#[derive(Debug, Clone, Copy)]
struct Below {
    k: f64,
    /// Pressure of the water's vapour over it, atm.
    water: f64,
}

/// How much there is of each form, by family, and the pH and water beside.
#[derive(Debug, Clone)]
struct State {
    moles: Vec<Vec<f64>>,
    ph: f64,
    water_kg: f64,
}

/// What the dissolved matter does to the boiling point of its water, and the
/// room's pressure on top: kelvin above 100 °C with `water` moles left and
/// so much gone of each thing that leaves.
#[derive(Default)]
pub(crate) struct Raised {
    pub dissolved: f64,
    pub pressure: f64,
    /// Ions that have gone into crystals by then, mol.
    pub crystallised: Vec<(String, f64)>,
}

impl Raised {
    /// How much of a form is still dissolved, of `moles` there would be.
    fn still(&self, form: &Form, moles: f64) -> f64 {
        let out = self.crystallised.iter().find(|(key, _)| *key == form.key);
        (moles - out.map_or(0.0, |(_, out)| *out)).max(0.0)
    }
}

/// A solution at its boiling point.
struct Boil {
    k: f64,
    /// Of each thing that leaves, the moles beside a mole of steam at the
    /// present amount, in the order of [`Solution::leaving`].
    volatility: Vec<f64>,
}

/// The course of a solution as its water boils away.
#[derive(Debug, Clone, Default)]
pub(crate) struct Course {
    points: Vec<Point>,
}

/// One point of it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Point {
    /// Water left, mol.
    pub water: f64,
    /// How far below the boiling point its dissolved matter gives it the
    /// solution boils, for what leaves with the steam, K.
    pub lowered: f64,
    /// Heat spent so far on driving the gases out, J.
    pub heat_j: f64,
    /// Moles gone so far, in the order of [`Solution::leaving`].
    pub gone: Vec<f64>,
}

impl Course {
    /// The course where `water` moles are left.
    pub fn at(&self, water: f64) -> Point {
        let after = self.points.partition_point(|p| p.water > water);
        if after == 0 || after == self.points.len() {
            let mut end = self.points[after.min(self.points.len() - 1)].clone();
            end.water = water;
            return end;
        }
        let (a, b) = (&self.points[after - 1], &self.points[after]);
        let along = (a.water / water).ln() / (a.water / b.water).ln();
        let between = |x: f64, y: f64| x + along * (y - x);
        Point {
            water,
            lowered: between(a.lowered, b.lowered),
            heat_j: between(a.heat_j, b.heat_j),
            gone: a
                .gone
                .iter()
                .zip(&b.gone)
                .map(|(x, y)| between(*x, *y))
                .collect(),
        }
    }
}

fn dissolved_formula(key: &str) -> Option<Formula> {
    let data = species::lookup_key(key)?;
    parse_formula(data.formula.trim_end_matches("(aq)")).ok()
}

/// Whether `base` is `acid` less a proton: either by that alone, or with the
/// water an anhydride takes up, as HCO3- is to CO2.
fn a_proton_apart(acid: &Formula, base: &Formula) -> bool {
    if (acid.charge - base.charge - 1.0).abs() > 1e-9 {
        return false;
    }
    let differs_by = |hydrogen: f64, oxygen: f64| {
        acid.counts.keys().chain(base.counts.keys()).all(|element| {
            let count = |f: &Formula| f.counts.get(element).copied().unwrap_or(0.0);
            let expected = match element.as_str() {
                "H" => hydrogen,
                "O" => oxygen,
                _ => 0.0,
            };
            (count(base) - count(acid) - expected).abs() < 1e-9
        })
    };
    differs_by(-1.0, 0.0) || differs_by(1.0, 1.0)
}

fn charge(form: &Form) -> f64 {
    form.formula.charge
}

/// The gas a dissolved form leaves as.
fn gas_of(key: &str) -> SpeciesId {
    let formula = species::lookup_key(key).map(|d| d.formula.trim_end_matches("(aq)"));
    species::all_species()
        .iter()
        .find(|d| d.standard_phase == Phase::Gas && Some(d.formula) == formula)
        .map_or_else(|| SpeciesId::new(key), |d| SpeciesId::new(d.key))
}

fn liquid_water(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum()
}

/// Whether `base` is `acid` less a proton. Hydrosulfide keeps its own: it is
/// a weaker acid than water.
fn gives_a_proton(acid: &Form, base: &Form) -> bool {
    acid.key != "HS-" && a_proton_apart(&acid.formula, &base.formula)
}

fn henry_of(key: &str) -> Option<&'static crate::properties::HenryCoefficient> {
    let data = species::lookup_key(key)?;
    crate::properties::henry_lookup(data.formula.trim_end_matches("(aq)"))
}

impl Solution {
    /// The solution of a vessel, or `None` where nothing in it leaves with
    /// steam.
    pub fn of(vessel: &Vessel) -> Option<Self> {
        Self::read(vessel, WATER_BOILING_K)
    }

    /// The solution as bubbles of the gases `made` find it, which are at their
    /// own pressure already. `None` where nothing else in it leaves with them.
    pub fn in_bubbles(vessel: &Vessel, made: &[SpeciesId]) -> Option<Self> {
        let k = vessel.temperature.0;
        let mut solution = Self::read(vessel, k)?;
        let families = &solution.families;
        solution.leaving.retain(|&(f, i)| {
            let form = &families[f][i];
            form.vapour
                .is_some_and(|vapour| !made.contains(&vapour.species(&form.key)))
        });
        (!solution.leaving.is_empty()).then_some(solution)
    }

    /// The solution as the air over its surface finds it. Only the acids with a
    /// measured vapour leave that way; dissolved gases are held back by the
    /// water, and the film clocks own them.
    pub fn acids_by_the_surface(vessel: &Vessel) -> Option<Self> {
        let mut solution = Self::read(vessel, vessel.temperature.0)?;
        let families = &solution.families;
        solution.leaving.retain(|&(f, i)| {
            families[f][i]
                .vapour
                .is_some_and(|vapour| !matches!(vapour, Vapour::Gas(_)))
        });
        (!solution.leaving.is_empty()).then_some(solution)
    }

    /// Whether an acid leaves with the steam whose vapour was measured over
    /// its solutions.
    pub fn gives_off_a_measured_acid(&self) -> bool {
        self.leaving.iter().any(|&(f, i)| {
            self.families[f][i]
                .vapour
                .is_some_and(|vapour| !matches!(vapour, Vapour::Gas(_)))
        })
    }

    /// Moles that leave beside a mole of water vapour, all together, from the
    /// liquid at `k` with the water's vapour at `water` atm over it.
    pub fn beside_vapour(&mut self, k: f64, water: f64) -> f64 {
        self.below = Some(Below { k, water });
        if water <= 0.0 {
            return 0.0;
        }
        let raised = Raised::default();
        let boil = self.boil(&self.start, &raised);
        self.leaving
            .iter()
            .zip(&boil.volatility)
            .map(|(&(f, i), volatility)| {
                self.measured_beside(&self.start, &raised, (f, i))
                    .unwrap_or(volatility * self.start.moles[f][i])
            })
            .sum()
    }

    fn read(vessel: &Vessel, k: f64) -> Option<Self> {
        let water = liquid_water(vessel);
        let pressure = vessel.pressure.0 / crate::constants::STANDARD_ATMOSPHERE;
        let volatile = vessel.contents.iter().any(|p| {
            p.phase == Phase::Aqueous && p.moles.0 > 0.0 && Vapour::of(&p.species.0).is_some()
        });
        if !(volatile && water > 0.0 && pressure > 0.0) {
            return None;
        }
        // Heat may have come ahead of the steam it makes.
        let mut at_the_boil = vessel.clone();
        at_the_boil.temperature = crate::units::Kelvin(k);
        let litres_per_mole = at_the_boil.liquid_volume().0 / water;
        let water_kg = water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let mut loose: Vec<(Form, f64)> = Vec::new();
        for portion in &vessel.contents {
            let key = portion.species.0.as_str();
            let dissolved = portion.phase == Phase::Aqueous && !species::is_acid_base_basis(key);
            if !dissolved || portion.moles.0 <= 0.0 {
                continue;
            }
            if let Some((_, moles)) = loose.iter_mut().find(|(form, _)| form.key == key) {
                *moles += portion.moles.0;
                continue;
            }
            let Some(formula) = dissolved_formula(key) else {
                continue;
            };
            let form = Form {
                key: key.to_string(),
                formula,
                protons: 0,
                vapour: Vapour::of(key),
            };
            loose.push((form, portion.moles.0));
        }
        let hydrogen: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.species.0 == "H+")
            .map(|p| p.moles.0 / water_kg)
            .sum();
        // Free acid is counted, and the pH of a strong one says more than
        // there is. Without a solver's word the count is all there is, and so
        // it is where the solver's own model does not reach: strong calcium
        // chloride is no acid, whatever the equations make of it.
        let read_at = vessel
            .solution
            .as_ref()
            .filter(|_| vessel.activity_range_refusal.is_none())
            .map(|solution| solution.ph)
            .filter(|ph| ph.is_finite())
            .or_else(|| (hydrogen > COUNTED_ACID).then(|| -hydrogen.log10()));
        let hydrogen_per_activity = match read_at {
            Some(ph) if hydrogen > COUNTED_ACID => hydrogen / 10f64.powf(-ph),
            _ => 1.0,
        };
        let (mut families, mut moles) = (Vec::new(), Vec::new());
        while let Some((first, there)) = loose.pop() {
            let (mut family, mut amounts) = (vec![first], vec![there]);
            // Without a pH there is nothing to move the pairs by.
            while read_at.is_some() {
                let found = loose.iter().enumerate().find_map(|(at, (form, _))| {
                    family.iter().find_map(|member| {
                        if gives_a_proton(member, form) {
                            Some((at, member.protons - 1))
                        } else if gives_a_proton(form, member) {
                            Some((at, member.protons + 1))
                        } else {
                            None
                        }
                    })
                });
                let Some((at, protons)) = found else { break };
                let (mut form, there) = loose.swap_remove(at);
                form.protons = protons;
                family.push(form);
                amounts.push(there);
            }
            families.push(family);
            moles.push(amounts);
        }
        let mut leaving = Vec::new();
        for (f, family) in families.iter().enumerate() {
            for (i, form) in family.iter().enumerate() {
                if form.vapour.is_some() {
                    leaving.push((f, i));
                }
            }
        }
        Some(Self {
            families,
            leaving,
            kw: 10f64.powf(crate::kinetics::log_kw(k)),
            hydrogen_per_activity,
            settled: read_at.is_some(),
            litres_per_mole,
            pressure,
            start: State {
                moles,
                ph: read_at.unwrap_or(7.0),
                water_kg,
            },
            below: None,
        })
    }

    /// The dissolved forms that leave with steam: their keys, and how many
    /// hydrogen ions go with a mole of each.
    pub fn leaving(&self) -> impl Iterator<Item = (&str, f64)> {
        self.leaving.iter().map(|&(f, i)| {
            let form = &self.families[f][i];
            let hydrogen = form.vapour.map_or(0.0, Vapour::takes_hydrogen);
            (form.key.as_str(), hydrogen)
        })
    }

    /// Free hydrogen ion, mol/kg.
    fn hydrogen(&self, ph: f64) -> f64 {
        10f64.powf(-ph) * self.hydrogen_per_activity
    }

    fn ionic_strength(&self, state: &State, raised: &Raised) -> f64 {
        let ions: f64 = self
            .families
            .iter()
            .flatten()
            .zip(state.moles.iter().flatten())
            .map(|(form, moles)| charge(form).powi(2) * raised.still(form, *moles))
            .sum();
        0.5 * (ions / state.water_kg + self.hydrogen(state.ph) + self.kw / 10f64.powf(-state.ph))
    }

    /// Partial pressure over the water's own, of a form that leaves as
    /// measured; `None` for a gas under Henry's law.
    fn measured_beside(
        &self,
        state: &State,
        raised: &Raised,
        (f, i): (usize, usize),
    ) -> Option<f64> {
        let form = &self.families[f][i];
        let molality = raised.still(form, state.moles[f][i]) / state.water_kg;
        let colder = |acid: &crate::acid_vapour::Acid, strength: f64| {
            self.below
                .map_or(1.0, |below| acid.colder(strength, below.k))
        };
        match form.vapour? {
            Vapour::Gas(_) => None,
            Vapour::Ions(acid) => {
                let strength = self.ionic_strength(state, raised);
                let beside = acid.beside_of_ions(self.hydrogen(state.ph), molality, strength);
                Some(beside * colder(acid, strength))
            }
            Vapour::Molecules(acid) => {
                Some(acid.beside_of_molecules(molality) * colder(acid, molality))
            }
        }
    }

    /// Where the solution boils, and what stands beside its steam there.
    fn boil(&self, state: &State, raised: &Raised) -> Boil {
        if let Some(below) = self.below {
            let water = state.water_kg / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            let litres = self.litres_per_mole * water;
            let volatility = self
                .leaving
                .iter()
                .map(|&(f, i)| match self.families[f][i].vapour {
                    Some(Vapour::Gas(row)) => {
                        let henry = crate::properties::henry_at_t(row, below.k).value;
                        1.0 / (henry * litres * below.water)
                    }
                    _ => 0.0,
                })
                .collect();
            return Boil {
                k: below.k,
                volatility,
            };
        }
        // Vapour pressure of pure water in units of the room's.
        let water_alone = |k: f64| {
            let k = k - raised.pressure;
            (WATER_H_VAP / GAS_CONSTANT * (1.0 / WATER_BOILING_K - 1.0 / k)).exp()
        };
        let top = WATER_BOILING_K + raised.dissolved;
        let bound = 1.0 / water_alone(top + raised.pressure);
        let water = state.water_kg / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let litres = self.litres_per_mole * water;
        let gas = |row, moles: f64, k: f64| {
            let henry = crate::properties::henry_at_t(row, k).value;
            moles / (henry * litres * self.pressure)
        };
        let (mut measured, mut gases) = (1.0, Vec::new());
        for &(f, i) in &self.leaving {
            let moles = state.moles[f][i];
            if let Some(Vapour::Gas(row)) = self.families[f][i].vapour {
                if gas(row, 1.0, WATER_BOILING_K) * water < GONE_BEFORE_THE_BOIL {
                    gases.push((row, moles));
                }
            } else {
                measured += self.measured_beside(state, raised, (f, i)).unwrap_or(0.0);
            }
        }
        let held = |k: f64| {
            let gases: f64 = gases.iter().map(|&(row, moles)| gas(row, moles, k)).sum();
            bound * water_alone(k) * measured + gases
        };
        let (mut low, mut high) = (COLDEST_BOIL_K, top + raised.pressure);
        for _ in 0..40 {
            let middle = 0.5 * (low + high);
            if held(middle) < 1.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        let k = if held(top + raised.pressure) - 1.0 < 1e-9 {
            top + raised.pressure
        } else {
            high
        };
        let volatility = self
            .leaving
            .iter()
            .map(|&(f, i)| match self.families[f][i].vapour {
                Some(Vapour::Gas(row)) => gas(row, 1.0, k) / (bound * water_alone(k)),
                _ => 0.0,
            })
            .collect();
        Boil { k, volatility }
    }

    /// How far below `raised` the solution boils as it stands.
    pub fn lowered(&self, raised: &Raised) -> f64 {
        WATER_BOILING_K + raised.dissolved + raised.pressure - self.boil(&self.start, raised).k
    }

    /// Hydrogen ion less hydroxide, mol.
    fn free_acid(&self, ph: f64, water_kg: f64) -> f64 {
        (self.hydrogen(ph) - self.kw / 10f64.powf(-ph)) * water_kg
    }

    /// Protons held by the solution, over the first form of each family.
    fn protons(&self, state: &State) -> f64 {
        let bound: f64 = self
            .families
            .iter()
            .flatten()
            .zip(state.moles.iter().flatten())
            .map(|(form, moles)| f64::from(form.protons) * moles)
            .sum();
        bound + self.free_acid(state.ph, state.water_kg)
    }

    /// The same families with the hydrogen ion at `ph`: each pair a proton
    /// apart shifts with it.
    fn at(&self, state: &State, ph: f64) -> State {
        let ratio = 10f64.powf(state.ph - ph);
        let moles = self
            .families
            .iter()
            .zip(&state.moles)
            .map(|(family, moles)| {
                if family.len() == 1 {
                    return moles.clone();
                }
                let weigh = |(form, n): (&Form, &f64)| n * ratio.powi(form.protons);
                let weights: Vec<f64> = family.iter().zip(moles).map(weigh).collect();
                let scale =
                    moles.iter().sum::<f64>() / weights.iter().sum::<f64>().max(f64::MIN_POSITIVE);
                weights.iter().map(|weight| weight * scale).collect()
            })
            .collect();
        State {
            moles,
            ph,
            water_kg: state.water_kg,
        }
    }

    /// Bring the forms to where the solution holds `protons`.
    fn settled(&self, state: State, protons: f64) -> State {
        if !self.settled {
            return state;
        }
        // More hydrogen ion, more protons held.
        let (mut low, mut high) = (state.ph - 8.0, state.ph + 8.0);
        for _ in 0..44 {
            let middle = 0.5 * (low + high);
            if self.protons(&self.at(&state, middle)) > protons {
                low = middle;
            } else {
                high = middle;
            }
        }
        self.at(&state, 0.5 * (low + high))
    }

    /// The solution once `gone` moles of form `i` of family `f` have left it.
    /// The family gives them as a whole: which form is short is settled by
    /// the protons.
    fn without(&self, state: &State, (f, i): (usize, usize), gone: f64) -> State {
        let form = &self.families[f][i];
        let with_it = form.vapour.map_or(0.0, Vapour::takes_hydrogen);
        let held = (f64::from(form.protons) + with_it) * gone;
        let protons = self.protons(state) - held;
        let mut trial = state.clone();
        let there: f64 = trial.moles[f].iter().sum();
        for moles in &mut trial.moles[f] {
            *moles *= 1.0 - gone / there;
        }
        self.settled(trial, protons)
    }

    /// Let `steam` moles of the water boil away. `raised` reads the boiling
    /// point off the water left and what has gone.
    fn boiled(&self, steam: f64, raised: &dyn Fn(f64, &[f64]) -> Raised) -> (Course, State) {
        let mut state = self.start.clone();
        let mut gone = vec![0.0; self.leaving.len()];
        let mut points = Vec::with_capacity(PARTS + 1);
        let mut heat_j = 0.0;
        let water = state.water_kg / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let left = (1.0 - steam / water).max(LAST_WATER);
        // Strong acid and ammonia go mostly with the first of the steam, so
        // the parts start small and grow to an even size.
        let size = |step: usize| FIRST_PART.powf(1.0 - (step as f64 / GROWING_PARTS).min(1.0));
        let whole: f64 = (0..PARTS).map(size).sum();
        for step in 0..=PARTS {
            let there = state.water_kg / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            let above = raised(there, &gone);
            let boil = self.boil(&state, &above);
            points.push(Point {
                water: there,
                lowered: WATER_BOILING_K + above.dissolved + above.pressure - boil.k,
                heat_j,
                gone: gone.clone(),
            });
            if step == PARTS {
                break;
            }
            let part = -left.ln() * size(step) / whole;
            let relative = |state: &State, (f, i): (usize, usize), volatility: f64| {
                let there: f64 = state.moles[f].iter().sum();
                let beside = self
                    .measured_beside(state, &above, (f, i))
                    .unwrap_or(volatility * state.moles[f][i]);
                let water = state.water_kg / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
                if there > TRACE {
                    beside * water / there
                } else {
                    0.0
                }
            };
            let at_first: Vec<f64> = self
                .leaving
                .iter()
                .zip(&boil.volatility)
                .map(|(&form, &volatility)| relative(&state, form, volatility))
                .collect();
            // The water leaves first, and its hydrogen ion and hydroxide
            // with it.
            let protons = self.protons(&state);
            state.water_kg *= (-part).exp();
            state = self.settled(state, protons);
            for (at, &(f, i)) in self.leaving.iter().enumerate() {
                let there: f64 = state.moles[f].iter().sum();
                if there <= TRACE {
                    continue;
                }
                // Rayleigh's law with the volatility of the middle of the part,
                // or that of its end for a gas which leaves at once, so that
                // it empties the solution and no more.
                let first = 0.5 / (1.0 + (at_first[at] * part).powi(2));
                let (mut low, mut high) = (0.0, there);
                for _ in 0..36 {
                    let middle = 0.5 * (low + high);
                    let trial = self.without(&state, (f, i), middle);
                    let last = relative(&trial, (f, i), boil.volatility[at]);
                    let along = first * at_first[at] + (1.0 - first) * last;
                    if middle < there * -(-part * along).exp_m1() {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                state = self.without(&state, (f, i), low);
                gone[at] += low;
                heat_j += low * self.families[f][i].vapour.map_or(0.0, Vapour::leaving_j);
            }
        }
        (Course { points }, state)
    }

    /// The whole course of boiling the solution dry.
    pub fn course(&self, raised: &dyn Fn(f64, &[f64]) -> Raised) -> Course {
        self.boiled(f64::INFINITY, raised).0
    }

    /// What `steam` moles of the water take with them, boiling into the room.
    pub fn carried(&self, steam: f64, raised: &dyn Fn(f64, &[f64]) -> Raised) -> Carried {
        let mut out = Carried::default();
        if steam <= TRACE {
            return out;
        }
        let (course, state) = self.boiled(steam, raised);
        let end = course.points.last().cloned().unwrap_or_default();
        let oxygen = |form: &Form| form.formula.counts.get("O").copied().unwrap_or(0.0);
        for (&(f, i), &lost) in self.leaving.iter().zip(&end.gone) {
            let form = &self.families[f][i];
            let Some(vapour) = form.vapour.filter(|_| lost > 0.0) else {
                continue;
            };
            out.oxygen += lost * oxygen(form);
            out.gases.push((vapour.species(&form.key), lost));
        }
        // A trace that leaves beside a gas worth telling is booked like it.
        if !out
            .gases
            .iter()
            .any(|(_, moles)| *moles >= crate::OBSERVABLE_MOLES)
        {
            return Carried::default();
        }
        out.heat_j = end.heat_j;
        let forms = self.families.iter().flatten();
        let was = self.start.moles.iter().flatten();
        for ((form, was), is) in forms.zip(was).zip(state.moles.iter().flatten()) {
            if is != was {
                out.oxygen += (is - was) * oxygen(form);
                out.changes.push((form.key.clone(), is - was));
            }
        }
        if self.settled {
            out.acid = self.free_acid(state.ph, state.water_kg)
                - self.free_acid(self.start.ph, self.start.water_kg);
            out.ph = Some(state.ph);
        }
        out
    }
}

impl Solution {
    /// What goes with `vapour` moles of the water in the bubbles of
    /// [`Self::in_bubbles`], the liquid at `k`.
    pub fn carried_below_the_boil(mut self, vapour: f64, k: f64, water: f64) -> Carried {
        self.below = Some(Below { k, water });
        self.carried(vapour, &|_, _| Raised::default())
    }
}

impl Carried {
    /// Take the gases out of the vessel and leave its forms where they ended.
    pub fn leave(&self, vessel: &mut Vessel) -> Vec<Event> {
        let mut events = Vec::new();
        for (key, gained) in &self.changes {
            let id = SpeciesId::new(key);
            if *gained > 0.0 {
                vessel.deposit(id, Moles(*gained), Phase::Aqueous);
            } else {
                vessel.withdraw_phase(&id, Moles(-gained), Phase::Aqueous);
            }
        }
        // Acid spends the hydroxide that is booked before it stands on its
        // own, and hydroxide the acid.
        let (gains, spends) = if self.acid > 0.0 {
            ("H+", BASE_EQUIVALENTS)
        } else {
            (BASE_EQUIVALENTS, "H+")
        };
        let moved = self.acid.abs();
        let spent = vessel
            .withdraw_phase(&SpeciesId::new(spends), Moles(moved), Phase::Aqueous)
            .0;
        vessel.deposit(SpeciesId::new(gains), Moles(moved - spent), Phase::Aqueous);
        let hydroxide = if self.acid > 0.0 {
            -spent
        } else {
            moved - spent
        };
        // What oxygen is over or short is water made or used up on the way.
        let water = -(self.oxygen + hydroxide);
        if water > 0.0 {
            vessel.deposit(SpeciesId::new(SOLVENT), Moles(water), Phase::Liquid);
        } else {
            vessel.withdraw_phase(&SpeciesId::new(SOLVENT), Moles(-water), Phase::Liquid);
        }
        if self.ph.is_some() {
            vessel.last_settled_ph = self.ph;
        }
        for (gas, moles) in &self.gases {
            if vessel.retain_gas(gas.clone(), Moles(*moles)) {
                events.push(Event::GasContained {
                    vessel: vessel.id,
                    species: gas.clone(),
                    moles: Moles(*moles),
                });
            } else {
                events.push(Event::GasEvolved {
                    vessel: vessel.id,
                    species: gas.clone(),
                    moles: Moles(*moles),
                });
            }
        }
        events
    }
}
