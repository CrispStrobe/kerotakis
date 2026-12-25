//! The Pitzer route's stated range, per binary electrolyte.
//!
//! `pitzer.dat` is routed for concentrated brines because the
//! ion-interaction model is the one built for them, but its parameters
//! are FITTED, electrolyte by electrolyte, to a stated molality: HCl to
//! about 6 mol/kg (Pitzer & Mayorga 1973). Past that the virial series is
//! an extrapolation. A 37 % hydrochloric acid (16 mol/kg) came out at
//! pH -5.4 where the measured mean activity coefficient implies about
//! -2.8. A model evaluated outside its stated domain refuses instead of
//! answering (docs/model-domain-refusal-coverage-20261027.md), so this
//! module states which electrolyte is outside its range and the solver
//! withdraws the activity-derived outputs (pH, activities, saturation
//! indices). The inventory is not touched.
//!
//! # Composition rule
//!
//! From the solved DISSOLVED element totals (mol/kgw, PHREEQC `-totals`):
//!
//! 1. Every strong ion in the table's `ions` map gets its molality; S is
//!    counted as sulfate.
//! 2. The strong charge imbalance `sum(z_anion m) - sum(z_cation m)` is
//!    carried by H+ (positive) or OH- (negative), after subtracting the
//!    most the weak acid systems present could absorb (`weak_acid_capacity`
//!    equivalents per mol of C, B, Si). A buffered solution therefore never
//!    reads as an excess strong acid or base.
//!    A weak base (N, as ammonium) first takes up what acid it can.
//! 3. A binary electrolyte's stoichiometric molality is the most of it the
//!    ions could make: `min(m_cation / nu_cation, m_anion / nu_anion)`.
//!    In a mixture this is an upper bound per pair, so the rule is
//!    conservative in the direction of refusing.
//! 4. A caustic alkali past its row is followed further where its boiling
//!    points and heats of dilution were measured ([`alkali_ph`]): the pH is
//!    given with that basis, activities and saturation indices are not.
//! 5. Any other row with a stated `max_molality` exceeded refuses; the row with
//!    the largest ratio is named. Rows without a stated range are not
//!    checked and not claimed.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use kerotakis_core::phrase::{Phrase, Slot};
use serde::Deserialize;

/// The checked-in, cited table (see its `sources`).
pub const TABLE_JSON: &str = include_str!("../data/pitzer-electrolyte-ranges.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Electrolyte {
    pub electrolyte: String,
    pub cation: String,
    pub anion: String,
    pub nu_cation: f64,
    pub nu_anion: f64,
    pub max_molality: Option<f64>,
    pub source: String,
    /// Cited validity to saturation over a temperature range (see the
    /// table's `sources.saturation_scope`).
    #[serde(default)]
    pub saturation_scope: Option<SaturationScope>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaturationScope {
    /// The PHREEQC phase whose saturation index bounds the scope.
    pub phase: String,
    pub t_min_c: f64,
    pub t_max_c: f64,
    pub source: String,
}

/// Saturation index tolerance for "at or below saturation".
pub const SATURATION_SI_TOLERANCE: f64 = 0.01;

/// What the same solve says about the conditions a saturation scope needs.
#[derive(Debug, Clone, Copy)]
pub struct Conditions<'a> {
    pub temperature_c: f64,
    /// (phase, saturation index) from the same solve.
    pub saturation: &'a [(String, f64)],
}

impl Conditions<'_> {
    /// 25 C with no saturation information: only the 25 C molality applies.
    pub const STANDARD: Conditions<'static> = Conditions {
        temperature_c: 25.0,
        saturation: &[],
    };
}

