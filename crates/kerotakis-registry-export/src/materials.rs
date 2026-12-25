//! Material recipe catalog and multilingual shelf-alias derivation.

mod batch_1;
mod batch_2;
mod batch_3;
mod batch_4;

use super::*;

pub(super) const SOURCE: &str = "kerotakis/material-recipes-v1";
pub(super) const FERMENTATION_RATE_SOURCE: &str = "kerotakis/fermentation-rate-calibration-v1";

pub(super) fn component(species_id: &str, fraction: f64) -> MaterialComponent {
    MaterialComponent {
        species_id: species_id.to_string(),
        fraction: FractionRange {
            lower: fraction,
            upper: fraction,
        },
        evidence: Evidence {
            source_id: SOURCE.to_string(),
            method: Method::Curated("fixed teaching-surrogate composition".to_string()),
        },
    }
}

pub(super) fn evidence() -> Evidence {
    Evidence {
        source_id: SOURCE.to_string(),
        method: Method::Editorial(
            "unbranded household teaching surrogate with an explicit concentration".to_string(),
        ),
    }
}

// A rate this project FITTED to a cited fermentation. `Derived` and not
// `Measured`: the cited source measured a fermentation, and nobody
// measured an activity per gram of any of these materials.
pub(super) fn fitted_rate(detail: &str) -> Evidence {
    Evidence {
        source_id: FERMENTATION_RATE_SOURCE.to_string(),
        method: Method::Derived(detail.to_string()),
    }
}

// A rate carried across from the lactic fit with no measurement of its
// own. `Editorial` is the honest kind and the reason this field exists:
// two of the four cultures now rest on a citation and two do not, and a
// reader who cannot see which is which will take all four for the same
// sort of number.
pub(super) fn inherited_rate(detail: &str) -> Evidence {
    Evidence {
        source_id: FERMENTATION_RATE_SOURCE.to_string(),
        method: Method::Editorial(detail.to_string()),
    }
}

pub(super) fn density(value: f64) -> NumericRecord {
    NumericRecord {
        value,
        unit: Unit {
            symbol: "g/mL".to_string(),
            dimension: Dimension::MassDensity,
        },
        conditions: Applicability::default(),
        uncertainty: Uncertainty::Unestablished,
        source_id: SOURCE.to_string(),
        method: Method::Editorial("room-temperature teaching-surrogate density".to_string()),
    }
}

// C1 reagent bottles (2026-11-24): densities read from a primary
// printed table at 20 C, the citation carried on the record itself.
pub(super) fn tabulated_density(value: f64, citation: &str) -> NumericRecord {
    NumericRecord {
        value,
        unit: Unit {
            symbol: "g/mL".to_string(),
            dimension: Dimension::MassDensity,
        },
        conditions: Applicability::default(),
        uncertainty: Uncertainty::Unestablished,
        source_id: SOURCE.to_string(),
        method: Method::Imported(citation.to_string()),
    }
}

pub(super) fn resistivity(
    ohm_m: f64,
    span_lower_ohm_m: f64,
    span_upper_ohm_m: f64,
    boundary: &str,
) -> MaterialRole {
    MaterialRole::BulkElectricalResistivity {
        ohm_m,
        span_lower_ohm_m,
        span_upper_ohm_m,
        boundary: boundary.to_string(),
        source: MATERIAL_RESISTIVITY_CITATION.to_string(),
    }
}

