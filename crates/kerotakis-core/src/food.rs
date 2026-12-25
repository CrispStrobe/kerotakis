//! Bounded corpus B household/food material chemistry and functional roles.
//!
//! Everything here reads vessel composition, phases, temperature and declared
//! material roles. No rule names an experiment or a script, and no rule
//! invents a measured quantity where a teaching constant is all that exists:
//! each threshold or yield is marked EDITORIAL in its own comment.

use serde::{Deserialize, Serialize};

use crate::material::{self, MaterialBasis, MaterialRole};
use crate::ops::Event;
use crate::phrase::Phrase;
use crate::species::{self, Phase};
use crate::units::Moles;
use crate::vessel::Vessel;
use crate::SpeciesId;

const TRACE: f64 = 1e-12;

/// Per-vessel bounded food/biopolymer history. Default is omitted from
/// serialisation so existing snapshots keep their exact shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct FoodState {
    /// Fraction of a wheat dough's volume lifted by trapped leavening gas.
    #[serde(default)]
    pub dough_rise_fraction: f64,
    /// Time (vessel elapsed seconds) at which a luminol glow was first
    /// observed in this vessel; the fade clock starts here.
    #[serde(default)]
    pub glow_started_at: Option<f64>,
    /// True once carbonate-dissolved Prussian blue has been re-acidified.
    #[serde(default)]
    pub prussian_blue_redissolved: bool,
    /// Whether solid Prussian blue has ever been observed in this vessel, so
    /// a later re-formation is genuinely a re-formation.
    #[serde(default)]
    pub prussian_blue_had_solid: bool,
    /// The Prussian blue solid was actually absent after an intervening step
    /// (for example carbonate discharge), so a later precipitation re-forms it.
    #[serde(default)]
    pub prussian_blue_discharged: bool,
    /// A dry ammonium-chloride/slaked-lime mixture has already released its
    /// bounded contact-surface ammonia; repeated equilibria do not keep
    /// converting the remaining solids without heat or added water.
    #[serde(default)]
    pub dry_ammonia_mixed: bool,
    /// Vessel elapsed time when the peptide/alkali/copper biuret state was
    /// first present, so the violet colour can deepen gradually.
    #[serde(default)]
    pub biuret_started_at: Option<f64>,
}

impl FoodState {
    pub fn is_default(&self) -> bool {
        self.dough_rise_fraction == 0.0
            && self.glow_started_at.is_none()
            && !self.prussian_blue_redissolved
            && !self.prussian_blue_had_solid
            && !self.prussian_blue_discharged
            && !self.dry_ammonia_mixed
            && self.biuret_started_at.is_none()
    }
}

fn solid(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

fn aqueous(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum()
}

fn withdraw(vessel: &mut Vessel, key: &str, amount: f64, phases: &[Phase]) -> f64 {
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
    vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > TRACE)
}

fn emit_gas(vessel: &mut Vessel, species: &str, moles: f64, events: &mut Vec<Event>) {
    if moles <= TRACE {
        return;
    }
    crate::gas_boundary::release(vessel, SpeciesId::new(species), Moles(moles), events);
}

fn reaction(vessel: &Vessel, events: &mut Vec<Event>, equation: &str) {
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: equation.to_string(),
    });
}

/// Whether the dry/solid household reactions in this module have work to do.
pub fn solid_chemistry_fires(vessel: &Vessel) -> bool {
    let dry_ammonia = dry_ammonia_ready(vessel);
    dry_ammonia || hot_dry_hartshorn(vessel) > TRACE
}

/// Hartshorn hot enough to come apart as a solid. Water dissolves it first,
/// and what then leaves is the solution's to say.
fn hot_dry_hartshorn(vessel: &Vessel) -> f64 {
    if vessel.temperature.0 < HARTSHORN_DECOMPOSITION_K || has_liquid_water(vessel) {
        return 0.0;
    }
    solid(vessel, "(NH4)2CO3")
}

