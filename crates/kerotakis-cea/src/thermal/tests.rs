//! Unit tests for `crate::thermal`.

#[cfg(test)]
mod phase_handoff_tests {
    use super::super::*;

    #[test]
    fn unchanged_means_chemical_amounts_and_actual_atmosphere_not_visible_events() {
        let mut vessel = Vessel::new(kerotakis_core::VesselId(0), "beaker");
        vessel.deposit(SpeciesId::new("Zn"), Moles(0.075), Phase::Solid);
        vessel.deposit(SpeciesId::new("Zn"), Moles(0.025), Phase::Liquid);
        vessel.temperature = Kelvin(
            species::lookup_key("Zn")
                .unwrap()
                .transitions
                .unwrap()
                .melting_k
                .unwrap(),
        );
        let condensed = vec![Portion {
            species: SpeciesId::new("Zn"),
            moles: Moles(0.1),
            phase: Phase::Liquid,
        }];
        let air = BTreeMap::from([("N2".to_string(), 0.624), ("O2".to_string(), 0.168)]);
        let composition = vec![("N2".to_string(), 0.624), ("O2".to_string(), 0.168)];
        assert!(chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &composition,
            &air
        ));

        let mut away_from_plateau = vessel.clone();
        away_from_plateau.temperature.0 += 1.0;
        assert!(!chemical_inventory_unchanged(
            &away_from_plateau,
            &condensed,
            &composition,
            &air
        ));

        let mut consumed_oxygen = composition.clone();
        consumed_oxygen[1].1 -= 1e-7;
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &consumed_oxygen,
            &air
        ));
        let mut trace_product = composition.clone();
        trace_product.push(("NO2".to_string(), 1e-7));
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &trace_product,
            &air
        ));
        let mut consumed_zinc = condensed.clone();
        consumed_zinc[0].moles.0 -= 1e-9;
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &consumed_zinc,
            &composition,
            &air
        ));

        vessel.deposit(SpeciesId::new("O2"), Moles(1e-7), Phase::Gas);
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &composition,
            &air
        ));
    }
}

#[cfg(test)]
mod owned_failure_reason_tests {
    use super::super::*;

    #[test]
    fn typed_cea_failures_keep_context_reason_and_original_error_display() {
        let cases = [
            (
                CeaError::NoSpecies,
                CeaSolveContext::AdiabaticHp,
                "solver-reason.cea.adiabatic-hp.no-species",
            ),
            (
                CeaError::OutOfRange("private-CEA-species".into(), 1234.5),
                CeaSolveContext::IgnitionTpFallback,
                "solver-reason.cea.ignition-tp-fallback.data-out-of-range",
            ),
            (
                CeaError::OutOfRange("private-CEA-species".into(), f64::INFINITY),
                CeaSolveContext::IsothermalTp,
                "solver-reason.cea.isothermal-tp.temperature-nonfinite",
            ),
            (
                CeaError::NotConverged(17),
                CeaSolveContext::AdiabaticHp,
                "solver-reason.cea.adiabatic-hp.not-converged",
            ),
            (
                CeaError::EmptyBudget,
                CeaSolveContext::IsothermalTp,
                "solver-reason.cea.isothermal-tp.empty-budget",
            ),
        ];

        for (raw, context, key) in cases {
            let old_detail = raw.to_string();
            let error = cea_solve_error(&raw, context);
            assert_eq!(
                error.to_string(),
                format!("cea-thermal could not solve this state: {old_detail}")
            );
            assert_eq!(
                error.owned_reason().map(|reason| reason.key.as_str()),
                Some(key)
            );
        }
    }

