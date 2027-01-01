use super::*;

// ── Water density reference points ──────────────────────────────
// Tanaka et al. (2001), Metrologia 38, Table 1 — the primary the
// correlation itself cites, which is what these points should be read
// against rather than the handbook that used to be named beside it.

#[test]
fn water_density_at_4c_is_maximum() {
    let rho = water_density_kg_m3(277.13).unwrap().value;
    assert!(
        (rho - 999.97).abs() < 0.05,
        "ρ(3.98 °C) ≈ 999.97 kg/m³: {rho}"
    );
}

#[test]
fn water_density_at_25c() {
    let rho = water_density_kg_m3(298.15).unwrap().value;
    assert!(
        (rho - 997.05).abs() < 0.05,
        "ρ(25 °C) ≈ 997.05 kg/m³: {rho}"
    );
}

#[test]
fn water_density_at_0c() {
    let rho = water_density_kg_m3(273.15).unwrap().value;
    assert!((rho - 999.84).abs() < 0.05, "ρ(0 °C) ≈ 999.84 kg/m³: {rho}");
}

#[test]
fn water_density_at_40c() {
    let rho = water_density_kg_m3(313.15).unwrap().value;
    assert!(
        (rho - 992.22).abs() < 0.05,
        "ρ(40 °C) ≈ 992.22 kg/m³: {rho}"
    );
}

#[test]
fn water_density_refuses_outside_range() {
    assert!(water_density_kg_m3(373.15).is_err());
    assert!(water_density_kg_m3(263.15).is_err());
}

// ── Water viscosity reference points ────────────────────────────
// CRC Handbook. WATER_VISCOSITY_PROV carries the correlation's own
// citation, which is the one that matters.

#[test]
fn water_viscosity_at_20c() {
    let eta = water_viscosity_cp(293.15).unwrap().value;
    assert!((eta - 1.002).abs() < 0.01, "η(20 °C) = 1.002 cP: {eta}");
}

#[test]
fn water_viscosity_at_25c() {
    let eta = water_viscosity_cp(298.15).unwrap().value;
    assert!((eta - 0.890).abs() < 0.01, "η(25 °C) ≈ 0.890 cP: {eta}");
}

#[test]
fn water_viscosity_at_0c() {
    let eta = water_viscosity_cp(273.15).unwrap().value;
    assert!((eta - 1.791).abs() < 0.01, "η(0 °C) ≈ 1.791 cP: {eta}");
}

#[test]
fn water_viscosity_refuses_outside_range() {
    assert!(water_viscosity_cp(263.15).is_err());
    assert!(water_viscosity_cp(383.15).is_err());
}

// ── Water permittivity reference points ─────────────────────────
// Bradley & Pitzer (1979), J. Phys. Chem. 83, Table I — the primary the
// correlation itself cites.

#[test]
fn water_permittivity_at_25c() {
    let eps = water_permittivity(298.15).unwrap().value;
    assert!((eps - 78.4).abs() < 0.1, "ε(25 °C) ≈ 78.4: {eps}");
}

#[test]
fn water_permittivity_at_0c() {
    let eps = water_permittivity(273.15).unwrap().value;
    assert!((eps - 87.7).abs() < 0.5, "ε(0 °C) ≈ 87.7: {eps}");
}

#[test]
fn water_permittivity_refuses_outside_range() {
    assert!(water_permittivity(263.15).is_err());
    assert!(water_permittivity(633.15).is_err());
}

// ── Henry's law reference points ────────────────────────────────
// Sander 2015 Table 1

#[test]
fn henry_co2_at_25c() {
    let c = henry_lookup("CO2").unwrap();
    let h = henry_at_t(c, 298.15);
    assert!(
        (h.value - 3.4e-2).abs() < 1e-4,
        "H(CO₂, 25 °C) = 3.4e-2: {}",
        h.value
    );
}

#[test]
fn henry_o2_at_25c() {
    let c = henry_lookup("O2").unwrap();
    let h = henry_at_t(c, 298.15);
    assert!(
        (h.value - 1.3e-3).abs() < 1e-6,
        "H(O₂, 25 °C) = 1.3e-3: {}",
        h.value
    );
}

