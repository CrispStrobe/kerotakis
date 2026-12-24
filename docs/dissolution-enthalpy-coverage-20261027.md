# Dissolution, hydration and reaction-heat ownership coverage (2026-10-27)

Generated from the shipped registry and the vendored USGS databases; `crates/kerotakis-phreeqc/tests/dissolution_enthalpy_coverage.rs` recomputes every row and fails if this file or `crates/kerotakis-phreeqc/tests/fixtures/dissolution-enthalpy-coverage-20261027.json` goes stale (`KERO_BLESS_COVERAGE=1` rewrites both).

## How a solid is owned

One chain, `kerotakis_phreeqc::enthalpy::solid_route`, in this order:

1. `curated` - the registry enthalpy of dissolution with the `DISSOCIATION` products.
2. `hydration:<source>:<hydroxide>` - an anhydrous oxide priced through its registry hydroxide; the two stablest phases of ONE database must balance and differ by exactly `n H2O` (`oxide + n H2O = k hydroxide`).
3. `routed` - the routed database's own neutral dissociation phase.
4. `reference:<source>:<phase>` - the stablest phase of the routed database, then wateq4f, minteq.v4, pitzer, phreeqc.dat, llnl.dat, that passes every check: stated finite non-zero 25 C `delta_h` (exact zero is a placeholder); no `e-` or elemental redox partner; atom and charge balance over every term including H+, H2O and hydrate water; every species defined on the routed database; and every species the routed database prices by a reaction (non-basis) written identically, in either direction, by the source with log K within 0.1 and delta_h within 2 kJ/mol.

5. `formation` - Hess's law over the sourced formation enthalpies of the solid and its ions (`kerotakis_core::formation`), as `solid + h H+ -> ions + w H2O`, where every participant has a value and atoms and charge close. It prices bulk reagents and the registry salts marked so below.

Anything else is a whole-step refusal (`not-modeled.aqueous-heat-unpriced`) naming the solid. Domain: 25 C, 1 bar reference reaction enthalpies, as every other term of the balance; no heat-capacity extrapolation. llnl.dat (LLNL thermo.com.V8.R6.230 as converted for PHREEQC, public domain) is carried only as the extracted rows in `crates/kerotakis-phreeqc/data/llnl-dissolution-references-20261027.json`.

## Counts (registry solids, 93)

| routed database | priced before (ef9e9632) | priced after |
|---|---|---|
| wateq4f | 20 | 41 |
| minteq.v4 | 22 | 42 |
| pitzer | 13 | 22 |

Priced after this change: wateq4f 83/157, minteq.v4 100/157, pitzer 33/157.

The "before" column counts the routes that were already owned at ef9e9632 (curated, the CaO hydration row, the routed neutral mineral); those paths are unchanged, so it is read off this table rather than recomputed.

## Every registry solid

