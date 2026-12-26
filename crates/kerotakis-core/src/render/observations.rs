use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        // The census renders itself, and has since EXP-?? — the CLI was
        // calling `Census::render` directly because there was no event to
        // carry it. Now that there is, the picture reaches every host
        // through the ordinary event stream, and the sealed-unknown mask
        // applies to it like any other rendered line.
        Event::ParticlesCounted { vessel, census } => {
            // The drawing itself already answers to the register; only the
            // sentence introducing it changes. lv2 keeps the CLI's existing
            // wording verbatim, because that is the line the REPL prints
            // and `quest.rs` splits its output on.
            let drawing = census.render(register, locale).to_string();
            let id = vessel.to_string();
            let args = [("vessel", id.as_str()), ("drawing", drawing.as_str())];
            match register.level() {
                1 => locale.fill(
                    "event.particles-counted.lv1",
                    "What the particles in {vessel} are doing:\n{drawing}",
                    &args,
                ),
                _ => locale.fill(
                    "event.particles-counted.lv2",
                    "{vessel} — what the particles are doing:\n{drawing}",
                    &args,
                ),
            }
        }
        Event::Smelled { vessel, notes } => {
            if notes.is_empty() {
                match register.level() {
                    1 => locale.fill(
                        "event.smelled.lv1",
                        "You waft the air from {vessel} toward your nose — nothing you can pick out.",
                        &[("vessel", &vessel.to_string())],
                    ),
                    2 => locale.fill(
                        "event.smelled.lv2",
                        "{vessel}: no odour a careful waft detects",
                        &[("vessel", &vessel.to_string())],
                    ),
                    _ => locale.fill(
                        "event.smelled.lv3-none",
                        "{vessel}: no curated odour among the volatile species — and 'odourless' is itself data: CO2 and CO teach why a nose is not a gas detector",
                        &[("vessel", &vessel.to_string())],
                    ),
                }
            } else {
                let list: Vec<String> = notes
                    .iter()
                    .map(|(sp, d)| {
                        let name = species_name(locale, sp);
                        locale.fill(
                            "event.smelled.lv3-species",
                            "{name}: {d}",
                            &[("name", name), ("d", d)],
                        )
                    })
                    .collect();
                match register.level() {
                    1 => locale.fill(
                        "event.smelled.lv1-you-waft-air",
                        "You waft the air from {vessel} toward your nose — {list}.",
                        &[("vessel", &vessel.to_string()), ("list", &list.join("; ").to_string())],
                    ),
                    2 => locale.fill(
                        "event.smelled.lv2-wafted",
                        "{vessel}: wafted — {list}",
                        &[("vessel", &vessel.to_string()), ("list", &list.join("; "))],
                    ),
                    _ => locale.fill(
                        "event.smelled.lv3",
                        "{vessel}: waft (taught technique — never a direct huff): {list}. Odour words are editorial curation in the qualitative-analysis register",
                        &[("vessel", &vessel.to_string()), ("list", &list.join("; ").to_string())],
                    ),
                }
            }
        }
        Event::Tasted { vessel, notes } => {
            let list: Vec<String> = notes
                .iter()
                .map(|key| crate::sensory::note_text(key, locale))
                .filter(|text| !text.is_empty())
                .collect();
            if list.is_empty() {
                match register.level() {
                    1 => locale.fill(
                        "event.tasted.lv1-none",
                        "You cautiously taste {vessel} — nothing the taste channel can report.",
                        &[("vessel", &vessel.to_string())],
                    ),
                    _ => locale.fill(
                        "event.tasted.lv2-none",
                        "{vessel}: no bounded taste reading for this mixture",
                        &[("vessel", &vessel.to_string())],
                    ),
                }
            } else {
                let joined = list.join("; ");
                match register.level() {
                    1 => locale.fill(
                        "event.tasted.lv1",
                        "You cautiously taste {vessel} — {list}.",
                        &[("vessel", &vessel.to_string()), ("list", &joined)],
                    ),
                    2 => locale.fill(
                        "event.tasted.lv2",
                        "{vessel}: tasted — {list}",
                        &[("vessel", &vessel.to_string()), ("list", &joined)],
                    ),
                    _ => locale.fill(
                        "event.tasted.lv3",
                        "{vessel}: taste channel (bounded classroom teaching observation, not a flavour assay or human-safety claim): {list}.",
                        &[("vessel", &vessel.to_string()), ("list", &joined)],
                    ),
                }
            }
        }
        Event::Felt { vessel, notes } => {
            let list: Vec<String> = notes
                .iter()
                .map(|key| crate::sensory::note_text(key, locale))
                .filter(|text| !text.is_empty())
                .collect();
            if list.is_empty() {
                match register.level() {
                    1 => locale.fill(
                        "event.felt.lv1-none",
                        "You rub a drop of {vessel} between your fingers — no tactile reading.",
                        &[("vessel", &vessel.to_string())],
                    ),
                    _ => locale.fill(
                        "event.felt.lv2-none",
                        "{vessel}: no bounded tactile reading for this liquid",
                        &[("vessel", &vessel.to_string())],
                    ),
                }
            } else {
                let joined = list.join("; ");
                match register.level() {
                    1 => locale.fill(
                        "event.felt.lv1",
                        "You rub {vessel} between your fingers — {list}.",
                        &[("vessel", &vessel.to_string()), ("list", &joined)],
                    ),
                    2 => locale.fill(
                        "event.felt.lv2",
                        "{vessel}: skin rub test — {list}",
                        &[("vessel", &vessel.to_string()), ("list", &joined)],
                    ),
                    _ => locale.fill(
                        "event.felt.lv3",
                        "{vessel}: tactile rub-test channel (bounded classroom teaching observation over aqueous alkaline state, not a measured skin sensation): {list}.",
                        &[("vessel", &vessel.to_string()), ("list", &joined)],
                    ),
                }
            }
        }
        Event::GasTested { vessel, test, positive, notes } => match register.level() {
            1 => {
                if *positive {
                    locale.fill(
                        "event.gas-tested.lv1-positive",
                        "The {test} on {vessel} is positive!",
                        &[("test", &test.to_string()), ("vessel", &vessel.to_string())],
                    )
                } else {
                    locale.fill(
                        "event.gas-tested.lv1-shows-nothing",
                        "The {test} on {vessel} shows nothing.",
                        &[("test", &test.to_string()), ("vessel", &vessel.to_string())],
                    )
                }
            }
            2 => locale.fill(
                "event.gas-tested.lv2",
                "{vessel}: {test} — {outcome}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("test", &test.to_string()),
                    // The verdict word is chosen by a branch, so it goes
                    // through the catalogue rather than being an English
                    // literal dropped into a German sentence.
                    (
                        "outcome",
                        locale.t(
                            if *positive { "test.positive" } else { "test.negative" },
                            if *positive { "positive" } else { "negative" },
                        ),
                    ),
                ],
            ),
            // lv3 had no key, so the one line that carries the gas
            // test's own notes was the line no language could reach.
            _ => locale.fill(
                "event.gas-tested.lv3",
                "{vessel}: {test}: {notes}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("test", &test.to_string()),
                    ("notes", notes),
                ],
            ),
        },
        Event::Burst { vessel, at_pa, rating_pa } => match register.level() {
            1 => locale.fill(
                "event.burst.lv1",
                "BANG — the sealed {vessel} could not hold the pressure and let go!",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.burst.lv2",
                "{vessel}: BURST at {at_pa} kPa (glass rating ~{rating_pa} kPa) — seal gone, gases vented",
                &[("vessel", &vessel.to_string()), ("at_pa", &locale.number(format!("{:.0}", at_pa / 1000.0))), ("rating_pa", &locale.number(format!("{:.0}", rating_pa / 1000.0)))],
            ),
            _ => locale.fill(
                "event.burst.lv3",
                "{vessel}: sealed headspace exceeded the teaching burst constant ({at_pa} Pa > {rating_pa} Pa); the seal failed, the headspace is open, every gas vented as events, and the ledger is exact through the failure. The constant is editorial — the model's claim is that sealed vessels HAVE limits, not a certification of any flask",
                &[("vessel", &vessel.to_string()), ("at_pa", &locale.number(format!("{:.3e}", at_pa))), ("rating_pa", &locale.number(format!("{:.3e}", rating_pa)))],
            ),
        },
        Event::HeatOfMixing { vessel, joules } => match register.level() {
            1 => {
                if *joules > 0.0 {
                    locale.fill(
                        "event.heat-of-mixing.lv1-liquids-mingle-glass-1",
                        "As the liquids mingle in {vessel}, the glass grows a little warm.",
                        &[("vessel", &vessel.to_string())],
                    )
                } else {
                    locale.fill(
                        "event.heat-of-mixing.lv1-liquids-mingle-glass-2",
                        "As the liquids mingle in {vessel}, the glass grows a little cool.",
                        &[("vessel", &vessel.to_string())],
                    )
                }
            }
            2 => {
                // "released" and "absorbed" were English words chosen
                // by a condition and dropped into an English sentence.
                // Two keys instead, so German writes both in full.
                let key = if *joules > 0.0 {
                    "event.heat-of-mixing.lv2-released"
                } else {
                    "event.heat-of-mixing.lv2-absorbed"
                };
                let en = if *joules > 0.0 {
                    "{vessel}: heat of mixing released {joules} J"
                } else {
                    "{vessel}: heat of mixing absorbed {joules} J"
                };
                locale.fill(
                    key,
                    en,
                    &[
                        ("vessel", &vessel.to_string()),
                        ("joules", &locale.number(format!("{:.1}", joules.abs()))),
                    ],
                )
            }
            _ => locale.fill(
                "event.heat-of-mixing.lv3",
                "{vessel}: q_mix = {joules} J from ΔHᴱ (UNIFAC Gibbs–Helmholtz, verified-pair allowlist; state-function bookkeeping, so the pour path cannot change the answer). Boundary: VLE-fitted parameters make hᴱ magnitude-class, and unverified pairs are withheld, not guessed",
                &[("vessel", &vessel.to_string()), ("joules", &locale.number(format!("{joules:+.3}")))],
            ),
        },
        Event::NuclideSpiked { vessel, nuclide, moles, activity_bq } => match register.level() {
            1 => locale.fill(
                "event.nuclide-spiked.lv1",
                "A tiny radioactive sample of {nuclide} goes into {vessel} — the counter near it starts clicking.",
                &[("nuclide", &nuclide.to_string()), ("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.nuclide-spiked.lv2",
                "{vessel}: spiked with {moles} mol {nuclide} — initial activity {activity_bq} Bq",
                &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.3e}", moles.0))), ("nuclide", &nuclide.to_string()), ("activity_bq", &locale.number(format!("{:.3e}", activity_bq)))],
            ),
            _ => locale.fill(
                "event.nuclide-spiked.lv3",
                "{vessel}: {nuclide} tracer, {moles} mol, A₀ = {activity_bq} Bq (λN, NUBASE2020 half-life). Boundary: tracer-scale, chemically inert in this model; ionising-radiation practice is real-world, not simulated",
                &[("vessel", &vessel.to_string()), ("nuclide", &nuclide.to_string()), ("moles", &locale.number(format!("{:.6e}", moles.0))), ("activity_bq", &locale.number(format!("{:.6e}", activity_bq)))],
            ),
        },
        Event::Decayed { vessel, parent, daughter, mode, moles, half_life_s, equation } => match register.level() {
            1 => locale.fill(
                "event.decayed.lv1",
                "Inside {vessel}, some of the {parent} quietly turned into {daughter} while you waited.",
                &[("vessel", &vessel.to_string()), ("parent", &parent.to_string()), ("daughter", &daughter.to_string())],
            ),
            2 => locale.fill(
                "event.decayed.lv2",
                "{vessel}: {equation} — {moles} mol decayed ({mode}, t½ = {half_life_s} s)",
                &[("vessel", &vessel.to_string()), ("equation", &equation.to_string()), ("moles", &locale.number(format!("{:.3e}", moles.0))), ("mode", &mode.to_string()), ("half_life_s", &locale.number(format!("{:.3e}", half_life_s)))],
            ),
            _ => locale.fill(
                "event.decayed.lv3",
                "{vessel}: {equation}; {moles} mol transmuted. Elements do NOT conserve across this event — nucleons do (α parcels keep their He-4 in the ledger), charge bookkeeping notes the departing β/ν, and the mass defect is a stated model boundary",
                &[("vessel", &vessel.to_string()), ("equation", &equation.to_string()), ("moles", &locale.number(format!("{:.6e}", moles.0)))],
            ),
        },
        _ => unreachable!(),
    }
}
