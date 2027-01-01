//! Derived knowledge: everything this crate needs to know about a
//! thermodynamic database is parsed from the database itself — master
//! species per element (with formula weights), phase dissolution equations
//! (stoichiometry, hydrate waters, gas-ness, log K), and element coverage.
//! No hand-maintained tables of what the databases already state
//! ("derived, not hardcoded" applies to our own glue too).

use kerotakis_core::phrase::{Phrase, Slot};
use std::collections::BTreeMap;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MasterSpecies {
    /// The element name as the database writes it (e.g. "C(4)", "S(6)").
    pub element: String,
    /// The master species (e.g. "CO3-2", "SO4-2").
    pub species: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PhaseInfo {
    /// The solid/gas formula on the left of the dissolution equation,
    /// e.g. "CaSO4:2H2O", "NaCl", "CO2".
    pub formula: String,
    /// Anhydrous element counts of the formula (charge ignored, hydrate
    /// waters excluded), e.g. Gypsum → {Ca:1, S:1, O:4}.
    pub composition: BTreeMap<String, f64>,
    /// Waters of crystallisation per formula unit (the ":nH2O" suffix).
    pub waters: f64,
    /// Canonical elements the dissolution reaction moves into solution,
    /// with stoichiometry, e.g. Gypsum → [(Ca,1),(S(6),1)].
    pub elements: Vec<(String, f64)>,
    /// log K of the dissolution reaction (for polymorph choice: the stable
    /// polymorph has the lowest solubility, i.e. lowest log_k).
    pub log_k: Option<f64>,
    /// Enthalpy of the dissolution reaction AS WRITTEN, kJ/mol, from the
    /// database's `delta_h` or analytic slope, normalised out of whatever unit it
    /// was written in (minteq.v4 writes kJ, wateq4f writes kcal).
    ///
    /// `None` means the entry states no enthalpy, which is not the same as
    /// stating zero: a phase without one has no temperature dependence in
    /// this database and nothing may be derived from it.
    #[serde(default)]
    pub delta_h_kj: Option<f64>,
    /// What the dissolution reaction puts INTO solution, as the database
    /// writes it: (species, coefficient), `H2O` and `e-` dropped.
    ///
    /// Kept because a phase's enthalpy is only half an answer without it.
    /// `delta_h` is the enthalpy of the reaction AS WRITTEN, and the two
    /// databases do not write the same reaction: minteq.v4 dissolves CO2(g)
    /// to `2 H+ + CO3-2`, which are master species and cost nothing, while
    /// wateq4f dissolves it to an aqueous `CO2` that carries -24 kJ/mol of
    /// its own. Reading the enthalpy without the products put carbon
    /// dioxide at +19.98 kJ/mol on one route and -4.06 on the other, for
    /// the same gas leaving the same beaker.
    #[serde(default)]
    pub products: Vec<(String, f64)>,
    /// Electrons in the dissolution reaction as written (either side).
    /// Non-zero means the phase is reached only through a change of
    /// oxidation state, so its saturation index is a statement about the
    /// solution's pe: elemental sulfur against sulfide, for one.
    #[serde(default)]
    pub electrons: f64,
    /// Name ends in "(g)".
    pub is_gas: bool,
}

/// The activity model a database declares — derived from its own content,
/// not asserted by us: a `PITZER` block means the specific-ion-interaction
/// model; per-species `-gamma` parameters mean the WATEQ Debye-Hückel
/// extension; otherwise PHREEQC's Davies default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ActivityModel {
    /// Specific-ion interaction (Pitzer): valid to high ionic strength.
    Pitzer,
    /// WATEQ Debye-Hückel extension: reliable to roughly I = 1 mol/kgw.
    WateqDebyeHuckel,
    /// Specific ion interaction theory (Brønsted-Guggenheim-Scatchard): a
    /// `SIT` block of pairwise interaction coefficients, as in sit.dat.
    Sit,
    /// Davies equation: PHREEQC's default, roughly I < 0.5 mol/kgw.
    #[default]
    Davies,
}