pub(super) fn heat_response(
    specific_heat_j_per_g_k: f64,
    softens_above_k: Option<f64>,
    chars_above_k: f64,
    boundary: &str,
) -> MaterialRole {
    MaterialRole::PolymerHeatResponse {
        specific_heat_j_per_g_k,
        softens_above_k,
        chars_above_k,
        boundary: boundary.to_string(),
        source: POLYMER_HEAT_CITATION.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn familiar_solid(
    id: &str,
    canonical_key: &str,
    name: &str,
    species: &str,
    shape: &str,
    de_aliases: &[&str],
    en_aliases: &[&str],
    assumptions: &[&str],
) -> MaterialRecipe {
    MaterialRecipe {
        id: id.to_string(),
        version: 1,
        canonical_key: canonical_key.to_string(),
        name: name.to_string(),
        aliases: BTreeMap::from([
            (
                "de".to_string(),
                de_aliases
                    .iter()
                    .map(|alias| (*alias).to_string())
                    .collect(),
            ),
            (
                "en".to_string(),
                en_aliases
                    .iter()
                    .map(|alias| (*alias).to_string())
                    .collect(),
            ),
        ]),
        basis: MaterialBasis::MassFraction,
        bulk_density: None,
        components: vec![component(species, 1.0)],
        unresolved_fraction: None,
        physical_form: MaterialPhysicalForm::CompositeObject {
            geometry: Some(MaterialGeometry {
                shape: Some(shape.to_string()),
                surface_area_m2: None,
                characteristic_length_m: None,
                piece: PieceShape::Grain,
            }),
        },
        roles: Vec::new(),
        preparation: Some(format!(
            "idealised {name} represented by the installed {species} species"
        )),
        lot_assumptions: assumptions
            .iter()
            .map(|assumption| (*assumption).to_string())
            .collect(),
        substitutions: Vec::new(),
        confidence: MaterialConfidence::Curated,
        expansion_policy: MaterialExpansionPolicy::Fixed,
        evidence: evidence(),
    }
}

// The size the rate models read: the sphere of the same surface per volume.
pub(super) fn sized(
    mut recipe: MaterialRecipe,
    piece: PieceShape,
    sphere_m: f64,
    estimate: &str,
) -> MaterialRecipe {
    if let MaterialPhysicalForm::CompositeObject {
        geometry: Some(geometry),
    } = &mut recipe.physical_form
    {
        geometry.characteristic_length_m = Some(sphere_m);
        geometry.piece = piece;
    }
    recipe.lot_assumptions.push(format!(
        "{estimate}, an estimate; reaction rates use the sphere of the same surface per volume, and `grind` sets another size"
    ));
    recipe
}

#[allow(clippy::too_many_arguments)]
pub(super) fn transparent_colour(
    id: &str,
    canonical_key: &str,
    name: &str,
    dye: &str,
    concentration: f64,
    medium: &str,
    de_aliases: &[&str],
    en_aliases: &[&str],
) -> MaterialRecipe {
    MaterialRecipe {
        id: id.to_string(),
        version: 1,
        canonical_key: canonical_key.to_string(),
        name: name.to_string(),
        aliases: BTreeMap::from([
            (
                "de".to_string(),
                de_aliases.iter().map(|alias| (*alias).to_string()).collect(),
            ),
            (
                "en".to_string(),
                en_aliases.iter().map(|alias| (*alias).to_string()).collect(),
            ),
        ]),
        basis: MaterialBasis::MassFraction,
        bulk_density: Some(density(1.0)),
        components: vec![
            component(dye, concentration),
            component("water", 1.0 - concentration),
        ],
        unresolved_fraction: None,
        physical_form: MaterialPhysicalForm::HomogeneousLiquid,
        roles: if canonical_key.starts_with("food_colour_") {
            vec![MaterialRole::SurfaceColourant {
                srgb: match canonical_key {
                    "food_colour_red" => [210, 35, 55],
                    "food_colour_yellow" => [245, 190, 25],
                    "food_colour_blue" => [35, 90, 210],
                    _ => [128, 128, 128],
                },
            }]
        } else {
            Vec::new()
        },
        preparation: Some(format!(
            "{}% w/w {dye} aqueous {medium}; unbranded transparent optical teaching surrogate",
            concentration * 100.0
        )),
        lot_assumptions: vec![
            "the named chromophore and concentration define this surrogate; it is not a claim about a retail product's ingredients".to_string(),
        ],
        substitutions: Vec::new(),
        confidence: MaterialConfidence::Surrogate,
        expansion_policy: MaterialExpansionPolicy::Fixed,
        evidence: evidence(),
    }
}

// Keep regenerated defaults identical to the reviewed current registry;
// exact revision-1 records live in the separate replay archive.
pub(super) fn reviewed_wash_v2(mut recipe: MaterialRecipe) -> MaterialRecipe {
    recipe.version = 2;
    recipe.evidence.method = Method::Editorial(
        "editorial tenfold dilution of revision 1 for a transparent 4 cm-path teaching wash; not a measured retail formulation".to_string(),
    );
    recipe
}

// These Gaussian bands are illustrative optical surrogates, not measured
// spectra. Quantize them before export so their JSON representation remains
// byte-stable after parse/serialize pack round trips on every platform.
pub(super) fn stable_surrogate_coefficient(value: f64) -> f64 {
    if value == 0.0 {
        return 0.0;
    }
    format!("{value:.11e}")
        .parse::<f64>()
        .expect("formatted finite pigment coefficient must parse")
}

pub(super) fn pigment_bands(peaks: &[(f64, f64, f64)]) -> Vec<f64> {
    BAND_NM
        .iter()
        .map(|wavelength| {
            stable_surrogate_coefficient(
                peaks
                    .iter()
                    .map(|(centre, strength, width)| {
                        let offset = (wavelength - centre) / width;
                        strength * (-0.5 * offset * offset).exp()
                    })
                    .sum(),
            )
        })
        .collect::<Vec<f64>>()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn acrylic_colour(
    id: &str,
    canonical_key: &str,
    name: &str,
    absorption: Vec<f64>,
    scattering: f64,
    de_aliases: &[&str],
    en_aliases: &[&str],
) -> MaterialRecipe {
    MaterialRecipe {
        id: id.to_string(),
        version: 1,
        canonical_key: canonical_key.to_string(),
        name: name.to_string(),
        aliases: BTreeMap::from([
            (
                "de".to_string(),
                de_aliases.iter().map(|alias| (*alias).to_string()).collect(),
            ),
            (
                "en".to_string(),
                en_aliases.iter().map(|alias| (*alias).to_string()).collect(),
            ),
        ]),
        basis: MaterialBasis::MassFraction,
        bulk_density: Some(density(1.1)),
        components: vec![component("water", 0.45)],
        unresolved_fraction: Some(FractionRange {
            lower: 0.55,
            upper: 0.55,
        }),
        physical_form: MaterialPhysicalForm::Suspension,
        roles: vec![MaterialRole::OpaquePigment {
            absorption,
            scattering: vec![scattering; BAND_NM.len()],
        }],
        preparation: Some(
            "waterborne opaque acrylic-paint optical surrogate; effective pigment and binder remain unresolved"
                .to_string(),
        ),
        lot_assumptions: vec![
            "effective K/S coefficients describe this teaching color only; they do not match a brand, named artist pigment, gloss or drying film".to_string(),
            "the layer is treated as optically thick, so the substrate does not affect the computed swatch".to_string(),
        ],
        substitutions: Vec::new(),
        confidence: MaterialConfidence::Surrogate,
        expansion_policy: MaterialExpansionPolicy::Fixed,
        evidence: evidence(),
    }
}

pub(super) fn export_material_recipes(document: &mut RegistryDocument) {
    document.sources.push(SourceRecord {
        id: SOURCE.to_string(),
        citation: "Kerotakis household-material assumptions v1: explicit unbranded teaching surrogates for common household substances; ACS middle-school chemistry uses 3% peroxide for yeast catalysis, documents detergent-lowered surface tension, teaches that vegetable oil is less dense than water and does not dissolve in it, demonstrates that detergent helps oil and water mix, and its Colors on the Move activity records detergent driving food colouring rapidly across whole milk; a Journal of Chemical Education baker's-yeast gasometer study measures CO2 evolution, induction, steady production and nutrient depletion, while FAO fermentation material gives the balanced hexose-to-ethanol-and-CO2 pathway; American Society of Baking compressed-yeast technical guidance reports 70% moisture and 30% solids; USDA ERS reports cow's milk as approximately 87% water with the balance milk fat and skim solids; ACS Making Glue and Mississippi State Extension describe vinegar separating milk casein into heavy white curds and liquid whey; USDA FoodData Central's white all-purpose wheat flour entry reports starch as the large majority of its carbohydrate, with protein, moisture, fibre, lipid and ash making up the rest, and its unsweetened apple-juice entry reports roughly 88% water with the sugars dominated by fructose and glucose rather than sucrose and the acidity carried mainly by malic acid; its raw-lemon-juice entry reports roughly 91% water with citric acid as the dominant acid at about 4.7% and ascorbic acid present at about 0.05%; ordinary flat glass is a soda-lime composition of roughly three quarters silica with soda, lime, magnesia and alumina as network modifiers; solid paraffin candle wax and a sheet of office paper are dispensed against room-temperature bulk densities of 0.90 and 0.80 g/mL; USDA FoodData Central's seedless-raisin entry reports roughly 15% water and 79% carbohydrate of which about 59% is sugars, and a dried grape is denser than water at roughly 1.35 g/mL, which is why raisins sink in it; USDA FoodData Central's Foundation Foods whole-milk entry (FDC 746782, 'Milk, whole, 3.25% milkfat, with added vitamin D', published 2019-12-16, retrieved 2026-09-05) reports per 100 g the analytical values 88.1 g water, 38.0 mg sodium, 150 mg potassium, 123 mg calcium, 101 mg phosphorus, 11.9 mg magnesium, 0.8 g ash and 4.81 g lactose, and those sodium, potassium, calcium and phosphorus totals are what the whole-milk recipe's serum mineral buffer is built from; milk's chloride and citrate are absent from that entry and come as single cited figures from Gaucheron F. (2005), 'The minerals of milk', Reproduction Nutrition Development 45:473-483, whose Table I gives whole milk 772 to 1207 mg/kg of chloride (22 to 34 mmol/kg) and 7 to 11 mmol/kg of citrate and whose Table II gives bulk skim milk pH 6.72, while the share of the calcium the recipe books into the serum is constrained against Le Graet Y. and Brule G. (1993), 'Les equilibres mineraux du lait: influence du pH et de la force ionique', Lait 73:51-60, which measured 27% of total calcium soluble at pH 6.6 - the recipe's own lot assumptions say which of its numbers is which, say that the solver now precipitates part of that calcium back out as octacalcium phosphate, and say that casein's buffering is modelled by nothing".to_string(),
        licence: "CC-BY-4.0".to_string(),
        lane: SourceLane::Runtime,
        origin: Some("crates/kerotakis-registry-export/src/lib.rs".to_string()),
        revision: Some("4".to_string()),
        retrieved: Some("2026-09-07".to_string()),
    });
    // The rates the four cultures run at are no longer this source's. They
    // were editorial classroom timescales until 2026-09-16, they are now
    // fitted to published fermentations, and a fitted constant and a
    // teaching surrogate are different claims that must not share one
    // citation - the recipes stay `confidence = surrogate` whatever their
    // rate rests on, so the recipe-level evidence cannot carry the
    // distinction. `MaterialRole::FermentationCulture::rate_evidence`
    // points here instead.
    document.sources.push(SourceRecord {
        id: FERMENTATION_RATE_SOURCE.to_string(),
        citation: FERMENTATION_RATE_CITATION.to_string(),
        licence: "CC-BY-4.0".to_string(),
        lane: SourceLane::Runtime,
        origin: Some("crates/kerotakis-registry-export/src/lib.rs".to_string()),
        revision: Some("1".to_string()),
        retrieved: Some("2026-09-16".to_string()),
    });
    document.material_recipes.extend(batch_1::recipes());
    document.material_recipes.extend(batch_2::recipes());
    document.material_recipes.extend(batch_3::recipes());
    document.material_recipes.extend(batch_4::recipes());
    name_every_recipe_in_every_shipped_language(document);
}

/// What the shelf SHOWS, a learner must be able to TYPE.
///
/// The recipes above carry `de_aliases` and `en_aliases` — two
/// parameters, named after the two languages that existed when they were
/// written. German's catalogue row is by construction the recipe's first
/// German alias, so for German the invariant held by hand: the bottle on
/// the shelf says `Essig` and `add v1 Essig` works.
///
/// French broke that. I18N-10 gave `[material]` its 132 French display
/// names, so the shelf reads `eau de Javel 5%` — and the parser refused
/// it, because input resolves through this alias map and the map had no
/// French in it. A shelf you cannot type from is worse than an
/// untranslated one: it shows the learner a name and then denies it.
///
/// So the aliases are DERIVED from the catalogue rather than restated
/// beside it. Every shipped non-English locale contributes its
/// `[material]` row as an alias, which makes the invariant structural
/// instead of a thing each translator has to remember, and means a
/// fourth language is one TOML file and no edit here — the promise the
/// rest of the i18n surface already keeps.
///
/// German is unchanged by this: its display name is already its first
/// alias, so the pass finds it present and adds nothing. That is the
/// check — if this ever moves a German array, the derivation is wrong.
/// `kerotakis_data::validate`'s own comparison, restated: collapsed
/// whitespace, lower case. Two names that normalise alike are the same
/// name as far as the registry is concerned, and only one may be listed.
fn normalise_material_name(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Whether this recipe already answers to `value`, in any language.
///
/// `validate.rs` holds every material name and alias in ONE set,
/// normalised, and refuses a duplicate — so a name the recipe already
/// has is not added again under another code.
fn claimed(recipe: &MaterialRecipe, value: &str) -> bool {
    let want = normalise_material_name(value);
    normalise_material_name(&recipe.canonical_key) == want
        || normalise_material_name(&recipe.name) == want
        || recipe
            .aliases
            .values()
            .flatten()
            .any(|alias| normalise_material_name(alias) == want)
}

fn name_every_recipe_in_every_shipped_language(document: &mut RegistryDocument) {
    for locale in Locale::available() {
        if locale.is_english() {
            continue;
        }
        let names: std::collections::BTreeMap<&str, &str> =
            locale.section("material").into_iter().collect();
        // Extra names a language wants to answer to, beside the one on
        // the shelf. German has carried two or three per bottle by hand
        // since `de_aliases` — `Essig` as well as `Haushaltsessig 5%` —
        // and French had exactly one, the shelf name, because that is all
        // the derivation produced. 272 German aliases against 126 French
        // is not a translation gap, it is a missing table.
        //
        // Comma-separated, like `[script-verb]`, so a language adds a
        // synonym by editing one file.
        let extras: std::collections::BTreeMap<&str, &str> =
            locale.section("material-alias").into_iter().collect();
        for recipe in &mut document.material_recipes {
            for extra in extras
                .get(recipe.name.as_str())
                .into_iter()
                .flat_map(|list| list.split(','))
                .map(str::trim)
                .filter(|alias| !alias.is_empty())
            {
                if !claimed(recipe, extra) {
                    recipe
                        .aliases
                        .entry(locale.code().to_string())
                        .or_default()
                        .push(extra.to_string());
                }
            }
            let Some(translated) = names.get(recipe.name.as_str()) else {
                continue;
            };
            // A name this recipe already answers to, in any language, is
            // already typeable — and `validate.rs` holds every material
            // name and alias in ONE set, normalised to collapsed
            // whitespace and lower case, so re-listing it under `fr` is a
            // duplicate and the export is refused. Six of the 132 French
            // names are their German alias in different case
            // (`isopropanol 70%` against `Isopropanol 70%`), and four are
            // the word both languages use: `cola`, `papier`, `ananas`,
            // `levain`.
            //
            // A collision with a DIFFERENT recipe is deliberately not
            // skipped here. That one is a translation defect — a shelf
            // name that resolves to another bottle — and it should fail
            // the export loudly rather than be dropped into silence.
            if claimed(recipe, translated) {
                continue;
            }
            recipe
                .aliases
                .entry(locale.code().to_string())
                .or_default()
                .push((*translated).to_string());
        }
    }
}