    /// The bench says "no reviewed products" of a solid past its decomposition
    /// point unless it knows a route. This engine is one for every solid it
    /// has data for, and for no other.
    #[test]
    fn the_solids_this_engine_takes_apart_are_known_to_the_bench() {
        use kerotakis_core::salt_decomposition::{has_decomposition_route, BY_THE_THERMAL_ENGINE};
        for key in BY_THE_THERMAL_ENGINE {
            assert!(cea_name(key).is_some(), "{key}: no data here");
        }
        let missing: Vec<&str> = species::REGISTRY
            .iter()
            .filter(|s| s.standard_phase == Phase::Solid && cea_name(s.key).is_some())
            .filter(|s| s.transitions.is_some_and(|t| t.decomposition_k.is_some()))
            .filter(|s| !has_decomposition_route(s.key))
            .map(|s| s.key)
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn unknown_registry_name_has_owned_reason_and_unchanged_technical_detail() {
        let error = registry_row("unregistered-CEA-label").unwrap_err();
        assert_eq!(
            error.to_string(),
            "cea-thermal could not solve this state: the equilibrium contains unregistered-CEA-label, which has no name in the registry"
        );
        let reason = error.owned_reason().unwrap();
        assert_eq!(reason.key, "solver-reason.cea.registry-name-unknown");
        assert_eq!(
            reason.slots,
            vec![("name".into(), Slot::text("unregistered-CEA-label"))]
        );

        let detail = match &error {
            SolveError::NotConverged { detail, .. } => detail.clone(),
        };
        let event = Event::SolverFailed {
            vessel: kerotakis_core::VesselId(0),
            solver: "cea-thermal".into(),
            detail: detail.clone(),
            reason: error.owned_reason().cloned().map(Box::new),
        };
        for locale in [
            kerotakis_core::i18n::Locale::parse("de"),
            kerotakis_core::i18n::Locale::parse("fr"),
        ] {
            let phrase = reason.render(locale);
            let transcript = kerotakis_core::render::render_event_in(
                &event,
                kerotakis_core::render::Register::LV3,
                locale,
            );
            println!(
                "OWNED-UNKNOWN-REGISTRY-GUARD [{}] {transcript}",
                locale.code()
            );
            assert_ne!(
                phrase, reason.en,
                "the {locale:?} catalogue entry must be translated"
            );
            assert!(transcript.contains(&phrase));
            assert!(transcript.contains(&detail));
            assert!(transcript.contains("unregistered-CEA-label"));
        }
    }
}

#[cfg(test)]
mod record_domain_tests {
    use super::super::*;

