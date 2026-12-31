//! Vessel heat capacity, energy integration, and temperature-stepping methods.

use crate::species::{self, Phase};
use crate::units::{Joules, Kelvin};

use super::{residue_molar, valid_wall_capacity, wall_heat_capacity, Vessel};

impl Vessel {
    /// Effective heat capacity of the contents under this vessel's current
    /// mechanical boundary, J/K. Zero for an empty vessel.
    ///
    /// Condensed phases use their tabulated constant-pressure capacity. Gas
    /// does too when a pressure controller may move the boundary. A rigid,
    /// sealed headspace cannot spend heat on `P dV` work, so its ideal-gas
    /// contribution is `Cv = Cp - R`. Open and swept vessels own no ambient
    /// gas inventory; an explicit gas portion there is a finite dose and
    /// carries sensible heat until the chemistry pass absorbs or vents it.
    pub fn heat_capacity(&self) -> f64 {
        self.heat_capacity_at(self.temperature.0)
    }

    /// The same quantity at a stated temperature, J/K.
    ///
    /// Heat capacity is not a constant, and on a bench that fires a
    /// crucible the difference is not small: calcite costs 82 J/(mol.K) to
    /// warm at room temperature and about 139 at 1500 K. Where the registry
    /// carries a curve for a species it is evaluated here; where it does
    /// not, the room-temperature constant comes back exactly as it did.
    pub fn heat_capacity_at(&self, t_k: f64) -> f64 {
        let dry = self.solvent_gone();
        let resolved: f64 = self
            .contents
            .iter()
            .filter_map(|portion| {
                let data = species::lookup(&portion.species)?;
                // The registry figure is for the phase the species is
                // normally added as. A portion that has since frozen or
                // boiled has its own heat capacity, and spending the wrong
                // one is how a beaker chilled with 60 kJ came back at
                // −39 °C instead of −78 °C.
                let phase_molar = match residue_molar(data, portion.phase, dry) {
                    Some(estimate) => estimate,
                    None => crate::states::heat_capacity_at(data, portion.phase, t_k),
                };
                let molar = if portion.phase == Phase::Gas && self.is_sealed() {
                    (phase_molar - crate::constants::GAS_CONSTANT).max(0.0)
                } else {
                    phase_molar
                };
                Some(portion.moles.0 * molar)
            })
            .sum();
        resolved + self.flat_heat_capacity()
    }

    /// The part of the heat capacity that has no curve over temperature:
    /// unresolved matter, the wall, and what dissolved ions make of the water
    /// they are in.
    fn flat_heat_capacity(&self) -> f64 {
        crate::plastics::unresolved_heat_capacity(self)
            + self.wall_heat_capacity()
            + self.solution_heat_capacity_j_per_k
    }

    /// What the solution in here holds beyond its parts taken apart, as last
    /// settled.
    pub fn solution_heat(&self) -> crate::hmix::SolutionHeat {
        crate::hmix::SolutionHeat {
            held_j: self.excess_enthalpy_j,
            capacity_j_per_k: self.solution_heat_capacity_j_per_k,
        }
    }

    pub fn set_solution_heat(&mut self, heat: crate::hmix::SolutionHeat) {
        self.excess_enthalpy_j = heat.held_j;
        self.solution_heat_capacity_j_per_k = heat.capacity_j_per_k;
    }

    /// Count the heat the solution holds as so many joules, whatever its
    /// strength: for a solution that is about to come apart.
    pub(crate) fn fold_solution_heat(&mut self) {
        self.set_solution_heat(crate::hmix::SolutionHeat {
            held_j: self.solution_heat().at(self.temperature.0),
            capacity_j_per_k: 0.0,
        });
    }

    /// A calibrated wall stores energy even before the first addition.
    /// Legacy vessels keep the original contents-only convention.
    pub fn wall_heat_capacity(&self) -> f64 {
        if let Some(c) = self
            .calibrated_wall_j_per_k
            .filter(|c| valid_wall_capacity(*c))
        {
            c
        } else if self.contents.is_empty() && self.unresolved_materials.is_empty() {
            0.0
        } else {
            wall_heat_capacity(&self.label)
        }
    }

    /// Keep a deliberate zero calibration distinct from an unmodelled wall.
    pub(crate) fn reported_wall_capacity(&self) -> Option<f64> {
        let capacity = self.wall_heat_capacity();
        (capacity > 0.0 || self.calibrated_wall_j_per_k.is_some()).then_some(capacity)
    }

