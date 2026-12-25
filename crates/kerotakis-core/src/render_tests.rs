//! Unit tests for event narration, deduplication, quantities, and vessel rendering.

use super::*;

#[cfg(test)]
mod narration_tests {
    use super::*;
    use crate::units::Moles;
    use crate::vessel::{Provenance, VesselId};

    fn routed() -> Event {
        Event::SolutionRouted {
            vessel: VesselId(0),
            provenance: Provenance {
                engine: "PHREEQC (IPhreeqc)".to_string(),
                dataset: "wateq4f.dat".to_string(),
                model: "ion association".to_string(),
                dataset_sources: Vec::new(),
                routing: "an aqueous solution is characterised".to_string(),
                routing_phrase: None,
                dataset_phrase: None,
                model_phrase: None,
            },
        }
    }

    fn dissolved() -> Event {
        Event::Dissolved {
            vessel: VesselId(0),
            species: crate::species::SpeciesId::new("NaCl"),
            moles: Moles(0.05),
        }
    }

    #[test]
    fn full_narration_is_what_render_events_in_has_always_produced() {
        let events = vec![routed(), dissolved()];
        assert_eq!(
            render_events_narrated(&events, Register::LV3, Locale::EN, Narration::FULL),
            render_events_in(&events, Register::LV3, Locale::EN),
        );
    }

    #[test]
    fn without_routing_drops_the_announcement_and_keeps_the_chemistry() {
        let events = vec![routed(), dissolved()];
        let full = render_events_narrated(&events, Register::LV3, Locale::EN, Narration::FULL);
        let quiet = render_events_narrated(
            &events,
            Register::LV3,
            Locale::EN,
            Narration::WITHOUT_ROUTING,
        );
        assert_eq!(full.len(), 2, "both events render at lv3: {full:?}");
        assert_eq!(quiet.len(), 1, "only the routing line goes: {quiet:?}");
        // The line that remains is the chemistry, not the routing with its
        // first clause trimmed: this filters EVENTS, never words.
        assert_eq!(quiet, vec![full[1].clone()]);
    }

    /// The switch is about the LOG. The event is still in the step, which
    /// is what the provenance drawer and `routes` read — a reader who has
    /// turned the announcement off has said "not in the log", not "do not
    /// tell me".
    #[test]
    fn the_event_itself_is_untouched() {
        let events = vec![routed()];
        let _ = render_events_narrated(
            &events,
            Register::LV3,
            Locale::EN,
            Narration::WITHOUT_ROUTING,
        );
        assert!(matches!(events[0], Event::SolutionRouted { .. }));
    }

    #[test]
    fn it_applies_at_every_register_a_routing_line_exists_at() {
        for register in [Register::LV1, Register::LV2, Register::LV3] {
            let quiet = render_events_narrated(
                &[routed()],
                register,
                Locale::EN,
                Narration::WITHOUT_ROUTING,
            );
            assert!(quiet.is_empty(), "{register:?} still announced: {quiet:?}");
        }
    }
}

#[cfg(test)]
mod dedupe_tests {
    use super::*;
    use crate::vessel::VesselId;

    fn notes() -> Vec<Event> {
        vec![
            Event::NotYetModeled {
                cause: crate::ops::NotModelledCause::NoSolver,
                vessel: VesselId(0),
                what: "one thing".to_string(),
                reason: None,
                beside_a_visible_change: false,
            },
            Event::NotYetModeled {
                cause: crate::ops::NotModelledCause::NoSolver,
                vessel: VesselId(0),
                what: "another thing".to_string(),
                reason: None,
                beside_a_visible_change: false,
            },
        ]
    }

    #[test]
    fn identical_lv1_lines_collapse_and_lv2_lines_do_not() {
        assert_eq!(render_events(&notes(), Register::LV1).len(), 1);
        assert_eq!(render_events(&notes(), Register::LV2).len(), 2);
    }

    fn dissolved() -> Event {
        Event::Dissolved {
            vessel: VesselId(0),
            species: SpeciesId::new("NaCl"),
            moles: crate::units::Moles(0.05),
        }
    }

