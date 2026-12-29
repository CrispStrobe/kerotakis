//! Non-thermometer analytical instrument readouts (`Measure`) on [`Bench`].

use super::*;

pub(super) fn measure_other_instrument(
    vessel: &VesselId,
    v: &Vessel,
    instrument: &Instrument,
    events: &mut Vec<Event>,
) {
    match instrument {
        Instrument::Thermometer => unreachable!("Thermometer handled directly in bench.rs"),
        Instrument::Balance => events.push(Event::Measured {
            vessel: *vessel,
            instrument: *instrument,
            value: v.mass().0,
            unit: "g".to_string(),
            note: None,
            note_reason: None,
        }),
        Instrument::Eyes => events.push(Event::Observed {
            vessel: *vessel,
            appearance: crate::appearance::observe(v),
        }),
        Instrument::PhMeter => match &v.solution {
            Some(info) => events.push(Event::Measured {
                vessel: *vessel,
                instrument: *instrument,
                value: info.ph,
                unit: "pH".to_string(),
                note: None,
                note_reason: None,
            }),
            // The solution was withdrawn because the activity
            // model was outside its stated range: say which
            // range, not "no solution", and never a number.
            None if v.activity_range_refusal.is_some() => {
                events.push(Event::not_modeled(
                    *vessel,
                    crate::ops::NotModelledCause::ModelBoundary,
                    v.activity_range_refusal
                        .clone()
                        .expect("guard established a recorded refusal"),
                ))
            }
            None if matches!(
                crate::solve::solvent_state(v),
                crate::solve::SolventState::Boiling
            ) && v.last_settled_ph.is_some() =>
            {
                let value = v.last_settled_ph.expect("guard established a settled pH");
                let reason = Phrase::bare(
                    "measured.boiling-last-settled-ph",
                    "the last settled pH just before the open boil; the boiling mixture itself is still a changing composition, so this is a bounded pre-boil reading rather than a settled boiling pH",
                );
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value,
                    unit: "pH".to_string(),
                    note: Some(reason.render(crate::Locale::EN)),
                    note_reason: Some(reason),
                })
            }
            None if crate::conductivity::neutral_aqueous_ph(v).is_some() => {
                let reason = Phrase::bare(
                    "measured.neutral-water-baseline",
                    "ideal 25 °C water-autoprotolysis baseline; listed neutral unspeciated solutes are assumed to add no acidity or basicity. Dissolved CO₂, activity effects, temperature dependence and trace contamination are outside this blank",
                );
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value: crate::conductivity::neutral_aqueous_ph(v)
                        .expect("guard established a neutral aqueous blank"),
                    unit: "pH".to_string(),
                    note: Some(reason.render(crate::Locale::EN)),
                    note_reason: Some(reason),
                })
            }
            None => events.push(Event::not_modeled(
                                    *vessel,
                                    crate::ops::NotModelledCause::NoSolution,
                                    Phrase::bare(
                                        "not-modeled.ph-meter-has-no-solution",
                                        "the pH meter reads nothing — no aqueous solution has been characterised in this vessel",
                                    ),
                                )),
        },
        Instrument::PressureGauge => events.push(Event::Measured {
            vessel: *vessel,
            instrument: *instrument,
            value: v.pressure.0 / 1000.0,
            unit: "kPa".to_string(),
            note: None,
            note_reason: None,
        }),
        // This meter reads the SEALED HEADSPACE, not the liquid.
        // On an open vessel it used to report `0.00 mL`, which is
        // a confident wrong number: a beaker holding 500 mL of
        // water measured 0.00 mL while `inspect` on the same
        // vessel printed "500.0 mL liquid". Nothing about that
        // reads as a gap — it reads as an answer.
        //
        // The conductivity meter immediately below is the pattern:
        // when it has nothing it can report, it says so. An
        // instrument that cannot make its measurement must refuse,
        // not return a zero that a learner will read as a volume.
        Instrument::VolumeMeter => match v.headspace {
            crate::vessel::Headspace::Sealed { volume }
            | crate::vessel::Headspace::PressureControlled { volume, .. } => {
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value: volume.0 * 1000.0,
                    unit: "mL".to_string(),
                    note: None,
                    note_reason: None,
                })
            }
            _ => events.push(Event::not_modeled(
                                 *vessel,
                                 crate::ops::NotModelledCause::BoundaryMismatch,
                                 Phrase::bare(
                                     "not-modeled.volume-meter-on-an-open-vessel",
                                     "the volume meter reads a sealed vessel's headspace, and \
                       this one is open — seal it to give the gas a measured \
                       volume. The liquid's own volume is on the vessel line.",
                                 ),
                             )),
        },
        Instrument::ConductivityMeter => match &v.solution {
            Some(info) => {
                let est = crate::conductivity::specific_conductance(info);
                // The number carries a model with a range, and
                // the range is the part a reader cannot see. A
                // Kohlrausch sum is the infinite-dilution limit;
                // above it the reading only means anything
                // because of a fitted attenuation, and where
                // that fit is doing the work it has to say so.
                //
                // On the reading, not beside it. A boundary
                // filed as a `NotYetModeled` would make the
                // coverage census read a beaker the meter
                // answered as one it could not, which is the
                // opposite of what saying it is for.
                let note_reason = (!est.within_dilute_limit).then(|| {
                    let where_it_stands = if est.within_fitted_range {
                        crate::phrase::Phrase::new(
                            "measured.conductivity-fitted-correction",
                            "the ion–ion drag is corrected by an empirical factor ({factor}× the infinite-dilution sum here), fitted to sodium and potassium chloride between 0.01 and {limit} mol/kgw",
                            vec![
                                ("factor".to_string(), crate::phrase::Slot::number(format!("{:.2}", est.concentration_factor))),
                                ("limit".to_string(), crate::phrase::Slot::number(format!("{:.0}", crate::conductivity::FITTED_LIMIT_MOLAL))),
                            ],
                        )
                    } else {
                        crate::phrase::Phrase::new(
                            "measured.conductivity-extrapolated",
                            "this solution is at I = {ionic_strength} mol/kgw, ABOVE the {limit} mol/kgw the correction was fitted to, so the factor applied ({factor}×) is an extrapolation",
                            vec![
                                ("ionic_strength".to_string(), crate::phrase::Slot::number(format!("{:.1}", info.ionic_strength))),
                                ("limit".to_string(), crate::phrase::Slot::number(format!("{:.0}", crate::conductivity::FITTED_LIMIT_MOLAL))),
                                ("factor".to_string(), crate::phrase::Slot::number(format!("{:.2}", est.concentration_factor))),
                            ],
                        )
                    };
                    crate::phrase::Phrase::new(
                        "measured.conductivity-past-the-dilute-limit",
                        "past I = {limit} mol/kgw a sum of limiting molar conductivities is no longer a calibrated reading: {where_it_stands}. Charge type and ion size are not in the correction, so a 2:2 salt is a weaker claim than a 1:1 one",
                        vec![
                            ("limit".to_string(), crate::phrase::Slot::number(format!("{:.2}", crate::conductivity::DILUTE_LIMIT_MOLAL))),
                            ("where_it_stands".to_string(), crate::phrase::Slot::phrase(where_it_stands)),
                        ],
                    )
                });
                let note = note_reason
                    .as_ref()
                    .map(|reason| reason.render(crate::i18n::Locale::EN));
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value: est.microsiemens_per_cm,
                    unit: "µS/cm".to_string(),
                    note,
                    note_reason,
                });
            }
            // The dry-solid path: one isolated solid with a
            // curated resistivity reads as a material property
            // in S/m (copper wire against iron wire). A dry
            // solid the registry has no resistivity for is a
            // missing datum, which is a different refusal from
            // "no solution here" and is named as one.
            None => if let Some(value) =
                crate::conductivity::nonionic_aqueous_conductance(v)
            {
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value,
                    unit: "µS/cm".to_string(),
                    note: Some(
                        "25 °C limiting-law water baseline from H⁺/OH⁻ autoprotolysis; explicitly nonionic solutes add no charge carriers. Temperature dependence, dissolved CO₂ and trace contamination are outside this ideal blank"
                            .to_string(),
                    ),
                    note_reason: None,
                });
            } else {
                match crate::conductivity::dry_solid_conductance(v) {
                Some(solid) => events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value: solid.conductivity_s_per_m,
                    unit: "S/m".to_string(),
                    note: None,
                    note_reason: None,
                }),
                None => {
                    let lone_dry_solid = v.liquid_volume().0 <= 0.0
                        && v.unresolved_materials.is_empty()
                        && v
                            .contents
                            .iter()
                            .filter(|p| p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES)
                            .count()
                            == 1;
                    if lone_dry_solid {
                        events.push(Event::not_modeled(
                                        *vessel,
                                        crate::ops::NotModelledCause::NoReviewedDatum,
                                        Phrase::bare(
                                            "not-modeled.conductivity-on-a-dry-solid",
                                            "the conductivity meter is on a dry solid the registry carries no electrical resistivity for — the reading needs a reviewed value, not a guess",
                                        ),
                                    ));
                    } else {
                        events.push(Event::not_modeled(
                                        *vessel,
                                        crate::ops::NotModelledCause::NoSolution,
                                        Phrase::bare(
                                            "not-modeled.conductivity-has-no-solution",
                                            "the conductivity meter reads nothing — no aqueous solution has been characterised",
                                        ),
                                    ));
                    }
                }
                }
            },
        },
        // KID-19a: density is a measurement, and it is the one
        // that answers a question a balance cannot. Five grams
        // of copper, five grams of zinc and five grams of
        // aluminium all weigh five grams; what tells them apart
        // is that the aluminium is a much bigger piece.
        Instrument::Densitometer => {
            // A hydrometer floats in the liquid, so a liquid
            // answers even when solids are sitting in it.
            if let Some(density) = crate::buoyancy::liquid_density_g_per_ml(v) {
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value: density,
                    unit: "g/mL".to_string(),
                    note: None,
                    note_reason: None,
                });
                // KID-19b: and say what the number leaves out.
                if crate::buoyancy::ionic_volume_unaccounted(v) {
                    events.push(Event::not_modeled(
                                    *vessel,
                                    crate::ops::NotModelledCause::NoReviewedDatum,
                                    Phrase::bare(
                                        "not-modeled.density-of-the-dissolved-ions",
                                        "the dissolved ions' share of this density: every ion in the registry carries water's density as a structural default rather than a measured one, so a salt solution reads as the water it was made from. The solvent's figure is right and the solutes' is missing",
                                    ),
                                ));
                }
            } else {
                // Dry: then the instrument is a balance and a
                // measuring cylinder, and the reading is the
                // substance's own density. That is a property
                // of ONE substance — a heap of two powders has
                // a mass and a volume but no density anyone
                // should be told — so more than one refuses,
                // and says which ones it found.
                let solids: Vec<&crate::vessel::Portion> = v
                    .contents
                    .iter()
                    .filter(|portion| {
                        portion.phase == Phase::Solid
                            && portion.moles.0 > crate::OBSERVABLE_MOLES
                    })
                    .collect();
                let objects: Vec<&crate::vessel::UnresolvedMaterialPortion> =
                    v.unresolved_materials.iter().collect();
                match (solids.as_slice(), objects.as_slice()) {
                    ([portion], []) => {
                        match species::lookup(&portion.species)
                            .map(|data| data.density)
                            .filter(|density| *density > 0.0)
                        {
                            Some(density) => events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: density,
                                unit: "g/mL".to_string(),
                                note: None,
                                note_reason: None,
                            }),
                            None => events.push(Event::not_modeled(
                                                    *vessel,
                                                    crate::ops::NotModelledCause::NoReviewedDatum,
                                                    Phrase::new(
                                                        "not-modeled.no-reviewed-density",
                                                        "the density of {species} — the registry carries no reviewed density for it, so the piece has a mass here and no size",
                                                        vec![("species".to_string(), Slot::text(portion.species.0.clone()))],
                                                    ),
                                                )),
                        }
                    }
                    ([], [portion]) => {
                        match crate::material::lookup(&portion.material, None)
                            .and_then(|recipe| {
                                recipe.bulk_density.map(|density| density.value)
                            }) {
                            Some(density) => events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: density,
                                unit: "g/mL".to_string(),
                                note: None,
                                note_reason: None,
                            }),
                            None => events.push(Event::not_modeled(
                                                    *vessel,
                                                    crate::ops::NotModelledCause::NoReviewedDatum,
                                                    Phrase::new(
                                                        "not-modeled.no-reviewed-bulk-density",
                                                        "the density of {material} — the recipe carries no reviewed bulk density",
                                                        vec![("material".to_string(), Slot::term("material", portion.material.clone()))],
                                                    ),
                                                )),
                        }
                    }
                    ([], []) => events.push(Event::not_modeled(
                                                *vessel,
                                                crate::ops::NotModelledCause::NothingToActOn,
                                                Phrase::bare(
                                                    "not-modeled.density-of-an-empty-vessel",
                                                    "a density — the vessel is empty, and there is nothing to float the hydrometer in and nothing to weigh",
                                                ),
                                            )),
                    _ => {
                        // A species and a material are looked up
                        // in different tables, and the merged
                        // `Vec<String>` this used to build threw
                        // that away before anything could ask.
                        let mut named: Vec<Slot> = solids
                            .iter()
                            .map(|portion| {
                                Slot::term(
                                    "species",
                                    species::lookup(&portion.species)
                                        .map(|data| data.name.to_string())
                                        .unwrap_or_else(|| portion.species.0.clone()),
                                )
                            })
                            .collect();
                        named.extend(
                            objects
                                .iter()
                                .map(|portion| {
                                    Slot::term("material", portion.material.clone())
                                }),
                        );
                        events.push(Event::not_modeled(
                                        *vessel,
                                        crate::ops::NotModelledCause::NoSolver,
                                        Phrase::new(
                                            "not-modeled.density-of-a-mixture",
                                            "a single density for this vessel: it holds {contents}, and a density belongs to one substance rather than to a mixture of them. Weigh them separately",
                                            vec![("contents".to_string(), Slot::List { items: named })],
                                        ),
                                    ));
                    }
                }
            }
        }
        Instrument::Spectrophotometer => {
            let spec = crate::instrument::Spectrophotometer::default();
            let coverage = crate::solution_optics::coverage(v);
            let gaps = coverage.missing_spectra;
            if let Some(reading) = spec.measure(v) {
                // Iodine absorbance is integrated over the
                // triiodide split; the reading names that split
                // (one function feeds both), so I3⁻ is reported
                // wherever it is coloured.
                let iodine = crate::iodine_chemistry::optical_split(v).map(|s| {
                    Phrase::new(
                        "measured.iodine-triiodide-split",
                        "iodine read as {iodine} mol free I₂, {triiodide} mol I₃⁻ and {iodide} mol free I⁻ (I₂ + I⁻ ⇌ I₃⁻, K = {k} L/mol at this temperature, ideal activities); oxidised iodine I₂ + I₃⁻ = {oxidised} mol",
                        vec![
                            ("iodine".to_string(), Slot::number(format!("{:.4e}", s.iodine))),
                            ("triiodide".to_string(), Slot::number(format!("{:.4e}", s.triiodide))),
                            ("iodide".to_string(), Slot::number(format!("{:.4e}", s.iodide))),
                            ("k".to_string(), Slot::number(format!("{:.0}", crate::iodine_chemistry::triiodide_k(v.temperature.0)))),
                            ("oxidised".to_string(), Slot::number(format!("{:.4e}", s.iodine + s.triiodide))),
                        ],
                    )
                });
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value: reading.value,
                    unit: reading.observable,
                    note: iodine.as_ref().map(|r| r.render(crate::Locale::EN)),
                    note_reason: iodine,
                });
            } else if !coverage.missing_ph.is_empty() {
                events.push(Event::not_modeled(
                    *vessel,
                    crate::ops::NotModelledCause::NoSolution,
                    Phrase::new(
                        "not-modeled.indicator-optics-missing-ph",
                        "complete absorbance is unavailable: a finite aqueous pH is required for {species}",
                        vec![("species".to_string(), Slot::terms("species", coverage.missing_ph))],
                    ),
                ));
                if !gaps.is_empty() {
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::ModelBoundary,
                        Phrase::new(
                            "not-modeled.incomplete-absorbance",
                            "complete absorbance is unavailable: no absorption spectrum for {species}",
                            vec![("species".to_string(), Slot::terms("species", gaps))],
                        ),
                    ));
                }
            } else if gaps.is_empty() && !coverage.missing_absorptivity.is_empty() {
                // Coloured inventory with no reviewed molar
                // absorptivity (iodine): a zero would claim the
                // sample is transparent, so refuse instead.
                events.push(Event::not_modeled(
                    *vessel,
                    crate::ops::NotModelledCause::ModelBoundary,
                    Phrase::new(
                        "not-modeled.unreviewed-molar-absorptivity",
                        "absorbance is unavailable: {species} absorbs visible light and has no reviewed molar absorptivity",
                        vec![("species".to_string(), Slot::terms("species", coverage.missing_absorptivity))],
                    ),
                ));
            } else if gaps.is_empty() && coverage.starch_iodine_complex {
                // The starch–iodine complex is coloured for the
                // eye from an editorial band; with no reviewed
                // molar absorptivity it has no instrument number.
                events.push(Event::not_modeled(
                    *vessel,
                    crate::ops::NotModelledCause::NoReviewedDatum,
                    Phrase::bare(
                        "not-modeled.starch-iodine-absorptivity",
                        "absorbance is unavailable: the starch–iodine complex absorbs visible light, but no reviewed molar absorptivity exists for it, so its blue-black colour is described and not measured",
                    ),
                ));
            } else if gaps.is_empty() {
                // Written out rather than folded into one push with
                // two conditionals: `every_fixed_gap_reason_has_german`
                // only sees a reason whose literal follows `what:`
                // directly, and this one has a German row to keep.
                events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::NoSolution,
                                Phrase::bare(
                                    "not-modeled.spectrophotometer-has-no-solution",
                                    "no aqueous solution for spectrophotometer",
                                ),
                            ));
            } else {
                events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::ModelBoundary,
                                Phrase::new(
                                    "not-modeled.incomplete-absorbance",
                                    "complete absorbance is unavailable: no absorption spectrum for {species}",
                                    // The same list `appearance.rs` renders for the same
                                    // gap, and rendered the same way: a term per
                                    // species, joined by the reader's list grammar.
                                    // Two sites saying one thing differently is how
                                    // one product starts reading like two.
                                    vec![("species".to_string(), Slot::terms("species", gaps))],
                                ),
                            ));
            }
            // Cited single-wavelength readings (lane F,
            // 2026-11-11): one per analytical wavelength of a
            // present species with a cited ε, Beer–Lambert
            // summed over every cited species there; refused
            // with a typed reason when anything present could
            // absorb at that wavelength without a cited ε.
            if spec.applies(v) {
                for cited in crate::uvvis_absorptivity::readings(v, spec.path_cm) {
                    let nm = format!("{:.0}", cited.nm);
                    if cited.blocked.is_empty() {
                        let terms: Vec<String> = cited
                            .contributions
                            .iter()
                            .map(|(s, e, c)| format!("{s} (ε {e:.1} L/mol/cm, {c:.4e} mol/L)"))
                            .collect();
                        let note = Phrase::new(
                            "measured.cited-absorptivity",
                            "Beer–Lambert sum at {wavelength} nm through {path} cm over {contributions}, each with a cited molar absorptivity",
                            vec![
                                ("wavelength".to_string(), Slot::number(nm.clone())),
                                ("path".to_string(), Slot::number(format!("{}", spec.path_cm))),
                                ("contributions".to_string(), Slot::texts(terms)),
                            ],
                        );
                        events.push(Event::Measured {
                            vessel: *vessel,
                            instrument: *instrument,
                            value: cited.absorbance,
                            unit: format!("absorbance at {nm} nm (cited molar absorptivity)"),
                            note: Some(note.render(crate::Locale::EN)),
                            note_reason: Some(note),
                        });
                    } else {
                        events.push(Event::not_modeled(
                            *vessel,
                            crate::ops::NotModelledCause::NoReviewedDatum,
                            Phrase::new(
                                "not-modeled.uvvis-absorptivity-no-data",
                                "absorbance at {wavelength} nm is unavailable: no cited molar absorptivity at this wavelength and condition for {species}",
                                vec![
                                    ("wavelength".to_string(), Slot::number(nm)),
                                    ("species".to_string(), Slot::texts(cited.blocked)),
                                ],
                            ),
                        ));
                    }
                }
            }
        }
        Instrument::Calorimeter => {
            let cal = crate::instrument::Calorimeter;
            if let Some(reading) = cal.measure(v) {
                events.push(Event::Measured {
                    vessel: *vessel,
                    instrument: *instrument,
                    value: reading.value,
                    unit: reading.unit,
                    note: None,
                    note_reason: None,
                });
            }
        }
        // EXP-33: not a scalar `Measured`, because the useful
        // answer is often a refusal with a reason, and because
        // a curated constant travels with its citation.
        Instrument::MeltingPointApparatus => {
            events.push(Event::TransitionPointRead {
                vessel: *vessel,
                reading: crate::instrument::read_transition(
                    v,
                    crate::instrument::TransitionRead::Melting,
                ),
            });
        }
        Instrument::BoilingPointApparatus => {
            events.push(Event::TransitionPointRead {
                vessel: *vessel,
                reading: crate::instrument::read_transition(
                    v,
                    crate::instrument::TransitionRead::Boiling,
                ),
            });
        }
        Instrument::GeigerCounter => {
            events.push(Event::Measured {
                vessel: *vessel,
                instrument: *instrument,
                value: crate::nuclide::total_activity_bq(&v.nuclides),
                unit: "Bq".to_string(),
                note: None,
                note_reason: None,
            });
        }
        Instrument::Chromatograph => {
            // The mobile phase is water: the sample is whatever
            // sits dissolved in it. K per solute is the same
            // γ∞(water)/γ∞(alkane) ratio the separating funnel
            // partitions on, so column and funnel cannot
            // disagree about hydrophobicity. Nothing is
            // consumed: an analytical injection is an aliquot
            // too small for the ledger to see.
            let water = SpeciesId::new("water");
            let mobile_moles: f64 = v
                .contents
                .iter()
                .filter(|p| p.species == water && p.phase == Phase::Liquid)
                .map(|p| p.moles.0)
                .sum();
            if mobile_moles <= 0.0 {
                events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::NoSolution,
                                Phrase::bare(
                                    "not-modeled.chromatography-needs-an-aqueous-sample",
                                    "chromatography needs an aqueous sample — \
                           the column's mobile phase is water",
                                ),
                            ));
            } else {
                let column =
                    crate::instrument::ChromatographyColumn::school();
                let plate = crate::instrument::PaperPlate::school();
                let t_k = v.temperature.0;
                let paper_vessel = crate::paper::is_paper(v);
                let mobile_phase = if paper_vessel {
                    crate::paper::mobile_phase(v)
                } else {
                    crate::instrument::MobilePhase::Water
                };
                let permanent_marker = paper_vessel
                    && crate::material::vessel_has_permanent_marker(v);
                let mut injectable: std::collections::BTreeMap<
                    SpeciesId,
                    (f64, f64),
                > = std::collections::BTreeMap::new();
                let mut outside: std::collections::BTreeSet<SpeciesId> =
                    std::collections::BTreeSet::new();
                // Kept apart from `outside`, because "this method
                // cannot separate ions" and "this model has no groups
                // for that dye" are different sentences and only one
                // of them is a result.
                let mut unparameterised: std::collections::BTreeSet<SpeciesId> =
                    std::collections::BTreeSet::new();
                let mut refused = std::collections::BTreeMap::<SpeciesId, kerotakis_thermo::unifac::UnifacError>::new();
                for p in v.contents.iter() {
                    let dissolved = p.phase == Phase::Aqueous
                        || (p.phase == Phase::Liquid && p.species != water);
                    if !dissolved || p.moles.0 <= 0.0 {
                        continue;
                    }
                    // Analytical acid/base basis coordinates and
                    // dissolved gas carriers (CO2(aq) and similar)
                    // are background/mobile-phase bookkeeping, not
                    // sample analytes: a dye spot on damp
                    // carbonate-bearing paper must not be reported
                    // as an unparameterised chromatographic peak.
                    let key = p.species.0.as_str();
                    if species::is_acid_base_basis(key) {
                        continue;
                    }
                    if let Some(gas) = key.strip_suffix("(aq)") {
                        if species::lookup(&SpeciesId::new(gas))
                            .is_some_and(|data| data.standard_phase == Phase::Gas)
                        {
                            continue;
                        }
                    }
                    // On a paper strip the carrier solvents are
                    // the mobile phase, not injected analytes:
                    // water and ethanol move the dyes rather
                    // than appearing as sample peaks.
                    if paper_vessel
                        && matches!(
                            p.species.0.as_str(),
                            "water" | "H2O" | "ethanol" | "methanol"
                        )
                    {
                        continue;
                    }
                    // KID-9: a group decomposition where one is
                    // honest, a reviewed coefficient where it
                    // would not be. A food dye is a large
                    // glycoside; splitting it into UNIFAC groups
                    // would be a fiction dressed as a
                    // calculation, and leaving it out meant the
                    // ink experiment every child does had
                    // nothing to separate.
                    let coefficient = if paper_vessel
                        && crate::instrument::curated_partition_k(&p.species.0)
                            .is_some()
                    {
                        if permanent_marker && mobile_phase.is_water() {
                            // Resin-bound permanent-marker dyes are
                            // held at the origin in water alone.
                            Ok(Some(1e-4))
                        } else {
                            Ok(mobile_phase
                                .curated_partition_k(&p.species.0)
                                .map(|(k, _)| k))
                        }
                    } else {
                        column_partition_k(&p.species, t_k)
                    };
                    if let Ok(Some(k)) = coefficient {
                        injectable.entry(p.species.clone()).or_insert((0.0, k)).0 += p.moles.0;
                    } else if let Err(error) = coefficient {
                        refused.insert(p.species.clone(), error);
                    } else if is_ionic(&p.species) {
                        // Genuinely outside the METHOD: a partition
                        // column separates by how a neutral solute
                        // divides between two phases, and an ion does
                        // not do that — it wants ion exchange, which
                        // this column is not.
                        outside.insert(p.species.clone());
                    } else {
                        // Outside this MODEL, not outside the method:
                        // a neutral solute with no curated UNIFAC
                        // decomposition is one the column would
                        // separate on a real bench. Saying "not
                        // separated" would be a confident negative
                        // about a gap — the two food dyes in bio-104
                        // are the case, and paper chromatography
                        // separating them is the classic demonstration.
                        unparameterised.insert(p.species.clone());
                    }
                }
                if !refused.is_empty() {
                    let names = refused.keys().map(|id| species::lookup(id).map(|entry| entry.name.to_string()).unwrap_or_else(|| id.0.clone()));
                    let reasons = refused.iter().map(|(id, error)| Slot::phrase(Phrase::new(
                        "partition.species-refusal",
                        "{species}: {why}",
                        vec![("species".into(), Slot::term("species", species::lookup(id).map(|entry| entry.name).unwrap_or(id.0.as_str()))), ("why".into(), Slot::phrase(partition_input_refusal(*error)))],
                    ))).collect();
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::ModelBoundary,
                        Phrase::new(
                            "not-modeled.column-partition-refused",
                            "the column cannot calculate a finite partition coefficient for {species} at {temperature} K: {why}; the sample is retained and no peak is predicted for these species",
                            vec![("species".into(), Slot::terms("species", names)), ("temperature".into(), Slot::number(format!("{t_k:.2}"))), ("why".into(), Slot::list(reasons))],
                        ),
                    ));
                }
                if !unparameterised.is_empty() {
                    // A solute this model cannot decompose is a GAP,
                    // and must stay one. The column would separate it
                    // on a real bench; reporting "not separated" would
                    // dress a missing parameter set as a result.
                    let names: Vec<&str> = unparameterised
                        .iter()
                        .map(|s| s.0.as_str())
                        .collect();
                    events.push(Event::not_modeled(
                                    *vessel,
                                    crate::ops::NotModelledCause::NotParameterised,
                                    Phrase::new(
                                        "not-modeled.no-group-decomposition",
                                        "the column has no curated group decomposition for \
 {species} — a real column would separate these, so this \
 is a gap in the model rather than a result",
                                        vec![("species".to_string(), Slot::texts(names))],
                                    ),
                                ));
                }
                if injectable.is_empty()
                    && outside.is_empty()
                    && unparameterised.is_empty()
                    && refused.is_empty()
                {
                    // Nothing dissolved at all: there is no sample,
                    // which is a different thing from a sample the
                    // method cannot see.
                    events.push(Event::not_modeled(
                                    *vessel,
                                    crate::ops::NotModelledCause::NothingToActOn,
                                    Phrase::bare(
                                        "not-modeled.chromatography-needs-a-solute",
                                        "chromatography needs something dissolved to \
                               inject — this vessel holds only its mobile \
                               phase",
                                    ),
                                ));
                } else if injectable.is_empty() && !outside.is_empty() {
                    // A sample the method cannot see is an ANSWER, not a
                    // gap, and the answer was already computed: `outside`
                    // holds exactly the species this column cannot
                    // separate. It used to be discarded and replaced with
                    // "the column's method is silent", which reports the
                    // engine's silence rather than the column's result —
                    // and the question a learner asked ("will dissolved
                    // salt appear in this neutral-solute method?") has a
                    // real answer: no, and here is what passed through
                    // unseparated.
                    //
                    // An empty chromatogram is a chromatogram. The run
                    // happened, the detector saw nothing, and naming what
                    // went past it is the whole of the method's scope.
                    events.push(Event::Chromatographed {
                        vessel: *vessel,
                        plates: column.plates,
                        void_time_s: column.void_time_s,
                        peaks: Vec::new(),
                        outside_method: outside.into_iter().collect(),
                    });
                } else if !injectable.is_empty() {
                    let mut peaks: Vec<ElutedPeak> = injectable
                        .into_iter()
                        .map(|(species, (moles, k))| {
                            let tr = column.retention_time(k);
                            ElutedPeak {
                                species,
                                retention_time_s: tr,
                                width_s: column.peak_width(tr),
                                relative_area: moles,
                                partition_k: k,
                                rf: plate.rf(k),
                            }
                        })
                        .collect();
                    peaks.sort_by(|a, b| {
                        a.retention_time_s.total_cmp(&b.retention_time_s)
                    });
                    let largest = peaks
                        .iter()
                        .map(|p| p.relative_area)
                        .fold(0.0_f64, f64::max);
                    for p in &mut peaks {
                        p.relative_area /= largest;
                    }
                    events.push(Event::Chromatographed {
                        vessel: *vessel,
                        plates: column.plates,
                        void_time_s: column.void_time_s,
                        peaks,
                        outside_method: outside.into_iter().collect(),
                    });
                }
            }
        }
    }
}
