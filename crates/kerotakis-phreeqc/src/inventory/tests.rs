//! Certificate and readback tests for aqueous inventory closure.

use super::*;

#[cfg(test)]
mod reservoir_opaque_immutable_certificate_tests {
    use super::*;
    use kerotakis_core::{
        material::MaterialBasis, vessel::UnresolvedMaterialPortion, Moles, VesselId,
    };

    fn reporter() -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "reservoir reporter mechanism");
        vessel.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        vessel.deposit(
            SpeciesId::new("anthocyanin"),
            Moles(6.690_753_378_830_455e-6),
            Phase::Aqueous,
        );
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "red_cabbage_juice".into(),
            recipe_id: "household/red-cabbage-juice-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 0.197,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        vessel
    }

    #[test]
    fn passive_ladder_is_immutable_for_clock_and_reservoir_and_every_spectator_bit_is_immutable() {
        let original = reporter();
        let pigment = original
            .contents
            .iter()
            .find(|portion| portion.species.0 == "anthocyanin")
            .unwrap();
        assert!(passive_ladder_reporter(pigment));
        assert!(valid_reservoir_immutable_spectators(&original));
        // Anthocyanin is a conserved, non-volatile pigment in the whole-cabbage
        // recipe, so the open-room CO2 clock must carry it unchanged rather
        // than refusing the period experiment that raises bio-072/bio-074.
        assert!(valid_clock_immutable_spectators(&original));
        assert!(certify_reservoir_opaque_inventory(&original, &original, &[], &[]).is_ok());

        let mut changed = original.clone();
        changed.unresolved_materials[0].amount += 1e-14;
        assert!(certify_opaque_reservoir_stock(&original, &changed).is_err());
        changed = original.clone();
        changed
            .contents
            .iter_mut()
            .find(|p| p.species.0 == "anthocyanin")
            .unwrap()
            .moles
            .0 += 1e-14;
        assert!(certify_opaque_reservoir_stock(&original, &changed).is_err());
        changed = original.clone();
        changed
            .contents
            .iter_mut()
            .find(|p| p.species.0 == "anthocyanin")
            .unwrap()
            .phase = Phase::Solid;
        assert!(!valid_reservoir_immutable_spectators(&changed));
        assert!(certify_opaque_reservoir_stock(&original, &changed).is_err());
    }

    #[test]
    fn reservoir_owner_checks_signed_gas_and_rejects_unknown_ions_or_clock() {
        let original = reporter();
        let mut ionic = original.clone();
        ionic.deposit(
            SpeciesId::new("methyl_orange"),
            Moles(0.001),
            Phase::Aqueous,
        );
        assert!(!valid_reservoir_immutable_spectators(&ionic));
        assert!(certify_reservoir_opaque_inventory(&ionic, &ionic, &[], &[]).is_err());

        let mut clock = original.clone();
        clock.pending_co2_transfer_mol = 2e-6;
        assert!(certify_reservoir_opaque_inventory(&clock, &clock, &[], &[]).is_err());
        assert!(certify_reservoir_opaque_inventory(
            &original,
            &original,
            &[Event::GasEvolved {
                vessel: original.id,
                species: SpeciesId::new("CO2"),
                moles: Moles(1e-12),
            }],
            &[],
        )
        .is_err());

        let mut carbon = original.clone();
        carbon.deposit(SpeciesId::new("CO2"), Moles(1e-6), Phase::Aqueous);
        let lost = Event::GasEvolved {
            vessel: carbon.id,
            species: SpeciesId::new("CO2"),
            moles: Moles(1e-6),
        };
        assert!(certify_reservoir_opaque_inventory(&carbon, &original, &[lost], &["CO2"],).is_ok());
    }
}

#[cfg(test)]
mod gas_aware_certificate_tests {
    use super::*;
    use kerotakis_core::{
        enzyme::EnzymeFamily,
        material::MaterialBasis,
        vessel::{EnzymeHydrolysisState, UnresolvedMaterialPortion},
        VesselId,
    };

