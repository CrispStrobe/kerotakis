//! The metallic state: displacement, the activity series, and the
//! potential a metal electrode pins (PLAN.md, P3e / L3e).
//!
//! A metal in a beaker used to be booked as its cation the moment it
//! touched water, so two moles of electrons per mole of magnesium ribbon
//! ceased to exist before any electron balance saw them, and the most
//! famous displacement reaction in school chemistry came back as copper
//! *hydroxide*. Commit 17bea5b made the bench say so. This module makes
//! that announcement obsolete.
//!
//! # Why an own module rather than PHREEQC phases
//!
//! Checked before designing (2026-08-20, `grep -A3 -E '^(Ag|Cu|Zn|Fe|Mg)Metal'`
//! over `vendor/iphreeqc/database/*.dat` — a first grep for "Silver" and
//! "Copper" missed them, and a peer's fuzz test found them the hard way):
//! wateq4f defines `AgMetal`, `CuMetal` (on the Cu⁺ couple) and `ZnMetal`;
//! it has no iron and no magnesium; minteq.v4, pitzer and phreeqc.dat
//! define no metal phase at all. So `EQUILIBRIUM_PHASES` could carry three
//! metals on one route, and not the magnesium ribbon the flagship reaction
//! is built on, nor the iron that zinc protects. The metallic state is
//! therefore this lab's own model, stated as such — and the database's
//! own `log_k` for the metals it *does* know is the independent check on
//! it (tests/displacement.rs: agreement to within a millivolt).
//!
//! # The model, and its domain
//!
//! Each couple `Ox + n e⁻ → Red` carries a curated standard potential E°
//! with its source. Two couples react when the oxidant's Nernst potential
//! is above the reductant's:
//!
//! ```text
//! E = E° + (RT ln 10 / nF) · log₁₀ a(Ox)      (metal: a(Red) = 1)
//! ```
//!
//! and the extent is found by bisection on the cell potential until either
//! it closes to zero (a genuine Nernst equilibrium, for couples that sit
//! close together) or a reagent runs out (the school case: Mg/Cu²⁺ is
//! 2.7 V apart, K ≈ 10⁹², and it goes to the last ion). The activities are
//! the ones PHREEQC has just computed for this vessel — the free-ion
//! activity, which is what Nernst wants — with molality standing in only
//! where the speciation has not named the ion.
//!
//! What this does **not** model, said here and in the beaker where it
//! bites: kinetics (a passivated aluminium sheet, the slow reaction of
//! magnesium with water itself), oxidising acids (nitric acid dissolves
//! copper by a different couple), overpotentials, and air oxidising a metal
//! that is merely sitting in solution. E° values are taken at 25 °C and
//! used at the vessel temperature without a dE°/dT correction.
//!
//! Heat comes from the same data a thermochemistry table would use: the
//! standard enthalpies of formation of the aqueous ions, metals and H₂ at
//! zero. Zinc into copper sulfate then releases the textbook −217 kJ/mol
//! as a computed difference, not a number written next to the reaction.

use crate::i18n::Locale;
use crate::ops::Event;
use crate::phrase::{Phrase, Slot};
use crate::solve::{Equilibrator, SolveError};
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::{ThermalMode, Vessel};

/// Charge on a mole of electrons, C/mol.
///
/// Exact since the 2019 SI redefinition — the elementary charge and the
/// mole are both defined, so this is a product of two definitions rather
/// than a measurement, unlike every other constant in this file.
pub const FARADAY: f64 = 96_485.332_12;
/// Below this, an amount is bookkeeping noise rather than a reagent.
const TRACE: f64 = 1e-12;
/// The acid pseudo-species. Free acid has no portion of its own in the
/// inventory: it is the vessel's unspent acidity, `−solute_charge` plus
/// whatever `LEDGER_ACIDS` still holds.
const HYDROGEN_ION: &str = "H+";

/// Dissolved species that carry a titratable proton the charge sum cannot
/// see, with the conjugate base they become on giving it up.
///
/// `−solute_charge` counts the protons the charge balance implies, and for
/// years that was every proton in the vessel — not by design, but because
/// the aqueous readback booked each element total to a single ion and so
/// stripped every weak acid of its proton before the ledger saw it. A
/// beaker of vinegar arrived as 0.1 mol of acetate ion, net charge −0.1,
/// and the proxy read 0.1 by coincidence.
///
/// Now that the readback keeps both members of a protonation pair, the
/// coincidence is gone and the proxy is wrong in the other direction: the
/// same beaker reads a net charge of about −1e-3, because that is all that
/// is dissociated at any instant. It still dissolves 0.05 mol of magnesium,
/// because the acid keeps dissociating as the metal consumes what is free.
/// The titratable proton is the one that matters, and it is not the free
/// one.
///
/// **Ammonium is deliberately absent.** `NH4+` is the acid of a pair the
/// ledger now carries, and 0.1 mol of ammonium chloride genuinely holds
/// 0.1 mol of titratable protons — you can put them on a burette. But its
/// pKa is 9.25, magnesium in ammonium chloride is a slow reaction, and this
/// module computes thermodynamics with an overpotential gate rather than a
/// rate. Adding it here would dissolve the metal completely and promptly,
/// which is a claim about speed that nothing in this file is entitled to
/// make. It wants the rate model, not a table row.
///
/// **Dissolved SO2 is here; bisulfite is not.** Neutral S(IV) is carried
/// as registry `SO2` (Goldberg and Parker 1985 slice), and its first
/// dissociation, SO2 + H2O = HSO3- + H+, has pKa 1.86 (ΔG 10.60 kJ/mol):
/// stronger than acetic acid, so the instant-ledger argument that admits
/// vinegar admits it a fortiori. The second proton (HSO3-, pKa 7.20) is
/// the ammonium case and stays out. Spending SO2's proton also spends the
/// water it came from; [`LEDGER_ACID_WATER`] records that.
const LEDGER_ACIDS: &[(&str, &str)] = &[("CH3COOH", "CH3COO-"), ("SO2", "HSO3-")];

/// Water a ledger acid consumes per proton it gives up, for acids whose
/// proton comes from the solvent rather than the acid formula
/// (SO2 + H2O → HSO3- + H+). Absent rows consume none.
const LEDGER_ACID_WATER: &[(&str, f64)] = &[("SO2", 1.0)];

/// The ledger acids, for the cross-crate check that they are species the
/// aqueous readback actually puts in the inventory. An acid counted here
/// that no protonation split carries would be counted and never present.
pub fn ledger_acids() -> &'static [(&'static str, &'static str)] {
    LEDGER_ACIDS
}
const HYDROGEN_GAS: &str = "H2";

/// One redox couple `ν Ox + n e⁻ → Red`, with the data that makes it
/// computable and the provenance that makes it checkable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Couple {
    /// Registry key of the oxidised member, dissolved (`"Cu+2"`), or
    /// `"H+"` for the acid couple.
    pub oxidised: &'static str,
    /// How many of the oxidised species per reduced one: 2 for 2 H⁺ → H₂.
    pub oxidised_per_reduced: f64,
    /// Registry key of the reduced member: a metal, or hydrogen gas.
    pub reduced: &'static str,
    pub reduced_phase: Phase,
    /// Electrons transferred per reduced member formed.
    pub electrons: f64,
    /// Standard reduction potential, V vs SHE, 25 °C.
    pub e0_volts: f64,
    /// Standard enthalpy of formation of the oxidised member, kJ/mol
    /// (aqueous ion, infinite dilution). The reduced member — a metal in
    /// its standard state, or H₂ — is zero by definition.
    pub dfh_oxidised_kj: f64,
    pub source: &'static str,
}

const CRC: &str = "E°: CRC Handbook of Chemistry and Physics, 'Electrochemical Series' (Vanýsek), 25 °C vs SHE - a commercial compilation, ranking below a primary measurement but perfectly citable. ΔfH°(aq ion): NBS Tables of Chemical Thermodynamic Properties (Wagman et al., 1982), a United States Government work. THE ASYMMETRY POINTS AT AN UPGRADE. A standard electrode potential is nFE° = -ΔfG°, so the Wagman tables that already stand behind the enthalpies here could support the potentials by DERIVATION, which would put both halves of this line on one primary-adjacent footing instead of two. Deriving twenty-odd potentials is a separate piece of work and is not done here. The vendored PHREEQC databases were considered and set aside for the reason recorded in conductivity::LAMBDA_SOURCE: a redox log_k IS a potential in other units, so reading E° back out of one is a round trip rather than a second source";

/// The activity series this lab computes with, most noble first.
///
/// The ordering is what the German curriculum calls *die Spannungsreihe*.
/// Where a shipped dataset has an opinion it agrees: wateq4f's `ZnMetal`
/// and `AgMetal` reproduce these E° to < 1 mV, and llnl.dat (not shipped)
/// gives the same order for all five with values 40–70 mV lower on its own
/// O₂ convention. The values used are the CRC ones because that is the
/// table a school checks against.
pub const SERIES: &[Couple] = &[
    Couple {
        oxidised: "Ag+",
        oxidised_per_reduced: 1.0,
        reduced: "Ag",
        reduced_phase: Phase::Solid,
        electrons: 1.0,
        e0_volts: 0.7996,
        dfh_oxidised_kj: 105.579,
        source: CRC,
    },
    Couple {
        oxidised: "Cu+2",
        oxidised_per_reduced: 1.0,
        reduced: "Cu",
        reduced_phase: Phase::Solid,
        electrons: 2.0,
        e0_volts: 0.3419,
        dfh_oxidised_kj: 64.77,
        source: CRC,
    },
    Couple {
        oxidised: HYDROGEN_ION,
        oxidised_per_reduced: 2.0,
        reduced: HYDROGEN_GAS,
        reduced_phase: Phase::Gas,
        electrons: 2.0,
        e0_volts: 0.0,
        dfh_oxidised_kj: 0.0,
        source:
            "the standard hydrogen electrode, E° = 0 by definition; ΔfH°(H⁺, aq) = 0 by convention",
    },
    Couple {
        oxidised: "Pb+2",
        oxidised_per_reduced: 1.0,
        reduced: "Pb",
        reduced_phase: Phase::Solid,
        electrons: 2.0,
        e0_volts: -0.1262,
        dfh_oxidised_kj: -1.7,
        source: CRC,
    },
    // The NBS free energy of the ion (-27.2 kJ/mol, 3 M perchlorate) gives
    // -0.141 V.
    Couple {
        oxidised: "Sn+2",
        oxidised_per_reduced: 1.0,
        reduced: "Sn",
        reduced_phase: Phase::Solid,
        electrons: 2.0,
        e0_volts: -0.1375,
        dfh_oxidised_kj: -8.8,
        source: CRC,
    },
    Couple {
        oxidised: "Fe+2",
        oxidised_per_reduced: 1.0,
        reduced: "Fe",
        reduced_phase: Phase::Solid,
        electrons: 2.0,
        e0_volts: -0.447,
        dfh_oxidised_kj: -89.1,
        source: CRC,
    },
    Couple {
        oxidised: "Zn+2",
        oxidised_per_reduced: 1.0,
        reduced: "Zn",
        reduced_phase: Phase::Solid,
        electrons: 2.0,
        e0_volts: -0.7618,
        dfh_oxidised_kj: -153.89,
        source: CRC,
    },
    Couple {
        oxidised: "Mg+2",
        oxidised_per_reduced: 1.0,
        reduced: "Mg",
        reduced_phase: Phase::Solid,
        electrons: 2.0,
        e0_volts: -2.372,
        dfh_oxidised_kj: -466.85,
        source: CRC,
    },
];

/// The water couple, `2 H₂O + 2 e⁻ → H₂ + 2 OH⁻`, V vs SHE at 25 °C:
/// the hydrogen line at pH 14. A metal whose own couple sits below it can
/// take electrons' worth of hydrogen out of neutral water itself, with no
/// acid in the glass at all.
pub const WATER_REDUCTION_E0_VOLTS: f64 = -0.8277;

/// ΔfH° of liquid water and of the aqueous hydroxide ion, kJ/mol, from the
/// same NBS tables (Wagman et al., 1982) the couples' ion enthalpies come
/// from, so the heat of a metal in water is one consistent Hess sum.
const DFH_WATER_LIQUID_KJ: f64 = -285.830;
const DFH_HYDROXIDE_AQ_KJ: f64 = -229.994;

/// Metals that react with cold water itself, fast, to completion:
/// `M + n H₂O → Mⁿ⁺ + n OH⁻ + n/2 H₂`.
///
/// Two conditions and both are needed. The first is thermodynamic and
/// checked by a test: the couple sits below [`WATER_REDUCTION_E0_VOLTS`],
/// so even neutral water is an oxidant for it (K ≥ 10³⁰ for every row).
/// The second is kinetic and CURATED: the metal's hydroxide carries itself
/// away into the water instead of skinning the surface over. The alkali
/// hydroxides are very soluble and the metals race across the water;
/// calcium hydroxide is sparingly soluble and calcium fizzes steadily
/// rather than violently. Magnesium passes the first test (−2.37 V) and
/// fails the second — Mg(OH)₂ is practically insoluble and coats the
/// ribbon, so cold water makes only a few bubbles over hours — and that is
/// why it is NOT here, and why [`bystanders`] still says its slow reaction
/// with water is not modelled.
///
/// E°: CRC Handbook 'Electrochemical Series' (Vanýsek), as [`SERIES`].
/// ΔfH°(aq ion): Wagman et al. 1982 (NBS tables), as [`SERIES`].
pub const WATER_REACTIVE: &[Couple] = &[
    Couple {
        oxidised: "K+",
        oxidised_per_reduced: 1.0,
        reduced: "K",
        reduced_phase: Phase::Solid,
        electrons: 1.0,
        e0_volts: -2.931,
        dfh_oxidised_kj: -252.38,
        source: CRC,
    },
    Couple {
        oxidised: "Ca+2",
        oxidised_per_reduced: 1.0,
        reduced: "Ca",
        reduced_phase: Phase::Solid,
        electrons: 2.0,
        e0_volts: -2.868,
        dfh_oxidised_kj: -542.83,
        source: CRC,
    },
    Couple {
        oxidised: "Na+",
        oxidised_per_reduced: 1.0,
        reduced: "Na",
        reduced_phase: Phase::Solid,
        electrons: 1.0,
        e0_volts: -2.71,
        dfh_oxidised_kj: -240.12,
        source: CRC,
    },
];

/// The water-reactive couple a metal is the reduced member of.
pub fn water_couple_of_metal(key: &str) -> Option<&'static Couple> {
    WATER_REACTIVE.iter().find(|c| c.reduced == key)
}

/// One metal that reacted with water, for the record and the equation.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterReaction {
    pub metal: &'static Couple,
    /// Moles of metal consumed.
    pub metal_moles: f64,
    /// Moles of hydrogen made.
    pub hydrogen_moles: f64,
    /// Heat released into the vessel, J (positive = exothermic).
    pub heat_joules: f64,
}

impl WaterReaction {
    /// Standard reaction enthalpy per mole of metal, kJ/mol, by Hess's law
    /// over formation enthalpies (the metal and H₂ at zero by definition).
    pub fn enthalpy_kj_per_mol(c: &Couple) -> f64 {
        c.dfh_oxidised_kj * c.oxidised_per_reduced + c.electrons * DFH_HYDROXIDE_AQ_KJ
            - c.electrons * DFH_WATER_LIQUID_KJ
    }

