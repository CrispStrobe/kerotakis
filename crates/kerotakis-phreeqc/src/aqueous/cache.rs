//! Persistent speciation cache data structures and serialization.

use super::*;

/// What one dataset says about the same vessel.
#[derive(Debug, Clone)]
pub struct PathResult {
    /// The dataset claim in English — see [`kerotakis_core::Provenance::dataset`].
    pub dataset: String,
    /// The model claim in English.
    pub model: String,
    /// The dataset claim as a recipe. `kero explain --compare` prints this
    /// beside three answers, and it carried the same welded English the
    /// provenance field did.
    pub dataset_phrase: Option<Phrase>,
    /// The model claim as a recipe.
    pub model_phrase: Option<Phrase>,
    pub outcome: PathOutcome,
}

impl PathResult {
    /// The dataset that answered, in the reader's language.
    #[must_use]
    pub fn dataset_in(&self, locale: Locale) -> String {
        self.dataset_phrase
            .as_ref()
            .map_or_else(|| self.dataset.clone(), |phrase| phrase.render(locale))
    }

    /// The model it applies, in the reader's language.
    #[must_use]
    pub fn model_in(&self, locale: Locale) -> String {
        self.model_phrase
            .as_ref()
            .map_or_else(|| self.model.clone(), |phrase| phrase.render(locale))
    }

    /// One dataset's answer, with both claims said as recipes.
    #[cfg(feature = "engine")]
    pub(super) fn new(
        db_tag: &str,
        model: crate::dbindex::ActivityModel,
        outcome: PathOutcome,
    ) -> PathResult {
        let dataset = dataset_phrase(db_tag);
        let model = model.phrase();
        PathResult {
            dataset: dataset.render(Locale::EN),
            model: model.render(Locale::EN),
            dataset_phrase: Some(dataset),
            model_phrase: Some(model),
            outcome,
        }
    }
}

#[derive(Debug, Clone)]
pub enum PathOutcome {
    Solved {
        ph: f64,
        ionic_strength: f64,
        /// Phase amounts this dataset predicts, mol.
        phases: Vec<(String, f64)>,
    },
    /// The dataset does not carry the chemistry the question needs.
    CannotExpress { missing_elements: Vec<String> },
    /// A positive supplied solid cannot be represented on this dataset.
    /// Removing it would compare a different material inventory.
    CannotExpressPhases { missing_phases: Vec<String> },
    /// It tried and could not answer — honest, first-class.
    Failed { detail: String },
}

/// One cached solver result, keyed by database + canonical input.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CacheEntry {
    pub key: String,
    pub rows: Vec<Vec<String>>,
    pub species: Vec<SpeciesDetail>,
    /// (phase, saturation index) for every phase the database could form
    /// from the elements present — including phases this lab cannot name.
    #[serde(default)]
    pub saturation: Vec<(String, f64)>,
    /// Whether PHREEQC solved for pe rather than using the value it was
    /// handed. Its report says so in as many words.
    #[serde(default)]
    pub redox_adjusted: bool,
    /// Set when the electron balance was struck but did not *pin* pe — the
    /// equivalence point of a titration, where the potential is undefined.
    ///
    /// Stored the negative way round for legacy wire compatibility:
    /// `#[serde(default)]` gives `false` for an entry written before this
    /// field existed. That default is not electron authority. A produced
    /// witness or the actual current open-oxygen pose must qualify pe.
    #[serde(default)]
    pub pe_undetermined: bool,
    /// Optional source-produced proof of the electron boundary that owned
    /// this cached result. Old cache JSON has no witness and cannot acquire
    /// one merely because `pe_undetermined` defaulted to false.
    #[serde(default)]
    pub pe_authority: PeAuthority,
}

