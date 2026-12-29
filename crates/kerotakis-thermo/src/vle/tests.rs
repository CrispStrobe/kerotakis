//! Unit tests for vapour-liquid equilibrium (`crate::vle`).

use super::*;

#[test]
fn pure_water_bubble_point() {
    let mix = [Volatile {
        antoine: WATER,
        x: 1.0,
        gamma: 1.0,
    }];
    let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
    assert!(
        (bp.t_celsius - 100.0).abs() < 0.5,
        "water boils at {:.2} °C",
        bp.t_celsius
    );
}

#[test]
fn pure_water_dew_point() {
    let mix = [Volatile {
        antoine: WATER,
        x: 1.0,
        gamma: 1.0,
    }];
    let dp = dew_point(&mix, ATMOSPHERE_KPA).unwrap();
    assert!(
        (dp.t_celsius - 100.0).abs() < 0.5,
        "water dew point at {:.2} °C",
        dp.t_celsius
    );
}

#[test]
fn pure_methanol_bubble_point() {
    let mix = [Volatile {
        antoine: METHANOL,
        x: 1.0,
        gamma: 1.0,
    }];
    let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
    assert!(
        (bp.t_celsius - 64.7).abs() < 0.5,
        "methanol boils at {:.2} °C (expected ~64.7)",
        bp.t_celsius
    );
}

#[test]
fn pure_isopropanol_boils_at_the_reviewed_temperature() {
    let mix = [Volatile {
        antoine: ISOPROPANOL,
        x: 1.0,
        gamma: 1.0,
    }];
    let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
    assert!(
        (bp.t_celsius - 82.35).abs() < 0.5,
        "isopropanol boils at {:.2} °C (expected ~82.35)",
        bp.t_celsius
    );
    assert!(ISOPROPANOL.pressure_kpa(40.0).is_none());
}

#[test]
fn pure_propanone_bubble_point() {
    let mix = [Volatile {
        antoine: PROPANONE,
        x: 1.0,
        gamma: 1.0,
    }];
    let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
    assert!(
        (bp.t_celsius - 56.1).abs() < 0.5,
        "propanone boils at {:.2} °C (expected ~56.1)",
        bp.t_celsius
    );
}

#[test]
fn pure_ethanoic_acid_bubble_point() {
    let mix = [Volatile {
        antoine: ETHANOIC_ACID,
        x: 1.0,
        gamma: 1.0,
    }];
    let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
    assert!(
        (bp.t_celsius - 117.9).abs() < 0.5,
        "ethanoic acid boils at {:.2} °C (expected ~117.9)",
        bp.t_celsius
    );
}

#[test]
fn bubble_below_dew_for_binary() {
    let mix = [
        Volatile {
            antoine: METHANOL,
            x: 0.5,
            gamma: 1.0,
        },
        Volatile {
            antoine: PROPANONE,
            x: 0.5,
            gamma: 1.0,
        },
    ];
    let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
    let dp = dew_point(&mix, ATMOSPHERE_KPA).unwrap();
    assert!(
        bp.t_celsius < dp.t_celsius,
        "bubble {:.2} should be below dew {:.2}",
        bp.t_celsius,
        dp.t_celsius
    );
}

#[test]
fn tp_flash_subcooled_liquid() {
    // At 20°C, 1 atm: water-ethanol is all liquid
    let mix = [
        Volatile {
            antoine: ETHANOL,
            x: 0.5,
            gamma: 1.0,
        },
        Volatile {
            antoine: WATER,
            x: 0.5,
            gamma: 1.0,
        },
    ];
    let result = tp_flash(&mix, ATMOSPHERE_KPA, 20.0).unwrap();
    assert!(
        result.vapour_fraction < 1e-10,
        "should be all liquid at 20°C, V = {}",
        result.vapour_fraction
    );
}

#[test]
fn tp_flash_superheated_vapour() {
    // At 50°C and 10 kPa, everything is vapour without leaving either
    // component's fitted interval.
    let mix = [
        Volatile {
            antoine: METHANOL,
            x: 0.5,
            gamma: 1.0,
        },
        Volatile {
            antoine: PROPANONE,
            x: 0.5,
            gamma: 1.0,
        },
    ];
    let result = tp_flash(&mix, 10.0, 50.0).unwrap();
    assert!(
        (result.vapour_fraction - 1.0).abs() < 1e-10,
        "should be all vapour at 200°C, V = {}",
        result.vapour_fraction
    );
}

