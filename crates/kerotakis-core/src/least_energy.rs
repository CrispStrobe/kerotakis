//! Which solids lie in a solution at rest: those that make its Gibbs energy
//! the least.
//!
//! The caller says what the ions and the water of a liquid are worth
//! ([`System::ln_active`]) and what each solid is ([`Offered::ln_k`]); the
//! shares follow. Used by [`crate::cold_brine`] with Pitzer's equations and by
//! [`crate::mixed_melt`] with a stiffness for each salt.

/// Water of the liquid, against all of it, that is no liquid any more.
pub(crate) const TRACE: f64 = 1e-10;

/// A solid that may form: its ions and water, and the logarithm of the product
/// of their activities it is at rest with. Infinite where it does not form.
pub(crate) struct Offered {
    pub ions: Vec<f64>,
    pub waters: f64,
    pub ln_k: f64,
}

impl Offered {
    fn is_ice(&self) -> bool {
        self.ions.iter().all(|count| *count == 0.0)
    }
}

/// Logarithms of the activities of the ions and of the water, from their moles.
type LnActive<'a> = &'a dyn Fn(&[f64], f64) -> (Vec<f64>, f64);

/// All there is, wherever it is, and the solids it can make.
pub(crate) struct System<'a> {
    pub ions: Vec<f64>,
    pub water: f64,
    pub solids: Vec<Offered>,
    pub ln_active: LnActive<'a>,
}

