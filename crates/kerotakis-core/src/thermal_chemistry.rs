//! Generic thermal phase, rate and solid-state transformations for C2000.
//!
//! This module is deliberately small in its vocabulary and broad in its
//! applicability: every rule here reads the vessel's own temperature, phases,
//! acid/base state and materials. No rule names an experiment or a script.
//! Most numerical control points are explicit *editorial teaching* choices
//! (stated as such in each rule) because the bench is a bounded qualitative
//! model rather than a process simulator. Where a literature transition or
//! standard formation enthalpy is already carried by the registry it is used;
//! where no measured value is claimed the rule says so here.

use serde::{Deserialize, Serialize};

use crate::ops::Event;
use crate::phrase::Phrase;
use crate::species::{Colour, Phase, SpeciesData};
use crate::units::{Kelvin, Moles};
use crate::vessel::Vessel;
use crate::SpeciesId;

const TRACE: f64 = 1e-12;

/// Editorial strongly-over-burned anhydrite threshold (1000 C / 1273.15 K).
/// Well above ordinary gypsum calcination (~453 K dehydration) and above the
/// 950 C dry heating that still leaves a normal anhydrite in the classroom
/// sequence, while the 1500 C over-burn leaves dead-burned, non-setting
/// anhydrite. A bounded thermal-history boundary, not a measured dead-burn
/// onset.
pub const DEAD_BURN_ANHYDRITE_K: f64 = 1273.15;

/// Bounded classroom CO2-evolution clock for staged carbonate/acid gas:
/// reference time constant at 298.15 K and a Q10 temperature scale (doubling
/// every 12 K). Editorial teaching values, not measured reaction kinetics.
pub const CARBONATE_GAS_TAU_S: f64 = 40.0;
pub const CARBONATE_GAS_Q10_K: f64 = 12.0;

/// Sourced-melting-point solids whose latent heat of fusion is not priced in
/// this bounded model but whose visible molten phase state is represented.
/// The only entry is sodium hydrogen sulfate (registry melting point 455 K,
/// NBS Circular 500), so the molten salt can be shown as a melt without
/// inventing a fusion enthalpy; all other unpaid melts keep their refusal.
pub const EDITORIAL_UNPRICED_MELT_KEYS: &[&str] = &["NaHSO4"];

/// Per-vessel thermal/mechanical history that cannot be recomputed from the
/// current species inventory alone. Default is omitted from serialisation so
/// existing snapshots keep their exact shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ThermalState {
    /// Cumulative seconds a gypsum plaster paste has stood since mixing.
    #[serde(default)]
    pub gypsum_paste_seconds: f64,
    /// Set once the gypsum paste has been mixed with a little water.
    #[serde(default)]
    pub gypsum_paste_mixed: bool,
    /// Cumulative seconds a slaked-lime paste has stood in air.
    #[serde(default)]
    pub lime_paste_seconds: f64,
    /// Fraction of proteinaceous unresolved material charred by heat.
    #[serde(default)]
    pub protein_charred_fraction: f64,
    /// Fraction of protein decomposed by strong alkali to ammonia.
    #[serde(default)]
    pub protein_alkali_decomposed_fraction: f64,
    /// Starch-iodine blue was heat-bleached and cooling can front it back.
    #[serde(default)]
    pub starch_iodine_heat_bleached: bool,
    /// H2O2 equivalents released from a detergent's peroxide-bleach role.
    #[serde(default)]
    pub peroxide_bleach_used_mol: f64,
    /// Marks that hot copper(II) oxide was reduced to metallic copper.
    #[serde(default)]
    pub copper_reduced_from_oxide: bool,
    /// Sucrose passed through the brown caramel melt stage.
    #[serde(default)]
    pub sucrose_caramelized: bool,
    /// Sucrose/caramel charred to black porous carbon.
    #[serde(default)]
    pub sucrose_charred: bool,
    /// A baking-powder/flour or starch residue was pyrolysed to char.
    #[serde(default)]
    pub dry_residue_charred: bool,
    /// NaHSO4 + Cu fusion produced the gray/bluish-green sulfate melt.
    #[serde(default)]
    pub bisulfate_fusion: bool,
    /// Plain crystalline sugar was held to a match and did not light.
    #[serde(default)]
    pub sugar_ignition_barrier: bool,
    /// Hot acidic permanganate/chloride mixture has passed through the
    /// reddish-brown manganese chloro intermediate stage on heating.
    #[serde(default)]
    pub manganese_chloride_heated: bool,
    /// The bounded room-temperature partial permanganate/chloride reaction
    /// has already taken its single cold share; further reaction waits for
    /// an explicit heating step. Editorial rate partition, not a rate law.
    #[serde(default)]
    pub manganese_chloride_cold_partial_done: bool,
    /// Transient local dark-copper-cloud state was cleared by stirring a
    /// luminol/copper-oxide mixture.
    #[serde(default)]
    pub luminol_copper_stirred: bool,
    /// Strong acid was poured into a luminol/peroxide liquor; the glow is
    /// quenched until enough alkaline carbonate is added back to clear it.
    #[serde(default)]
    pub luminol_acid_quenched: bool,
    /// Latest bounded classroom dissolution-rate observation (relative ease
    /// and temperature/mixing state, not a measured kinetic rate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dissolution: Option<DissolutionRecord>,
    /// Solids above a sourced melting point whose latent heat is not priced
    /// but whose visible molten phase state is tracked (editorial table).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unpriced_melts: Vec<String>,
    /// A hot solid was quenched by liquid in this vessel; the bounded
    /// thermal-contact hiss observable.
    #[serde(default)]
    pub hot_contact_hiss: bool,
    /// Hydrogen peroxide slowly deepened a trace ferric-hexacyanoferrate
    /// green colour in acidic solution (bounded visual teaching state).
    #[serde(default)]
    pub hexacyanoferrate_deepened: bool,
}

/// One classroom dissolution-rate observation. `ease` is a bounded editorial
/// relative ease for a school solute, `temperature_k` the water temperature at
/// addition, and `mixed` whether the vessel was subsequently stirred/shaken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DissolutionRecord {
    pub species: String,
    pub moles: f64,
    pub temperature_k: f64,
    pub mixed: bool,
    pub ease: f64,
}

impl ThermalState {
    pub fn is_default(&self) -> bool {
        *self == ThermalState::default()
    }
}

/// Bones of the phase model: bassanite is the plaster hemihydrate, and
/// caramel is the brown melt/decomposition intermediate of sucrose. These
/// are not in the curated registry; their constants are explicitly editorial
/// teaching values, not measured material data.
pub static EXTRA_SPECIES: &[SpeciesData] = &[
    SpeciesData {
        key: "bassanite",
        name: "calcium sulfate hemihydrate (bassanite)",
        formula: "CaSO4·0.5H2O",
        inchikey: "",
        // CaSO4 + 0.5 H2O from CIAAW 2021 standard atomic weights.
        molar_mass: 145.148,
        // Editorial Kopp-style solid estimate; no measurement claimed.
        heat_capacity: 120.0,
        heat_capacity_polys: &[],
        density: 2.69,
        standard_phase: Phase::Solid,
        appearance: Some("white"),
        flame_colour: None,
        colour: Some(Colour {
            r: 246,
            g: 246,
            b: 244,
            strength: 0.0,
        }),
        spectrum: None,
        dissolution_enthalpy_kj: None,
        dissolves_without_speciation: false,
        aqueous_solubility_g_per_100_ml: None,
        aqueous_solubility_g_per_100_ml_at_100c: None,
        forms_only_above_k: None,
        magnetic: false,
        transitions: None,
        electrical_resistivity: None,
        provenance: "Kerotakis editorial teaching phase for plaster setting/dehydration: CaSO4·0.5H2O (bassanite); molar mass computed from IUPAC/CIAAW 2021 atomic weights, density 2.69 g/mL and Kopp-style Cp 120 J/(mol.K) are bounded editorial values because no primary page was opened for this modelled state. It exists so gypsum's reviewed dehydration can stop at the hemihydrate before soluble anhydrite; no solubility, enthalpy or electrochemical claim is made",
    },
    SpeciesData {
        key: "caramel",
        name: "caramelised sucrose melt",
        formula: "C12H22O11",
        inchikey: "",
        molar_mass: 342.297,
        heat_capacity: 400.0,
        heat_capacity_polys: &[],
        density: 1.40,
        standard_phase: Phase::Liquid,
        appearance: Some("brown"),
        flame_colour: None,
        colour: Some(Colour {
            r: 110,
            g: 61,
            b: 24,
            strength: 0.0,
        }),
        spectrum: None,
        dissolution_enthalpy_kj: None,
        dissolves_without_speciation: false,
        aqueous_solubility_g_per_100_ml: None,
        aqueous_solubility_g_per_100_ml_at_100c: None,
        forms_only_above_k: None,
        magnetic: false,
        transitions: None,
        electrical_resistivity: None,
        provenance: "Kerotakis editorial teaching intermediate for sucrose caramelisation: a brown nominal C12H22O11 liquid with no measured individual-species properties. The formula is conserved as the parent sugar formula so atom balance and the black-char route are exact; density, heat capacity and colour are explicitly bounded teaching values, and no molecular identity or melting point is claimed",
    },
    SpeciesData {
        key: "anthocyanin_sulfonate",
        name: "colourless anthocyanin bisulfite adduct",
        formula: "C21H20O14S",
        inchikey: "",
        // C21H20O11 + SO2 + H2O (C21H20O14S).
        molar_mass: 528.443,
        heat_capacity: 0.0,
        heat_capacity_polys: &[],
        density: 1.35,
        standard_phase: Phase::Aqueous,
        appearance: Some("colourless"),
        flame_colour: None,
        colour: None,
        spectrum: None,
        dissolution_enthalpy_kj: None,
        dissolves_without_speciation: true,
        aqueous_solubility_g_per_100_ml: None,
        aqueous_solubility_g_per_100_ml_at_100c: None,
        forms_only_above_k: None,
        magnetic: false,
        transitions: None,
        electrical_resistivity: None,
        provenance: "Kerotakis bounded teaching product of reversible sulfur(IV) bleaching of anthocyanin: the colourless bisulfite/sulfonate adduct is booked as C21H20O14S from the registry anthocyanin formula plus SO2 and H2O. A real anthocyanin-bisulfite equilibrium is pH- and structure-dependent; this single colourless product and its formula are editorial bookkeeping, not a measured adduct identity or formation constant",
    },
    SpeciesData {
        key: "overburned_anhydrite",
        name: "over-burned anhydrous calcium sulfate (dead-burned anhydrite)",
        formula: "CaSO4",
        inchikey: "",
        // Same CaSO4 formula and physical properties as the registry's
        // anhydrite row; this key carries only the thermal-history phase
        // state that lost its setting power after strong over-burning.
        molar_mass: 136.134,
        heat_capacity: 99.66,
        heat_capacity_polys: &[],
        density: 2.96,
        standard_phase: Phase::Solid,
        appearance: Some("white"),
        flame_colour: None,
        colour: Some(Colour {
            r: 245,
            g: 245,
            b: 243,
            strength: 0.0,
        }),
        spectrum: None,
        dissolution_enthalpy_kj: None,
        dissolves_without_speciation: false,
        aqueous_solubility_g_per_100_ml: None,
        aqueous_solubility_g_per_100_ml_at_100c: None,
        forms_only_above_k: None,
        magnetic: false,
        transitions: None,
        electrical_resistivity: None,
        provenance: "Kerotakis editorial thermal-history phase state for over-burned plaster: the same CaSO4 formula and bounded physical values as the registry's anhydrite row, distinguished only by a strongly over-heated dead-burn history that leaves the solid non-reactive/non-setting with water. No solubility, enthalpy, setting rate or new material identity is claimed",
    },
    SpeciesData {
        key: "PVC",
        name: "poly(vinyl chloride) repeat unit",
        formula: "C2H3Cl",
        inchikey: "",
        // C2H3Cl from IUPAC/CIAAW 2021 standard atomic weights.
        molar_mass: 62.498,
        // Bounded editorial solid heat capacity for the repeat-unit model.
        heat_capacity: 60.0,
        heat_capacity_polys: &[],
        density: 1.38,
        standard_phase: Phase::Solid,
        appearance: Some("white"),
        flame_colour: None,
        colour: Some(Colour {
            r: 245,
            g: 245,
            b: 242,
            strength: 0.0,
        }),
        spectrum: None,
        dissolution_enthalpy_kj: None,
        dissolves_without_speciation: false,
        aqueous_solubility_g_per_100_ml: None,
        aqueous_solubility_g_per_100_ml_at_100c: None,
        forms_only_above_k: None,
        magnetic: false,
        transitions: None,
        electrical_resistivity: None,
        provenance: "Kerotakis editorial polymer surrogate for unplasticised poly(vinyl chloride), booked as one C2H3Cl repeat unit the same way PVA/PE/PS polymers are booked. Molar mass from IUPAC/CIAAW 2021 atomic weights; density 1.38 g/mL and Kopp-scale Cp 60 J/(mol.K) are bounded teaching values, not a grade specification or measured thermal analysis. Thermal dehydrochlorination uses a bounded classroom onset and atom-balanced char/HCl/H2 bookkeeping, not a measured rate law or product distribution",
    },
];