impl Electrolyte {
    /// Is `m` inside this row's stated range under `conditions`?
    pub fn admits(&self, m: f64, conditions: Conditions<'_>) -> bool {
        let Some(max) = self.max_molality else {
            return true;
        };
        if m <= max {
            return true;
        }
        let Some(scope) = &self.saturation_scope else {
            return false;
        };
        let t = conditions.temperature_c;
        if !(scope.t_min_c..=scope.t_max_c).contains(&t) {
            return false;
        }
        conditions
            .saturation
            .iter()
            .find(|(phase, _)| *phase == scope.phase)
            .is_some_and(|(_, si)| si.is_finite() && *si <= SATURATION_SI_TOLERANCE)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Table {
    pub sources: BTreeMap<String, String>,
    pub ions: BTreeMap<String, f64>,
    pub weak_acid_capacity: BTreeMap<String, f64>,
    /// Elements that carry their charge only as far as an acid gives it to
    /// them: nitrogen is ammonium beside chloride and ammonia beside lye.
    pub weak_base: Vec<String>,
    /// Pairs of ions for which the dataset has no interaction coefficients.
    pub unfitted_pairs: Vec<UnfittedPair>,
    pub added_anions: Vec<AddedAnion>,
    pub electrolytes: Vec<Electrolyte>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnfittedPair {
    pub cation: String,
    pub anion: String,
}

/// An anion the brine dataset was given (`complexation::ADDED_ANIONS_PITZER`).
#[derive(Debug, Clone, Deserialize)]
pub struct AddedAnion {
    pub element: String,
    /// Holds ions of charge two and more in complexes or solids which only the
    /// dataset for dilute water defines.
    pub binds: bool,
    /// The cations it has interaction coefficients with. None: a brine may hold
    /// a little of it (`complexation::TRACE_ACIDS_PITZER`).
    pub cations: Vec<String>,
}

/// Above this molality of both partners a missing pair decides the answer:
/// ammonium carbonate came out at pH 14 with none.
const PAIR_MATTERS_M: f64 = 0.1;

/// The share of all that is dissolved up to which a metal without coefficients
/// is a trace: the dilute models are still fair where a tenth of a mole of it
/// is more than that.
const METAL_SHARE: f64 = 0.05;

/// Less than this of an ion is none.
const NONE_M: f64 = 1e-9;

/// The table's name for an element. Nitrate is an anion of its own beside
/// ammonium, though both are nitrogen, and sulfide one beside sulfate.
fn ion_key(element: &str) -> &str {
    match element {
        "N(5)" | "N(+5)" => "N(5)",
        "N(3)" | "N(+3)" => "N(3)",
        "S(-2)" => "S(-2)",
        "Fe(3)" | "Fe(+3)" => "Fe(3)",
        "Cr(3)" => "Cr(3)",
        "Mn(3)" => "Mn(3)",
        "Mn(6)" => "Mn(6)",
        "Mn(7)" => "Mn(7)",
        other => crate::ligand_routing::base(other),
    }
}

/// Whether the ion-interaction dataset lacks a pair this solution is made of.
/// Such a mixture stays on the datasets for dilute water, which know its
/// complexes; every other one keeps the model made for its strength.
pub fn lacks_a_pair(totals: &[(String, f64)], kgw: f64) -> bool {
    let molality = |ion: &str| {
        let moles: f64 = totals
            .iter()
            .filter(|(e, _)| ion_key(e) == ion)
            .map(|(_, n)| n)
            .sum();
        moles / kgw
    };
    // A metal without coefficients may be there as a trace only.
    let dissolved: f64 = totals
        .iter()
        .filter(|(e, _)| !matches!(e.as_str(), "H" | "O"))
        .map(|(_, moles)| moles / kgw)
        .sum();
    let trace = PAIR_MATTERS_M.min(METAL_SHARE * dissolved);
    if crate::brine_metals::elements().any(|metal| molality(metal) > trace) {
        return true;
    }
    // Strong by ammonia and not by ions: the dataset knows what ammonia does
    // to hydroxide and nothing of what it does to such a metal, which is half
    // of the balance. At this ionic strength the other datasets are at home.
    let table = table();
    let charges: f64 = table
        .ions
        .iter()
        .filter(|(ion, _)| !table.weak_base.contains(ion))
        .map(|(ion, charge)| charge * molality(ion))
        .sum();
    let bases: f64 = table.weak_base.iter().map(|base| molality(base)).sum();
    let uncharged = bases - bases.min((-charges).max(0.0));
    if uncharged > PAIR_MATTERS_M
        && uncharged > dissolved - uncharged
        && crate::brine_metals::elements().any(|metal| molality(metal) > NONE_M)
    {
        return true;
    }
    if crate::brine_metals::left_out()
        .iter()
        .any(|(metal, ligand)| molality(metal) > NONE_M && molality(ion_key(ligand)) > NONE_M)
    {
        return true;
    }
    let unfitted = table
        .unfitted_pairs
        .iter()
        .any(|p| molality(&p.cation).min(molality(&p.anion)) > PAIR_MATTERS_M);
    unfitted
        || table.added_anions.iter().any(|anion| {
            let held = molality(&anion.element);
            // Without any coefficient it is a trace or nothing, its acid too.
            if anion.cations.is_empty() && held > PAIR_MATTERS_M {
                return true;
            }
            held > NONE_M
                && table.ions.iter().any(|(cation, charge)| {
                    let beside = molality(cation);
                    let needed = if anion.binds && *charge > 1.0 {
                        // It was given their complexes (`brine_metals`), but
                        // has no coefficients: a little will do.
                        trace
                    } else {
                        PAIR_MATTERS_M
                    };
                    *charge > 0.0
                        && cation != "H"
                        && !anion.cations.contains(cation)
                        && beside.min(held) > needed
                })
        })
}

/// Whether some of what is dissolved has no interaction coefficients at all:
/// [`lacks_a_pair`] admits only a little of it.
pub fn holds_an_unmeasured_trace(totals: &[(String, f64)], kgw: f64) -> bool {
    let holds = |element: &str| {
        totals
            .iter()
            .any(|(e, n)| ion_key(e) == element && n / kgw > NONE_M)
    };
    crate::brine_metals::elements().any(holds)
        || table()
            .added_anions
            .iter()
            .filter(|anion| anion.cations.is_empty())
            .any(|anion| holds(&anion.element))
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(TABLE_JSON).expect("pitzer-electrolyte-ranges.json parses")
    })
}

/// One electrolyte past its stated range.
#[derive(Debug, Clone, PartialEq)]
pub struct Breach {
    pub electrolyte: String,
    pub molality: f64,
    pub max_molality: f64,
    pub source: String,
}

impl Breach {
    /// What a pH from [`alkali_ph`] rests on.
    pub fn measured_phrase(&self) -> Phrase {
        Phrase::new(
            "not-modeled.alkali-beyond-activity-model",
            "activities and saturation indices of this lye: the Pitzer parameters for {electrolyte} are fitted up to about {range} mol/kg water, and this solution holds {molality} mol/kg of it. Its pH is followed further by measured boiling points and heats of dilution, and is good to about 0.2",
            self.slots(),
        )
    }

