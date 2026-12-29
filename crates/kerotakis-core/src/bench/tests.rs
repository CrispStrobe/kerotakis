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

#[test]
fn repeated_collection_uses_only_free_volume_and_keeps_source_layers() {
    use crate::constants::{GAS_CONSTANT, STANDARD_ATMOSPHERE};
    for (temperature, volume_l) in [(298.15, 0.030), (330.0, 0.015)] {
        let mut bench = Bench::new();
        let src = &mut bench.vessels[0];
        src.headspace = Headspace::Sealed {
            volume: Liters(0.1),
        };
        src.deposit(SpeciesId::new("N2"), Moles(0.002), Phase::Gas);
        src.dense_gas.push(crate::vessel::DenseGasLayer {
            species: SpeciesId::new("CO2"),
            moles: Moles(0.002),
        });
        src.refresh_pressure();
        let pressure = src.pressure.0;
        let mut dst = Vessel::new(VesselId(1), "collection_tube");
        dst.temperature = Kelvin(temperature);
        if volume_l != 0.030 {
            dst.headspace = Headspace::Sealed {
                volume: Liters(volume_l),
            };
            dst.refresh_pressure();
        }
        bench.vessels.push(dst);
        let capacity = STANDARD_ATMOSPHERE * volume_l / (1000.0 * GAS_CONSTANT * temperature);
        let collect = |fraction| Operator::TransferGas {
            from: VesselId(0),
            to: VesselId(1),
            fraction,
            dense: false,
        };
        bench.apply_gas_boundary(&collect(0.05)).unwrap();
        assert!((bench.vessels[1].gas_moles().0 - 0.0002).abs() < 1e-14);
        for _ in 0..2 {
            bench.apply_gas_boundary(&collect(1.0)).unwrap();
            let src = &bench.vessels[0];
            let dst = &bench.vessels[1];
            assert!((dst.gas_moles().0 - capacity).abs() < 1e-14);
            assert!((dst.pressure.0 - STANDARD_ATMOSPHERE).abs() < 1e-4);
            let remaining = 0.002 - 0.5 * capacity;
            assert!((src.gas_moles().0 - remaining).abs() < 1e-14);
            assert!((src.dense_gas[0].moles.0 - remaining).abs() < 1e-14);
            assert!((src.pressure.0 / pressure - remaining / 0.002).abs() < 1e-12);
        }
    }
}

#[test]
fn sweep_purges_all_gas_compartments_and_carries_arrivals_out_once() {
    use crate::locality::{LocalRegion, RegionKind};
    use crate::units::Pascal;
    let mut bench = Bench::new();
    let mut dst = Vessel::new(VesselId(1), "collection_tube");
    dst.deposit(SpeciesId::new("N2"), Moles(0.001), Phase::Gas);
    dst.dense_gas.push(crate::vessel::DenseGasLayer {
        species: SpeciesId::new("CO2"),
        moles: Moles(0.001),
    });
    let mut mouth = LocalRegion::new(RegionKind::MouthGas, "test");
    mouth.add_product(SpeciesId::new("O2"), Moles(0.001), Phase::Gas);
    mouth.add_product(SpeciesId::new("water"), Moles(0.005), Phase::Liquid);
    dst.local_regions.push(mouth);
    bench.vessels.push(dst);
    let sweep = Operator::Sweep {
        vessel: VesselId(1),
        pressure: Pascal::ATMOSPHERIC,
    };
    let escaped = |events: &[Event]| -> f64 {
        events
            .iter()
            .filter_map(|e| match e {
                Event::GasEvolved {
                    vessel: VesselId(1),
                    moles,
                    ..
                } => Some(moles.0),
                _ => None,
            })
            .sum()
    };
    let events = bench.apply_gas_boundary(&sweep).unwrap();
    assert!((escaped(&events) - 0.003).abs() < 1e-14);
    for dense in [false, true] {
        bench.vessels[0].deposit(SpeciesId::new("CO2"), Moles(0.005), Phase::Gas);
        let events = bench
            .apply_gas_boundary(&Operator::TransferGas {
                from: VesselId(0),
                to: VesselId(1),
                fraction: 1.0,
                dense,
            })
            .unwrap();
        assert!((escaped(&events) - 0.005).abs() < 1e-14);
        assert_eq!(bench.vessels[0].gas_moles().0, 0.0);
        let dst = &bench.vessels[1];
        assert!(crate::gas_boundary::transferable_gas(dst).next().is_none());
        assert_eq!(dst.local_regions[0].product_moles("water"), 0.005);
        assert!(matches!(dst.headspace, Headspace::Swept { .. }));
        assert_eq!(escaped(&bench.apply_gas_boundary(&sweep).unwrap()), 0.0);
    }
}