pub(crate) fn species_data(key: &str) -> Option<&'static SpeciesData> {
    EXTRA_SPECIES.iter().find(|species| species.key == key)
}

/// Bounded editorial relative dissolution ease for a few school solutes.
/// These dimensionless orderings only name which solid dissolves more easily
/// on the classroom bench; they are not measured dissolution rates or rate
/// constants. Unknown solutes are not given a fabricated ease.
pub fn editorial_dissolution_ease(key: &str) -> Option<f64> {
    match key {
        "NH4Cl" => Some(1.0),
        "Na2CO3" => Some(0.85),
        "sucrose" => Some(0.55),
        "CuSO4" => Some(0.30),
        _ => None,
    }
}

/// Record a dissolved-solid observation from the solvent state. Called by
/// the apparatus geometry hook after the solver, using the pre-step water
/// temperature so sensible/reaction heating does not rewrite the comparison.
pub fn record_dissolution(vessel: &mut Vessel, species: &str, moles: f64, temperature_k: f64) {
    let Some(ease) = editorial_dissolution_ease(species) else {
        return;
    };
    if !(moles.is_finite() && moles > crate::OBSERVABLE_MOLES) {
        return;
    }
    vessel.thermal_state.dissolution = Some(DissolutionRecord {
        species: species.to_string(),
        moles,
        temperature_k: if temperature_k.is_finite() {
            temperature_k
        } else {
            vessel.temperature.0
        },
        mixed: false,
        ease,
    });
}

/// Mark the vessel's latest dissolution as mechanically mixed by stirring.
pub fn mark_dissolution_mixed(vessel: &mut Vessel) {
    if let Some(record) = vessel.thermal_state.dissolution.as_mut() {
        record.mixed = true;
    }
}

/// State-driven dissolution-rate wording for `look`. Uses an editorial Q10
/// factor of 2 per 20 K and a 2x mixing factor; no measured rate constant is
/// claimed.
pub fn dissolution_clauses(vessel: &Vessel) -> Vec<Phrase> {
    let Some(record) = vessel.thermal_state.dissolution.as_ref() else {
        return Vec::new();
    };
    let name = crate::species::lookup(&SpeciesId::new(&record.species))
        .map(|d| d.name)
        .unwrap_or(record.species.as_str());
    let temperature_factor = 2.0_f64.powf((record.temperature_k - 298.15) / 20.0);
    let mixing_factor = if record.mixed { 2.0 } else { 1.0 };
    let score = record.ease * temperature_factor * mixing_factor;
    let speed = if score >= 1.5 {
        "quickly"
    } else if score >= 0.75 {
        "readily"
    } else if score >= 0.40 {
        "slowly"
    } else {
        "very slowly"
    };
    let ease = if record.ease >= 0.80 {
        "easily"
    } else if record.ease >= 0.50 {
        "steadily"
    } else {
        "only with difficulty"
    };
    let (key_static, template_static): (&'static str, &'static str) = if record.mixed {
        (
            "look.dissolution-mixed-rate",
            "stirring or shaking makes {name} dissolve noticeably faster than in an undisturbed tube; it dissolves {speed} and {ease} in the water",
        )
    } else if record.temperature_k >= 313.15 {
        (
            "look.dissolution-warm-rate",
            "in the warm water {name} dissolves {speed}, noticeably faster than it would in cold water",
        )
    } else if record.temperature_k <= 288.15 {
        (
            "look.dissolution-cold-rate",
            "in the cold water {name} dissolves {speed}, so it would dissolve noticeably faster in hot water",
        )
    } else {
        (
            "look.dissolution-room-rate",
            "without shaking {name} dissolves {speed}, leaving a local concentrated layer near the solid",
        )
    };
    vec![Phrase::new(
        key_static,
        template_static,
        vec![
            (
                "name".to_string(),
                crate::phrase::Slot::text(name.to_string()),
            ),
            (
                "speed".to_string(),
                crate::phrase::Slot::text(speed.to_string()),
            ),
            (
                "ease".to_string(),
                crate::phrase::Slot::text(ease.to_string()),
            ),
        ],
    )]
}

/// Whether an editorial unpriced melt state currently shows as a yellow-brown
/// fused salt mixture (a melt of a bisulfate with iron present).
pub fn bisulfate_melt_yellow_brown(vessel: &Vessel) -> bool {
    if !vessel
        .thermal_state
        .unpriced_melts
        .iter()
        .any(|key| key == "NaHSO4")
    {
        return false;
    }
    let iron = vessel.contents.iter().any(|p| {
        p.moles.0 > TRACE
            && (p.species.0.starts_with("Fe")
                || p.species.0.contains("Fe2O3")
                || p.species.0 == "Fe+3"
                || p.species.0 == "Fe+2")
    });
    iron
}

/// Bounded teaching solubility for NH4Cl, g per 100 mL water. A real
/// ammonia chloride solubility curve rises non-linearly; these editorial
/// control points follow the familiar classroom curve and deliberately keep
/// the hot end high enough for the school saturation demonstration. No
/// measured single-source value is claimed.
pub fn teaching_solubility_g_per_100_ml(key: &str, t_k: f64) -> Option<f64> {
    if key != "NH4Cl" {
        return None;
    }
    const POINTS: &[(f64, f64)] = &[
        (273.15, 30.0),
        (293.15, 39.0),
        (313.15, 48.5),
        (333.15, 62.5),
        (353.15, 71.0),
        (373.15, 79.0),
    ];
    let t = t_k.clamp(POINTS[0].0, POINTS[POINTS.len() - 1].0);
    POINTS.windows(2).find_map(|w| {
        let ((t0, s0), (t1, s1)) = (w[0], w[1]);
        (t >= t0 && t <= t1).then(|| s0 + (s1 - s0) * (t - t0) / (t1 - t0))
    })
}

/// A teaching solubility curve row: cation, anion, (degrees C, g/100 g
/// water) points, and the editorial provenance sentence.
pub type TeachingSolubilityCurve = (
    &'static str,
    &'static str,
    &'static [(f64, f64)],
    &'static str,
);

/// NH4Cl solubility curve for the cooling/crystallisation owner, matching
/// the same editorial teaching control points.
pub fn teaching_solubility_curve(key: &str) -> Option<TeachingSolubilityCurve> {
    if key != "NH4Cl" {
        return None;
    }
    Some((
        "NH4+",
        "Cl-",
        &[
            (0.0, 30.0),
            (20.0, 39.0),
            (40.0, 48.5),
            (60.0, 62.5),
            (80.0, 71.0),
            (100.0, 79.0),
        ],
        "Kerotakis editorial classroom solubility curve for NH4Cl (g per 100 g water), piecewise linear through familiar teaching control points; bounded teaching approximation, no primary measurement or edition provenance claimed",
    ))
}

fn moles(vessel: &Vessel, key: &str, phases: &[Phase]) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && phases.contains(&p.phase))
        .map(|p| p.moles.0)
        .sum()
}

fn solid(vessel: &Vessel, key: &str) -> f64 {
    moles(vessel, key, &[Phase::Solid])
}

fn dissolved(vessel: &Vessel, key: &str) -> f64 {
    moles(vessel, key, &[Phase::Aqueous, Phase::Liquid])
}

fn withdraw_any(vessel: &mut Vessel, key: &str, amount: f64, phases: &[Phase]) -> f64 {
    let id = SpeciesId::new(key);
    let mut left = amount;
    for phase in phases {
        if left <= 0.0 {
            break;
        }
        left -= vessel.withdraw_phase(&id, Moles(left), *phase).0;
    }
    amount - left
}

fn has_liquid_water(vessel: &Vessel) -> bool {
    moles(vessel, "water", &[Phase::Liquid]) > TRACE
}

fn event_reaction(vessel: &Vessel, events: &mut Vec<Event>, equation: &str) {
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: equation.to_string(),
    });
}

fn heat_release(vessel: &mut Vessel, events: &mut Vec<Event>, joules: f64) {
    if !joules.is_finite() || joules == 0.0 || vessel.heat_capacity() <= 0.0 {
        return;
    }
    let from = vessel.temperature;
    let to = Kelvin(vessel.temperature_after(joules));
    if !to.0.is_finite() || (to.0 - from.0).abs() <= 1e-9 {
        return;
    }
    vessel.temperature = to;
    events.push(Event::TemperatureChanged {
        vessel: vessel.id,
        from,
        to,
    });
}

fn release_thermal_gas(vessel: &mut Vessel, species: &str, n: f64, events: &mut Vec<Event>) {
    if n <= TRACE {
        return;
    }
    let id = SpeciesId::new(species);
    if species == "O2" && vessel.headspace == crate::vessel::Headspace::Open {
        // A narrow test tube holds the oxygen parcel briefly until its mouth
        // is sealed; a wide open beaker lets it escape. The ordinary boundary
        // still records the bubbling at the mouth.
        if vessel.label == "tube" {
            vessel.deposit(id.clone(), Moles(n), Phase::Gas);
            vessel.refresh_pressure();
        }
        events.push(Event::GasEvolved {
            vessel: vessel.id,
            species: id,
            moles: Moles(n),
        });
        return;
    }
    crate::gas_boundary::release(vessel, id, Moles(n), events);
}