    /// The typed refusal the solver records and the pH meter reports.
    pub fn phrase(&self) -> Phrase {
        Phrase::new(
            "not-modeled.activity-model-outside-range",
            "the activity model's stated range: the Pitzer parameters for {electrolyte} are fitted up to about {range} mol/kg water, and this solution holds {molality} mol/kg of it, so pH, activities and saturation indices are not reported (the inventory is unchanged)",
            self.slots(),
        )
    }

    fn slots(&self) -> Vec<(String, Slot)> {
        vec![
            (
                "electrolyte".to_string(),
                Slot::text(self.electrolyte.clone()),
            ),
            (
                "range".to_string(),
                Slot::number(format!("{}", self.max_molality)),
            ),
            (
                "molality".to_string(),
                Slot::number(format!("{:.1}", self.molality)),
            ),
        ]
    }
}

/// Stoichiometric molality of every table electrolyte, from dissolved
/// element totals keyed by base element (mol/kgw). Rule in the module docs.
pub fn electrolyte_molalities(totals: &BTreeMap<String, f64>) -> Vec<(&'static Electrolyte, f64)> {
    let table = table();
    let mut ions: BTreeMap<&str, f64> = BTreeMap::new();
    let mut imbalance = 0.0;
    for (ion, z) in &table.ions {
        if ion == "H" || ion == "OH" || table.weak_base.contains(ion) {
            continue;
        }
        let m = totals.get(ion.as_str()).copied().unwrap_or(0.0).max(0.0);
        ions.insert(ion.as_str(), m);
        imbalance -= z * m;
    }
    for base in &table.weak_base {
        let m = totals.get(base.as_str()).copied().unwrap_or(0.0).max(0.0);
        let charged = m.min(imbalance.max(0.0));
        ions.insert(base.as_str(), charged);
        imbalance -= charged;
    }
    let weak: f64 = table
        .weak_acid_capacity
        .iter()
        .map(|(el, eq)| eq * totals.get(el.as_str()).copied().unwrap_or(0.0).max(0.0))
        .sum();
    let strong = (imbalance.abs() - weak).max(0.0);
    ions.insert("H", if imbalance > 0.0 { strong } else { 0.0 });
    ions.insert("OH", if imbalance < 0.0 { strong } else { 0.0 });
    table
        .electrolytes
        .iter()
        .map(|row| {
            let c = ions.get(row.cation.as_str()).copied().unwrap_or(0.0) / row.nu_cation;
            let a = ions.get(row.anion.as_str()).copied().unwrap_or(0.0) / row.nu_anion;
            (row, c.min(a))
        })
        .collect()
}

/// The electrolyte furthest outside its stated range, if any is.
pub fn breach_of(totals: &BTreeMap<String, f64>, conditions: Conditions<'_>) -> Option<Breach> {
    electrolyte_molalities(totals)
        .into_iter()
        .filter_map(|(row, m)| {
            let max = row.max_molality?;
            (!row.admits(m, conditions)).then_some((row, m, m / max))
        })
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(row, m, _)| Breach {
            electrolyte: row.electrolyte.clone(),
            molality: m,
            max_molality: row.max_molality.expect("filtered"),
            source: row.source.clone(),
        })
}

