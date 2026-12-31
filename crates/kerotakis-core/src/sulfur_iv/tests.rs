use super::*;

#[test]
fn s_iv_aspects_have_exactly_one_owner() {
    use super::{owner, SivAspect, SivOwner};
    assert_eq!(owner(SivAspect::RedoxExtent), SivOwner::SulfurIv);
    assert_eq!(
        owner(SivAspect::AcidBaseSpeciation),
        SivOwner::NativeAqueous
    );
    assert_eq!(
        owner(SivAspect::HeadspacePartition),
        SivOwner::NativeAqueous
    );
}

fn formula(key: &str) -> crate::stoich::Formula {
    let text = if key == "water" { "H2O" } else { key };
    crate::stoich::parse_formula(text).expect(key)
}

fn closes(left: &[(&str, f64)], right: &[(&str, f64)]) -> bool {
    let mut el: std::collections::BTreeMap<String, f64> = Default::default();
    let mut charge = 0.0;
    for (side, sign) in [(left, -1.0), (right, 1.0)] {
        for (k, n) in side {
            let f = formula(k);
            for (e, c) in f.counts {
                *el.entry(e).or_default() += sign * n * c;
            }
            charge += sign * n * f.charge;
        }
    }
    charge.abs() < 1e-9 && el.values().all(|v| v.abs() < 1e-9)
}

#[test]
fn every_s_iv_path_closes_atoms_and_charge() {
    for ion in IONS {
        let (w, h) = iodine_path(ion);
        assert!(closes(
            &[(ion.key, 1.0), ("I2", 1.0), ("water", w)],
            &[("SO4-2", 1.0), ("I-", 2.0), ("H+", h)]
        ));
        let (w, h) = peroxide_path(ion);
        assert!(closes(
            &[(ion.key, 1.0), ("H2O2", 1.0)],
            &[("SO4-2", 1.0), ("H+", h), ("water", w)]
        ));
        let f = formula(ion.key);
        assert_eq!(f.counts.get("O").copied().unwrap_or(0.0), ion.oxygen);
        assert_eq!(f.counts.get("H").copied().unwrap_or(0.0), ion.hydrogen);
        assert_eq!(f.charge, ion.charge);
    }
}

#[test]
fn competition_root_closes_the_integrated_balance() {
    let (s0, i0, beta) = (2.5e-5, 1.5e-5, 1.7e-5);
    let i = iodine_left(s0, i0, beta);
    assert!(i > 0.0 && i < i0);
    let back = (i0 - i) + beta * (i0 / i).ln();
    assert!((back - s0).abs() < 1e-12 * s0.max(1.0) + 1e-18);
    assert!((iodine_left(1e-5, 3e-5, 0.0) - 2e-5).abs() < 1e-18);
}

#[test]
fn peroxide_constant_is_hoffmann_calvert_at_25_c() {
    let k = peroxide_k(HC_T_K, 0.1).unwrap();
    assert!((k - 7.5e7 * 0.1 / 2.3).abs() < 1e-9 * k);
    assert!(peroxide_k(298.15, 1e-6).is_none());
}

#[test]
fn mcardle_hoffmann_cross_checks_the_25_c_peroxide_constant() {
    // k1·(k2/k-1) at 15 °C moved to 25 °C with ΔH‡ 37 kJ/mol: within
    // 10 % of Hoffmann & Calvert's 7.5e7 M^-2 s^-1.
    let moved = mh_k1(HC_T_K) * MH_K2_OVER_KM1_M1;
    assert!((moved / HC_K_M2_S1 - 1.0).abs() < 0.10, "{moved}");
}

#[test]
fn every_table_oxidant_path_closes_atoms_and_charge() {
    for o in OXIDANT_TABLE.iter().filter(|o| o.electrons > 0.0) {
        for ion in IONS {
            let (per, water_in, protons_in) = generic_path(ion, o);
            let mut left = vec![(ion.key, 1.0), (o.key, per), ("water", water_in)];
            left.push(("H+", protons_in));
            let mut right: Vec<(&str, f64)> = vec![("SO4-2", 1.0)];
            for (p, k) in o.products {
                right.push((*p, per * k));
            }
            assert!(closes(&left, &right), "{} + {}", o.key, ion.key);
        }
        // The competing pair agrees with its own paths.
        if o.key == "H2O2" {
            for ion in IONS {
                let (_, w, h) = generic_path(ion, o);
                let (w2, h2) = peroxide_path(ion);
                assert!((w + w2).abs() < 1e-12 && (h + h2).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn permanganate_equation_is_in_whole_numbers() {
    let mn = oxidant("MnO4-").unwrap();
    let hso3 = IONS.iter().find(|i| i.key == "HSO3-").unwrap();
    assert_eq!(
        generic_equation(hso3, mn),
        "2 MnO₄⁻ + 5 HSO₃⁻ + H⁺ → 2 Mn²⁺ + 5 SO₄²⁻ + 3 H₂O"
    );
}
