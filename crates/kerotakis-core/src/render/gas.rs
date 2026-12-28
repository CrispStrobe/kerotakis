use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::GasEvolved {
            vessel,
            species: sid,
            moles,
        } => {
            let data = species::lookup(sid);
            let name = gas_name(locale, sid);
            let toxic = data
                .and_then(|d| d.appearance)
                .is_some_and(|a| a.contains("toxic"));
            match register.level() {
                1 => {
                    if toxic {
                        locale.fill(
                            "event.gas-evolved.lv1-toxic",
                            "A gas rises out of {vessel} — this one is poisonous. In a real room you would have to leave NOW.",
                            &[("vessel", &vessel.to_string())],
                        )
                    } else if matches!(sid.0.as_str(), "NH3" | "HCl" | "HBr") {
                        // Water holds hundreds of its own volumes of these:
                        // they leave from the surface, they do not fizz.
                        locale.fill(
                            "event.gas-evolved.lv1-from-the-surface",
                            "{gas} gas drifts off {vessel} — no bubbles, but you would smell it.",
                            &[("gas", name), ("vessel", &vessel.to_string())],
                        )
                    } else {
                        locale.fill(
                            "event.gas-evolved.lv1",
                            "Bubbles! A gas rises out of {vessel}.",
                            &[("vessel", &vessel.to_string())],
                        )
                    }
                }
                2 => {
                    locale.fill(
                        "event.gas-evolved.lv2",
                        "{vessel}: {moles} {name} ↑ (gas escapes the open vessel)",
                        &[("vessel", &vessel.to_string()), ("moles", &moles_amount(locale, moles.0)), ("name", name)],
                    )
                }
                _ => {
                    locale.fill(
                        "event.gas-evolved.lv3",
                        "{vessel}: {moles} mol {name} evolved (open system; mass leaves)",
                        &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0))), ("name", name)],
                    )
                }
            }
        }
        // Water comes out of the room's air, and no bubbles bring it.
        Event::GasAbsorbed {
            vessel,
            species: sid,
            moles,
        } if sid.0 == "water" => match register.level() {
            1 => locale.fill(
                "event.water-from-the-air.lv1",
                "{vessel} draws water out of the air and gets wet.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.water-from-the-air.lv2",
                "{vessel}: {moles} water taken up from the air of the room",
                &[("vessel", &vessel.to_string()), ("moles", &moles_amount(locale, moles.0))],
            ),
            _ => locale.fill(
                "event.water-from-the-air.lv3",
                "{vessel}: {moles} mol H₂O taken up from the room's air (50 % relative humidity)",
                &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0)))],
            ),
        },
        Event::GasAbsorbed {
            vessel,
            species: sid,
            moles,
        } => {
            let name = gas_name(locale, sid);
            match register.level() {
                1 => locale.fill(
                    "event.gas-absorbed.lv1",
                    "Gas bubbles into {vessel} and is taken up by the liquid.",
                    &[("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.gas-absorbed.lv2",
                    "{vessel}: {moles} {name} absorbed from the gas boundary",
                    &[("vessel", &vessel.to_string()), ("moles", &moles_amount(locale, moles.0)), ("name", name)],
                ),
                _ => locale.fill(
                    "event.gas-absorbed.lv3",
                    "{vessel}: {moles} mol {name} transferred gas → condensed inventory",
                    &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0))), ("name", name)],
                ),
            }
        }
        Event::GasContained {
            vessel,
            species: sid,
            moles,
        } => {
            let name = gas_name(locale, sid);
            match register.level() {
                1 => locale.fill(
                    "event.gas-contained.lv1",
                    "Bubbles form in {vessel}, but the gas stays inside.",
                    &[("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.gas-contained.lv2",
                    "{vessel}: {moles} {name} formed and remains in the closed headspace",
                    &[("vessel", &vessel.to_string()), ("moles", &moles_amount(locale, moles.0)), ("name", name)],
                ),
                _ => locale.fill(
                    "event.gas-contained.lv3",
                    "{vessel}: {moles} mol {name} transferred to the finite headspace (closed system; mass retained)",
                    &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0))), ("name", name)],
                ),
            }
        }
        Event::VesselSealed {
            vessel,
            headspace_volume,
            trapped_air,
        } => match register.level() {
            1 => locale.fill(
                "event.vessel-sealed.lv1",
                "A lid seals {vessel}. Nothing gaseous can escape now.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.vessel-sealed.lv2",
                "{vessel}: sealed over {headspace_volume} L of headspace, trapping {trapped_air} of room air",
                &[("vessel", &vessel.to_string()), ("headspace_volume", &locale.number(format!("{:.3}", headspace_volume.0))), ("trapped_air", &moles_amount(locale, trapped_air.0))],
            ),
            _ => locale.fill(
                "event.vessel-sealed.lv3",
                "{vessel}: boundary=open → sealed; V_gas={headspace_volume} L, trapped dry-air approximation={trapped_air} mol",
                &[("vessel", &vessel.to_string()), ("headspace_volume", &locale.number(format!("{:.6}", headspace_volume.0))), ("trapped_air", &locale.number(format!("{:.8}", trapped_air.0)))],
            ),
        },
        Event::VesselPressureControlled {
            vessel,
            pressure,
            initial_volume,
            trapped_gas,
        } => match register.level() {
            1 => locale.fill(
                "event.vessel-pressure-controlled.lv1",
                "A movable piston holds {vessel} at constant pressure.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.vessel-pressure-controlled.lv2",
                "{vessel}: pressure controlled at {pressure} bar; initial headspace {initial_volume} L",
                &[("vessel", &vessel.to_string()), ("pressure", &locale.number(format!("{:.3}", pressure.0 / 100_000.0))), ("initial_volume", &locale.number(format!("{:.3}", initial_volume.0)))],
            ),
            _ => locale.fill(
                "event.vessel-pressure-controlled.lv3",
                "{vessel}: boundary=pressure_controlled; P={pressure} Pa, V_initial={initial_volume} L, trapped gas={trapped_gas} mol",
                &[("vessel", &vessel.to_string()), ("pressure", &locale.number(format!("{:.3}", pressure.0))), ("initial_volume", &locale.number(format!("{:.6}", initial_volume.0))), ("trapped_gas", &locale.number(format!("{:.8}", trapped_gas.0)))],
            ),
        },
        Event::VesselSwept { vessel, pressure } => match register.level() {
            1 => locale.fill(
                "event.vessel-swept.lv1",
                "Nitrogen flows across {vessel} and carries gases away.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.vessel-swept.lv2",
                "{vessel}: swept by nitrogen at {pressure} bar; volatile products are purged",
                &[("vessel", &vessel.to_string()), ("pressure", &locale.number(format!("{:.3}", pressure.0 / 100_000.0)))],
            ),
            _ => locale.fill(
                "event.vessel-swept.lv3",
                "{vessel}: boundary=swept; inert N2 purge at P={pressure} Pa, gas inventory external",
                &[("vessel", &vessel.to_string()), ("pressure", &locale.number(format!("{:.3}", pressure.0)))],
            ),
        },
        Event::VesselOpened { vessel } => match register.level() {
            1 => locale.fill(
                "event.vessel-opened.lv1",
                "The lid comes off {vessel}; its gas can escape into the room.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.vessel-opened.lv3",
                "{vessel}: sealed boundary opened to the atmospheric reservoir",
                &[("vessel", &vessel.to_string())],
            ),
        },
        Event::HeadspaceEquilibrated {
            vessel,
            pressure,
            total_moles,
        } => match register.level() {
            1 => locale.fill(
                "event.headspace-equilibrated.lv1",
                "The gas under the lid of {vessel} settles with the liquid.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.headspace-equilibrated.lv2",
                "{vessel}: headspace settled at {pressure} bar with {total_moles} gas",
                &[("vessel", &vessel.to_string()), ("pressure", &locale.number(format!("{:.3}", pressure.0 / 100_000.0))), ("total_moles", &moles_amount(locale, total_moles.0))],
            ),
            _ => locale.fill(
                "event.headspace-equilibrated.lv3",
                "{vessel}: finite-volume gas/liquid equilibrium; P={pressure} Pa, n_gas={total_moles} mol",
                &[("vessel", &vessel.to_string()), ("pressure", &locale.number(format!("{:.3}", pressure.0))), ("total_moles", &locale.number(format!("{:.8}", total_moles.0)))],
            ),
        },
        Event::BoilingPointRouted {
            vessel,
            species,
            pressure_kpa,
            boiling,
            shifted_by,
            route,
            model,
        } => {
            let name = species_name(locale, species);
            let c = boiling.to_celsius();
            let pressure = locale.number(format!("{pressure_kpa:.1}"));
            let direction = if *shifted_by < 0.0 {
                locale.t("shifted.lower", "lower")
            } else {
                locale.t("shifted.higher", "higher")
            };
            let route_name = locale
                .lookup(&format!("boiling-route.{}", route.as_str()))
                .unwrap_or(route.as_str());
            match register.level() {
                1 if route.routed() => locale.fill(
                    "event.boiling-point-routed.lv1",
                    "The pressure over {vessel} is not ordinary air pressure, so the {name} boils at {c} °C.",
                    &[("vessel", &vessel.to_string()), ("name", name), ("c", &locale.number(format!("{c:.0}")))],
                ),
                1 => locale.fill(
                    "event.boiling-point-routed.lv1-unrouted",
                    "The pressure over {vessel} is outside what this lab has measurements for, so the {name} still boils at {c} °C.",
                    &[("vessel", &vessel.to_string()), ("name", name), ("c", &locale.number(format!("{c:.0}")))],
                ),
                2 if route.routed() => locale.fill(
                    "event.boiling-point-routed.lv2",
                    "{vessel}: at {pressure} kPa the {name} boils at {c} °C — {shifted_by} °C {direction} than at one atmosphere",
                    &[("vessel", &vessel.to_string()), ("pressure", &pressure), ("name", name), ("c", &locale.number(format!("{c:.1}"))), ("shifted_by", &locale.number(format!("{:.1}", shifted_by.abs()))), ("direction", direction)],
                ),
                2 => locale.fill(
                    "event.boiling-point-routed.lv2-unrouted",
                    "{vessel}: at {pressure} kPa no cleared measurements cover the {name}, so its one-atmosphere boiling point of {c} °C stands",
                    &[("vessel", &vessel.to_string()), ("pressure", &pressure), ("name", name), ("c", &locale.number(format!("{c:.1}")))],
                ),
                _ => locale.fill(
                    "event.boiling-point-routed.lv3",
                    "{vessel}: {name} boiling point {boiling} K at {pressure} kPa; route {route}; model {model}; pressure shift {shifted_by} K",
                    &[("vessel", &vessel.to_string()), ("name", name), ("boiling", &locale.number(format!("{:.3}", boiling.0))), ("pressure", &pressure), ("route", route_name), ("model", model.as_str()), ("shifted_by", &locale.number(format!("{shifted_by:+.3}")))],
                ),
            }
        }
        Event::StateChanged {
            vessel,
            species,
            from,
            to,
            at,
            shifted_by,
            ..
        } => {
            let name = species_name(locale, species);
            let verb_en = phase_change_verb(*from, *to);
            let verb = locale
                .lookup(&format!("verb.{verb_en}"))
                .unwrap_or(verb_en);
            let c = at.to_celsius();
            match register.level() {
                1 => match (from, to) {
                    (Phase::Liquid, Phase::Solid) if species.0 == "water" => {
                        locale.fill(
                            "event.state-changed.lv1-turned-ice",
                            "The {name} in {vessel} turned to ice!",
                            &[("name", name), ("vessel", &vessel.to_string())],
                        )
                    }
                    (Phase::Solid, Phase::Liquid) if species.0 == "water" => {
                        locale.fill(
                            "event.state-changed.lv1-ice-melted-back",
                            "The ice in {vessel} melted back into {name}.",
                            &[("vessel", &vessel.to_string()), ("name", name)],
                        )
                    }
                    (Phase::Liquid, Phase::Gas) => {
                        locale.fill(
                            "event.state-changed.lv1-boiling-look-steam",
                            "The {name} in {vessel} is boiling — look at the steam!",
                            &[("name", name), ("vessel", &vessel.to_string())],
                        )
                    }
                    (Phase::Gas, Phase::Liquid) => {
                        locale.fill(
                            "event.state-changed.lv1-condensed",
                            "The {name} vapour in {vessel} turned back into drops of liquid.",
                            &[("name", name), ("vessel", &vessel.to_string())],
                        )
                    }
                    _ => locale.fill(
                        "event.state-changed.lv1-generic",
                        "The {name} in {vessel} {verb}.",
                        &[("name", name), ("vessel", &vessel.to_string()), ("verb", verb)],
                    ),
                },
                2 => {
                    if shifted_by.abs() < 0.05 {
                        locale.fill(
                            "event.state-changed.lv1-x",
                            "{vessel}: {name} {verb} at {c} °C",
                            &[("vessel", &vessel.to_string()), ("name", name), ("verb", verb), ("c", &locale.number(format!("{c:.1}")))],
                        )
                    } else {
                        locale.fill(
                            "event.state-changed.lv2",
                            "{vessel}: {name} {verb} at {c} °C — {shifted_by} °C {direction} than pure {name}, because of what is dissolved in it",
                            &[("vessel", &vessel.to_string()), ("name", name), ("verb", verb), ("c", &locale.number(format!("{c:.1}"))), ("shifted_by", &locale.number(format!("{:.1}", shifted_by.abs()))), ("direction", (if *shifted_by < 0.0 { locale.t("shifted.lower", "lower") } else { locale.t("shifted.higher", "higher") }))],
                        )
                    }
                }
                _ => locale.fill(
                    "event.state-changed.lv3",
                    "{vessel}: {name} {from} → {to} at {at} K ({c} °C), shifted {shifted_by} K by dissolved particles",
                    &[("vessel", &vessel.to_string()), ("name", name), ("from", &locale.number(format!("{from:?}"))), ("to", &locale.number(format!("{to:?}"))), ("at", &locale.number(format!("{:.2}", at.0))), ("c", &locale.number(format!("{c:.2}"))), ("shifted_by", &locale.number(format!("{shifted_by:+.3}")))],
                ),
            }
        }
        Event::Reacted {
            vessel,
            equation,
            moles,
            seconds,
            catalyst,
            activation_energy,
            ..
        } => match register.level() {
            1 => match catalyst {
                Some(c) => locale.fill(
                    "event.reacted.lv1-making-happen-much",
                    "In {vessel}, the {c} is making it happen much faster — after {seconds} seconds a lot has changed!",
                    &[("vessel", &vessel.to_string()), ("c", locale.lookup(&format!("species.{c}")).unwrap_or(c.as_str())), ("seconds", &locale.number(format!("{seconds:.0}")))],
                ),
                None => locale.fill(
                    "event.reacted.lv1-after-seconds-something",
                    "After {seconds} second(s), something has been happening in {vessel}.",
                    &[("seconds", &locale.number(format!("{seconds:.0}"))), ("vessel", &vessel.to_string())],
                ),
            },
            2 => {
                let with = match catalyst {
                    Some(c) => locale.fill(
                        "event.reacted.lv2",
                        ", sped up by {c}",
                        &[("c", locale.lookup(&format!("species.{c}")).unwrap_or(c.as_str()))],
                    ),
                    None => String::new(),
                };
                locale.fill(
                    "event.reacted.lv2-mol-reacted",
                    "{vessel}: {moles} reacted in {seconds} s{with}  —  {equation}",
                    &[("vessel", &vessel.to_string()), ("moles", &moles_amount(locale, moles.0)), ("seconds", &locale.number(format!("{seconds:.0}"))), ("with", &with.to_string()), ("equation", &equation.to_string())],
                )
            }
            _ => {
                let with = match catalyst {
                    Some(c) => locale.fill(
                        "event.reacted.lv3-catalyst",
                        " (catalyst: {c})",
                        &[("c", locale.lookup(&format!("species.{c}")).unwrap_or(c.as_str()))],
                    ),
                    None => String::new(),
                };
                locale.fill(
                    "event.reacted.lv3",
                    "{vessel}: extent {moles} mol over {seconds} s, Ea = {activation_energy} kJ/mol{with}  —  {equation}",
                    &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0))), ("seconds", &locale.number(format!("{seconds:.1}"))), ("activation_energy", &locale.number(format!("{:.1}", activation_energy / 1000.0))), ("with", &with.to_string()), ("equation", &equation.to_string())],
                )
            }
        },
        _ => unreachable!(),
    }
}