/// Neutral/basic permanganate + peroxide disproportionation. This is the
/// second, non-acidic product domain of the same couple: 2 MnO4- + 3 H2O2
/// -> 2 MnO2↓ + 2 OH- + 3 O2↑ + 2 H2O. The acid endpoint owns pH <=3.
fn permanganate_peroxide_neutral(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if !has_liquid_water(vessel) {
        return false;
    }
    let neutralizing_base = [
        "Na2CO3", "K2CO3", "NaHCO3", "KHCO3", "NaOH", "KOH", "Ca(OH)2",
    ]
    .iter()
    .any(|k| solid(vessel, k) + dissolved(vessel, k) > TRACE);
    // The neutral/basic permanganate route is posed only in a declared
    // neutral/basic medium (base or a non-acid sulfate diluent). In pure
    // water a stock-order addition of KMnO4 and H2O2 before a later acid
    // dose must remain available for the acidic endpoint rather than being
    // consumed on a transient intermediate solve. The kit's permanganate
    // demonstrations always carry either the sodium-sulfate diluent or a
    // carbonate/alkali medium. An already-characterised solution keeps those
    // salts as ions, so the declared medium also reads the aqueous ions.
    let alkali_ion = ["Na+", "K+"].iter().any(|k| dissolved(vessel, k) > TRACE);
    let ionic_medium = alkali_ion
        && ["SO4-2", "CO3-2", "HCO3-"]
            .iter()
            .any(|k| dissolved(vessel, k) > TRACE);
    let neutral_medium = neutralizing_base
        || ionic_medium
        || ["Na2SO4", "K2SO4"]
            .iter()
            .any(|k| solid(vessel, k) + dissolved(vessel, k) > TRACE);
    let acid = if neutralizing_base {
        false
    } else {
        match vessel.solution.as_ref() {
            Some(s) if s.ph.is_finite() => s.ph <= 3.0,
            _ => crate::curated::unspent_acidity_for_thermal(vessel) > crate::OBSERVABLE_MOLES,
        }
    };
    if acid || !neutral_medium {
        return false;
    }
    let permanganate = dissolved(vessel, "MnO4-") + solid(vessel, "KMnO4");
    let peroxide = dissolved(vessel, "H2O2");
    let detergent_peroxide = peroxide_bleach_available(vessel);
    let h2o2 = peroxide + detergent_peroxide;
    if permanganate <= TRACE || h2o2 <= TRACE {
        return false;
    }
    let extent = (permanganate / 2.0).min(h2o2 / 3.0);
    if extent <= TRACE {
        return false;
    }
    let mut need_p = 2.0 * extent;
    let from_aqueous = withdraw_any(vessel, "MnO4-", need_p, &[Phase::Aqueous, Phase::Liquid]);
    need_p -= from_aqueous;
    let from_salt = withdraw_any(vessel, "KMnO4", need_p, &[Phase::Solid, Phase::Liquid]);
    let mut need_h = 3.0 * extent;
    let from_h2o2 = need_h.min(peroxide);
    need_h -= withdraw_any(vessel, "H2O2", from_h2o2, &[Phase::Liquid, Phase::Aqueous]);
    if need_h > TRACE {
        consume_peroxide_bleach(vessel, need_h);
    }
    if from_salt > TRACE {
        vessel.deposit(SpeciesId::new("K+"), Moles(from_salt), Phase::Aqueous);
    }
    vessel.deposit(SpeciesId::new("MnO2"), Moles(2.0 * extent), Phase::Solid);
    vessel.deposit(SpeciesId::new("OH-"), Moles(2.0 * extent), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("water"), Moles(2.0 * extent), Phase::Liquid);
    release_thermal_gas(vessel, "O2", 3.0 * extent, events);
    event_reaction(
        vessel,
        events,
        "2 MnO₄⁻ + 3 H₂O₂ → 2 MnO₂↓ + 2 OH⁻ + 3 O₂↑ + 2 H₂O",
    );
    true
}

fn peroxide_bleach_available(vessel: &Vessel) -> f64 {
    let total = vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe =
                crate::material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
            recipe.roles.iter().find_map(|role| match role {
                kerotakis_data::MaterialRole::PeroxideBleachEquivalent {
                    moles_h2o2_per_gram,
                } => Some((*moles_h2o2_per_gram * portion.amount).max(0.0)),
                _ => None,
            })
        })
        .sum::<f64>();
    (total - vessel.thermal_state.peroxide_bleach_used_mol).max(0.0)
}

fn consume_peroxide_bleach(vessel: &mut Vessel, amount: f64) {
    vessel.thermal_state.peroxide_bleach_used_mol += amount;
}

/// Acidic permanganate oxidation of sucrose to carbon dioxide and Mn(II).
/// 5 C12H22O11 + 48 MnO4- + 144 H+ -> 60 CO2 + 48 Mn2+ + 127 H2O.
/// The balanced stoichiometry is standard redox bookkeeping; the bounded
/// exothermic teaching estimate is 5600 kJ/mol sucrose (the same order as
/// sucrose combustion), not a measured calorimetric enthalpy for this path.
fn permanganate_sucrose(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if !has_liquid_water(vessel) {
        return false;
    }
    let ph = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|p| p.is_finite());
    let acid = match ph {
        Some(p) => p <= 3.0,
        None => crate::curated::unspent_acidity_for_thermal(vessel) > crate::OBSERVABLE_MOLES,
    };
    if !acid {
        return false;
    }
    let sugar = dissolved(vessel, "sucrose");
    let mn = dissolved(vessel, "MnO4-") + solid(vessel, "KMnO4");
    let acid_eq = crate::curated::thermal_acid_reserve(vessel);
    if sugar <= TRACE || mn <= TRACE || acid_eq <= TRACE {
        return false;
    }
    let extent = (sugar / 5.0).min(mn / 48.0).min(acid_eq / 144.0);
    if extent <= TRACE {
        return false;
    }
    withdraw_any(
        vessel,
        "sucrose",
        5.0 * extent,
        &[Phase::Aqueous, Phase::Liquid],
    );
    let mut need_mn = 48.0 * extent;
    let mn_from_aq = withdraw_any(vessel, "MnO4-", need_mn, &[Phase::Aqueous, Phase::Liquid]);
    need_mn -= mn_from_aq;
    let mn_from_salt = withdraw_any(vessel, "KMnO4", need_mn, &[Phase::Solid, Phase::Liquid]);
    crate::curated::thermal_consume_acid(vessel, 144.0 * extent);
    if mn_from_salt > TRACE {
        vessel.deposit(SpeciesId::new("K+"), Moles(mn_from_salt), Phase::Aqueous);
    }
    vessel.deposit(SpeciesId::new("Mn+2"), Moles(48.0 * extent), Phase::Aqueous);
    vessel.deposit(
        SpeciesId::new("water"),
        Moles(127.0 * extent),
        Phase::Liquid,
    );
    crate::gas_boundary::release(vessel, SpeciesId::new("CO2"), Moles(60.0 * extent), events);
    event_reaction(
        vessel,
        events,
        "5 C₁₂H₂₂O₁₁ + 48 MnO₄⁻ + 144 H⁺ → 60 CO₂↑ + 48 Mn²⁺ + 127 H₂O",
    );
    // Bounded exothermic teaching estimate: 5 mol sucrose per reaction x
    // 5600 kJ/mol = 28 MJ per mole of reaction extent.
    heat_release(vessel, events, extent * 28_000_000.0);
    // The route has now priced these inventory changes. Tell the aqueous
    // tail so it does not also report the same changed species as an
    // unpriced heat decline.
    if let Some(start) = vessel.step_start.as_mut() {
        start.note_heat_paid(&SpeciesId::new("sucrose"), Phase::Aqueous, -5.0 * extent);
        if mn_from_aq > TRACE {
            start.note_heat_paid(&SpeciesId::new("MnO4-"), Phase::Aqueous, -mn_from_aq);
        }
        if mn_from_salt > TRACE {
            start.note_heat_paid(&SpeciesId::new("KMnO4"), Phase::Solid, -mn_from_salt);
            start.note_heat_paid(&SpeciesId::new("K+"), Phase::Aqueous, mn_from_salt);
        }
        start.note_heat_paid(&SpeciesId::new("Mn+2"), Phase::Aqueous, 48.0 * extent);
        start.note_heat_paid(&SpeciesId::new("water"), Phase::Liquid, 127.0 * extent);
    }
    true
}

/// Dry thermal decomposition of KMnO4 above 250 °C:
/// 2 KMnO4 -> K2MnO4 + MnO2 + O2.
fn permanganate_decomposition(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 523.15 {
        return false;
    }
    let amount = solid(vessel, "KMnO4");
    if amount <= TRACE {
        return false;
    }
    // Limit to the solid present; no rate law beyond reaching the cited onset.
    let extent = amount / 2.0;
    withdraw_any(vessel, "KMnO4", 2.0 * extent, &[Phase::Solid]);
    vessel.deposit(SpeciesId::new("K2MnO4"), Moles(extent), Phase::Solid);
    vessel.deposit(SpeciesId::new("MnO2"), Moles(extent), Phase::Solid);
    release_thermal_gas(vessel, "O2", extent, events);
    event_reaction(vessel, events, "2 KMnO₄ → K₂MnO₄ + MnO₂ + O₂↑");
    // No reaction enthalpy is claimed for this teaching row: the onset is the
    // registry's reviewed decomposition temperature, the products are the
    // standard school stoichiometry, and the energy is left unpriced.
    true
}

/// Dry ammonium chloride above a bounded open-tube sublimation onset and below
/// its normal 337.8 °C dissociation point. This does not overrule the
/// phase-route sublimation at the reviewed normal point; it lets a heated
/// open tube with table salt show the volatile ammonium chloride leaving and
/// coating the cool wall below 337.8 °C. Editorial open-tube onset 450 K.
fn ammonium_chloride_open_sublimation(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 450.0 || vessel.temperature.0 >= 610.95 {
        return false;
    }
    if has_liquid_water(vessel) {
        return false;
    }
    let amount = solid(vessel, "NH4Cl");
    if amount <= TRACE {
        return false;
    }
    withdraw_any(vessel, "NH4Cl", amount, &[Phase::Solid]);
    // The white sublimate is collected from the gas phase by the existing
    // cool-wall capture; the gas event is the escaping ammonium chloride
    // vapour (really NH3 + HCl, recombining on the cold glass).
    events.push(Event::GasEvolved {
        vessel: vessel.id,
        species: SpeciesId::new("NH4Cl"),
        moles: Moles(amount),
    });
    event_reaction(
        vessel,
        events,
        "NH₄Cl(s) → NH₃(g) + HCl(g) (recombining as NH₄Cl sublimate on the cool wall)",
    );
    true
}

