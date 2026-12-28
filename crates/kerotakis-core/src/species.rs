//! Species identity and the seed property registry.
//!
//! Canonical identity is the InChIKey (PLAN.md, L1); until the Indigo FFI
//! lands, entries carry their InChIKey as data and are looked up by a short
//! human key. Property values are individual published constants with the
//! source recorded per entry (atomic weights: IUPAC/CIAAW; heat capacities:
//! CODATA/standard reference values in the open literature).

use serde::{Deserialize, Serialize};

use crate::units::{Grams, Liters, Moles};

/// Stable species identifier. Currently a registry key; becomes the InChIKey
/// once L1 identity is wired through Indigo.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpeciesId(pub String);

/// Reviewed input spellings from PRs #787/#789/#807. They always survive
/// generation: a generated spelling that collides with one of these for a
/// different identity is refused, never the curated one.
pub(crate) const CURATED_INPUT_ALIASES: &[(&str, &str)] = &[
    ("H2O", "water"),
    ("oxygen", "O2"),
    ("nitrogen", "N2"),
    ("carbon dioxide", "CO2"),
    ("sodium chloride", "NaCl"),
    // Exact reviewed identities: anhydrous salt and the explicitly -1 acetate ion.
    ("CuSO4_anhydrous", "CuSO4"),
    ("acetate", "CH3COO-"),
    // The spellings a learner types for slaked lime that no generated rule
    // reaches: the bare chemical name (the registry name carries it only in
    // parentheses) and the formula with its brackets dropped. Urea's
    // structural formula is the one every textbook prints.
    ("calcium hydroxide", "Ca(OH)2"),
    ("CaOH2", "Ca(OH)2"),
    ("CO(NH2)2", "urea"),
    // Generic-Cp lane (2026-11-25): the shelf spellings of the new salts.
    ("Ca(OAc)2", "Ca(CH3COO)2"),
    ("azolitmin", "litmus"),
    ("acetone", "propanone"),
];

/// The reviewed aliases: the hand list above, plus every formula a shipped
/// mechanism pack renames to a registry key (`CH4 -> methane`,
/// `C3H8 -> propane`, `C4H10 -> butane`, `H2O -> water`).
///
/// The packs already treat those formulas as exactly that registry
/// species, so a learner typing `CH4` means what the mechanism means. Left
/// out, the guard that stops generated aliases rewriting a mechanism
/// identifier refused the one spelling every textbook uses, and
/// `add v1 CH4 0.01mol` was an unknown species beside a methane the bench
/// could burn.
pub(crate) fn curated_input_aliases() -> impl Iterator<Item = (&'static str, &'static str)> {
    CURATED_INPUT_ALIASES.iter().copied().chain(
        crate::kinetics::packs::REGISTRY_NAMES
            .iter()
            .copied()
            .filter(|(from, _)| !CURATED_INPUT_ALIASES.iter().any(|(a, _)| a == from)),
    )
}

/// Where an accepted alias came from, in priority order: when one spelling
/// of one identity is produced by several rules, the earliest is recorded.
pub const INPUT_ALIAS_SOURCES: &[&str] = &[
    "curated",
    "name:en",
    "name-prefix:en",
    "ion-name:en",
    "name:de",
    "name-prefix:de",
    "ion-name:de",
    "name:fr",
    "name-prefix:fr",
    "ion-name:fr",
    "formula",
    "hydrate-notation",
    "charge-notation",
    "anhydrous",
];

/// One accepted input spelling of a registry identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputAlias {
    pub alias: String,
    pub canonical: String,
    pub source: String,
}

/// A generated spelling that is NOT accepted, and why. `alias` is the
/// whitespace-collapsed lower-case form the collision check compares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedInputAlias {
    pub alias: String,
    pub spellings: Vec<String>,
    pub candidates: Vec<String>,
    pub reason: String,
}

/// The whole generated alias table: what is accepted and what was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputAliasTable {
    pub aliases: Vec<InputAlias>,
    pub refused: Vec<RefusedInputAlias>,
}

fn alias_source(kind: &str, lang: &str) -> &'static str {
    let wanted = format!("{kind}:{lang}");
    INPUT_ALIAS_SOURCES
        .iter()
        .copied()
        .find(|source| *source == wanted)
        .expect("alias source is listed in INPUT_ALIAS_SOURCES")
}

fn normalized_alias(alias: &str) -> String {
    alias
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Net charge written at the end of a registry formula (`SO4-2`, `Na+`).
fn formula_charge(formula: &str) -> i32 {
    let body = formula.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &formula[body.len()..];
    let magnitude = if digits.is_empty() {
        1
    } else {
        digits.parse::<i32>().unwrap_or(0)
    };
    match body.chars().last() {
        Some('+') => magnitude,
        Some('-') => -magnitude,
        _ => 0,
    }
}

/// A Hill-order molecular formula with two or more carbons (`C3H8O`): it
/// names a composition shared by isomers, so it never identifies one of
/// them even when the registry happens to hold only one.
fn is_isomer_ambiguous_hill_formula(formula: &str) -> bool {
    let body = formula.trim_end_matches(|c: char| c.is_ascii_digit());
    let body = body
        .strip_suffix('+')
        .or_else(|| body.strip_suffix('-'))
        .unwrap_or(formula);
    let mut elements: Vec<(String, u32)> = Vec::new();
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    if chars.is_empty() {
        return false;
    }
    while i < chars.len() {
        if !chars[i].is_ascii_uppercase() {
            return false;
        }
        let mut symbol = chars[i].to_string();
        i += 1;
        if i < chars.len() && chars[i].is_ascii_lowercase() {
            symbol.push(chars[i]);
            i += 1;
        }
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        let count: String = chars[start..i].iter().collect();
        elements.push((symbol, count.parse().unwrap_or(1)));
    }
    let symbols: Vec<&str> = elements.iter().map(|(s, _)| s.as_str()).collect();
    let mut unique = symbols.clone();
    unique.sort_unstable();
    unique.dedup();
    if unique.len() != symbols.len() || symbols[0] != "C" || elements[0].1 < 2 {
        return false;
    }
    let mut rest = &symbols[1..];
    if rest.contains(&"H") {
        if rest[0] != "H" {
            return false;
        }
        rest = &rest[1..];
    }
    rest.windows(2).all(|pair| pair[0] <= pair[1])
}

/// `sulfate ion` -> `sulfate`, `Nitrat-Ion` -> `Nitrat`, `ion chlorure` ->
/// `chlorure`. Only where the bare word still names the ion: anions, and
/// polyatomic `-onium` cations. `sodium` is the metal, never `Na+`.
fn ion_stem<'a>(lang: &str, name: &'a str, formula: &str) -> Option<&'a str> {
    let stem = match lang {
        "en" => name.strip_suffix(" ion"),
        "de" => name.strip_suffix("-Ion"),
        "fr" => name.strip_prefix("ion "),
        _ => None,
    }
    .filter(|stem| !stem.is_empty())?;
    let charge = formula_charge(formula);
    (charge < 0 || (charge > 0 && stem.to_lowercase().ends_with("onium"))).then_some(stem)
}