    /// The balanced equation in whole numbers: `2 Na + 2 H2O → 2 Na+ + 2 OH- + H2`.
    pub fn equation(&self) -> String {
        let n = self.metal.electrons as u64;
        // n/2 H₂ per metal: double everything for an odd charge.
        let k = if n % 2 == 1 { 2 } else { 1 };
        let m = k;
        let water = n * k;
        let hydrogen = n * k / 2;
        format!(
            "{}{} + {}H2O → {}{} + {}OH- + {}H2",
            coefficient(m),
            self.metal.reduced,
            coefficient(water),
            coefficient(m),
            self.metal.oxidised,
            coefficient(water),
            coefficient(hydrogen),
        )
    }
}

/// React every water-reactive metal in the vessel with the liquid water,
/// to completion or until the water runs out.
///
/// The equilibrium constant is astronomically large for every row of
/// [`WATER_REACTIVE`], so the end point is exhaustion, not a Nernst root.
/// The hydroxide is booked as an `OH-` portion beside the cation, exactly
/// as the chloralkali cell books the caustic soda it makes; the next
/// aqueous solve folds it into the acid-base basis and neutralises any
/// acid that was already there. Hydrogen goes out as a gas event, or
/// stays in a sealed headspace. The heat is the Hess sum of
/// [`WaterReaction::enthalpy_kj_per_mol`], charged here and booked as
/// paid on the step snapshot so the aqueous tail does not price it twice.
pub fn react_with_water(vessel: &mut Vessel) -> (Vec<Event>, Vec<WaterReaction>) {
    let mut events = Vec::new();
    let mut done = Vec::new();
    if kgw(vessel) <= crate::OBSERVABLE_MOLES * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL {
        return (events, done);
    }
    for c in WATER_REACTIVE {
        let metal = moles_in(vessel, c.reduced, Phase::Solid);
        if metal <= TRACE {
            continue;
        }
        let water = moles_in(vessel, "water", Phase::Liquid);
        let reacted = metal.min(water / c.electrons);
        if reacted <= TRACE {
            continue;
        }
        let t_ref = Kelvin::STANDARD.0;
        let held_before = vessel.energy_between(t_ref, vessel.temperature.0);
        let contents_before = vessel.contents.clone();
        let made = reacted * c.electrons;
        let hydrogen = reacted * c.electrons / 2.0;
        // Acid already in the glass takes the hydroxide as it forms:
        // H⁺ + OH⁻ → H₂O, which hands the water back. Pricing it here keeps
        // the whole step's heat in one owner — the aqueous tail does not
        // add heat to a step another solver has already priced — and the
        // sum is the metal-in-acid enthalpy by Hess's law.
        let neutralised = made.min(oxidant_available(vessel, &SERIES[2]));
        let hydroxide = made - neutralised;
        let heat_joules = (-WaterReaction::enthalpy_kj_per_mol(c) * reacted
            - (DFH_WATER_LIQUID_KJ - DFH_HYDROXIDE_AQ_KJ) * neutralised)
            * 1000.0;

        vessel.withdraw_phase(&SpeciesId::new(c.reduced), Moles(reacted), Phase::Solid);
        if neutralised > 0.0 {
            consume_acidity(vessel, neutralised);
        }
        if hydroxide > 0.0 {
            vessel.withdraw_phase(&SpeciesId::new("water"), Moles(hydroxide), Phase::Liquid);
            vessel.deposit(SpeciesId::new("OH-"), Moles(hydroxide), Phase::Aqueous);
        }
        vessel.deposit(
            SpeciesId::new(c.oxidised),
            Moles(reacted * c.oxidised_per_reduced),
            Phase::Aqueous,
        );
        let record = WaterReaction {
            metal: c,
            metal_moles: reacted,
            hydrogen_moles: hydrogen,
            heat_joules,
        };
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: record.equation(),
        });
        events.push(Event::Consumed {
            vessel: vessel.id,
            species: SpeciesId::new(c.reduced),
            moles: Moles(reacted),
            remaining: Some(Moles(moles_in(vessel, c.reduced, Phase::Solid))),
        });
        let h2 = SpeciesId::new(HYDROGEN_GAS);
        let mut evolved = 0.0;
        if vessel.retain_gas(h2.clone(), Moles(hydrogen)) {
            events.push(Event::GasContained {
                vessel: vessel.id,
                species: h2,
                moles: Moles(hydrogen),
            });
        } else {
            evolved = hydrogen;
            events.push(Event::GasEvolved {
                vessel: vessel.id,
                species: h2,
                moles: Moles(hydrogen),
            });
        }
        vessel.solute_charge = solute_charge(vessel);
        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && vessel.heat_capacity() > 0.0 {
            let t_new = vessel.temperature_after_from(t_ref, held_before + heat_joules);
            vessel.temperature = Kelvin(t_new.max(0.0));
        }
        if let Some(start) = vessel.step_start.as_mut() {
            book_paid_change(start, &contents_before, &vessel.contents);
            // The hydroxide portion is analytical basis, which the heat
            // balance does not tally; it reads free hydroxide from the
            // speciation against this baseline instead. Its heat was
            // charged above, so move the baseline with it — otherwise the
            // tail sees hydroxide appear from nowhere and refuses the step.
            start.free_hydroxide += hydroxide;
            if evolved > 0.0 {
                start.note_heat_paid(&SpeciesId::new(HYDROGEN_GAS), Phase::Gas, evolved);
            }
        }
        let name = species::lookup_key(c.reduced)
            .map(|d| d.name)
            .unwrap_or(c.reduced);
        let reason = Phrase::new(
            "not-modeled.water-metal-rate",
            "how fast and how violently {name} reacts with the water: it sits far below hydrogen in the activity series (E° {e_self} V against {e_water} V for water itself) and its hydroxide carries itself away instead of coating the metal, so this lab takes the reaction to completion and prices its heat. The pace — skating, melting, the hydrogen catching fire — is a rate it does not compute",
            vec![
                ("name".to_string(), Slot::term("species", name)),
                ("e_self".to_string(), Slot::number(format!("{:+.3}", c.e0_volts))),
                (
                    "e_water".to_string(),
                    Slot::number(format!("{WATER_REDUCTION_E0_VOLTS:+.3}")),
                ),
            ],
        );
        events.push(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::RateNotModelled,
            reason,
        ));
        done.push(record);
    }
    (events, done)
}

/// Hydrogen overpotential on each metal, V — the extra push hydrogen gas
/// needs before it will form on that surface, at a bench-scale current
/// density (~1 mA/cm²).
///
/// This is a curated claim about *rates*, in the same spirit as
/// `FAST_REDOX` in the aqueous engine, and it is the reason real
/// batteries exist: thermodynamics says lead should fizz its way out of
/// sulfuric acid, and a lead-acid accumulator sits in a car for years
/// because hydrogen on lead costs 0.88 V that the 0.13 V driving force
/// cannot pay. For the metals this lab already has it changes no outcome
/// — magnesium reacts hard, zinc and iron in strong acid clear the barrier
/// by a few hundredths of a volt (which is why they fizz so much less
/// enthusiastically than magnesium), copper and silver were inert
/// already — and that is the point: the model earns its place by
/// predicting the five outcomes already observed and getting the margins
/// right.
///
/// Its limit, stated: overpotential depends on current density and the
/// bench has none, so one number per metal can say "blocked on the
/// timescale of a lesson" and "marginal"; it cannot say "four hours".
pub const HYDROGEN_OVERPOTENTIAL: &[(&str, f64)] = &[
    // ESTIMATE. Magnesium corrodes too fast to hold a steady Tafel line
    // and is not reliably tabulated at all; its driving force is 2.37 V
    // against any plausible barrier, so nothing turns on this number.
    ("Mg", 0.70),
    ("Fe", 0.40),
    ("Cu", 0.60),
    // Compilations spread 0.30–0.75 V. Silver is thermodynamically inert
    // in acid regardless, so no outcome depends on which is right.
    ("Ag", 0.48),
    ("Zn", 0.72),
    ("Pb", 0.88),
    ("Sn", 0.86),
];

/// Where the overpotentials come from — stated as what it is. A metal not
/// in the table gets no barrier, which is the honest default: no claim.
pub const HYDROGEN_OVERPOTENTIAL_SOURCE: &str = "Hydrogen overpotentials at roughly 1 mA/cm² on the bare metal in acid, as commonly tabulated in electrochemistry texts. Values vary between compilations by 0.1-0.2 V and rise with current density — lead is quoted anywhere from 0.5 to 1.1 V — so these are the right order and the right ORDERING, not measurements. Curated, uncited, and labelled as such because no primary source was consulted.";

/// Below this margin over the barrier the reaction runs, but how fast is
/// a question the bench cannot answer, and it says so.
const MARGINAL_VOLTS: f64 = 0.1;

/// How small the leftover ion has to be, measured against the metal that
/// came out of it, before the beaker reads as "all of it plated".
///
/// A displacement that runs to the Nernst root rather than to exhaustion
/// leaves a trace of the ion behind — iron in copper sulfate settles with
/// a few parts in ten thousand of the copper still dissolved — and that
/// trace is above [`crate::OBSERVABLE_MOLES`] while being nothing anyone
/// would call a blue solution. Five percent is deliberately generous: the
/// sentence it gates says what happened, and it says so with the number
/// beside it, so a reader can see how much "all but a trace" was.
const SPENT_ION_FRACTION: f64 = 0.05;

pub fn hydrogen_overpotential(metal: &str) -> f64 {
    HYDROGEN_OVERPOTENTIAL
        .iter()
        .find(|(m, _)| *m == metal)
        .map(|(_, eta)| *eta)
        .unwrap_or(0.0)
}

/// The couple a metal (or hydrogen) is the reduced member of.
pub fn couple_of_metal(key: &str) -> Option<&'static Couple> {
    SERIES.iter().find(|c| c.reduced == key)
}

/// The couple a dissolved ion is the oxidised member of.
pub fn couple_of_ion(key: &str) -> Option<&'static Couple> {
    SERIES.iter().find(|c| c.oxidised == key)
}

/// A registry species that is one metallic element, solid, and nothing
/// else — a ribbon of magnesium rather than a salt of it. Oxidation state
/// zero by definition, which is exactly what booking it as its cation
/// loses.
///
/// Carbon and sulfur are single-element solids too, and are not metals;
/// they are excluded by name because "metal" is not something a formula
/// can tell you.
pub fn is_elemental_metal(key: &str) -> bool {
    const NONMETALS: &[&str] = &["C", "S", "P", "I", "B", "Se", "Si", "Br"];
    let Some(d) = species::lookup_key(key) else {
        return false;
    };
    if d.standard_phase != Phase::Solid {
        return false;
    }
    crate::stoich::parse_formula(d.formula)
        .map(|f| {
            f.counts.len() == 1
                && f.counts.values().all(|n| *n == 1.0)
                && f.charge == 0.0
                && !f.counts.keys().any(|el| NONMETALS.contains(&el.as_str()))
        })
        .unwrap_or(false)
}

/// RT ln10 / F at this temperature: 0.05916 V at 25 °C.
fn nernst_slope(t: Kelvin) -> f64 {
    crate::relations::nernst_slope(t)
}

