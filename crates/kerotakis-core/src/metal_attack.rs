//! How much of a dissolved oxidant reaches a piece of metal in a given time.
//!
//! Where the potentials meet is a question for [`crate::potential_redox`] and,
//! between metals, [`crate::displacement`]. This
//! module answers how far the reaction gets in a timed step. An oxidant such
//! as iron(III) has to diffuse through the still film at the metal:
//!
//! `rate = k_L · area · c(oxidant)`
//!
//! with the sphere correlations [`crate::mineral_rate`] uses for `k_L`, free
//! convection in a still beaker and forced convection under a stir bar.
//!
//! The answer is an allowance on the vessel, not a reaction: the route books
//! the electron transfer inside the solve that follows, so the heat, the
//! speciation and any further displacement are priced as in every other step.
//!
//! **Size.** A lot's declared grain, from `grind` or a named form, or else the
//! grain the bench assumes for any solid of undeclared size. Pieces that are
//! not spheres are given the sphere of the same surface per volume, `6V/A`. A
//! grain shrinks from every side, a wire gets thinner, and a sheet keeps its area
//! until it is gone ([`PieceShape`]).
//! One metal displaces another at once from powder and at this rate from
//! larger pieces.
//!
//! **Acid.** Protons reach a metal in the same way, with two additions. The metal
//! ions leaving the film are slower than the protons coming in, which sets up a
//! field that holds the protons back and gathers salt at the metal, which makes the
//! film heavy ([`migration`], computed). And the hydrogen stirs the film, by the
//! law for electrodes or by [`hydrogen_stirring`], whichever is more. B. Roald measured both ends
//! for magnesium in still hydrochloric acid of 0.01 to 1.5 mol/L (*A Study of the
//! Dissolution of Magnesium in Hydrochloric Acid*, Lehigh University 1950,
//! table II) and found the rate to be that of the acid's transport. The model
//! stays within 40 % of them; up to 0.2 mol/L nothing in it is fitted. An undissociated acid brings its proton at its
//! own, lower diffusivity and feels no field.
//!
//! Where a surface rate in acid has been measured
//! ([`crate::kinetics::acid_dissolution_row`]: iron, zinc, aluminium), it is far slower than
//! transport. Pieces of such a metal are left to that rate, scaled to their
//! surface by [`relative_surface`].
//!
//! **Bias.** Without such a row the step at the surface is taken as fast, so the
//! rate is an upper bound. Oxide films, alloying and the warming of the film above
//! the liquid are not modelled. The liquid itself warms and cools in the course of the
//! step ([`crate::wait_course`]).

use crate::mineral_rate::{bubble_transfer, kinematic_viscosity, mass_transfer, FINE_POWDER_UM};
use crate::species::{self, Phase};
use crate::vessel::{MaterialLot, Vessel};
use crate::wait_course::{Course, Timed};
use kerotakis_data::PieceShape;

const T0: f64 = 298.15;

const PROTON: &str = crate::kinetics::PROTON;

/// Hydrogen (m³ at 1 atm) from a mole of protons, per kelvin.
const HYDROGEN_M3_PER_MOL_K: f64 = 0.5 * crate::constants::GAS_CONSTANT / 101_325.0;

/// Measured where there is no limiting conductivity, m²/s. Tin(II): 6.5e-10 at
/// 295 K in methanesulfonic acid, rotating disc, as given in a review of tin
/// plating (Walsh and Low, Surf. Coat. Technol. 288 (2016) 79; only an extract was
/// read), warmed to 25 °C by Stokes–Einstein.
const MEASURED_DIFFUSIVITY: &[(&str, f64)] = &[("Sn+2", 7.0e-10)];

/// Of an ion at 25 °C, m²/s, from its limiting conductivity
/// (Nernst–Einstein: `D = RTλ / z²F²`).
fn diffusivity(ion: &str) -> Option<f64> {
    if let Some((_, d)) = MEASURED_DIFFUSIVITY.iter().find(|(key, _)| *key == ion) {
        return Some(*d);
    }
    let (_, lambda) = crate::conductivity::LIMITING_CONDUCTIVITY
        .iter()
        .find(|(key, _)| *key == ion)?;
    let z = f64::from(crate::conductivity::ion_charge(ion));
    let f = crate::displacement::FARADAY;
    Some(crate::constants::GAS_CONSTANT * T0 * lambda * 1e-4 / (z * z * f * f))
}

