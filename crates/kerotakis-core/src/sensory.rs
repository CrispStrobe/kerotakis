//! Bounded state-driven sensory teaching channels: taste and skin feel.
//!
//! These are deliberately narrow classroom observations, not a physiological
//! or toxicological model. A taste reading is refused unless the vessel holds
//! only recognised food/drink materials and ordinary soda-pop ingredients.
//! A skin-feel reading is a bounded reading of alkaline carbonate/hydroxide
//! solutions: the familiar slippery, soapy rub-test feel of washing soda or
//! lye appears only above the editorial teaching threshold, while a weakly
//! alkaline bicarbonate solution does not feel slippery. No measured sensory
//! threshold, skin-corrosion rate or flavour chemistry is claimed; every
//! judgement below is an explicitly editorial teaching rule with provenance
//! strings kept here for the reader.

use crate::species::{self, Phase};
use crate::vessel::Vessel;

const TRACE: f64 = 1e-12;

/// Editorial teaching threshold: a carbonated, sweet-and-sour food solution
/// is recognised as a drinkable homemade soda pop rather than a lab mixture.
pub const TASTE_SWEET_G_PER_L: f64 = 10.0;

/// Editorial teaching threshold: the slippery soapy skin feel appears for
/// strongly alkaline carbonate/hydroxide solutions (washing soda and lye),
/// not for weakly alkaline bicarbonate solutions.
pub const FEEL_SLIPPERY_PH: f64 = 10.0;

/// A bounded sensory note key. The English wording lives in [`english`] and
/// translations under the `[sense]` tables in the engine catalogues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SensoryNote {
    pub key: &'static str,
}

pub const TASTE_NOTES: &[SensoryNote] = &[
    SensoryNote { key: "sweet" },
    SensoryNote {
        key: "less-sweet-than-table-sugar",
    },
    SensoryNote {
        key: "fruity-sweet",
    },
    SensoryNote { key: "fizzy" },
    SensoryNote { key: "tart" },
    SensoryNote {
        key: "drinkable-soda-pop",
    },
    SensoryNote {
        key: "refused-no-liquid",
    },
    SensoryNote {
        key: "refused-not-food",
    },
    SensoryNote {
        key: "refused-unsafe-mixture",
    },
];

pub const FEEL_NOTES: &[SensoryNote] = &[
    SensoryNote {
        key: "slippery-soapy",
    },
    SensoryNote {
        key: "skin-smoother-after-rinse",
    },
    SensoryNote {
        key: "strong-alkali-caution",
    },
    SensoryNote {
        key: "not-slippery",
    },
    SensoryNote {
        key: "refused-no-liquid",
    },
    SensoryNote {
        key: "refused-non-aqueous",
    },
];

/// English source text for a sensory note key.
pub fn english(key: &str) -> &'static str {
    match key {
        "sweet" => "tastes sweet",
        "less-sweet-than-table-sugar" => "sweet, but noticeably less sweet than an equally concentrated household-sugar solution",
        "fruity-sweet" => "sweet with a fruity taste",
        "fizzy" => "fizzy with carbon dioxide bubbles",
        "tart" => "pleasantly tart from the fruit acid",
        "drinkable-soda-pop" => "a drinkable homemade soda pop, like a simple carbonated soft drink",
        "refused-no-liquid" => "there is no liquid in the vessel to taste",
        "refused-not-food" => "this is a laboratory mixture, not food or drink, so the bench refuses to taste it",
        "refused-unsafe-mixture" => "this vessel contains a reagent or material that is not a declared food or drink, so the bench refuses to taste it",
        "slippery-soapy" => "rubbing the solution between the fingers feels slippery and soapy as the alkali attacks the skin oils",
        "skin-smoother-after-rinse" => "after rinsing, the treated skin feels smoother and less dull",
        "strong-alkali-caution" => "a strongly alkaline solution can damage skin on a real bench, so keep it off the skin even when doing the brief rub test",
        "not-slippery" => "rubbing the solution between the fingers does not feel slippery; it feels much like plain water",
        "refused-non-aqueous" => "this is not an aqueous solution, so the aqueous skin-feel rule does not apply",
        _ => "",
    }
}

