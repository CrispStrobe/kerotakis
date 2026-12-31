use super::*;

#[test]
fn the_shipped_pack_passes_its_own_lint() {
    for row in rows() {
        if let Err(problems) = lint_row(row) {
            panic!("{}: {}", row.identity.species_key, problems.join("; "));
        }
    }
}

#[test]
fn rows_are_unique_and_ordered_by_inchikey() {
    let keys: Vec<&str> = rows().iter().map(|row| row.identity.inchikey).collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(
        keys, sorted,
        "pack rows must be unique and InChIKey-ordered"
    );
}

#[test]
fn a_row_is_found_by_its_key_and_never_by_its_name() {
    let water = row_by_inchikey("XLYOFNOQVPJJNP-UHFFFAOYSA-N").expect("water row");
    assert_eq!(water.identity.species_key, "water");
    // The display name and the registry key are carried, not consulted.
    assert!(row_by_inchikey("water").is_none());
    assert!(row_by_inchikey("XLYOFNOQVPJJNP-UHFFFAOYSA-X").is_none());
}

#[test]
fn the_ethanol_row_keeps_one_provenance_per_segment() {
    let ethanol = row_by_inchikey("LFQSCWFLJHTTHZ-UHFFFAOYSA-N").expect("ethanol row");
    let cleared = ethanol.vapour_pressure.as_ref().expect("cleared ethanol");
    assert_eq!(cleared.correlation.segments().len(), 2);
    assert_eq!(cleared.provenance.len(), 2);
    // The two segments really do sit in different rights lanes, which is
    // the case a single `source` string on the row would have lost.
    assert_eq!(
        cleared.provenance[0].lane,
        RightsLane::PrimaryLiteratureCoefficientsPendingReview
    );
    assert_eq!(cleared.provenance[1].lane, RightsLane::OpenLicensedData);
    assert_eq!(cleared.provenance[1].licence, "CC-BY-4.0");
    assert_eq!(cleared.provenances_at(79.8).len(), 2);
    assert_eq!(cleared.provenances_at(79.65).len(), 1);
    assert_eq!(
        cleared.provenances_at(80.0)[0].lane,
        RightsLane::OpenLicensedData
    );
    assert!(cleared.provenances_at(f64::NAN).is_empty());
    assert_eq!(
        cleared.provenance_at(120.0).map(|p| p.lane),
        Some(RightsLane::OpenLicensedData)
    );
    assert_eq!(
        cleared.provenance_at(20.0).map(|p| p.lane),
        Some(RightsLane::PrimaryLiteratureCoefficientsPendingReview)
    );
}

#[test]
fn no_row_claims_a_residual_equation_of_state_or_a_density() {
    for row in rows() {
        let density = row
            .liquid_density_g_per_ml(25.0)
            .expect_err("no density is cleared");
        assert!(matches!(density, PackRefusal::NotCleared { .. }));
        assert!(row.gap(FluidParameter::ResidualEos).is_some());
    }
}

#[test]
fn a_permanent_gas_refuses_saturation_pressure_by_name() {
    let nitrogen = row_by_inchikey("IJGRMHOSHXDMSA-UHFFFAOYSA-N").expect("nitrogen row");
    let refusal = nitrogen
        .saturation_pressure_kpa(20.0)
        .expect_err("nitrogen has no cleared saturation pressure");
    assert_eq!(refusal.parameter(), FluidParameter::SaturationPressure);
    assert!(refusal.to_string().contains("not cleared"));
}

#[test]
fn outside_the_fitted_interval_is_a_refusal_and_not_an_extrapolation() {
    let water = row_by_inchikey("XLYOFNOQVPJJNP-UHFFFAOYSA-N").expect("water row");
    assert!(water.saturation_pressure_kpa(50.0).is_ok());
    let refusal = water
        .saturation_pressure_kpa(210.0)
        .expect_err("water's fits stop at 200 °C");
    assert!(matches!(refusal, PackRefusal::OutsideValidity { .. }));
}

