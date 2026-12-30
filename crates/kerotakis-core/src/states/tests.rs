use super::*;

#[test]
fn the_constants_come_out_of_the_enthalpies() {
    // Against the literature values a student is told to memorise.
    assert!(
        (cryoscopic_constant() - 1.86).abs() < 0.01,
        "K_f = {}",
        cryoscopic_constant()
    );
    assert!(
        (ebullioscopic_constant() - 0.512).abs() < 0.005,
        "K_b = {}",
        ebullioscopic_constant()
    );
}

#[test]
fn pure_water_freezes_at_zero() {
    let t = transitions(0.0);
    assert!((t.freezing_k - WATER_FREEZING_K).abs() < 1e-9);
    assert!((t.boiling_k - WATER_BOILING_K).abs() < 1e-9);
}

#[test]
fn salt_water_freezes_below_zero() {
    // 1 mol/kg of NaCl dissolves into ~2 mol/kg of particles. The
    // factor of two is not applied here — it arrives as molality,
    // because the caller counted Na+ and Cl- separately.
    //
    // With endpoint-held Cp this is the IDEAL answer, 3.64729 K; the
    // dilute law's 3.72 is what it becomes if the logarithm is
    // linearised. The measured 3.4 needs the solvent's real activity,
    // which is the ion-interaction route below and not available here.
    let t = transitions(2.0);
    assert!(
        (t.freezing_depression() - 3.647_291_443_617_632_5).abs() < 1e-8,
        "{} K",
        t.freezing_depression()
    );
    assert!(t.freezing_depression() < cryoscopic_constant() * 2.0);
    assert!(t.freezing_k < WATER_FREEZING_K);
    assert_eq!(t.activity_route(), ActivityRoute::IdealSolution);
}

#[test]
fn the_dilute_law_is_the_limit_of_the_relation_that_replaced_it() {
    // The two agree where the textbook says they do and part company
    // where it stops saying so. At a millimolal they are indis-
    // tinguishable; at two molal the dilute law is 3 % steeper, and
    // the sign of the disagreement is always the same — a logarithm
    // linearised at zero over-states its own descent.
    for (m, tolerance) in [(1e-3, 1e-5), (0.01, 1e-4), (0.1, 2e-3)] {
        let dilute = cryoscopic_constant() * m;
        let exact = transitions(m).freezing_depression();
        assert!(
            (dilute - exact).abs() < tolerance,
            "at {m} molal: dilute {dilute} against {exact}"
        );
    }
    let far = transitions(2.0);
    assert!(far.freezing_depression() < cryoscopic_constant() * 2.0);
}

#[test]
fn one_molal_brine_uses_the_declared_fusion_model() {
    // pitzer.dat reports a_w = 0.9668 for one molal NaCl, which is an
    // osmotic coefficient of 0.937 against a measured 0.936. Through
    // the Cp-dependent model gives −3.47934 °C. This is a model
    // consistency reference, not calibration to the approximate −3.4 observation.
    let activity = SolventActivity::from_speciation(0.96680, 2.0, 1.0);
    assert_eq!(activity.route(), ActivityRoute::IonInteraction);
    let phi = activity.osmotic_coefficient.unwrap();
    assert!((phi - 0.937).abs() < 0.002, "phi = {phi}");
    let (t, _) = transitions_with(activity, 2.0, ATMOSPHERE_KPA);
    let celsius = t.freezing_k - WATER_FREEZING_K;
    assert!(
        (celsius + 3.479_340_708_719_064_4).abs() < 1e-8,
        "{celsius} C"
    );
    // And the ceiling this solution earns. The range is stated in
    // IONIC STRENGTH, so each solution converts it at its own ratio:
    // I = 1 at Σm = 2 here, so a 1:1 chloride gets 40 mol/kgw of
    // particles where a 2:1 one would get 20. That ratio is the whole
    // reason the constant is an ionic strength and not a molality.
    assert!((activity.ceiling_molality - 40.0).abs() < 1e-9);
    assert!(t.within_model_range());
}

#[test]
fn the_osmotic_coefficient_survives_freeze_concentration() {
    // The reason φ is carried rather than a_w: a speciation solves at
    // one molality and the freezing pass asks about a liquid
    // compartment that has since given up water to ice. Re-applying φ
    // at the new molality is the whole point, and it must not silently
    // return the old answer.
    let activity = SolventActivity::from_speciation(0.96680, 2.0, 1.0);
    let concentrated = activity.water_activity(4.0);
    assert!(concentrated < activity.water_activity(2.0));
    assert!(
        (concentrated - 0.93470).abs() < 1e-4,
        "a_w at 4 molal = {concentrated}"
    );
}

#[test]
fn a_number_that_is_not_an_activity_falls_back_to_ideal() {
    for bad in [0.0, -1.0, 1.5, f64::NAN, f64::INFINITY] {
        assert_eq!(
            SolventActivity::from_speciation(bad, 2.0, 1.0).route(),
            ActivityRoute::IdealSolution,
            "a_w = {bad}"
        );
    }
    // An activity that IS in range but implies an impossible osmotic
    // coefficient is refused the same way: 0.5 at a millimolal would be
    // φ = 38.
    assert_eq!(
        SolventActivity::from_speciation(0.5, 1e-3, 1e-3).route(),
        ActivityRoute::IdealSolution
    );
    // And a pure-water speciation, with nothing dissolved to divide by.
    assert_eq!(
        SolventActivity::from_speciation(1.0, 0.0, 0.0).route(),
        ActivityRoute::IdealSolution
    );
}

