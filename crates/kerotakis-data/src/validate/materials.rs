//! Material recipe validation rules on [`Validator`].

use super::*;

impl Validator<'_> {
    pub(super) fn validate_material_recipes(&mut self) {
        let mut ids = HashSet::new();
        let mut keys = HashSet::new();
        let mut material_names = HashSet::new();
        let species_names = self
            .document
            .identities
            .iter()
            .flat_map(|identity| {
                std::iter::once(identity.id.as_str())
                    .chain(std::iter::once(identity.name.as_str()))
                    .chain(identity.synonyms.iter().map(String::as_str))
            })
            .map(normalize_name)
            .collect::<HashSet<_>>();

        for (index, recipe) in self.document.material_recipes.clone().iter().enumerate() {
            let path = format!("material_recipes[{index}]");
            self.record_id(&path, &recipe.id, &mut ids);
            self.nonempty(&format!("{path}.canonical_key"), &recipe.canonical_key);
            self.nonempty(&format!("{path}.name"), &recipe.name);
            if recipe.version == 0 {
                self.issue(format!("{path}.version"), "must be at least one");
            }
            if !recipe.canonical_key.trim().is_empty()
                && !keys.insert(normalize_name(&recipe.canonical_key))
            {
                self.issue(format!("{path}.canonical_key"), "duplicate material key");
            }
            for (name_path, name) in [
                (format!("{path}.canonical_key"), &recipe.canonical_key),
                (format!("{path}.name"), &recipe.name),
            ] {
                if !name.trim().is_empty() && !material_names.insert(normalize_name(name)) {
                    self.issue(name_path.clone(), "duplicate material name or alias");
                }
                if species_names.contains(&normalize_name(name)) {
                    self.issue(
                        name_path,
                        format!("material name '{name}' overrides a canonical species"),
                    );
                }
            }

            for (language, aliases) in &recipe.aliases {
                self.nonempty(&format!("{path}.aliases language"), language);
                if aliases.is_empty() {
                    self.issue(
                        format!("{path}.aliases.{language}"),
                        "alias list must not be empty",
                    );
                }
                for alias in aliases {
                    self.nonempty(&format!("{path}.aliases.{language}"), alias);
                    if !alias.trim().is_empty() && !material_names.insert(normalize_name(alias)) {
                        self.issue(
                            format!("{path}.aliases.{language}"),
                            format!("duplicate material name or alias '{alias}'"),
                        );
                    }
                    if species_names.contains(&normalize_name(alias)) {
                        self.issue(
                            format!("{path}.aliases.{language}"),
                            format!("material alias '{alias}' overrides a canonical species"),
                        );
                    }
                }
            }

            if recipe.components.is_empty() && recipe.roles.is_empty() {
                self.issue(
                    format!("{path}.components"),
                    "recipe has neither resolved components nor a modeled material role",
                );
            }
            if let Some(density) = &recipe.bulk_density {
                self.numeric(
                    &format!("{path}.bulk_density"),
                    density,
                    Some(Dimension::MassDensity),
                );
                if density.value <= 0.0 {
                    self.issue(format!("{path}.bulk_density.value"), "must be positive");
                }
            }
            for (role_index, role) in recipe.roles.iter().enumerate() {
                let role_path = format!("{path}.roles[{role_index}]");
                match role {
                    MaterialRole::CoherentObject => {
                        if !matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::CompositeObject { .. }
                        ) {
                            self.issue(
                                role_path,
                                "a coherent object requires composite_object form",
                            );
                        }
                    }
                    MaterialRole::OsmoticMembrane {
                        internal_osmolarity_mol_per_litre,
                    } => {
                        if !internal_osmolarity_mol_per_litre.is_finite()
                            || *internal_osmolarity_mol_per_litre <= 0.0
                        {
                            self.issue(
                                format!("{role_path}.internal_osmolarity_mol_per_litre"),
                                "must be finite and positive",
                            );
                        }
                        if !recipe
                            .roles
                            .iter()
                            .any(|r| matches!(r, MaterialRole::CoherentObject))
                        {
                            self.issue(
                                role_path,
                                "an osmotic membrane requires a coherent object role",
                            );
                        }
                    }
                    MaterialRole::BrowningSurface => {
                        if !recipe
                            .roles
                            .iter()
                            .any(|r| matches!(r, MaterialRole::CoherentObject))
                        {
                            self.issue(
                                role_path,
                                "a browning surface requires a coherent object role",
                            );
                        }
                    }
                    MaterialRole::FattySoapEquivalent { moles_per_gram } => {
                        if !moles_per_gram.is_finite() || *moles_per_gram <= 0.0 {
                            self.issue(
                                format!("{role_path}.moles_per_gram"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::FoamStabilizer {
                        trapping_efficiency,
                        gas_volume_fraction,
                        half_life_seconds,
                        saturation_amount,
                    } => {
                        if !(0.0..=1.0).contains(trapping_efficiency) {
                            self.issue(
                                format!("{role_path}.trapping_efficiency"),
                                "must be within 0..=1",
                            );
                        }
                        if !(0.0..1.0).contains(gas_volume_fraction) {
                            self.issue(
                                format!("{role_path}.gas_volume_fraction"),
                                "must be within 0..<1",
                            );
                        }
                        if !half_life_seconds.is_finite() || *half_life_seconds <= 0.0 {
                            self.issue(
                                format!("{role_path}.half_life_seconds"),
                                "must be finite and positive",
                            );
                        }
                        if !saturation_amount.is_finite() || *saturation_amount <= 0.0 {
                            self.issue(
                                format!("{role_path}.saturation_amount"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::OpaquePigment {
                        absorption,
                        scattering,
                    } => {
                        const EXPECTED_BANDS: usize = 16;
                        if absorption.len() != EXPECTED_BANDS {
                            self.issue(
                                format!("{role_path}.absorption"),
                                format!("must contain exactly {EXPECTED_BANDS} visible bands"),
                            );
                        }
                        if scattering.len() != EXPECTED_BANDS {
                            self.issue(
                                format!("{role_path}.scattering"),
                                format!("must contain exactly {EXPECTED_BANDS} visible bands"),
                            );
                        }
                        for (band, value) in absorption.iter().enumerate() {
                            if !value.is_finite() || *value < 0.0 {
                                self.issue(
                                    format!("{role_path}.absorption[{band}]"),
                                    "must be finite and non-negative",
                                );
                            }
                        }
                        for (band, value) in scattering.iter().enumerate() {
                            if !value.is_finite() || *value <= 0.0 {
                                self.issue(
                                    format!("{role_path}.scattering[{band}]"),
                                    "must be finite and positive",
                                );
                            }
                        }
                    }
                    MaterialRole::CharringCatalyst {
                        carbon_retention_fraction,
                    } => {
                        if !carbon_retention_fraction.is_finite()
                            || !(0.0..=1.0).contains(carbon_retention_fraction)
                        {
                            self.issue(
                                format!("{role_path}.carbon_retention_fraction"),
                                "must be finite and between 0 and 1",
                            );
                        }
                    }
                    MaterialRole::SootCollector => {}
                    MaterialRole::PeroxideBleachEquivalent {
                        moles_h2o2_per_gram,
                    } => {
                        if !moles_h2o2_per_gram.is_finite() || *moles_h2o2_per_gram <= 0.0 {
                            self.issue(
                                format!("{role_path}.moles_h2o2_per_gram"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::LiquidColourTrace {
                        saturation_g_per_litre,
                        ..
                    } => {
                        if !saturation_g_per_litre.is_finite() || *saturation_g_per_litre <= 0.0 {
                            self.issue(
                                format!("{role_path}.saturation_g_per_litre"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::AnthocyaninShelfLife {
                        shelf_life_days,
                        alcohol_extension_factor,
                    } => {
                        if !shelf_life_days.is_finite() || *shelf_life_days <= 0.0 {
                            self.issue(
                                format!("{role_path}.shelf_life_days"),
                                "must be finite and positive",
                            );
                        }
                        if !alcohol_extension_factor.is_finite() || *alcohol_extension_factor < 1.0
                        {
                            self.issue(
                                format!("{role_path}.alcohol_extension_factor"),
                                "must be finite and at least one",
                            );
                        }
                    }
                    MaterialRole::DoughMatrix {
                        gluten_fraction_of_unresolved,
                        gas_retention_efficiency,
                    } => {
                        if !gluten_fraction_of_unresolved.is_finite()
                            || !(0.0..=1.0).contains(gluten_fraction_of_unresolved)
                        {
                            self.issue(
                                format!("{role_path}.gluten_fraction_of_unresolved"),
                                "must be finite and within 0..=1",
                            );
                        }
                        if !gas_retention_efficiency.is_finite()
                            || !(0.0..=1.0).contains(gas_retention_efficiency)
                        {
                            self.issue(
                                format!("{role_path}.gas_retention_efficiency"),
                                "must be finite and within 0..=1",
                            );
                        }
                    }
                    MaterialRole::PeroxidaseSource {
                        relative_activity_per_gram,
                    } => {
                        if !relative_activity_per_gram.is_finite()
                            || *relative_activity_per_gram < 0.0
                        {
                            self.issue(
                                format!("{role_path}.relative_activity_per_gram"),
                                "must be finite and non-negative",
                            );
                        }
                    }
                    MaterialRole::DissolvesInWater => {}
                    MaterialRole::HardWaterSequestrant {
                        moles_calcium_per_gram,
                    } => {
                        if !moles_calcium_per_gram.is_finite() || *moles_calcium_per_gram <= 0.0 {
                            self.issue(
                                format!("{role_path}.moles_calcium_per_gram"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::SurfaceTensionObject {
                        support_length_m_per_gram,
                        ..
                    } => {
                        if !support_length_m_per_gram.is_finite()
                            || *support_length_m_per_gram < 0.0
                        {
                            self.issue(
                                format!("{role_path}.support_length_m_per_gram"),
                                "must be finite and non-negative",
                            );
                        }
                    }
                    MaterialRole::SurfaceFloater { saturation_amount } => {
                        if !saturation_amount.is_finite() || *saturation_amount <= 0.0 {
                            self.issue(
                                format!("{role_path}.saturation_amount"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::SurfaceTensionReducer {
                        saturation_amount,
                        max_cleared_fraction,
                    } => {
                        if !saturation_amount.is_finite() || *saturation_amount <= 0.0 {
                            self.issue(
                                format!("{role_path}.saturation_amount"),
                                "must be finite and positive",
                            );
                        }
                        if !(0.0..=1.0).contains(max_cleared_fraction) {
                            self.issue(
                                format!("{role_path}.max_cleared_fraction"),
                                "must be within 0..=1",
                            );
                        }
                    }
                    MaterialRole::SurfaceColourant { .. } => {}
                    MaterialRole::FermentationCulture {
                        reference_rate_per_second_per_gram_per_litre,
                        optimum_temperature_k,
                        temperature_width_k,
                        rate_evidence,
                        ..
                    } => {
                        // The rate's own evidence, checked exactly as a
                        // component's is. A culture rate is the one number
                        // in this role a reader could mistake for a
                        // measurement, so the field that says what it rests
                        // on must name a source this document actually
                        // carries rather than a slug somebody typed.
                        self.evidence(
                            &format!("{role_path}.rate_evidence"),
                            &rate_evidence.source_id,
                            &rate_evidence.method,
                        );
                        if !reference_rate_per_second_per_gram_per_litre.is_finite()
                            || *reference_rate_per_second_per_gram_per_litre <= 0.0
                        {
                            self.issue(
                                format!("{role_path}.reference_rate_per_second_per_gram_per_litre"),
                                "must be finite and positive",
                            );
                        }
                        if !optimum_temperature_k.is_finite() || *optimum_temperature_k <= 0.0 {
                            self.issue(
                                format!("{role_path}.optimum_temperature_k"),
                                "must be finite and positive",
                            );
                        }
                        if !temperature_width_k.is_finite() || *temperature_width_k <= 0.0 {
                            self.issue(
                                format!("{role_path}.temperature_width_k"),
                                "must be finite and positive",
                            );
                        }
                    }
                    // The catalyst key is deliberately NOT checked against
                    // the species table here: an enzyme is not a registry
                    // identity, which is the whole reason this role exists.
                    // `kerotakis-core` owns the catalogue and its own test
                    // checks every recipe's key against it.
                    MaterialRole::EnzymeSource {
                        enzyme,
                        catalyst_equivalent_per_gram,
                        denatures_above_k,
                    } => {
                        self.nonempty(&format!("{role_path}.enzyme"), enzyme);
                        if !catalyst_equivalent_per_gram.is_finite()
                            || *catalyst_equivalent_per_gram <= 0.0
                        {
                            self.issue(
                                format!("{role_path}.catalyst_equivalent_per_gram"),
                                "must be finite and positive",
                            );
                        }
                        if !denatures_above_k.is_finite() || *denatures_above_k <= 0.0 {
                            self.issue(
                                format!("{role_path}.denatures_above_k"),
                                "must be finite and positive",
                            );
                        }
                        // An enzyme source has to have something to carry
                        // the enzyme in. A fully resolved recipe keeps no
                        // conserved remainder, and the activity model
                        // reads the dose from the dispensed amount that
                        // remainder pins.
                        if recipe.unresolved_fraction.is_none() {
                            self.issue(
                                format!("{role_path}.unresolved_fraction"),
                                "an enzyme-source role requires an unresolved fraction to carry it",
                            );
                        }
                    }
                    MaterialRole::UvAttenuation {
                        spf,
                        uva_protection_factor,
                        film_mg_per_cm2,
                        mechanism,
                        boundary,
                        source,
                    } => {
                        self.nonempty(&format!("{role_path}.mechanism"), mechanism);
                        self.nonempty(&format!("{role_path}.boundary"), boundary);
                        self.nonempty(&format!("{role_path}.source"), source);
                        // A factor below one would transmit more light than
                        // arrived; a film of nothing protects nothing.
                        for (name, value) in [
                            ("spf", spf),
                            ("uva_protection_factor", uva_protection_factor),
                        ] {
                            if !value.is_finite() || *value < 1.0 {
                                self.issue(
                                    format!("{role_path}.{name}"),
                                    "must be finite and at least 1",
                                );
                            }
                        }
                        if !film_mg_per_cm2.is_finite() || *film_mg_per_cm2 <= 0.0 {
                            self.issue(
                                format!("{role_path}.film_mg_per_cm2"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::SealedCell {
                        open_circuit_volts,
                        reaction,
                        why,
                        boundary,
                        source,
                    } => {
                        self.nonempty(&format!("{role_path}.reaction"), reaction);
                        self.nonempty(&format!("{role_path}.why"), why);
                        self.nonempty(&format!("{role_path}.boundary"), boundary);
                        self.nonempty(&format!("{role_path}.source"), source);
                        if !open_circuit_volts.is_finite() || *open_circuit_volts <= 0.0 {
                            self.issue(
                                format!("{role_path}.open_circuit_volts"),
                                "must be finite and positive",
                            );
                        }
                        // A sealed cell is a sealed OBJECT. The whole
                        // claim is that nothing crosses the case, which
                        // needs the case, and the coherent-object role is
                        // where this registry keeps one.
                        if !recipe
                            .roles
                            .iter()
                            .any(|r| matches!(r, MaterialRole::CoherentObject))
                        {
                            self.issue(role_path, "a sealed cell requires a coherent object role");
                        }
                    }
                    MaterialRole::PolymerHeatResponse {
                        specific_heat_j_per_g_k,
                        softens_above_k,
                        chars_above_k,
                        boundary,
                        source,
                    } => {
                        self.nonempty(&format!("{role_path}.boundary"), boundary);
                        self.nonempty(&format!("{role_path}.source"), source);
                        if !specific_heat_j_per_g_k.is_finite() || *specific_heat_j_per_g_k <= 0.0 {
                            self.issue(
                                format!("{role_path}.specific_heat_j_per_g_k"),
                                "must be finite and positive",
                            );
                        }
                        if !chars_above_k.is_finite() || *chars_above_k <= 0.0 {
                            self.issue(
                                format!("{role_path}.chars_above_k"),
                                "must be finite and positive",
                            );
                        }
                        // A polymer that softened only after it had already
                        // decomposed would be describing an object that
                        // cannot exist, and the ordering is the whole
                        // content of the thermoplastic row.
                        if let Some(softens) = softens_above_k {
                            if !softens.is_finite() || *softens <= 0.0 {
                                self.issue(
                                    format!("{role_path}.softens_above_k"),
                                    "must be finite and positive",
                                );
                            } else if softens >= chars_above_k {
                                self.issue(
                                    format!("{role_path}.softens_above_k"),
                                    "must be below chars_above_k",
                                );
                            }
                        }
                        // The role speaks for a solid object. A poured
                        // liquid has no shape to lose.
                        if matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::HomogeneousLiquid
                                | MaterialPhysicalForm::GasMixture
                        ) {
                            self.issue(
                                format!("{role_path}.physical_form"),
                                "a polymer heat-response role requires a solid physical form",
                            );
                        }
                    }
                    MaterialRole::BulkElectricalResistivity {
                        ohm_m,
                        span_lower_ohm_m,
                        span_upper_ohm_m,
                        boundary,
                        source,
                    } => {
                        self.nonempty(&format!("{role_path}.boundary"), boundary);
                        self.nonempty(&format!("{role_path}.source"), source);
                        for (field, value) in [
                            ("ohm_m", *ohm_m),
                            ("span_lower_ohm_m", *span_lower_ohm_m),
                            ("span_upper_ohm_m", *span_upper_ohm_m),
                        ] {
                            if !value.is_finite() || value <= 0.0 {
                                self.issue(
                                    format!("{role_path}.{field}"),
                                    "must be finite and positive",
                                );
                            }
                        }
                        // The span is the honesty of the row, so it has to
                        // BE a span and the value has to sit inside it. A
                        // reading quoted outside the range its own row says
                        // the class covers is the defect this check exists
                        // to catch, not a rounding question.
                        if span_lower_ohm_m > span_upper_ohm_m {
                            self.issue(
                                format!("{role_path}.span_lower_ohm_m"),
                                "must not exceed span_upper_ohm_m",
                            );
                        } else if ohm_m < span_lower_ohm_m || ohm_m > span_upper_ohm_m {
                            self.issue(
                                format!("{role_path}.ohm_m"),
                                "must lie within the declared span",
                            );
                        }
                        // A resistivity is a property of a solid object.
                        // Declaring it on a liquid or a gas would claim a
                        // reading the dry-solid meter never takes.
                        if matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::HomogeneousLiquid
                                | MaterialPhysicalForm::GasMixture
                        ) {
                            self.issue(
                                format!("{role_path}.physical_form"),
                                "a bulk electrical resistivity role requires a solid physical form",
                            );
                        }
                    }
                    MaterialRole::UnresolvedResidueVisual { colour_word, .. } => {
                        self.nonempty(&format!("{role_path}.colour_word"), colour_word);
                        if recipe.unresolved_fraction.is_none_or(|f| f.upper <= 0.0) {
                            self.issue(
                                format!("{role_path}.unresolved_fraction"),
                                "a residue-visual role requires a positive unresolved fraction",
                            );
                        }
                    }
                    MaterialRole::ConservedUnresolvedSolid { colour_word, .. } => {
                        self.nonempty(&format!("{role_path}.colour_word"), colour_word);
                        // The role exists to keep a *solid* honest. Declaring
                        // it on a liquid or a gas would let a recipe describe
                        // matter the liquid/gas bookkeeping already owns.
                        if matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::HomogeneousLiquid
                                | MaterialPhysicalForm::Suspension
                                | MaterialPhysicalForm::GasMixture
                        ) {
                            self.issue(
                                format!("{role_path}.physical_form"),
                                "a conserved unresolved solid role requires a solid physical form",
                            );
                        }
                        // The role speaks for the whole material. A recipe
                        // with resolved components already reports those
                        // species, and letting both describe one vessel
                        // would name the same matter twice.
                        if !recipe.unresolved_fraction.is_some_and(|fraction| {
                            (fraction.lower - 1.0).abs() < 1e-12
                                && (fraction.upper - 1.0).abs() < 1e-12
                        }) {
                            self.issue(
                                format!("{role_path}.unresolved_fraction"),
                                "a conserved unresolved solid role requires a fully unresolved recipe",
                            );
                        }
                    }
                    MaterialRole::ConservedUnresolvedLiquid => {
                        if !matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::HomogeneousLiquid
                        ) {
                            self.issue(
                                format!("{role_path}.physical_form"),
                                "a conserved unresolved liquid role requires homogeneous_liquid form",
                            );
                        }
                        if !recipe.unresolved_fraction.is_some_and(|fraction| {
                            (fraction.lower - 1.0).abs() < 1e-12
                                && (fraction.upper - 1.0).abs() < 1e-12
                        }) {
                            self.issue(
                                format!("{role_path}.unresolved_fraction"),
                                "a conserved unresolved liquid role requires a fully unresolved recipe",
                            );
                        }
                    }
                    MaterialRole::AqueousImmiscibleLiquid { colour_word, .. } => {
                        if recipe.bulk_density.is_none() {
                            self.issue(
                                format!("{role_path}.bulk_density"),
                                "an immiscible liquid role requires recipe bulk density",
                            );
                        }
                        self.nonempty(&format!("{role_path}.colour_word"), colour_word);
                        if !matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::HomogeneousLiquid
                        ) {
                            self.issue(
                                format!("{role_path}.physical_form"),
                                "an immiscible liquid role requires homogeneous_liquid form",
                            );
                        }
                    }
                    MaterialRole::AqueousEmulsifier {
                        saturation_amount,
                        max_dispersed_fraction,
                        half_life_seconds,
                    } => {
                        if !saturation_amount.is_finite() || *saturation_amount <= 0.0 {
                            self.issue(
                                format!("{role_path}.saturation_amount"),
                                "must be finite and positive",
                            );
                        }
                        if !(0.0..=1.0).contains(max_dispersed_fraction) {
                            self.issue(
                                format!("{role_path}.max_dispersed_fraction"),
                                "must be within 0..=1",
                            );
                        }
                        if !half_life_seconds.is_finite() || *half_life_seconds <= 0.0 {
                            self.issue(
                                format!("{role_path}.half_life_seconds"),
                                "must be finite and positive",
                            );
                        }
                    }
                    MaterialRole::OpaqueLiquidColloid {
                        opacity_saturation_g_per_litre,
                        ..
                    } => {
                        if !opacity_saturation_g_per_litre.is_finite()
                            || *opacity_saturation_g_per_litre <= 0.0
                        {
                            self.issue(
                                format!("{role_path}.opacity_saturation_g_per_litre"),
                                "must be finite and positive",
                            );
                        }
                        if recipe.bulk_density.is_none() {
                            self.issue(
                                format!("{role_path}.bulk_density"),
                                "an opaque liquid colloid role requires recipe bulk density",
                            );
                        }
                        if !matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::HomogeneousLiquid
                        ) {
                            self.issue(
                                format!("{role_path}.physical_form"),
                                "an opaque liquid colloid role requires homogeneous_liquid form",
                            );
                        }
                    }
                    MaterialRole::AcidCurdlingColloid {
                        acid_species,
                        onset_moles_per_gram,
                        full_moles_per_gram,
                        max_curdled_fraction,
                        max_opacity_reduction,
                        ..
                    } => {
                        self.species_ref(&format!("{role_path}.acid_species"), acid_species);
                        if !onset_moles_per_gram.is_finite() || *onset_moles_per_gram < 0.0 {
                            self.issue(
                                format!("{role_path}.onset_moles_per_gram"),
                                "must be finite and non-negative",
                            );
                        }
                        if !full_moles_per_gram.is_finite()
                            || *full_moles_per_gram <= *onset_moles_per_gram
                        {
                            self.issue(
                                format!("{role_path}.full_moles_per_gram"),
                                "must be finite and greater than the onset dose",
                            );
                        }
                        if !(0.0..=1.0).contains(max_curdled_fraction) {
                            self.issue(
                                format!("{role_path}.max_curdled_fraction"),
                                "must be within 0..=1",
                            );
                        }
                        if !(0.0..=1.0).contains(max_opacity_reduction) {
                            self.issue(
                                format!("{role_path}.max_opacity_reduction"),
                                "must be within 0..=1",
                            );
                        }
                        if !recipe
                            .roles
                            .iter()
                            .any(|role| matches!(role, MaterialRole::OpaqueLiquidColloid { .. }))
                        {
                            self.issue(
                                role_path.clone(),
                                "an acid-curdling role requires an opaque liquid colloid role",
                            );
                        }
                        if !matches!(
                            recipe.physical_form,
                            MaterialPhysicalForm::HomogeneousLiquid
                        ) {
                            self.issue(
                                format!("{role_path}.physical_form"),
                                "an acid-curdling colloid role requires homogeneous_liquid form",
                            );
                        }
                    }
                }
            }
            let mut component_species = HashSet::new();
            let mut lower_sum = 0.0;
            let mut upper_sum = 0.0;
            for (component_index, component) in recipe.components.iter().enumerate() {
                let component_path = format!("{path}.components[{component_index}]");
                // The registry ships in two files, and a jar may hold what the
                // second one has.
                if !is_bulk_species(&component.species_id) {
                    self.species_ref(
                        &format!("{component_path}.species_id"),
                        &component.species_id,
                    );
                }
                if !component_species.insert(component.species_id.clone()) {
                    self.issue(
                        format!("{component_path}.species_id"),
                        "duplicate component species",
                    );
                }
                self.fraction_range(&format!("{component_path}.fraction"), component.fraction);
                lower_sum += component.fraction.lower;
                upper_sum += component.fraction.upper;
                self.evidence(
                    &format!("{component_path}.evidence"),
                    &component.evidence.source_id,
                    &component.evidence.method,
                );
                if matches!(recipe.expansion_policy, MaterialExpansionPolicy::Fixed)
                    && (component.fraction.upper - component.fraction.lower).abs() > 1e-12
                {
                    self.issue(
                        format!("{component_path}.fraction"),
                        "fixed expansion requires an exact component fraction",
                    );
                }
            }
            if upper_sum > 1.0 + 1e-12 {
                self.issue(
                    format!("{path}.components"),
                    format!("upper component fractions sum to {upper_sum}; expected at most one"),
                );
            }
            if lower_sum > 1.0 + 1e-12 {
                self.issue(
                    format!("{path}.components"),
                    format!("lower component fractions sum to {lower_sum}; expected at most one"),
                );
            }
            let remainder = FractionRange {
                lower: (1.0 - upper_sum).max(0.0),
                upper: (1.0 - lower_sum).max(0.0),
            };
            match recipe.unresolved_fraction {
                Some(unresolved) => {
                    self.fraction_range(&format!("{path}.unresolved_fraction"), unresolved);
                    if unresolved.lower > remainder.lower + 1e-12
                        || unresolved.upper < remainder.upper - 1e-12
                    {
                        self.issue(
                            format!("{path}.unresolved_fraction"),
                            format!(
                                "must contain the conserved remainder {}..{}",
                                remainder.lower, remainder.upper
                            ),
                        );
                    }
                }
                None if remainder.upper > 1e-12 => self.issue(
                    format!("{path}.unresolved_fraction"),
                    format!("missing conserved remainder up to {}", remainder.upper),
                ),
                None => {}
            }

            if let MaterialPhysicalForm::CompositeObject {
                geometry: Some(geometry),
            } = &recipe.physical_form
            {
                if geometry
                    .surface_area_m2
                    .is_some_and(|value| !value.is_finite() || value <= 0.0)
                {
                    self.issue(
                        format!("{path}.physical_form.geometry.surface_area_m2"),
                        "must be finite and positive",
                    );
                }
                if geometry
                    .characteristic_length_m
                    .is_some_and(|value| !value.is_finite() || value <= 0.0)
                {
                    self.issue(
                        format!("{path}.physical_form.geometry.characteristic_length_m"),
                        "must be finite and positive",
                    );
                }
            }

            for (substitution_index, substitution) in recipe.substitutions.iter().enumerate() {
                let substitution_path = format!("{path}.substitutions[{substitution_index}]");
                if !component_species.contains(&substitution.component_species_id) {
                    self.issue(
                        format!("{substitution_path}.component_species_id"),
                        "substitution target is not a recipe component",
                    );
                }
                self.species_ref(
                    &format!("{substitution_path}.substitute_species_id"),
                    &substitution.substitute_species_id,
                );
                if !substitution.ratio.is_finite() || substitution.ratio <= 0.0 {
                    self.issue(
                        format!("{substitution_path}.ratio"),
                        "must be finite and positive",
                    );
                }
                self.evidence(
                    &format!("{substitution_path}.evidence"),
                    &substitution.evidence.source_id,
                    &substitution.evidence.method,
                );
            }

            if let MaterialExpansionPolicy::Seeded { salt } = &recipe.expansion_policy {
                self.nonempty(&format!("{path}.expansion_policy.salt"), salt);
            }
            if let MaterialPhysicalForm::Other { description } = &recipe.physical_form {
                self.nonempty(&format!("{path}.physical_form.description"), description);
            }
            for (assumption_index, assumption) in recipe.lot_assumptions.iter().enumerate() {
                self.nonempty(
                    &format!("{path}.lot_assumptions[{assumption_index}]"),
                    assumption,
                );
            }
            self.evidence(
                &format!("{path}.evidence"),
                &recipe.evidence.source_id,
                &recipe.evidence.method,
            );
        }
    }
}