/// What brings an oxidant to the metal: diffusivity at 25 °C in m²/s, and the
/// share of the oxidant that travels this way.
///
/// The proton of an undissociated acid travels with its molecule. Such small
/// neutral acids are given the diffusivity of hydrogencarbonate, an ion of their
/// size; monocarboxylic acids are a little faster than their own anions (Dunn &
/// Stokes 1965, Aust. J. Chem. 18, 285, abstract).
fn carriers(vessel: &Vessel, oxidant: &str) -> Vec<(f64, f64)> {
    let Some(free) = diffusivity(oxidant) else {
        return Vec::new();
    };
    if oxidant != PROTON {
        return vec![(free, 1.0)];
    }
    let bound = crate::displacement::bound_acid_share(vessel);
    let mut out = vec![(free, 1.0 - bound)];
    if let Some(molecule) = diffusivity("HCO3-") {
        out.push((molecule, bound));
    }
    out
}

/// Surface of this metal over that of the same amount in the grains its rate
/// rows were written for (100 µm), when `present` moles are left. Powder goes
/// first and larger pieces shrink alike, as in [`update_lots`].
pub(crate) fn relative_surface(vessel: &Vessel, metal: &str, present: f64) -> f64 {
    if present <= 0.0 {
        return 1.0;
    }
    populations(vessel, metal, present)
        .map(|piece| (piece.moles / present) * (FINE_POWDER_UM * 1e-6 / piece.diameter_m()))
        .sum()
}

/// Bare metal under water rusts as fast as oxygen reaches it in salt water. In
/// plain water only this share of that, at the start.
///
/// S235 steel in still 3.5 % sodium chloride and in drinking water: 0.098 and
/// 0.028 mm a year when put in, 0.344 and 0.045 after two weeks (polarisation
/// resistance; Materials 2024, PMC11644010, CC BY). Transport alone gives 0.2 to
/// 0.4. Another study, in aerated water, found a smaller difference, 0.2 against
/// 0.3 mm a year (Ali and Fulazzaky 2020), so the share is good to a factor
/// of two.
const PLAIN_WATER_SHARE: f64 = 0.29;
/// Chloride (mol/L) from which the whole surface takes part: the rate peaks near
/// 3 % of salt. In between it goes with the square root, an assumption.
const FULL_CHLORIDE_MOLAR: f64 = 0.5;
/// Of zinc's surface under its hydroxide: an estimate, so that zinc outlasts steel.
const ZINC_SHARE: f64 = 0.25;

/// Share of the oxygen arriving at the metal that it uses.
fn oxygen_share(metal: &str, chloride_molar: f64) -> f64 {
    match metal {
        "Fe" => {
            let salt = (chloride_molar.max(0.0) / FULL_CHLORIDE_MOLAR).min(1.0);
            PLAIN_WATER_SHARE + (1.0 - PLAIN_WATER_SHARE) * salt.sqrt()
        }
        "Zn" => ZINC_SHARE,
        _ => 1.0,
    }
}

/// Water (m3/s) that gives up its oxygen to this metal, when `present` moles of
/// it are left: surface times mass-transfer coefficient, for every size of piece,
/// times [`oxygen_share`]. The film is the one [`reach`] uses for other oxidants.
/// Rust that has grown on the metal is not in the way here, so weeks of rusting
/// come out too fast.
pub(crate) fn oxygen_transfer(
    vessel: &Vessel,
    metal: &str,
    present: f64,
    oxygen_mol_m3: f64,
    oxygen_per_metal: f64,
    temperature_k: f64,
    tip_speed_m_s: f64,
) -> f64 {
    let Some(data) = species::lookup_key(metal) else {
        return 0.0;
    };
    // Metal under oil or hexane has air enough and does not rust.
    if present <= 0.0 || water_moles(vessel) <= 0.0 {
        return 0.0;
    }
    let viscosity = kinematic_viscosity(temperature_k);
    let diffusivity = crate::kinetics::OXYGEN_DIFFUSIVITY_M2_PER_S * temperature_k / T0
        * kinematic_viscosity(T0)
        / viscosity;
    let gain = data.molar_mass / 1000.0 * oxygen_mol_m3 / oxygen_per_metal / 1000.0;
    let volume = data.molar_mass / data.density * 1e-6;
    let through = |piece: Pieces| {
        let k = mass_transfer(
            piece.flow_length_m(),
            diffusivity,
            viscosity,
            gain,
            tip_speed_m_s,
        );
        6.0 * piece.moles * volume / piece.diameter_m() * k
    };
    let litres = vessel.liquid_volume().0;
    let chloride: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "Cl-" && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum();
    let chloride = if litres > 0.0 { chloride / litres } else { 0.0 };
    let total: f64 = populations(vessel, metal, present).map(through).sum();
    total * oxygen_share(metal, chloride)
}