    #[test]
    fn opaque_clock_owner_preserves_every_unresolved_field_and_rejects_invalid_stock() {
        let mut before = Vessel::new(VesselId(0), "opaque owner");
        before.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "whole_milk".into(),
            recipe_id: "household/whole-milk-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 12.0,
            enzyme_hydrolysis: Some(EnzymeHydrolysisState {
                family: EnzymeFamily::Lactase,
                converted_fraction: 0.25,
                carried_enzyme_denatured: false,
            }),
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        assert!(certify_opaque_clock_stock(&before, &before).is_ok());
        let mut changed = before.clone();
        changed.unresolved_materials[0].amount = 11.999;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        changed = before.clone();
        changed.unresolved_materials[0].recipe_version = 2;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        changed = before.clone();
        changed.unresolved_materials[0].protein_denatured_fraction = 0.1;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        changed = before.clone();
        changed.unresolved_materials[0]
            .enzyme_hydrolysis
            .as_mut()
            .expect("progress")
            .converted_fraction = 0.26;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        changed = before.clone();
        changed.unresolved_materials[0].amount = f64::NAN;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        changed.unresolved_materials[0].amount = -1.0;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
    }

    #[test]
    fn chlorophyll_clock_stock_requires_real_formula_solid_phase_and_exact_immutability() {
        let mut before = Vessel::new(VesselId(0), "pigment stock");
        before.deposit(SpeciesId::new("chlorophyll"), Moles(0.001), Phase::Solid);
        assert!(valid_clock_immutable_spectators(&before));
        assert!(certify_opaque_clock_stock(&before, &before).is_ok());
        let known = clock_known_component_ledger(&before, true);
        for (element, expected) in [
            ("C", 0.055),
            ("H", 0.072),
            ("Mg", 0.001),
            ("N", 0.004),
            ("O", 0.005),
        ] {
            assert!((known.elements[element] - expected).abs() < 1e-14);
        }
        assert_eq!(known.charge, 0.0);
        let mut changed = before.clone();
        changed.contents[0].moles.0 += 1e-13;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        for phase in [Phase::Aqueous, Phase::Liquid, Phase::Gas] {
            changed = before.clone();
            changed.contents[0].phase = phase;
            assert!(!clock_spectator(&changed.contents[0]));
            assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        }
        for amount in [-0.001, f64::NAN, f64::INFINITY] {
            changed = before.clone();
            changed.contents[0].moles.0 = amount;
            assert!(!clock_spectator(&changed.contents[0]));
            assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        }
        changed = before.clone();
        changed.contents.clear();
        // Releasing pigment Mg as a native ion cannot substitute for
        // preserving the immutable solid.
        changed.deposit(SpeciesId::new("Mg+2"), Moles(0.001), Phase::Aqueous);
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
    }

    #[test]
    fn clock_spectators_are_exact_immutable_stock_not_new_native_components() {
        let mut before = Vessel::new(VesselId(0), "reviewed neutral spectators");
        before.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "cabbage remainder".into(),
            recipe_id: "food/cabbage".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 1.8,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        before.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        before.deposit(SpeciesId::new("glucose"), Moles(0.01), Phase::Aqueous);
        before.deposit(SpeciesId::new("fructose"), Moles(0.01), Phase::Aqueous);
        before.deposit(SpeciesId::new("cellulose"), Moles(0.01), Phase::Solid);
        before.deposit(SpeciesId::new("pepsin"), Moles(0.001), Phase::Aqueous);
        assert!(valid_clock_immutable_spectators(&before));
        for (species, phase) in [
            ("sucrose", Phase::Aqueous),
            ("ethanol", Phase::Liquid),
            ("ethanol", Phase::Aqueous),
            ("catalase", Phase::Aqueous),
        ] {
            let mut more = before.clone();
            more.deposit(SpeciesId::new(species), Moles(0.001), phase);
            assert!(valid_clock_immutable_spectators(&more), "{species}");
            assert!(certify_opaque_clock_stock(&more, &more).is_ok());
            assert!(certify_opaque_clock_stock(&before, &more).is_err());
        }
        assert!(certify_opaque_clock_stock(&before, &before).is_ok());
        // The catalyst's catalogue formula is a placeholder. Its amount is
        // proved unchanged; the component ledger must not claim its C atom.
        let known = clock_known_component_ledger(&before, true);
        assert!((known.elements["C"] - 0.18).abs() < 1e-12);

        let mut changed = before.clone();
        changed
            .contents
            .iter_mut()
            .find(|p| p.species.0 == "glucose")
            .expect("sugar")
            .moles
            .0 += 1e-13;
        assert!(
            certify_opaque_clock_stock(&before, &changed).is_err(),
            "even sub-budget spectator drift is not a native correction"
        );
        changed = before.clone();
        changed
            .contents
            .iter_mut()
            .find(|p| p.species.0 == "cellulose")
            .expect("fibre")
            .phase = Phase::Aqueous;
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        for (species, phase) in [
            ("gluconic_acid", Phase::Aqueous),
            ("maltobionic_acid", Phase::Aqueous),
            ("phenolphthalein", Phase::Aqueous),
            ("unknown_clock_ion", Phase::Solid),
        ] {
            changed = before.clone();
            changed.deposit(SpeciesId::new(species), Moles(0.001), phase);
            assert!(
                !valid_clock_immutable_spectators(&changed),
                "{species} cannot inherit the neutral witness"
            );
            assert!(certify_opaque_clock_stock(&before, &changed).is_err());
        }
        changed = before.clone();
        changed
            .contents
            .iter_mut()
            .find(|p| p.species.0 == "pepsin")
            .expect("catalyst")
            .moles
            .0 = f64::NAN;
        assert!(!valid_clock_immutable_spectators(&changed));
        assert!(certify_opaque_clock_stock(&before, &changed).is_err());
    }