/// The dry mixture only releases its surface-contact share once the tube is
/// closed over a headspace so the evolved ammonia is not simply lost to the
/// room while the solids are still being added. A vessel with liquid water
/// uses the ordinary aqueous ammonium/calcium equilibrium instead.
fn dry_ammonia_ready(vessel: &Vessel) -> bool {
    solid(vessel, "NH4Cl") > TRACE
        && solid(vessel, "Ca(OH)2") > TRACE
        && !has_liquid_water(vessel)
        && vessel.owns_headspace_gas()
        && !vessel.food_state.dry_ammonia_mixed
}

/// Editorial share of a dry ammonium-chloride/slaked-lime charge converted on
/// brief room-temperature mixing without added water or heat. The reaction is
/// contact- and moisture-limited on a real bench rather than an instantaneous
/// full solid-state conversion; bounding the dry step keeps a sealed school
/// tube below its pressure limit while still giving enough ammonia for the
/// waft and damp-litmus test. Wet mixtures are owned by aqueous speciation.
pub const DRY_AMMONIA_SURFACE_FRACTION: f64 = 0.10;

/// Hartshorn decomposes completely near 60 °C; an editorial classroom onset
/// used to distinguish it from ammonium chloride's much higher dissociation
/// point, not a measured thermochemical decomposition temperature.
pub const HARTSHORN_DECOMPOSITION_K: f64 = 333.15;

/// Bounded solid-state and thermal household-material reactions:
/// * 2 NH4Cl(s) + Ca(OH)2(s) -> CaCl2(s) + 2 NH3(g) + 2 H2O(l)
///   (the dry mixture releases ammonia without added water);
/// * (NH4)2CO3(s) -> 2 NH3(g) + CO2(g) + H2O(g) above the editorial
///   hartshorn decomposition onset.
pub fn apply_solid_chemistry(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let mut moved = false;

    if dry_ammonia_ready(vessel) {
        let nh4cl = solid(vessel, "NH4Cl");
        let lime = solid(vessel, "Ca(OH)2");
        let full_extent = (nh4cl / 2.0).min(lime);
        let extent = full_extent * DRY_AMMONIA_SURFACE_FRACTION;
        if extent > TRACE {
            withdraw(vessel, "NH4Cl", 2.0 * extent, &[Phase::Solid]);
            withdraw(vessel, "Ca(OH)2", extent, &[Phase::Solid]);
            vessel.deposit(SpeciesId::new("CaCl2"), Moles(extent), Phase::Solid);
            // The small amount of generated water wets the dry solid surface
            // rather than becoming a bulk aqueous compartment; keeping it in
            // a local deposit zone conserves it without asking the aqueous
            // solver to characterise a concentrated trace droplet.
            let mut water_zone = crate::locality::LocalRegion::new(
                crate::locality::RegionKind::DepositZone,
                "reaction-water",
            );
            water_zone.add_product(SpeciesId::new("water"), Moles(2.0 * extent), Phase::Liquid);
            crate::locality::add_region(vessel, water_zone);
            emit_gas(vessel, "NH3", 2.0 * extent, events);
            vessel.food_state.dry_ammonia_mixed = true;
            reaction(
                vessel,
                events,
                "2 NH₄Cl(s) + Ca(OH)₂(s) → CaCl₂(s) + 2 NH₃↑ + 2 H₂O",
            );
            moved = true;
        }
    }

    let hartshorn = hot_dry_hartshorn(vessel);
    if hartshorn > TRACE {
        withdraw(vessel, "(NH4)2CO3", hartshorn, &[Phase::Solid]);
        emit_gas(vessel, "NH3", 2.0 * hartshorn, events);
        emit_gas(vessel, "CO2", hartshorn, events);
        emit_gas(vessel, "water", hartshorn, events);
        reaction(
            vessel,
            events,
            "(NH₄)₂CO₃(s) →Δ 2 NH₃↑ + CO₂↑ + H₂O↑ (no solid residue)",
        );
        moved = true;
    }

    moved
}