/// The solved dissolved totals of `elements`, mol/kgw by base element. A
/// valence-tagged column is used only when its base element has no untagged
/// column of its own.
fn totals_of(elements: &[String], value: &dyn Fn(&str) -> Option<f64>) -> BTreeMap<String, f64> {
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    let untagged: Vec<&str> = elements
        .iter()
        .filter(|e| !e.contains('('))
        .map(String::as_str)
        .collect();
    for element in elements {
        let base = ion_key(element);
        if element.contains('(') && untagged.contains(&base) {
            continue;
        }
        if let Some(m) = value(element).filter(|m| m.is_finite()) {
            *totals.entry(base.to_string()).or_insert(0.0) += m;
        }
    }
    totals
}

/// β0, β1 and Cφ of a salt in `pitzer.dat` at 25 °C.
type Fit = [f64; 3];

const KCL: Fit = [0.04835, 0.2122, -0.00084];
/// Chloride beside hydroxide: θ, and ψ with either cation.
const CL_OH: (f64, f64) = (-0.05, -0.006);

/// The alkalis, their cation, their row and the row of its chloride.
const ALKALIS: &[(&str, &str, Fit, Fit)] = &[
    (
        "NaOH",
        "Na",
        [0.0864, 0.253, 0.0044],
        [0.0765, 0.2664, 0.00127],
    ),
    ("KOH", "K", [0.1298, 0.32, 0.0041], KCL),
];

/// Everything else dissolved may be this share of the alkali.
const ALKALI_ALONE: f64 = 0.05;

