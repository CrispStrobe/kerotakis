use super::*;

use crate::units::{Kelvin, Moles};
use crate::vessel::{Provenance, SolutionInfo};

fn detail(name: &str, molality: f64) -> SpeciesDetail {
    SpeciesDetail {
        name: name.to_string(),
        molality,
        activity: molality,
    }
}

fn beaker(species: Vec<SpeciesDetail>) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.temperature = Kelvin::STANDARD;
    v.solution = Some(SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: None,
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph: 7.0,
        ionic_strength: 0.05,
        species,
        provenance: Some(Provenance {
            engine: "PHREEQC (IPhreeqc)".into(),
            dataset: "wateq4f.dat".into(),
            model: "Debye–Hückel".into(),
            dataset_sources: Vec::new(),
            routing: "the only aqueous engine wired in this test".into(),
            routing_phrase: None,
            dataset_phrase: None,
            model_phrase: None,
        }),
    });
    v
}

/// Silver nitrate met by table salt. The equation the bench must write
/// is about silver and chloride; the sodium and the nitrate are still
/// floating there and must not appear in it.
///
/// The molalities are the shape PHREEQC actually returns for this
/// beaker, and they are hostile to two obvious shortcuts. Free silver
/// sits at 7 nmol/kgw — a precipitation depletes its own ions, so any
/// "trace" floor of our own would blind this to the case it exists
/// for. And the neutral AgCl(aq) complex is fifty times more abundant
/// than Ag⁺, so picking the most abundant silver species outright
/// would write `AgCl(aq) → AgCl(s)`.
#[test]
fn silver_chloride_drops_its_spectators() {
    let v = beaker(vec![
        detail("Na+", 0.086),
        detail("NO3-", 0.059),
        detail("Cl-", 0.027),
        detail("AgCl", 3.6e-7),
        detail("H+", 1e-7),
        detail("OH-", 1e-7),
        detail("AgCl2-", 8.8e-10),
        detail("Ag+", 6.7e-9),
    ]);
    let event = Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("AgCl"),
        moles: Moles(0.0058),
        dry: false,
    };
    let net =
        net_ionic(&event, &v, Locale::EN).expect("a precipitate with speciation is derivable");

    assert_eq!(net.basis, IonicBasis::Precipitation);
    assert_eq!(net.equation, "Ag⁺(aq) + Cl⁻(aq) → AgCl(s)");

    let names: Vec<&str> = net.reactants.iter().map(|t| t.species.as_str()).collect();
    assert!(names.contains(&"Ag+") && names.contains(&"Cl-"));
    assert!(
        !names.contains(&"Na+") && !names.contains(&"NO3-"),
        "the spectators must not be in the equation: {names:?}"
    );
    assert!(net.reactants.iter().all(|t| t.coefficient == 1));

    let spectators: Vec<&str> = net.spectators.iter().map(|t| t.species.as_str()).collect();
    assert_eq!(spectators, vec!["Na+", "NO3-"]);
    assert_eq!(net.spectator_phrase().as_deref(), Some("Na⁺, NO₃⁻"));
    assert!(net.provenance.as_deref().unwrap().contains("PHREEQC"));
}

/// Lye into magnesium chloride. The coefficient is not 1, and it has to
/// be solved rather than assumed: two hydroxides per magnesium.
#[test]
fn magnesium_hydroxide_balances_its_hydroxide() {
    let v = beaker(vec![
        detail("Cl-", 0.10),
        detail("Na+", 0.10),
        detail("Mg+2", 1.0e-4),
        detail("OH-", 1.0e-3),
        detail("H+", 1.0e-11),
    ]);
    let event = Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("Mg(OH)2"),
        moles: Moles(0.01),
        dry: false,
    };
    let net = net_ionic(&event, &v, Locale::EN).expect("hydroxide precipitation is derivable");
    assert_eq!(net.equation, "Mg²⁺(aq) + 2 OH⁻(aq) → Mg(OH)₂(s)");
    assert_eq!(
        net.spectators
            .iter()
            .map(|t| t.species.as_str())
            .collect::<Vec<_>>(),
        vec!["Cl-", "Na+"]
    );
}