/// Re-form Prussian blue when carbonate-dissolved ferrocyanide/iron(III)
/// meets a genuinely acidic characterised solution after a solve.
///
/// This is deliberately post-solve: the acidification step updates the
/// solution pH, and the pre-aqueous curated pass therefore sees the old
/// basic pH. Bounded textbook stoichiometry 4 Fe3+ + 3 Fe(CN)6^4- ->
/// Fe4[Fe(CN)6]3; no rate or heat is claimed.
pub fn precipitate_prussian_blue_from_solution(
    vessel: &mut Vessel,
    events: &mut Vec<Event>,
) -> bool {
    let ph = vessel
        .solution
        .as_ref()
        .filter(|s| s.scope == crate::vessel::SolutionScope::Complete && s.ph.is_finite())
        .map(|s| s.ph);
    let Some(ph) = ph else {
        return false;
    };
    if ph > 6.0 {
        return false;
    }
    let existing_blue: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "Prussian_blue" && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    if existing_blue > crate::OBSERVABLE_MOLES {
        return false;
    }
    let fe3 = aqueous(vessel, "Fe+3");
    let ferro = aqueous(vessel, "Fe(CN)6-4");
    let extent = (fe3 / 4.0).min(ferro / 3.0);
    if extent <= TRACE {
        return false;
    }
    withdraw(
        vessel,
        "Fe+3",
        4.0 * extent,
        &[Phase::Aqueous, Phase::Liquid],
    );
    withdraw(
        vessel,
        "Fe(CN)6-4",
        3.0 * extent,
        &[Phase::Aqueous, Phase::Liquid],
    );
    vessel.deposit(SpeciesId::new("Prussian_blue"), Moles(extent), Phase::Solid);
    let reformed = vessel.food_state.prussian_blue_discharged;
    if reformed {
        vessel.food_state.prussian_blue_redissolved = true;
        vessel.food_state.prussian_blue_discharged = false;
    }
    reaction(
        vessel,
        events,
        if reformed {
            "4 Fe³⁺(aq) + 3 [Fe(CN)₆]⁴⁻(aq) → Fe₄[Fe(CN)₆]₃↓ (Prussian blue re-forms)"
        } else {
            "4 Fe³⁺(aq) + 3 [Fe(CN)₆]⁴⁻(aq) → Fe₄[Fe(CN)₆]₃↓ (Prussian blue)"
        },
    );
    true
}