    #[test]
    fn charged_input_is_preserved_and_same_element_charge_change_is_refused() {
        let mut charged = Vessel::new(VesselId(0), "charged input");
        charged.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        charged.deposit(SpeciesId::new("Na+"), Moles(0.01), Phase::Aqueous);
        assert!(certify_gas_aware_inventory(
            &charged,
            &charged,
            &[],
            &[],
            ClockCo2Boundary::none(charged.id)
        )
        .is_ok());

        let mut before = Vessel::new(VesselId(0), "formal charge control");
        before.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        before.deposit(SpeciesId::new("Fe+2"), Moles(0.001), Phase::Aqueous);
        let mut after = before.clone();
        after.contents.retain(|portion| portion.species.0 != "Fe+2");
        after.deposit(SpeciesId::new("Fe+3"), Moles(0.001), Phase::Aqueous);
        let error = certify_gas_aware_inventory(
            &before,
            &after,
            &[],
            &[],
            ClockCo2Boundary::none(before.id),
        )
        .unwrap_err();
        assert!(error.to_string().contains("charge changed"), "{error}");
        assert_eq!(
            error.owned_reason().map(|reason| reason.key.as_str()),
            Some("solver-reason.inventory.charge-ledger-mismatch")
        );
        assert_eq!(
            error.to_string(),
            "phreeqc-inventory could not solve this state: gas-aware physical ledger: charge changed 2.000000000000000e-3 -> 3.000000000000000e-3 eq"
        );
    }

    #[test]
    fn unresolved_formula_reason_keeps_unknown_id_in_raw_detail() {
        let mut vessel = Vessel::new(VesselId(9), "unknown formula");
        vessel.deposit(
            SpeciesId::new("unregistered_mystery_ion"),
            Moles(0.125),
            Phase::Aqueous,
        );
        let error = certify_gas_aware_inventory(
            &vessel,
            &vessel,
            &[],
            &[],
            ClockCo2Boundary::none(vessel.id),
        )
        .unwrap_err();
        assert_eq!(
            error.owned_reason().map(|reason| reason.key.as_str()),
            Some("solver-reason.inventory.formula-unresolved")
        );
        assert_eq!(
            error.to_string(),
            "phreeqc-inventory could not solve this state: gas-aware physical ledger: unresolved portion unregistered_mystery_ion"
        );
    }