pub fn note_text(key: &str, locale: crate::i18n::Locale) -> String {
    let text = match key {
        "sweet" => locale.t("sense.sweet", english("sweet")),
        "less-sweet-than-table-sugar" => locale.t(
            "sense.less-sweet-than-table-sugar",
            english("less-sweet-than-table-sugar"),
        ),
        "fruity-sweet" => locale.t("sense.fruity-sweet", english("fruity-sweet")),
        "fizzy" => locale.t("sense.fizzy", english("fizzy")),
        "tart" => locale.t("sense.tart", english("tart")),
        "drinkable-soda-pop" => locale.t("sense.drinkable-soda-pop", english("drinkable-soda-pop")),
        "refused-no-liquid" => locale.t("sense.refused-no-liquid", english("refused-no-liquid")),
        "refused-not-food" => locale.t("sense.refused-not-food", english("refused-not-food")),
        "refused-unsafe-mixture" => locale.t(
            "sense.refused-unsafe-mixture",
            english("refused-unsafe-mixture"),
        ),
        "slippery-soapy" => locale.t("sense.slippery-soapy", english("slippery-soapy")),
        "skin-smoother-after-rinse" => locale.t(
            "sense.skin-smoother-after-rinse",
            english("skin-smoother-after-rinse"),
        ),
        "strong-alkali-caution" => locale.t(
            "sense.strong-alkali-caution",
            english("strong-alkali-caution"),
        ),
        "not-slippery" => locale.t("sense.not-slippery", english("not-slippery")),
        "refused-non-aqueous" => {
            locale.t("sense.refused-non-aqueous", english("refused-non-aqueous"))
        }
        _ => "",
    };
    text.to_string()
}

/// Short source-of-model note kept beside the table, not attached to data.
pub const PROVENANCE: &str = "Kerotakis editorial teaching rules: taste and tactile channels are bounded qualitative school observations over recognised food/drink and alkaline aqueous states; no measured sensory threshold, flavour constant or skin-corrosion rate is claimed.";

fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > TRACE
}

fn aqueous_water(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > TRACE)
}

fn dissolved_mass_g(vessel: &Vessel, key: &str) -> f64 {
    let Some(data) = species::lookup_key(key) else {
        return 0.0;
    };
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0 * data.molar_mass)
        .sum()
}

fn material_mass_g(vessel: &Vessel, recipes: &[&str]) -> f64 {
    vessel
        .unresolved_materials
        .iter()
        .filter(|p| recipes.iter().any(|id| p.recipe_id.contains(id)))
        .map(|p| p.amount)
        .sum()
}

/// Whether a vessel only contains declared food/drink/teaching soda
/// ingredients and no other reagent, metal, acid, solvent or solid.
fn taste_safe(vessel: &Vessel) -> (bool, bool) {
    // Returns (safe, has_declared_food_material).
    let safe_species = [
        "water",
        "H+",
        "OH-",
        "Na+",
        "K+",
        "Cl-",
        "HCO3-",
        "CO3-2",
        "CO2",
        "CO2(aq)",
        "H2CO3",
        "citric_acid",
        "C6H5O7-3",
        "sucrose",
        "glucose",
        "fructose",
        "maltose",
        "lactose",
        "NaHCO3",
        "baking_soda",
        "table_sugar",
        "sugar",
        "fruit_syrup",
        "red_cabbage_juice",
        "apple_juice",
        "grape_juice",
        "honey",
    ];
    let mut has_food_material = false;
    for p in &vessel.contents {
        if p.moles.0 <= TRACE {
            continue;
        }
        if matches!(p.species.0.as_str(), "CO2" | "CO2(aq)") && p.phase == Phase::Gas {
            continue;
        }
        if !safe_species.contains(&p.species.0.as_str()) {
            // Ordinary dissolution products of the allowed salts are fine
            // only when they are the ions already listed; anything else is
            // an unstated laboratory reagent and refuses the taste.
            return (false, has_food_material);
        }
    }
    for portion in &vessel.unresolved_materials {
        let food = portion.recipe_id.starts_with("food/")
            || matches!(
                portion.recipe_id.as_str(),
                "school/fruit-syrup" | "household/table-sugar" | "school/red-cabbage-juice"
            )
            || portion.material.contains("syrup")
            || portion.material.contains("sugar")
            || portion.material.contains("juice")
            || portion.material.contains("honey");
        if !food {
            return (false, has_food_material);
        }
        has_food_material = true;
    }
    if !vessel.material_objects.is_empty() {
        return (false, has_food_material);
    }
    (true, has_food_material)
}

