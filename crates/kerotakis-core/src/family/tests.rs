//! Unit tests for `crate::family`.

#[cfg(test)]
mod router_tests {
    use std::collections::BTreeMap;

    use super::super::*;
    use crate::vessel::VesselId;

    #[test]
    fn measured_ions_and_reverse_products_keep_their_atoms() {
        for extent in [1e-8, 1e-6, 1e-4, 1e-2] {
            let mut v = Vessel::new(VesselId(0), "beaker");
            v.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
            v.deposit(SpeciesId::new("ethyl_acetate"), Moles(0.1), Phase::Liquid);
            v.free_hydroxide = extent;
            let before = crate::ledger::ConservedLedger::from_vessel(&v);
            let reactants = vec![("ethyl_acetate".into(), 1.0), ("OH-".into(), 1.0)];
            let products = vec![("CH3COO-".into(), 1.0), ("ethanol".into(), 1.0)];
            for direction in [1.0, -1.0] {
                apply_extent(&mut v, &reactants, &products, direction * extent).unwrap();
                let after = crate::ledger::ConservedLedger::from_vessel(&v);
                for (element, amount) in &before.elements {
                    assert!(
                        (after.elements.get(element).copied().unwrap_or(0.0) - amount).abs()
                            < 1e-12
                    );
                }
                assert!((after.charge - before.charge).abs() < 1e-12);
            }
        }
    }

    /// A structural oracle with no chemistry toolkit behind it: the
    /// router's own logic is what these tests weigh. `kerotakis-org`
    /// tests the same router over the real chematic oracle.
    struct FakeOracle;

    impl StructureOracle for FakeOracle {
        fn groups_of(&self, key: &str) -> Option<Vec<String>> {
            match key {
                "CH3COOH" => Some(vec!["carboxylic acid".to_string()]),
                "ethanol" | "methanol" => Some(vec!["alcohol".to_string()]),
                "ethyl_acetate" => Some(vec!["ester".to_string()]),
                "water" | "OH-" => Some(Vec::new()),
                _ => None,
            }
        }

        fn apply(
            &self,
            record: &FamilyRecord,
            keys: &[&str],
        ) -> Result<Option<Vec<String>>, Phrase> {
            if record.id == "fake-saponification" {
                return Ok(match keys {
                    ["ethyl_acetate", "OH-"] => {
                        Some(vec!["CH3COO-".to_string(), "ethanol".to_string()])
                    }
                    _ => None,
                });
            }
            if !record.id.starts_with("fake-esterification") {
                return Ok(None);
            }
            match keys {
                ["CH3COOH", "ethanol"] => {
                    Ok(Some(vec!["ethyl_acetate".to_string(), "water".to_string()]))
                }
                ["CH3COOH", "methanol"] => Err(Phrase::new(
                    UNNAMEABLE_PRODUCT,
                    "family {family} produced a structure the registry cannot name ({smiles})",
                    vec![
                        ("family".to_string(), Slot::text(record.id.clone())),
                        ("smiles".to_string(), Slot::text("COC(C)=O")),
                    ],
                )),
                _ => Ok(None),
            }
        }
    }

    fn esterification(id: &str, priority: i32) -> FamilyRecord {
        FamilyRecord {
            id: id.to_string(),
            version: 1,
            smirks: "[C:1](=[O:2])[OH:3].[OH:4][C:5]>>[C:1](=[O:2])[O:4][C:5].[OH2:3]".to_string(),
            substrates: vec!["CH3COOH".to_string(), "ethanol".to_string()],
            ledger_reactants: BTreeMap::new(),
            ledger_products: BTreeMap::new(),
            gates: GateSet {
                temperature_k: Some(KelvinWindow {
                    min: Some(333.15),
                    max: None,
                }),
                catalyst: Some(CatalystGate::Species {
                    key: "H2SO4".to_string(),
                }),
                required_groups: vec!["carboxylic acid".to_string(), "alcohol".to_string()],
                ..GateSet::default()
            },
            priority,
            outcome: OutcomeModel::Equilibrium {
                log_k: 4f64.log10(),
                source: "test".to_string(),
            },
            rate_rows: Vec::new(),
            confidence: FamilyConfidence::CuratedFamily,
            provenance: "test".to_string(),
            refusal_domain: "test boundary".to_string(),
        }
    }