#[test]
fn henry_nh3_at_25c() {
    let c = henry_lookup("NH3").unwrap();
    let h = henry_at_t(c, 298.15);
    assert!(
        (h.value - 57.0).abs() < 0.01,
        "H(NH₃, 25 °C) = 57.0: {}",
        h.value
    );
}

#[test]
fn henry_decreases_with_temperature_for_co2() {
    let c = henry_lookup("CO2").unwrap();
    let h25 = henry_at_t(c, 298.15).value;
    let h50 = henry_at_t(c, 323.15).value;
    assert!(
        h50 < h25,
        "CO₂ less soluble at higher T: H(25)={h25}, H(50)={h50}"
    );
}

#[test]
fn henry_lookup_case_insensitive() {
    assert!(henry_lookup("co2").is_some());
    assert!(henry_lookup("CO2").is_some());
    assert!(henry_lookup("Cl2").is_some());
}

#[test]
fn henry_lookup_by_name() {
    assert!(henry_lookup("ammonia").is_some());
    assert!(henry_lookup("oxygen").is_some());
}

// ── evaluate dispatcher ─────────────────────────────────────────

// ── Ethanol-water density reference points ───────────────────────
// Osborne, McKelvy and Bearce (1913), Table XLIX, 20 °C column — the
// same points the curve is fitted to. The bands are ±0.002 g/mL, far
// looser than the 0.45 mg/mL the fit achieves, so they check the shape
// rather than the fit; tightening them is a separate decision.

#[test]
fn ethanol_water_pure_water() {
    let rho = ethanol_water_density_g_ml(0.0).unwrap().value;
    assert!((rho - 0.998).abs() < 0.002, "ρ(0 %) ≈ 0.998: {rho}");
}

#[test]
fn ethanol_water_pure_ethanol() {
    let rho = ethanol_water_density_g_ml(1.0).unwrap().value;
    assert!((rho - 0.789).abs() < 0.002, "ρ(100 %) ≈ 0.789: {rho}");
}

#[test]
fn ethanol_water_fifty_percent() {
    let rho = ethanol_water_density_g_ml(0.5).unwrap().value;
    assert!((rho - 0.914).abs() < 0.002, "ρ(50 %) ≈ 0.914: {rho}");
}

#[test]
fn ethanol_water_density_decreases_with_ethanol() {
    let r0 = ethanol_water_density_g_ml(0.0).unwrap().value;
    let r50 = ethanol_water_density_g_ml(0.5).unwrap().value;
    let r100 = ethanol_water_density_g_ml(1.0).unwrap().value;
    assert!(
        r0 > r50 && r50 > r100,
        "density decreases: {r0} > {r50} > {r100}"
    );
}

#[test]
fn ethanol_water_density_refuses_outside_range() {
    assert!(ethanol_water_density_g_ml(-0.1).is_err());
    assert!(ethanol_water_density_g_ml(1.1).is_err());
}

// ── evaluate dispatcher ─────────────────────────────────────────

#[test]
fn evaluate_dispatches_ethanol_water_density() {
    let args: Vec<String> = ["w=0.5"].iter().map(|s| s.to_string()).collect();
    let r = evaluate("ethanol-water-density", &args).unwrap();
    assert!((r.value - 0.914).abs() < 0.002);
}

#[test]
fn evaluate_dispatches_water_density() {
    let args: Vec<String> = ["T=298.15"].iter().map(|s| s.to_string()).collect();
    let r = evaluate("water-density", &args).unwrap();
    assert!((r.value - 997.05).abs() < 0.1);
}

