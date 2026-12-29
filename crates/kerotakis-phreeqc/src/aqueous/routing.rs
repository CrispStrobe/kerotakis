//! Dataset routing announcements, boundary diagnostics, and fast-redox distribution.

use super::*;

/// Moles of free hydroxide, from PHREEQC's own species distribution.
///
/// `None` speciation means no solve has characterised this vessel yet, and
/// a beaker nobody has solved holds no measured hydroxide — which is the
/// right answer for the step that first adds an alkali, because the base
/// is then still a portion and is priced as one.
pub(super) fn free_hydroxide_moles(species: Option<&[SpeciesDetail]>, water_kg: f64) -> f64 {
    measured_species_moles(species, "OH-", water_kg)
}

/// Moles of one species, from PHREEQC's own distribution. Absent means the
/// engine did not report it, which for `H+` or `OH-` means negligible.
pub(super) fn measured_species_moles(
    species: Option<&[SpeciesDetail]>,
    name: &str,
    water_kg: f64,
) -> f64 {
    species
        .unwrap_or(&[])
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.molality * water_kg)
        .unwrap_or(0.0)
}

/// Say which dataset answers this beaker — once, at the moment it becomes
/// true, and not again while it holds.
///
/// **The rule is #653's and this is the only implementation of it.** That
/// PR built fire-on-change for the direct solve
/// ([`PhreeqcEquilibrator::finalize_solution_info`]) and tested it; the
/// owner's 2026-09-18 ruling extends it to the two paths that were writing
/// a `Provenance` into the vessel and announcing nothing — MIX, and
/// solvent-only characterisation. A vessel filled either way held
/// provenance in its state that no reader could ever reach, because the
/// drawer reads `event.provenance` and no event carried it.
///
/// The comparison is [`Provenance::source_key`] — the engine, the dataset,
/// the model, and the SHAPE of the routing recipe, with every measurement
/// taken out of it. A number moving inside a reason is not a new reason:
/// the concentrated-brine route carries the molality in its own sentence
/// and that moves with every spoonful of salt.
///
/// It is compared against [`Vessel::aqueous_routing_said`] — what this
/// vessel has been TOLD — and not against `solution.provenance`, which is
/// the current source and which a later solver in the stack nests its own
/// clause into. That field moves for reasons a reader was never told
/// about; this one is the record of the telling.
///
/// **Why the state lives on the vessel.** The thermal fixed point solves a
/// CLONE of the vessel up to eight times per step and keeps only the last
/// one's events. Memory held in the solver would announce on the first
/// pass and be silent on the pass whose events actually survive.
pub(super) fn announce_routing(
    vessel: &mut Vessel,
    provenance: &Provenance,
    events: &mut Vec<Event>,
) {
    let said = provenance.source_key();
    if vessel.aqueous_routing_said.as_deref() == Some(said.as_str()) {
        return;
    }
    vessel.aqueous_routing_said = Some(said);
    events.push(Event::SolutionRouted {
        vessel: vessel.id,
        provenance: provenance.clone(),
    });
}