/// Hot sodium hydrogen sulfate/copper fusion: balanced route
/// 4 NaHSO4 + Cu -> CuSO4 + 2 Na2SO4 + SO2↑ + 2 H2O↑.
/// Runs only for the hot dry/fused mixture; the melt is the state-driven
/// onset. It is the classical school sodium bisulfate fusion route to copper
/// sulfate and pungent sulfur dioxide.
fn bisulfate_copper_fusion(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 455.0 || has_liquid_water(vessel) {
        return false;
    }
    let bisulfate = solid(vessel, "NaHSO4") + moles(vessel, "NaHSO4", &[Phase::Liquid]);
    let copper = solid(vessel, "Cu");
    if bisulfate <= TRACE || copper <= TRACE {
        return false;
    }
    let extent = (bisulfate / 4.0).min(copper);
    if extent <= TRACE {
        return false;
    }
    let mut need_b = 4.0 * extent;
    need_b -= withdraw_any(vessel, "NaHSO4", need_b, &[Phase::Solid]);
    withdraw_any(vessel, "NaHSO4", need_b, &[Phase::Liquid]);
    withdraw_any(vessel, "Cu", extent, &[Phase::Solid]);
    vessel.deposit(SpeciesId::new("CuSO4"), Moles(extent), Phase::Solid);
    vessel.deposit(SpeciesId::new("Na2SO4"), Moles(2.0 * extent), Phase::Solid);
    release_thermal_gas(vessel, "SO2", extent, events);
    release_thermal_gas(vessel, "water", 2.0 * extent, events);
    if vessel.headspace == crate::vessel::Headspace::Open {
        crate::locality::add_mouth_gas(
            vessel,
            SpeciesId::new("SO2"),
            Moles((extent * 0.05).min(1e-4)),
        );
    }
    vessel.thermal_state.bisulfate_fusion = true;
    event_reaction(
        vessel,
        events,
        "4 NaHSO₄ + Cu → CuSO₄ + 2 Na₂SO₄ + SO₂↑ + 2 H₂O↑",
    );
    true
}

/// Sulfur(IV) bleaching of anthocyanin: the colourless bisulfite adduct is
/// booked as anthocyanin_sulfonate. Sulfurous acid/bisulfite addition is the
/// classic reversible SO2 bleach of plant anthocyanins.
fn anthocyanin_so2_bleach(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if !has_liquid_water(vessel) || crate::paper::is_paper(vessel) {
        // On a paper strip the dropwise sulfurous-acid test is read as the
        // pH-driven anthocyanin colour change (green -> pale violet weak
        // acid shimmer); the bulk bisulfite bleaching route is reserved
        // for a liquid solution.
        return false;
    }
    let pigment = dissolved(vessel, "anthocyanin");
    if pigment <= TRACE {
        return false;
    }
    let siv = ["SO2", "HSO3-", "SO3-2"]
        .iter()
        .map(|k| dissolved(vessel, k) + moles(vessel, k, &[Phase::Gas]))
        .sum::<f64>();
    if siv <= TRACE {
        return false;
    }
    let extent = pigment.min(siv);
    withdraw_any(
        vessel,
        "anthocyanin",
        extent,
        &[Phase::Aqueous, Phase::Liquid],
    );
    let mut need = extent;
    for key in ["HSO3-", "SO3-2", "SO2"] {
        need -= withdraw_any(vessel, key, need, &[Phase::Aqueous, Phase::Liquid]);
    }
    withdraw_any(vessel, "SO2", need, &[Phase::Gas]);
    vessel.deposit(
        SpeciesId::new("anthocyanin_sulfonate"),
        Moles(extent),
        Phase::Aqueous,
    );
    event_reaction(
        vessel,
        events,
        "anthocyanin + SO₂ + H₂O → colourless anthocyanin bisulfite adduct",
    );
    true
}

/// Iron-acid dissolution in sulfurous acid with S(IV) oxidation to sulfate was
/// handled by the kinetics/displacement lanes in T1; the non-oxidising acid
/// path is left to those owners rather than double-booked here.
///
/// CuO + ethanol reduction at warm/hot temperature gives metallic copper,
/// carbon dioxide and water: C2H5OH + 6 CuO -> 2 CO2 + 3 H2O + 6 Cu.
/// The complete oxidation is the atom-balanced net route used by the school
/// demonstration; acetaldehyde is a real intermediate but has no registry
/// species here, and no heat is claimed.
fn cuo_ethanol_reduction(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 330.0 {
        return false;
    }
    let cuo = solid(vessel, "CuO");
    let ethanol = dissolved(vessel, "ethanol");
    if cuo <= TRACE || ethanol <= TRACE {
        return false;
    }
    let extent = (cuo / 6.0).min(ethanol);
    if extent <= TRACE {
        return false;
    }
    withdraw_any(vessel, "CuO", 6.0 * extent, &[Phase::Solid]);
    withdraw_any(vessel, "ethanol", extent, &[Phase::Liquid, Phase::Aqueous]);
    vessel.deposit(SpeciesId::new("Cu"), Moles(6.0 * extent), Phase::Solid);
    vessel.deposit(SpeciesId::new("water"), Moles(3.0 * extent), Phase::Liquid);
    release_thermal_gas(vessel, "CO2", 2.0 * extent, events);
    vessel.thermal_state.copper_reduced_from_oxide = true;
    event_reaction(
        vessel,
        events,
        "C₂H₅OH + 6 CuO → 2 CO₂↑ + 3 H₂O + 6 Cu (shiny copper)",
    );
    true
}

/// Gypsum dehydration: first to bassanite at ~100 °C, then to anhydrous
/// CaSO4 at the registry's 180 °C dehydration point. The registry temperature
/// is used where available; the intermediate split is the bounded teaching
/// dehydration staging (no enthalpy is claimed).
fn calcium_sulfate_dehydration(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let t = vessel.temperature.0;
    if t < 373.15
        || !vessel
            .contents
            .iter()
            .any(|p| matches!(p.species.0.as_str(), "gypsum" | "bassanite"))
    {
        return false;
    }
    let mut reacted = false;
    // gypsum -> bassanite + 1.5 H2O
    let gypsum = solid(vessel, "gypsum");
    if gypsum > TRACE {
        let product = if t >= DEAD_BURN_ANHYDRITE_K {
            "overburned_anhydrite"
        } else if t >= 453.15 {
            "CaSO4"
        } else {
            "bassanite"
        };
        // At or above the registry full-dehydration point go straight to
        // anhydrous CaSO4; a strongly over-burned tube (editorial 1000 C
        // dead-burn boundary) books the non-setting over-burned state.
        withdraw_any(vessel, "gypsum", gypsum, &[Phase::Solid]);
        vessel.deposit(SpeciesId::new(product), Moles(gypsum), Phase::Solid);
        release_thermal_gas(vessel, "water", 2.0 * gypsum, events);
        event_reaction(
            vessel,
            events,
            if product == "bassanite" {
                "CaSO₄·2H₂O → CaSO₄·0.5H₂O + 1.5 H₂O↑"
            } else if product == "overburned_anhydrite" {
                "CaSO₄·2H₂O →Δ over-burned CaSO₄ (dead-burned anhydrite) + 2 H₂O↑"
            } else {
                "CaSO₄·2H₂O → CaSO₄ + 2 H₂O↑"
            },
        );
        reacted = true;
    }
    // bassanite -> CaSO4 + 0.5 H2O at the same full-dehydration point.
    let bass = solid(vessel, "bassanite");
    if bass > TRACE && t >= 453.15 {
        let product = if t >= DEAD_BURN_ANHYDRITE_K {
            "overburned_anhydrite"
        } else {
            "CaSO4"
        };
        withdraw_any(vessel, "bassanite", bass, &[Phase::Solid]);
        vessel.deposit(SpeciesId::new(product), Moles(bass), Phase::Solid);
        release_thermal_gas(vessel, "water", 0.5 * bass, events);
        event_reaction(
            vessel,
            events,
            if product == "overburned_anhydrite" {
                "CaSO₄·0.5H₂O →Δ over-burned CaSO₄ (dead-burned anhydrite) + 0.5 H₂O↑"
            } else {
                "CaSO₄·0.5H₂O → CaSO₄ + 0.5 H₂O↑"
            },
        );
        reacted = true;
    }
    // Anhydrite held at the strong over-burn also passes into the
    // dead-burned non-setting state.
    let anhydrite = solid(vessel, "CaSO4");
    if anhydrite > TRACE && t >= DEAD_BURN_ANHYDRITE_K {
        withdraw_any(vessel, "CaSO4", anhydrite, &[Phase::Solid]);
        vessel.deposit(
            SpeciesId::new("overburned_anhydrite"),
            Moles(anhydrite),
            Phase::Solid,
        );
        event_reaction(
            vessel,
            events,
            "CaSO₄ (anhydrite) →Δ over-burned CaSO₄ (dead-burned anhydrite; loses setting power)",
        );
        reacted = true;
    }
    reacted
}

/// Sucrose melting/caramelisation and charring:
/// * above ~450 K moist/dry sucrose becomes the brown caramel melt;
/// * above ~650 K caramel chars to carbon + water (12 C + 11 H2O per sucrose).
///
/// Both are bounded teaching state transitions, not rate laws. Aqueous
/// sucrose below the boiling range is untouched.
fn strong_oxidizer_beside_sucrose(vessel: &Vessel) -> bool {
    [
        "KClO3", "KNO3", "NaNO3", "KNO2", "NaNO2", "NH4NO3", "KMnO4", "KIO3",
    ]
    .iter()
    .any(|key| solid(vessel, key) + dissolved(vessel, key) > TRACE)
}

fn sucrose_pyrolysis(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let t = vessel.temperature.0;
    if t < 450.0 {
        return false;
    }
    // Beside a strong oxidiser salt (chlorate, nitrate, permanganate) the
    // oxidiser/fuel combustion route owns the sugar; pyrolytic caramelisation
    // must not consume the fuel before that route can release the oxidiser's
    // oxygen and burn it.
    if strong_oxidizer_beside_sucrose(vessel) {
        return false;
    }
    // A match held to plain crystalline sugar does not drive the melt; an
    // alkaline carbonate flux (baking soda) or plant-ash catalyst makes the
    // ignited sugar char into a black porous mass instead.
    let alkaline_flux = ["Na2CO3", "K2CO3", "NaHCO3", "KHCO3"]
        .iter()
        .any(|k| solid(vessel, k) + dissolved(vessel, k) > TRACE);
    if vessel.ignition && !alkaline_flux {
        return false;
    }
    let mut reacted = false;
    let sugar_solid = solid(vessel, "sucrose");
    let water_liquid_mol = moles(vessel, "water", &[Phase::Liquid]);
    let sugar_mass_g = sugar_solid * 342.297;
    // A dilute boiling sugar solution keeps most of its mass as liquid
    // water and its temperature near the boiling plateau; a moist spoon of
    // sugar (a few drops only) caramelises on heating.
    let moist_sugar =
        water_liquid_mol * crate::constants::WATER_MOLAR_MASS_G_PER_MOL <= 0.25 * sugar_mass_g;
    if sugar_solid > TRACE && moist_sugar {
        withdraw_any(vessel, "sucrose", sugar_solid, &[Phase::Solid]);
        vessel.deposit(SpeciesId::new("caramel"), Moles(sugar_solid), Phase::Liquid);
        vessel.thermal_state.sucrose_caramelized = true;
        event_reaction(
            vessel,
            events,
            "C₁₂H₂₂O₁₁(s) →Δ foaming yellow-brown caramel melt (darkening and giving off vapour)",
        );
        reacted = true;
    }
    let caramel = moles(vessel, "caramel", &[Phase::Liquid]);
    if caramel > TRACE && t >= 650.0 {
        withdraw_any(vessel, "caramel", caramel, &[Phase::Liquid]);
        vessel.deposit(SpeciesId::new("C"), Moles(12.0 * caramel), Phase::Solid);
        vessel.thermal_state.sucrose_charred = true;
        release_thermal_gas(vessel, "water", 11.0 * caramel, events);
        event_reaction(
            vessel,
            events,
            "caramel →Δ 12 C (black porous char) + 11 H₂O↑",
        );
        reacted = true;
    }
    reacted
}