impl System<'_> {
    /// What the solids leave.
    fn liquid(&self, solids: &[f64]) -> (Vec<f64>, f64) {
        let (mut ions, mut water) = (self.ions.clone(), self.water);
        for (solid, moles) in self.solids.iter().zip(solids) {
            if *moles != 0.0 {
                water -= solid.waters * moles;
                for (ion, count) in ions.iter_mut().zip(&solid.ions) {
                    *ion -= count * moles;
                }
            }
        }
        (ions, water)
    }

    /// Whether these ions can make this solid.
    fn makes(&self, s: usize) -> bool {
        let Offered { ions, ln_k, .. } = &self.solids[s];
        let there = |(count, moles): (&f64, &f64)| *count == 0.0 || *moles > 0.0;
        ln_k.is_finite() && ions.iter().zip(&self.ions).all(there)
    }

    /// The Gibbs energy in RT, against ions and water by themselves, and by
    /// how much it rises with a mole of each solid.
    pub fn energy(&self, solids: &[f64]) -> (f64, Vec<f64>) {
        let (ions, water) = self.liquid(solids);
        let (ln_active, ln_water) = (self.ln_active)(&ions, water);
        let mut energy = water * ln_water;
        for (moles, active) in ions.iter().zip(&ln_active) {
            if *moles > 0.0 {
                energy += moles * active;
            }
        }
        for (moles, solid) in solids.iter().zip(&self.solids) {
            if *moles > 0.0 {
                energy += moles * solid.ln_k;
            }
        }
        let climbs = (0..self.solids.len()).map(|s| {
            if !self.makes(s) {
                return f64::INFINITY;
            }
            let Offered { ions, waters, ln_k } = &self.solids[s];
            let mut ln_product = waters * ln_water;
            for (count, active) in ions.iter().zip(&ln_active) {
                if *count > 0.0 {
                    ln_product += count * active;
                }
            }
            ln_k - ln_product
        });
        (energy, climbs.collect())
    }

    /// Formula units that the scarcest of its ions is enough for.
    fn units(&self, s: usize, ions: &[f64]) -> f64 {
        let counts = self.solids[s].ions.iter().zip(ions);
        counts
            .filter(|(count, _)| **count > 0.0)
            .map(|(count, moles)| moles / count)
            .fold(f64::INFINITY, f64::min)
    }

    /// A start with nearly all the salt in crystals, whichever they are, and
    /// the rest a thin solution.
    fn mostly_crystals(&self) -> Vec<f64> {
        let mut solids = vec![0.0; self.solids.len()];
        let (mut ions, mut water) = (self.ions.clone(), self.water);
        // Least water first.
        let mut order: Vec<usize> = (0..self.solids.len())
            .filter(|s| !self.solids[*s].is_ice() && self.makes(*s))
            .collect();
        let waters = |s: usize| self.solids[s].waters;
        order.sort_by(|a, b| waters(*a).total_cmp(&waters(*b)));
        for s in order {
            let mut units = self.units(s, &ions);
            if waters(s) > 0.0 {
                units = units.min(0.5 * water / waters(s));
            }
            if units > 0.0 {
                solids[s] = units;
                water -= waters(s) * units;
                for (ion, count) in ions.iter_mut().zip(&self.solids[s].ions) {
                    *ion = (*ion - count * units).max(0.0);
                }
            }
        }
        // As much in solution as makes a tenth of a mole in the kilogram.
        let all: f64 = self.ions.iter().sum();
        let kg = water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let dissolved = (0.1 * kg / all).clamp(1e-6, 0.5);
        solids
            .iter_mut()
            .for_each(|moles| *moles *= 1.0 - dissolved);
        solids
    }

    /// The solids of least Gibbs energy.
    ///
    /// On the way down the liquid can run out before its composition is the one
    /// that would stay, or the last steps be too short to count. Such an end is
    /// held against the one that is reached from a liquid with all of it in
    /// solution.
    pub fn settled(&self) -> Vec<f64> {
        let is_wet = |solids: &[f64]| self.liquid(solids).1 > TRACE * self.water;
        let found = self.settled_from(self.mostly_crystals());
        if is_wet(&found) && self.is_at_rest(&found) {
            return found;
        }
        let other = self.settled_from(vec![0.0; self.solids.len()]);
        if !is_wet(&other) {
            return if is_wet(&found) && self.energy(&found).0 < self.of_crystals(&other) {
                found
            } else {
                other
            };
        }
        let of_found = if is_wet(&found) {
            self.energy(&found).0
        } else {
            self.of_crystals(&found)
        };
        if self.energy(&other).0 < of_found {
            other
        } else {
            found
        }
    }

    /// The Gibbs energy of crystals without a liquid.
    fn of_crystals(&self, solids: &[f64]) -> f64 {
        let there = solids.iter().zip(&self.solids);
        let there = there.filter(|(moles, _)| **moles > 0.0);
        there.map(|(moles, solid)| moles * solid.ln_k).sum()
    }

    /// Whether no solid would grow or go into solution from here.
    fn is_at_rest(&self, solids: &[f64]) -> bool {
        const NEARLY: f64 = 1e-6;
        let (_, climbs) = self.energy(solids);
        let mut each = climbs.iter().zip(solids);
        each.all(|(climb, moles)| *climb > -NEARLY && (*moles <= 0.0 || *climb < NEARLY))
    }

    /// Newton's method finds it among the solids that are there; then the one
    /// that would lower the energy most is let in, and those that are used up
    /// drop out. Every step has to lower the energy.
    fn settled_from(&self, mut solids: Vec<f64>) -> Vec<f64> {
        const NEAR: f64 = 1e-9;
        const PASSES: usize = 400;
        // So many passes that lower nothing beyond rounding: the solids that
        // are there are as near to rest as they get, and one more is let in.
        const IDLE: usize = 4;
        let n = self.solids.len();
        let (mut energy, mut climbs) = self.energy(&solids);
        let mut idle = 0;
        // Whether Newton's step led nowhere, as it can in the last film of
        // liquid. The next one goes straight down.
        let mut lost = false;
        for _ in 0..PASSES {
            let mut free: Vec<usize> = (0..n).filter(|s| solids[*s] > 0.0).collect();
            if idle >= IDLE || free.iter().all(|s| climbs[*s].abs() < NEAR) {
                let steepest = (0..n)
                    .filter(|s| solids[*s] <= 0.0)
                    .min_by(|a, b| climbs[*a].total_cmp(&climbs[*b]));
                match steepest {
                    Some(s) if climbs[s] < -NEAR => free.push(s),
                    _ => break,
                }
            }
            let (ions, water) = self.liquid(&solids);
            let mut step = self.newton(&solids, &climbs, &free, water);
            let along = |step: &[f64]| -> f64 {
                free.iter().zip(step).map(|(s, by)| climbs[*s] * by).sum()
            };
            if lost || along(&step) >= 0.0 {
                // The energy bends the wrong way here: straight down, then.
                step = free.iter().map(|s| -0.01 * water * climbs[*s]).collect();
            }
            let down = along(&step);
            // As far as the first solid is used up, and never to the last of
            // the liquid.
            let mut far: f64 = 1.0;
            let mut used_up = None;
            for (s, by) in free.iter().zip(&step) {
                if *by < 0.0 && solids[*s] < -by * far {
                    far = -solids[*s] / by;
                    used_up = Some(*s);
                }
            }
            let (mut taken, mut drunk) = (vec![0.0; ions.len()], 0.0);
            for (s, by) in free.iter().zip(&step) {
                drunk += self.solids[*s].waters * by;
                for (ion, count) in taken.iter_mut().zip(&self.solids[*s].ions) {
                    *ion += count * by;
                }
            }
            let drains = |there: f64, by: f64| {
                if by > 0.0 {
                    0.9 * there / by
                } else {
                    f64::MAX
                }
            };
            let mut brim = drains(water, drunk);
            for i in 0..ions.len() {
                if self.ions[i] > 0.0 {
                    brim = brim.min(drains(ions[i], taken[i]));
                }
            }
            if brim < far {
                far = brim;
                used_up = None;
            }
            let (mut moved, before) = (false, energy);
            // Within rounding of the lowest there is nothing to compare.
            let rounding = 1e-13 * (energy.abs() + self.water);
            while far > 1e-14 {
                let mut there = solids.clone();
                for (s, by) in free.iter().zip(&step) {
                    there[*s] = (there[*s] + far * by).max(0.0);
                }
                if let Some(s) = used_up {
                    there[s] = 0.0;
                }
                let next = self.energy(&there);
                if next.0 <= energy + 1e-4 * far * down + rounding {
                    solids = there;
                    (energy, climbs) = next;
                    moved = true;
                    break;
                }
                far *= 0.5;
                used_up = None;
            }
            if !moved && !lost {
                lost = true;
                continue;
            }
            lost = false;
            if before - energy > rounding {
                idle = 0;
            } else if moved && idle < 2 * IDLE {
                idle += 1;
            } else if idle < IDLE {
                idle = IDLE;
            } else {
                break;
            }
            if self.liquid(&solids).1 < TRACE * self.water {
                return self.last_drop(solids);
            }
        }
        solids
    }

    /// Newton's step for the solids in `free`.
    fn newton(&self, solids: &[f64], climbs: &[f64], free: &[usize], water: f64) -> Vec<f64> {
        let n = free.len();
        let (ions, _) = self.liquid(solids);
        let mut rows = vec![vec![0.0; n + 1]; n];
        for (column, s) in free.iter().enumerate() {
            // Not more than a sliver of the scarcest ion.
            let h = 1e-5 * water.min(self.units(*s, &ions));
            let moved = |by: f64| {
                let mut moved = solids.to_vec();
                moved[*s] += by;
                self.energy(&moved).1
            };
            let (less, more) = (moved(-h), moved(h));
            for (row, t) in free.iter().enumerate() {
                rows[row][column] = (more[*t] - less[*t]) / (2.0 * h);
            }
        }
        let largest = (0..n).map(|i| rows[i][i].abs()).fold(0.0, f64::max);
        for (row, s) in free.iter().enumerate() {
            // Along two forms of one salt, or liquid of one composition, the
            // energy runs straight; the step is then long, and ends where one
            // is used up.
            rows[row][row] += 1e-7 * largest;
            rows[row][n] = -climbs[*s];
        }
        solve(rows)
    }

    /// The last trace of liquid goes to the solids that are there.
    fn last_drop(&self, mut solids: Vec<f64>) -> Vec<f64> {
        let n = self.solids.len();
        for _ in 0..n {
            let (ions, _) = self.liquid(&solids);
            let next = (0..n)
                .filter(|s| !self.solids[*s].is_ice() && solids[*s] > 0.0)
                .map(|s| (s, self.units(s, &ions)))
                .filter(|(_, units)| *units > 0.0)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            let Some((s, units)) = next else { break };
            solids[s] += units;
        }
        if let Some(ice) = self.solids.iter().position(Offered::is_ice) {
            solids[ice] = (solids[ice] + self.liquid(&solids).1).max(0.0);
        }
        solids
    }
}