/// What to call the dataset a solve ran on — the file NAME in a slot, and
/// the clauses around it as the part a catalogue translates.
///
/// Not simply `{tag}.dat`, because minteq.v4 is not run as vendored: this
/// lab adds one reviewed lactate definition to it (see
/// `databases::minteq_v4`). Reporting the bare filename would name a
/// database we are not running, in the field whose entire job is to let a
/// reader trace where a number came from.
///
/// **And that is exactly why this is a recipe and not a string.** What it
/// used to build was one sentence — *wateq4f.dat plus USBM IC 9429
/// reference-temperature complexes, with the reviewed Sander HBr
/// gas-uptake slice* — in which the first token is a FILE NAME that no
/// language translates and everything after it is English that every
/// language must. A German reader met the whole of it in English.
///
/// Two levels, and the nesting is what keeps the German honest: the
/// Sander clause is said ONCE, in one catalogue row, and wraps whatever
/// the base was. A flat row per dataset would have asked a translator for
/// the same clause three times and let the three drift.
///
/// `{file}` carries the file through both levels, which is how
/// [`Provenance::dataset_file`] gets the name back out of the sentence
/// without cutting the sentence up.
pub(super) fn dataset_phrase(db_tag: &str) -> Phrase {
    let base = match db_tag {
        "minteq.v4" => Slot::phrase(Phrase::new(
            "provenance.dataset.plus-lactate-and-reference-complexes",
            "{file} plus reviewed lactate and USBM IC 9429 reference-temperature complexes",
            vec![(
                Provenance::DATASET_FILE_SLOT.to_string(),
                Slot::text("minteq.v4.dat"),
            )],
        )),
        "wateq4f" => Slot::phrase(Phrase::new(
            "provenance.dataset.plus-reference-complexes",
            "{file} plus USBM IC 9429 reference-temperature complexes",
            vec![(
                Provenance::DATASET_FILE_SLOT.to_string(),
                Slot::text("wateq4f.dat"),
            )],
        )),
        // A dataset run exactly as vendored is a NAME and nothing else, so
        // it goes straight into the wrapper's slot as text.
        other => Slot::text(format!("{other}.dat")),
    };
    Phrase::new(
        "provenance.dataset.with-gas-uptake-slice",
        "{file}, with the reviewed Sander HBr gas-uptake slice",
        vec![(Provenance::DATASET_FILE_SLOT.to_string(), base)],
    )
}

/// The typed caveat for an activity-route pose above its row's validity
/// ceiling (see [`crate::activity_routes::ActivityRoute::max_ionic_strength`]).
pub(super) fn activity_route_ceiling_caveat(
    routing: Phrase,
    route: &crate::activity_routes::ActivityRoute,
    estimated: f64,
) -> Phrase {
    Phrase::new(
        "routing.activity-route-above-validity-ceiling",
        "{routing}. The estimated ionic strength (~{ionic_strength} mol/kgw, from the input totals) is above about {ceiling} mol/kgw, beyond which {dataset}'s activity model is an extrapolation rather than a validated prediction",
        vec![
            ("routing".to_string(), Slot::phrase(routing)),
            (
                "ionic_strength".to_string(),
                Slot::number(format!("{estimated:.1}")),
            ),
            (
                "ceiling".to_string(),
                Slot::number(format!("{:.1}", route.max_ionic_strength)),
            ),
            ("dataset".to_string(), Slot::text(format!("{}.dat", route.db))),
        ],
    )
}

/// Why the ion-interaction model answers a strong solution.
pub(super) fn concentrated_routing(
    problem: &Problem,
    potential_molality: f64,
    temperature_k: f64,
) -> Phrase {
    // A measured quantity, not a word: German writes
    // ~16,0 mol/kgw and the separator is the reader's.
    let molality = Slot::number(format!("{potential_molality:.1}"));
    if crate::activity_range::holds_an_unmeasured_trace(
        &activity_route_totals(problem, temperature_k),
        problem.kgw,
    ) {
        Phrase::new(
                    "routing.concentrated-with-unmeasured-trace",
                    "chosen because the solution is concentrated (~{molality} mol/kgw), where the ion-interaction model is the valid one; a small part of what is dissolved has no measured interaction coefficients, so its own acid strength is approximate here",
                    vec![("molality".to_string(), molality)],
                )
    } else {
        Phrase::new(
                    "routing.concentrated-ion-interaction",
                    "chosen because the solution is concentrated (~{molality} mol/kgw), where the ion-interaction model is the valid one",
                    vec![("molality".to_string(), molality)],
                )
    }
}

