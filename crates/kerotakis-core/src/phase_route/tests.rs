use super::*;

#[test]
fn hydrate_formulas_split_into_salt_and_water() {
    assert_eq!(split_hydrate("MgSO4·7H2O"), Some(("MgSO4", 7.0)));
    assert_eq!(split_hydrate("CaSO4·2H2O"), Some(("CaSO4", 2.0)));
    assert_eq!(split_hydrate("NaCl"), None);
    // A lone water without a count is one water, not zero.
    assert_eq!(split_hydrate("XY·H2O"), Some(("XY", 1.0)));
}

/// International Critical Tables VII, pp. 254, 263, 276, 280, 281, 283,
/// 292 and 298, K and atm, read on the page images: up to the temperature
/// at which the wetter crystal gives way in its solution. Copper sulfate
/// is given by formulas there, worked out at both ends of their range.
#[test]
fn steam_over_wet_crystals_is_what_was_measured() {
    type Pressures = &'static [(f64, f64)];
    let measured: [(&str, &str, Pressures); 12] = [
        (
            "chalcanthite",
            "CuSO4·3H2O",
            &[(298.1, 0.0103), (373.1, 0.931)],
        ),
        (
            "CuSO4·3H2O",
            "CuSO4·H2O",
            &[(298.1, 0.00686), (373.1, 0.721)],
        ),
        (
            "epsomite",
            "MgSO4·6H2O",
            &[(288.05, 0.00641), (318.17, 0.0753)],
        ),
        (
            "ZnSO4·7H2O",
            "ZnSO4·6H2O",
            &[(289.6, 0.0096), (307.6, 0.0375)],
        ),
        (
            "ZnSO4·6H2O",
            "ZnSO4·H2O",
            &[(290.95, 0.0104), (304.8, 0.02773)],
        ),
        (
            "MnSO4·5H2O",
            "MnSO4·H2O",
            &[(282.1, 0.00741), (293.1, 0.01703)],
        ),
        (
            "CoCl2·6H2O",
            "CoCl2·2H2O",
            &[(296.15, 0.0084), (325.35, 0.0639)],
        ),
        ("NiSO4·7H2O", "NiSO4·6H2O", &[(298.1, 0.02722)]),
        (
            "CoSO4·7H2O",
            "CoSO4·6H2O",
            &[(298.1, 0.0224), (313.32, 0.0637)],
        ),
        (
            "SrCl2·6H2O",
            "SrCl2·2H2O",
            &[(287.85, 0.00432), (323.1, 0.06126)],
        ),
        (
            "NiCl2·6H2O",
            "NiCl2·4H2O",
            &[(303.8, 0.02), (308.35, 0.0296)],
        ),
        (
            "NiCl2·4H2O",
            "NiCl2·2H2O",
            &[(298.1, 0.008), (339.44, 0.1106)],
        ),
    ];
    let waters = |key| {
        let formula = crate::species::lookup_key(key).unwrap().formula;
        split_hydrate(formula).unwrap().1
    };
    let mut off = Vec::new();
    for (wet, dry, points) in measured {
        let salt = hydrating_salts()
            .iter()
            .find(|forms| forms.iter().any(|form| form.key == wet))
            .unwrap();
        for (kelvin, atm) in points {
            let k = steam_reaches_k(salt, wet, dry, waters(wet) - waters(dry), *atm).unwrap();
            println!("{wet} {dry} {atm} atm: {:+.1} K", k - kelvin);
            off.push((k - kelvin).abs());
        }
    }
    let mean = off.iter().sum::<f64>() / off.len() as f64;
    println!("{mean:.1} K in the mean");
    assert!(mean < 2.5 && off.iter().all(|k| *k < 6.0), "{off:?}");
}

/// Drying and wetting are one reaction run both ways: what the drying
/// took up, the wetting gives back.
#[test]
fn drying_takes_what_wetting_gives() {
    for forms in hydrating_salts() {
        for form in forms {
            let Some(step) = form.dries else {
                continue;
            };
            let limit = step.at_k;
            assert!((330.0..650.0).contains(&limit), "{} at {limit}", form.key);
            let cost = drying_j(form.key, step.to, step.waters).unwrap();
            let per_water = cost / step.waters / 1000.0;
            // Steam alone takes 44 kJ/mol at 25 °C; the crystal holds it
            // a little tighter.
            assert!(
                (44.0..95.0).contains(&per_water),
                "{}: {per_water}",
                form.key
            );

            let mut v = Vessel::new(crate::VesselId(0), "crucible");
            v.deposit(SpeciesId::new(form.key), Moles(1.0), Phase::Solid);
            v.temperature = crate::units::Kelvin(limit + 50.0);
            let paid = v.energy_between(limit, limit + 50.0);
            let units = dry_solid(&mut v, form.key, step.to, step.waters, limit);
            assert!((units * cost / paid - 1.0).abs() < 1e-9, "{}", form.key);
            assert_eq!(v.temperature.0, limit);

            // What it becomes keeps its water to a higher temperature, by
            // what an estimate from the heat alone can tell.
            let next = forms.iter().find(|f| f.key == step.to).unwrap();
            println!("{} {:.0} C {}", form.key, limit - 273.15, step.to);
            assert!(next.dries.is_none_or(|next| next.at_k > limit - 12.0));
        }
    }
}

