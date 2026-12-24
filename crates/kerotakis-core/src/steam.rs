//! What steam carries off with it.
//!
//! A bubble at the boil is water vapour at the pressure of the room, and it
//! takes up whatever gas the water around it gives off, in proportion to the
//! gas's partial pressure over the solution. So boiling drives the ammonia
//! out of ammonia water, the sulfur dioxide out of a sulfite in acid, and
//! turns a solution of baking soda into one of washing soda.
//!
//! # The law
//!
//! Rayleigh's for an open boil: for every mole of steam `dN` there leave
//! `dn = (n / N) α dN` moles of a dissolved gas, `n` of it standing beside
//! `N` moles of water, and by Henry's law `α = 1 / (H V P)` with `H` in
//! mol/(L·atm) at the boil, `V` the litres of solution to a mole of its water
//! and `P` the pressure of the room. For ammonia α is about 16, for carbon
//! dioxide several thousand: the first bubbles take it all.
//!
//! What boils off is then remade. Two hydrogen carbonates give the next
//! carbon dioxide and leave a carbonate, and the solution turns alkaline as
//! they do, until a bubble finds next to nothing. The acids and bases already
//! in the solution set how far: every pair a proton apart keeps the ratio the
//! solver found for it, moved with the hydrogen ion, and the protons are
//! counted. The steps are implicit, because the gas leaves far faster than
//! the water.
//!
//! # Its limits
//!
//! Only gases with a reviewed Henry coefficient
//! ([`crate::properties::HENRY_COEFFICIENTS`]) leave. Acetic acid and
//! hydrogen chloride boil off as well and have none here: they stay. A
//! solution without a settled pH gives up the gas it holds as gas, and
//! nothing is remade.

use crate::constants::GAS_CONSTANT;
use crate::ops::Event;
use crate::species::{self, Phase, SpeciesId, BASE_EQUIVALENTS};
use crate::stoich::{parse_formula, Formula};
use crate::units::Moles;
use crate::vessel::Vessel;

const SOLVENT: &str = "water";
const TRACE: f64 = 1e-12;

/// The water is let go in this many parts, each a fixed share of what is left.
const PARTS: usize = 48;

/// Boiled dry, the last of the water leaves at this share of the first. The
/// drying of the residue takes over there.
const LAST_WATER: f64 = 1e-3;

/// One dissolved form of an acid or base.
#[derive(Debug, Clone)]
struct Form {
    key: String,
    formula: Formula,
    /// Protons above the first form found of its family.
    protons: i32,
    /// Relative volatility against water, where it is a gas with a row.
    volatility: Option<f64>,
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
struct Solution {
    /// Forms that differ by protons alone stand together.
    families: Vec<Vec<Form>>,
    kw: f64,
    /// The pH the forms were read at. Without one no form is remade from
    /// another.
    read_at: Option<f64>,
}

/// How much there is of each form, by family, and the pH and water beside.
#[derive(Debug, Clone)]
struct State {
    moles: Vec<Vec<f64>>,
    ph: f64,
    water_kg: f64,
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
    /// The solution of a vessel, or `None` where it holds no gas.
    fn of(vessel: &Vessel, boiling_k: f64) -> Option<(Self, State)> {
        let water = liquid_water(vessel);
        let pressure_atm = vessel.pressure.0 / crate::constants::STANDARD_ATMOSPHERE;
        if !(water > 0.0 && pressure_atm > 0.0) {
            return None;
        }
        // Heat may have come ahead of the steam it makes.
        let mut at_the_boil = vessel.clone();
        at_the_boil.temperature = crate::units::Kelvin(boiling_k);
        let litres_per_mole = at_the_boil.liquid_volume().0 / water;
        let mut loose: Vec<(Form, f64)> = Vec::new();
        for portion in &vessel.contents {
            let key = portion.species.0.as_str();
            let dissolved = portion.phase == Phase::Aqueous && !species::is_acid_base_basis(key);
            if !dissolved || !(portion.moles.0 > 0.0) {
                continue;
            }
            if let Some((_, moles)) = loose.iter_mut().find(|(form, _)| form.key == key) {
                *moles += portion.moles.0;
                continue;
            }
            let Some(formula) = dissolved_formula(key) else {
                continue;
            };
            let volatility = henry_of(key).map(|row| {
                let henry = crate::properties::henry_at_t(row, boiling_k).value;
                1.0 / (henry * litres_per_mole * pressure_atm)
            });
            let form = Form {
                key: key.to_string(),
                formula,
                protons: 0,
                volatility,
            };
            loose.push((form, portion.moles.0));
        }
        if !loose.iter().any(|(form, _)| form.volatility.is_some()) {
            return None;
        }
        let read_at = vessel
            .solution
            .as_ref()
            .map(|solution| solution.ph)
            .filter(|ph| ph.is_finite());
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
        let state = State {
            moles,
            ph: read_at.unwrap_or(7.0),
            water_kg: water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL,
        };
        let solution = Self {
            families,
            kw: 10f64.powf(crate::kinetics::log_kw(boiling_k)),
            read_at,
        };
        Some((solution, state))
    }