/// `Ca+2` -> `Ca2+`, `Cu+1` -> `Cu+`. Not where the base ends in a digit:
/// `SO42-` cannot be read back unambiguously.
fn charge_notation(key: &str) -> Option<String> {
    let body = key.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &key[body.len()..];
    if digits.is_empty() {
        return None;
    }
    let sign = body.chars().last().filter(|c| *c == '+' || *c == '-')?;
    let base = &body[..body.len() - 1];
    let last = base.chars().last()?;
    if !(last.is_ascii_alphabetic() || last == ')') {
        return None;
    }
    Some(if digits == "1" {
        format!("{base}{sign}")
    } else {
        format!("{base}{digits}{sign}")
    })
}

/// Build the input-alias table from the registry.
///
/// Every spelling is DERIVED from data the registry already reviews: its
/// English display names and their German and French translations, the
/// name before a parenthetical qualifier, bare ion names, formulas
/// (including `·`, `.` and `*` hydrate notation), conventional charge
/// notation and `<salt>_anhydrous` where the registry also holds a hydrate
/// of that salt. A spelling is refused, never guessed, when it:
///
/// * collides with a curated alias for another identity (`curated-alias-wins`),
/// * could be read as a material revision pin (`revision-syntax`),
/// * equals any species key in any case (`registry-key`),
/// * is a species name of a shipped mechanism pack (`mechanism-species`),
/// * names more than one identity (`ambiguous`),
/// * drops the qualifier that tells same-formula species apart
///   (`qualifier-required`: `carbon` for charcoal/graphite/diamond),
/// * is a material recipe name (`material-name`),
/// * is a word the command grammar already spends (`grammar-word`),
/// * is a Hill formula shared by isomers (`isomer-ambiguous-formula`).
pub fn input_alias_table() -> &'static InputAliasTable {
    use std::sync::OnceLock;
    static TABLE: OnceLock<InputAliasTable> = OnceLock::new();
    TABLE.get_or_init(build_input_alias_table)
}

