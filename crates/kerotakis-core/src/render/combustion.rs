use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::Ignited {
            vessel,
            flame,
            energy_j,
        } => match register.level() {
            1 => match flame {
                Some(colour) => {
                    // The flame colour is the observation. It goes through
                    // the same table the flame test uses, or the German
                    // sentence ends in an English word.
                    let colour = locale
                        .lookup(&format!("flame.{colour}"))
                        .unwrap_or(colour.as_str());
                    locale.fill(
                        "event.ignited.lv1-catches-fire-burning",
                        "It catches fire in {vessel} — burning with {colour} light!",
                        &[("vessel", &vessel.to_string()), ("colour", colour)],
                    )
                }
                None => locale.fill(
                    "event.ignited.lv1",
                    "It catches fire in {vessel}!",
                    &[("vessel", &vessel.to_string())],
                ),
            },
            2 => {
                // Both halves of this line were composed in English and
                // then dropped into a German template, so the sentence
                // read "entzündet — orange-red flame". lv1 already routes
                // the colour through the flame table; every level does
                // now, and the noun beside it is a key of its own.
                let colour = flame
                    .as_ref()
                    .map(|colour| {
                        locale.fill(
                            "event.ignited.lv2-flame",
                            " — {colour} flame",
                            &[(
                                "colour",
                                locale
                                    .lookup(&format!("flame.{colour}"))
                                    .unwrap_or(colour.as_str()),
                            )],
                        )
                    })
                    .unwrap_or_default();
                let energy = energy_j
                    .map(|joules| {
                        locale.fill(
                            "event.ignited.lv2-energy",
                            " · {kilojoules} kJ released",
                            &[(
                                "kilojoules",
                                &locale.number(format!("{:.2}", joules / 1000.0)),
                            )],
                        )
                    })
                    .unwrap_or_default();
                locale.fill(
                    "event.ignited.lv1-ignited",
                    "{vessel}: ignited{colour}{energy}",
                    &[("vessel", &vessel.to_string()), ("colour", &colour.to_string()), ("energy", &energy.to_string())],
                )
            }
            _ => match energy_j {
                Some(joules) => locale.fill(
                    "event.ignited.lv3-ignition-source-applied",
                    "{vessel}: ignition source applied; computed reaction energy = {joules} J",
                    &[("vessel", &vessel.to_string()), ("joules", &locale.number(format!("{:.3}", joules)))],
                ),
                None => locale.fill(
                    "event.ignited.lv3",
                    "{vessel}: ignition source applied; reaction energy unavailable",
                    &[("vessel", &vessel.to_string())],
                ),
            },
        },
        Event::FlameTest {
            vessel,
            species: sid,
            colour,
            masked_by,
        } => {
            let name = species_name(locale, sid);
            // The colour is the result. A German frame around an English
            // colour loses the one word the reader needed.
            let colour = locale
                .lookup(&format!("flame.{colour}"))
                .unwrap_or(colour.as_str());
            let said = match register.level() {
                1 => locale.fill(
                    "event.flame-test.lv1",
                    "It does not catch fire — but look: it turns the flame {colour}! Every metal has its own colour, which is how you can tell them apart.",
                    &[("colour", colour)],
                ),
                2 => {
                    locale.fill(
                        "event.flame-test.lv2",
                        "{vessel}: flame test — {name} colours the flame {colour}",
                        &[("vessel", &vessel.to_string()), ("name", name), ("colour", colour)],
                    )
                }
                _ => locale.fill(
                    "event.flame-test.lv3",
                    "{vessel}: no combustion; characteristic emission of {name} ({colour})",
                    &[("vessel", &vessel.to_string()), ("name", name), ("colour", colour)],
                ),
            };
            // AN-002: sodium's yellow outshines potassium's lilac, so a
            // mixture's K line is reported AND said to be hidden.
            match masked_by {
                Some(by) => {
                    let masked = locale.fill(
                        "event.flame-test.masked",
                        "{colour} of {name} is masked to the eye by the yellow of {by}; a cobalt-blue glass filters the yellow out",
                        &[("colour", colour), ("name", name), ("by", species_name(locale, by))],
                    );
                    format!("{said} — {masked}")
                }
                None => said,
            }
        }
        // The absence, told apart. "Nothing happens, not everything
        // burns" was the whole vocabulary this event had, and it is only
        // true of one of the four things that can have happened: said
        // over a smothered candle it is a lie about candle wax, and said
        // over warm diesel it throws away the number — the gap — that is
        // the actual answer. The reason picks the sentence; the fields
        // put the quantity in it.
        Event::DidNotIgnite {
            vessel,
            reason,
            fuel,
            oxygen_fraction,
            gap_k,
            ..
        } => {
            use crate::ops::DidNotIgniteReason as Why;
            let name = fuel.as_ref().map(|f| species_name(locale, f));
            let percent =
                locale.number(format!("{:.0}", oxygen_fraction.unwrap_or(0.0) * 100.0));
            let gap = locale.number(format!("{:.0}", gap_k.unwrap_or(0.0)));
            match (register.level(), reason) {
                (_, Why::SugarBarrier) => locale.fill(
                    "event.did-not-ignite.sugar-barrier",
                    "The match did not light the sugar crystals in {vessel}. Their heat of combustion describes the energy released if they burn.",
                    &[("vessel", &vessel.to_string())],
                ),
                (1, Why::NoFuel) => locale.fill(
                    "event.did-not-ignite.lv1-no-fuel",
                    "You hold the flame to {vessel} — and nothing happens. There is nothing in there that burns.",
                    &[("vessel", &vessel.to_string())],
                ),
                (1, Why::NoOxygen) => locale.fill(
                    "event.did-not-ignite.lv1-no-oxygen",
                    "You hold the flame to {vessel} — and nothing happens. The {name} is still there; the air around it is not. A flame needs oxygen, and this one has none.",
                    &[("vessel", &vessel.to_string()), ("name", name.unwrap_or_default())],
                ),
                (1, Why::BelowAutoignition) => locale.fill(
                    "event.did-not-ignite.lv1-below-autoignition",
                    "You hold the flame to {vessel} — and nothing catches. The {name} is warm, but still {gap} degrees short of the temperature it burns at.",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (1, Why::BelowFlashPoint) => locale.fill(
                    "event.did-not-ignite.lv1-below-flash-point",
                    "You hold the flame to {vessel} — and nothing catches. The {name} gives off too little vapour while it is this cool; it would light about {gap} degrees warmer.",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (1, Why::NotModelled) => locale.fill(
                    "event.did-not-ignite.lv1",
                    "You hold the flame to {vessel} — and nothing happens. Not everything burns.",
                    &[("vessel", &vessel.to_string())],
                ),
                (2, Why::BelowFlashPoint) => locale.fill(
                    "event.did-not-ignite.lv2-below-flash-point",
                    "{vessel}: nothing ignited — {name} is {gap} K below its flash point here",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (1, Why::VapourTooThin) if gap_k.is_some() => locale.fill(
                    "event.did-not-ignite.lv1-vapour-too-thin",
                    "You hold the flame to {vessel} — and nothing catches. There is so much water with the {name} that too little of its vapour comes off. It would have to be about {gap} degrees warmer.",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (1, Why::VapourTooThin) => locale.fill(
                    "event.did-not-ignite.lv1-too-dilute",
                    "You hold the flame to {vessel} — and nothing catches. There is far too much water with the {name}.",
                    &[("vessel", &vessel.to_string()), ("name", name.unwrap_or_default())],
                ),
                (_, Why::VapourTooThin) if gap_k.is_some() => locale.fill(
                    "event.did-not-ignite.lv2-vapour-too-thin",
                    "{vessel}: nothing ignited — diluted with water, {name} gives off too little vapour to burn; its flash point is about {gap} K higher",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (_, Why::VapourTooThin) => locale.fill(
                    "event.did-not-ignite.lv2-too-dilute",
                    "{vessel}: nothing ignited — {name} is so diluted that its vapour stays too thin to burn right up to the boil",
                    &[("vessel", &vessel.to_string()), ("name", name.unwrap_or_default())],
                ),
                (1, Why::SurfaceOnly) => locale.fill(
                    "event.did-not-ignite.lv1-surface-only",
                    "You hold the flame to {vessel}. The {name} gets hot and its surface may darken, but it does not burn.",
                    &[("vessel", &vessel.to_string()), ("name", name.unwrap_or_default())],
                ),
                (_, Why::SurfaceOnly) => locale.fill(
                    "event.did-not-ignite.lv2-surface-only",
                    "{vessel}: nothing ignited — {name} at most tarnishes in a flame: a thin oxide skin gives too little heat to keep the metal burning. The skin itself is not booked",
                    &[("vessel", &vessel.to_string()), ("name", name.unwrap_or_default())],
                ),
                (2, Why::NoFuel) => locale.fill(
                    "event.did-not-ignite.lv2-no-fuel",
                    "{vessel}: nothing ignited — nothing present is a fuel",
                    &[("vessel", &vessel.to_string())],
                ),
                (2, Why::NoOxygen) => locale.fill(
                    "event.did-not-ignite.lv2-no-oxygen",
                    "{vessel}: nothing ignited — {name} is there, but the gas is only {percent}% oxygen",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("percent", &percent),
                    ],
                ),
                (2, Why::BelowAutoignition) => locale.fill(
                    "event.did-not-ignite.lv2-below-autoignition",
                    "{vessel}: nothing ignited — {name} is {gap} K below the temperature it lights at",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (_, Why::BelowFlashPoint) => locale.fill(
                    "event.did-not-ignite.lv3-below-flash-point",
                    "{vessel}: nothing ignited; the vapour over {name} is below its lower flammable limit, {gap} K short of the flash point of this mixture",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (_, Why::NoFuel) => locale.fill(
                    "event.did-not-ignite.lv3-no-fuel",
                    "{vessel}: nothing ignited; no species present carries an autoignition temperature",
                    &[("vessel", &vessel.to_string())],
                ),
                (_, Why::NoOxygen) => locale.fill(
                    "event.did-not-ignite.lv3-no-oxygen",
                    "{vessel}: nothing ignited; {name} present at oxygen fraction {percent}%, below the limiting fraction",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("percent", &percent),
                    ],
                ),
                (_, Why::BelowAutoignition) => locale.fill(
                    "event.did-not-ignite.lv3-below-autoignition",
                    "{vessel}: nothing ignited; {name} {gap} K below its autoignition temperature",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", name.unwrap_or_default()),
                        ("gap", &gap),
                    ],
                ),
                (_, Why::NotModelled) => locale.fill(
                    "event.did-not-ignite.lv3",
                    "{vessel}: nothing ignited",
                    &[("vessel", &vessel.to_string())],
                ),
            }
        }
        Event::FlameStarved {
            vessel,
            fuel,
            burned,
            oxygen_fraction,
        } => {
            let name = species_name(locale, fuel);
            let percent = locale.number(format!("{:.0}", oxygen_fraction * 100.0));
            // Nothing burned at all is a different story from a flame
            // that ran itself out, and the learner is doing a different
            // experiment in each case: one smothered the flame before it
            // started, the other watched it use the jar up.
            let never_caught = burned.0 <= crate::OBSERVABLE_MOLES;
            match (register.level(), never_caught) {
                (1, true) => locale.fill(
                    "event.flame-starved.lv1-never-caught",
                    "The flame will not take hold in {vessel} at all. There IS oxygen in there — but not enough of it, because something else has taken up the room.",
                    &[("vessel", &vessel.to_string())],
                ),
                (1, false) => locale.fill(
                    "event.flame-starved.lv1",
                    "The flame in {vessel} shrinks and goes out — and there is still air in there, and still something left to burn. A flame needs air that is RICH in oxygen; a little is not enough.",
                    &[("vessel", &vessel.to_string())],
                ),
                (2, true) => locale.fill(
                    "event.flame-starved.lv2-never-caught",
                    "{vessel}: the {name} never caught — only {percent}% of the gas is oxygen, and a flame needs about 16%",
                    &[("vessel", &vessel.to_string()), ("name", name), ("percent", &percent)],
                ),
                (2, false) => locale.fill(
                    "event.flame-starved.lv2",
                    "{vessel}: the {name} stopped burning with {percent}% oxygen still in the gas — a flame goes out long before the last of it is used up",
                    &[("vessel", &vessel.to_string()), ("name", name), ("percent", &percent)],
                ),
                _ => locale.fill(
                    "event.flame-starved.lv3",
                    "{vessel}: flame starved — {burned} mol {name} burned, oxygen mole fraction {fraction}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("burned", &locale.number(format!("{:.6}", burned.0))), ("fraction", &locale.number(format!("{oxygen_fraction:.3}")))],
                ),
            }
        }
        Event::BubbleRide {
            vessel,
            object,
            object_density_g_per_ml,
            liquid_density_g_per_ml,
            lift_gas_fraction,
        } => {
            let percent = locale.number(format!("{:.0}", lift_gas_fraction * 100.0));
            // A rider that needs no gas is not dancing, it is floating,
            // and saying "it rises when the bubbles gather" about
            // something already at the top would be a false observation.
            let floats = *lift_gas_fraction <= 0.0;
            match (register.level(), floats) {
                (1, true) => locale.fill(
                    "event.bubble-ride.lv1-floats",
                    "The {object} in {vessel} does not sink at all — this liquid is heavier than it is, so it simply floats, bubbles or no bubbles.",
                    &[("vessel", &vessel.to_string()), ("object", object)],
                ),
                (1, false) => locale.fill(
                    "event.bubble-ride.lv1",
                    "Bubbles gather on the {object} in {vessel}. It is heavier than the liquid, so it sits at the bottom — until the bubbles clinging to it are worth about {percent} of its own size, and up it goes. At the top they pop, and down it comes again.",
                    &[("vessel", &vessel.to_string()), ("object", object), ("percent", &format!("{percent}%"))],
                ),
                (2, true) => locale.fill(
                    "event.bubble-ride.lv2-floats",
                    "{vessel}: the {object} floats unaided — {density} g/mL against a liquid at {liquid} g/mL",
                    &[("vessel", &vessel.to_string()), ("object", object), ("density", &locale.number(format!("{object_density_g_per_ml:.2}"))), ("liquid", &locale.number(format!("{liquid_density_g_per_ml:.2}")))],
                ),
                (2, false) => locale.fill(
                    "event.bubble-ride.lv2",
                    "{vessel}: the {object} sinks at {density} g/mL in a liquid at {liquid} g/mL, and attached bubbles worth {percent}% of its own volume would lift it",
                    &[("vessel", &vessel.to_string()), ("object", object), ("density", &locale.number(format!("{object_density_g_per_ml:.2}"))), ("liquid", &locale.number(format!("{liquid_density_g_per_ml:.2}"))), ("percent", &percent)],
                ),
                _ => locale.fill(
                    "event.bubble-ride.lv3",
                    "{vessel}: bubble-riding — object {density} g/mL, liquid {liquid} g/mL, lift at attached gas fraction {fraction}; no period, bubble size or nucleation-site count is modelled",
                    &[("vessel", &vessel.to_string()), ("density", &locale.number(format!("{object_density_g_per_ml:.3}"))), ("liquid", &locale.number(format!("{liquid_density_g_per_ml:.3}"))), ("fraction", &locale.number(format!("{lift_gas_fraction:.3}")))],
                ),
            }
        }
        // The temperature is the same number either way; what changes is
        // whose temperature it is. A burn that consumed everything leaves
        // an EMPTY vessel, and "thermal equilibrium at 2496 °C" over an
        // empty beaker reads as a claim about the glass. It is a claim
        // about the flame that has just left it.
        Event::ThermalEquilibrium {
            vessel,
            temperature,
            reaction_energy_j: _,
            holds_nothing,
            provenance,
        } => match (register.level(), *holds_nothing) {
            (1, false) => locale.fill(
                "event.thermal-equilibrium.lv1",
                "Everything in {vessel} settles into what it wants to be at this heat.",
                &[("vessel", &vessel.to_string())],
            ),
            (1, true) => locale.fill(
                "event.thermal-equilibrium.lv1-empty",
                "{vessel} holds nothing now — all of it went up as hot gas. That temperature belongs to the flame, not to the empty glass, and the glass is already cooling.",
                &[("vessel", &vessel.to_string())],
            ),
            (2, false) => locale.fill(
                "event.thermal-equilibrium.lv2",
                "{vessel}: thermal equilibrium at {temperature} °C",
                &[("vessel", &vessel.to_string()), ("temperature", &locale.number(format!("{:.0}", temperature.to_celsius())))],
            ),
            (2, true) => locale.fill(
                "event.thermal-equilibrium.lv2-empty",
                "{vessel}: nothing left in the vessel; {temperature} °C is the flame's temperature, which is the exhaust's",
                &[("vessel", &vessel.to_string()), ("temperature", &locale.number(format!("{:.0}", temperature.to_celsius())))],
            ),
            (_, false) => locale.fill(
                "event.thermal-equilibrium.lv3",
                "{vessel}: Gibbs minimum at {temperature} K · {provenance} · {provenance2}",
                &[("vessel", &vessel.to_string()), ("temperature", &locale.number(format!("{:.2}", temperature.0))), ("provenance", &provenance.dataset_in(locale)), ("provenance2", &provenance.model_in(locale))],
            ),
            (_, true) => locale.fill(
                "event.thermal-equilibrium.lv3-empty",
                "{vessel}: Gibbs minimum at {temperature} K, adiabatic flame over an empty vessel · {provenance} · {provenance2}",
                &[("vessel", &vessel.to_string()), ("temperature", &locale.number(format!("{:.2}", temperature.0))), ("provenance", &provenance.dataset_in(locale)), ("provenance2", &provenance.model_in(locale))],
            ),
        },
        _ => unreachable!(),
    }
}