impl ActivityModel {
    /// The description in ENGLISH, which is where it stays.
    ///
    /// Two consumers that are not readers depend on the exact bytes:
    /// `kerotakis_core::solve` asks whether `Provenance.model` starts with
    /// `states::ION_INTERACTION_MODEL_PREFIX` to choose between the
    /// ion-interaction and the ideal colligative route — a freezing point
    /// moves by degrees on the answer — and the provenance tests assert
    /// the strings. [`ActivityModel::phrase`] renders back to exactly
    /// this, which is what keeps them still.
    pub fn describe(self) -> &'static str {
        match self {
            ActivityModel::Pitzer => {
                "Pitzer specific-ion-interaction model (fitted per electrolyte to stated molality ranges)"
            }
            ActivityModel::WateqDebyeHuckel => {
                "WATEQ Debye-Hückel extension (reliable to about I = 1 mol/kgw)"
            }
            ActivityModel::Sit => {
                "SIT specific ion interaction theory (pairwise interaction coefficients fitted per ion pair)"
            }
            ActivityModel::Davies => "Davies equation (reliable to about I = 0.5 mol/kgw)",
        }
    }

    /// The same description as a RECIPE: the model's NAME in a text slot,
    /// its reliability bound as a NUMBER, and the sentence between them as
    /// the part a catalogue translates.
    ///
    /// *Pitzer*, *WATEQ Debye-Hückel* and *Davies* are people and a
    /// program, and none of them is translated in any language — so each
    /// travels in a [`Slot::Text`], the slot that is never looked up.
    ///
    /// The bound is a `Slot::number` and that is the half that could not
    /// have survived as prose: German writes *I = 0,5 mol/kgw*, and no
    /// catalogue over a finished English string can know there was a
    /// decimal point in it to move.
    ///
    /// `render(Locale::EN)` is byte-identical to [`ActivityModel::describe`]
    /// — asserted by
    /// `the_recipe_renders_the_english_description_exactly` below.
    #[must_use]
    pub fn phrase(self) -> Phrase {
        match self {
            ActivityModel::Pitzer => Phrase::new(
                "provenance.model.ion-interaction",
                "{name} specific-ion-interaction model (fitted per electrolyte to stated molality ranges)",
                vec![("name".to_string(), Slot::text("Pitzer"))],
            ),
            ActivityModel::WateqDebyeHuckel => Phrase::new(
                "provenance.model.wateq-debye-huckel",
                "{name} extension (reliable to about I = {ionic_strength} mol/kgw)",
                vec![
                    ("name".to_string(), Slot::text("WATEQ Debye-Hückel")),
                    ("ionic_strength".to_string(), Slot::number("1")),
                ],
            ),
            ActivityModel::Sit => Phrase::new(
                "provenance.model.specific-ion-interaction-theory",
                "{name} specific ion interaction theory (pairwise interaction coefficients fitted per ion pair)",
                vec![("name".to_string(), Slot::text("SIT"))],
            ),
            ActivityModel::Davies => Phrase::new(
                "provenance.model.davies",
                "{name} equation (reliable to about I = {ionic_strength} mol/kgw)",
                vec![
                    ("name".to_string(), Slot::text("Davies")),
                    ("ionic_strength".to_string(), Slot::number("0.5")),
                ],
            ),
        }
    }
}

