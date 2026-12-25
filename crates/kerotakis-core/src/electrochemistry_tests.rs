//! Unit tests for electrochemistry models and cell equilibria.

use super::*;

#[test]
fn galvanostatic_round_trips() {
    let ctrl = CellControl::Galvanostatic { current_amps: 0.5 };
    let json = serde_json::to_string(&ctrl).unwrap();
    let loaded: CellControl = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, ctrl);
}

#[test]
fn ir_drop_scales_linearly() {
    let limits = TransportLimits {
        solution_resistance_ohm: 10.0,
        limiting_current_cathodic: None,
        limiting_current_anodic: None,
    };
    assert!((limits.ir_drop(0.5) - 5.0).abs() < 1e-10);
}

#[test]
fn passivating_surface_reduces_active_area() {
    let cov = SurfaceCoverage {
        theta: 0.8,
        effect: PassivationEffect::Passivating,
    };
    assert!((cov.active_fraction() - 0.2).abs() < 1e-10);
}

#[test]
fn conductive_deposit_leaves_full_area() {
    let cov = SurfaceCoverage {
        theta: 0.9,
        effect: PassivationEffect::Conductive,
    };
    assert!((cov.active_fraction() - 1.0).abs() < 1e-10);
}

#[test]
fn butler_volmer_zero_at_equilibrium() {
    let j = butler_volmer(0.01, 0.5, 0.5, 0.0, 298.15);
    assert!(j.abs() < 1e-15);
}

#[test]
fn butler_volmer_anodic_positive() {
    let j = butler_volmer(0.01, 0.5, 0.5, 0.1, 298.15);
    assert!(j > 0.0);
}

#[test]
fn butler_volmer_cathodic_negative() {
    let j = butler_volmer(0.01, 0.5, 0.5, -0.1, 298.15);
    assert!(j < 0.0);
}

#[test]
fn tafel_agrees_with_bv_at_high_eta() {
    let j0 = 0.001;
    let alpha = 0.5;
    let t = 298.15;
    let eta = 0.3;
    let j_bv = butler_volmer(j0, alpha, alpha, eta, t);
    let eta_tafel = tafel_overpotential(j_bv, j0, alpha, t);
    assert!((eta - eta_tafel).abs() < 0.01);
}

#[test]
fn directional_tafel_retains_the_measured_branch() {
    let model = ElectrodeKineticModel::DirectionalTafel {
        direction: TafelDirection::Cathodic,
        exchange_current_density_a_per_m2: 0.017,
        tafel_slope_v_per_decade: 0.14,
        electrons_per_extent: 2.0,
    };
    assert!((model.current_density(0.0, 289.15) + 0.017).abs() < 1e-15);
    assert!((model.current_density(-0.14, 289.15) + 0.17).abs() < 1e-12);
    assert!(model.current_density(0.14, 289.15) < 0.0);
}

#[test]
fn active_passive_law_has_active_plateau_and_transpassive_regions() {
    let model = ElectrodeKineticModel::ActivePassive {
        exchange_current_density_a_per_m2: 1.0e-3,
        active_tafel_slope_v_per_decade: 0.050,
        electrons_per_extent: 2.0,
        passivation_onset_potential_v: 0.20,
        transition_potential_frame: PotentialFrame::Overpotential,
        passive_current_density_a_per_m2: 0.02,
        transpassive: Some(TranspassiveBranch {
            onset_potential_v: 0.80,
            tafel_slope_v_per_decade: 0.10,
        }),
    };
    assert!((model.current_density(0.10, 298.15) - 0.1).abs() < 1e-12);
    assert!((model.current_density(0.30, 298.15) - 0.02).abs() < 1e-12);
    assert!((model.current_density(0.90, 298.15) - 0.2).abs() < 1e-12);
    assert!(ElectrodeKineticModel::ActivePassive {
        exchange_current_density_a_per_m2: 1.0e-3,
        active_tafel_slope_v_per_decade: 0.050,
        electrons_per_extent: 2.0,
        passivation_onset_potential_v: 0.20,
        transition_potential_frame: PotentialFrame::Overpotential,
        passive_current_density_a_per_m2: 0.02,
        transpassive: Some(TranspassiveBranch {
            onset_potential_v: 0.10,
            tafel_slope_v_per_decade: 0.10,
        }),
    }
    .validate()
    .is_err());
}

#[test]
fn active_passive_transitions_use_their_declared_potential_frame() {
    let absolute = ElectrodeKineticModel::ActivePassive {
        exchange_current_density_a_per_m2: 1.0e-8,
        active_tafel_slope_v_per_decade: 0.10,
        electrons_per_extent: 2.0,
        passivation_onset_potential_v: 0.20,
        transition_potential_frame: PotentialFrame::StandardHydrogen,
        passive_current_density_a_per_m2: 0.02,
        transpassive: None,
    };
    // At E_eq=-0.5 V, an overpotential-only interpretation would already
    // passivate both points. Their absolute SHE coordinates do not.
    assert!((absolute.current_density_at(0.10, -0.50, 298.15) - 1.0e-2).abs() < 1e-12);
    assert!((absolute.current_density_at(0.30, -0.50, 298.15) - 0.02).abs() < 1e-12);
    assert!(absolute.current_density(0.60, 298.15).is_nan());

    let declared = ElectrodeKineticModel::ActivePassive {
        exchange_current_density_a_per_m2: 1.0e-8,
        active_tafel_slope_v_per_decade: 0.10,
        electrons_per_extent: 2.0,
        transition_potential_frame: PotentialFrame::DeclaredReference {
            volts_vs_she: 0.210,
        },
        passivation_onset_potential_v: 0.0,
        passive_current_density_a_per_m2: 0.02,
        transpassive: None,
    };
    assert!(declared.current_density_at(0.20, -0.50, 298.15) > 0.02);
    assert!((declared.current_density_at(0.22, -0.50, 298.15) - 0.02).abs() < 1e-12);
}

#[test]
fn legacy_active_passive_json_defaults_to_overpotential() {
    let legacy = serde_json::json!({
        "model": "active_passive",
        "exchange_current_density_a_per_m2": 0.001,
        "active_tafel_slope_v_per_decade": 0.05,
        "electrons_per_extent": 2.0,
        "passivation_onset_overpotential_v": 0.2,
        "passive_current_density_a_per_m2": 0.02,
        "transpassive": {
            "onset_overpotential_v": 0.8,
            "tafel_slope_v_per_decade": 0.1
        }
    });
    let model: ElectrodeKineticModel = serde_json::from_value(legacy).unwrap();
    let ElectrodeKineticModel::ActivePassive {
        transition_potential_frame,
        passivation_onset_potential_v,
        transpassive: Some(transpassive),
        ..
    } = model
    else {
        panic!("legacy active/passive record changed kind")
    };
    assert_eq!(transition_potential_frame, PotentialFrame::Overpotential);
    assert_eq!(passivation_onset_potential_v, 0.2);
    assert_eq!(transpassive.onset_potential_v, 0.8);
}

#[test]
fn shipped_her_record_matches_only_its_exact_measured_domain() {
    let activity = 10.0_f64.powf(-7.5);
    let selected = select_exchange_current(
        EXCHANGE_CURRENTS.as_slice(),
        "H+/H2",
        "X5CrNi18-10 stainless steel",
        289.15,
        &[("H+".into(), activity)],
        Some(VAN_EDE_STAINLESS_PREPARATION),
        HydrodynamicCondition {
            rotation_rate_rpm: Some(1200.0),
            ..HydrodynamicCondition::default()
        },
    )
    .unwrap();
    assert_eq!(selected.license, PermissiveDataLicense::CcBy40);
    assert!(matches!(
        selected.kinetics,
        ElectrodeKineticModel::DirectionalTafel {
            direction: TafelDirection::Cathodic,
            exchange_current_density_a_per_m2,
            tafel_slope_v_per_decade,
            ..
        } if (exchange_current_density_a_per_m2 - 1.5e-2).abs() < 1e-15
            && (tafel_slope_v_per_decade - 0.15333333333333332).abs() < 1e-15
    ));
    assert!(matches!(
        select_exchange_current(
            EXCHANGE_CURRENTS.as_slice(),
            "H+/H2",
            "X5CrNi18-10 stainless steel",
            289.15,
            &[("H+".into(), activity)],
            Some(VAN_EDE_STAINLESS_PREPARATION),
            HydrodynamicCondition {
                rotation_rate_rpm: Some(600.0),
                ..HydrodynamicCondition::default()
            },
        ),
        Err(ParameterSelectionError::NoApplicableRecord { .. })
    ));
}

#[test]
fn shipped_orr_record_preserves_branch_scatter_and_requires_its_domain() {
    let activity = 10.0_f64.powf(-7.5);
    let selected = select_exchange_current(
        EXCHANGE_CURRENTS.as_slice(),
        "O2/H2O/OH-",
        "X5CrNi18-10 stainless steel",
        293.15,
        &[("H+".into(), activity)],
        Some(VAN_EDE_STAINLESS_PREPARATION),
        HydrodynamicCondition {
            rotation_rate_rpm: Some(1200.0),
            ..HydrodynamicCondition::default()
        },
    )
    .unwrap();
    assert_eq!(selected.license, PermissiveDataLicense::CcBy40);
    assert!(matches!(
        selected.kinetics,
        ElectrodeKineticModel::DirectionalTafel {
            direction: TafelDirection::Cathodic,
            exchange_current_density_a_per_m2,
            tafel_slope_v_per_decade,
            electrons_per_extent: 4.0,
        } if (exchange_current_density_a_per_m2 - 3.2e-7).abs() < 1e-20
            && (tafel_slope_v_per_decade - 0.17666666666666667).abs() < 1e-15
    ));
    assert_eq!(
        selected.directional_tafel_envelope,
        Some(DirectionalTafelEnvelope {
            exchange_current_density_a_per_m2: ParameterBound {
                minimum: 1.9e-7,
                maximum: 4.2e-7,
            },
            tafel_slope_v_per_decade: ParameterBound {
                minimum: 0.17,
                maximum: 0.18,
            },
            replicate_count: 3,
        })
    );
    assert!(matches!(
        select_exchange_current(
            EXCHANGE_CURRENTS.as_slice(),
            "O2/H2O/OH-",
            "X5CrNi18-10 stainless steel",
            289.15,
            &[("H+".into(), activity)],
            Some(VAN_EDE_STAINLESS_PREPARATION),
            HydrodynamicCondition {
                rotation_rate_rpm: Some(1200.0),
                ..HydrodynamicCondition::default()
            },
        ),
        Err(ParameterSelectionError::NoApplicableRecord { .. })
    ));
}

