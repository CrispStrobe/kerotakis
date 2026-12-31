//! Vessel liquid volume, gas inventory, headspace, and pressure methods.

use crate::species::{self, Phase, SpeciesId};
use crate::units::{Liters, Moles, Pascal};

use super::{Headspace, Vessel};

impl Vessel {
    /// The room the liquid takes with what is dissolved in it: what a
    /// measuring cylinder reads, and the litres of a mol/L.
    pub fn liquid_volume(&self) -> Liters {
        match crate::buoyancy::liquid_mass_and_volume(self) {
            Some((_, ml)) => Liters(ml / 1000.0),
            None => Liters(0.0),
        }
    }

    /// The room the liquids alone would take at the vessel's own temperature,
    /// with the shrinkage of those that dissolve in one another
    /// ([`crate::volumetrics`]). Solids, gases and dissolved species are
    /// excluded. It is what gases dissolve into: Henry's constants count per
    /// amount of water.
    pub fn solvent_volume(&self) -> Liters {
        crate::volumetrics::liquid_volume(
            self.contents
                .iter()
                .filter(|p| p.phase == Phase::Liquid)
                .filter_map(|p| species::lookup(&p.species).map(|d| (d, p.moles.0))),
            self.temperature.0,
        )
    }

    /// The same liquids measured out at 25 °C, each on its own. This adds up
    /// exactly when portions move from cell to cell, which a real volume does
    /// not, so it is what the plug-flow transport counts in.
    pub fn reference_liquid_volume(&self) -> Liters {
        crate::volumetrics::reference_volume(&self.contents)
    }

    /// How much larger the liquid is than its components at 25 °C.
    pub fn liquid_expansion(&self) -> f64 {
        let reference = self.reference_liquid_volume().0;
        if reference > 0.0 {
            self.solvent_volume().0 / reference
        } else {
            1.0
        }
    }

    pub fn is_sealed(&self) -> bool {
        matches!(self.headspace, Headspace::Sealed { .. })
    }

    /// Whether gas belongs to the vessel rather than an external reservoir.
    pub fn owns_headspace_gas(&self) -> bool {
        matches!(
            self.headspace,
            Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
        )
    }

    pub fn uses_atmospheric_reservoir(&self) -> bool {
        matches!(self.headspace, Headspace::Open)
    }

    pub fn headspace_volume(&self) -> Option<Liters> {
        match self.headspace {
            Headspace::Open | Headspace::Swept { .. } => None,
            Headspace::Sealed { volume } => Some(volume),
            Headspace::PressureControlled { volume, .. } => Some(volume),
        }
    }

    pub fn gas_moles(&self) -> Moles {
        Moles(
            self.contents
                .iter()
                .filter(|portion| portion.phase == Phase::Gas)
                .map(|portion| portion.moles.0)
                .sum(),
        )
    }

    /// Ideal-gas fugacity relative to the 1 atm standard state for a gas in
    /// an owned headspace. Open and swept boundaries have no finite stored
    /// composition and therefore return `None` rather than assuming room air.
    pub fn ideal_gas_activity(&self, species_id: &SpeciesId) -> Option<f64> {
        let canonical = species_id.canonical();
        let species_id = canonical.as_ref();
        let volume_m3 = self.headspace_volume()?.0 * 1e-3;
        let moles = self
            .contents
            .iter()
            .filter(|portion| portion.phase == Phase::Gas && portion.species == *species_id)
            .map(|portion| portion.moles.0)
            .sum::<f64>();
        if !volume_m3.is_finite()
            || volume_m3 <= 0.0
            || !moles.is_finite()
            || moles <= 0.0
            || !self.temperature.0.is_finite()
            || self.temperature.0 <= 0.0
        {
            return None;
        }
        let partial_pressure_pa =
            moles * crate::constants::GAS_CONSTANT * self.temperature.0 / volume_m3;
        let activity = partial_pressure_pa / crate::constants::STANDARD_ATMOSPHERE;
        (activity.is_finite() && activity > 0.0).then_some(activity)
    }