/// Every fluid whose cleared window reaches one atmosphere, against the
/// normal boiling point a handbook prints. The tolerance is stated
/// rather than tuned: 0.4 K is the worst residual of the six fits at
/// 1 atm (isopropanol, -0.36 K), and a fit that drifts further than
/// that from its own substance's boiling point is not fit for a bench.
const NORMAL_BOILING_C: [(&str, f64); 6] = [
    ("XLYOFNOQVPJJNP-UHFFFAOYSA-N", 100.00),
    ("LFQSCWFLJHTTHZ-UHFFFAOYSA-N", 78.37),
    ("OKKJLVBELUTLKV-UHFFFAOYSA-N", 64.70),
    ("CSCPPACGZOOCGX-UHFFFAOYSA-N", 56.05),
    ("KFZMGEQAYNKOFK-UHFFFAOYSA-N", 82.60),
    ("QTBSBXVTEAMEQO-UHFFFAOYSA-N", 117.90),
];

#[test]
fn boiling_rises_with_pressure_for_every_cleared_fluid() {
    // BRD-032's acceptance criterion, checked inside each fluid's own
    // cleared window rather than over one shared interval, because the
    // windows genuinely differ: water's fit stops at 1 atm and
    // ethanol's reaches ten.
    for row in rows() {
        let Ok((low, high)) = row.cleared_pressure_window_kpa() else {
            continue;
        };
        let mut previous = f64::NEG_INFINITY;
        for step in 0..=20 {
            let fraction = f64::from(step) / 20.0;
            let pressure = low + (high - low) * fraction;
            let boiling = row
                .boiling_point_c_at(pressure)
                .unwrap_or_else(|e| panic!("{}: {e}", row.identity.species_key));
            assert!(
                boiling > previous,
                "{}: {pressure:.3} kPa gave {boiling:.4} °C, not above {previous:.4} °C",
                row.identity.species_key
            );
            previous = boiling;
        }
    }
}

#[test]
fn one_atmosphere_reproduces_the_substance_normal_boiling_point() {
    for (inchikey, literature) in NORMAL_BOILING_C {
        let row = row_by_inchikey(inchikey).expect("cleared row");
        let boiling = row
            .boiling_point_c_at(crate::vle::ATMOSPHERE_KPA)
            .unwrap_or_else(|e| panic!("{inchikey}: {e}"));
        assert!(
            (boiling - literature).abs() <= 0.4,
            "{}: {boiling:.4} °C against a normal boiling point of {literature} °C",
            row.identity.species_key
        );
    }
}

#[test]
fn the_inversion_is_the_correlation_read_backwards() {
    // A boiling point that does not put the vapour pressure back where
    // it was asked for is not a boiling point, whatever it looks like.
    for row in rows() {
        let Ok((low, high)) = row.cleared_pressure_window_kpa() else {
            continue;
        };
        for step in 1..10 {
            let pressure = low + (high - low) * f64::from(step) / 10.0;
            let boiling = row.boiling_point_c_at(pressure).expect("inside the window");
            let back = row
                .saturation_pressure_kpa(boiling)
                .expect("the boiling point is inside the fitted range");
            assert!(
                (back - pressure).abs() <= 1e-8 * pressure,
                "{}: {pressure} kPa -> {boiling} °C -> {back} kPa",
                row.identity.species_key
            );
        }
    }
}

#[test]
fn inverse_covers_joined_gap_and_refuses_a_legacy_false_root() {
    use crate::vle::{ETHANOL_HIGH, ETHANOL_LOW};
    let ethanol = *row_by_inchikey("LFQSCWFLJHTTHZ-UHFFFAOYSA-N").unwrap();
    const LEGACY: &[crate::vle::Antoine] = &[ETHANOL_LOW, ETHANOL_HIGH];
    let mut legacy = ethanol;
    legacy.vapour_pressure.as_mut().unwrap().correlation = VapourPressure::Piecewise(LEGACY);
    let low = ETHANOL_LOW.pressure_kpa(80.0).unwrap();
    let high = ETHANOL_HIGH.pressure_kpa(80.0).unwrap();
    for fraction in [0.1, 0.5, 0.9] {
        let pressure = low + fraction * (high - low);
        let temperature = ethanol.boiling_point_c_at(pressure).unwrap();
        assert!((79.65..=80.0).contains(&temperature));
        assert!(
            (ethanol.saturation_pressure_kpa(temperature).unwrap() / pressure - 1.0).abs() < 1e-8
        );
        assert!(matches!(
            legacy.boiling_point_c_at(pressure),
            Err(PackRefusal::NoSolution { .. })
        ));
    }
}