#[test]
fn condition_scaling_composes_arrhenius_and_arbitrary_activity_orders() {
    let scaling = KineticConditionScaling {
        reference_temperature_k: 298.15,
        activation_enthalpy_j_per_mol: 40_000.0,
        activity_terms: vec![
            ActivityPowerLaw {
                species: "A".into(),
                reference_activity: 0.1,
                exponent: TemperatureDependentExponent::Constant { value: 2.0 },
            },
            ActivityPowerLaw {
                species: "B".into(),
                reference_activity: 1.0,
                exponent: TemperatureDependentExponent::Constant { value: -1.0 },
            },
        ],
        tafel_slope: None,
    };
    let factor = scaling
        .factor(308.15, &[("A".into(), 0.2), ("B".into(), 0.5)])
        .unwrap();
    let thermal = (-40_000.0 / GAS_CONSTANT * (1.0 / 308.15 - 1.0 / 298.15)).exp();
    assert!((factor / (thermal * 8.0) - 1.0).abs() < 1e-12);
    assert!(scaling.factor(308.15, &[("A".into(), 0.2)]).is_err());

    // Apparent activation enthalpies can be negative for composite
    // mechanisms; the generic scaler must preserve rather than censor
    // such a reviewed parameterisation.
    let inverse_thermal = KineticConditionScaling {
        activation_enthalpy_j_per_mol: -10_000.0,
        activity_terms: Vec::new(),
        ..scaling
    };
    assert!(inverse_thermal.factor(308.15, &[]).unwrap() < 1.0);
}

#[test]
fn q345r_candidate_scales_but_stays_outside_the_runtime_allowlist() {
    let selected = EXCHANGE_CURRENTS
        .iter()
        .find(|record| record.id == "han-2018-q345r-fe-dissolution-model")
        .unwrap();
    assert_eq!(
        selected.evidence,
        KineticEvidenceKind::PublishedModelPendingReproduction
    );
    assert!(!selected.reviewed);
    let scaled = selected
        .kinetics_at(353.15, &[("H+".into(), 1.0e-6)])
        .unwrap();
    let expected = (-37_500.0 / GAS_CONSTANT * (1.0 / 353.15 - 1.0 / 298.15)).exp();
    assert!(matches!(
        scaled,
        ElectrodeKineticModel::DirectionalTafel {
            exchange_current_density_a_per_m2,
            ..
        } if (exchange_current_density_a_per_m2 / expected - 1.0).abs() < 1e-12
    ));

    assert!(matches!(
        select_exchange_current(
            EXCHANGE_CURRENTS.as_slice(),
            "Fe+2/Fe",
            "Q345R steel",
            353.15,
            &[("H+".into(), 1.0e-8)],
            Some(HAN_Q345R_PREPARATION),
            HydrodynamicCondition {
                fluid_velocity_m_per_s: Some(0.0),
                ..HydrodynamicCondition::default()
            },
        ),
        Err(ParameterSelectionError::NoApplicableRecord { .. })
    ));
    assert!(selected.validity.accepts(
        303.15,
        &[("H+".into(), 1.0e-8)],
        Some(HAN_Q345R_PREPARATION),
        HydrodynamicCondition {
            fluid_velocity_m_per_s: Some(0.0),
            ..HydrodynamicCondition::default()
        },
    ));
    assert!(!selected.validity.accepts(
        353.15,
        &[("H+".into(), 1.0e-8)],
        Some(HAN_Q345R_PREPARATION),
        HydrodynamicCondition {
            fluid_velocity_m_per_s: Some(0.0),
            ..HydrodynamicCondition::default()
        },
    ));
    assert!(matches!(
        select_exchange_current(
            EXCHANGE_CURRENTS.as_slice(),
            "Fe+2/Fe",
            "Q345R steel",
            303.15,
            &[("H+".into(), 1.0e-6)],
            Some(HAN_Q345R_PREPARATION),
            HydrodynamicCondition {
                fluid_velocity_m_per_s: Some(0.0),
                ..HydrodynamicCondition::default()
            },
        ),
        Err(ParameterSelectionError::NoApplicableRecord { .. })
    ));
    assert!(select_exchange_current(
        EXCHANGE_CURRENTS.as_slice(),
        "Fe+2/Fe",
        "Q345R steel",
        353.15,
        &[("H+".into(), 1.0e-6)],
        Some(HAN_Q345R_PREPARATION),
        HydrodynamicCondition {
            fluid_velocity_m_per_s: Some(0.0),
            ..HydrodynamicCondition::default()
        },
    )
    .is_err());
}

#[test]
fn printed_q345r_equations_do_not_reproduce_the_cited_model_current() {
    let temperature_k = 303.15;
    let proton_activity = 1.0e-6;
    let domain = [("H+".into(), proton_activity)];
    let candidate = |id: &str| {
        EXCHANGE_CURRENTS
            .iter()
            .find(|record| record.id == id)
            .unwrap()
            .kinetics_at(temperature_k, &domain)
            .unwrap()
    };
    let pkw = 29.3868 - 0.0737549 * temperature_k + 7.747881e-5 * temperature_k * temperature_k;
    let nernst_decade = 2.303 * GAS_CONSTANT * temperature_k / FARADAY;
    let oxygen_equilibrium_v = 0.401 - nernst_decade * (6.0 - pkw);
    let proton_equilibrium_v = -nernst_decade * 6.0;
    let water_equilibrium_v = -0.828 - nernst_decade * (6.0 - pkw);
    let viscosity_ratio = 10.0_f64.powf(
        (1.3272 * (293.15 - temperature_k) - 0.001053 * (293.15 - temperature_k).powi(2))
            / (temperature_k - 168.15),
    );
    let diffusion_layer_m =
        (-5.0e-5 * temperature_k.powi(2) + 3.015e-2 * temperature_k - 4.144) / 1000.0;
    let oxygen_diffusivity = 2.3e-9 * temperature_k / 298.15 / viscosity_ratio;
    let proton_diffusivity = 9.31e-9 * temperature_k / 298.15 / viscosity_ratio;
    let reactions = [
        PartialReaction {
            id: "Fe+2/Fe",
            parameter_record_id: None,
            equilibrium_potential_v: -0.447,
            kinetics: candidate("han-2018-q345r-fe-dissolution-model"),
            reactive_area_ratio: 1.0,
            film_resistance_ohm_m2: 0.0,
            limiting_current_anodic_a_per_m2: None,
            limiting_current_cathodic_a_per_m2: None,
        },
        PartialReaction {
            id: "O2/H2O/OH-",
            parameter_record_id: None,
            equilibrium_potential_v: oxygen_equilibrium_v,
            kinetics: candidate("han-2018-q345r-oxygen-reduction-model"),
            reactive_area_ratio: 1.0,
            film_resistance_ohm_m2: 0.0,
            limiting_current_anodic_a_per_m2: None,
            limiting_current_cathodic_a_per_m2: Some(limiting_current_density_si(
                4.0,
                oxygen_diffusivity,
                0.08 / 32.0,
                diffusion_layer_m,
            )),
        },
        PartialReaction {
            id: "H+/H2",
            parameter_record_id: None,
            equilibrium_potential_v: proton_equilibrium_v,
            kinetics: candidate("han-2018-q345r-proton-reduction-model"),
            reactive_area_ratio: 1.0,
            film_resistance_ohm_m2: 0.0,
            limiting_current_anodic_a_per_m2: None,
            limiting_current_cathodic_a_per_m2: Some(limiting_current_density_si(
                1.0,
                proton_diffusivity,
                1.0e-3,
                diffusion_layer_m,
            )),
        },
        PartialReaction {
            id: "H2O/H2/OH-",
            parameter_record_id: None,
            equilibrium_potential_v: water_equilibrium_v,
            kinetics: candidate("han-2018-q345r-water-reduction-model"),
            reactive_area_ratio: 1.0,
            film_resistance_ohm_m2: 0.0,
            limiting_current_anodic_a_per_m2: None,
            limiting_current_cathodic_a_per_m2: None,
        },
    ];
    let balance = CurrentBalanceSolver::default()
        .solve_mixed_potential(&reactions, temperature_k)
        .unwrap();
    let corrosion_current = balance.partial_currents[0].current_density_a_per_m2;

    // Equations 2-25 as printed reproduce the potential reasonably, but
    // not Table 2's stated model current (0.017 A/m2). This pinned
    // discrepancy is why all four source records remain unreviewed.
    assert!((balance.electrode_potential_v - 0.2415 + 0.807).abs() < 0.002);
    assert!((corrosion_current - 0.0262).abs() < 0.001);
    assert!((corrosion_current - 0.017).abs() > 0.005);
}

#[test]
fn limiting_current_positive() {
    let j_l = limiting_current_density(2.0, 1e-5, 1e-6, 0.05);
    assert!(j_l > 0.0);
}

