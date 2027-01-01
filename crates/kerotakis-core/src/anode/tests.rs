use super::*;

fn basis_text(basis: Basis) -> &'static str {
    match basis {
        Basis::Sourced(text) | Basis::Quoted(text) | Basis::Estimate(text) => text,
    }
}

#[test]
fn every_published_value_names_where_it_can_be_read() {
    let mut all = vec![
        ELECTRODE_AREA_BASIS,
        DIFFUSION_LAYER_BASIS,
        PAPER_CONTACT_BASIS,
        ION_ACTIVITY_FLOOR_BASIS,
        E0_O2_WATER_BASIS,
    ];
    all.extend(KINETICS.iter().map(|r| r.basis));
    all.extend(METAL_KINETICS.iter().map(|r| r.basis));
    all.extend(SOLUTES.iter().map(|r| r.diffusivity_basis));
    for row in PASSIVATION {
        all.extend([row.ph_basis, row.inhibitor_basis]);
    }
    for row in BREAKDOWN {
        all.extend([row.hydroxide_basis, row.alkalinity_basis]);
    }
    for basis in all {
        let text = basis_text(basis);
        assert!(!text.is_empty());
        if let Basis::Sourced(text) | Basis::Quoted(text) = basis {
            assert!(
                ["https://", "doi:", "vendor/"]
                    .iter()
                    .any(|m| text.contains(m)),
                "{text}"
            );
        }
    }
}

#[test]
fn every_solute_has_kinetics_on_both_surfaces() {
    for route in SOLUTES.iter().map(|s| s.route).chain([AnodeRoute::Water]) {
        for surface in [AnodeSurface::Carbon, AnodeSurface::OxidisedMetal] {
            assert_eq!(
                KINETICS
                    .iter()
                    .filter(|r| r.route == route && r.surface == surface)
                    .count(),
                1
            );
        }
    }
}

#[test]
fn solutes_are_listed_by_rising_potential() {
    assert!(SOLUTES.windows(2).all(|p| p[0].e0_v < p[1].e0_v));
}
