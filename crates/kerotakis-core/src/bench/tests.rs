//! Unit tests for bench operator diagnostics.

use super::*;

#[cfg(test)]
mod react_diagnostic_tests {
    use super::*;

    #[test]
    fn external_gas_parcels_preserve_signed_flux_and_boundary_ownership() {
        for (outward, inward) in [
            (3.0, 1.0),
            (1.0, 3.0),
            (1e-14, 0.0),
            (0.0, 1e-14),
            (1.0, 1.0),
        ] {
            let retained = Event::GasContained {
                vessel: VesselId(0),
                species: SpeciesId::new("CO2"),
                moles: Moles(4.0),
            };
            let other_vessel = Event::GasEvolved {
                vessel: VesselId(1),
                species: SpeciesId::new("CO2"),
                moles: Moles(5.0),
            };
            let other_gas = Event::GasEvolved {
                vessel: VesselId(0),
                species: SpeciesId::new("O2"),
                moles: Moles(6.0),
            };
            let mut events = vec![
                Event::GasEvolved {
                    vessel: VesselId(0),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(outward / 2.0),
                },
                retained.clone(),
                other_vessel.clone(),
                other_gas.clone(),
                Event::GasAbsorbed {
                    vessel: VesselId(0),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(inward),
                },
                Event::GasEvolved {
                    vessel: VesselId(0),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(outward / 2.0),
                },
            ];
            coalesce_external_gas_crossings(&mut events);
            let mut expected = vec![retained, other_vessel, other_gas];
            let net = outward - inward;
            if net != 0.0 {
                expected.insert(
                    0,
                    if net < 0.0 {
                        Event::GasAbsorbed {
                            vessel: VesselId(0),
                            species: SpeciesId::new("CO2"),
                            moles: Moles(-net),
                        }
                    } else {
                        Event::GasEvolved {
                            vessel: VesselId(0),
                            species: SpeciesId::new("CO2"),
                            moles: Moles(net),
                        }
                    },
                );
            }
            assert_eq!(events, expected);
            coalesce_external_gas_crossings(&mut events);
            assert_eq!(events, expected, "publication must be idempotent");
        }
    }

    #[test]
    fn react_diagnostic_refusal_and_nonfinite_are_single_model_boundaries() {
        let reaction = &crate::curated::ORG_REACTIONS[0];
        let model = crate::family::OutcomeModel::Equilibrium {
            log_k: 0.6,
            source: "test".into(),
        };
        for result in [
            Err(Phrase::bare("not-modeled.test-only", "unavailable model")),
            Ok(f64::NAN),
            Ok(f64::INFINITY),
            Ok(f64::NEG_INFINITY),
        ] {
            let mut events = Vec::new();
            assert!(curated_reaction_extent(
                result,
                &model,
                reaction,
                VesselId(0),
                true,
                &mut events
            )
            .is_none());
            assert!(matches!(
                events.as_slice(),
                [Event::NotYetModeled {
                    cause: crate::ops::NotModelledCause::ModelBoundary,
                    ..
                }]
            ));
        }
    }

    #[test]
    fn react_diagnostic_zero_and_small_signed_extents_preserve_numerical_threshold() {
        let reaction = &crate::curated::ORG_REACTIONS[0];
        let model = crate::family::OutcomeModel::Equilibrium {
            log_k: 0.6,
            source: "test".into(),
        };
        for extent in [0.0, 1e-13, -1e-13, 1e-12, -1e-12] {
            let mut events = Vec::new();
            assert!(curated_reaction_extent(
                Ok(extent),
                &model,
                reaction,
                VesselId(0),
                true,
                &mut events
            )
            .is_none());
            assert!(
                matches!(events.as_slice(), [Event::OrgReacted { extent: Moles(0.0), boundary, .. }] if !boundary.is_empty())
            );
        }
        for extent in [-1e-11, 1e-11] {
            let mut events = Vec::new();
            assert_eq!(
                curated_reaction_extent(
                    Ok(extent),
                    &model,
                    reaction,
                    VesselId(0),
                    true,
                    &mut events
                ),
                Some(extent)
            );
            assert!(events.is_empty());
        }
    }
}