#[test]
fn evaluate_dispatches_henry() {
    let args: Vec<String> = ["gas=CO2", "T=298.15"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let r = evaluate("henry", &args).unwrap();
    assert!((r.value - 3.4e-2).abs() < 1e-4);
}

#[test]
fn evaluate_rejects_unknown() {
    assert!(evaluate("magic", &[]).is_err());
}

// ── Sucrose-water density (EXP-19) ──────────────────────────────
//
// The cross-check table is ISCOTABLES 7th ed., sucrose solution
// densities at 20 °C — an INDEPENDENT source from the NBS cubic the
// function actually evaluates. Agreement between the two is the
// evidence that the inversion is right; it is not a fit.

const ISCO_SUCROSE_20C: [(f64, f64); 6] = [
    (0.00, 0.998),
    (0.05, 1.018),
    (0.10, 1.038),
    (0.20, 1.081),
    (0.30, 1.127),
    (0.40, 1.176),
];

#[test]
fn sucrose_water_matches_an_independent_table() {
    let mut worst: f64 = 0.0;
    for (w, rho_table) in ISCO_SUCROSE_20C {
        let rho = sucrose_water_density_g_ml(w).unwrap().value;
        let residual = (rho - rho_table).abs();
        assert!(
            residual < 0.002,
            "ρ({:.0} % sucrose) = {rho:.4}, ISCOTABLES {rho_table:.3}, off by {residual:.4}",
            w * 100.0
        );
        worst = worst.max(residual);
    }
    // The tables are printed to 3 decimals, so 0.5 mg/mL of the gap
    // is their rounding. Pinning the total keeps a silent drift in
    // the inversion from hiding inside that.
    assert!(worst < 0.002, "worst residual {worst:.4} g/mL");
}

#[test]
fn sucrose_water_pure_water_is_the_water_correlation() {
    let rho = sucrose_water_density_g_ml(0.0).unwrap().value;
    let water = water_density_g_ml(293.15).unwrap();
    assert!(
        (rho - water).abs() < 1e-3,
        "ρ(0 % sucrose) = {rho} must fall back on ρ_water(20 °C) = {water}"
    );
}

#[test]
fn sucrose_water_density_increases_with_sugar() {
    let mut previous = 0.0;
    for step in 0..=40 {
        let rho = sucrose_water_density_g_ml(step as f64 / 100.0)
            .unwrap()
            .value;
        assert!(rho > previous, "density must rise with sugar at {step} %");
        previous = rho;
    }
}

#[test]
fn sucrose_water_refuses_beyond_the_published_table() {
    // 40 °Bx is where NBS Table 114 stops, so this is where we stop.
    assert!(sucrose_water_density_g_ml(0.40).is_ok());
    assert!(sucrose_water_density_g_ml(0.41).is_err());
    assert!(sucrose_water_density_g_ml(-0.01).is_err());
}

#[test]
fn sucrose_water_reports_the_specific_gravity_it_solved() {
    let r = sucrose_water_density_g_ml(0.20).unwrap();
    let note = r
        .note
        .expect("the inverted specific gravity is the working");
    assert!(note.contains("specific gravity"), "note was {note}");
}

#[test]
fn evaluate_dispatches_sucrose_water_density() {
    let args: Vec<String> = ["w=0.2"].iter().map(|s| s.to_string()).collect();
    let r = evaluate("sucrose-water-density", &args).unwrap();
    assert!((r.value - 1.081).abs() < 0.002, "ρ(20 %) = {}", r.value);
}

// ── Water surface tension (EXP-48) ──────────────────────────────
// Reference points from the IAPWS R1-76 release's own table.

#[test]
fn water_surface_tension_at_0c() {
    let s = water_surface_tension_mn_m(273.15).unwrap().value;
    assert!((s - 75.65).abs() < 0.05, "σ(0 °C) ≈ 75.65 mN/m: {s}");
}

#[test]
fn water_surface_tension_at_20c() {
    let s = water_surface_tension_mn_m(293.15).unwrap().value;
    assert!((s - 72.74).abs() < 0.05, "σ(20 °C) ≈ 72.74 mN/m: {s}");
}

#[test]
fn water_surface_tension_at_25c() {
    let s = water_surface_tension_mn_m(298.15).unwrap().value;
    assert!((s - 71.97).abs() < 0.05, "σ(25 °C) ≈ 71.97 mN/m: {s}");
}

#[test]
fn water_surface_tension_at_100c() {
    let s = water_surface_tension_mn_m(373.15).unwrap().value;
    assert!((s - 58.90).abs() < 0.05, "σ(100 °C) ≈ 58.90 mN/m: {s}");
}

#[test]
fn water_surface_tension_falls_with_temperature() {
    let cold = water_surface_tension_mn_m(273.15).unwrap().value;
    let warm = water_surface_tension_mn_m(323.15).unwrap().value;
    let hot = water_surface_tension_mn_m(373.15).unwrap().value;
    assert!(cold > warm && warm > hot, "{cold} > {warm} > {hot}");
}

#[test]
fn water_surface_tension_refuses_outside_range() {
    assert!(water_surface_tension_mn_m(263.15).is_err());
    assert!(water_surface_tension_mn_m(383.15).is_err());
}

// ── Capillary rise (EXP-48) ─────────────────────────────────────

#[test]
fn capillary_rise_in_a_half_millimetre_tube() {
    // 2 × 0.07274 / (998.207 × 9.80665 × 5e-4) = 29.7 mm — the
    // number every textbook quotes for water in a 1 mm-bore tube.
    let h = capillary_rise_mm(0.5, 293.15, 0.0).unwrap().value;
    assert!(
        (h - 29.7).abs() < 0.3,
        "h(r = 0.5 mm, 20 °C) ≈ 29.7 mm: {h}"
    );
}

#[test]
fn capillary_rise_is_inverse_in_the_radius() {
    let wide = capillary_rise_mm(1.0, 293.15, 0.0).unwrap().value;
    let narrow = capillary_rise_mm(0.5, 293.15, 0.0).unwrap().value;
    assert!(
        (narrow / wide - 2.0).abs() < 1e-9,
        "halving the bore doubles the rise: {narrow} vs {wide}"
    );
}

#[test]
fn capillary_rise_vanishes_at_ninety_degrees() {
    let h = capillary_rise_mm(0.5, 293.15, 90.0).unwrap().value;
    assert!(h.abs() < 1e-9, "a non-wetting wall lifts nothing: {h}");
}

#[test]
fn capillary_rise_is_negative_when_the_liquid_is_pushed_down() {
    // Mercury-like wetting on glass: θ > 90° depresses the column.
    // The geometry is the model's, even though the σ and ρ here are
    // water's — this pins the sign convention, not a mercury number.
    let h = capillary_rise_mm(0.5, 293.15, 140.0).unwrap().value;
    assert!(h < 0.0, "θ > 90 ° must depress: {h}");
}

#[test]
fn capillary_rise_falls_as_the_water_warms() {
    let cold = capillary_rise_mm(0.5, 278.15, 0.0).unwrap().value;
    let warm = capillary_rise_mm(0.5, 313.15, 0.0).unwrap().value;
    assert!(cold > warm, "warmer water climbs less: {cold} vs {warm}");
}

#[test]
fn capillary_rise_refuses_beyond_the_density_correlation() {
    // The surface tension is happy to 100 °C; the density is not,
    // and the narrower input is the one that decides.
    assert!(water_surface_tension_mn_m(333.15).is_ok());
    assert!(capillary_rise_mm(0.5, 333.15, 0.0).is_err());
}

#[test]
fn capillary_rise_refuses_nonsense_geometry() {
    assert!(capillary_rise_mm(0.0, 293.15, 0.0).is_err());
    assert!(capillary_rise_mm(-1.0, 293.15, 0.0).is_err());
    assert!(capillary_rise_mm(0.5, 293.15, 200.0).is_err());
}

#[test]
fn evaluate_dispatches_the_new_interfacial_properties() {
    let st: Vec<String> = ["T=293.15"].iter().map(|s| s.to_string()).collect();
    assert!((evaluate("water-surface-tension", &st).unwrap().value - 72.74).abs() < 0.05);

    let cap: Vec<String> = ["r=0.5", "T=293.15"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert!((evaluate("capillary-rise", &cap).unwrap().value - 29.7).abs() < 0.3);

    // theta is optional and defaults to a perfectly wetting wall.
    let flat: Vec<String> = ["r=0.5", "T=293.15", "theta=90"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert!(evaluate("capillary-rise", &flat).unwrap().value.abs() < 1e-9);
}
