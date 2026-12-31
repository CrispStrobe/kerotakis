use super::*;

fn digestion_vessel(enzyme_g: f64) -> Vessel {
    let mut v = Vessel::new(crate::VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(2.767), Phase::Liquid);
    // 0.20 g starch as anhydroglucose repeat units (162.14 g/mol).
    v.deposit(
        SpeciesId::new(SUBSTRATE),
        Moles(0.20 / 162.14),
        Phase::Solid,
    );
    let m = species::lookup_key(ENZYME).unwrap().molar_mass;
    v.deposit(SpeciesId::new(ENZYME), Moles(enzyme_g / m), Phase::Aqueous);
    // Cooked starch: the unit rate is for gelatinised starch.
    v.starch_gelatinised_moles = Some(0.20 / 162.14);
    v
}

#[test]
fn the_unit_definition_sets_the_rate() {
    // 10 mg enzyme × 5 U/mg = 50 U → 50 mg maltose per 3 min.
    let moles = maltose_capacity_moles(10.0, 180.0).unwrap();
    let mg = moles * species::lookup_key(PRODUCT).unwrap().molar_mass * 1000.0;
    assert!((mg - 50.0).abs() < 1e-9, "{mg}");
}

#[test]
fn digestion_is_partial_after_a_short_wait_and_complete_later() {
    let mut v = digestion_vessel(0.010);
    let starch0 = total(&v, SUBSTRATE);
    advance(&mut v, 60.0);
    let after_minute = total(&v, SUBSTRATE);
    assert!(after_minute > 0.0 && after_minute < starch0);
    advance(&mut v, 1140.0);
    assert!(total(&v, SUBSTRATE) < 1e-15);
    assert!((total(&v, PRODUCT) - starch0 / 2.0).abs() < 1e-12);
}

#[test]
fn digestion_conserves_carbon_hydrogen_oxygen() {
    let mut v = digestion_vessel(0.002);
    let count = |v: &Vessel, el: &str| -> f64 {
        v.contents
            .iter()
            .map(|p| {
                let f = crate::stoich::parse_formula(species::lookup(&p.species).unwrap().formula)
                    .unwrap();
                p.moles.0 * f.counts.get(el).copied().unwrap_or(0.0)
            })
            .sum()
    };
    let before: Vec<f64> = ["C", "H", "O"].iter().map(|e| count(&v, e)).collect();
    advance(&mut v, 300.0);
    for (i, el) in ["C", "H", "O"].iter().enumerate() {
        assert!((count(&v, el) - before[i]).abs() < 1e-12, "{el}");
    }
}

#[test]
fn no_time_no_digestion() {
    let mut v = digestion_vessel(0.010);
    let starch0 = total(&v, SUBSTRATE);
    assert!(advance(&mut v, 0.0).is_empty());
    assert_eq!(total(&v, SUBSTRATE), starch0);
}

#[test]
fn iodine_complex_follows_the_starch_left_after_table_digestion() {
    let make = || {
        let mut v = Vessel::new(crate::VesselId(0), "iodine");
        v.deposit(SpeciesId::new("water"), Moles(2.767), Phase::Liquid);
        v.deposit_lot(
            SpeciesId::new(SUBSTRATE),
            Moles(0.20 / 162.14),
            Phase::Solid,
            Some("material recipe household/cornstarch".to_string()),
            None,
        );
        v.temperature = crate::units::Kelvin::from_celsius(95.0);
        advance(&mut v, 60.0);
        v.temperature = crate::units::Kelvin::from_celsius(37.0);
        v
    };
    let control = make();
    let mut treated = make();
    let m = species::lookup_key(ENZYME).unwrap().molar_mass;
    treated.deposit(SpeciesId::new(ENZYME), Moles(0.010 / m), Phase::Aqueous);
    advance(&mut treated, 1200.0);
    let with_iodine = |mut v: Vessel| {
        v.deposit(SpeciesId::new("I2"), Moles(1.0), Phase::Aqueous);
        v.deposit(SpeciesId::new("I-"), Moles(1.0), Phase::Aqueous);
        crate::starch_iodine::complex_moles(&v)
    };
    let ratio = with_iodine(treated) / with_iodine(control);
    // Gelatinised maize RDS 81.59 % (Molecules 23 (2018) 2132, Table 6).
    assert!((ratio - (1.0 - 0.8159)).abs() < 1e-9, "{ratio}");
}

#[test]
fn en001_iodine_complex_follows_the_assumed_maize_native_fraction() {
    // Plain starch (no recipe), 0.20 g, 37 °C; 10 mg amylase = 250 U/g.
    let make = || {
        let mut v = Vessel::new(crate::VesselId(0), "en-001");
        v.deposit(SpeciesId::new("water"), Moles(2.767), Phase::Liquid);
        v.deposit_lot(
            SpeciesId::new(SUBSTRATE),
            Moles(0.20 / 162.14),
            Phase::Solid,
            None,
            None,
        );
        v.temperature = crate::units::Kelvin::from_celsius(37.0);
        v
    };
    let control = make();
    let mut treated = make();
    let m = species::lookup_key(ENZYME).unwrap().molar_mass;
    treated.deposit(SpeciesId::new(ENZYME), Moles(0.010 / m), Phase::Aqueous);
    advance(&mut treated, 1200.0);
    let with_iodine = |mut v: Vessel| {
        v.deposit(SpeciesId::new("I2"), Moles(1.0), Phase::Aqueous);
        v.deposit(SpeciesId::new("I-"), Moles(1.0), Phase::Aqueous);
        crate::starch_iodine::complex_moles(&v)
    };
    let ratio = with_iodine(treated) / with_iodine(control);
    // Native maize RDS 6.45 % (Molecules 23 (2018) 2132, Table 6).
    assert!((ratio - (1.0 - 0.0645)).abs() < 1e-9, "{ratio}");
}