    #[test]
    fn repeated_limits_are_narrated_once_across_intervening_chemistry() {
        let note = notes().remove(0);
        let events = vec![note.clone(), dissolved(), note.clone()];
        for locale in [Locale::EN, Locale::parse("de")] {
            for register in [Register::LV1, Register::LV2, Register::LV3] {
                for narration in [Narration::FULL, Narration::WITHOUT_ROUTING] {
                    let (rendered, model_limit_lines) =
                        render_events_with_model_limits(&events, register, locale, narration);
                    assert_eq!(model_limit_lines, vec![0]);
                    assert_eq!(
                        rendered,
                        vec![
                            render_event_in(&note, register, locale),
                            render_event_in(&dissolved(), register, locale),
                        ]
                    );
                }
            }
        }
    }

    #[test]
    fn different_limits_are_kept_even_when_their_prose_matches() {
        let note = notes().remove(0);
        let mut changes = vec![note.clone(); 5];
        if let Event::NotYetModeled { vessel, .. } = &mut changes[0] {
            *vessel = VesselId(1);
        }
        if let Event::NotYetModeled { cause, .. } = &mut changes[1] {
            *cause = crate::ops::NotModelledCause::NotSpeciated;
        }
        if let Event::NotYetModeled { what, .. } = &mut changes[2] {
            *what = "another limit".to_string();
        }
        if let Event::NotYetModeled {
            beside_a_visible_change,
            ..
        } = &mut changes[3]
        {
            *beside_a_visible_change = true;
        }
        if let Event::NotYetModeled { reason, .. } = &mut changes[4] {
            *reason = Some(crate::phrase::Phrase::bare(
                "test.coverage-limit",
                "one thing",
            ));
        }
        for changed in changes {
            for locale in [Locale::EN, Locale::parse("de")] {
                for register in [Register::LV2, Register::LV3] {
                    assert_eq!(
                        render_events_in(&[note.clone(), changed.clone()], register, locale).len(),
                        2
                    );
                }
            }
        }
    }

    #[test]
    fn repeated_physical_events_remain_visible_at_detailed_registers() {
        for register in [Register::LV2, Register::LV3] {
            for locale in [Locale::EN, Locale::parse("de")] {
                assert_eq!(
                    render_events_in(&[dissolved(), dissolved()], register, locale).len(),
                    2
                );
            }
        }
    }

    #[test]
    fn narration_preserves_raw_limits_and_reports_them_again_on_later_steps() {
        let note = notes().remove(0);
        let events = vec![note.clone(), note];
        let before = serde_json::to_vec(&events).expect("serialize raw evidence");
        let first = render_events(&events, Register::LV3);
        assert_eq!(first.len(), 1);
        assert_eq!(render_events(&events, Register::LV3), first);
        assert_eq!(serde_json::to_vec(&events).unwrap(), before);
        assert_eq!(events.len(), 2);
    }
}

#[cfg(test)]
mod consumed_tests {
    use super::*;
    use crate::units::Moles;
    use crate::vessel::VesselId;

    fn consumed(remaining: Option<f64>) -> Event {
        Event::Consumed {
            vessel: VesselId(0),
            species: crate::species::SpeciesId::new("Mg"),
            moles: Moles(0.01),
            remaining: remaining.map(Moles),
        }
    }

    #[test]
    fn lv1_says_only_what_the_event_knows() {
        assert_eq!(
            render_event(&consumed(Some(0.0)), Register::LV1),
            "The magnesium in v1 is used up."
        );
        assert_eq!(
            render_event(&consumed(Some(0.01)), Register::LV1),
            "Some of the magnesium in v1 is used up."
        );
        assert_eq!(
            render_event(&consumed(None), Register::LV1),
            "The magnesium in v1 is being used up."
        );
    }

    /// A log written before the field existed — or any client that never
    /// sends it — must still read, and must read as "not reported".
    #[test]
    fn a_consumed_event_without_the_remainder_still_deserialises() {
        let old = r#"{"event":"consumed","vessel":0,"species":"Mg","moles":0.01}"#;
        let e: Event = serde_json::from_str(old).expect("old shape parses");
        assert!(matches!(
            e,
            Event::Consumed {
                remaining: None,
                ..
            }
        ));
        assert_eq!(
            render_event(&e, Register::LV1),
            "The magnesium in v1 is being used up."
        );
    }
}

#[cfg(test)]
mod quantity_tests {
    use super::*;
    use crate::units::Moles;
    use crate::vessel::VesselId;