fn moles_in(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn kgw(vessel: &Vessel) -> f64 {
    moles_in(vessel, "water", Phase::Liquid) * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL
}

/// How much acid this vessel is still holding, in moles of proton.
///
/// The dissociated part is the solutes' charge imbalance; the rest is
/// sitting on undissociated weak acids, which are neutral and so invisible
/// to a charge sum. Both are titratable and a metal — or a hypochlorite —
/// gets at both, because the acid keeps dissociating as what is free is
/// consumed.
///
/// Public because it is the one definition of "is there acid in this
/// beaker", and `curated` needs the same answer this module does. Two
/// definitions of that would drift, and the second one would be wrong in
/// the same way the first was before `LEDGER_ACIDS` existed.
pub fn unspent_acidity(vessel: &Vessel) -> f64 {
    (-vessel.solute_charge).max(0.0) + bound_protons(vessel)
}

/// The titratable acidity that ROOM AIR ALONE accounts for in this vessel,
/// in moles — the zero point of "is there acid in this beaker", not a
/// reagent in it.
///
/// EXP-57 put a room around the bench, and the room is slightly acid.
/// Water standing open comes to pH 5.6, which is what rain is, and every
/// mole of CO₂ that arrives is booked by the aqueous readback as HCO₃⁻ —
/// an anion with no cation beside it, so [`unspent_acidity`] reads a
/// proton for each one. It is not wrong to: carbonic acid IS titratable.
/// It is wrong to call it a REAGENT.
///
/// Without this the gates below flip on the room itself. Measured: iron
/// and oxygen in salt water for a day takes up 1.35 µmol of carbon, clears
/// the 1 µmol bar by a third, and the displacement route takes a beaker
/// the corrosion route is already computing — so `th-068` said both
/// "iron corrodes, 4.48 mmol reacted" and "iron does not react" in one
/// transcript. Two engines narrating one beaker is precisely what these
/// gates exist to prevent, and a threshold in absolute moles could not
/// tell a room from a reagent.
///
/// The ceiling is Henry's law at the room's partial pressure, over the
/// vessel's own liquid — the same `K_H` and the same
/// [`crate::clock::ATMOSPHERIC_CO2_ATM`] that
/// [`crate::clock::GasExchangeClock`] delivers the carbon with, so the
/// allowance and the delivery cannot drift apart. Every mole of it is a
/// mole of titratable acidity at most, which makes this an upper bound
/// rather than a fit.
///
/// Zero for anything that is not open to the room: a sealed or swept
/// headspace is a boundary somebody chose, and its carbon is a reagent.
pub fn room_air_acidity_mol(vessel: &Vessel) -> f64 {
    if !matches!(vessel.headspace, crate::vessel::Headspace::Open) {
        return 0.0;
    }
    let volume_l = vessel.solvent_volume().0;
    if volume_l <= 0.0 {
        return 0.0;
    }
    let Some(coeff) = crate::properties::henry_lookup("CO2") else {
        return 0.0;
    };
    let k_h = crate::properties::henry_at_t(coeff, vessel.temperature.0).value;
    k_h * crate::clock::ATMOSPHERIC_CO2_ATM * volume_l
}

/// Whether there is acid here a metal could actually get at — above the
/// room's own contribution, which [`room_air_acidity_mol`] states.
pub fn acid_beyond_the_room(vessel: &Vessel) -> bool {
    oxidant_available(vessel, &SERIES[2]) > crate::OBSERVABLE_MOLES
}

/// Remove titratable protons from the material inventory. The caller owns the
/// matching product and refreshes charge after applying its full reaction.
pub(crate) fn consume_acidity(vessel: &mut Vessel, moles: f64) {
    let free = (-vessel.solute_charge).max(0.0).min(moles);
    vessel.withdraw(&SpeciesId::new("H+"), Moles(free));
    let mut remaining = (moles - free).max(0.0);
    for (acid, base) in LEDGER_ACIDS {
        if remaining <= TRACE {
            break;
        }
        let spent = remaining.min(vessel.moles_of(&SpeciesId::new(acid)).0);
        if spent > TRACE {
            let water_per = LEDGER_ACID_WATER
                .iter()
                .find(|(key, _)| key == acid)
                .map_or(0.0, |(_, w)| *w);
            // Never spend more of the acid than its water can pay for.
            let spent = if water_per > 0.0 {
                let liquid: f64 = vessel
                    .contents
                    .iter()
                    .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
                    .map(|p| p.moles.0)
                    .sum();
                spent.min(liquid / water_per)
            } else {
                spent
            };
            if spent <= TRACE {
                continue;
            }
            vessel.withdraw(&SpeciesId::new(acid), Moles(spent));
            if water_per > 0.0 {
                vessel.withdraw_phase(
                    &SpeciesId::new("water"),
                    Moles(spent * water_per),
                    Phase::Liquid,
                );
            }
            vessel.deposit(SpeciesId::new(base), Moles(spent), Phase::Aqueous);
            remaining -= spent;
        }
    }
}

/// Protons the ledger holds on undissociated weak acids — the ones
/// `solute_charge` cannot see, because an undissociated acid is neutral.
///
/// See `LEDGER_ACIDS` for why this is not simply every acid in the
/// registry. Counted per mole of acid: each row here gives up one proton,
/// and a polyprotic acid would need a row per step rather than a count.
fn bound_protons(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        // Aqueous OR liquid. An acid that has been through a solve is
        // booked as dissolved; one that has just been poured in is still
        // sitting in its own standard phase, and acetic acid's is liquid.
        // Counting only the first meant a beaker was not acidic until it
        // had been solved once — so the bleach-and-acid warning fired if
        // the vinegar was already there and stayed silent if the vinegar
        // was what you were pouring, which is the order somebody actually
        // does it in. The same matter is never in both phases at once, so
        // there is nothing to double count.
        .filter(|p| matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .filter(|p| LEDGER_ACIDS.iter().any(|(acid, _)| *acid == p.species.0))
        .map(|p| p.moles.0)
        .sum()
}

/// Share of the unspent acidity that sits on undissociated molecules.
pub(crate) fn bound_acid_share(vessel: &Vessel) -> f64 {
    let bound = bound_protons(vessel);
    let all = unspent_acidity(vessel);
    if all > 0.0 {
        (bound / all).min(1.0)
    } else {
        0.0
    }
}

/// Σ z·n over the dissolved portions. Historically the whole of the
/// vessel's unspent acidity; now the dissociated part of it, with
/// `bound_protons` carrying the rest.
pub fn solute_charge(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && !species::is_acid_base_basis(&p.species.0))
        .filter_map(|p| {
            let d = species::lookup(&p.species)?;
            let f = crate::stoich::parse_formula(d.formula).ok()?;
            Some(f.charge * p.moles.0)
        })
        .sum()
}

/// How much of an oxidant is there to be reduced, in moles of it.
///
/// For the hydrogen couple this is the titratable acidity LESS what room
/// air alone puts there — see [`room_air_acidity_mol`]. A metal is offered
/// the acid somebody poured in, not the pH of the room it is standing in.
/// The subtraction is at most a micromole or two, which would dissolve
/// less iron than the bench can see, and without it every open beaker on
/// the bench became an acid beaker the moment it was left to stand.
fn oxidant_available(vessel: &Vessel, c: &Couple) -> f64 {
    if c.oxidised == HYDROGEN_ION {
        let beyond = unspent_acidity(vessel) - room_air_acidity_mol(vessel);
        // And below what the bench admits it can see, there is no acid
        // here at all. `TRACE` is 1e-12 and right for CONTINUING a
        // reaction that is already running; it is far too low a bar for
        // STARTING one, because starting one means saying so out loud.
        // Measured on `th-068`: netting the room off left 19 nmol of
        // residue — a twentieth of a micromole, which would dissolve
        // 9 nmol of iron — and on that the bench told a reader that iron
        // is kinetically blocked in this acid, in the same transcript as
        // it computed 4.48 mmol of rust. `OBSERVABLE_MOLES` is the
        // engine's own answer to "is this worth mentioning", and it is
        // the answer here too.
        if beyond <= crate::OBSERVABLE_MOLES {
            0.0
        } else {
            beyond
        }
    } else {
        moles_in(vessel, c.oxidised, Phase::Aqueous)
    }
}

/// The activity of a dissolved species, and whether it came from the
/// solver's speciation or is molality standing in for it.
fn activity_of(vessel: &Vessel, key: &str) -> Option<(f64, bool)> {
    if let Some(activity) = vessel.resolved_aqueous_activity(&SpeciesId::new(key)) {
        return Some((activity, true));
    }
    if key == HYDROGEN_ION {
        // Without a solve, the unspent acidity is only an amount and this
        // fallback remains explicitly marked unresolved.
        let w = kgw(vessel);
        return (w > 0.0).then(|| (oxidant_available(vessel, &SERIES[2]) / w, false));
    }
    let w = kgw(vessel);
    (w > 0.0).then(|| (moles_in(vessel, key, Phase::Aqueous) / w, false))
}

/// Activity coefficient for scaling a changing amount: γ = a/m where the
/// speciation gives both, else 1.
fn gamma_of(vessel: &Vessel, key: &str) -> f64 {
    let w = kgw(vessel);
    let m = if key == HYDROGEN_ION {
        oxidant_available(vessel, &SERIES[2]) / w
    } else {
        moles_in(vessel, key, Phase::Aqueous) / w
    };
    match activity_of(vessel, key) {
        Some((a, true)) if m > 0.0 && a > 0.0 => a / m,
        _ => 1.0,
    }
}

/// One displacement that happened, for the record and the equation.
#[derive(Debug, Clone, PartialEq)]
pub struct Displacement {
    pub reductant: &'static Couple,
    pub oxidant: &'static Couple,
    /// Moles of electrons transferred.
    pub electrons: f64,
    /// Whether it stopped at a Nernst equilibrium (true) or because a
    /// reagent ran out (false).
    pub equilibrium: bool,
    /// Heat released into the vessel, J (positive = exothermic).
    pub heat_joules: f64,
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn coefficient(n: u64) -> String {
    if n == 1 {
        String::new()
    } else {
        format!("{n} ")
    }
}

impl Displacement {
    /// The balanced equation, as the symbols a learner writes.
    pub fn equation(&self) -> String {
        let (r, o) = (self.reductant, self.oxidant);
        let (nr, no) = (r.electrons as u64, o.electrons as u64);
        let l = nr * no / gcd(nr, no);
        // l electrons in total: l/nr of the reductant, l/no of the oxidant.
        let red_units = l / nr;
        let ox_units = l / no;
        let nu_r = r.oxidised_per_reduced as u64;
        let nu_o = o.oxidised_per_reduced as u64;
        let arrow = if self.equilibrium { "⇌" } else { "→" };
        format!(
            "{}{} + {}{} {arrow} {}{} + {}{}",
            coefficient(red_units),
            r.reduced,
            coefficient(ox_units * nu_o),
            o.oxidised,
            coefficient(red_units * nu_r),
            r.oxidised,
            coefficient(ox_units),
            o.reduced,
        )
    }
}

/// Cell potential between an oxidant couple and a reductant couple after
/// `xi` moles of electrons have moved, V. Positive means the reaction
/// still wants to go.
#[allow(clippy::too_many_arguments)]
fn cell_potential(
    slope: f64,
    ox: &Couple,
    red: &Couple,
    xi: f64,
    w: f64,
    ox_n0: f64,
    ox_gamma: f64,
    red_ion_n0: f64,
    red_gamma: f64,
) -> f64 {
    let ox_left = (ox_n0 - ox.oxidised_per_reduced * xi / ox.electrons).max(0.0);
    let red_ion = (red_ion_n0 + red.oxidised_per_reduced * xi / red.electrons).max(0.0);
    let a_ox = (ox_gamma * ox_left / w).max(f64::MIN_POSITIVE);
    let a_red = (red_gamma * red_ion / w).max(f64::MIN_POSITIVE);
    let e_ox = ox.e0_volts + slope / ox.electrons * ox.oxidised_per_reduced * a_ox.log10();
    let e_red = red.e0_volts + slope / red.electrons * red.oxidised_per_reduced * a_red.log10();
    e_ox - e_red
}

/// How much of the ion of a nobler metal one mole of `red` uses up.
fn ions_per_metal(ox: &Couple, red: &Couple) -> f64 {
    red.electrons * ox.oxidised_per_reduced / ox.electrons
}

/// The ions of nobler metals in this vessel.
/// The metals of the series, and aluminium, which gives its electrons to
/// another metal's ions where its skin is open.
fn displacing_metals() -> impl Iterator<Item = &'static Couple> {
    SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .chain(std::iter::once(&crate::amphoteric::ALUMINIUM))
}

/// The couple of a metal that can displace another: the series, and aluminium.
pub fn displacing_couple(metal: &str) -> Option<&'static Couple> {
    displacing_metals().find(|c| c.reduced == metal)
}

/// Whether `ox` can get at the metal of `red`. Acid is another matter for a
/// metal under a skin: the clock dissolves it at its measured rate.
fn skin_lets_through(vessel: &Vessel, red: &Couple, ox: &Couple) -> bool {
    if !crate::oxide_skin::covers(red.reduced) {
        return true;
    }
    let activity = activity_of(vessel, ox.oxidised).map_or(0.0, |(a, _)| a);
    ox.oxidised != HYDROGEN_ION
        && activity > 0.0
        && crate::oxide_skin::lets_through(
            vessel,
            red.reduced,
            ox.e0_volts + nernst_slope(vessel.temperature) / ox.electrons * activity.log10(),
        )
}

fn nobler_ions<'a>(
    vessel: &'a Vessel,
    red: &'a Couple,
) -> impl Iterator<Item = &'static Couple> + 'a {
    SERIES
        .iter()
        .filter(|ox| ox.reduced_phase == Phase::Solid && ox.e0_volts > red.e0_volts)
        .filter(|ox| oxidant_available(vessel, ox) > crate::OBSERVABLE_MOLES)
        .filter(|ox| skin_lets_through(vessel, red, ox))
}

/// The hydrogen couple, when there is acid that `red` can take but only as fast
/// as it gets to a piece. Not for a metal whose own rate in acid is known.
fn acid_on_its_way(vessel: &Vessel, red: &Couple) -> Option<&'static Couple> {
    let acid = couple_of_ion(HYDROGEN_ION)?;
    (acid.e0_volts > red.e0_volts
        && crate::kinetics::acid_dissolution_row(red.reduced).is_none()
        && oxidant_available(vessel, acid) > 0.0
        && clears_hydrogen_barrier(vessel, acid, red))
    .then_some(acid)
}

/// Whether hydrogen forms on this metal in this acid, judged for metal without
/// its ion around it.
fn clears_hydrogen_barrier(vessel: &Vessel, acid: &Couple, red: &Couple) -> bool {
    let (activity, _) = activity_of(vessel, HYDROGEN_ION).unwrap_or((1.0, false));
    let e_h =
        acid.e0_volts + nernst_slope(vessel.temperature) * activity.max(f64::MIN_POSITIVE).log10();
    e_h - red.e0_volts > hydrogen_overpotential(red.reduced)
}

/// Before the solve of a timed step: how much of each metal ion gets to the
/// larger pieces of a less noble metal (`Vessel::metal_reach`).
pub(crate) fn expose_metals(vessel: &mut Vessel, step: &crate::wait_course::Timed) {
    let mut attacks: Vec<(&'static Couple, Vec<(&'static str, f64)>)> = Vec::new();
    for red in displacing_metals().filter(|c| crate::metal_attack::in_pieces(vessel, c.reduced)) {
        for ox in nobler_ions(vessel, red).chain(acid_on_its_way(vessel, red)) {
            let metal = (red.reduced, ions_per_metal(ox, red));
            match attacks.iter_mut().find(|(o, _)| o.oxidised == ox.oxidised) {
                Some((_, metals)) => metals.push(metal),
                None => attacks.push((ox, vec![metal])),
            }
        }
    }
    if attacks.is_empty() {
        return;
    }
    for (ox, metals) in attacks {
        let available = oxidant_available(vessel, ox);
        crate::metal_attack::expose(vessel, ox.oxidised, available, &metals, step);
    }
    vessel.resolved.invalidate();
}