/// Deplete uncharacterised powder first, then sized grains up to the powder
/// threshold, then coarse pieces. Within a class each lot loses the same
/// fraction. Use the same allocation in rate evaluations and lot updates.
#[derive(Clone, Copy)]
struct Remaining {
    coarse: f64,
    fine: f64,
    unsized_moles: f64,
}

impl Remaining {
    fn new(vessel: &Vessel, metal: &str, present: f64) -> Self {
        let mut coarse = 0.0;
        let mut fine = 0.0;
        for lot in vessel.lots.iter().filter(|lot| is_lot(lot, metal)) {
            if is_coarse(lot) {
                coarse += lot.moles.0;
            } else if lot.particle_size_um.is_some() {
                fine += lot.moles.0;
            }
        }
        let fraction = |amount: f64, total: f64| {
            if total > 0.0 {
                (amount / total).min(1.0)
            } else {
                1.0
            }
        };
        let powder = (present - coarse).max(0.0);
        Self {
            coarse: fraction(present, coarse),
            fine: fraction(powder, fine),
            unsized_moles: (powder - fine).max(0.0),
        }
    }

    fn fraction(self, lot: &MaterialLot) -> f64 {
        if is_coarse(lot) {
            self.coarse
        } else {
            self.fine
        }
    }
}

/// A declared diameter controls area on both sides of the powder threshold.
/// Only metal without size information uses the constant reference diameter.
fn populations<'a>(
    vessel: &'a Vessel,
    metal: &'a str,
    present: f64,
) -> impl Iterator<Item = Pieces> + 'a {
    let left = Remaining::new(vessel, metal, present);
    let sized = vessel
        .lots
        .iter()
        .filter(move |lot| is_lot(lot, metal))
        .filter_map(move |lot| {
            let diameter = lot.particle_size_um?;
            let moles = lot.moles.0 * left.fraction(lot);
            (moles > 0.0).then_some(Pieces {
                start_moles: lot.moles.0,
                moles,
                start_diameter_m: diameter * 1e-6,
                shape: lot.piece,
            })
        });
    sized.chain((left.unsized_moles > 0.0).then_some(Pieces {
        start_moles: left.unsized_moles,
        moles: left.unsized_moles,
        start_diameter_m: FINE_POWDER_UM * 1e-6,
        shape: PieceShape::Grain,
    }))
}

pub(crate) fn unsized_moles(vessel: &Vessel, metal: &str, present: f64) -> f64 {
    Remaining::new(vessel, metal, present).unsized_moles
}

/// Share of a heap that is solid: grains lie close, wires thinner than
/// [`WOOL_M`] make wool. Estimates; they only decide what stands out of the water.
const HEAP_OF_GRAINS: f64 = 0.6;
const HEAP_OF_WIRE: f64 = 0.3;
const WOOL: f64 = 0.03;
const WOOL_M: f64 = 2e-4;
/// Water that clings to metal above the water line, m: an estimate.
const CLINGING_FILM_M: f64 = 1e-4;

fn water_moles(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum()
}

/// How much water (m3/s) a gas saturates through the film on wet metal that
/// stands out of the water. Damp steel wool takes its oxygen this way.
pub(crate) fn transfer_over_wet_metal(vessel: &Vessel, diffusivity_m2_per_s: f64) -> f64 {
    let water = vessel.liquid_volume().0 / 1000.0;
    if water <= 0.0 || water_moles(vessel) <= 0.0 {
        return 0.0;
    }
    let (mut surface, mut voids) = (0.0, 0.0);
    for metal in crate::corrosion::GATED_REACTIONS.iter().map(|(_, m)| *m) {
        let Some(data) = species::lookup_key(metal) else {
            continue;
        };
        for piece in populations(vessel, metal, solid_moles(vessel, metal)) {
            let volume = piece.moles * data.molar_mass / data.density * 1e-6;
            let solid = match piece.shape {
                PieceShape::Wire if piece.diameter_m() < WOOL_M => WOOL,
                PieceShape::Wire | PieceShape::Sheet => HEAP_OF_WIRE,
                PieceShape::Grain => HEAP_OF_GRAINS,
            };
            surface += 6.0 * volume / piece.diameter_m();
            voids += volume * (1.0 - solid) / solid;
        }
    }
    if voids <= water {
        return 0.0;
    }
    (1.0 - water / voids) * surface * diffusivity_m2_per_s / CLINGING_FILM_M
}