/// Caustic soda met by hydrochloric acid. The engine computed how much
/// acidity cancelled; the equation is about water, and nothing else in
/// the beaker took part.
#[test]
fn neutralisation_is_water_forming() {
    let v = beaker(vec![
        detail("Na+", 0.10),
        detail("Cl-", 0.10),
        detail("H+", 1.0e-7),
        detail("OH-", 1.0e-7),
    ]);
    let event = Event::Neutralised {
        vessel: VesselId(0),
        moles: Moles(0.01),
    };
    let net = net_ionic(&event, &v, Locale::EN).expect("a characterised solution can say this");
    assert_eq!(net.basis, IonicBasis::Neutralisation);
    assert_eq!(net.equation, "H⁺(aq) + OH⁻(aq) → H₂O(l)");
    assert_eq!(
        net.spectators
            .iter()
            .map(|t| t.species.as_str())
            .collect::<Vec<_>>(),
        vec!["Na+", "Cl-"]
    );
}

/// No speciation, no equation. A vessel no aqueous solver has looked at
/// still precipitates things — a nonaqueous or curated path can emit
/// the event — and the honest answer there is silence, not a guess at
/// which ions "would" have been present.
#[test]
fn without_speciation_there_is_nothing_to_say() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.solution = None;
    let event = Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("AgCl"),
        moles: Moles(0.0058),
        dry: false,
    };
    assert_eq!(net_ionic(&event, &v, Locale::EN), None);

    // Characterised, but with nothing in it that could have made the
    // solid: still nothing to say rather than an invented partner.
    let barren = beaker(vec![detail("Na+", 0.1), detail("NO3-", 0.1)]);
    assert_eq!(net_ionic(&event, &barren, Locale::EN), None);
}

/// An event that is not a reaction between ions earns no equation.
#[test]
fn other_events_earn_no_equation() {
    let v = beaker(vec![detail("Na+", 0.1), detail("Cl-", 0.1)]);
    let event = Event::Dissolved {
        vessel: VesselId(0),
        species: SpeciesId::new("NaCl"),
        moles: Moles(0.01),
    };
    assert_eq!(net_ionic(&event, &v, Locale::EN), None);
}

/// Below the observability floor nothing is told, so nothing is
/// derived either — the equation strip must not contradict the feed.
#[test]
fn a_trace_precipitate_is_not_announced() {
    let v = beaker(vec![
        detail("Ag+", 1e-5),
        detail("Cl-", 1e-5),
        detail("Na+", 0.1),
        detail("NO3-", 0.1),
    ]);
    let events = vec![Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("AgCl"),
        moles: Moles(1e-12),
        dry: false,
    }];
    assert!(net_ionic_for(&events, std::slice::from_ref(&v), Locale::EN).is_empty());
}

/// The complete equation for the silver-chloride beaker: the same
/// reaction with the sodium and the nitrate standing on both sides,
/// each flagged so the shell can strike it through.
#[test]
fn the_complete_equation_carries_its_spectators_on_both_sides() {
    let v = beaker(vec![
        detail("Na+", 0.086),
        detail("NO3-", 0.059),
        detail("Cl-", 0.027),
        detail("AgCl", 3.6e-7),
        detail("H+", 1e-7),
        detail("OH-", 1e-7),
        detail("Ag+", 6.7e-9),
    ]);
    let event = Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("AgCl"),
        moles: Moles(0.0058),
        dry: false,
    };
    let net = net_ionic(&event, &v, Locale::EN).expect("derivable");
    let complete = net
        .complete
        .as_ref()
        .expect("both spectators are unambiguous");

    assert_eq!(
        complete.equation,
        "Ag⁺(aq) + Cl⁻(aq) + Na⁺(aq) + NO₃⁻(aq) → AgCl(s) + Na⁺(aq) + NO₃⁻(aq)"
    );
    // The flag is the whole interface to the strike-through: the
    // engine marks, the host draws.
    assert!(complete
        .reactants
        .iter()
        .filter(|t| t.spectator)
        .map(|t| t.species.as_str())
        .eq(["Na+", "NO3-"]));
    assert_eq!(complete.products.iter().filter(|t| t.spectator).count(), 2);
    assert!(net.reactants.iter().all(|t| !t.spectator));
    assert_charge_balances(complete);
}

