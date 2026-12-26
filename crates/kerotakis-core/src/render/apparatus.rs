use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::Ground {
            vessel,
            species: sid,
            diameter_um,
            solid_moles,
            surface_area_m2,
            rate_coupled,
        } => {
            let name = species_name(locale, sid);
            match register.level() {
                1 => locale.fill(
                    "event.ground.lv1",
                    "You grind the {what} in {vessel} into a finer powder.",
                    &[
                        ("what", name),
                        ("vessel", &vessel.to_string()),
                    ],
                ),
                2 => locale.fill(
                    "event.ground.lv2",
                    "{vessel}: {what} ground to {diameter} µm — about {area} m² surface area",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("what", name),
                        ("diameter", &locale.number(format!("{diameter_um:.1}"))),
                        ("area", &locale.number(format!("{surface_area_m2:.3}"))),
                    ],
                ),
                _ => locale.fill(
                    "event.ground.lv3",
                    "{vessel}: grind {name}; {solid_moles} mol solid; mean diameter {diameter_um} µm; spherical-particle area {surface_area_m2} m²; rate coupling {coupling}",
                    &[("vessel", &vessel.to_string()), ("name", name), ("solid_moles", &locale.number(format!("{:.6}", solid_moles.0))), ("diameter_um", &locale.number(format!("{:.3}", diameter_um))), ("surface_area_m2", &locale.number(format!("{:.6}", surface_area_m2))), ("coupling", locale.t(
                    if *rate_coupled { "model.coupling-active" } else { "model.coupling-absent" },
                    if *rate_coupled { "active" } else { "not yet modelled" },
                ))],
                ),
            }
        }
        Event::Centrifuged {
            vessel,
            rpm,
            seconds,
            rotor_radius_m,
            rcf,
            sample_mass_g,
            counterbalance_g,
            imbalance_g,
            fluid_density_kg_m3,
            dynamic_viscosity_pa_s,
            separations,
            state_coupled,
        } => {
            let strongest = separations
                .iter()
                .map(|separation| separation.separated_fraction)
                .fold(0.0_f64, f64::max);
            match register.level() {
                1 => locale.fill(
                    "event.centrifuged.lv1",
                    "The mini centrifuge spins {vessel}; the particles travel {travelled}% of the tube path.",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("travelled", &locale.number(format!("{:.0}", strongest * 100.0))),
                    ],
                ),
                2 => locale.fill(
                    "event.centrifuged.lv2",
                    "{vessel}: {rpm} rpm for {seconds} s — {rcf} × g; {separation}% separation; balanced within {imbalance} g",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("rpm", &locale.number(format!("{rpm:.0}"))),
                        ("seconds", &locale.number(format!("{seconds:.0}"))),
                        ("rcf", &locale.number(format!("{rcf:.0}"))),
                        ("separation", &locale.number(format!("{:.0}", strongest * 100.0))),
                        ("imbalance", &locale.number(format!("{imbalance_g:.2}"))),
                    ],
                ),
                _ => {
                    let detail = separations
                        .iter()
                        .map(|separation| {
                            let assumption = if separation.particle_size_assumed {
                                // The last bare literal in this file: a
                                // parenthetical appended to a diagnostic
                                // line, and a claim about the SIMULATION —
                                // it says the engine assumed a diameter
                                // rather than being told one.
                                locale.t("centrifuged.diameter-assumed", " (diameter assumed)")
                            } else {
                                ""
                            };
                            format!(
                                "{}: {:.1} µm{}, v={:.6} m/s, x={:.5} m, {:.1}% {:?}",
                                separation.species,
                                separation.particle_diameter_um,
                                assumption,
                                separation.terminal_speed_m_s,
                                separation.distance_m,
                                separation.separated_fraction * 100.0,
                                separation.direction,
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    locale.fill(
                        "event.centrifuged.lv3",
                        "{vessel}: centrifuge {rpm} rpm × {seconds} s, r={rotor_radius_m} m, RCF={rcf}; sample={sample_mass_g} g, counterbalance={counterbalance_g} g, Δm={imbalance_g} g; ρfluid={fluid_density_kg_m3} kg/m³, μ={dynamic_viscosity_pa_s} Pa·s; {detail}; state coupling {coupling}",
                        &[("vessel", &vessel.to_string()), ("rpm", &locale.number(format!("{rpm:.1}"))), ("seconds", &locale.number(format!("{seconds:.1}"))), ("rotor_radius_m", &locale.number(format!("{:.3}", rotor_radius_m))), ("rcf", &locale.number(format!("{rcf:.2}"))), ("sample_mass_g", &locale.number(format!("{sample_mass_g:.3}"))), ("counterbalance_g", &locale.number(format!("{counterbalance_g:.3}"))), ("imbalance_g", &locale.number(format!("{imbalance_g:.3}"))), ("fluid_density_kg_m3", &locale.number(format!("{fluid_density_kg_m3:.1}"))), ("dynamic_viscosity_pa_s", &locale.number(format!("{dynamic_viscosity_pa_s:.6}"))), ("detail", &detail.to_string()), ("coupling", locale.t(
                    if *state_coupled { "model.coupling-active" } else { "model.coupling-absent" },
                    if *state_coupled { "active" } else { "not yet modelled" },
                ))],
                    )
                }
            }
        }
        Event::UvAttenuated {
            vessel,
            material,
            wavelength_nm,
            band,
            transmitted_fraction,
            mechanism,
        } => {
            let percent = locale.number(format!("{:.1}", transmitted_fraction * 100.0));
            let nm = locale.number(format!("{wavelength_nm:.0}"));
            match register.level() {
                1 => locale.fill(
                    "event.uv-attenuated.lv1",
                    "The {name} in {vessel} lets only {percent}% of the {band} light through at {nm} nm — the rest is stopped by its filters.",
                    &[("name", material), ("vessel", &vessel.to_string()), ("percent", &percent), ("band", band), ("nm", &nm)],
                ),
                2 => locale.fill(
                    "event.uv-attenuated.lv2",
                    "{vessel}: {name} transmits {percent}% at {nm} nm ({band}) — {mechanism}",
                    &[("vessel", &vessel.to_string()), ("name", material), ("percent", &percent), ("nm", &nm), ("band", band), ("mechanism", mechanism)],
                ),
                _ => locale.fill(
                    "event.uv-attenuated.lv3",
                    "{vessel}: {name} transmits {fraction} of {nm} nm ({band}); {mechanism}",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("name", material),
                        ("fraction", &locale.number(format!("{transmitted_fraction:.4}"))),
                        ("nm", &locale.number(format!("{wavelength_nm:.1}"))),
                        ("band", band),
                        ("mechanism", mechanism),
                    ],
                ),
            }
        }
        Event::HeadspacePartitioned {
            vessel,
            species: sid,
            to_gas,
            moles,
            gas_fraction,
            partial_pressure_pa,
            henry_mol_per_l_atm,
            source,
        } => {
            let name = species_name(locale, sid);
            let percent = locale.number(format!("{:.1}", gas_fraction * 100.0));
            let kpa = locale.number(format!("{:.3}", partial_pressure_pa / 1000.0));
            // lv3's values. The TUPLES are written out at each call site
            // rather than shared, even though the two directions supply
            // the same six: `tools/i18n-holes-lint.py` reads the literal
            // `&[("name", …), …]` after a template to check that every
            // hole has something to fill it, and a list bound to a
            // variable is invisible to it. The first shape of this commit
            // used one array for both arms and the preflight gate caught
            // it — correctly, because a call it cannot read is a call it
            // cannot check.
            let vessel_s = vessel.to_string();
            let moles_s6 = locale.number(format!("{:.6}", moles.0));
            let fraction_s = locale.number(format!("{gas_fraction:.4}"));
            let pa_s = locale.number(format!("{partial_pressure_pa:.1}"));
            let henry_s = locale.number(format!("{henry_mol_per_l_atm:.3}"));
            let moles_s = moles_amount(locale, moles.0);
            match (register.level(), *to_gas) {
                (1, true) => locale.fill(
                    "event.headspace-partitioned.lv1",
                    "Some of the {name} in {vessel} leaves the liquid for the air above it — {percent}% of it is now in the headspace.",
                    &[("name", name), ("vessel", &vessel.to_string()), ("percent", &percent)],
                ),
                (1, false) => locale.fill(
                    "event.headspace-partitioned.lv1-back",
                    "Some of the {name} in the air above {vessel} goes back into the liquid — {percent}% of it stays in the headspace.",
                    &[("name", name), ("vessel", &vessel.to_string()), ("percent", &percent)],
                ),
                (2, true) => locale.fill(
                    "event.headspace-partitioned.lv2",
                    "{vessel}: {moles} {name} liquid → headspace; {percent}% in the gas at {kpa} kPa partial pressure (Henry's law)",
                    &[("vessel", &vessel.to_string()), ("moles", &moles_s), ("name", name), ("percent", &percent), ("kpa", &kpa)],
                ),
                (2, false) => locale.fill(
                    "event.headspace-partitioned.lv2-back",
                    "{vessel}: {moles} {name} headspace → liquid; {percent}% in the gas at {kpa} kPa partial pressure (Henry's law)",
                    &[("vessel", &vessel.to_string()), ("moles", &moles_s), ("name", name), ("percent", &percent), ("kpa", &kpa)],
                ),
                // Two directions, two keys. The direction used to be an
                // `if` INSIDE the format argument — a phrase spliced into
                // a sentence whose word order is English, which is the
                // shape I18N.md names as English grammar compiled into a
                // format string. lv1 and lv2 already split; lv3 now does.
                (_, true) => locale.fill(
                    "event.headspace-partitioned.lv3",
                    "{vessel}: {name} liquid → headspace, {moles} mol; gas fraction {fraction}, p = {pa} Pa, H = {henry} mol/(L·atm) — {source}",
                    &[
                        ("vessel", vessel_s.as_str()),
                        ("name", name),
                        ("moles", &moles_s6),
                        ("fraction", &fraction_s),
                        ("pa", &pa_s),
                        ("henry", &henry_s),
                        ("source", source),
                    ],
                ),
                _ => locale.fill(
                    "event.headspace-partitioned.lv3-back",
                    "{vessel}: {name} headspace → liquid, {moles} mol; gas fraction {fraction}, p = {pa} Pa, H = {henry} mol/(L·atm) — {source}",
                    &[
                        ("vessel", vessel_s.as_str()),
                        ("name", name),
                        ("moles", &moles_s6),
                        ("fraction", &fraction_s),
                        ("pa", &pa_s),
                        ("henry", &henry_s),
                        ("source", source),
                    ],
                ),
            }
        }
        Event::Irradiated {
            vessel,
            wavelength_nm,
            irradiance_w_m2,
            photolysis_coupled,
        } => {
            let vessel = vessel.to_string();
            let coupling = if *photolysis_coupled {
                locale.t("event.irradiated.coupled", "coupled")
            } else {
                locale.t("event.irradiated.not-yet-coupled", "not yet coupled")
            };
            let coupled_value = if *photolysis_coupled {
                locale.t("event.value.true", "true")
            } else {
                locale.t("event.value.false", "false")
            };
            match register.level() {
                1 => locale.fill(
                    "event.irradiated.lv1",
                    "The lamp shines on {vessel}. The light is applied, but photolysis is not connected yet.",
                    &[("vessel", &vessel)],
                ),
                2 => locale.fill(
                    "event.irradiated.lv2",
                    "{vessel}: lamp {wavelength} nm at {irradiance} W/m² — photolysis {coupling}",
                    &[
                        ("vessel", &vessel),
                        ("wavelength", &locale.number(format!("{wavelength_nm:.0}"))),
                        ("irradiance", &locale.number(format!("{irradiance_w_m2:.2}"))),
                        ("coupling", coupling),
                    ],
                ),
                _ => locale.fill(
                    "event.irradiated.lv3",
                    "{vessel}: irradiate λ={wavelength} nm, Ė/A={irradiance} W/m²; photolysis_coupled={coupled}",
                    &[
                        ("vessel", &vessel),
                        ("wavelength", &locale.number(format!("{wavelength_nm:.3}"))),
                        ("irradiance", &locale.number(format!("{irradiance_w_m2:.6}"))),
                        ("coupled", coupled_value),
                    ],
                ),
            }
        }
        Event::GravitySettled {
            vessel,
            seconds,
            separations,
        } => {
            let strongest = separations
                .iter()
                .map(|separation| separation.separated_fraction)
                .fold(0.0_f64, f64::max);
            match register.level() {
                1 => locale.fill(
                    "event.gravity-settled.lv1",
                    "While you wait, particles in {vessel} sink toward the bottom.",
                    &[("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.gravity-settled.lv2",
                    "{vessel}: {settled}% of the suspended particles settle in {seconds} s",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("settled", &locale.number(format!("{:.0}", strongest * 100.0))),
                        ("seconds", &locale.number(format!("{seconds:.0}"))),
                    ],
                ),
                _ => {
                    let detail = separations
                        .iter()
                        .map(|separation| {
                            format!(
                                "{} {:.3}% ({:.6} m)",
                                separation.species,
                                separation.separated_fraction * 100.0,
                                separation.distance_m
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    locale.fill(
                        "event.gravity-settled.lv3",
                        "{vessel}: gravity settling for {seconds} s (Stokes, 1 g, 0.04 m path): {detail}",
                        &[("vessel", &vessel.to_string()), ("seconds", &locale.number(format!("{seconds:.3}"))), ("detail", &detail.to_string())],
                    )
                }
            }
        }
        Event::Filtered { from, to } => match register.level() {
            1 => locale.fill(
                "event.filtered.lv1",
                "You pour {from} through the filter paper — the liquid runs into {to}, and the solid stays behind on the paper.",
                &[("from", &from.to_string()), ("to", &to.to_string())],
            ),
            _ => locale.fill(
                "event.filtered.lv3",
                "{from} → {to}: filtrate passed; residue retained",
                &[("from", &from.to_string()), ("to", &to.to_string())],
            ),
        },
        Event::MagnetSeparated { from, to, attracted, remained } => {
            let name = |s: &SpeciesId| species_name(locale, s).to_string();
            if attracted.is_empty() {
                match register.level() {
                    1 => locale.fill(
                        "event.magnet-separated.lv1",
                        "You hold a magnet over {from} — nothing jumps to it.",
                        &[("from", &from.to_string())],
                    ),
                    _ => locale.fill(
                        "event.magnet-separated.lv3",
                        "{from}: no magnetic species present",
                        &[("from", &from.to_string())],
                    ),
                }
            } else {
                let att: Vec<String> = attracted.iter().map(name).collect();
                let rem: Vec<String> = remained.iter().map(name).collect();
                match register.level() {
                    1 => {
                        // Singular and plural are separate KEYS, not one
                        // sentence with a letter appended. English adds an
                        // "s" to the verb; German changes the word
                        // (springt/springen), and other languages do other
                        // things again. A skeleton that fits English cannot
                        // be made to fit them by substitution.
                        let rem_part = if rem.is_empty() {
                            String::new()
                        } else if rem.len() == 1 {
                            locale.fill(
                                "event.magnet-separated.lv1-stays-one",
                                " The {what} stays behind.",
                                &[("what", &rem.join(", "))],
                            )
                        } else {
                            locale.fill(
                                "event.magnet-separated.lv1-stays-many",
                                " The {what} stay behind.",
                                &[("what", &rem.join(", "))],
                            )
                        };
                        let main = if att.len() == 1 {
                            locale.fill(
                                "event.magnet-separated.lv1-one",
                                "You hold a magnet over {from} — the {what} jumps to it. You drop it into {to}.",
                                &[
                                    ("from", &from.to_string()),
                                    ("what", &att.join(", ")),
                                    ("to", &to.to_string()),
                                ],
                            )
                        } else {
                            locale.fill(
                                "event.magnet-separated.lv1-many",
                                "You hold a magnet over {from} — the {what} jump to it. You drop them into {to}.",
                                &[
                                    ("from", &from.to_string()),
                                    ("what", &att.join(", ")),
                                    ("to", &to.to_string()),
                                ],
                            )
                        };
                        format!("{main}{rem_part}")
                    }
                    // `if rem.is_empty() { "none" }` put an English word
                    // inside a format argument — the shape I18N.md names.
                    // It is a word, so it gets a key like any other word.
                    _ => locale.fill(
                        "event.magnet-separated.lv3-separated",
                        "{from} → {to}: magnetic {attracted} attracted; non-magnetic {remained} remained",
                        &[
                            ("from", &from.to_string()),
                            ("to", &to.to_string()),
                            ("attracted", &att.join(", ")),
                            ("remained", &if rem.is_empty() {
                                locale
                                    .t("event.magnet-separated.lv3-nothing-remained", "none")
                                    .to_string()
                            } else {
                                rem.join(", ")
                            }),
                        ],
                    ),
                }
            }
        }
        // "100% in the lower, the rest in the upper" has no rest.
        Event::Partitioned { vessel, species, fraction_lower }
            if register.level() < 3 && (*fraction_lower >= 0.995 || *fraction_lower < 0.0005) =>
        {
            let slots = [("species", species_name(locale, species)), ("vessel", &vessel.to_string())];
            match (register.level() == 1, *fraction_lower >= 0.5) {
                (true, true) => locale.fill(
                    "event.partitioned.lv1-lower",
                    "The {species} in {vessel} is now all in the lower layer.",
                    &slots,
                ),
                (true, false) => locale.fill(
                    "event.partitioned.lv1-upper",
                    "The {species} in {vessel} is now all in the upper layer.",
                    &slots,
                ),
                (false, true) => locale.fill(
                    "event.partitioned.lv2-lower",
                    "{vessel}: {species} is practically all in the lower layer",
                    &slots,
                ),
                (false, false) => locale.fill(
                    "event.partitioned.lv2-upper",
                    "{vessel}: {species} is practically all in the upper layer",
                    &slots,
                ),
            }
        }
        Event::Partitioned { vessel, species, fraction_lower } => match register.level() {
            1 => locale.fill(
                "event.partitioned.lv1",
                "Some of the {species} in {vessel} moves into each layer.",
                &[("species", species_name(locale, species)), ("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.partitioned.lv2",
                "{vessel}: {species} split between the layers — {fraction_lower}% in the lower, the rest dissolved in the upper",
                &[("vessel", &vessel.to_string()), ("species", species_name(locale, species)), ("fraction_lower", &locale.number(if *fraction_lower < 0.005 {
                    format!("{:.2}", fraction_lower * 100.0)
                } else {
                    format!("{:.0}", fraction_lower * 100.0)
                }))],
            ),
            _ => locale.fill(
                "event.partitioned.lv3",
                "{vessel}: {species} partitioned by its distribution coefficient; fraction in lower layer {fraction_lower} (equal-activity split over the layer sizes)",
                &[("vessel", &vessel.to_string()), ("species", &species.0.to_string()), ("fraction_lower", &locale.number(format!("{:.4}", fraction_lower)))],
            ),
        },
        Event::DissolvedInSolvent { vessel, species, solvent, dissolved, undissolved } => {
            let name = species_name(locale, species);
            let solv = species_name(locale, solvent);
            match register.level() {
                1 => {
                    // Three separate keys, not one template with a
                    // placeholder for the outcome: these are the whole
                    // teaching point of solubility, and German says them
                    // differently enough that a single sentence with a
                    // swapped word would read as machine output.
                    if dissolved.0 <= 0.0 {
                        locale.fill(
                            "event.dissolved-in-solvent.lv1-none",
                            "The {what} just sits at the bottom of the {solvent} — it will not dissolve.",
                            &[("what", name), ("solvent", solv)],
                        )
                    } else if undissolved.0 <= 0.0 {
                        locale.fill(
                            "event.dissolved-in-solvent.lv1-all",
                            "The {what} disappears into the {solvent}.",
                            &[("what", name), ("solvent", solv)],
                        )
                    } else {
                        locale.fill(
                            "event.dissolved-in-solvent.lv1-some",
                            "A little of the {what} dissolves in the {solvent}; the rest sits on the bottom.",
                            &[("what", name), ("solvent", solv)],
                        )
                    }
                }
                2 => locale.fill(
                    "event.dissolved-in-solvent.lv2",
                    "{vessel}: {what} in {solvent} — {dissolved} dissolved (handbook limit), {solid} left as solid",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("what", name),
                        ("solvent", solv),
                        ("dissolved", &moles_amount(locale, dissolved.0)),
                        ("solid", &moles_amount(locale, undissolved.0)),
                    ],
                ),
                _ => locale.fill(
                    "event.dissolved-in-solvent.lv3",
                    "{vessel}: {species} in {solvent}: dissolved {dissolved} mol to the curated solubility limit, {undissolved} mol solid remains. Model boundary: undissociated solute, no speciation or activity model in an organic phase",
                    &[("vessel", &vessel.to_string()), ("species", &species.0.to_string()), ("solvent", &solvent.0.to_string()), ("dissolved", &locale.number(format!("{:.6}", dissolved.0))), ("undissolved", &locale.number(format!("{:.6}", undissolved.0)))],
                ),
            }
        }
        Event::InertInSolvent { vessel, species, solvent, why, reason } => {
            let name = species_name(locale, species);
            let solv = species_name(locale, solvent);
            // I18N-8: the reason in the reader's language, falling back to
            // the English the event carries.
            let why = &reason.as_ref().map_or_else(|| why.clone(), |r| r.render(locale));
            match register.level() {
                1 => locale.fill(
                    "event.inert-in-solvent.lv1",
                    "The {name} just sits in the {solv} — nothing happens to it.",
                    &[("name", name), ("solv", solv)],
                ),
                2 => locale.fill(
                    "event.inert-in-solvent.lv2",
                    "{vessel}: {name} does not react with {solv} — computed no-reaction, not a gap",
                    &[("vessel", &vessel.to_string()), ("name", name), ("solv", solv)],
                ),
                _ => locale.fill(
                    "event.inert-in-solvent.lv3",
                    "{vessel}: {species} inert in {solvent}: {why}",
                    &[("vessel", &vessel.to_string()), ("species", &species.0.to_string()), ("solvent", &solvent.0.to_string()), ("why", &why.to_string())],
                ),
            }
        }
        Event::OrgReacted { vessel, name, equation, extent, boundary } => match register.level() {
            1 => locale.fill(
                "event.org-reacted.lv1",
                "Something new forms in {vessel} — the {name} reaction turns the mixture into different substances.",
                &[("vessel", &vessel.to_string()), ("name", &organic_reaction_name(locale, name))],
            ),
            2 => locale.fill(
                "event.org-reacted.lv2",
                "{vessel}: {name} ran — {equation} ({extent} reacted)",
                &[("vessel", &vessel.to_string()), ("name", &organic_reaction_name(locale, name)), ("equation", &organic_equation(locale, equation)), ("extent", &si_amount(locale, extent.0, "mol"))],
            ),
            _ => locale.fill(
                "event.org-reacted.lv3",
                "{vessel}: {name}, {equation}, extent {extent} mol. Boundary: {boundary}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("name", &organic_reaction_name(locale, name)),
                    ("equation", &organic_equation(locale, equation)),
                    ("extent", &locale.number(format!("{:.6}", extent.0))),
                    ("boundary", boundary),
                ],
            ),
        },
        _ => unreachable!(),
    }
}
