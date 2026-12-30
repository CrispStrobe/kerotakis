//! Curated non-volatile, volatile, and oxidising-acid tables and salt-splitting helpers.

use super::*;

/// Editorial onset of the "hot concentrated sulfuric acid" oxidations: the
/// boiling point of water at one atmosphere, i.e. acid heated well past
/// anything a water bath gives. No reviewed onset temperature exists for
/// these heterogeneous oxidations (they are rate-limited, not
/// thermodynamically switched), so this is one named constant for the
/// mechanism, said in the typed note every time it fires. Not a measured
/// threshold and not a rate law.
pub const HOT_ONSET_K: f64 = 373.15;

pub(super) const TRACE: f64 = 1e-12;

/// Dilute nitric acid weaker than this leaves copper alone within a lesson,
/// mol of acid per kg of water. Nitrate in nearly neutral water stands above
/// copper in potential all the same, so this is about rate: the attack feeds
/// on nitrous acid, which weak acid does not build up. Estimate, below the
/// roughly 1 M acid that visibly dissolves copper.
pub const DILUTE_NITRIC_ONSET_MOLAL: f64 = 0.3;
pub(super) const ACID: &str = "H2SO4";

/// A non-volatile strong acid that displaces volatile acids from their
/// salts: (key, anion, normal boiling point K, source).
pub const NONVOLATILE_ACIDS: &[(&str, &str, f64, &str)] = &[(
    "H2SO4",
    "SO4-2",
    610.15,
    "CRC Handbook of Chemistry and Physics, Physical Constants of Inorganic Compounds: H2SO4 bp 337 °C",
)];

/// A volatile acid whose salts a non-volatile acid decomposes.
#[derive(Debug, Clone, Copy)]
pub struct VolatileAcid {
    pub acid: &'static str,
    pub anion: &'static str,
    /// Normal boiling point, K, used when the registry carries none.
    pub boiling_k: f64,
    /// The halogen hot concentrated sulfuric acid partly oxidises this acid
    /// to, if any (HBr → Br2, HI → I2). `Some` with `refused` set means the
    /// oxidation dominates and the displacement is not booked at all.
    pub oxidised_to: Option<&'static str>,
    pub refused: bool,
    pub source: &'static str,
}

pub(super) const CRC_BP: &str = "CRC Handbook of Chemistry and Physics, Physical Constants of Inorganic/Organic Compounds (normal boiling points)";

pub const VOLATILE_ACIDS: &[VolatileAcid] = &[
    VolatileAcid {
        acid: "HCl",
        anion: "Cl-",
        boiling_k: 188.1,
        oxidised_to: None,
        refused: false,
        source: CRC_BP,
    },
    VolatileAcid {
        acid: "HBr",
        anion: "Br-",
        boiling_k: 206.4,
        oxidised_to: Some("Br2"),
        refused: false,
        source: CRC_BP,
    },
    VolatileAcid {
        acid: "HI",
        anion: "I-",
        boiling_k: 237.6,
        oxidised_to: Some("I2"),
        refused: true,
        source: CRC_BP,
    },
    VolatileAcid {
        acid: "HNO3",
        anion: "NO3-",
        boiling_k: 356.15,
        oxidised_to: None,
        refused: false,
        source: CRC_BP,
    },
    VolatileAcid {
        acid: "CH3COOH",
        anion: "CH3COO-",
        boiling_k: 391.1,
        oxidised_to: None,
        refused: false,
        source: CRC_BP,
    },
];

/// Medium in which an oxidising acid row is admitted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Medium {
    /// Water below the admission boundary; `hot_onset_k` if it must also
    /// be hot.
    Concentrated { hot_onset_k: Option<f64> },
    /// Water-majority solution, admitted by the standard potentials.
    Aqueous,
}

/// An acid as an oxidant: its reduction half `anion + protons H⁺ +
/// electrons e⁻ → reduced + water H₂O`.
#[derive(Debug, Clone, Copy)]
pub struct OxidisingAcid {
    pub acid: &'static str,
    pub anion: &'static str,
    pub reduced: &'static str,
    pub electrons: f64,
    pub protons: f64,
    pub water: f64,
    /// Standard reduction potential, V (CRC Electrochemical Series).
    pub e0_v: f64,
    pub medium: Medium,
    /// Keys of the [`ACID_REDUCTANTS`] rows this acid is reviewed to oxidise.
    pub reductants: &'static [&'static str],
    pub source: &'static str,
}