    fn vessel(portions: &[(&str, f64)], kelvin: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "v1");
        for (key, moles) in portions {
            let phase = species::lookup_key(key)
                .map(|d| d.standard_phase)
                .unwrap_or(Phase::Liquid);
            v.deposit(SpeciesId::new(key), Moles(*moles), phase);
        }
        v.temperature = crate::units::Kelvin(kelvin);
        v
    }

    fn mass_g(v: &Vessel) -> f64 {
        v.contents
            .iter()
            .map(|p| {
                p.moles.0
                    * species::lookup(&p.species)
                        .expect("registry species")
                        .molar_mass
            })
            .sum()
    }

    fn router() -> FamilyRouter<FakeOracle> {
        FamilyRouter::new(FakeOracle, vec![esterification("fake-esterification", 0)])
    }

    #[test]
    fn hot_and_catalysed_it_runs_to_k_and_conserves_mass() {
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let before = mass_g(&v);
        let events = router().equilibrate(&mut v).expect("equilibrates");
        // K = 4 for an equimolar pair: x/(0.1 − x) = 2, x = 0.0667.
        let ester = v.moles_of(&SpeciesId::new("ethyl_acetate")).0;
        assert!((ester - 0.2 / 3.0).abs() < 1e-6, "ester {ester}");
        assert!((v.moles_of(&SpeciesId::new("water")).0 - 0.2 / 3.0).abs() < 1e-6);
        assert!((mass_g(&v) - before).abs() < 1e-9, "mass drifted");
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { name, equation, .. }
                if name == "fake-esterification" && equation.contains("⇌")
        )));
        // The catalyst is present, not consumed.
        assert!((v.moles_of(&SpeciesId::new("H2SO4")).0 - 0.001).abs() < 1e-12);
    }

    #[test]
    fn cold_it_declines_and_names_the_temperature_gate() {
        let v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            298.15,
        );
        let r = router();
        assert!(!r.applies(&v));
        let e = r.evaluate(&v);
        assert_eq!(e.declined.len(), 1);
        assert_eq!(e.declined[0].gate, "temperature_k");
        match r.capability(&v).applicability {
            Applicability::NotApplicable { reason } => assert!(reason.contains("temperature_k")),
            other => panic!("expected a decline, got {other:?}"),
        }
    }

    #[test]
    fn without_its_catalyst_it_declines_by_name() {
        let v = vessel(&[("CH3COOH", 0.1), ("ethanol", 0.1)], 340.0);
        let e = router().evaluate(&v);
        assert_eq!(e.declined[0].gate, "catalyst");
        assert!(e.declined[0].reason.contains("H2SO4"));
    }

    #[test]
    fn added_water_pushes_the_equilibrium_back() {
        let mut dry = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let mut wet = vessel(
            &[
                ("CH3COOH", 0.1),
                ("ethanol", 0.1),
                ("H2SO4", 0.001),
                ("water", 1.0),
            ],
            340.0,
        );
        router().equilibrate(&mut dry).unwrap();
        router().equilibrate(&mut wet).unwrap();
        let ester = |v: &Vessel| v.moles_of(&SpeciesId::new("ethyl_acetate")).0;
        assert!(
            ester(&wet) < 0.5 * ester(&dry),
            "{} vs {}",
            ester(&wet),
            ester(&dry)
        );
        // 3x² − 1.8x + 0.04 = 0 with a mole of water present.
        assert!((ester(&wet) - 0.023_1).abs() < 5e-4, "{}", ester(&wet));
    }

    #[test]
    fn past_its_equilibrium_the_record_runs_backward() {
        // Mostly ester and water, a trace of acid and alcohol: Q > K.
        let mut v = vessel(
            &[
                ("CH3COOH", 0.001),
                ("ethanol", 0.001),
                ("ethyl_acetate", 0.1),
                ("water", 0.1),
                ("H2SO4", 0.001),
            ],
            340.0,
        );
        let events = router().equilibrate(&mut v).unwrap();
        assert!(v.moles_of(&SpeciesId::new("CH3COOH")).0 > 0.001);
        assert!(v.moles_of(&SpeciesId::new("ethyl_acetate")).0 < 0.1);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { boundary, .. } if boundary.contains("toward the reactants")
        )));
    }

    #[test]
    fn pouring_order_does_not_change_the_answer() {
        let mut ab = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.15), ("H2SO4", 0.001)],
            340.0,
        );
        let mut ba = vessel(
            &[("H2SO4", 0.001), ("ethanol", 0.15), ("CH3COOH", 0.1)],
            340.0,
        );
        router().equilibrate(&mut ab).unwrap();
        router().equilibrate(&mut ba).unwrap();
        for key in ["CH3COOH", "ethanol", "ethyl_acetate", "water"] {
            let id = SpeciesId::new(key);
            assert!(
                (ab.moles_of(&id).0 - ba.moles_of(&id).0).abs() < 1e-12,
                "{key}"
            );
        }
    }

    #[test]
    fn a_species_without_a_structure_is_never_asked() {
        let v = vessel(
            &[("CH3COOH", 0.1), ("hexane", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let e = router().evaluate(&v);
        assert!(e.ready.is_empty() && e.declined.is_empty() && e.refused.is_empty());
        assert!(!router().applies(&v));
    }

    #[test]
    fn a_product_the_registry_cannot_name_is_a_typed_refusal() {
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("methanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let mut r = router();
        assert!(r.applies(&v), "the router has something to say");
        let events = r.equilibrate(&mut v).unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            Event::NotYetModeled { cause: NotModelledCause::PhaseNotInRegistry, what, .. }
                if what.contains("cannot name")
        ));
        // Said once, not once per pass.
        assert!((v.moles_of(&SpeciesId::new("CH3COOH")).0 - 0.1).abs() < 1e-12);
    }

    #[test]
    fn an_unnameable_product_behind_a_closed_gate_is_a_quiet_decline() {
        // Every glass of lemonade holds an acid and an alcohol group; a
        // refusal spoken there would be noise, not honesty.
        let v = vessel(&[("CH3COOH", 0.1), ("methanol", 0.1)], 298.15);
        let r = router();
        assert!(!r.applies(&v));
        let e = r.evaluate(&v);
        assert!(e.refused.is_empty());
        assert_eq!(e.declined.len(), 1);
        assert_eq!(e.declined[0].gate, "temperature_k");
    }

    /// Tsujikawa & Inoue (1966), as shipped in families-v1.toml.
    fn ethyl_acetate_row(substrate: &str) -> RateRow {
        RateRow {
            substrate: substrate.to_string(),
            k_298_l_per_mol_s: 0.1120,
            ea_kj_per_mol: 48.37,
            source: "test".to_string(),
        }
    }

    fn rated_saponification(substrate: &str) -> FamilyRecord {
        let mut r = saponification();
        r.rate_rows = vec![ethyl_acetate_row(substrate)];
        r
    }

    fn cold_alkaline_ester(ester: f64, base: f64) -> Vessel {
        let mut v = vessel(
            &[
                ("water", 1.0),
                ("ethyl_acetate", ester),
                ("Na+", base),
                ("OH-", base),
            ],
            298.15,
        );
        v.solute_charge = base;
        v.free_hydroxide = base;
        v
    }

    #[test]
    fn a_rate_row_runs_the_ester_at_room_temperature() {
        let mut v = cold_alkaline_ester(0.01, 0.01);
        let mut r = FamilyRouter::new(FakeOracle, vec![rated_saponification("ethyl_acetate")]);
        let e = r.evaluate(&v);
        assert_eq!(e.ready.len(), 1, "{e:?}");
        assert!(e.ready[0]
            .gates_passed
            .contains(&"temperature_k".to_string()));
        let events = r.equilibrate(&mut v).unwrap();
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { name, .. } if name == "fake-saponification"
        )));
        assert!(v.moles_of(&SpeciesId::new("ethyl_acetate")).0 < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("CH3COO-")).0 - 0.01).abs() < 1e-12);
    }

    #[test]
    fn an_ester_without_a_rate_row_keeps_the_temperature_gate() {
        let v = cold_alkaline_ester(0.01, 0.01);
        let r = FamilyRouter::new(FakeOracle, vec![rated_saponification("methyl_acetate")]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty(), "{e:?}");
        assert_eq!(e.declined.len(), 1);
        assert_eq!(e.declined[0].gate, "temperature_k");
        assert_eq!(
            e.declined[0].detail.as_ref().unwrap().key,
            "family-gate.temperature"
        );
    }

    #[test]
    fn a_rate_row_too_slow_for_the_window_declines_and_says_how_slow() {
        // 1 µmol each in 18 mL: about 5e-5 M, a half-life of days.
        let v = cold_alkaline_ester(1e-6, 1e-6);
        let r = FamilyRouter::new(FakeOracle, vec![rated_saponification("ethyl_acetate")]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty(), "{e:?}");
        assert_eq!(e.declined[0].gate, "temperature_k");
        assert_eq!(
            e.declined[0].detail.as_ref().unwrap().key,
            "family-gate.rate-row-too-slow"
        );
    }

    #[test]
    fn rate_row_arithmetic_follows_arrhenius_and_the_second_order_law() {
        let row = ethyl_acetate_row("ethyl_acetate");
        assert!((row.k_at(298.15) - 0.1120).abs() < 1e-12);
        let ratio = row.k_at(308.15) / row.k_at(298.15);
        let expected = (48.37_f64 / 8.314_462_618e-3 * (1.0 / 298.15 - 1.0 / 308.15)).exp();
        assert!((ratio - expected).abs() < 1e-12 && ratio > 1.8 && ratio < 1.95);
        // Equal 0.1 M: t½ = 1 / (k a), about 89 s.
        let t = row.seconds_to_half(298.15, 0.1, 0.1);
        assert!((t - 1.0 / (0.1120 * 0.1)).abs() < 1e-6, "{t}");
        // Unequal: the excess shortens the time, and order does not matter.
        let t2 = row.seconds_to_half(298.15, 0.1, 0.2);
        assert!(t2 < t);
        assert!((t2 - row.seconds_to_half(298.15, 0.2, 0.1)).abs() < 1e-9);
        assert!(row.seconds_to_half(298.15, 0.0, 0.1).is_infinite());
    }

    fn saponification() -> FamilyRecord {
        FamilyRecord {
            id: "fake-saponification".to_string(),
            version: 1,
            smirks: "[C:1](=[O:2])[O:3][C:4].[OH-:5]>>[C:1](=[O:2])[O-:5].[OH:3][C:4]".to_string(),
            substrates: vec!["ethyl_acetate".to_string(), FREE_HYDROXIDE.to_string()],
            ledger_reactants: BTreeMap::new(),
            ledger_products: BTreeMap::new(),
            gates: GateSet {
                temperature_k: Some(KelvinWindow {
                    min: Some(323.15),
                    max: None,
                }),
                ..GateSet::default()
            },
            priority: 0,
            outcome: OutcomeModel::ToCompletion,
            rate_rows: Vec::new(),
            confidence: FamilyConfidence::CuratedFamily,
            provenance: "test".to_string(),
            refusal_domain: "test boundary".to_string(),
        }
    }

    #[test]
    fn hydroxide_the_tail_measured_is_a_substrate() {
        // What the aqueous tail leaves after dissolving NaOH: sodium as a
        // portion, the charge, and the hydroxide it measured — no
        // hydroxide portion.
        let mut v = vessel(
            &[("water", 1.0), ("ethyl_acetate", 0.1), ("Na+", 0.1)],
            340.0,
        );
        v.solute_charge = 0.1;
        v.free_hydroxide = 0.1;
        let mut r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        assert!(r.applies(&v));
        let events = r.equilibrate(&mut v).unwrap();
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { name, .. } if name == "fake-saponification"
        )));
        assert!(v.moles_of(&SpeciesId::new("ethyl_acetate")).0 < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("CH3COO-")).0 - 0.1).abs() < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("ethanol")).0 - 0.1).abs() < 1e-12);
        // Na+ stays; the acetate now balances it; the alkalinity is spent.
        assert!((v.moles_of(&SpeciesId::new("Na+")).0 - 0.1).abs() < 1e-12);
        assert!(v.solute_charge.abs() < 1e-12, "charge {}", v.solute_charge);
        // Nothing invented: no OH- portion appeared or vanished.
        assert!(v.moles_of(&SpeciesId::new("OH-")).0 < 1e-12);
    }

    #[test]
    fn charge_without_measured_hydroxide_opens_nothing() {
        // A bicarbonate solution, or a beaker handed a bare cation: net
        // charge excess with no hydroxide in the species distribution.
        let mut v = vessel(
            &[("water", 1.0), ("ethyl_acetate", 0.1), ("Na+", 0.1)],
            340.0,
        );
        v.solute_charge = 0.1;
        v.free_hydroxide = 0.0;
        let r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty() && e.declined.is_empty() && e.refused.is_empty());
        assert!(!r.applies(&v));
    }

    #[test]
    fn a_neutral_salt_does_not_open_the_hydroxide_gate() {
        // Net cation excess is free base only while nothing else
        // unbalanced is dissolved; a balanced salt has none.
        let mut v = vessel(
            &[
                ("water", 1.0),
                ("ethyl_acetate", 0.1),
                ("Na+", 0.1),
                ("Cl-", 0.1),
            ],
            340.0,
        );
        v.solute_charge = crate::displacement::solute_charge(&v);
        assert!(v.solute_charge.abs() < 1e-12);
        let r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty() && e.declined.is_empty() && e.refused.is_empty());
    }

    #[test]
    fn a_hydroxide_portion_and_the_charge_do_not_double_count() {
        let mut v = vessel(
            &[
                ("water", 1.0),
                ("ethyl_acetate", 0.3),
                ("Na+", 0.1),
                ("OH-", 0.1),
            ],
            340.0,
        );
        v.solute_charge = crate::displacement::solute_charge(&v);
        assert_eq!(amount_of(&v, FREE_HYDROXIDE), 0.1 + v.free_hydroxide);
        let mut r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        r.equilibrate(&mut v).unwrap();
        // Exactly the hydroxide there was, not twice it.
        assert!((v.moles_of(&SpeciesId::new("CH3COO-")).0 - 0.1).abs() < 1e-9);
        assert!((v.moles_of(&SpeciesId::new("ethyl_acetate")).0 - 0.2).abs() < 1e-9);
    }

    #[test]
    fn measured_free_protons_open_the_catalyst_gate_by_concentration() {
        // Sulfuric acid after the tail: sulfate as a portion, the protons
        // measured loose. The gate asks for H2SO4 or free acidity at pH 3.
        let mut record = esterification("fake-esterification", 0);
        record.gates.catalyst = Some(CatalystGate::AnyOf {
            keys: vec!["H2SO4".to_string(), FREE_PROTON.to_string()],
        });
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("SO4-2", 0.001)],
            340.0,
        );
        v.free_proton = 0.002;
        let r = FamilyRouter::new(FakeOracle, vec![record.clone()]);
        assert!(r.applies(&v), "{:?}", r.evaluate(&v).declined);

        // Vinegar's own loose protons in a litre of water: two hundred
        // times fewer than its titratable total, and not a catalyst.
        let mut weak = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("water", 55.5)],
            340.0,
        );
        weak.free_proton = 4.5e-4;
        let r = FamilyRouter::new(FakeOracle, vec![record]);
        let e = r.evaluate(&weak);
        assert!(e.ready.is_empty());
        assert_eq!(e.declined[0].gate, "catalyst", "{:?}", e.declined);
    }

    #[test]
    fn to_completion_consumes_the_limiting_reagent() {
        let mut record = esterification("fake-esterification-complete", 0);
        record.outcome = OutcomeModel::ToCompletion;
        let mut r = FamilyRouter::new(FakeOracle, vec![record]);
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.25), ("H2SO4", 0.001)],
            340.0,
        );
        let events = r.equilibrate(&mut v).unwrap();
        assert!(v.moles_of(&SpeciesId::new("CH3COOH")).0 < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("ethanol")).0 - 0.15).abs() < 1e-12);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { equation, extent, .. }
                if equation.contains("→") && (extent.0 - 0.1).abs() < 1e-12
        )));
    }

    #[test]
    fn the_higher_priority_record_answers_first() {
        let mut fast = esterification("fake-esterification-priority", 5);
        fast.outcome = OutcomeModel::ToCompletion;
        let slow = esterification("fake-esterification", 0);
        let mut r = FamilyRouter::new(FakeOracle, vec![slow, fast]);
        assert_eq!(r.records()[0].id, "fake-esterification-priority");
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let events = r.equilibrate(&mut v).unwrap();
        // The completion record ran and left nothing for the equilibrium
        // record to weigh: exactly one firing.
        let fired: Vec<&String> = events
            .iter()
            .filter_map(|e| match e {
                Event::OrgReacted { name, .. } => Some(name),
                _ => None,
            })
            .collect();
        assert_eq!(fired, vec!["fake-esterification-priority"]);
    }

    #[test]
    fn a_pack_loads_and_a_bad_record_refuses_the_pack() {
        let good = r#"
[[family]]
id = "x"
version = 1
smirks = "[C:1](=[O:2])[OH:3].[OH:4][C:5]>>[C:1](=[O:2])[O:4][C:5].[OH2:3]"
confidence = "curated_family"
provenance = "p"
refusal_domain = "r"
[family.gates]
medium = { organic_solvent = { solvent = "ethanol" } }
[family.gates.catalyst]
any_of = { keys = ["H2SO4", "HCl"] }
[family.outcome.equilibrium]
log_k = 0.6
source = "s"
"#;
        let records = load_records(good).expect("parses and lints");
        assert_eq!(records.len(), 1);
        assert!(matches!(
            records[0].gates.medium,
            Some(MediumGate::OrganicSolvent { ref solvent }) if solvent == "ethanol"
        ));
        assert!(
            matches!(records[0].outcome, OutcomeModel::Equilibrium { log_k, .. } if (log_k - 0.6).abs() < 1e-12)
        );
        let bad = good.replace("refusal_domain = \"r\"", "refusal_domain = \"\"");
        let err = load_records(&bad).expect_err("a boundaryless rule refuses the pack");
        assert!(err.contains("without a boundary"));
    }

    #[test]
    fn reactant_slots_counts_top_level_separators_only() {
        assert_eq!(reactant_slots(""), 0);
        assert_eq!(
            reactant_slots("[C:1][Br:2].[OH-:3]>>[C:1][OH:3].[Br-:2]"),
            2
        );
        assert_eq!(reactant_slots("[CH2:1]=[CH2:2]>>[CH2:1][CH2:2]"), 1);
    }
}