/// Dry starch/citric-acid pyrolysis above ~200 °C: (C6H10O5)n -> 6n C + 5n H2O;
/// 2 C6H8O7 -> 9 C + 3 CO2 + 8 H2O. This is deliberately gated on low free
/// liquid water so boiling aqueous starch (gelatinisation/hydrolysis lanes)
/// does not char.
fn dry_carbohydrate_char(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let t = vessel.temperature.0;
    if t < 473.15 {
        return false;
    }
    let water_liquid = moles(vessel, "water", &[Phase::Liquid]);
    if water_liquid > 0.01 {
        return false;
    }
    let mut reacted = false;
    let starch = solid(vessel, "starch");
    if starch > TRACE {
        withdraw_any(vessel, "starch", starch, &[Phase::Solid]);
        vessel.deposit(SpeciesId::new("C"), Moles(6.0 * starch), Phase::Solid);
        vessel.thermal_state.dry_residue_charred = true;
        release_thermal_gas(vessel, "water", 5.0 * starch, events);
        event_reaction(vessel, events, "C₆H₁₀O₅ →Δ 6 C (brown-black char) + 5 H₂O↑");
        reacted = true;
    }
    let citric = solid(vessel, "citric_acid");
    if citric > TRACE {
        withdraw_any(vessel, "citric_acid", citric, &[Phase::Solid]);
        vessel.deposit(SpeciesId::new("C"), Moles(4.5 * citric), Phase::Solid);
        vessel.thermal_state.dry_residue_charred = true;
        release_thermal_gas(vessel, "CO2", 1.5 * citric, events);
        release_thermal_gas(vessel, "water", 4.0 * citric, events);
        event_reaction(vessel, events, "2 C₆H₈O₇ →Δ 9 C (char) + 3 CO₂↑ + 8 H₂O↑");
        reacted = true;
    }
    reacted
}

/// Protein pyrolysis/charring and alkaline protein deamination.
/// Egg-white/albumin unresolved protein is conserved mass; thermal charring
/// marks a qualitative black-char state (no carbon yield is invented). In
/// strongly alkaline hot water a bounded share of the protein nitrogen is
/// released as NH3 gas; the amount is an editorial classroom upper bound
/// (0.005 mol NH3 per gram of protein) chosen to be detectable over a tube of
/// boiling water, not a measured deamination yield.
fn protein_thermal_and_alkali(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let t = vessel.temperature.0;
    let mut reacted = false;
    let has_protein = vessel.unresolved_materials.iter().any(|portion| {
        matches!(
            portion.recipe_id.as_str(),
            "food/egg-white" | "food/albumin"
        ) && portion.amount > 0.0
    });
    if !has_protein {
        return false;
    }
    if t >= 570.0 && vessel.thermal_state.protein_charred_fraction < 1.0 {
        vessel.thermal_state.protein_charred_fraction = 1.0;
        event_reaction(
            vessel,
            events,
            "protein (egg white) →Δ charred black protein/carbon residue",
        );
        reacted = true;
    }
    // Strong alkali: Ca(OH)2 / Na2CO3 / NaOH / KOH or a high pH solution.
    let alkaline = vessel
        .solution
        .as_ref()
        .is_some_and(|s| s.ph.is_finite() && s.ph >= 11.5)
        || ["Ca(OH)2", "Na2CO3", "NaOH", "KOH"]
            .iter()
            .any(|k| dissolved(vessel, k) + solid(vessel, k) > TRACE);
    if alkaline
        && t >= 345.0
        && has_liquid_water(vessel)
        && vessel.thermal_state.protein_alkali_decomposed_fraction < 1.0
    {
        let protein_g: f64 = vessel
            .unresolved_materials
            .iter()
            .filter(|p| matches!(p.recipe_id.as_str(), "food/egg-white" | "food/albumin"))
            .map(|p| p.amount)
            .sum();
        let nh3 = (protein_g * 0.005).max(0.0);
        if nh3 > TRACE {
            let species = SpeciesId::new("NH3");
            if vessel.retain_gas(species.clone(), Moles(nh3)) {
                events.push(Event::GasContained {
                    vessel: vessel.id,
                    species,
                    moles: Moles(nh3),
                });
            } else {
                // Ammonia is very soluble: in an open alkaline mixture part
                // dissolves in the aqueous phase (where damp litmus and the
                // nose still meet it through Henry's law) and the rest
                // bubbles out as gas. The half split is a bounded editorial
                // teaching partition, not a measured degassing ratio.
                let dissolved_part = nh3 * 0.5;
                let evolved_part = nh3 - dissolved_part;
                vessel.deposit(SpeciesId::new("NH3"), Moles(dissolved_part), Phase::Aqueous);
                crate::gas_boundary::release(vessel, species, Moles(evolved_part), events);
            }
            vessel.thermal_state.protein_alkali_decomposed_fraction = 1.0;
            event_reaction(
                vessel,
                events,
                "protein + OH⁻ →Δ NH₃↑ + carboxylate/char residue",
            );
            reacted = true;
        }
    }
    reacted
}

/// High-temperature precipitation of temporary hardness on boiling:
/// Ca²⁺ + 2 HCO3⁻ -> CaCO3↓ + CO2↑ + H2O. The aqueous solver already takes
/// most of the bicarbonate; this bounded final sweep removes the residual
/// dissolved calcium when a carbonate solution is held at the boil, so the
/// separated chalk does not leave enough Ca2+ to form soap scum.
fn boiling_temporary_hardness(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 372.0 || !has_liquid_water(vessel) {
        return false;
    }
    let ca = dissolved(vessel, "Ca+2");
    let hco3 = dissolved(vessel, "HCO3-");
    let co3 = dissolved(vessel, "CO3-2");
    if ca <= TRACE || (hco3 <= TRACE && co3 <= TRACE) {
        return false;
    }
    let extent = ca.min(hco3 / 2.0 + co3);
    if extent <= TRACE || extent / vessel.liquid_volume().0.max(1e-9) > 0.01 {
        // Only the residual temporary-hardness amount (<= 10 mM) is finished
        // here; bulk carbonate precipitation stays with the aqueous solver.
        return false;
    }
    withdraw_any(vessel, "Ca+2", extent, &[Phase::Aqueous]);
    let mut need_hco3 = (2.0 * extent).min(hco3);
    withdraw_any(vessel, "HCO3-", need_hco3, &[Phase::Aqueous]);
    need_hco3 = 2.0 * extent - need_hco3;
    withdraw_any(vessel, "CO3-2", need_hco3, &[Phase::Aqueous]);
    vessel.deposit(SpeciesId::new("CaCO3"), Moles(extent), Phase::Solid);
    release_thermal_gas(vessel, "CO2", extent, events);
    vessel.deposit(SpeciesId::new("water"), Moles(extent), Phase::Liquid);
    event_reaction(
        vessel,
        events,
        "Ca²⁺(aq) + 2 HCO₃⁻(aq) →Δ CaCO₃↓ + CO₂↑ + H₂O",
    );
    true
}

/// Sucrose acid inversion: C12H22O11 + H2O -> C6H12O6(glucose) + C6H12O6(fructose)
/// in hot acidic aqueous solution (bounded teaching onset 350 K, pH <= 4).
fn sucrose_acid_inversion(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 350.0 || !has_liquid_water(vessel) {
        return false;
    }
    let ph = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|p| p.is_finite());
    let acidic = match ph {
        Some(p) => p <= 4.0,
        None => crate::curated::thermal_acid_reserve(vessel) > crate::OBSERVABLE_MOLES,
    };
    if !acidic {
        return false;
    }
    let sugar = dissolved(vessel, "sucrose");
    if sugar <= TRACE {
        return false;
    }
    let water = moles(vessel, "water", &[Phase::Liquid]);
    let extent = sugar.min(water);
    if extent <= TRACE {
        return false;
    }
    withdraw_any(vessel, "sucrose", extent, &[Phase::Aqueous, Phase::Liquid]);
    withdraw_any(vessel, "water", extent, &[Phase::Liquid]);
    vessel.deposit(SpeciesId::new("glucose"), Moles(extent), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("fructose"), Moles(extent), Phase::Aqueous);
    event_reaction(
        vessel,
        events,
        "C₁₂H₂₂O₁₁ + H₂O →[H⁺, Δ] C₆H₁₂O₆ (glucose) + C₆H₁₂O₆ (fructose)",
    );
    true
}

/// Acid hydrolysis of starch to glucose: (C6H10O5)n + n H2O -> n C6H12O6
/// in hot dilute acid (bounded teaching onset 350 K, pH <= 3).
fn starch_acid_hydrolysis(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 350.0 || !has_liquid_water(vessel) {
        return false;
    }
    let ph = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|p| p.is_finite());
    let acidic = match ph {
        Some(p) => p <= 3.0,
        None => crate::curated::thermal_acid_reserve(vessel) > crate::OBSERVABLE_MOLES,
    };
    if !acidic {
        return false;
    }
    let starch = solid(vessel, "starch") + dissolved(vessel, "starch");
    if starch <= TRACE {
        return false;
    }
    let water = moles(vessel, "water", &[Phase::Liquid]);
    let extent = starch.min(water);
    if extent <= TRACE {
        return false;
    }
    withdraw_any(
        vessel,
        "starch",
        extent,
        &[Phase::Solid, Phase::Liquid, Phase::Aqueous],
    );
    withdraw_any(vessel, "water", extent, &[Phase::Liquid]);
    vessel.deposit(SpeciesId::new("glucose"), Moles(extent), Phase::Aqueous);
    event_reaction(
        vessel,
        events,
        "2 (C₆H₁₀O₅) + H₂O →[H⁺, Δ] C₆H₁₂O₆ (glucose) / maltose equivalents",
    );
    true
}

/// Hot-water starch gelatinisation/dispersion: at >= 85 °C in liquid water
/// the solid starch granule pool disperses into the aqueous phase so that
/// filtration passes it and iodine can complex it. This is a phase-state
/// observable, not a rate law; it books the same material as aqueous starch.
fn hot_water_starch_dispersion(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 358.15 || !has_liquid_water(vessel) {
        return false;
    }
    let solid_starch = solid(vessel, "starch");
    if solid_starch <= TRACE {
        return false;
    }
    withdraw_any(vessel, "starch", solid_starch, &[Phase::Solid]);
    vessel.deposit(
        SpeciesId::new("starch"),
        Moles(solid_starch),
        Phase::Aqueous,
    );
    vessel.starch_gelatinised_moles = Some(
        vessel
            .starch_gelatinised_moles
            .unwrap_or(0.0)
            .max(solid_starch),
    );
    event_reaction(
        vessel,
        events,
        "starch granules + hot water → gelatinised/dispersed starch (aqueous)",
    );
    true
}

