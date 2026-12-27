use super::*;

pub(super) fn render(event: &Event, register: Register, locale: Locale) -> String {
    match event {
        Event::Chromatographed { vessel, plates, void_time_s, peaks, outside_method } => match register.level() {
            // An empty chromatogram is a result, not a blank line: the run
            // happened and the detector saw nothing. Saying which species went
            // past unseparated is the whole of the method's scope, and without
            // this the sentence would read "comes out one thing at a time: ".
            1 if peaks.is_empty() => locale.fill(
                "event.chromatographed.lv1-nothing-separated",
                "Everything dissolved in {vessel} runs straight through the column with the water — this method separates none of it ({outside_method}).",
                &[
                    ("vessel", &vessel.to_string()),
                    ("outside_method", &outside_method.iter().map(|s| species_name(locale, s)).collect::<Vec<_>>().join(", ").to_string()),
                ],
            ),
            1 => {
                // KID-9: the same separation as a child sees it — spots at
                // different heights up a strip of paper. The distances are
                // the Rf values, which are the same partition coefficients
                // the column's times come from.
                let order = peaks
                    .iter()
                    .map(|p| species_name(locale, &p.species))
                    .collect::<Vec<_>>()
                    .join(", then ");
                let strip = peaks
                    .iter()
                    .rev()
                    .map(|p| {
                        locale.fill(
                            "event.chromatographed.lv1-spot",
                            "{name} {mm} mm up",
                            &[
                                ("name", species_name(locale, &p.species)),
                                ("mm", &locale.number(format!("{:.0}", p.rf * 100.0))),
                            ],
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                locale.fill(
                    "event.chromatographed.lv1-mixture-from-runs",
                    "The mixture from {vessel} separates: on the column it comes out one thing at a time — {order} — and on a paper strip the same colours stop at different heights: {strip}.",
                    &[("vessel", &vessel.to_string()), ("order", &order.to_string()), ("strip", &strip.to_string())],
                )
            }
            2 => {
                let table = peaks
                    .iter()
                    .map(|p| {
                        locale.fill(
                            "event.chromatographed.lv2-peak",
                            "{name} at {seconds} s, Rf {rf} ({area}% area)",
                            &[
                                ("name", species_name(locale, &p.species)),
                                ("seconds", &locale.number(format!("{:.0}", p.retention_time_s))),
                                ("rf", &locale.number(format!("{:.2}", p.rf))),
                                ("area", &locale.number(format!("{:.0}", p.relative_area * 100.0))),
                            ],
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                let unseen = if outside_method.is_empty() {
                    String::new()
                } else {
                    locale.fill(
                        "event.chromatographed.lv2",
                        " — the dissolved ions ({outside_method}) pass with the water and are not separated",
                        &[("outside_method", &outside_method.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ").to_string())],
                    )
                };
                if peaks.is_empty() {
                    locale.fill(
                        "event.chromatographed.lv2-no-peaks",
                        "{vessel}: chromatogram — no peaks{unseen}",
                        &[("vessel", &vessel.to_string()), ("unseen", &unseen.to_string())],
                    )
                } else {
                    locale.fill(
                        "event.chromatographed.lv1-chromatogram",
                        "{vessel}: chromatogram — {table}{unseen}",
                        &[("vessel", &vessel.to_string()), ("table", &table.to_string()), ("unseen", &unseen.to_string())],
                    )
                }
            }
            _ => {
                let table = peaks
                    .iter()
                    .map(|p| {
                        format!(
                            "{} K={:.3} tR={:.1}s w={:.1}s Rf={:.3} A={:.3}",
                            p.species.0, p.partition_k, p.retention_time_s, p.width_s, p.rf, p.relative_area,
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                let unseen = if outside_method.is_empty() {
                    String::new()
                } else {
                    locale.fill(
                        "event.chromatographed.lv3-outside-method-ion",
                        "; outside the method: {outside_method} (ion exchange not modeled)",
                        &[("outside_method", &outside_method.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ").to_string())],
                    )
                };
                // KID-9: which K's were computed and which were reviewed.
                // The header used to claim every one came from UNIFAC. That
                // was true while only three species had group
                // decompositions, and became false the moment a curated
                // coefficient let the dyes onto the column — a provenance
                // line that names the wrong method is worse than none.
                let curated = peaks
                    .iter()
                    .filter(|p| crate::instrument::curated_partition_k(&p.species.0).is_some())
                    .map(|p| p.species.0.as_str())
                    .collect::<Vec<_>>();
                let method = if curated.is_empty() {
                    locale
                        .t(
                            "event.chromatographed.lv3-method-unifac",
                            "K = γ∞(water)/γ∞(alkane) from the same UNIFAC the funnel partitions on",
                        )
                        .to_string()
                } else {
                    locale.fill(
                        "event.chromatographed.lv3-method-mixed",
                        "K = γ∞(water)/γ∞(alkane) from the same UNIFAC the funnel partitions on, except for {curated}, whose K is a reviewed teaching value: a dye is a glycoside or a sulfonated aromatic and a UNIFAC decomposition of one would be a fiction dressed as a calculation",
                        &[("curated", &curated.join(", "))],
                    )
                };
                locale.fill(
                    "event.chromatographed.lv3",
                    "{vessel}: N={plates}, t0={void_time_s}s, β=0.5; {method}; tR = t0·(1+K·β), w = 4·tR/√N, Rf = Kβ_paper/(1+Kβ_paper) on a 100 mm strip — {table}{unseen}",
                    &[("vessel", &vessel.to_string()), ("plates", &plates.to_string()), ("void_time_s", &locale.number(format!("{void_time_s:.0}"))), ("method", &method.to_string()), ("table", &table.to_string()), ("unseen", &unseen.to_string())],
                )
            }
        },
        Event::Drained { from, to, solvent, moles } => match register.level() {
            1 => locale.fill(
                "event.drained.lv1",
                "You open the tap and the bottom layer runs from {from} into {to}.",
                &[("from", &from.to_string()), ("to", &to.to_string())],
            ),
            2 => locale.fill(
                "event.drained.lv2",
                "{from} → {to}: the lower layer drained — {moles} mol {species} with everything dissolved in it; the upper layer stays behind",
                &[("from", &from.to_string()), ("to", &to.to_string()), ("moles", &locale.number(format!("{:.3}", moles.0))), ("species", species_name(locale, solvent))],
            ),
            _ => locale.fill(
                "event.drained.lv3",
                "{from} → {to}: lower layer ({solvent}, {moles} mol solvent) plus its aqueous solutes; solids left behind — a stopcock passes liquid, and a settled solid is a filtration question",
                &[("from", &from.to_string()), ("to", &to.to_string()), ("solvent", &solvent.0.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0)))],
            ),
        },
        Event::Extracted {
            from,
            to,
            solvent,
            total_solvent,
            stages,
            solutes,
            retained,
        } => {
            let moved = solutes
                .iter()
                .map(|split| {
                    locale.fill(
                        "event.extracted.split",
                        "{species}: {staged}% extracted ({single}% in one equal-total-solvent stage), K={k}",
                        &[
                            ("species", species_name(locale, &split.species)),
                            ("staged", &extraction_percent(locale, split.staged_efficiency)),
                            ("single", &extraction_percent(locale, split.single_stage_efficiency)),
                            ("k", &locale.number(format!("{:.3}", split.partition_k))),
                        ],
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            // SE-002: ions kept in the water by the stated rule are part of
            // the outcome, said in the same sentence as what moved.
            let summary = if retained.is_empty() {
                moved
            } else {
                let kept = locale.fill(
                    "event.extracted.retained",
                    "{solutes} stay in the water: charged species are not extracted into a hydrocarbon solvent without an ion-pairing agent",
                    &[(
                        "solutes",
                        &retained
                            .iter()
                            .map(|kept| species_name(locale, &kept.species).to_string())
                            .collect::<Vec<_>>()
                            .join(", "),
                    )],
                );
                if moved.is_empty() {
                    kept
                } else {
                    format!("{moved}; {kept}")
                }
            };
            match register.level() {
                1 => locale.fill(
                    "event.extracted.lv1",
                    "You shake {from} with fresh {solvent} in {stages} portion(s) and collect the extracts in {to}. {summary}",
                    &[("from", &from.to_string()), ("to", &to.to_string()), ("solvent", species_name(locale, solvent)), ("stages", &stages.to_string()), ("summary", &summary)],
                ),
                2 => locale.fill(
                    "event.extracted.lv2",
                    "{from} -> {to}: {total} mol {solvent}, divided across {stages} ideal extraction stage(s) — {summary}",
                    &[("from", &from.to_string()), ("to", &to.to_string()), ("total", &locale.number(format!("{:.4}", total_solvent.0))), ("solvent", species_name(locale, solvent)), ("stages", &stages.to_string()), ("summary", &summary)],
                ),
                _ => {
                    let evidence = solutes
                        .iter()
                        .map(|split| format!("{} [{}; {}]", split.species.0, split.model, split.provenance))
                        .chain(retained.iter().map(|kept| {
                            format!("{} [{}; {}; {}]", kept.species.0, kept.class, kept.rule, kept.provenance)
                        }))
                        .collect::<Vec<_>>()
                        .join("; ");
                    locale.fill(
                        "event.extracted.lv3",
                        "{from} -> {to}: repeated equilibrium extraction with {total} mol {solvent} over {stages} equal fresh portion(s); K=[solute]organic/[solute]aqueous; mass balance closes at every stage — {summary}. {evidence}",
                        &[("from", &from.to_string()), ("to", &to.to_string()), ("total", &locale.number(format!("{:.6}", total_solvent.0))), ("solvent", &solvent.0), ("stages", &stages.to_string()), ("summary", &summary), ("evidence", &evidence)],
                    )
                }
            }
        }
        Event::LayersFormed { vessel, upper, lower } => match register.level() {
            1 => locale.fill(
                "event.layers-formed.lv1",
                "The liquid in {vessel} separates into two layers.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.layers-formed.lv2",
                "{vessel}: two layers — {species} floating on {species2}; neither takes up more than a little of the other",
                &[("vessel", &vessel.to_string()), ("species", species_name(locale, upper)), ("species2", species_name(locale, lower))],
            ),
            _ => locale.fill(
                "event.layers-formed.lv3",
                "{vessel}: liquid–liquid split. There is more of each liquid than the other takes up by their measured mutual solubilities, and too little of a third one, such as ethanol, to bring them together. The denser layer lies below",
                &[("vessel", &vessel.to_string())],
            ),
        },
        Event::LayersUnited { vessel, upper, lower } => match register.level() {
            1 => locale.fill(
                "event.layers-united.lv1",
                "The two layers in {vessel} become one liquid.",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.layers-united.lv2",
                "{vessel}: the two layers become one — {species} and {species2} are now one solution",
                &[("vessel", &vessel.to_string()), ("species", species_name(locale, upper)), ("species2", species_name(locale, lower))],
            ),
            _ => locale.fill(
                "event.layers-united.lv3",
                "{vessel}: one liquid phase — either one liquid now takes up all of the other, or there is enough of a third one that mixes with both",
                &[("vessel", &vessel.to_string())],
            ),
        },
        Event::MaterialLayersFormed {
            vessel,
            upper_material,
            lower,
        } => match register.level() {
            1 => locale.fill(
                "event.material-layers-formed.lv1",
                "The {upper_material} floats in a separate layer above the water in {vessel}.",
                &[
                    ("upper_material", upper_material),
                    ("vessel", &vessel.to_string()),
                ],
            ),
            2 => locale.fill(
                "event.material-layers-formed.lv2",
                "{vessel}: {upper_material} forms the upper layer; {lower} is denser and remains below",
                &[
                    ("vessel", &vessel.to_string()),
                    ("upper_material", upper_material),
                    ("lower", species_name(locale, lower)),
                ],
            ),
            _ => locale.fill(
                "event.material-layers-formed.lv3",
                "{vessel}: reviewed material-layer role — unresolved {upper_material} is immiscible with the aqueous phase and lies above {lower}; this is not a molecular LLE calculation",
                &[
                    ("vessel", &vessel.to_string()),
                    ("upper_material", upper_material),
                    ("lower", species_name(locale, lower)),
                ],
            ),
        },
        Event::VapourCarried {
            vessel,
            species,
            moles,
            path: crate::ops::VapourPath::Surface,
        } => {
            let vessel = vessel.to_string();
            let name = species_name(locale, species);
            match register.level() {
                1 => locale.fill(
                    "event.vapour-dried.lv1",
                    "Some {species} has evaporated from {vessel} into the room",
                    &[("vessel", &vessel), ("species", name)],
                ),
                2 => locale.fill(
                    "event.vapour-dried.lv2",
                    "{vessel}: {moles} mol {species} evaporated into the room's air",
                    &[
                        ("vessel", &vessel),
                        ("species", name),
                        ("moles", &locale.number(format!("{:.3}", moles.0))),
                    ],
                ),
                _ => locale.fill(
                    "event.vapour-dried.lv3",
                    "{vessel}: {moles} mol {species} evaporated by the open surface into still room air of 50 % humidity; its heat of vaporisation came from the liquid",
                    &[
                        ("vessel", &vessel),
                        ("species", name),
                        ("moles", &locale.number(format!("{:.6}", moles.0))),
                    ],
                ),
            }
        }
        Event::VapourCarried {
            vessel,
            species,
            moles,
            path: crate::ops::VapourPath::Bubbles,
        } => {
            let vessel = vessel.to_string();
            let name = species_name(locale, species);
            match register.level() {
                1 => locale.fill(
                    "event.vapour-carried.lv1",
                    "The bubbles leaving {vessel} carry some of its {species} away",
                    &[("vessel", &vessel), ("species", name)],
                ),
                2 => locale.fill(
                    "event.vapour-carried.lv2",
                    "{vessel}: the bubbles carried {moles} mol {species} away as vapour",
                    &[
                        ("vessel", &vessel),
                        ("species", name),
                        ("moles", &locale.number(format!("{:.3}", moles.0))),
                    ],
                ),
                _ => locale.fill(
                    "event.vapour-carried.lv3",
                    "{vessel}: {moles} mol {species} left as vapour in the bubbles, saturated at the liquid's temperature; its heat of vaporisation came from the liquid",
                    &[
                        ("vessel", &vessel),
                        ("species", name),
                        ("moles", &locale.number(format!("{:.6}", moles.0))),
                    ],
                ),
            }
        }
        Event::Evaporated { vessel, moles } => match register.level() {
            1 => locale.fill(
                "event.evaporated.lv1",
                "Steam rises from {vessel} — the water is boiling away!",
                &[("vessel", &vessel.to_string())],
            ),
            2 => locale.fill(
                "event.evaporated.lv2",
                "{vessel}: {moles} mol water evaporated",
                &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.3}", moles.0)))],
            ),
            _ => locale.fill(
                "event.evaporated.lv3",
                "{vessel}: {moles} mol H2O evaporated (vaporisation enthalpy not yet in the balance)",
                &[("vessel", &vessel.to_string()), ("moles", &locale.number(format!("{:.6}", moles.0)))],
            ),
        },
        Event::Distilled { from, to, components, model, at, ended, stages, .. } if !model.is_empty() && register.level() == 2 => {
            let over = components.iter().filter(|(_, n)| n.0 > 0.0).map(|(id, n)| format!("{} mol {}", locale.number(format!("{:.3}", n.0)), species_name(locale, id))).collect::<Vec<_>>().join(" + ");
            let column = if *stages > 1 {
                locale.fill(
                    "event.distilled.lv2",
                    " through a {stages}-stage column",
                    &[("stages", &stages.to_string())],
                )
            } else {
                String::new()
            };
            let (t0, t1) = (at.to_celsius(), ended.to_celsius());
            let (from, to) = (from.to_string(), to.to_string());
            let first = locale.number(format!("{t0:.1}"));
            let last = locale.number(format!("{t1:.1}"));
            let slots = [("from", from.as_str()), ("to", to.as_str()), ("over", over.as_str()), ("column", column.as_str()), ("t0", first.as_str()), ("t1", last.as_str())];
            if (t1 - t0).abs() > 0.05 {
                locale.fill(
                    "event.distilled.lv2-over-climbing",
                    "{from} → {to}: {over} over{column}; the pot boiled at {t0} °C and climbed to {t1} °C as the more volatile part left",
                    &slots,
                )
            } else {
                locale.fill(
                    "event.distilled.lv2-over-level",
                    "{from} → {to}: {over} over{column}, boiling at {t0} °C",
                    &slots[..5],
                )
            }
        }
        Event::Distilled { from, to, components, model, at, ended, stages, energy_kj, .. } if !model.is_empty() && register.level() > 2 => {
            let contents = components.iter().map(|(id, n)| format!("{} mol {}", locale.number(format!("{:.6}", n.0)), species_name(locale, id))).collect::<Vec<_>>().join(" + ");
            locale.fill(
                "event.distilled.lv3-modelled",
                "{from} → {to}: {contents}; {at} K → {ended} K; {stages} stage(s); {energy} kJ latent heat. {model}",
                &[
                    ("from", &from.to_string()),
                    ("to", &to.to_string()),
                    ("contents", &contents),
                    ("at", &locale.number(format!("{:.2}", at.0))),
                    ("ended", &locale.number(format!("{:.2}", ended.0))),
                    ("stages", &stages.to_string()),
                    ("energy", &locale.number(format!("{energy_kj:.3}"))),
                    ("model", model),
                ],
            )
        },
        Event::Distilled { from, to, water, ethanol, at, ended, stages, energy_kj, azeotropic, .. } => match register.level() {
            1 => locale.fill(
                "event.distilled.lv1",
                "Vapour rises from {from}, cools in the tube, and drips into {to}.",
                &[("from", &from.to_string()), ("to", &to.to_string())],
            ),
            2 => {
                let t0 = at.to_celsius();
                let t1 = ended.to_celsius();
                let column = if *stages > 1 {
                    locale.fill(
                        "event.distilled.lv2",
                        " through a {stages}-stage column",
                        &[("stages", &stages.to_string())],
                    )
                } else {
                    String::new()
                };
                if *azeotropic {
                    locale.fill(
                        "event.distilled.lv2-mol-water-mol",
                        "{from} → {to}: {water} mol water + {ethanol} mol ethanol over{column} — the vapour matches the liquid now (azeotrope), so more stages or harder boiling enrich nothing",
                        &[("from", &from.to_string()), ("to", &to.to_string()), ("water", &locale.number(format!("{:.3}", water.0))), ("ethanol", &locale.number(format!("{:.3}", ethanol.0))), ("column", &column.to_string())],
                    )
                } else if (t1 - t0).abs() > 0.05 {
                    locale.fill(
                        "event.distilled.lv2-mol-water-mol-2",
                        "{from} → {to}: {water} mol water + {ethanol} mol ethanol over{column}; the pot boiled at {t0} °C and climbed to {t1} °C as the light component left",
                        &[("from", &from.to_string()), ("to", &to.to_string()), ("water", &locale.number(format!("{:.3}", water.0))), ("ethanol", &locale.number(format!("{:.3}", ethanol.0))), ("column", &column.to_string()), ("t0", &locale.number(format!("{t0:.1}"))), ("t1", &locale.number(format!("{t1:.1}")))],
                    )
                } else {
                    locale.fill(
                        "event.distilled.lv2-mol-water-mol-3",
                        "{from} → {to}: {water} mol water + {ethanol} mol ethanol over{column}, boiling at {t0} °C",
                        &[("from", &from.to_string()), ("to", &to.to_string()), ("water", &locale.number(format!("{:.3}", water.0))), ("ethanol", &locale.number(format!("{:.3}", ethanol.0))), ("column", &column.to_string()), ("t0", &locale.number(format!("{t0:.1}")))],
                    )
                }
            }
            _ => locale.fill(
                "event.distilled.lv3",
                "{from} → {to}: Rayleigh batch cut, {stages} ideal stage(s) at total reflux (a real column at finite reflux separates less, never more); pot {at} K → {ended} K; latent heat {energy_kj} kJ paid by the burner and dumped by the condenser, deliberately outside the vessel ledger{azeotrope}",
                &[("from", &from.to_string()), ("to", &to.to_string()), ("stages", &stages.to_string()), ("at", &locale.number(format!("{:.2}", at.0))), ("ended", &locale.number(format!("{:.2}", ended.0))), ("energy_kj", &locale.number(format!("{energy_kj:.2}"))), ("azeotrope", (if *azeotropic { locale.t("distilled.azeotrope", "; azeotrope reached: y = x") } else { "" }))],
            ),
        },
        Event::Transferred { from, to, fraction } => match register.level() {
            1 => locale.fill(
                "event.transferred.lv1",
                "You pour some of {from} into {to}.",
                &[("from", &from.to_string()), ("to", &to.to_string())],
            ),
            _ => locale.fill(
                "event.transferred.lv3",
                "{from} → {to}: {fraction}% of the liquid",
                &[("from", &from.to_string()), ("to", &to.to_string()), ("fraction", &locale.number(format!("{:.0}", fraction * 100.0)))],
            ),
        },
        Event::Mixed {
            a,
            b,
            into,
            fraction_a,
            fraction_b,
            temperature_into,
            ..
        } => match register.level() {
            1 => locale.fill(
                "event.mixed.lv1",
                "You mix some of {a} and {b} together in {into}. It settles at {temperature_into} °C.",
                &[("a", &a.to_string()), ("b", &b.to_string()), ("into", &into.to_string()), ("temperature_into", &locale.number(format!("{:.0}", temperature_into.to_celsius())))],
            ),
            _ => format!(
                "{a} ({:.0}%) + {b} ({:.0}%) → {into} at {:.2} °C",
                fraction_a * 100.0,
                fraction_b * 100.0,
                temperature_into.to_celsius(),
            ),
        },
        _ => unreachable!(),
    }
}