/// **The case a 1:1 suite would have passed on the bug this fixes.**
/// Barium chloride met by sodium sulfate: the spectators are 2 Na⁺ and
/// 2 Cl⁻, and a `coefficient: 1` on either would be a lie about a
/// bottle. Nothing in the beaker says "two" — it falls out of barium
/// carrying twice the charge sodium does.
#[test]
fn barium_sulfate_needs_two_of_each_spectator() {
    let v = beaker(vec![
        detail("Na+", 0.10),
        detail("Cl-", 0.10),
        detail("SO4-2", 2.0e-5),
        detail("Ba+2", 1.0e-5),
        detail("H+", 1e-7),
        detail("OH-", 1e-7),
    ]);
    let event = Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("BaSO4"),
        moles: Moles(0.004),
        dry: false,
    };
    let net = net_ionic(&event, &v, Locale::EN).expect("derivable");
    assert_eq!(net.equation, "Ba²⁺(aq) + SO₄²⁻(aq) → BaSO₄(s)");

    let complete = net
        .complete
        .as_ref()
        .expect("one cation, one anion: determined");
    assert_eq!(
        complete.equation,
        "Ba²⁺(aq) + SO₄²⁻(aq) + 2 Na⁺(aq) + 2 Cl⁻(aq) \
             → BaSO₄(s) + 2 Na⁺(aq) + 2 Cl⁻(aq)"
    );
    for side in [&complete.reactants, &complete.products] {
        for term in side.iter().filter(|t| t.spectator) {
            assert_eq!(term.coefficient, 2, "{}", term.species);
        }
    }
    assert_charge_balances(complete);
}

/// Neutralisation writes out too, and the spectators are the salt that
/// is left: `H⁺ + Cl⁻ + Na⁺ + OH⁻ → H₂O + Na⁺ + Cl⁻`.
#[test]
fn neutralisation_writes_out_the_salt_that_stays_dissolved() {
    let v = beaker(vec![
        detail("Na+", 0.10),
        detail("Cl-", 0.10),
        detail("H+", 1.0e-7),
        detail("OH-", 1.0e-7),
    ]);
    let event = Event::Neutralised {
        vessel: VesselId(0),
        moles: Moles(0.01),
    };
    let net = net_ionic(&event, &v, Locale::EN).expect("derivable");
    let complete = net.complete.as_ref().expect("one cation, one anion");
    assert_eq!(
        complete.equation,
        "H⁺(aq) + OH⁻(aq) + Na⁺(aq) + Cl⁻(aq) → H₂O(l) + Na⁺(aq) + Cl⁻(aq)"
    );
    assert_charge_balances(complete);
}

/// **The refusal, which matters as much as the success.** Two cations
/// in solution and a chloride to account for: whether the silver came
/// in beside nitrate or beside perchlorate is not something the beaker
/// says, so nothing is drawn. The net equation is unaffected — that is
/// the fallback, and falling back to it is the correct outcome.
#[test]
fn an_ambiguous_counter_ion_draws_no_complete_equation() {
    let v = beaker(vec![
        detail("Na+", 0.086),
        detail("K+", 0.080),
        detail("NO3-", 0.059),
        detail("Cl-", 0.027),
        detail("H+", 1e-7),
        detail("OH-", 1e-7),
        detail("Ag+", 6.7e-9),
    ]);
    let event = Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("AgCl"),
        moles: Moles(0.0058),
        dry: false,
    };
    let net = net_ionic(&event, &v, Locale::EN).expect("the NET line still ships");
    assert_eq!(net.equation, "Ag⁺(aq) + Cl⁻(aq) → AgCl(s)");
    assert!(
        net.complete.is_none(),
        "two cations cannot both have accompanied the chloride: {:?}",
        net.complete
    );
}