#[test]
fn pressure_controlled_collection_expands_and_keeps_arrivals() {
    use crate::units::Pascal;
    let mut bench = Bench::new();
    let mut dst = Vessel::new(VesselId(1), "collection_tube");
    dst.headspace = Headspace::PressureControlled {
        pressure: Pascal::ATMOSPHERIC,
        volume: Liters(0.0),
    };
    bench.vessels.push(dst);
    bench.vessels[0].deposit(SpeciesId::new("N2"), Moles(0.004), Phase::Gas);
    let events = bench
        .apply_gas_boundary(&Operator::TransferGas {
            from: VesselId(0),
            to: VesselId(1),
            fraction: 1.0,
            dense: false,
        })
        .unwrap();
    let dst = &bench.vessels[1];
    assert_eq!(dst.gas_moles().0, 0.004);
    assert_eq!(dst.pressure, Pascal::ATMOSPHERIC);
    assert!(dst.headspace_volume().unwrap().0 > 0.09);
    assert!(events.is_empty());
}

#[test]
fn passive_collection_counts_associating_molecules_during_transfer() {
    use crate::constants::{GAS_CONSTANT, STANDARD_ATMOSPHERE};
    let mut bench = Bench::new();
    bench
        .vessels
        .push(Vessel::new(VesselId(1), "collection_tube"));
    bench.vessels[0].deposit(SpeciesId::new("NO2"), Moles(0.005), Phase::Gas);
    let collect = Operator::TransferGas {
        from: VesselId(0),
        to: VesselId(1),
        fraction: 1.0,
        dense: false,
    };
    for _ in 0..2 {
        bench.apply_gas_boundary(&collect).unwrap();
        let dst = &bench.vessels[1];
        let monomer_capacity =
            STANDARD_ATMOSPHERE * 0.030 / (1000.0 * GAS_CONSTANT * dst.temperature.0);
        assert!(dst.gas_moles().0 > monomer_capacity);
        assert!((dst.pressure.0 - STANDARD_ATMOSPHERE).abs() < 1e-4);
        assert!((bench.vessels[0].gas_moles().0 + dst.gas_moles().0 - 0.005).abs() < 1e-14);
    }
}

#[test]
fn neither_collection_nor_a_purge_accelerates_staged_gas() {
    use crate::locality::{LocalRegion, RegionKind};
    use crate::units::Pascal;
    let mut bench = Bench::new();
    let mut staged = LocalRegion::new(RegionKind::StagedGas, "carbonate-acid-CO2");
    staged.add_product(SpeciesId::new("CO2"), Moles(0.002), Phase::Gas);
    bench.vessels[0].local_regions.push(staged);
    bench.vessels[0].headspace = Headspace::Sealed {
        volume: Liters(0.1),
    };
    bench
        .vessels
        .push(Vessel::new(VesselId(1), "collection_tube"));
    let collect = Operator::TransferGas {
        from: VesselId(0),
        to: VesselId(1),
        fraction: 1.0,
        dense: false,
    };
    bench.apply_gas_boundary(&collect).unwrap();
    assert_eq!(bench.vessels[1].gas_moles().0, 0.0);
    let sweep = Operator::Sweep {
        vessel: VesselId(0),
        pressure: Pascal::ATMOSPHERIC,
    };
    let events = bench.apply_gas_boundary(&sweep).unwrap();
    assert_eq!(events.len(), 1);
    let src = &mut bench.vessels[0];
    assert_eq!(src.local_regions[0].product_moles("CO2"), 0.002);
    let mut events = Vec::new();
    crate::thermal_chemistry::advance_time(src, 5.0, &mut events);
    let released: f64 = events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "CO2" => Some(moles.0),
            _ => None,
        })
        .sum();
    assert!(released > 0.0 && released < 0.002);
    assert_eq!(src.gas_moles().0, 0.0);
    assert!((src.local_regions[0].product_moles("CO2") + released - 0.002).abs() < 1e-14);
}

#[test]
fn foam_counts_independent_gases_once_and_keeps_only_timed_production_continuous() {
    let vessel = VesselId(0);
    let events = [
        Event::GasProduced {
            vessel,
            reaction: "test".into(),
            species: SpeciesId::new("O2"),
            moles: Moles(0.25),
            rate_moles_per_second: 0.125,
        },
        Event::GasEvolved {
            vessel,
            species: SpeciesId::new("O2"),
            moles: Moles(0.25),
        },
        Event::GasEvolved {
            vessel,
            species: SpeciesId::new("CO2"),
            moles: Moles(0.5),
        },
        Event::GasContained {
            vessel: VesselId(1),
            species: SpeciesId::new("CO2"),
            moles: Moles(1.0),
        },
    ];
    assert_eq!(gas_made_this_step(&events, vessel), (0.75, 0.25, Some(2)));
    assert_eq!(
        gas_made_this_step(&events, VesselId(1)),
        (1.0, 0.0, Some(3))
    );
}
