//! The bulk reagent rows' declared database phases (`dbphase` column of
//! `data/registry/bulk/reagents-v1.tsv`), checked against the shipped
//! databases in both directions.
//!
//! A bulk solid takes part in equilibrium only through a phase its row
//! declares. So every declaration must name a real, non-gas phase whose
//! exact composition and hydrate count IS that solid, and every
//! composition match an undeclared row has must show up here as a review
//! item instead of silently becoming a newly posed phase (which is how the
//! first import changed PbCl2 -> PbS and the silver series behind
//! everyone's back).

use kerotakis_core::precision;
use kerotakis_core::species::Phase;
use kerotakis_phreeqc::dbindex::{parse_formula, split_hydrate};
use kerotakis_phreeqc::derived::{self, DB_TAGS};

#[test]
fn every_declared_bulk_phase_is_that_solid_in_a_routed_database() {
    let mut bad = Vec::new();
    for (key, phase) in precision::bulk_database_phase_declarations() {
        let found = DB_TAGS.iter().any(|tag| {
            derived::index_for(tag)
                .phases
                .get(*phase)
                .is_some_and(|info| {
                    !info.is_gas
                        && derived::registry_solid_for(&info.composition, info.waters) == Some(*key)
                })
        });
        if !found {
            bad.push(format!("{key} -> {phase}"));
        }
    }
    assert!(
        bad.is_empty(),
        "declared but not that solid in any routed database: {bad:?}"
    );
}

#[test]
fn no_undeclared_bulk_solid_matches_a_database_phase() {
    // Rows whose `dbphase` cell records a reviewed decision not to pose.
    let tsv = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/registry/bulk/reagents-v1.tsv"
    ))
    .expect("bulk TSV");
    let declined: Vec<String> = tsv
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter(|l| {
            l.rsplit('\t')
                .next()
                .is_some_and(|c| c.starts_with("declined:"))
        })
        .filter_map(|l| l.split('\t').next().map(str::to_string))
        .collect();
    let mut unreviewed = Vec::new();
    for s in precision::bulk_registry() {
        if s.standard_phase != Phase::Solid
            || precision::bulk_database_phases(s.key).next().is_some()
            || declined.iter().any(|k| k == s.key)
        {
            continue;
        }
        let (base, waters) = split_hydrate(s.formula);
        let Some(composition) = parse_formula(&base) else {
            continue;
        };
        for tag in DB_TAGS {
            for (name, info) in &derived::index_for(tag).phases {
                if !info.is_gas && info.waters == waters && info.composition == composition {
                    unreviewed.push(format!("{} ~ {tag}:{name}", s.key));
                }
            }
        }
    }
    assert!(
        unreviewed.is_empty(),
        "bulk solids matching a database phase without a dbphase declaration \
         (declare it, or say in the TSV why not): {unreviewed:?}"
    );
}