fn reaction(id: &'static str, equilibrium_potential_v: f64) -> PartialReaction<'static> {
    PartialReaction {
        id,
        parameter_record_id: None,
        equilibrium_potential_v,
        kinetics: ElectrodeKineticModel::ButlerVolmer {
            parameters: ButlerVolmerParams {
                j0: 1.0,
                alpha_a: 0.5,
                alpha_c: 0.5,
                n: 1.0,
            },
        },
        reactive_area_ratio: 1.0,
        film_resistance_ohm_m2: 0.0,
        limiting_current_anodic_a_per_m2: None,
        limiting_current_cathodic_a_per_m2: None,
    }
}

#[test]
fn open_circuit_balances_nonzero_partial_currents() {
    let reactions = [reaction("metal", -1.0), reaction("hydrogen", 0.0)];
    let balance = CurrentBalanceSolver::default()
        .solve_mixed_potential(&reactions, 298.15)
        .unwrap();
    assert!((balance.electrode_potential_v + 0.5).abs() < 1e-8);
    assert!(balance.net_current_density_a_per_m2.abs() < 1e-8);
    assert!(balance.partial_currents[0].current_density_a_per_m2 > 0.0);
    assert!(balance.partial_currents[1].current_density_a_per_m2 < 0.0);
    assert!(balance.partial_currents[0].current_density_a_per_m2.abs() > 1.0);
}

#[test]
fn area_ratio_changes_the_mixed_potential() {
    let anodic = reaction("metal", -1.0);
    let mut cathodic = reaction("hydrogen", 0.0);
    cathodic.reactive_area_ratio = 10.0;
    let balance = CurrentBalanceSolver::default()
        .solve_mixed_potential(&[anodic, cathodic], 298.15)
        .unwrap();
    assert!(balance.electrode_potential_v > -0.5);
}

#[test]
fn connected_cell_enforces_one_current_across_unequal_areas() {
    let left_reactions = [reaction("left-metal", -0.76)];
    let right_reactions = [reaction("right-metal", 0.34)];
    let left = ConnectedElectrode {
        reactions: &left_reactions,
        temperature_k: 298.15,
        geometric_area_m2: 0.01,
    };
    let right = ConnectedElectrode {
        reactions: &right_reactions,
        temperature_k: 298.15,
        geometric_area_m2: 0.02,
    };
    let solver = ConnectedCellSolver {
        minimum_current_amps: -0.1,
        maximum_current_amps: 0.1,
        ..ConnectedCellSolver::default()
    };
    let open = solver
        .solve(left, right, CellControl::OpenCircuit, 2.0)
        .unwrap();
    assert!((open.terminal_voltage_v - 1.10).abs() < 1e-8);

    let driven = solver
        .solve(
            left,
            right,
            CellControl::Potentiostatic { voltage: 1.0 },
            2.0,
        )
        .unwrap();
    assert!(driven.current_amps > 0.0);
    assert!((driven.terminal_voltage_v - 1.0).abs() < 1e-8);
    assert!((driven.left.net_current_density_a_per_m2 * 0.01 - driven.current_amps).abs() < 1e-9);
    assert!((driven.right.net_current_density_a_per_m2 * 0.02 + driven.current_amps).abs() < 1e-9);
    assert!(driven.irreversible_solution_heat_j(10.0).unwrap() > 0.0);
}

#[test]
fn connected_commit_is_atomic_when_second_compartment_refuses() {
    let mut left = crate::Vessel::new(crate::VesselId(1), "left");
    let mut right = crate::Vessel::new(crate::VesselId(2), "right");
    let original_temperature = left.temperature;
    let left_delta = crate::delta::StateDelta::new("connected-test").with_thermal(
        crate::delta::ThermalDelta::SetTemperature(crate::Kelvin(320.0)),
    );
    let right_delta = crate::delta::StateDelta::new("connected-test").with_moles(
        crate::SpeciesId::new("H2O"),
        crate::Phase::Liquid,
        -1.0,
    );
    let error = commit_connected_deltas(&mut left, &left_delta, &mut right, &right_delta, 1e-10)
        .unwrap_err();
    assert!(matches!(error, ConnectedCommitError::Right(_)));
    assert_eq!(left.temperature, original_temperature);
    assert_eq!(right.moles_of(&crate::SpeciesId::new("H2O")).0, 0.0);
}

#[test]
fn transport_limit_caps_one_partial_current() {
    let mut cathodic = reaction("oxygen", 0.0);
    cathodic.limiting_current_cathodic_a_per_m2 = Some(2.0);
    let current = cathodic.current_density(-1.0, 298.15).unwrap();
    assert!(current < 0.0 && current.abs() < 2.0);
}

#[test]
fn interfacial_transport_uses_signed_stoichiometric_fluxes() {
    let transport =
        CurrentLimitModel::DiffusionLayer(crate::heterogeneous::DiffusionLayerTransport {
            diffusivity_m2_per_s: 1e-9,
            bulk_concentration_mol_per_m3: 10.0,
            diffusion_layer_m: 1e-4,
        });
    let (_, depleted) = transport
        .surface_concentration_from_net_production(-5.0e-5)
        .unwrap();
    let (_, accumulated) = transport
        .surface_concentration_from_net_production(5.0e-5)
        .unwrap();
    assert!((depleted - 5.0).abs() < 1e-12);
    assert!((accumulated - 15.0).abs() < 1e-12);

    // One current may consume several species with different
    // stoichiometries; each independently supplies a physical ceiling.
    let one_per_extent = transport.current_density_limit(2.0, 1.0).unwrap();
    let two_per_extent = transport.current_density_limit(2.0, 2.0).unwrap();
    assert!((one_per_extent / two_per_extent - 2.0).abs() < 1e-12);
}

#[test]
fn resistive_film_is_solved_implicitly_and_reduces_current() {
    let bare = reaction("bare", 0.0);
    let mut filmed = bare;
    filmed.id = "filmed";
    filmed.film_resistance_ohm_m2 = 0.1;
    let bare_current = bare.current_density(0.2, 298.15).unwrap();
    let filmed_current = filmed.current_density(0.2, 298.15).unwrap();
    assert!(filmed_current > 0.0);
    assert!(filmed_current < bare_current);
    let activation_drop = filmed_current * filmed.film_resistance_ohm_m2;
    let expected = filmed
        .kinetics
        .current_density(0.2 - activation_drop, 298.15);
    assert!((filmed_current - expected).abs() < 1e-9);
    let balance = CurrentBalanceSolver::default()
        .currents_at(&[filmed], 0.2, 298.15)
        .unwrap();
    let heat = irreversible_ohmic_heat_j(&balance, &[filmed], 0.01, 0.0, 10.0).unwrap();
    assert!(heat > 0.0);
}

#[test]
fn double_layer_transient_separates_charging_from_faradaic_current() {
    let reactions = [reaction("couple", 0.0)];
    let balance = CurrentBalanceSolver::default()
        .solve_transient_control(
            &reactions,
            298.15,
            0.01,
            CellControl::OpenCircuit,
            TransportLimits {
                solution_resistance_ohm: 0.0,
                limiting_current_cathodic: None,
                limiting_current_anodic: None,
            },
            0.2,
            0.2,
            0.01,
        )
        .unwrap();
    assert!(balance.electrode_potential_v > 0.0);
    assert!(balance.electrode_potential_v < 0.2);
    assert!(balance.net_current_density_a_per_m2 > 0.0);
    assert!(balance.capacitive_current_density_a_per_m2 < 0.0);
    assert!(balance.total_current_density_a_per_m2.abs() < 1e-8);
}

#[test]
fn faraday_conversion_is_extensive_in_current_and_time() {
    let one = faradaic_extent_moles(FARADAY, 1.0, 1.0).unwrap();
    let two = faradaic_extent_moles(2.0 * FARADAY, 1.0, 1.0).unwrap();
    assert!((one - 1.0).abs() < 1e-12);
    assert!((two - 2.0).abs() < 1e-12);
}

#[test]
fn kinetic_domains_require_every_declared_activity() {
    let domain = KineticValidityDomain {
        temperature_min_k: 290.0,
        temperature_max_k: 310.0,
        activities: vec![ActivityBound {
            species: "H+".into(),
            minimum: 0.05,
            maximum: 0.2,
        }],
        surface_preparation: "test surface".into(),
        hydrodynamics: HydrodynamicDomain::default(),
        validated_slices: Vec::new(),
        note: "test domain".into(),
    };
    assert!(domain.accepts(
        298.15,
        &[("H+".into(), 0.1)],
        Some("test surface"),
        HydrodynamicCondition::default(),
    ));
    assert!(!domain.accepts(
        298.15,
        &[],
        Some("test surface"),
        HydrodynamicCondition::default(),
    ));
    assert!(!domain.accepts(
        320.0,
        &[("H+".into(), 0.1)],
        Some("test surface"),
        HydrodynamicCondition::default(),
    ));
    assert!(!domain.accepts(
        298.15,
        &[("H+".into(), 0.1)],
        Some("different surface"),
        HydrodynamicCondition::default(),
    ));
}

fn parameter_record(id: &str) -> ExchangeCurrentRecord {
    ExchangeCurrentRecord {
        id: id.into(),
        reaction: "M+2/M".into(),
        electrode_material: "M".into(),
        kinetics: ElectrodeKineticModel::ButlerVolmer {
            parameters: ButlerVolmerParams {
                j0: 1.0,
                alpha_a: 0.5,
                alpha_c: 0.5,
                n: 2.0,
            },
        },
        evidence: KineticEvidenceKind::MeasuredFit,
        scaling: None,
        validity: KineticValidityDomain {
            temperature_min_k: 290.0,
            temperature_max_k: 310.0,
            activities: vec![ActivityBound {
                species: "M+2".into(),
                minimum: 0.01,
                maximum: 0.1,
            }],
            surface_preparation: "project-authored test surface".into(),
            hydrodynamics: HydrodynamicDomain::default(),
            validated_slices: Vec::new(),
            note: "test-only exact parameter".into(),
        },
        source: "project-authored exact test".into(),
        license: PermissiveDataLicense::Mit,
        relative_uncertainty: Some(0.0),
        parameter_envelope: Some(KineticParameterEnvelope {
            exchange_current_density_a_per_m2: ParameterBound {
                minimum: 1.0,
                maximum: 1.0,
            },
            alpha_anodic: ParameterBound {
                minimum: 0.5,
                maximum: 0.5,
            },
            alpha_cathodic: ParameterBound {
                minimum: 0.5,
                maximum: 0.5,
            },
        }),
        directional_tafel_envelope: None,
        uncertainty_note: "exact synthetic test parameter".into(),
        reviewed: true,
    }
}

#[test]
fn parameter_selection_refuses_gaps_and_overlap() {
    let activities = [("M+2".into(), 0.05)];
    let first = parameter_record("first");
    assert_eq!(
        select_exchange_current(
            std::slice::from_ref(&first),
            "M+2/M",
            "M",
            298.15,
            &activities,
            Some("project-authored test surface"),
            HydrodynamicCondition::default(),
        )
        .unwrap()
        .id,
        "first"
    );
    assert!(matches!(
        select_exchange_current(
            std::slice::from_ref(&first),
            "M+2/M",
            "M",
            320.0,
            &activities,
            Some("project-authored test surface"),
            HydrodynamicCondition::default(),
        ),
        Err(ParameterSelectionError::NoApplicableRecord { .. })
    ));
    assert!(matches!(
        select_exchange_current(
            &[first, parameter_record("second")],
            "M+2/M",
            "M",
            298.15,
            &activities,
            Some("project-authored test surface"),
            HydrodynamicCondition::default(),
        ),
        Err(ParameterSelectionError::AmbiguousRecords { .. })
    ));
}

#[test]
fn parameter_selection_enforces_preparation_flow_and_envelope() {
    let activities = [("M+2".into(), 0.05)];
    let mut record = parameter_record("rde-record");
    record.validity.hydrodynamics.rotation_rate_rpm = Some(ParameterBound {
        minimum: 1000.0,
        maximum: 1400.0,
    });
    assert!(select_exchange_current(
        &[record.clone()],
        "M+2/M",
        "M",
        298.15,
        &activities,
        Some("project-authored test surface"),
        HydrodynamicCondition {
            rotation_rate_rpm: Some(1200.0),
            ..HydrodynamicCondition::default()
        },
    )
    .is_ok());
    assert!(select_exchange_current(
        &[record.clone()],
        "M+2/M",
        "M",
        298.15,
        &activities,
        Some("project-authored test surface"),
        HydrodynamicCondition::default(),
    )
    .is_err());
    assert!(select_exchange_current(
        &[record.clone()],
        "M+2/M",
        "M",
        298.15,
        &activities,
        Some("unpolished"),
        HydrodynamicCondition {
            rotation_rate_rpm: Some(1200.0),
            ..HydrodynamicCondition::default()
        },
    )
    .is_err());

    record
        .parameter_envelope
        .as_mut()
        .unwrap()
        .exchange_current_density_a_per_m2
        .maximum = 0.5;
    assert!(select_exchange_current(
        std::slice::from_ref(&record),
        "M+2/M",
        "M",
        298.15,
        &activities,
        Some("project-authored test surface"),
        HydrodynamicCondition {
            rotation_rate_rpm: Some(1200.0),
            ..HydrodynamicCondition::default()
        },
    )
    .is_err());
}

#[test]
fn candidate_joins_full_nernst_quotient_to_reviewed_kinetics() {
    let records = [parameter_record("measured-set")];
    let domain = [("M+2".into(), 0.01)];
    let quotient = [EquilibriumActivity {
        species: "M+2",
        coefficient: -1.0,
        activity: 0.01,
    }];
    let partial = parameterized_partial_reaction(
        &records,
        "M+2/M",
        "M",
        -0.5,
        298.15,
        &domain,
        Some("project-authored test surface"),
        HydrodynamicCondition::default(),
        &quotient,
        1.0,
        None,
        None,
    )
    .unwrap();
    let expected = -0.5 + crate::relations::nernst_slope(crate::Kelvin::STANDARD) / 2.0 * -2.0;
    assert!((partial.equilibrium_potential_v - expected).abs() < 1e-12);
    assert_eq!(partial.parameter_record_id, Some("measured-set"));
}

#[test]
fn vessel_exposes_only_resolved_aqueous_and_owned_gas_activities() {
    let mut vessel = crate::Vessel::new(crate::VesselId(0), "activity cell");
    vessel.solution = Some(crate::SolutionInfo {
        solvent_activity: None,
        scope: crate::SolutionScope::Complete,
        solvent_kg: Some(1.0),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 2.0,
        ionic_strength: 0.1,
        species: vec![crate::SpeciesDetail {
            name: "Zn+2".into(),
            molality: 0.1,
            activity: 0.075,
        }],
        provenance: None,
    });
    assert!(
        (vessel
            .resolved_aqueous_activity(&crate::SpeciesId::new("H+"))
            .unwrap()
            - 0.01)
            .abs()
            < 1e-12
    );
    assert_eq!(
        vessel.resolved_aqueous_activity(&crate::SpeciesId::new("Zn+2")),
        Some(0.075)
    );
    assert_eq!(
        vessel.ideal_gas_activity(&crate::SpeciesId::new("H2")),
        None
    );
    let hydrogen_quotient = [
        ActivityRequirement {
            species: "H+",
            coefficient: -2.0,
            source: ActivitySource::ResolvedAqueous,
        },
        ActivityRequirement {
            species: "H2",
            coefficient: 1.0,
            source: ActivitySource::OwnedIdealGas,
        },
    ];
    assert_eq!(
        resolve_equilibrium_activities(&vessel, &hydrogen_quotient),
        Err(ActivityResolutionError {
            species: "H2".into(),
            source: ActivitySource::OwnedIdealGas,
        })
    );
    let reference_hydrogen = [ActivityRequirement {
        species: "H2",
        coefficient: 1.0,
        source: ActivitySource::StandardStateGas,
    }];
    assert_eq!(
        resolve_equilibrium_activities(&vessel, &reference_hydrogen).unwrap()[0].activity,
        1.0
    );
    let water_is_not_a_standard_gas = [ActivityRequirement {
        species: "water",
        coefficient: 1.0,
        source: ActivitySource::StandardStateGas,
    }];
    assert!(resolve_equilibrium_activities(&vessel, &water_is_not_a_standard_gas).is_err());

    vessel.headspace = crate::Headspace::Sealed {
        volume: crate::Liters(1.0),
    };
    let one_atm_moles = crate::constants::STANDARD_ATMOSPHERE * 1e-3
        / (crate::constants::GAS_CONSTANT * vessel.temperature.0);
    vessel.deposit(
        crate::SpeciesId::new("H2"),
        crate::Moles(one_atm_moles),
        crate::Phase::Gas,
    );
    assert!(
        (vessel
            .ideal_gas_activity(&crate::SpeciesId::new("H2"))
            .unwrap()
            - 1.0)
            .abs()
            < 1e-12
    );
    let activities = resolve_equilibrium_activities(&vessel, &hydrogen_quotient).unwrap();
    let potential = equilibrium_potential_v(0.0, 2.0, 298.15, &activities).unwrap();
    assert!(
        (potential + 2.0 * crate::relations::nernst_slope(crate::Kelvin::STANDARD)).abs() < 1e-12
    );
}

#[test]
fn galvanostatic_control_keeps_current_and_books_ir_drop() {
    let reactions = [reaction("couple", 0.0)];
    let balance = CurrentBalanceSolver::default()
        .solve_control(
            &reactions,
            298.15,
            2.0,
            CellControl::Galvanostatic { current_amps: 4.0 },
            TransportLimits {
                solution_resistance_ohm: 0.25,
                limiting_current_cathodic: None,
                limiting_current_anodic: None,
            },
        )
        .unwrap();
    assert!((balance.net_current_density_a_per_m2 - 2.0).abs() < 1e-8);
    assert!((balance.terminal_potential_v - balance.electrode_potential_v - 1.0).abs() < 1e-8);
}

#[test]
fn a_fully_blocked_surface_has_no_invented_potential() {
    let mut blocked = reaction("blocked", 0.0);
    blocked.reactive_area_ratio = 0.0;
    assert_eq!(
        CurrentBalanceSolver::default().solve_mixed_potential(&[blocked], 298.15),
        Err(ElectrochemistryError::NoActivePartialReactions)
    );
}

#[test]
fn potentiostatic_control_solves_ir_drop_implicitly() {
    let reactions = [reaction("couple", 0.0)];
    let balance = CurrentBalanceSolver::default()
        .solve_control(
            &reactions,
            298.15,
            0.01,
            CellControl::Potentiostatic { voltage: 0.2 },
            TransportLimits {
                solution_resistance_ohm: 10.0,
                limiting_current_cathodic: None,
                limiting_current_anodic: None,
            },
        )
        .unwrap();
    let current = balance.net_current_density_a_per_m2 * 0.01;
    assert!((balance.electrode_potential_v + current * 10.0 - 0.2).abs() < 1e-8);
    assert_eq!(balance.terminal_potential_v, 0.2);
}

#[test]
fn mixed_current_converts_each_half_reaction_to_extent() {
    let reactions = [reaction("metal", -1.0), reaction("hydrogen", 0.0)];
    let balance = CurrentBalanceSolver::default()
        .solve_mixed_potential(&reactions, 298.15)
        .unwrap();
    let extents = balance.extents(&reactions, 0.01, 60.0).unwrap();
    assert_eq!(extents.len(), 2);
    assert!(extents[0].extent_moles > 0.0);
    assert!(extents[1].extent_moles < 0.0);
    assert!((extents[0].extent_moles + extents[1].extent_moles).abs() < 1e-10);
}

#[test]
fn paired_half_reactions_commit_one_conserved_acid_metal_step() {
    const ZINC_TERMS: &[FaradaicTerm<'static>] = &[
        FaradaicTerm {
            reservoir: FaradaicReservoir::ElectrodeSubstrate { electrode: "zinc" },
            coefficient: -1.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "Zn+2",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 1.0,
        },
    ];
    // Anodic convention: H2 -> 2 H+ + 2 e-. Cathodic current makes the
    // signed extent negative and therefore runs these terms backward.
    const HYDROGEN_TERMS: &[FaradaicTerm<'static>] = &[
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "H2",
                phase: crate::Phase::Gas,
            },
            coefficient: -1.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "H+",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 2.0,
        },
    ];
    let mut zinc = reaction("zinc", -1.0);
    zinc.kinetics = ElectrodeKineticModel::ButlerVolmer {
        parameters: ButlerVolmerParams {
            j0: 1e-3,
            alpha_a: 0.5,
            alpha_c: 0.5,
            n: 2.0,
        },
    };
    let mut hydrogen = reaction("hydrogen", 0.0);
    hydrogen.kinetics = ElectrodeKineticModel::ButlerVolmer {
        parameters: ButlerVolmerParams {
            j0: 1e-3,
            alpha_a: 0.5,
            alpha_c: 0.5,
            n: 2.0,
        },
    };
    let partials = [zinc, hydrogen];
    let halves = [
        FaradaicHalfReaction {
            id: "zinc",
            electrons_produced: 2.0,
            terms: ZINC_TERMS,
        },
        FaradaicHalfReaction {
            id: "hydrogen",
            electrons_produced: 2.0,
            terms: HYDROGEN_TERMS,
        },
    ];
    let balance = CurrentBalanceSolver::default()
        .solve_mixed_potential(&partials, 298.15)
        .unwrap();

    let mut vessel = crate::Vessel::new(crate::VesselId(0), "acid cell");
    vessel.electrodes.push(crate::ElectrodeState {
        label: "zinc".into(),
        material: "Zn".into(),
        surface_preparation: None,
        substrate_moles: Some(0.01),
        area_m2: 1e-6,
        roughness: 1.0,
        double_layer_capacitance_f_per_m2: None,
        interfacial_potential_v: None,
        interfacial_species: Vec::new(),
        diagnostics: None,
        deposits: Vec::new(),
    });
    vessel.deposit(
        crate::SpeciesId::new("H+"),
        crate::Moles(1e-6),
        crate::Phase::Aqueous,
    );
    let delta = faradaic_state_delta(&balance, &partials, &halves, 1e-6, 1.0)
        .unwrap()
        .limited_to_inventory(&vessel)
        .unwrap();
    delta.commit_conserved(&mut vessel, 1e-10).unwrap();

    assert!(vessel.moles_of(&crate::SpeciesId::new("Zn+2")).0 > 0.0);
    assert!(vessel.moles_of(&crate::SpeciesId::new("H2")).0 > 0.0);
    assert!(vessel.electrodes[0].substrate_moles.unwrap() < 0.01);
    assert!(vessel.moles_of(&crate::SpeciesId::new("H+")).0 < 1e-15);
    assert!((vessel.moles_of(&crate::SpeciesId::new("H2")).0 - 0.5e-6).abs() < 1e-12);
}