fn build_input_alias_table() -> InputAliasTable {
    use std::collections::{BTreeMap, BTreeSet};
    let registry = registry();
    let de = crate::i18n::Locale::parse("de");
    let fr = crate::i18n::Locale::parse("fr");

    let mut candidates: Vec<(String, &'static str, &'static str)> = curated_input_aliases()
        .map(|(alias, key)| (alias.to_string(), key, "curated"))
        .collect();
    for data in registry {
        let translated =
            |locale: crate::i18n::Locale| locale.lookup(&format!("species.{}", data.name));
        for (lang, name) in [
            ("en", Some(data.name)),
            ("de", translated(de)),
            ("fr", translated(fr)),
        ] {
            let Some(name) = name else { continue };
            candidates.push((name.to_string(), data.key, alias_source("name", lang)));
            if let Some(open) = name.find(" (").filter(|_| name.ends_with(')')) {
                candidates.push((
                    name[..open].trim().to_string(),
                    data.key,
                    alias_source("name-prefix", lang),
                ));
            }
            if let Some(stem) = ion_stem(lang, name, data.formula) {
                candidates.push((stem.to_string(), data.key, alias_source("ion-name", lang)));
            }
        }
        // A dissolved-share basis key (`H2S(aq)`) must not take its gas's
        // formula: `H2S` names the bottle a learner adds, which is the gas
        // `hydrogen_sulfide`, and a shared formula would refuse it as
        // ambiguous.
        let dissolved_twin_of_gas = data.key.ends_with("(aq)")
            && registry.iter().any(|gas| {
                gas.standard_phase == Phase::Gas
                    && gas.formula == data.formula
                    && gas.key != gas.formula
            });
        if data.formula != data.key && !dissolved_twin_of_gas {
            candidates.push((data.formula.to_string(), data.key, "formula"));
        }
        if data.formula.contains('·') {
            for separator in [".", "*"] {
                candidates.push((
                    data.formula.replace('·', separator),
                    data.key,
                    "hydrate-notation",
                ));
            }
        }
        if let Some(notation) = charge_notation(data.key) {
            candidates.push((notation, data.key, "charge-notation"));
        }
        if data.key == data.formula
            && registry.iter().any(|other| {
                other
                    .formula
                    .strip_prefix(data.formula)
                    .and_then(|rest| rest.strip_prefix('·'))
                    .and_then(|water| water.strip_suffix("H2O"))
                    .is_some_and(|count| count.bytes().all(|b| b.is_ascii_digit()))
            })
        {
            candidates.push((format!("{}_anhydrous", data.key), data.key, "anhydrous"));
        }
    }

    let keys_ci: BTreeSet<String> = registry
        .iter()
        .chain(crate::enzyme::ADDITIONAL_ENZYME_SPECIES.iter())
        .chain(crate::reducing_sugar::PRODUCT_SPECIES.iter())
        .chain(crate::dry_reactions::PRODUCT_SPECIES.iter())
        .chain(crate::iron_ferrocyanide::SPECIES.iter())
        .map(|data| data.key.to_lowercase())
        .chain(std::iter::once(BASE_EQUIVALENTS.to_lowercase()))
        .collect();
    // Shipped mechanism packs name species by formula (`CH4`) and hand
    // vessels keyed that way to their networks; such a name is an
    // identifier in use, never a spelling to rewrite.
    let mechanism_species: BTreeSet<String> = crate::kinetics::packs::REGISTRY_NAMES
        .iter()
        .map(|(from, _)| from.to_string())
        .chain(
            crate::kinetics::packs::shipped()
                .iter()
                .flat_map(|pack| pack.species.iter().cloned()),
        )
        .map(|name| normalized_alias(&name))
        .collect();
    let curated: BTreeMap<String, &str> = curated_input_aliases()
        .map(|(alias, key)| (normalized_alias(alias), key))
        .collect();
    let formula_of = |key: &str| {
        registry
            .iter()
            .find(|data| data.key == key)
            .map(|data| data.formula)
    };

    let mut groups: BTreeMap<String, Vec<(String, &'static str, &'static str)>> = BTreeMap::new();
    for (alias, key, source) in candidates {
        let alias = alias.trim().to_string();
        if alias == key {
            continue;
        }
        groups
            .entry(normalized_alias(&alias))
            .or_default()
            .push((alias, key, source));
    }

    let mut accepted: Vec<(String, &'static str, &'static str)> = Vec::new();
    let mut refused = Vec::new();
    for (group, rows) in groups {
        let spellings: Vec<String> = rows
            .iter()
            .map(|(alias, _, _)| alias.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let targets: Vec<String> = rows
            .iter()
            .map(|(_, key, _)| key.to_string())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let refuse = |reason: &str, candidates: Vec<String>| RefusedInputAlias {
            alias: group.clone(),
            spellings: spellings.clone(),
            candidates,
            reason: reason.to_string(),
        };
        if let Some(winner) = curated.get(&group) {
            let others: Vec<String> = targets
                .iter()
                .filter(|key| key.as_str() != *winner)
                .cloned()
                .collect();
            if !others.is_empty() {
                refused.push(refuse("curated-alias-wins", others));
            }
            accepted.extend(rows.into_iter().filter(|(_, key, _)| key == winner));
            continue;
        }
        let reason = if group.contains('@') {
            Some("revision-syntax")
        } else if keys_ci.contains(&group) {
            Some("registry-key")
        } else if mechanism_species.contains(&group) {
            Some("mechanism-species")
        } else if targets.len() > 1 {
            Some("ambiguous")
        } else if rows
            .iter()
            .all(|(_, _, source)| source.starts_with("name-prefix:"))
            && formula_of(&targets[0]).is_some_and(|formula| {
                registry
                    .iter()
                    .filter(|data| data.formula == formula)
                    .count()
                    > 1
            })
        {
            Some("qualifier-required")
        } else if crate::material::builtin_name_is_reserved(&group) {
            Some("material-name")
        } else if crate::script::is_canonical_word(&group) {
            Some("grammar-word")
        } else if rows.iter().all(|(_, _, source)| *source == "formula")
            && is_isomer_ambiguous_hill_formula(&rows[0].0)
        {
            Some("isomer-ambiguous-formula")
        } else {
            None
        };
        match reason {
            Some(reason) => refused.push(refuse(reason, targets)),
            None => accepted.extend(rows),
        }
    }

    let priority = |source: &str| {
        INPUT_ALIAS_SOURCES
            .iter()
            .position(|known| *known == source)
            .unwrap_or(usize::MAX)
    };
    let mut best: BTreeMap<(String, &'static str), &'static str> = BTreeMap::new();
    for (alias, key, source) in accepted {
        best.entry((alias, key))
            .and_modify(|current| {
                if priority(source) < priority(current) {
                    *current = source;
                }
            })
            .or_insert(source);
    }
    InputAliasTable {
        aliases: best
            .into_iter()
            .map(|((alias, canonical), source)| InputAlias {
                alias,
                canonical: canonical.to_string(),
                source: source.to_string(),
            })
            .collect(),
        refused,
    }
}

struct InputAliasIndex {
    /// (alias tokens, canonical key), tokens split once at build time so
    /// the parser's ingredient rewrite allocates nothing per alias.
    ordered: Vec<(Vec<&'static str>, &'static str)>,
    exact: std::collections::HashMap<&'static str, &'static str>,
}

fn input_alias_index() -> &'static InputAliasIndex {
    use std::sync::OnceLock;
    static INDEX: OnceLock<InputAliasIndex> = OnceLock::new();
    INDEX.get_or_init(|| {
        let pairs: Vec<(&'static str, &'static str)> = input_alias_table()
            .aliases
            .iter()
            .map(|entry| {
                let canonical = lookup_index()
                    .get(entry.canonical.as_str())
                    .map(|data| data.key)
                    .expect("generated aliases target compiled registry keys");
                let alias: &'static str = Box::leak(entry.alias.clone().into_boxed_str());
                (alias, canonical)
            })
            .collect();
        InputAliasIndex {
            exact: pairs.iter().copied().collect(),
            ordered: pairs
                .into_iter()
                .map(|(alias, canonical)| (alias.split_whitespace().collect(), canonical))
                .collect(),
        }
    })
}

/// Every accepted input spelling, pre-tokenized, as (alias tokens, key).
/// Used only where a learner TYPES an ingredient; identities inside the
/// engine (`SpeciesId::new`, serde, packs, mechanisms) are never rewritten
/// by generated spellings.
pub(crate) fn input_alias_tokens() -> &'static [(Vec<&'static str>, &'static str)] {
    &input_alias_index().ordered
}

/// Resolve a typed spelling to a registry key. Exact keys always win: a
/// string that already names a species (compiled, enzyme, basis or
/// pack-loaded) is never re-read as an alias of another.
pub fn resolve_input_alias(text: &str) -> Option<&'static str> {
    if lookup_key(text).is_some() {
        return None;
    }
    input_alias_index().exact.get(text).copied()
}

/// Resolve the curated spellings at every species identity boundary.
/// Generated spellings are deliberately NOT applied here; see
/// [`resolve_input_alias`].
///
/// Only the hand list applies here. The pack formulas (`CH4`, `C3H8`,
/// `C4H10`) stay exact identities inside the engine, because an unrenamed
/// mechanism network names its species by them; they become registry keys
/// where a learner types them, through [`typed_input_key`].
pub(crate) fn canonical_input_key(key: &str) -> &str {
    CURATED_INPUT_ALIASES
        .iter()
        .find_map(|(alias, canonical)| (*alias == key).then_some(*canonical))
        .unwrap_or(key)
}