#[cfg(test)]
mod schema_tests {
    use std::collections::BTreeMap;

    use super::super::*;

    fn minimal(id: &str, priority: i32, gates: GateSet) -> FamilyRecord {
        FamilyRecord {
            id: id.to_string(),
            version: 1,
            smirks: "[C:1](=[O:2])[OH:3].[OH:4][C:5]>>[C:1](=[O:2])[O:4][C:5].[OH2:3]".to_string(),
            substrates: Vec::new(),
            ledger_reactants: BTreeMap::new(),
            ledger_products: BTreeMap::new(),
            gates,
            priority,
            outcome: OutcomeModel::ToCompletion,
            rate_rows: Vec::new(),
            confidence: FamilyConfidence::CuratedFamily,
            provenance: "test".to_string(),
            refusal_domain: "test boundary".to_string(),
        }
    }

    #[test]
    fn conflict_order_is_total_and_deterministic() {
        let plain = minimal("b-plain", 0, GateSet::default());
        let gated = minimal(
            "a-gated",
            0,
            GateSet {
                medium: Some(MediumGate::Anhydrous),
                ..GateSet::default()
            },
        );
        let prioritised = minimal("z-priority", 1, GateSet::default());
        let mut set = [&plain, &gated, &prioritised];
        set.sort_by(|a, b| conflict_order(a, b));
        // Priority beats specificity beats id.
        assert_eq!(
            set.map(|r| r.id.as_str()),
            ["z-priority", "a-gated", "b-plain"]
        );
        // Reversing the input changes nothing: the order is total.
        let mut reversed = [&prioritised, &gated, &plain];
        reversed.sort_by(|a, b| conflict_order(a, b));
        assert_eq!(set.map(|r| r.id.as_str()), reversed.map(|r| r.id.as_str()));
    }

