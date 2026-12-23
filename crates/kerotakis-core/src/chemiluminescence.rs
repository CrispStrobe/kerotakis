//! Luminol chemiluminescence teaching observable driven by vessel state.
//!
//! Both the legacy prepared alkaline luminol solution (which carries its own
//! alkali and catalyst) and raw luminol powder mixed with an alkaline
//! carbonate, an oxidant (hydrogen peroxide, hypochlorite, or a declared
//! peroxide-releasing detergent) and a catalyst (hexacyanoferrate(III) or a
//! peroxidase-bearing biological material) are recognised from inventory.
//! The intensity and fade are bounded teaching relations, not photon yield or
//! product speciation.

use crate::material::MaterialBasis;
use crate::phrase::Phrase;
use crate::species::Phase;
use crate::vessel::Vessel;

pub const RECIPE_ID: &str = "school/luminol-glow-solution";

#[derive(Debug, Clone, PartialEq)]
pub struct ChemiluminescenceObservation {
    pub elapsed_s: f64,
    pub relative_intensity: f64,
    pub half_life_s: f64,
    pub temperature_k: f64,
    pub oxidant_moles: f64,
}

/// Moles of a species in either the ordinary inventory or the solved
/// aqueous speciation (complexes/ions such as hexacyanoferrate(III) are
/// read back in `solution.species`, not as bottle portions).
fn species_moles(vessel: &Vessel, predicate: impl Fn(&str) -> bool + Copy) -> f64 {
    let mut total = moles_where(vessel, predicate);
    if let Some(solution) = &vessel.solution {
        if let Some(kg) = solution.solvent_kg.filter(|kg| kg.is_finite() && *kg > 0.0) {
            total += solution
                .species
                .iter()
                .filter(|sp| predicate(&sp.name))
                .map(|sp| sp.molality.max(0.0) * kg)
                .sum::<f64>();
        }
    }
    total
}

fn moles_where(vessel: &Vessel, predicate: impl Fn(&str) -> bool) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| predicate(&p.species.0))
        .map(|p| p.moles.0)
        .sum()
}

fn legacy_solution_g(vessel: &Vessel) -> f64 {
    vessel
        .unresolved_materials
        .iter()
        .filter(|p| p.recipe_id == RECIPE_ID && p.basis == MaterialBasis::MassFraction)
        .map(|p| p.amount)
        .sum()
}

fn raw_luminol_moles(vessel: &Vessel) -> f64 {
    moles_where(vessel, |k| k == "luminol")
}

fn ferricyanide_moles(vessel: &Vessel) -> f64 {
    species_moles(vessel, |k| {
        matches!(k, "Fe(CN)6-3" | "K3Fe(CN)6" | "Na3Fe(CN)6")
    })
}

fn ferrocyanide_moles(vessel: &Vessel) -> f64 {
    species_moles(vessel, |k| {
        matches!(
            k,
            "Fe(CN)6-4" | "K4Fe(CN)6" | "Na4Fe(CN)6" | "HFe(CN)6-3" | "H2Fe(CN)6-2"
        )
    })
}

/// Bounded pH gate for luminol emission: full teaching intensity at
/// pH >= 10.0, zero at pH <= 9.4, smooth in between. This is an editorial
/// classroom response envelope for the alkaline luminol system, not a
/// measured pKa or titration curve.
pub fn alkaline_glow_factor(vessel: &Vessel) -> f64 {
    if vessel.thermal_state.luminol_acid_quenched {
        return 0.0;
    }
    let ph = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite());
    // The legacy prepared formulation is explicitly alkaline by declaration
    // but carries its alkali as unresolved matter; its neutral water solvent
    // therefore reads pH 7 and must not be mistaken for an acid-quenched
    // solution.
    if legacy_solution_g(vessel) > 1e-9 && ph.is_none_or(|p| (6.9..=7.1).contains(&p)) {
        return 1.0;
    }
    match ph {
        Some(ph) => ((ph - 9.0) / 0.6).clamp(0.0, 1.0),
        None => 1.0,
    }
}

/// Dark suspended copper oxide/hydroxide clouds hide much of the bulk glow
/// and leave only a weak scattered halo; bounded editorial attenuation.
pub fn dark_copper_cloud_factor(vessel: &Vessel) -> f64 {
    let dark_solid: f64 = vessel
        .contents
        .iter()
        .filter(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && matches!(p.species.0.as_str(), "CuO" | "Cu(OH)2")
        })
        .map(|p| p.moles.0)
        .sum();
    if dark_solid <= 0.0 || vessel.thermal_state.luminol_copper_stirred {
        return 1.0;
    }
    let litres = vessel.liquid_volume().0.max(1e-9);
    let dark_molar = dark_solid / litres;
    (1.0 / (1.0 + 20.0 * dark_molar)).clamp(0.03, 1.0)
}