/// Run every displacement the series allows, strongest reductant against
/// strongest oxidant first, until no pair has a positive cell potential.
///
/// Sequential pairwise equilibria rather than one joint minimisation:
/// exact when the couples involved are well separated (every pair in
/// `SERIES` is ≥ 0.3 V apart, K ≥ 10¹⁰), and stated as the approximation
/// it would be for a closer pair.
pub fn displace(vessel: &mut Vessel) -> (Vec<Event>, Vec<Displacement>) {
    let mut events = Vec::new();
    let mut done: Vec<Displacement> = Vec::new();
    let w = kgw(vessel);
    if w <= 0.0 {
        return (events, done);
    }
    let slope = nernst_slope(vessel.temperature);
    // Activity coefficients are read once, from the speciation the solver
    // produced for the state as it stood. The first transfer makes that
    // speciation stale, and dividing a stale activity by a fresh molality
    // manufactured a γ of 10⁸ for the last trace of silver — which then
    // reacted a second time on paper.
    let gammas: Vec<f64> = SERIES
        .iter()
        .map(|c| gamma_of(vessel, c.oxidised))
        .collect();
    let gamma = |key: &str| {
        SERIES
            .iter()
            .position(|c| c.oxidised == key)
            .map(|i| gammas[i])
            .unwrap_or(1.0)
    };
    // A pair that has reached its Nernst root is settled for this pass;
    // asking it again would only chase the bisection's own residual.
    let mut settled: Vec<(&str, &str)> = Vec::new();
    // Metals whose larger pieces have had all the ions this step brings them.
    // What is left in solution is there for the next metal.
    let mut waiting: Vec<&str> = Vec::new();
    let mut passed: Vec<&str> = Vec::new();

    for _ in 0..SERIES.len() * (SERIES.len() + 1) {
        // The most reactive metal that is actually there.
        let Some(red) = displacing_metals()
            .filter(|c| !passed.contains(&c.reduced))
            .filter(|c| moles_in(vessel, c.reduced, Phase::Solid) > TRACE)
            .min_by(|a, b| a.e0_volts.total_cmp(&b.e0_volts))
        else {
            break;
        };
        // The oxidant present that this metal's electrons reach first: the
        // most noble one, with hydrogen lowered by what it costs to form on
        // this very metal. Zinc in an acid lead or tin solution coats itself
        // with the other metal; it does not spend itself on the acid.
        let reach = |c: &Couple| {
            if c.oxidised == HYDROGEN_ION {
                c.e0_volts - hydrogen_overpotential(red.reduced)
            } else {
                c.e0_volts
            }
        };
        let Some(ox) = SERIES
            .iter()
            .filter(|c| c.e0_volts > red.e0_volts)
            .filter(|c| !settled.contains(&(red.reduced, c.oxidised)))
            .filter(|c| oxidant_available(vessel, c) > TRACE)
            .filter(|c| skin_lets_through(vessel, red, c))
            .max_by(|a, b| reach(a).total_cmp(&reach(b)))
        else {
            if waiting.contains(&red.reduced) || crate::oxide_skin::covers(red.reduced) {
                passed.push(red.reduced);
                continue;
            }
            break;
        };

        let ox_n0 = oxidant_available(vessel, ox);
        let red_n0 = moles_in(vessel, red.reduced, Phase::Solid);
        let red_ion_n0 = moles_in(vessel, red.oxidised, Phase::Aqueous);
        let ox_gamma = gamma(ox.oxidised);
        let red_gamma = gamma(red.oxidised);
        // Electron capacity of each side.
        let xi_max = (ox_n0 * ox.electrons / ox.oxidised_per_reduced).min(red_n0 * red.electrons);
        if xi_max <= TRACE {
            break;
        }
        let f = |xi: f64| {
            cell_potential(
                slope, ox, red, xi, w, ox_n0, ox_gamma, red_ion_n0, red_gamma,
            )
        };
        // Already at equilibrium (or past it) before anything moves.
        if f(0.0) <= 0.0 {
            settled.push((red.reduced, ox.oxidised));
            continue;
        }
        let mut contact_limit = xi_max;
        // Hydrogen has to *form* on the metal, and that costs an
        // overpotential the thermodynamics knows nothing about. The
        // driving force is the Nernst cell potential as the beaker stands
        // — vinegar at pH 3 puts the hydrogen line at −0.18 V, which is
        // why zinc in vinegar is an overnight job — with the metal's own
        // ion at its activity where it is present and at unit activity
        // where it is not, since a metal freshly dropped in has no ion to
        // speak of and −∞ is not a driving force.
        if ox.oxidised == HYDROGEN_ION {
            let eta = hydrogen_overpotential(red.reduced);
            let (a_h, _) = activity_of(vessel, HYDROGEN_ION).unwrap_or((1.0, false));
            let e_h = ox.e0_volts + slope * a_h.max(f64::MIN_POSITIVE).log10();
            let a_red = if red_ion_n0 > crate::OBSERVABLE_MOLES {
                red_gamma * red_ion_n0 / w
            } else {
                1.0
            };
            // A metal the clock dissolves by its measured acid-dissolution
            // row must not be handed back to the at-once route by the trace
            // of its own ion that row has just made (a micromole of Fe2+
            // lowers the Nernst potential enough to "clear" the barrier).
            // For such a metal the barrier is judged at unit ion activity,
            // the conservative fresh-metal reading: only acid strong enough
            // to clear it there takes the metal at once.
            let rate_owned = crate::kinetics::acid_dissolution_row(red.reduced)
                .is_some_and(|row| row.proton_consumption_boundary(vessel).is_none());
            let a_red = if rate_owned { a_red.max(1.0) } else { a_red };
            let e_red = red.e0_volts + slope / red.electrons * a_red.log10();
            let driving = e_h - e_red;
            let name = species::lookup_key(red.reduced)
                .map(|d| d.name)
                .unwrap_or(red.reduced);
            // A metal that has just displaced another metal's ion in this
            // very pass is not "not reacting": the trace of acid the
            // displacement left behind (copper's hydroxy-sulfates release
            // protons as they form) only failing to clear the hydrogen
            // barrier is not worth a sentence that reads as contradicting
            // the plating printed above it.
            let already_reacted = done.iter().any(|d| d.reductant.reduced == red.reduced);
            // Every explicitly sized lot belongs to the measured surface
            // rate, even after grinding below the powder threshold. Only
            // uncharacterised powder can still react immediately in strong acid.
            if rate_owned {
                contact_limit =
                    crate::metal_attack::unsized_moles(vessel, red.reduced, red_n0) * red.electrons;
                if contact_limit <= TRACE {
                    settled.push((red.reduced, ox.oxidised));
                    continue;
                }
            }
            if driving <= eta && already_reacted {
                settled.push((red.reduced, ox.oxidised));
                continue;
            }
            // D4: a metal with a measured acid-dissolution rate row is not
            // vetoed. The overpotential says the Nernst root is not reached
            // at once; the row says how fast the metal goes instead, and
            // the clock dissolves it on `wait`. Only where that row can
            // actually run here — no buffer the uncoupled rate step would
            // treat as a fixed acid reservoir — does it replace the veto;
            // a metal without a row keeps the veto exactly as before.
            if driving <= eta
                && crate::kinetics::acid_dissolution_row(red.reduced)
                    .is_some_and(|row| row.proton_consumption_boundary(vessel).is_none())
            {
                settled.push((red.reduced, ox.oxidised));
                continue;
            }
            if driving <= eta {
                // Electrolysis may already have dissolved this metal from
                // the electrode; do not contradict it with a no-reaction
                // overpotential sentence.
                if crate::electrochem::owns_dissolved_metal(vessel, red.reduced) {
                    settled.push((red.reduced, ox.oxidised));
                    continue;
                }
                // Blocked by rate, not by thermodynamics — a different
                // sentence, because a learner needs to know which. (The
                // codex entry `charging-fights-the-series` once quoted it;
                // zinc now has a measured rate row above, so that entry
                // teaches the slow dissolution instead.)
                // I18N-8: the reason is the phrase and the English is
                // generated from it, so the sentence exists once. The
                // codex entry quotes it verbatim and still finds it
                // unchanged — `render(Locale::EN)` over pre-formatted
                // numbers is the same string the `format!` produced.
                let reason = Phrase::new(
                    "inert.hydrogen-overpotential",
                    "{name} should dissolve in this acid by the series (driving force {driving} V), but hydrogen has to form on {name}, and on that surface it costs an overpotential of about {eta} V. Kinetically blocked on the timescale of a lesson, not thermodynamically inert — the difference between a bench and a battery",
                    vec![
                        ("name".to_string(), Slot::term("species", name)),
                        ("driving".to_string(), Slot::number(format!("{driving:+.2}"))),
                        ("eta".to_string(), Slot::number(format!("{eta:.2}"))),
                    ],
                );
                events.push(Event::Inert {
                    vessel: vessel.id,
                    species: SpeciesId::new(red.reduced),
                    why: reason.render(Locale::EN),
                    computed: true,
                    spent: None,
                    reason: Some(reason),
                });
                settled.push((red.reduced, ox.oxidised));
                continue;
            }
            if driving - eta < MARGINAL_VOLTS {
                // I18N-10. This sentence and the one in `bystanders` below
                // are the two the roadmap named: they stand in the
                // zinc-in-vinegar lesson beside the verdicts I18N-8 taught
                // to speak German, so a German transcript still had one
                // English paragraph in the middle of it.
                let reason = Phrase::new(
                    "not-modeled.fizz-rate-near-barrier",
                    "how fast {name} fizzes: the driving force clears the hydrogen overpotential on {name} by only {margin} V, and a rate that close to its barrier is not something this lab computes — it reacts, slowly",
                    vec![
                        ("name".to_string(), Slot::term("species", name)),
                        (
                            "margin".to_string(),
                            Slot::number(format!("{:.2}", driving - eta)),
                        ),
                    ],
                );
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::RateNotModelled,
                    reason,
                ));
            }
        }
        // Complete if the potential is still positive with the last
        // representable trace of reagent left; otherwise bisect for the
        // Nernst root.
        let xi = if f(xi_max * (1.0 - 1e-9)) > 0.0 {
            xi_max
        } else {
            let (mut lo, mut hi) = (0.0, xi_max);
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if f(mid) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
                if hi - lo < 1e-15 * xi_max {
                    break;
                }
            }
            0.5 * (lo + hi)
        };
        settled.push((red.reduced, ox.oxidised));
        // Metal ions and acid have to diffuse to a strip or a nail; powder has
        // them.
        let xi = xi.min(contact_limit);
        let mut held_back = false;
        let xi = if crate::metal_attack::in_pieces(vessel, red.reduced) {
            let ions_per_electron = ox.oxidised_per_reduced / ox.electrons;
            let powder = crate::metal_attack::powder_moles(vessel, red.reduced) * red.electrons;
            let reach = crate::metal_attack::allowance(vessel, ox.oxidised, red.reduced)
                / ions_per_electron;
            if xi > powder + reach {
                held_back = true;
                waiting.push(red.reduced);
            }
            let xi = xi.min(powder + reach);
            if xi > crate::OBSERVABLE_MOLES {
                crate::metal_attack::spend(
                    vessel,
                    ox.oxidised,
                    red.reduced,
                    (xi - powder).max(0.0) * ions_per_electron,
                );
            }
            xi
        } else {
            xi
        };
        // A computed transfer below the lab's material detection boundary is
        // not a reaction this model owns. In neutral brine, the Nernst root
        // can otherwise consume tens of picomoles of magnesium as though it
        // had displaced free acid, while the kinetic layer correctly says
        // that reaction with water is not modelled. Keep the metal unchanged
        // and let that explicit bystander diagnosis be the result.
        if xi <= crate::OBSERVABLE_MOLES {
            continue;
        }
        // "Equilibrium" is a claim a learner can test — both sides still
        // there in amounts that can be seen. Copper into silver nitrate
        // has a root too, leaving 6e-10 mol of silver in the glass, and
        // writing ⇌ over that teaches a hesitation the beaker does not
        // show. The trace is kept in the books; the arrow says what the
        // eye sees.
        let equilibrium = !held_back && xi_max - xi >= crate::OBSERVABLE_MOLES;

        // ΔH per mole of electrons, from formation enthalpies: products
        // minus reactants, metals and H₂ at zero.
        let dh_per_electron_kj = red.dfh_oxidised_kj * red.oxidised_per_reduced / red.electrons
            - ox.dfh_oxidised_kj * ox.oxidised_per_reduced / ox.electrons;
        let heat_joules = -dh_per_electron_kj * 1000.0 * xi;

        // Enthalpy is balanced across the inventory change, not
        // temperature: the metal leaving takes its heat capacity with it
        // and the metal arriving brings its own.
        let t_ref = Kelvin::STANDARD.0;
        // The sensible heat the vessel holds BEFORE the swap, integrated,
        // so the balance below is an enthalpy balance rather than a pair of
        // rectangles that only agree while Cp is flat.
        let held_before = vessel.energy_between(t_ref, vessel.temperature.0);
        // The inventory before the swap, so the change this solver prices
        // can be booked as paid on the step snapshot (see below).
        let contents_before_swap = vessel.contents.clone();
        let mut gas_evolved_mol = 0.0;

        // Reductant: metal out, its ion in.
        let metal_gone = xi / red.electrons;
        vessel.withdraw(&SpeciesId::new(red.reduced), Moles(metal_gone));
        vessel.deposit(
            SpeciesId::new(red.oxidised),
            Moles(metal_gone * red.oxidised_per_reduced),
            Phase::Aqueous,
        );
        // Oxidant: ion out, metal (or gas) in.
        let reduced_made = xi / ox.electrons;
        if ox.oxidised == HYDROGEN_ION {
            // Dissociated acid has no portion; it is spent through the
            // charge balance, which is recomputed below. A proton sitting
            // on an undissociated acid does have one, and it has to be
            // moved: leaving CH3COOH in place while the metal drinks its
            // proton would make the acid an inexhaustible source, and a
            // beaker of vinegar would dissolve any amount of magnesium.
            //
            // Free protons go first and the acid makes up the difference,
            // which is the order the equilibrium would reach anyway — the
            // next solve re-equilibrates what is left.
            consume_acidity(vessel, reduced_made * ox.oxidised_per_reduced);
            let species = SpeciesId::new(ox.reduced);
            let moles = Moles(reduced_made);
            if vessel.retain_gas(species.clone(), moles) {
                events.push(Event::GasContained {
                    vessel: vessel.id,
                    species,
                    moles,
                });
            } else {
                gas_evolved_mol += moles.0;
                events.push(Event::GasEvolved {
                    vessel: vessel.id,
                    species,
                    moles,
                });
            }
        } else {
            vessel.withdraw(
                &SpeciesId::new(ox.oxidised),
                Moles(reduced_made * ox.oxidised_per_reduced),
            );
            vessel.deposit(
                SpeciesId::new(ox.reduced),
                Moles(reduced_made),
                ox.reduced_phase,
            );
            events.push(Event::Plated {
                vessel: vessel.id,
                species: SpeciesId::new(ox.reduced),
                onto: SpeciesId::new(red.reduced),
                moles: Moles(reduced_made),
            });
        }
        // The acidity the next aqueous solve starts from is what the
        // inventory now says, so the acid a metal consumed is not
        // re-counted as a neutralisation.
        vessel.solute_charge = solute_charge(vessel);

        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && vessel.heat_capacity() > 0.0 {
            // Over a wait the room has had its share by the end.
            let kept = vessel.step_start.as_ref().map_or(1.0, |s| s.heat_kept);
            let t_new = vessel.temperature_after_from(t_ref, held_before + heat_joules * kept);
            vessel.temperature = Kelvin(t_new.max(0.0));
        }
        // This solver has just charged the formation-enthalpy heat of the
        // swap. The aqueous tail later prices the WHOLE step from the step
        // snapshot, so it sees the same metal leave and the same ion/gas
        // arrive. Book that change as already paid, so the tail can tell a
        // change another owner priced from one nobody priced, instead of
        // declaring the step's heat unmodelled (Zn/Mg + HCl, 2026-11-19).
        if let Some(start) = vessel.step_start.as_mut() {
            book_paid_change(start, &contents_before_swap, &vessel.contents);
            if gas_evolved_mol > 0.0 && ox.oxidised == HYDROGEN_ION {
                start.note_heat_paid(&SpeciesId::new(ox.reduced), Phase::Gas, gas_evolved_mol);
            }
        }

        let record = Displacement {
            reductant: red,
            oxidant: ox,
            electrons: xi,
            equilibrium,
            heat_joules,
        };
        events.insert(
            events.len() - 1,
            Event::ReactionOccurred {
                vessel: vessel.id,
                equation: record.equation(),
            },
        );
        events.insert(
            events.len() - 1,
            Event::Consumed {
                vessel: vessel.id,
                species: SpeciesId::new(red.reduced),
                moles: Moles(metal_gone),
                remaining: Some(Moles(moles_in(vessel, red.reduced, Phase::Solid))),
            },
        );
        done.push(record);
    }

    (events, done)
}

