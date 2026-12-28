use super::*;

/// Colder than this no heat drives water out of a crystal: dry air takes it.
const CRUMBLES_BELOW_K: f64 = 323.15;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::SolutionCharacterized {
            vessel,
            ph,
            ionic_strength,
        } => match register.level() {
            1 => {
                if *ph < 6.0 {
                    locale.fill(
                        "event.solution-characterized.lv1-liquid-acid",
                        "The liquid in {vessel} is an acid.",
                        &[("vessel", &vessel.to_string())],
                    )
                } else if *ph > 8.0 {
                    locale.fill(
                        "event.solution-characterized.lv1-liquid-base-opposite",
                        "The liquid in {vessel} is a base (the opposite of an acid).",
                        &[("vessel", &vessel.to_string())],
                    )
                } else {
                    locale.fill(
                        "event.solution-characterized.lv1-liquid-neutral-like",
                        "The liquid in {vessel} is neutral — like pure water.",
                        &[("vessel", &vessel.to_string())],
                    )
                }
            }
            2 => locale.fill(
                "event.solution-characterized.lv2",
                "{vessel}: pH {ph}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("ph", &locale.number(format!("{ph:.2}"))),
                ],
            ),
            _ => locale.fill(
                "event.solution-characterized.lv1-mol-kgw",
                "{vessel}: pH {ph} · I = {ionic_strength} mol/kgw",
                &[
                    ("vessel", &vessel.to_string()),
                    ("ph", &locale.number(format!("{ph:.3}"))),
                    (
                        "ionic_strength",
                        &locale.number(format!("{ionic_strength:.4}")),
                    ),
                ],
            ),
        },
        // Where this beaker's numbers come from, said at the moment it
        // becomes true and not again while it holds.
        //
        // The routing sentence is the engine's own recipe and is rendered
        // HERE, in the reader's language, exactly as the combustion
        // event's is — `routing_in(locale)` rather than the `routing`
        // field, which keeps its English for the audit script and the
        // three tests that read it. lv1 gets the dataset's name and
        // nothing else: which file answered is the one fact a learner can
        // act on, and the reason it answered is a paragraph. lv2 and lv3
        // get the reason, because that is where a reader asks for it.
        Event::SolutionRouted { vessel, provenance } => match register.level() {
            // LV1 names the FILE and not the whole `dataset` field. That
            // field is a name with an English sentence welded on — *plus
            // USBM IC 9429 reference-temperature complexes, with the
            // reviewed Sander HBr gas-uptake slice* — and a German lv1
            // line is the one place that clause would be actively wrong.
            // It is also the half that CHANGES: two announcements that
            // differed only in the prose would read as the same sentence
            // twice. See `Provenance::dataset_file`.
            1 => locale.fill(
                "event.solution-routed.lv1",
                "The chemistry in {vessel} is being worked out from {dataset}.",
                &[
                    ("vessel", &vessel.to_string()),
                    ("dataset", provenance.dataset_file()),
                ],
            ),
            2 => locale.fill(
                "event.solution-routed.lv2",
                "{vessel}: answered by {dataset} — {routing}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("dataset", &provenance.dataset_in(locale)),
                    ("routing", &provenance.routing_in(locale)),
                ],
            ),
            _ => locale.fill(
                "event.solution-routed.lv3",
                "{vessel}: routing → {engine} · {dataset} · {model} — {routing}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("engine", &provenance.engine),
                    ("dataset", &provenance.dataset_in(locale)),
                    ("model", &provenance.model_in(locale)),
                    ("routing", &provenance.routing_in(locale)),
                ],
            ),
        },
        // I18N-7: the summary is recomposed here rather than read off the
        // event. `Appearance.words` is the ENGLISH source text — every
        // existing consumer still gets it — and `say` rebuilds the same
        // sentence from the clause list in the reader's language. Doing it
        // at render time is what keeps the bench monolingual: it reports
        // what it saw, and only this layer knows who is reading.
        Event::Observed { vessel, appearance } => match register.level() {
            1 => locale.fill(
                "event.observed.lv1",
                "You look closely at {vessel}. {appearance}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("appearance", &appearance.say(locale)),
                ],
            ),
            // lv1 and lv3 have had a key since there was a catalogue;
            // lv2 never did, and lv2 is the DEFAULT register — so the one
            // observation line most readers ever see was the one line
            // that could not be translated. French puts a space before a
            // colon, and this printed `v1:` directly under a `v1 :` that
            // came from the row below it.
            2 => locale.fill(
                "event.observed.lv2",
                "{vessel}: {appearance}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("appearance", &appearance.say(locale)),
                ],
            ),
            _ => {
                let colour = appearance
                    .liquid
                    .map(|c| format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b))
                    .unwrap_or_else(|| "—".to_string());
                locale.fill(
                    "event.observed.lv3",
                    "{vessel}: {appearance} (liquid {colour}, turbidity {turbidity})",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("appearance", &appearance.say(locale)),
                        ("colour", &colour),
                        (
                            "turbidity",
                            &locale.number(format!("{:.2}", appearance.cloudiness)),
                        ),
                    ],
                )
            }
        },
        // EXP-33. The refusals are the lesson, so they get the same care as
        // the number: a mixture is told what is in the way, and a sample
        // that decomposes is told that it decomposes.
        Event::TransitionPointRead { vessel, reading } => {
            use crate::instrument::PurityVerdict as V;
            let what = locale
                .lookup(&format!("transition.{}", reading.kind.as_str()))
                .unwrap_or(reading.kind.as_str());
            let name = |s: &crate::SpeciesId| species_name(locale, s).to_string();
            let subject = reading.species.as_ref().map(name).unwrap_or_default();
            let listed = reading
                .components
                .iter()
                .map(name)
                .collect::<Vec<_>>()
                .join(", ");
            match (&reading.verdict, register.level()) {
                (V::Pure, level) => {
                    let value = reading.value_c.unwrap_or_default();
                    // No recorded outcome: the generic verb, asked for by
                    // name like every other word rather than hidden in an
                    // `unwrap_or`. `[transition]` has said "wechselt den
                    // Aggregatzustand" all along; nothing could reach it,
                    // because the literal was never a key at a call site.
                    let outcome = match reading.outcome {
                        Some(o) => locale
                            .lookup(&format!("transition.outcome.{}", o.as_str()))
                            .unwrap_or(o.as_str()),
                        None => locale.t("transition.outcome.changes state", "changes state"),
                    };
                    let line = match level {
                        1 => locale.fill(
                            "event.transition-point-read.lv1",
                            "The sample from {vessel} {outcome} at {value} °C. Every pure substance has its own, always the same — which is how you tell one white powder from another.",
                            &[("vessel", &vessel.to_string()), ("outcome", outcome), ("value", &locale.number(format!("{value:.1}")))],
                        ),
                        2 => locale.fill(
                            "event.transition-point.lv2",
                            "{vessel} {what}: {subject} {outcome} at {value} °C (± 0.5), sharp — one substance",
                            &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject), ("outcome", outcome), ("value", &locale.number(format!("{value:.1}")))],
                        ),
                        _ => {
                            let source = reading.source.as_deref().unwrap_or("uncited");
                            let boundary = reading.boundary.as_deref().unwrap_or("");
                            locale.fill(
                                "event.transition-point.lv3",
                                "{vessel} {what}: {subject} {outcome} at {value} °C ± 0.5 (sharp: one substance above the {trace} mole-fraction purity threshold). Source: {source}. Boundary: {boundary}",
                                &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject), ("outcome", outcome), ("value", &locale.number(format!("{value:.2}"))), ("trace", &locale.number(format!("{:.0e}", crate::instrument::PURITY_TRACE_FRACTION))), ("source", source), ("boundary", boundary)],
                            )
                        }
                    };
                    // Transition-points lane: the constant of a sample
                    // that is not in the technique's own phase is still
                    // reported, and the line says which phase it is in so
                    // nobody reads it as an observed crossing.
                    let wanted = match reading.kind {
                        crate::instrument::TransitionRead::Melting => Phase::Solid,
                        crate::instrument::TransitionRead::Boiling => Phase::Liquid,
                    };
                    match reading.sample_phase {
                        Some(now) if now != wanted => {
                            let phase = locale.t(
                                phase_key(now),
                                match now {
                                    Phase::Solid => "solid",
                                    Phase::Liquid => "liquid",
                                    Phase::Gas => "gaseous",
                                    Phase::Aqueous => "dissolved",
                                },
                            );
                            let note = locale.fill(
                                "event.transition-point.phase-note",
                                "The sample is currently {phase}, so this is the curated constant, not a crossing observed in the vessel.",
                                &[("phase", phase)],
                            );
                            format!("{line} {note}")
                        }
                        _ => line,
                    }
                }
                // po-009: components immiscible in the melt are not a
                // solution, so no depression is said; each melts alone.
                (V::Mixture, level) if reading.immiscible_blend => match level {
                    1 => locale.fill(
                        "event.transition-point.immiscible.lv1",
                        "These do not mix when molten, so nothing is lowered: each one melts over its own range, just as it would on its own.",
                        &[],
                    ),
                    2 => locale.fill(
                        "event.transition-point.immiscible.lv2",
                        "{vessel} {what}: no single point — the sample is a blend of components that do not mix in the melt ({listed}). Each melts over its own range as it would alone; the blend is not depressed below its components",
                        &[("vessel", &vessel.to_string()), ("what", what), ("listed", &listed)],
                    ),
                    _ => locale.fill(
                        "event.transition-point.immiscible.lv3",
                        "{vessel} {what}: refused — {listed} are immiscible in the melt, so the blend has no transition of its own to report; read each component's own melting. {boundary}",
                        &[("vessel", &vessel.to_string()), ("what", what), ("listed", &listed), ("boundary", reading.boundary.as_deref().unwrap_or(""))],
                    ),
                },
                (V::Mixture, level) => {
                    let bound = reading
                        .lowest_component_c
                        .map(|c| locale.number(format!("{c:.1}")))
                        .unwrap_or_else(|| "—".to_string());
                    match level {
                        1 => locale.fill(
                            "event.transition-point.mixture.lv1",
                            "It will not melt at one temperature — it goes soft and mushy over a whole range. That is what a mixture always does, and it is how you know this sample is not pure.",
                            &[],
                        ),
                        2 => locale.fill(
                            "event.transition-point.mixture.lv2",
                            "{vessel} {what}: no sharp point — the sample is a mixture ({listed}). It softens and melts over a range, beginning below {bound} °C",
                            &[("vessel", &vessel.to_string()), ("what", what), ("listed", &listed), ("bound", &bound)],
                        ),
                        _ => locale.fill(
                            "event.transition-point.mixture.lv3",
                            "{vessel} {what}: refused — {listed} are all present above the purity threshold, so no sharp transition exists to report. {boundary}",
                            &[("vessel", &vessel.to_string()), ("what", what), ("listed", &listed), ("boundary", reading.boundary.as_deref().unwrap_or(""))],
                        ),
                    }
                }
                (V::NotIsolated, level) => match level {
                    1 => locale.fill(
                        "event.transition-point.wet.lv1",
                        "The sample is still wet. Dry it first — a damp sample melts low and messily, and the reading would be a lie.",
                        &[],
                    ),
                    2 => locale.fill(
                        "event.transition-point.wet.lv2",
                        "{vessel} {what}: the sample is not isolated — something of another phase shares the vessel with the {subject}. Dry or separate it first",
                        &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject)],
                    ),
                    _ => locale.fill(
                        "event.transition-point.wet.lv3",
                        "{vessel} {what}: refused — {subject} is the only substance of the wanted phase, but matter of another phase is present, so this is a wet or dissolved sample rather than an isolated one. {boundary}",
                        &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject), ("boundary", reading.boundary.as_deref().unwrap_or(""))],
                    ),
                },
                (V::NoData, level) => match level {
                    1 => locale.fill(
                        "event.transition-point.nodata.lv1",
                        "Nobody has written this one down in the lab's book yet, so the apparatus has nothing to tell you.",
                        &[],
                    ),
                    _ => locale.fill(
                        "event.transition-point.nodata.lv2",
                        "{vessel} {what}: the sample is one substance ({subject}), but the registry carries no {what} for it — no value is invented",
                        &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject)],
                    ),
                },
                // Reviewed-transition-points lane: a wax or a polymer
                // melts over a sourced range, and the line says so rather
                // than printing a point the material does not have.
                (V::MeltingRange, level) => {
                    let high = locale.number(format!("{:.0}", reading.range_high_c.unwrap_or_default()));
                    let source = reading.source.as_deref().unwrap_or("uncited");
                    let boundary = reading.boundary.as_deref().unwrap_or("");
                    match (reading.range_low_c, level) {
                        (_, 1) => locale.fill(
                            "event.transition-point.range.lv1",
                            "The sample from {vessel} does not melt at one temperature: it softens and melts over a range, and none of it is still solid above {high} °C.",
                            &[("vessel", &vessel.to_string()), ("high", &high)],
                        ),
                        (Some(low), 2) => locale.fill(
                            "event.transition-point.range.lv2",
                            "{vessel} {what}: {subject} melts over a range, {low}–{high} °C — a blend or polymer, not one sharp point",
                            &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject), ("low", &locale.number(format!("{low:.0}"))), ("high", &high)],
                        ),
                        (None, 2) => locale.fill(
                            "event.transition-point.range-upper.lv2",
                            "{vessel} {what}: {subject} melts over a range ending at {high} °C — a polymer, not one sharp point",
                            &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject), ("high", &high)],
                        ),
                        (Some(low), _) => locale.fill(
                            "event.transition-point.range.lv3",
                            "{vessel} {what}: {subject} melts over the sourced range {low}–{high} °C; no single point is reported. Source: {source}. Boundary: {boundary}",
                            &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject), ("low", &locale.number(format!("{low:.0}"))), ("high", &high), ("source", source), ("boundary", boundary)],
                        ),
                        (None, _) => locale.fill(
                            "event.transition-point.range-upper.lv3",
                            "{vessel} {what}: {subject} melts over a range whose sourced upper end is {high} °C; no single point is reported. Source: {source}. Boundary: {boundary}",
                            &[("vessel", &vessel.to_string()), ("what", what), ("subject", &subject), ("high", &high), ("source", source), ("boundary", boundary)],
                        ),
                    }
                }
                (V::NothingToTest, level) => match level {
                    1 => locale.fill(
                        "event.transition-point.empty.lv1",
                        "There is nothing in the tube to melt.",
                        &[],
                    ),
                    _ => locale.fill(
                        "event.transition-point.empty.lv2",
                        "{vessel} {what}: nothing of the required phase is in the vessel",
                        &[("vessel", &vessel.to_string()), ("what", what)],
                    ),
                },
            }
        }
        Event::Dehydrated {
            vessel,
            hydrate,
            anhydrous,
            formula_units,
            water,
            at,
        } => {
            let hname = species_name(locale, hydrate);
            let aname = species_name(locale, anhydrous);
            let water_g = species::lookup(&crate::SpeciesId::new("water"))
                .map(|d| water.0 * d.molar_mass)
                .unwrap_or(0.0);
            if at.0 < CRUMBLES_BELOW_K {
                return match register.level() {
                    1 => locale.fill(
                        "event.crumbles-in-air.lv1",
                        "The crystals turn dull and crumble. The room's air is dry enough to draw the water out of them.",
                        &[],
                    ),
                    2 => locale.fill(
                        "event.crumbles-in-air.lv2",
                        "{vessel}: {hydrate} crumbles in the dry air to {anhydrous}",
                        &[("vessel", &vessel.to_string()), ("hydrate", hname), ("anhydrous", aname)],
                    ),
                    _ => locale.fill(
                        "event.crumbles-in-air.lv3",
                        "{vessel}: {units} mol {hydrate} → {units} mol {anhydrous} + {water} mol H2O(g), whose pressure over the two crystals is above the room's",
                        &[("vessel", &vessel.to_string()), ("units", &locale.number(format!("{:.6}", formula_units.0))), ("hydrate", hname), ("anhydrous", aname), ("water", &locale.number(format!("{:.6}", water.0)))],
                    ),
                };
            }
            match register.level() {
                1 => locale.fill(
                    "event.dehydrated.lv1",
                    "The heat drives the water out of the crystals. The water was never wet: it was locked inside the crystal, and now it has gone off as steam.",
                    &[],
                ),
                2 => locale.fill(
                    "event.dehydrated.lv2",
                    "{vessel}: {hydrate} → {anhydrous} + water, driven off at {at} °C — {water_g} g of water left the crucible",
                    &[("vessel", &vessel.to_string()), ("hydrate", hname), ("anhydrous", aname), ("at", &locale.number(format!("{:.0}", at.to_celsius()))), ("water_g", &locale.number(format!("{water_g:.4}")))],
                ),
                _ => locale.fill(
                    "event.dehydrated.lv3",
                    "{vessel}: dehydration at {at} K — {units} mol {hydrate} → {units} mol {anhydrous} + {water} mol H2O ({water_g} g). One step, to the anhydrous salt: the intermediate hydrates are real and are not modelled here",
                    &[("vessel", &vessel.to_string()), ("at", &locale.number(format!("{:.1}", at.0))), ("units", &locale.number(format!("{:.6}", formula_units.0))), ("hydrate", hname), ("anhydrous", aname), ("water", &locale.number(format!("{:.6}", water.0))), ("water_g", &locale.number(format!("{water_g:.4}")))],
                ),
            }
        }
        Event::MeltedInOwnWater {
            vessel,
            hydrate,
            remaining,
            formula_units,
            water,
            at,
        } => {
            let hname = species_name(locale, hydrate);
            let rname = species_name(locale, remaining);
            match register.level() {
                1 => locale.fill(
                    "event.melted-in-own-water.lv1",
                    "The crystals turn wet and slushy. The water was inside them all along, and the warmth has set it free.",
                    &[],
                ),
                _ if remaining.0 == "water" => locale.fill(
                    "event.melted-in-own-water.whole",
                    "{vessel}: {hydrate} melts in its own water at {at} °C: {units} mol are now a solution in {water} mol of liquid water",
                    &[("vessel", &vessel.to_string()), ("hydrate", hname), ("at", &locale.number(format!("{:.1}", at.0 - 273.15))), ("units", &locale.number(format!("{:.6}", formula_units.0))), ("water", &locale.number(format!("{:.6}", water.0)))],
                ),
                _ => locale.fill(
                    "event.melted-in-own-water.lv2",
                    "{vessel}: {hydrate} melts in its own water at {at} °C: {units} mol leave {remaining} and {water} mol of liquid water",
                    &[("vessel", &vessel.to_string()), ("hydrate", hname), ("at", &locale.number(format!("{:.1}", at.0 - 273.15))), ("units", &locale.number(format!("{:.6}", formula_units.0))), ("remaining", rname), ("water", &locale.number(format!("{:.6}", water.0)))],
                ),
            }
        }
        Event::Hydrated {
            vessel,
            anhydrous,
            hydrate,
            formula_units,
            water,
        } => {
            let hname = species_name(locale, hydrate);
            let aname = species_name(locale, anhydrous);
            match register.level() {
                1 => locale.fill(
                    "event.hydrated.lv1",
                    "The salt took up the water and built it into its crystals. The water is still there, but it is no longer a liquid.",
                    &[],
                ),
                2 => locale.fill(
                    "event.hydrated.lv2",
                    "{vessel}: {anhydrous} + water → {hydrate}; {water} mol of water taken back into the crystal",
                    &[("vessel", &vessel.to_string()), ("anhydrous", aname), ("hydrate", hname), ("water", &locale.number(format!("{:.6}", water.0)))],
                ),
                _ => locale.fill(
                    "event.hydrated.lv3",
                    "{vessel}: rehydration — {units} mol {anhydrous} + {water} mol H2O → {units} mol {hydrate}. There is no more water here than the crystals can hold, so at equilibrium no solution is left; with more water the salt would dissolve to saturation",
                    &[("vessel", &vessel.to_string()), ("units", &locale.number(format!("{:.6}", formula_units.0))), ("anhydrous", aname), ("water", &locale.number(format!("{:.6}", water.0))), ("hydrate", hname)],
                ),
            }
        }
        _ => unreachable!(),
    }
}