fn peroxidase_activity(vessel: &Vessel) -> f64 {
    crate::food::peroxidase_activity(vessel)
}

fn has_peroxidase_material(vessel: &Vessel) -> bool {
    peroxidase_activity(vessel) > 1e-9
}

fn alkaline_medium(vessel: &Vessel) -> bool {
    if let Some(ph) = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite())
    {
        if ph >= 8.8 {
            return true;
        }
    }
    let carbonate = moles_where(vessel, |k| {
        matches!(
            k,
            "Na2CO3"
                | "K2CO3"
                | "NaHCO3"
                | "KHCO3"
                | "CO3-2"
                | "HCO3-"
                | "OH-"
                | "NaOH"
                | "KOH"
                | "base_equivalents"
        )
    });
    carbonate > 1e-7
}

pub fn hypochlorite_oxidant_moles(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| {
            matches!(p.phase, Phase::Aqueous | Phase::Liquid)
                && matches!(p.species.0.as_str(), "ClO-" | "HClO")
        })
        .map(|p| p.moles.0)
        .sum()
}

fn moles(vessel: &Vessel, keys: &[&str]) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| keys.contains(&p.species.0.as_str()))
        .map(|p| p.moles.0)
        .sum()
}

fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-9
}

/// Classification of the active catalyst in a raw-luminol vessel.
enum CatalystKind {
    Ferricyanide,
    Peroxidase,
    None,
}

fn catalyst_kind(vessel: &Vessel) -> CatalystKind {
    if ferricyanide_moles(vessel) > 1e-9 {
        CatalystKind::Ferricyanide
    } else if has_peroxidase_material(vessel) {
        CatalystKind::Peroxidase
    } else {
        CatalystKind::None
    }
}