    #[test]
    fn ranged_condensed_records_refuse_outside_and_admit_their_boundaries() {
        let mut checked = 0;
        for s in db().species.values().filter(|s| !s.is_gas()) {
            let valid: Vec<_> = s.intervals.iter().filter(|i| i.t_min <= i.t_max).collect();
            let Some(low) = valid.iter().map(|i| i.t_min).min_by(f64::total_cmp) else {
                continue;
            };
            let high = valid
                .iter()
                .map(|i| i.t_max)
                .max_by(f64::total_cmp)
                .unwrap();
            // Membership is the union of real intervals; CEA also carries
            // inverted reference-marker intervals (for example Ca(a)).
            for interval in valid {
                for t in [
                    interval.t_min,
                    interval.t_max,
                    0.5 * (interval.t_min + interval.t_max),
                ] {
                    assert!(!outside_ranged_record(s, t), "{} at {t}", s.name);
                }
            }
            assert!(outside_ranged_record(s, low - 1.0), "{} below", s.name);
            assert!(outside_ranged_record(s, high + 100.0), "{} above", s.name);
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn gas_feed_records_also_require_in_range_thermochemistry() {
        for s in db().species.values().filter(|s| s.is_gas()).take(20) {
            if let Some((low, high)) = s.t_range() {
                assert!(outside_ranged_record(s, high + 100.0), "{}", s.name);
                assert!(outside_ranged_record(s, low - 1.0), "{}", s.name);
            }
        }
    }
}

#[cfg(test)]
mod phase_feed_tests {
    use super::super::*;

    fn sample(key: &str, t: f64, phase: Phase, n: f64) -> Vessel {
        let mut vessel = Vessel::new(kerotakis_core::VesselId(0), "beaker");
        vessel.temperature = Kelvin(t);
        vessel.thermal_mode = ThermalMode::Thermostatted(Kelvin(t));
        vessel.deposit(SpeciesId::new(key), Moles(n), phase);
        vessel
    }

    #[test]
    fn formula_parentheses_and_comma_qualified_liquids_keep_their_identity() {
        assert_eq!(cea_identity_stem("Cu(OH)2(cr)"), "Cu(OH)2");
        assert_eq!(cea_identity_stem("Cu(cr)"), "Cu");
        assert_eq!(registry_row("Cu(cr)").unwrap().key, "Cu");
        assert_eq!(registry_row("Cu(L)").unwrap().key, "Cu");
        assert_eq!(registry_row("Cu(OH)2(cr)").unwrap().key, "Cu(OH)2");
        let propylene = db().get_reactant("C3H6(L),propyle").unwrap();
        assert_eq!(record_phase(propylene), Phase::Liquid);
        assert_eq!(cea_name("PP"), None, "a repeat unit is not liquid monomer");
        for product in db().species.values() {
            if let Ok(row) = registry_row(&product.name) {
                assert_eq!(
                    cea_species(row.key).unwrap().composition,
                    product.composition
                );
            }
        }
    }

    #[test]
    fn cuprite_has_named_phases_and_a_consistent_fusion_ledger() {
        assert_eq!(cea_name("Cu2O"), Some("Cu2O(cr)"));
        let solid = db().get("Cu2O(cr)").unwrap();
        let liquid = db().get("Cu2O(L)").unwrap();
        assert_eq!(registry_row(&solid.name).unwrap().key, "Cu2O");
        assert_eq!(registry_row(&liquid.name).unwrap().key, "Cu2O");
        let melting = species::lookup_key("Cu2O")
            .unwrap()
            .transitions
            .unwrap()
            .melting_k
            .unwrap();
        assert_eq!(melting, 1516.7);
        assert!((liquid.g(melting).unwrap() - solid.g(melting).unwrap()).abs() < 0.001);
        let latent = kerotakis_core::phase_route::fusion_enthalpy("Cu2O").unwrap();
        assert!((liquid.h(melting).unwrap() - solid.h(melting).unwrap() - latent).abs() < 1e-6);
        let data = species::lookup_key("Cu2O").unwrap();
        // The independently published JANAF room-temperature Cp is about
        // 62.5 J/mol/K; core uses the NASA300 K endpoint, visibly bounded.
        assert!(
            (kerotakis_core::states::heat_capacity_at(data, Phase::Solid, 300.0) - 62.7).abs()
                < 0.2
        );
        assert!(outside_ranged_record(solid, 1516.71));
        assert!(outside_ranged_record(liquid, 1516.69));
    }

    #[test]
    fn copper_oxidation_closes_energy_below_the_cupric_oxide_data_edge() {
        // Frozen th-042 failure: 1 g Cu and 0.1 mol O2 at the ignition
        // zone. Without registry Cu2O, HP jumps at CuO's 1400 K data edge
        // from ~6288 to ~8800 J around its ~6912 J target. Naming the
        // actual lower oxide must solve in-range, never relax that ledger.
        let copper = 1.0 / 63.546;
        let mut vessel = sample("Cu", 1200.0, Phase::Solid, copper);
        vessel.deposit(SpeciesId::new("O2"), Moles(0.1), Phase::Gas);
        vessel.thermal_mode = ThermalMode::Adiabatic;
        let charge = charge(&vessel).unwrap();
        let target = charge
            .feeds
            .iter()
            .map(|(_, n, h)| n * h.unwrap())
            .sum::<f64>()
            + air_enthalpy(&charge, 1200.0);
        let pool = pool_for(
            &charge.budget.keys().cloned().collect::<Vec<_>>(),
            &withheld_oxides(&charge.mapped),
        );
        assert!(pool.iter().any(|s| s.name == "Cu2O(cr)"));
        assert!(pool.iter().any(|s| s.name == "Cu2O(L)"));
        let atmosphere = OpenAtmosphere {
            admitted: charge.air.clone(),
            inlet_k: 1200.0,
            wall_j_per_k: 0.0,
        };
        let eq = crate::gibbs::equilibrate_hp_open(
            &charge.budget,
            &pool,
            target,
            1.0,
            Some(&atmosphere),
        )
        .expect("the in-range lower oxide must close the original HP target");
        assert!((1300.0..1400.0).contains(&eq.temperature), "{eq:?}");
        assert!(eq.moles_of("Cu2O(cr)") > 0.99 * copper / 2.0, "{eq:?}");
        let air_credit = charge
            .air
            .iter()
            .map(|(name, n)| {
                let gas = db().get(name).unwrap();
                n.min(eq.moles_of(name)) * (gas.h(eq.temperature).unwrap() - gas.h(1200.0).unwrap())
            })
            .sum::<f64>()
            .min(0.0);
        assert!((eq.enthalpy - air_credit - target).abs() <= 1.0 + target.abs() * 1e-8);
        for (element, expected) in &charge.budget {
            let actual = eq
                .composition
                .iter()
                .map(|(name, n)| {
                    db().get(name)
                        .unwrap()
                        .composition
                        .get(element)
                        .copied()
                        .unwrap_or(0.0)
                        * n
                })
                .sum::<f64>();
            assert!(
                (actual - expected).abs() < 1e-10,
                "{element}: {actual} vs {expected}"
            );
        }
        let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::ThermalEquilibrium { .. })));
        let retained_copper = vessel
            .contents
            .iter()
            .map(|p| {
                let data = species::lookup(&p.species).expect("named product");
                let formula = kerotakis_core::stoich::parse_formula(data.formula).unwrap();
                p.moles.0 * formula.counts.get("Cu").copied().unwrap_or(0.0)
            })
            .sum::<f64>();
        assert!((retained_copper - copper).abs() < 1e-10);
        assert!(vessel.moles_of(&SpeciesId::new("Cu2O")).0 > 0.99 * copper / 2.0);
    }

