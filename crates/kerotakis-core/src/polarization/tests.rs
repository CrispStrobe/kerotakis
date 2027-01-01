use super::*;
use crate::electrochemistry::TafelDirection;

fn reaction(direction: TafelDirection, equilibrium: f64, j0: f64) -> PolarizationReaction {
    PolarizationReaction {
        id: format!("{direction:?}"),
        parameter_record_id: None,
        equilibrium_potential_she_v: equilibrium,
        kinetics: ElectrodeKineticModel::DirectionalTafel {
            direction,
            exchange_current_density_a_per_m2: j0,
            tafel_slope_v_per_decade: 0.12,
            electrons_per_extent: 1.0,
        },
        reactive_area_ratio: 1.0,
        film_resistance_ohm_m2: 0.0,
        limiting_current_anodic_a_per_m2: None,
        limiting_current_cathodic_a_per_m2: None,
    }
}

fn observation(potential: f64, current_density: f64) -> PolarizationObservation {
    PolarizationObservation {
        measured_potential_v: potential - 0.210,
        measured_current_a: current_density * 2.0e-4,
        geometric_area_m2: 2.0e-4,
        temperature_k: 298.15,
        reference: PotentialReference::DeclaredOffset {
            label: "declared laboratory reference".into(),
            volts_vs_she: 0.210,
        },
        sweep_rate_v_per_s: 0.0,
        time_s: None,
    }
}

#[test]
fn reference_area_and_capacitance_are_explicit() {
    let model = PolarizationModel {
        reactions: vec![reaction(TafelDirection::Anodic, -0.4, 0.2)],
        double_layer_capacitance_f_per_m2: 0.5,
    };
    let mut point = observation(-0.4, 0.0);
    point.sweep_rate_v_per_s = 0.002;
    let prediction = model.predict_current_density(&point).unwrap();
    assert!((prediction.potential_she_v + 0.4).abs() < 1e-12);
    assert!((prediction.faradaic_current_density_a_per_m2 - 0.2).abs() < 1e-12);
    assert!((prediction.capacitive_current_density_a_per_m2 - 0.001).abs() < 1e-12);
}

#[test]
fn fits_a_mixed_whole_curve_and_reports_holdout() {
    let truth = PolarizationModel {
        reactions: vec![
            reaction(TafelDirection::Anodic, -0.42, 0.08),
            reaction(TafelDirection::Cathodic, -0.05, 0.003),
        ],
        double_layer_capacitance_f_per_m2: 0.0,
    };
    let observations: Vec<_> = (-30..=30)
        .map(|step| {
            let potential = -0.5 + step as f64 * 0.01;
            let shell = observation(potential, 0.0);
            let current = truth
                .predict_current_density(&shell)
                .unwrap()
                .total_current_density_a_per_m2;
            observation(potential, current)
        })
        .collect();
    let mut initial = truth.clone();
    initial.reactions[0].kinetics = ElectrodeKineticModel::DirectionalTafel {
        direction: TafelDirection::Anodic,
        exchange_current_density_a_per_m2: 0.03,
        tafel_slope_v_per_decade: 0.12,
        electrons_per_extent: 1.0,
    };
    let fit = fit_polarization_curve(
        &initial,
        &observations,
        &[FitParameter {
            selector: FitSelector::ExchangeCurrentDensity { reaction: 0 },
            lower: 0.005,
            upper: 0.2,
            initial: 0.03,
            scale: FitScale::Log,
        }],
        FitOptions {
            current_scale_a_per_m2: 0.01,
            ..FitOptions::default()
        },
    )
    .unwrap();
    assert!((fit.parameters[0].value - 0.08).abs() < 1e-5);
    assert!(fit.diagnostics.signed_rmse_a_per_m2 < 1e-5);
    assert!(fit.diagnostics.holdout_signed_rmse_a_per_m2.unwrap() < 1e-5);
    assert_eq!(fit.diagnostics.jacobian_rank, 1);
}