/// How far the field in the film slows free protons on their way to a metal:
/// their flux over the flux they would have by diffusion alone.
///
/// In the film protons (1, going in) meet the metal's ion (charge `z`, going out,
/// `slower` times less mobile) while the anions stand still. No current flows, so
/// the field follows from electroneutrality:
/// `dphi/ds = J (slower - 1) / (c_an + c_H + z2 c_M + support)`. `support` is the
/// sum of z2 c of every other ion over the protons; much of it removes the field.
///
/// Returns the flux and, per proton of the solution, the metal's ion and the
/// anion at the metal.
fn migration(slower: f64, z: f64, support: f64) -> (f64, f64, f64) {
    const STEPS: usize = 60;
    let (mut low, mut high) = (0.0, 1.0);
    let mut at_metal = (0.0, 1.0);
    for _ in 0..24 {
        let flux = 0.5 * (low + high);
        let (mut proton, mut metal, mut anion) = (1.0_f64, 0.0_f64, 1.0_f64);
        let h = 1.0 / STEPS as f64;
        for _ in 0..STEPS {
            let field = flux * (slower - 1.0) / (anion + proton + z * z * metal + support);
            proton -= h * (flux + proton * field);
            metal += h * (flux * slower / z - z * metal * field);
            anion += h * anion * field;
            if proton < 0.0 {
                break;
            }
        }
        if proton < 0.0 {
            high = flux;
        } else {
            low = flux;
            at_metal = (metal, anion);
        }
    }
    (low, at_metal.0, at_metal.1)
}

/// What a mole of this ion adds to the weight of a litre of water, kg.
fn heavier_by(ion: &str) -> f64 {
    let mass = crate::species::lookup_key(ion).map_or(0.0, |data| data.molar_mass);
    let volume = crate::ion_volume::of(ion).map_or(0.0, |v| v.at_zero);
    (mass - volume) / 1000.0
}

/// Mass-transfer coefficient (m/s) that hydrogen leaving a metal at `gas_m_s`
/// (m³ per m² and second) gives a proton.
///
/// Roald 1950, eq. 9 and table II: `k = 0.33 V^0.59`, k in cm/min and V in mg of
/// magnesium per cm² and minute, from 1 to 64 mg, where the bubbles do nearly all
/// the stirring; 1 mg is 1.68e-4 m/s of hydrogen. The warming of the metal is in
/// it. Below that the correlation for electrodes in [`crate::mineral_rate`] gives
/// more; above it is up to four times too low.
fn hydrogen_stirring(gas_m_s: f64) -> f64 {
    5.5e-5 * (gas_m_s.max(0.0) / 1.68e-4).powf(0.59)
}

/// Width of a ribbon or a strip, m: an estimate, and the rate goes with its
/// fourth root at most.
const SHEET_WIDTH_M: f64 = 5e-3;

/// `6V/A` over what it was, when this share of the amount is left.
fn thinner(shape: PieceShape, left: f64) -> f64 {
    left.powf(1.0 - shape.surface_exponent())
}

/// One population of equal pieces.
#[derive(Debug, Clone, Copy)]
struct Pieces {
    start_moles: f64,
    moles: f64,
    start_diameter_m: f64,
    shape: PieceShape,
}

impl Pieces {
    fn diameter_m(&self) -> f64 {
        self.start_diameter_m * thinner(self.shape, self.moles / self.start_moles)
    }

    /// The length the liquid flows along.
    fn flow_length_m(&self) -> f64 {
        match self.shape {
            PieceShape::Sheet => self.diameter_m().max(SHEET_WIDTH_M),
            PieceShape::Grain | PieceShape::Wire => self.diameter_m(),
        }
    }
}

fn solid_moles(vessel: &Vessel, metal: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.species.0 == metal)
        .map(|p| p.moles.0)
        .sum()
}

/// Commit the same shrinkage used by the rate evaluation before a change
/// of geometry. This keeps a freshly ground diameter tied to surviving mass.
pub(crate) fn update_lots(vessel: &mut Vessel, metal: &str) -> f64 {
    let present = solid_moles(vessel, metal);
    let remaining = Remaining::new(vessel, metal, present);
    let unsized_total: f64 = vessel
        .lots
        .iter()
        .filter(|lot| is_lot(lot, metal) && lot.particle_size_um.is_none())
        .map(|lot| lot.moles.0)
        .sum();
    for lot in vessel.lots.iter_mut().filter(|lot| is_lot(lot, metal)) {
        let left = if lot.particle_size_um.is_none() {
            (remaining.unsized_moles / unsized_total).min(1.0)
        } else {
            remaining.fraction(lot)
        };
        if left < 1.0 {
            lot.moles.0 *= left;
            lot.particle_size_um = lot.particle_size_um.map(|d| d * thinner(lot.piece, left));
        }
    }
    present
}

