use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::Dissolved {
            vessel,
            species: sid,
            moles,
        } => {
            // The substance is the subject of the sentence, so it is
            // named in the reader's language and not in the catalogue's.
            let name = species_name(locale, sid);
            match register.level() {
                1 => locale.fill(
                    "event.dissolved.lv1",
                    "The {name} disappears into the water in {vessel}!",
                    &[("name", name), ("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.dissolved.lv2",
                    "{vessel}: {moles} {name} dissolved",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &moles_amount(locale, moles.0)),
                        ("name", name),
                    ],
                ),
                _ => locale.fill(
                    "event.dissolved.lv3",
                    "{vessel}: {moles} mol {name} dissolved",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &locale.number(quantity(moles.0, 6))),
                        ("name", name),
                    ],
                ),
            }
        }
        Event::Neutralised { vessel, moles } => match register.level() {
            1 => locale.fill(
                "event.neutralised.lv1",
                "The acid and the alkali cancel each other out in {vessel} — what they make is water.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.neutralised.lv2",
                "{vessel}: {moles} neutralised",
                &[("vessel", &vessel.to_string()), ("moles", &moles_amount(locale, moles.0))],
            ),
            _ => locale.fill(
                "event.neutralised.lv3",
                "{vessel}: {moles} mol of acidity cancelled (from the change in the solutes' net charge; PHREEQC reports element totals and never this reaction)",
                &[("vessel", &vessel.to_string()), ("moles", &locale.number(quantity(moles.0, 6)))],
            ),
        },
        Event::Precipitated {
            vessel,
            species: sid,
            moles,
            dry,
        } => {
            let data = species::lookup(sid);
            let name = species_name(locale, sid);
            let is_a_liquid = data.is_some_and(|d| d.standard_phase == Phase::Liquid);
            match register.level() {
                // Aniline set free by lye is an oil, not a precipitate.
                1 if is_a_liquid && !*dry => locale.fill(
                    "event.precipitated.lv1-liquid",
                    "It went milky in {vessel}! Little drops of {name} come out of the water and run together to a layer of their own.",
                    &[("vessel", &vessel.to_string()), ("name", name)],
                ),
                2 if is_a_liquid && !*dry => locale.fill(
                    "event.precipitated.lv2-liquid",
                    "{vessel}: {moles} {name} came out of the water as a liquid",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &moles_amount(locale, moles.0)),
                        ("name", name),
                    ],
                ),
                _ if is_a_liquid && !*dry => locale.fill(
                    "event.precipitated.lv3-liquid",
                    "{vessel}: {moles} mol {name} separated from the solution as a liquid of its own",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &locale.number(quantity(moles.0, 6))),
                        ("name", name),
                    ],
                ),
                // "Cloudy" and "precipitate" are wet-chemistry words and
                // they are the two this sentence exists to teach, so they
                // are not spent on a dry beaker. Magnesium burnt in an
                // empty one leaves an ash; nothing came out of anything.
                1 if *dry => {
                    let colour = appearance_word(data.and_then(|d| d.appearance), locale);
                    locale.fill(
                        "event.precipitated.lv1-dry",
                        "{a} {colour} powder is left behind in {vessel} — that's the {name}.",
                        &[("a", article(colour)), ("colour", colour), ("vessel", &vessel.to_string()), ("name", name)],
                    )
                }
                1 => {
                    let colour = appearance_word(data.and_then(|d| d.appearance), locale);
                    locale.fill(
                        "event.precipitated.lv1",
                        "It went cloudy in {vessel}! {a} {colour} solid appears at the bottom — that's called a precipitate.",
                        &[("vessel", &vessel.to_string()), ("a", article(colour)), ("colour", colour)],
                    )
                }
                2 if *dry => locale.fill(
                    "event.precipitated.lv2-dry",
                    "{vessel}: {moles} {name} left as a solid product — no liquid in the vessel, so not a precipitate",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &moles_amount(locale, moles.0)),
                        ("name", name),
                    ],
                ),
                2 => locale.fill(
                    "event.precipitated.lv2",
                    "{vessel}: {moles} {name} precipitated ↓",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &moles_amount(locale, moles.0)),
                        ("name", name),
                    ],
                ),
                _ if *dry => locale.fill(
                    "event.precipitated.lv3-dry",
                    "{vessel}: {moles} mol {name} formed as a condensed product (dry vessel)",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &locale.number(quantity(moles.0, 6))),
                        ("name", name),
                    ],
                ),
                _ => locale.fill(
                    "event.precipitated.lv3",
                    "{vessel}: {moles} mol {name} precipitated",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &locale.number(quantity(moles.0, 6))),
                        ("name", name),
                    ],
                ),
            }
        }
        Event::Supersaturated {
            vessel,
            species: sid,
            dissolved,
            capacity,
        } => {
            let name = species_name(locale, sid);
            let excess = (dissolved.0 - capacity.0).max(0.0);
            let times = if capacity.0 > 0.0 {
                dissolved.0 / capacity.0
            } else {
                f64::INFINITY
            };
            match register.level() {
                1 => locale.fill(
                    "event.supersaturated.lv1",
                    "There is more {name} in the water in {vessel} than it can really hold — and it is staying there. It needs something to start growing on.",
                    &[("name", name), ("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.supersaturated.lv2",
                    "{vessel}: supersaturated — {dissolved} {name} dissolved against a limit of {capacity} at this temperature ({times}× saturation); it stays in solution until something seeds it",
                    &[("vessel", &vessel.to_string()), ("dissolved", &moles_amount(locale, dissolved.0)), ("name", name), ("capacity", &moles_amount(locale, capacity.0)), ("times", &locale.number(format!("{times:.2}")))],
                ),
                _ => locale.fill(
                    "event.supersaturated.lv3",
                    "{vessel}: {name} supersaturated by {excess} mol ({dissolved} dissolved against {capacity} held at this vessel's temperature); metastable — this bench crystallises it only onto a seed of the same solid, and models neither spontaneous nucleation nor the induction time before it",
                    &[("vessel", &vessel.to_string()), ("name", name), ("excess", &locale.number(format!("{excess:.6}"))), ("dissolved", &locale.number(format!("{:.6}", dissolved.0))), ("capacity", &locale.number(format!("{:.6}", capacity.0)))],
                ),
            }
        }
        Event::Plated {
            vessel,
            species: sid,
            onto,
            moles,
        } => {
            let data = species::lookup(sid);
            let name = species_name(locale, sid);
            let host = species_name(locale, onto);
            match register.level() {
                1 => {
                    let colour = appearance_word(data.and_then(|d| d.appearance), locale);
                    locale.fill(
                        "event.plated.lv1",
                        "{a} {colour} coating of {name} grows on the {host} in {vessel} — the {name} came out of the water onto it.",
                        &[("a", article(colour)), ("colour", colour), ("name", name), ("host", host), ("vessel", &vessel.to_string())],
                    )
                }
                2 => locale.fill(
                    "event.plated.lv2",
                    "{vessel}: {moles} {name} plated out onto {host}",
                    &[("vessel", &vessel.to_string()), ("moles", &moles_amount(locale, moles.0)), ("name", name), ("host", host)],
                ),
                _ => locale.fill(
                    "event.plated.lv3",
                    "{vessel}: {moles} mol {name} plated out onto {host}",
                    &[("vessel", &vessel.to_string()), ("moles", &locale.number(quantity(moles.0, 6))), ("name", name), ("host", host)],
                ),
            }
        }
        Event::Inert {
            vessel,
            species: sid,
            why,
            spent,
            reason,
            ..
        } => {
            let name = species_name(locale, sid);
            // I18N-8. `Zink reagiert nicht — zinc should dissolve in this
            // acid by the series…`: the refusal's NAME went through
            // `species_name` and its REASON did not, because the reason
            // was a finished English sentence by the time it reached an
            // event. It now arrives as a phrase and is composed here, in
            // the reader's language, exactly like every other line.
            let why = &reason
                .as_ref()
                .map_or_else(|| why.clone(), |r| r.render(locale));
            // The exhausted-couple case gets its own lv1 sentence, because
            // the generic one says the opposite of what happened. See
            // `Event::Inert::spent`.
            if let (1, Some(gone)) = (register.level(), spent.as_ref()) {
                let other = species_name(locale, gone);
                return locale.fill(
                    "event.inert-spent.lv1",
                    "The {other} is all out of the water in {vessel} now, so the rest of the {name} has nothing left to do.",
                    &[("other", other), ("vessel", &vessel.to_string()), ("name", name)],
                );
            }
            match register.level() {
                // KID-5: say which question this answers.
                //
                // Every `Inert` comes from the activity series asking one
                // thing — can anything dissolved here take this metal's
                // electrons? The lv2 and lv3 forms carry that scope in
                // `why`; the lv1 form dropped it, and read as a claim about
                // the metal in general. That became false the day iron
                // started rusting: the bench would report the nail going
                // orange and, in the same breath, that nothing happens to
                // the iron because it is too unreactive.
                1 => locale.fill(
                    "event.inert.lv1",
                    "The {name} in {vessel} does not swap places with anything dissolved here — that is the real answer, not a gap.",
                    &[("name", name), ("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.inert.lv2",
                    "{vessel}: {name} does not react — {why}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("why", why)],
                ),
                _ => locale.fill(
                    "event.inert.lv3",
                    "{vessel}: {name} inert: {why}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("why", why)],
                ),
            }
        }
        // BRD-023: the corrosion verdict. `why` already carries the
        // whole mechanism in the register the module wrote it in, so the
        // levels differ in how much of it they show rather than in what
        // they claim.
        Event::BelowAutoignition {
            vessel,
            fuel,
            autoignition,
            temperature,
        } => {
            let name = species_name(locale, fuel);
            let needs = locale.number(format!("{:.0}", autoignition.to_celsius()));
            let at = locale.number(format!("{:.0}", temperature.to_celsius()));
            match register.level() {
                1 => locale.fill(
                    "event.below-autoignition.lv1",
                    "The {name} in {vessel} is warm but not hot enough to catch — it needs {needs} °C, or a spark.",
                    &[("name", name), ("vessel", &vessel.to_string()), ("needs", &needs)],
                ),
                2 => locale.fill(
                    "event.below-autoignition.lv2",
                    "{vessel}: {name} below autoignition — at {at} °C, needs {needs} °C or a spark",
                    &[("vessel", &vessel.to_string()), ("name", name), ("at", &at), ("needs", &needs)],
                ),
                _ => locale.fill(
                    "event.below-autoignition.lv3",
                    "{vessel}: {name} with oxygen at {at} K, below its autoignition temperature of {needs} K; no spark, so the thermal solver stands aside",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name),
                        ("at", &locale.number(format!("{:.1}", temperature.0))),
                        ("needs", &locale.number(format!("{:.1}", autoignition.0))),
                    ],
                ),
            }
        }
        Event::SealedCell {
            vessel,
            material,
            open_circuit_volts,
            reaction,
            why,
        } => {
            let volts = locale.number(format!("{open_circuit_volts:.1}"));
            match register.level() {
                1 => locale.fill(
                    "event.sealed-cell.lv1",
                    "The {material} in {vessel} is a sealed cell: {why} It pushes about {volts} V, and because nothing gets out through the case it weighs exactly what it weighed before.",
                    &[("material", &material_name(locale, material)), ("vessel", &vessel.to_string()), ("why", why), ("volts", &volts)],
                ),
                2 => locale.fill(
                    "event.sealed-cell.lv2",
                    "{vessel}: {material} — {reaction}, about {volts} V open-circuit; sealed, so the mass is conserved",
                    &[("vessel", &vessel.to_string()), ("material", &material_name(locale, material)), ("reaction", reaction), ("volts", &volts)],
                ),
                _ => locale.fill(
                    "event.sealed-cell.lv3",
                    "{vessel}: {material}, curated discharge {reaction} at {volts} V open-circuit. The reaction is NAMED and not run — its products have no species in this registry and no charge is tracked — so the ledger is untouched and the object's mass is conserved by construction rather than by arithmetic over products",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("material", &material_name(locale, material)),
                        ("reaction", reaction),
                        ("volts", &locale.number(format!("{open_circuit_volts:.2}"))),
                    ],
                ),
            }
        }
        Event::PolymerHeated {
            vessel,
            material,
            state,
            temperature,
            threshold,
            reversible: _,
            cross_linked,
        } => {
            // The recipe display name, untouched: material names are
            // translated by the shell against the registry rather than by
            // this catalogue, which is what `MaterialAdded` above does too.
            let name = material.as_str();
            let at = locale.number(format!("{:.0}", temperature.to_celsius()));
            let limit = locale.number(format!("{:.0}", threshold.to_celsius()));
            // lv3 reports kelvin rather than celsius. All four of its
            // lines carry the same four values and only the sentence
            // differs, but the tuples are still written at each call site:
            // see the note in `HeadspacePartitioned` — a bound list is one
            // `tools/i18n-holes-lint.py` cannot read.
            let vessel_s = vessel.to_string();
            let kelvin_s = locale.number(format!("{:.1}", temperature.0));
            let limit_k_s = locale.number(format!("{:.1}", threshold.0));
            match (register.level(), state, cross_linked) {
                (1, crate::ops::PolymerState::Softened, _) => locale.fill(
                    "event.polymer-heated.lv1-softened",
                    "The {name} in {vessel} has gone soft — its chains are sliding past one another, so it can be pressed into a new shape, and it will set that way when it cools.",
                    &[("name", name), ("vessel", &vessel.to_string())],
                ),
                (1, crate::ops::PolymerState::Charred, _) => locale.fill(
                    "event.polymer-heated.lv1-charred",
                    "The {name} in {vessel} has charred. Past {limit} °C the bonds holding it together break, and nothing brings it back.",
                    &[("name", name), ("vessel", &vessel.to_string()), ("limit", &limit)],
                ),
                (1, crate::ops::PolymerState::Rigid, true) => locale.fill(
                    "event.polymer-heated.lv1-network",
                    "The {name} in {vessel} keeps its shape, and it will keep it all the way up: a cured thermoset has no melting point to reach. It is cross-linked into one molecule, so there are no separate chains to slide.",
                    &[("name", name), ("vessel", &vessel.to_string())],
                ),
                (1, crate::ops::PolymerState::Rigid, false) => locale.fill(
                    "event.polymer-heated.lv1-rigid",
                    "The {name} in {vessel} is still hard. Above {limit} °C its chains would start to slide and it would soften.",
                    &[("name", name), ("vessel", &vessel.to_string()), ("limit", &limit)],
                ),
                (2, crate::ops::PolymerState::Softened, _) => locale.fill(
                    "event.polymer-heated.lv2-softened",
                    "{vessel}: {name} softened — {at} °C, above its {limit} °C softening point; reversible on cooling",
                    &[("vessel", &vessel.to_string()), ("name", name), ("at", &at), ("limit", &limit)],
                ),
                (2, crate::ops::PolymerState::Charred, _) => locale.fill(
                    "event.polymer-heated.lv2-charred",
                    "{vessel}: {name} charred — {at} °C, past its {limit} °C decomposition temperature; not reversible",
                    &[("vessel", &vessel.to_string()), ("name", name), ("at", &at), ("limit", &limit)],
                ),
                (2, crate::ops::PolymerState::Rigid, true) => locale.fill(
                    "event.polymer-heated.lv2-network",
                    "{vessel}: {name} rigid at {at} °C — cross-linked, so no softening point exists; it decomposes at {limit} °C instead",
                    &[("vessel", &vessel.to_string()), ("name", name), ("at", &at), ("limit", &limit)],
                ),
                (2, crate::ops::PolymerState::Rigid, false) => locale.fill(
                    "event.polymer-heated.lv2-rigid",
                    "{vessel}: {name} rigid at {at} °C — below its {limit} °C softening point",
                    &[("vessel", &vessel.to_string()), ("name", name), ("at", &at), ("limit", &limit)],
                ),
                (_, crate::ops::PolymerState::Softened, _) => locale.fill(
                    "event.polymer-heated.lv3-softened",
                    "{vessel}: {name} at {kelvin} K, above the reviewed softening point {limit} K — chain slip, reversible; no viscosity or rate of flow is claimed",
                    &[
                        ("vessel", vessel_s.as_str()),
                        ("name", name),
                        ("kelvin", &kelvin_s),
                        ("limit", &limit_k_s),
                    ],
                ),
                (_, crate::ops::PolymerState::Charred, _) => locale.fill(
                    "event.polymer-heated.lv3-charred",
                    "{vessel}: {name} at {kelvin} K, past the reviewed decomposition temperature {limit} K — irreversible; the products of the pyrolysis are not modelled and the ledger is untouched",
                    &[
                        ("vessel", vessel_s.as_str()),
                        ("name", name),
                        ("kelvin", &kelvin_s),
                        ("limit", &limit_k_s),
                    ],
                ),
                (_, crate::ops::PolymerState::Rigid, true) => locale.fill(
                    "event.polymer-heated.lv3-network",
                    "{vessel}: {name} at {kelvin} K, cross-linked — no softening point exists at any temperature; the nearest threshold is decomposition at {limit} K",
                    &[
                        ("vessel", vessel_s.as_str()),
                        ("name", name),
                        ("kelvin", &kelvin_s),
                        ("limit", &limit_k_s),
                    ],
                ),
                (_, crate::ops::PolymerState::Rigid, false) => locale.fill(
                    "event.polymer-heated.lv3-rigid",
                    "{vessel}: {name} at {kelvin} K, below the reviewed softening point {limit} K",
                    &[
                        ("vessel", vessel_s.as_str()),
                        ("name", name),
                        ("kelvin", &kelvin_s),
                        ("limit", &limit_k_s),
                    ],
                ),
            }
        }
        Event::Corroded {
            vessel,
            species: sid,
            corroding,
            why,
            reason,
            ..
        } => {
            let name = species_name(locale, sid);
            // The phrase where the verdict was composed, the English
            // otherwise: a curated-table verdict has no phrase, and an
            // English fallback is a gap the reader can see rather than a
            // sentence that vanishes.
            let rendered = reason.as_ref().map(|reason| reason.render(locale));
            let why: &str = rendered.as_deref().unwrap_or(why);
            match (register.level(), *corroding) {
                (1, true) => locale.fill(
                    "event.corroded.lv1",
                    "The {name} in {vessel} is the one that corrodes here.",
                    &[("name", name), ("vessel", &vessel.to_string())],
                ),
                (1, false) => locale.fill(
                    "event.corroded.lv1-spared",
                    "The {name} in {vessel} is not corroding — and that is an answer, not a gap.",
                    &[("name", name), ("vessel", &vessel.to_string())],
                ),
                (2, true) => locale.fill(
                    "event.corroded.lv2",
                    "{vessel}: {name} corrodes — {why}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("why", why)],
                ),
                (2, false) => locale.fill(
                    "event.corroded.lv2-spared",
                    "{vessel}: {name} does not corrode — {why}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("why", why)],
                ),
                // The verdict used to be an `if` producing an English
                // participle spliced into an English sentence. German
                // negates with a separate word in a different position, so
                // the CASE picks the key and each key holds a whole line.
                (_, true) => locale.fill(
                    "event.corroded.lv3",
                    "{vessel}: {name} corroding: {why}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("why", why)],
                ),
                (_, false) => locale.fill(
                    "event.corroded.lv3-spared",
                    "{vessel}: {name} not corroding: {why}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("why", why)],
                ),
            }
        }
        Event::Adsorbed {
            vessel,
            sorbate,
            sorbent,
            held,
            loading_mg_per_g,
            still_dissolved,
            boundary,
        } => {
            let dye = species_name(locale, sorbate);
            let solid = species_name(locale, sorbent);
            // The fraction is what answers the question, so it is what
            // lv1 says: "most of it" and "some of it" are different
            // answers to "can charcoal take the colour out of water".
            let total = held.0 + still_dissolved.0;
            let taken = if total > 0.0 { held.0 / total } else { 0.0 };
            match register.level() {
                1 => locale.fill(
                    "event.adsorbed.lv1",
                    "The {solid} in {vessel} holds on to {percent} of the {dye}; the rest stays in the water.",
                    &[
                        ("solid", solid),
                        ("vessel", &vessel.to_string()),
                        ("percent", &locale.number(format!("{:.0}%", taken * 100.0))),
                        ("dye", dye),
                    ],
                ),
                2 => locale.fill(
                    "event.adsorbed.lv2",
                    "{vessel}: {solid} holds {held} mol of {dye} ({loading} mg/g); {left} mol is still dissolved",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("solid", solid),
                        ("held", &locale.number(format!("{:.6}", held.0))),
                        ("dye", dye),
                        ("loading", &locale.number(format!("{loading_mg_per_g:.1}"))),
                        ("left", &locale.number(format!("{:.6}", still_dissolved.0))),
                    ],
                ),
                _ => locale.fill(
                    "event.adsorbed.lv3",
                    "{vessel}: {dye} on {solid}, held {held} mol at {loading} mg/g, {left} mol still dissolved. Boundary: {boundary}",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("dye", dye),
                        ("solid", solid),
                        ("held", &locale.number(format!("{:.6}", held.0))),
                        ("loading", &locale.number(format!("{loading_mg_per_g:.2}"))),
                        ("left", &locale.number(format!("{:.6}", still_dissolved.0))),
                        ("boundary", boundary),
                    ],
                ),
            }
        }
        Event::Consumed {
            vessel,
            species: sid,
            moles,
            remaining,
        } => {
            let name = species_name(locale, sid);
            match register.level() {
                // Says exactly as much as the event knows. With the
                // remainder on the event: gone, or some of it gone. Without
                // it, only that it is being used up — never a completeness
                // the emitter did not report.
                1 => match remaining {
                    Some(left) if left.0 < crate::OBSERVABLE_MOLES => {
                        locale.fill(
                            "event.consumed.lv1",
                            "The {name} in {vessel} is used up.",
                            &[("name", name), ("vessel", &vessel.to_string())],
                        )
                    }
                    Some(_) => locale.fill(
                        "event.consumed.lv1-some-used",
                        "Some of the {name} in {vessel} is used up.",
                        &[("name", name), ("vessel", &vessel.to_string())],
                    ),
                    None => locale.fill(
                        "event.consumed.lv1-being-used",
                        "The {name} in {vessel} is being used up.",
                        &[("name", name), ("vessel", &vessel.to_string())],
                    ),
                },
                2 => locale.fill(
                    "event.consumed.lv2",
                    "{vessel}: {moles} {name} consumed",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &moles_amount(locale, moles.0)),
                        ("name", name),
                    ],
                ),
                _ => locale.fill(
                    "event.removed.lv3",
                    "{vessel}: −{moles} mol {name}",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("moles", &locale.number(quantity(moles.0, 6))),
                        ("name", name),
                    ],
                ),
            }
        }
        _ => unreachable!(),
    }
}