    /// Hydrogen ion less hydroxide, mol.
    fn free_acid(&self, ph: f64, water_kg: f64) -> f64 {
        let hydrogen = 10f64.powf(-ph);
        (hydrogen - self.kw / hydrogen) * water_kg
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
        if self.read_at.is_none() {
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
        let held = f64::from(self.families[f][i].protons) * gone;
        let protons = self.protons(state) - held;
        let mut trial = state.clone();
        let there: f64 = trial.moles[f].iter().sum();
        for moles in &mut trial.moles[f] {
            *moles *= 1.0 - gone / there;
        }
        self.settled(trial, protons)
    }
}

/// What `steam` moles of the vessel's water take with them, boiling at
/// `boiling_k` into the room. The vessel is not touched.
pub fn carries(vessel: &Vessel, steam: f64, boiling_k: f64) -> Carried {
    let mut out = Carried::default();
    let water = liquid_water(vessel);
    if !(steam > TRACE && water > 0.0) {
        return out;
    }
    let Some((solution, before)) = Solution::of(vessel, boiling_k) else {
        return out;
    };
    let left = (1.0 - steam / water).max(LAST_WATER);
    let part = -left.ln() / PARTS as f64;
    let mut volatile: Vec<((usize, usize), f64, f64)> = Vec::new();
    for (f, family) in solution.families.iter().enumerate() {
        for (i, form) in family.iter().enumerate() {
            if let Some(volatility) = form.volatility {
                volatile.push(((f, i), volatility * part, 0.0));
            }
        }
    }
    let mut state = before.clone();
    for _ in 0..PARTS {
        // The water leaves first, and its hydrogen ion and hydroxide with it.
        let protons = solution.protons(&state);
        state.water_kg *= (-part).exp();
        state = solution.settled(state, protons);
        for (which, share, lost) in &mut volatile {
            let there: f64 = state.moles[which.0].iter().sum();
            if there <= TRACE {
                continue;
            }
            // The part is taken at its end, so that a gas which leaves at
            // once empties the solution and no more.
            let (mut low, mut high) = (0.0, there);
            for _ in 0..36 {
                let middle = 0.5 * (low + high);
                let trial = solution.without(&state, *which, middle);
                if middle < *share * trial.moles[which.0][which.1] {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            state = solution.without(&state, *which, low);
            *lost += low;
        }
    }
    let oxygen = |form: &Form| form.formula.counts.get("O").copied().unwrap_or(0.0);
    for ((f, i), _, lost) in volatile {
        let form = &solution.families[f][i];
        if lost < crate::OBSERVABLE_MOLES {
            continue;
        }
        if let Some(row) = henry_of(&form.key) {
            out.heat_j += lost * row.c_kelvin * GAS_CONSTANT;
        }
        out.oxygen += lost * oxygen(form);
        out.gases.push((gas_of(&form.key), lost));
    }
    if out.gases.is_empty() {
        return Carried::default();
    }
    let amounts = |state: &State| state.moles.iter().flatten().copied().collect::<Vec<_>>();
    for ((form, was), is) in solution
        .families
        .iter()
        .flatten()
        .zip(amounts(&before))
        .zip(amounts(&state))
    {
        if is != was {
            out.oxygen += (is - was) * oxygen(form);
            out.changes.push((form.key.clone(), is - was));
        }
    }
    if solution.read_at.is_some() {
        out.acid = solution.free_acid(state.ph, state.water_kg)
            - solution.free_acid(before.ph, before.water_kg);
        out.ph = Some(state.ph);
    }
    out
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
