//! Electrodes, open-circuit galvanic cells, acid-metal cells, and electrolysis planning.

use super::{
    activity_of, hydrogen_overpotential, moles_in, nernst_slope, Couple, Displacement, FARADAY,
    HYDROGEN_GAS, SERIES,
};
use crate::species::{self, Phase, SpeciesId};
use crate::vessel::Vessel;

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