#[test]
fn a_pressure_outside_the_cleared_window_is_refused_in_pressure() {
    let water = row_by_inchikey("XLYOFNOQVPJJNP-UHFFFAOYSA-N").expect("water row");
    let (low, high) = water.cleared_pressure_window_kpa().expect("a window");
    assert!(low > 0.0 && high > low);
    // A pressure cooker is inside the shipped fits.
    let cooker = water
        .boiling_point_c_at(2.0 * crate::vle::ATMOSPHERE_KPA)
        .expect("two atmospheres is inside water's cleared window");
    assert!((cooker - 120.6).abs() < 0.1, "{cooker}");
    // An industrial boiler is not, and saying so is the deliverable: the
    // alternative is an extrapolated number that looks like a measurement.
    let refusal = water
        .boiling_point_c_at(20.0 * crate::vle::ATMOSPHERE_KPA)
        .expect_err("twenty atmospheres is above water's cleared window");
    match refusal {
        PackRefusal::OutsidePressureWindow { valid_kpa, .. } => {
            assert!((valid_kpa.1 - high).abs() < 1e-12);
        }
        other => panic!("expected a pressure-shaped refusal, got {other:?}"),
    }
    assert!(refusal.to_string().contains("kPa is outside it"));
    assert!(water.boiling_point_c_at(0.0).is_err());
    assert!(water.boiling_point_c_at(f64::NAN).is_err());
}

#[test]
fn a_fluid_with_no_cleared_correlation_refuses_a_boiling_point() {
    for inchikey in [
        "IJGRMHOSHXDMSA-UHFFFAOYSA-N",
        "MYMOFIZGZYHOMD-UHFFFAOYSA-N",
        "CURLTUGMZLYLDI-UHFFFAOYSA-N",
        "VLKZOEOYAKHREP-UHFFFAOYSA-N",
        "XEKOWRVHYACXOJ-UHFFFAOYSA-N",
    ] {
        let row = row_by_inchikey(inchikey).expect("identity row");
        let refusal = row
            .boiling_point_c_at(crate::vle::ATMOSPHERE_KPA)
            .expect_err("nothing is cleared for this fluid");
        assert!(matches!(refusal, PackRefusal::NotCleared { .. }));
        assert!(row.saturation_model().is_none());
        assert!(row.cleared_pressure_window_kpa().is_err());
    }
}

#[test]
fn every_cleared_row_names_the_model_that_speaks_for_it() {
    for row in rows() {
        if row.vapour_pressure.is_some() {
            let model = row.saturation_model().expect("a cleared row names a model");
            assert!(model.contains("Antoine"), "{model}");
        }
    }
}

#[test]
fn the_lint_refuses_a_row_with_no_source() {
    const SOURCELESS: Antoine = Antoine {
        a: 7.0,
        b: 1700.0,
        c: 230.0,
        valid_c: (0.0, 100.0),
        source: "",
    };
    const NO_PROVENANCE: &[ParameterProvenance] = &[ParameterProvenance {
        source: "",
        locator: "",
        licence: "",
        lane: RightsLane::OpenLicensedData,
        recorded: "yesterday",
    }];
    let bad = FluidRow {
        identity: ComponentIdentity {
            inchikey: "not-a-key",
            species_key: "invented",
            name: "invented fluid",
        },
        vapour_pressure: Some(ClearedVapourPressure {
            correlation: VapourPressure::Antoine(SOURCELESS),
            model: "",
            provenance: NO_PROVENANCE,
        }),
        gaps: &[],
    };
    let problems = lint_row(&bad).expect_err("a sourceless row must be refused");
    let joined = problems.join("; ");
    assert!(joined.contains("carries no source"), "{joined}");
    assert!(joined.contains("carries no licence"), "{joined}");
    assert!(joined.contains("ISO date"), "{joined}");
    assert!(joined.contains("not a Standard InChIKey"), "{joined}");
    assert!(joined.contains("liquid density"), "{joined}");
    assert!(joined.contains("residual equation of state"), "{joined}");
    assert!(joined.contains("carries no model name"), "{joined}");
}