/// Basic copper(II) carbonate (malachite) precipitation at room temperature
/// from alkaline copper(II) and carbonate/bicarbonate solution:
/// with CO3^2-: 2 Cu^2+ + 2 CO3^2- + H2O -> Cu2(OH)2CO3↓ + CO2↑
/// with HCO3-:  2 Cu^2+ + 4 HCO3- -> Cu2(OH)2CO3↓ + 3 CO2↑ + H2O.
/// The combined stoichiometry conserves Cu, C, H, O and charge. The school
/// sky-blue basic carbonate is the expected room-temperature precipitate
/// instead of Cu(OH)2; the ledger books the green mineral malachite as the
/// solid phase while appearance reports the textbook sky-blue colour.
fn basic_copper_carbonate(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if !has_liquid_water(vessel) {
        return false;
    }
    let ph = vessel
        .solution
        .as_ref()
        .map(|s| s.ph)
        .filter(|p| p.is_finite());
    let acidic = match ph {
        Some(p) => p < 5.0,
        None => crate::curated::thermal_acid_reserve(vessel) > crate::OBSERVABLE_MOLES,
    };
    if acidic {
        return false;
    }
    // A citrate/tartrate complexing medium (Fehling/Benedict reagent, copper
    // citrate solution) holds copper(II) in solution instead of throwing
    // down the basic carbonate at room temperature.
    let complexed = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > TRACE
            && (p.species.0 == "citrate"
                || p.species.0 == "C6H5O7-3"
                || p.species.0 == "citric_acid"
                || p.species.0.contains("Citrate")
                || p.species.0.contains("tartrate")
                || p.species.0.contains("Tartrate"))
    });
    if complexed {
        return false;
    }
    // Ammonia/ammonium is a copper(II) ligand: it keeps copper in solution
    // as the blue copper-ammine complex instead of precipitating basic
    // copper carbonate. Also let peroxide-owned copper chemistry choose its
    // own phase (black oxide in the lower-peroxide regime; soluble blue
    // carbonate-peroxide complex in the large-excess regime).
    let ammoniacal = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > TRACE
            && matches!(p.species.0.as_str(), "NH3" | "NH4+" | "ammonia_solution")
    });
    let peroxide = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > TRACE
            && p.species.0 == "H2O2"
    });
    if ammoniacal || peroxide {
        return false;
    }
    let cu = dissolved(vessel, "Cu+2");
    let co3 = dissolved(vessel, "CO3-2");
    let hco3 = dissolved(vessel, "HCO3-");
    if cu <= TRACE || (co3 <= TRACE && hco3 <= TRACE) {
        return false;
    }
    let extent = (cu / 2.0).min((2.0 * co3 + hco3) / 4.0);
    if extent <= TRACE {
        return false;
    }
    let c = (2.0 * extent).min(co3);
    let h = (4.0 * extent - 2.0 * c).max(0.0).min(hco3);
    withdraw_any(vessel, "Cu+2", 2.0 * extent, &[Phase::Aqueous]);
    withdraw_any(vessel, "CO3-2", c, &[Phase::Aqueous]);
    withdraw_any(vessel, "HCO3-", h, &[Phase::Aqueous]);
    let co2 = c + h - extent;
    let water_net = extent - h / 2.0;
    if water_net >= 0.0 {
        withdraw_any(vessel, "water", water_net, &[Phase::Liquid]);
    } else {
        vessel.deposit(SpeciesId::new("water"), Moles(-water_net), Phase::Liquid);
    }
    vessel.deposit(SpeciesId::new("Cu2(OH)2CO3"), Moles(extent), Phase::Solid);
    if co2 > TRACE {
        crate::gas_boundary::release(vessel, SpeciesId::new("CO2"), Moles(co2), events);
    }
    event_reaction(
        vessel,
        events,
        "2 Cu²⁺ + CO₃²⁻ / HCO₃⁻ + H₂O → Cu₂(OH)₂CO₃↓ (sky-blue basic copper carbonate)",
    );
    true
}

/// Heating a carbonic-acid / dissolved-CO2 solution drives off carbon
/// dioxide and shifts the carbonate equilibrium back toward bicarbonate /
/// carbonate, raising pH. The model is a bounded classroom thermal degassing:
/// above an editorial 333 K onset, a temperature-rising share of the neutral
/// dissolved CO2 inventory is released as gas over each heating pass; no
/// measured Henry temperature curve or boiling-point degassing rate is
/// claimed. The amount is capped so the aqueous solver remains the owner of
/// the remaining speciation and charge balance.
fn carbonic_acid_thermal_degas(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if vessel.temperature.0 < 333.15 || !has_liquid_water(vessel) {
        return false;
    }
    let neutral = dissolved(vessel, "CO2(aq)") + dissolved(vessel, "H2CO3");
    let bicarbonate = dissolved(vessel, "HCO3-");
    let carbonate = dissolved(vessel, "CO3-2");
    // A carbonic-acid solution carrying only bicarbonate/carbonate also
    // shifts on heating through CO2 loss; treat dissolved inorganic carbon
    // bound in bicarbonate as a bounded source only when no bulk carbonate
    // salt is present in large excess (so heating milk of lime/alkali does
    // not invent CO2 from carbonate).
    let bulk_carbonate_salt = solid(vessel, "Na2CO3")
        + solid(vessel, "K2CO3")
        + solid(vessel, "NaHCO3")
        + solid(vessel, "KHCO3")
        + solid(vessel, "CaCO3");
    let carbon = if neutral > TRACE {
        neutral
    } else if bicarbonate > TRACE && carbonate <= TRACE && bulk_carbonate_salt <= TRACE {
        bicarbonate
    } else {
        return false;
    };
    if carbon <= TRACE {
        return false;
    }
    let heat_share = ((vessel.temperature.0 - 333.15) / 40.0).clamp(0.15, 0.90);
    let release = (carbon * heat_share).min(carbon * 0.90);
    if release <= TRACE {
        return false;
    }
    // Release neutral carbon species as CO2; if the source is bicarbonate,
    // one proton is left behind per mole along with water.
    let from_neutral = neutral.min(release);
    if from_neutral > TRACE {
        let mut need = from_neutral;
        need -= withdraw_any(vessel, "CO2(aq)", need, &[Phase::Aqueous, Phase::Liquid]);
        need -= withdraw_any(vessel, "H2CO3", need, &[Phase::Aqueous, Phase::Liquid]);
        let _ = need;
    }
    let remaining = (release - from_neutral).max(0.0);
    if remaining > TRACE {
        let take = withdraw_any(vessel, "HCO3-", remaining, &[Phase::Aqueous, Phase::Liquid]);
        if take > TRACE {
            vessel.deposit(SpeciesId::new("OH-"), Moles(take), Phase::Aqueous);
        }
    }
    release_thermal_gas(vessel, "CO2", release, events);
    event_reaction(
        vessel,
        events,
        "H₂CO₃ / CO₂(aq) →Δ CO₂↑ + H₂O (heating drives off dissolved carbon dioxide)",
    );
    true
}

/// Visible molten-phase state for the bounded editorial unpriced-melt keys.
/// Moves a solid above its sourced melting point into the liquid phase while
/// it stays hot, and back to solid when cooled below the point; no fusion
/// enthalpy is priced or claimed.
fn update_unpriced_melts(vessel: &mut Vessel, _events: &mut Vec<Event>) -> bool {
    let mut moved = false;
    let t = vessel.temperature.0;
    for &key in EDITORIAL_UNPRICED_MELT_KEYS {
        let Some(melting) = crate::species::lookup(&SpeciesId::new(key))
            .and_then(|d| d.transitions)
            .and_then(|tr| tr.melting_k)
        else {
            continue;
        };
        let active = vessel.thermal_state.unpriced_melts.iter().any(|k| k == key);
        let solid_mol = solid(vessel, key);
        let liquid_mol = moles(vessel, key, &[Phase::Liquid]);
        if t >= melting && solid_mol > TRACE && !active {
            withdraw_any(vessel, key, solid_mol, &[Phase::Solid]);
            vessel.deposit(SpeciesId::new(key), Moles(solid_mol), Phase::Liquid);
            vessel.thermal_state.unpriced_melts.push(key.to_string());
            moved = true;
        } else if t < melting && liquid_mol > TRACE && active {
            withdraw_any(vessel, key, liquid_mol, &[Phase::Liquid]);
            vessel.deposit(SpeciesId::new(key), Moles(liquid_mol), Phase::Solid);
            vessel
                .thermal_state
                .unpriced_melts
                .retain(|existing| existing != key);
            moved = true;
        }
    }
    moved
}

/// Move dead-burned anhydrite out of the bulk aqueous inventory once water is
/// added, into an inert local solid reservoir. It remains in the mass/element
/// ledger and visible as a non-setting paste, but the ordinary soluble-salt
/// solver must not dissolve it and re-precipitate gypsum from it.
fn immobilize_dead_burned_anhydrite(vessel: &mut Vessel) -> bool {
    if !has_liquid_water(vessel) {
        return false;
    }
    let n = solid(vessel, "overburned_anhydrite");
    if n <= TRACE {
        return false;
    }
    withdraw_any(vessel, "overburned_anhydrite", n, &[Phase::Solid]);
    let mut region = crate::locality::LocalRegion::new(
        crate::locality::RegionKind::InertSolid,
        "dead-burned-anhydrite",
    );
    region.add_product(
        SpeciesId::new("overburned_anhydrite"),
        Moles(n),
        Phase::Solid,
    );
    crate::locality::add_region(vessel, region);
    true
}

/// Total over-burned dead-burned anhydrite inventory in bulk or local inert
/// solids, for state-driven observations.
pub fn overburned_anhydrite_moles(vessel: &Vessel) -> f64 {
    let bulk: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "overburned_anhydrite" && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    let local: f64 = vessel
        .local_regions
        .iter()
        .flat_map(|r| r.products.iter())
        .filter(|p| p.species.0 == "overburned_anhydrite" && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    bulk + local
}

/// Hydrogen peroxide in acidic solution with trace iron and ferrocyanide
/// slowly intensifies the green/blue hexacyanoferrate colour. This is a
/// bounded visual-oxidation teaching state (the trace colour change only);
/// no measured oxidation rate, peroxide consumption or new precipitate yield
/// is claimed.
pub fn peroxide_deepens_trace_hexacyanoferrate(
    vessel: &mut Vessel,
    events: &mut Vec<Event>,
) -> bool {
    if vessel.thermal_state.hexacyanoferrate_deepened {
        return false;
    }
    let peroxide = moles(vessel, "H2O2", &[Phase::Liquid, Phase::Aqueous]);
    if peroxide <= crate::OBSERVABLE_MOLES {
        return false;
    }
    let litres = vessel.liquid_volume().0;
    if litres <= 1e-9 {
        return false;
    }
    let blue = solid(vessel, "Prussian_blue");
    if blue <= TRACE {
        return false;
    }
    // Trace band: a dilute ash extract gives only a slight green colour;
    // concentrated Prussian-blue tests stay deep blue.
    let trace_blue = blue <= 1.0e-5;
    if !trace_blue {
        return false;
    }
    vessel.thermal_state.hexacyanoferrate_deepened = true;
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: "H₂O₂ slowly oxidises the trace ferrous/ferrocyanide species and deepens the green hexacyanoferrate colour".to_string(),
    });
    true
}