/// What the series has to say about metals that did *not* react.
///
/// Copper in dilute acid does nothing, and that is a computed result with
/// a reason, not a gap: it is said as `Inert`. Magnesium in brine also
/// does nothing here, but for a reason this lab does not compute — its
/// slow reaction with water itself — and that is said as `NotYetModeled`.
/// Conflating the two would be the silent-filter fault in a new coat.
///
/// BRD-023 added a third case between them: where the slow clock is
/// actually corroding the metal, the second sentence is false, so this
/// function writes neither.
///
/// And a fourth, which is the one this function used to get backwards. A
/// metal can be doing nothing because the couple it would run has already
/// finished: the iron left over once all the copper has plated out of a
/// copper sulfate solution. That is still an `Inert` — it is a computed
/// result about the iron, not a gap — but the reason is the opposite of
/// silver's, and saying silver's sentence over it ("sits above copper …
/// the electrons would have to flow uphill") contradicted the plating
/// event printed one line above it. The two are told apart by the sign of
/// the potential difference, which is the only thing that ever decided
/// which way a displacement runs.
pub fn bystanders(vessel: &Vessel, just_plated: &[&str]) -> Vec<Event> {
    let mut events = Vec::new();
    if kgw(vessel) <= 0.0 || vessel.solution.is_none() {
        // With no characterised solution the honesty pass already names
        // every solid in contact with liquid.
        return events;
    }
    let acid = acid_beyond_the_room(vessel);
    for c in SERIES.iter().filter(|c| c.reduced_phase == Phase::Solid) {
        if moles_in(vessel, c.reduced, Phase::Solid) <= crate::OBSERVABLE_MOLES {
            continue;
        }
        // A metal that was plated out this very step has just been the
        // whole story; saying it also does nothing would be true and
        // bewildering.
        if just_plated.contains(&c.reduced) {
            continue;
        }
        if crate::electrochem::owns_dissolved_metal(vessel, c.reduced) {
            continue;
        }
        let name = species::lookup_key(c.reduced)
            .map(|d| d.name)
            .unwrap_or(c.reduced);
        // A larger piece with a nobler ion still around it is not idle: it is
        // on its way.
        let on_its_way = nobler_ions(vessel, c)
            .max_by(|a, b| a.e0_volts.total_cmp(&b.e0_volts))
            .filter(|_| crate::metal_attack::in_pieces(vessel, c.reduced));
        if let Some(o) = on_its_way {
            let other = species::lookup_key(o.reduced)
                .map(|d| d.name)
                .unwrap_or(o.reduced);
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::RateNotModelled,
                plating_on_pieces(name, other),
            ));
            continue;
        }
        // Nor is a piece that acid is still getting to, or whose measured rate
        // in acid the clock runs.
        let acid_attacks = acid
            && crate::metal_attack::in_pieces(vessel, c.reduced)
            && couple_of_ion(HYDROGEN_ION).is_some_and(|h| {
                oxidant_available(vessel, h) > 0.0 && clears_hydrogen_barrier(vessel, h, c)
            });
        if acid_attacks {
            events.push(Event::not_modeled(
                vessel.id,
                if crate::kinetics::acid_dissolution_row(c.reduced)
                    .is_some_and(|row| row.can_run(vessel))
                {
                    crate::ops::NotModelledCause::ModelBoundary
                } else {
                    crate::ops::NotModelledCause::RateNotModelled
                },
                acid_on_pieces(name),
            ));
            continue;
        }
        // The most noble ion of *another* metal in the glass that this
        // metal CANNOT take — the negative cell of the series grid.
        //
        // The direction filter is the whole of the sentence's truth and it
        // was missing. `e0_volts` is the couple's standard potential, so
        // `o.e0_volts < c.e0_volts` is "the other metal's ion sits BELOW
        // this metal": the electrons would have to flow uphill and nothing
        // happens. Without it, iron standing in copper sulfate picked
        // copper as its partner and was told it sits above copper — in the
        // same step as the event saying it had just displaced it. The
        // downhill case is a different answer and it is written below.
        let idle_against = SERIES
            .iter()
            .filter(|o| o.reduced_phase == Phase::Solid && o.reduced != c.reduced)
            .filter(|o| o.e0_volts < c.e0_volts)
            .filter(|o| oxidant_available(vessel, o) > crate::OBSERVABLE_MOLES)
            .max_by(|a, b| a.e0_volts.total_cmp(&b.e0_volts));
        // The other half of the grid: a couple that runs DOWNHILL and has
        // already finished. The ion is gone and its metal is sitting in the
        // beaker, which is where it went. Half a gram of iron beside the
        // copper it displaced is not inert in any general sense; what is
        // true is that there is nothing left here for it to displace, and
        // that is the sentence.
        //
        // It is gated on `just_plated` — the metals this very step took OUT
        // of solution — and not merely on "a nobler metal is present and
        // its ion is not". The looser test is true of a galvanised nail
        // sitting in brine: zinc and iron are both there and there is no
        // iron(II) to speak of, and it would have told the zinc that all
        // the iron had plated out, which never happened. The sentence is
        // about a displacement that finished, so the evidence it needs is
        // the displacement.
        let spent_partner = SERIES
            .iter()
            .filter(|o| o.reduced_phase == Phase::Solid && o.reduced != c.reduced)
            .filter(|o| o.e0_volts > c.e0_volts)
            .filter(|o| just_plated.contains(&o.reduced))
            .filter(|o| moles_in(vessel, o.reduced, Phase::Solid) > crate::OBSERVABLE_MOLES)
            .filter(|o| {
                let ion = oxidant_available(vessel, o);
                ion <= crate::OBSERVABLE_MOLES
                    || ion <= SPENT_ION_FRACTION * moles_in(vessel, o.reduced, Phase::Solid)
            })
            .max_by(|a, b| a.e0_volts.total_cmp(&b.e0_volts));
        // Which of the two true sentences is the RESULT, and which is an
        // aside. Both can hold at once: silver in copper sulfate is above
        // copper AND above hydrogen. The metal-versus-metal comparison is
        // the one the beaker was set up to make, so it wins wherever there
        // is another metal's ion to make it against; the acid sentence is
        // for a metal sitting in acid with no such partner, which is the
        // case it was written for.
        //
        // The order used to be the other way round, and K40 is what exposed
        // it. Those copper hydroxy-sulfate phases precipitate from a plain
        // copper sulfate solution and release four protons each — the net
        // ionic is `3 Cu²⁺ + SO₄²⁻ + 4 H₂O → antlerite + 4 H⁺` — which drops
        // the pH past the threshold that makes `acid` true. Adding phases
        // that made the chemistry more accurate silently switched three
        // displacement results onto the less informative of two true
        // sentences. Same shape as an aside outranking the answer.
        if let Some(o) = spent_partner {
            // Checked before the uphill grid, because it is the answer to
            // the question the beaker just asked. The two are mutually
            // exclusive by construction anyway — one wants a partner above
            // this metal, the other one below it — but a beaker can hold
            // both at once (copper plated out of silver nitrate, with iron
            // filings still in it), and then what happened beats what did
            // not.
            let other = species::lookup_key(o.reduced)
                .map(|d| d.name)
                .unwrap_or(o.reduced);
            let ion_left = oxidant_available(vessel, o);
            let mut slots = vec![
                ("name".to_string(), Slot::term("species", name)),
                ("other".to_string(), Slot::term("species", other)),
                (
                    "e_self".to_string(),
                    Slot::number(format!("{:+.3}", c.e0_volts)),
                ),
                (
                    "e_other".to_string(),
                    Slot::number(format!("{:+.3}", o.e0_volts)),
                ),
            ];
            let reason = if ion_left <= crate::OBSERVABLE_MOLES {
                Phrase::new(
                    "inert.couple-spent",
                    "all the {other} has plated out; the remaining {name} has nothing left to displace. The couple still runs downhill (E° {e_self} V for {name} against {e_other} V for {other}) — it has simply run out of {other} ions",
                    slots,
                )
            } else {
                slots.push(("left".to_string(), Slot::number(format!("{ion_left:.3e}"))));
                Phrase::new(
                    "inert.couple-spent-trace",
                    "all but a trace of the {other} has plated out ({left} mol of ion left, which is where the Nernst root put the equilibrium); the remaining {name} has nothing left to displace. The couple still runs downhill (E° {e_self} V for {name} against {e_other} V for {other})",
                    slots,
                )
            };
            events.push(Event::Inert {
                vessel: vessel.id,
                species: SpeciesId::new(c.reduced),
                why: reason.render(Locale::EN),
                computed: true,
                spent: Some(SpeciesId::new(o.oxidised)),
                reason: Some(reason),
            });
        } else if let Some(o) = idle_against {
            // The series grid: which metal displaces which. The negative
            // cells are as much the result as the positive ones.
            let other = species::lookup_key(o.reduced)
                .map(|d| d.name)
                .unwrap_or(o.reduced);
            let reason = Phrase::new(
                "inert.uphill-in-series",
                "{name} sits above {other} in the activity series (E° {e_self} V against {e_other} V), so the electrons would have to flow uphill: the less reactive metal does not displace the more reactive one",
                vec![
                    ("name".to_string(), Slot::term("species", name)),
                    ("other".to_string(), Slot::term("species", other)),
                    (
                        "e_self".to_string(),
                        Slot::number(format!("{:+.3}", c.e0_volts)),
                    ),
                    (
                        "e_other".to_string(),
                        Slot::number(format!("{:+.3}", o.e0_volts)),
                    ),
                ],
            );
            events.push(Event::Inert {
                vessel: vessel.id,
                species: SpeciesId::new(c.reduced),
                why: reason.render(Locale::EN),
                computed: true,
                spent: None,
                reason: Some(reason),
            });
        } else if acid && c.e0_volts > 0.0 {
            // No other metal's ion to compare against, so the acid is the
            // whole question.
            let reason = Phrase::new(
                "inert.above-hydrogen",
                "{name} sits above hydrogen in the activity series (E° {e_self} V against 0.000 V for 2H⁺/H₂), so dilute acid cannot take its electrons. An oxidising acid such as nitric would, by a different couple, and that is not modelled",
                vec![
                    ("name".to_string(), Slot::term("species", name)),
                    (
                        "e_self".to_string(),
                        Slot::number(format!("{:+.3}", c.e0_volts)),
                    ),
                ],
            );
            events.push(Event::Inert {
                vessel: vessel.id,
                species: SpeciesId::new(c.reduced),
                why: reason.render(Locale::EN),
                computed: true,
                spent: None,
                reason: Some(reason),
            });
        } else if !acid
            && c.e0_volts < 0.0
            && !crate::corrosion::kinetics_corrodes(vessel, c.reduced)
            && !crate::amphoteric::owns(vessel, c.reduced)
        {
            // Nothing below it to displace, no acid to dissolve in: the
            // remaining question is water itself.
            //
            // BRD-023: unless the slow clock is actually corroding this
            // metal, in which case the sentence is false. It stays true
            // for magnesium in brine — no kinetic entry names magnesium —
            // and for iron with no oxygen or iron under zinc, where the
            // entry exists and is not running. The predicate is "is it
            // being eaten", not "does some route have an opinion", so a
            // stack without the corrosion solver cannot lose the apology
            // and gain nothing in its place.
            let reason = Phrase::new(
                "not-modeled.stays-as-the-metal",
                "{name} stays as the metal: nothing dissolved here sits below it in the activity series. Its slow reaction with water itself — hydrogen over hours, a passivating hydroxide skin — is a rate this lab does not model",
                vec![("name".to_string(), Slot::term("species", name))],
            );
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::RateNotModelled,
                reason,
            ));
        }
    }
    events
}

/// The phrase key of [`metals_outside_the_series`], which the honesty pass
/// carries across steps so the sentence is said once.
pub const METAL_OUTSIDE_SERIES_KEY: &str = "not-modeled.metal-outside-series";
const ACID_ON_PIECES_KEY: &str = "not-modeled.acid-on-pieces";
const PLATING_ON_PIECES_KEY: &str = "not-modeled.displacement-on-pieces";
const CLOSED_SKIN_KEY: &str = "inert.closed-oxide-skin";
const WHOLE_SKIN_KEY: &str = "inert.whole-oxide-skin";
const WEAK_ION_KEY: &str = "inert.ion-too-weak-for-oxide-skin";

/// Whether [`metals_outside_the_series`] says this sentence, and so decides
/// when it may be said again.
pub(crate) fn owns_sentence(shape: &str) -> bool {
    [
        METAL_OUTSIDE_SERIES_KEY,
        ACID_ON_PIECES_KEY,
        PLATING_ON_PIECES_KEY,
        CLOSED_SKIN_KEY,
        WEAK_ION_KEY,
        WHOLE_SKIN_KEY,
    ]
    .iter()
    .any(|key| shape.starts_with(key))
}

/// Another metal on its way to a larger piece of this one.
fn plating_on_pieces(name: &str, other: &str) -> Phrase {
    Phrase::new(
        "not-modeled.displacement-on-pieces",
        "{other} plates out on {name} only as fast as its ions diffuse to a piece of this size, so it takes waiting or stirring; oxide films and the growing {other} coating are not modelled",
        vec![
            ("name".to_string(), Slot::term("species", name)),
            ("other".to_string(), Slot::term("species", other)),
        ],
    )
}

/// A metal that acid dissolves over time, before any time has passed.
fn acid_on_pieces(name: &str) -> Phrase {
    Phrase::new(
        "not-modeled.acid-on-pieces",
        "{name} in pieces of this size takes time to dissolve in this acid, so it takes waiting or stirring; its oxide film and the warming at its surface are not modelled",
        vec![("name".to_string(), Slot::term("species", name))],
    )
}

/// An elemental metal the activity series does not list, standing in a
/// characterised solution.
///
/// `SERIES` holds six couples. Every other metal — aluminium, tin, nickel,
/// chromium — used to sit in acid or alkali with no event at all: the
/// aqueous engine leaves elemental metals to this module, and this module
/// only spoke about metals it has a couple for. Aluminium foil in sodium
/// hydroxide stayed foil, made no hydrogen and said nothing, which reads
/// as a computed "nothing happens". It is not computed; say so, by name,
/// once while it stands there, and only where no other route is already
/// consuming the metal.
pub fn metals_outside_the_series(vessel: &mut Vessel) -> Vec<Event> {
    let mut events = Vec::new();
    if kgw(vessel) <= 0.0 || vessel.solution.is_none() {
        return events;
    }
    let metals: Vec<SpeciesId> = vessel
        .contents
        .iter()
        .filter(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && is_elemental_metal(&p.species.0)
                && couple_of_metal(&p.species.0).is_none()
                && water_couple_of_metal(&p.species.0).is_none()
        })
        .map(|p| p.species.clone())
        .collect();
    if metals.is_empty() {
        vessel.honesty_said.retain(|shape| !owns_sentence(shape));
    }
    for metal in metals {
        if crate::curated::consumes(vessel, &metal) || crate::amphoteric::owns(vessel, &metal.0) {
            continue;
        }
        let name = species::lookup(&metal)
            .map(|d| d.name)
            .unwrap_or(metal.0.as_str());
        if crate::potential_redox::is_attacking(vessel, &metal.0) {
            continue;
        }
        if let Some(event) = ion_at_the_skin(vessel, &metal, name) {
            let (Event::NotYetModeled {
                reason: Some(reason),
                ..
            }
            | Event::Inert {
                reason: Some(reason),
                ..
            }) = &event
            else {
                continue;
            };
            let shape = reason.shape();
            if !vessel.honesty_said.contains(&shape) {
                vessel.honesty_said.push(shape);
                events.push(event);
            }
            continue;
        }
        // The clock dissolves it at a measured rate: nothing shows until then.
        if crate::kinetics::acid_dissolution_row(&metal.0).is_some_and(|row| row.can_run(vessel)) {
            let reason = acid_on_pieces(name);
            let shape = reason.shape();
            if !vessel.honesty_said.contains(&shape) {
                vessel.honesty_said.push(shape);
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
            }
            continue;
        }
        if crate::kinetics::consumes(vessel, &metal) {
            continue;
        }
        if crate::oxide_skin::covers(&metal.0) && crate::oxide_skin::lasts(vessel) {
            let reason = Phrase::new(
                "inert.whole-oxide-skin",
                "{name} stays as the metal: its oxide skin keeps the water off it, and nothing here opens that skin",
                vec![("name".to_string(), Slot::term("species", name))],
            );
            let shape = reason.shape();
            if !vessel.honesty_said.contains(&shape) {
                vessel.honesty_said.push(shape);
                events.push(Event::Inert {
                    vessel: vessel.id,
                    species: metal.clone(),
                    why: reason.render(Locale::EN),
                    // A known range of pH, not a result of this lab.
                    computed: false,
                    spent: None,
                    reason: Some(reason),
                });
            }
            continue;
        }
        let reason = Phrase::new(
            "not-modeled.metal-outside-series",
            "{name} is a metal this lab's activity series does not list, so whether it dissolves here — in acid, in alkali as aluminium and zinc can, or not at all — is not computed. It is left as the metal, and no hydrogen is made for it",
            vec![("name".to_string(), Slot::term("species", name))],
        );
        let shape = reason.shape();
        if vessel.honesty_said.contains(&shape) {
            continue;
        }
        vessel.honesty_said.push(shape);
        events.push(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::NoSolver,
            reason,
        ));
    }
    events
}