/// Occurrence of dissolved iron(III) and citrate in a characterised acidic
/// solution. The solver already forms Fe(Citrate)/FeH(Citrate)+; this
/// observable names the complex for the eye and inventory narrative without
/// inventing a new equilibrium constant.
pub fn iron_citrate_complex_present(vessel: &Vessel) -> bool {
    let has_solver_complex = vessel.solution.as_ref().is_some_and(|s| {
        s.species.iter().any(|sp| {
            sp.molality > 1e-9 && matches!(sp.name.as_str(), "Fe(Citrate)" | "FeH(Citrate)+")
        })
    });
    if has_solver_complex {
        return true;
    }
    let fe = aqueous(vessel, "Fe+3");
    let citrate = aqueous(vessel, "C6H5O7-3")
        + aqueous(vessel, "citric_acid")
        + vessel
            .contents
            .iter()
            .filter(|p| {
                matches!(p.phase, Phase::Aqueous | Phase::Liquid) && p.species.0.contains("Citrate")
            })
            .map(|p| p.moles.0)
            .sum::<f64>();
    fe > crate::OBSERVABLE_MOLES && citrate > crate::OBSERVABLE_MOLES
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiquidColourTraceObservation {
    pub recipe_id: String,
    pub srgb: [u8; 3],
    /// 0..=1 strength relative to the recipe's declared saturation
    /// concentration.
    pub strength: f64,
    /// True when the material has been diluted below its full-strength
    /// appearance.
    pub diluted: bool,
}

/// Unresolved liquid colour trace contribution, read from recipe roles and
/// concentration in the vessel's liquid volume.
pub fn liquid_colour_trace(vessel: &Vessel) -> Option<LiquidColourTraceObservation> {
    let litres = (vessel.liquid_volume().0
        + material::homogeneous_unresolved_liquid_volume_l(vessel))
    .max(1e-9);
    let mut best: Option<LiquidColourTraceObservation> = None;
    for portion in &vessel.unresolved_materials {
        let Some(recipe) = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        else {
            continue;
        };
        let Some((srgb, saturation)) = recipe.roles.iter().find_map(|role| match role {
            MaterialRole::LiquidColourTrace {
                srgb,
                saturation_g_per_litre,
            } if *saturation_g_per_litre > 0.0 => Some((*srgb, *saturation_g_per_litre)),
            _ => None,
        }) else {
            continue;
        };
        let mass_g = match portion.basis {
            MaterialBasis::MassFraction => portion.amount,
            MaterialBasis::VolumeFraction => recipe
                .bulk_density
                .as_ref()
                .map(|d| portion.amount * d.value)
                .unwrap_or(0.0),
            MaterialBasis::MoleFraction => 0.0,
        };
        let strength = (mass_g / litres / saturation).clamp(0.0, 1.0);
        if strength <= 0.0 {
            continue;
        }
        let diluted = portion.amount < recipe.unresolved_fraction.map_or(0.0, |f| f.lower)
            || mass_g / litres < saturation;
        let candidate = LiquidColourTraceObservation {
            recipe_id: recipe.id,
            srgb,
            strength,
            diluted,
        };
        if best
            .as_ref()
            .is_none_or(|seen| candidate.strength > seen.strength)
        {
            best = Some(candidate);
        }
    }
    best
}

/// Colour word override for a trace-coloured liquid.
pub fn liquid_colour_word(vessel: &Vessel) -> Option<&'static str> {
    liquid_colour_trace(vessel).map(|trace| {
        let (r, g, b) = (
            trace.srgb[0] as f64,
            trace.srgb[1] as f64,
            trace.srgb[2] as f64,
        );
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        if trace.strength < 0.35 || max - min < 12.0 {
            "colourless"
        } else {
            "brown"
        }
    })
}

/// Shelf-life/stabilisation clauses for an anthocyanin indicator role.
pub fn anthocyanin_clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let role = vessel.unresolved_materials.iter().find_map(|portion| {
        let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
        recipe.roles.iter().find_map(|role| match role {
            MaterialRole::AnthocyaninShelfLife {
                shelf_life_days,
                alcohol_extension_factor,
            } if portion.amount > 0.0 => Some((*shelf_life_days, *alcohol_extension_factor)),
            _ => None,
        })
    });
    let Some((base_days, factor)) = role else {
        return out;
    };
    let litres = vessel.liquid_volume().0.max(1e-12);
    let ethanol_litres: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "ethanol" && matches!(p.phase, Phase::Liquid | Phase::Aqueous))
        .filter_map(|p| {
            species::lookup(&p.species).map(|d| p.moles.0 * d.molar_mass / d.density / 1000.0)
        })
        .sum();
    let ethanol_fraction = (ethanol_litres / litres).clamp(0.0, 1.0);
    // A few percent alcohol is already enough to matter for this bounded
    // classroom role; threshold is editorial, not a preservative limit.
    if ethanol_fraction >= 0.02 {
        let extended = base_days * factor;
        out.push(Phrase::new(
            "look.anthocyanin-alcohol-stabilised",
            "the added alcohol stabilises the anthocyanin indicator and extends its shelf life from about {base} days to about {extended} days",
            vec![
                ("base".to_string(), crate::phrase::Slot::number(format!("{base_days:.0}"))),
                (
                    "extended".to_string(),
                    crate::phrase::Slot::number(format!("{extended:.0}")),
                ),
            ],
        ));
    } else {
        out.push(Phrase::new(
            "look.anthocyanin-unstabilised",
            "without alcohol the anthocyanin indicator is fresh but will slowly fade over about {base} days",
            vec![("base".to_string(), crate::phrase::Slot::number(format!("{base_days:.0}")))],
        ));
    }
    out
}

