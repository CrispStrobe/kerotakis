//! Material recipe definitions (batch 1 of 4).

use super::*;

pub(super) fn recipes() -> Vec<MaterialRecipe> {
    vec![
        MaterialRecipe {
            id: "household/isopropanol-70-percent-vv".to_string(),
            version: 1,
            canonical_key: "isopropanol_70_percent".to_string(),
            name: "70% isopropanol".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec![
                        "rubbing alcohol 70%".to_string(),
                        "isopropyl alcohol 70%".to_string(),
                        "rubbing_alcohol_70%".to_string(),
                    ],
                ),
                (
                    "de".to_string(),
                    vec![
                        "Isopropanol 70%".to_string(),
                        "Isopropylalkohol 70%".to_string(),
                        "Isopropanol_70%".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::VolumeFraction,
            bulk_density: None,
            components: vec![component("isopropanol", 0.70), component("water", 0.30)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("70% v/v isopropanol in water at room temperature".to_string()),
            lot_assumptions: vec![
                "component volumes use the explicit runtime additive-volume teaching approximation; real mixing contracts slightly".to_string(),
                "denaturants, fragrance and brand-specific additives are not represented".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Curated,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/chlorine-bleach-5-percent".to_string(),
            version: 1,
            canonical_key: "chlorine_bleach_5_percent".to_string(),
            name: "5% chlorine bleach".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["household bleach".to_string(), "bleach_5%".to_string()],
                ),
                (
                    "de".to_string(),
                    vec![
                        "Chlorreiniger 5%".to_string(),
                        "Chlorbleiche 5%".to_string(),
                        "Chlorreiniger_5%".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.08)),
            components: vec![component("NaOCl", 0.05), component("water", 0.95)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("5% w/w sodium-hypochlorite teaching solution".to_string()),
            lot_assumptions: vec![
                "stabilisers, sodium chloride and brand-specific additives are not resolved in v1".to_string(),
                "never mix real bleach with acids or ammonia cleaners".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/ammonia-cleaner-5-percent".to_string(),
            version: 1,
            canonical_key: "ammonia_cleaner_5_percent".to_string(),
            name: "5% ammonia cleaner".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["household ammonia".to_string(), "ammonia_cleaner_5%".to_string()],
                ),
                (
                    "de".to_string(),
                    vec![
                        "Ammoniakreiniger 5%".to_string(),
                        "Salmiakgeist 5%".to_string(),
                        "Ammoniakreiniger_5%".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.98)),
            components: vec![component("NH3", 0.05), component("water", 0.95)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("5% w/w aqueous-ammonia teaching solution".to_string()),
            lot_assumptions: vec![
                "surfactants, fragrance and brand-specific additives are not resolved in v1".to_string(),
                "never mix real ammonia cleaner with bleach".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "lab/sodium-hydroxide-solution-25-percent".to_string(),
            version: 1,
            canonical_key: "sodium_hydroxide_solution_25_percent".to_string(),
            name: "25% sodium hydroxide solution".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["sodium hydroxide solution 25%".to_string(), "caustic soda solution 25%".to_string(), "sodium_hydroxide_solution_25%".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Natronlauge 25%".to_string(), "Natronlauge_25%".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(tabulated_density(1.274, "density at 20 degrees Celsius, g/mL (relative to water at 4 C): International Critical Tables of Numerical Data, Physics, Chemistry and Technology, Vol. III (E. W. Washburn, ed.; McGraw-Hill for the National Research Council, 1928; first edition, public domain by age), 'Density - aqueous inorganic solutions', read from the page image of archive.org item international-critical-tables_1928_3, printed p. 79, table 'NaOH [BTB]', 20 C column: 1.2629 at 24 % and 1.2848 at 26 % w/w; linear interpolation to 25 % gives 1.2739, stated to 1.274")),
            components: vec![component("NaOH", 0.25), component("water", 0.75)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("25% w/w sodium hydroxide in water, the dilute lye of a school reagent bottle".to_string()),
            lot_assumptions: vec![
                "the label concentration is the composition by definition; the density is the tabulated 20 degrees Celsius value cited on the bulk-density record, read at this concentration".to_string(),
                "corrosive to skin and eyes; never mix with acids undiluted".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "lab/hydrochloric-acid-20-percent".to_string(),
            version: 1,
            canonical_key: "hydrochloric_acid_20_percent".to_string(),
            name: "20% hydrochloric acid".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["hydrochloric acid 20%".to_string(), "hydrochloric_acid_20%".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Salzsäure 20%".to_string(), "verdünnte Salzsäure 20%".to_string(), "Salzsäure_20%".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(tabulated_density(1.098, "density at 20 degrees Celsius, g/mL (relative to water at 4 C): International Critical Tables of Numerical Data, Physics, Chemistry and Technology, Vol. III (E. W. Washburn, ed.; McGraw-Hill for the National Research Council, 1928; first edition, public domain by age), 'Density - aqueous inorganic solutions', read from the page image of archive.org item international-critical-tables_1928_3, printed p. 54, table 'HCl [JAB]', 20 C column, 20 % w/w: 1.0980")),
            components: vec![component("HCl", 0.2), component("water", 0.8)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("20% w/w hydrogen chloride in water, the dilute acid of a school reagent bottle".to_string()),
            lot_assumptions: vec![
                "the label concentration is the composition by definition; the density is the tabulated 20 degrees Celsius value cited on the bulk-density record, read at this concentration".to_string(),
                "corrosive; releases hydrogen chloride fumes".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "lab/sulfuric-acid-30-percent".to_string(),
            version: 1,
            canonical_key: "sulfuric_acid_30_percent".to_string(),
            name: "30% sulfuric acid".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["sulfuric acid 30%".to_string(), "sulphuric acid 30%".to_string(), "sulfuric_acid_30%".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Schwefelsäure 30%".to_string(), "verdünnte Schwefelsäure 30%".to_string(), "Schwefelsäure_30%".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(tabulated_density(1.2185, "density at 20 degrees Celsius, g/mL (relative to water at 4 C): NBS Circular 19, 'Standard density and volumetric tables', 6th edition (Bureau of Standards, 31 October 1924; a United States Government work), https://nvlpubs.nist.gov/nistpubs/Legacy/circ/nbscircular19e6.pdf, Table 13 'Density of solutions of sulphuric acid (H2SO4) at 20 C' (calculated from Domke's table), printed p. 26, 30 % w/w: 1.21850")),
            components: vec![component("H2SO4", 0.3), component("water", 0.7)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("30% w/w sulfuric acid in water, the dilute acid of a school reagent bottle".to_string()),
            lot_assumptions: vec![
                "the label concentration is the composition by definition; the density is the tabulated 20 degrees Celsius value cited on the bulk-density record, read at this concentration".to_string(),
                "corrosive; dilute by adding acid to water, never water to acid".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "lab/ammonia-solution-24-percent".to_string(),
            version: 1,
            canonical_key: "ammonia_solution_24_percent".to_string(),
            name: "24% ammonia solution".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["ammonia solution 24%".to_string(), "aqueous ammonia 24%".to_string(), "ammonia_solution_24%".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Ammoniakwasser 24%".to_string(), "Ammoniakwasser".to_string(), "Ammoniakwasser_24%".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(tabulated_density(0.9101, "density at 20 degrees Celsius, g/mL (relative to water at 4 C): International Critical Tables of Numerical Data, Physics, Chemistry and Technology, Vol. III (E. W. Washburn, ed.; McGraw-Hill for the National Research Council, 1928; first edition, public domain by age), 'Density - aqueous inorganic solutions', read from the page image of archive.org item international-critical-tables_1928_3, printed p. 59, table 'NH3 [LJG]', 20 C column, 24 % w/w: 0.9101")),
            components: vec![component("NH3", 0.24), component("water", 0.76)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("24% w/w ammonia in water, the concentrated ammonia water of a school reagent bottle".to_string()),
            lot_assumptions: vec![
                "the label concentration is the composition by definition; the density is the tabulated 20 degrees Celsius value cited on the bulk-density record, read at this concentration".to_string(),
                "releases ammonia gas; never mix with bleach".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/sparkling-water-surrogate".to_string(),
            version: 1,
            canonical_key: "sparkling_water".to_string(),
            name: "sparkling water".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["carbonated water".to_string(), "fizzy water".to_string()],
                ),
                (
                    "de".to_string(),
                    vec![
                        "Sprudel".to_string(),
                        "Mineralwasser mit Kohlensäure".to_string(),
                        "Sprudelwasser".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.0)),
            components: vec![component("CO2", 0.006), component("water", 0.994)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("0.6% w/w CO2-in-water carbonation teaching surrogate".to_string()),
            lot_assumptions: vec![
                "dissolved minerals and brand-specific carbonation are not represented".to_string(),
                "dispensing into an open vessel lets the installed gas-liquid model decide how much CO2 escapes".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/cola-drink-surrogate".to_string(),
            version: 1,
            canonical_key: "cola_drink".to_string(),
            name: "cola drink surrogate".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec![
                        "fizzy cola".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Cola".to_string(), "Colagetränk".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.04)),
            components: vec![
                component("CO2", 0.006),
                component("H3PO4", 0.0005),
                component("water", 0.885),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.1085,
                upper: 0.1085,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![MaterialRole::LiquidColourTrace {
                srgb: [92, 52, 20],
                saturation_g_per_litre: 50.0,
            }],
            preparation: Some(
                "carbonated phosphoric-acid cola teaching surrogate; 10.85% unresolved solids and flavour blend"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "sugar or sweetener identity, caramel colour, caffeine and flavour compounds remain unresolved".to_string(),
                "this is not a nutritional or brand-specific formulation".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/mineralised-tap-water-surrogate".to_string(),
            version: 1,
            canonical_key: "tap_water".to_string(),
            name: "mineralised tap-water surrogate".to_string(),
            aliases: BTreeMap::from([
                ("en".to_string(), vec!["tap water".to_string()]),
                ("de".to_string(), vec!["Leitungswasser".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.998)),
            components: vec![
                component("CaCl2", 0.0002),
                component("MgSO4", 0.0001),
                component("NaHCO3", 0.0004),
                component("water", 0.9993),
            ],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some(
                "700 mg/kg mineralised hard-tap-water teaching surrogate".to_string(),
            ),
            lot_assumptions: vec![
                "real tap-water composition varies strongly by location, season and treatment".to_string(),
                "trace disinfectant, dissolved gases and organic matter are not represented".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/seawater-35-per-mille-surrogate".to_string(),
            version: 1,
            canonical_key: "seawater".to_string(),
            name: "3.5% seawater surrogate".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["sea water".to_string(), "salt water".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Meerwasser".to_string(), "Salzwasser".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.025)),
            components: vec![
                component("CaCl2", 0.0012),
                component("KCl", 0.0007),
                component("MgSO4", 0.0017),
                component("NaCl", 0.027),
                component("water", 0.965),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.0044,
                upper: 0.0044,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some(
                "3.5% w/w simplified seawater teaching surrogate with major installed salts"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "minor ions, alkalinity, dissolved gases and organic matter remain in the explicit unresolved fraction".to_string(),
                "this is not a recipe for biological or analytical artificial seawater".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/hydrogen-peroxide-3-percent".to_string(),
            version: 1,
            canonical_key: "hydrogen_peroxide_3_percent".to_string(),
            name: "3% hydrogen peroxide".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec![
                        "household peroxide 3%".to_string(),
                        "peroxide_3%".to_string(),
                    ],
                ),
                (
                    "de".to_string(),
                    vec![
                        "Wasserstoffperoxid 3%".to_string(),
                        "Wasserstoffperoxid_3%".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.01)),
            components: vec![component("H2O2", 0.03), component("water", 0.97)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("3% w/w aqueous solution at room temperature".to_string()),
            lot_assumptions: vec![
                "stabilisers and trace impurities are not resolved in v1".to_string()
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Curated,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/white-vinegar-5-percent".to_string(),
            version: 1,
            canonical_key: "white_vinegar_5_percent".to_string(),
            name: "5% white vinegar".to_string(),
            aliases: BTreeMap::from([
                ("en".to_string(), vec!["vinegar".to_string(), "household vinegar".to_string()]),
                (
                    "de".to_string(),
                    vec![
                        "Essig".to_string(),
                        "Haushaltsessig 5%".to_string(),
                        "Haushaltsessig_5%".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.006)),
            components: vec![component("CH3COOH", 0.05), component("water", 0.95)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("5% w/w acetic-acid teaching surrogate".to_string()),
            lot_assumptions: vec![
                "flavour compounds and brand-specific residues are not represented".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/dish-soap-surrogate".to_string(),
            version: 1,
            canonical_key: "dish_soap".to_string(),
            name: "dish soap".to_string(),
            aliases: BTreeMap::from([
                ("en".to_string(), vec!["soap".to_string(), "washing-up_liquid".to_string()]),
                (
                    "de".to_string(),
                    vec!["Spülmittel".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.03)),
            components: vec![component("water", 0.80)],
            unresolved_fraction: Some(FractionRange {
                lower: 0.20,
                upper: 0.20,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![
                MaterialRole::FoamStabilizer {
                    trapping_efficiency: 0.85,
                    gas_volume_fraction: 0.90,
                    half_life_seconds: 180.0,
                    saturation_amount: 0.4,
                },
                MaterialRole::SurfaceTensionReducer {
                    saturation_amount: 0.10,
                    max_cleared_fraction: 0.90,
                },
                MaterialRole::AqueousEmulsifier {
                    saturation_amount: 0.10,
                    max_dispersed_fraction: 0.92,
                    half_life_seconds: 300.0,
                },
            ],
            preparation: Some(
                "unbranded aqueous dish-soap teaching surrogate; surfactant blend unresolved"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "brand-specific surfactants, salts, fragrance, dye and preservatives remain in the explicit unresolved fraction".to_string(),
                "emulsification parameters are a bounded stirred classroom observable, not a universal detergent specification".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/ground-black-pepper-surrogate".to_string(),
            version: 1,
            canonical_key: "ground_black_pepper".to_string(),
            name: "ground black pepper".to_string(),
            aliases: BTreeMap::from([
                (
                    "de".to_string(),
                    vec!["Pfeffer".to_string(), "schwarzer Pfeffer".to_string()],
                ),
                ("en".to_string(), vec!["pepper".to_string(), "ground pepper".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: Vec::new(),
            unresolved_fraction: Some(FractionRange {
                lower: 1.0,
                upper: 1.0,
            }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: vec![MaterialRole::SurfaceFloater {
                saturation_amount: 0.08,
            }],
            preparation: Some(
                "dry ground black-pepper teaching surrogate for the quiet-water surface demonstration"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "plant composition, grind distribution and brand-specific wetting remain unresolved; only the reviewed floating-grain observable is modeled".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/whole-milk-surrogate".to_string(),
            version: 1,
            canonical_key: "whole_milk".to_string(),
            name: "whole milk surrogate".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec![
                        "milk".to_string(),"whole milk".to_string(), "cow's milk".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Milch".to_string(), "Vollmilch".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.03)),
            // The diffusible (serum) phase of milk, and only that. Every
            // fraction is grams per gram of milk; the mmol per 100 g each
            // one works out to is in the lot assumptions, beside where the
            // number came from. Water stays first because the expansion
            // order is the recipe order and two tests read it by index.
            components: vec![
                component("water", 0.87),
                component("K+", 0.0015),
                component("Na+", 0.00038),
                component("Ca+2", 0.0004),
                component("Cl-", 0.001064),
                component("H2PO4-", 0.0010669),
                component("C6H5O7-3", 0.0017397),
                component("octacalcium_phosphate", 0.0018345),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.122_014_9,
                upper: 0.122_014_9,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![
                MaterialRole::OpaqueLiquidColloid {
                    srgb: [248, 247, 240],
                    opacity_saturation_g_per_litre: 60.0,
                },
                MaterialRole::AcidCurdlingColloid {
                    acid_species: "CH3COOH".to_string(),
                    onset_moles_per_gram: 0.0001,
                    full_moles_per_gram: 0.0005,
                    max_curdled_fraction: 0.28,
                    max_opacity_reduction: 0.85,
                    curd_srgb: [250, 248, 230],
                },
            ],
            preparation: Some(
                "generic unflavoured whole-cow's-milk teaching surrogate: 87% water plus the diffusible mineral buffer of milk serum - potassium, sodium, chloride, the soluble share of the calcium, inorganic phosphate and citrate - with casein, milk fat, lactose and the colloidal calcium phosphate conserved together as unresolved milk solids"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "the water fraction is unchanged at the previously reviewed 0.87. USDA FoodData Central 746782 (Foundation Foods, 'Milk, whole, 3.25% milkfat, with added vitamin D', published 2019-12-16, CC0, retrieved 2026-09-05) reports 88.1 g of water per 100 g; moving the water fraction is a separate decision from resolving the minerals and is deliberately not made here. Milk fat, casein and whey protein, lactose and natural variation remain together as conserved unresolved milk solids rather than fictional molecules".to_string(),
                "THE MINERAL BUFFER IS MILK'S DIFFUSIBLE (SERUM) PHASE PLUS THE LITTLE THE SOLVER LAYS BACK DOWN. It was the diffusible phase and only that while nothing could precipitate, because a colloid is not a solution; the registry now holds hydroxylapatite, beta-tricalcium phosphate and octacalcium phosphate, so the aqueous tail can take a calcium phosphate out of this glass itself, and the calcium booked below is a little more than the diffusible share with the solver deciding how much of it stays dissolved. Per 100 g of milk: sodium 38.0 mg (1.65 mmol) and potassium 150.0 mg (3.84 mmol) are FDC 746782's analytical values entered whole, both being essentially fully diffusible in milk; chloride is 106.4 mg (3.00 mmol, about 30 mmol/kg), which FoodData Central does not report at all and which is cited in the next assumption; citrate is 174.0 mg (0.92 mmol, about 9.2 mmol/kg) entered as the citrate ion C6H5O7-3, which is what nearly nine tenths of milk's citrate actually is at pH 6.7 and is also the key the aqueous tail books dissolved citrate back into; and diffusible inorganic phosphate is 1.10 mmol entered as H2PO4-, which is 34.1 mg of phosphorus out of FDC's 101 mg of total P - the roughly one third of milk's phosphorus that is both inorganic and in the serum, the rest being colloidal or esterified onto casein and therefore not a solute".to_string(),
                "CHLORIDE AND CITRATE ARE NOT IN THE FOODDATA CENTRAL ENTRY, and they come from Gaucheron F. (2005), 'The minerals of milk', Reproduction Nutrition Development 45:473-483, Table I, read open-access at rnd.edpsciences.org on 2026-09-05: chloride 772 to 1207 mg per kg of milk (22 to 34 mmol/kg) and citrate 7 to 11 mmol/kg. This recipe books 1064 mg/kg of chloride (30.0 mmol/kg) and 9.2 mmol/kg of citrate, each near the middle of its range. The molar figure is the primary one for the citrate: Gaucheron's mass column is that molar range multiplied by 189, the citrate ion's molar mass, which is also the species this recipe books, so 9.2 mmol/kg is 174 mg per 100 g. These are single figures from a paper, cited - not a redistributed dataset. The same paper's Table II gives bulk skim milk pH 6.72, which is the number this recipe's buffer is set against".to_string(),
                "CALCIUM IS THE ONE CONSTRAINED NUMBER HERE, and it says so rather than hiding among the sourced ones. 40.0 mg per 100 g (0.998 mmol) is 32.5% of FDC 746782's 123 mg of total calcium. It was 34.8 mg (28.3%) while nothing in this lab could precipitate a calcium phosphate, and it moved when three of them entered the registry, because the number stopped meaning the same thing: it used to BE the diffusible calcium, entered whole and left dissolved, and it is now the calcium that goes into the glass before the solver has spoken. The solver lays about 30% of it back down as octacalcium phosphate, so what a meter dipped into this milk sees is 8.1 mmol per kg of water - 28.3 mg per 100 g, or 23.0% of the total. Le Graet Y. and Brule G. (1993), 'Les equilibres mineraux du lait: influence du pH et de la force ionique', Lait 73:51-60, read open-access at lait.dairy-journal.org on 2026-09-05, measured 27% of total calcium soluble at pH 6.6 in unmodified milk and 29 to 35% under raised ionic strength; ultracentrifugal serum measurements put it nearer a third. BOTH FIGURES SIT INSIDE THAT BAND, the 32.5% booked and the 23.0% computed, and 32.5% is also the value at which the equilibrated milk lands back on the pH the recipe computed before it could precipitate anything - 6.56, against Gaucheron's measured 6.72 for bulk skim milk. The band is what makes the choice defensible and the pH is what fixes it inside the band, so a reviewer should read this as a constrained parameter rather than as a transcription. The reason one number has to be constrained at all is the assumption two below".to_string(),
                "THE COLLOIDAL CALCIUM PHOSPHATE IS BOOKED, AND IT IS BOOKED FROM THE PHOSPHORUS RATHER THAN FROM THE CALCIUM. 183.45 mg per 100 g of octacalcium phosphate, Ca4H(PO4)3:3H2O - 0.3667 mmol of the database's half formula unit, carrying 1.100 mmol of phosphorus (34.1 mg, the same mass as the diffusible inorganic share above) and 1.467 mmol of calcium (58.8 mg). It enters as a SOLID, so it changes nothing about fresh milk and that is not a coincidence: the serum is already at this phase's saturation, so adding more of the solid moves no dissolved amount at all. Measured, the pH is 6.5636 with it and 6.5636 without, the ionic strength 0.07412 either way, and the serum the solver hands back is unchanged at Ca 8.1 and inorganic phosphate 10.1 mmol per kg of water. What it changes is what happens when acid arrives, which is the whole point: the solid dissolves and takes five protons per formula unit with it, which is what milk's colloidal calcium phosphate really does between pH 6.6 and about 4.9. WHY THE PHOSPHORUS AND NOT THE CALCIUM, because the two budgets do not agree and the disagreement is the size of the defect being repaired. FDC 746782 gives 101 mg of total P per 100 g; the 34.1 mg booked as diffusible inorganic leaves 66.9 mg, which is colloidal inorganic phosphate plus what is esterified onto casein and onto the phospholipids. The assumption above already calls the diffusible share 'roughly one third' of the total, and the colloidal inorganic third is the same size, so 34.1 mg of it is booked here and the last third is left where it is. Booking the MINERAL from the colloidal CALCIUM instead - the 83 mg that FDC's 123 mg leaves once the 40 mg diffusible share is taken out, which is about 280 mg of octacalcium phosphate - assumes all of milk's colloidal calcium is in the mineral, and it is not: part of it is bound directly to casein's phosphoserine and carboxyl groups and is not a phosphate phase at all. THE TWO READINGS ARE 40% APART AND LAND 0.47 OF A pH UNIT APART at a yoghurt's acidity - 4.60 on the phosphorus budget against 5.07 on the calcium one - which is the same size as the error this addition repairs. Neither is a citation for the quantity that actually decides it, which is how much phosphate the colloid releases between pH 6.6 and 4.6; that is a titration curve, it is the same one casein's half is waiting on, and Salaun 2005 is behind a 403. WHAT IS LEFT UNBOOKED, so the budgets can be checked: 24.2 mg of calcium (0.60 mmol, 19.7% of the total) that real milk carries bound directly to casein, and 32.9 mg of phosphorus (1.06 mmol) that is esterified onto casein or carried by the phospholipids. Neither is a solute and neither is modelled".to_string(),
                "WHAT IS IN THE GLASS AS A SOLID, AND WHAT STILL IS NOT. 100 mL of this recipe holds 226.6 mg of octacalcium phosphate: the 189 mg the recipe now books as colloidal calcium phosphate, plus about 37 mg the solver lays down itself out of the serum it was handed. That is the right phase - octacalcium phosphate is what a near-neutral calcium phosphate solution actually gives at bench temperature, and it is the family milk's own colloidal calcium phosphate and the first mineral of bone belong to. IT IS STILL NOT A MODEL OF THE MICELLE. Real milk carries roughly two thirds to three quarters of its calcium in the casein micelle, of the order of 2.2 mmol or 90 mg per 100 g; this holds 1.75 mmol of calcium as the mineral, and the calcium that is bound directly to casein rather than to a phosphate is absent, because the micelle structure and bound calcium are not modelled. What was true before this and is still true is the reason the rest cannot simply be added: booking more free calcium with no polyanion to balance it drives this ion set past pH 9 before any solid forms. Booking it as a SOLID is what made this addition possible at all - a charge-neutral mineral disturbs nothing until acid comes for it. HYDROXYLAPATITE IS THE STABLE PHASE AND IS DELIBERATELY WITHHELD, by a kinetic floor on its own registry row, and the aqueous tail says so out loud on every vessel of this milk: fresh milk serum really is about eight log units supersaturated against apatite and really does not precipitate it, because the micelle holds its calcium phosphate as stabilised nanoclusters. Letting it precipitate here would take the milk to pH 5.7 and strip 58% of the calcium out of the serum, which is a beaker with no milk protein in it rather than a beaker of milk".to_string(),
                "CASEIN CURDS ARE NOW MODELLED AS A SEPARATE SOLID FOR THE ACID-CURDLING LESSON, BUT CASEIN'S OWN ACID-BASE BUFFERING IS STILL ABSENT, which is now the largest single thing this recipe does not claim, and the one a reader is most likely to stop checking. In real milk the casein micelle is a polyanion carrying of the order of 10 mmol/kg of negative charge at pH 6.7 and holding a matching share of the serum's cations; Kim et al. 2018, quoting Salaun 2005, rank the caseins at about 35% of milk's buffer capacity, second only to the soluble minerals. None of that buffering is here. Had every diffusible cation milk actually carries been booked as a free ion with no polyanion to balance it, this recipe would have sat near pH 7.4 rather than 6.7. What is booked instead is the ion set that balances, plus the colloidal calcium phosphate as a solid. THE ADDITION OF THAT COLLOID DOES NOT MAKE THIS RECIPE'S ACIDIFIED pH TRUSTWORTHY, and the number it now reads is exactly why the warning has to be louder rather than quieter: with the acid a cited yoghurt carries, this beaker reads pH 4.60 where that yoghurt measured 4.6, and it read 3.94 before. That agreement is not a validated buffer. The modelled colloid is exhausted at very nearly that acidity - the dose curve reads 5.21 at three quarters of the acid with 4% of the solid left, then 4.60 with none - so past it this beaker has nothing left at all, where a real one still has casein's carboxyl groups titrating. Above pH 5 the buffer that matters is the one that is here; below it, the buffer that matters is the one that is not".to_string(),
                "CONSEQUENCE FOR AN ACIDIFICATION, stated because it is what this buffer will be used for. The serum phosphate and citrate are real and carry real buffer capacity, and having them is the whole difference between milk that models as water and milk that has a pH at all; the colloidal calcium phosphate added on 2026-09-18 is the second half of that and carries most of what moves between pH 6.6 and 5. Casein's own buffering share is still missing. A computed acidified pH from this recipe was a LOWER BOUND while only the serum was here; it is no longer safely one in either direction, because how much colloid to book is uncertain by 40% and that is 0.47 of a unit at a yoghurt's acidity. Above pH 5 it should be read as a real buffer with a stated uncertainty; below pH 5, where the colloid is spent and casein's carboxyl groups would be doing the work, it is a lower bound again and a worse one than before, because nothing is left to resist. The aqueous tail says so on the wire, on every vessel of this milk it acidifies".to_string(),
                "the buffer is booked as BARE IONS rather than as weighed salts, which is a first for a recipe in this registry and is deliberate twice over: milk serum is an ion mixture and not a set of salts anybody dissolved, and these six keys are exactly the ones the aqueous tail books its own solved element totals back into, so a vessel that has been through a solve and a vessel that has just been poured hold the same species. As written the set carries a net +0.62 mmol of charge per 100 g - it was +0.37 before the calcium moved - and that is not a rounding error either. Part of it is the second proton the phosphate gives up on its way to about 29% HPO4-2, which is where the solver puts it at the pH this milk lands on, and the rest is carried by ion pairing and by the small calcium phosphate that comes out. Nor is it a claim that milk carries a net charge: 0.62 mmol per 100 g is about 7 meq per kg of milk, which is the order of the negative charge the casein polyanion would have carried, and casein micelle charge is not modelled".to_string(),
                "THE BOOKED SERUM AGAINST THE MEASURED ONE, which is the check on the whole set. Per kg of water this recipe books K 44, Na 19, Ca 11.5, Cl 34.5, inorganic phosphate 12.6 and citrate 10.6 mmol, and once the octacalcium phosphate has come out the serum the solver hands back carries Ca 8.1 and inorganic phosphate 10.1. The milk diffusate of Holt, Dalgleish and Jenness (1981), Anal. Biochem. 113:154-163, carries Ca 10.2, Na 22.0, K 38.0, inorganic phosphate 12.4, Cl 32.3, citrate 9.4 and sulfate 1.2 mmol/kg water at pH 6.70 and ionic strength 0.073 - THAT 1981 PAPER WAS NOT OPENED and is cited SECONDARY, through Gaucheron 2005 Table IV and through R. Gao, 'Ion Speciation in Milk-like Systems', PhD thesis, Wageningen University 2010, which reprint it and agree to the last digit. Gao's own ultracentrifugal serum (Chapter 6 Table 3, n = 10, mmol/kg water) carries serum Ca 10.6, K 47.4, Na 21.0, Cl 37.4, inorganic phosphate 11.3 and citrate 10.9 - MEASURED ON RECONSTITUTED LOW-HEAT SKIM MILK POWDER rather than on fresh whole milk, which is why it is a corroborating spread and not the source of any number here. Every ion this recipe books is inside that spread; the two the solver moves, calcium and phosphate, come back about a fifth below it, which is the direction a model carrying no casein colloid should err in".to_string(),
                "magnesium, sulfate, the serum ester phosphate and the dissolved carbon dioxide of fresh milk are deliberately not booked, and THE TWO OMISSIONS VERY NEARLY CANCEL, which is worth stating because a reviewer who restores one of them alone will watch the pH move. Leaving magnesium out removes about 7 meq per kg of water from the cation side; leaving the minor serum anions out removes about 9 meq from the anion side. That near-cancellation is why the booked set balances at a calcium share the literature measures rather than at one invented for the purpose. None of the four buffers anywhere near pH 6.7, so what they cost the pH meter is only the charge, and the charge is what has been accounted for".to_string(),
                "1.03 g/mL and 60 g/L full-opacity are explicit room-temperature visual geometry parameters, not product specifications".to_string(),
                "acid curdling is a bounded dose response calibrated to the familiar milk-and-vinegar classroom ratio; its 28% aggregate-solids ceiling separates estimated curd solids from wet-curd yield and its opacity response is independent".to_string(),
                "detergent-driven colour motion is a bounded surface-state response; spoilage and fermentation require separate state transitions".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/dry-yeast-catalase-surrogate".to_string(),
            version: 1,
            canonical_key: "dry_yeast".to_string(),
            name: "dry yeast".to_string(),
            aliases: BTreeMap::from([
                ("en".to_string(), vec!["yeast".to_string(), "baker's_yeast".to_string()]),
                (
                    "de".to_string(),
                    vec!["Hefe".to_string(), "Trockenhefe".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("catalase", 0.000_001)],
            unresolved_fraction: Some(FractionRange {
                lower: 0.999_999,
                upper: 0.999_999,
            }),
            physical_form: MaterialPhysicalForm::Granules,
            roles: vec![MaterialRole::FermentationCulture {
                reference_rate_per_second_per_gram_per_litre: 0.000_008_48,
                optimum_temperature_k: 308.15,
                temperature_width_k: 18.0,
                requires_hydration: true,
                metabolism: CultureMetabolism::Alcoholic,
                rate_evidence: fitted_rate(
                    "fitted 2026-09-16 so that one gram of this yeast in one litre of 100 g/L sucrose at 30 degC gives up 1.5 g of ethanol in the first hour - the wild-type maximum specific ethanol production rate of Pagliardini et al. 2013, Microb Cell Fact 12:29, doi:10.1186/1475-2859-12-29. An UPPER BOUND and not a best estimate: that rate belongs to a laboratory strain growing in mineral medium in a fermenter, and a gram of active dry yeast is not a gram of viable cells. One point; the shape of the curve through it is not claimed",
                ),
            }],
            preparation: Some(
                "dry baker's yeast represented as a catalase activity proxy; hydrate with warm water in the experiment"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "enzyme activity varies strongly by brand and age; the bounded hydration ramp is a teaching surrogate, not a universal activity per gram".to_string(),
                "THE SUCROSE-FERMENTATION RATE IS FITTED AS OF 2026-09-16 AND IS NO LONGER AN EDITORIAL CLASSROOM TIMESCALE. 0.00000848 PER SECOND PER GRAM OF YEAST PER LITRE of liquid at the declared 35 degC optimum is what makes this engine give up 1.5 g of ethanol in the first hour from one gram of yeast in one litre of 100 g/L sucrose at 30 degC, which is the wild-type maximum specific ethanol production rate of Pagliardini et al. 2013 (Microbial Cell Factories 12:29, doi:10.1186/1475-2859-12-29, read open-access on 2026-09-16). It replaces 0.0002 and is 23.6 times smaller. The visible difference: the classroom fair-test lesson used to take 58.6% of its sucrose in ten minutes, which is 1.7 litres of carbon dioxide out of a 100 mL beaker, and now takes 3.7%, which is about 105 mL and is a balloon. IT IS AN UPPER BOUND AND NOT A BEST ESTIMATE, twice over: the cited rate is a maximum for a laboratory strain growing in mineral medium in a fed-batch fermenter rather than for rehydrated supermarket yeast in cold sugar water, and one gram of active dry yeast is taken as one gram of dry cell weight when some of that gram is neither cell nor viable. Both approximations push the same way, so this bench still ferments faster than a kitchen does. WHAT THE FIT DOES NOT BUY, and none of it is new: this rate law is first order in the culture and first order in the substrate, and the real ones are neither - the organisms GROW, so a real rate rises with time, and their sugar uptake is saturated, so a real rate does not fall as the sugar does. There is no lag phase, no inhibition by what the culture itself makes and therefore NO STOP, so a long enough wait converts every last molecule of substrate. One published point is matched; the curve through it is not claimed. See the kerotakis/fermentation-rate-calibration-v1 source for the arithmetic and for the five things it does not buy. Strain growth, oxygen switching, inhibition and secondary metabolites remain unresolved, AND SO DOES THE HYDRATION RAMP BESIDE THIS LINE, whose time constant is six seconds at room temperature where a real dry yeast wants ten to fifteen minutes - that is a separate unfitted number and it is recorded here rather than folded into the rate".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/fresh-compressed-yeast-surrogate".to_string(),
            version: 1,
            canonical_key: "fresh_yeast".to_string(),
            name: "fresh compressed yeast".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["fresh yeast".to_string(), "compressed yeast".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Frischhefe".to_string(), "Presshefe".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("water", 0.70), component("catalase", 0.000_000_3)],
            unresolved_fraction: Some(FractionRange {
                lower: 0.299_999_7,
                upper: 0.299_999_7,
            }),
            physical_form: MaterialPhysicalForm::Other {
                description: "moist compressed block".to_string(),
            },
            roles: vec![MaterialRole::FermentationCulture {
                reference_rate_per_second_per_gram_per_litre: 0.000_008_48,
                optimum_temperature_k: 308.15,
                temperature_width_k: 18.0,
                requires_hydration: false,
                metabolism: CultureMetabolism::Alcoholic,
                rate_evidence: fitted_rate(
                    "the dry-yeast fit of Pagliardini et al. 2013 (Microb Cell Fact 12:29, doi:10.1186/1475-2859-12-29). The constant is shared per gram of CONSERVED SOLIDS, which the engine enforces on its own: this recipe resolves its 70% water into the vessel, so a gram of it presents 0.3 g to the rate where a gram of dry yeast presents 1.0",
                ),
            }],
            preparation: Some(
                "fresh compressed baker's-yeast surrogate; already hydrated and scaled to 30% solids"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "70% water and 30% solids follow compressed-yeast technical guidance".to_string(),
                "catalase activity is scaled from the dry-yeast teaching surrogate by dry solids; strain, age, storage and brand variation remain unresolved".to_string(),
                "THE SUCROSE-FERMENTATION RATE IS FITTED AS OF 2026-09-16 AND IS NO LONGER AN EDITORIAL CLASSROOM TIMESCALE. It is the dry-yeast constant, 0.00000848 PER SECOND PER GRAM PER LITRE at the declared 35 degC optimum, fitted to the wild-type maximum specific ethanol production rate of Pagliardini et al. 2013 (Microbial Cell Factories 12:29, doi:10.1186/1475-2859-12-29) and 23.6 times smaller than the 0.0002 it replaces. IT IS SHARED PER GRAM OF DRY SOLIDS AND THE SHARING IS STRUCTURAL RATHER THAN STATED. The engine charges the rate with the grams of this material that stay UNRESOLVED, and this recipe's water is resolved into the vessel's own water, so a gram of it presents 0.3 g to the rate where a gram of dry yeast presents very nearly 1.0 - the same scaling by dry solids the catalase composition carries explicitly. The two halves of this recipe therefore agree about what a gram of it is, which is worth writing down because nothing in the role says so and the mechanism is easy to read the wrong way round. WHAT THE FIT DOES NOT BUY, and none of it is new: this rate law is first order in the culture and first order in the substrate, and the real ones are neither - the organisms GROW, so a real rate rises with time, and their sugar uptake is saturated, so a real rate does not fall as the sugar does. There is no lag phase, no inhibition by what the culture itself makes and therefore NO STOP, so a long enough wait converts every last molecule of substrate. One published point is matched; the curve through it is not claimed. See the kerotakis/fermentation-rate-calibration-v1 source for the arithmetic and for the five things it does not buy. Strain growth, oxygen switching, inhibition and secondary metabolites remain unresolved".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/granulated-table-sugar".to_string(),
            version: 1,
            canonical_key: "table_sugar".to_string(),
            name: "granulated table sugar".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec![
                        "sugar".to_string(),"table sugar".to_string(), "granulated sugar".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Haushaltszucker".to_string(), "Kristallzucker".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("sucrose", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Granules,
            roles: Vec::new(),
            preparation: Some("pure crystalline sucrose teaching surrogate".to_string()),
            lot_assumptions: vec![
                "moisture, invert sugar, anti-caking agents and source-crop residues are omitted"
                    .to_string(),
                "bare sugar/Zucker remains unclaimed because glucose, fructose and mixed sugars are distinct materials"
                    .to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Curated,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/vegetable-oil-surrogate".to_string(),
            version: 1,
            canonical_key: "vegetable_oil".to_string(),
            name: "vegetable oil".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec![
                        "oil".to_string(),"cooking oil".to_string(), "plant oil".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Pflanzenöl".to_string(), "Speiseöl".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.92)),
            components: Vec::new(),
            unresolved_fraction: Some(FractionRange {
                lower: 1.0,
                upper: 1.0,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![MaterialRole::AqueousImmiscibleLiquid {
                srgb: [238, 218, 112],
                colour_word: "pale yellow".to_string(),
            }],
            preparation: Some(
                "generic room-temperature vegetable-oil teaching surrogate".to_string(),
            ),
            lot_assumptions: vec![
                "the oil remains a conserved unresolved triglyceride mixture; crop, refining, age, additives and brand are not guessed".to_string(),
                "0.92 g/mL is an explicit representative geometry parameter, not a product specification".to_string(),
                "the bounded role supports an upper oil layer on water; emulsions, oxidation, hydrolysis and combustion remain unmodelled".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/baking-soda".to_string(),
            version: 1,
            canonical_key: "baking_soda".to_string(),
            name: "baking soda".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec![
                        "bicarb".to_string(),"bicarbonate of soda".to_string(), "sodium bicarbonate".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Natron".to_string(), "Speisesoda".to_string(), "Backnatron".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("NaHCO3", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("pure sodium-bicarbonate teaching surrogate".to_string()),
            lot_assumptions: vec![
                "anti-caking agents and moisture in retail products are omitted".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Curated,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/heat-activated-baking-powder-surrogate".to_string(),
            version: 1,
            canonical_key: "baking_powder".to_string(),
            name: "heat-activated baking powder surrogate".to_string(),
            aliases: BTreeMap::from([
                (
                    "en".to_string(),
                    vec!["baking powder".to_string()],
                ),
                (
                    "de".to_string(),
                    vec!["Backpulver".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![
                component("NaHCO3", 0.25),
                component("starch", 0.25),
                // Baking powder carries an acid-reacting ingredient; citric
                // acid is the reviewed teaching surrogate for that blend.
                component("citric_acid", 0.20),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.30,
                upper: 0.30,
            }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some(
                "baking-powder teaching surrogate with 25% sodium bicarbonate, 25% starch, 20% citric-acid surrogate and 30% unresolved acid-salt blend"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "the acid-reacting ingredient is represented by citric acid so the powder can neutralise carbonate and acidify litmus; this is a surrogate for monocalcium phosphate, cream of tartar or SAPP, not their exact pKa or rate".to_string(),
                "heating still uses the installed bicarbonate decomposition route".to_string(),
                "this is not a formulation or substitution recommendation for food".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/washing-soda".to_string(),
            version: 1,
            canonical_key: "washing_soda".to_string(),
            name: "washing soda".to_string(),
            aliases: BTreeMap::from([
                ("en".to_string(), vec!["soda ash".to_string(), "sodium carbonate".to_string(), "sodium_carbonate".to_string()]),
                (
                    "de".to_string(),
                    vec!["Waschsoda".to_string(), "Reine Soda".to_string(), "Natriumcarbonat".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("Na2CO3", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("anhydrous sodium-carbonate teaching surrogate".to_string()),
            lot_assumptions: vec![
                "hydrated crystal soda and brand-specific additives are not represented".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Curated,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/cornstarch".to_string(),
            version: 1,
            canonical_key: "corn_starch".to_string(),
            name: "cornstarch".to_string(),
            aliases: BTreeMap::from([
                ("en".to_string(), vec!["corn starch".to_string()]),
                (
                    "de".to_string(),
                    vec!["Speisestärke".to_string(), "Maisstärke".to_string(), "Staerke".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("starch", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry purified-starch teaching surrogate".to_string()),
            lot_assumptions: vec![
                "botanical source, moisture, lipids and protein traces are omitted".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/potato-starch".to_string(),
            version: 1,
            canonical_key: "potato_starch".to_string(),
            name: "potato starch".to_string(),
            aliases: BTreeMap::from([("de".to_string(), vec!["Kartoffelstärke".to_string()])]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("starch", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry isolated potato-starch teaching surrogate".to_string()),
            lot_assumptions: vec!["moisture, lipids and protein traces are omitted; the plant source is named and selects its measured digestibility row".to_string()],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/pea-starch".to_string(),
            version: 1,
            canonical_key: "pea_starch".to_string(),
            name: "pea starch".to_string(),
            aliases: BTreeMap::from([("de".to_string(), vec!["Erbsenstärke".to_string()])]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("starch", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry isolated pea-starch teaching surrogate".to_string()),
            lot_assumptions: vec!["moisture, lipids and protein traces are omitted; the plant source is named and selects its measured digestibility row".to_string()],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/wheat-starch".to_string(),
            version: 1,
            canonical_key: "wheat_starch".to_string(),
            name: "wheat starch".to_string(),
            aliases: BTreeMap::from([("de".to_string(), vec!["Weizenstärke".to_string()])]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("starch", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry isolated wheat-starch teaching surrogate".to_string()),
            lot_assumptions: vec!["moisture, lipids and protein traces are omitted; the plant source is named and selects its measured digestibility row".to_string()],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/rice-starch".to_string(),
            version: 1,
            canonical_key: "rice_starch".to_string(),
            name: "rice starch".to_string(),
            aliases: BTreeMap::from([("de".to_string(), vec!["Reisstärke".to_string()])]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("starch", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry isolated rice-starch teaching surrogate".to_string()),
            lot_assumptions: vec!["moisture, lipids and protein traces are omitted; the plant source is named and selects its measured digestibility row".to_string()],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/green-banana-starch".to_string(),
            version: 1,
            canonical_key: "green_banana_starch".to_string(),
            name: "green banana starch".to_string(),
            aliases: BTreeMap::from([("de".to_string(), vec!["Stärke aus grünen Bananen".to_string()])]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("starch", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry starch isolated from unripe banana flesh, teaching surrogate".to_string()),
            lot_assumptions: vec!["moisture, lipids and protein traces are omitted; the plant source is named and selects its measured digestibility row".to_string()],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/sweet-potato-starch".to_string(),
            version: 1,
            canonical_key: "sweet_potato_starch".to_string(),
            name: "sweet potato starch".to_string(),
            aliases: BTreeMap::from([("de".to_string(), vec!["Süßkartoffelstärke".to_string()])]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("starch", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry isolated sweet-potato-starch teaching surrogate".to_string()),
            lot_assumptions: vec!["moisture, lipids and protein traces are omitted; the plant source is named and selects its measured digestibility row".to_string()],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "school/lugol-solution-1-percent".to_string(),
            version: 1,
            canonical_key: "lugol_solution_1_percent".to_string(),
            name: "1% Lugol iodine solution".to_string(),
            aliases: BTreeMap::from([
                (
                    "de".to_string(),
                    vec![
                        "Lugolsche Lösung 1%".to_string(),
                        "Lugol-Lösung 1%".to_string(),
                        "Lugol-Lösung_1%".to_string(),
                        "Iod-Kaliumiodid-Lösung 1%".to_string(),
                    ],
                ),
                (
                    "en".to_string(),
                    vec!["dilute Lugol solution".to_string(), "Lugol 1%".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.02)),
            components: vec![
                component("I2", 0.01),
                component("KI", 0.02),
                component("water", 0.97),
            ],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some(
                "dilute school-test surrogate: 1% w/w iodine and 2% w/w potassium iodide in water"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "iodide-assisted iodine solubilisation is represented with retained KI and aqueous I2 bookkeeping; individual I3-/polyiodide equilibria are not resolved".to_string(),
                "the starch-complex optical response is calibrated to the broad literature band near 600-650 nm; starch source, amylose fraction, chain length and temperature shift its colour and intensity".to_string(),
                "this is a laboratory test reagent model, not a food or medical product".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/liquid-hand-soap-surrogate".to_string(),
            version: 1,
            canonical_key: "liquid_hand_soap".to_string(),
            name: "liquid hand soap".to_string(),
            aliases: BTreeMap::from([
                ("en".to_string(), vec!["hand wash".to_string()]),
                (
                    "de".to_string(),
                    vec![
                        "Flüssigseife".to_string(),
                        "Fluessigseife".to_string(),
                        "flüssige Seife".to_string(),
                        "Handseife".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.03)),
            components: vec![component("water", 0.75)],
            unresolved_fraction: Some(FractionRange {
                lower: 0.25,
                upper: 0.25,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![
                MaterialRole::FoamStabilizer {
                    trapping_efficiency: 0.75,
                    gas_volume_fraction: 0.88,
                    half_life_seconds: 120.0,
                    saturation_amount: 0.5,
                },
                MaterialRole::SurfaceTensionReducer {
                    saturation_amount: 0.10,
                    max_cleared_fraction: 0.80,
                },
            ],
            preparation: Some(
                "unbranded aqueous liquid-hand-soap teaching surrogate; surfactant blend unresolved"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "bar soap is a different material; brand-specific surfactants, moisturisers, salts, fragrance, dye and preservatives remain unresolved".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        transparent_colour(
            "household/food-colour-red-betanin",
            "food_colour_red",
            "red food colouring",
            "betanin",
            0.001,
            "dropper solution",
            &["rote Lebensmittelfarbe", "Lebensmittelfarbe_rot"],
            &["red food color", "red_food_colouring", "red_food_color"],
        ),
        transparent_colour(
            "household/food-colour-yellow-curcumin",
            "food_colour_yellow",
            "yellow food colouring",
            "curcumin",
            0.001,
            "dropper solution",
            &["gelbe Lebensmittelfarbe", "Lebensmittelfarbe_gelb"],
            &["yellow food color", "yellow_food_colouring", "yellow_food_color"],
        ),
        transparent_colour(
            "household/food-colour-blue-indigo-carmine",
            "food_colour_blue",
            "blue food colouring",
            "indigo_carmine",
            0.001,
            "dropper solution",
            &["blaue Lebensmittelfarbe", "Lebensmittelfarbe_blau"],
            &["blue food color", "blue_food_colouring", "blue_food_color"],
        ),
        transparent_colour(
            "school/watercolor-red-betanin",
            "watercolour_red",
            "red watercolor",
            "betanin",
            0.0002,
            "wash",
            &["rote Wasserfarbe", "Wasserfarbe_rot"],
            &["red watercolour", "watercolor_red", "red_watercolor", "red_watercolour"],
        ),
        reviewed_wash_v2(transparent_colour(
            "school/watercolor-yellow-curcumin",
            "watercolour_yellow",
            "yellow watercolor",
            "curcumin",
            0.00002,
            "wash",
            &["gelbe Wasserfarbe", "Wasserfarbe_gelb"],
            &["yellow watercolour", "watercolor_yellow", "yellow_watercolor", "yellow_watercolour"],
        )),
        reviewed_wash_v2(transparent_colour(
            "school/watercolor-blue-indigo-carmine",
            "watercolour_blue",
            "blue watercolor",
            "indigo_carmine",
            0.00002,
            "wash",
            &["blaue Wasserfarbe", "Wasserfarbe_blau"],
            &["blue watercolour", "watercolor_blue", "blue_watercolor", "blue_watercolour"],
        )),
        acrylic_colour(
            "school/acrylic-red-surrogate",
            "acrylic_red",
            "red acrylic paint",
            pigment_bands(&[(470.0, 3.5, 65.0), (545.0, 2.0, 45.0)]),
            1.0,
            &["rote Acrylfarbe", "Acrylfarbe_rot"],
            &["red acrylic", "red_acrylic", "acrylic_paint_red"],
        ),
        acrylic_colour(
            "school/acrylic-yellow-surrogate",
            "acrylic_yellow",
            "yellow acrylic paint",
            pigment_bands(&[(440.0, 4.0, 45.0)]),
            1.0,
            &["gelbe Acrylfarbe", "Acrylfarbe_gelb"],
            &["yellow acrylic", "yellow_acrylic", "acrylic_paint_yellow"],
        ),
        acrylic_colour(
            "school/acrylic-blue-surrogate",
            "acrylic_blue",
            "blue acrylic paint",
            pigment_bands(&[(650.0, 4.0, 65.0)]),
            1.0,
            &["blaue Acrylfarbe", "Acrylfarbe_blau"],
            &["blue acrylic", "blue_acrylic", "acrylic_paint_blue"],
        ),
        acrylic_colour(
            "school/acrylic-white-surrogate",
            "acrylic_white",
            "white acrylic paint",
            vec![0.0; BAND_NM.len()],
            4.0,
            &["weiße Acrylfarbe", "weisse Acrylfarbe", "Acrylfarbe_weiss"],
            &["white acrylic", "white_acrylic", "acrylic_paint_white"],
        ),
        acrylic_colour(
            "school/acrylic-black-surrogate",
            "acrylic_black",
            "black acrylic paint",
            vec![8.0; BAND_NM.len()],
            0.2,
            &["schwarze Acrylfarbe", "Acrylfarbe_schwarz"],
            &["black acrylic", "black_acrylic", "acrylic_paint_black"],
        ),
        // K18/th-007: the cold-pack salt. A species on its own is not a
        // bottle a child can pick up, and `ammonium_nitrate` is what the
        // prompt asks for; species synonyms do not survive the export, so
        // the everyday name has to be a material like every other one.
        // aq-068: a bar of soap is not the liquid in the pump. Bar soap is
        // a fatty-acid salt and its solution is alkaline; the liquid is a
        // detergent and is not. The shelf had only the liquid.
        MaterialRecipe {
            id: "household/bar-hand-soap".to_string(),
            version: 1,
            canonical_key: "hand_soap".to_string(),
            name: "bar hand soap".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Seifenstück".to_string(), "Kernseife".to_string()]),
                ("en".to_string(), vec!["bar soap".to_string(), "soap bar".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.85)),
            components: vec![component("Na2CO3", 0.02)],
            unresolved_fraction: Some(FractionRange { lower: 0.98, upper: 0.98 }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("moulded bar".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: vec![
                MaterialRole::FoamStabilizer {
                    trapping_efficiency: 0.6,
                    gas_volume_fraction: 0.88,
                    half_life_seconds: 100.0,
                    saturation_amount: 1.0,
                },
                MaterialRole::FattySoapEquivalent {
                    moles_per_gram: 0.002,
                },
                MaterialRole::SurfaceTensionReducer {
                    saturation_amount: 0.08,
                    max_cleared_fraction: 0.80,
                },
                MaterialRole::DissolvesInWater,
            ],
            preparation: Some(
                "a bar of ordinary hand soap: the free alkali resolved, the fatty-acid salt that IS the soap conserved"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "sodium stearate and its relatives are what a soap bar is made of and none of them is an installed species, so 98% of the bar is conserved. The 2% resolved as carbonate stands for the free alkali a bar carries — it is why the solution is alkaline, and it is NOT the soap".to_string(),
                "that substitution is the reason this recipe reports a raised pH: a real bar's alkalinity comes mostly from the hydrolysis of the fatty-acid salt, which this bench cannot compute, and the carbonate is a stand-in for the effect rather than the cause. Stated because a pH that is right for the wrong reason is the defect this file keeps finding".to_string(),
                "no lathering, no soap scum with hard water, and no cleaning: the fatty-acid salt that would form the scum is exactly the part that is unresolved".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // aq-023: a laundry powder softens hard water because it carries
        // carbonate, which takes the calcium out as chalk. That is the
        // reaction the bench already computes; what was missing was the box.
        MaterialRecipe {
            id: "household/laundry-detergent-powder".to_string(),
            version: 1,
            canonical_key: "laundry_detergent".to_string(),
            name: "powdered laundry detergent".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Waschpulver".to_string(), "Waschmittel".to_string()]),
                ("en".to_string(), vec!["washing powder".to_string(), "laundry powder".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.65)),
            components: vec![component("Na2CO3", 0.30)],
            unresolved_fraction: Some(FractionRange { lower: 0.70, upper: 0.70 }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: vec![
                MaterialRole::FoamStabilizer {
                    trapping_efficiency: 0.60,
                    gas_volume_fraction: 0.85,
                    half_life_seconds: 90.0,
                    saturation_amount: 0.40,
                },
                MaterialRole::SurfaceTensionReducer {
                    saturation_amount: 0.35,
                    max_cleared_fraction: 0.85,
                },
                // Synthetic laundry builders sequester calcium hardness so
                // hard water does not leave a visible soap-scum/chalk haze.
                // 0.003 mol Ca per gram as dispensed is an editorial
                // classroom capacity matched to the recipe's 30% carbonate
                // builder; no retail builder chemistry is claimed.
                MaterialRole::HardWaterSequestrant {
                    moles_calcium_per_gram: 0.003,
                },
                // Oxygen bleach equivalent of a conventional laundry powder:
                // sodium percarbonate / sodium perborate are standard
                // percarbonate/oxygen-bleach ingredients of powdered laundry
                // detergents (common ingredient-class description, e.g.
                // PubChem CID 159762 sodium percarbonate). The amount is an
                // explicit editorial teaching dose (0.5 mmol H2O2 per gram),
                // chosen so a sub-gram spoonful bleaches a school permanganate
                // test; no retail formulation or ingredient percentage is
                // claimed.
                MaterialRole::PeroxideBleachEquivalent {
                    moles_h2o2_per_gram: 0.0005,
                },
            ],
            preparation: Some(
                "a powdered laundry detergent as a builder plus an unresolved surfactant blend: the washing soda is resolved because it is the part that softens water"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "30% sodium carbonate is a builder figure for a powder, not a formulation: real products vary widely and many modern ones use zeolites or citrate instead, which would soften water by a mechanism this recipe does not have".to_string(),
                "the surfactants, enzymes, optical brighteners, bleach and perfume are the conserved 70% — the peroxide oxygen-bleach equivalent is declared as a bounded teaching role while no individual retail ingredient is installed or invented".to_string(),
                "the water-softening this can show is carbonate taking calcium out of solution, and nothing else: no cleaning, no stain removal and no claim about what a wash does to cloth".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // aq-022: a dishwasher powder is more alkaline still, and that is
        // the whole of what "what happens when it meets water" can show here.
        MaterialRecipe {
            id: "household/dishwasher-detergent-powder".to_string(),
            version: 1,
            canonical_key: "dishwasher_detergent".to_string(),
            name: "powdered dishwasher detergent".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Spülmaschinenpulver".to_string(), "Geschirrspülmittel Pulver".to_string()]),
                ("en".to_string(), vec!["dishwasher powder".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.90)),
            components: vec![component("Na2CO3", 0.45)],
            unresolved_fraction: Some(FractionRange { lower: 0.55, upper: 0.55 }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some(
                "a powdered machine dishwasher detergent: strongly alkaline, with the carbonate resolved and the rest conserved"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "45% sodium carbonate stands for the alkaline builders as a group; silicates, phosphates and percarbonate bleach are in the conserved remainder and each would change the chemistry if resolved".to_string(),
                "this is deliberately NOT the same recipe as washing-up liquid: a machine powder is an alkali and a hand detergent is a surfactant, and treating them alike is the mistake the two bottles exist to prevent".to_string(),
                "no enzyme activity, no bleaching and no claim about what it does to grease".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // aq-020: cocoa floats and clumps before it wets. That is the
        // SurfaceFloater role ground black pepper already uses, and it is
        // the whole of what the question asks.
        MaterialRecipe {
            id: "household/cocoa-powder".to_string(),
            version: 1,
            canonical_key: "cocoa_powder".to_string(),
            name: "cocoa powder".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Kakaopulver".to_string(), "Kakao".to_string()]),
                ("en".to_string(), vec!["cocoa".to_string(), "unsweetened cocoa".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.45)),
            components: vec![component("starch", 0.11)],
            unresolved_fraction: Some(FractionRange { lower: 0.89, upper: 0.89 }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: vec![MaterialRole::SurfaceFloater { saturation_amount: 3.0 }],
            preparation: Some(
                "unsweetened cocoa powder: a little starch resolved, and the cocoa solids, fat, fibre and alkalising salts conserved unresolved"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "cocoa's fat, fibre, polyphenols and theobromine have no installed species, so 89% of the powder is conserved rather than invented; only its starch is resolved".to_string(),
                "the floating is the point of this recipe and it is a bounded visual role, not a wetting model: cocoa floats because the fat on each grain resists water, and none of that mechanism is represented".to_string(),
                "Dutch-processed cocoa is alkalised and natural cocoa is acidic; this recipe distinguishes neither, and reports no pH of its own".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // aq-091: sweet tea through a strainer. The answer is that a
        // strainer does nothing to what is dissolved, and `filter` says so.
        MaterialRecipe {
            id: "household/sweetened-tea".to_string(),
            version: 1,
            canonical_key: "sweetened_tea".to_string(),
            name: "sweetened tea".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["gesüßter Tee".to_string(), "Süßtee".to_string()]),
                ("en".to_string(), vec!["sweet tea".to_string(), "sugary tea".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.02)),
            components: vec![component("water", 0.90), component("sucrose", 0.09)],
            unresolved_fraction: Some(FractionRange { lower: 0.01, upper: 0.01 }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("brewed tea with about nine grams of sugar in every hundred".to_string()),
            lot_assumptions: vec![
                "the tea itself — tannins, caffeine, colour — is the conserved remainder; this recipe is a sugar solution that came out of a teapot and makes no claim about tea chemistry".to_string(),
                "brewing strength, milk and lemon are not represented, and the liquid reports no colour of its own".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // aq-092: muddy water through a filter and then evaporated — the
        // three-way separation the question names, with real quartz for
        // the mud and real salt for the dissolved part.
        MaterialRecipe {
            id: "household/muddy-water".to_string(),
            version: 1,
            canonical_key: "muddy_water".to_string(),
            name: "muddy water".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Schlammwasser".to_string(), "trübes Wasser".to_string()]),
                ("en".to_string(), vec!["dirty water".to_string(), "turbid water".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.04)),
            components: vec![
                component("water", 0.945),
                component("SiO2", 0.05),
                component("NaCl", 0.005),
            ],
            unresolved_fraction: Some(FractionRange { lower: 0.0, upper: 0.0 }),
            physical_form: MaterialPhysicalForm::Suspension,
            roles: Vec::new(),
            preparation: Some(
                "water carrying five percent suspended mineral solids and a little dissolved salt"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "the mud is quartz because quartz is what the registry has: real mud is mostly clay minerals with a plate structure that settles far more slowly, and none of that is represented".to_string(),
                "organic matter, colour and smell are absent; this is a mineral suspension rather than a pond".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        familiar_solid(
            "household/ammonium-nitrate",
            "ammonium_nitrate",
            // The species is already called "ammonium nitrate", and a
            // material may not shadow a canonical species name — so the
            // bottle is named for what it is FOR.
            "cold pack salt",
            "NH4NO3",
            "white prills",
            &["Ammoniumnitrat", "Kältepack-Salz"],
            &["instant cold pack salt", "ammonium nitrate prills"],
            &["fertiliser-grade prills carry anti-caking coatings and this recipe has none; what is dispensed is the salt alone",
              "the bare word nitrate stays unclaimed because it names an ion, not this substance",
              "the cold this makes is the enthalpy of dissolution and nothing else: no pack, no membrane to break, and no re-use"],
        ),
        familiar_solid(
            "household/table-salt",
            "table_salt",
            "table salt",
            "NaCl",
            "granular crystals",
            &["Speisesalz", "Tafelsalz", "Kochsalz"],
            &["cooking salt"],
            &["moisture, iodine additives and anti-caking agents are omitted; the bare words salt and Salz remain unclaimed because they name a chemical class"],
        ),
        MaterialRecipe {
            id: "household/epsom-salt-heptahydrate".to_string(),
            version: 1,
            canonical_key: "epsom_salt".to_string(),
            name: "Epsom salt".to_string(),
            aliases: BTreeMap::from([
                (
                    "de".to_string(),
                    vec![
                        "Bittersalz".to_string(),
                        "Epsomsalz".to_string(),
                        "Magnesiumsulfat-Heptahydrat".to_string(),
                    ],
                ),
                (
                    "en".to_string(),
                    vec!["magnesium sulfate heptahydrate".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("epsomite", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Granules,
            roles: Vec::new(),
            preparation: Some(
                "pure magnesium-sulfate-heptahydrate crystal teaching surrogate".to_string(),
            ),
            lot_assumptions: vec![
                "moisture, dehydration, grain size and retail additives are omitted; anhydrous magnesium sulfate is a distinct material".to_string(),
                "the seven waters remain bound in the dry crystal inventory until a phase model dissolves or transforms it".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Curated,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
    ]
}