#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct DbIndex {
    /// Canonical element name → master species.
    pub masters: BTreeMap<String, MasterSpecies>,
    /// Master species name → canonical element (reverse lookup).
    pub species_element: BTreeMap<String, String>,
    /// Direct conjugate bases, e.g. H2S = HS- + H+. Only for checking
    /// donor definitions. These are not new master species.
    #[serde(skip)]
    pub conjugate_bases: BTreeMap<String, String>,
    /// Phase name → info.
    pub phases: BTreeMap<String, PhaseInfo>,
    /// Aqueous species name → the enthalpy of the `SOLUTION_SPECIES`
    /// reaction that DEFINES it, kJ/mol, as the database writes it
    /// (`H+ + CO3-2 = HCO3-` → the enthalpy of that association).
    ///
    /// This is the same quantity PHREEQC's `GetSpeciesDeltaH` returns, read
    /// from the file instead of from a running engine — which is what lets
    /// a reaction enthalpy be combined with a PHASES one, since phases have
    /// no engine accessor at all.
    #[serde(default)]
    pub species_delta_h_kj: BTreeMap<String, f64>,
    /// Aqueous species name → its enthalpy relative to the PRIMARY master
    /// basis, kJ/mol: the defining reaction's `delta_h` plus the basis
    /// enthalpies of every other species in that reaction, followed back
    /// until only primary masters, `H+`, `H2O` and `e-` remain.
    ///
    /// `species_delta_h_kj` alone is relative to whatever the reaction's
    /// left-hand side is, and that is a master only sometimes. wateq4f and
    /// phreeqc.dat define `NH4+` from `NO3-` by an eight-electron reduction
    /// (−782.6 kJ/mol) and then `NH3` from `NH4+` (+52.2). Reading both
    /// raw puts the two members of one acid–base pair 835 kJ/mol apart
    /// instead of 52, and `NH4Cl + NaOH` froze the beaker. The same split
    /// sits under every `Fe+3` complex (defined from `Fe+3`, itself defined
    /// from `Fe+2`) and every sulfide (defined from `HS-`, itself defined
    /// from `SO4-2`).
    ///
    /// A species whose chain reaches a non-master that states no enthalpy
    /// is ABSENT here even when its own reaction has one: half a chain is
    /// not a smaller error, it is the same error, so it declines by name.
    #[serde(default)]
    pub species_basis_h_kj: BTreeMap<String, f64>,
    /// Species with a stated enthalpy whose chain to the basis could not be
    /// closed. Kept apart from "no chain recorded" so a hand-built index
    /// (or a species defined outside a parsed reaction) still reads its
    /// stated value, while a parsed half-chain declines.
    #[serde(default)]
    pub species_basis_declined: std::collections::BTreeSet<String>,
    /// Activity model, derived from the file's own declarations.
    pub activity_model: ActivityModel,
    /// Literature citations found in the file's comments, in file order.
    /// These are the database's own record of where its numbers came from.
    pub citations: Vec<String>,
    /// Elements this database gives more than one oxidation state.
    ///
    /// Derived from the master-species block, which names them outright:
    /// `Fe(+2)`, `Fe(+3)`, `Mn(7)`, `N(-3)`. It is the difference between a
    /// solution whose redox state is *determined* by what is dissolved in
    /// it and one where pe is simply the value PHREEQC was handed — and
    /// reporting the second as a result would be reporting a default as a
    /// measurement.
    pub redox_elements: std::collections::BTreeSet<String>,
}

/// A comment that names a year and an author-ish token is the database
/// recording where a number came from ("Bénézeth et al., 2018, GCA 224").
fn looks_like_citation(c: &str) -> bool {
    let has_year = c
        .split(|ch: char| !ch.is_ascii_digit())
        .any(|t| t.len() == 4 && t.starts_with("19") || t.len() == 4 && t.starts_with("20"));
    let has_name = c.contains("et al") || c.contains(", 19") || c.contains(", 20");
    has_year && has_name
}

/// Canonicalise an element/valence name across databases: "C(+4)" and
/// "C(4)" are the same; carbon valence states collapse to "C" (we book
/// total dissolved carbonate). Others keep their valence tag.
pub fn canon_element(el: &str) -> String {
    let el = el.replace("(+", "(");
    match el.as_str() {
        "C(4)" => "C".to_string(),
        _ => el,
    }
}

