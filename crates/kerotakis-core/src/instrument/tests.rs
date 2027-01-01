use super::*;
use crate::vessel::VesselId;

#[test]
fn thermometer_reads_room_temperature() {
    let vessel = Vessel::new(VesselId(0), "test");
    let reading = Thermometer.measure(&vessel).unwrap();
    assert_eq!(reading.observable, "temperature");
    assert!((reading.value - 25.0).abs() < 0.1);
    assert!(reading.in_range);
}

#[test]
fn ph_meter_requires_solution() {
    let vessel = Vessel::new(VesselId(0), "test");
    assert!(!PhMeter.applies(&vessel));
    assert!(PhMeter.measure(&vessel).is_none());
}

#[test]
fn balance_reads_zero_for_empty_vessel() {
    let vessel = Vessel::new(VesselId(0), "test");
    let reading = Balance.measure(&vessel).unwrap();
    assert_eq!(reading.observable, "mass");
    assert!(reading.value.abs() < 0.001);
}

#[test]
fn spectrophotometer_reports_zero_for_empty_vessel() {
    let vessel = Vessel::new(VesselId(0), "test");
    let spec = Spectrophotometer::default();
    // No aqueous species → not applicable
    assert!(!spec.applies(&vessel));
}

#[test]
fn chromatography_retention_time_scales_with_k() {
    let col = ChromatographyColumn {
        plates: 1000,
        void_time_s: 60.0,
        phase_ratio: 1.0,
    };
    // k'=0 means unretained → tR = t₀
    assert!((col.retention_time(0.0) - 60.0).abs() < 0.01);
    // k'=1 → tR = 2·t₀
    assert!((col.retention_time(1.0) - 120.0).abs() < 0.01);
}

#[test]
fn chromatography_resolution_increases_with_plates() {
    let col_low = ChromatographyColumn {
        plates: 100,
        void_time_s: 60.0,
        phase_ratio: 1.0,
    };
    let col_high = ChromatographyColumn {
        plates: 10000,
        void_time_s: 60.0,
        phase_ratio: 1.0,
    };
    let tr1 = 100.0;
    let tr2 = 120.0;
    assert!(col_high.resolution(tr1, tr2) > col_low.resolution(tr1, tr2));
}