/// Resolve every reviewed spelling (the hand list plus the pack formulas)
/// where a learner TYPES a species, and at registry lookup.
pub(crate) fn typed_input_key(key: &str) -> &str {
    // Build only from the fixed lists. Building the generated alias table
    // here would recurse through registry lookup and change pack identities.
    static TYPED: std::sync::LazyLock<std::collections::HashMap<&str, &str>> =
        std::sync::LazyLock::new(|| {
            let mut keys = std::collections::HashMap::new();
            for (alias, canonical) in curated_input_aliases() {
                keys.entry(alias).or_insert(canonical);
            }
            keys
        });
    TYPED.get(key).copied().unwrap_or(key)
}

/// A pack must not install an identity hidden by a reserved (curated)
/// input spelling. Text tokenization collapses whitespace; protect that
/// spelling as well. Generated spellings never block a pack key: exact
/// keys win over them at resolution instead.
fn reserved_input_alias(key: &str) -> bool {
    let normalized = key.split_whitespace().collect::<Vec<_>>().join(" ");
    curated_input_aliases().any(|(alias, _)| alias.eq_ignore_ascii_case(&normalized))
}

pub(crate) fn serialize_input_key<S: serde::Serializer>(
    key: &str,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(canonical_input_key(key))
}

pub(crate) fn deserialize_input_key<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<String, D::Error> {
    String::deserialize(deserializer).map(|key| {
        let canonical = canonical_input_key(&key);
        if canonical != key.as_str() {
            canonical.to_string()
        } else {
            key
        }
    })
}

impl Serialize for SpeciesId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serialize_input_key(&self.0, serializer)
    }
}

impl<'de> Deserialize<'de> for SpeciesId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize_input_key(deserializer).map(Self)
    }
}

impl SpeciesId {
    pub fn new(key: &str) -> Self {
        SpeciesId(canonical_input_key(key).to_string())
    }

    pub(crate) fn canonicalize(&mut self) {
        let canonical = canonical_input_key(&self.0);
        if canonical != self.0.as_str() {
            self.0 = canonical.to_string();
        }
    }

    /// Canonicalize a typed species: the reviewed pack formulas too.
    pub(crate) fn canonicalize_typed(&mut self) {
        let canonical = typed_input_key(&self.0);
        if canonical != self.0.as_str() {
            self.0 = canonical.to_string();
        }
    }

    pub(crate) fn canonical(&self) -> std::borrow::Cow<'_, Self> {
        if canonical_input_key(&self.0) != self.0.as_str() {
            std::borrow::Cow::Owned(Self::new(&self.0))
        } else {
            std::borrow::Cow::Borrowed(self)
        }
    }
}

impl std::fmt::Display for SpeciesId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A curated colour: sRGB plus how strongly it tints a solution.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// Tinting strength, roughly "absorbance per mol/L through 1 cm".
    /// Permanganate is enormous (you can see 10⁻⁵ M); copper sulfate is
    /// mild (you need tenths of a mol).
    pub strength: f64,
}

#[derive(PartialOrd, Ord, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Solid,
    Liquid,
    /// A dissolved solute. In a vessel whose only liquid is not water the
    /// snapshot writes it as `nonaqueous_solution` (see
    /// [`crate::vessel::nonaqueous_solvent`]); the alias reads that back.
    #[serde(alias = "nonaqueous_solution")]
    Aqueous,
    Gas,
}

/// Registry entry for one species.
/// The shelf swatch: what a bottle of this substance LOOKS like, from the
/// same curated data the bench renders with. Reflective colour for the
/// substance itself (scattering); where a solution spectrum exists, also
/// the transmitted tint of a 0.1 mol/L solution through 1 cm — the glance
/// into a reagent bottle, computed rather than painted.
pub fn shelf_swatch(s: &SpeciesData) -> (Option<[u8; 3]>, Option<[u8; 3]>) {
    let reflective = s.colour.map(|c| [c.r, c.g, c.b]);
    let solution = s.spectrum.map(|eps| {
        let mut a = [0.0f64; crate::spectrum::BANDS];
        for (band, e) in a.iter_mut().zip(eps.iter()) {
            *band = e * 0.1 * 1.0;
        }
        let rgb = crate::spectrum::transmitted_colour(&a);
        [rgb.r, rgb.g, rgb.b]
    });
    (reflective, solution)
}

/// EXP-33: where a pure substance changes state, and what it does instead
/// when it has no sharp point to change state at.
///
/// This is the data behind the melting-point apparatus, and it is curated
/// per record rather than computed: a melting point is a measured constant,
/// not something a Gibbs minimiser on this bench can find. Every field is
/// optional because "we do not know" and "it does not happen" are different
/// answers and both are common — potassium permanganate has no melting
/// point to record because it decomposes first, and saying so is the
/// chemistry, not a gap.
///
/// All temperatures are kelvin, at 1 atm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhaseTransitions {
    /// Normal melting point. `None` where the substance decomposes or
    /// sublimes instead, or where no value is curated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub melting_k: Option<f64>,
    /// Normal boiling point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boiling_k: Option<f64>,
    /// The temperature at which the solid passes straight to vapour at
    /// 1 atm — set only where sublimation, not melting, is what a bench
    /// actually sees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sublimation_k: Option<f64>,
    /// The substance comes apart here instead of melting. Recording it is
    /// the honest answer to "what is its melting point?" for every salt of
    /// an oxidising anion and every sugar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decomposition_k: Option<f64>,
    /// Hydrates only: where this bench drives the waters of crystallisation
    /// off. See `crate::phase_route` for what that claim does and does not
    /// include.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dehydration_k: Option<f64>,
    /// Per-record provenance for the temperatures above — not the species'
    /// general citation, because these values have their own source.
    pub source: &'static str,
    /// What this row does NOT claim, shown at lv3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<&'static str>,
}

