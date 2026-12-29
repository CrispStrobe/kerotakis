//! Scene JSON v1 protocol types for bench visual rendering.

use serde::{Deserialize, Serialize};

use crate::i18n::Locale;
use crate::ops::Confidence;
use crate::phrase::{compose, Phrase};
use crate::vessel::{Headspace, VesselId};

/// Bumped only for a breaking change, which the evolution rules exist to
/// prevent. Expect this to stay 1.
pub const SCENE_VERSION: u32 = 1;

/// Everything a bench canvas needs, nothing it must derive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// Format version, always [`SCENE_VERSION`].
    pub scene: u32,
    pub vessels: Vec<SceneVessel>,
    /// BRD-002: the finite bottles on the shelf, in stable key order.
    /// Empty — and omitted from the wire — in a sandbox where nothing runs
    /// out, so a host written before this field sees exactly what it saw
    /// before. Absence of a key here means an unlimited supply, never zero.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stock: Vec<SceneStockBottle>,
}

/// What is left in one shelf bottle, in the unit the `add` grammar takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneStockBottle {
    /// The shelf key — the same one `species` reports and `add` accepts.
    pub key: String,
    pub remaining: f64,
    /// "mol", "g" or "mL".
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneVessel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibrated_wall_j_per_k: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_calibrate_wall: bool,
    pub id: VesselId,
    /// "beaker" — the drawable kind, from the vessel's label.
    pub label: String,
    /// `None` when the vessel holds no liquid phase.
    pub liquid: Option<SceneLiquid>,
    /// The liquid as VISIBLE layers, bottom first (GUI-058). One entry
    /// for an ordinary mixed solution; two when computed liquid–liquid
    /// equilibrium splits the phases (the organic floats by density).
    /// The volumes sum to `liquid.volume_l`; a renderer that stacks
    /// these draws exactly the engine's phase picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<SceneLayer>,
    /// Solids present, aggregated per species, largest first.
    pub solids: Vec<SceneSolid>,
    /// Coherent named material objects, positioned by whole-object bulk
    /// density rather than by the density of their resolved ingredients.
    #[serde(default)]
    pub bulk_objects: Vec<SceneBulkObject>,
    /// Protective surface films asserted by the provenance of a coherent
    /// material object still present in this vessel. This is persistent state,
    /// never a reconstruction from transient events.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coatings: Vec<SceneCoating>,
    /// Current fraction of a tracked metal inventory locked in the oxide
    /// named by its corrosion route. This is a projection of current contents,
    /// not event history, a rate, coating thickness, or surface coverage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corrosion: Vec<SceneCorrosion>,
    /// Current sorbent/sorbate split from the vessel's stored adsorption
    /// ledger. This is equilibrium bookkeeping, never replayed event history.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adsorption: Vec<SceneAdsorption>,
    /// Equilibrium distribution of supported neutral solutes while both
    /// liquid layers remain together. Recomputed from current vessel matter,
    /// never reconstructed from a past `partitioned` event.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partition: Vec<ScenePartition>,
    /// Prepared coherent objects with object-owned inventories.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub material_objects: Vec<SceneMaterialObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soap_scum: Option<SceneSoapScum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lemon_paper_mark: Option<SceneLemonPaperMark>,
    /// Borate-crosslinked polymer fraction derived from the vessel's current
    /// inventory. This is a visible-state projection, not rheology.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gel: Option<SceneGel>,
    /// Gas visibly rising through the liquid.
    pub bubbling: bool,
    /// Persistent foam target derived from gas production and a declared
    /// stabilizer role. Absent for the no-soap control.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foam: Option<SceneFoam>,
    /// Unresolved floating grains at the liquid surface, including the
    /// computed central clearing made by a recipe-declared surfactant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_particles: Option<SceneSurfaceParticles>,
    /// Resolved food-colour drops whose geometry is still localized at an
    /// opaque liquid surface rather than mixed through the bulk.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surface_colours: Vec<SceneSurfaceColour>,
    /// Temporary oil-in-water dispersion produced by a computed stir action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emulsion: Option<SceneEmulsion>,
    /// Recipe-level aggregate curds separated from a colloidal liquid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curds: Option<SceneCurds>,
    /// Water retained by a declared superabsorbent network. This is a
    /// projection of conserved vessel matter, not an animation trigger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swelling: Option<SceneSwelling>,
    /// Persistent relative light output of a declared chemiluminescent
    /// system at this vessel's temperature and elapsed time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chemiluminescence: Option<SceneChemiluminescence>,
    /// Current conversion of supported unresolved food substrates. This is
    /// stored vessel state projected into the scene, not reconstructed event
    /// history or a claim about visible texture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enzyme_hydrolysis: Vec<SceneEnzymeHydrolysis>,
    /// Explicit, persistent electrode state. Values absent from this
    /// projection must remain unavailable rather than inferred from a net
    /// current or an animation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub electrodes: Vec<SceneElectrode>,
    /// The gas boundary, serialized with its existing `boundary` tag:
    /// open, sealed, pressure_controlled, or swept.
    #[serde(flatten)]
    pub headspace: Headspace,
    /// Litres of gas space above the liquid, where the vessel OWNS its gas
    /// — sealed and pressure-controlled. `None` for an open or swept
    /// vessel, whose headspace is the room.
    ///
    /// A renderer could reconstruct it from `V = nRT/P` at the moment a
    /// `vessel_pressure_controlled` event named the trapped moles, and
    /// that reconstruction is correct for an ideal gas and stale the
    /// instant anything else changes the headspace. This is the engine's
    /// own figure, standing for as long as it is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headspace_volume_l: Option<f64>,
    /// Moles of gas the vessel holds in that headspace. `None` on the same
    /// vessels `headspace_volume_l` is `None` on, and for the same reason:
    /// an open vessel's gas belongs to the room, not to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headspace_moles: Option<f64>,
    /// Colour of that headspace from cited gas-phase cross sections
    /// ([`crate::gas_colour`]); absent for an open vessel or colourless gas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headspace_colour: Option<crate::gas_colour::HeadspaceColour>,
    /// The temperature this vessel's liquid would boil at, K — its own
    /// pressure and its own dissolved particles already in it.
    ///
    /// The bench computes this every time something boils and reports it in
    /// `state_changed.at`, but a transition event only exists at the moment
    /// of transition. Between events a renderer had to fall back on pure
    /// water at one atmosphere, which is wrong under a partial vacuum,
    /// wrong in a pressure cooker, wrong for a salted solvent and wrong for
    /// every solvent that is not water — so a vessel SITTING at 350 K under
    /// vacuum could not be drawn boiling. `None` where the vessel holds no
    /// liquid, or where the registry has no transition for the liquid it
    /// holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boiling_point_k: Option<f64>,
    /// The temperature the same liquid would freeze at, K — the other end
    /// of the same plateau, depressed by the same dissolved particles.
    ///
    /// Pressure is deliberately not applied: the pressure dependence of a
    /// melting point is about −0.0074 K per atmosphere for water and this
    /// bench has no model for it, so `states` leaves freezing unmoved and
    /// so does this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub melting_point_k: Option<f64>,
    pub temperature_k: f64,
    pub pressure_pa: f64,
    /// Bench time this vessel has experienced, seconds.
    pub elapsed_s: f64,
    /// Current material mass in grams. Container/tube tare is excluded and
    /// cancels when equal centrifuge tubes are used opposite each other.
    #[serde(default)]
    pub mass_g: f64,
    /// The plain-words observation from `appearance::observe` — the lv1
    /// sentence, and the accessibility text for the drawn vessel.
    ///
    /// English, always, and GENERATED from `clauses` and `notes` below
    /// rather than written beside them, so there is one sentence and not
    /// two to drift. [`SceneVessel::say`] recomposes it in the reader's
    /// language; `crate::scene::localize` does that for a whole scene on
    /// the way out.
    pub words: String,
    /// I18N-11: `words` as a recipe rather than a string — the clauses
    /// `appearance::observe` composed, carried through unchanged.
    ///
    /// `appearance.rs` has spoken German since I18N-7, and the scene then
    /// threw that away: it took the finished English `words` and appended
    /// its own `format!`s to it. The web bench paints from the scene, so a
    /// German reader met the whole tail in English — osmosis, the gel, the
    /// glow, the enzyme, every one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clauses: Vec<Phrase>,
    /// The sentences the SCENE adds after the observation: standing
    /// bookkeeping that is a whole statement rather than a clause of the
    /// description — how much water osmosis has moved, what fraction of
    /// the polymer has gelled, where a solute has partitioned.
    ///
    /// Separate from `clauses` because they join differently: a clause is
    /// comma-joined inside one sentence and ends at the full stop, and
    /// each of these is its own sentence after it. That is the same split
    /// `Appearance` makes between `clauses` and `notes`, for the same
    /// reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Phrase>,
    /// Numbers worth pinning to the vessel, each with the confidence class
    /// its visual encoding follows (GUI-023).
    pub badges: Vec<Badge>,
}

