use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::Measured {
            vessel,
            instrument,
            value,
            unit,
            note,
            note_reason,
        } => {
            let device = instrument_name(*instrument);
            // The English name is the source text and the fallback; German
            // comes from the catalogue, keyed by that name. An instrument
            // nobody has translated reads in English inside a German
            // sentence rather than disappearing from it.
            let device = locale
                .lookup(&format!("instrument.{device}"))
                .unwrap_or(device);
            // KID-19a: a reading rounded past its own resolution is not a
            // simplification, it is a wrong number. Aluminium at 2.7 g/mL
            // and copper at 8.96 are the entire content of the density
            // row, and "3" and "9" are not — while 25 °C gains nothing
            // from a decimal. So the reading keeps one below ten and none
            // above, which is roughly how a person reads a real dial.
            let plain = if value.abs() < 10.0 {
                format!("{value:.1}")
            } else {
                format!("{value:.0}")
            };
            // The boundary the reading carries, where it has one. lv1
            // never sees it: a nine-year-old reading a dial is not the
            // audience for a validity range, and the number is not wrong.
            let reading = match register.level() {
                1 => locale.fill(
                    "event.measured.lv1",
                    "The {device} on {vessel} reads {value} {unit}.",
                    &[("device", device), ("vessel", &vessel.to_string()), ("value", &locale.number(plain)), ("unit", unit)],
                ),
                2 => locale.fill(
                    "event.measured.lv2",
                    "{vessel} {device}: {value} {unit}",
                    &[("vessel", &vessel.to_string()), ("device", device), ("value", &locale.number(format!("{value:.2}"))), ("unit", unit)],
                ),
                _ => format!("{vessel} {device}: {value:.4} {unit}"),
            };
            let rendered = note_reason.as_ref().map(|reason| reason.render(locale));
            let note = rendered.as_deref().or(note.as_deref());
            match (register.level(), note) {
                (1, _) | (_, None) => reading,
                (_, Some(boundary)) => locale.fill(
                    "event.measured.lv2-bounded",
                    "{reading} — {boundary}",
                    &[("reading", &reading), ("boundary", boundary)],
                ),
            }
        }
        Event::Electrolysed {
            vessel,
            species,
            amps,
            seconds,
            coulombs,
            electrons,
            moles,
            grams,
            per_ion,
            anode_species,
            anode_moles,
            current_efficiency,
            ..
        } => {
            let name = species_name(locale, species);
            // What the charge did NOT do, said out loud.
            //
            // Faraday's law is exact about charge to moles and says nothing
            // about how the charge was shared out. Printing only the mass
            // asserts that every electron did the one job, which is a claim
            // about current efficiency and not a result of the law. Where
            // the bench computed a loss it reports the fraction; where it
            // did not, it says the figure is a ceiling. Neither sentence is
            // decoration: a learner putting this electrode on a balance
            // needs to know which way the disagreement will go.
            let efficiency = efficiency_clause(locale, register, *current_efficiency, name);
            // GUI-099: the water-splitting cell says something else. The
            // sentences below are written for a metal building up on an
            // electrode, and a hydrogen that "lagert sich ab" is simply
            // wrong — it bubbles off, and so does the oxygen at the other
            // end, at half the amount. That ratio IS the experiment, so
            // where both halves are gases the line names both of them.
            let gaseous = crate::species::lookup(species)
                .is_some_and(|data| data.standard_phase == Phase::Gas);
            if let (true, Some(anode), Some(anode_n)) = (gaseous, anode_species, anode_moles) {
                let anode_name = species_name(locale, anode);
                // Iodine and bromine form at the anode but stay in the
                // solution (D2): only one electrode bubbles.
                let anode_gaseous = crate::species::lookup(anode)
                    .is_some_and(|data| data.standard_phase == Phase::Gas);
                let line = match register.level() {
                    1 if !anode_gaseous => locale.fill(
                        "event.electrolysed.gas-dissolved-anode.lv1",
                        "Gas bubbles off one electrode in {vessel}: {name}. At the other, {anode_name} forms and stays in the solution.",
                        &[("vessel", &vessel.to_string()), ("name", name), ("anode_name", anode_name)],
                    ),
                    1 => locale.fill(
                        "event.electrolysed.gas.lv1",
                        "Gas bubbles off both electrodes in {vessel}: {name} at one and {anode_name} at the other.",
                        &[("vessel", &vessel.to_string()), ("name", name), ("anode_name", anode_name)],
                    ),
                    2 => locale.fill(
                        "event.electrolysed.gas.lv2",
                        "{vessel}: {amps} A for {seconds} s = {coulombs} C → {electrons} e⁻ → {moles} {name} at the cathode and {anode_moles} {anode_name} at the anode",
                        &[
                            ("vessel", &vessel.to_string()),
                            ("amps", &locale.number(format!("{amps:.3}"))),
                            ("seconds", &locale.number(format!("{seconds:.0}"))),
                            ("coulombs", &locale.number(format!("{coulombs:.0}"))),
                            ("electrons", &moles_amount(locale, electrons.0)),
                            ("moles", &moles_amount(locale, moles.0)),
                            ("name", name),
                            ("anode_moles", &moles_amount(locale, anode_n.0)),
                            ("anode_name", anode_name),
                        ],
                    ),
                    _ => locale.fill(
                        "event.electrolysed.gas.lv3",
                        "{vessel}: I = {amps} A; t = {seconds} s; Q = It = {coulombs} C; n(e⁻) = Q/F = {electrons} mol; cathode n({name}) = n(e⁻)/{per_ion} = {moles} mol; anode n({anode_name}) = {anode_moles} mol.",
                        &[
                            ("vessel", &vessel.to_string()),
                            ("amps", &locale.number(format!("{amps:.6}"))),
                            ("seconds", &locale.number(format!("{seconds:.3}"))),
                            ("coulombs", &locale.number(format!("{coulombs:.1}"))),
                            ("electrons", &locale.number(format!("{:.6}", electrons.0))),
                            ("name", name),
                            ("per_ion", &locale.number(format!("{per_ion:.0}"))),
                            ("moles", &locale.number(format!("{:.6}", moles.0))),
                            ("anode_name", anode_name),
                            ("anode_moles", &locale.number(format!("{:.6}", anode_n.0))),
                        ],
                    ),
                };
                let assumption = if register.level() >= 3 { electrolysis_assumption(locale, true) } else { String::new() };
                return format!("{line}{assumption}{efficiency}");
            }
            let line = match register.level() {
                1 => locale.fill(
                    "event.electrolysed.lv1",
                    "{grams} g of {name} builds up on the electrode in {vessel}.",
                    &[("grams", &locale.number(format!("{grams:.2}"))), ("name", name), ("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.electrolysed.lv2",
                    "{vessel}: {amps} A for {seconds} s = {coulombs} C → {electrons} e⁻ → {moles} {name} = {grams} g",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("amps", &locale.number(format!("{amps:.3}"))),
                        ("seconds", &locale.number(format!("{seconds:.0}"))),
                        ("coulombs", &locale.number(format!("{coulombs:.0}"))),
                        ("electrons", &moles_amount(locale, electrons.0)),
                        ("moles", &moles_amount(locale, moles.0)),
                        ("name", name),
                        ("grams", &locale.number(format!("{grams:.3}"))),
                    ],
                ),
                // The chain, with the one step that is chemistry rather
                // than arithmetic marked: everything else is division.
                _ => locale.fill(
                    "event.electrolysed.lv3",
                    "{vessel}: I = {amps} A; t = {seconds} s; Q = It = {coulombs} C; n(e⁻) = Q/F = {electrons} mol; n({name}) = n(e⁻)/{per_ion} = {moles} mol; m = {grams} g — only the {per_ion} is chemistry.",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("amps", &locale.number(format!("{amps:.6}"))),
                        ("seconds", &locale.number(format!("{seconds:.3}"))),
                        ("coulombs", &locale.number(format!("{coulombs:.1}"))),
                        ("electrons", &locale.number(format!("{:.6}", electrons.0))),
                        ("name", name),
                        ("per_ion", &locale.number(format!("{per_ion:.0}"))),
                        ("moles", &locale.number(format!("{:.6}", moles.0))),
                        ("grams", &locale.number(format!("{grams:.4}"))),
                    ],
                ),
            };
            let assumption = if register.level() >= 3 { electrolysis_assumption(locale, false) } else { String::new() };
            format!("{line}{assumption}{efficiency}")
        }
        Event::VoltmeterRead { positive, negative, volts } => locale.fill(
            "event.voltmeter-read.lv1",
            "Voltmeter: positive lead {positive}, negative lead {negative}; E(positive) − E(negative) = {volts} V open-circuit. Ideal salt bridge; no liquid-junction potential. No current is drawn.",
            &[("positive", &positive.to_string()), ("negative", &negative.to_string()), ("volts", &locale.number(format!("{volts:+.4}")))],
        ),
        Event::CellVoltage {
            anode,
            cathode,
            volts,
            standard_volts,
            notation,
            equation,
        } => match register.level() {
            1 => locale.fill(
                "event.cell-voltage.lv1",
                "The voltmeter between {anode} and {cathode} reads {volts} V — you have made a battery! The electrons want to flow from {anode} to {cathode}. (Nothing is using the current yet, so nothing in the beakers changes.)",
                &[("anode", &anode.to_string()), ("cathode", &cathode.to_string()), ("volts", &locale.number(format!("{volts:.2}")))],
            ),
            2 => locale.fill(
                "event.cell-voltage.lv2",
                "{notation}: E = {volts} V open-circuit (E° = {standard_volts} V); electrons would flow {anode} → {cathode}; closing the circuit would run {equation}. No current is drawn, so this is the voltage the cell *offers*, not what it delivers under load",
                &[("notation", &notation.to_string()), ("volts", &locale.number(format!("{volts:.3}"))), ("standard_volts", &locale.number(format!("{standard_volts:.3}"))), ("anode", &anode.to_string()), ("cathode", &cathode.to_string()), ("equation", &equation.to_string())],
            ),
            _ => locale.fill(
                "event.cell-voltage.lv3",
                "{notation}: E_cell = {volts} V open-circuit, no current, no internal resistance modelled (E°_cell = {standard_volts} V; the difference is the Nernst term over the computed ion activities; ideal salt bridge, no liquid-junction potential); anode {anode}, cathode {cathode}; {equation}",
                &[("notation", &notation.to_string()), ("volts", &locale.number(format!("{volts:.4}"))), ("standard_volts", &locale.number(format!("{standard_volts:.4}"))), ("anode", &anode.to_string()), ("cathode", &cathode.to_string()), ("equation", &equation.to_string())],
            ),
        },
        Event::AcidMetalCellVoltage { anode, cathode, volts, ph } => match register.level() {
            1 => locale.fill(
                "event.acid-metal-cell-voltage.lv1",
                "The zinc and copper in acid offer about {volts} V — electrons would flow from zinc at {anode} to the copper surface at {cathode}. This is a voltmeter estimate, not a promise about how much current a lemon can deliver.",
                &[("volts", &locale.number(format!("{volts:.2}"))), ("anode", &anode.to_string()), ("cathode", &cathode.to_string())],
            ),
            _ => locale.fill(
                "event.acid-metal-cell-voltage.lv2",
                "Zn | Zn²⁺(unit-activity estimate) ‖ H⁺(pH {ph}) | H₂ on Cu: E ≈ {volts} V open-circuit; zinc is the anode at {anode}, copper is the inert hydrogen-evolution surface at {cathode}. The zinc-ion activity was not measured, so this is a bounded teaching estimate; internal resistance, current, power and lifetime are not modeled",
                &[("volts", &locale.number(format!("{volts:.3}"))), ("ph", &locale.number(format!("{ph:.2}"))), ("anode", &anode.to_string()), ("cathode", &cathode.to_string())],
            ),
        },
        Event::NoCell { a, b, why } => match register.level() {
            // KID-21: say what a half-cell is, since that is the thing the
            // learner is missing. A beaker of acid with a metal in it is not
            // one; a metal standing in a solution of its *own* ion is.
            1 => locale.fill(
                "event.no-cell.lv1",
                "The voltmeter between {a} and {b} reads nothing — one of them isn't a proper half-cell yet. Each side needs a metal standing in a solution of its own ion: zinc in zinc sulfate, copper in copper sulfate.",
                &[("a", &a.to_string()), ("b", &b.to_string())],
            ),
            2 => locale.fill(
                "event.no-cell.lv2",
                "{a}–{b}: no cell — {why}",
                &[("a", &a.to_string()), ("b", &b.to_string()), ("why", &why.to_string())],
            ),
            _ => locale.fill(
                "event.no-cell.lv3",
                "{a}–{b}: no cell: {why}",
                &[
                    ("a", &a.to_string()),
                    ("b", &b.to_string()),
                    ("why", &why.to_string()),
                ],
            ),
        },
        Event::HazardWarning {
            severity,
            hazard,
            real_world,
            ..
        } => {
            let severity_text = severity_name(locale, severity);
            match register.level() {
            1 => locale.fill(
                "event.hazard-warning.lv1",
                "⚠️  STOP AND READ: {hazard}. {real_world} NEVER try this outside the virtual lab — here, we can watch what happens safely.",
                &[("hazard", &hazard.to_string()), ("real_world", &real_world.to_string())],
            ),
            2 => locale.fill(
                "event.hazard-warning.lv2",
                "⚠ HAZARD ({severity}): {hazard} — {real_world} Safe only because this lab is virtual.",
                &[("severity", &severity_text), ("hazard", &hazard.to_string()), ("real_world", &real_world.to_string())],
            ),
            _ => locale.fill(
                "event.hazard-warning.lv3",
                "HAZARD [{severity}] (L0): {hazard}; {real_world}",
                &[
                    ("severity", &severity_text),
                    ("hazard", &hazard.to_string()),
                    ("real_world", &real_world.to_string()),
                ],
            ),
            }
        }
        Event::SafetyVeto { reason } => match register.level() {
            1 => locale.fill(
                "event.safety-veto.lv1",
                "The lab won't do that: {reason}",
                &[("reason", &reason.to_string())],
            ),
            _ => locale.fill(
                "event.safety-veto.lv3",
                "SAFETY VETO (L0): {reason}",
                &[("reason", &reason.to_string())],
            ),
        },
        // BRD-002: the cabinet speaks. Stocking is quiet bookkeeping at
        // lv1 — a learner who just filled a bottle does not need the
        // number read back — and exact at lv3, where the ledger matters.
        Event::ShelfStocked { key, amount, unit } => match register.level() {
            1 => locale.fill(
                "event.shelf-stocked.lv1",
                "There is now {amount} {unit} of {key} on the shelf.",
                &[("amount", &locale.number(format!("{amount:.4}"))), ("unit", unit.label()), ("key", &key.to_string())],
            ),
            2 => locale.fill(
                "event.shelf-stocked.lv2",
                "shelf: {key} stocked at {amount} {unit}",
                &[("key", &key.to_string()), ("amount", &locale.number(format!("{amount:.4}"))), ("unit", unit.label())],
            ),
            _ => locale.fill(
                "event.shelf-stocked.lv3",
                "SHELF STOCK: {key} = {amount} {unit}",
                &[("key", &key.to_string()), ("amount", &locale.number(format!("{amount:.6}"))), ("unit", unit.label())],
            ),
        },
        // The refusal names both numbers at every level. "There isn't
        // enough" without saying how much is left is the kind of honesty
        // that still leaves the reader stuck.
        Event::StockExhausted {
            key,
            requested,
            remaining,
            unit,
        } => match register.level() {
            1 => locale.fill(
                "event.stock-exhausted.lv1",
                "There isn't enough {key} left — the bottle holds {remaining} {unit} and that needed {requested} {unit}. Nothing was poured.",
                &[("key", &key.to_string()), ("remaining", &locale.number(format!("{remaining:.4}"))), ("unit", unit.label()), ("requested", &locale.number(format!("{requested:.4}")))],
            ),
            2 => locale.fill(
                "event.stock-exhausted.lv2",
                "shelf: not enough {key} — {remaining} {unit} left, {requested} {unit} asked for; nothing was taken",
                &[("key", &key.to_string()), ("remaining", &locale.number(format!("{remaining:.4}"))), ("unit", unit.label()), ("requested", &locale.number(format!("{requested:.4}")))],
            ),
            _ => locale.fill(
                "event.stock-exhausted.lv3",
                "STOCK REFUSED: {key} remaining {remaining} {unit} < requested {requested} {unit}; bench unchanged",
                &[("key", &key.to_string()), ("remaining", &locale.number(format!("{remaining:.6}"))), ("unit", unit.label()), ("requested", &locale.number(format!("{requested:.6}")))],
            ),
        },
        Event::ReactionOccurred { vessel, equation } => match register.level() {
            1 => locale.fill(
                "event.reaction-occurred.lv1",
                "The mixture in {vessel} changes — something new is forming!",
                &[("vessel", &vessel.to_string())],
            ),
            // The equation itself is notation and stays; the line it
            // sits on is a sentence, and French puts a space before the
            // colon it was printing tight.
            _ => locale.fill(
                "event.reaction-occurred.lv2",
                "{vessel}: {equation}",
                &[("vessel", &vessel.to_string()), ("equation", equation)],
            ),
        },
        _ => unreachable!(),
    }
}