impl PhaseTransitions {
    /// The temperature a melting-point apparatus would report, and whether
    /// it is really a melting point at all.
    pub fn melting_reading(&self) -> Option<(f64, TransitionOutcome)> {
        if let Some(k) = self.melting_k {
            return Some((k, TransitionOutcome::Melts));
        }
        if let Some(k) = self.sublimation_k {
            return Some((k, TransitionOutcome::Sublimes));
        }
        if let Some(k) = self.decomposition_k {
            return Some((k, TransitionOutcome::Decomposes));
        }
        self.dehydration_k
            .map(|k| (k, TransitionOutcome::LosesWater))
    }

    /// The temperature a boiling apparatus would report.
    pub fn boiling_reading(&self) -> Option<(f64, TransitionOutcome)> {
        if let Some(k) = self.boiling_k {
            return Some((k, TransitionOutcome::Boils));
        }
        if let Some(k) = self.sublimation_k {
            return Some((k, TransitionOutcome::Sublimes));
        }
        self.decomposition_k
            .map(|k| (k, TransitionOutcome::Decomposes))
    }
}

/// What actually happens when a pure sample is heated past its recorded
/// temperature. A melting point that is really a decomposition is one of
/// the commonest things a school table hides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionOutcome {
    Melts,
    Boils,
    Sublimes,
    Decomposes,
    LosesWater,
}

impl TransitionOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Melts => "melts",
            Self::Boils => "boils",
            Self::Sublimes => "sublimes",
            Self::Decomposes => "decomposes",
            Self::LosesWater => "loses its water of crystallisation",
        }
    }
}

/// A dry solid's bulk electrical resistivity, with the citation that has
/// to travel with it.
///
/// This is a different claim from anything in [`PhaseTransitions`] and a
/// different claim from the aqueous conductivity the meter usually reports:
/// a solution conducts because ions move through it, and a metal conducts
/// because its electrons are not attached to any one atom. Sharing a field
/// between the two would let a reader mistake one for the other, so they
/// do not share one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Resistivity {
    /// Ohm-metres at 293.15 K.
    pub ohm_m: f64,
    /// Per-record provenance - this value's own source, not the species'
    /// general citation.
    pub source: &'static str,
    /// What this row does NOT claim: purity, temper, alloy, anisotropy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<&'static str>,
}