    #[test]
    fn constant_cp_hot_solid_feed_keeps_the_core_sensible_energy() {
        let t = 1773.15;
        let vessel = sample("I2", t, Phase::Solid, 0.1);
        let charge = charge(&vessel).unwrap();
        let (record, n, h) = charge.feeds[0];
        let high = record.t_range().unwrap().1;
        assert_eq!(
            charge.solid_continuations,
            vec![(SpeciesId::new("I2"), high)]
        );
        assert!(
            (n * (h.unwrap() - record.h(high).unwrap()) - vessel.energy_between(high, t)).abs()
                < 1e-9
        );
        assert!(enthalpy_within_record(record, t).is_none());
    }

    #[test]
    fn silica_feed_uses_supported_solid_polymorphs_and_actual_liquid_phase() {
        assert_eq!(cea_name("SiO2"), Some("SiO2(a-qz)"));
        for (t, phase, name) in [
            (500.0, Phase::Solid, "SiO2(a-qz)"),
            (847.99, Phase::Solid, "SiO2(a-qz)"),
            (848.01, Phase::Solid, "SiO2(b-qz)"),
            (1199.99, Phase::Solid, "SiO2(b-qz)"),
            (1200.01, Phase::Solid, "SiO2(b-crt)"),
            (1773.15, Phase::Solid, "SiO2(b-crt)"),
            (1995.99, Phase::Solid, "SiO2(b-crt)"),
            (1996.01, Phase::Liquid, "SiO2(L)"),
            (2100.0, Phase::Liquid, "SiO2(L)"),
        ] {
            let mut vessel = sample("SiO2", t, phase, 0.1);
            let charge = charge(&vessel).unwrap();
            assert_eq!(charge.feeds[0].0.name, name);
            assert!(charge.feeds[0].2.unwrap().is_finite());
            ThermalEquilibrator
                .equilibrate(&mut vessel)
                .unwrap_or_else(|error| panic!("{name} at {t}: {error}"));
            assert!((vessel.moles_of(&SpeciesId::new("SiO2")).0 - 0.1).abs() < 1e-10);
            assert!(vessel.contents.iter().all(|p| p.phase == phase));
            assert_eq!(vessel.temperature.0, t);
        }
    }

    #[test]
    fn silica_phase_mismatch_refuses_atomically_instead_of_extrapolating() {
        for (t, phase) in [(1773.15, Phase::Liquid), (299.0, Phase::Solid)] {
            let mut vessel = sample("SiO2", t, phase, 0.1);
            let before = format!("{vessel:?}");
            let error = ThermalEquilibrator.equilibrate(&mut vessel).unwrap_err();
            assert_eq!(
                error.owned_reason().unwrap().key,
                "solver-reason.cea.isothermal-tp.data-out-of-range"
            );
            assert_eq!(format!("{vessel:?}"), before);
        }
    }