/// Weakest solution of an oxidising acid that attacks a metal within a
/// lesson, mol/L of the acid.
///
/// The potentials alone would let 0.01 mol/L nitric acid dissolve copper, and
/// then the copper plated out of a copper nitrate solution was eaten again by
/// the acid the same electrolysis makes at the anode. Copper's attack by
/// nitric acid is autocatalytic through nitrous acid and is not seen at such
/// dilution; bench "dilute" nitric acid is 1 mol/L and more. This is an
/// editorial floor on a rate this bench does not model, not a constant of
/// the reaction.
pub const AQUEOUS_ATTACK_MOLAR: f64 = 0.1;

pub(super) const TEXTBOOK: &str = "Greenwood & Earnshaw, Chemistry of the Elements, 2nd ed., §15.2.5 (sulfuric acid) and §11.3.7 (nitric acid); Holleman-Wiberg, Inorganic Chemistry, 101st ed.";

pub const OXIDISING_ACIDS: &[OxidisingAcid] = &[
    OxidisingAcid {
        acid: "H2SO4",
        anion: "SO4-2",
        reduced: "SO2",
        electrons: 2.0,
        protons: 4.0,
        water: 2.0,
        e0_v: 0.172,
        medium: Medium::Concentrated {
            hot_onset_k: Some(HOT_ONSET_K),
        },
        reductants: &["Cu", "C", "activated_charcoal", "S"],
        source: TEXTBOOK,
    },
    OxidisingAcid {
        acid: "HNO3",
        anion: "NO3-",
        reduced: "NO",
        electrons: 3.0,
        protons: 4.0,
        water: 2.0,
        e0_v: 0.957,
        medium: Medium::Aqueous,
        reductants: &["Cu"],
        source: TEXTBOOK,
    },
    OxidisingAcid {
        acid: "HNO3",
        anion: "NO3-",
        reduced: "NO2",
        electrons: 1.0,
        protons: 2.0,
        water: 1.0,
        e0_v: 0.803,
        medium: Medium::Concentrated { hot_onset_k: None },
        reductants: &["Cu"],
        source: TEXTBOOK,
    },
];

/// What a reductant becomes.
#[derive(Debug, Clone, Copy)]
pub enum Oxidised {
    /// A metal cation, written as the salt of the acid's anion.
    Cation { ion: &'static str, charge: f64 },
    /// A molecule (CO2, SO2).
    Molecule { key: &'static str, phase: Phase },
}

/// A reductant half run forwards: `key (+ water H₂O) → oxidised + protons
/// H⁺ + electrons e⁻`.
#[derive(Debug, Clone, Copy)]
pub struct AcidReductant {
    pub key: &'static str,
    pub oxidised: Oxidised,
    pub electrons: f64,
    pub protons_released: f64,
    pub water_consumed: f64,
    /// Standard reduction potential of a non-metal couple, V, where one is
    /// reviewed (CRC: H2SO3/S 0.449). A metal's is read from the activity
    /// series the displacement route already carries
    /// ([`crate::displacement::SERIES`]), not repeated here. Graphite and
    /// diamond are not rows: their resistance to the acid is why, not an
    /// omission.
    pub e0_v: Option<f64>,
}

pub const ACID_REDUCTANTS: &[AcidReductant] = &[
    AcidReductant {
        key: "Cu",
        oxidised: Oxidised::Cation {
            ion: "Cu+2",
            charge: 2.0,
        },
        electrons: 2.0,
        protons_released: 0.0,
        water_consumed: 0.0,
        // Read from the metal activity series (`displacement::SERIES`).
        e0_v: None,
    },
    AcidReductant {
        key: "C",
        oxidised: Oxidised::Molecule {
            key: "CO2",
            phase: Phase::Gas,
        },
        electrons: 4.0,
        protons_released: 4.0,
        water_consumed: 2.0,
        e0_v: None,
    },
    AcidReductant {
        key: "activated_charcoal",
        oxidised: Oxidised::Molecule {
            key: "CO2",
            phase: Phase::Gas,
        },
        electrons: 4.0,
        protons_released: 4.0,
        water_consumed: 2.0,
        e0_v: None,
    },
    AcidReductant {
        key: "S",
        oxidised: Oxidised::Molecule {
            key: "SO2",
            phase: Phase::Gas,
        },
        electrons: 4.0,
        protons_released: 4.0,
        water_consumed: 2.0,
        e0_v: Some(0.449),
    },
];

// ── inventory helpers ────────────────────────────────────────────────

pub(super) fn phase_moles(vessel: &Vessel, key: &str, phases: &[Phase]) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && phases.contains(&p.phase))
        .map(|p| p.moles.0)
        .sum()
}