impl Resistivity {
    /// The reciprocal, S/m - what a conductance meter reads directly.
    /// Resistivity is what the handbooks tabulate, so it is what the
    /// registry stores; the meter inverts it rather than storing both.
    pub fn conductivity_s_per_m(&self) -> f64 {
        1.0 / self.ohm_m
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeciesData {
    pub key: &'static str,
    pub name: &'static str,
    pub formula: &'static str,
    pub inchikey: &'static str,
    /// g/mol
    pub molar_mass: f64,
    /// Molar heat capacity of the phase it is added as, J/(mol·K), at
    /// 298.15 K. Stays the fallback: see `heat_capacity_polys`.
    pub heat_capacity: f64,
    /// How that heat capacity changes with temperature, per phase, where a
    /// published curve exists — empty where none does.
    ///
    /// The constant above is right at room temperature and wrong in a
    /// crucible: calcite costs 82 J/(mol·K) to warm on a bench and about 130
    /// at 1500 K, and a burner billed at the first while driving to the
    /// second hands the charge energy its own ledger never books. The curve
    /// is kept BESIDE the constant rather than replacing it so that "we have
    /// a curve for this" and "we do not" stay different states of the data
    /// instead of one silent extrapolation.
    ///
    /// Water has three entries here, one per phase, for the same reason
    /// `states::heat_capacity_in` exists at all.
    #[serde(default, skip_deserializing)]
    pub heat_capacity_polys: &'static [crate::heat_capacity::CpPolynomial],
    /// Density of the pure substance at ~25 °C, g/mL (used for volume of
    /// liquids; approximate, additive-volume assumption is surfaced to the
    /// renderer as such).
    pub density: f64,
    /// Phase the pure substance is in at room conditions.
    pub standard_phase: Phase,
    /// Colour word for observations ("white", "colourless", …), if curated.
    pub appearance: Option<&'static str>,
    /// The colour this substance gives a flame, where it has a
    /// characteristic one. Curated: atomic emission is spectroscopy, not
    /// something the thermodynamic data knows.
    #[serde(default)]
    pub flame_colour: Option<&'static str>,
    /// Reflective colour: what a powder or lump *looks* like. This is
    /// scattering, not transmission, so it stays a plain sRGB value.
    #[serde(default)]
    pub colour: Option<Colour>,
    /// Absorption spectrum of the dissolved species, ε(λ) in
    /// L·mol⁻¹·cm⁻¹ across `spectrum::BAND_NM`. Where a species has one,
    /// solution colour is computed from Beer–Lambert and the CIE observer
    /// rather than tinted — so mixtures compose, concentration changes
    /// hue, and path length matters.
    #[serde(skip, default)]
    pub spectrum: Option<&'static crate::spectrum::Spectrum>,
    /// Enthalpy of dissolution in water, kJ/mol, positive = endothermic.
    /// Feeds the vessel energy balance: dissolving NaOH warms the beaker,
    /// dissolving ammonium nitrate would cool it. `None` = not curated yet
    /// (no heat effect is applied, honestly).
    pub dissolution_enthalpy_kj: Option<f64>,
    /// One-line provenance for the constants above.
    /// A salt that goes into solution but whose solution chemistry no
    /// wired engine models.
    ///
    /// The example this doc used to give was sodium thiosulfate, and the
    /// sentence was "Sodium thiosulfate is in no PHREEQC database we
    /// ship". It is in one: `vendor/iphreeqc/database/llnl.dat` line 229
    /// is `S(+2)     S2O3-2    0         S`, with the formation at line
    /// 739 and `H+ + S2O3-2 = HS2O3-`, `log_k 1.0139`, at line 4585. llnl
    /// is vendored here and not routed, which is a fair thing to say and
    /// is not what was said. `databases::minteq_v4()` borrows the couple
    /// now and the salt speciates like any other, so this flag has one
    /// fewer holder.
    ///
    /// What the flag still means is unchanged, and sucrose is the honest
    /// example: it dissolves, and that is all we claim. No speciation, no
    /// contribution to pH or ionic strength, and the lab says so. Leaving
    /// a freely soluble substance sitting at the bottom of the beaker as a
    /// white solid is a *visibly* wrong observation, which is why the flag
    /// exists rather than a refusal.
    ///
    /// **A flag left set after an engine gains the species double-counts
    /// it** — `solve::dissolved_particles` adds every holder to
    /// the colligative particle count on the registry's own word that
    /// nothing else has, so the boiling point would move twice. That is a
    /// data fix rather than a guess in the solver, and it was made in the
    /// same change that borrowed the couple.
    #[serde(default)]
    pub dissolves_without_speciation: bool,
    /// Conservative room-temperature aqueous solubility limit in grams of
    /// solute per 100 mL liquid water. `None` means no finite dissolution
    /// model is installed; this is deliberately separate from speciation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aqueous_solubility_g_per_100_ml: Option<f64>,
    /// KID-7: the same limit at 100 °C, where a reviewed second point
    /// exists. Two points make a line, and a line is the whole of the
    /// temperature dependence this bench claims — enough for the one
    /// observation the crystal experiments are run to make, which is that
    /// hot water holds far more sugar than cold water does.
    ///
    /// `None` means the solute is modelled as temperature-independent, and
    /// the bench says so rather than extrapolating from one point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aqueous_solubility_g_per_100_ml_at_100c: Option<f64>,
    /// Some solids are the *stable* phase and still do not appear on a
    /// bench, because the metastable one nucleates first and then sits
    /// there — Ostwald's rule of stages. Copper(II) hydroxide is the
    /// classic case: tenorite (CuO) is more stable by ~1.0 log unit, yet
    /// adding lye to copper sulfate gives the pale blue hydroxide gel, and
    /// it is *heating* that turns it black.
    ///
    /// A Gibbs-minimising engine cannot discover that, because it is a
    /// statement about rates. So it is recorded here as data with its own
    /// provenance rather than special-cased in a solver: below this
    /// temperature the phase is not offered, and above it the engine is
    /// free to find it. `None` means no kinetic barrier is claimed.
    #[serde(default)]
    pub forms_only_above_k: Option<f64>,
    #[serde(default)]
    pub magnetic: bool,
    /// EXP-33: melting, boiling, sublimation, decomposition, dehydration —
    /// with their own citation. `None` means no transition temperature has
    /// been curated for this species and the apparatus says so rather than
    /// guessing one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transitions: Option<PhaseTransitions>,
    /// Bulk electrical resistivity of the dry solid, with its own citation.
    /// `None` means none is curated and the conductance meter says so
    /// rather than guessing one - which is the whole difference between a
    /// bench that can say why wire is copper and one that cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electrical_resistivity: Option<Resistivity>,
    pub provenance: &'static str,
}

/// KID-2 / KID-10: are these two species the same Brønsted acid, one of
/// them having lost a proton?
///
/// A Brønsted acid and its conjugate base differ only in hydrogen count and
/// charge, so the family is the set of species sharing a non-hydrogen
/// composition. This exists because the aqueous solver rewrites the ledger:
/// pour vinegar into water and what remains is `CH3COO-`, not `CH3COOH`.
/// Any model that looks up an acid *by key* therefore stops working the
/// moment the solver runs, and it does so silently.
///
/// That has now been the cause of three separate defects — milk that would
/// not curdle (KID-2), vinegar that had no smell (KID-10), and it is worth
/// keeping in one place so the fourth is a lookup rather than a rediscovery.
pub fn same_bronsted_family(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let skeleton = |key: &str| -> Option<Vec<(String, f64)>> {
        let formula = crate::stoich::parse_formula(lookup_key(key).map(|d| d.formula)?).ok()?;
        Some(
            formula
                .counts
                .iter()
                .filter(|(element, _)| element.as_str() != "H")
                .map(|(element, count)| (element.clone(), *count))
                .collect(),
        )
    };
    match (skeleton(a), skeleton(b)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

impl SpeciesData {
    /// KID-7: how much of this solute 100 mL of water holds at `t_k`.
    ///
    /// A measured curve where there is one ([`crate::solubility`]). Else van 't Hoff between the reviewed 20 °C and 100 °C points (the
    /// logarithm of the solubility is linear in 1/T) and held flat outside
    /// them. A straight line in the solubility itself put 18.8 g of
    /// potassium dichromate into 100 mL at 25 °C, where 15 g dissolves. A
    /// solute with only one reviewed point is returned unchanged at every
    /// temperature.
    ///
    /// A registry organic solid with no registry figure falls back to a
    /// cited measured series (`organic_solid_solubility::ROWS`), so it
    /// takes the same dissolution route as every other solid instead of
    /// being declared unmodelled and then consumed undissolved.
    pub fn aqueous_solubility_at(&self, t_k: f64) -> Option<f64> {
        if let Some(limit) =
            crate::thermal_chemistry::teaching_solubility_g_per_100_ml(self.key, t_k)
        {
            return Some(limit);
        }
        let measured = crate::solubility::molecule_g_per_100_g(self.key, t_k).or_else(|| {
            // A salt's is only given in place of a rougher figure: whether it
            // has one at all decides who dissolves it.
            self.aqueous_solubility_g_per_100_ml?;
            let row = crate::solubility::row_for(self.key)?;
            Some(row.grams_per_kg_at(t_k) / 10.0)
        });
        if let Some(limit) = measured {
            let water = lookup_key("water").map_or(1.0, |water| water.density);
            return Some(limit * water);
        }
        let Some(cold) = self.aqueous_solubility_g_per_100_ml else {
            return crate::organic_solid_solubility::g_per_100_ml(self.key, t_k);
        };
        let Some(hot) = self.aqueous_solubility_g_per_100_ml_at_100c else {
            return Some(cold);
        };
        const COLD_K: f64 = 293.15;
        const HOT_K: f64 = 373.15;
        let t = t_k.clamp(COLD_K, HOT_K);
        let f = (1.0 / COLD_K - 1.0 / t) / (1.0 / COLD_K - 1.0 / HOT_K);
        if cold <= 0.0 || hot <= 0.0 {
            return Some(cold + f * (hot - cold));
        }
        Some(cold * (hot / cold).powf(f))
    }

    pub fn moles_from_grams(&self, g: Grams) -> Moles {
        Moles(g.0 / self.molar_mass)
    }

    pub fn grams_from_moles(&self, n: Moles) -> Grams {
        Grams(n.0 * self.molar_mass)
    }

    /// Litres one mole of this substance occupies as the pure condensed
    /// phase: molar mass over density.
    ///
    /// It is what makes a mole of a fluffy hydroxide draw bigger than a
    /// mole of a dense sulfate — calcite 0.037 L/mol, gypsum 0.075,
    /// halite 0.027 — and it is a property of the substance, not of any
    /// vessel. A renderer that reads it off a scene row can only size a
    /// deposit while the deposit is still there; a species that
    /// precipitates and redissolves in the same step has no row left to
    /// read, and read the wrong grain size for it.
    ///
    /// `None` where the registry has no usable density, so a caller can
    /// say "unknown" rather than draw a guess as though it were the
    /// number.
    pub fn molar_volume_l_per_mol(&self) -> Option<f64> {
        (self.density.is_finite() && self.density > 0.0)
            .then(|| self.liters_from_moles(Moles(1.0)).0)
            .filter(|litres| litres.is_finite() && *litres > 0.0)
    }

    /// Room this much takes at 25 °C. A vessel's contents at their own
    /// temperature are [`crate::vessel::Vessel::liquid_volume`].
    pub fn liters_from_moles(&self, n: Moles) -> Liters {
        crate::volumetrics::liters_at_room(self, n)
    }

    /// What a measured volume holds at 25 °C.
    pub fn moles_from_liters(&self, v: Liters) -> Moles {
        crate::volumetrics::moles_at_room(self, v)
    }
}

// Dissolved ions carry heat_capacity 0.0: partial molar heat capacities
// of aqueous ions are small (often negative) and are not modelled at this
// stage — the solution's heat capacity is carried by its water. Ion
// densities are unused (solution volume is carried by the liquid phase).
// The registry table is generated at build time from
// data/registry/registry-source-v1.json (CAP-21): the pack is the source
// of truth, the table stays `static` with `&'static str` fields at zero
// runtime cost, and adding a species is a data change, not a code
// change. tests/registry_snapshot.rs pins the generated table to the
// golden captured from the hand-written one it replaced; see build.rs
// for the join.
include!(concat!(env!("OUT_DIR"), "/species_generated.rs"));

/// The active registry. Currently the static REGISTRY; when the pack
/// loading path is wired (DATA-010), this will return pack-loaded data
/// with the same `&'static` lifetime via `OnceLock` + `Box::leak`.
pub fn registry() -> &'static [SpeciesData] {
    REGISTRY
}

/// OPT-4: O(1) species lookup via a lazily-built index.
///
/// The first call builds a HashMap from key → &SpeciesData; subsequent
/// calls are a single hash probe instead of a linear scan of 75+ entries.
fn lookup_index() -> &'static std::collections::HashMap<&'static str, &'static SpeciesData> {
    use std::sync::OnceLock;
    static INDEX: OnceLock<std::collections::HashMap<&'static str, &'static SpeciesData>> =
        OnceLock::new();
    INDEX.get_or_init(|| registry().iter().map(|s| (s.key, s)).collect())
}

/// WS-A: the bulk reagent set (`crate::precision::bulk_registry`), indexed
/// once. Consulted after the curated table, so a curated row always wins.
fn bulk_index() -> &'static std::collections::HashMap<&'static str, &'static SpeciesData> {
    use std::sync::OnceLock;
    static INDEX: OnceLock<std::collections::HashMap<&'static str, &'static SpeciesData>> =
        OnceLock::new();
    INDEX.get_or_init(|| {
        crate::precision::bulk_registry()
            .iter()
            .map(|s| (s.key, s))
            .collect()
    })
}

// ── DATA-010: the loaded-species overlay ────────────────────────────
// Pack-loaded species live beside the compiled REGISTRY: the static
// table stays zero-cost, and loaded entries are leaked once per pack
// per session. Built-ins always win a key collision — a pack cannot
// silently redefine the chemistry the tests pinned.

fn loaded_index(
) -> &'static std::sync::RwLock<std::collections::HashMap<String, &'static SpeciesData>> {
    use std::sync::OnceLock;
    static LOADED: OnceLock<
        std::sync::RwLock<std::collections::HashMap<String, &'static SpeciesData>>,
    > = OnceLock::new();
    LOADED.get_or_init(|| std::sync::RwLock::new(std::collections::HashMap::new()))
}

/// Register pack-loaded species. Returns (added, skipped): built-ins
/// and already-loaded keys are skipped, never replaced.
pub fn register_loaded(list: Vec<SpeciesData>) -> (usize, usize) {
    let mut added = 0;
    let mut skipped = 0;
    // Check material reservations before taking the species write lock.
    let candidates = list
        .into_iter()
        .filter(|s| {
            let reserved = s.key.contains('@') || crate::material::name_is_reserved(s.key);
            if reserved {
                skipped += 1;
            }
            !reserved
        })
        .collect::<Vec<_>>();
    let mut map = loaded_index().write().expect("loaded-species lock");
    for s in candidates {
        if reserved_input_alias(s.key)
            || lookup_index().contains_key(s.key)
            || bulk_index().contains_key(s.key)
            || map.contains_key(s.key)
        {
            skipped += 1;
            continue;
        }
        let leaked: &'static SpeciesData = Box::leak(Box::new(s));
        map.insert(leaked.key.to_string(), leaked);
        added += 1;
    }
    (added, skipped)
}

/// Every species the lab knows: the compiled registry plus everything
/// loaded from packs — the shelf's honest inventory.
pub fn all_species() -> Vec<&'static SpeciesData> {
    let map = loaded_index().read().expect("loaded-species lock");
    registry()
        .iter()
        .chain(crate::precision::bulk_registry().iter())
        .chain(crate::enzyme::ADDITIONAL_ENZYME_SPECIES.iter())
        .chain(crate::reducing_sugar::PRODUCT_SPECIES.iter())
        .chain(crate::dry_reactions::PRODUCT_SPECIES.iter())
        .chain(crate::iron_ferrocyanide::SPECIES.iter())
        .chain(crate::thermal_chemistry::EXTRA_SPECIES.iter())
        .chain(map.values().copied())
        .collect()
}