    #[test]
    fn the_lint_refuses_a_boundaryless_rule() {
        let mut r = minimal("no-boundary", 0, GateSet::default());
        r.refusal_domain = String::new();
        let problems = lint_record(&r);
        assert!(problems.iter().any(|p| p.contains("without a boundary")));
    }

    #[test]
    fn the_lint_refuses_an_instance_without_substrates() {
        let mut r = minimal("instance", 0, GateSet::default());
        r.confidence = FamilyConfidence::CuratedInstance;
        let problems = lint_record(&r);
        assert!(problems.iter().any(|p| p.contains("names none")));
    }

    #[test]
    fn records_round_trip_through_serde() {
        let r = minimal(
            "esterification",
            2,
            GateSet {
                medium: Some(MediumGate::OrganicSolvent {
                    solvent: "ethanol".into(),
                }),
                temperature_k: Some(KelvinWindow {
                    min: Some(298.15),
                    max: None,
                }),
                catalyst: Some(CatalystGate::Species {
                    key: "H2SO4".into(),
                }),
                required_groups: vec!["carboxylic_acid".into(), "alcohol".into()],
                ..GateSet::default()
            },
        );
        let json = serde_json::to_string(&r).unwrap();
        let back: FamilyRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, r.id);
        assert_eq!(back.gates.required_groups, r.gates.required_groups);
        assert!(matches!(
            back.gates.catalyst,
            Some(CatalystGate::Species { ref key }) if key == "H2SO4"
        ));
    }

    #[test]
    fn windows_admit_and_refuse() {
        let w = KelvinWindow {
            min: Some(300.0),
            max: Some(400.0),
        };
        assert!(w.admits(350.0));
        assert!(!w.admits(299.9));
        assert!(!w.admits(400.1));
        assert!(KelvinWindow::default().admits(5.0));
    }
}