/// Stage most of the newly evolved CO2 from a sealed carbonate/weak-acid
/// mixture so its release into the headspace follows the bounded
/// temperature-dependent evolution clock instead of appearing all at once.
/// The gas remains owned matter in a local StagedGas region.
pub fn stage_carbonate_acid_gas(vessel: &mut Vessel, events: &mut [Event]) {
    if !matches!(vessel.headspace, crate::vessel::Headspace::Sealed { .. }) {
        return;
    }
    if vessel
        .local_regions
        .iter()
        .any(|r| r.kind == crate::locality::RegionKind::StagedGas)
    {
        return;
    }
    let carbonate_solid = solid(vessel, "CaCO3") + solid(vessel, "MgCO3");
    if carbonate_solid <= TRACE {
        return;
    }
    let weak_acid = ["CH3COO-", "CH3COOH", "citrate", "C6H5O7-3", "citric_acid"]
        .iter()
        .any(|key| dissolved(vessel, key) > TRACE);
    if !weak_acid {
        return;
    }
    let co2_gas = moles(vessel, "CO2", &[Phase::Gas]);
    if co2_gas <= crate::OBSERVABLE_MOLES {
        return;
    }
    // Keep a bounded immediate share at the mixing step; stage the rest.
    const STAGED_SHARE: f64 = 0.75;
    let staged = co2_gas * STAGED_SHARE;
    withdraw_any(vessel, "CO2", staged, &[Phase::Gas]);
    // The solver's "gas formed and remains" line should report only the
    // share that actually entered the headspace now; later GasProduced
    // clock events report the staged release, so the amounts add up.
    for event in events.iter_mut() {
        if let Event::GasContained {
            vessel: event_vessel,
            species,
            moles,
        } = event
        {
            if *event_vessel == vessel.id && species.0 == "CO2" {
                moles.0 = (moles.0 - staged).max(0.0);
            }
        }
    }
    let mut region = crate::locality::LocalRegion::new(
        crate::locality::RegionKind::StagedGas,
        "carbonate-acid-CO2",
    );
    region.add_product(SpeciesId::new("CO2"), Moles(staged), Phase::Gas);
    crate::locality::add_region(vessel, region);
    vessel.refresh_pressure();
}

/// Release staged carbonate/acid CO2 with a temperature-dependent bounded
/// classroom rate. Emits a GasProduced event carrying the released amount
/// and rate so warming acceleration is observable directly in the log.
fn release_staged_carbonate_gas(vessel: &mut Vessel, seconds: f64, events: &mut Vec<Event>) {
    if seconds <= 0.0 {
        return;
    }
    let temperature = vessel.temperature.0;
    let rate_scale = 2.0_f64.powf((temperature - 298.15) / CARBONATE_GAS_Q10_K);
    let k = rate_scale / CARBONATE_GAS_TAU_S;
    let fraction = (1.0 - (-k * seconds).exp()).clamp(0.0, 0.98);
    let mut released_total = 0.0;
    for region in &mut vessel.local_regions {
        if region.kind != crate::locality::RegionKind::StagedGas {
            continue;
        }
        for portion in &mut region.products {
            if portion.species.0 != "CO2" || portion.moles.0 <= TRACE {
                continue;
            }
            let take = portion.moles.0 * fraction;
            if take > 0.0 {
                portion.moles = Moles(portion.moles.0 - take);
                released_total += take;
            }
        }
        region.products.retain(|p| p.moles.0 > TRACE);
    }
    vessel
        .local_regions
        .retain(|r| r.kind != crate::locality::RegionKind::StagedGas || !r.products.is_empty());
    if released_total <= TRACE {
        return;
    }
    vessel.deposit(SpeciesId::new("CO2"), Moles(released_total), Phase::Gas);
    vessel.refresh_pressure();
    events.push(Event::GasProduced {
        vessel: vessel.id,
        reaction: "carbonate-acid-evolution".to_string(),
        species: SpeciesId::new("CO2"),
        moles: Moles(released_total),
        rate_moles_per_second: released_total / seconds,
    });
}

/// Bounded onset for halogenated-polymer dehydrohalogenation. The table is
/// the extension point: any C/H/Cl polymer species with a known formula gets
/// atom-balanced char + HCl + H2 bookkeeping; in the presence of Ca(OH)2 the
/// HCl is captured as CaCl2 + water. This is an editorial classroom threshold,
/// not a measured TGA onset or dehydrochlorination rate law.
pub const DEHYDROHALOGENATION_ROWS: &[(&str, f64)] = &[("PVC", 423.15)];
/// Default editorial onset for an automatically discovered solid C/H/Cl
/// polymer species that has no explicit row override.
pub const DEHYDROHALOGENATION_DEFAULT_ONSET_K: f64 = 423.15;

/// Whether a solid species formula is a C/H/Cl polymer-like unit eligible
/// for the generic dehydrohalogenation route. Any future chlorinated polymer
/// added as a species is picked up without a per-reaction branch; rows in
/// `DEHYDROHALOGENATION_ROWS` can override its onset.
fn dehydrohalogenation_onset(key: &str) -> Option<f64> {
    if let Some(&(_, onset)) = DEHYDROHALOGENATION_ROWS.iter().find(|(k, _)| *k == key) {
        return Some(onset);
    }
    let data = crate::species::lookup_key(key)?;
    if data.standard_phase != Phase::Solid {
        return None;
    }
    let formula = crate::stoich::parse_formula(data.formula).ok()?;
    let c = formula.counts.get("C").copied().unwrap_or(0.0);
    let h = formula.counts.get("H").copied().unwrap_or(0.0);
    let cl = formula.counts.get("Cl").copied().unwrap_or(0.0);
    let only_polymer_elements = formula
        .counts
        .keys()
        .all(|el| matches!(el.as_str(), "C" | "H" | "Cl"));
    (only_polymer_elements && c >= 2.0 && cl >= 1.0 && h >= cl)
        .then_some(DEHYDROHALOGENATION_DEFAULT_ONSET_K)
}

fn dehydrohalogenated_polymers(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut moved = false;
    let mut keys: Vec<String> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.moles.0 > TRACE)
        .map(|p| p.species.0.clone())
        .filter(|key| dehydrohalogenation_onset(key).is_some())
        .collect();
    keys.sort();
    keys.dedup();
    for polymer in keys {
        let Some(onset_k) = dehydrohalogenation_onset(&polymer) else {
            continue;
        };
        if vessel.temperature.0 < onset_k {
            continue;
        }
        let polymer_moles = solid(vessel, &polymer);
        if polymer_moles <= TRACE {
            continue;
        }
        let Some(data) = crate::species::lookup_key(&polymer) else {
            continue;
        };
        let Ok(formula) = crate::stoich::parse_formula(data.formula) else {
            continue;
        };
        let carbon_per_unit = formula.counts.get("C").copied().unwrap_or(0.0);
        let hydrogen_per_unit = formula.counts.get("H").copied().unwrap_or(0.0);
        let chlorine_per_unit = formula.counts.get("Cl").copied().unwrap_or(0.0);
        if carbon_per_unit <= 0.0
            || chlorine_per_unit <= 0.0
            || hydrogen_per_unit < chlorine_per_unit
        {
            continue;
        }
        let hcl = polymer_moles * chlorine_per_unit;
        let h2 = polymer_moles * (hydrogen_per_unit - chlorine_per_unit) / 2.0;
        let carbon = polymer_moles * carbon_per_unit;
        let caoh2 = moles(
            vessel,
            "Ca(OH)2",
            &[Phase::Solid, Phase::Liquid, Phase::Aqueous],
        );
        let captured = (hcl / 2.0).min(caoh2);
        withdraw_any(vessel, &polymer, polymer_moles, &[Phase::Solid]);
        vessel.deposit(SpeciesId::new("C"), Moles(carbon), Phase::Solid);
        if captured > TRACE {
            let got = withdraw_any(
                vessel,
                "Ca(OH)2",
                captured,
                &[Phase::Solid, Phase::Liquid, Phase::Aqueous],
            );
            vessel.deposit(SpeciesId::new("CaCl2"), Moles(got), Phase::Solid);
            let water = 2.0 * got;
            if vessel.temperature.0 >= 373.15 {
                release_thermal_gas(vessel, "water", water, events);
            } else {
                vessel.deposit(SpeciesId::new("water"), Moles(water), Phase::Liquid);
            }
            if polymer == "PVC" {
                event_reaction(
                    vessel,
                    events,
                    "2 (C2H3Cl)n + Ca(OH)2 → 4n C + CaCl2 + 2n H2O + 2n H2",
                );
            } else {
                event_reaction(
                    vessel,
                    events,
                    &format!(
                        "chlorinated polymer {}n + Ca(OH)2 → carbon char + CaCl2 + H2O + H2",
                        data.formula
                    ),
                );
            }
        }
        let remaining_hcl = (hcl - 2.0 * captured).max(0.0);
        if remaining_hcl > TRACE {
            release_thermal_gas(vessel, "HCl", remaining_hcl, events);
            if polymer == "PVC" {
                event_reaction(vessel, events, "(C2H3Cl)n → 2n C + n HCl + n H2");
            } else {
                event_reaction(
                    vessel,
                    events,
                    &format!("{}n → carbon char + HCl + H2", data.formula),
                );
            }
        } else if captured <= TRACE {
            if polymer == "PVC" {
                event_reaction(vessel, events, "(C2H3Cl)n → 2n C + n HCl + n H2");
            } else {
                event_reaction(
                    vessel,
                    events,
                    &format!("{}n → carbon char + HCl + H2", data.formula),
                );
            }
        }
        if h2 > TRACE {
            release_thermal_gas(vessel, "H2", h2, events);
        }
        moved = true;
    }
    moved
}

/// Main pre-aqueous transform pass. Returns true when anything moved so the
/// curated solver can iterate to completion.
pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut moved = false;
    moved |= update_unpriced_melts(vessel, events);
    moved |= immobilize_dead_burned_anhydrite(vessel);
    if vessel.heat_input.is_some()
        && dissolved(vessel, "Cl-") + dissolved(vessel, "HCl") > TRACE
        && (dissolved(vessel, "Mn+2") > TRACE
            || dissolved(vessel, "MnO4-") > TRACE
            || solid(vessel, "KMnO4") > TRACE)
    {
        vessel.thermal_state.manganese_chloride_heated = true;
    }
    moved |= permanganate_peroxide_neutral(vessel, events);
    moved |= permanganate_sucrose(vessel, events);
    moved |= permanganate_decomposition(vessel, events);
    moved |= ammonium_chloride_open_sublimation(vessel, events);
    moved |= bisulfate_copper_fusion(vessel, events);
    moved |= anthocyanin_so2_bleach(vessel, events);
    moved |= cuo_ethanol_reduction(vessel, events);
    moved |= calcium_sulfate_dehydration(vessel, events);
    moved |= sucrose_pyrolysis(vessel, events);
    moved |= dry_carbohydrate_char(vessel, events);
    moved |= dehydrohalogenated_polymers(vessel, events);
    moved |= protein_thermal_and_alkali(vessel, events);
    moved |= boiling_temporary_hardness(vessel, events);
    moved |= carbonic_acid_thermal_degas(vessel, events);
    moved |= basic_copper_carbonate(vessel, events);
    moved |= sucrose_acid_inversion(vessel, events);
    moved |= starch_acid_hydrolysis(vessel, events);
    moved |= hot_water_starch_dispersion(vessel, events);
    // A match held to plain white crystalline sugar without an ash/alkali
    // charring catalyst does not catch: record the barrier state and leave
    // the raw sugar untouched for the ignition-absence path.
    if vessel.ignition
        && !vessel.thermal_state.sugar_ignition_barrier
        && solid(vessel, "sucrose") > TRACE
        && crate::material::charring_catalyst_fraction(vessel).is_none()
        && !strong_oxidizer_beside_sucrose(vessel)
        && solid(vessel, "caramel") <= TRACE
        && solid(vessel, "C") <= TRACE
    {
        vessel.thermal_state.sugar_ignition_barrier = true;
        moved = true;
    }
    // Baked bread's starch is already gelatinised in the loaf; mark the
    // bread-attributed starch pool so the measured wheat gelatinised row is
    // selected at body-warm kitchen temperature.
    let bread_starch: f64 = vessel
        .lots
        .iter()
        .filter(|lot| {
            lot.species.0 == "starch" && lot.source.as_deref() == Some("material recipe food/bread")
        })
        .map(|lot| lot.moles.0)
        .sum();
    if bread_starch > TRACE && vessel.starch_gelatinised_moles.unwrap_or(0.0) < bread_starch {
        vessel.starch_gelatinised_moles = Some(bread_starch);
        moved = true;
    }
    // Remember that a hot starch-iodine dispersion has been heat-bleached so
    // a later cooling can show the returning blue front.
    if vessel.temperature.0 >= 356.0
        && has_liquid_water(vessel)
        && moles(vessel, "starch", &[Phase::Solid, Phase::Aqueous]) > TRACE
        && dissolved(vessel, "I2") > TRACE
        && (dissolved(vessel, "I-") + dissolved(vessel, "KI")) > TRACE
        && !vessel.thermal_state.starch_iodine_heat_bleached
    {
        vessel.thermal_state.starch_iodine_heat_bleached = true;
        moved = true;
    }
    moved
}