/// The other refusal: a demand no spectator of that sign can meet.
/// Pure acid met by pure base leaves nothing spectating at all, and a
/// "complete" equation identical to the net one is not a second line.
#[test]
fn nothing_spectating_means_nothing_to_write_out() {
    let v = beaker(vec![detail("H+", 1.0e-7), detail("OH-", 1.0e-7)]);
    let event = Event::Neutralised {
        vessel: VesselId(0),
        moles: Moles(0.01),
    };
    let net = net_ionic(&event, &v, Locale::EN).expect("the net line is still derivable");
    assert!(net.spectators.is_empty());
    assert!(net.complete.is_none());

    // And a solution holding only a cation cannot say what the silver
    // arrived beside.
    let one_sided = beaker(vec![
        detail("Na+", 0.086),
        detail("Cl-", 0.027),
        detail("H+", 1e-7),
        detail("OH-", 1e-7),
        detail("Ag+", 6.7e-9),
    ]);
    let precipitate = Event::Precipitated {
        vessel: VesselId(0),
        species: SpeciesId::new("AgCl"),
        moles: Moles(0.0058),
        dry: false,
    };
    let net = net_ionic(&precipitate, &one_sided, Locale::EN).expect("net is derivable");
    assert_eq!(net.equation, "Ag⁺(aq) + Cl⁻(aq) → AgCl(s)");
    assert!(
        net.complete.is_none(),
        "no anion is left over to have come in beside the silver"
    );
}

/// Charge on each side of a complete ionic equation is a claim about
/// bottles, and bottles are neutral. Asserted directly rather than
/// trusted to the solver that produced it.
fn assert_charge_balances(complete: &CompleteIonic) {
    let charge = |terms: &[IonTerm]| -> i64 {
        terms
            .iter()
            .map(|t| t.charge as i64 * t.coefficient as i64)
            .sum()
    };
    assert_eq!(
        charge(&complete.reactants),
        charge(&complete.products),
        "charge must balance across the arrow: {}",
        complete.equation
    );
    assert_eq!(
        charge(&complete.reactants),
        0,
        "each side is a set of neutral reagents: {}",
        complete.equation
    );
    assert_eq!(charge(&complete.products), 0, "{}", complete.equation);
}

/// A spectator flag that is false never reaches the wire, so every
/// host that read the August contract reads the identical bytes.
#[test]
fn the_net_terms_serialise_exactly_as_they_did() {
    let term = IonTerm::new("Ag+", 1, 1, Phase::Aqueous);
    let json = serde_json::to_string(&term).expect("a term serialises");
    assert!(!json.contains("spectator"), "{json}");
    let carried = term.spectating(2);
    let json = serde_json::to_string(&carried).expect("a spectator serialises");
    assert!(json.contains("\"spectator\":true"), "{json}");
    assert_eq!(carried.coefficient, 2);
}

#[test]
fn charges_are_typeset_the_way_they_are_read() {
    assert_eq!(typeset("Ag+"), "Ag⁺");
    assert_eq!(typeset("NO3-"), "NO₃⁻");
    assert_eq!(typeset("SO4-2"), "SO₄²⁻");
    assert_eq!(typeset("Ca+2"), "Ca²⁺");
    assert_eq!(typeset("H2O"), "H₂O");
    assert_eq!(typeset("Mg(OH)2"), "Mg(OH)₂");
    assert_eq!(typeset("Na2SO4·10H2O"), "Na₂SO₄·10H₂O");
    assert_eq!(typeset("SiO2:2H2O"), "SiO₂:2H₂O");
}