/// The pH, less that of neutral water, which the rows give an alkali of `m`
/// mol/kg: Pitzer's equations for one 1-1 electrolyte, on the scale of
/// MacInnes that PHREEQC reports in, where the coefficient of chloride is
/// that of potassium chloride of the same strength.
fn fitted_ph(m: f64, alkali: &Fit, chloride: &Fit) -> f64 {
    const A: f64 = 0.3915;
    let s = m.sqrt();
    let x = 2.0 * s;
    let g = 2.0 * (1.0 - (1.0 + x) * (-x).exp()) / (x * x);
    let slope = -2.0 * (1.0 - (1.0 + x + x * x / 2.0) * (-x).exp()) / (x * x);
    let long_range =
        |fit: &Fit| -A * (s / (1.0 + 1.2 * s) + 2.0 / 1.2 * (1.2 * s).ln_1p()) + m * fit[1] * slope;
    let pair = |fit: &Fit| fit[0] + fit[1] * g;
    let mean = |fit: &Fit| long_range(fit) + 2.0 * m * pair(fit) + 1.5 * m * m * fit[2];
    let osmotic = 1.0 - A * s / (1.0 + 1.2 * s)
        + m * (alkali[0] + alkali[1] * (-x).exp())
        + m * m * alkali[2];
    let a_trace_of_chloride = long_range(alkali)
        + 2.0 * m * (pair(chloride) + CL_OH.0)
        + m * m * (chloride[2] + CL_OH.1 + alkali[2] / 2.0);
    let scale = mean(&KCL) - a_trace_of_chloride;
    let water = 2.0 * m * osmotic * kerotakis_core::constants::WATER_MOLAR_MASS_KG_PER_MOL;
    (m.ln() + mean(alkali) + scale + water) / std::f64::consts::LN_10
}

/// The pH of an alkali stronger than its parameters were fitted for. The
/// solver's own `ph` is taken back along the parameters to where they end,
/// and from there on the measurements lead
/// ([`kerotakis_core::electrolyte::alkali_ph_rise`]). `None` for anything
/// else, for mixtures, and where the measurements end too.
pub fn alkali_ph(
    breach: &Breach,
    elements: &[String],
    value: &dyn Fn(&str) -> Option<f64>,
    ph: f64,
    temperature_k: f64,
) -> Option<f64> {
    let (_, cation, alkali, chloride) = ALKALIS.iter().find(|row| row.0 == breach.electrolyte)?;
    let others: f64 = totals_of(elements, value)
        .iter()
        .filter(|(element, _)| element.as_str() != *cation)
        .map(|(_, molality)| molality)
        .sum();
    if others > ALKALI_ALONE * breach.molality {
        return None;
    }
    let (end, now) = (breach.max_molality, breach.molality);
    let rise = kerotakis_core::electrolyte::alkali_ph_rise(
        &format!("{cation}+"),
        end,
        now,
        temperature_k,
    )?;
    let fitted = fitted_ph(now, alkali, chloride) - fitted_ph(end, alkali, chloride);
    Some(ph - fitted + rise)
}