impl serde::Serialize for CacheEntry {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        // Named JSON can omit a legacy witness. Postcard is positional and
        // must carry this field even when it is Unwitnessed.
        #[derive(serde::Serialize)]
        struct Human<'a> {
            key: &'a str,
            rows: &'a [Vec<String>],
            species: &'a [SpeciesDetail],
            saturation: &'a [(String, f64)],
            redox_adjusted: bool,
            pe_undetermined: bool,
            #[serde(skip_serializing_if = "PeAuthority::is_unwitnessed")]
            pe_authority: PeAuthority,
        }
        #[derive(serde::Serialize)]
        struct Binary<'a> {
            key: &'a str,
            rows: &'a [Vec<String>],
            species: &'a [SpeciesDetail],
            saturation: &'a [(String, f64)],
            redox_adjusted: bool,
            pe_undetermined: bool,
            pe_authority: PeAuthority,
        }
        if serializer.is_human_readable() {
            Human {
                key: &self.key,
                rows: &self.rows,
                species: &self.species,
                saturation: &self.saturation,
                redox_adjusted: self.redox_adjusted,
                pe_undetermined: self.pe_undetermined,
                pe_authority: self.pe_authority,
            }
            .serialize(serializer)
        } else {
            Binary {
                key: &self.key,
                rows: &self.rows,
                species: &self.species,
                saturation: &self.saturation,
                redox_adjusted: self.redox_adjusted,
                pe_undetermined: self.pe_undetermined,
                pe_authority: self.pe_authority,
            }
            .serialize(serializer)
        }
    }
}

/// How supersaturated a phase must be before we admit we are ignoring it,
/// in log units. Small positive indices are ordinary in natural waters and
/// reporting them would be noise; +1.0 is a tenfold excess over saturation,
/// which is a solution a chemist would not expect to survive.
pub(super) const SUPERSATURATION_REPORTING_SI: f64 = 1.0;

/// A shippable pre-warmed cache.
#[derive(Debug, Clone, Default)]
pub struct CacheData {
    pub entries: Vec<CacheEntry>,
    /// Thermochemical values derived from the same databases as the cached
    /// equilibria. A cache-only device needs these too: otherwise it can
    /// reproduce the composition but not the temperature, and its next
    /// content-addressed lookup describes a different state.
    pub neutralisation_kj_per_mol: Vec<(String, f64)>,
}

// Existing pre-authority Postcard bytes have no fixed entry boundary at the
// optional field. They cannot be decoded safely. Regenerate prewarmed binary
// packs from the current source; named legacy JSON remains readable.
pub(super) const CACHE_BINARY_MAGIC: [u8; 16] = *b"KEROTAKIS-CACHE2";
pub(super) const CACHE_BINARY_VERSION: u8 = 1;

#[derive(serde::Serialize)]
pub(super) struct CacheBinaryHeader {
    pub(super) magic: [u8; 16],
    pub(super) version: u8,
}

impl<'de> serde::Deserialize<'de> for CacheBinaryHeader {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (magic, version) = <([u8; 16], u8) as serde::Deserialize>::deserialize(deserializer)?;
        if magic != CACHE_BINARY_MAGIC || version != CACHE_BINARY_VERSION {
            return Err(serde::de::Error::custom(
                "incompatible prewarmed cache binary; regenerate this cache",
            ));
        }
        Ok(Self { magic, version })
    }
}

impl serde::Serialize for CacheData {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct Human<'a> {
            entries: &'a [CacheEntry],
            neutralisation_kj_per_mol: &'a [(String, f64)],
        }
        #[derive(serde::Serialize)]
        struct Binary<'a> {
            header: CacheBinaryHeader,
            entries: &'a [CacheEntry],
            neutralisation_kj_per_mol: &'a [(String, f64)],
        }
        if serializer.is_human_readable() {
            Human {
                entries: &self.entries,
                neutralisation_kj_per_mol: &self.neutralisation_kj_per_mol,
            }
            .serialize(serializer)
        } else {
            Binary {
                header: CacheBinaryHeader {
                    magic: CACHE_BINARY_MAGIC,
                    version: CACHE_BINARY_VERSION,
                },
                entries: &self.entries,
                neutralisation_kj_per_mol: &self.neutralisation_kj_per_mol,
            }
            .serialize(serializer)
        }
    }
}

impl<'de> serde::Deserialize<'de> for CacheData {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct Human {
            entries: Vec<CacheEntry>,
            #[serde(default)]
            neutralisation_kj_per_mol: Vec<(String, f64)>,
        }
        #[derive(serde::Deserialize)]
        struct Binary {
            header: CacheBinaryHeader,
            entries: Vec<CacheEntry>,
            neutralisation_kj_per_mol: Vec<(String, f64)>,
        }
        if deserializer.is_human_readable() {
            let decoded = Human::deserialize(deserializer)?;
            Ok(Self {
                entries: decoded.entries,
                neutralisation_kj_per_mol: decoded.neutralisation_kj_per_mol,
            })
        } else {
            let decoded = Binary::deserialize(deserializer)?;
            let _ = decoded.header;
            Ok(Self {
                entries: decoded.entries,
                neutralisation_kj_per_mol: decoded.neutralisation_kj_per_mol,
            })
        }
    }
}