/// How many pack-loaded species are active.
pub fn loaded_count() -> usize {
    loaded_index().read().expect("loaded-species lock").len()
}

// ── The analytical aqueous basis carrier ────────────────────────────
// A solved vessel's `contents` are ANALYTICAL component totals, and a
// component basis needs its own H/O balance: PHREEQC's solvent belongs to
// its full species distribution, not to the inventory the bench publishes.
// `kerotakis_phreeqc::inventory::complete_basis` closes that balance with
// water plus one acid/base equivalent term — see the module doc there.
//
// That term used to be published under hydroxide's own name, and it is not
// hydroxide. It is the leftover of `2·O − H` over everything else booked,
// which is the same number as the solution's residual cation charge, and
// it agrees with the measured hydroxide only where the charge really is
// carried by free base. In an equimolar acetate buffer it read 5.17e-4 mol
// where a pH of 4.66 can hold 4.6e-10, and under a perturbation it moved
// 1.30x where hydroxide must move 2.33x (`kerotakis-cli`,
// `tests/perturbation.rs`, case 7/7). The measured hydroxide has always
// been kept separately, in `Vessel::free_hydroxide` and in the reported
// speciation; only the wire was lying.
//
// So the carrier is named for what it is. `OH-` stays a real species and
// keeps meaning real hydroxide — a chloralkali cell deposits caustic soda
// as an `OH-` portion and a curated reaction can make one — and the basis
// term is `base_equivalents`, in the vocabulary
// `inventory.rs`/`family.rs`/`enthalpy.rs` already use for it
// ("analytical acid/base equivalents", "inventory coordinates, not
// additional free ions").