fn forms_of(anhydrous: &str) -> &'static [CrystalForm] {
    hydrating_salts()
        .iter()
        .find(|forms| forms[0].key == anhydrous)
        .unwrap()
}

#[test]
fn an_isomer_is_not_the_anhydrous_salt() {
    assert!(crate::species::lookup_key("lactose_monohydrate").is_some());
    assert!(!hydrating_salts().iter().any(|f| f[0].key == "sucrose"));
    assert!(!hydrate_pairs().iter().any(|p| p.anhydrous == "sucrose"));
}

/// Treat each measured Gibbs energy as missing in turn and check the
/// fallback. For a crystal of more than two waters the
/// temperature it gives is within 20 K of the one from the Gibbs energy.
/// The last one or two are held less alike: 31 K too cold for strontium
/// chloride, 28 K too hot for copper chloride, 46 K for zinc sulfate.
#[test]
fn crystal_water_gains_the_same_entropy_everywhere() {
    use crate::formation::{gibbs_kj, CRYSTAL_WATER_TO_STEAM_J_PER_K, STEAM_GIBBS_KJ};
    let standard = crate::units::Kelvin::STANDARD.0;
    let mut found = Vec::new();
    for forms in hydrating_salts() {
        let dry = forms[0].key;
        for form in &forms[1..] {
            let (Some(wet_kj), Some(dry_kj)) = (gibbs_kj(form.key), gibbs_kj(dry)) else {
                continue;
            };
            let heat = drying_j(form.key, dry, form.waters).unwrap() / form.waters;
            let work = 1000.0 * ((dry_kj - wet_kj) / form.waters + STEAM_GIBBS_KJ);
            let entropy = (heat - work) / standard;
            let off = heat / estimated_entropy(forms, dry, form.waters) - heat / entropy;
            let allowed = if form.waters > 2.0 { 20.0 } else { 47.0 };
            assert!(
                off.abs() < allowed,
                "{}: {entropy:.1} J/K, {off:.0} K off",
                form.key
            );
            println!("{}: {entropy:.1} J/K, {off:.0} K off", form.key);
            found.push(entropy);
        }
    }
    assert!(found.len() > 12, "{}", found.len());
    let mean = found.iter().sum::<f64>() / found.len() as f64;
    assert!(
        (mean - CRYSTAL_WATER_TO_STEAM_J_PER_K).abs() < 1.0,
        "{mean}"
    );
}

#[test]
fn strontium_chloride_keeps_the_last_water_longest() {
    let forms = forms_of("SrCl2");
    let step = |n| forms.iter().find(|f| f.waters == n).unwrap().dries.unwrap();
    assert_eq!(step(6.0).to, "SrCl2·2H2O");
    assert_eq!(step(2.0).to, "SrCl2·H2O");
    assert_eq!(step(1.0).to, "SrCl2");
    assert!(step(1.0).at_k > step(2.0).at_k);
    assert!((estimated_entropy(forms, "SrCl2", 1.0) - 137.4).abs() < 0.1);
    // Where both Gibbs energies are known, they take precedence.
    assert!((step(1.0).at_k - 499.5).abs() < 1.0);
}

/// International Critical Tables VII, p. 294. The pressures rise as for
/// 47.6 kJ/mol and the heats of formation give 51.9. From 172 C, where the
/// step is taken from them, down to the first of these that is 9 K.
#[test]
fn calcium_chloride_keeps_two_waters_to_172_c() {
    let forms = forms_of("CaCl2");
    for (kelvin, atm) in [(338.1, 0.017), (373.1, 0.079), (448.6, 1.108)] {
        let k = steam_reaches_k(forms, "CaCl2·2H2O", "CaCl2·H2O", 1.0, atm).unwrap();
        assert!((k - kelvin).abs() < 9.0, "{atm} atm: {k} for {kelvin}");
    }
    let dries = forms.iter().find(|f| f.waters == 2.0).unwrap().dries;
    let dries = dries.unwrap();
    assert_eq!(dries.to, "CaCl2·H2O");
    assert!((dries.at_k - 445.0).abs() < 2.0, "{}", dries.at_k);
}

/// Eberbach et al. (2025), doi:10.1021/acs.cgd.4c00628, heating at
/// 0.1 K/min. These are ramp onsets. Do not fit equilibrium constants to
/// them or reverse this path for uptake. Cooling visits a 1/3 hydrate.
#[test]
fn compare_both_calcium_chloride_steps_at_twelve_mbar() {
    let forms = forms_of("CaCl2");
    let mut previous = 0.0;
    for (from, to, onset) in [
        ("CaCl2·2H2O", "CaCl2·H2O", 81.0),
        ("CaCl2·H2O", "CaCl2", 110.0),
    ] {
        let at = |atm| steam_reaches_k(forms, from, to, 1.0, atm).unwrap();
        let k = at(12.0 / 1013.25);
        assert!(k > previous && k < at(1.0), "{from}: {k} K");
        previous = k;
        println!(
            "DRYING {}",
            serde_json::json!({
                "from": from, "to": to, "mbar": 12, "model_c": k - 273.15, "onset_c": onset
            })
        );
    }
}