/// Gauss with pivots; the last column is the right-hand side.
fn solve(mut rows: Vec<Vec<f64>>) -> Vec<f64> {
    let n = rows.len();
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|a, b| rows[*a][column].abs().total_cmp(&rows[*b][column].abs()))
            .unwrap_or(column);
        rows.swap(column, pivot);
        let head = rows[column].clone();
        if head[column] == 0.0 {
            continue;
        }
        for row in rows.iter_mut().skip(column + 1) {
            let factor = row[column] / head[column];
            for (cell, above) in row.iter_mut().zip(&head).skip(column) {
                *cell -= factor * above;
            }
        }
    }
    let mut out = vec![0.0; n];
    for i in (0..n).rev() {
        let known: f64 = ((i + 1)..n).map(|j| rows[i][j] * out[j]).sum();
        out[i] = if rows[i][i] == 0.0 {
            0.0
        } else {
            (rows[i][n] - known) / rows[i][i]
        };
    }
    out
}

/// The solids and the temperature, within these two, that a content of heat
/// belongs to. `at` gives the solids at rest at a temperature, `over` how much
/// more heat than there is they and the rest would hold there.
pub(crate) fn at_the_heat<Shared: AsRef<[f64]> + AsMut<[f64]>>(
    (mut low, mut high): (f64, f64),
    at: impl Fn(f64) -> Shared,
    over: impl Fn(&Shared, f64) -> f64,
) -> (Shared, f64) {
    // The warmer, the more heat: one temperature fits.
    let (mut below, mut above) = (at(low), at(high));
    while high - low > 1e-8 {
        let middle = 0.5 * (low + high);
        let solids = at(middle);
        if over(&solids, middle) > 0.0 {
            (high, above) = (middle, solids);
        } else {
            (low, below) = (middle, solids);
        }
    }
    // Where a solid melts at one temperature the two sides differ, and the heat
    // says how much of the way it has gone.
    let (cooler, warmer) = (over(&below, low), over(&above, high));
    let share = if warmer > cooler {
        (-cooler / (warmer - cooler)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    for (cold, warm) in below.as_mut().iter_mut().zip(above.as_ref()) {
        *cold += share * (warm - *cold);
    }
    (below, 0.5 * (low + high))
}