#[test]
fn each_route_states_where_it_stops() {
    let ideal = SolventActivity::ideal();
    assert!(ideal.covers(IDEAL_MAX_PARTICLE_MOLALITY));
    assert!(!ideal.covers(IDEAL_MAX_PARTICLE_MOLALITY + 1e-9));
    assert!(ideal
        .out_of_range_reason(9.0)
        .render(crate::i18n::Locale::EN)
        .contains("Raoult"));
    // A saturated chloride brine is not near the ion-interaction
    // range's edge, and should not be: halite saturates at I = 6.11 and
    // `pitzer.dat` carries the evaporite sequence out to bischofite near
    // I = 17. At I = 6 with 12 mol/kgw of particles the ceiling is 40.
    let saturated = SolventActivity::from_speciation(0.7594, 12.0, 6.0);
    assert_eq!(saturated.route(), ActivityRoute::IonInteraction);
    assert!(saturated.covers(12.0), "{}", saturated.ceiling_molality);
    assert!(saturated.covers(39.9));
    assert!(!saturated.covers(40.1));
    // And the 2:1 salt that the old halite-shaped ceiling refused: for
    // a chloride whose ionic strength EQUALS its particle molality the
    // same range is 20, and a road-salt brine at 6 is inside it.
    let two_to_one = SolventActivity::from_speciation(0.85, 6.0, 6.0);
    assert_eq!(two_to_one.route(), ActivityRoute::IonInteraction);
    assert!(two_to_one.covers(6.0));
    assert!((two_to_one.ceiling_molality - 20.0).abs() < 1e-9);
}

#[test]
fn a_saturated_brine_boils_where_a_cook_finds_it() {
    // 6 molal NaCl — near halite saturation — reports a_w = 0.7594
    // under pitzer.dat, an osmotic coefficient of 1.273 against a
    // measured 1.271. The exact relation puts its boil at 108.0 °C
    // where a measurement finds 108.7; the dilute law said 106.1, so
    // the correction is worth nearly two degrees and it is on the
    // OPPOSITE side from the freezing case, because above about three
    // molal the osmotic coefficient of a chloride passes one.
    let activity = SolventActivity::from_speciation(0.75940, 12.0, 6.0);
    let (t, _) = transitions_with(activity, 12.0, ATMOSPHERE_KPA);
    let celsius = t.boiling_k - WATER_FREEZING_K;
    assert!((celsius - 108.0).abs() < 0.1, "{celsius} C");
    assert!(t.boiling_elevation() > ebullioscopic_constant() * 12.0);
}

#[test]
fn seawater_is_in_the_right_place() {
    // Seawater is ~1.1 mol/kg of dissolved ions and freezes near -1.9 C.
    let t = transitions(1.1);
    let celsius = t.freezing_k - 273.15;
    assert!(
        (-2.3..-1.6).contains(&celsius),
        "seawater freezes at {celsius:.2} C"
    );
}

#[test]
fn boiling_rises_much_less_than_freezing_falls() {
    // K_b is about a quarter of K_f, which is why cooks salting pasta
    // water for a higher boiling point are wasting their time.
    let t = transitions(2.0);
    assert!(t.boiling_elevation() < t.freezing_depression() / 3.0);
}

#[test]
fn brine_boundary_is_finite_and_matches_its_declared_temperature() {
    let maximum = brine_model_max_particle_molality();
    assert!(maximum.is_finite() && maximum > 10.0);
    assert!((transitions(maximum).freezing_k - BRINE_MODEL_MIN_K).abs() < 1e-9);
    // Inverted through the ideal relation, not through K_f·m: the
    // dilute law put this at 11.37 mol/kgw and the relation the bench
    // now integrates Cp-dependent fusion and puts it at 12.72661421.
    assert!((maximum - 12.726_614_210_506_662).abs() < 1e-8, "{maximum}");
}

#[test]
fn the_seam_between_freezing_and_boiling_is_one_activity() {
    // Both temperatures come from the same a_w, so nothing can move one
    // without moving the other, and the directions are opposite. This
    // is the invariant that the two relations are one derivation.
    let activity = SolventActivity::from_speciation(0.96680, 2.0, 1.0);
    let (t, _) = transitions_with(activity, 2.0, ATMOSPHERE_KPA);
    assert!((t.water_activity() - 0.96680).abs() < 1e-9);
    assert!(t.freezing_k < WATER_FREEZING_K);
    assert!(t.boiling_k > WATER_BOILING_K);
    // and the van 't Hoff factor a table would print for one molal
    // NaCl, computed rather than looked up.
    let i = t.effective_vant_hoff_factor(1.0).unwrap();
    assert!((i - 1.870_613_284_257_561_3).abs() < 0.002, "i = {i}");
}