/// Generic material-state observation clauses for food/biopolymer/vessel
/// chemistry that are not tied to a single lifetime event.
pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    if iron_citrate_complex_present(vessel) && has_liquid(vessel) {
        out.push(Phrase::bare(
            "look.iron-citrate-complex",
            "the yellow colour comes from a dissolved iron(III)-citrate complex",
        ));
    }
    if vessel.food_state.prussian_blue_redissolved
        && vessel.contents.iter().any(|p| {
            p.species.0 == "Prussian_blue"
                && p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
        })
    {
        out.push(Phrase::bare(
            "look.prussian-blue-reformed-green-to-blue",
            "the pale yellow solution turns green first and then blue again as the Prussian blue precipitate re-forms",
        ));
    }
    if let Some(trace) = liquid_colour_trace(vessel) {
        if has_liquid(vessel) {
            if trace.diluted {
                out.push(Phrase::bare(
                    "look.cola-diluted-weak-brown",
                    "the diluted cola has only a weak brown colour",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.cola-brown",
                    "the cola is a dark brown colour",
                ));
            }
        }
    }
    out.extend(anthocyanin_clauses(vessel));
    if has_liquid(vessel) && sequestered_hardness_moles(vessel) > crate::OBSERVABLE_MOLES {
        out.push(Phrase::bare(
            "look.hard-water-builder-lather",
            "the builder sequesters the calcium hardness, so the detergent lathers strongly in the hard water without forming soap scum or a chalk precipitate",
        ));
    }
    if has_liquid(vessel) && vessel.soap_scum.is_some() {
        out.push(Phrase::bare(
            "look.soap-scum-hard-water",
            "a curdled soap-scum aggregate forms from the calcium and magnesium hardness in the water and suppresses the lather",
        ));
    }
    out.extend(crate::biopolymer::clauses(vessel));
    out
}

fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-9
}

/// Update bounded food state after a step's events.
pub fn after_step(vessel: &mut Vessel, events: &[Event]) {
    crate::biopolymer::record_leavening(vessel, events);
    let blue_now = vessel.contents.iter().any(|p| {
        p.species.0 == "Prussian_blue"
            && p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
    });
    if blue_now {
        vessel.food_state.prussian_blue_had_solid = true;
    } else if vessel.food_state.prussian_blue_had_solid {
        vessel.food_state.prussian_blue_discharged = true;
    }
    if vessel.food_state.biuret_started_at.is_none() && crate::biuret::has_complex_state(vessel) {
        vessel.food_state.biuret_started_at = Some(vessel.elapsed_seconds);
    }
    if vessel.food_state.biuret_started_at.is_some() && !crate::biuret::has_complex_state(vessel) {
        vessel.food_state.biuret_started_at = None;
    }
}

/// Available peroxide equivalents from a declared peroxide-bleach material
/// role, minus any already spent on the generic thermal/permanganate route.
pub fn peroxide_bleach_available(vessel: &Vessel) -> f64 {
    let total = vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
            recipe.roles.iter().find_map(|role| match role {
                MaterialRole::PeroxideBleachEquivalent {
                    moles_h2o2_per_gram,
                } => Some((*moles_h2o2_per_gram * portion.amount).max(0.0)),
                _ => None,
            })
        })
        .sum::<f64>();
    (total - vessel.thermal_state.peroxide_bleach_used_mol).max(0.0)
}

/// Sum of declared calcium-sequestration capacity (mol Ca) still present in
/// active hard-water builder materials.
pub fn hardness_sequestration_capacity(vessel: &Vessel) -> f64 {
    vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
            recipe.roles.iter().find_map(|role| match role {
                MaterialRole::HardWaterSequestrant {
                    moles_calcium_per_gram,
                } => Some((*moles_calcium_per_gram * portion.amount).max(0.0)),
                _ => None,
            })
        })
        .sum()
}