    #[test]
    fn extraction_percent_preserves_trace_and_residual_shares() {
        for (fraction, expected) in [
            (0.0, "0"),
            (0.000_001, "<0.01"),
            (0.0001, "0.01"),
            (0.979_135, "97.91"),
            (0.999_790, "99.98"),
            (0.9999, "99.99"),
            (0.999_999, ">99.99"),
            (1.0, "100"),
        ] {
            assert_eq!(extraction_percent(Locale::EN, fraction), expected);
            for locale in ["de", "fr"] {
                assert_eq!(
                    extraction_percent(Locale::parse(locale), fraction),
                    expected.replace('.', ",")
                );
            }
        }
    }

    #[test]
    fn a_real_trace_amount_never_renders_as_zero() {
        let event = Event::Dissolved {
            vessel: VesselId(0),
            species: SpeciesId::new("CaCO3"),
            moles: Moles(4.2e-7),
        };
        assert_eq!(
            render_event(&event, Register::LV2),
            "v1: 420 nmol chalk (calcium carbonate) dissolved"
        );
        assert_eq!(quantity(0.0, 4), "0.0000");
        assert_eq!(quantity(0.01234, 4), "0.0123");
    }

    /// The amount formatter, at the two boundaries and either side of
    /// them. `0.0000 mol oxygen ↑` for 3.9e-5 mol was the defect; every
    /// row below the hundredth is one a bench really produced.
    #[test]
    fn small_amounts_read_in_the_unit_that_fits_them() {
        let en = Locale::EN;
        for (value, expected) in [
            (0.0, "0.0000 mol"),
            (5.55, "5.5500 mol"),
            (0.01, "0.0100 mol"),
            // Just under the boundary: milli, three significant figures.
            (0.009_99, "9.99 mmol"),
            (0.004_712, "4.71 mmol"),
            // electrolysis.lab: this printed as 0.0000 mol.
            (3.9e-5, "39.0 µmol"),
            // sealed-gas.lab.
            (8.12e-7, "812 nmol"),
            (4.2e-13, "0.42 pmol"),
            (-0.003, "-3.00 mmol"),
        ] {
            assert_eq!(moles_amount(en, value), expected, "{value}");
        }
        assert_eq!(grams_amount(en, 2.5e-4), "250 µg");
        assert_eq!(grams_amount(en, 12.5), "12.5000 g");
    }

    /// The unit is part of the number now, so a German sentence must not
    /// end up with two of them or with none.
    #[test]
    fn the_unit_travels_with_the_number_in_every_locale() {
        let event = Event::GasEvolved {
            vessel: VesselId(0),
            species: SpeciesId::new("O2"),
            moles: Moles(3.9e-5),
        };
        for locale in [Locale::EN, Locale::parse("de")] {
            let text = render_event_in(&event, Register::LV2, locale);
            assert!(
                text.contains("39,0 µmol") || text.contains("39.0 µmol"),
                "{text}"
            );
            assert!(!text.contains("µmol mol"), "unit written twice: {text}");
            assert!(
                !text.contains("0,0000") && !text.contains("0.0000"),
                "{text}"
            );
        }
    }
}

#[cfg(test)]
mod vessel_tests {
    use super::*;
    use crate::{Kelvin, Moles, SpeciesId, VesselId};

    #[test]
    fn a_frozen_vessel_is_prose_not_the_state_contract() {
        let mut vessel = Vessel::new(VesselId(0), "beaker");
        vessel.temperature = Kelvin::from_celsius(0.0);
        vessel.deposit(SpeciesId::new("water"), Moles(0.6122), Phase::Liquid);
        vessel.deposit(SpeciesId::new("water"), Moles(4.9221), Phase::Solid);

        let rendered = render_vessel(&vessel, Register::LV2).join("\n");
        assert!(rendered.contains("v1 (beaker) — 0.00 °C"), "{rendered}");
        assert!(rendered.contains("0.6122 mol  water"), "{rendered}");
        assert!(rendered.contains("Liquid"), "{rendered}");
        assert!(rendered.contains("4.9221 mol  water"), "{rendered}");
        assert!(rendered.contains("Solid"), "{rendered}");
        assert!(!rendered.contains("\"contents\""), "{rendered}");
        assert!(!rendered.contains('{'), "{rendered}");
    }
}
