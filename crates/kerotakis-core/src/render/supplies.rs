use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::VesselCreated { vessel } => match register.level() {
            1 => locale.fill(
                "event.vessel-created.lv1",
                "A fresh beaker appears on the bench: {vessel}.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.vessel-created.lv2",
                "{vessel}: new vessel",
                &[("vessel", &vessel.to_string())],
            ),
        },
        Event::WallCalibrated {
            vessel,
            joules_per_k,
        } => locale.fill(
            "event.wall-calibrated.lv1",
            "{vessel} has a wall heat capacity of {capacity} J/K.",
            &[
                ("vessel", &vessel.to_string()),
                ("capacity", &locale.number(joules_per_k.to_string())),
            ],
        ),
        Event::VesselRemoved { vessel } => match register.level() {
            1 => locale.fill(
                "event.vessel-removed.lv1",
                "The empty {vessel} goes back into storage.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.vessel-removed.lv2",
                "{vessel}: empty vessel removed",
                &[("vessel", &vessel.to_string())],
            ),
        },
        Event::SpillCreated {
            destination,
            source,
            fraction,
            ..
        } => match register.level() {
            1 => locale.fill(
                "event.spill-created.lv1",
                "Material from {source} spills onto {where}.",
                &[
                    ("source", &source.to_string()),
                    ("where", &spill_site_name(locale, destination)),
                ],
            ),
            _ => locale.fill(
                "event.spill-created.lv3",
                "{source}: {percent}% transferred to the spill at {where}",
                &[
                    ("source", &source.to_string()),
                    (
                        "percent",
                        &locale.number(format!("{:.3}", fraction * 100.0)),
                    ),
                    ("where", &spill_site_name(locale, destination)),
                ],
            ),
        },
        Event::ContainerBroken {
            vessel,
            destination,
            impulse_ns,
            ..
        } => match register.level() {
            1 => locale.fill(
                "event.container-broken.lv1",
                "{vessel} breaks; its contents spill onto {where}.",
                &[
                    ("vessel", &vessel.to_string()),
                    ("where", &spill_site_name(locale, destination)),
                ],
            ),
            _ => locale.fill(
                "event.container-broken.lv3",
                "{vessel}: container broke at {impulse} N·s; the contents went to {where}",
                &[
                    ("vessel", &vessel.to_string()),
                    ("impulse", &locale.number(format!("{impulse_ns:.3}"))),
                    ("where", &spill_site_name(locale, destination)),
                ],
            ),
        },
        Event::CollisionWithstood {
            vessel, impulse_ns, ..
        } => match register.level() {
            1 => locale.fill(
                "event.collision-withstood.lv1",
                "{vessel} is knocked but stays intact.",
                &[("vessel", &vessel.to_string())],
            ),
            _ => locale.fill(
                "event.collision-withstood.lv3",
                "{vessel}: collision withstood at {impulse} N·s",
                &[
                    ("vessel", &vessel.to_string()),
                    ("impulse", &locale.number(format!("{impulse_ns:.3}"))),
                ],
            ),
        },
        Event::SpillRecovered {
            destination,
            to,
            fraction,
        } => match register.level() {
            1 => locale.fill(
                "event.spill-recovered.lv1",
                "Material from {where} is recovered into {to}.",
                &[
                    ("where", &spill_site_name(locale, destination)),
                    ("to", &to.to_string()),
                ],
            ),
            _ => locale.fill(
                "event.spill-recovered.lv3",
                "spill at {where}: {percent}% recovered into {to}",
                &[
                    ("where", &spill_site_name(locale, destination)),
                    (
                        "percent",
                        &locale.number(format!("{:.3}", fraction * 100.0)),
                    ),
                    ("to", &to.to_string()),
                ],
            ),
        },
        Event::Discarded {
            vessel,
            moles_total,
            grams_total,
            species,
            materials,
            ..
        } => {
            // The per-species lines are the point of the evidence
            // registers here: "you threw it away" is a sentence, "you threw
            // 0.050 mol of sulfuric acid away" is a claim about a bin that
            // somebody may later pour something else into.
            let breakdown = |precision: usize| -> String {
                species
                    .iter()
                    .map(|portion| {
                        locale.fill(
                            "event.discarded.line",
                            "  {vessel} → waste: {moles} mol {species} ({phase})",
                            &[
                                ("vessel", &vessel.to_string()),
                                (
                                    "moles",
                                    &locale.number(format!("{:.*}", precision, portion.moles.0)),
                                ),
                                ("species", species_name(locale, &portion.species)),
                                (
                                    "phase",
                                    locale.lookup(phase_key(portion.phase)).unwrap_or(
                                        match portion.phase {
                                            Phase::Aqueous => "aqueous",
                                            Phase::Liquid => "liquid",
                                            Phase::Solid => "solid",
                                            Phase::Gas => "gas",
                                        },
                                    ),
                                ),
                            ],
                        )
                    })
                    .chain(materials.iter().map(|material| {
                        locale.fill(
                            "event.discarded.line-material",
                            "  {vessel} → waste: {material} (unresolved)",
                            &[
                                ("vessel", &vessel.to_string()),
                                ("material", &material_name(locale, material)),
                            ],
                        )
                    }))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            match register.level() {
                1 => locale.fill(
                    "event.discarded.lv1",
                    "You empty {vessel} into the waste container. The vessel is left standing, empty and still warm.",
                    &[("vessel", &vessel.to_string())],
                ),
                2 => {
                    let head = locale.fill(
                        "event.discarded.lv2",
                        "{vessel} → waste: {grams} g ({moles} mol) discarded",
                        &[
                            ("vessel", &vessel.to_string()),
                            ("grams", &locale.number(format!("{grams_total:.3}"))),
                            ("moles", &locale.number(format!("{:.3}", moles_total.0))),
                        ],
                    );
                    let lines = breakdown(3);
                    if lines.is_empty() {
                        head
                    } else {
                        format!("{head}\n{lines}")
                    }
                }
                _ => {
                    let head = locale.fill(
                        "event.discarded.lv3",
                        "{vessel} → waste: {grams} g ({moles} mol) discarded. Nothing is destroyed — the waste ledger holds it, weighs it, and the incompatibility screen sees the whole bin, so what is already in there decides whether the next disposal is allowed",
                        &[
                            ("vessel", &vessel.to_string()),
                            ("grams", &locale.number(format!("{grams_total:.6}"))),
                            ("moles", &locale.number(format!("{:.6}", moles_total.0))),
                        ],
                    );
                    let lines = breakdown(6);
                    if lines.is_empty() {
                        head
                    } else {
                        format!("{head}\n{lines}")
                    }
                }
            }
        }
        Event::SpillHazard {
            destination,
            severity,
            hazard,
            real_world,
            ..
        } => match register.level() {
            1 => locale.fill(
                "event.spill-hazard.lv1",
                "Hazard at spill {where}: {hazard} {real_world}",
                &[
                    ("where", &spill_site_name(locale, destination)),
                    ("hazard", hazard),
                    ("real_world", real_world),
                ],
            ),
            _ => locale.fill(
                "event.spill-hazard.lv3",
                "spill at {where} ({severity}): {hazard}; {real_world}",
                &[
                    ("where", &spill_site_name(locale, destination)),
                    ("severity", &severity_name(locale, severity)),
                    ("hazard", hazard),
                    ("real_world", real_world),
                ],
            ),
        },
        Event::Added {
            vessel,
            species: sid,
            moles,
            total_after,
        } => {
            let name = species_name(locale, sid);
            match register.level() {
                1 => locale.fill(
                    "event.added.lv1",
                    "You add {what} to {vessel}.",
                    &[("what", name), ("vessel", &vessel.to_string())],
                ),
                2 => match total_after {
                    Some(total) if (total.0 - moles.0).abs() > 1e-12 => locale.fill(
                        "event.added.lv2-total",
                        "{vessel}: +{amount} {what} — {total} now in vessel",
                        &[
                            ("vessel", &vessel.to_string()),
                            ("amount", &moles_amount(locale, moles.0)),
                            ("what", name),
                            ("total", &moles_amount(locale, total.0)),
                        ],
                    ),
                    _ => locale.fill(
                        "event.added.lv2",
                        "{vessel}: +{amount} {what}",
                        &[
                            ("vessel", &vessel.to_string()),
                            ("amount", &moles_amount(locale, moles.0)),
                            ("what", name),
                        ],
                    ),
                },
                _ => {
                    // The expert line was a bare `format!` while lv1 and
                    // lv2 beside it went through the catalogue, so lv3 was
                    // the one register of `add` no translation could
                    // reach — and the one that still wrote `5.534330` to a
                    // reader whose language writes `5,534330`.
                    let extra = species::lookup(sid)
                        .map(|d| {
                            locale.fill(
                                "event.added.lv3-species",
                                " ({formula}, M = {molar_mass} g/mol)",
                                &[
                                    ("formula", d.formula),
                                    ("molar_mass", &locale.number(format!("{:.3}", d.molar_mass))),
                                ],
                            )
                        })
                        .unwrap_or_default();
                    locale.fill(
                        "event.added.lv3",
                        "{vessel}: +{moles} mol {what}{extra}",
                        &[
                            ("vessel", &vessel.to_string()),
                            ("moles", &locale.number(format!("{:.6}", moles.0))),
                            ("what", name),
                            ("extra", &extra),
                        ],
                    )
                }
            }
        }
        Event::MaterialAdded {
            vessel,
            material,
            total_amount,
            basis,
            components,
            unresolved_amount,
            ..
        } => {
            let unit = match basis {
                crate::material::MaterialBasis::MassFraction => "g",
                crate::material::MaterialBasis::MoleFraction => "mol",
                crate::material::MaterialBasis::VolumeFraction => "mL",
            };
            match register.level() {
                1 => locale.fill(
                    "event.material-added.lv1",
                    "You add {material} to {vessel}.",
                    &[("material", &material_name(locale, material)), ("vessel", &vessel.to_string())],
                ),
                2 => locale.fill(
                    "event.material-added.lv2",
                    "{vessel}: +{total_amount} {unit} {material} ({components} known ingredient(s))",
                    &[("vessel", &vessel.to_string()), ("total_amount", &locale.number(format!("{total_amount:.3}"))), ("unit", unit), ("material", &material_name(locale, material)), ("components", &format!("{}", components.len()))],
                ),
                _ => locale.fill(
                    "event.material-added.lv3",
                    "{vessel}: +{total_amount} {unit} {material}; {components} canonical component(s), {unresolved_amount} {unit} unresolved",
                    &[("vessel", &vessel.to_string()), ("total_amount", &locale.number(format!("{total_amount:.6}"))), ("unit", unit), ("material", &material_name(locale, material)), ("components", &format!("{}", components.len())), ("unresolved_amount", &locale.number(format!("{unresolved_amount:.6}")))],
                ),
            }
        }
        Event::SolutionAdded {
            vessel,
            solute,
            label,
            solute_moles,
            water_moles,
            density_basis,
        } => {
            let name = species_name(locale, solute);
            let line = match register.level() {
                1 => locale.fill(
                    "event.solution-added.lv1",
                    "It was {label} {what} solution: the water came with it.",
                    &[("label", label.as_str()), ("what", name)],
                ),
                _ => locale.fill(
                    "event.solution-added.lv2",
                    "{vessel}: {label} {what} solution — {solute} solute, {water} water",
                    &[
                        ("vessel", &vessel.to_string()),
                        ("label", label.as_str()),
                        ("what", name),
                        ("solute", &moles_amount(locale, solute_moles.0)),
                        ("water", &moles_amount(locale, water_moles.0)),
                    ],
                ),
            };
            match density_basis {
                crate::solution_stock::SolutionDensityBasis::IdealDilution => format!(
                    "{line} {}",
                    locale.fill(
                        "event.solution-added.ideal-dilution",
                        "(no reviewed density table: water estimated by ideal dilution, volumes taken as additive)",
                        &[],
                    )
                ),
                _ => line,
            }
        }
        _ => unreachable!(),
    }
}