/// What to say of a metal under an oxide skin beside the ion of a nobler metal:
/// that ion is on its way, or the skin keeps it off.
fn ion_at_the_skin(vessel: &Vessel, metal: &SpeciesId, name: &str) -> Option<Event> {
    let red = displacing_couple(&metal.0).filter(|c| crate::oxide_skin::covers(c.reduced))?;
    let other = |ox: &Couple| {
        species::lookup_key(ox.reduced)
            .map(|d| d.name)
            .unwrap_or(ox.reduced)
    };
    let noblest = |a: &&Couple, b: &&Couple| a.e0_volts.total_cmp(&b.e0_volts);
    if let Some(ox) = nobler_ions(vessel, red).max_by(noblest) {
        return Some(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::RateNotModelled,
            plating_on_pieces(name, other(ox)),
        ));
    }
    if crate::kinetics::acid_dissolution_row(&metal.0).is_some_and(|row| row.can_run(vessel)) {
        return None;
    }
    let ox = SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid && c.e0_volts > red.e0_volts)
        .filter(|c| oxidant_available(vessel, c) > crate::OBSERVABLE_MOLES)
        .max_by(noblest)?;
    let slots = vec![
        ("name".to_string(), Slot::term("species", name)),
        ("other".to_string(), Slot::term("species", other(ox))),
    ];
    let reason = if crate::oxide_skin::has_opener(vessel) {
        Phrase::new(
            "inert.ion-too-weak-for-oxide-skin",
            "{name} is the less noble metal, but {other} ions are too weak an oxidant to hold its oxide skin open, so they do not plate out on it",
            slots,
        )
    } else {
        Phrase::new(
            "inert.closed-oxide-skin",
            "{name} is the less noble metal, but its oxide skin keeps the {other} ions off it in this solution; a chloride such as table salt opens the skin for ions of a metal as noble as copper",
            slots,
        )
    };
    Some(Event::Inert {
        vessel: vessel.id,
        species: metal.clone(),
        why: reason.render(Locale::EN),
        computed: true,
        spent: None,
        reason: Some(reason),
    })
}

/// A metal in contact with its own ion is an electrode, and it — not the
/// air above the beaker — sets the potential. Pin pe from the Nernst
/// equation over the computed activity, and say so in the provenance.
///
/// Takes the most reactive metal present whose ion the speciation can
/// see, because after a displacement that is the couple the solution has
/// settled against; the nobler metal's ion is then below anything the
/// solver resolves.
/// A metal standing in a solution of its own ion, and the potential it
/// holds there.
#[derive(Debug, Clone, PartialEq)]
pub struct Electrode {
    pub couple: &'static Couple,
    /// Activity of the ion, as the speciation reported it.
    pub activity: f64,
    /// Electrode potential vs SHE, V, by Nernst at the vessel temperature.
    pub volts: f64,
    /// The sparingly soluble salt of the metal that holds the ion at its
    /// activity, for an electrode of the second kind (silver beside silver
    /// chloride). `None` for a metal in a solution of its ion.
    pub salt: Option<SpeciesId>,
}

impl Electrode {
    /// `Zn | Zn+2` — the half-cell as it is written, or `Ag | AgCl | Ag+`.
    pub fn label(&self) -> String {
        match &self.salt {
            Some(salt) => format!(
                "{} | {} | {}",
                self.couple.reduced, salt.0, self.couple.oxidised
            ),
            None => format!("{} | {}", self.couple.reduced, self.couple.oxidised),
        }
    }
}

/// The electrode a vessel presents, if it presents one: a metal of the
/// series in contact with an observable amount of its own ion, whose
/// activity the speciation can see. None is an answer too — a copper
/// strip in brine is not a half-cell, and neither is a copper sulfate
/// solution with no copper in it.
pub fn electrode(vessel: &Vessel) -> Option<Electrode> {
    let slope = nernst_slope(vessel.temperature);
    let couple = SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .filter(|c| moles_in(vessel, c.reduced, Phase::Solid) > crate::OBSERVABLE_MOLES)
        .filter(|c| moles_in(vessel, c.oxidised, Phase::Aqueous) > crate::OBSERVABLE_MOLES)
        .filter(|c| matches!(activity_of(vessel, c.oxidised), Some((a, true)) if a > 0.0))
        .min_by(|a, b| a.e0_volts.total_cmp(&b.e0_volts))?;
    let (activity, _) = activity_of(vessel, couple.oxidised)?;
    let volts = couple.e0_volts + slope / couple.electrons * activity.log10();
    Some(Electrode {
        couple,
        activity,
        volts,
        salt: None,
    })
}

/// A metal beside its own sparingly soluble salt: silver on silver chloride,
/// lead on lead sulfate.
///
/// The salt holds the free ion at an activity far too low to weigh and still
/// perfectly defined, `Ksp / a(anion)`, which is why these make reference
/// electrodes. It is read, never acted on: [`electrode`] keeps asking for a
/// weighable amount of ion, so nothing plates or dissolves on a trace.
///
/// The salt has to carry an anion of its own. An oxide or hydroxide skin on
/// aluminium or magnesium is the layer that keeps the metal from showing the
/// potential its ion would give it.
fn second_kind_electrode(vessel: &Vessel) -> Option<Electrode> {
    let slope = nernst_slope(vessel.temperature);
    SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .filter(|c| moles_in(vessel, c.reduced, Phase::Solid) > crate::OBSERVABLE_MOLES)
        .filter_map(|couple| {
            let salt = vessel.contents.iter().find(|portion| {
                portion.phase == Phase::Solid
                    && portion.moles.0 > crate::OBSERVABLE_MOLES
                    && portion.species.0 != couple.reduced
                    && species::lookup(&portion.species)
                        .and_then(|data| crate::stoich::parse_formula(data.formula).ok())
                        .is_some_and(|formula| {
                            formula.charge == 0.0
                                && formula.counts.contains_key(couple.reduced)
                                && formula.counts.keys().any(|element| {
                                    element != couple.reduced
                                        && !matches!(element.as_str(), "O" | "H")
                                })
                        })
            })?;
            let activity = vessel
                .resolved_aqueous_activity(&SpeciesId::new(couple.oxidised))
                .filter(|activity| activity.is_finite() && *activity > 0.0)?;
            Some(Electrode {
                couple,
                activity,
                volts: couple.e0_volts + slope / couple.electrons * activity.log10(),
                salt: Some(salt.species.clone()),
            })
        })
        .min_by(|a, b| a.volts.total_cmp(&b.volts))
}

/// The electrode a voltmeter finds in a vessel, of either kind.
pub fn open_circuit_electrode(vessel: &Vessel) -> Option<Electrode> {
    electrode(vessel).or_else(|| second_kind_electrode(vessel))
}

/// What a current does to the SOLUTION when there is no metal half-cell.
///
/// The existing electrolyser models one thing: a metal standing in a
/// solution of its own ion. That is a real cell and it is not the school
/// one. Salt water needs no metal at all — carbon rods, hydrogen at one
/// and chlorine at the other — and the bench refused it with a sentence
/// that was accurate about the model and wrong about the chemistry:
/// "neither a metal of the series nor a dissolved metal ion, so there is
/// nothing to be an electrode".
///
/// Two questions, answered separately because they are separate:
///
/// * HOW MUCH is arithmetic, not chemistry. `n = I·t/F` — the same Faraday
///   constant already here for the activity series.
/// * WHAT is the activity series. Each electrode reduces or oxidises
///   whatever is easiest, and "easiest" is what `e0_volts` already says.
pub struct SolventElectrolysis {
    pub coulombs: f64,
    pub electrons: f64,
    /// What comes out at the cathode, and whether it plates or bubbles.
    pub cathode: SpeciesId,
    pub cathode_moles: f64,
    pub cathode_plates: bool,
    /// The ion consumed to make it, if a metal plated.
    pub cathode_ion: Option<(SpeciesId, f64)>,
    /// What forms at the anode — the halogen of the most easily oxidised
    /// halide there is enough of ([`ANODE_ANIONS`]), oxygen otherwise.
    pub anode: SpeciesId,
    pub anode_moles: f64,
    /// Whether the anode product leaves as a gas (chlorine, oxygen) or
    /// stays dissolved (iodine, bromine).
    pub anode_phase: Phase,
    /// Chloride spent at the anode.
    pub chloride_spent: f64,
    /// The halide spent at the anode and how much, whichever it is.
    pub anion_spent: Option<(SpeciesId, f64)>,
    /// Hydroxide left at the cathode when water was reduced there. This is
    /// the chloralkali process: brine in, hydrogen and chlorine off, and
    /// caustic soda left in the cell.
    pub hydroxide_made: f64,
    /// Net water consumed by the represented half-reactions. For an
    /// undivided sulfate cell this is 0.5 mol H2O per mol electron; for
    /// chloralkali it is one, with hydroxide retained in solution.
    pub water_spent: f64,
    /// Protons left by oxygen evolution when the cathode plates metal instead
    /// of reducing water. In a water-splitting cell cathodic hydroxide cancels
    /// these; in copper sulfate they remain and acidify the electrolyte.
    pub protons_made: f64,
    /// Hydrogen co-evolved at the cathode because the plating ion ran out
    /// before the charge did, and the moles of electrons that went into it.
    ///
    /// A galvanostat does not stop when the beaker runs out of copper. The
    /// current is the boundary condition, so the charge has to go
    /// somewhere, and in an aqueous cell where it goes is water. Booking it
    /// is what keeps the electron ledger closed: without this the anode
    /// releases electrons the cathode never takes, and oxygen appears with
    /// nothing paying for it.
    pub cathode_hydrogen_moles: f64,
    pub electrons_to_hydrogen: f64,
    /// Electrons that reached the product named by `cathode`, over the
    /// electrons the charge delivered.
    ///
    /// This is the **current efficiency of the named cathode product**, and
    /// it is computed rather than assumed — but only for the one loss this
    /// model resolves, an exhausted ion. See [`Electrolysis::current_efficiency`]
    /// for what the number still does not include.
    pub current_efficiency: f64,
}

/// One oxidisable anion an inert anode takes before water:
/// `2 anion → product + 2 e⁻`.
#[derive(Debug, Clone, Copy)]
pub struct AnodeAnion {
    pub anion: &'static str,
    pub product: &'static str,
    /// The `crate::halogen_redox::HALVES` row whose standard potential
    /// orders this anion against the others.
    pub half: &'static str,
    /// Gas (bubbles off) or aqueous (stays in the solution it colours).
    pub product_phase: Phase,
}

/// The anions an inert anode oxidises before water, in no particular
/// order: [`anode_anion`] orders them by the standard potential of their
/// `half`, which is the halogen table's own derived E° (llnl.dat, with an
/// independent cross-check), not a second copy of the number.
///
/// Chlorine leaves as a gas, as it always did here. Iodine and bromine
/// stay in the solution: 1.5 mmol of iodine in 100 mL is far below what
/// a potassium iodide solution holds as triiodide, which is why the
/// electrolysis of KI turns the liquid round the anode brown rather than
/// bubbling.
pub const ANODE_ANIONS: &[AnodeAnion] = &[
    AnodeAnion {
        anion: "I-",
        product: "I2",
        half: "I2/I-",
        product_phase: Phase::Aqueous,
    },
    AnodeAnion {
        anion: "Br-",
        product: "Br2",
        half: "Br2/Br-",
        product_phase: Phase::Aqueous,
    },
    AnodeAnion {
        anion: "Cl-",
        product: "Cl2",
        half: "Cl2/Cl-",
        product_phase: Phase::Gas,
    },
];

/// The standard potential of an anode row's half, V.
pub fn anode_e0(row: &AnodeAnion) -> Option<f64> {
    crate::halogen_redox::HALVES
        .iter()
        .find(|h| h.id == row.half)
        .map(|h| h.e0_v)
}

/// The most easily oxidised anion with enough moles to take every electron
/// of the dose (one per anion), if any.
pub fn anode_anion(vessel: &Vessel, electrons: f64) -> Option<&'static AnodeAnion> {
    ANODE_ANIONS
        .iter()
        .filter(|row| moles_in(vessel, row.anion, Phase::Aqueous) >= electrons)
        .filter_map(|row| anode_e0(row).map(|e0| (row, e0)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(row, _)| row)
}

