use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::TemperatureChanged { vessel, from, to } => {
            let d = to.0 - from.0;
            match register.level() {
                1 => {
                    if d.abs() < 0.05 {
                        locale.fill(
                            "event.temperature-changed.lv1-stays-same-temperature",
                            "{vessel} stays about the same temperature.",
                            &[("vessel", &vessel.to_string())],
                        )
                    } else if d > 0.0 {
                        locale.fill(
                            "event.temperature-changed.lv1-gets-warmer",
                            "{vessel} gets warmer!",
                            &[("vessel", &vessel.to_string())],
                        )
                    } else {
                        locale.fill(
                            "event.temperature-changed.lv1-gets-colder",
                            "{vessel} gets colder!",
                            &[("vessel", &vessel.to_string())],
                        )
                    }
                }
                // "25.0 °C → 25.0 °C" in a German journal: the numbers
                // were the only thing on the line and they were the one
                // thing not going through the catalogue.
                2 => locale.fill(
                    "event.temperature-changed.lv2",
                    "{vessel}: {from} °C → {to} °C",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("from", &locale.number(format!("{:.1}", from.to_celsius()))),
                        ("to", &locale.number(format!("{:.1}", to.to_celsius()))),
                    ],
                ),
                _ => locale.fill(
                    "event.temperature-changed.lv3",
                    "{vessel}: T {from} K → {to} K (ΔT = {delta} K)",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("from", &locale.number(format!("{:.3}", from.0))),
                        ("to", &locale.number(format!("{:.3}", to.0))),
                        ("delta", &locale.number(format!("{d:+.3}"))),
                    ],
                ),
            }
        }
        Event::EnergyTransferred {
            vessel,
            heating,
            requested_j,
            delivered_j,
            time_coupled,
            source,
            ceiling_k,
            sensible_j,
            passes,
            capped,
            ..
        } => {
            let vessel = vessel.to_string();
            let delivered_kj = locale.number(format!("{:.2}", delivered_j / 1000.0));
            let requested_kj = locale.number(format!("{:.2}", requested_j / 1000.0));
            // A joule short of the dose is not an observation; a kilojoule
            // short is the burner telling the learner something.
            let undelivered_j = (requested_j - delivered_j).max(0.0);
            let short = undelivered_j > 1.0;
            let undelivered_kj = locale.number(format!("{:.2}", undelivered_j / 1000.0));
            let chemistry_j = delivered_j - sensible_j;
            let sensible_kj = format!("{:.2}", sensible_j / 1000.0);
            let sensible_kj = locale.number(if sensible_kj == "-0.00" {
                "0.00".to_string()
            } else {
                sensible_kj
            });
            let chemistry_kj = locale.number(format!("{:.2}", chemistry_j / 1000.0));
            let split = chemistry_j.abs() > 0.01 * delivered_j.abs().max(1.0);
            // The engine names the apparatus in English; the catalogue
            // gives it its word in the reader's language, under a key
            // derived from the name rather than a second field on the
            // event, so a source added later is translatable without a
            // schema change.
            let source_name = match source {
                Some(name) => {
                    let slug = name.to_ascii_lowercase().replace(' ', "-");
                    locale
                        .lookup(&format!("heat-source.{slug}"))
                        .map(str::to_string)
                        .unwrap_or_else(|| name.clone())
                }
                None => locale
                    .t("event.energy-transferred.unnamed-source", "heat source")
                    .to_string(),
            };
            let ceiling_c = locale.number(format!("{:.0}", ceiling_k.unwrap_or(0.0) - 273.15));
            let ceiling_k_text = locale.number(format!("{:.2}", ceiling_k.unwrap_or(0.0)));
            let passes_text = passes.to_string();
            let capped_value = if *capped {
                locale.t("event.value.true", "true")
            } else {
                locale.t("event.value.false", "false")
            };
            let transfer = if *heating {
                locale.t("event.energy-transferred.delivered", "delivered")
            } else {
                locale.t("event.energy-transferred.removed", "removed")
            };
            let coupling = if *time_coupled {
                locale.t("event.energy-transferred.coupled", "coupled")
            } else {
                locale.t("event.energy-transferred.not-yet-coupled", "not yet coupled")
            };
            let heating_value = if *heating {
                locale.t("event.value.true", "true")
            } else {
                locale.t("event.value.false", "false")
            };
            let time_coupled_value = if *time_coupled {
                locale.t("event.value.true", "true")
            } else {
                locale.t("event.value.false", "false")
            };
            match register.level() {
                1 if *heating && short => locale.fill(
                    "event.energy-transferred.lv1-heating-capped",
                    "{vessel} takes {delivered} kJ from the {source} and can take no more: {undelivered} kJ of the {requested} kJ asked for never arrived, because a burner cannot heat anything hotter than its own flame — {ceiling} °C.",
                    &[
                        ("vessel", &vessel),
                        ("delivered", &delivered_kj),
                        ("source", &source_name),
                        ("undelivered", &undelivered_kj),
                        ("requested", &requested_kj),
                        ("ceiling", &ceiling_c),
                    ],
                ),
                1 if *heating => locale.fill(
                    "event.energy-transferred.lv1-heating",
                    "{vessel} receives {delivered} kJ of heat. This energy step has no elapsed-time model yet.",
                    &[("vessel", &vessel), ("delivered", &delivered_kj)],
                ),
                1 => locale.fill(
                    "event.energy-transferred.lv1-cooling",
                    "{vessel} releases {delivered} kJ of heat. This energy step has no elapsed-time model yet.",
                    &[("vessel", &vessel), ("delivered", &delivered_kj)],
                ),
                _ if !*heating && split => locale.fill(
                    "event.energy-transferred.cooling-split",
                    "{vessel} released {delivered} kJ of the requested {requested} kJ. Temperature change accounts for {sensible} kJ on the final contents. Other changes account for {chemistry} kJ.",
                    &[("vessel", &vessel), ("requested", &requested_kj), ("delivered", &delivered_kj), ("sensible", &sensible_kj), ("chemistry", &chemistry_kj)],
                ),
                2 if *heating && (short || split) => locale.fill(
                    "event.energy-transferred.lv2-heating",
                    "{vessel}: {requested} kJ requested; {delivered} kJ delivered, {undelivered} kJ undelivered — {source}, ceiling {ceiling} °C; of what arrived, {sensible} kJ is warmth the vessel still holds and {chemistry} kJ went into chemistry or a phase change ({passes} passes) — time model {coupling}",
                    &[
                        ("vessel", &vessel),
                        ("requested", &requested_kj),
                        ("delivered", &delivered_kj),
                        ("undelivered", &undelivered_kj),
                        ("source", &source_name),
                        ("ceiling", &ceiling_c),
                        ("sensible", &sensible_kj),
                        ("chemistry", &chemistry_kj),
                        ("passes", &passes_text),
                        ("coupling", coupling),
                    ],
                ),
                2 => locale.fill(
                    "event.energy-transferred.lv2",
                    "{vessel}: {requested} kJ requested; {delivered} kJ {transfer} — time model {coupling}",
                    &[
                        ("vessel", &vessel),
                        ("requested", &requested_kj),
                        ("delivered", &delivered_kj),
                        ("transfer", transfer),
                        ("coupling", coupling),
                    ],
                ),
                _ if *heating => locale.fill(
                    "event.energy-transferred.lv3-heating",
                    "{vessel}: thermal energy requested={requested} J, delivered={delivered} J, undelivered={undelivered} J; source={source}, ceiling={ceiling} K; sensible={sensible} J, chemistry/phase={chemistry} J; passes={passes}, pass_cap_reached={capped}, time_coupled={time_coupled}",
                    &[
                        ("vessel", &vessel),
                        ("requested", &locale.number(format!("{requested_j:.6}"))),
                        ("delivered", &locale.number(format!("{delivered_j:.6}"))),
                        ("undelivered", &locale.number(format!("{undelivered_j:.6}"))),
                        ("source", &source_name),
                        ("ceiling", &ceiling_k_text),
                        ("sensible", &locale.number(format!("{sensible_j:.6}"))),
                        ("chemistry", &locale.number(format!("{chemistry_j:.6}"))),
                        ("passes", &passes_text),
                        ("capped", capped_value),
                        ("time_coupled", time_coupled_value),
                    ],
                ),
                _ => locale.fill(
                    "event.energy-transferred.lv3",
                    "{vessel}: thermal energy requested={requested} J, delivered={delivered} J, heating={heating}, time_coupled={time_coupled}",
                    &[
                        ("vessel", &vessel),
                        ("requested", &locale.number(format!("{requested_j:.6}"))),
                        ("delivered", &locale.number(format!("{delivered_j:.6}"))),
                        ("heating", heating_value),
                        ("time_coupled", time_coupled_value),
                    ],
                ),
            }
        }
        Event::Stirred {
            vessel,
            rpm,
            seconds,
            bar_length_m,
            tip_speed_m_s,
            resuspended_fraction,
            rate_coupled,
        } => match register.level() {
            1 => locale.fill(
                "event.stirred.lv1",
                "The magnetic stirrer spins {vessel} for {seconds} second(s).",
                &[
                    ("vessel", &vessel.to_string()),
                    ("seconds", &locale.number(format!("{seconds:.0}"))),
                ],
            ),
            2 => locale.fill(
                "event.stirred.lv2",
                "{vessel}: magnetic stirrer {rpm} rpm for {seconds} s — bar tip {tip} m/s; {resuspended}% resuspension",
                &[
                    ("vessel", &vessel.to_string()),
                    ("rpm", &locale.number(format!("{rpm:.0}"))),
                    ("seconds", &locale.number(format!("{seconds:.0}"))),
                    ("tip", &locale.number(format!("{tip_speed_m_s:.3}"))),
                    ("resuspended", &locale.number(format!("{:.0}", resuspended_fraction * 100.0))),
                ],
            ),
            _ => locale.fill(
                "event.stirred.lv3",
                "{vessel}: stir {rpm} rpm × {seconds} s; bar {bar_length_m} mm; tip {tip_speed_m_s} m/s; resuspended {resuspended_fraction}%; rate coupling {coupling}",
                &[("vessel", &vessel.to_string()), ("rpm", &locale.number(format!("{rpm:.1}"))), ("seconds", &locale.number(format!("{seconds:.1}"))), ("bar_length_m", &locale.number(format!("{:.1}", bar_length_m * 1000.0))), ("tip_speed_m_s", &locale.number(format!("{:.5}", tip_speed_m_s))), ("resuspended_fraction", &locale.number(format!("{:.2}", resuspended_fraction * 100.0))), ("coupling", locale.t(
                    if *rate_coupled { "model.coupling-active" } else { "model.coupling-absent" },
                    if *rate_coupled { "active" } else { "not yet modelled" },
                ))],
            ),
        },
        Event::EmulsionChanged {
            vessel,
            material,
            from_dispersed_fraction,
            to_dispersed_fraction,
            dispersed_volume_l,
            half_life_seconds,
        } => match register.level() {
            // Two directions, two whole sentences. German cannot reach
            // this by swapping a word inside one of them.
            1 if to_dispersed_fraction > from_dispersed_fraction => locale.fill(
                "event.emulsion-changed.lv1-dispersing",
                "Tiny {material} droplets spread through the water in {vessel}, making it cloudy.",
                &[("material", &material_name(locale, material)), ("vessel", &vessel.to_string())],
            ),
            1 => locale.fill(
                "event.emulsion-changed.lv1-coalescing",
                "The droplets in {vessel} join back together, and the {material} layer starts returning.",
                &[("material", &material_name(locale, material)), ("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.emulsion-changed.lv2",
                "{vessel}: {material} dispersed {from}% → {to}% ({volume} mL; {half_life} s coalescence half-life)",
                &[
                    ("vessel", &vessel.to_string()),
                    ("material", &material_name(locale, material)),
                    ("from", &locale.number(format!("{:.0}", from_dispersed_fraction * 100.0))),
                    ("to", &locale.number(format!("{:.0}", to_dispersed_fraction * 100.0))),
                    ("volume", &locale.number(format!("{:.1}", dispersed_volume_l * 1000.0))),
                    ("half_life", &locale.number(format!("{half_life_seconds:.0}"))),
                ],
            ),
            _ => locale.fill(
                "event.emulsion-changed.lv3",
                "{vessel}: bounded recipe-level emulsion {from} → {to}; dispersed {volume} L; half-life {half_life} s — no CMC, droplet distribution or CFD claim",
                &[
                    ("vessel", &vessel.to_string()),
                    ("from", &locale.number(format!("{from_dispersed_fraction:.6}"))),
                    ("to", &locale.number(format!("{to_dispersed_fraction:.6}"))),
                    ("volume", &locale.number(format!("{dispersed_volume_l:.9}"))),
                    ("half_life", &locale.number(format!("{half_life_seconds:.3}"))),
                ],
            ),
        },
        Event::Thickened {
            vessel,
            solid,
            strength,
            solid_mass_fraction,
            tip_speed_m_s,
            sheared_hard,
        } => {
            let name = species_name(locale, solid);
            match register.level() {
                1 => {
                    if *sheared_hard {
                        locale.fill(
                            "event.thickened.lv1-hard",
                            "Stir {vessel} fast and it fights back — it goes stiff under the stirrer, like a solid. Slow down and it runs like a liquid again.",
                            &[("vessel", &vessel.to_string())],
                        )
                    } else {
                        locale.fill(
                            "event.thickened.lv1-slow",
                            "Stirred gently, {vessel} flows like a thick liquid. Push it faster and it will not let you.",
                            &[("vessel", &vessel.to_string())],
                        )
                    }
                }
                2 => locale.fill(
                    "event.thickened.lv2",
                    "{vessel}: {percent}% {name} by mass — a shear-thickening suspension at {strength} of full strength, sheared at {speed} m/s",
                    &[("vessel", &vessel.to_string()), ("percent", &locale.number(format!("{:.0}", solid_mass_fraction * 100.0))), ("name", name), ("strength", &locale.number(format!("{strength:.2}"))), ("speed", &locale.number(format!("{tip_speed_m_s:.2}")))],
                ),
                _ => locale.fill(
                    "event.thickened.lv3",
                    "{vessel}: shear-thickening response {strength} at solid mass fraction {fraction}, bar tip speed {speed} m/s; a bounded statement that this mixture is one of the ones that does this and that this stir was fast enough to notice — no viscosity, yield stress or critical shear rate is computed, and the ledger does not move",
                    &[("vessel", &vessel.to_string()), ("strength", &locale.number(format!("{strength:.4}"))), ("fraction", &locale.number(format!("{solid_mass_fraction:.4}"))), ("speed", &locale.number(format!("{tip_speed_m_s:.4}")))],
                ),
            }
        }
        Event::GelFormed {
            vessel,
            polymer,
            crosslinker,
            to_gelled_fraction,
            polymer_grams,
            crosslinker_moles,
            ..
        } => {
            let poly = species_name(locale, polymer);
            let link = species_name(locale, crosslinker);
            match register.level() {
                1 => locale.fill(
                    "event.gel-formed.lv1",
                    "The glue in {vessel} stops running and starts stretching — it has turned into slime!",
                    &[("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.gel-formed.lv2",
                    "{vessel}: {percent}% of the {poly} is bound into a gel by {moles} mol {link} across {grams} g of polymer",
                    &[("vessel", &vessel.to_string()), ("percent", &locale.number(format!("{:.0}", to_gelled_fraction * 100.0))), ("poly", poly), ("moles", &locale.number(format!("{:.5}", crosslinker_moles.0))), ("link", link), ("grams", &locale.number(format!("{polymer_grams:.2}")))],
                ),
                _ => locale.fill(
                    "event.gel-formed.lv3",
                    "{vessel}: gelled fraction {fraction} at {dose} mol {link} per gram {poly}; borate diesters bridge hydroxyls on neighbouring chains and exchange continuously, so nothing is consumed — a bounded teaching response, not measured rheology, and no modulus or relaxation time is claimed",
                    &[("vessel", &vessel.to_string()), ("fraction", &locale.number(format!("{to_gelled_fraction:.4}"))), ("dose", &locale.number(format!("{:.3e}", crosslinker_moles.0 / polymer_grams.max(1e-12)))), ("link", link), ("poly", poly)],
                ),
            }
        }
        Event::PolymerSwelled { vessel, dry_polymer_g, retained_water_g, swelling_ratio_g_per_g, capacity_g_per_g, saturated } => match register.level() {
            1 => locale.fill("event.polymer-swelled.lv1", "The powder in {vessel} drinks up the water and becomes a heap of soft, wet snow.", &[("vessel", &vessel.to_string())]),
            2 => locale.fill("event.polymer-swelled.lv2", "{vessel}: {polymer} g powder retains {water} g water — {ratio} times its dry mass", &[("vessel", &vessel.to_string()), ("polymer", &locale.number(format!("{dry_polymer_g:.2}"))), ("water", &locale.number(format!("{retained_water_g:.1}"))), ("ratio", &locale.number(format!("{swelling_ratio_g_per_g:.1}")))]),
            _ => locale.fill("event.polymer-swelled.lv3", "{vessel}: bounded equilibrium swelling {ratio} g/g (declared capacity {capacity} g/g; saturated={saturated}); water remains in the conserved ledger, and salinity, pH, particle size and swelling time are outside this teaching model", &[("vessel", &vessel.to_string()), ("ratio", &locale.number(format!("{swelling_ratio_g_per_g:.4}"))), ("capacity", &locale.number(format!("{capacity_g_per_g:.1}"))), ("saturated", &saturated.to_string())]),
        },
        Event::ChemiluminescenceObserved { vessel, relative_intensity, half_life_s, elapsed_s, temperature, oxidant_moles } => match register.level() {
            1 => locale.fill("event.chemiluminescence-observed.lv1", "The mixture in {vessel} glows blue. Warmer mixtures shine more brightly now, but fade sooner.", &[("vessel", &vessel.to_string())]),
            2 => locale.fill("event.chemiluminescence-observed.lv2", "{vessel}: relative blue-light intensity {intensity}; estimated half-life {half}s at {temp} K", &[("vessel", &vessel.to_string()), ("intensity", &locale.number(format!("{relative_intensity:.2}"))), ("half", &locale.number(format!("{half_life_s:.1}"))), ("temp", &locale.number(format!("{:.1}", temperature.0)))]),
            _ => locale.fill("event.chemiluminescence-observed.lv3", "{vessel}: bounded luminol-system relative intensity {intensity} after {elapsed} s at {temp} K with {oxidant} mol H2O2; Arrhenius-shaped teaching response, not photon yield or product speciation, and not the peroxyoxalate chemistry of a commercial glow stick", &[("vessel", &vessel.to_string()), ("intensity", &locale.number(format!("{relative_intensity:.4}"))), ("elapsed", &locale.number(format!("{elapsed_s:.1}"))), ("temp", &locale.number(format!("{:.2}", temperature.0))), ("oxidant", &locale.number(format!("{:.6}", oxidant_moles.0)))]),
        },
        Event::CurdlingChanged {
            vessel,
            material,
            from_formed_fraction,
            to_formed_fraction,
            separation_progress,
            curd_solids_mass_g,
            acid_species,
            acid_moles,
        } => match register.level() {
            1 => locale.fill(
                "event.curdling-changed.lv1",
                "The {material} in {vessel} separates into soft white curds and cloudy whey.",
                &[("material", &material_name(locale, material)), ("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.curdling-changed.lv2",
                "{vessel}: {material} curd solids {from}% → {to}% ({mass} g aggregate solids in visible curds)",
                &[
                    ("vessel", &vessel.to_string()),
                    ("material", &material_name(locale, material)),
                    ("from", &locale.number(format!("{:.0}", from_formed_fraction * 100.0))),
                    ("to", &locale.number(format!("{:.0}", to_formed_fraction * 100.0))),
                    ("mass", &locale.number(format!("{curd_solids_mass_g:.2}"))),
                ],
            ),
            _ => locale.fill(
                "event.curdling-changed.lv3",
                "{vessel}: bounded acid-curdling response {from} → {to}; separation progress {progress}; curd solids {mass} g from {acid_moles} mol {acid}; conserved aggregate, no casein-speciation or wet-yield claim",
                &[
                    ("vessel", &vessel.to_string()),
                    ("from", &locale.number(format!("{from_formed_fraction:.6}"))),
                    ("to", &locale.number(format!("{to_formed_fraction:.6}"))),
                    ("progress", &locale.number(format!("{separation_progress:.6}"))),
                    ("mass", &locale.number(format!("{curd_solids_mass_g:.6}"))),
                    ("acid_moles", &locale.number(format!("{:.9}", acid_moles.0))),
                    ("acid", species_name(locale, acid_species)),
                ],
            ),
        },
        _ => unreachable!(),
    }
}
