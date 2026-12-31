//! Named material recipes, component/role descriptors, and deterministic
//! expansion into canonical species.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Evidence, NumericRecord, RegistryDocument};

/// A versioned, reviewable description of a familiar mixture or object.
///
/// Fractions all use the recipe's common basis. A ranged recipe samples one
/// deterministic position through every component interval; this preserves
/// correlations and never invents ambient randomness. Any balance that is not
/// chemically resolved remains explicit in `unresolved_fraction`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialRecipe {
    pub id: String,
    pub version: u32,
    pub canonical_key: String,
    pub name: String,
    /// BCP-47 language tag to aliases in that language (for example `en` and
    /// `de`). The canonical key is always accepted independently.
    #[serde(default)]
    pub aliases: BTreeMap<String, Vec<String>>,
    pub basis: MaterialBasis,
    /// Bulk density for converting a dispensed volume into the recipe basis.
    /// Required when a mass-fraction recipe accepts mL input; absent means the
    /// caller must use the native basis rather than guessing a density.
    #[serde(default)]
    pub bulk_density: Option<NumericRecord>,
    pub components: Vec<MaterialComponent>,
    #[serde(default)]
    pub unresolved_fraction: Option<FractionRange>,
    pub physical_form: MaterialPhysicalForm,
    /// Bounded functional behavior supplied by the named material rather than
    /// by any one resolved molecule (for example a proprietary detergent's
    /// ability to stabilize foam).
    #[serde(default)]
    pub roles: Vec<MaterialRole>,
    #[serde(default)]
    pub preparation: Option<String>,
    #[serde(default)]
    pub lot_assumptions: Vec<String>,
    #[serde(default)]
    pub substitutions: Vec<MaterialSubstitution>,
    pub confidence: MaterialConfidence,
    pub expansion_policy: MaterialExpansionPolicy,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialBasis {
    MassFraction,
    MoleFraction,
    VolumeFraction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialComponent {
    pub species_id: String,
    pub fraction: FractionRange,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FractionRange {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MaterialPhysicalForm {
    HomogeneousLiquid,
    Suspension,
    Powder,
    Granules,
    BulkSolid,
    GasMixture,
    CompositeObject {
        #[serde(default)]
        geometry: Option<MaterialGeometry>,
    },
    Other {
        description: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MaterialRole {
    CoherentObject,
    OsmoticMembrane {
        internal_osmolarity_mol_per_litre: f64,
    },
    BrowningSurface,
    FattySoapEquivalent {
        moles_per_gram: f64,
    },
    /// Empirical bridge from gas made by chemistry to a foam visual. Values
    /// are recipe-level teaching surrogates, not claims about a hidden exact
    /// surfactant formulation.
    FoamStabilizer {
        trapping_efficiency: f64,
        gas_volume_fraction: f64,
        half_life_seconds: f64,
        /// Amount of unresolved functional blend, in the recipe basis, at
        /// which the bounded foam effect reaches full strength.
        saturation_amount: f64,
    },
    /// Effective Kubelka–Munk coefficients for an opaque pigment/binder
    /// surrogate. Samples align with the runtime visible bands (405–705 nm in
    /// 20 nm steps). They are K and S model coefficients, never display RGB.
    OpaquePigment {
        absorption: Vec<f64>,
        scattering: Vec<f64>,
    },
    /// A named mineral ash or alkali carbonate that promotes charring of
    /// carbohydrate fuels instead of complete combustion. The value is the
    /// bounded fraction of fuel carbon retained as solid carbon char.
    CharringCatalyst {
        carbon_retention_fraction: f64,
    },
    /// A cool solid surface in a flame that collects black soot from an
    /// otherwise clean-burning diffusion flame. Bounded observable role.
    SootCollector,
    /// Bounded peroxide-releasing oxygen-bleach equivalent in a powdered
    /// detergent recipe: moles of H2O2 equivalents per gram of the material
    /// as dispensed. A teaching surrogate, not a retail formulation assay.
    PeroxideBleachEquivalent {
        moles_h2o2_per_gram: f64,
    },
    /// A dilute, unresolved coloured liquid ingredient (for example cola's
    /// caramel colour blend). The role carries the bounded visible tint and
    /// the unresolved mass concentration at which it is fully developed; a
    /// diluted material therefore fades proportionally instead of turning
    /// colourless. Teaching observable, not a measured spectrum.
    LiquidColourTrace {
        srgb: [u8; 3],
        saturation_g_per_litre: f64,
    },
    /// A prepared anthocyanin indicator whose shelf life is extended by
    /// alcohol. Bounded teaching shelf-life model, not a measured stability
    /// rate for a named cultivar.
    AnthocyaninShelfLife {
        shelf_life_days: f64,
        alcohol_extension_factor: f64,
    },
    /// A wheat-flour or dough material that develops a gluten network and
    /// retains leavening gas when mixed with water. Bounded teaching matrix
    /// role; it does not claim viscoelastic rheology or baking chemistry.
    DoughMatrix {
        gluten_fraction_of_unresolved: f64,
        gas_retention_efficiency: f64,
    },
    /// A biological material carrying peroxidase-like catalytic activity
    /// towards luminol (blood/haem, radish, raw meat). Bounded relative
    /// activity per gram of material, not an enzyme assay.
    PeroxidaseSource {
        relative_activity_per_gram: f64,
    },
    /// A solid surfactant object (bar soap) that dissolves in liquid water
    /// and contributes its declared surface-tension lowering.
    DissolvesInWater,
    /// A synthetic builder that sequesters calcium hardness so it does not
    /// leave visible soap scum or chalk haze. Bounded teaching capacity in
    /// moles of divalent calcium per gram of material as dispensed.
    HardWaterSequestrant {
        moles_calcium_per_gram: f64,
    },
    /// A named object that can be supported on a quiet water surface by
    /// surface tension rather than bulk buoyancy. The support length per
    /// gram lets the bounded Young-Laplace force (`2 γ L`) be compared with
    /// the object's weight; flags describe whether a surfactant gradient
    /// drifts it outward or whether it carries its own dissolving soap
    /// reservoir and self-propels.
    SurfaceTensionObject {
        support_length_m_per_gram: f64,
        /// Mass of one ordinary piece, grams. A heavier piece is a larger
        /// one of the same shape, so its length grows with the cube root.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        piece_g: Option<f64>,
        #[serde(default)]
        surfactant_propelled: bool,
        #[serde(default)]
        self_propelled: bool,
    },
    /// Visual identity of the conserved unresolved residue of a partially
    /// resolved material (for example the insoluble lichen matrix left when
    /// litmus powder is filtered). Unlike `ConservedUnresolvedSolid`, this
    /// role is allowed beside resolved ingredients.
    UnresolvedResidueVisual {
        srgb: [u8; 3],
        colour_word: String,
    },
    /// A named unresolved powder whose grains remain visibly afloat on a
    /// quiet water surface. This is a bounded classroom-observable role, not
    /// a molecular composition claim.
    SurfaceFloater {
        /// Recipe-basis amount at which the visible surface is treated as
        /// fully covered.
        saturation_amount: f64,
    },
    /// Empirical bridge from a surfactant-containing recipe to the familiar
    /// pepper-and-soap spreading demonstration. It describes only the
    /// reviewed dose response, not a universal surface-tension coefficient.
    SurfaceTensionReducer {
        /// Amount of unresolved functional blend, in the recipe basis, at
        /// which the bounded clearing effect reaches full strength.
        saturation_amount: f64,
        max_cleared_fraction: f64,
    },
    /// A recipe-level liquid mixture that remains separate from an aqueous
    /// phase and forms the upper layer. This is deliberately a visible,
    /// bounded material property: it does not invent one molecular species
    /// for a variable household mixture or claim a full LLE model.
    AqueousImmiscibleLiquid {
        /// Display colour for the unresolved bulk layer.
        srgb: [u8; 3],
        colour_word: String,
    },
    /// Bounded recipe-level surfactant behavior under mechanical stirring.
    /// The parameters describe a teaching observable, not a molecular CMC,
    /// droplet-size distribution, or universal detergent formulation.
    AqueousEmulsifier {
        saturation_amount: f64,
        max_dispersed_fraction: f64,
        half_life_seconds: f64,
    },
    /// A stable, opaque household colloid such as milk. The unresolved
    /// fraction stays conserved as a named material while this role exposes
    /// only the bounded visual consequence of its dispersed solids/fat.
    OpaqueLiquidColloid {
        srgb: [u8; 3],
        /// Unresolved material concentration (g/L) at full opacity.
        opacity_saturation_g_per_litre: f64,
    },
    /// Bounded acid-dose response for a named colloid that forms visible
    /// curds. This is a recipe observable, not a protein speciation model.
    AcidCurdlingColloid {
        acid_species: String,
        onset_moles_per_gram: f64,
        full_moles_per_gram: f64,
        max_curdled_fraction: f64,
        max_opacity_reduction: f64,
        curd_srgb: [u8; 3],
    },
    /// A dilute, resolved colourant that can remain as a visible surface
    /// drop on an opaque colloid until detergent spreads it or mechanical
    /// mixing releases it into the bulk optical model.
    SurfaceColourant {
        srgb: [u8; 3],
    },
    /// A named solid whose substance the registry does not resolve into any
    /// installed species, and which is therefore conserved as named matter
    /// rather than silently discarded or given a stand-in molecule.
    ///
    /// The role carries exactly what the bench can honestly say about such a
    /// material: that a visible piece of it is in the vessel, and what colour
    /// it is. It deliberately claims no reactivity in either direction —
    /// neither that the material is inert nor that it takes part in anything,
    /// and it adds no chemistry that could mask an operator's ordinary
    /// `NotYetModelled` answer.
    ConservedUnresolvedSolid {
        srgb: [u8; 3],
        colour_word: String,
    },
    /// A named homogeneous liquid formulation that remains fully unresolved
    /// and conserved. This role makes no claim about its reactivity or colour.
    ConservedUnresolvedLiquid,
    /// A conserved unresolved baker's-yeast fraction with a bounded sucrose
    /// fermentation response. Parameters describe a classroom gas-evolution
    /// timescale, not strain growth or a universal product specification.
    FermentationCulture {
        /// First-order rate constant of ONE GRAM of this culture in ONE
        /// LITRE of liquid, at `optimum_temperature_k`.
        ///
        /// The per-litre half of the unit is load-bearing and was added on
        /// 2026-09-16: a fermentation is first order in the culture's
        /// concentration, and the engine divides this number by the
        /// vessel's liquid volume. The field used to be named
        /// `reference_rate_per_second_per_gram` and the engine used to
        /// multiply it by the grams with nothing in the denominator, which
        /// made the product of a fermentation go as the square of the
        /// batch size. The one-litre reference volume is declared in
        /// `kerotakis_core::fermentation`.
        reference_rate_per_second_per_gram_per_litre: f64,
        optimum_temperature_k: f64,
        temperature_width_k: f64,
        requires_hydration: bool,
        /// Which balanced aggregate reaction this culture runs. Defaulted
        /// to the alcoholic route so the yeast recipes that predate the
        /// other three read unchanged.
        #[serde(default)]
        metabolism: CultureMetabolism,
        /// WHERE THE RATE ABOVE COMES FROM, as data rather than as prose.
        ///
        /// Added 2026-09-16. Until then a culture's rate was a bare `f64`
        /// with no evidence of its own, and the only place its basis could
        /// be written was the recipe's `lot_assumptions` — free text, which
        /// no consumer reads and no lint can count. That mattered the
        /// moment the four rates stopped sharing one basis: the alcoholic
        /// and homolactic constants are now fitted to cited measurements
        /// ([`Method::Derived`]) and the acetic and heterolactic ones are
        /// inherited from the homolactic fit with no measurement of their
        /// own ([`Method::Editorial`]), and a reader who cannot see that
        /// difference will take all four for the same kind of number. The
        /// recipe-level `evidence` cannot carry it either, because it
        /// describes the whole surrogate and every one of these recipes is
        /// `confidence = surrogate` whatever its rate rests on.
        ///
        /// [`Method::Derived`] HERE MEANS FITTED, NOT MEASURED, and the
        /// distinction is the whole reason the field is an `Evidence` and
        /// not a `Measured` flag: nobody measured a rate per gram of these
        /// materials, because none of them names a strain, a product form
        /// or a cell count that a rate per gram could belong to. What the
        /// cited sources measure is a fermentation — a dose, a temperature,
        /// a time and an extent — and the constant is what makes this
        /// engine's rate law reproduce that. The `detail` string must say
        /// which measurement, and the source's citation must say what the
        /// fit could not capture.
        rate_evidence: Evidence,
    },
    /// A named food that BRINGS its own enzyme rather than having one
    /// weighed into the beaker beside it.
    ///
    /// The enzyme activity model reads its catalyst out of the vessel's
    /// species inventory, and an enzyme is deliberately not a registry
    /// identity — it is a catalyst with an approximate dose mass and no
    /// molecular formula. A recipe component must be an identity, so
    /// fresh pineapple had no way to carry its bromelain and the classic
    /// pineapple-and-jelly demonstration could not run. This role is that
    /// bridge, and it carries the one thing a component could not: how
    /// much activity, in the activity model's own dose units.
    EnzymeSource {
        /// Catalyst key from the engine's enzyme catalogue, for example
        /// `bromelain`.
        enzyme: String,
        /// Grams of that catalyst which reproduce this material's activity,
        /// per gram of the material AS DISPENSED. It is an activity
        /// equivalent expressed in the bounded activity model's dose units
        /// and is NOT a mass of enzyme in the food: nothing here claims to
        /// know how much bromelain a pineapple contains.
        catalyst_equivalent_per_gram: f64,
        /// Above this temperature the carried enzyme is treated as
        /// irreversibly denatured. Letting the beaker cool does not bring
        /// it back, which is the difference between fresh and cooked.
        denatures_above_k: f64,
    },
    /// The bulk DC electrical resistivity of a named solid object.
    ///
    /// A pure solid's resistivity rides its species record, because it is
    /// a constant of the substance and a handbook tabulates it as one.
    /// A porcelain insulator has no such record and could not: its
    /// resistivity belongs to the fired object rather than to the silica
    /// the recipe resolves, it is set by the alkali content of the glassy
    /// phase between the crystals, and no component of this recipe
    /// carries it. That is exactly what a role is for.
    ///
    /// It carries a span as well as a value on purpose. An insulator's
    /// resistivity is not one number the way copper's is — it moves by
    /// orders of magnitude with composition, temperature and surface
    /// condition, and a doped semiconductor's is set by a dopant
    /// concentration the recipe does not pin down. The single value is
    /// what the meter reads for THIS reviewed object; the span is what
    /// the class covers, and a reading that quotes one without the other
    /// is a confidence the data does not have.
    /// A named object that is a galvanic cell in its own right, sealed,
    /// and which the bench deliberately does not open.
    ///
    /// Corrosion is a battery nobody wanted; a battery is a corrosion cell
    /// somebody built on purpose. The difference is that the cell's two
    /// electrodes and its electrolyte are chosen, packaged and sealed, so
    /// nothing crosses the case and the object's mass is the same
    /// discharged as it was new. That last fact is the one a balance can
    /// check, and it is why this role exists beside the reaction rather
    /// than instead of it.
    ///
    /// The reaction is CURATED PROSE. It is written down, not run: the
    /// products of an alkaline discharge have no species in this registry,
    /// no charge is tracked, and a reaction that moved matter would have
    /// to invent both. So the ledger is untouched and the sentence is the
    /// claim.
    SealedCell {
        /// Nominal open-circuit voltage of the couple, V.
        open_circuit_volts: f64,
        /// The balanced discharge reaction, as written.
        reaction: String,
        /// What moves inside while it discharges.
        why: String,
        /// What this row does not claim.
        boundary: String,
        /// The citation that travels with the voltage and the equation.
        source: String,
    },
    /// How a named polymer answers heat — the one property that separates
    /// the two families of plastic, and the reason they are two families.
    ///
    /// A thermoplastic is a tangle of separate chains held to one another
    /// by nothing stronger than the attraction between them. Heat it past
    /// the point where those give way and the chains slide: it softens, it
    /// can be moulded, and on cooling it sets again in the new shape. That
    /// is why it can be recycled by melting.
    ///
    /// A thermoset was cured, and curing built covalent bonds BETWEEN the
    /// chains. There are no separate chains left to slide — the object is
    /// one molecule — so there is no melting point to reach. Raise the
    /// temperature far enough and the bonds that hold it together break
    /// instead: it chars, and nothing brings it back. `softens_above_k`
    /// being `None` is that claim, stated as an absence rather than as a
    /// very large number.
    PolymerHeatResponse {
        /// Specific heat capacity, J/(g.K), so that heating an object made
        /// of this actually warms something. Without it a vessel holding a
        /// two-gram block reports itself empty to the heater.
        specific_heat_j_per_g_k: f64,
        /// Temperature, K, above which the chains slide and the object
        /// softens and can be reshaped. `None` for a cross-linked network,
        /// and the `None` is the claim.
        softens_above_k: Option<f64>,
        /// Temperature, K, above which the polymer decomposes. This one is
        /// not reversible in either family.
        chars_above_k: f64,
        /// What this row does not claim.
        boundary: String,
        /// The citation that travels with the two temperatures.
        source: String,
    },
    /// How a named material answers ultraviolet light: the transmitted
    /// fraction at the standard test film, in the two bands a sun-protection
    /// label is defined over. A labelled SPF is an erythemal dose ratio that
    /// the UV-B band dominates; a broad-spectrum claim adds a UV-A protection
    /// factor. Neither is a spectrum — this row states attenuation per band,
    /// and says why it is not absorption: mineral filters scatter as much as
    /// they absorb, so the Beer–Lambert path the question invites would be
    /// the wrong physics for them.
    UvAttenuation {
        /// Sun protection factor: the UV-B transmitted fraction is 1/SPF.
        spf: f64,
        /// UV-A protection factor: the UV-A transmitted fraction is 1/UVA-PF.
        uva_protection_factor: f64,
        /// The film the factors are defined at, mg/cm² (2.0 in the standard).
        film_mg_per_cm2: f64,
        /// How the light is stopped, in words.
        mechanism: String,
        /// What this row does not claim.
        boundary: String,
        /// The citation that travels with the factors.
        source: String,
    },
    BulkElectricalResistivity {
        /// Room-temperature bulk DC volume resistivity of this reviewed
        /// object, in ohm.m. Must lie inside the declared span.
        ohm_m: f64,
        /// Lower bound of the span this class of material covers, ohm.m.
        span_lower_ohm_m: f64,
        /// Upper bound of the same span, ohm.m.
        span_upper_ohm_m: f64,
        /// What this row does not claim: temperature dependence, surface
        /// leakage, anisotropy, dopant level.
        boundary: String,
        /// The citation that must travel with the reading. Unlike the
        /// other roles this one carries its own source, for the reason
        /// `corrosion::Barrier` does: the meter prints the number, so it
        /// has to be able to print the book behind it, and a runtime
        /// recipe cannot reach the registry's source records.
        source: String,
    },
}

/// The balanced aggregate reaction a declared culture runs.
///
/// Each is one reviewed equation on a disaccharide, or on ethanol, and
/// each conserves mass exactly. What a culture IS — its species, its
/// strain, what else it makes and whether the result is safe to eat —
/// is deliberately outside this enum.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CultureMetabolism {
    /// Baker's yeast: C12H22O11 + H2O -> 4 C2H5OH + 4 CO2.
    #[default]
    Alcoholic,
    /// Homofermentative lactic bacteria, the yoghurt route:
    /// C12H22O11 + H2O -> 4 C3H6O3. No gas, which is why a yoghurt pot
    /// does not rise and a sourdough does.
    Homolactic,
    /// Heterofermentative lactic bacteria beside wild yeast, the sourdough
    /// route: C12H22O11 + H2O -> 2 C3H6O3 + 2 C2H5OH + 2 CO2. Acid and
    /// gas from the same sugar.
    Heterolactic,
    /// Acetic acid bacteria, the vinegar route: C2H5OH + O2 -> CH3COOH +
    /// H2O. An oxidation, so it stops when the air does.
    Acetic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialGeometry {
    #[serde(default)]
    pub shape: Option<String>,
    #[serde(default)]
    pub surface_area_m2: Option<f64>,
    #[serde(default)]
    pub characteristic_length_m: Option<f64>,
    /// How the piece shrinks while something eats it.
    #[serde(default, skip_serializing_if = "PieceShape::is_grain")]
    pub piece: PieceShape,
}

/// What a solid piece looks like to a reaction at its surface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceShape {
    /// About as long as wide and thick: shrinks from every side.
    #[default]
    Grain,
    /// A wire or a nail: gets thinner and keeps its length.
    Wire,
    /// A ribbon, a strip or a foil: gets thinner and keeps its area.
    Sheet,
}

impl PieceShape {
    pub fn is_grain(&self) -> bool {
        *self == Self::Grain
    }

    /// Exponent of the surface in the amount that is left.
    pub fn surface_exponent(self) -> f64 {
        match self {
            Self::Grain => 2.0 / 3.0,
            Self::Wire => 0.5,
            Self::Sheet => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialSubstitution {
    pub component_species_id: String,
    pub substitute_species_id: String,
    /// Amount of substitute in the recipe basis per unit of the component.
    pub ratio: f64,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialConfidence {
    Measured,
    Curated,
    Estimated,
    Surrogate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MaterialExpansionPolicy {
    /// Every component interval must be a single exact value.
    Fixed,
    /// The caller supplies a sample seed. Equal recipe/version/seed triples
    /// always select the same point through every declared interval.
    Seeded { salt: String },
}

/// One deterministic expansion in the recipe's declared basis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialExpansion {
    pub recipe_id: String,
    pub recipe_version: u32,
    pub basis: MaterialBasis,
    pub total_amount: f64,
    pub components: Vec<ExpandedMaterialComponent>,
    pub unresolved_amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpandedMaterialComponent {
    pub species_id: String,
    pub fraction: f64,
    pub amount: f64,
}

impl MaterialRecipe {
    /// Match a canonical key, display name, or localized alias. Matching is
    /// Unicode-lowercased and whitespace-normalized; language limits which
    /// alias list participates but canonical identity remains universal.
    pub fn matches(&self, query: &str, language: Option<&str>) -> bool {
        let query = normalize_material_name(query);
        if normalize_material_name(&self.canonical_key) == query
            || normalize_material_name(&self.name) == query
        {
            return true;
        }
        self.aliases
            .iter()
            .filter(|(tag, _)| language.is_none_or(|wanted| tag.eq_ignore_ascii_case(wanted)))
            .flat_map(|(_, aliases)| aliases)
            .any(|alias| normalize_material_name(alias) == query)
    }

    /// Every name [`Self::matches`] accepts when no language is given.
    pub fn normalized_names(&self) -> impl Iterator<Item = String> + '_ {
        [&self.canonical_key, &self.name]
            .into_iter()
            .chain(self.aliases.values().flatten())
            .map(|name| normalize_material_name(name))
    }

    /// Expand a positive amount without discarding the unresolved balance.
    pub fn expand(&self, total_amount: f64, sample_seed: u64) -> Option<MaterialExpansion> {
        if !total_amount.is_finite() || total_amount <= 0.0 {
            return None;
        }
        let position = match &self.expansion_policy {
            MaterialExpansionPolicy::Fixed => 0.0,
            MaterialExpansionPolicy::Seeded { salt } => deterministic_unit_interval(&format!(
                "{}\0{}\0{}\0{sample_seed}",
                self.id, self.version, salt
            )),
        };
        let components = self
            .components
            .iter()
            .map(|component| {
                let fraction = component.fraction.lower
                    + (component.fraction.upper - component.fraction.lower) * position;
                ExpandedMaterialComponent {
                    species_id: component.species_id.clone(),
                    fraction,
                    amount: total_amount * fraction,
                }
            })
            .collect::<Vec<_>>();
        let resolved: f64 = components.iter().map(|component| component.fraction).sum();
        Some(MaterialExpansion {
            recipe_id: self.id.clone(),
            recipe_version: self.version,
            basis: self.basis,
            total_amount,
            components,
            unresolved_amount: total_amount * (1.0 - resolved).max(0.0),
        })
    }
}

impl RegistryDocument {
    pub fn material_recipe(&self, query: &str, language: Option<&str>) -> Option<&MaterialRecipe> {
        self.material_recipes
            .iter()
            .find(|recipe| recipe.matches(query, language))
    }
}

/// One spelling for every way a name can be written down.
///
/// KID-1: the `.lab` grammar splits on whitespace, so an alias that
/// contains a space — `household vinegar`, `whole milk`, `table sugar` —
/// could never be typed at all, and thirty of the fifty shipped recipes
/// had only that shape. Underscore, hyphen and space are the same
/// separator here, so the writable form of any alias reaches its recipe.
/// Checked to introduce no collision across the shipped recipes, their
/// aliases, or the species keys (`no_alias_collides_after_normalization`).
pub fn normalize_material_name(value: &str) -> String {
    value
        .split(|c: char| c.is_whitespace() || c == '_' || c == '-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn deterministic_unit_interval(value: &str) -> f64 {
    // FNV-1a is deliberately small and specified here; this is stable sample
    // selection, not security or statistical random-number generation.
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    (hash as f64) / (u64::MAX as f64)
}