#[test]
fn refuses_unidentifiable_duplicate_scales() {
    let model = PolarizationModel {
        reactions: vec![reaction(TafelDirection::Anodic, -0.4, 0.1)],
        double_layer_capacitance_f_per_m2: 0.0,
    };
    let observations: Vec<_> = (0..12)
        .map(|step| observation(-0.5 + step as f64 * 0.02, 0.1))
        .collect();
    let error = fit_polarization_curve(
        &model,
        &observations,
        &[
            FitParameter {
                selector: FitSelector::ExchangeCurrentDensity { reaction: 0 },
                lower: 0.01,
                upper: 1.0,
                initial: 0.1,
                scale: FitScale::Log,
            },
            FitParameter {
                selector: FitSelector::ReactiveAreaRatio { reaction: 0 },
                lower: 0.1,
                upper: 2.0,
                initial: 1.0,
                scale: FitScale::Linear,
            },
        ],
        FitOptions::default(),
    )
    .unwrap_err();
    assert_eq!(
        error,
        PolarizationError::InvalidFit(
            "the selected parameters are not independently identifiable from this curve"
        )
    );
}

#[test]
fn refuses_missing_reference_metadata() {
    let mut point = observation(0.0, 0.0);
    point.reference = PotentialReference::DeclaredOffset {
        label: String::new(),
        volts_vs_she: 0.0,
    };
    assert!(point.validate().is_err());
}

#[test]
fn fit_selectors_reach_transport_and_passivation_parameters() {
    let model = PolarizationModel {
        reactions: vec![PolarizationReaction {
            id: "passive".into(),
            parameter_record_id: None,
            equilibrium_potential_she_v: -0.4,
            kinetics: ElectrodeKineticModel::ActivePassive {
                exchange_current_density_a_per_m2: 0.1,
                active_tafel_slope_v_per_decade: 0.1,
                electrons_per_extent: 2.0,
                passivation_onset_potential_v: 0.2,
                transition_potential_frame: crate::electrochemistry::PotentialFrame::Overpotential,
                passive_current_density_a_per_m2: 0.01,
                transpassive: Some(crate::electrochemistry::TranspassiveBranch {
                    onset_potential_v: 0.8,
                    tafel_slope_v_per_decade: 0.2,
                }),
            },
            reactive_area_ratio: 1.0,
            film_resistance_ohm_m2: 0.0,
            limiting_current_anodic_a_per_m2: None,
            limiting_current_cathodic_a_per_m2: None,
        }],
        double_layer_capacitance_f_per_m2: 0.0,
    };
    let parameter = |selector, lower, upper| FitParameter {
        selector,
        lower,
        upper,
        initial: lower,
        scale: FitScale::Linear,
    };
    let parameters = vec![
        parameter(
            FitSelector::PassivationOnsetPotential { reaction: 0 },
            0.1,
            0.3,
        ),
        parameter(
            FitSelector::PassiveCurrentDensity { reaction: 0 },
            0.005,
            0.02,
        ),
        parameter(
            FitSelector::TranspassiveOnsetPotential { reaction: 0 },
            0.6,
            1.0,
        ),
        parameter(
            FitSelector::TranspassiveTafelSlope { reaction: 0 },
            0.1,
            0.3,
        ),
        parameter(FitSelector::LimitingCurrentAnodic { reaction: 0 }, 1.0, 3.0),
    ];
    let changed = apply_point(&model, &parameters, &[0.5; 5]).unwrap();
    let ElectrodeKineticModel::ActivePassive {
        passivation_onset_potential_v,
        passive_current_density_a_per_m2,
        transpassive: Some(transpassive),
        ..
    } = changed.reactions[0].kinetics
    else {
        panic!("active/passive model changed kind")
    };
    assert!((passivation_onset_potential_v - 0.2).abs() < 1e-12);
    assert!((passive_current_density_a_per_m2 - 0.0125).abs() < 1e-12);
    assert!((transpassive.onset_potential_v - 0.8).abs() < 1e-12);
    assert!((transpassive.tafel_slope_v_per_decade - 0.2).abs() < 1e-12);
    assert_eq!(
        changed.reactions[0].limiting_current_anodic_a_per_m2,
        Some(2.0)
    );
}