impl DbIndex {
    pub fn parse(db: &[u8]) -> DbIndex {
        let text = String::from_utf8_lossy(db);
        let mut idx = DbIndex::default();
        let mut valences: BTreeMap<String, usize> = BTreeMap::new();
        let mut section = "";
        let mut pending_phase: Option<String> = None;
        let mut pending_species: Option<String> = None;
        // Collect slopes separately so the reference policy is independent of
        // statement order and line breaks.
        let mut analytic_species: BTreeMap<String, f64> = BTreeMap::new();
        let mut analytic_phases: BTreeMap<String, f64> = BTreeMap::new();
        let mut last_inserted: Option<String> = None;
        // Each species' defining reaction: (left-hand terms, right-hand
        // terms other than the species defined). Latest definition wins,
        // as it does in PHREEQC.
        let mut reactions: BTreeMap<String, SpeciesReaction> = BTreeMap::new();

        // Activity model: derived from what the file declares about itself.
        idx.activity_model = if text.contains("\nPITZER") {
            ActivityModel::Pitzer
        } else if text.contains("\nSIT") {
            ActivityModel::Sit
        } else if text.contains("-gamma") {
            ActivityModel::WateqDebyeHuckel
        } else {
            ActivityModel::Davies
        };

        // A semicolon starts another PHREEQC statement on the same line.
        // Remove comments first: references can themselves contain semicolons.
        let mut citations = Vec::new();
        let statements = text.lines().flat_map(|raw| {
            let code = if let Some((code, comment)) = raw.split_once('#') {
                let c = comment.trim();
                if c.len() > 12 && looks_like_citation(c) && !citations.iter().any(|e| e == c) {
                    citations.push(c.to_string());
                }
                code
            } else {
                raw
            };
            code.split(';').enumerate()
        });
        for (position, line) in statements {
            if line.trim().is_empty() {
                continue;
            }
            let first = line.split_whitespace().next().unwrap_or("");
            // Keyword lines are upper-case at column 0.
            if !line.starts_with([' ', '\t'])
                && first.len() > 3
                && first.chars().all(|c| c.is_ascii_uppercase() || c == '_')
            {
                section = match first {
                    "SOLUTION_MASTER_SPECIES" => "masters",
                    "SOLUTION_SPECIES" => "species",
                    "PHASES" => "phases",
                    _ => "",
                };
                pending_phase = None;
                pending_species = None;
                continue;
            }

            match section {
                "masters" => {
                    let tokens: Vec<&str> = line.split_whitespace().collect();
                    if tokens.len() < 2 {
                        continue;
                    }
                    let element = canon_element(tokens[0]);
                    if element == "E" {
                        continue;
                    }
                    // A valence-tagged master line — `Fe(+2)`, `Mn(7)` — is
                    // the database declaring that this element has more than
                    // one oxidation state to be in.
                    if tokens[0].contains('(') && tokens[0].contains(')') {
                        // Keyed on the *base* element. `canon_element` keeps
                        // the valence tag ("Mn(7)" stays "Mn(7)") because
                        // element totals are queried by it, so counting on
                        // that gave every oxidation state its own bucket and
                        // nothing ever reached two.
                        let base = tokens[0].split('(').next().unwrap_or(tokens[0]).to_string();
                        valences
                            .entry(base)
                            .and_modify(|n| *n += 1)
                            .or_insert(1usize);
                    }
                    if element == "Alkalinity" {
                        // Alkalinity's master species (HCO3-) belongs to the
                        // carbonate system: register the species→element
                        // mapping without inventing an "Alkalinity" element.
                        idx.species_element
                            .entry(tokens[1].to_string())
                            .or_insert_with(|| "C".to_string());
                        continue;
                    }
                    let species = tokens[1].to_string();
                    // A valence-specific element (S(6)) overrides the plain
                    // one (S) as the species' canonical element — the
                    // valence-tagged name is what totals are queried by.
                    match idx.species_element.get(&species) {
                        Some(existing) if existing.contains('(') => {}
                        _ => {
                            idx.species_element.insert(species.clone(), element.clone());
                        }
                    }
                    idx.masters
                        .entry(element.clone())
                        .or_insert(MasterSpecies { element, species });
                }
                "species" => {
                    // Indentation cannot be the signal here. minteq.v4
                    // writes its species equations at column 0; wateq4f
                    // indents EVERY line, equations included. Keying on
                    // column 0 parsed wateq4f's species enthalpies as an
                    // empty set — and an empty set is not an error, it is
                    // silence: every lookup then fell through to "it must
                    // be a master species, so it is zero", and every heat
                    // drawn from that database would have quietly gone to
                    // zero with no refusal anywhere.
                    //
                    // So split on content: a line with an `=` is a
                    // reaction and names the species it defines (the first
                    // product); anything else is an attribute of the one
                    // most recently named.
                    if line.contains('=') {
                        pending_species = line
                            .split('=')
                            .nth(1)
                            .and_then(|rhs| rhs.split_whitespace().next())
                            .map(|first| first.to_string())
                            .filter(|first| !first.is_empty());
                        // PHREEQC reinitializes a redefined species, including
                        // attributes omitted from its replacement. An overlay
                        // changing the reaction convention must not inherit a
                        // stale enthalpy from the earlier definition.
                        if let Some(name) = &pending_species {
                            idx.species_delta_h_kj.remove(name);
                            analytic_species.remove(name);
                            if let Some((lhs, rhs)) = line.split_once('=') {
                                let mut right = reaction_terms(rhs);
                                if !right.is_empty() {
                                    right.remove(0);
                                }
                                reactions.insert(name.clone(), (reaction_terms(lhs), right));
                            }
                        }
                    } else if let Some(name) = &pending_species {
                        let tokens: Vec<&str> = line.split_whitespace().collect();
                        let keyword = tokens
                            .first()
                            .map(|t| t.trim_start_matches('-').to_ascii_lowercase());
                        match keyword.as_deref() {
                            Some("delta_h") => {
                                if let Some(kj) = parse_delta_h(&tokens) {
                                    idx.species_delta_h_kj.entry(name.clone()).or_insert(kj);
                                }
                            }
                            // A database may state no enthalpy at all and
                            // give the temperature dependence of log K
                            // instead — the enthalpy is then the slope of
                            // it. Resolve competing references below.
                            Some(k) if k.starts_with("analytic") => {
                                if let Some(kj) = delta_h_from_analytic(&tokens) {
                                    analytic_species.entry(name.clone()).or_insert(kj);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                "phases" => {
                    // sit.dat writes the equation at column 0 like the name
                    // before it, so it is the `=` that tells them apart.
                    let equation = pending_phase.is_some() && line.contains('=');
                    if position == 0 && !line.starts_with([' ', '\t']) && !equation {
                        // Phase name line (column 0).
                        pending_phase = Some(first.to_string());
                        last_inserted = None;
                    } else if line.contains('=') {
                        if let Some(name) = pending_phase.take() {
                            if let Some(info) = parse_phase_equation(line, &idx, &name) {
                                idx.phases.insert(name.clone(), info);
                                last_inserted = Some(name);
                            }
                        }
                    } else if let Some(name) = &last_inserted {
                        // log_k line for the phase just inserted.
                        let tokens: Vec<&str> = line.split_whitespace().collect();
                        let keyword = tokens
                            .first()
                            .map(|t| t.trim_start_matches('-').to_ascii_lowercase());
                        match keyword.as_deref() {
                            Some("log_k") => {
                                if let Some(k) = tokens
                                    .get(1)
                                    .and_then(|t| t.parse::<f64>().ok())
                                    .filter(|k| k.is_finite())
                                {
                                    if let Some(p) = idx.phases.get_mut(name) {
                                        if p.log_k.is_none() {
                                            p.log_k = Some(k);
                                        }
                                    }
                                }
                            }
                            Some("delta_h") => {
                                if let Some(kj) = parse_delta_h(&tokens) {
                                    if let Some(p) = idx.phases.get_mut(name) {
                                        if p.delta_h_kj.is_none() {
                                            p.delta_h_kj = Some(kj);
                                        }
                                    }
                                }
                            }
                            // Phases state their temperature dependence the
                            // same way species do, and pitzer states it
                            // that way for CO2(g) — which is the gas half
                            // of every carbonate reaction. Without this a
                            // brine holding baking soda declined its whole
                            // heat and sat at exactly room temperature.
                            Some(k) if k.starts_with("analytic") => {
                                if let Some(kj) = delta_h_from_analytic(&tokens) {
                                    analytic_phases.entry(name.clone()).or_insert(kj);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        idx.citations = citations;
        // Aqueous and gas inventories use the stated calorimetric reference.
        // Fall back to the temperature slope only when that reference is absent.
        for (name, kj) in analytic_species {
            idx.species_delta_h_kj.entry(name).or_insert(kj);
        }
        for (base, (lhs, rhs)) in &reactions {
            if let ([(1., acid)], [(1., proton)]) = (lhs.as_slice(), rhs.as_slice()) {
                if proton == "H+" {
                    if let Some(element) = idx.species_element.get(acid) {
                        idx.conjugate_bases.insert(base.clone(), element.clone());
                    }
                }
            }
        }
        idx.species_basis_h_kj = basis_enthalpies(&reactions, &idx);
        idx.species_basis_declined = idx
            .species_delta_h_kj
            .keys()
            .filter(|name| {
                reactions.contains_key(*name) && !idx.species_basis_h_kj.contains_key(*name)
            })
            .cloned()
            .collect();
        for (name, kj) in analytic_phases {
            if let Some(phase) = idx.phases.get_mut(&name) {
                // Only a constant log K paired with delta_h is a competing
                // van 't Hoff model. The ammonium extensions supply a separate
                // calorimetric heat alongside a fitted solubility curve.
                // Pitzer mineral saturation uses the active curve (see
                // PHREEQC tidy.cpp, select_log_k_expression).
                let use_curve = idx.activity_model == ActivityModel::Pitzer
                    && !phase.is_gas
                    && phase.log_k.is_some();
                if use_curve || phase.delta_h_kj.is_none() {
                    phase.delta_h_kj = Some(kj);
                }
            }
        }
        // Two or more valence-tagged master lines means the element really
        // has a redox chemistry here; one alone is just a naming choice.
        idx.redox_elements = valences
            .into_iter()
            .filter(|(_, n)| *n >= 2)
            .map(|(el, _)| el)
            .collect();
        idx
    }

    /// OPT-6: Load a pre-parsed index from JSON (generated by generate-dbindex).
    /// This skips the ~50 ms of text parsing per database load.
    pub fn from_json(json: &str) -> Result<DbIndex, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// OPT-6: Serialize this index to JSON for caching.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn has_element(&self, canon: &str) -> bool {
        self.masters.contains_key(canon)
    }

    pub fn has_phase(&self, name: &str) -> bool {
        self.phases.contains_key(name)
    }
}

/// A `SOLUTION_SPECIES` reaction as parsed: left-hand terms and the
/// right-hand terms other than the species it defines.
type SpeciesReaction = (Vec<(f64, String)>, Vec<(f64, String)>);

mod parse;

pub(crate) use parse::{anchored_enthalpy, parse_delta_h, reaction_terms};
use parse::{basis_enthalpies, delta_h_from_analytic, parse_phase_equation};
pub use parse::{parse_formula, split_hydrate};

#[cfg(test)]
mod tests;
