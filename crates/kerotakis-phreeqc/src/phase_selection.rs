//! Static phase selection for auditing the equilibrium input. A name here
//! does not imply that the vessel is saturated or that the solid will form.
use crate::{aqueous, databases, dbindex::DbIndex, derived};
use kerotakis_core::{
    solubility,
    species::{self, Phase},
    units::Kelvin,
};
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    Direct,
    LocalPolymorph,
    Borrowed,
    Excluded,
    Missing,
}

#[derive(Debug, Serialize)]
pub struct Definition {
    pub name: &'static str,
    /// Dissolution reaction as written in this database, at reference conditions.
    pub log_k: Option<f64>,
    /// Separate an extension from an upstream entry with an unstated constant.
    pub upstream_present: bool,
    pub upstream_log_k: Option<f64>,
    pub fresh_preference: bool,
    pub dissolution_kj_per_mol: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct DatabaseSelection {
    pub database: &'static str,
    /// Name used to translate a candidate for this database, before vessel gates.
    pub input_phase: Option<&'static str>,
    pub resolution: Resolution,
    /// The exact donor reaction and temperature terms used by the input writer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfer: Option<&'static derived::Transfer>,
    /// Used when the original candidate name is unavailable.
    pub local_preference: Option<&'static str>,
    pub definitions: Vec<Definition>,
}

/// Pure-water reference for salts governed by the bench crystallisation
/// curve. A database phase can still supply thermodynamic data.
#[derive(Debug, Serialize)]
pub struct SaltCurve {
    pub dissolves: &'static str,
    pub temperature_c: f64,
    pub range_c: [f64; 2],
    pub in_range: bool,
    pub crystal: Option<&'static str>,
    pub waters_per_crystal: Option<f64>,
    pub dry_g_per_kg_water: f64,
    pub mol_per_kg_water: f64,
    pub waits_for_a_seed: bool,
    pub source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub also_from: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps_from: Option<&'static str>,
}

impl SaltCurve {
    fn at(row: &'static solubility::Row, requested_c: Option<f64>) -> Option<Self> {
        let points = &row.grams_per_kg;
        let range_c = [points.first()?.0, points.last()?.0];
        let temperature_c = requested_c.unwrap_or_else(|| Kelvin::STANDARD.to_celsius());
        let in_range =
            temperature_c.is_finite() && (range_c[0]..=range_c[1]).contains(&temperature_c);
        if requested_c.is_some() && !in_range {
            return None;
        }
        let temperature = Kelvin::from_celsius(temperature_c);
        let crystal = row.crystal_at(temperature.0);
        let dry_g_per_kg_water = row.grams_per_kg_at(temperature.0);
        Some(Self {
            dissolves: &row.dissolves,
            temperature_c,
            range_c,
            in_range,
            crystal,
            waters_per_crystal: crystal.map(solubility::crystal_water),
            dry_g_per_kg_water,
            mol_per_kg_water: dry_g_per_kg_water / row.dry_g_per_mol(),
            waits_for_a_seed: row.waits_for_a_seed,
            source: &row.source,
            also_from: row.also_from.as_deref(),
            steps_from: row.steps_from.as_deref(),
        })
    }
}

#[derive(Debug, Serialize)]
pub struct Selection {
    pub solid: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salt_curve: Option<SaltCurve>,
    pub candidate: Option<&'static str>,
    /// Registry gate only. Reaction-specific exceptions depend on the vessel.
    pub forms_only_above_k: Option<f64>,
    pub databases: [DatabaseSelection; 3],
}

/// Keep excluded definitions visible without admitting them to equilibrium.
/// Always use the input writer's translation, including reviewed imports.
pub fn selection(key: &str) -> Option<Selection> {
    report(key, None)
}

/// Read an explicit point only inside a runtime salt curve. The database
/// definitions retain their reference constants at every query temperature.
pub fn selection_at_curve_c(key: &str, celsius: f64) -> Option<Selection> {
    report(key, Some(celsius))
}

fn report(key: &str, curve_c: Option<f64>) -> Option<Selection> {
    let data = species::lookup_key(key)?;
    if data.standard_phase != Phase::Solid {
        return None;
    }
    let solid = data.key;
    let salt_curve = match solubility::row_for(solid) {
        Some(row) => Some(SaltCurve::at(row, curve_c)?),
        None if curve_c.is_some() => return None,
        None => None,
    };
    let candidate = derived::candidate_phases()
        .iter()
        .find(|p| p.species == solid)
        .map(|p| p.name.as_str());
    let databases = derived::DB_TAGS.map(|database| {
        let index = derived::index_for(database);
        let upstream = DbIndex::parse(match database {
            "wateq4f" => databases::WATEQ4F,
            "minteq.v4" => databases::MINTEQ_V4,
            "pitzer" => databases::PITZER,
            _ => unreachable!("unknown database in DB_TAGS"),
        });
        let definitions: Vec<_> = index
            .phases
            .iter()
            .filter(|(_, info)| {
                !info.is_gas
                    && derived::registry_solid_matching(&info.composition, info.waters)
                        == Some(solid)
            })
            .map(|(name, info)| Definition {
                name,
                log_k: info.log_k,
                dissolution_kj_per_mol: info.delta_h_kj,
                upstream_present: upstream.has_phase(name),
                upstream_log_k: upstream.phases.get(name).and_then(|entry| entry.log_k),
                fresh_preference: derived::fresh_precipitate_rank(solid, name) < 0.,
            })
            .collect();
        let input_phase = candidate.and_then(|name| aqueous::posed_phase(name, database));
        let resolution = match input_phase {
            Some(name) if !index.has_phase(name) => Resolution::Borrowed,
            Some(name) if Some(name) != candidate => Resolution::LocalPolymorph,
            Some(_) => Resolution::Direct,
            None if definitions.is_empty() => Resolution::Missing,
            None => Resolution::Excluded,
        };
        DatabaseSelection {
            database,
            input_phase,
            transfer: input_phase.and_then(|name| derived::transfer(name, database)),
            resolution,
            definitions,
            local_preference: derived::routed_phase_for_solid(solid, database),
        }
    });
    Some(Selection {
        solid,
        salt_curve,
        candidate,
        forms_only_above_k: data.forms_only_above_k,
        databases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reported_copper_limit_predicts_crystals_and_their_water() {
        use kerotakis_core::{constants::WATER_MOLAR_MASS_G_PER_MOL, Bench, Moles, SpeciesId};
        let curve = selection("CuSO4").unwrap().salt_curve.unwrap();
        let molality = curve.mol_per_kg_water;
        assert_eq!(curve.waters_per_crystal, Some(5.));
        let mut bench = Bench::new();
        let vessel = &mut bench.vessels[0];
        vessel.temperature = Kelvin::STANDARD;
        let water = 100. / WATER_MOLAR_MASS_G_PER_MOL;
        vessel.deposit(SpeciesId::new("water"), Moles(water), Phase::Liquid);
        for dose in [0.1, 0.05] {
            for ion in ["Cu+2", "SO4-2"] {
                vessel.deposit(SpeciesId::new(ion), Moles(dose), Phase::Aqueous);
            }
            let crystals = solubility::crystallise(vessel);
            if dose == 0.1 {
                // At 1 mol/kg the native saturation index is already positive.
                assert!(crystals.is_empty());
                continue;
            }
            assert_eq!(crystals.len(), 1);
            let formed = &crystals[0];
            assert_eq!(curve.crystal, Some(formed.solid.0.as_str()));
            let remaining = |key: &str| {
                vessel
                    .contents
                    .iter()
                    .filter(|p| p.species.0 == key)
                    .map(|p| p.moles.0)
                    .sum::<f64>()
            };
            let kg = remaining("water") * WATER_MOLAR_MASS_G_PER_MOL / 1000.;
            assert!((remaining("water") + 5. * formed.moles.0 - water).abs() < 1e-9);
            for ion in ["Cu+2", "SO4-2"] {
                assert!((remaining(ion) + formed.moles.0 - 0.15).abs() < 1e-9);
                assert!((remaining(ion) / kg - molality).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn every_salt_curve_accepts_both_endpoints_in_celsius() {
        for row in solubility::rows() {
            let reference = SaltCurve::at(row, None).unwrap();
            assert!(reference.mol_per_kg_water.is_finite() && reference.mol_per_kg_water > 0.);
            for c in reference.range_c {
                let point = SaltCurve::at(row, Some(c)).unwrap();
                assert!(point.in_range);
                assert_eq!(point.temperature_c, c);
                assert!(point.mol_per_kg_water.is_finite() && point.mol_per_kg_water > 0.);
            }
        }
    }

    #[test]
    fn salt_curve_uses_runtime_forms_and_keeps_melt_only_rows_out() {
        let zinc = selection_at_curve_c("ZnSO4", 25.)
            .unwrap()
            .salt_curve
            .unwrap();
        assert_eq!(zinc.crystal, Some("ZnSO4·7H2O"));
        assert_eq!(zinc.waters_per_crystal, Some(7.));
        assert_eq!(zinc.dry_g_per_kg_water, 579.);
        assert_eq!(
            selection_at_curve_c("ZnSO4", 39.)
                .unwrap()
                .salt_curve
                .unwrap()
                .crystal,
            Some("ZnSO4·6H2O")
        );
        assert!(
            selection("Na2S2O3")
                .unwrap()
                .salt_curve
                .unwrap()
                .waits_for_a_seed
        );
        assert!(selection("NaCl").unwrap().salt_curve.is_none());
        assert!(!selection("KF").unwrap().salt_curve.unwrap().in_range);
        assert!(selection_at_curve_c("KF", 25.).is_none());
    }

    #[test]
    fn only_a_borrowed_phase_reports_a_donor() {
        let [wateq, minteq, _] = selection("Fe(OH)2").unwrap().databases;
        assert_eq!(wateq.resolution, Resolution::Borrowed);
        let entry = wateq.transfer.unwrap();
        assert_eq!(entry.donor, minteq.database);
        assert_eq!(entry.waters, 0.);
        assert_eq!(entry.reaction, "Fe(OH)2 + 2 H+ = Fe+2 + 2 H2O");
        assert!(entry.constants.iter().any(|line| line.contains("13.564")));
        assert!(minteq.transfer.is_none());
    }

    #[test]
    fn hydroxide_retains_all_five_constants_and_its_fresh_preference() {
        let report = selection("Zn(OH)2").unwrap();
        let [wateq, minteq, pitzer] = report.databases;
        assert_eq!(wateq.database, "wateq4f");
        assert_eq!(wateq.input_phase, Some("Zn(OH)2-a"));
        assert_eq!(minteq.input_phase, Some("Zn(OH)2(am)"));
        assert!([wateq.resolution, minteq.resolution].contains(&Resolution::LocalPolymorph));
        assert_eq!(wateq.definitions.len(), 5);
        for (suffix, k) in [
            ("a", 12.45),
            ("b", 11.75),
            ("c", 12.2),
            ("g", 11.71),
            ("e", 11.5),
        ] {
            let name = format!("Zn(OH)2-{suffix}");
            let entry = wateq.definitions.iter().find(|p| p.name == name).unwrap();
            assert_eq!(entry.log_k, Some(k));
            assert_eq!(entry.fresh_preference, suffix == "a");
        }
        assert_eq!(pitzer.input_phase, Some("Zn(OH)2-a"));
        let zinc = pitzer
            .definitions
            .iter()
            .find(|p| p.name == "Zn(OH)2-a")
            .unwrap();
        assert!(!zinc.upstream_present);
        assert!(zinc.upstream_log_k.is_none());
        assert_eq!(zinc.log_k, Some(12.45));
    }

    #[test]
    fn brine_ranking_keeps_calcite_and_independent_ammonium_heats() {
        let db = derived::index_for("pitzer");
        assert_eq!(
            derived::routed_phase_for_solid("CaCO3", "pitzer"),
            Some("Calcite")
        );
        assert_eq!(db.phases["Salammoniac"].delta_h_kj, Some(14.76));
        assert_eq!(db.phases["Mascagnite"].delta_h_kj, Some(6.56));
        assert_eq!(db.phases["Quartz"].log_k, Some(-3.98));
        assert_eq!(db.phases["Chalcedony"].log_k, Some(-3.55));
    }

    #[test]
    fn distinguishes_registry_gates_from_absence_and_exclusion() {
        assert!(selection("water").is_none());
        assert!(selection("unknown key").is_none());
        for key in ["ZnO", "CuO"] {
            let report = selection(key).unwrap();
            assert!(report.forms_only_above_k.unwrap() > 298.15);
            assert!(report.databases[0].input_phase.is_some());
        }
        for db in selection("KNO3").unwrap().databases {
            assert_eq!(db.resolution, Resolution::Missing);
            assert!(db.input_phase.is_none());
        }
        let lead = selection("Pb(OH)2").unwrap();
        assert!(lead.candidate.is_none());
        assert!(lead
            .databases
            .iter()
            .any(|d| d.resolution == Resolution::Excluded));
        assert!(lead.databases.iter().all(|d| d.input_phase.is_none()));
    }

    #[test]
    fn rejects_nonfinite_curve_temperatures() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(selection_at_curve_c("CuSO4", bad).is_none());
        }
    }
}