/// The current does something to the solution even with no metal cell.
///
/// `None` when there is no water to electrolyse or nothing dissolved to
/// carry the requested current in this ideal-current model. Pure water
/// is weakly conducting, not an insulator; predicting its current needs
/// a voltage, cell geometry and electrode-overpotential model.
pub fn electrolyse_solvent(
    vessel: &Vessel,
    amps: f64,
    seconds: f64,
) -> Option<SolventElectrolysis> {
    let water = moles_in(vessel, "water", Phase::Liquid);
    if water <= crate::OBSERVABLE_MOLES {
        return None;
    }
    let carries_current = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > crate::OBSERVABLE_MOLES)
        .any(|p| {
            crate::stoich::parse_formula(
                species::lookup(&p.species).map(|d| d.formula).unwrap_or(""),
            )
            .map(|f| f.charge != 0.0)
            .unwrap_or(false)
        });
    if !carries_current {
        return None;
    }

    let coulombs = amps * seconds;
    let electrons = coulombs / FARADAY;

    // CATHODE. A metal ion plates only if it is easier to reduce than
    // water is. Copper (E° +0.34) plates out of copper sulfate on carbon
    // rods; sodium (E° −2.71) does not plate out of brine, and anyone who
    // has run the experiment has seen hydrogen instead. The series already
    // holds the number that decides it.
    //
    // The line a metal must clear is not E° = 0. It is water's own
    // hydrogen line at this pH (−slope·pH), pushed further down by the
    // hydrogen overpotential on the surface the hydrogen would have to form
    // on — and once plating starts that surface IS the deposited metal.
    // That is why zinc (E° −0.76 V) plates from zinc sulfate on carbon rods
    // in the school demonstration: at pH ≈ 5 the line is ≈ −0.30 V and
    // hydrogen on zinc costs a further ≈ 0.72 V ([`HYDROGEN_OVERPOTENTIAL`]),
    // so the zinc couple sits above it. Sodium (−2.71 V) sits far below any
    // plausible barrier and gives hydrogen. A vessel whose solution has not
    // been characterised is read at neutral pH 7 — dissolved salt in water —
    // and the overpotential table is curated, labelled as such at its source.
    let slope = nernst_slope(vessel.temperature);
    let ph = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite())
        .unwrap_or(7.0);
    let hydrogen_line = -slope * ph;
    let platable = SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .filter(|c| c.e0_volts > hydrogen_line - hydrogen_overpotential(c.reduced))
        .filter(|c| moles_in(vessel, c.oxidised, Phase::Aqueous) > crate::OBSERVABLE_MOLES)
        .max_by(|a, b| a.e0_volts.total_cmp(&b.e0_volts));
    let (cathode, cathode_moles, cathode_plates, cathode_ion, electrons_to_cathode) = match platable
    {
        Some(c) => {
            let want = electrons / c.electrons;
            let have = moles_in(vessel, c.oxidised, Phase::Aqueous) / c.oxidised_per_reduced;
            let moles = want.min(have).max(0.0);
            (
                SpeciesId::new(c.reduced),
                moles,
                true,
                Some((SpeciesId::new(c.oxidised), moles * c.oxidised_per_reduced)),
                moles * c.electrons,
            )
        }
        // 2 H₂O + 2 e⁻ → H₂ + 2 OH⁻. The hydroxide is not a detail: it is
        // why the chloralkali cell makes caustic soda, and why the water
        // around the cathode turns phenolphthalein pink in the school
        // demonstration.
        None => (
            SpeciesId::new(HYDROGEN_GAS),
            electrons / 2.0,
            false,
            None,
            electrons,
        ),
    };

    // The charge the named cathode product did not take. A plating ion that
    // runs out does not stop the current; it hands the rest of it to water,
    // which is the same half-reaction the no-metal branch above already
    // uses. Reusing it rather than inventing a second one is deliberate.
    let electrons_to_hydrogen = (electrons - electrons_to_cathode).max(0.0);
    let cathode_hydrogen_moles = electrons_to_hydrogen / 2.0;
    // The remainder above names only hydrogen co-evolved after metal
    // depletion. When hydrogen IS the named cathode product, all delivered
    // electrons reduce water; a zero remainder does not mean zero water
    // reduction. Keep the public co-evolution fields specific to plating.
    let water_reduction_electrons = if cathode_plates {
        electrons_to_hydrogen
    } else {
        electrons
    };
    let current_efficiency = if electrons > 0.0 {
        (electrons_to_cathode / electrons).clamp(0.0, 1.0)
    } else {
        1.0
    };

    // ANODE. A halide goes before water where there is enough of it to
    // carry the charge — which is why brine gives chlorine and sodium
    // sulfate gives oxygen, the same cell and a different anion — and of
    // the halides the one with the lowest standard potential goes first:
    // iodide (0.54 V) before bromide (1.10 V) before chloride (1.36 V).
    //
    // 2 X⁻ → X₂ + 2 e⁻, one electron per halide; or
    // 2 H₂O → O₂ + 4 H⁺ + 4 e⁻, four per molecule of oxygen.
    let halide = anode_anion(vessel, electrons);
    let (anode, anode_moles, anode_phase, anion_spent) = match halide {
        Some(row) => (
            SpeciesId::new(row.product),
            electrons / 2.0,
            row.product_phase,
            Some((SpeciesId::new(row.anion), electrons)),
        ),
        None => (SpeciesId::new("O2"), electrons / 4.0, Phase::Gas, None),
    };
    let chloride_spent = match &anion_spent {
        Some((ion, n)) if ion.0 == "Cl-" => *n,
        _ => 0.0,
    };

    // Water, acid and alkali, written once for both cathode products
    // rather than once per branch — a cell that plates for part of the
    // charge and evolves hydrogen for the rest is neither of the old cases
    // and the old two-branch form had no answer for it.
    //
    // Anode, oxygen: 2 H₂O → O₂ + 4 H⁺ + 4 e⁻ spends e/2 water and makes e
    // protons. Cathode, hydrogen: 2 H₂O + 2 e⁻ → H₂ + 2 OH⁻ spends
    // `water_reduction_electrons` water and makes that much hydroxide. The cell
    // is undivided, so those protons and that hydroxide neutralise and give
    // the water straight back: net water stays e/2 and the acid left over
    // is what the plating half did not cancel.
    //
    // Anode, chlorine: 2 Cl⁻ → Cl₂ + 2 e⁻ touches neither water nor pH, so
    // the cathode's hydroxide survives. That is the chloralkali cell.
    let (water_spent, protons_made, hydroxide_made) = if anode.0 == "O2" {
        (
            electrons / 2.0,
            (electrons - water_reduction_electrons).max(0.0),
            0.0,
        )
    } else {
        (water_reduction_electrons, 0.0, water_reduction_electrons)
    };

    Some(SolventElectrolysis {
        coulombs,
        electrons,
        cathode,
        cathode_moles,
        cathode_plates,
        cathode_ion,
        anode,
        anode_moles,
        anode_phase,
        chloride_spent,
        anion_spent,
        hydroxide_made,
        water_spent,
        protons_made,
        cathode_hydrogen_moles: if cathode_plates {
            cathode_hydrogen_moles
        } else {
            0.0
        },
        electrons_to_hydrogen: if cathode_plates {
            electrons_to_hydrogen
        } else {
            0.0
        },
        current_efficiency,
    })
}

/// A bounded open-circuit estimate for the familiar zinc/copper lemon cell.
///
/// Copper is only the conducting surface for H+/H2 here; it is not a Cu/Cu2+
/// half-cell. With no measured zinc-ion activity the voltage is not uniquely
/// decidable, so this reports the conventional unit-activity Zn2+ estimate and
/// carries that assumption into the event instead of presenting it as a fully
/// specified Nernst calculation. No current, power, lifetime or fruit internal
/// resistance is claimed.
#[derive(Debug, Clone, PartialEq)]
pub struct AcidMetalCell {
    pub anode_is_first: bool,
    pub volts: f64,
    pub ph: f64,
}

pub fn acid_zinc_copper_cell(a: &Vessel, b: &Vessel) -> Option<AcidMetalCell> {
    // This fallback is for an explicitly acidic fruit/electrolyte cell, not
    // every solution whose numerical pH happens to sit microscopically below
    // neutral after equilibration. Keeping the bound at pH 4 also prevents a
    // copper-in-brine vessel from overriding the ordinary half-cell refusal.
    const MAX_ACID_CELL_PH: f64 = 4.0;
    let zinc_a = moles_in(a, "Zn", Phase::Solid) > crate::OBSERVABLE_MOLES;
    let zinc_b = moles_in(b, "Zn", Phase::Solid) > crate::OBSERVABLE_MOLES;
    let copper_a = moles_in(a, "Cu", Phase::Solid) > crate::OBSERVABLE_MOLES;
    let copper_b = moles_in(b, "Cu", Phase::Solid) > crate::OBSERVABLE_MOLES;
    let anode_is_first = match (zinc_a && copper_b, zinc_b && copper_a) {
        (true, false) => true,
        (false, true) => false,
        _ => return None,
    };
    let (anode, cathode) = if anode_is_first { (a, b) } else { (b, a) };
    if anode.solution.as_ref()?.ph > MAX_ACID_CELL_PH {
        return None;
    }
    let ph = cathode.solution.as_ref()?.ph;
    if !ph.is_finite() || ph > MAX_ACID_CELL_PH {
        return None;
    }
    let hydrogen_volts = -nernst_slope(cathode.temperature) * ph;
    let zinc_standard = SERIES
        .iter()
        .find(|couple| couple.reduced == "Zn")?
        .e0_volts;
    Some(AcidMetalCell {
        anode_is_first,
        volts: hydrogen_volts - zinc_standard,
        ph,
    })
}

/// What a current moves through a vessel, and what it cannot.
pub struct Electrolysis {
    pub species: SpeciesId,
    /// The ion the metal came out of, and how many of it per metal atom,
    /// so the caller can take it out of solution without re-deriving the
    /// couple.
    pub ion: SpeciesId,
    pub ion_per_metal: f64,
    pub coulombs: f64,
    pub electrons: f64,
    /// Moles of substance actually deposited — the demand, or the supply,
    /// whichever ran out first.
    pub moles: f64,
    pub grams: f64,
    pub per_ion: f64,
    /// Moles the charge *asked* for. Larger than `moles` when the solution
    /// ran out of ion before the charge ran out.
    pub demanded: f64,
    /// Electrons that actually reached the metal: `moles × per_ion`.
    pub electrons_to_metal: f64,
    /// Electrons that did not, and the hydrogen they made instead.
    ///
    /// 2 H₂O + 2 e⁻ → H₂ + 2 OH⁻ — the same half-reaction the solvent
    /// electrolyser already uses when there is no plating ion at all. A
    /// galvanostat holds the current, so exhausting the ion does not end
    /// the experiment; it changes what comes off the cathode.
    pub electrons_to_hydrogen: f64,
    pub hydrogen_moles: f64,
    /// Current efficiency for the metal: `electrons_to_metal / electrons`.
    ///
    /// **What this number includes.** One loss, computed exactly: the ion
    /// ran out, so the rest of the charge went to hydrogen.
    ///
    /// **What it does not.** While the ion is still there, this model gives
    /// the cathode's whole current to the metal. Real deposition co-evolves
    /// some hydrogen at every concentration, more of it as the ion is
    /// depleted near the electrode; resolving that needs the exchange
    /// current densities and electrode area that a galvanostatic bench with
    /// no geometry does not have. So a reported efficiency of 1 is an upper
    /// bound, not a measurement, and the error has a known sign: a real
    /// electrode weighs this much or less, never more. The bench says so.
    pub current_efficiency: f64,
}

/// Faraday's law over a vessel's own electrode.
///
/// n = Q / (z·F), and every term is read rather than assumed: Q from the
/// current and the clock, z from the couple the vessel actually holds, and
/// the ion's supply from the speciation. The law is one division; the
/// chemistry is in knowing which z, and that is what the bench supplies.
///
/// Returns `None` when the vessel is not a half-cell — `why_no_electrode`
/// says so in words.
pub fn electrolyse(vessel: &Vessel, amps: f64, seconds: f64) -> Option<Electrolysis> {
    let e = electrode(vessel)?;
    let coulombs = amps * seconds;
    let electrons = coulombs / FARADAY;
    let demanded = electrons / e.couple.electrons;
    // A current cannot deposit an ion that is not there — but it does not
    // stop either, because the current is the boundary condition and not an
    // outcome. So the metal stops at the supply and the remaining charge
    // reduces water, which is both the real chemistry and the one thing
    // that keeps the electron ledger closed: the anode is passing the whole
    // current whatever the cathode is doing with it.
    let available =
        moles_in(vessel, e.couple.oxidised, Phase::Aqueous) / e.couple.oxidised_per_reduced;
    let moles = demanded.min(available).max(0.0);
    let grams = species::lookup_key(e.couple.reduced)
        .map(|d| moles * d.molar_mass)
        .unwrap_or(0.0);
    let electrons_to_metal = moles * e.couple.electrons;
    let electrons_to_hydrogen = (electrons - electrons_to_metal).max(0.0);
    Some(Electrolysis {
        species: SpeciesId::new(e.couple.reduced),
        ion: SpeciesId::new(e.couple.oxidised),
        ion_per_metal: e.couple.oxidised_per_reduced,
        coulombs,
        electrons,
        moles,
        grams,
        per_ion: e.couple.electrons,
        demanded,
        electrons_to_metal,
        electrons_to_hydrogen,
        hydrogen_moles: electrons_to_hydrogen / 2.0,
        current_efficiency: if electrons > 0.0 {
            (electrons_to_metal / electrons).clamp(0.0, 1.0)
        } else {
            1.0
        },
    })
}

/// Why a vessel is not a half-cell, for the reader who wired it up.
pub fn why_no_electrode(vessel: &Vessel) -> String {
    let metals: Vec<&str> = SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .filter(|c| moles_in(vessel, c.reduced, Phase::Solid) > crate::OBSERVABLE_MOLES)
        .map(|c| c.reduced)
        .collect();
    let ions: Vec<&str> = SERIES
        .iter()
        .filter(|c| c.reduced_phase == Phase::Solid)
        .filter(|c| moles_in(vessel, c.oxidised, Phase::Aqueous) > crate::OBSERVABLE_MOLES)
        .map(|c| c.oxidised)
        .collect();
    match (metals.is_empty(), ions.is_empty()) {
        (true, true) => format!(
            "{} holds neither a metal of the series nor a dissolved metal ion, so there is nothing to be an electrode",
            vessel.id
        ),
        (true, false) => format!(
            "{} has {} in solution but no metal standing in it — an ion alone is not a half-cell; it needs its own metal as the electrode",
            vessel.id,
            ions.join(", ")
        ),
        (false, true) => format!(
            "{} has {} but none of its ion in solution: a metal in water that does not contain its own ion has no defined potential here",
            vessel.id,
            metals.join(", ")
        ),
        (false, false) => format!(
            "{} has {} and {} but no metal is standing in a solution of its *own* ion, so no half-cell is defined — or the solution has not been characterised yet",
            vessel.id,
            metals.join(", "),
            ions.join(", ")
        ),
    }
}

/// An open-circuit galvanic cell between two half-cells.
///
/// No current flows, so nothing in either beaker changes: this is the
/// voltmeter reading the moment the wires touch, which is what the
/// activity series predicts and what a school cell is built to measure.
/// The salt bridge is assumed ideal — no liquid-junction potential — and
/// that is stated rather than corrected for.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub anode: Electrode,
    pub cathode: Electrode,
    /// E(cathode) − E(anode), V; positive by construction.
    pub volts: f64,
    /// The standard cell potential the series alone predicts, E°c − E°a.
    pub standard_volts: f64,
    /// Whether the first vessel handed to [`cell`] is the anode.
    pub anode_is_first: bool,
}

impl Cell {
    /// The reaction that would run if the circuit were closed.
    pub fn equation(&self) -> String {
        Displacement {
            reductant: self.anode.couple,
            oxidant: self.cathode.couple,
            electrons: 0.0,
            equilibrium: false,
            heat_joules: 0.0,
        }
        .equation()
    }

    /// Cell notation, anode on the left as it is written.
    pub fn notation(&self) -> String {
        format!(
            "{} ‖ {}",
            self.anode.label(),
            self.cathode
                .label()
                .split(" | ")
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" | ")
        )
    }
}

/// Wire two vessels as a cell. The more negative electrode is the anode —
/// that is not a choice, it is what the potentials say.
pub fn cell(a: &Vessel, b: &Vessel) -> Result<Cell, String> {
    let ea = open_circuit_electrode(a).ok_or_else(|| why_no_electrode(a))?;
    let eb = open_circuit_electrode(b).ok_or_else(|| why_no_electrode(b))?;
    if ea.couple.reduced == eb.couple.reduced {
        // A concentration cell. Real, small, and not nothing: two copper
        // electrodes in copper sulfate of different strengths give a few
        // tens of millivolts. It is the same arithmetic.
        if (ea.volts - eb.volts).abs() < 1e-12 {
            return Err(format!(
                "both vessels present the same {} electrode at the same activity: a cell of two identical half-cells reads 0 V",
                ea.label()
            ));
        }
    }
    let anode_is_first = ea.volts <= eb.volts;
    let (anode, cathode) = if anode_is_first { (ea, eb) } else { (eb, ea) };
    let volts = cathode.volts - anode.volts;
    let standard_volts = cathode.couple.e0_volts - anode.couple.e0_volts;
    Ok(Cell {
        anode,
        cathode,
        volts,
        standard_volts,
        anode_is_first,
    })
}