#[test]
fn a_hydrate_with_only_a_heat_dries_too() {
    // What the rule gives, 30 K to either side. Not measured values.
    for (salt, waters, low, high) in [
        ("FeCl2", 4.0, 100.0, 160.0),
        ("Sr(OH)2", 8.0, 82.0, 142.0),
        ("MnSO4", 1.0, 163.0, 223.0),
    ] {
        let mut forms = forms_of(salt).iter();
        let form = forms.find(|form| form.waters == waters).unwrap();
        let dries = form.dries.unwrap().at_k - 273.15;
        assert!((low..high).contains(&dries), "{salt}: {dries}");
    }
}

#[test]
fn water_is_shared_by_the_lever_rule() {
    let soda = forms_of("Na2CO3");
    let waters: Vec<f64> = soda.iter().map(|f| f.waters).collect();
    assert_eq!(waters, [0.0, 1.0, 10.0]);
    let share = |water, now| solid_field(soda, 1.0, water, now);
    assert_eq!(share(0.25, 298.15), Some(vec![0.75, 0.25, 0.0]));
    assert_eq!(share(5.5, 298.15), Some(vec![0.0, 0.5, 0.5]));
    assert_eq!(share(10.0, 298.15), Some(vec![0.0, 0.0, 1.0]));
    // More water than the wettest stable crystal holds: a solution stays.
    assert_eq!(share(10.1, 298.15), None);
    assert_eq!(share(5.5, 310.0), None);
}

#[test]
fn only_a_melt_the_activity_models_cover_is_melted() {
    assert!(melts_in_own_water("Na2SO4·10H2O"));
    assert!(!melts_in_own_water("FeCl3·6H2O"));
}

#[test]
fn every_pair_conserves_mass_exactly() {
    // The whole hydrate lesson is a mass ledger, so the molar masses
    // have to be additive to the digit. If a hydrate's molar mass is
    // not its salt plus its water, the crucible cannot balance and no
    // amount of careful arithmetic downstream will fix it.
    for pair in hydrate_pairs() {
        let h = crate::species::lookup(&SpeciesId::new(pair.hydrate)).unwrap();
        let a = crate::species::lookup(&SpeciesId::new(pair.anhydrous)).unwrap();
        let w = crate::species::lookup(&SpeciesId::new("water")).unwrap();
        let sum = a.molar_mass + pair.waters * w.molar_mass;
        assert!(
            (h.molar_mass - sum).abs() < 1e-9,
            "{}: {} != {} + {}×{}",
            pair.hydrate,
            h.molar_mass,
            a.molar_mass,
            pair.waters,
            w.molar_mass
        );
    }
}

#[test]
fn a_substance_that_melts_does_not_also_sublime() {
    // The registry records sublimation only where melting is not what
    // happens; iodine at one atmosphere melts, whatever the demo says.
    for species in crate::species::registry() {
        if let Some(t) = species.transitions {
            if t.sublimation_k.is_some() && t.melting_k.is_some() {
                assert!(
                    sublimes_at(&SpeciesId::new(species.key)).is_none(),
                    "{} claims both a melting and a sublimation route",
                    species.key
                );
            }
        }
    }
}

/// What lies on a shelf at half humidity, as it is known to: blue vitriol,
/// Epsom salt, borax and hypo keep; sodium phosphate with twelve waters, white
/// vitriol, washing soda and Glauber's salt crumble; and the white salts take water up.
#[test]
fn crystals_on_the_shelf() {
    let room = 0.5 * 0.03126;
    let turns = |key: &str| turns_in_air(key, 298.15, room);
    for keeps in [
        "chalcanthite",
        "epsomite",
        "Na2B4O7·10H2O",
        "Na2S2O3·5H2O",
        "BaCl2·2H2O",
    ] {
        assert_eq!(turns(keeps), None, "{keeps}");
    }
    for crumbles in [
        "Na2HPO4·12H2O",
        "ZnSO4·7H2O",
        "Na2CO3·10H2O",
        "Na2SO4·10H2O",
    ] {
        assert!(turns(crumbles).unwrap().waters < 0.0, "{crumbles}");
    }
    for (dry, waters) in [("CuSO4", 5.0), ("MgSO4", 7.0), ("BaCl2", 2.0)] {
        let (mut key, mut all) = (dry, 0.0);
        while let Some(step) = turns(key) {
            key = step.to;
            all += step.waters;
        }
        assert_eq!(all, waters, "{dry} ends as {key}");
    }
    // A salt whose steam nobody measured is left alone.
    assert_eq!(turns("NaCl"), None);
}