#[cfg(test)]
mod extent_refusal_contract {
    use super::super::apply_extent;
    use crate::{Vessel, VesselId};

    #[test]
    fn actual_solvent_preflight_refusal_preserves_inventory_and_raw_detail() {
        let mut vessel = Vessel::new(VesselId(0), "preflight-fixture");
        let before = format!("{vessel:?}");
        let error = apply_extent(
            &mut vessel,
            &[("H+".into(), 1.0)],
            &[("water".into(), 1.0)],
            1.0,
        )
        .unwrap_err();
        assert_eq!(format!("{vessel:?}"), before);
        assert_eq!(error.phrase().key, "solver-reason.family.solvent");
        assert_eq!(
            error.to_string(),
            "insufficient solvent to supply the measured acid/base ions conservatively"
        );
    }

    #[test]
    fn actual_unknown_product_phase_keeps_the_technical_label_and_inventory() {
        let mut vessel = Vessel::new(VesselId(0), "phase-fixture");
        let before = format!("{vessel:?}");
        let label = "unregistered-product_ä";
        let error = apply_extent(&mut vessel, &[], &[(label.into(), 1.0)], 1.0).unwrap_err();
        assert_eq!(format!("{vessel:?}"), before);
        assert_eq!(error.phrase().key, "solver-reason.family.product-phase");
        assert_eq!(
            error.to_string(),
            "the registry has no species 'unregistered-product_ä' to deposit"
        );
        assert!(error
            .phrase()
            .render(crate::i18n::Locale::EN)
            .contains(label));
    }
}