pub fn pin_electrode(vessel: &mut Vessel) -> Option<(&'static Couple, f64)> {
    let slope = nernst_slope(vessel.temperature);
    // Both members at observable amounts, or there is no electrode. Zinc
    // into an exactly equivalent amount of copper sulfate leaves 2e-10 mol
    // of copper(II) one way round and none the other, and pinning on that
    // trace made the reported potential depend on addition order —
    // +0.02 V against the open-air +0.77 V. At equivalence there is no
    // couple left to set a potential, which is the same chemistry the
    // titration endpoint is built on, and the same rule: withhold rather
    // than publish a bracket edge.
    let Electrode {
        couple,
        activity,
        volts: e,
        salt: _,
    } = electrode(vessel)?;
    let pe = e / slope;
    let info = vessel.solution.as_mut()?;
    // Water's own hydrogen line at this pH (P(H₂) = 1 atm). A metal whose
    // equilibrium potential lies below it is not at equilibrium with the
    // water it stands in — it corrodes — and what a voltmeter reads then is
    // a mixed potential set by rates, which is why zinc works as a
    // Daniell-cell electrode (hydrogen is slow on zinc) and magnesium
    // fizzes. The Nernst value is still the number the series is built
    // on, so it is reported, with that said beside it.
    let hydrogen_line = -slope * info.ph;
    let caveat = (e < hydrogen_line).then(|| {
        Phrase::new(
            "routing.below-the-hydrogen-line",
            "This lies below water's own hydrogen line ({line} V at pH {ph}): {name} is not at equilibrium with the water it stands in, and a real voltmeter would read a mixed potential set by rates this lab does not model",
            vec![
                (
                    "line".to_string(),
                    Slot::number(format!("{hydrogen_line:+.3}")),
                ),
                ("ph".to_string(), Slot::number(format!("{:.2}", info.ph))),
                // The couple's own side of the half-reaction, as the
                // series writes it: `Cu`, not "copper". Notation.
                ("name".to_string(), Slot::text(couple.reduced)),
            ],
        )
    });
    info.pe = Some(pe);
    if let Some(prov) = info.provenance.as_mut() {
        // The electrode pass NESTS the routing the aqueous solver wrote
        // rather than pushing a string onto it. Two solvers each adding a
        // sentence to one field is how the line became a paragraph, and a
        // paragraph welded together with `format!` is untranslatable
        // however many of its pieces were once separate.
        let said = Phrase::new(
            "routing.electrode-potential",
            "{routing}. The potential reported is the {reduced}/{oxidised} electrode's, by Nernst over the computed activity ({activity}; E° {e0} V, CRC) — a metal in contact with its ion sets the potential, not the air above the beaker. The speciation itself was solved at the open-air pe.",
            vec![
                ("routing".to_string(), prov.routing_slot()),
                ("reduced".to_string(), Slot::text(couple.reduced)),
                ("oxidised".to_string(), Slot::text(couple.oxidised)),
                (
                    "activity".to_string(),
                    Slot::number(format!("{activity:.3e}")),
                ),
                (
                    "e0".to_string(),
                    Slot::number(format!("{:+.4}", couple.e0_volts)),
                ),
            ],
        );
        prov.say_routing(match caveat {
            None => said,
            Some(caveat) => crate::phrase::sentence_pair(said, caveat),
        });
    }
    Some((couple, e))
}

/// The aqueous solver with the metallic state on top: solve, let the
/// series move electrons over the activities that solve produced, then
/// solve again so the products are speciated, and pin the potential to
/// whatever electrode is left standing in the beaker.
pub struct DisplacementEquilibrator {
    inner: Box<dyn Equilibrator>,
}

impl DisplacementEquilibrator {
    pub fn wrapping(inner: Box<dyn Equilibrator>) -> Self {
        DisplacementEquilibrator { inner }
    }

    /// A metal of the series, or one whose skin lets a nobler ion at it.
    pub fn has_series_metal(vessel: &Vessel) -> bool {
        vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > TRACE
                && displacing_couple(&p.species.0).is_some_and(|c| {
                    !crate::oxide_skin::covers(c.reduced) || nobler_ions(vessel, c).next().is_some()
                })
        })
    }
}

impl DisplacementEquilibrator {
    /// A metal that dissolves in alkali (see [`crate::amphoteric`]).
    pub fn has_amphoteric_metal(vessel: &Vessel) -> bool {
        vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > TRACE
                && crate::amphoteric::of_metal(&p.species.0).is_some()
        })
    }
}

impl Equilibrator for DisplacementEquilibrator {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn crate::aqueous_continuation::TrustedAqueousReadback> {
        self.inner.trusted_aqueous_readback()
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        self.inner.applies(vessel)
    }

    fn chemistry_applies(&self, vessel: &Vessel) -> bool {
        applies_over(&*self.inner, vessel)
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        over(&mut *self.inner, vessel)
    }
}

/// Whether [`over`] has something to do: the solver has, or a metal in water.
pub fn applies_over(inner: &dyn Equilibrator, vessel: &Vessel) -> bool {
    inner.chemistry_applies(vessel)
        || ((DisplacementEquilibrator::has_series_metal(vessel)
            || DisplacementEquilibrator::has_amphoteric_metal(vessel))
            && kgw(vessel) > 0.0)
}

/// Run an aqueous solver with the metallic state on top. This is the
/// wrapper's whole behaviour as a free function, so a host that holds its
/// aqueous solver by value (the browser does, to feed it shipped results)
/// can apply the same pass without boxing it.
pub fn over(inner: &mut dyn Equilibrator, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
    if crate::acid_endpoint::may_apply(vessel) {
        // The first aqueous answer can itself change temperature/material.
        // If the endpoint's strict readback fails, no effects without their
        // events may leak through hosts that lack a SolverStack checkpoint.
        let mut candidate = vessel.clone();
        let events = over_inner(inner, &mut candidate)?;
        *vessel = candidate;
        Ok(events)
    } else {
        over_inner(inner, vessel)
    }
}

/// A metal takes the noblest ion there is, and one whose salt lies undissolved
/// under its own saturated solution is there: the salt dissolves as fast as its
/// ion plates out. What the metal leaves of it crystallises again when the
/// solution is next settled.
fn salts_of_nobler_metals_go_first(vessel: &mut Vessel) -> Vec<Event> {
    let e0 = |key: &str| couple_of_ion(key).map(|couple| couple.e0_volts);
    let Some(metal) = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.moles.0 > TRACE)
        .filter_map(|p| couple_of_metal(&p.species.0).map(|couple| couple.e0_volts))
        .min_by(f64::total_cmp)
    else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for row in crate::solubility::rows() {
        let nobler = row
            .ions
            .iter()
            .any(|(ion, _)| e0(ion).is_some_and(|e0| e0 > metal));
        let moles = moles_in(vessel, &row.dissolves, Phase::Solid);
        if !nobler || moles <= TRACE || crate::solubility::crystal_water(&row.dissolves) > 0.0 {
            continue;
        }
        let salt = SpeciesId::new(&row.dissolves);
        vessel.withdraw_phase(&salt, Moles(moles), Phase::Solid);
        for (ion, count) in &row.ions {
            vessel.deposit(SpeciesId::new(ion), Moles(moles * count), Phase::Aqueous);
        }
        events.push(Event::Dissolved {
            vessel: vessel.id,
            species: salt,
            moles: Moles(moles),
        });
    }
    events
}

fn over_inner(inner: &mut dyn Equilibrator, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
    let t_start = vessel.temperature;
    let endpoint_possible = crate::acid_endpoint::may_apply(vessel);
    let (mut events, answer) = if endpoint_possible
        && crate::acid_endpoint::supported_input(vessel)
        && inner.trusted_aqueous_readback().is_some()
    {
        crate::aqueous_continuation::characterize_optional_via(inner, vessel)?
    } else {
        (inner.equilibrate(vessel)?, None)
    };
    if endpoint_possible {
        let continued = match answer {
            Some(ref answer) => crate::acid_endpoint::run(vessel, answer, inner)?,
            None => None,
        };
        if let Some(more) = continued {
            // Readings from the initial answer no longer describe the final
            // material. Preserve bookkeeping and named model limitations.
            events.retain(|e| !matches!(e, Event::SolutionCharacterized { vessel: id, .. } if *id == vessel.id));
            events.extend(more);
        } else {
            events.push(crate::acid_endpoint::outside_domain(vessel));
        }
    }
    // Aluminium and zinc in alkali: their own route, ahead of the series
    // and of the "not listed" honesty note, which must not speak for a
    // metal this pass has just dissolved.
    let amphoteric = crate::amphoteric::dissolve(vessel);
    let dissolved_in_alkali = amphoteric
        .iter()
        .any(|e| matches!(e, Event::ReactionOccurred { .. }));
    events.extend(metals_outside_the_series(vessel));
    let (water_events, with_water) = react_with_water(vessel);
    if !DisplacementEquilibrator::has_series_metal(vessel)
        && !dissolved_in_alkali
        && with_water.is_empty()
    {
        events.extend(amphoteric);
        return Ok(events);
    }
    let before_salts = vessel.clone();
    let salts = salts_of_nobler_metals_go_first(vessel);
    let (more, reacted) = displace(vessel);
    if reacted.is_empty() && !salts.is_empty() {
        *vessel = before_salts;
    } else {
        events.extend(salts);
    }
    let any_reacted = !reacted.is_empty() || dissolved_in_alkali || !with_water.is_empty();
    if any_reacted {
        // The first solve described a state the step has now moved past:
        // its "this solution is supersaturated against …" notes are about
        // copper that is no longer in solution. What it *did* — salts
        // dissolved, heat moved — stays in the ledger.
        let id = vessel.id;
        events.retain(|e| !matches!(e, Event::NotYetModeled { vessel, .. } if *vessel == id));
    }
    events.extend(amphoteric);
    events.extend(water_events);
    events.extend(more);
    if any_reacted {
        // The gas the metals drove off has left, which the heat balance of
        // this solve has to know. The caller books it for good, from the
        // events, once the whole pass is through.
        let left: Vec<(SpeciesId, f64)> = events
            .iter()
            .filter_map(|event| match event {
                Event::GasEvolved { species, moles, .. } => Some((species.clone(), moles.0)),
                Event::GasAbsorbed { species, moles, .. } => Some((species.clone(), -moles.0)),
                _ => None,
            })
            .collect();
        let note = |vessel: &mut Vessel, sign: f64| {
            if let Some(start) = vessel.step_start.as_mut() {
                for (species, moles) in &left {
                    start.note_gas_out(species, sign * moles);
                }
                start.gas_out.retain(|(_, moles)| moles.0.abs() > 1e-15);
            }
        };
        note(vessel, 1.0);
        let solved = inner.equilibrate(vessel);
        note(vessel, -1.0);
        events.extend(solved?);
    }
    let plated: Vec<&str> = reacted.iter().map(|d| d.oxidant.reduced).collect();
    events.extend(bystanders(vessel, &plated));
    pin_electrode(vessel);

    // One step, one temperature story and one pH story. Two solves in a
    // row each announce theirs; collapse them to the vessel's actual path
    // from where the step began to where it ended.
    if any_reacted {
        let id = vessel.id;
        let last_solution = events.iter().rposition(
            |e| matches!(e, Event::SolutionCharacterized { vessel, .. } if *vessel == id),
        );
        let mut i = 0;
        events.retain(|e| {
            let keep = match e {
                Event::TemperatureChanged { vessel, .. } if *vessel == id => false,
                Event::SolutionCharacterized { vessel, .. } if *vessel == id => {
                    Some(i) == last_solution
                }
                _ => true,
            };
            i += 1;
            keep
        });
        let t_end = vessel.temperature;
        if (t_end.0 - t_start.0).abs() > 0.01 {
            events.push(Event::TemperatureChanged {
                vessel: id,
                from: t_start,
                to: t_end,
            });
        }
    }
    Ok(events)
}

/// Book, on the step snapshot, the signed inventory change `after - before`
/// whose heat this solver has already charged.
pub(crate) fn book_paid_change(
    start: &mut crate::vessel::StepStart,
    before: &[crate::vessel::Portion],
    after: &[crate::vessel::Portion],
) {
    let mut delta: Vec<(SpeciesId, Phase, f64)> = Vec::new();
    let mut add = |species: &SpeciesId, phase: Phase, moles: f64| match delta
        .iter_mut()
        .find(|(s, p, _)| s == species && *p == phase)
    {
        Some((_, _, total)) => *total += moles,
        None => delta.push((species.clone(), phase, moles)),
    };
    for portion in after {
        add(&portion.species, portion.phase, portion.moles.0);
    }
    for portion in before {
        add(&portion.species, portion.phase, -portion.moles.0);
    }
    for (species, phase, moles) in delta {
        if moles != 0.0 && moles.is_finite() {
            start.note_heat_paid(&species, phase, moles);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_series_is_ordered_most_noble_first() {
        for pair in SERIES.windows(2) {
            assert!(
                pair[0].e0_volts > pair[1].e0_volts,
                "{} must sit above {}",
                pair[0].reduced,
                pair[1].reduced
            );
        }
    }

    #[test]
    fn every_couple_names_a_registry_species_or_the_acid() {
        for c in SERIES {
            assert!(
                c.oxidised == HYDROGEN_ION || species::lookup_key(c.oxidised).is_some(),
                "{} is not in the registry",
                c.oxidised
            );
            assert!(
                species::lookup_key(c.reduced).is_some(),
                "{} is not in the registry",
                c.reduced
            );
        }
    }

    #[test]
    fn equations_balance_electrons() {
        let d = Displacement {
            reductant: couple_of_metal("Mg").unwrap(),
            oxidant: couple_of_ion("Ag+").unwrap(),
            electrons: 1.0,
            equilibrium: false,
            heat_joules: 0.0,
        };
        assert_eq!(d.equation(), "Mg + 2 Ag+ → Mg+2 + 2 Ag");
        let d = Displacement {
            reductant: couple_of_metal("Zn").unwrap(),
            oxidant: couple_of_ion(HYDROGEN_ION).unwrap(),
            electrons: 1.0,
            equilibrium: false,
            heat_joules: 0.0,
        };
        assert_eq!(d.equation(), "Zn + 2 H+ → Zn+2 + H2");
    }

    #[test]
    fn inert_electrode_electrolysis_plates_zinc_but_not_sodium() {
        use crate::vessel::VesselId;
        // Zinc sulfate on carbon rods: zinc sits above water's hydrogen
        // line once the overpotential of hydrogen on zinc is counted.
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        v.deposit(SpeciesId::new("Zn+2"), Moles(0.01), Phase::Aqueous);
        v.deposit(SpeciesId::new("SO4-2"), Moles(0.01), Phase::Aqueous);
        let e = electrolyse_solvent(&v, 0.5, 600.0).expect("conducts");
        assert!(e.cathode_plates, "zinc must plate");
        assert_eq!(e.cathode.0, "Zn");
        assert!(e.cathode_moles > 0.0);
        assert_eq!(e.anode.0, "O2");

        // Sodium sulfate: sodium is far below the line, hydrogen comes off.
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        v.deposit(SpeciesId::new("Na+"), Moles(0.02), Phase::Aqueous);
        v.deposit(SpeciesId::new("SO4-2"), Moles(0.01), Phase::Aqueous);
        let e = electrolyse_solvent(&v, 0.5, 600.0).expect("conducts");
        assert!(!e.cathode_plates);
        assert_eq!(e.cathode.0, HYDROGEN_GAS);
    }

    #[test]
    fn spending_dissolved_so2_spends_its_water_and_keeps_atoms() {
        use crate::vessel::VesselId;
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        v.deposit(SpeciesId::new("SO2"), Moles(0.01), Phase::Aqueous);
        assert!((bound_protons(&v) - 0.01).abs() < 1e-15);
        consume_acidity(&mut v, 0.004);
        let n = |k: &str| v.moles_of(&SpeciesId::new(k)).0;
        assert!((n("SO2") - 0.006).abs() < 1e-15);
        assert!((n("HSO3-") - 0.004).abs() < 1e-15);
        assert!((n("water") - 4.996).abs() < 1e-12);
        // S and O unchanged; H down by exactly the 0.004 mol spent.
        let s = n("SO2") + n("HSO3-");
        let o = 2.0 * n("SO2") + 3.0 * n("HSO3-") + n("water");
        let h = n("HSO3-") + 2.0 * n("water");
        assert!((s - 0.01).abs() < 1e-15);
        assert!((o - (0.02 + 5.0)).abs() < 1e-12);
        assert!((h - (10.0 - 0.004)).abs() < 1e-12);
    }

    #[test]
    fn a_metal_is_a_metal_and_charcoal_is_not() {
        assert!(is_elemental_metal("Mg"));
        assert!(!is_elemental_metal("C"));
        assert!(!is_elemental_metal("S"));
        assert!(!is_elemental_metal("MgO"));
        assert!(!is_elemental_metal("Mg+2"));
    }
}