| solid | wateq4f | minteq.v4 | pitzer |
|---|---|---|---|
| `(NH4)2CO3` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `(NH4)2SO4` | curated | curated | curated |
| `Ag` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Ag2CO3` | routed | routed | refused: a reaction species is not defined on the routed database |
| `Ag2CrO4` | refused: a reaction species is not defined on the routed database | routed | refused: a reaction species is not defined on the routed database |
| `Ag2O` | reference:wateq4f:Ag2O | reference:minteq.v4:Ag2O | refused: a reaction species is not defined on the routed database |
| `Ag3PO4` | refused: the reviewed phase states no 25 C dissolution enthalpy | routed | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `AgBr` | routed | routed | refused: a reaction species is not defined on the routed database |
| `AgCl` | curated | curated | refused: a dissociation product the routed database does not define |
| `AgI` | routed | routed | refused: a reaction species is not defined on the routed database |
| `AgIO3` | refused: a dissociation product the routed database does not define | curated | refused: a dissociation product the routed database does not define |
| `AgNO3` | curated | curated | refused: a dissociation product the routed database does not define |
| `Al` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Al(OH)3` | reference:wateq4f:Gibbsite | reference:minteq.v4:Gibbsite | refused: a reaction species is not defined on the routed database |
| `Al2(SO4)3` | curated | curated | refused: a dissociation product the routed database does not define |
| `Al2O3` | hydration:minteq.v4:Al(OH)3 | hydration:minteq.v4:Al(OH)3 | refused: a reaction species is not defined on the routed database |
| `Ba(OH)2` | formation | formation | formation |
| `BaCO3` | routed | routed | reference:wateq4f:Witherite |
| `BaCl2` | reference:llnl.dat:BaCl2 | reference:llnl.dat:BaCl2 | reference:llnl.dat:BaCl2 |
| `BaCrO4` | refused: a reaction species is not defined on the routed database | routed | refused: a reaction species is not defined on the routed database |
| `BaSO4` | routed | routed | routed |
| `C` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `CHI3` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `Ca` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Ca(CH3COO)2` | refused: a dissociation product the routed database does not define | curated | refused: a dissociation product the routed database does not define |
| `Ca(OH)2` | curated | curated | curated |
| `Ca3(PO4)2` | reference:minteq.v4:Ca3(PO4)2(beta) | routed | refused: a reaction species is not defined on the routed database |
| `CaCO3` | routed | routed | routed |
| `CaCl2` | curated | curated | curated |
| `CaO` | hydration:minteq.v4:Ca(OH)2 | hydration:minteq.v4:Ca(OH)2 | hydration:minteq.v4:Ca(OH)2 |
| `Co(NO3)2` | refused: a dissociation product the routed database does not define | curated | refused: a dissociation product the routed database does not define |
| `CoCl2` | refused: a dissociation product the routed database does not define | curated | refused: a dissociation product the routed database does not define |
| `Cu` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Cu(NO3)2` | formation | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `Cu(OH)2` | reference:wateq4f:Cu(OH)2 | reference:minteq.v4:Cu(OH)2 | refused: a reaction species is not defined on the routed database |
| `Cu2(OH)2CO3` | reference:wateq4f:Malachite | reference:minteq.v4:Malachite | refused: a reaction species is not defined on the routed database |
| `Cu2Fe(CN)6` | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `Cu2O` | reference:wateq4f:Cuprite | reference:minteq.v4:Cuprite | refused: a reaction species is not defined on the routed database |
| `Cu2S` | reference:wateq4f:Chalcocite | reference:minteq.v4:Chalcocite | refused: a reaction species is not defined on the routed database |
| `CuCl2` | curated | curated | refused: a dissociation product the routed database does not define |
| `CuO` | hydration:wateq4f:Cu(OH)2 | hydration:wateq4f:Cu(OH)2 | refused: a reaction species is not defined on the routed database |
| `CuS` | reference:wateq4f:Covellite | reference:minteq.v4:Covellite | refused: a reaction species is not defined on the routed database |
| `CuSO4` | curated | curated | refused: a dissociation product the routed database does not define |
| `Fe` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Fe(OH)2` | reference:llnl.dat:Fe(OH)2 | formation | reference:llnl.dat:Fe(OH)2 |
| `Fe(OH)3` | formation | reference:minteq.v4:Ferrihydrite | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `Fe2O3` | hydration:minteq.v4:Fe(OH)3 | hydration:minteq.v4:Fe(OH)3 | refused: a reaction species is not defined on the routed database |
| `Fe3O4` | reference:wateq4f:Magnetite | reference:minteq.v4:Magnetite | refused: a reaction species is not defined on the routed database |
| `FeCl3` | refused: a product's convention differs between the reviewed source and the routed database | reference:llnl.dat:Molysite | refused: a reaction species is not defined on the routed database |
| `FeS` | reference:llnl.dat:Troilite | refused: the reviewed phase states an exact-zero enthalpy placeholder | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `FeSO4` | reference:llnl.dat:FeSO4 | formation | reference:llnl.dat:FeSO4 |
| `H2C2O4` | refused: no vendored USGS database writes a dissolution reaction for this solid | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `H3BO3` | routed | routed | reference:pitzer:Boric_acid |
| `I2` | formation | formation | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `K` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `K2Cr2O7` | refused: a reaction species is not defined on the routed database | reference:minteq.v4:K2Cr2O7 | refused: a reaction species is not defined on the routed database |
| `K2CrO4` | refused: a reaction species is not defined on the routed database | routed | refused: a reaction species is not defined on the routed database |
| `K2SO4` | reference:llnl.dat:Arcanite | reference:llnl.dat:Arcanite | routed |
| `K3Fe(CN)6` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `K4Fe(CN)6` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `KBr` | curated | curated | curated |
| `KCl` | curated | curated | curated |
| `KClO3` | refused: no vendored USGS database writes a dissolution reaction for this solid | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `KHSO4` | refused: the reviewed phase states an exact-zero enthalpy placeholder | refused: the reviewed phase states an exact-zero enthalpy placeholder | refused: the reviewed phase states an exact-zero enthalpy placeholder |
| `KI` | formation | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `KIO3` | refused: no vendored USGS database writes a dissolution reaction for this solid | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `KMnO4` | curated | curated | refused: a dissociation product the routed database does not define |
| `KNO2` | formation | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `KNO3` | reference:llnl.dat:Niter | reference:llnl.dat:Niter | refused: a reaction species is not defined on the routed database |
| `KOH` | curated | curated | curated |
| `Mg` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Mg(OH)2` | reference:wateq4f:Brucite | reference:minteq.v4:Brucite | routed |
| `MgCO3` | routed | routed | routed |
| `MgCl2` | curated | curated | curated |
| `MgO` | hydration:minteq.v4:Mg(OH)2 | hydration:minteq.v4:Mg(OH)2 | hydration:minteq.v4:Mg(OH)2 |
| `MgSO4` | reference:llnl.dat:MgSO4 | reference:llnl.dat:MgSO4 | reference:llnl.dat:MgSO4 |
| `MnO2` | refused: the reviewed phase dissolves by redox, not by dissociation | refused: the reviewed phase states an exact-zero enthalpy placeholder | refused: the reviewed phase dissolves by redox, not by dissociation |
| `NH4Cl` | curated | curated | curated |
| `NH4NO3` | curated | curated | refused: a dissociation product the routed database does not define |
| `Na` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Na2B4O7` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `Na2CO3` | curated | curated | curated |
| `Na2S` | formation | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `Na2S2O3` | refused: no vendored USGS database writes a dissolution reaction for this solid | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `Na2SO3` | refused: no vendored USGS database writes a dissolution reaction for this solid | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `Na2SO4` | curated | curated | curated |
| `Na3PO4` | curated | curated | refused: a dissociation product the routed database does not define |
| `NaBr` | reference:llnl.dat:NaBr | reference:llnl.dat:NaBr | reference:llnl.dat:NaBr |
| `NaCl` | curated | curated | curated |
| `NaHCO3` | curated | curated | curated |
| `NaHSO3` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `NaHSO4` | formation | formation | formation |
| `NaNO2` | formation | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `NaNO3` | formation | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `NaOAc` | refused: a dissociation product the routed database does not define | curated | refused: a dissociation product the routed database does not define |
| `NaOH` | curated | curated | curated |
| `Ni(OH)2` | reference:wateq4f:Ni(OH)2 | reference:minteq.v4:Ni(OH)2 | refused: a reaction species is not defined on the routed database |
| `PE` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `PET` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `PP` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `PS` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `PVA` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `Pb` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Pb(NO3)2` | curated | curated | refused: a dissociation product the routed database does not define |
| `PbCO3` | routed | routed | refused: a reaction species is not defined on the routed database |
| `PbCrO4` | refused: a reaction species is not defined on the routed database | routed | refused: a reaction species is not defined on the routed database |
| `PbI2` | routed | routed | refused: a reaction species is not defined on the routed database |
| `PbO` | reference:wateq4f:Litharge | reference:minteq.v4:Litharge | refused: a reaction species is not defined on the routed database |
| `PbS` | reference:wateq4f:Galena | reference:minteq.v4:Galena | refused: a reaction species is not defined on the routed database |
| `PbSO4` | routed | routed | refused: a reaction species is not defined on the routed database |
| `Prussian_blue` | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `S` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `SiO2` | reference:wateq4f:Quartz | reference:minteq.v4:Quartz | reference:wateq4f:Quartz |
| `Zn` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `Zn(OH)2` | reference:wateq4f:Zn(OH)2-e | reference:minteq.v4:Zn(OH)2(epsilon) | refused: a reaction species is not defined on the routed database |
| `Zn2Fe(CN)6` | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `ZnCO3` | routed | routed | refused: a reaction species is not defined on the routed database |
| `ZnO` | hydration:wateq4f:Zn(OH)2 | hydration:wateq4f:Zn(OH)2 | refused: a reaction species is not defined on the routed database |
| `ZnS` | reference:wateq4f:Sphalerite | reference:minteq.v4:Sphalerite | refused: a reaction species is not defined on the routed database |
| `ZnSO4` | curated | curated | refused: a dissociation product the routed database does not define |
| `activated_charcoal` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `antlerite` | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states an exact-zero enthalpy placeholder | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `ascorbic_acid` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `atacamite` | reference:wateq4f:Atacamite | reference:minteq.v4:Atacamite | refused: a reaction species is not defined on the routed database |
| `bischofite` | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `brochantite` | reference:minteq.v4:Brochantite | reference:minteq.v4:Brochantite | refused: the reviewed phase states no 25 C dissolution enthalpy |
| `casein` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `cellulose` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `chalcanthite` | reference:wateq4f:Chalcanthite | reference:minteq.v4:Chalcanthite | refused: a reaction species is not defined on the routed database |
| `chlorophyll` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `citric_acid` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `cobalt_nitrate_hexahydrate` | refused: no vendored USGS database writes a dissolution reaction for this solid | formation | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `dehydroascorbic_acid` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `diamond` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `dry_ice` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `epsomite` | reference:wateq4f:Epsomite | reference:minteq.v4:Epsomite | reference:wateq4f:Epsomite |
| `fructose` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `glucose` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `graphite` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `gypsum` | reference:wateq4f:Gypsum | reference:minteq.v4:Gypsum | reference:wateq4f:Gypsum |
| `hair_pigment` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `hair_pigment_ox` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `hydroxylapatite` | reference:wateq4f:Hydroxyapatite | reference:wateq4f:Hydroxyapatite | refused: a reaction species is not defined on the routed database |
| `lactose` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `langite` | reference:wateq4f:Langite | reference:minteq.v4:Langite | refused: a reaction species is not defined on the routed database |
| `luminol` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `malic_acid` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `maltose` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `naphthalene` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `nylon` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `octacalcium_phosphate` | refused: the reviewed phase states an exact-zero enthalpy placeholder | refused: the reviewed phase states an exact-zero enthalpy placeholder | refused: the reviewed phase states an exact-zero enthalpy placeholder |
| `paraffin` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `starch` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `sucrose` | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution | refused: a molecular solute with no reviewed enthalpy of dissolution |
| `tartaric_acid` | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid | refused: no vendored USGS database writes a dissolution reaction for this solid |
| `uranium` | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving | refused: an elemental or condensed-gas solid changes state by redox or phase routing, not by dissolving |
| `urea` | molecular:registry | molecular:registry | molecular:registry |