/// Whether a forced replay may land on `tag`: the three reviewed primary
/// routes (`wateq4f`, `minteq.v4`, `pitzer`), or a database selected by a
/// reviewed [`crate::activity_routes`] row — and in every case only when the
/// native fingerprint of its exact bytes is available, so a replay binds
/// the same database the original pose used. Unknown names stay refused.
pub(super) fn replay_route_reviewed(tag: &str) -> bool {
    (matches!(tag, "pitzer" | "wateq4f" | "minteq.v4")
        || crate::activity_routes::route_for_db(tag).is_some())
        && crate::native_namespace::fingerprint(tag).is_ok()
}

/// A replay transition between two different reviewed routes.
pub(super) fn replay_transition_reviewed(from: &str, to: &str) -> bool {
    from != to && replay_route_reviewed(from) && replay_route_reviewed(to)
}

/// Whether a forced replay's measured ionic strength is inside the routed
/// model's domain. wateq4f and minteq.v4: 0..=1 mol/kgw. Pitzer and the
/// activity-route databases: any finite non-negative value — above an
/// activity route's validity ceiling the pose is kept and carries the
/// `routing.activity-route-above-validity-ceiling` caveat instead.
pub(super) fn replay_answer_in_domain(tag: &str, measured: Option<f64>) -> bool {
    if !replay_route_reviewed(tag) {
        return false;
    }
    match tag {
        "wateq4f" | "minteq.v4" => {
            measured.is_some_and(|mu| mu.is_finite() && (0.0..=1.0).contains(&mu))
        }
        _ => measured.is_some_and(|mu| mu.is_finite() && mu >= 0.0),
    }
}

pub(super) fn dataset_sources(db_tag: &str) -> Vec<String> {
    let mut sources: Vec<_> = derived::index_for(db_tag)
        .citations
        .iter()
        .take(3)
        .cloned()
        .collect();
    if matches!(db_tag, "wateq4f" | "minteq.v4") {
        sources.push(crate::complexation::SOURCE_ID.into());
    }
    if db_tag == "minteq.v4" {
        sources.push(crate::aqueous_gases::sulfur_dioxide::SOURCE_ID.into());
    }
    sources.push(crate::aqueous_gases::SOURCE_ID.into());
    sources
}

pub(super) fn reference_complex_boundary(
    vessel: &Vessel,
    distribution: &[SpeciesDetail],
) -> Option<Event> {
    let thiocyanate = distribution
        .iter()
        .any(|s| s.molality > TRACE && (s.name.contains("Thiocyanate") || s.name.contains("SCN")));
    let complexes = distribution
        .iter()
        .any(|s| s.molality > TRACE && crate::complexation::uses_reference_complexes(&s.name));
    if !complexes && !thiocyanate {
        return None;
    }
    // Each caveat is a WHOLE sentence with its own key, and the space
    // between two of them is `look.sentence-join` rather than a
    // `push_str` — which is what the `.trim()` below used to be
    // apologising for. Three shapes fall out of two booleans, and a
    // language that joins sentences differently gets all three right from
    // one catalogue row.
    let temperature_note = if crate::complexation::temperature_covered(vessel.temperature.0) {
        Phrase::bare(
            "not-modeled.at-the-reference-temperature",
            "The solution is at the tabulated reference temperature.",
        )
    } else {
        Phrase::bare(
            "not-modeled.away-from-the-reference-temperature",
            "At this vessel temperature these are reference-temperature approximations, not validated temperature-dependent constants.",
        )
    };
    let complex_note = complexes.then(|| {
        Phrase::new(
            "not-modeled.usbm-reference-complexes",
            "Iron–thiocyanate speciation uses public-domain USBM IC 9429 constants and copper–ammonia speciation those of the NBS tables; both hold at 25 °C and zero ionic strength, with the selected database's activity corrections. {temperature} Rate laws and complex spectra are not supplied by this data slice, and the heat of forming these complexes is not charged; reaction heat and colour are incomplete where those contributions matter.",
            vec![("temperature".to_string(), Slot::phrase(temperature_note))],
        )
    });
    let thiocyanate_note = thiocyanate.then(|| {
        Phrase::bare(
            "not-modeled.thiocyanate-slice",
            "Thiocyanate is treated as a conserved SCN- ligand. HNCS protonation, ligand redox, and binding to metals other than Fe(III) are not covered by this slice; in particular it is not an exhaustive strong-acid thiocyanate model. KSCN is an aqueous analytical equivalent, not a solid dissolution model.",
        )
    });
    let reason = match (complex_note, thiocyanate_note) {
        (Some(complex), Some(scn)) => sentence_pair(complex, scn),
        (Some(only), None) | (None, Some(only)) => only,
        // Unreachable: the guard above returned on neither.
        (None, None) => return None,
    };
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        reason,
    ))
}