/// Read the solved dissolved totals for `elements` through the solver's
/// selected-output reader and check them. A valence-tagged column is used
/// only when its base element has no untagged column of its own.
pub fn breach(
    elements: &[String],
    value: &dyn Fn(&str) -> Option<f64>,
    conditions: Conditions<'_>,
) -> Option<Breach> {
    breach_of(&totals_of(elements, value), conditions)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What PHREEQC reports for these with the same rows, at 25 °C.
    #[test]
    fn the_closed_form_is_the_engines() {
        for (name, m, ph) in [
            ("NaOH", 3.0092, 14.47),
            ("NaOH", 5.5167, 15.04),
            ("KOH", 3.0092, 14.71),
            ("KOH", 5.2157, 15.38),
        ] {
            let (_, _, alkali, chloride) = ALKALIS.iter().find(|row| row.0 == name).unwrap();
            let ours = 13.995 + fitted_ph(m, alkali, chloride);
            assert!((ours - ph).abs() < 0.01, "{name} {m}: {ours} against {ph}");
        }
    }

    fn totals(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
        pairs.iter().map(|(e, m)| (e.to_string(), *m)).collect()
    }

    #[test]
    fn every_row_cites_a_listed_source_and_known_ions() {
        let t = table();
        for row in &t.electrolytes {
            assert!(t.sources.contains_key(&row.source), "{}", row.electrolyte);
            if let Some(scope) = &row.saturation_scope {
                assert!(t.sources.contains_key(&scope.source), "{}", row.electrolyte);
                assert!(scope.t_min_c < scope.t_max_c, "{}", row.electrolyte);
            }
            assert!(t.ions.contains_key(&row.cation), "{}", row.electrolyte);
            assert!(t.ions.contains_key(&row.anion), "{}", row.electrolyte);
            assert_eq!(
                row.max_molality.is_none(),
                row.source == "none",
                "{}",
                row.electrolyte
            );
            let zc = t.ions[&row.cation];
            let za = t.ions[&row.anion];
            assert!(
                (zc * row.nu_cation + za * row.nu_anion).abs() < 1e-12,
                "{} is not neutral",
                row.electrolyte
            );
        }
    }

    #[test]
    fn concentrated_hydrochloric_acid_is_outside_the_hcl_range() {
        let b = breach_of(&totals(&[("Cl", 16.1)]), Conditions::STANDARD)
            .expect("16 m HCl is outside 6 m");
        assert_eq!(b.electrolyte, "HCl");
        assert!((b.molality - 16.1).abs() < 1e-9);
        assert_eq!(b.max_molality, 6.0);
    }

    #[test]
    fn ammonium_carries_the_chloride_and_lye_frees_it() {
        let at = |pairs: &[(&str, f64)]| breach_of(&totals(pairs), Conditions::STANDARD);
        assert_eq!(at(&[("N", 5.0), ("Cl", 5.0)]), None);
        assert_eq!(at(&[("N", 14.0)]), None, "ammonia water is no salt");
        let b = at(&[("N", 5.0), ("Cl", 12.0)]).expect("7 m acid is left over");
        assert_eq!(b.electrolyte, "HCl");
        let b = at(&[("N", 7.0), ("Cl", 7.0)]).expect("7 m is above the fit");
        assert_eq!(b.electrolyte, "NH4Cl");
    }

    /// A strong solution keeps the model made for its strength when something
    /// it knows is added, and leaves it only for a partner it does not know.
    #[test]
    fn only_a_missing_pair_moves_a_strong_solution() {
        let lacks = |pairs: &[(&str, f64)]| {
            let totals: Vec<(String, f64)> =
                pairs.iter().map(|(e, m)| (e.to_string(), *m)).collect();
            lacks_a_pair(&totals, 1.0)
        };
        for acid in ["Citrate", "Acetate", "P", "N(5)", "I", "Thiocyanate", "F"] {
            for m in [0.001, 0.3, 3.0] {
                assert!(
                    !lacks(&[("K", 10.0), ("C(4)", 5.0), (acid, m)]),
                    "{acid} {m}"
                );
            }
            let with_iron = lacks(&[("Fe(2)", 1.0), (acid, 1.0)]);
            assert!(with_iron, "{acid} beside iron has no coefficients");
        }
        assert!(!lacks(&[("K", 5.0), ("Ca", 1e-4), ("P", 1.0)]), "bone");
        assert!(
            lacks(&[("Ca", 1.0), ("Acetate", 2.0)]),
            "eggshell in vinegar"
        );
        assert!(!lacks(&[
            ("Na", 4.0),
            ("Cl", 4.0),
            ("Mg", 0.02),
            ("Citrate", 0.05)
        ]));
        assert!(!lacks(&[("K", 5.0), ("Fe(2)", 1e-4), ("N(5)", 1.0)]));
        assert!(!lacks(&[("N(-3)", 5.0), ("N(5)", 5.0)]), "ammonium nitrate");
        assert!(lacks(&[("N(-3)", 5.0), ("Citrate", 1.0)]));
        assert!(!lacks(&[("Oxalate", 0.05)]) && !lacks(&[("K", 5.0), ("Oxalate", 0.05)]));
        assert!(lacks(&[("Oxalate", 1.2)]), "the acid by itself");
    }

    #[test]
    fn nitrate_is_not_counted_as_ammonium() {
        let at = |pairs: &[(&str, f64)]| breach_of(&totals(pairs), Conditions::STANDARD);
        assert_eq!(at(&[("K", 3.0), ("N(5)", 3.0)]), None);
        let b = at(&[("N(5)", 14.0)]).expect("nitric acid of 14 m is past the fit");
        assert_eq!(b.electrolyte, "HNO3");
        assert_eq!(at(&[("N", 15.0), ("N(5)", 15.0)]), None);
    }

    #[test]
    fn a_metal_is_admitted_as_a_trace_without_its_highly_charged_complexes() {
        let lacks = |pairs: &[(&str, f64)]| {
            let totals: Vec<(String, f64)> =
                pairs.iter().map(|(e, m)| (e.to_string(), *m)).collect();
            lacks_a_pair(&totals, 1.0)
        };
        let brine = [("Na", 4.0), ("Cl", 4.0)];
        let with = |more: &[(&str, f64)]| lacks(&[&brine[..], more].concat());
        assert!(!with(&[("Cu(2)", 0.02)]) && !with(&[("Ag", 0.02)]));
        assert!(with(&[("Cu(2)", 0.2)]), "a fifth of a mole is no trace");
        assert!(
            lacks(&[("Na", 0.5), ("Cl", 0.5), ("Zn", 0.08)]),
            "nor is 8 %"
        );
        assert!(with(&[("Ag", 0.02), ("Thiosulfate", 0.05)]));
        assert!(!with(&[("Zn", 0.02), ("Acetate", 0.05)]));
        // Zinc in ammonia water; in brine with ammonia; beside ammonium.
        let zinc = [("Zn", 0.01), ("Na", 0.02), ("S(6)", 0.01)];
        assert!(lacks(&[&zinc[..], &[("N(-3)", 2.0)]].concat()));
        assert!(!with(&[("Zn", 0.02), ("N(-3)", 2.0)]));
        assert!(!lacks(&[("Zn", 0.01), ("N(-3)", 4.0), ("Cl", 4.02)]));
    }

    /// Every added anion with a coefficient in the dataset, and no other.
    #[test]
    fn the_listed_cations_are_those_with_coefficients() {
        // The measured ones, without the estimates of `charge_analogs`.
        let measured = crate::complexation::append_pitzer(b"END\n");
        let pairs = crate::charge_analogs::measured_pairs(&measured);
        for anion in &table().added_anions {
            let stem = match anion.element.as_str() {
                "N(5)" => "NO3-",
                "P" => "PO4",
                "I" => "I-",
                "F" => "F-",
                "Cr" => "CrO4-2",
                "N(3)" => "NO2-",
                name => name,
            };
            for cation in table().ions.keys().filter(|c| *c != "H" && *c != "OH") {
                if table().ions[cation] < 0.0 {
                    continue;
                }
                let ion = if cation == "N" { "NH4+" } else { cation };
                let has = pairs.iter().any(|(first, second)| {
                    first.trim_end_matches(|c: char| "+2".contains(c)) == ion.trim_end_matches('+')
                        && second.contains(stem)
                });
                let listed = anion.cations.contains(cation);
                assert_eq!(has, listed, "{cation} {}", anion.element);
            }
        }
    }

    #[test]
    fn one_molal_hcl_and_saturated_brine_are_inside() {
        assert_eq!(
            breach_of(&totals(&[("Cl", 1.0)]), Conditions::STANDARD),
            None
        );
        assert_eq!(
            breach_of(&totals(&[("Na", 6.15), ("Cl", 6.15)]), Conditions::STANDARD),
            None
        );
    }

    #[test]
    fn ten_molal_sodium_hydroxide_is_outside_its_range() {
        let b = breach_of(&totals(&[("Na", 10.0)]), Conditions::STANDARD).expect("10 m NaOH > 6 m");
        assert_eq!(b.electrolyte, "NaOH");
        assert_eq!(b.max_molality, 6.0);
        assert_eq!(
            breach_of(&totals(&[("Na", 5.0)]), Conditions::STANDARD),
            None
        );
    }

    /// LiOH, CaBr2 and Ba(OH)2 carry exactly the Pitzer-Mayorga 1973
    /// parameters in the shipped pitzer.dat, so they inherit its max m
    /// (4, 2, 0.1 mol/kg) and are checked like every other ranged row.
    #[test]
    fn rows_ranged_at_the_2026_11_09_check_refuse_past_their_fit() {
        let b = breach_of(&totals(&[("Li", 5.0)]), Conditions::STANDARD).expect("5 m LiOH > 4 m");
        assert_eq!((b.electrolyte.as_str(), b.max_molality), ("LiOH", 4.0));
        assert_eq!(
            breach_of(&totals(&[("Li", 3.5)]), Conditions::STANDARD),
            None
        );
        let b = breach_of(&totals(&[("Ca", 2.5), ("Br", 5.0)]), Conditions::STANDARD)
            .expect("2.5 m CaBr2 > 2 m");
        assert_eq!((b.electrolyte.as_str(), b.max_molality), ("CaBr2", 2.0));
        assert_eq!(
            breach_of(&totals(&[("Ca", 1.5), ("Br", 3.0)]), Conditions::STANDARD),
            None
        );
        let b = breach_of(&totals(&[("Ba", 0.2)]), Conditions::STANDARD)
            .expect("0.2 m Ba(OH)2 > 0.1 m");
        assert_eq!((b.electrolyte.as_str(), b.max_molality), ("Ba(OH)2", 0.1));
        assert_eq!(
            breach_of(&totals(&[("Ba", 0.05)]), Conditions::STANDARD),
            None
        );
    }

    #[test]
    fn hot_saturated_brine_is_inside_its_saturation_scope() {
        let hot = |t: f64, si: f64| (t, vec![("Halite".to_string(), si)]);
        let brine = totals(&[("Na", 7.0), ("Cl", 7.0)]);
        let (t, sat) = hot(100.0, 0.0);
        let at = Conditions {
            temperature_c: t,
            saturation: &sat,
        };
        assert_eq!(breach_of(&brine, at), None, "saturated at 100 C");
        let (t, sat) = hot(100.0, 0.2);
        let over = Conditions {
            temperature_c: t,
            saturation: &sat,
        };
        assert_eq!(breach_of(&brine, over).unwrap().electrolyte, "NaCl");
        let (t, sat) = hot(320.0, 0.0);
        let beyond = Conditions {
            temperature_c: t,
            saturation: &sat,
        };
        assert_eq!(breach_of(&brine, beyond).unwrap().electrolyte, "NaCl");
        // No saturation index from the solve: not claimed.
        assert!(breach_of(
            &brine,
            Conditions {
                temperature_c: 100.0,
                saturation: &[]
            }
        )
        .is_some());
        // KCl's scope stops at 250 C.
        let kcl = totals(&[("K", 7.0), ("Cl", 7.0)]);
        let sat = vec![("Sylvite".to_string(), 0.0)];
        assert!(breach_of(
            &kcl,
            Conditions {
                temperature_c: 100.0,
                saturation: &sat
            }
        )
        .is_none());
        assert!(breach_of(
            &kcl,
            Conditions {
                temperature_c: 260.0,
                saturation: &sat
            }
        )
        .is_some());
        // HCl has no saturation scope: hot does not help.
        let acid = totals(&[("Cl", 16.0)]);
        assert!(breach_of(
            &acid,
            Conditions {
                temperature_c: 100.0,
                saturation: &sat
            }
        )
        .is_some());
    }

    #[test]
    fn weak_acid_buffering_is_not_read_as_strong_base() {
        // 3 m Na2CO3: Na 6 m unbalanced by strong anions, but carbonate can
        // absorb 6 equivalents; no NaOH is claimed.
        assert_eq!(
            breach_of(&totals(&[("Na", 6.0), ("C", 3.0)]), Conditions::STANDARD),
            None
        );
    }

    #[test]
    fn the_refusal_names_the_electrolyte_and_both_molalities() {
        let b = breach_of(&totals(&[("Cl", 16.1)]), Conditions::STANDARD).unwrap();
        let en = b.phrase().render(kerotakis_core::Locale::EN);
        assert!(
            en.contains("HCl") && en.contains("16.1") && en.contains("6"),
            "{en}"
        );
        for lang in ["de", "fr"] {
            let other = b.phrase().render(kerotakis_core::Locale::parse(lang));
            assert_ne!(other, en, "{lang} must be translated");
            assert!(
                other.contains("HCl") && other.contains("16,1"),
                "{lang}: {other}"
            );
        }
    }
}