#[test]
fn tp_flash_two_phase() {
    // At bubble point + a few degrees: partial vaporization
    let mix_bp = [
        Volatile {
            antoine: METHANOL,
            x: 0.3,
            gamma: 1.0,
        },
        Volatile {
            antoine: PROPANONE,
            x: 0.7,
            gamma: 1.0,
        },
    ];
    let bp = bubble_point(&mix_bp, ATMOSPHERE_KPA).unwrap();

    // Flash just above the bubble point, inside this close-boiling
    // binary's narrow two-phase interval.
    let mix_flash = [
        Volatile {
            antoine: METHANOL,
            x: 0.3,
            gamma: 1.0,
        },
        Volatile {
            antoine: PROPANONE,
            x: 0.7,
            gamma: 1.0,
        },
    ];
    let result = tp_flash(&mix_flash, ATMOSPHERE_KPA, bp.t_celsius + 0.2).unwrap();
    assert!(
        result.vapour_fraction > 0.0 && result.vapour_fraction < 1.0,
        "should be two-phase just above T_bubble, V = {}",
        result.vapour_fraction
    );
    // The lower-boiling propanone should be enriched in the vapour.
    assert!(
        result.y[1] > result.x[1],
        "propanone should enrich in vapour: y={:.4} vs x={:.4}",
        result.y[1],
        result.x[1]
    );
}

#[test]
fn flash_compositions_sum_to_one() {
    let mix = [
        Volatile {
            antoine: METHANOL,
            x: 0.4,
            gamma: 1.0,
        },
        Volatile {
            antoine: PROPANONE,
            x: 0.6,
            gamma: 1.0,
        },
    ];
    let bp = bubble_point(&mix, ATMOSPHERE_KPA).unwrap();
    let result = tp_flash(&mix, ATMOSPHERE_KPA, bp.t_celsius + 3.0).unwrap();

    let x_sum: f64 = result.x.iter().sum();
    let y_sum: f64 = result.y.iter().sum();
    assert!(
        (x_sum - 1.0).abs() < 1e-10,
        "liquid fractions sum to {}",
        x_sum
    );
    assert!(
        (y_sum - 1.0).abs() < 1e-10,
        "vapour fractions sum to {}",
        y_sum
    );
}

// ── THERMO-006 tests ──────────────────────────────────────────

fn water_component(x: f64) -> FlashComponent {
    FlashComponent {
        volatile: Volatile {
            antoine: WATER,
            x,
            gamma: 1.0,
        },
        delta_hv_kj_per_mol: 40.7, // water at 100°C
        cp_liquid_j_per_mol_k: 75.3,
    }
}

fn ethanol_component(x: f64) -> FlashComponent {
    FlashComponent {
        volatile: Volatile {
            antoine: ETHANOL,
            x,
            gamma: 1.0,
        },
        delta_hv_kj_per_mol: 38.6, // ethanol at 78°C
        cp_liquid_j_per_mol_k: 112.0,
    }
}

#[test]
fn hp_flash_finds_temperature() {
    // Feed 1 mol of 50/50 ethanol/water at a known enthalpy
    let components = [ethanol_component(0.5), water_component(0.5)];
    let total_moles = 1.0;
    // Enthalpy of liquid at 80°C: roughly Σ x_i cp_i (80 - 25) / 1000
    let h_liquid = 0.5 * 112.0 * 55.0 / 1000.0 + 0.5 * 75.3 * 55.0 / 1000.0;

    let result = hp_flash(&components, ATMOSPHERE_KPA, h_liquid, total_moles);
    assert!(result.is_some(), "HP flash should converge");
    let r = result.unwrap();
    // Temperature should be between bubble and dew points
    assert!(
        r.t_celsius > 50.0 && r.t_celsius < 120.0,
        "T = {:.1} °C should be reasonable",
        r.t_celsius
    );
}