/// Native equilibrium includes bound ammonia, while the canonical NH3/NH4
/// portions still partition total reduced nitrogen using only free-ion weights.
///
/// Silver keeps its original key. Every other ammine complex the routed
/// databases define (enumerated in `ligand_routing`) carries the same
/// ledger limitation and receives the generic metal-ammine note.
pub(super) fn silver_ammine_inventory_boundary(
    vessel: &Vessel,
    distribution: &[SpeciesDetail],
) -> Vec<Event> {
    let mut events = Vec::new();
    let other_ammine = distribution.iter().any(|species| {
        species.molality > 0.0
            && !matches!(species.name.as_str(), "AgNH3+" | "Ag(NH3)2+")
            && crate::ligand_routing::is_ammine_complex(&species.name)
    });
    if other_ammine {
        events.push(Event::not_modeled(
            vessel.id,
            kerotakis_core::ops::NotModelledCause::ModelBoundary,
            Phrase::bare(
                "not-modeled.metal-ammine-ligand-inventory",
                "Metal-ammonia equilibrium complexes and free ligand are represented in the solution speciation. The canonical NH3/NH4 portions remain analytical total-nitrogen carriers, including complex-bound ammonia; they are not measured free NH3 amounts. Their use for downstream ammonia volatilisation or curated reaction availability is not yet reconciled with bound ligand. This limitation does not withdraw the reported equilibrium complex distribution",
            ),
        ));
    }
    if !distribution.iter().any(|species| {
        species.molality > 0.0 && matches!(species.name.as_str(), "AgNH3+" | "Ag(NH3)2+")
    }) {
        return events;
    }
    events.push(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::bare(
            "not-modeled.silver-ammine-ligand-inventory",
            "Silver-ammonia equilibrium complexes and free ligand are represented in the solution speciation. The canonical NH3/NH4 portions remain analytical total-nitrogen carriers, including complex-bound ammonia; they are not measured free NH3 amounts. Their use for downstream ammonia volatilisation or curated reaction availability is not yet reconciled with bound ligand. This limitation does not withdraw the reported equilibrium complex distribution",
        ),
    ));
    events
}

pub(super) fn reactive_gas_boundary(vessel: &Vessel, problem: &Problem) -> Option<Event> {
    if !problem.gases.iter().any(|(_, species, _)| species == "HBr")
        && !problem
            .external_gases
            .iter()
            .any(|gas| gas.species == "HBr")
    {
        return None;
    }
    let temperature = if crate::aqueous_gases::temperature_covered(vessel.temperature.0) {
        Phrase::bare(
            "not-modeled.hbr-at-the-reference-temperature",
            "This state is at the 25 °C reference temperature.",
        )
    } else {
        Phrase::bare(
            "not-modeled.hbr-away-from-the-reference-temperature",
            "Away from 25 °C this uses a local constant-enthalpy van't Hoff approximation, not a validated broad-temperature correlation.",
        )
    };
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::new(
            "not-modeled.hbr-gas-uptake",
            "HBr gas uptake uses the dissociative Henry constant from the CC-BY Sander compilation, converted from concentration to the dilute molal standard state. The reaction enthalpy is derived from its local temperature slope and solvent-density correction, not an independent calorimetric measurement. {temperature} Gas transfer is an equilibrium boundary, not a time-dependent absorption model.",
            vec![("temperature".to_string(), Slot::phrase(temperature))],
        ),
    ))
}

