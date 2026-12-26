use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::ObjectSpillBoundary { vessel, object_count } => locale.fill(
            "event.object-spill-boundary.lv1",
            "{vessel}: {count} coherent object(s) remain in the vessel; this spill model moves bulk phases only",
            &[("vessel", &vessel.to_string()), ("count", &object_count.to_string())],
        ),
        Event::OsmosisChanged { vessel, material, water_moles, mass_change_g } => locale.fill(
            "event.osmosis-changed.lv1",
            "{vessel}: {material} exchanged {water} mol water ({mass} g)",
            &[("vessel", &vessel.to_string()), ("material", &material_name(locale, material)), ("water", &locale.number(format!("{water_moles:.6}"))), ("mass", &locale.number(format!("{mass_change_g:+.3}")))],
        ),
        Event::BrowningChanged { vessel, material, browned_fraction } => locale.fill(
            "event.browning-changed.lv1",
            "{vessel}: {material} surface is {percent}% browned",
            &[("vessel", &vessel.to_string()), ("material", &material_name(locale, material)), ("percent", &locale.number(format!("{:.0}", browned_fraction * 100.0)))],
        ),
        Event::SoapScumFormed { vessel, aggregate_mass_g, divalent_ion_moles } => locale.fill(
            "event.soap-scum-formed.lv1",
            "{vessel}: {mass} g soap-scum aggregate formed from {moles} mol Ca/Mg",
            &[("vessel", &vessel.to_string()), ("mass", &locale.number(format!("{aggregate_mass_g:.3}"))), ("moles", &locale.number(format!("{divalent_ion_moles:.6}")))],
        ),
        Event::LemonPaperMarked { vessel, lemon_amount_g, paper_amount_g } => locale.fill(
            "event.lemon-paper-marked.lv1",
            "{vessel}: {lemon_amount_g} g lemon juice marks {paper_amount_g} g paper; the mark is still wet",
            &[("vessel", &vessel.to_string()), ("lemon_amount_g", &locale.number(format!("{lemon_amount_g:.2}"))), ("paper_amount_g", &locale.number(format!("{paper_amount_g:.2}")))],
        ),
        Event::LemonPaperDried { vessel } => locale.fill("event.lemon-paper-dried.lv1", "{vessel}: the lemon mark is dry and still faint", &[("vessel", &vessel.to_string())]),
        Event::LemonPaperBrowned { vessel, browned_fraction, temperature_k } => locale.fill(
            "event.lemon-paper-browned.lv1", "{vessel}: the dry lemon mark is {percent}% brown at {temperature_k} K",
            &[("vessel", &vessel.to_string()), ("percent", &locale.number(format!("{:.0}", browned_fraction * 100.0))), ("temperature_k", &locale.number(format!("{temperature_k:.1}")))],
        ),
        Event::GasProduced {
            vessel,
            species,
            moles,
            rate_moles_per_second,
            ..
        } => match register.level() {
            1 => locale.fill(
                "event.gas-produced.lv1",
                "{vessel}: {species} bubbles are being made.",
                &[("vessel", &vessel.to_string()), ("species", &species.to_string())],
            ),
            _ => locale.fill(
                "event.gas-produced.lv3",
                "{vessel}: {moles} mol {species} produced ({rate} mol/s)",
                &[
                    ("vessel", &vessel.to_string()),
                    ("moles", &locale.number(format!("{:.6}", moles.0))),
                    ("species", &species.to_string()),
                    ("rate", &locale.number(format!("{rate_moles_per_second:.3e}"))),
                ],
            ),
        },
        Event::Fermented {
            vessel,
            sucrose_moles,
            ethanol_moles,
            carbon_dioxide_moles,
            active_yeast_grams,
            seconds,
        } => match register.level() {
            1 => locale.fill(
                "event.fermented.lv1",
                "Yeast feeds on sugar in {vessel}, making alcohol and carbon-dioxide bubbles.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.fermented.lv3",
                "{vessel}: yeast fermented {sucrose} mol sucrose in {seconds} s → {ethanol} mol ethanol + {co2} mol CO2 ({yeast} g effective yeast)",
                &[
                    ("vessel", &vessel.to_string()),
                    ("sucrose", &locale.number(format!("{:.6}", sucrose_moles.0))),
                    ("seconds", &locale.number(format!("{seconds:.0}"))),
                    ("ethanol", &locale.number(format!("{:.6}", ethanol_moles.0))),
                    ("co2", &locale.number(format!("{:.6}", carbon_dioxide_moles.0))),
                    ("yeast", &locale.number(format!("{active_yeast_grams:.3}"))),
                ],
            ),
        },
        Event::EnzymeHydrolysed {
            vessel,
            family,
            material,
            substrate,
            hydrolysed_mass_g,
            converted_fraction,
            seconds,
        } => match register.level() {
            1 => locale.fill(
                "event.enzyme-hydrolysed.lv1",
                "The {family} in {vessel} is cutting up {substrate} from {material}.",
                &[
                    ("family", &enzyme_family_name(locale, family, true)),
                    ("vessel", &vessel.to_string()),
                    ("substrate", substrate),
                    ("material", &material_name(locale, material)),
                ],
            ),
            2 => locale.fill(
                "event.hydrolysed.lv2",
                "{vessel}: {family} hydrolysed {mass} of {substrate} in {seconds} s ({percent}% converted)",
                &[
                    ("vessel", &vessel.to_string()),
                    // lv1 folds the case, lv2 never did — and neither may
                    // touch a word a catalogue supplied. See
                    // `enzyme_family_name`.
                    ("family", &enzyme_family_name(locale, family, false)),
                    ("mass", &grams_amount(locale, *hydrolysed_mass_g)),
                    ("substrate", substrate),
                    ("seconds", &locale.number(format!("{seconds:.0}"))),
                    ("percent", &locale.number(format!("{:.1}", converted_fraction * 100.0))),
                ],
            ),
            _ => locale.fill(
                "event.hydrolysed.lv3",
                "{vessel}: bounded {family} activity hydrolysed {mass} g of {substrate} in {material}; {percent}% converted. Products remain in conserved unresolved material: no named product inventory is claimed.",
                &[
                    ("vessel", &vessel.to_string()),
                    ("family", &enzyme_family_name(locale, family, false)),
                    ("mass", &locale.number(format!("{hydrolysed_mass_g:.6}"))),
                    ("substrate", substrate),
                    ("material", &material_name(locale, material)),
                    ("percent", &locale.number(format!("{:.3}", converted_fraction * 100.0))),
                ],
            ),
        },
        Event::ReactionHeatReleased {
            vessel,
            reaction,
            energy_j,
        } => match register.level() {
            // The table gives endothermic rows a negative release.
            1 if *energy_j < 0.0 => locale.fill(
                "event.reaction-heat-absorbed.lv1",
                "{vessel} grows cooler as the reaction runs.",
                &[("vessel", &vessel.to_string())],
            ),
            _ if *energy_j < 0.0 => locale.fill(
                "event.reaction-heat-absorbed.lv3",
                "{vessel}: {reaction} absorbed {energy} J",
                &[
                    ("vessel", &vessel.to_string()),
                    (
                        "reaction",
                        locale
                            .lookup(&format!("kinetic-reaction.{reaction}"))
                            .unwrap_or(reaction),
                    ),
                    ("energy", &locale.number(format!("{:.2}", -energy_j))),
                ],
            ),
            1 => locale.fill(
                "event.reaction-heat-released.lv1",
                "{vessel} grows warmer as the reaction runs.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.reaction-heat-released.lv3",
                "{vessel}: {reaction} released {energy} J",
                &[
                    ("vessel", &vessel.to_string()),
                    ("reaction", locale.lookup(&format!("kinetic-reaction.{reaction}")).unwrap_or(reaction)),
                    ("energy", &locale.number(format!("{energy_j:.2}"))),
                ],
            ),
        },
        Event::FoamChanged {
            vessel,
            volume_liters,
            subsiding,
            height_cm,
            overflow_liters,
            ..
        } => match register.level() {
            1 if *subsiding => locale.fill(
                "event.foam-changed.lv1-subsiding",
                "The foam in {vessel} is settling.",
                &[("vessel", &vessel.to_string())],
            ),
            1 if *overflow_liters > 0.0 => {
                locale.fill(
                    "event.foam-changed.lv1-overflow",
                    "Foam climbs out of {vessel} and spills over the rim!",
                    &[("vessel", &vessel.to_string())],
                )
            }
            1 => locale.fill(
                "event.foam-changed.lv1",
                "Foam rises in {vessel}.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.foam-changed.lv3",
                "{vessel}: foam {volume} L, {height} cm high, overflow {overflow} L",
                &[
                    ("vessel", &vessel.to_string()),
                    ("volume", &locale.number(format!("{volume_liters:.3}"))),
                    ("height", &locale.number(format!("{height_cm:.1}"))),
                    ("overflow", &locale.number(format!("{overflow_liters:.3}"))),
                ],
            ),
        },
        Event::FoamRemoved {
            vessel,
            volume_liters,
        } => match register.level() {
            1 => locale.fill(
                "event.foam-removed.lv1",
                "The foam is removed from {vessel} with the spoon.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.foam-removed.lv3",
                "{vessel}: spoon removed {volume} L of foam from the surface",
                &[
                    ("vessel", &vessel.to_string()),
                    ("volume", &locale.number(format!("{volume_liters:.3}"))),
                ],
            ),
        },
        Event::Wiped {
            from,
            to,
            species,
            moles,
        } => match register.level() {
            1 => locale.fill(
                "event.wiped.lv1",
                "Wiping {from} onto {to} leaves dark {species} spots on the paper.",
                &[
                    ("from", &from.to_string()),
                    ("to", &to.to_string()),
                    ("species", crate::species::english_name(&species.0)),
                ],
            ),
            _ => locale.fill(
                "event.wiped.lv3",
                "{from} → {to}: wiping transfers {moles} mol {species} deposit onto the paper",
                &[
                    ("from", &from.to_string()),
                    ("to", &to.to_string()),
                    ("moles", &locale.number(format!("{:.6}", moles.0))),
                    ("species", crate::species::english_name(&species.0)),
                ],
            ),
        },
        Event::Dipped {
            vessel,
            water,
            litres,
            hiss,
        } => match register.level() {
            1 if *hiss => locale.fill(
                "event.dipped.lv1-hiss",
                "Water from {water} rises into {vessel} and hisses inside it!",
                &[("vessel", &vessel.to_string()), ("water", &water.to_string())],
            ),
            1 => locale.fill(
                "event.dipped.lv1",
                "Water from {water} rises into {vessel}.",
                &[("vessel", &vessel.to_string()), ("water", &water.to_string())],
            ),
            _ if *hiss => locale.fill(
                "event.dipped.lv3-hiss",
                "{vessel} dipped in {water}: {litres} L water driven up into the vessel with a sharp hiss; internal pressure is below the surrounding water pressure",
                &[
                    ("vessel", &vessel.to_string()),
                    ("water", &water.to_string()),
                    ("litres", &locale.number(format!("{litres:.3}"))),
                ],
            ),
            _ => locale.fill(
                "event.dipped.lv3",
                "{vessel} dipped in {water}: {litres} L water driven up into the vessel; internal pressure is below the surrounding water pressure",
                &[
                    ("vessel", &vessel.to_string()),
                    ("water", &water.to_string()),
                    ("litres", &locale.number(format!("{litres:.3}"))),
                ],
            ),
        },
        Event::SurfaceSpread {
            vessel,
            material,
            from_cleared_fraction,
            to_cleared_fraction,
            ..
        } => match register.level() {
            1 => locale.fill(
                "event.surface-spread.lv1",
                "The {material} darts away from the soap in {vessel}!",
                &[("material", &material_name(locale, material)), ("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.surface-spread.lv3",
                "{vessel}: {material} central clearing increased from {from}% to {to}%",
                &[
                    ("vessel", &vessel.to_string()),
                    ("material", &material_name(locale, material)),
                    ("from", &locale.number(format!("{:.0}", 100.0 * from_cleared_fraction))),
                    ("to", &locale.number(format!("{:.0}", 100.0 * to_cleared_fraction))),
                ],
            ),
        },
        Event::SurfaceColourSpread {
            vessel,
            from_spread_fraction,
            to_spread_fraction,
            spot_count,
        } => match register.level() {
            1 => locale.fill(
                "event.surface-colour-spread.lv1",
                "The colours race and swirl across the milk in {vessel}!",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.surface-colour-spread.lv3",
                "{vessel}: {spots} surface colour spot(s) spread from {from}% to {to}%",
                &[
                    ("vessel", &vessel.to_string()),
                    ("spots", &spot_count.to_string()),
                    ("from", &locale.number(format!("{:.0}", 100.0 * from_spread_fraction))),
                    ("to", &locale.number(format!("{:.0}", 100.0 * to_spread_fraction))),
                ],
            ),
        },
        Event::LiquidColourChanged { vessel, from, to } => {
            let word = |en: &String| {
                locale
                    .lookup(&format!("appearance.{en}"))
                    .map_or_else(|| en.clone(), |word| word.to_string())
            };
            match register.level() {
                1 => locale.fill(
                    "event.liquid-colour-changed.lv1",
                    "The liquid in {vessel} turns {to}!",
                    &[("vessel", &vessel.to_string()), ("to", &word(to))],
                ),
                _ => locale.fill(
                    "event.liquid-colour-changed.lv3",
                    "{vessel}: the liquid turns from {from} to {to}",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("from", &word(from)),
                        ("to", &word(to)),
                    ],
                ),
            }
        }
        Event::SurfaceColourMixed { vessel, spot_count } => match register.level() {
            1 => locale.fill(
                "event.surface-colour-mixed.lv1",
                "Stirring blends the surface colours through {vessel}.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.surface-colour-mixed.lv3",
                "{vessel}: homogenized {spots} surface colour spot(s)",
                &[
                    ("vessel", &vessel.to_string()),
                    ("spots", &spot_count.to_string()),
                ],
            ),
        },
        _ => unreachable!(),
    }
}
