//! CAP-25: the senses of the bench. The GUI's effects layer renders
//! only what the engine emits — so if the engine has no nose and no
//! notion of a flask's limits, smell and explosions cannot be drawn
//! honestly. This module gives it both, curated and bounded.
//!
//! Smell is taught technique: waft, never huff. The verb reports what
//! a careful waft would notice — headspace gases and volatile liquids
//! with curated odour rows — and flags the ones a real bench would
//! never let near a nose.

use crate::species::{Phase, SpeciesId};
use crate::vessel::Vessel;

/// A curated odour: what a waft notices, and whether a real bench
/// would forbid the waft at all. Descriptions are the classic
/// qualitative-analysis vocabulary (editorial curation, the same
/// register the appearance table uses).
pub struct Odor {
    pub species: &'static str,
    pub description: &'static str,
    /// True when the vapour itself is a hazard: the smell line comes
    /// with a warning, because on a real bench you must not learn this
    /// one nose-first.
    pub hazardous: bool,
    /// KID-10b: the concentration in solution, mol/L, at or above which a
    /// careful waft finds it. Gas in the headspace is not gated by this —
    /// a gas that is there has already reached the nose.
    ///
    /// These are curated teaching thresholds and they differ by more than
    /// two orders of magnitude between rows, which is itself a fact worth
    /// carrying: ammonia is smelled far below the concentration at which
    /// vinegar is. They are not measured odour-detection thresholds, and
    /// no claim is made about any individual nose.
    pub detect_molar: f64,
}

pub const ODORS: &[Odor] = &[
    Odor {
        species: "NH3",
        description: "sharp, pungent ammonia",
        hazardous: true,
        // household ammonia is about 1 mol/L and unmistakable; the trace of free base above a pH 5 ammonium chloride solution is not.
        detect_molar: 1e-5,
    },
    Odor {
        species: "Cl2",
        description: "choking, bleach-like",
        hazardous: true,
        // chlorine is pungent far below its harmful concentration, which is the only reason a person survives meeting it.
        detect_molar: 1e-4,
    },
    Odor {
        species: "SO2",
        description: "sharp, like a struck match",
        hazardous: true,
        // sharp at very low concentration.
        detect_molar: 1e-4,
    },
    Odor {
        species: "hydrogen_sulfide",
        description: "rotten eggs",
        hazardous: true,
        // Recognised from 4.7 ppb in air (Iowa State University Extension PM 1963a, as
        // quoted by Wikipedia), which stands over 5e-10 mol/L; the air over a
        // beaker thins that out, so the floor is higher.
        detect_molar: 1e-6,
    },
    Odor {
        species: "NO2",
        description: "acrid, brown-fume sharpness",
        hazardous: true,
        // acrid at very low concentration.
        detect_molar: 1e-4,
    },
    Odor {
        species: "NaOCl",
        description: "swimming-pool chlorine",
        hazardous: false,
        // a bleach bottle is around 0.7 mol/L; a rinsed sink is not.
        detect_molar: 1e-3,
    },
    // The same smell, on the two species a SOLVED bleach solution holds.
    // Without these rows the bench stopped smelling of bleach the moment
    // it computed a pH for it: the aqueous readback books the vessel's
    // hypochlorite as `ClO-` and `HClO`, and the bottle key above is then
    // no longer in the beaker to match on.
    //
    // The threshold is the bottle's, on both, and that is a deliberate
    // simplification with a known direction. What a nose actually picks up
    // over bleach is the undissociated acid and the traces of chlorine
    // above it, not the anion — so putting the real threshold on `HClO`
    // alone would be the better chemistry and would also make a pH 12
    // bleach bottle odourless, which is not what a bleach bottle is like.
    // Modelling that properly wants a Henry's-law partition this bench
    // does not have; until it does, both members smell of bleach.
    Odor {
        species: "ClO-",
        description: "swimming-pool chlorine",
        hazardous: false,
        detect_molar: 1e-3,
    },
    Odor {
        species: "HClO",
        description: "swimming-pool chlorine",
        hazardous: false,
        detect_molar: 1e-3,
    },
    Odor {
        species: "CH3COOH",
        description: "vinegar",
        hazardous: false,
        // household vinegar carries 0.88 mol/L of undissociated acid and reeks; a pH 8.75 sodium acetate solution carries 7.65e-6 and does not. Four orders of headroom on each side of this floor.
        detect_molar: 1e-4,
    },
    Odor {
        species: "ethanol",
        description: "spirituous, wine-like",
        hazardous: false,
        // a glass of wine is about 2 mol/L; a millimolar solution smells of nothing.
        detect_molar: 1e-2,
    },
    Odor {
        species: "methanol",
        description: "faintly spirituous",
        hazardous: true,
        // faint even neat, so the floor is no lower than ethanol's.
        detect_molar: 1e-2,
    },
    Odor {
        species: "propanone",
        description: "sharp, sweetish solvent",
        hazardous: false,
        // nail-varnish remover is nearly neat and carries across a room.
        detect_molar: 1e-3,
    },
    Odor {
        species: "ethyl_acetate",
        description: "sweet, pear-drop",
        hazardous: false,
        // esters are the reason this floor is not uniform: fruit smells of them at concentrations where a solvent would not register.
        detect_molar: 1e-4,
    },
    Odor {
        species: "isopropyl_acetate",
        description: "fruity",
        hazardous: false,
        // the esters share ethyl acetate's floor.
        detect_molar: 1e-4,
    },
    Odor {
        species: "propyl_acetate",
        description: "fruity, like pears",
        hazardous: false,
        detect_molar: 1e-4,
    },
    Odor {
        species: "butyl_acetate",
        description: "fruity, banana-like",
        hazardous: false,
        detect_molar: 1e-4,
    },
    Odor {
        species: "pentyl_acetate",
        description: "sweet, like ripe bananas",
        hazardous: false,
        detect_molar: 1e-4,
    },
    Odor {
        species: "isoamyl_acetate",
        description: "sweet, like ripe bananas",
        hazardous: false,
        detect_molar: 1e-4,
    },
    Odor {
        species: "ethyl_propanoate",
        description: "fruity, like pineapple",
        hazardous: false,
        detect_molar: 1e-4,
    },
    Odor {
        species: "methyl_salicylate",
        description: "wintergreen, like a muscle rub",
        hazardous: false,
        detect_molar: 1e-4,
    },
    Odor {
        species: "hexane",
        description: "faint petrol",
        hazardous: false,
        // petrol-like and volatile, but not detectable at trace.
        detect_molar: 1e-3,
    },
    Odor {
        species: "H2O2",
        description: "faintly sharp, ozone-like",
        hazardous: false,
        // 3% peroxide is about 1 mol/L and barely smells at all, so the floor is the highest in this table.
        detect_molar: 1e-1,
    },
    Odor {
        species: "NH2Cl",
        description: "chlorinous, indoor-pool",
        hazardous: true,
        // the sharp note of an over-chlorinated pool, noticed low.
        detect_molar: 1e-4,
    },
    Odor {
        species: "HCl",
        description: "sharp, choking, pungent",
        hazardous: true,
        // hydrogen chloride fumes are sharp well below the harmful range.
        detect_molar: 1e-4,
    },
    // Thermal-pyrolysis odours are keyed by a virtual species label that
    // never appears in inventory: they read the vessel's bounded thermal
    // state in `waft`. Descriptions are editorial qualitative words.
    Odor {
        species: "burnt_protein",
        description: "strange burnt-hair smell, like scorched feathers",
        hazardous: false,
        detect_molar: 1e-3,
    },
    Odor {
        species: "burning_carbohydrate",
        description: "smell of burning flour and scorched starch",
        hazardous: false,
        detect_molar: 1e-3,
    },
    Odor {
        species: "burning_sugar",
        description: "smell of burning sugar and caramel",
        hazardous: false,
        detect_molar: 1e-3,
    },
];