    #[test]
    fn paid_zinc_mixture_carries_its_latent_energy_and_retains_its_fractions() {
        let t = species::lookup_key("Zn")
            .unwrap()
            .transitions
            .unwrap()
            .melting_k
            .unwrap();
        let latent = kerotakis_core::phase_route::fusion_enthalpy("Zn").unwrap();
        let mut energies = Vec::new();
        for liquid in [0.025, 0.075] {
            let mut vessel = sample("Zn", t, Phase::Solid, 0.1 - liquid);
            vessel.deposit(SpeciesId::new("Zn"), Moles(liquid), Phase::Liquid);
            vessel.thermal_mode = ThermalMode::Adiabatic;
            let charge = charge(&vessel).unwrap();
            let h = charge
                .feeds
                .iter()
                .map(|(_, n, h)| n * h.unwrap())
                .sum::<f64>();
            // The only difference between these equal-mass samples is the
            // independently reviewed core latent heat already paid by heat().
            let expected = 0.1 * db().get("Zn(cr)").unwrap().h(t).unwrap() + liquid * latent;
            assert!((h - expected).abs() < 1e-9);
            energies.push(h);
            let before = format!("{vessel:?}");
            let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
            assert!(events.is_empty(), "paid phase handoff: {events:?}");
            assert_eq!(format!("{vessel:?}"), before);
        }
        assert!((energies[1] - energies[0] - 0.05 * latent).abs() < 1e-9);
    }

    #[test]
    fn plateau_bridge_accepts_transferred_liquid_only_at_exact_reviewed_temperature() {
        let t = species::lookup_key("Zn")
            .unwrap()
            .transitions
            .unwrap()
            .melting_k
            .unwrap();
        let mut liquid = sample("Zn", t, Phase::Liquid, 0.1);
        let (solid, h) = paid_plateau_liquid(&liquid, "Zn").unwrap();
        let latent = kerotakis_core::phase_route::fusion_enthalpy("Zn").unwrap();
        assert_eq!(h, solid.h(t).unwrap() + latent);
        liquid.thermal_mode = ThermalMode::Adiabatic;
        let before = format!("{liquid:?}");
        assert!(ThermalEquilibrator
            .equilibrate(&mut liquid)
            .unwrap()
            .is_empty());
        assert_eq!(format!("{liquid:?}"), before);
        liquid.deposit(SpeciesId::new("Zn"), Moles(0.1), Phase::Solid);
        assert!(paid_plateau_liquid(&liquid, "Zn").is_some());
        liquid.temperature.0 -= 0.001;
        assert!(paid_plateau_liquid(&liquid, "Zn").is_none());
        assert!(ThermalEquilibrator.equilibrate(&mut liquid).is_err());
    }

    /// Between the two sources' melting points the bench, which pays for the
    /// melting, decides; elsewhere the records do.
    #[test]
    fn a_solid_is_not_melted_twice() {
        for (key, melts, apart) in [("CaCl2", 1055.0, 7.0), ("KI", 958.0, 4.0)] {
            let at = |t| charge(&sample(key, t, Phase::Solid, 0.1)).is_some();
            assert!(!at(melts - 0.5 * apart), "{key}");
            assert!(!at(melts), "{key}");
            assert_eq!(at(melts - 2.0 * apart), key == "CaCl2", "{key}");
        }
    }