fn sequestered_hardness_moles(vessel: &Vessel) -> f64 {
    vessel
        .local_regions
        .iter()
        .filter(|region| {
            region.kind == crate::locality::RegionKind::DepositZone
                && region.label == "sequestered-hardness"
        })
        .flat_map(|region| region.products.iter())
        .filter(|p| matches!(p.species.0.as_str(), "CaCO3" | "MgCO3") && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

/// Hide hardness carbonate that a builder has sequestered instead of leaving
/// it as a visible chalk precipitate. The carbonate mass and elements remain
/// owned in a local deposit zone (so conservation, ledger and order tests are
/// unchanged); only the bulk contents, appearance and precipitate narration
/// see the softened water. Returns the moles of carbonate moved this step.
pub fn sequester_hardness_after_solve(vessel: &mut Vessel, events: &mut Vec<Event>) -> f64 {
    let capacity = hardness_sequestration_capacity(vessel);
    if capacity <= TRACE {
        return 0.0;
    }
    let already = sequestered_hardness_moles(vessel);
    let available = (capacity - already).max(0.0);
    if available <= TRACE {
        return 0.0;
    }
    let total_chalk: f64 = ["CaCO3", "MgCO3"]
        .iter()
        .map(|key| solid(vessel, key))
        .sum();
    if total_chalk <= TRACE {
        return 0.0;
    }
    let moved = total_chalk.min(available);
    if moved <= TRACE {
        return 0.0;
    }
    let mut remaining = moved;
    let mut zone = crate::locality::LocalRegion::new(
        crate::locality::RegionKind::DepositZone,
        "sequestered-hardness",
    );
    for key in ["CaCO3", "MgCO3"] {
        if remaining <= TRACE {
            break;
        }
        let take = solid(vessel, key).min(remaining);
        if take <= TRACE {
            continue;
        }
        let id = SpeciesId::new(key);
        let removed = vessel.withdraw_phase(&id, Moles(take), Phase::Solid).0;
        if removed > TRACE {
            zone.add_product(id, Moles(removed), Phase::Solid);
            remaining -= removed;
        }
    }
    let actually_moved = moved - remaining;
    if actually_moved <= TRACE {
        return 0.0;
    }
    crate::locality::add_region(vessel, zone);
    if actually_moved >= total_chalk - TRACE {
        events.retain(|event| {
            !matches!(
                event,
                Event::Precipitated { vessel: id, species, .. }
                    | Event::Dissolved { vessel: id, species, .. }
                    if *id == vessel.id
                        && matches!(species.0.as_str(), "CaCO3" | "MgCO3")
            )
        });
    }
    actually_moved
}

/// Peroxidase-like catalytic activity carried by unresolved biological
/// materials (blood, radish, raw meat), in bounded relative units.
pub fn peroxidase_activity(vessel: &Vessel) -> f64 {
    let mut total = 0.0;
    for portion in &vessel.unresolved_materials {
        if let Some(recipe) = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        {
            if let Some(activity) = recipe.roles.iter().find_map(|role| match role {
                MaterialRole::PeroxidaseSource {
                    relative_activity_per_gram,
                } => Some(*relative_activity_per_gram),
                _ => None,
            }) {
                total += activity * portion.amount.max(0.0);
            }
        }
    }
    for object in &vessel.material_objects {
        if let Some(recipe) = material::lookup_versioned(&object.recipe_id, object.recipe_version) {
            if let Some(activity) = recipe.roles.iter().find_map(|role| match role {
                MaterialRole::PeroxidaseSource {
                    relative_activity_per_gram,
                } => Some(*relative_activity_per_gram),
                _ => None,
            }) {
                total += activity * object.mass_g.max(0.0);
            }
        }
    }
    total
}

/// Whether a vessel holds a solid or coalesced phase that should not be drawn
/// as a floating piece because its recipe declares it dissolves in water.
pub fn dissolving_surfactant_present(vessel: &Vessel) -> Option<String> {
    if !has_liquid_water(vessel) {
        return None;
    }
    vessel.unresolved_materials.iter().find_map(|portion| {
        let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
        recipe
            .roles
            .iter()
            .any(|role| matches!(role, MaterialRole::DissolvesInWater))
            .then(|| recipe.name.clone())
    })
}