    /// Gas molecules held in `litres` at `t_k`: the pool count less one
    /// per dimer of an associating gas (`2 NO₂ ⇌ N₂O₄`), so an ideal-gas
    /// pressure does not count a dimerised pool twice.
    pub fn gas_molecules_in(&self, t_k: f64, litres: f64) -> f64 {
        let pool = self.gas_moles().0;
        let deficit = crate::nitrogen_oxides::association_deficit(self, t_k, litres);
        if deficit == 0.0 {
            pool
        } else {
            pool - deficit
        }
    }

    /// Volume at which the owned gas exerts `pressure_pa` at `t_k`. The
    /// molecule count rises with the volume (dimers dissociate), so this
    /// bisects `V = n(V)·R·T/P` between the all-dimer and all-monomer
    /// bounds.
    fn gas_volume_at(&self, t_k: f64, pressure_pa: f64) -> Liters {
        const R_LITRE_PASCAL: f64 = 8_314.462_618;
        let scale = R_LITRE_PASCAL * t_k / pressure_pa;
        // Same arithmetic as the plain ideal-gas volume, so a jar with no
        // associating gas reads bit-identically to the monomer-only law.
        let mut hi = self.gas_moles().0 * R_LITRE_PASCAL * t_k / pressure_pa;
        if !(hi > 0.0 && hi.is_finite())
            || crate::nitrogen_oxides::association_deficit(self, t_k, hi) == 0.0
        {
            return Liters(hi.max(0.0));
        }
        let f = |v: f64| self.gas_molecules_in(t_k, v) * scale - v;
        if f(hi) >= 0.0 {
            return Liters(hi.max(0.0));
        }
        let mut lo = 0.0_f64;
        for (key, _) in crate::nitrogen_oxides::ASSOCIATING_GASES {
            let pool: f64 = self
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Gas && p.species.0 == *key)
                .map(|p| p.moles.0)
                .sum();
            lo += pool;
        }
        lo = (self.gas_moles().0 - 0.5 * lo).max(0.0) * scale;
        for _ in 0..100 {
            let mid = 0.5 * (lo + hi);
            if f(mid) >= 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Liters(0.5 * (lo + hi))
    }

    /// Recompute pressure from the owned gas inventory. The first model is
    /// deliberately the ideal-gas law; PHREEQC owns gas/liquid partitioning,
    /// while this method keeps pressure correct after generic operations.
    pub fn refresh_pressure(&mut self) {
        const R_LITRE_PASCAL: f64 = 8_314.462_618;
        match self.headspace {
            Headspace::Open => self.pressure = Pascal::ATMOSPHERIC,
            Headspace::Sealed { volume } if volume.0 > 0.0 => {
                self.pressure = Pascal(
                    self.gas_molecules_in(self.temperature.0, volume.0)
                        * R_LITRE_PASCAL
                        * self.temperature.0
                        / volume.0,
                );
            }
            Headspace::Sealed { .. } => self.pressure = Pascal(0.0),
            Headspace::PressureControlled { pressure, .. } if pressure.0 > 0.0 => {
                let volume = self.gas_volume_at(self.temperature.0, pressure.0);
                self.headspace = Headspace::PressureControlled { pressure, volume };
                self.pressure = pressure;
            }
            Headspace::PressureControlled { .. } => self.pressure = Pascal(0.0),
            Headspace::Swept { pressure } => self.pressure = pressure,
        }
    }

    /// The pressure this vessel's present gas inventory would exert in its
    /// sealed headspace at temperature `t_k`, Pa; the current pressure for
    /// any other boundary. Gases are counted as gases even where cooling
    /// would condense them (steam), so for a sealed vessel this is an
    /// upper bound on the cooled pressure.
    pub fn sealed_pressure_at(&self, t_k: f64) -> f64 {
        const R_LITRE_PASCAL: f64 = 8_314.462_618;
        match self.headspace {
            Headspace::Sealed { volume } if volume.0 > 0.0 => {
                self.gas_molecules_in(t_k, volume.0) * R_LITRE_PASCAL * t_k / volume.0
            }
            _ => self.pressure.0,
        }
    }

    /// Put a gas product in an owned headspace. Returns `false` for reservoir
    /// and swept boundaries, whose caller should report the amount as escaped.
    pub fn retain_gas(&mut self, species: SpeciesId, moles: Moles) -> bool {
        if !self.owns_headspace_gas() {
            return false;
        }
        self.deposit(species, moles, Phase::Gas);
        self.refresh_pressure();
        true
    }
}
