mod organic_availability_tests {
    use super::super::*;
    use crate::VesselId;

    #[test]
    fn unknown_organic_solubility_never_promotes_solid_to_solution() {
        let mut vessel = Vessel::new(VesselId(0), "unknown solubility");
        vessel.deposit(SpeciesId::new("ethanol"), Moles(1.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new("NaNO3"), Moles(0.5), Phase::Solid);
        assert_eq!(available_dissolved(&vessel, "NaNO3", "ethanol"), 0.0);
        vessel.deposit(SpeciesId::new("NaNO3"), Moles(0.25), Phase::Liquid);
        assert_eq!(available_dissolved(&vessel, "NaNO3", "ethanol"), 0.25);
        assert_eq!(vessel.moles_of(&SpeciesId::new("NaNO3")).0, 0.75);
    }
}

mod reaction_heat_tests {
    use super::super::*;
    use crate::VesselId;

    fn hot_soda(t: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "crucible");
        v.deposit(SpeciesId::new("NaHCO3"), Moles(0.0238), Phase::Solid);
        v.temperature = Kelvin(t);
        v
    }

    /// Decomposing baking soda absorbs its cited +91.6 kJ per mole of
    /// reaction, and 44.0 kJ for the steam that dry powder gives off: the
    /// contents cool to the threshold, and only as much decomposes as the
    /// heat above it pays for (S7).
    #[test]
    fn heated_bicarbonate_pays_its_reaction_heat() {
        // With the porcelain included, the old 540 K start carried more
        // than enough energy to consume the sample. Here it is heat-limited.
        let mut v = hot_soda(380.0);
        let warmth = |v: &Vessel| v.energy_between(REFERENCE_K, v.temperature.0);
        let before = warmth(&v);
        CuratedEquilibrator.equilibrate(&mut v).unwrap();
        let left = v.moles_of(&SpeciesId::new("NaHCO3")).0;
        let reacted = (0.0238 - left) / 2.0;
        assert!(reacted > 1e-4, "some decomposes: {reacted}");
        assert!(left > 1e-4, "heat-limited, not complete: {left}");
        let paid = before - warmth(&v);
        assert!((reacted * 135_612.0 - paid).abs() < 1e-6 * paid);
        assert!(
            (v.temperature.0 - 353.0).abs() < 0.01,
            "{:?}",
            v.temperature
        );
    }

    /// A row with no cited heat, and the bicarbonate row below its
    /// threshold, leave the temperature exactly as it was.
    #[test]
    fn rows_without_heat_or_below_threshold_do_not_change_temperature() {
        let mut cold = hot_soda(340.0);
        CuratedEquilibrator.equilibrate(&mut cold).unwrap();
        assert_eq!(cold.temperature.0, 340.0);
        assert_eq!(cold.moles_of(&SpeciesId::new("NaHCO3")).0, 0.0238);
        let unheated = REACTIONS
            .iter()
            .filter(|r| r.min_temp_k.is_none())
            .filter(|r| reaction_heat_j_per_mol(r).is_some())
            .count();
        assert_eq!(unheated, 0, "only thresholded rows carry a paid heat");
        for (equation, _) in CURATED_REACTION_HEATS {
            assert!(
                REACTIONS.iter().any(|r| r.equation == *equation),
                "heat row names no curated equation: {equation}"
            );
        }
    }
}