## Reaction heats per declared extent

`kerotakis_core::reaction_heat` owns every heat-carrying reaction row: a kinetic row takes the heat of its written equation from the formation enthalpies in `kerotakis_core::formation`; a reference heat entered by hand is stated with its basis (per extent, or per mole of a named participant) and the heat per extent is derived as reference x |coefficient| in the equation the integrator advances. A positive number is heat given off. `peroxide-melanin-bleach` has no heat, because the pigment has no formation enthalpy. `reaction_heat::audit()` enumerates the rows; its tests fail on an unresolved basis, a non-finite per-extent heat, or a kinetic row left without a heat although its participants are known.

Hand-entered against derived: peroxide decomposition is entered as 98.2 kJ per mole, which belongs to neat liquid peroxide (NBS: 98.05). For the dissolved molecule, which is what the bench holds, the tables give 94.66, so the bench releases 3.7 % too much heat. The entry is kept until its calibrated lessons are reviewed. The two permanganate rows were already computed this way and are unchanged.

| family | row | basis | coefficient | per extent |
|---|---|---|---|---|
| kinetics | `peroxide-decomposition` | 98.2 kJ per mol H2O2 (PR #850) | 2 | 196.4 kJ |
| kinetics | `thiosulfate-acid` | formation enthalpies (NBS tables) | 1 | -65.84 kJ |
| kinetics | `iodide-peroxide-clock` | formation enthalpies (NBS tables) | 1 | 247.51 kJ |
| kinetics | `iodide-peroxide-clock-direct` | formation enthalpies (NBS tables) | 1 | 247.51 kJ |
| kinetics | `iodate-bisulfite-clock` | formation enthalpies (NBS tables) | 1 | 617.33 kJ |
| kinetics | `iron-corrosion` | formation enthalpies (NBS tables) | 1 | 1648.4 kJ |
| kinetics | `zinc-corrosion` | formation enthalpies (NBS tables) | 1 | 712.74 kJ |
| kinetics | `iron-acid-dissolution` | formation enthalpies (NBS tables) | 1 | 89.1 kJ |
| kinetics | `zinc-acid-dissolution` | formation enthalpies (NBS tables) | 1 | 153.89 kJ |
| kinetics | `aluminium-acid-dissolution` | formation enthalpies (NBS tables) | 1 | 1062 kJ |
| kinetics | `iron-sulfite-air-corrosion` | formation enthalpies (NBS tables) | 1 | 675.39 kJ |
| kinetics | `iron-citrate-air-oxidation` | formation enthalpies (NBS tables) | 1 | 1227.75 kJ |
| kinetics | `copper-citrate-air-oxidation` | formation enthalpies (NBS tables) | 1 | 327.94 kJ |
| kinetics | `iron-two-air-oxidation` | formation enthalpies (NBS tables) | 1 | 185.92 kJ |
| kinetics | `iron-two-hydroxide-air-oxidation` | formation enthalpies (NBS tables) | 1 | 444.34 kJ |
| kinetics | `iron-two-carbonate-air-oxidation` | formation enthalpies (NBS tables) | 1 | 269.94 kJ |
| kinetics | `permanganate-sucrose` | formation enthalpies (NBS tables, NIST WebBook) | 1 | 33413.75 kJ |
| kinetics | `permanganate-fructose` | formation enthalpies (NBS tables, NIST WebBook) | 1 | 16646.45 kJ |
| kinetics | `nitrous-acid-peroxide` | formation enthalpies (NBS tables) | 1 | 195.06 kJ |
| kinetics | `ammonium-nitrite` | formation enthalpies (NBS tables) | 1 | 334.55 kJ |
| combustion | `paraffin` | -dHc per mol fuel | 1 | 16224 kJ |
| combustion | `cellulose` | -dHc per mol fuel | 1 | 2810 kJ |
| combustion | `sucrose` | -dHc per mol fuel | 1 | 5640 kJ |
| combustion | `dodecane` | -dHc per mol fuel | 1 | 8087 kJ |
| combustion | `hexadecane` | -dHc per mol fuel | 1 | 10699 kJ |
| combustion | `ethanol` | -dHc per mol fuel | 1 | 1366.91 kJ |
| combustion | `methanol` | -dHc per mol fuel | 1 | 726.62 kJ |
| combustion | `propanone` | -dHc per mol fuel | 1 | 1788.62 kJ |
| combustion | `hexane` | -dHc per mol fuel | 1 | 4163.17 kJ |
| combustion | `glucose` | -dHc per mol fuel | 1 | 2803 kJ |
| combustion | `fructose` | -dHc per mol fuel | 1 | 2810 kJ |
| combustion | `ethyl_acetate` | -dHc per mol fuel | 1 | 2238 kJ |
| combustion | `propan_1_ol` | -dHc per mol fuel | 1 | 2021 kJ |
| combustion | `isopropanol` | -dHc per mol fuel | 1 | 2006 kJ |
| combustion | `butan_1_ol` | -dHc per mol fuel | 1 | 2670 kJ |
| combustion | `butan_2_ol` | -dHc per mol fuel | 1 | 2661 kJ |
| combustion | `tert_butanol` | -dHc per mol fuel | 1 | 2644 kJ |
| combustion | `pentan_1_ol` | -dHc per mol fuel | 1 | 3331 kJ |
| gas-pack:h2-o2-skeletal-v1 | every reaction with formation enthalpies | per extent (sum of coefficient x dfH) | as written | derived |
| gas-pack:co-h2-wet-v1 | every reaction with formation enthalpies | per extent (sum of coefficient x dfH) | as written | derived |
| gas-pack:hydrocarbon-global-v1 | every reaction with formation enthalpies | per extent (sum of coefficient x dfH) | as written | derived |

No other curated kinetic reaction carries a reaction heat; those rows release none.