/// The analytical BASE equivalents that close a solved vessel's H/O basis:
/// an inventory coordinate, not an amount of hydroxide.
///
/// One equivalent carries one O, one H and one negative charge, which is
/// why it is priced and conserved exactly as `OH-` is — the stoichiometry
/// is honest, the name it used to wear was not. Anything asking "how much
/// free base is there" wants [`crate::vessel::Vessel::free_hydroxide`] or
/// the reported speciation instead; anything asking "does this inventory
/// balance" wants this.
pub const BASE_EQUIVALENTS: &str = "base_equivalents";

/// Whether a `contents` key is an acid/base coordinate of the analytical
/// basis rather than an amount of a substance — the one predicate every
/// site that used to write `matches!(key, "H+" | "OH-")` now asks.
///
/// Three keys, for two different reasons:
///
/// * [`BASE_EQUIVALENTS`] is the basis term this rename introduced.
/// * `H+` is its acid half, and is published under the proton's name for
///   the same bad reason the base half used to be. It is the same defect
///   and it is NOT fixed here: `kerotakis-safety` already refuses to read
///   it as a strong-acid bottle ("analytical proton equivalents are not a
///   strong-acid bottle"), which blunts it, and widening a contract change
///   past what was decided is its own kind of surprise. Recorded, not
///   fixed.
/// * `OH-` stays in the set because a genuine hydroxide portion — the
///   caustic soda a chloralkali cell makes, a curated reaction's product —
///   is folded into this same basis by the aqueous tail, and every one of
///   these sites excluded it before the rename. Excluding it is what keeps
///   the rename a rename.
pub fn is_acid_base_basis(key: &str) -> bool {
    matches!(key, "H+" | "OH-" | BASE_EQUIVALENTS)
}

/// The basis carrier's species data: the registry's `OH-` row with the key,
/// the name, the identity and the provenance replaced. Derived rather than
/// retyped so the mass, the formula and the (zero) heat capacity cannot
/// drift from the ion whose stoichiometry it borrows, and deliberately NOT
/// in [`all_species`]: it is not on the shelf, nothing can be weighed out
/// of it, and no hazard row, translation gate or codex entry is owed for it.
fn basis_species_data(key: &str) -> Option<&'static SpeciesData> {
    if key != BASE_EQUIVALENTS {
        return None;
    }
    use std::sync::OnceLock;
    static BASIS: OnceLock<&'static SpeciesData> = OnceLock::new();
    Some(*BASIS.get_or_init(|| {
        let mut data = lookup_index()
            .get("OH-")
            .copied()
            .expect("the registry defines the hydroxide ion")
            .clone();
        data.key = BASE_EQUIVALENTS;
        data.name = "base equivalents";
        // Not a substance, so it has no substance identity. An InChIKey
        // here would claim this slot IS hydroxide, which is the claim the
        // rename exists to withdraw.
        data.inchikey = "";
        data.provenance = "Analytical aqueous basis coordinate: the base half of the \
                           acid/base equivalents that close a solved vessel's H/O \
                           balance. Stoichiometry and mass are the registry's OH- row \
                           because one equivalent is one OH by construction; this is \
                           not a measurement of hydroxide, which is carried by \
                           Vessel::free_hydroxide and the reported speciation.";
        &*Box::leak(Box::new(data))
    }))
}

pub fn lookup(id: &SpeciesId) -> Option<&'static SpeciesData> {
    lookup_key(id.0.as_str())
}

/// Registry-authoritative English source name for display and localization.
/// Unknown/native identifiers remain exact; no names are inferred from spelling.
pub fn english_name(key: &str) -> &str {
    lookup_key(key).map(|data| data.name).unwrap_or(key)
}

pub fn lookup_key(key: &str) -> Option<&'static SpeciesData> {
    lookup_resolved_key(typed_input_key(key))
}

fn lookup_resolved_key(key: &str) -> Option<&'static SpeciesData> {
    if let Some(s) = lookup_index().get(key).copied() {
        return Some(s);
    }
    if let Some(s) = bulk_index().get(key).copied() {
        return Some(s);
    }
    if let Some(s) = basis_species_data(key) {
        return Some(s);
    }
    if let Some(s) = crate::enzyme::species_data(key) {
        return Some(s);
    }
    if let Some(s) = crate::reducing_sugar::species_data(key) {
        return Some(s);
    }
    if let Some(s) = crate::iron_ferrocyanide::species_data(key) {
        return Some(s);
    }
    if let Some(s) = crate::dry_reactions::species_data(key) {
        return Some(s);
    }
    if let Some(s) = crate::thermal_chemistry::species_data(key) {
        return Some(s);
    }
    loaded_index()
        .read()
        .expect("loaded-species lock")
        .get(key)
        .copied()
}