/// The typed learner note for the SO2(g) slice, the analogue of
/// [`reactive_gas_boundary`]'s HBr note: emitted whenever the native solve
/// coupled SO2(g) to a finite owned headspace (`derived::
/// FINITE_EQUILIBRIUM_GASES`; `aqueous_gases::sulfur_dioxide`). Only the
/// minteq.v4 route defines the phase, and an open vessel never poses it,
/// so `problem.gases` holding it is exactly the coupled case.
pub(super) fn sulfur_dioxide_headspace_boundary(
    vessel: &Vessel,
    problem: &Problem,
) -> Option<Event> {
    if !problem.gases.iter().any(|(phase, ..)| phase == "SO2(g)") {
        return None;
    }
    // Same constant-enthalpy van't Hoff convention as the HBr slice, so
    // the two temperature clauses are shared rather than re-worded.
    let temperature = if crate::aqueous_gases::temperature_covered(vessel.temperature.0) {
        Phrase::bare(
            "not-modeled.hbr-at-the-reference-temperature",
            "This state is at the 25 °C reference temperature.",
        )
    } else {
        Phrase::bare(
            "not-modeled.hbr-away-from-the-reference-temperature",
            "Away from 25 °C this uses a local constant-enthalpy van't Hoff approximation, not a validated broad-temperature correlation.",
        )
    };
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::new(
            "not-modeled.so2-finite-headspace",
            "Sulfur dioxide in this sealed headspace is equilibrated with the solution using the Goldberg and Parker (1985) NBS values for its solubility and first dissociation. The solve speciates dissolved sulfur(IV) without turning it into sulfate or sulfide; those redox reactions are handled separately. {temperature} Gas transfer is an equilibrium boundary, not a time-dependent absorption model, and an open vessel keeps its dissolved sulfur dioxide rather than losing it to the air.",
            vec![("temperature".to_string(), Slot::phrase(temperature))],
        ),
    ))
}

pub(super) fn redox_distribution(
    problem: &Problem,
    db_tag: &str,
    value: &dyn Fn(&str) -> Option<f64>,
) -> Vec<kerotakis_core::RedoxState> {
    // The redox split, read back from the per-valence totals asked for
    // in `build_input`. A state at zero is kept out: "0 mol of Mn(VII)"
    // is true and is not what anyone means by a distribution.
    let mut redox: Vec<kerotakis_core::RedoxState> = Vec::new();
    for column in valence_totals(problem, db_tag) {
        let Some(moles) = value(&column) else {
            continue;
        };
        // A state that would render as "0%" is noise, not a
        // distribution: reporting "100% Fe(II), 0% Fe(III)" tells the
        // reader less than "all iron as Fe(II)" does.
        if moles <= 1e-12 {
            continue;
        }
        let Some((element, rest)) = column.split_once('(') else {
            continue;
        };
        let Ok(oxidation) = rest.trim_end_matches(')').parse::<i32>() else {
            continue;
        };
        redox.push(kerotakis_core::RedoxState {
            element: element.to_string(),
            oxidation,
            molality: moles,
        });
    }
    pin_uncoupled_fast_redox(
        &problem.totals,
        redox_coupling(problem, db_tag).is_some(),
        &mut redox,
    );
    add_units_of_their_own(problem, value, &mut redox);
    redox.sort_by(|a, b| {
        a.element
            .cmp(&b.element)
            .then(b.molality.total_cmp(&a.molality))
    });
    redox
}