    /// The heat these contents absorb going from `t0` to `t1`, J - the
    /// integral of Cp over the interval, not Cp times the span.
    ///
    /// Signed: cooling returns a negative number. This is what every ledger
    /// on the bench should spend, because over a wide interval the two are
    /// different quantities. 0.1 mol of quicklime taken from 25 C to 1500 C
    /// costs 7.5 kJ on its curve and 6.2 kJ at its constant, and the 1.3 kJ
    /// between them is energy a burner delivered that the ledger never
    /// booked.
    ///
    /// A rigid sealed headspace still spends `Cv = Cp - R` on its gas, which
    /// integrates to the same subtraction of `R` times the span; the
    /// unresolved-material term is a specific heat with no curve behind it
    /// and stays a rectangle.
    pub fn energy_between(&self, t0: f64, t1: f64) -> f64 {
        self.energy_between_with(self.flat_heat_capacity(), t0, t1)
    }

    /// [`Self::energy_between`] with the flat part already worked out.
    fn energy_between_with(&self, flat: f64, t0: f64, t1: f64) -> f64 {
        let sealed = self.is_sealed();
        let dry = self.solvent_gone();
        let resolved: f64 = self
            .contents
            .iter()
            .filter_map(|portion| {
                let data = species::lookup(&portion.species)?;
                let mut molar = match residue_molar(data, portion.phase, dry) {
                    Some(estimate) => estimate * (t1 - t0),
                    None => crate::states::enthalpy_between(data, portion.phase, t0, t1),
                };
                if portion.phase == Phase::Gas && sealed {
                    molar -= crate::constants::GAS_CONSTANT * (t1 - t0);
                }
                Some(portion.moles.0 * molar)
            })
            .sum();
        resolved + flat * (t1 - t0)
    }

    /// The temperature this vessel reaches when `joules` are put into it -
    /// the inverse of `energy_between` starting from where it stands now.
    ///
    /// With a constant heat capacity this was `T + j/Cp`. With curves it has
    /// no closed form, so it is bracketed outward from that same guess and
    /// bisected. Monotone, because every heat capacity on the bench is
    /// positive. An empty vessel has nothing to warm and stays where it is.
    pub fn temperature_after(&self, joules: f64) -> f64 {
        self.temperature_after_from(self.temperature.0, joules)
    }

    /// The same inversion starting from a stated temperature rather than
    /// from where the vessel currently is.
    ///
    /// The phase routes need this: a vessel that has just spent its budget
    /// reaching a melting point is AT the threshold by construction, and
    /// what is left over has to be spent from there over the contents it
    /// has now, not over the ones it started with.
    pub fn temperature_after_from(&self, from: f64, joules: f64) -> f64 {
        self.temperature_after_from_with(self.flat_heat_capacity(), from, joules)
    }

    /// The temperature at which these contents hold `joules` more than at
    /// 25 °C, had their solution the heat capacity of `heat`.
    pub fn temperature_holding(&self, joules: f64, heat: crate::hmix::SolutionHeat) -> f64 {
        let flat =
            self.flat_heat_capacity() - self.solution_heat_capacity_j_per_k + heat.capacity_j_per_k;
        self.temperature_after_from_with(flat, Kelvin::STANDARD.0, joules)
    }

    fn temperature_after_from_with(&self, flat: f64, from: f64, joules: f64) -> f64 {
        if joules == 0.0 {
            return from;
        }
        let guess = self.heat_capacity_at(from) - self.flat_heat_capacity() + flat;
        if guess <= 0.0 {
            return from;
        }
        let mut span = (joules / guess).abs().max(1.0);
        let (mut lo, mut hi) = (from, from);
        for _ in 0..60 {
            if joules > 0.0 {
                hi = from + span;
                if self.energy_between_with(flat, from, hi) >= joules {
                    break;
                }
                lo = hi;
            } else {
                lo = (from - span).max(0.0);
                if self.energy_between_with(flat, from, lo) <= joules || lo <= 0.0 {
                    break;
                }
                hi = lo;
            }
            span *= 2.0;
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            // Adjacent floats, not a chosen tolerance: see the note in
            // `solve::adiabatic_rest_temperature`.
            if mid <= lo || mid >= hi {
                return mid;
            }
            let delta = self.energy_between_with(flat, from, mid) - joules;
            if delta == 0.0 {
                return mid;
            }
            if delta > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        0.5 * (lo + hi)
    }

    /// Sensible energy of the contents relative to 298.15 K, J.
    ///
    /// This is enthalpy for constant-pressure and condensed portions, and
    /// internal energy for gas in a rigid sealed headspace. It integrates
    /// the heat capacity over the interval, so a crucible at 1500 C is
    /// charged what it actually cost rather than its room-temperature price
    /// times the span. The historical method name remains the public ledger
    /// API.
    pub fn enthalpy(&self) -> Joules {
        Joules(self.energy_between(Kelvin::STANDARD.0, self.temperature.0))
    }
}