    #[test]
    fn superheated_solid_feed_preserves_core_energy_and_reports_its_limit() {
        for (key, high, t) in [("Mg", 923.0, 1200.0), ("CaCO3", 1603.0, 2200.0)] {
            let mut vessel = sample(key, t, Phase::Solid, 0.1);
            let charge = charge(&vessel).unwrap();
            assert_eq!(
                charge.solid_continuations,
                vec![(SpeciesId::new(key), high)]
            );
            let feed = charge.feeds[0];
            let at_endpoint = 0.1 * feed.0.h(high).unwrap();
            let sensible = vessel.energy_between(high, t);
            assert!(sensible > 100.0, "a lost sensible term must be detectable");
            assert!((0.1 * feed.2.unwrap() - at_endpoint - sensible).abs() < 1e-8);
            // The reverse core operation returns exactly the same energy.
            assert!((vessel.energy_between(t, high) + sensible).abs() < 1e-8);
            let expected_cp = 0.1 * feed.0.cp(high).unwrap();
            assert!((sensible - expected_cp * (t - high)).abs() < 1e-8);

            vessel.thermal_mode = ThermalMode::Adiabatic;
            let target = 0.1 * feed.2.unwrap() + air_enthalpy(&charge, t);
            let pool = pool_for(
                &charge.budget.keys().cloned().collect::<Vec<_>>(),
                &withheld_oxides(&charge.mapped),
            );
            let atmosphere = OpenAtmosphere {
                admitted: charge.air.clone(),
                inlet_k: t,
                wall_j_per_k: 0.0,
            };
            let eq = crate::gibbs::equilibrate_hp_open(
                &charge.budget,
                &pool,
                target,
                1.0,
                Some(&atmosphere),
            )
            .unwrap();
            let air_change = charge
                .air
                .iter()
                .map(|(name, n)| {
                    let gas = db().get(name).unwrap();
                    eq.moles_of(name).min(*n) * (gas.h(eq.temperature).unwrap() - gas.h(t).unwrap())
                })
                .sum::<f64>()
                .min(0.0);
            // Preserve the independent 20 J energy bound, well below the
            // missing sensible term. HP must refine its temperature bracket
            // until the actual open-air energy residual also converges.
            assert!(
                (eq.enthalpy - air_change - target).abs() < 20.0,
                "{key}: target={target}, solved={}, air credit={air_change}",
                eq.enthalpy
            );
            for (element, expected) in &charge.budget {
                let actual = eq
                    .composition
                    .iter()
                    .map(|(name, n)| {
                        db().get(name)
                            .unwrap()
                            .composition
                            .get(element)
                            .copied()
                            .unwrap_or(0.0)
                            * n
                    })
                    .sum::<f64>();
                assert!((actual - expected).abs() < 1e-8, "{key}: {element}");
            }
            let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
            assert!(
                events.iter().any(|event| matches!(event,
                Event::NotYetModeled { reason: Some(detail), .. }
                    if detail.key == "not-modeled.cea-solid-feed-cp-continuation")),
                "the superheated feed must remain visibly model-limited: {events:?}"
            );
        }
    }

    #[test]
    fn feed_records_without_polynomials_cannot_silently_lose_their_energy() {
        let point = db()
            .reactants
            .values()
            .find(|s| s.intervals.is_empty())
            .unwrap();
        assert!(enthalpy_within_record(point, 1200.0).is_none());
        assert!(outside_ranged_record(point, 1200.0));
        // The reviewed ignition continuation still uses a real, in-range
        // vapour record and never evaluates the liquid at flame temperature.
        let methanol = db().get_reactant("CH3OH(L)").unwrap();
        assert_eq!(
            enthalpy_within_record(methanol, 1200.0),
            db().get("CH3OH").unwrap().h(1200.0)
        );
        assert!(enthalpy_within_record(methanol, 100.0).is_none());
    }
}

#[cfg(test)]
mod alkali_metal_guard_tests {
    use super::super::*;

    fn pool_has_metal(mapped: &[(SpeciesId, f64)], metal: &str) -> bool {
        let elements: Vec<String> = ["Na", "K", "N", "O", "Cl"]
            .iter()
            .map(|e| e.to_string())
            .collect();
        pool_for(&elements, &withheld_oxides(mapped))
            .iter()
            .any(|s| s.composition.keys().all(|el| el == metal))
    }

    #[test]
    fn a_salt_alone_cannot_reach_its_alkali_metal() {
        // S2 (2026-11-28): hot sodium nitrite became liquid sodium. With no
        // metal in the charge, no pure sodium or potassium record is a
        // candidate product, in any phase.
        let salt = [(SpeciesId::new("NaCl"), 0.01)];
        assert!(!pool_has_metal(&salt, "Na"));
        assert!(!pool_has_metal(&salt, "K"));
    }

    #[test]
    fn the_metal_itself_keeps_its_phases() {
        // A lump of sodium still has its own records to melt and burn through.
        let metal = [(SpeciesId::new("Na"), 0.01)];
        assert!(pool_has_metal(&metal, "Na"));
        assert!(!pool_has_metal(&metal, "K"));
    }