#[test]
fn generic_step_pipeline_resolves_selects_solves_and_limits() {
    const ZINC_QUOTIENT: &[ActivityRequirement<'static>] = &[ActivityRequirement {
        species: "Zn+2",
        coefficient: -1.0,
        source: ActivitySource::ResolvedAqueous,
    }];
    const HYDROGEN_QUOTIENT: &[ActivityRequirement<'static>] = &[
        ActivityRequirement {
            species: "H+",
            coefficient: -2.0,
            source: ActivitySource::ResolvedAqueous,
        },
        ActivityRequirement {
            species: "H2",
            coefficient: 1.0,
            source: ActivitySource::StandardStateGas,
        },
    ];
    const ZINC_TERMS: &[FaradaicTerm<'static>] = &[
        FaradaicTerm {
            reservoir: FaradaicReservoir::ElectrodeSubstrate { electrode: "zinc" },
            coefficient: -1.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "Zn+2",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 1.0,
        },
    ];
    const HYDROGEN_TERMS: &[FaradaicTerm<'static>] = &[
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "H2",
                phase: crate::Phase::Gas,
            },
            coefficient: -1.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "H+",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 2.0,
        },
    ];
    const HYDROGEN_INTERFACE: &[InterfacialTransportTerm<'static>] = &[InterfacialTransportTerm {
        species: "H+",
        coefficient: 2.0,
        transport: CurrentLimitModel::DiffusionLayer(
            crate::heterogeneous::DiffusionLayerTransport {
                diffusivity_m2_per_s: 1e-9,
                bulk_concentration_mol_per_m3: 10.0,
                diffusion_layer_m: 1e-4,
            },
        ),
        zero_bulk_activity_coefficient: None,
    }];

    let mut zinc_record = parameter_record("synthetic-zinc");
    zinc_record.reaction = "Zn+2/Zn".into();
    zinc_record.electrode_material = "Zn".into();
    zinc_record.validity.activities[0].species = "Zn+2".into();
    let mut hydrogen_record = parameter_record("synthetic-hydrogen-on-zinc");
    hydrogen_record.reaction = "H+/H2".into();
    hydrogen_record.electrode_material = "Zn".into();
    hydrogen_record.validity.activities[0].species = "H+".into();
    let records = [zinc_record, hydrogen_record];
    let definitions = [
        ElectrochemicalReactionDefinition {
            id: "Zn+2/Zn",
            standard_reduction_potential_v: -1.0,
            quotient_requirements: ZINC_QUOTIENT,
            kinetic_domain_requirements: ZINC_QUOTIENT,
            surface_availability: SurfaceAvailabilityModel::Explicit { fraction: 1.0 },
            anodic_transport: None,
            cathodic_transport: None,
            anodic_transported_species: None,
            cathodic_transported_species: None,
            interfacial_transport: &[],
            local_equilibrium: None,
            film_resistance: FilmResistanceModel::None,
            anodic_terms: ZINC_TERMS,
            electrons_produced: 2.0,
        },
        ElectrochemicalReactionDefinition {
            id: "H+/H2",
            standard_reduction_potential_v: 0.0,
            quotient_requirements: HYDROGEN_QUOTIENT,
            kinetic_domain_requirements: &HYDROGEN_QUOTIENT[..1],
            surface_availability: SurfaceAvailabilityModel::Explicit { fraction: 1.0 },
            anodic_transport: None,
            cathodic_transport: None,
            anodic_transported_species: None,
            cathodic_transported_species: None,
            interfacial_transport: HYDROGEN_INTERFACE,
            local_equilibrium: None,
            film_resistance: FilmResistanceModel::None,
            anodic_terms: HYDROGEN_TERMS,
            electrons_produced: 2.0,
        },
    ];
    let mut vessel = crate::Vessel::new(crate::VesselId(0), "generic acid cell");
    vessel.electrodes.push(crate::ElectrodeState {
        label: "zinc".into(),
        material: "Zn".into(),
        surface_preparation: Some("project-authored test surface".into()),
        substrate_moles: Some(0.01),
        area_m2: 0.1,
        roughness: 2.0,
        double_layer_capacitance_f_per_m2: None,
        interfacial_potential_v: None,
        interfacial_species: Vec::new(),
        diagnostics: None,
        deposits: Vec::new(),
    });
    vessel.deposit(
        crate::SpeciesId::new("H+"),
        crate::Moles(1e-6),
        crate::Phase::Aqueous,
    );
    vessel.deposit(
        crate::SpeciesId::new("Zn+2"),
        crate::Moles(1e-9),
        crate::Phase::Aqueous,
    );
    vessel.solution = Some(crate::SolutionInfo {
        solvent_activity: None,
        scope: crate::SolutionScope::Complete,
        solvent_kg: Some(1.0),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 2.0,
        ionic_strength: 0.1,
        species: vec![crate::SpeciesDetail {
            name: "Zn+2".into(),
            molality: 0.05,
            activity: 0.05,
        }],
        provenance: None,
    });

    let proposal = propose_electrochemical_step(
        &vessel,
        "zinc",
        &records,
        &definitions,
        60.0,
        HydrodynamicCondition::default(),
        CellControl::OpenCircuit,
        TransportLimits {
            solution_resistance_ohm: 0.0,
            limiting_current_cathodic: None,
            limiting_current_anodic: None,
        },
        CurrentBalanceSolver::default(),
    )
    .unwrap();
    assert!(proposal.accepted_fraction < 1.0);
    assert!(proposal.accepted_fraction > 0.0);
    assert!(proposal.balance.partial_currents[0].current_density_a_per_m2 > 0.0);
    assert!(proposal.balance.partial_currents[1].current_density_a_per_m2 < 0.0);
    assert_eq!(proposal.applied_parameters.len(), 2);
    assert_eq!(
        proposal.applied_parameters[1].record_id,
        "synthetic-hydrogen-on-zinc"
    );
    assert_eq!(proposal.interfacial_conditions.len(), 1);
    let interface = &proposal.interfacial_conditions[0];
    assert_eq!(interface.species, "H+");
    assert!(interface.surface_concentration_mol_per_m3 < 10.0);
    assert!(interface.surface_equilibrium_potential_v < interface.bulk_equilibrium_potential_v);
    assert!(interface.depleted_at_surface || interface.surface_ph.is_some_and(|ph| ph > 2.0));
    let mut committed = vessel.clone();
    proposal
        .accepted_delta
        .commit_conserved(&mut committed, 1e-10)
        .unwrap();
    assert!(committed.moles_of(&crate::SpeciesId::new("H2")).0 > 0.0);
    assert!(committed.moles_of(&crate::SpeciesId::new("H+")).0 < 1e-15);
    assert!(committed.electrodes[0].substrate_moles.unwrap() < 0.01);

    let mut capacitive = vessel.clone();
    capacitive.electrodes[0].double_layer_capacitance_f_per_m2 = Some(0.2);
    capacitive.electrodes[0].interfacial_potential_v = Some(-0.2);
    let transient = propose_electrochemical_step(
        &capacitive,
        "zinc",
        &records,
        &definitions,
        60.0,
        HydrodynamicCondition::default(),
        CellControl::OpenCircuit,
        TransportLimits {
            solution_resistance_ohm: 0.0,
            limiting_current_cathodic: None,
            limiting_current_anodic: None,
        },
        CurrentBalanceSolver::default(),
    )
    .unwrap();
    assert!(transient.accepted_fraction > 0.0 && transient.accepted_fraction < 1.0);
    assert_eq!(
        transient.accepted_delta.electrode_potential_changes.len(),
        1
    );
    transient
        .accepted_delta
        .commit_conserved(&mut capacitive, 1e-10)
        .unwrap();

    let mut clocked = vessel.clone();
    struct ClearSpentAcid;
    impl crate::solve::Equilibrator for ClearSpentAcid {
        fn name(&self) -> &'static str {
            "test-equilibrium"
        }

        fn equilibrate(
            &mut self,
            state: &mut crate::Vessel,
        ) -> Result<Vec<crate::ops::Event>, crate::solve::SolveError> {
            if state.moles_of(&crate::SpeciesId::new("H+")).0 < 1e-15 {
                state.solution = None;
            }
            Ok(Vec::new())
        }
    }
    let mut clock_events = Vec::new();
    let clock_report = crate::clock::advance_with_electrochemistry(
        &mut clocked,
        60.0,
        crate::clock::ClockContext::default(),
        &mut clock_events,
        crate::clock::ElectrochemicalClockConfig {
            electrode_label: "zinc",
            records: &records,
            definitions: &definitions,
            hydrodynamics: HydrodynamicCondition::default(),
            control: CellControl::OpenCircuit,
            transport: TransportLimits {
                solution_resistance_ohm: 0.0,
                limiting_current_cathodic: None,
                limiting_current_anodic: None,
            },
            solver: CurrentBalanceSolver::default(),
            options: ElectrochemicalAdvanceOptions::default(),
        },
        &mut ClearSpentAcid,
    )
    .unwrap();
    assert_eq!(clock_report.segments.len(), 1);
    assert!(clock_report.segments[0].inventory_limited);
    let persisted = clocked.electrodes[0]
        .diagnostics
        .as_ref()
        .expect("the committed clock report remains available to scene clients");
    assert_eq!(persisted.seconds, clock_report.segments[0].seconds);
    assert_eq!(persisted.balance, clock_report.segments[0].balance);
    assert_eq!(
        persisted.interfacial_conditions,
        clock_report.segments[0].interfacial_conditions
    );
    assert_eq!(
        persisted.applied_parameters,
        clock_report.segments[0].applied_parameters
    );
    assert!(persisted.inventory_limited);

    struct FailingEquilibrium;
    impl crate::solve::Equilibrator for FailingEquilibrium {
        fn name(&self) -> &'static str {
            "failing-test-equilibrium"
        }

        fn equilibrate(
            &mut self,
            _state: &mut crate::Vessel,
        ) -> Result<Vec<crate::ops::Event>, crate::solve::SolveError> {
            Err(crate::solve::SolveError::NotConverged {
                reason: None,
                solver: self.name().into(),
                detail: "deliberate rollback probe".into(),
            })
        }
    }
    let mut rolled_back = vessel.clone();
    let original = rolled_back.clone();
    let mut rolled_back_events = Vec::new();
    let failed = crate::clock::advance_with_electrochemistry(
        &mut rolled_back,
        60.0,
        crate::clock::ClockContext::default(),
        &mut rolled_back_events,
        crate::clock::ElectrochemicalClockConfig {
            electrode_label: "zinc",
            records: &records,
            definitions: &definitions,
            hydrodynamics: HydrodynamicCondition::default(),
            control: CellControl::OpenCircuit,
            transport: TransportLimits {
                solution_resistance_ohm: 0.0,
                limiting_current_cathodic: None,
                limiting_current_anodic: None,
            },
            solver: CurrentBalanceSolver::default(),
            options: ElectrochemicalAdvanceOptions::default(),
        },
        &mut FailingEquilibrium,
    );
    assert!(matches!(
        failed,
        Err(crate::clock::ElectrochemicalClockError::Electrochemical(
            ElectrochemicalStepError::Equilibration { .. }
        ))
    ));
    assert_eq!(rolled_back.elapsed_seconds, original.elapsed_seconds);
    assert_eq!(
        rolled_back.moles_of(&crate::SpeciesId::new("H+")).0,
        original.moles_of(&crate::SpeciesId::new("H+")).0
    );
    assert!(rolled_back_events.is_empty());
    assert!(rolled_back.electrodes[0].diagnostics.is_none());

    let mut advanced = vessel;
    let report = advance_electrochemical(
        &mut advanced,
        "zinc",
        &records,
        &definitions,
        60.0,
        HydrodynamicCondition::default(),
        CellControl::OpenCircuit,
        TransportLimits {
            solution_resistance_ohm: 0.0,
            limiting_current_cathodic: None,
            limiting_current_anodic: None,
        },
        CurrentBalanceSolver::default(),
        ElectrochemicalAdvanceOptions::default(),
        &mut |state| {
            if state.moles_of(&crate::SpeciesId::new("H+")).0 < 1e-15 {
                state.solution = None;
            }
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(report.segments.len(), 1);
    assert!(report.segments[0].inventory_limited);
    assert!(report.elapsed_seconds > 0.0 && report.elapsed_seconds < 60.0);
    assert!(matches!(
        report.boundary,
        Some(ElectrochemicalStepError::Activity { .. })
    ));
}

#[test]
fn one_partial_reaction_couples_multiple_surface_activities() {
    use crate::local_equilibrium::{
        LocalEquilibriumComponent, LocalEquilibriumNetwork, LocalEquilibriumReaction,
        LocalEquilibriumSpecies, LocalEquilibriumTerm, LocalEquilibriumValidity,
    };
    const QUOTIENT: &[ActivityRequirement<'static>] = &[
        ActivityRequirement {
            species: "O2",
            coefficient: -1.0,
            source: ActivitySource::ResolvedAqueous,
        },
        ActivityRequirement {
            species: "H+",
            coefficient: -4.0,
            source: ActivitySource::ResolvedAqueous,
        },
    ];
    const TERMS: &[FaradaicTerm<'static>] = &[
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "water",
                phase: crate::Phase::Liquid,
            },
            coefficient: -2.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "O2",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 1.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "H+",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 4.0,
        },
    ];
    const INTERFACE: &[InterfacialTransportTerm<'static>] = &[
        InterfacialTransportTerm {
            species: "O2",
            coefficient: 1.0,
            transport: CurrentLimitModel::TransientDiffusionLayer(
                crate::heterogeneous::DiffusionLayerTransport {
                    diffusivity_m2_per_s: 2.0e-9,
                    bulk_concentration_mol_per_m3: 100.0,
                    diffusion_layer_m: 1.0e-4,
                },
            ),
            zero_bulk_activity_coefficient: None,
        },
        InterfacialTransportTerm {
            species: "H+",
            coefficient: 4.0,
            transport: CurrentLimitModel::TransientDiffusionLayer(
                crate::heterogeneous::DiffusionLayerTransport {
                    diffusivity_m2_per_s: 9.0e-9,
                    bulk_concentration_mol_per_m3: 100.0,
                    diffusion_layer_m: 1.0e-4,
                },
            ),
            zero_bulk_activity_coefficient: None,
        },
        InterfacialTransportTerm {
            species: "O2-bound",
            coefficient: 0.0,
            transport: CurrentLimitModel::TransientDiffusionLayer(
                crate::heterogeneous::DiffusionLayerTransport {
                    diffusivity_m2_per_s: 2.0e-9,
                    bulk_concentration_mol_per_m3: 100.0,
                    diffusion_layer_m: 1.0e-4,
                },
            ),
            zero_bulk_activity_coefficient: None,
        },
    ];
    const OXYGEN_POOL: &[LocalEquilibriumComponent<'static>] = &[LocalEquilibriumComponent {
        id: "oxygen-pool",
        amount: 1.0,
    }];
    const LOCAL_SPECIES: &[LocalEquilibriumSpecies<'static>] = &[
        LocalEquilibriumSpecies {
            id: "O2",
            charge: 0,
            activity_coefficient: 1.0,
            components: OXYGEN_POOL,
        },
        LocalEquilibriumSpecies {
            id: "O2-bound",
            charge: 0,
            activity_coefficient: 1.0,
            components: OXYGEN_POOL,
        },
    ];
    const LOCAL_TERMS: &[LocalEquilibriumTerm<'static>] = &[
        LocalEquilibriumTerm {
            species: "O2",
            coefficient: -1.0,
        },
        LocalEquilibriumTerm {
            species: "O2-bound",
            coefficient: 1.0,
        },
    ];
    const LOCAL_REACTIONS: &[LocalEquilibriumReaction<'static>] = &[LocalEquilibriumReaction {
        id: "oxygen-binding",
        terms: LOCAL_TERMS,
        log10_equilibrium_constant: 0.0,
    }];

    let mut record = parameter_record("synthetic-acid-oxygen-reduction");
    record.reaction = "O2/H2O".into();
    record.electrode_material = "Pt".into();
    record.validity.activities[0].species = "H+".into();
    record.kinetics = ElectrodeKineticModel::ButlerVolmer {
        parameters: ButlerVolmerParams {
            j0: 1.0,
            alpha_a: 0.5,
            alpha_c: 0.5,
            n: 4.0,
        },
    };
    let definition = ElectrochemicalReactionDefinition {
        id: "O2/H2O",
        standard_reduction_potential_v: 1.229,
        quotient_requirements: QUOTIENT,
        kinetic_domain_requirements: &QUOTIENT[1..],
        surface_availability: SurfaceAvailabilityModel::Explicit { fraction: 1.0 },
        anodic_transport: None,
        cathodic_transport: None,
        anodic_transported_species: None,
        cathodic_transported_species: None,
        interfacial_transport: INTERFACE,
        local_equilibrium: Some(InterfacialLocalEquilibrium {
            network: LocalEquilibriumNetwork {
                species: LOCAL_SPECIES,
                reactions: LOCAL_REACTIONS,
            },
            validity: LocalEquilibriumValidity {
                minimum_temperature_k: 273.15,
                maximum_temperature_k: 323.15,
                maximum_relaxation_time_s: 1.0e-5,
                minimum_timescale_separation: 100.0,
            },
        }),
        film_resistance: FilmResistanceModel::None,
        anodic_terms: TERMS,
        electrons_produced: 4.0,
    };
    let mut vessel = crate::Vessel::new(crate::VesselId(7), "coupled interface");
    vessel.electrodes.push(crate::ElectrodeState {
        label: "working".into(),
        material: "Pt".into(),
        surface_preparation: Some("project-authored test surface".into()),
        substrate_moles: None,
        area_m2: 0.01,
        roughness: 1.0,
        double_layer_capacitance_f_per_m2: None,
        interfacial_potential_v: None,
        interfacial_species: Vec::new(),
        diagnostics: None,
        deposits: Vec::new(),
    });
    vessel.deposit(
        crate::SpeciesId::new("water"),
        crate::Moles(55.5),
        crate::Phase::Liquid,
    );
    vessel.deposit(
        crate::SpeciesId::new("H+"),
        crate::Moles(0.1),
        crate::Phase::Aqueous,
    );
    vessel.deposit(
        crate::SpeciesId::new("O2"),
        crate::Moles(0.1),
        crate::Phase::Aqueous,
    );
    vessel.solution = Some(crate::SolutionInfo {
        solvent_activity: None,
        scope: crate::SolutionScope::Complete,
        solvent_kg: Some(1.0),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 1.0,
        ionic_strength: 0.1,
        species: vec![crate::SpeciesDetail {
            name: "O2".into(),
            molality: 0.1,
            activity: 0.1,
        }],
        provenance: None,
    });

    let proposal = propose_electrochemical_step(
        &vessel,
        "working",
        std::slice::from_ref(&record),
        &[definition],
        0.01,
        HydrodynamicCondition::default(),
        CellControl::Potentiostatic { voltage: 1.0 },
        TransportLimits {
            solution_resistance_ohm: 0.0,
            limiting_current_cathodic: None,
            limiting_current_anodic: None,
        },
        CurrentBalanceSolver::default(),
    )
    .unwrap();
    assert_eq!(proposal.interfacial_conditions.len(), 3);
    let condition = |species| {
        proposal
            .interfacial_conditions
            .iter()
            .find(|condition| condition.species == species)
            .unwrap()
    };
    assert!(condition("O2").surface_concentration_mol_per_m3 < 100.0);
    assert!(condition("H+").surface_concentration_mol_per_m3 < 100.0);
    let local_quotient = condition("O2-bound").surface_activity / condition("O2").surface_activity;
    assert!(local_quotient.log10().abs() < 1e-9);
    assert!(
        (condition("O2").surface_concentration_mol_per_m3
            - condition("O2-bound").surface_concentration_mol_per_m3)
            .abs()
            < 1e-8
    );
    assert_eq!(
        proposal.interfacial_conditions[0].surface_equilibrium_potential_v,
        proposal.interfacial_conditions[1].surface_equilibrium_potential_v
    );
    assert!(
        proposal.interfacial_conditions[0].surface_equilibrium_potential_v
            < proposal.interfacial_conditions[0].bulk_equilibrium_potential_v
    );
    assert_eq!(
        proposal
            .accepted_delta
            .electrode_interfacial_species_changes
            .len(),
        3
    );
    let first_oxygen = proposal.interfacial_conditions[0].surface_concentration_mol_per_m3;
    proposal
        .accepted_delta
        .commit_conserved(&mut vessel, 1e-10)
        .unwrap();
    assert_eq!(vessel.electrodes[0].interfacial_species.len(), 3);
    let next = propose_electrochemical_step(
        &vessel,
        "working",
        std::slice::from_ref(&record),
        &[definition],
        0.01,
        HydrodynamicCondition::default(),
        CellControl::Potentiostatic { voltage: 1.0 },
        TransportLimits {
            solution_resistance_ohm: 0.0,
            limiting_current_cathodic: None,
            limiting_current_anodic: None,
        },
        CurrentBalanceSolver::default(),
    )
    .unwrap();
    assert!(next.interfacial_conditions[0].surface_concentration_mol_per_m3 < first_oxygen);

    let mut unequal_terms = [INTERFACE[0], INTERFACE[1], INTERFACE[2]];
    unequal_terms[2].transport =
        CurrentLimitModel::TransientDiffusionLayer(crate::heterogeneous::DiffusionLayerTransport {
            diffusivity_m2_per_s: 8.0e-9,
            bulk_concentration_mol_per_m3: 100.0,
            diffusion_layer_m: 1.0e-4,
        });
    let unequal = ElectrochemicalReactionDefinition {
        interfacial_transport: &unequal_terms,
        ..definition
    };
    assert!(validate_local_equilibrium_coupling(&unequal, 298.15, 0.01)
        .unwrap_err()
        .contains("common diffusion relaxation time"));

    let mut disequilibrated_terms = [INTERFACE[0], INTERFACE[1], INTERFACE[2]];
    disequilibrated_terms[2].transport =
        CurrentLimitModel::TransientDiffusionLayer(crate::heterogeneous::DiffusionLayerTransport {
            diffusivity_m2_per_s: 2.0e-9,
            bulk_concentration_mol_per_m3: 99.0,
            diffusion_layer_m: 1.0e-4,
        });
    let disequilibrated = ElectrochemicalReactionDefinition {
        interfacial_transport: &disequilibrated_terms,
        ..definition
    };
    assert!(
        validate_local_equilibrium_coupling(&disequilibrated, 298.15, 0.01)
            .unwrap_err()
            .contains("not mutually equilibrated")
    );
    assert!(
        validate_local_equilibrium_coupling(&definition, 350.0, 0.01)
            .unwrap_err()
            .contains("outside")
    );
    assert!(
        validate_local_equilibrium_coupling(&definition, 298.15, 1.0e-6)
            .unwrap_err()
            .contains("too slow")
    );

    let mut steady_terms = [INTERFACE[0], INTERFACE[1], INTERFACE[2]];
    for index in [0, 2] {
        steady_terms[index].transport =
            CurrentLimitModel::DiffusionLayer(crate::heterogeneous::DiffusionLayerTransport {
                diffusivity_m2_per_s: 2.0e-9,
                bulk_concentration_mol_per_m3: 100.0,
                diffusion_layer_m: 1.0e-4,
            });
    }
    let steady = ElectrochemicalReactionDefinition {
        interfacial_transport: &steady_terms,
        ..definition
    };
    assert!(validate_local_equilibrium_coupling(&steady, 298.15, 0.01).is_ok());
    steady_terms[2].transport =
        CurrentLimitModel::DiffusionLayer(crate::heterogeneous::DiffusionLayerTransport {
            diffusivity_m2_per_s: 8.0e-9,
            bulk_concentration_mol_per_m3: 100.0,
            diffusion_layer_m: 1.0e-4,
        });
    let unequal_steady = ElectrochemicalReactionDefinition {
        interfacial_transport: &steady_terms,
        ..definition
    };
    assert!(
        validate_local_equilibrium_coupling(&unequal_steady, 298.15, 0.01)
            .unwrap_err()
            .contains("common mass-transfer coefficient")
    );

    let charged_species = [
        LocalEquilibriumSpecies {
            charge: 1,
            ..LOCAL_SPECIES[0]
        },
        LocalEquilibriumSpecies {
            charge: 1,
            ..LOCAL_SPECIES[1]
        },
        LocalEquilibriumSpecies {
            id: "counterion",
            charge: -1,
            activity_coefficient: 1.0,
            components: OXYGEN_POOL,
        },
    ];
    let charged_terms = [
        INTERFACE[0],
        INTERFACE[2],
        InterfacialTransportTerm {
            species: "counterion",
            coefficient: 0.0,
            transport: CurrentLimitModel::TransientDiffusionLayer(
                crate::heterogeneous::DiffusionLayerTransport {
                    diffusivity_m2_per_s: 2.0e-9,
                    bulk_concentration_mol_per_m3: 200.0,
                    diffusion_layer_m: 1.0e-4,
                },
            ),
            zero_bulk_activity_coefficient: None,
        },
    ];
    let charged_flux = ElectrochemicalReactionDefinition {
        interfacial_transport: &charged_terms,
        local_equilibrium: Some(InterfacialLocalEquilibrium {
            network: LocalEquilibriumNetwork {
                species: &charged_species,
                reactions: LOCAL_REACTIONS,
            },
            ..definition.local_equilibrium.unwrap()
        }),
        ..definition
    };
    // Every species here is on the lumped transient layer, which has no
    // migration model of its own, so a charged flux still refuses. The
    // steady boundary below is what carries this case.
    assert!(
        validate_local_equilibrium_coupling(&charged_flux, 298.15, 0.01)
            .unwrap_err()
            .contains("the transient diffusion layer carries no migration model")
    );
}