pub fn observe(vessel: &Vessel) -> Option<ChemiluminescenceObservation> {
    let legacy_g = legacy_solution_g(vessel);
    let raw_luminol = raw_luminol_moles(vessel);
    if legacy_g <= 1e-9 && raw_luminol <= 1e-9 {
        return None;
    }
    let raw = legacy_g <= 1e-9;
    if raw && (!has_liquid(vessel) || !alkaline_medium(vessel)) {
        return None;
    }
    let peroxide_moles = moles(vessel, &["H2O2"]);
    let hypochlorite_moles = hypochlorite_oxidant_moles(vessel);
    let bleach_moles = crate::food::peroxide_bleach_available(vessel);
    let oxidant_moles = peroxide_moles + hypochlorite_moles + bleach_moles;
    if oxidant_moles <= 1e-9 {
        return None;
    }

    let catalyst = if raw {
        catalyst_kind(vessel)
    } else {
        // The legacy prepared solution carries its own catalyst.
        CatalystKind::Ferricyanide
    };
    if raw && matches!(catalyst, CatalystKind::None) && ferrocyanide_moles(vessel) > 1e-9 {
        // Hexacyanoferrate(II) is not an active luminol catalyst and is not
        // oxidised here; electrolysis forms the ferricyanide first.
        return None;
    }

    let latest_peroxide = vessel
        .lots
        .iter()
        .filter(|lot| lot.species.0 == "H2O2")
        .map(|lot| lot.added_at)
        .fold(f64::NEG_INFINITY, f64::max);
    // A fresh peroxide addition restarts the fade clock; the legacy prepared
    // solution can still fall back to its recorded activation timestamp.
    let started_at = if latest_peroxide.is_finite() {
        latest_peroxide
    } else {
        vessel.food_state.glow_started_at.unwrap_or(0.0)
    };
    let elapsed_s = (vessel.elapsed_seconds - started_at).max(0.0);

    const REFERENCE_K: f64 = 293.15;
    const REFERENCE_HALF_LIFE_S: f64 = 60.0;
    const ACTIVATION_J_PER_MOL: f64 = 35_000.0;
    const GAS_CONSTANT: f64 = 8.314_462_618;
    let temperature_k = vessel.temperature.0.clamp(273.15, 333.15);
    let rate_ratio =
        (ACTIVATION_J_PER_MOL / GAS_CONSTANT * (1.0 / REFERENCE_K - 1.0 / temperature_k)).exp();
    let half_life_s = REFERENCE_HALF_LIFE_S / rate_ratio;
    let remaining = 2.0_f64.powf(-elapsed_s / half_life_s);
    let dose = (oxidant_moles / 0.001).clamp(0.0, 1.0);

    let mut ph_factor = alkaline_glow_factor(vessel);
    if vessel.thermal_state.luminol_copper_stirred
        && vessel.contents.iter().any(|p| p.species.0 == "H2O2")
    {
        // Stirring a dark copper-oxide/luminol mixture clears the cloud and
        // leaves a weak residual glow even in the mildly alkaline carbonate
        // buffer just below the fresh-solution full-brightness envelope.
        ph_factor = ph_factor.max(0.15);
    }
    let cloud_factor = dark_copper_cloud_factor(vessel);
    let ferri = ferricyanide_moles(vessel);
    let ferri_factor = if ferri > 1e-9 {
        (ferri / 1.0e-4).powf(0.45).clamp(0.25, 4.0)
    } else {
        0.0
    };
    let intensity = if !raw {
        // The legacy prepared solution carries its own baseline catalyst;
        // extra dissolved hexacyanoferrate(III) revives/enhances the glow
        // with the same bounded catalyst response as the raw system.
        let catalyst_factor = if ferri > 1e-9 {
            (ferri / 2.5e-4).powf(1.0).clamp(1.0, 4.0)
        } else {
            1.0
        };
        (rate_ratio * remaining * dose * ph_factor * cloud_factor * catalyst_factor).min(4.0)
    } else {
        let copper_metal_catalysis = has_copper_metal(vessel);
        let catalyst_factor = match catalyst {
            CatalystKind::Ferricyanide => ferri_factor,
            CatalystKind::Peroxidase => (0.5 + peroxidase_activity(vessel) * 0.8).clamp(0.5, 4.0),
            CatalystKind::None if hypochlorite_moles > 1e-9 => 0.65,
            CatalystKind::None if copper_metal_catalysis => 0.35,
            CatalystKind::None => 0.04,
        };
        let mut value =
            (rate_ratio * remaining * dose * catalyst_factor * ph_factor * cloud_factor).min(4.0);
        if dark_copper_cloud_present(vessel) {
            if vessel.thermal_state.luminol_copper_stirred {
                value = value.max(0.12);
            } else {
                value = value.max(0.08);
            }
        }
        if hypochlorite_moles > 1e-9 && matches!(catalyst, CatalystKind::None) {
            value = value.max(0.08);
        }
        value
    };
    Some(ChemiluminescenceObservation {
        elapsed_s,
        relative_intensity: intensity,
        half_life_s,
        temperature_k,
        oxidant_moles,
    })
}

fn material_names(vessel: &Vessel) -> Vec<String> {
    let mut names: Vec<String> = vessel
        .unresolved_materials
        .iter()
        .map(|p| p.recipe_id.clone())
        .chain(vessel.material_objects.iter().map(|o| o.recipe_id.clone()))
        .collect();
    names.sort();
    names.dedup();
    names
}

fn has_blood_material(vessel: &Vessel) -> bool {
    material_names(vessel).iter().any(|id| {
        id.contains("blood")
            || id.contains("hemoglobin")
            || id.contains("haemoglobin")
            || id.contains("heme")
    }) || vessel
        .unresolved_materials
        .iter()
        .any(|p| p.recipe_id == "food/meat")
}

fn has_radish_material(vessel: &Vessel) -> bool {
    material_names(vessel)
        .iter()
        .any(|id| id.contains("radish"))
}

fn dark_copper_cloud_present(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && matches!(p.species.0.as_str(), "CuO" | "Cu(OH)2")
    })
}

fn has_copper_metal(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.species.0 == "Cu" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    })
}