pub(super) fn in_registry(key: &str) -> bool {
    crate::species::lookup_key(key).is_some()
}

pub(super) fn formula_of(key: &str) -> Option<Formula> {
    let text = if key == "water" {
        "H2O"
    } else {
        crate::species::lookup_key(key)
            .map(|d| d.formula)
            .unwrap_or(key)
    };
    crate::stoich::parse_formula(text).ok()
}

/// Display spelling: the key when it spells its own formula (NaBr, CuSO4),
/// otherwise the registry formula (CH3COONa for NaOAc, C for charcoal).
pub(super) fn display(key: &str) -> String {
    let own = crate::stoich::parse_formula(key).ok();
    let reg = formula_of(key);
    match (own, reg) {
        (Some(a), Some(b)) if a.counts == b.counts && a.charge == b.charge => {
            crate::halogen_redox::pretty(key)
        }
        (_, Some(_)) => crate::halogen_redox::pretty(
            crate::species::lookup_key(key)
                .map(|d| d.formula)
                .unwrap_or(key),
        ),
        _ => crate::halogen_redox::pretty(key),
    }
}

pub(super) fn term(coef: f64, text: &str) -> String {
    if (coef - 1.0).abs() < 1e-9 {
        text.to_string()
    } else {
        format!("{} {text}", coef.round() as i64)
    }
}

/// The neutral registry species with exactly these counts, if any.
pub(super) fn registry_with_counts(counts: &BTreeMap<String, f64>) -> Option<&'static str> {
    crate::species::registry().iter().find_map(|s| {
        let f = crate::stoich::parse_formula(s.formula).ok()?;
        (f.charge == 0.0
            && f.counts.len() == counts.len()
            && f.counts
                .iter()
                .all(|(e, n)| (counts.get(e).copied().unwrap_or(0.0) - n).abs() < 1e-9))
        .then_some(s.key)
    })
}

/// The registry's monatomic metal cation of `element` (Na → Na+), with its
/// charge. Hydrogen is not a metal: an acid is not its own salt.
pub(super) fn cation_of(element: &str) -> Option<f64> {
    if element == "H" {
        return None;
    }
    crate::species::registry().iter().find_map(|s| {
        let f = crate::stoich::parse_formula(s.formula).ok()?;
        (f.charge > 0.0 && f.counts.len() == 1 && f.counts.get(element) == Some(&1.0))
            .then_some(f.charge)
    })
}

/// A salt `M_a X_b` of one metal and one anion: (metal, a, charge, b).
pub(super) fn split_salt(salt: &Formula, anion: &Formula) -> Option<(String, f64, f64, f64)> {
    if salt.charge != 0.0 || anion.charge >= 0.0 {
        return None;
    }
    for b in 1..=3 {
        let b = f64::from(b);
        let mut rest = salt.counts.clone();
        let mut ok = true;
        for (e, n) in &anion.counts {
            match rest.get_mut(e) {
                Some(have) if *have >= b * n - 1e-9 => *have -= b * n,
                _ => ok = false,
            }
        }
        if !ok {
            continue;
        }
        rest.retain(|_, n| n.abs() > 1e-9);
        if rest.len() != 1 {
            continue;
        }
        let (metal, a) = rest.into_iter().next()?;
        let z = cation_of(&metal)?;
        if (a * z + b * anion.charge).abs() < 1e-9 {
            return Some((metal, a, z, b));
        }
    }
    None
}