/// Whether the pre-aqueous thermal pass has anything to do; used to keep the
/// curated route eligibility aligned with the transformations above.
pub fn fires(vessel: &Vessel) -> bool {
    let t = vessel.temperature.0;
    let has = |key: &str, phases: &[Phase]| moles(vessel, key, phases) > TRACE;
    let liquid = has_liquid_water(vessel);
    (liquid
        && has("MnO4-", &[Phase::Aqueous, Phase::Liquid])
        && (has("H2O2", &[Phase::Liquid, Phase::Aqueous])
            || peroxide_bleach_available(vessel) > TRACE))
        || (liquid
            && has("sucrose", &[Phase::Aqueous, Phase::Liquid])
            && (has("MnO4-", &[Phase::Aqueous, Phase::Liquid]) || has("KMnO4", &[Phase::Solid])))
        || (t >= 523.15 && has("KMnO4", &[Phase::Solid]))
        || (450.0..610.95).contains(&t) && has("NH4Cl", &[Phase::Solid])
        || (t >= 455.0
            && has("NaHSO4", &[Phase::Solid, Phase::Liquid])
            && has("Cu", &[Phase::Solid]))
        || (liquid
            && has("anthocyanin", &[Phase::Aqueous, Phase::Liquid])
            && (has("SO2", &[Phase::Aqueous, Phase::Gas])
                || has("HSO3-", &[Phase::Aqueous, Phase::Liquid])
                || has("SO3-2", &[Phase::Aqueous, Phase::Liquid])))
        || (t >= 330.0
            && has("CuO", &[Phase::Solid])
            && has("ethanol", &[Phase::Liquid, Phase::Aqueous]))
        || (t >= 373.15 && has("gypsum", &[Phase::Solid]))
        || (t >= 450.0 && has("sucrose", &[Phase::Solid]))
        || (t >= 650.0 && has("caramel", &[Phase::Liquid]))
        || (t >= 423.15 && has("PVC", &[Phase::Solid]))
        || (t >= 473.15 && (has("starch", &[Phase::Solid]) || has("citric_acid", &[Phase::Solid])))
        || vessel
            .unresolved_materials
            .iter()
            .any(|p| matches!(p.recipe_id.as_str(), "food/egg-white" | "food/albumin"))
        || (t >= 372.0 && liquid && has("Ca+2", &[Phase::Aqueous]))
        || (t >= 333.15
            && liquid
            && (has("CO2(aq)", &[Phase::Aqueous, Phase::Liquid])
                || has("H2CO3", &[Phase::Aqueous, Phase::Liquid])
                || (has("HCO3-", &[Phase::Aqueous, Phase::Liquid])
                    && !has("CO3-2", &[Phase::Aqueous, Phase::Liquid])
                    && !has("CaCO3", &[Phase::Solid])
                    && !has("Na2CO3", &[Phase::Solid])
                    && !has("K2CO3", &[Phase::Solid])
                    && !has("NaHCO3", &[Phase::Solid]))))
        || (liquid
            && has("Cu+2", &[Phase::Aqueous])
            && (has("CO3-2", &[Phase::Aqueous]) || has("HCO3-", &[Phase::Aqueous])))
        || (t >= 350.0 && liquid && has("sucrose", &[Phase::Aqueous, Phase::Liquid]))
        || (t >= 350.0
            && liquid
            && (has("starch", &[Phase::Solid]) || has("starch", &[Phase::Aqueous])))
        || (t >= 358.15 && liquid && has("starch", &[Phase::Solid]))
        || (vessel.ignition && has("sucrose", &[Phase::Solid]))
        || vessel.lots.iter().any(|lot| {
            lot.species.0 == "starch"
                && lot.source.as_deref() == Some("material recipe food/bread")
                && lot.moles.0 > TRACE
        })
        || (t >= 356.0
            && liquid
            && has("starch", &[Phase::Solid, Phase::Aqueous])
            && has("I2", &[Phase::Aqueous])
            && (has("I-", &[Phase::Aqueous]) || has("KI", &[Phase::Aqueous])))
        || (t >= DEAD_BURN_ANHYDRITE_K && has("CaSO4", &[Phase::Solid]))
        || (liquid && has("overburned_anhydrite", &[Phase::Solid]))
        || EDITORIAL_UNPRICED_MELT_KEYS.iter().any(|key| {
            let Some(melting) = crate::species::lookup(&SpeciesId::new(key))
                .and_then(|d| d.transitions)
                .and_then(|tr| tr.melting_k)
            else {
                return false;
            };
            let active = vessel.thermal_state.unpriced_melts.iter().any(|k| k == key);
            (t >= melting && has(key, &[Phase::Solid]) && !active)
                || (t < melting && has(key, &[Phase::Liquid]) && active)
        })
}

/// Time-driven progress of plaster/lime paste setting and the reversible
/// starch-iodine thermal state. Called from the shared clock after the
/// ordinary physics clocks.
pub fn advance_time(vessel: &mut Vessel, seconds: f64, events: &mut Vec<Event>) {
    if seconds <= 0.0 || !seconds.is_finite() {
        return;
    }
    release_staged_carbonate_gas(vessel, seconds, events);
    // Gypsum paste: a little water with solid gypsum/bassanite. Setting is
    // an editorial classroom timescale (15 s) so a lesson can watch paste
    // thicken and then harden without claiming measured kinetics.
    let gypsum_mass: f64 =
        (solid(vessel, "gypsum") * 172.171) + (solid(vessel, "bassanite") * 145.148);
    let water_ml =
        moles(vessel, "water", &[Phase::Liquid]) * crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
    let paste = gypsum_mass > 0.0 && water_ml > 0.0 && water_ml <= 1.2 * gypsum_mass;
    if paste {
        if !vessel.thermal_state.gypsum_paste_mixed {
            vessel.thermal_state.gypsum_paste_mixed = true;
            vessel.thermal_state.gypsum_paste_seconds = 0.0;
        }
        let before = vessel.thermal_state.gypsum_paste_seconds;
        vessel.thermal_state.gypsum_paste_seconds += seconds;
        if before < 15.0 && vessel.thermal_state.gypsum_paste_seconds >= 15.0 {
            event_reaction(
                vessel,
                events,
                "plaster paste sets into a completely hard solid (bounded 15 s teaching timescale)",
            );
        }
    } else if !paste {
        vessel.thermal_state.gypsum_paste_mixed = false;
        vessel.thermal_state.gypsum_paste_seconds = 0.0;
    }
    // Slaked lime paste with little water hardens over an editorial
    // classroom timescale (1 h) by carbonation/hydration; the ledger still
    // shows the absorbed CO2 and chalk, but the mechanical state becomes
    // a hard solid rather than a loose suspension.
    let lime_mass = solid(vessel, "Ca(OH)2") * 74.093;
    let lime_paste = lime_mass > 0.0 && water_ml > 0.0 && water_ml <= 1.0 * lime_mass;
    if lime_paste {
        let before = vessel.thermal_state.lime_paste_seconds;
        vessel.thermal_state.lime_paste_seconds += seconds;
        if before < 3600.0 && vessel.thermal_state.lime_paste_seconds >= 3600.0 {
            event_reaction(
                vessel,
                events,
                "slaked-lime paste carbonates and sets hard as mortar (bounded 1 h teaching timescale)",
            );
        }
    }
    // Iodine-starch heat bleaching memory: mark when the hot dispersion has
    // been observed above the reversible dissociation range; cooling below
    // 45 °C fronts the blue back.
    if has_liquid_water(vessel)
        && moles(vessel, "starch", &[Phase::Solid, Phase::Aqueous]) > TRACE
        && dissolved(vessel, "I2") > TRACE
        && (dissolved(vessel, "I-") + dissolved(vessel, "KI")) > TRACE
        && vessel.temperature.0 >= 356.0
    {
        vessel.thermal_state.starch_iodine_heat_bleached = true;
    }
}

/// Whether this vessel's starch-iodine blue is currently heat-dissociated.
pub fn starch_iodine_hot_bleached(vessel: &Vessel) -> bool {
    vessel.temperature.0 >= 356.0
        && moles(vessel, "starch", &[Phase::Solid, Phase::Aqueous]) > TRACE
        && dissolved(vessel, "I2") > TRACE
        && (dissolved(vessel, "I-") + dissolved(vessel, "KI")) > TRACE
}

/// Whether the vessel's starch-iodine complex has cooled back into the
/// returning-blue front after a hot bleaching.
pub fn starch_iodine_cooling_front(vessel: &Vessel) -> bool {
    vessel.thermal_state.starch_iodine_heat_bleached
        && vessel.temperature.0 < 318.0
        && !starch_iodine_hot_bleached(vessel)
        && moles(vessel, "starch", &[Phase::Solid, Phase::Aqueous]) > TRACE
        && dissolved(vessel, "I2") > TRACE
        && (dissolved(vessel, "I-") + dissolved(vessel, "KI")) > TRACE
}

/// Mechanical/thermal states exposed for state-driven look clauses.
pub fn gypsum_paste_hardened(vessel: &Vessel) -> bool {
    vessel.thermal_state.gypsum_paste_mixed && vessel.thermal_state.gypsum_paste_seconds >= 15.0
}

pub fn gypsum_paste_thick(vessel: &Vessel) -> bool {
    vessel.thermal_state.gypsum_paste_mixed && vessel.thermal_state.gypsum_paste_seconds < 15.0
}

pub fn lime_paste_hardened(vessel: &Vessel) -> bool {
    vessel.thermal_state.lime_paste_seconds >= 3600.0
}

pub fn protein_charred(vessel: &Vessel) -> bool {
    vessel.thermal_state.protein_charred_fraction >= 1.0
}