impl SceneVessel {
    /// Everything this vessel says, in `locale`.
    ///
    /// A scene deserialised from before the clause list existed — a saved
    /// frame, a golden fixture, a host on an older engine — has none, and
    /// gets its English `words` back rather than an empty caption. That is
    /// the same fallback `Appearance::say` makes, and for the same reason:
    /// a missing translation must degrade to English, never to nothing.
    pub fn say(&self, locale: Locale) -> String {
        if self.clauses.is_empty() && self.notes.is_empty() {
            return self.words.clone();
        }
        say(&self.clauses, &self.notes, locale)
    }
}

/// The observation and the standing notes as one caption, in `locale`.
///
/// Shared by `scene_vessel`, which uses it to GENERATE the English, and by
/// [`SceneVessel::say`], which uses it to say the same thing in the
/// reader's language. One function, so the two cannot diverge.
pub(super) fn say(clauses: &[Phrase], notes: &[Phrase], locale: Locale) -> String {
    let mut text = compose(clauses, locale);
    for note in notes {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&note.render(locale));
    }
    text
}

/// The whole scene in `locale` — every sentence it carries, recomposed.
///
/// The counterpart of `render::localize_events`, and needed for the same
/// reason: the web bench paints from the SCENE rather than from the
/// rendered notebook lines, so a caption that is only translated on its
/// way through `render.rs` never reaches the canvas at all. The recipes
/// are left exactly as they are — they are the source, translating them
/// twice is the bug this shape exists to prevent — and only the English
/// `words` fields are replaced.
#[must_use]
pub fn localize(scene: &Scene, locale: Locale) -> Scene {
    if locale.is_english() {
        return scene.clone();
    }
    Scene {
        vessels: scene
            .vessels
            .iter()
            .map(|v| SceneVessel {
                words: v.say(locale),
                coatings: v
                    .coatings
                    .iter()
                    .map(|c| SceneCoating {
                        words: c
                            .phrase
                            .as_ref()
                            .map_or_else(|| c.words.clone(), |p| p.render(locale)),
                        ..c.clone()
                    })
                    .collect(),
                corrosion: v
                    .corrosion
                    .iter()
                    .map(|c| SceneCorrosion {
                        words: c
                            .phrase
                            .as_ref()
                            .map_or_else(|| c.words.clone(), |p| p.render(locale)),
                        ..c.clone()
                    })
                    .collect(),
                ..v.clone()
            })
            .collect(),
        ..scene.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneElectrode {
    pub label: String,
    pub material: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_preparation: Option<String>,
    pub geometric_area_m2: f64,
    pub roughness: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interfacial_potential_v: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<crate::compartment::ElectrodeDiagnostics>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surface_species: Vec<SceneElectrodeSurfaceSpecies>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deposits: Vec<SceneElectrodeDeposit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneElectrodeSurfaceSpecies {
    pub reaction_id: String,
    pub species: String,
    pub concentration_mol_per_m3: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneElectrodeDeposit {
    pub species: String,
    pub moles: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_fraction: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneMaterialObject {
    pub material: String,
    pub recipe_id: String,
    pub mass_g: f64,
    pub exchanged_water_moles: f64,
    pub browned_fraction: f64,
    /// Standing, cumulative water transfer for recipes whose reviewed role is
    /// an osmotic membrane. This deliberately does not claim object geometry,
    /// membrane mechanics, or a final equilibrium mass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osmosis: Option<SceneOsmosis>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneOsmosis {
    /// Signed cumulative modeled transfer: positive is into the object.
    pub water_moles: f64,
    /// The same transfer expressed using water's registry molar mass.
    pub mass_change_g: f64,
    /// `into_object`, `out_of_object`, or `balanced`.
    pub direction: String,
    /// Short machine-visible model provenance and boundary for clients.
    pub basis: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSoapScum {
    pub aggregate_mass_g: f64,
    pub divalent_ion_moles: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneLemonPaperMark {
    pub dry: bool,
    pub browned_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneGel {
    pub polymer: String,
    pub crosslinker: String,
    pub gelled_fraction: f64,
    pub polymer_grams: f64,
    pub crosslinker_moles: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneFoam {
    pub trapped_gas_liters: f64,
    pub volume_liters: f64,
    /// Height between the liquid surface and the foam top, capped at the rim.
    pub height_cm: f64,
    pub overflow_liters: f64,
    /// Tint carried into the bubble films by the computed liquid mixture.
    /// Foam remains mostly gas, so renderers should lighten this colour
    /// rather than paint it as an opaque block.
    #[serde(default = "default_foam_srgb")]
    pub srgb: [u8; 3],
    #[serde(default = "default_foam_colour_word")]
    pub colour_word: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSurfaceParticles {
    pub material: String,
    pub coverage_fraction: f64,
    pub cleared_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSurfaceColour {
    pub material: String,
    pub srgb: [u8; 3],
    pub spread_fraction: f64,
    pub relative_amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneEmulsion {
    pub material: String,
    pub dispersed_volume_l: f64,
    pub dispersed_fraction: f64,
    pub half_life_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneCurds {
    pub material: String,
    pub formed_fraction: f64,
    pub separation_progress: f64,
    pub solids_mass_g: f64,
    pub srgb: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSwelling {
    pub dry_polymer_g: f64,
    pub retained_water_g: f64,
    pub swelling_ratio_g_per_g: f64,
    pub capacity_g_per_g: f64,
    pub saturated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneChemiluminescence {
    pub relative_intensity: f64,
    pub half_life_s: f64,
    pub elapsed_s: f64,
    pub temperature_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneEnzymeHydrolysis {
    pub family: crate::enzyme::EnzymeFamily,
    pub material: String,
    pub substrate: String,
    pub converted_fraction: f64,
}

pub(super) fn default_foam_srgb() -> [u8; 3] {
    [245, 245, 245]
}

pub(super) fn default_foam_colour_word() -> String {
    "colourless".to_string()
}

/// One visible liquid layer (GUI-058).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneLayer {
    /// Species key for the dominant phase, or "solution" for the mixed
    /// aqueous layer.
    pub species: String,
    pub name: String,
    pub volume_l: f64,
    pub srgb: [u8; 3],
    pub colour_word: String,
}

/// The liquid, ready to paint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneLiquid {
    pub volume_l: f64,
    /// Transmitted colour through `path_length_cm` of this liquid,
    /// computed by Beer–Lambert over the CIE 1931 observer.
    pub srgb: [u8; 3],
    /// The colour in plain words ("blue", "pink") — colour never carries
    /// meaning alone, so the word travels with the value.
    pub colour_word: String,
    /// 0 = clear, 1 = opaque, from suspended solid.
    pub cloudiness: f64,
    /// The path length the colour was computed for. A canvas drawing a
    /// wider or narrower vessel may rescale absorbance against this basis.
    pub path_length_cm: f64,
    /// Pure-water solvent reference at this temperature, in cP. A
    /// concentrated mixture can have a very different bulk viscosity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_viscosity_cp: Option<f64>,
    /// Free-surface tension in N/m, including the declared soap effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_tension_n_m: Option<f64>,
    /// Species whose optical contribution could not be computed, so the
    /// `srgb` above is INCOMPLETE and the engine knows which part of it is
    /// missing. Already carried to the PROSE as the `look.spectral-gap`
    /// note; this is the same admission, on its way to the picture.
    ///
    /// Names, not a flag. The names cost a few short strings per frame and
    /// buy the only answer a reader who notices the mark can ask for —
    /// *what* is missing — and the prose beside the drawing already names
    /// them, so a bare boolean would have made the two disagree about how
    /// much the model is willing to say.
    ///
    /// Never a colour: the whole content of this signal is that the model
    /// could not compute one. Empty — and omitted from the wire — when the
    /// colour is whole, so a host written before this field sees exactly
    /// what it saw before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spectral_gaps: Vec<String>,
    /// A known indicator spectrum requires a finite aqueous pH. Separate
    /// from absent spectral data so hosts can explain the actual boundary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optical_ph_gaps: Vec<String>,
    /// Registry English names for known IDs in either optical gap list.
    /// Hosts translate these names while retaining canonical gap identities.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub optical_species_names: std::collections::BTreeMap<String, String>,
}

/// One solid species in the vessel, ready to paint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSolid {
    /// Registry key ("AgCl").
    pub species: String,
    /// Display name ("silver chloride").
    pub name: String,
    pub moles: f64,
    /// Pure-solid volume derived from registry molar mass and density. This is
    /// additive across lots of the same species and lets renderers scale a
    /// deposit from physical amount instead of inventing a moles-to-pixels
    /// conversion. Zero means the registry has no usable density.
    #[serde(default)]
    pub volume_l: f64,
    pub srgb: [u8; 3],
    pub colour_word: String,
    /// An elemental metal deposits as a coating or coherent sponge and does
    /// not cloud the liquid; anything else is a precipitate that suspends
    /// and settles. Decides texture, and matches the turbidity physics in
    /// `appearance::observe`.
    pub metallic: bool,
    /// Fraction currently in the settled deposit. Legacy state remains fully
    /// visible at the bottom until an operation establishes suspension state.
    #[serde(default = "fully_settled")]
    pub settled_fraction: f64,
    /// This resolved ingredient is already painted as part of a coherent
    /// named bulk object and must not also appear as a loose deposit.
    #[serde(default)]
    pub represented_by_bulk_object: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneBulkObject {
    pub material: String,
    pub recipe_id: String,
    pub amount_g: f64,
    pub bulk_density_g_per_ml: f64,
    /// "floating", "sunk", or "dry" when there is no liquid to compare.
    pub position: String,
    pub srgb: [u8; 3],
}

/// A source-backed protective film on a coherent material object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneCoating {
    /// "paint" or "passive_film". Renderers must not infer thickness or
    /// coverage from this label.
    pub kind: String,
    /// Material recipe whose persistent lot provenance supports the film.
    pub recipe_id: String,
    /// Registry key of the protected metal.
    pub host_species: String,
    /// Short accessible description of what the projection claims.
    ///
    /// English, and generated from `phrase` below. The web draws it as the
    /// SVG `<title>` of the film, separately from the vessel's own words,
    /// so it needs its own recipe rather than only a place in `notes`.
    pub words: String,
    /// `words` as a recipe (I18N-11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phrase: Option<Phrase>,
}

/// Standing corrosion bookkeeping for one metal whose route the engine knows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneCorrosion {
    pub metal: String,
    pub corroding: bool,
    pub metal_in_oxide_moles: f64,
    pub metal_in_oxide_fraction: f64,
    /// Accessible boundary statement. Oxide added directly is intentionally
    /// indistinguishable from oxide made in this vessel.
    ///
    /// English, generated from `phrase` below.
    pub words: String,
    /// `words` as a recipe (I18N-11). Carries a percentage, so no
    /// whole-sentence lookup could ever have reached it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phrase: Option<Phrase>,
}

/// Standing adsorption bookkeeping for one supported sorbent/sorbate pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneAdsorption {
    pub sorbent: String,
    pub sorbate: String,
    pub held_mg: f64,
    pub still_dissolved_mg: f64,
    pub held_fraction: f64,
    /// Absent only for an inconsistent legacy snapshot with held dye but no
    /// remaining sorbent mass on which to express a loading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loading_mg_per_g: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loading_fraction: Option<f64>,
    /// The model's limitations, carried with the quantities they qualify.
    pub boundary: String,
    /// Honest provenance text; current parameters remain pending review.
    pub provenance: String,
}

/// Standing two-liquid equilibrium for one supported neutral solute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenePartition {
    pub species: String,
    pub lower_solvent: String,
    pub upper_solvent: String,
    pub total_moles: f64,
    pub lower_moles: f64,
    pub upper_moles: f64,
    pub fraction_lower: f64,
    pub boundary: String,
    pub provenance: String,
}

fn fully_settled() -> f64 {
    1.0
}

/// A number pinned to the drawn vessel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Badge {
    /// Stable key: "ph", "ionic_strength", "pe".
    pub key: String,
    pub value: f64,
    /// How strongly the engine stands behind it (GUI-023's fixed visual
    /// encoding follows this).
    pub confidence: Confidence,
}