    #[test]
    fn finite_dose_clock_ledger_separates_uptake_vent_and_signed_clock() {
        for applied in [-0.0001, 0.0001] {
            let mut before = Vessel::new(VesselId(0), "finite CO2 beside signed clock");
            before.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
            before.deposit(SpeciesId::new("CO2(aq)"), Moles(0.001), Phase::Aqueous);
            before.deposit(SpeciesId::new("CO2"), Moles(0.002), Phase::Gas);
            let clock = ClockCo2Boundary {
                vessel: before.id,
                applied_mol: applied,
                h2s_applied_mol: 0.0,
                nh3_applied_mol: 0.0,
            };
            let mut after = before.clone();
            after
                .contents
                .retain(|portion| portion.species.0 != "CO2" && portion.species.0 != "CO2(aq)");
            after.deposit(
                SpeciesId::new("CO2(aq)"),
                Moles(0.0025 + applied),
                Phase::Aqueous,
            );
            let events = vec![
                Event::GasAbsorbed {
                    vessel: before.id,
                    species: SpeciesId::new("CO2"),
                    moles: Moles(0.0015),
                },
                Event::GasEvolved {
                    vessel: before.id,
                    species: SpeciesId::new("CO2"),
                    moles: Moles(0.0005),
                },
            ];
            complete_basis(&before, &mut after, &events, &[], clock).unwrap();
            certify_finite_clock_co2_inventory(&before, &after, &events, &[], clock).unwrap();
            // The reservoir-only entry must retain its original refusal.
            assert!(certify_gas_aware_inventory(&before, &after, &events, &[], clock).is_err());
            assert!(
                certify_finite_clock_co2_inventory(&before, &after, &events, &["CO2"], clock)
                    .is_err()
            );
            let mut wrong = after.clone();
            wrong.deposit(SpeciesId::new("CO2(aq)"), Moles(0.0015), Phase::Aqueous);
            assert!(
                certify_finite_clock_co2_inventory(&before, &wrong, &events, &[], clock).is_err()
            );
            let mut wrong_events = events.clone();
            wrong_events.push(Event::GasAbsorbed {
                vessel: before.id,
                species: SpeciesId::new("CO2"),
                moles: Moles(0.0015),
            });
            assert!(
                certify_finite_clock_co2_inventory(&before, &after, &wrong_events, &[], clock)
                    .is_err()
            );
        }
    }

    #[test]
    fn fermentation_spectators_keep_exact_identity_phase_and_dose() {
        let mut before = Vessel::new(VesselId(0), "fermentation spectators");
        for (key, amount) in [
            ("sucrose", 0.003),
            ("ethanol", 0.001),
            ("catalase", 1.25e-12),
        ] {
            before.deposit(SpeciesId::new(key), Moles(amount), Phase::Aqueous);
        }
        before
            .unresolved_materials
            .push(kerotakis_core::vessel::UnresolvedMaterialPortion {
                material: "dry_yeast".into(),
                recipe_id: "household/dry-yeast-catalase-surrogate".into(),
                recipe_version: 1,
                basis: kerotakis_core::material::MaterialBasis::MassFraction,
                amount: 0.2999997,
                enzyme_hydrolysis: None,
                protein_denatured_fraction: 0.0,
                protein_extracted_fraction: 0.0,
            });
        for portion in &before.contents {
            assert!(
                clock_spectator(portion),
                "registry spectator {}",
                portion.species.0
            );
        }
        assert!(valid_clock_immutable_spectators(&before));
        certify_opaque_clock_stock(&before, &before).unwrap();
        let mut changed_yeast = before.clone();
        changed_yeast.unresolved_materials[0].amount += 0.001;
        assert!(certify_opaque_clock_stock(&before, &changed_yeast).is_err());
        for key in ["sucrose", "ethanol", "catalase"] {
            let mut after = before.clone();
            after
                .contents
                .iter_mut()
                .find(|portion| portion.species.0 == key)
                .unwrap()
                .moles
                .0 *= 1.01;
            assert!(certify_opaque_clock_stock(&before, &after).is_err());
        }
    }

    #[test]
    fn gas_boundary_sign_vessel_and_nonnegative_amount_are_checked() {
        let mut before = Vessel::new(VesselId(0), "gas boundary");
        before.deposit(SpeciesId::new("CO2"), Moles(0.001), Phase::Aqueous);
        let after = Vessel::new(VesselId(0), "gas boundary");
        let out = Event::GasEvolved {
            vessel: before.id,
            species: SpeciesId::new("CO2"),
            moles: Moles(0.001),
        };
        assert!(certify_gas_aware_inventory(
            &before,
            &after,
            &[out],
            &["CO2"],
            ClockCo2Boundary::none(before.id)
        )
        .is_ok());
        let invalid = Event::GasEvolved {
            vessel: before.id,
            species: SpeciesId::new("CO2"),
            moles: Moles(-0.001),
        };
        assert!(certify_gas_aware_inventory(
            &before,
            &after,
            &[invalid],
            &["CO2"],
            ClockCo2Boundary::none(before.id)
        )
        .is_err());
        let wrong_vessel = Event::GasEvolved {
            vessel: VesselId(1),
            species: SpeciesId::new("CO2"),
            moles: Moles(0.001),
        };
        assert!(certify_gas_aware_inventory(
            &before,
            &after,
            &[wrong_vessel],
            &["CO2"],
            ClockCo2Boundary::none(before.id)
        )
        .is_err());
    }