fn is_lot(lot: &MaterialLot, metal: &str) -> bool {
    lot.species.0 == metal && lot.phase == Phase::Solid && lot.moles.0 > 0.0
}

/// Larger than powder, or a wire or sheet however thin.
fn is_coarse(lot: &MaterialLot) -> bool {
    lot.particle_size_um
        .is_some_and(|d| d > FINE_POWDER_UM || !lot.piece.is_grain())
}

/// Whether some of this metal is in pieces larger than powder.
pub(crate) fn in_pieces(vessel: &Vessel, metal: &str) -> bool {
    solid_moles(vessel, metal) > 0.0
        && vessel
            .lots
            .iter()
            .any(|lot| is_lot(lot, metal) && is_coarse(lot))
}

/// The metal (mol) present as powder.
pub(crate) fn powder_moles(vessel: &mut Vessel, metal: &str) -> f64 {
    let present = update_lots(vessel, metal);
    let pieces: f64 = vessel
        .lots
        .iter()
        .filter(|lot| is_lot(lot, metal) && is_coarse(lot))
        .map(|lot| lot.moles.0)
        .sum();
    (present - pieces).max(0.0)
}

/// Oxidant (mol) that can still reach this metal in this step.
pub(crate) fn allowance(vessel: &Vessel, oxidant: &str, metal: &str) -> f64 {
    vessel
        .metal_reach
        .iter()
        .find(|(o, m, _)| *o == oxidant && *m == metal)
        .map_or(0.0, |(_, _, moles)| *moles)
}

pub(crate) fn spend(vessel: &mut Vessel, oxidant: &str, metal: &str, moles: f64) {
    for (o, m, left) in &mut vessel.metal_reach {
        if *o == oxidant && *m == metal {
            *left = (*left - moles).max(0.0);
        }
    }
}

/// The heat of a step leaves the vessel as that of its largest attack does, and
/// the vessel dries as warm as that made it.
pub(crate) fn note_heat_kept(vessel: &mut Vessel, course: &Course, moles: f64) {
    let largest = vessel.metal_heat_kept.map_or(0.0, |(_, moles)| moles);
    if let Some(kept) = course.heat_kept().filter(|_| moles > largest) {
        vessel.metal_heat_kept = Some((kept.clamp(0.0, 1.0), moles));
        if let Some(airings) = course.airings() {
            vessel.airings = airings;
        }
    }
}

