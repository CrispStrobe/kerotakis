//! Event-claim matching for codex replay and quest verification.

use kerotakis_core::Phase;

/// Every event kind `event_matches` knows, for lint use. Kept beside
/// the matcher on purpose: a new Event arm extends both or the quest
/// lint names the gap.
pub const KNOWN_EVENT_KINDS: &[&str] = &[
    "added",
    "below_autoignition",
    "cell_voltage",
    "voltmeter_read",
    "chromatographed",
    "collision_withstood",
    "container_broken",
    "consumed",
    "corroded",
    "curdling_changed",
    "dehydrated",
    "did_not_ignite",
    "diluted",
    "discarded",
    "dissolved",
    "dissolved_in_solvent",
    "distilled",
    "drained",
    "emulsion_changed",
    "electrolysed",
    "evaporated",
    "vapour_carried",
    "filtered",
    "flame_starved",
    "flame_test",
    "foam_changed",
    "gas_absorbed",
    "gas_tested",
    "bubble_ride",
    "gas_contained",
    "gas_evolved",
    "headspace_partitioned",
    "gas_produced",
    "hazard_warning",
    "headspace_equilibrated",
    "hydrated",
    "ignited",
    "inert",
    "inert_in_solvent",
    "layers_formed",
    "layers_united",
    "melted_in_own_water",
    "magnet_separated",
    "material_added",
    "measured",
    "mixed",
    "no_cell",
    "not_yet_modelled",
    "observed",
    "org_reacted",
    "partitioned",
    "plated",
    "polymer_heated",
    "precipitated",
    "reacted",
    "reaction",
    "reaction_heat_released",
    "safety_veto",
    "sealed_cell",
    "solution",
    "solver_failed",
    "spill_created",
    "spill_hazard",
    "spill_recovered",
    "surface_spread",
    "temperature_changed",
    "thermal_equilibrium",
    "transition_point",
    "titrated",
    "transferred",
    "transported",
    "uv_attenuated",
    "vessel_created",
    "vessel_opened",
    "vessel_pressure_controlled",
    "vessel_sealed",
    "vessel_swept",
    "nuclide_spiked",
    "decayed",
    "smelled",
    "burst",
    "heat_of_mixing",
    "boiling_point_routed",
    "froze",
    "melted",
    "boiled",
    "condensed",
    "sublimed",
    "deposited",
    "state_changed",
];

