//! Material recipe definitions (batch 3 of 4).

use super::*;

pub(super) fn recipes() -> Vec<MaterialRecipe> {
    vec![
        MaterialRecipe {
            id: "food/egg-white".to_string(),
            version: 1,
            canonical_key: "egg_white".to_string(),
            name: "egg white (raw)".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Eiklar".to_string(), "Eiweiss".to_string()]),
                ("en".to_string(), vec!["raw albumen".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.04)),
            components: vec![
                component("water", 0.88),
                component("glucose", 0.004),
            ],
            unresolved_fraction: Some(FractionRange { lower: 0.116, upper: 0.116 }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("raw egg white: 88% water resolved, the albumen proteins conserved".to_string()),
            lot_assumptions: vec![
                "an egg white is water and protein and nothing else of consequence, so with no protein species installed this recipe is water plus a conserved tenth that is the entire point of the material".to_string(),
                "the white turning opaque and solid at about 65 C is THE demonstration this material exists for, and it is a protein unfolding and cross-linking: the bench has neither, so heating an egg white here raises its temperature and leaves it clear and liquid".to_string(),
                "whipping to a meringue is the same protein at an air interface and is equally absent".to_string(),
                "no protein species is installed, so every protein in this food sits in the conserved remainder as mass without chemistry; denaturation, coagulation and the setting of a cooked white are reactions this bench does not have".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "food/gelatin".to_string(),
            version: 1,
            canonical_key: "gelatin".to_string(),
            name: "gelatine (dry sheets)".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Gelatine".to_string(), "Blattgelatine".to_string()]),
                ("en".to_string(), vec!["leaf gelatin".to_string(), "gelatine powder".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.3)),
            components: vec![
                component("water", 0.1),
            ],
            unresolved_fraction: Some(FractionRange { lower: 0.9, upper: 0.9 }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dry gelatine: 10% residual moisture, the collagen-derived protein conserved".to_string()),
            lot_assumptions: vec![
                "gelatine is a protein and no protein species is installed, so 90% of this material is conserved mass".to_string(),
                "gelatine sets a gel by cooling: the chains re-form a triple helix below about 35 C and trap the water. This bench has no gelation, so gelatine here dissolves nowhere and sets nothing, and a jelly cannot be made".to_string(),
                "that also means the classic pineapple-and-jelly demonstration cannot run to its conclusion here even with the pineapple present: the protease would need a protein to cut, and the protein is conserved".to_string(),
                "no protein species is installed, so every protein in this food sits in the conserved remainder as mass without chemistry; denaturation, coagulation and the setting of a cooked white are reactions this bench does not have".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "food/albumin".to_string(),
            version: 1,
            canonical_key: "albumin".to_string(),
            name: "albumin (dried protein)".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Eialbumin".to_string(), "Trockeneiweiss".to_string()]),
                ("en".to_string(), vec!["dried egg-white protein".to_string(), "serum albumin".to_string(), "protein".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.36)),
            components: vec![
                component("water", 0.06),
            ],
            unresolved_fraction: Some(FractionRange { lower: 0.94, upper: 0.94 }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some("dried albumin: 6% residual moisture, the protein conserved".to_string()),
            lot_assumptions: vec![
                "this is the purified protein rather than a food, and with no protein species installed it is 94% conserved mass".to_string(),
                "it exists on this shelf so that a run about protein has something to name; what it cannot do is behave like one. Denaturation by heat, by acid, by alcohol and by salt are four separate demonstrations albumin is used for and the bench has none of them".to_string(),
                "the Biuret and Ninhydrin tests that would identify it are equally absent".to_string(),
                "it answers to the bare word 'protein' as well as to its own name, because it is the only purified protein on this shelf. That alias is a pointer, not a claim of generality: a digestion run that asks for protein gets dried egg-white albumin and its conserved remainder, not a representative average of dietary protein".to_string(),
                "no protein species is installed, so every protein in this food sits in the conserved remainder as mass without chemistry; denaturation, coagulation and the setting of a cooked white are reactions this bench does not have".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "textile/cotton".to_string(),
            version: 1,
            canonical_key: "cotton".to_string(),
            name: "cotton fibre".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Baumwolle".to_string()]),
                ("en".to_string(), vec!["cotton wool".to_string(), "cotton ball".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.08)),
            components: vec![
                component("cellulose", 1.0),
            ],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Granules,
            roles: Vec::new(),
            preparation: Some("cotton fibre: cellulose, resolved in full, at the bulk density of loose wadding".to_string()),
            lot_assumptions: vec![
                "cotton is about 95% cellulose and this recipe rounds it to all of it, which makes it one of the few fully resolved materials on the shelf".to_string(),
                "0.08 g/mL is the bulk density of loose wadding and almost all of that volume is air; the fibre itself is about 1.54 g/mL and sinks once wetted, which is why a real cotton ball floats and then does not".to_string(),
                "the bench has neither wetting nor material-level buoyancy: the bench's float-and-sink test reads the density of each SPECIES a material resolves into, not the material's own bulk density, and no general material-level buoyancy exists: `bulk_density` is consumed only by the raisin bubble-ride. So this figure is recorded, is right, and does not float or sink anything, and the cellulose this resolves to carries the fibre density, so cotton here simply sinks".to_string(),
                "burning cotton is the flame test that distinguishes it from a synthetic fibre; the combustion of cellulose is chemistry this bench has, but the smell and the ash that make the test work are not modelled".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // KID-14: the two bottles a slime activity needs. School glue is a
        // poly(vinyl alcohol) dispersion; borax is sold as the decahydrate
        // and the ten waters ride in the conserved remainder rather than
        // being relabelled as the anhydrous salt.
        MaterialRecipe {
            id: "school/pva-craft-glue".to_string(),
            version: 1,
            canonical_key: "pva_glue".to_string(),
            name: "PVA craft glue".to_string(),
            aliases: BTreeMap::from([
                (
                    "de".to_string(),
                    vec![
                        "Bastelkleber".to_string(),
                        "Weißleim".to_string(),
                        "PVA-Kleber".to_string(),
                    ],
                ),
                (
                    "en".to_string(),
                    vec![
                        "glue".to_string(),
                        "white glue".to_string(),
                        "school glue".to_string(),
                        "craft glue".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.05)),
            components: vec![component("PVA", 0.22), component("water", 0.72)],
            unresolved_fraction: Some(FractionRange {
                lower: 0.06,
                upper: 0.06,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some(
                "unbranded white craft glue: a 22% w/w poly(vinyl alcohol) dispersion in water"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "22% w/w PVA is an explicit teaching concentration for an unbranded school glue; retail glues vary and many are poly(vinyl acetate) rather than the alcohol, which does not gel with borate the same way".to_string(),
                "plasticiser, filler, preservative and defoamer share the conserved unresolved remainder rather than being invented as molecules".to_string(),
                "degree of hydrolysis and chain length are what make one glue slime well and another not, and neither is modelled".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "household/borax-decahydrate".to_string(),
            version: 1,
            canonical_key: "borax".to_string(),
            name: "borax powder".to_string(),
            aliases: BTreeMap::from([
                (
                    "de".to_string(),
                    vec!["Boraxpulver".to_string(), "Natriumborat".to_string()],
                ),
                (
                    "en".to_string(),
                    vec!["sodium borate".to_string(), "washing borax".to_string()],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: None,
            components: vec![component("Na2B4O7·10H2O", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::Powder,
            roles: Vec::new(),
            preparation: Some(
                "household borax as sold: the decahydrate, so nearly half its mass is water of crystallisation, which joins the solution as it dissolves"
                    .to_string(),
            ),
            lot_assumptions: vec![
                "borax is sold as the decahydrate Na2B4O7·10H2O. What dissolves of it is half boric acid and half borate, a buffer at about pH 9.2, and no more goes in than the measured solubility allows".to_string(),
                "borax is a mild irritant and not for eating; the L0 screen classes it by what it does to other substances, which is nothing it knows".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // KID-9: the black felt-tip. A black ink is a mixture, which is the
        // entire point of the experiment: the strip proves it by taking it
        // apart. Three of the shipped dyes, in the proportions that make a
        // dark neutral.
        MaterialRecipe {
            id: "school/felt-tip-ink-black".to_string(),
            version: 1,
            canonical_key: "black_ink".to_string(),
            name: "black felt-tip ink".to_string(),
            aliases: BTreeMap::from([
                (
                    "de".to_string(),
                    vec![
                        "schwarze Tinte".to_string(),
                        "Filzstifttinte".to_string(),
                        "Tinte_schwarz".to_string(),
                    ],
                ),
                (
                    "en".to_string(),
                    vec![
                        "marker_ink".to_string(),
                        "ink".to_string(),
                        "black felt tip".to_string(),
                        "felt_tip_ink".to_string(),
                        "black marker ink".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.0)),
            components: vec![
                component("indigo_carmine", 0.0018),
                component("betanin", 0.0012),
                component("curcumin", 0.0009),
                component("water", 0.9),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.0961,
                upper: 0.0961,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![MaterialRole::SurfaceColourant { srgb: [32, 30, 36] }],
            preparation: Some(
                "unbranded water-based black felt-tip ink: three shipped dyes at the ratio that reads as a dark neutral, in a glycol-and-water carrier".to_string(),
            ),
            lot_assumptions: vec![
                "the three named dyes and their proportions define this surrogate; no retail pen's formulation is claimed, and a real black ink may use quite different colourants".to_string(),
                "the humectant and surfactant carrier stays together as a conserved unresolved remainder rather than fictional molecules".to_string(),
                "that a black ink is a mixture at all is the claim worth making here; which three dyes it is made of is a teaching choice".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // KID-8: the jar of cabbage water. The pigment's pH-dependent colour
        // lives in `kerotakis_core::indicator::PIGMENT_LADDERS` with its own
        // provenance; this record is only the bottle it arrives in.
        MaterialRecipe {
            id: "household/red-cabbage-juice-surrogate".to_string(),
            version: 1,
            canonical_key: "red_cabbage_juice".to_string(),
            name: "red-cabbage indicator juice".to_string(),
            aliases: BTreeMap::from([
                (
                    "de".to_string(),
                    vec![
                        "Rotkohlsaft".to_string(),
                        "Blaukrautsaft".to_string(),
                        "Rotkohlindikator".to_string(),
                    ],
                ),
                (
                    "en".to_string(),
                    vec![
                        "red cabbage juice".to_string(),
                        "cabbage indicator".to_string(),
                        "red_cabbage_indicator".to_string(),
                        "purple cabbage juice".to_string(),
                        // bio-092 asks for the same jar by a different word.
                        "red_cabbage_extract".to_string(),
                    ],
                ),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.0)),
            components: vec![component("anthocyanin", 0.0003), component("water", 0.98)],
            unresolved_fraction: Some(FractionRange {
                lower: 0.0197,
                upper: 0.0197,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![
                MaterialRole::SurfaceColourant {
                    srgb: [107, 63, 160],
                },
                MaterialRole::AnthocyaninShelfLife {
                    shelf_life_days: 7.0,
                    alcohol_extension_factor: 3.0,
                },
            ],
            preparation: Some(
                "chopped red cabbage steeped in hot water and strained: a well-steeped jar, about 0.03% w/w anthocyanin".to_string(),
            ),
            lot_assumptions: vec![
                "the 0.03% w/w anthocyanin fraction is an explicit teaching concentration at the strong end of what a well-steeped jar reaches; it is not a measurement of any cultivar or extraction".to_string(),
                "sugars, other pigments and cell-wall material stay together as conserved unresolved cabbage solids rather than fictional molecules".to_string(),
                "the juice's own pH is not asserted: a real extract is mildly acidic and carries buffering that this surrogate does not model, so the colour a vessel shows is the pH of what it was added to".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-016: an oil-in-water emulsion that does not separate. The
        // stability is a MODELLING CHOICE here, not a computed result: the
        // bench has no coalescence to compute, so what the recipe supplies
        // is a colloid that stays one thing, and the note says so.
        MaterialRecipe {
            id: "food/mayonnaise".to_string(),
            version: 1,
            canonical_key: "mayonnaise".to_string(),
            name: "full-fat mayonnaise".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Majonäse".to_string(), "Salatmayonnaise".to_string()]),
                ("en".to_string(), vec!["mayo".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.91)),
            components: vec![
                component("water", 0.16),
                component("NaCl", 0.012),
                component("CH3COOH", 0.004),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.824,
                upper: 0.824,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![
                MaterialRole::OpaqueLiquidColloid {
                    srgb: [246, 238, 205],
                    opacity_saturation_g_per_litre: 40.0,
                },
            ],
            preparation: Some("ordinary full-fat mayonnaise: the water, salt and vinegar acid resolved, and the oil and egg yolk that are four fifths of the jar conserved unresolved".to_string()),
            lot_assumptions: vec![
                "about 82% of a full-fat mayonnaise is oil and egg yolk. Neither has an installed species - there is no triglyceride and no lecithin on this shelf - so that fraction is conserved as named matter rather than given a stand-in molecule".to_string(),
                "the emulsion's STABILITY is the question this material exists for and it is not computed. Real mayonnaise holds because lecithin from the yolk sits at every oil-water interface and lowers it; this bench has no interfacial model, no droplet size and no coalescence, so what a run shows is a colloid that does not separate because nothing in the model separates it. That is the right observation for the wrong reason, and it should not be read as an explanation".to_string(),
                "the 0.4% acetic acid stands for the vinegar or lemon juice a recipe uses; it makes the material mildly acidic, which is true, but the preservation that acidity provides is not modelled".to_string(),
                "no thickness, no viscosity and no breaking: whipping it, warming it or adding oil too fast are the three ways a real emulsion fails and none of them is represented".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-017: mustard is an emulsifier, and that is a role this
        // schema already has. The seed mucilage and its proteins are what
        // actually do it; neither is an installed species, so the role
        // carries the bounded observable and the components carry only
        // what is really there.
        MaterialRecipe {
            id: "food/prepared-mustard".to_string(),
            version: 1,
            canonical_key: "mustard".to_string(),
            name: "prepared mustard".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Senf".to_string(), "Tafelsenf".to_string()]),
                ("en".to_string(), vec!["table mustard".to_string(), "yellow mustard".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.05)),
            components: vec![
                component("water", 0.68),
                component("CH3COOH", 0.016),
                component("NaCl", 0.018),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.286,
                upper: 0.286,
            }),
            physical_form: MaterialPhysicalForm::Other {
                description: "a thick milled-seed paste".to_string(),
            },
            roles: vec![
                MaterialRole::AqueousEmulsifier {
                    saturation_amount: 2.0,
                    max_dispersed_fraction: 0.55,
                    half_life_seconds: 1800.0,
                },
            ],
            preparation: Some("prepared table mustard: water, vinegar acid and salt resolved, and the milled seed that does the emulsifying conserved unresolved".to_string()),
            lot_assumptions: vec![
                "the emulsifying is a bounded dose response, not chemistry. Mustard works because the seed coat's mucilage and its proteins adsorb at the oil-water interface; none of that is an installed species, so the recipe declares the observable and conserves the seed".to_string(),
                "the parameters are teaching values: about half the oil dispersed at a couple of grams of mustard, holding for something like half an hour. They are not a measurement of any mustard and not a claim about droplet size".to_string(),
                "the heat of mustard - the isothiocyanates released when the seed is wetted - is absent, and so is the colour: this recipe reports no pigment of its own".to_string(),
                "the 1.6% acetic acid is the vinegar the seed is milled into, and it is the whole of the acidity claimed here".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-040: the sugar is real and resolved; the SETTING is pectin
        // gelation and is not modelled at all.
        MaterialRecipe {
            id: "food/fruit-jam".to_string(),
            version: 1,
            canonical_key: "jam".to_string(),
            name: "fruit jam".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Marmelade".to_string(), "Konfitüre".to_string()]),
                ("en".to_string(), vec!["fruit preserve".to_string(), "jelly preserve".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.33)),
            components: vec![
                component("sucrose", 0.44),
                component("fructose", 0.09),
                component("glucose", 0.09),
                component("water", 0.3),
                component("citric_acid", 0.005),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.075,
                upper: 0.075,
            }),
            physical_form: MaterialPhysicalForm::Other {
                description: "a set fruit gel".to_string(),
            },
            roles: Vec::new(),
            preparation: Some("an ordinary set fruit jam at about 62% sugar: the three sugars, the water and the fruit acid resolved, and the pectin and fruit solids conserved unresolved".to_string()),
            lot_assumptions: vec![
                "62% total sugar is the concentration a jam is boiled to and the reason it keeps; it is an explicit teaching figure for a set jam rather than a measurement of any preserve".to_string(),
                "the SETTING is not modelled. A jam sets because pectin chains cross-link once enough sugar has taken the water and the acid has lowered the pH, and this bench has no polymer network, no gelation and no viscosity. The sugar that makes it happen is in the vessel; what it does is not".to_string(),
                "keeping is not modelled either: water activity, the quantity that actually stops microbes growing, has no representation here".to_string(),
                "the split between sucrose and the invert sugars varies with fruit and boiling time and this recipe fixes one point; the pectin and the fruit's own cell-wall solids are the conserved remainder".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-065: solid fat beside liquid oil. The bench holds the
        // difference as a fact in a note and cannot compute it - there is
        // no triglyceride species and therefore no melting point.
        MaterialRecipe {
            id: "food/coconut-fat".to_string(),
            version: 1,
            canonical_key: "coconut_fat".to_string(),
            name: "coconut fat".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Kokosfett".to_string(), "Kokosnussfett".to_string()]),
                ("en".to_string(), vec!["solid coconut fat".to_string(), "coconut butter".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.92)),
            components: Vec::new(),
            unresolved_fraction: Some(FractionRange {
                lower: 1.0,
                upper: 1.0,
            }),
            physical_form: MaterialPhysicalForm::Other {
                description: "a firm white fat, solid at room temperature".to_string(),
            },
            roles: vec![
                MaterialRole::ConservedUnresolvedSolid {
                    srgb: [250, 249, 242],
                    colour_word: "white".to_string(),
                },
            ],
            preparation: Some("coconut fat as it sits in the jar: firm, white and wholly unresolved".to_string()),
            lot_assumptions: vec![
                "there is no triglyceride on this shelf, so the fat is conserved whole rather than given an invented molecule. That also means it has NO melting point here, which is exactly the property the question is about: coconut fat is solid at room temperature because its fatty acids are short and saturated, and this bench cannot show that".to_string(),
                "the comparison with a liquid vegetable oil is therefore a comparison of two conserved materials with different densities and different notes, not a computed phase difference".to_string(),
                "nothing about saponification, rancidity or nutrition is claimed".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-107: 70% ethanol. Evaporation and its latent heat are real
        // engine behaviour, so this row gets an answer rather than a note.
        MaterialRecipe {
            id: "household/alcohol-hand-sanitiser".to_string(),
            version: 1,
            canonical_key: "hand_sanitiser".to_string(),
            name: "alcohol hand sanitiser".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Händedesinfektionsmittel".to_string(), "Handdesinfektionsgel".to_string()]),
                ("en".to_string(), vec!["hand sanitizer".to_string(), "hand rub".to_string(), "alcohol gel".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.87)),
            components: vec![
                component("ethanol", 0.7),
                component("water", 0.27),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.03,
                upper: 0.03,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("an alcohol hand rub at 70% ethanol by mass, with the gelling agent and humectant conserved unresolved".to_string()),
            lot_assumptions: vec![
                "70% ethanol is the concentration hand rubs are sold at, and it is the strength this recipe fixes; the remaining 3% stands for the carbomer gel, glycerol and neutraliser that make it a gel rather than a splash".to_string(),
                "the cooling a hand feels is the ethanol's enthalpy of vaporisation and the bench computes it, which is why this material is worth having. The DISINFECTION is not modelled in any way: nothing here kills anything, and the concentration that matters for that is stated as a fact rather than used".to_string(),
                "no gel viscosity, no skin, and no evaporation rate: how fast it goes is not represented, only that it goes and what that costs in heat".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-101: an alcohol solution whose evaporation the bench does
        // compute. What it cannot do is smell, or spread through a room.
        MaterialRecipe {
            id: "household/alcohol-perfume".to_string(),
            version: 1,
            canonical_key: "perfume".to_string(),
            name: "alcohol-based perfume".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Parfüm".to_string(), "Duftwasser".to_string()]),
                ("en".to_string(), vec!["eau de toilette".to_string(), "fragrance spray".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.87)),
            components: vec![
                component("ethanol", 0.8),
                component("water", 0.15),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.05,
                upper: 0.05,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("an alcohol-based perfume: 80% ethanol with water, and the fragrance oils conserved unresolved".to_string()),
            lot_assumptions: vec![
                "the 5% fragrance concentrate is conserved rather than resolved: a perfume's odorants are dozens of terpenes and esters, and none of them is an installed species".to_string(),
                "the question is why a smell crosses a room, and DIFFUSION IS NOT MODELLED HERE. This bench has no gas-phase transport between a vessel and a room; what it can show is that the alcohol evaporates and what that takes in heat. The odorants riding that vapour, and their journey to a nose, are outside it entirely".to_string(),
                "there is no odour entry for any component, so nothing in a run smells of anything".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-105: the point of the row is that this ink's solvent is an
        // alcohol and not water. The three installed dyes stand in for the
        // pigment exactly as the water-based felt-tip ink already does.
        MaterialRecipe {
            id: "school/permanent-marker-ink".to_string(),
            version: 1,
            canonical_key: "permanent_marker_ink".to_string(),
            name: "permanent marker ink".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Permanentmarker-Tinte".to_string(), "Alkoholmarker-Tinte".to_string()]),
                ("en".to_string(), vec!["permanent ink".to_string(), "alcohol marker ink".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.86)),
            components: vec![
                component("ethanol", 0.62),
                component("indigo_carmine", 0.0018),
                component("betanin", 0.0012),
                component("curcumin", 0.0009),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.3761,
                upper: 0.3761,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("a permanent marker's ink: an alcohol solvent carrying dye, with the film-forming resin conserved unresolved".to_string()),
            lot_assumptions: vec![
                "the solvent is ethanol because ethanol is the installed alcohol; a real permanent marker uses n-propanol or n-butanol, which are not on this shelf. The claim the recipe makes is about the CLASS of solvent, and that is the claim the question turns on".to_string(),
                "the three dyes are the same stand-ins the water-based felt-tip ink uses, at the same order of concentration. A real permanent marker's colourant is a resin-bound pigment, not a soluble food dye, and the difference is exactly why one washes out and the other does not - a difference this recipe cannot express".to_string(),
                "the 38% conserved remainder is the resin that makes the mark permanent. It has no installed species, so nothing here binds to paper, and no run will show a mark that resists water".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-115: an essential oil that does not dissolve in water. The
        // immiscible-liquid role is the same one vegetable oil uses, and
        // it is the whole of the answer the bench can give.
        MaterialRecipe {
            id: "food/orange-peel-oil".to_string(),
            version: 1,
            canonical_key: "orange_oil".to_string(),
            name: "orange peel oil".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Orangenschalenöl".to_string(), "Orangenöl".to_string()]),
                ("en".to_string(), vec!["citrus peel oil".to_string(), "sweet orange oil".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.844)),
            components: Vec::new(),
            unresolved_fraction: Some(FractionRange {
                lower: 1.0,
                upper: 1.0,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![
                MaterialRole::AqueousImmiscibleLiquid {
                    srgb: [240, 178, 60],
                    colour_word: "orange".to_string(),
                },
            ],
            preparation: Some("cold-pressed orange peel oil: a wholly unresolved essential oil that floats on water".to_string()),
            lot_assumptions: vec![
                "orange peel oil is about 95% d-limonene, a terpene with no installed species, so the whole material is conserved rather than given a molecule. Its density of 0.844 g/mL is a real measured property of the oil and is why it floats".to_string(),
                "the layering is a bounded material role and not a computed liquid-liquid equilibrium: the recipe declares that this liquid stays separate and sits on top, which is what a jar shows, and claims no partition coefficient and no mutual solubility".to_string(),
                "limonene DOES dissolve polystyrene and is used as a solvent for it; that chemistry is absent here, and so is the smell".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-109: soap and grease. `dish_soap` already carries the
        // emulsifier role, so what was missing was something greasy for it
        // to act on.
        MaterialRecipe {
            id: "household/kitchen-grease".to_string(),
            version: 1,
            canonical_key: "grease".to_string(),
            name: "kitchen grease".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Küchenfett".to_string(), "Bratfett".to_string()]),
                ("en".to_string(), vec!["cooking grease".to_string(), "greasy film".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.92)),
            components: Vec::new(),
            unresolved_fraction: Some(FractionRange {
                lower: 1.0,
                upper: 1.0,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: vec![
                MaterialRole::AqueousImmiscibleLiquid {
                    srgb: [238, 226, 190],
                    colour_word: "pale yellow".to_string(),
                },
            ],
            preparation: Some("the fat left on a pan or a pair of hands: a wholly unresolved liquid fat that will not mix with water".to_string()),
            lot_assumptions: vec![
                "kitchen grease is a mixture of triglycerides and their breakdown products and none of them is an installed species, so it is conserved whole. What the recipe supplies is the one property the question needs: it does not mix with water".to_string(),
                "the cleaning that follows is the detergent's bounded emulsifier role acting on this layer under stirring. It is a declared dose response, not a micelle model: nothing here computes a critical micelle concentration, a droplet size or a rinse".to_string(),
                "soiled grease also carries particles, and no dirt is represented".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // th-047: hexane is the one installed alkane inside petrol's
        // carbon-number range, and CEA has a record for it - so this row
        // burns through the ordinary equilibrium route rather than a
        // curated fuel table.
        MaterialRecipe {
            id: "fuel/petrol".to_string(),
            version: 1,
            canonical_key: "petrol".to_string(),
            name: "unleaded petrol".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Benzin".to_string(), "Ottokraftstoff".to_string()]),
                ("en".to_string(), vec!["gasoline".to_string(), "motor spirit".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.745)),
            components: vec![
                component("hexane", 0.85),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.15,
                upper: 0.15,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("petrol as a single representative light alkane: 85% resolved hexane with the aromatics, branched isomers and additives conserved unresolved".to_string()),
            lot_assumptions: vec![
                "real petrol is a blend spanning roughly C4 to C12 with a substantial aromatic fraction; hexane is the one alkane in that range this registry installs, and it stands for the whole blend. It is NOT a claim that petrol is hexane".to_string(),
                "octane rating, and therefore knock resistance, is a property of the blend that this single-component surrogate cannot express - which matters because it is the usual reason petrol and diesel behave differently in an engine".to_string(),
                "volatility is likewise not represented: a real puddle of petrol supplies vapour far faster than hexane's own boiling point suggests, and the ignition this bench performs takes a charge rather than a vapour above a pool".to_string(),
                "the conserved 15% is the aromatic and additive fraction; it contributes no chemistry and no energy".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // th-048: the other half of the comparison, and it routes the
        // opposite way. NASA CEA's thermo.inp has no alkane above C10, so
        // neither of these two reaches the equilibrium solver at all;
        // `ignite` answers them through the curated combustion table,
        // whose autoignition temperatures are what make the row's point.
        MaterialRecipe {
            id: "fuel/diesel".to_string(),
            version: 1,
            canonical_key: "diesel".to_string(),
            name: "diesel fuel".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Dieselkraftstoff".to_string(), "Dieselöl".to_string()]),
                ("en".to_string(), vec!["gas oil".to_string(), "automotive gas oil".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.832)),
            components: vec![
                component("dodecane", 0.45),
                component("hexadecane", 0.3),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.25,
                upper: 0.25,
            }),
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("diesel as a two-component n-alkane surrogate spanning the C10-C16 cut: 45% resolved n-dodecane and 30% resolved n-hexadecane, with the aromatic and cycloalkane quarter conserved unresolved".to_string()),
            lot_assumptions: vec![
                "real diesel is a distillation cut spanning roughly C10 to C22 with a quarter of its mass in aromatics and cycloalkanes; two straight-chain alkanes stand for the whole cut. It is NOT a claim that diesel is dodecane and hexadecane".to_string(),
                "cetane number, and therefore ignition delay in an engine, is a property of the blend that this surrogate cannot express - which matters because it is the usual reason diesel and petrol behave differently in an engine. What the surrogate DOES carry is the direction: n-hexadecane is cetane, the reference fuel the scale is defined against, and its autoignition temperature is below the petrol surrogate's".to_string(),
                "the flash point is not represented at all. Diesel's flash point is about 325 K against petrol's 230 K, and that - not the autoignition temperature - is why a match dropped into diesel goes out and a match dropped into petrol does not. This bench has no flash-point model and no vapour above a pool, so it cannot show that half of the difference".to_string(),
                "the conserved 25% is the aromatic and cycloalkane fraction; it contributes no chemistry and no energy here, so this fuel carries less energy than a real litre of diesel".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // th-060: the water in the log is the part the bench really can
        // do - it is inventory that takes heat. The smoke is not.
        MaterialRecipe {
            id: "fuel/damp-wood".to_string(),
            version: 1,
            canonical_key: "wet_wood".to_string(),
            name: "damp wood".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["feuchtes Holz".to_string(), "nasses Holz".to_string()]),
                ("en".to_string(), vec!["damp firewood".to_string(), "unseasoned wood".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.75)),
            components: vec![
                component("cellulose", 0.42),
                component("water", 0.3),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.28,
                upper: 0.28,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("split log".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("a split log of unseasoned wood at about 30% moisture: cellulose and water resolved, and the lignin and hemicellulose conserved unresolved".to_string()),
            lot_assumptions: vec![
                "30% water by mass is what freshly split, unseasoned wood carries, against something under 20% for firewood that has been stacked a year. That water is real inventory in the vessel and it takes heat, which is the half of the question this bench can answer".to_string(),
                "the SMOKE is not modelled. Damp wood smokes because the water cools the flame below the temperature that burns the pyrolysis volatiles, and this bench has neither pyrolysis nor volatiles nor soot. What it burns is the cellulose, straight to carbon dioxide and water, leaving no char and no ash".to_string(),
                "the conserved 28% is lignin and hemicellulose, which are roughly a third of wood's mass and a comparable share of its energy; that energy is therefore absent, so this log carries less than a real one".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-066: the yeast recipe's fermentation role feeds on sucrose,
        // and this is the sugar solution the prompt hands it.
        MaterialRecipe {
            id: "household/sugar-water".to_string(),
            version: 1,
            canonical_key: "sugar_water".to_string(),
            name: "sugar water".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Zuckerwasser".to_string(), "Zuckerlösung".to_string()]),
                ("en".to_string(), vec!["sugar solution".to_string(), "sucrose solution".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.04)),
            components: vec![
                component("sucrose", 0.1),
                component("water", 0.9),
            ],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("a ten-percent sugar solution: nothing but sucrose and water, both resolved".to_string()),
            lot_assumptions: vec![
                "10% w/w is an explicit teaching strength - roughly two teaspoons in a glass - and not a measurement of anything".to_string(),
                "this is the one recipe in this tranche with no conserved remainder at all: sugar water really is sugar and water, and both are installed species".to_string(),
                "it is stated as made up rather than as dissolving: the dissolution enthalpy of the sucrose is not applied on adding this material, because what arrives is a solution and not a spoonful of crystals".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-025: a sealed pot of beans. The raised boiling point under
        // pressure is real engine behaviour; the softening is not.
        MaterialRecipe {
            id: "food/dried-beans".to_string(),
            version: 1,
            canonical_key: "beans".to_string(),
            name: "dried beans".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Bohnen".to_string(), "Trockenbohnen".to_string()]),
                ("en".to_string(), vec!["haricot beans".to_string(), "dry beans".to_string(), "pulses".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.8)),
            components: vec![
                component("starch", 0.5),
                component("water", 0.115),
                component("cellulose", 0.155),
                component("sucrose", 0.02),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.21,
                upper: 0.21,
            }),
            physical_form: MaterialPhysicalForm::Granules,
            roles: Vec::new(),
            preparation: Some("dried beans as they come from the packet: starch, residual moisture, fibre and a little sugar resolved, with the storage protein conserved unresolved".to_string()),
            lot_assumptions: vec![
                "the composition is an explicit teaching figure for a dried pulse - about half starch, a sixth fibre, a tenth water - and not a measurement of any variety".to_string(),
                "the 21% conserved remainder is the storage protein and the minerals. Beans are a protein food and this bench has no protein species, so the part a cook cares most about is the part that stays unresolved".to_string(),
                "SOFTENING IS NOT MODELLED. A bean softens because heat and water break down the pectin holding its cell walls together, and nothing here does that. What a sealed pot can show is the pressure and the raised boiling temperature, which is the reason a pressure cooker is faster - so the mechanism is half present and the outcome is absent".to_string(),
                "the oligosaccharides that make beans famous, and the lectins that make raw ones unsafe, are both in the conserved remainder and neither is claimed".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-051. `food/meat` gains an enzyme_activity profile so the
        // protease has muscle protein to cut.
        MaterialRecipe {
            id: "food/meat".to_string(),
            version: 1,
            canonical_key: "meat".to_string(),
            name: "raw meat".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Fleisch".to_string(), "rohes Fleisch".to_string()]),
                ("en".to_string(), vec!["muscle meat".to_string(), "raw beef".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.05)),
            components: vec![
                component("water", 0.72),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.28,
                upper: 0.28,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("cut of muscle".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: vec![MaterialRole::PeroxidaseSource {
                relative_activity_per_gram: 0.2,
            }],
            preparation: Some("a raw cut of lean muscle: the water resolved, and the protein, fat and connective tissue conserved unresolved".to_string()),
            lot_assumptions: vec![
                "72% water and a 28% conserved remainder is the ordinary composition of lean muscle. Roughly three quarters of that remainder is protein, and the enzyme profile that goes with this recipe uses that share and nothing else".to_string(),
                "TENDERISING IS NOT WHAT IS COMPUTED. What the model reports is how much of a named protein fraction has been hydrolysed; texture, the collagen that actually makes a cut tough, and the difference between cutting myofibrils and cutting connective tissue are all outside it".to_string(),
                "no myoglobin, so no colour and no browning; no fat rendering; and nothing at all about whether the result is safe or pleasant to eat".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-085. Bile salts really are surfactants, so the bounded
        // emulsifier role is the right shape for once - the mechanism the
        // role stands for is the mechanism the question is about.
        MaterialRecipe {
            id: "laboratory/bile-salts".to_string(),
            version: 1,
            canonical_key: "bile_salts".to_string(),
            name: "bile salts".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Gallensalze".to_string(), "Gallensäuren".to_string()]),
                ("en".to_string(), vec!["bile acids".to_string(), "sodium taurocholate".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.2)),
            components: Vec::new(),
            unresolved_fraction: Some(FractionRange {
                lower: 1.0,
                upper: 1.0,
            }),
            physical_form: MaterialPhysicalForm::Powder,
            roles: vec![
                MaterialRole::AqueousEmulsifier {
                    saturation_amount: 1.0,
                    max_dispersed_fraction: 0.7,
                    half_life_seconds: 3600.0,
                },
            ],
            preparation: Some("a dry bile-salt powder: wholly unresolved, and carrying the one property digestion uses it for".to_string()),
            lot_assumptions: vec![
                "sodium taurocholate and its relatives have no installed species, so the powder is conserved whole and the emulsifying arrives as a declared dose response rather than as a molecule".to_string(),
                "this is the one recipe here whose role matches its real mechanism: bile salts emulsify fat because they are amphipathic and sit at the interface, which is what the emulsifier role stands for. It is still a bounded observable - no micelle size, no critical micelle concentration, and no bile-salt-lipase pairing".to_string(),
                "the digestion that emulsification exists to enable needs a lipase and a triglyceride, and only the first of those is on this shelf".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-086 (a smoke row) and bio-091. Carrying chlorophyll as a
        // resolved component is what makes the alcohol extraction a real
        // dissolution rather than a shrug.
        MaterialRecipe {
            id: "plant/green-leaf".to_string(),
            version: 1,
            canonical_key: "leaf".to_string(),
            name: "green leaf".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Blatt".to_string(), "grünes Blatt".to_string()]),
                ("en".to_string(), vec!["plant leaf".to_string(), "spinach leaf".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.9)),
            components: vec![
                component("water", 0.75),
                component("cellulose", 0.15),
                component("glucose", 0.01),
                component("chlorophyll", 0.002),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.088,
                upper: 0.088,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a single broad leaf".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("a fresh green leaf: water, cell-wall fibre, a little sugar and its chlorophyll resolved, with the protein and the rest of the pigments conserved".to_string()),
            lot_assumptions: vec![
                "0.2% chlorophyll by fresh mass is the right order for a green leaf and is an explicit teaching figure; a single species stands for chlorophyll a, chlorophyll b and the carotenoids together".to_string(),
                "PHOTOSYNTHESIS IS NOT MODELLED AT ALL. Nothing on this bench turns light, water and carbon dioxide into sugar. A leaf under a lamp here absorbs energy and does no chemistry, so the rows that ask what a plant makes get a vessel with a leaf in it and no reaction".to_string(),
                "the chlorophyll IS extractable, because the pigment has a reviewed solubility in ethanol and the leaf really does resolve some. Whether the filtrate is then PAINTED green is a separate question and the answer is no: this species carries no absorption spectrum, so the bench knows the pigment has moved and cannot colour the liquid with it".to_string(),
                "stomata, veins, turgor and the whole of leaf anatomy are absent; this is a composition, not a leaf".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-087, bio-088, bio-089: the oxygen-bubble practical. The
        // plant can be weighed into a beaker and lit; nothing more.
        MaterialRecipe {
            id: "plant/pondweed".to_string(),
            version: 1,
            canonical_key: "pondweed".to_string(),
            name: "pondweed shoot".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Wasserpest".to_string(), "Wasserpflanze".to_string()]),
                ("en".to_string(), vec!["waterweed".to_string(), "elodea shoot".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.95)),
            components: vec![
                component("water", 0.88),
                component("cellulose", 0.07),
                component("glucose", 0.008),
                component("chlorophyll", 0.0015),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.0405,
                upper: 0.0405,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a submerged shoot".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("a shoot of submerged pondweed: mostly water, with fibre, a little sugar and its chlorophyll resolved".to_string()),
            lot_assumptions: vec![
                "the composition is an explicit teaching figure for a soft aquatic shoot and is not a measurement of any species".to_string(),
                "THE BUBBLES ARE THE WHOLE POINT OF THIS PRACTICAL AND THEY DO NOT APPEAR. Counting oxygen bubbles from pondweed under a lamp is the classic photosynthesis measurement, and this bench has no photosynthesis, no light-limited rate and no action spectrum. The three rows this material serves - brighter light, green light, oxygen release - are all questions about a curve that does not exist here".to_string(),
                "irradiating the vessel deposits energy and does no chemistry, so a run will warm rather than photosynthesise".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-097: salt water and germination. Osmosis is not modelled;
        // the salt solution is.
        MaterialRecipe {
            id: "plant/dry-seed".to_string(),
            version: 1,
            canonical_key: "seed".to_string(),
            name: "dry seed".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Samen".to_string(), "Saatkorn".to_string()]),
                ("en".to_string(), vec!["plant seed".to_string(), "sowing seed".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.1)),
            components: vec![
                component("water", 0.1),
                component("starch", 0.55),
                component("cellulose", 0.1),
                component("sucrose", 0.02),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.23,
                upper: 0.23,
            }),
            physical_form: MaterialPhysicalForm::Granules,
            roles: Vec::new(),
            preparation: Some("a dry seed as it comes from the packet: stored starch, fibre, a little sugar and 10% residual moisture resolved".to_string()),
            lot_assumptions: vec![
                "about a tenth water and half starch is the ordinary state of an air-dry seed and is an explicit teaching figure".to_string(),
                "GERMINATION IS NOT MODELLED. Nothing here imbibes water, mobilises the starch or grows. A seed in salt water is a solid sitting in a brine whose osmotic potential this bench does not compute, so the row that asks whether salt stops germination gets a correct salt solution and no germination either way".to_string(),
                "the storage protein and the oil are the conserved remainder and neither is claimed".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-096: a sealed jar and a seed respiring in the dark.
        // Respiration is not modelled, so the oxygen stays where it is.
        MaterialRecipe {
            id: "plant/germinating-seed".to_string(),
            version: 1,
            canonical_key: "germinating_seed".to_string(),
            name: "germinating seed".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["keimender Samen".to_string(), "Keimling".to_string()]),
                ("en".to_string(), vec!["sprouting seed".to_string(), "chitted seed".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.05)),
            components: vec![
                component("water", 0.45),
                component("starch", 0.32),
                component("cellulose", 0.08),
                component("glucose", 0.03),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.12,
                upper: 0.12,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a swollen seed with an emerging radicle".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("a seed that has taken up water and begun to sprout: nearly half water now, with some of the starch already turned to sugar".to_string()),
            lot_assumptions: vec![
                "the shift from the dry seed's 10% water to 45%, and some starch already converted to glucose, is what imbibition and early mobilisation do; the numbers are explicit teaching figures rather than a measurement".to_string(),
                "RESPIRATION IS NOT MODELLED. A germinating seed in a sealed jar consumes oxygen and makes carbon dioxide, and nothing on this bench does that. The oxygen weighed into the vessel stays there, so the row that asks whether the seed uses it up gets a sealed jar and an unchanged headspace".to_string(),
                "no growth, no heat of respiration and no root".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-098: dye rising up a stalk. Capillary transport through a
        // plant is not something this bench has.
        MaterialRecipe {
            id: "plant/celery-stem".to_string(),
            version: 1,
            canonical_key: "celery_stem".to_string(),
            name: "celery stem".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Selleriestange".to_string(), "Staudensellerie".to_string()]),
                ("en".to_string(), vec!["celery stalk".to_string(), "celery petiole".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.95)),
            components: vec![
                component("water", 0.95),
                component("cellulose", 0.016),
                component("glucose", 0.004),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.03,
                upper: 0.03,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a ribbed stalk".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("a stalk of celery: 95% water, with its fibre and a little sugar resolved".to_string()),
            lot_assumptions: vec![
                "celery is about 95% water and that is the only striking thing about its composition; the figure is an explicit teaching value".to_string(),
                "THE DYE DOES NOT RISE. Coloured water climbing a celery stalk is transpiration pulling on a column of water in the xylem, and this bench has no plant, no vessels and no transpiration. What a run holds is a stalk sitting in dyed water, with the dye exactly where it was put".to_string(),
                "the fibrous strings a child pulls off a stalk are the vascular bundles the experiment is about, and they are conserved matter here rather than a structure".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-099: turgor. There is no cell wall here to press against.
        MaterialRecipe {
            id: "plant/wilted-lettuce".to_string(),
            version: 1,
            canonical_key: "wilted_lettuce".to_string(),
            name: "wilted lettuce leaf".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["welker Salat".to_string(), "welkes Salatblatt".to_string()]),
                ("en".to_string(), vec!["limp lettuce".to_string(), "wilted salad leaf".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.9)),
            components: vec![
                component("water", 0.9),
                component("cellulose", 0.014),
                component("glucose", 0.006),
                component("chlorophyll", 0.0004),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.0796,
                upper: 0.0796,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a limp leaf".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("a lettuce leaf that has gone limp: still 90% water, and short of the few percent that would make it crisp".to_string()),
            lot_assumptions: vec![
                "a wilted leaf has lost only a small share of its water; the difference between crisp and limp is a few percent of mass and an enormous difference in stiffness, which is the point and is exactly what a composition cannot express".to_string(),
                "TURGOR IS NOT MODELLED. A leaf goes crisp because water enters each cell by osmosis until the protoplast presses on a rigid cell wall, and this bench has no cells, no walls and no osmotic potential. Soaking this material in fresh water changes nothing about it".to_string(),
                "the chlorophyll is carried so the leaf is green matter rather than anonymous solids, and for no other reason".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-100: plasmolysis. Same missing model as the lettuce, seen
        // from the other side.
        MaterialRecipe {
            id: "plant/onion-epidermis".to_string(),
            version: 1,
            canonical_key: "onion_cells".to_string(),
            name: "onion epidermis".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Zwiebelhaut".to_string(), "Zwiebelepidermis".to_string()]),
                ("en".to_string(), vec!["onion skin cells".to_string(), "onion epidermal strip".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.03)),
            components: vec![
                component("water", 0.89),
                component("glucose", 0.04),
                component("sucrose", 0.02),
                component("cellulose", 0.012),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.038,
                upper: 0.038,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a peeled epidermal strip".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("the transparent skin peeled from an onion scale: the layer a microscope slide is made from, as a composition".to_string()),
            lot_assumptions: vec![
                "this is the epidermal peel rather than the whole bulb, which is why it is a separate material from the onion already on the shelf: one is a thing you eat and the other is a thing you look through".to_string(),
                "PLASMOLYSIS IS NOT MODELLED. Strong salt solution pulls water out of a plant cell and the protoplast shrinks away from its wall - the observation this row is about - and there is no cell here to shrink. The salt solution outside it is computed correctly and does nothing to the strip".to_string(),
                "microscopy is out of scope generally; nothing on this bench is observed at cell scale".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // mat-025's other half. The thermoplastic is the object that DOES
        // soften, and without it the thermoset's "does not" is a sentence
        // with nothing to be measured against.
        MaterialRecipe {
            id: "polymer/thermoplastic-sheet".to_string(),
            version: 1,
            canonical_key: "thermoplastic".to_string(),
            name: "thermoplastic sheet".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Thermoplast".to_string(), "thermoplastische Folie".to_string(), "Polyethylenplatte".to_string()]),
                ("en".to_string(), vec!["polyethylene sheet".to_string(), "moulded plastic".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.95)),
            components: vec![component("PE", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a moulded sheet or offcut".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: vec![heat_response(1.82, Some(403.15), 673.15, "A moulded high-density polyethylene article. 130 C is the CRYSTALLINE MELT, and it is the threshold this bench uses because it is the one a hot-air gun or a pan of oil actually reaches and the one that lets the object be reshaped. Polyethylene's glass transition is far below room temperature and is not modelled at all; for the amorphous thermoplastics - polystyrene, PVC, acrylic - it is the glass transition rather than a melt that does this job, and this row does not speak for them. Crystallinity, molecular weight and any plasticiser move the melt by tens of kelvin. The 400 C figure is the onset of thermal decomposition and not a boiling point; no degradation product is named, and no viscosity, no rate of flow and no mould-filling behaviour is claimed.")],
            preparation: Some("a moulded high-density polyethylene article, resolved in full as the installed PE species".to_string()),
            lot_assumptions: vec![
                "polyethylene HAS a repeat unit, so unlike the cured thermoset beside it this object resolves entirely into the installed PE species and its solvent and reaction chemistry is that species'. The recipe adds the one thing a species record does not carry: what heat does to the ARTICLE, which is a question about chains sliding rather than about a molecule".to_string(),
                "high-density polyethylene is the stand-in for the whole thermoplastic family here. The amorphous thermoplastics soften at a glass transition rather than at a crystalline melt, and reading this row as a figure for polystyrene or PVC would be wrong by a hundred kelvin in either direction".to_string(),
                "softening changes the sentence and nothing else: there is no shape on this bench, so a softened object can be described as mouldable and cannot be moulded".to_string(),
                "recycling by melting is exactly what this threshold is, and the bench does not model the degradation that limits how many times it can be done".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // mat-025: the thermoset has no melting point, and that is a
        // claim rather than a gap - a cured network has none in reality
        // either, because it decomposes instead.
        MaterialRecipe {
            id: "polymer/thermoset-resin".to_string(),
            version: 1,
            canonical_key: "thermoset_resin".to_string(),
            name: "cured thermoset resin".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Duroplast".to_string(), "ausgehärtetes Harz".to_string()]),
                ("en".to_string(), vec!["cured resin".to_string(), "thermosetting plastic".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.2)),
            components: Vec::new(),
            unresolved_fraction: Some(FractionRange {
                lower: 1.0,
                upper: 1.0,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a cured moulded block".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: vec![
                MaterialRole::ConservedUnresolvedSolid {
                    srgb: [214, 198, 160],
                    colour_word: "off-white".to_string(),
                },
                heat_response(1.5, None, 573.15, "A cured epoxy or phenolic network. It has NO softening point, and that is a claim rather than a gap: the chains are joined to one another by covalent cross-links, so there are no separate chains left to slide and the object cannot melt at any temperature. It does have a glass transition - a cured epoxy's usually falls between 100 and 200 C - above which the network turns rubbery, and this bench deliberately does not model that, because a rubbery thermoset still holds its shape and still cannot be moulded, which is the distinction the row exists to make. The 300 C figure is the onset of thermal decomposition; the char, the smoke and the volatiles that come off it are real products this bench has no formulas for and does not claim, so the ledger is untouched and only the sentence changes."),
            ],
            preparation: Some("a block of cured thermosetting resin: cross-linked, wholly unresolved, and with no melting point to reach at any temperature".to_string()),
            lot_assumptions: vec![
                "an epoxy or phenolic network has no repeat unit that could be dispensed as a species, so the block is conserved whole. That is the honest reading of a material whose identity IS its cross-linking".to_string(),
                "the absence of a melting point here is correct rather than convenient: a cured thermoset does not melt, it decomposes, and the reviewed heat-response row says so as an absence - no softening temperature at all - rather than as a very large number".to_string(),
                "the glass transition a cured epoxy does have, usually between 100 and 200 C, is not modelled. Above it the network turns rubbery and still holds its shape and still cannot be moulded, so it changes nothing this row is about".to_string(),
                "the char, the smoke and the loss of strength that follow decomposition are real and are not modelled: the bench names the decomposition and leaves the ledger alone, having no formula for the products".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // th-101. Nucleation is the whole mechanism and there is none.
        MaterialRecipe {
            id: "laboratory/boiling-chips".to_string(),
            version: 1,
            canonical_key: "boiling_chips".to_string(),
            name: "boiling chips".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Siedesteinchen".to_string(), "Siedeperlen".to_string()]),
                ("en".to_string(), vec!["boiling stones".to_string(), "anti-bumping granules".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.6)),
            components: vec![
                component("SiO2", 0.92),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.08,
                upper: 0.08,
            }),
            physical_form: MaterialPhysicalForm::Granules,
            roles: Vec::new(),
            preparation: Some("porous silica boiling chips: mostly silica, with the pore structure that matters conserved as nothing at all".to_string()),
            lot_assumptions: vec![
                "the composition is the least interesting thing about a boiling chip. What it does is trapped air in its pores giving vapour somewhere to form, and POROSITY IS NOT A PROPERTY THIS BENCH HAS".to_string(),
                "BUMPING IS NOT MODELLED either, so there is nothing for the chips to prevent. Superheated water on this bench boils when it is disturbed, which is a separate mechanism the corpus already exercises without chips; adding chips changes no run".to_string(),
                "the chips are therefore present, correct in composition, and inert - and the row they close is closed against the parser rather than against the question".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // mat-072: the cooling is real; the cell reaction it is supposed
        // to slow is not here at all.
        MaterialRecipe {
            id: "household/alkaline-battery-electrolyte".to_string(),
            version: 1,
            canonical_key: "battery_electrolyte".to_string(),
            name: "alkaline battery electrolyte".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Batterieelektrolyt".to_string(), "Alkalielektrolyt".to_string()]),
                ("en".to_string(), vec!["potassium hydroxide electrolyte".to_string(), "cell electrolyte".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.29)),
            components: vec![
                component("KOH", 0.3),
                component("water", 0.7),
            ],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::HomogeneousLiquid,
            roles: Vec::new(),
            preparation: Some("the electrolyte inside an alkaline cell: 30% potassium hydroxide solution, resolved in full".to_string()),
            lot_assumptions: vec![
                "30% w/w potassium hydroxide is the ordinary strength of an alkaline cell's electrolyte and it is resolved completely, so the vessel really does hold a strong base and reports its pH".to_string(),
                "IT IS NOT A BATTERY. There is no zinc, no manganese dioxide, no separator and no circuit, so nothing discharges and there is no reaction for cooling to slow. What a run shows is a strong alkali getting colder, which is arithmetic on a heat capacity and not electrochemistry".to_string(),
                "this material is deliberately NOT called a battery: naming it for the liquid is what keeps the missing cell visible".to_string(),
                "it is corrosive, and the safety screen sees that through the hydroxide it resolves".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-006. Setting is protein coagulation and starch
        // gelatinisation; the bench has neither.
        // mat-058. A sealed cell is a coherent object on purpose: it keeps
        // its own mass and does not empty its insides into the beaker.
        MaterialRecipe {
            id: "battery/alkaline-cell".to_string(),
            version: 1,
            canonical_key: "alkaline_battery".to_string(),
            name: "alkaline battery cell".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Alkalibatterie".to_string(), "Alkali-Mangan-Zelle".to_string()]),
                ("en".to_string(), vec!["alkaline cell".to_string(), "zinc-manganese dioxide cell".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(2.9)),
            components: vec![
                component("MnO2", 0.35),
                component("Fe", 0.2),
                component("Zn", 0.15),
                component("water", 0.09),
                component("KOH", 0.06),
                component("graphite", 0.04),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.11,
                upper: 0.11,
            }),
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a sealed cylindrical cell".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: vec![
                MaterialRole::CoherentObject,
                MaterialRole::SealedCell {
                    open_circuit_volts: 1.5,
                    reaction: "Zn + 2 MnO2 -> ZnO + Mn2O3".to_string(),
                    why: "the zinc powder is the anode and gives up electrons as it turns to zinc oxide; the manganese dioxide is the cathode and takes them as it turns to manganese(III) oxide; and the potassium hydroxide paste between the two carries hydroxide ions from one to the other and is not used up. Nothing crosses the steel case, so nothing enters or leaves the cell while it works - the atoms inside are only rearranged, and a flat battery weighs exactly what a fresh one does.".to_string(),
                    boundary: "The reaction is NAMED AND NOT RUN. Neither ZnO nor Mn2O3 is an installed species here and no charge is tracked, so a reaction that moved matter would have to invent both its products and its bookkeeping; the ledger is untouched and the object's mass is conserved by construction rather than by arithmetic over products. The bench does not open the case: state of charge, capacity in ampere-hours, internal resistance, self-discharge and the way the voltage sags under load are all outside it, and so is what happens if the cell is short-circuited, heated or opened. 1.5 V is the NOMINAL open-circuit figure: a fresh cell reads nearer 1.6 V and one under load reads less. The composition is a class figure for a consumer cylindrical cell and varies by size and by maker.".to_string(),
                    source: SEALED_CELL_CITATION.to_string(),
                },
            ],
            preparation: Some("a sealed consumer alkaline cell: a zinc anode, a manganese-dioxide cathode and a potassium-hydroxide paste in a steel can, kept whole".to_string()),
            lot_assumptions: vec![
                "the cell is a COHERENT OBJECT: its components are recorded inside it and are not dispensed into the beaker. That is the whole point - a sealed cell that emptied its zinc, its manganese dioxide and its caustic paste into a vessel the moment it was put down would be a description of a battery that had been cut open, and every route on this bench would then narrate the wrong experiment".to_string(),
                "the mass fractions are a class figure for a consumer cylindrical alkaline cell as commonly tabulated - manganese dioxide the largest single fraction, then the steel can, then the zinc, with the potassium hydroxide electrolyte and its water under a fifth between them - and they are recorded for the record rather than acted on. Size and maker move every one of them".to_string(),
                "the conserved eleven percent is the separator, the brass current collector, the seals, the plastic label and the cathode binder: real mass with no species this registry could honestly name".to_string(),
                "no brand is named or implied anywhere in this recipe, and none is needed: what makes an alkaline cell an alkaline cell is its chemistry".to_string(),
                "a battery is a corrosion cell somebody built on purpose, which is why the route that speaks for this object is the corrosion route. What separates them is that this one's electrodes and electrolyte were chosen and sealed in".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // mat-071. The post is dispensed as lead on purpose: the crust is
        // a corrosion verdict, and the corrosion route reads metal in the
        // vessel rather than objects beside it.
        MaterialRecipe {
            id: "battery/lead-terminal".to_string(),
            version: 1,
            canonical_key: "battery_terminal".to_string(),
            name: "lead battery terminal".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Batteriepol".to_string(), "Bleipol".to_string()]),
                ("en".to_string(), vec!["battery post".to_string(), "lead terminal".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(11.34)),
            components: vec![component("Pb", 1.0)],
            unresolved_fraction: None,
            physical_form: MaterialPhysicalForm::CompositeObject {
                geometry: Some(MaterialGeometry {
                    shape: Some("a cast lead post".to_string()),
                    surface_area_m2: None,
                    characteristic_length_m: None,
                    piece: PieceShape::Grain,
                }),
            },
            roles: Vec::new(),
            preparation: Some("the cast lead post of a lead-acid battery, with the thin film of sulfuric-acid electrolyte that creeps up it".to_string()),
            lot_assumptions: vec![
                "the post is resolved as pure lead. A real one is a lead alloy - antimony or calcium, a percent or two - which changes how it casts and how fast it corrodes and is not represented; the bench holds the metal and not the grade".to_string(),
                "THE ELECTROLYTE FILM IS NOT RESOLVED, and that is deliberate rather than an omission. Sulfuric acid put into this vessel as a species would be free acidity, the displacement route would own the beaker, and the answer would become 'lead in acid' - which is a different experiment from a lead post with a creeping film on it. The film is asserted from the object's identity instead, exactly as the chromium film of stainless steel is, and the corrosion route's ELECTROLYTE_CREEP row is where the bench keeps the sentence".to_string(),
                "the white crust is named and not weighed: no lead sulfate species is installed, so nothing is added to the ledger and the mass on the balance is the lead plus whatever was poured over it".to_string(),
                "LEAD IS TOXIC and a real battery post is handled with gloves and washed hands. Nothing on this bench can hurt anyone, which is exactly why the note belongs in the recipe".to_string(),
                "one chemistry is claimed here and it is the lead-acid one. A zinc-plated or copper contact grows a different crust - basic zinc carbonate, or a copper sulfate hydrate - by a different route, and this row does not speak for either".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        MaterialRecipe {
            id: "food/cake-batter".to_string(),
            version: 1,
            canonical_key: "cake_batter".to_string(),
            name: "cake batter".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Kuchenteig".to_string(), "Rührteig".to_string()]),
                ("en".to_string(), vec!["sponge batter".to_string(), "raw cake mixture".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(1.0)),
            components: vec![
                component("water", 0.28),
                component("starch", 0.24),
                component("sucrose", 0.2),
                component("cellulose", 0.01),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.27,
                upper: 0.27,
            }),
            physical_form: MaterialPhysicalForm::Suspension,
            roles: Vec::new(),
            preparation: Some("a plain sponge batter before baking: water, flour starch, sugar and a little fibre resolved, with the egg, fat and raising agent conserved".to_string()),
            lot_assumptions: vec![
                "the proportions are an explicit teaching figure for a simple sponge and not a recipe worth following".to_string(),
                "SETTING IS NOT MODELLED. A cake firms because its egg protein coagulates and its starch gelatinises, in that order, and this bench has neither transition. Heating this batter raises its temperature and boils off water; it never becomes a cake".to_string(),
                "the raising agent is in the conserved remainder, so no carbon dioxide is released and nothing rises. The baking-powder recipe already on the shelf does release gas, and pointing this batter at it would be a composition claim this recipe is not making".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
        // bio-022. The water that does the bursting is real inventory;
        // the hull that contains it is not a thing this bench has.
        MaterialRecipe {
            id: "food/popcorn-kernel".to_string(),
            version: 1,
            canonical_key: "popcorn_kernel".to_string(),
            name: "popcorn kernel".to_string(),
            aliases: BTreeMap::from([
                ("de".to_string(), vec!["Maiskorn".to_string(), "Puffmaiskorn".to_string()]),
                ("en".to_string(), vec!["corn kernel".to_string(), "popping corn".to_string()]),
            ]),
            basis: MaterialBasis::MassFraction,
            bulk_density: Some(density(0.85)),
            components: vec![
                component("water", 0.135),
                component("starch", 0.62),
                component("cellulose", 0.03),
            ],
            unresolved_fraction: Some(FractionRange {
                lower: 0.215,
                upper: 0.215,
            }),
            physical_form: MaterialPhysicalForm::Granules,
            roles: Vec::new(),
            preparation: Some("a whole popping-corn kernel: its starchy endosperm, its hull fibre and the 13.5% moisture that makes it pop, resolved".to_string()),
            lot_assumptions: vec![
                "13.5% moisture is the narrow window a kernel has to be in to pop at all - drier and wetter kernels both fail - and getting that number into the vessel is the most this recipe can do for the question".to_string(),
                "THE BURSTING IS NOT MODELLED. A kernel pops because its hull holds the steam in until about 180 degC and 9 atmospheres, and then fails. This bench has no hull, no containment and no fracture, so the water simply boils off. The pressure that does the work never builds".to_string(),
                "the starch that expands into foam is resolved and the protein is conserved; neither undergoes anything".to_string(),
            ],
            substitutions: Vec::new(),
            confidence: MaterialConfidence::Surrogate,
            expansion_policy: MaterialExpansionPolicy::Fixed,
            evidence: evidence(),
        },
    ]
}