/// A state-qualified sulfur dioxide row returned after shaking/opening when
/// much of the gas has dissolved as sulfur(IV) in the water or left the vessel:
/// the piercing odour is noticeably weaker than a fresh sharp SO2 headspace.
/// A sealed jar whose headspace still holds SO2 gas is fresh and sharp; only
/// the dissolved neutral share relative to bisulfite plus already-vented gas
/// decides weakening. Kept out of `ODORS` so the hazard table still has one
/// canonical row per species.
const SO2_WEAKENED: Odor = Odor {
    species: "SO2",
    description: "a noticeably weaker trace of sulfur dioxide, still sharp but no longer piercing",
    hazardous: true,
    detect_molar: 1e-4,
};

fn weakened_so2(vessel: &Vessel) -> bool {
    let neutral = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "SO2" && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum::<f64>();
    let bisulfite = vessel
        .contents
        .iter()
        .filter(|p| {
            matches!(p.species.0.as_str(), "HSO3-" | "SO3-2")
                && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
        })
        .map(|p| p.moles.0)
        .sum::<f64>();
    // A fresh gas-filled jar smells piercingly sharp because the retained
    // headspace gas is still present; only gas that actually left the vessel
    // (recorded as evolved parcels) counts as lost from the fresh headspace.
    let gas = vessel
        .gas_evolution
        .iter()
        .filter(|g| g.species.0 == "SO2")
        .map(|g| g.moles)
        .sum::<f64>();
    let total = neutral + bisulfite + gas;
    total > 1e-9 && neutral / total < 0.55
}

impl Odor {
    /// The warning that goes with a hazardous one.
    pub fn vapour_hazard(&self) -> String {
        let name = self.species.replace('_', " ");
        format!("{name} vapour is hazardous to inhale")
    }
}

pub fn odor_of(species: &SpeciesId) -> Option<&'static Odor> {
    ODORS.iter().find(|o| o.species == species.0)
}