/// Does an observed event match a claim like `precipitated:AgCl`?
pub fn event_matches(event: &kerotakis_core::Event, claim: &str) -> bool {
    use kerotakis_core::Event as E;
    let (kind, want) = match claim.split_once(':') {
        Some((k, s)) => (k, Some(s)),
        None => (claim, None),
    };
    let (actual_kind, actual_species): (&str, Option<&str>) = match event {
        E::Precipitated { species, .. } => ("precipitated", Some(species.0.as_str())),
        // No species key: the reaction is between the water axis and
        // itself, so `neutralised` is the whole claim there is to make.
        E::Neutralised { .. } => ("neutralised", None),
        E::Dissolved { species, .. } => ("dissolved", Some(species.0.as_str())),
        // KID-7: a quest can claim the state a rock-candy syrup sits in.
        E::Supersaturated { species, .. } => ("supersaturated", Some(species.0.as_str())),
        // KID-14: a quest can claim that the glue turned into slime.
        E::GelFormed { polymer, .. } => ("gel_formed", Some(polymer.0.as_str())),
        E::PolymerSwelled { .. } => ("polymer_swelled", None),
        E::ChemiluminescenceObserved { .. } => ("chemiluminescence", None),
        // KID-13: a quest can claim that the mixture went stiff.
        E::Thickened { solid, .. } => ("thickened", Some(solid.0.as_str())),
        E::GasEvolved { species, .. } => ("gas_evolved", Some(species.0.as_str())),
        // EXP-25: a quest can claim that a named volatile reached the
        // headspace — `headspace_partitioned:NH3` — without claiming how
        // much of it did.
        E::HeadspacePartitioned { species, .. } => {
            ("headspace_partitioned", Some(species.0.as_str()))
        }
        E::GasAbsorbed { species, .. } => ("gas_absorbed", Some(species.0.as_str())),
        E::GasContained { species, .. } => ("gas_contained", Some(species.0.as_str())),
        // BRD-001: the census names its populations, but a quest claiming
        // "sodium ion is present" wants the SPECIES claim, which
        // `dissolved`/`added` already carry. This is the picture being
        // drawn, so the claim is that it was drawn — no species.
        E::ParticlesCounted { .. } => ("particles_counted", None),
        // KID-13: a quest can claim that the raisin rode the bubbles.
        E::BubbleRide { .. } => ("bubble_ride", None),
        E::VesselSealed { .. } => ("vessel_sealed", None),
        E::VesselPressureControlled { .. } => ("vessel_pressure_controlled", None),
        E::VesselSwept { .. } => ("vessel_swept", None),
        E::VesselOpened { .. } => ("vessel_opened", None),
        E::HeadspaceEquilibrated { .. } => ("headspace_equilibrated", None),
        E::Consumed { species, .. } => ("consumed", Some(species.0.as_str())),
        E::Plated { species, .. } => ("plated", Some(species.0.as_str())),
        E::Inert { species, .. } => ("inert", Some(species.0.as_str())),
        E::Electrolysed { species, .. } => ("electrolysed", Some(species.0.as_str())),
        E::VoltmeterRead { .. } => ("voltmeter_read", None),
        E::CellVoltage { .. } | E::AcidMetalCellVoltage { .. } => ("cell_voltage", None),
        E::NoCell { .. } => ("no_cell", None),
        E::Added { species, .. } => ("added", Some(species.0.as_str())),
        E::MaterialAdded { .. } => ("material_added", None),
        E::SolutionAdded { solute, .. } => ("solution_added", Some(solute.0.as_str())),
        E::GasProduced { species, .. } => ("gas_produced", Some(species.0.as_str())),
        E::Fermented { .. } => ("fermented", None),
        E::EnzymeHydrolysed { .. } => ("enzyme_hydrolysed", None),
        E::ReactionHeatReleased { .. } => ("reaction_heat_released", None),
        E::FoamChanged { .. } => ("foam_changed", None),
        E::FoamRemoved { .. } => ("foam_removed", None),
        E::Wiped { species, .. } => ("wiped", Some(species.0.as_str())),
        E::Dipped { .. } => ("dipped", None),
        E::SurfaceSpread { .. } => ("surface_spread", None),
        E::SurfaceColourSpread { .. } => ("surface_colour_spread", None),
        E::SurfaceColourMixed { .. } => ("surface_colour_mixed", None),
        E::LiquidColourChanged { .. } => ("liquid_colour_changed", None),
        E::FlameTest { species, .. } => ("flame_test", Some(species.0.as_str())),
        E::Ignited { .. } => ("ignited", None),
        E::DidNotIgnite { .. } => ("did_not_ignite", None),
        // KID-12: a quest can claim that the jar put the flame out.
        E::FlameStarved { fuel, .. } => ("flame_starved", Some(fuel.0.as_str())),
        E::HazardWarning { .. } => ("hazard_warning", None),
        E::Discarded { .. } => ("discarded", None),
        E::SpillCreated { .. } => ("spill_created", None),
        E::ContainerBroken { .. } => ("container_broken", None),
        E::CollisionWithstood { .. } => ("collision_withstood", None),
        E::SpillRecovered { .. } => ("spill_recovered", None),
        E::SpillHazard { .. } => ("spill_hazard", None),
        E::SafetyVeto { .. } => ("safety_veto", None),
        // BRD-002: the shelf's own two events. `key` is a shelf key rather
        // than a species id — a material recipe has no single species — so
        // a claim names it the same way `add` does: `stock_exhausted:NaCl`.
        E::ShelfStocked { key, .. } => ("shelf_stocked", Some(key.as_str())),
        E::StockExhausted { key, .. } => ("stock_exhausted", Some(key.as_str())),
        E::ReactionOccurred { .. } => ("reaction", None),
        E::SolutionCharacterized { .. } => ("solution", None),
        // Which dataset answers this beaker. A claim about provenance, not
        // about chemistry — a quest can ask that the routing was stated,
        // never which file it named, because the file is an implementation
        // of the lab and not a fact about the world.
        E::SolutionRouted { .. } => ("solution_routed", None),
        E::ThermalEquilibrium { .. } => ("thermal_equilibrium", None),
        E::TemperatureChanged { .. } => ("temperature_changed", None),
        E::EnergyTransferred { .. } => ("energy_transferred", None),
        E::Stirred { .. } => ("stirred", None),
        E::EmulsionChanged { .. } => ("emulsion_changed", None),
        E::CurdlingChanged { .. } => ("curdling_changed", None),
        E::Ground { species, .. } => ("ground", Some(species.0.as_str())),
        E::Centrifuged { .. } => ("centrifuged", None),
        E::Irradiated { .. } => ("irradiated", None),
        E::GravitySettled { .. } => ("gravity_settled", None),
        E::VapourCarried { species, .. } => ("vapour_carried", Some(species.0.as_str())),
        E::Evaporated { .. } => ("evaporated", None),
        E::Distilled { .. } => ("distilled", None),
        E::LayersFormed { .. } => ("layers_formed", None),
        E::LayersUnited { .. } => ("layers_united", None),
        E::MaterialLayersFormed { .. } => ("material_layers_formed", None),
        E::Drained { .. } => ("drained", None),
        E::Extracted { solutes, .. } => (
            "extracted",
            (solutes.len() == 1).then(|| solutes[0].species.0.as_str()),
        ),
        E::Partitioned { species, .. } => ("partitioned", Some(species.0.as_str())),
        E::Chromatographed { .. } => ("chromatographed", None),
        E::OrgReacted { name, .. } => ("org_reacted", Some(name.as_str())),
        E::Smelled { .. } => ("smelled", None),
        E::Tasted { .. } => ("tasted", None),
        E::Felt { .. } => ("felt", None),
        E::GasTested { .. } => ("gas_tested", None),
        E::Burst { .. } => ("burst", None),
        E::HeatOfMixing { .. } => ("heat_of_mixing", None),
        E::NuclideSpiked { nuclide, .. } => ("nuclide_spiked", Some(nuclide.as_str())),
        E::Decayed { parent, .. } => ("decayed", Some(parent.as_str())),
        E::DissolvedInSolvent { species, .. } => ("dissolved_in_solvent", Some(species.0.as_str())),
        E::InertInSolvent { species, .. } => ("inert_in_solvent", Some(species.0.as_str())),
        // BRD-023: a quest can claim that a named metal got a corrosion
        // verdict — `corroded:Zn` — without claiming which way it went.
        E::Corroded { species, .. } => ("corroded", Some(species.0.as_str())),
        // BRD-032: a quest can claim that a named dye was taken up —
        // `adsorbed:methyl_orange` — without claiming how much of it.
        E::Adsorbed { sorbate, .. } => ("adsorbed", Some(sorbate.0.as_str())),
        // BRD-041: a quest can claim that a named fuel was found below its
        // autoignition temperature — `below_autoignition:methane`.
        E::BelowAutoignition { fuel, .. } => ("below_autoignition", Some(fuel.0.as_str())),
        // BRD-014.S05: `uv_attenuated:sunscreen lotion` — a named material
        // stood in ultraviolet light and stopped most of it.
        E::UvAttenuated { material, .. } => ("uv_attenuated", Some(material.as_str())),
        // BRD-023: a quest can claim that a named plastic got a heat
        // verdict — `polymer_heated:cured thermoset resin` — without
        // claiming which of the three states it landed in.
        E::PolymerHeated { material, .. } => ("polymer_heated", Some(material.as_str())),
        // BRD-014: a quest can claim that a named sealed cell said what
        // is inside it — `sealed_cell:alkaline battery cell`.
        E::SealedCell { material, .. } => ("sealed_cell", Some(material.as_str())),
        E::Filtered { .. } => ("filtered", None),
        E::MagnetSeparated { .. } => ("magnet_separated", None),
        E::Transferred { .. } => ("transferred", None),
        E::Measured { .. } => ("measured", None),
        // EXP-33: keyed by the substance the block named, so a quest can
        // assert `transition_point:NaNO3` — "the apparatus read a sharp
        // point and said which substance it belongs to" — rather than the
        // weaker "something was measured". A refusal names no species and
        // therefore satisfies only the bare `transition_point`.
        E::TransitionPointRead { reading, .. } => (
            "transition_point",
            match reading.verdict {
                kerotakis_core::PurityVerdict::Pure => {
                    reading.species.as_ref().map(|s| s.0.as_str())
                }
                _ => None,
            },
        ),
        E::Dehydrated { hydrate, .. } => ("dehydrated", Some(hydrate.0.as_str())),
        E::MeltedInOwnWater { hydrate, .. } => ("melted_in_own_water", Some(hydrate.0.as_str())),
        E::Hydrated { hydrate, .. } => ("hydrated", Some(hydrate.0.as_str())),
        E::Observed { .. } => ("observed", None),
        E::ObjectSpillBoundary { .. } => ("object_spill_boundary", None),
        E::OsmosisChanged { .. } => ("osmosis_changed", None),
        E::BrowningChanged { .. } => ("browning_changed", None),
        E::SoapScumFormed { .. } => ("soap_scum_formed", None),
        E::LemonPaperMarked { .. } => ("lemon_paper_marked", None),
        E::LemonPaperDried { .. } => ("lemon_paper_dried", None),
        E::LemonPaperBrowned { .. } => ("lemon_paper_browned", None),
        E::VesselCreated { .. } => ("vessel_created", None),
        E::WallCalibrated { .. } => ("wall_calibrated", None),
        E::VesselRemoved { .. } => ("vessel_removed", None),
        E::NotYetModeled { .. } => ("not_yet_modelled", None),
        E::SolverFailed { .. } => ("solver_failed", None),
        // Keyed by reaction id, so an entry asserts `reacted:thiosulfate-acid`
        // rather than the weaker "something reacted".
        E::Diluted { .. } => ("diluted", None),
        E::Titrated { titrant, .. } => ("titrated", Some(titrant.0.as_str())),
        E::Mixed { .. } => ("mixed", None),
        E::Transported { .. } => ("transported", None),
        E::Reacted { reaction, .. } => ("reacted", Some(reaction.as_str())),
        // BRD-032: a routing statement, not a chemistry event. Keyed by
        // the solvent so an entry can assert which fluid was routed.
        E::BoilingPointRouted { species, .. } => ("boiling_point_routed", Some(species.0.as_str())),
        // Named per direction so an entry can assert `froze:water` rather
        // than the weaker "some state changed".
        E::StateChanged {
            species, from, to, ..
        } => (
            match (from, to) {
                (Phase::Liquid, Phase::Solid) => "froze",
                (Phase::Solid, Phase::Liquid) => "melted",
                (Phase::Liquid, Phase::Gas) => "boiled",
                (Phase::Gas, Phase::Liquid) => "condensed",
                // GUI-099: dry ice going straight to fog is not a boil, and
                // collapsing it into `state_changed` was the only reason a
                // quest could not tell the two apart. The event now names
                // its own transition; this is the same distinction in the
                // codex's vocabulary.
                (Phase::Solid, Phase::Gas) => "sublimed",
                (Phase::Gas, Phase::Solid) => "deposited",
                _ => "state_changed",
            },
            Some(species.0.as_str()),
        ),
    };
    if actual_kind != kind {
        return false;
    }
    match (want, actual_species) {
        (None, _) => true,
        (Some(w), Some(a)) => w == a,
        (Some(_), None) => false,
    }
}