#[test]
fn hp_flash_latent_heat_plateau() {
    // Feed enough enthalpy to partially vaporize: the temperature should
    // plateau at the bubble point while latent heat is absorbed.
    let components = [water_component(1.0)];
    let total_moles = 1.0;
    // Enthalpy just above bubble point: liquid heating + small vaporization
    let h_near_boil = 75.3 * 75.0 / 1000.0 + 0.02 * 40.7; // 75°C heating + 2% vaporized
    let result = hp_flash(&components, ATMOSPHERE_KPA, h_near_boil, total_moles);
    assert!(result.is_some());
    let r = result.unwrap();
    // The HP flash should find a temperature near 100°C with some
    // vaporization. For pure water, the flash is either all liquid
    // (below 100°C) or all vapour (above). A true HP flash on a
    // pure component at the boiling point gives V = (H - H_liq) / ΔHv.
    // With the simplified enthalpy model, the temperature should be
    // near the boiling point.
    assert!(
        r.t_celsius > 90.0 && r.t_celsius < 110.0,
        "should be near 100°C, got {:.1}",
        r.t_celsius
    );
}

#[test]
fn antoine_range_endpoints_are_inclusive_and_nonfinite_is_refused() {
    let (lo, hi) = WATER.valid_range().unwrap();
    assert!(WATER.pressure_kpa(lo).is_some());
    assert!(WATER.pressure_kpa(hi).is_some());
    let immediately_below = f64::from_bits(lo.to_bits() - 1);
    assert!(WATER.pressure_kpa(immediately_below).is_none());
    assert!(WATER.pressure_kpa(f64::NAN).is_none());
    assert!(WATER.pressure_kpa(f64::INFINITY).is_none());
}

/// Equation (1) of IAPWS SR1-86(1992), section 3, kPa.
fn iapws_saturation_kpa(t_celsius: f64) -> f64 {
    const A: [(f64, f64); 6] = [
        (-7.85951783, 1.0),
        (1.84408259, 1.5),
        (-11.7866497, 3.0),
        (22.6807411, 3.5),
        (-15.9618719, 4.0),
        (1.80122502, 7.5),
    ];
    let (critical_k, critical_kpa) = (647.096, 22_064.0);
    let t = t_celsius + 273.15;
    let tau = 1.0 - t / critical_k;
    let sum: f64 = A.iter().map(|(a, n)| a * tau.powf(*n)).sum();
    critical_kpa * (critical_k / t * sum).exp()
}

#[test]
fn water_under_pressure_follows_the_iapws_equation() {
    assert_eq!(WATER.valid_range(), Some((1.0, 200.0)));
    for step in 0..=100 {
        let t = 100.0 + f64::from(step);
        let here = WATER.pressure_kpa(t).unwrap();
        let there = iapws_saturation_kpa(t);
        assert!((here / there - 1.0).abs() < 1e-3, "{t}: {here} {there}");
    }
    let below = WATER_ANTOINE.pressure_kpa(100.0).unwrap();
    let above = WATER_ANTOINE_HIGH.pressure_kpa(100.0).unwrap();
    assert!((above / below - 1.0).abs() < 2e-5);
}

#[test]
fn ethanol_piecewise_range_is_continuous_inclusive_and_bounded() {
    assert!(ETHANOL.pressure_kpa(ETHANOL_LOW.valid_c.0).is_some());
    assert!(ETHANOL.pressure_kpa(ETHANOL_HIGH.valid_c.1).is_some());
    assert!(ETHANOL
        .pressure_kpa(ETHANOL_HIGH.valid_c.1 + 1e-9)
        .is_none());

    let low = ETHANOL_LOW.pressure_kpa(80.0).unwrap();
    let high = ETHANOL_HIGH.pressure_kpa(80.0).unwrap();
    let relative_jump = (high - low).abs() / low;
    assert!(
        relative_jump < 0.0005,
        "80 °C segment jump must remain below 0.05%, got {:.5}%",
        relative_jump * 100.0
    );
}

#[test]
fn ethanol_high_fit_agrees_with_independent_published_observations() {
    // Table 2 of Susial Badajoz et al. reports (352.8 K, 107 kPa) and
    // (425.1 K, 1015 kPa). The paper gives expanded pressure uncertainty
    // U(k=2) = 3 kPa and a fit SD of 1.11 kPa; 5 kPa covers both without
    // regenerating an oracle from these same coefficients.
    for (t_celsius, observed_kpa) in [(79.65, 107.0), (151.95, 1015.0)] {
        let fitted = ETHANOL_HIGH.pressure_kpa(t_celsius).unwrap();
        assert!((fitted - observed_kpa).abs() < 5.0);
    }
}