/// Observable luminescence wording driven by the actual catalyst, oxidant and
/// biological material state.
pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let legacy_g = legacy_solution_g(vessel);
    let raw = legacy_g <= 1e-9 && raw_luminol_moles(vessel) > 1e-9;
    if legacy_g > 1e-9 {
        let dark_cloud = vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && matches!(p.species.0.as_str(), "CuO" | "Cu(OH)2")
        });
        if dark_cloud {
            if vessel.thermal_state.luminol_copper_stirred {
                out.push(Phrase::bare(
                    "look.luminol-copper-stirred-glow",
                    "stirring clears the dark clouds and the liquid glows weakly again for a little while",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.luminol-copper-dark-clouds",
                    "dark non-glowing clouds of blackish-brown copper(II) oxide form and settle out, hiding most of the glow",
                ));
            }
        }
        if let Some(seen) = observe(vessel) {
            let hypochlorite = hypochlorite_oxidant_moles(vessel);
            if hypochlorite > 1e-9 && seen.oxidant_moles - hypochlorite <= 1e-9 {
                out.push(Phrase::bare(
                    "look.luminol-hypochlorite-flash",
                    "each drop of the hypochlorite solution triggers a small blue flash or blue cloud in the alkaline luminol solution, and the mixture glows blue softly",
                ));
            }
            if alkaline_glow_factor(vessel) <= 0.0
                && !(vessel.thermal_state.luminol_copper_stirred
                    && vessel.contents.iter().any(|p| p.species.0 == "H2O2"))
            {
                out.push(Phrase::bare(
                    "look.luminol-acid-quenched",
                    "the glow has faded away in the acid; adding alkaline carbonate solution brings it back",
                ));
            } else if seen.relative_intensity > 0.05 {
                if vessel
                    .local_regions
                    .iter()
                    .any(|r| r.kind == crate::locality::RegionKind::DropSite)
                {
                    out.push(Phrase::bare(
                        "look.luminol-drop-impact-clouds",
                        "glowing blue clouds form at the drop impacts where the alkaline carbonate solution enters, and the familiar luminol glow returns",
                    ));
                }
                if vessel.thermal_state.luminol_copper_stirred && dark_cloud {
                    // handled above
                } else if vessel.local_regions.iter().any(|r| {
                    r.kind == crate::locality::RegionKind::ReactionFront
                        && r.label == "luminol-crystal-trail"
                }) {
                    out.push(Phrase::bare(
                        "look.luminol-crystal-trails",
                        "trails of light follow the sinking potassium hexacyanoferrate(III) crystals, undissolved crystals glow blue at the bottom and the glow grows greener as more dissolves",
                    ));
                } else if !dark_cloud {
                    out.push(Phrase::bare(
                        "look.luminol-blue-green-glow",
                        "in the dark the mixture glows with a blue-green light that fades with time",
                    ));
                }
            }
        } else if crate::solution_optics::copper_peroxide_blue(vessel) {
            out.push(Phrase::bare(
                "look.luminol-copper-peroxide-blue-glow",
                "the mixture glows in the dark while dark copper(II) oxide clouds begin to form",
            ));
        }
        return out;
    }
    if !raw || !has_liquid(vessel) || !alkaline_medium(vessel) {
        return out;
    }
    let peroxide = moles(vessel, &["H2O2"]);
    let oxidant = peroxide
        + hypochlorite_oxidant_moles(vessel)
        + crate::food::peroxide_bleach_available(vessel);
    if oxidant <= 1e-9 {
        return out;
    }
    if alkaline_glow_factor(vessel) <= 0.0 {
        out.push(Phrase::bare(
            "look.luminol-acid-quenched",
            "the glow has faded away in the acid; adding alkaline carbonate solution brings it back",
        ));
        return out;
    }
    let dark_cloud = dark_copper_cloud_present(vessel);
    if dark_cloud {
        if vessel.thermal_state.luminol_copper_stirred {
            out.push(Phrase::bare(
                "look.luminol-copper-stirred-glow",
                "stirring clears the dark clouds and the liquid glows weakly again for a little while",
            ));
        } else {
            out.push(Phrase::bare(
                "look.luminol-copper-peroxide-blue-glow",
                "the mixture glows in the dark while dark copper(II) oxide clouds begin to form",
            ));
            out.push(Phrase::bare(
                "look.luminol-copper-dark-clouds",
                "dark non-glowing clouds of blackish-brown copper(II) oxide form and settle out, hiding most of the glow",
            ));
        }
        return out;
    }
    let catalyst = catalyst_kind(vessel);
    if matches!(catalyst, CatalystKind::None) && ferrocyanide_moles(vessel) > 1e-9 {
        out.push(Phrase::bare(
            "look.luminol-ferrocyanide-inactive",
            "the alkaline luminol-peroxide solution does not glow: potassium hexacyanoferrate(II) is not an active catalyst",
        ));
        return out;
    }
    if hypochlorite_oxidant_moles(vessel) > 1e-9 {
        out.push(Phrase::bare(
            "look.luminol-hypochlorite-flash",
            "each drop of the hypochlorite solution triggers a small blue flash or blue cloud in the alkaline luminol solution, and the mixture glows blue softly",
        ));
    } else if vessel.local_regions.iter().any(|r| {
        r.kind == crate::locality::RegionKind::DropSite
            && (r.label == "blue-cloud" || r.detail.contains("alkaline"))
    }) {
        out.push(Phrase::bare(
            "look.luminol-drop-impact-clouds",
            "glowing blue clouds form at the drop impacts where the alkaline carbonate solution enters, and the familiar luminol glow returns",
        ));
    }
    match catalyst {
        CatalystKind::None => {
            out.push(Phrase::bare(
                "look.luminol-weak-dark-glow",
                "only a very faint glow is visible in complete darkness without a catalyst",
            ));
        }
        CatalystKind::Ferricyanide => {
            if vessel.local_regions.iter().any(|r| {
                r.kind == crate::locality::RegionKind::ReactionFront
                    && r.label == "luminol-crystal-trail"
            }) {
                out.push(Phrase::bare(
                    "look.luminol-crystal-trails",
                    "trails of light follow the sinking potassium hexacyanoferrate(III) crystals, undissolved crystals glow blue at the bottom and the glow grows greener as more dissolves",
                ));
            }
            if has_blood_material(vessel) && has_radish_material(vessel) {
                out.push(Phrase::bare(
                    "look.luminol-tissue-glow",
                    "in the darkened room the blood traces and vegetable slices glow bright blue where the alkaline luminol-peroxide solution touches them",
                ));
            } else if has_blood_material(vessel) {
                out.push(Phrase::bare(
                    "look.luminol-blood-trace-glow",
                    "in the darkened room the small blood traces spread on the paper glow bright blue while the thick drops of blood glow much less, and the blue-green light fades with time",
                ));
            } else if has_radish_material(vessel) {
                out.push(Phrase::bare(
                    "look.luminol-radish-glow",
                    "the radish slices glow blue where the alkaline luminol-peroxide solution touches the peroxidase in the tissue",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.luminol-ferricyanide-glow",
                    "in the dark the mixture glows blue-green, the glow fades with time and is revived by adding more potassium hexacyanoferrate(III)",
                ));
            }
        }
        CatalystKind::Peroxidase => {
            if has_radish_material(vessel) {
                out.push(Phrase::bare(
                    "look.luminol-radish-peroxidase-glow",
                    "the radish slices glow blue where the peroxidase in the radish tissue catalyses the oxidation of luminol, and the glow fades with time",
                ));
            } else if has_blood_material(vessel) {
                out.push(Phrase::bare(
                    "look.luminol-blood-peroxidase-glow",
                    "in the darkened room the small blood traces spread on the paper glow bright blue while the thick drops glow much less, catalysed by the peroxidase activity of blood",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.luminol-peroxidase-glow",
                    "the alkaline luminol-peroxide solution glows blue where it meets the peroxidase-bearing material",
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::{MaterialLot, UnresolvedMaterialPortion, VesselId};
    use crate::{material::MaterialBasis, Phase, SpeciesId};

    fn activated_at(temperature_k: f64) -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "beaker");
        vessel.temperature = crate::Kelvin(temperature_k);
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "luminol glow solution".into(),
            recipe_id: RECIPE_ID.into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 20.0,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
            enzyme_hydrolysis: None,
        });
        vessel.deposit(SpeciesId::new("H2O2"), crate::Moles(0.002), Phase::Liquid);
        vessel.lots.push(MaterialLot {
            species: SpeciesId::new("H2O2"),
            moles: crate::Moles(0.002),
            phase: Phase::Liquid,
            added_at: 0.0,
            hydrated_at: None,
            source: None,
            particle_size_um: None,
            piece: Default::default(),
            suspended_fraction: None,
            heat_denatured: false,
        });
        vessel
    }

    #[test]
    fn warmer_is_brighter_and_shorter_lived() {
        let cold = observe(&activated_at(283.15)).unwrap();
        let warm = observe(&activated_at(313.15)).unwrap();
        assert!(warm.relative_intensity > cold.relative_intensity);
        assert!(warm.half_life_s < cold.half_life_s);
    }

    #[test]
    fn light_fades_with_elapsed_time() {
        let mut vessel = activated_at(293.15);
        let initial = observe(&vessel).unwrap().relative_intensity;
        vessel.elapsed_seconds = 60.0;
        assert!((observe(&vessel).unwrap().relative_intensity - initial / 2.0).abs() < 1e-9);
    }
}