/// What one careful waft over the vessel notices: every gas in the
/// headspace and every liquid or dissolved species with a curated
/// odour row. Order is the vessel's own; deduplicated by species.
pub fn waft(vessel: &Vessel) -> Vec<&'static Odor> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    let litres = vessel.liquid_volume().0;
    for p in &vessel.contents {
        if p.moles.0 <= 0.0 {
            continue;
        }
        let gas = crate::volatility::gas_of_dissolved(&p.species.0);
        let Some(odor) = odor_of(&SpeciesId::new(gas)) else {
            continue;
        };
        // KID-10b: a gas in the headspace has already reached the nose.
        // Anything dissolved has to be there in enough quantity, and the
        // floor belongs to the substance rather than to this function —
        // 1e-5 mol/L of ammonia is unmistakable and 1e-5 of acetic acid is
        // nothing at all.
        let detected = match p.phase {
            Phase::Gas => true,
            Phase::Liquid | Phase::Aqueous => {
                // An acidic ammonium salt solution holds only a vanishing
                // dissociation trace of free NH3; the manual contrast is that
                // ammonium chloride gives no ammonia odour while hartshorn or
                // an alkaline ammonia solution does. A characterised acidic
                // solution is therefore below the nose's ammonia response.
                let suppressed_ammonia = p.species.0 == "NH3"
                    && vessel
                        .solution
                        .as_ref()
                        .is_some_and(|s| s.ph.is_finite() && s.ph < 7.0);
                !suppressed_ammonia && litres > 0.0 && p.moles.0 / litres >= odor.detect_molar
            }
            Phase::Solid => false,
        };
        if detected && seen.insert(odor.species) {
            out.push(odor);
        }
    }
    // Gas that has just left an open or recently opened vessel is still
    // streaming out of its mouth when the learner wafts; it should reach the
    // nose even though the open vessel keeps no headspace inventory.
    for parcel in &vessel.gas_evolution {
        if parcel.moles <= 0.0 {
            continue;
        }
        if let Some(odor) = odor_of(&parcel.species) {
            if seen.insert(odor.species) {
                out.push(odor);
            }
        }
    }
    // Gas held in a local mouth/wall region reaches a careful waft even
    // when the bulk headspace has already cleared.
    for region in &vessel.local_regions {
        for portion in &region.products {
            if portion.phase != Phase::Gas || portion.moles.0 <= 0.0 {
                continue;
            }
            if let Some(odor) = odor_of(&portion.species) {
                if seen.insert(odor.species) {
                    out.push(odor);
                }
            }
        }
    }
    // A chlorine/bleach zone at an electrode reaches the nose even when the
    // open vessel has already vented the molecular chlorine headspace. This
    // is the local-zone face of the same curated chlorine odour row.
    let has_chlorinous = seen.contains("Cl2")
        || seen.contains("ClO-")
        || seen.contains("HClO")
        || seen.contains("NH2Cl");
    let chlorine_zone = vessel.electrode_zones.iter().any(|zone| {
        zone.features
            .contains(&crate::electrochem::ZoneFeature::ChlorineBleach)
    });
    if !has_chlorinous && chlorine_zone {
        if let Some(odor) = ODORS.iter().find(|odor| odor.species == "Cl2") {
            if seen.insert(odor.species) {
                out.push(odor);
            }
        }
    }
    // Solid hartshorn (ammonium carbonate) gives off ammonia even before it
    // is dissolved or heated; ammonium chloride beside it does not.
    let solid_hartshorn = vessel.contents.iter().any(|p| {
        p.species.0 == "(NH4)2CO3" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    });
    if solid_hartshorn && !seen.contains("NH3") {
        if let Some(odor) = ODORS.iter().find(|odor| odor.species == "NH3") {
            seen.insert("NH3");
            out.push(odor);
        }
    }
    let states = &[
        (
            crate::thermal_chemistry::protein_charred(vessel),
            "burnt_protein",
        ),
        (
            vessel.thermal_state.dry_residue_charred,
            "burning_carbohydrate",
        ),
        (
            vessel.thermal_state.sucrose_charred || vessel.thermal_state.sucrose_caramelized,
            "burning_sugar",
        ),
    ];
    for (present, key) in states {
        if *present && !seen.contains(key) {
            if let Some(odor) = ODORS.iter().find(|odor| odor.species == *key) {
                seen.insert(odor.species);
                out.push(odor);
            }
        }
    }
    if weakened_so2(vessel) {
        for entry in out.iter_mut() {
            if entry.species == "SO2" {
                *entry = &SO2_WEAKENED;
            }
        }
    }
    out
}

/// The pressure at which sealed school glassware lets go. A single
/// conservative teaching constant (≈4 atm absolute), editorial: real
/// vessels vary widely and the point of the model is that sealed
/// vessels HAVE a limit, not to certify any particular flask.
pub const GLASS_BURST_PA: f64 = 405_300.0;