/// Puts what [`reach`] finds on the vessel, for the solve that follows.
pub(crate) fn expose(
    vessel: &mut Vessel,
    oxidant: &'static str,
    oxidant_moles: f64,
    metals: &[(&'static str, f64)],
    step: &Timed,
) {
    let reached = reach(vessel, oxidant, oxidant_moles, metals, step);
    vessel
        .metal_reach
        .extend(reached.into_iter().map(|(metal, n)| (oxidant, metal, n)));
}

/// The metal as populations. Metal in no lot, or of no declared size, has the
/// assumed grain.
fn pieces(vessel: &mut Vessel, metal: &str) -> Vec<Pieces> {
    let present = update_lots(vessel, metal);
    populations(vessel, metal, present).collect()
}

/// Oxidant (mol) that reaches each metal within `seconds`. The metals share
/// one solution, `oxidant_moles` in `water_kg`; `per_metal` is the oxidant one
/// mole of a metal uses up. The heat it gives off speeds up the rest.
fn reach(
    vessel: &mut Vessel,
    oxidant: &str,
    oxidant_moles: f64,
    metals: &[(&'static str, f64)],
    timed: &Timed,
) -> Vec<(&'static str, f64)> {
    let &Timed {
        seconds,
        tip_speed_m_s,
        ..
    } = timed;
    let volume_m3 = vessel.liquid_volume().0 / 1000.0;
    let carriers = carriers(vessel, oxidant);
    if carriers.is_empty() || seconds <= 0.0 || oxidant_moles <= 0.0 || volume_m3 <= 0.0 {
        return Vec::new();
    }
    let mut course = Course::of(vessel, timed);
    let heat_j_per_mol = timed.heat.per_mole(oxidant);

    struct Metal {
        key: &'static str,
        per_metal: f64,
        /// How much further than its ion a proton moves in the film, and the
        /// ion's charge.
        film_ratio: f64,
        ion_charge: f64,
        ion_heavier_by: f64,
        /// m³/mol and kg/mol.
        molar_volume: f64,
        molar_mass: f64,
        pieces: Vec<Pieces>,
        reached: f64,
    }
    let mut metals: Vec<Metal> = metals
        .iter()
        .filter_map(|&(key, per_metal)| {
            let data = species::lookup_key(key)?;
            let ion = crate::displacement::displacing_couple(key).map(|c| c.oxidised);
            let mobility = ion.and_then(diffusivity).zip(diffusivity(PROTON));
            Some(Metal {
                key,
                per_metal,
                // The film of a slower ion is thinner, as D^(1/3).
                film_ratio: mobility.map_or(1.0, |(ion, proton)| (proton / ion).powf(2.0 / 3.0)),
                ion_charge: ion.map_or(1.0, |i| f64::from(crate::conductivity::ion_charge(i))),
                ion_heavier_by: ion.map_or(0.0, heavier_by),
                molar_volume: data.molar_mass / data.density * 1e-6,
                molar_mass: data.molar_mass / 1000.0,
                pieces: pieces(vessel, key),
                reached: 0.0,
            })
        })
        .collect();

    // Every ion in the solution, as the sum of z2 c, mol/m3. Dissolving metal
    // hardly changes it: z protons leave for one ion of charge z.
    let ions = vessel
        .solution
        .as_ref()
        .map_or(0.0, |solution| 2000.0 * solution.ionic_strength);

    let mut oxidant_left = oxidant_moles;
    let mut left = seconds;
    while left > 0.0 && oxidant_left > 1e-6 * oxidant_moles {
        let temperature = course.now();
        let viscosity = kinematic_viscosity(temperature);
        // Stokes–Einstein carries the diffusivity over temperature.
        let faster = temperature / T0 * kinematic_viscosity(T0) / viscosity;
        let gas_per_oxidant = if oxidant == PROTON {
            HYDROGEN_M3_PER_MOL_K * temperature
        } else {
            0.0
        };
        let concentration = oxidant_left / volume_m3;
        // Oxidant per second at every population, and the longest step that
        // takes a small part of either reagent.
        let mut total = 0.0;
        let mut step = left;
        let mut rates = Vec::new();
        for metal in &metals {
            for piece in &metal.pieces {
                if piece.moles <= 0.0 {
                    rates.push(0.0);
                    continue;
                }
                let diameter = piece.diameter_m();
                let length = piece.flow_length_m();
                // The film gains the metal that dissolves into it, which is
                // what makes a still solution sink past the piece.
                let gain = metal.molar_mass * concentration / metal.per_metal / 1000.0;
                let k_l = if oxidant == PROTON {
                    let free = carriers[0].0 * faster;
                    let protons = concentration * carriers[0].1;
                    let molecules = concentration - protons;
                    let mut held_back = 1.0;
                    // Slow ions of the metal gather in the film, and with them
                    // the anion, taken as chloride.
                    let slower = |d: f64| metal.film_ratio * (d / carriers[0].0).powf(2.0 / 3.0);
                    let mut heavier = carriers.get(1).map_or(0.0, |&(d, _)| {
                        molecules * slower(d) / metal.ion_charge * metal.ion_heavier_by
                    });
                    if protons > 0.0 {
                        let support = (ions / protons - 2.0).max(0.0);
                        let (flux, ion, anion) =
                            migration(metal.film_ratio, metal.ion_charge, support);
                        held_back = flux;
                        heavier += protons
                            * (ion * metal.ion_heavier_by + (anion - 1.0) * heavier_by("Cl-")
                                - heavier_by("H+"));
                    }
                    let gain = (heavier / 1000.0).max(0.0);
                    let still = |d: f64| mass_transfer(length, d, viscosity, gain, tip_speed_m_s);
                    let film = |gas: f64| -> f64 {
                        let bubbles = hydrogen_stirring(gas);
                        carriers
                            .iter()
                            .enumerate()
                            .map(|(i, &(d0, share))| {
                                let d = d0 * faster;
                                let slowed = if i == 0 { held_back } else { 1.0 };
                                let still = still(d) * slowed;
                                let bubbles = (bubbles * (d / free).powf(2.0 / 3.0))
                                    .max(bubble_transfer(gas, d) * slowed);
                                share * (still.powi(3) + bubbles.powi(3)).cbrt()
                            })
                            .sum()
                    };
                    // The gas depends on the rate and the rate on the gas.
                    let mut k_l = film(0.0);
                    for _ in 0..20 {
                        k_l = film(k_l * concentration * gas_per_oxidant);
                    }
                    k_l
                } else {
                    mass_transfer(
                        length,
                        carriers[0].0 * faster,
                        viscosity,
                        gain,
                        tip_speed_m_s,
                    )
                };
                let area = 6.0 * piece.moles * metal.molar_volume / diameter;
                let rate = k_l * area * concentration;
                // The last thousandth of a piece goes at once.
                step = step
                    .min(0.05 * piece.moles.max(1e-3 * piece.start_moles) * metal.per_metal / rate);
                total += rate;
                rates.push(rate);
            }
        }
        if total <= 0.0 {
            break;
        }
        step = step
            .min(0.02 * oxidant_left / total)
            .min(course.step(total * heat_j_per_mol));
        let before = oxidant_left;
        let mut rates = rates.into_iter();
        for metal in &mut metals {
            for piece in &mut metal.pieces {
                let rate = rates.next().unwrap_or(0.0);
                let used = (rate * step).min(piece.moles * metal.per_metal);
                piece.moles -= used / metal.per_metal;
                metal.reached += used;
                oxidant_left -= used;
            }
        }
        course.pass(step, (before - oxidant_left) * heat_j_per_mol);
        left -= step;
    }
    note_heat_kept(vessel, &course, oxidant_moles - oxidant_left);
    metals
        .into_iter()
        .filter(|m| m.reached > 0.0)
        .map(|m| (m.key, m.reached))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::SpeciesId;
    use crate::units::Moles;

    fn at_room(seconds: f64, tip_speed_m_s: f64) -> Timed {
        Timed {
            seconds,
            tip_speed_m_s,
            began_k: T0,
            heat: Default::default(),
        }
    }

    fn etch(diameter_um: Option<f64>, seconds: f64, tip: f64) -> f64 {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        vessel.deposit(SpeciesId::new("water"), Moles(5.534), Phase::Liquid);
        // 5 g of copper.
        vessel.deposit_lot(
            SpeciesId::new("Cu"),
            Moles(5.0 / 63.546),
            Phase::Solid,
            None,
            diameter_um,
        );
        reach(
            &mut vessel,
            "Fe+3",
            0.04,
            &[("Cu", 2.0)],
            &at_room(seconds, tip),
        )
        .first()
        .map_or(0.0, |(_, n)| *n)
            / 0.04
    }

    #[test]
    fn every_ion_that_plates_out_has_a_diffusivity() {
        for couple in crate::displacement::SERIES {
            assert!(
                diffusivity(couple.oxidised).is_some(),
                "{}",
                couple.oxidised
            );
        }
    }

    #[test]
    fn the_field_holds_protons_back_unless_other_ions_carry_it() {
        let (alone, ..) = migration(5.58, 2.0, 0.0);
        assert!((0.6..0.67).contains(&alone), "{alone}");
        assert!(migration(5.58, 2.0, 200.0).0 > 0.97);
        assert!((migration(1.0, 2.0, 0.0).0 - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_sheet_keeps_its_area_and_a_wire_half_of_the_loss() {
        for (shape, exponent) in [
            (PieceShape::Grain, 2.0 / 3.0),
            (PieceShape::Wire, 0.5),
            (PieceShape::Sheet, 0.0),
        ] {
            let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
            vessel.deposit_lot(
                SpeciesId::new("Fe"),
                Moles(0.1),
                Phase::Solid,
                None,
                Some(1000.0),
            );
            vessel.lots[0].piece = shape;
            let surface = |n: f64| n * relative_surface(&vessel, "Fe", n);
            let ratio: f64 = surface(0.025) / surface(0.1);
            assert!((ratio - 0.25f64.powf(exponent)).abs() < 1e-12, "{shape:?}");
        }
    }

    /// Roald 1950, table II, no stirring: mg of magnesium per cm² and minute.
    #[test]
    fn magnesium_in_still_hydrochloric_acid_goes_at_the_measured_rate() {
        for (molar, measured) in [
            (0.021, 0.0229),
            (0.0592, 0.139),
            (0.1, 0.272),
            (0.181, 0.625),
            (0.27, 1.30),
            (0.389, 3.00),
            (0.59, 8.19),
            (0.8, 16.9),
            (1.08, 36.0),
        ] {
            let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
            vessel.deposit(SpeciesId::new("water"), Moles(55.34), Phase::Liquid);
            // A short piece of 1 cm in a litre: it hardly changes in 10 s.
            let moles = 1.0 * std::f64::consts::PI / 6.0 * 1.738 / 24.305;
            vessel.deposit_lot(
                SpeciesId::new("Mg"),
                Moles(moles),
                Phase::Solid,
                None,
                Some(1.0e4),
            );
            let protons = reach(
                &mut vessel,
                "H+",
                molar,
                &[("Mg", 2.0)],
                &at_room(10.0, 0.0),
            )[0]
            .1;
            let rate = protons / 2.0 * 24_305.0 / std::f64::consts::PI * 6.0;
            assert!(
                (0.7..1.4).contains(&(rate / measured)),
                "{molar} mol/L: {rate} against {measured}"
            );
        }
    }

    #[test]
    fn sized_powder_keeps_its_area_across_the_reference_diameter() {
        for diameter in [25.0, 50.0, 99.0, 100.0, 101.0, 500.0] {
            let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
            vessel.deposit_lot(
                SpeciesId::new("Zn"),
                Moles(0.1),
                Phase::Solid,
                None,
                Some(diameter),
            );
            let area = relative_surface(&vessel, "Zn", 0.1);
            assert!((area * diameter - 100.0).abs() < 1e-10);
            // One eighth the volume halves a sphere's diameter.
            let shrunk = relative_surface(&vessel, "Zn", 0.0125);
            assert!((shrunk / area - 2.0).abs() < 1e-10);
            vessel.contents[0].moles = Moles(0.0125);
            update_lots(&mut vessel, "Zn");
            assert!((relative_surface(&vessel, "Zn", 0.0125) - shrunk).abs() < 1e-10);
        }
    }

    #[test]
    fn mixed_powders_use_each_lot_once_and_do_not_spend_the_strip_first() {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        for d in [Some(25.0), Some(50.0), Some(500.0), None] {
            vessel.deposit_lot(SpeciesId::new("Fe"), Moles(0.01), Phase::Solid, None, d);
        }
        let area = |n| relative_surface(&vessel, "Fe", n);
        assert!((area(0.04) - (4.0 + 2.0 + 0.2 + 1.0) / 4.0).abs() < 1e-10);
        assert!((area(0.03) - (4.0 + 2.0 + 0.2) / 3.0).abs() < 1e-10);
        assert!((area(0.01) - 0.2).abs() < 1e-10);
        let before = area(0.015);
        vessel.contents[0].moles = Moles(0.015);
        update_lots(&mut vessel, "Fe");
        assert!((relative_surface(&vessel, "Fe", 0.015) - before).abs() < 1e-10);
        assert!((vessel.lots[2].moles.0 - 0.01).abs() < 1e-12);
        assert_eq!(vessel.lots[3].moles.0, 0.0);
    }

    #[test]
    fn surface_per_amount_falls_with_the_size_and_grows_as_pieces_shrink() {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        assert_eq!(relative_surface(&vessel, "Fe", 0.1), 1.0);
        vessel.deposit_lot(
            SpeciesId::new("Fe"),
            Moles(0.1),
            Phase::Solid,
            None,
            Some(2000.0),
        );
        assert!((relative_surface(&vessel, "Fe", 0.1) - 0.05).abs() < 1e-12);
        assert!((relative_surface(&vessel, "Fe", 0.0125) - 0.1).abs() < 1e-12);
        // Powder beside the piece goes first and has all of its surface.
        assert!((relative_surface(&vessel, "Fe", 0.2) - 0.525).abs() < 1e-12);
    }

    /// CRC gives 0.604e-9 m²/s for iron(III) itself.
    #[test]
    fn conductivity_gives_the_tabulated_diffusivity() {
        let d = diffusivity("Fe+3").unwrap();
        assert!((d - 0.604e-9).abs() < 0.005e-9, "{d:e}");
    }

    #[test]
    fn a_sheet_takes_hours_and_powder_minutes() {
        assert_eq!(etch(Some(1500.0), 0.0, 0.0), 0.0);
        assert!(etch(Some(1500.0), 600.0, 0.0) < 0.3);
        assert!(etch(Some(1500.0), 86_400.0, 0.0) > 0.95);
        assert!(etch(None, 1800.0, 0.0) > 0.95);
    }

    #[test]
    fn stirring_and_a_finer_grain_are_faster() {
        let still = etch(Some(1500.0), 600.0, 0.0);
        assert!(etch(Some(1500.0), 600.0, 0.5) > 1.5 * still);
        assert!(etch(Some(700.0), 600.0, 0.0) > 1.5 * still);
    }

    /// The result may not depend on how many pieces of time it is asked in.
    #[test]
    fn the_first_moments_are_proportional_to_time() {
        let one = etch(Some(1500.0), 60.0, 0.0);
        let two = etch(Some(1500.0), 120.0, 0.0);
        assert!((two / one - 2.0).abs() < 0.05, "{one} {two}");
    }
}