#[test]
fn malformed_piecewise_correlations_refuse_without_zero_fraction_panics() {
    const EMPTY: VapourPressure = VapourPressure::Piecewise(&[]);
    let mix = [
        Volatile {
            antoine: EMPTY,
            x: 0.0,
            gamma: 1.0,
        },
        Volatile {
            antoine: WATER,
            x: 1.0,
            gamma: 1.0,
        },
    ];
    assert!(bubble_point(&mix, ATMOSPHERE_KPA).is_none());

    const DISCONTINUOUS_SEGMENTS: &[Antoine] = &[
        Antoine {
            a: 1.0,
            b: 0.0,
            c: 1.0,
            valid_c: (0.0, 10.0),
            source: "synthetic discontinuity test, low",
        },
        Antoine {
            a: 2.0,
            b: 0.0,
            c: 1.0,
            valid_c: (9.0, 20.0),
            source: "synthetic discontinuity test, high",
        },
    ];
    const DISCONTINUOUS: VapourPressure = VapourPressure::Piecewise(DISCONTINUOUS_SEGMENTS);
    assert!(DISCONTINUOUS.valid_range().is_none());
    assert!(bubble_point(
        &[Volatile {
            antoine: DISCONTINUOUS,
            x: 1.0,
            gamma: 1.0,
        }],
        50.0,
    )
    .is_none());
}

#[test]
fn water_rich_atmospheric_distillation_uses_high_ethanol_segment() {
    let bubble = ethanol_water_bubble_point(0.05, ATMOSPHERE_KPA)
        .expect("five mole-percent ethanol must have an in-range atmospheric root");
    assert!(bubble.t_celsius > 80.0 && bubble.t_celsius < 100.0);

    let cut = ethanol_water_still(0.95, 0.05, StillTake::Fraction(0.01), 1, ATMOSPHERE_KPA)
        .expect("water-rich wine-strength feed must no longer be range-refused");
    assert!(cut.t_start_c > 80.0 && cut.t_start_c < 100.0);
    assert!(cut.ethanol_over > 0.0);
}

#[test]
fn solvers_refuse_non_overlapping_antoine_ranges() {
    let low = Antoine {
        valid_c: (0.0, 10.0),
        ..WATER_ANTOINE
    };
    let high = Antoine {
        valid_c: (20.0, 30.0),
        ..ETHANOL_LOW
    };
    let mix = [
        Volatile {
            antoine: low.into(),
            x: 0.5,
            gamma: 1.0,
        },
        Volatile {
            antoine: high.into(),
            x: 0.5,
            gamma: 1.0,
        },
    ];
    assert!(bubble_point(&mix, ATMOSPHERE_KPA).is_none());
    assert!(dew_point(&mix, ATMOSPHERE_KPA).is_none());
    assert!(tp_flash(&mix, ATMOSPHERE_KPA, 15.0).is_none());
}

#[test]
fn tp_flash_refuses_temperature_outside_any_component_fit() {
    let mix = [
        Volatile {
            antoine: ETHANOL,
            x: 0.5,
            gamma: 1.0,
        },
        Volatile {
            antoine: WATER,
            x: 0.5,
            gamma: 1.0,
        },
    ];
    assert!(tp_flash(&mix, ATMOSPHERE_KPA, 0.0).is_none());
    assert!(tp_flash(&mix, ATMOSPHERE_KPA, 80.0).is_some());
    assert!(tp_flash(&mix, ATMOSPHERE_KPA, 90.0).is_some());
    // The mixture's range ends where the first component's does: ethanol's.
    let (_, end) = ETHANOL.valid_range().unwrap();
    let immediately_above = f64::from_bits(end.to_bits() + 1);
    assert!(tp_flash(&mix, ATMOSPHERE_KPA, immediately_above).is_none());
    assert!(tp_flash(&mix, ATMOSPHERE_KPA, f64::NAN).is_none());
}

#[test]
fn solvers_refuse_nonfinite_inputs_and_activity_coefficients() {
    let mix = [Volatile {
        antoine: WATER,
        x: 1.0,
        gamma: f64::NAN,
    }];
    assert!(bubble_point(&mix, ATMOSPHERE_KPA).is_none());
    assert!(dew_point(&mix, ATMOSPHERE_KPA).is_none());
    assert!(tp_flash(&mix, ATMOSPHERE_KPA, 50.0).is_none());
    assert!(bubble_point(&mix, f64::INFINITY).is_none());
}