/// Some ions are units of their own to the database: thiosulfate is not
/// counted under sulfur, nor iodate under iodine. Beside another state of the
/// same element they belong in its split, or sulfate next to twenty times as
/// much thiosulfate reads "all sulfur as S(VI)".
pub(super) fn add_units_of_their_own(
    problem: &Problem,
    value: &dyn Fn(&str) -> Option<f64>,
    redox: &mut Vec<kerotakis_core::RedoxState>,
) {
    for (unit, moles) in &problem.totals {
        let Some((element, atoms, oxidation)) = oxyanion_unit(unit) else {
            continue;
        };
        if !redox.iter().any(|state| state.element == element) {
            continue;
        }
        let solvent_kg = value("mass_H2O").unwrap_or(problem.kgw);
        let molality = value(unit).unwrap_or(moles / solvent_kg) * atoms;
        if molality > 1e-12 {
            redox.push(kerotakis_core::RedoxState {
                element,
                oxidation,
                molality,
            });
        }
    }
}

/// The element of a unit made of one element and oxygen, its atoms per ion and
/// its (mean) oxidation state, from the ion's formula and charge.
pub(super) fn oxyanion_unit(unit: &str) -> Option<(String, f64, i32)> {
    let ion = derived::booking_ion(unit)?;
    let formula = kerotakis_core::stoich::parse_formula(species::lookup_key(ion)?.formula).ok()?;
    let oxygens = formula.counts.get("O").copied()?;
    let mut others = formula.counts.iter().filter(|(atom, _)| *atom != "O");
    let (element, atoms) = others.next()?;
    let base = unit.split('(').next().unwrap_or(unit);
    if others.next().is_some() || base == element {
        return None;
    }
    let oxidation = (formula.charge + 2.0 * oxygens) / atoms;
    (oxidation.fract() == 0.0).then(|| (element.clone(), *atoms, oxidation as i32))
}

/// The reported split must be the split the vessel is booked in. With no
/// redox partner, a `FAST_REDOX` element goes back to the inventory in the
/// oxidation states it was added in (see the readback), while PHREEQC still
/// redistributes it against pe. Reporting the solver's split there said
/// "all Cr as Cr(III)" over an inventory of 136 µmol hydrogen chromate
/// (C1 dichromate-and-peroxide, 2026-11-27): both cannot be true, and the
/// inventory is what the bench owns. So the element's dissolved molality is
/// kept and re-split in the posed proportions. A bare, untagged input
/// (no stated state) leaves the solver's split alone.
pub(super) fn pin_uncoupled_fast_redox(
    totals: &[(String, f64)],
    coupled: bool,
    redox: &mut Vec<kerotakis_core::RedoxState>,
) {
    if coupled {
        return;
    }
    for base in FAST_REDOX {
        let molality: f64 = redox
            .iter()
            .filter(|state| state.element == *base)
            .map(|state| state.molality)
            .sum();
        if molality <= 0.0 {
            continue;
        }
        let mut posed: Vec<(i32, f64)> = Vec::new();
        let mut untagged = false;
        for (key, moles) in totals {
            if *moles <= 0.0 {
                continue;
            }
            let Some((element, rest)) = key.split_once('(') else {
                if key == base {
                    untagged = true;
                }
                continue;
            };
            if element != *base {
                continue;
            }
            match rest.trim_end_matches(')').parse::<i32>() {
                Ok(oxidation) => match posed.iter_mut().find(|(o, _)| *o == oxidation) {
                    Some((_, n)) => *n += moles,
                    None => posed.push((oxidation, *moles)),
                },
                Err(_) => untagged = true,
            }
        }
        let posed_total: f64 = posed.iter().map(|(_, n)| n).sum();
        if untagged || posed_total <= 0.0 {
            continue;
        }
        redox.retain(|state| state.element != *base);
        for (oxidation, n) in posed {
            redox.push(kerotakis_core::RedoxState {
                element: base.to_string(),
                oxidation,
                molality: molality * n / posed_total,
            });
        }
    }
}