    #[test]
    fn virtual_clock_carbon_is_signed_and_independent_of_native_reservoirs() {
        let mut before = Vessel::new(VesselId(7), "clock boundary");
        before.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        let mut after = before.clone();
        after.deposit(SpeciesId::new("CO2"), Moles(2e-6), Phase::Aqueous);
        let inlet = ClockCo2Boundary {
            vessel: before.id,
            applied_mol: 2e-6,
            h2s_applied_mol: 0.0,
            nh3_applied_mol: 0.0,
        };
        assert!(certify_gas_aware_inventory(&before, &after, &[], &[], inlet).is_ok());
        let outlet = ClockCo2Boundary {
            applied_mol: -2e-6,
            ..inlet
        };
        assert!(certify_gas_aware_inventory(&after, &before, &[], &[], outlet).is_ok());
        assert!(certify_gas_aware_inventory(&before, &after, &[], &[], outlet).is_err());
        assert!(certify_gas_aware_inventory(
            &before,
            &after,
            &[],
            &[],
            ClockCo2Boundary {
                vessel: VesselId(8),
                ..inlet
            },
        )
        .is_err());
        assert!(certify_gas_aware_inventory(
            &before,
            &after,
            &[],
            &[],
            ClockCo2Boundary {
                applied_mol: f64::NAN,
                ..inlet
            },
        )
        .is_err());
    }

    #[test]
    fn virtual_hydrogen_sulfide_parcel_closes_the_sulfur_ledger_only_when_spent() {
        let mut after = Vessel::new(VesselId(7), "sulfide boundary");
        after.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        let mut before = after.clone();
        before.deposit(SpeciesId::new("H2S(aq)"), Moles(2e-4), Phase::Aqueous);
        let outlet = ClockCo2Boundary {
            vessel: before.id,
            applied_mol: 0.0,
            h2s_applied_mol: -2e-4,
            nh3_applied_mol: 0.0,
        };
        assert!(certify_gas_aware_inventory(&before, &after, &[], &[], outlet).is_ok());
        // Unspent: the sulfur is still in the vessel, so the parcel cannot
        // also have left it.
        assert!(certify_gas_aware_inventory(&before, &before, &[], &[], outlet).is_err());
        assert!(certify_gas_aware_inventory(
            &before,
            &after,
            &[],
            &[],
            ClockCo2Boundary::none(before.id),
        )
        .is_err());
        assert!(certify_gas_aware_inventory(
            &before,
            &after,
            &[],
            &[],
            ClockCo2Boundary {
                h2s_applied_mol: f64::NAN,
                ..outlet
            },
        )
        .is_err());
    }
}

#[cfg(test)]
mod owned_carbon_readback_tests {
    use super::*;
    use kerotakis_core::{Headspace, Liters};

