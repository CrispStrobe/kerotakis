use super::*;

#[test]
fn physical_aliases_are_exact_and_preserve_reference_coverage() {
    for (native, physical) in [
        ("Thiocyanate-", "SCN-"),
        ("Fe(Thiocyanate)+2", "Fe(SCN)+2"),
        ("Fe(Thiocyanate)2+", "Fe(SCN)2+"),
    ] {
        assert_eq!(native_to_physical(native), physical);
        assert_eq!(native_to_physical(physical), physical);
        assert_eq!(
            uses_reference_complexes(native),
            uses_reference_complexes(physical)
        );
    }
    for name in ["Fe(SCN)+2", "Fe(SCN)2+", "Cu(NH3)4+2"] {
        assert!(uses_reference_complexes(name));
    }
    for name in [
        "Thiocyanate",
        "SCN-",
        "Fe(Thiocyanate)3",
        "XThiocyanate-",
        "Cu+2",
    ] {
        assert_eq!(native_to_physical(name), name);
        assert!(!uses_reference_complexes(name));
    }
}

/// g per 100 g of water: Mulder, in A. Seidell, Solubilities, 2nd ed. 1919.
#[cfg(feature = "engine")]
#[test]
fn ammonium_salts_saturate_where_they_were_measured() {
    type Row = (&'static str, f64, [(f64, f64); 5]);
    let cases: [Row; 2] = [
        (
            "Salammoniac",
            53.49,
            [
                (0., 29.4),
                (20., 37.2),
                (40., 45.8),
                (60., 55.2),
                (100., 77.3),
            ],
        ),
        (
            "Mascagnite",
            132.14 / 2.0,
            [
                (0., 70.6),
                (20., 75.4),
                (40., 81.),
                (60., 88.),
                (100., 103.3),
            ],
        ),
    ];
    let database = crate::databases::pitzer();
    for (phase, grams_per_nitrogen, points) in cases {
        for (celsius, measured) in points {
            let mut engine = crate::Phreeqc::with_database(database).unwrap();
            engine
                .run(&format!(
                    "SOLUTION 1\n temp {celsius}\nEQUILIBRIUM_PHASES 1\n {phase} 0 20\n\
                         SELECTED_OUTPUT\n -reset false\n -totals N(-3)\nEND\n"
                ))
                .unwrap();
            let rows = engine.selected_output();
            let molality: f64 = rows
                .last()
                .and_then(|row| row.iter().rev().find_map(|cell| cell.trim().parse().ok()))
                .expect("a number");
            let grams = molality * grams_per_nitrogen / 10.0;
            assert!(
                (grams / measured - 1.0).abs() < 0.03,
                "{phase} at {celsius} C: {grams:.1} g, measured {measured}"
            );
        }
    }
}

#[test]
fn extension_precedes_end_and_claims_no_heat_for_the_usbm_complexes() {
    for ending in ["END\n", "END", "  END\r\n"] {
        let source = format!("SOLUTION_SPECIES\nH+ = H+\n log_k 0\n{ending}");
        let text = String::from_utf8(append_to(source.as_bytes())).unwrap();
        assert!(text.find("Cu(NH3)4+2").unwrap() < text.rfind("END").unwrap());
        assert!(!String::from_utf8_lossy(EXTENSION).contains("delta_h"));
        let stated: usize = [
            COPPER_AMMINES,
            ZINC_AMMINES,
            BORROWED,
            BORIC_ACID,
            IRON_CARBONATE,
            COPPER_HYDROXIDE,
            AMMONIUM_HYDROGENCARBONATE,
            SILICA_GEL,
        ]
        .iter()
        .map(|block| String::from_utf8_lossy(block).matches("delta_h").count())
        .sum();
        assert_eq!(text.matches("delta_h").count(), stated);
    }
    assert!(temperature_covered(298.15));
    for t in [298.0, 300.0, f64::NAN, f64::INFINITY] {
        assert!(!temperature_covered(t));
    }
}