    #[test]
    fn nitrates_and_nitrites_are_owned_by_the_core_route() {
        for key in [
            "NaNO3", "KNO3", "NaNO2", "KNO2", "AgNO3", "Pb(NO3)2", "Cu(NO3)2",
        ] {
            assert!(
                cea_name(key).is_none(),
                "{key} still maps into the Gibbs route"
            );
        }
    }
}

#[cfg(test)]
mod fuel_gated_oxidiser_tests {
    use super::super::*;

    #[test]
    fn a_nitrate_maps_only_beside_a_fuel() {
        for key in CEA_FUEL_GATED {
            assert!(cea_name_with_fuel(key, false).is_none(), "{key} alone");
        }
        assert!(cea_name_with_fuel("KNO3", true).is_some());
        assert!(cea_name_with_fuel("NaNO3", true).is_some());
        // An unconditionally withheld key stays out even with a fuel.
        assert!(cea_name_with_fuel("Cu(NO3)2", true).is_none());
    }

    #[test]
    fn sugar_and_charcoal_count_as_fuel_and_salt_does_not() {
        use kerotakis_core::combustion::is_fuel;
        assert!(is_fuel("sucrose"));
        assert!(is_fuel("C"));
        assert!(!is_fuel("KNO3"));
        assert!(!is_fuel("NaCl"));
    }
}

#[cfg(test)]
mod oxidiser_beside_fuel_tests {
    use super::super::*;
    use kerotakis_core::VesselId;

    fn charcoal_and_chlorate(t: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "crucible");
        v.deposit(SpeciesId::new("KClO3"), Moles(0.01), Phase::Solid);
        v.deposit(SpeciesId::new("C"), Moles(0.015), Phase::Solid);
        v.temperature = Kelvin(t);
        v
    }

    #[test]
    fn chlorate_has_no_nasa_record_of_its_own() {
        // The premise: if CEA ever gains KClO3 the substitution is moot.
        assert!(cea_name_with_fuel("KClO3", true).is_none());
    }

    #[test]
    fn above_its_onset_chlorate_enters_as_its_cited_products() {
        let t = 1200.0;
        let vessel = charcoal_and_chlorate(t);
        let charge = charge(&vessel).expect("the charge is admitted");
        assert!(charge.held_oxidisers.is_empty());
        for el in ["K", "Cl"] {
            assert!(charge.budget.get(el).copied().unwrap_or(0.0) > 0.0, "{el}");
        }
        // One mole of KCl per mole of KClO3, carrying the cited -45.41 kJ
        // back as +45.41 kJ of feed enthalpy, plus 3/2 O2 at T.
        let kcl = charge
            .feeds
            .iter()
            .find(|(s, _, _)| s.name.starts_with("KCL("))
            .expect("KCl feed");
        assert!((kcl.1 - 0.01).abs() < 1e-15);
        let bare = enthalpy_within_record(kcl.0, t).unwrap();
        assert!((kcl.2.unwrap() - bare - 45_410.0).abs() < 1e-6);
        let o2: f64 = charge
            .feeds
            .iter()
            .filter(|(s, _, _)| s.name == "O2")
            .map(|(_, n, _)| n)
            .sum();
        assert!((o2 - 0.015).abs() < 1e-15, "{o2}");
        assert!(charge.mapped.iter().any(|(id, _)| id.0 == "KClO3"));
    }

    #[test]
    fn below_its_onset_the_route_names_the_missing_datum() {
        // 600 K: above the CEA route's 500 K threshold, below 480 °C.
        let mut vessel = charcoal_and_chlorate(600.0);
        let before = vessel.contents.clone();
        let charge = charge(&vessel).expect("held, not declined");
        assert_eq!(charge.held_oxidisers.len(), 1);
        assert!(ThermalEquilibrator.applies(&vessel));
        let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::NotYetModeled { reason: Some(r), .. }
                    if r.key == "not-modeled.oxidiser-below-onset"
            )),
            "{events:?}"
        );
        assert_eq!(vessel.contents, before);
    }

    #[test]
    fn chlorate_alone_still_belongs_to_the_decomposition_table() {
        let mut v = Vessel::new(VesselId(0), "crucible");
        v.deposit(SpeciesId::new("KClO3"), Moles(0.01), Phase::Solid);
        v.temperature = Kelvin(1200.0);
        assert!(charge(&v).is_none());
    }
}