/// A charged Faradaic flux across a buffered diffusion layer: the case
/// `validate_local_equilibrium_coupling` refused outright until the
/// Nernst--Planck boundary acquired a caller.
///
/// The electrode reaction is the same synthetic four-electron oxygen
/// couple the neutral fixture above uses. The interfacial network is a
/// generic monoprotic weak acid `HA = H+ + A-`, whose equilibrium constant
/// is derived here from the authored bulk so that the bulk is at
/// equilibrium by construction rather than by a rounded literal.
#[test]
fn a_charged_interfacial_flux_solves_through_the_nernst_planck_boundary() {
    use crate::local_equilibrium::{
        LocalEquilibriumComponent, LocalEquilibriumNetwork, LocalEquilibriumReaction,
        LocalEquilibriumSpecies, LocalEquilibriumTerm, LocalEquilibriumValidity,
    };
    const QUOTIENT: &[ActivityRequirement<'static>] = &[
        ActivityRequirement {
            species: "O2",
            coefficient: -1.0,
            source: ActivitySource::ResolvedAqueous,
        },
        ActivityRequirement {
            species: "H+",
            coefficient: -4.0,
            source: ActivitySource::ResolvedAqueous,
        },
    ];
    const TERMS: &[FaradaicTerm<'static>] = &[
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "water",
                phase: crate::Phase::Liquid,
            },
            coefficient: -2.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "O2",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 1.0,
        },
        FaradaicTerm {
            reservoir: FaradaicReservoir::Bulk {
                species: "H+",
                phase: crate::Phase::Aqueous,
            },
            coefficient: 4.0,
        },
    ];
    const ACID_POOL: &[LocalEquilibriumComponent<'static>] = &[LocalEquilibriumComponent {
        id: "acid-pool",
        amount: 1.0,
    }];
    const PROTON_POOL: &[LocalEquilibriumComponent<'static>] = &[LocalEquilibriumComponent {
        id: "proton-pool",
        amount: 1.0,
    }];
    const ACID_AND_PROTON: &[LocalEquilibriumComponent<'static>] = &[
        LocalEquilibriumComponent {
            id: "acid-pool",
            amount: 1.0,
        },
        LocalEquilibriumComponent {
            id: "proton-pool",
            amount: 1.0,
        },
    ];
    // Bulk, in mol/m^3: 0.1 M protons matching the vessel's pH 1, an equal
    // amount of conjugate base, and 1 M undissociated acid. The network is
    // electroneutral; the Faradaic stoichiometry across it is not.
    const PROTON_BULK: f64 = 100.0;
    const BASE_BULK: f64 = 100.0;
    const ACID_BULK: f64 = 1_000.0;
    const LAYER_M: f64 = 1.0e-4;
    const PROTON_DIFFUSIVITY: f64 = 9.31e-9;
    const BASE_DIFFUSIVITY: f64 = 1.09e-9;
    const ACID_DIFFUSIVITY: f64 = 1.20e-9;
    let log10_equilibrium_constant =
        ((PROTON_BULK / 1_000.0) * (BASE_BULK / 1_000.0) / (ACID_BULK / 1_000.0)).log10();
    let local_species = [
        LocalEquilibriumSpecies {
            id: "HA",
            charge: 0,
            activity_coefficient: 1.0,
            components: ACID_AND_PROTON,
        },
        LocalEquilibriumSpecies {
            id: "H+",
            charge: 1,
            activity_coefficient: 1.0,
            components: PROTON_POOL,
        },
        LocalEquilibriumSpecies {
            id: "A-",
            charge: -1,
            activity_coefficient: 1.0,
            components: ACID_POOL,
        },
    ];
    const DISSOCIATION: &[LocalEquilibriumTerm<'static>] = &[
        LocalEquilibriumTerm {
            species: "HA",
            coefficient: -1.0,
        },
        LocalEquilibriumTerm {
            species: "H+",
            coefficient: 1.0,
        },
        LocalEquilibriumTerm {
            species: "A-",
            coefficient: 1.0,
        },
    ];
    let reactions = [LocalEquilibriumReaction {
        id: "acid-dissociation",
        terms: DISSOCIATION,
        log10_equilibrium_constant,
    }];
    let steady = |diffusivity_m2_per_s, bulk_concentration_mol_per_m3| {
        CurrentLimitModel::DiffusionLayer(crate::heterogeneous::DiffusionLayerTransport {
            diffusivity_m2_per_s,
            bulk_concentration_mol_per_m3,
            diffusion_layer_m: LAYER_M,
        })
    };
    // One physical layer, three different diffusivities. The diffusion-only
    // adapter refuses exactly this, because it needs one common D/L.
    let interface = [
        InterfacialTransportTerm {
            species: "O2",
            coefficient: 1.0,
            transport: steady(2.0e-9, 100.0),
            zero_bulk_activity_coefficient: None,
        },
        InterfacialTransportTerm {
            species: "H+",
            coefficient: 4.0,
            transport: steady(PROTON_DIFFUSIVITY, PROTON_BULK),
            zero_bulk_activity_coefficient: None,
        },
        InterfacialTransportTerm {
            species: "A-",
            coefficient: 0.0,
            transport: steady(BASE_DIFFUSIVITY, BASE_BULK),
            zero_bulk_activity_coefficient: None,
        },
        InterfacialTransportTerm {
            species: "HA",
            coefficient: 0.0,
            transport: steady(ACID_DIFFUSIVITY, ACID_BULK),
            zero_bulk_activity_coefficient: None,
        },
    ];
    let mut record = parameter_record("synthetic-buffered-oxygen-reduction");
    record.reaction = "O2/H2O".into();
    record.electrode_material = "Pt".into();
    record.validity.activities[0].species = "H+".into();
    record.validity.activities[0].minimum = 1.0e-6;
    record.kinetics = ElectrodeKineticModel::ButlerVolmer {
        parameters: ButlerVolmerParams {
            j0: 1.0e-4,
            alpha_a: 0.5,
            alpha_c: 0.5,
            n: 4.0,
        },
    };
    record.parameter_envelope = None;
    let definition = ElectrochemicalReactionDefinition {
        id: "O2/H2O",
        standard_reduction_potential_v: 1.229,
        quotient_requirements: QUOTIENT,
        kinetic_domain_requirements: &QUOTIENT[1..],
        surface_availability: SurfaceAvailabilityModel::Explicit { fraction: 1.0 },
        anodic_transport: None,
        cathodic_transport: None,
        anodic_transported_species: None,
        cathodic_transported_species: None,
        interfacial_transport: &interface,
        local_equilibrium: Some(InterfacialLocalEquilibrium {
            network: LocalEquilibriumNetwork {
                species: &local_species,
                reactions: &reactions,
            },
            validity: LocalEquilibriumValidity {
                minimum_temperature_k: 273.15,
                maximum_temperature_k: 323.15,
                maximum_relaxation_time_s: 1.0e-5,
                minimum_timescale_separation: 1.0,
            },
        }),
        film_resistance: FilmResistanceModel::None,
        anodic_terms: TERMS,
        electrons_produced: 4.0,
    };

    // The validator now names the boundary it selected, and keeps the
    // authored per-species diffusivities rather than one coefficient.
    let validated = validate_local_equilibrium_coupling(&definition, 298.15, 0.01)
        .expect("a charged Faradaic flux over one steady layer is admissible")
        .expect("the definition carries a local-equilibrium network");
    let migration = validated
        .migration
        .as_ref()
        .expect("a charged Faradaic flux selects the Nernst-Planck boundary");
    assert_eq!(migration.layer_thickness_m, LAYER_M);
    assert_eq!(
        migration.diffusivities_m2_per_s,
        vec![ACID_DIFFUSIVITY, PROTON_DIFFUSIVITY, BASE_DIFFUSIVITY]
    );
    assert_eq!(
        migration.bulk_mol_per_m3,
        vec![ACID_BULK, PROTON_BULK, BASE_BULK]
    );

    let mut vessel = crate::Vessel::new(crate::VesselId(11), "buffered interface");
    vessel.electrodes.push(crate::ElectrodeState {
        label: "working".into(),
        material: "Pt".into(),
        surface_preparation: Some("project-authored test surface".into()),
        substrate_moles: None,
        area_m2: 0.01,
        roughness: 1.0,
        double_layer_capacitance_f_per_m2: None,
        interfacial_potential_v: None,
        interfacial_species: Vec::new(),
        diagnostics: None,
        deposits: Vec::new(),
    });
    vessel.deposit(
        crate::SpeciesId::new("water"),
        crate::Moles(55.5),
        crate::Phase::Liquid,
    );
    vessel.deposit(
        crate::SpeciesId::new("H+"),
        crate::Moles(0.1),
        crate::Phase::Aqueous,
    );
    vessel.deposit(
        crate::SpeciesId::new("O2"),
        crate::Moles(0.1),
        crate::Phase::Aqueous,
    );
    vessel.solution = Some(crate::SolutionInfo {
        solvent_activity: None,
        scope: crate::SolutionScope::Complete,
        solvent_kg: Some(1.0),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 1.0,
        ionic_strength: 0.1,
        species: vec![crate::SpeciesDetail {
            name: "O2".into(),
            molality: 0.1,
            activity: 0.1,
        }],
        provenance: None,
    });

    let proposal = propose_electrochemical_step(
        &vessel,
        "working",
        std::slice::from_ref(&record),
        &[definition],
        0.01,
        HydrodynamicCondition::default(),
        CellControl::Potentiostatic { voltage: 0.9 },
        TransportLimits {
            solution_resistance_ohm: 0.0,
            limiting_current_cathodic: None,
            limiting_current_anodic: None,
        },
        CurrentBalanceSolver::default(),
    )
    .unwrap();
    let condition = |species: &str| {
        proposal
            .interfacial_conditions
            .iter()
            .find(|condition| condition.species == species)
            .unwrap_or_else(|| panic!("{species} has an interfacial condition"))
            .clone()
    };

    // 1. The boundary ran, and says so. A species outside the network went
    //    through Fick's law and reports no migration potential rather than
    //    a zero one.
    let potential_v = condition("H+")
        .migration_potential_v
        .expect("the coupled boundary solved the proton's surface");
    assert_eq!(condition("A-").migration_potential_v, Some(potential_v));
    assert_eq!(condition("HA").migration_potential_v, Some(potential_v));
    assert_eq!(condition("O2").migration_potential_v, None);

    // 2. Conservation, computed: the surface the solver returned is
    //    electroneutral to the authored charge tolerance, not merely
    //    inspected for charge after the fact.
    let surface_charge = condition("H+").surface_concentration_mol_per_m3
        - condition("A-").surface_concentration_mol_per_m3;
    assert!(
        surface_charge.abs()
            <= crate::electrodiffusion::NernstPlanckDomain::default().charge_tolerance_mol_per_m3,
        "surface charge {surface_charge} mol/m3"
    );

    // 3. Mass action still holds at the surface, at the same constant the
    //    bulk was built from.
    let surface_quotient = (condition("H+").surface_activity * condition("A-").surface_activity
        / condition("HA").surface_activity)
        .log10();
    assert!(
        (surface_quotient - log10_equilibrium_constant).abs() < 1e-6,
        "surface log10 quotient {surface_quotient} vs {log10_equilibrium_constant}"
    );

    // 4. The migration potential is not decorative: the coupled surface is
    //    a different number from the Fick answer a second implementation
    //    would have produced. Positive flux is consumption at the surface.
    assert!(
        potential_v.abs() > 1e-6,
        "migration potential {potential_v}"
    );
    let extent_flux = proposal.balance.partial_currents[0].current_density_a_per_m2
        / (4.0 * crate::constants::FARADAY);
    let fick_proton = PROTON_BULK + extent_flux * 4.0 * LAYER_M / PROTON_DIFFUSIVITY;
    assert!(
        (fick_proton - condition("H+").surface_concentration_mol_per_m3).abs() > 1e-6,
        "the coupled surface reproduced the diffusion-only answer exactly"
    );

    // 5. A charged flux on the lumped transient layer still refuses; so
    //    does a network whose species do not share one physical layer.
    let mut transient_terms = interface;
    for term in &mut transient_terms[1..] {
        if let CurrentLimitModel::DiffusionLayer(model) = term.transport {
            term.transport = CurrentLimitModel::TransientDiffusionLayer(model);
        }
    }
    assert!(validate_local_equilibrium_coupling(
        &ElectrochemicalReactionDefinition {
            interfacial_transport: &transient_terms,
            ..definition
        },
        298.15,
        0.01,
    )
    .unwrap_err()
    .contains("the transient diffusion layer carries no migration model"));

    let mut split_terms = interface;
    split_terms[3].transport =
        CurrentLimitModel::DiffusionLayer(crate::heterogeneous::DiffusionLayerTransport {
            diffusivity_m2_per_s: ACID_DIFFUSIVITY,
            bulk_concentration_mol_per_m3: ACID_BULK,
            diffusion_layer_m: 2.0 * LAYER_M,
        });
    assert!(validate_local_equilibrium_coupling(
        &ElectrochemicalReactionDefinition {
            interfacial_transport: &split_terms,
            ..definition
        },
        298.15,
        0.01,
    )
    .unwrap_err()
    .contains("one common diffusion-layer thickness"));

    // 6. A bulk that is not electroneutral is refused by both boundaries,
    //    and the message says so rather than naming a missing model.
    let mut charged_bulk_terms = interface;
    charged_bulk_terms[2].transport = steady(BASE_DIFFUSIVITY, BASE_BULK / 2.0);
    let reason = validate_local_equilibrium_coupling(
        &ElectrochemicalReactionDefinition {
            interfacial_transport: &charged_bulk_terms,
            ..definition
        },
        298.15,
        0.01,
    )
    .unwrap_err();
    assert!(
        reason.contains("not mutually equilibrated") || reason.contains("missing a counterion"),
        "{reason}"
    );
}