/// Bounded taste observation driven by food/soda composition, gas evolution
/// and acidity. Lab mixtures refuse with a localized note.
pub fn taste(vessel: &Vessel) -> Vec<&'static str> {
    if !has_liquid(vessel) {
        return vec!["refused-no-liquid"];
    }
    let (safe, has_food_material) = taste_safe(vessel);
    if !safe {
        return vec!["refused-unsafe-mixture"];
    }
    let sucrose = dissolved_mass_g(vessel, "sucrose") + dissolved_mass_g(vessel, "table_sugar");
    let glucose = dissolved_mass_g(vessel, "glucose");
    let fructose = dissolved_mass_g(vessel, "fructose");
    let syrup = material_mass_g(vessel, &["fruit-syrup", "fruit_syrup", "juice"]);
    let sugar_g = sucrose + glucose + fructose + syrup;
    let litres = vessel.liquid_volume().0.max(1e-9);
    let sweet = sugar_g / litres >= TASTE_SWEET_G_PER_L;
    let food_basis = has_food_material
        || sugar_g > 1e-4
        || vessel.contents.iter().any(|p| {
            p.moles.0 > TRACE
                && matches!(
                    p.species.0.as_str(),
                    "citric_acid" | "fruit_syrup" | "red_cabbage_juice"
                )
        });
    if !food_basis {
        return vec!["refused-not-food"];
    }
    let mut notes = Vec::new();
    if sweet {
        if syrup > 1e-4 {
            notes.push("fruity-sweet");
        } else if glucose + fructose > 1e-4 && sucrose <= 1e-4 {
            notes.push("less-sweet-than-table-sugar");
        } else {
            notes.push("sweet");
        }
    }
    let fizzy = vessel.contents.iter().any(|p| {
        p.species.0 == "CO2" && p.phase == Phase::Gas && p.moles.0 > crate::OBSERVABLE_MOLES
    }) || vessel
        .gas_evolution
        .iter()
        .any(|g| g.species.0 == "CO2" && g.moles > 1e-6);
    if fizzy {
        notes.push("fizzy");
    }
    let acidic = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite())
        .map(|ph| ph < 5.5)
        .unwrap_or(false)
        || vessel.contents.iter().any(|p| {
            p.moles.0 > TRACE && matches!(p.species.0.as_str(), "citric_acid" | "C6H5O7-3")
        });
    if acidic {
        notes.push("tart");
    }
    if notes.is_empty() {
        notes.push("refused-not-food");
    } else if fizzy
        && notes
            .iter()
            .any(|n| *n == "tart" || *n == "fruity-sweet" || *n == "sweet")
    {
        notes.push("drinkable-soda-pop");
    }
    notes
}

/// Bounded alkaline skin-feel rub-test observation. Only water solutions
/// are admitted; non-aqueous liquids refuse locally. The feel is tied to
/// measured pH where available, with carbonate/hydroxide inventory as the
/// fallback before a solve.
pub fn feel(vessel: &Vessel) -> Vec<&'static str> {
    if !has_liquid(vessel) {
        return vec!["refused-no-liquid"];
    }
    if !aqueous_water(vessel) {
        return vec!["refused-non-aqueous"];
    }
    let ph = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|ph| ph.is_finite());
    let carbonate_alkali = vessel.contents.iter().any(|p| {
        p.moles.0 > TRACE
            && matches!(
                p.species.0.as_str(),
                "CO3-2" | "OH-" | "NaOH" | "KOH" | "base_equivalents" | "Na2CO3" | "washing_soda"
            )
    });
    let slippery = match ph {
        Some(ph) => ph >= FEEL_SLIPPERY_PH && carbonate_alkali,
        None => carbonate_alkali,
    };
    if slippery {
        let mut notes = vec!["slippery-soapy", "skin-smoother-after-rinse"];
        if ph.is_some_and(|ph| ph >= 12.0)
            || vessel.contents.iter().any(|p| {
                p.moles.0 > TRACE && matches!(p.species.0.as_str(), "OH-" | "NaOH" | "KOH")
            })
        {
            notes.push("strong-alkali-caution");
        }
        notes
    } else {
        vec!["not-slippery"]
    }
}