    fn pose() -> Vessel {
        let mut v = Vessel::new(VesselId(0), "finite canonical carbon readback");
        v.headspace = Headspace::Sealed {
            volume: Liters(0.25),
        };
        for (key, n, phase) in [
            ("water", 5.5, Phase::Liquid),
            ("ethyl_acetate", 0.001, Phase::Liquid),
            ("Na+", 0.001, Phase::Aqueous),
            (species::BASE_EQUIVALENTS, 0.0009932, Phase::Aqueous),
            ("CO2(aq)", 0.2e-6, Phase::Aqueous),
            ("HCO3-", 0.8e-6, Phase::Aqueous),
            ("CO3-2", 3e-6, Phase::Aqueous),
            ("CO2", 1e-6, Phase::Gas),
        ] {
            v.deposit(SpeciesId::new(key), Moles(n), phase);
        }
        v
    }
    fn readback(before: &Vessel) -> Vessel {
        let mut after = before.clone();
        for p in &mut after.contents {
            if p.species.0 == "CO2" && p.phase == Phase::Gas {
                p.moles.0 = 0.5e-6;
            }
            if p.phase == Phase::Aqueous
                && matches!(p.species.0.as_str(), "CO2(aq)" | "HCO3-" | "CO3-2")
            {
                p.moles.0 *= 1.125 * (1.0 - 2e-7);
            }
        }
        after
    }
    #[test]
    fn owned_carbon_readback_closes_source_charge_without_changing_the_gas_pose_or_organic_stock() {
        for charged in [0.0, 0.0001] {
            let mut before = pose();
            if charged > 0.0 {
                before.deposit(SpeciesId::new("H+"), Moles(charged), Phase::Aqueous);
            }
            let mut after = readback(&before);
            let native_ratio = after.moles_of(&SpeciesId::new("HCO3-")).0
                / after.moles_of(&SpeciesId::new("CO3-2")).0;
            complete_basis(
                &before,
                &mut after,
                &[],
                &[],
                ClockCo2Boundary::none(before.id),
            )
            .unwrap();
            let a = ConservedLedger::from_vessel(&before);
            let b = ConservedLedger::from_vessel(&after);
            assert!(
                (amount(&a.elements, "C") - amount(&b.elements, "C")).abs()
                    <= 8.0 * f64::EPSILON * amount(&a.elements, "C").abs()
            );
            for key in ["H", "O"] {
                assert!((amount(&a.elements, key) - amount(&b.elements, key)).abs() < 1e-12);
            }
            assert!((a.charge - b.charge).abs() < 1e-14, "{a:?} -> {b:?}");
            assert!(
                (b.charge - charged).abs() < 1e-14,
                "source charge must not be silently neutralised"
            );
            assert_eq!(after.moles_of(&SpeciesId::new("CO2")).0, 0.5e-6);
            assert_eq!(after.moles_of(&SpeciesId::new("ethyl_acetate")).0, 0.001);
            let ratio = after.moles_of(&SpeciesId::new("HCO3-")).0
                / after.moles_of(&SpeciesId::new("CO3-2")).0;
            assert!((ratio - native_ratio).abs() < 1e-15);
            certify_gas_aware_inventory(
                &before,
                &after,
                &[],
                &[],
                ClockCo2Boundary::none(before.id),
            )
            .unwrap();
        }
    }
    #[test]
    fn owned_carbon_readback_never_corrects_unowned_crossings_clock_opaque_or_foreign_carbon() {
        for case in 0..12 {
            let mut before = pose();
            let mut after = readback(&before);
            let mut events = vec![];
            let mut reservoirs = vec![];
            let mut clock = ClockCo2Boundary::none(before.id);
            match case {
                0=>{before.headspace=Headspace::Open;after.headspace=Headspace::Open;},
                1=>{before.headspace=Headspace::Swept{pressure:kerotakis_core::Pascal(100_000.0)};after.headspace=before.headspace;},
                2=>after.pending_co2_transfer_mol=1e-6,
                3=>after.unresolved_materials.push(serde_json::from_value(serde_json::json!({"material":"opaque","recipe_id":"unknown","recipe_version":1,"basis":"mass_fraction","amount":0.1})).unwrap()),
                4=>reservoirs.push("CO2"),
                5=>clock.applied_mol=1e-6,
                6=>after.contents.iter_mut().find(|p|p.species.0=="ethyl_acetate").unwrap().moles.0-=1e-13,
                7=>{for p in &mut after.contents {if p.phase==Phase::Aqueous && matches!(p.species.0.as_str(),"CO2(aq)"|"HCO3-"|"CO3-2"){p.moles.0*=1.0-1e-5;}}},
                8=>after.contents.retain(|p|!(p.phase==Phase::Aqueous && matches!(p.species.0.as_str(),"CO2(aq)"|"HCO3-"|"CO3-2"))),
                9=>events.push(Event::GasAbsorbed{vessel:before.id,species:SpeciesId::new("CO2"),moles:Moles(1e-12)}),
                10=>after.id=VesselId(9),
                _=>after.headspace=Headspace::Sealed{volume:Liters(0.5)},
            }
            let snapshot = serde_json::to_value(&after).unwrap();
            let target = amount(&ConservedLedger::from_vessel(&before).elements, "C");
            reconcile_owned_carbon_readback(
                &before,
                &mut after,
                &events,
                &reservoirs,
                clock,
                target,
            );
            assert_eq!(
                snapshot,
                serde_json::to_value(&after).unwrap(),
                "case{case}"
            );
        }
    }
}
