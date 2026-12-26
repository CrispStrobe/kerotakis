//! PHREEQC input generation, redox coupling, and selected-output parsing.

use super::*;

#[derive(Clone, Copy)]
pub(super) enum SelectedValueFailure {
    ColumnOrCellMissing,
    NumberMalformed,
    ReaderUnavailable,
}

impl SelectedValueFailure {
    pub(super) fn phrase(self, column: &str) -> Phrase {
        let (key, en) = match self {
            Self::ColumnOrCellMissing => (
                "solver-reason.aqueous.selected-column-or-cell-missing",
                "The required selected-output column or row cell {column} is missing.",
            ),
            Self::NumberMalformed => (
                "solver-reason.aqueous.selected-number-malformed",
                "The selected-output value in column {column} is present but cannot be parsed as a number.",
            ),
            Self::ReaderUnavailable => (
                "solver-reason.aqueous.selected-reader-unavailable",
                "The selected-output reader did not provide the available value in column {column}.",
            ),
        };
        Phrase::new(key, en, vec![("column".to_string(), Slot::text(column))])
    }
}

pub(super) fn selected_value_failure(rows: &[Vec<String>], column: &str) -> SelectedValueFailure {
    let Some(index) = rows
        .first()
        .and_then(|header| header.iter().position(|name| name == column))
    else {
        return SelectedValueFailure::ColumnOrCellMissing;
    };
    if rows.len() < 2 || rows.last().and_then(|row| row.get(index)).is_none() {
        return SelectedValueFailure::ColumnOrCellMissing;
    }
    match rows
        .last()
        .and_then(|row| row.get(index))
        .unwrap()
        .parse::<f64>()
    {
        Err(_) => SelectedValueFailure::NumberMalformed,
        Ok(_) => SelectedValueFailure::ReaderUnavailable,
    }
}

pub(super) fn missing(rows: &[Vec<String>], column: &str) -> SolveError {
    SolveError::NotConverged {
        reason: Some(Box::new(
            selected_value_failure(rows, column).phrase(column),
        )),
        solver: "phreeqc-aqueous".to_string(),
        detail: format!("selected output lacks column '{column}'"),
    }
}

/// Why a readback share in some oxidation state is not booked as such.
///
/// Typed so the rule is a statement with a source, not a silent branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FrozenStateReason {
    /// The element is outside [`FAST_REDOX`], so by that curated kinetic
    /// law it keeps the oxidation state it was added in; the database's
    /// redox split against pe is an equilibrium the bench does not reach.
    /// The state is also one the registry cannot name, so booking it would
    /// refuse the whole solve (`ReadbackUnrepresented`). First case:
    /// cobalt in minteq.v4.dat, which defines `Co(3)` through
    /// `Co+3 + e- = Co+2`, log K 32.4 (its cited source Bard85: Bard,
    /// Parsons & Jordan, *Standard Potentials in Aqueous Solution*, 1985,
    /// E° = +1.92 V). Aqueous Co(III) is an oxidant strong enough to
    /// oxidise water, and air does not oxidise Co(II) in acid on a bench
    /// timescale; concentrated hydrochloric acid drove a sliver past the
    /// refusal threshold and the cobalt chloride solve failed outright.
    UnregisteredStateOfFrozenElement,
}

/// Whether the readback share of `column` (an oxidation-state column such
/// as `Co(3)`) for element `base` is a conversion the bench does not make,
/// given the element's posed states `inputs`.
///
/// Only a state that (a) belongs to an element outside [`FAST_REDOX`],
/// (b) was not itself posed, and (c) has no registry booking ion qualifies.
/// Every named state keeps its solved share, so the N/S mixed-state splits
/// the native component problem conserves are untouched, and an element
/// whose unnamed state was *fed in* (no posed state to return it to) still
/// refuses as before.
pub(super) fn frozen_state(
    base: &str,
    column: &str,
    inputs: &[(&String, f64)],
) -> Option<FrozenStateReason> {
    if FAST_REDOX.contains(&base) || derived::booking_ion(column).is_some() {
        return None;
    }
    let total_in: f64 = inputs.iter().map(|(_, n)| n).sum();
    if total_in <= 0.0 {
        return None;
    }
    let state = tagged_state(column)?;
    let posed = inputs.iter().any(|(key, _)| match tagged_state(key) {
        Some(s) => s == state,
        // A bare key books at the element's curated charge.
        None => derived::booking_ion(base)
            .and_then(|ion| kerotakis_core::stoich::parse_formula(ion).ok())
            .is_some_and(|f| f.charge as i32 == state),
    });
    (!posed).then_some(FrozenStateReason::UnregisteredStateOfFrozenElement)
}

/// Elements whose redox couples equilibrate fast enough to matter on a
/// bench, and are therefore allowed to exchange electrons with each other.
///
/// This is curated kinetics, exactly like the thermal solver's 500 K
/// stand-down and copper's metastability threshold, and for the same
/// reason: thermodynamics alone gives the wrong answer about a beaker.
/// Couple everything and a strong reductant drags pe down far enough to
/// reduce sulfate to sulfide, which is real chemistry that takes bacteria
/// and geological time and does not happen in a lesson. Couple nothing and
/// permanganate sits placidly beside iron(II), which is what this engine
/// did until now.
///
/// So: the couples a school actually titrates with are coupled, and the
/// famously sluggish ones — sulfate/sulfide, nitrate/ammonium,
/// carbonate/methane — keep the oxidation state they were added in and say
/// so. Editorial judgement (Kerotakis): the membership of this list is a
/// statement about rates that we do not compute.
pub(super) const FAST_REDOX: &[&str] = &["Fe", "Mn", "Cu", "Cr"];

/// Elements with reviewed HFO complexes in the routed databases whose bound
/// forms do not yet have a typed `SurfaceSorbate` readback. Refusing these
/// combinations is essential: letting PHREEQC bind them would remove their
/// dissolved totals while leaving no owned inventory in the vessel.
pub(super) const UNTRACKED_HFO_WATEQ_ELEMENTS: &[&str] = &[
    "Ag", "As", "B", "Ba", "Ca", "Cd", "Cu", "F", "Fe", "Mg", "Mn", "Ni", "P", "Pb", "Se", "Sr",
    "U",
];
pub(super) const UNTRACKED_HFO_MINTEQ_ELEMENTS: &[&str] = &[
    "Ag", "As", "B", "Ba", "Be", "Ca", "Cd", "Co", "Cr", "Cu", "Hg", "Mg", "Mo", "Ni", "P", "Pb",
    "Sb", "Se", "Sn", "V",
];

/// The gas phase an open vessel's redox state is set by, and its share of
/// the atmosphere. log10(0.21) = −0.68.
pub(super) const ATMOSPHERIC_OXYGEN: &str = "O2(g)";
pub(super) const ATMOSPHERIC_LOG_PO2: &str = "-0.68";
/// Effective volatile-gas partial pressure under an ideal continuous purge.
/// It is small rather than zero because equilibrium constants are logarithmic.
pub(super) const SWEPT_LOG_PARTIAL_PRESSURE: f64 = -12.0;

/// Saturation index at which a dissolved gas can form bubbles: log10 of
/// [`kerotakis_core::gas_boundary::bubble_pressure_atm`].
pub(super) fn effervescence_log_partial_pressure(vessel: &Vessel) -> f64 {
    // Vapour pressure, activity and log10 can each differ in the last
    // bits between native and wasm. Pose the derived log pressure to 12
    // decimal places (about 1.2e-12 relative precision in pressure). The
    // actual solver input is the cache key. Keep all measured quantities,
    // including the water budget of a partially frozen solution, intact.
    let si = kerotakis_core::gas_boundary::bubble_pressure_atm(vessel).log10();
    (si * 1e12).round() / 1e12
}

/// What the electrons in a vessel add up to, and the input that lets
/// PHREEQC redistribute them.
#[derive(Debug, Clone)]
pub(super) struct RedoxCoupling {
    /// Σ (oxidation state × moles) over the coupled elements, as added.
    /// Conserved by any real redox reaction, so it is what pe must be
    /// solved to reproduce.
    pub(super) target: f64,
    /// The coupled elements, for reading the answer back.
    pub(super) columns: Vec<String>,
    /// Σ |oxidation state × moles| as added — the size of the redox
    /// inventory, so the balance residual can be judged against how much
    /// there was to balance rather than against an absolute number.
    pub(super) scale: f64,
    /// The pe the electron search may extend to above the water ceiling,
    /// present only when the inventory holds an oxidant listed in
    /// `WATER_INERT_OXIDANTS` (see `water_inert_ceiling`).
    pub(super) water_inert_ceiling: Option<f64>,
    /// Respeciates one element without claiming a potential for the vessel.
    pub(super) held_only: bool,
}

/// Top of the coupled pe search where water itself sets the limit. Above
/// about pe 17 PHREEQC begins oxidising the solvent to dissolved O2 (pe 24
/// at pH 1 asks for ~10^16 mol/kg of it and the solve breaks down), so
/// nothing an ordinary solve can stand on lives higher.
pub(super) const WATER_OXIDATION_PE_CEILING: f64 = 17.0;

/// How many redefined instances of the databases are kept loaded. One
/// experiment uses two to four; the browser keeps as many.
#[cfg(any(test, feature = "engine"))]
pub(crate) const REDEFINED_INSTANCES: usize = 8;

/// The species definitions an input carries: every `SOLUTION_SPECIES` block,
/// up to the next line that starts with a keyword. `web/kerotakis.mjs` reads them
/// the same way.
#[cfg(feature = "engine")]
pub(super) fn species_redefinitions(input: &str) -> String {
    let mut inside = false;
    let mut definitions = String::new();
    for line in input.lines() {
        let word = line.split(' ').next().unwrap_or(line);
        if word.len() > 2 && word.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
            inside = word == "SOLUTION_SPECIES";
        } else if inside {
            definitions.push_str(line.trim());
            definitions.push('\n');
        }
    }
    definitions
}

/// The O(0) redefinition itself.
pub(super) const WATER_OXIDATION_HOLD: &str =
    "    2 H2O = O2 + 4 H+ + 4 e-\n        log_k -300 # water oxidation held";

/// pe per volt at 25 °C: F / (R T ln 10) = 1 / 0.05916 V.
pub(super) const PE_PER_VOLT_25C: f64 = 1.0 / 0.059_16;

/// How far above an inert oxidant's own standard pe the search may go:
/// covers acid below pH 0 and a large excess of the oxidised form
/// (+1.6 pe per pH unit and +0.2 pe per decade of MnO4-/Mn2+), so the root
/// is bracketed rather than placed.
pub(super) const WATER_INERT_PE_MARGIN: f64 = 4.0;

/// An oxidant that is strong enough to oxidise water and does not do so on
/// a bench timescale.
///
/// Thermodynamically, anything with E° above the O2/H2O couple (1.229 V)
/// takes electrons from water, and PHREEQC's equilibrium does exactly
/// that: permanganate left over past the end point of a titration came
/// back entirely as Mn(II), with the oxygen it made from water nowhere in
/// the ledger. On a bench the oxidation of water needs a catalyst and does
/// not happen: acidified permanganate and dichromate are the standard
/// solutions of volumetric analysis precisely because they keep. This is
/// curated kinetics, the same kind of statement as `FAST_REDOX` and the
/// isolated slow couples of `redox_isolation`: the listed couple stays in
/// equilibrium with every fast reductant, while water's oxidation is held
/// out of the solve.
///
/// A new inert oxidant is one row. An oxidant absent here (manganate,
/// Mn(VI), which disproportionates in acid; aqueous Co(III), which does
/// oxidise water) keeps the water ceiling and refuses an excess as before.
pub(super) struct WaterInertOxidant {
    pub(super) element: &'static str,
    /// The oxidation state that is inert toward water.
    pub(super) state: i32,
    /// Standard reduction potential of the couple, V — only used to place
    /// the top of the pe search, never as a thermodynamic constant (the
    /// database's own log K decides the speciation).
    pub(super) e0_volts: f64,
    #[allow(dead_code)] // provenance, read by people
    pub(super) source: &'static str,
}

pub(super) const WATER_INERT_OXIDANTS: &[WaterInertOxidant] = &[
    WaterInertOxidant {
        element: "Mn",
        state: 7,
        e0_volts: kerotakis_core::potential_redox::E0_MNO4,
        source: "MnO4-/Mn2+ 1.507 V, CRC Electrochemical Series (Vanýsek); standard \
                 permanganate solutions are stable in acid once free of MnO2 \
                 (Vogel's Textbook of Quantitative Chemical Analysis, 6th ed., \
                 permanganate titrimetry)",
    },
    WaterInertOxidant {
        element: "Cr",
        state: 6,
        e0_volts: kerotakis_core::potential_redox::E0_CR2O7,
        source: "Cr2O7^2-/Cr3+ 1.36 V, Bard, Parsons & Jordan, Standard Potentials \
                 in Aqueous Solution (1985); potassium dichromate is a primary \
                 standard whose acidified solutions keep indefinitely (Vogel, 6th ed., \
                 dichromate titrimetry)",
    },
];

/// The pe the coupled search may reach when `totals` carry a water-inert
/// oxidant of a coupled element: its standard pe plus the margin, the
/// highest such over the present oxidants. `None` keeps the water ceiling.
pub(super) fn water_inert_ceiling(totals: &[(String, f64)], coupled: &[&str]) -> Option<f64> {
    WATER_INERT_OXIDANTS
        .iter()
        .filter(|row| coupled.contains(&row.element))
        .filter(|row| {
            totals.iter().any(|(key, moles)| {
                *moles > 0.0
                    && key.split('(').next() == Some(row.element)
                    && tagged_state(key) == Some(row.state)
            })
        })
        .map(|row| row.e0_volts * PE_PER_VOLT_25C + WATER_INERT_PE_MARGIN)
        .filter(|pe| *pe > WATER_OXIDATION_PE_CEILING)
        .reduce(f64::max)
}

/// Held water oxidation for a coupled trial above the water ceiling: the
/// O(0) master species redefined so it never forms, the same pinning device
/// as `fast_redox_pin_block`'s log K ±50. The initial solution then carries
/// no dissolved oxygen made from the solvent, and the electron balance is
/// struck among the posed elements alone. Empty when the database's O(0)
/// master is not O2.
pub(super) fn water_oxidation_hold_block(db_tag: &str) -> String {
    match derived::index_for(db_tag).masters.get("O(0)") {
        Some(master) if master.species == "O2" => {
            format!("SOLUTION_SPECIES\n{WATER_OXIDATION_HOLD}\n")
        }
        _ => String::new(),
    }
}

/// The `SOLUTION_SPECIES` block for a posed held split: neither oxygen nor
/// methane may form, so the two held states have nothing to trade electrons
/// with and the phase step can only precipitate or dissolve each of them.
///
/// Posing the states valence-tagged fixes them in the INITIAL solution only.
/// With oxygen present at the atmospheric pe, PHREEQC's phase step then
/// oxidised iron(II) with it to feed an iron(III) solid: half a micromole of
/// iron(III) chloride in an iron(II) sulfate solution precipitated 44
/// micromoles of iron(III) hydroxide, with oxygen the ledger never booked,
/// and in a bicarbonate solution the charge ledger refused the solve. How
/// fast air oxidises iron(II) is a rate, and belongs to the kinetic rows.
///
/// `None` when the split is not `complete`, or when the database's masters
/// are not the ones this is written for; the split is then posed against the
/// atmosphere as before.
pub(super) fn held_split_isolation_block(held: &HeldRedoxSplit, db_tag: &str) -> Option<String> {
    if held.posed.is_empty() || !held.complete {
        return None;
    }
    let mut block = water_oxidation_hold_block(db_tag);
    if block.is_empty() {
        return None;
    }
    block.push_str(methane_hold(db_tag));
    Some(block)
}

/// The redefinition that keeps carbonate from turning into methane, or
/// nothing where the database's masters are not the ones it is written for.
///
/// Carbonate is a slow couple in every solve (`FAST_REDOX`), a coupled one
/// too. Left free there, a trial at low pe made methane from the soda in the
/// beaker, the solution turned strongly alkaline, iron(III) dissolved again
/// as Fe(OH)4-, and the electron balance of iron(II) beside manganese(II) had
/// no root at all.
pub(super) fn methane_hold(db_tag: &str) -> &'static str {
    let masters = &derived::index_for(db_tag).masters;
    if masters.get("C").is_some_and(|m| m.species == "CO3-2")
        && masters.get("C(-4)").is_some_and(|m| m.species == "CH4")
    {
        "    CO3-2 + 10 H+ + 8 e- = CH4 + 3 H2O\n        log_k -300 # methane held\n"
    } else {
        ""
    }
}

/// The charge of a master species that is the bare cation of `base` —
/// `None` for anything else (oxyanions, complexes): the couple synthesis
/// in `build_input_at` must not touch those.
pub(super) fn simple_cation_charge(base: &str, formula: &str) -> Option<i32> {
    let parsed = kerotakis_core::stoich::parse_formula_with(
        formula,
        kerotakis_core::stoich::FormulaDialect::PhreeqcMaster,
    )
    .ok()?;
    if parsed.counts.len() == 1
        && parsed.counts.get(base).copied() == Some(1.0)
        && parsed.charge.fract() == 0.0
        && parsed.charge != 0.0
    {
        Some(parsed.charge as i32)
    } else {
        None
    }
}

/// The element, oxygen and hydrogen counts and charge of a master species
/// holding exactly one atom of `base` and nothing besides O and H.
pub(super) fn oxo_master(base: &str, formula: &str) -> Option<(i32, i32, i32)> {
    let parsed = kerotakis_core::stoich::parse_formula_with(
        formula,
        kerotakis_core::stoich::FormulaDialect::PhreeqcMaster,
    )
    .ok()?;
    if parsed.counts.get(base).copied() != Some(1.0) {
        return None;
    }
    let o = parsed.counts.get("O").copied().unwrap_or(0.0);
    let h = parsed.counts.get("H").copied().unwrap_or(0.0);
    let expected = 1 + usize::from(o > 0.0) + usize::from(h > 0.0);
    if parsed.counts.len() != expected {
        return None;
    }
    if parsed.charge.fract() != 0.0 || o.fract() != 0.0 || h.fract() != 0.0 {
        return None;
    }
    Some((o as i32, h as i32, parsed.charge as i32))
}

/// The half-reaction defining a tagged oxidation state's master species
/// against the element's primary master, balanced with water and protons:
/// `Fe+2 = Fe+3 + 1 e-`, `Mn+2 + 4 H2O = MnO4- + 8 H+ + 5 e-`, and for an
/// oxyanion primary `CrO4-2 + 6 H+ + 3 e- = Cr(OH)2+ + 2 H2O`. `None`
/// when either species contains anything besides the element, oxygen
/// and hydrogen, or when the electron count disagrees with the tagged
/// states — the synthesis refuses rather than write a wrong reaction.
pub(super) fn pin_equation(
    base: &str,
    q_prim: i32,
    primary: &str,
    state: i32,
    master: &str,
) -> Option<String> {
    let (o_p, h_p, c_p) = oxo_master(base, primary)?;
    let (o_m, h_m, c_m) = oxo_master(base, master)?;
    // primary + water H2O = master + protons H+ + electrons e-, each term
    // moving to the other side when negative.
    let water = o_m - o_p;
    let protons = h_p + 2 * water - h_m;
    let electrons = c_m + protons - c_p;
    if electrons != state - q_prim || electrons == 0 {
        return None;
    }
    let mut lhs = primary.to_string();
    let mut rhs = master.to_string();
    if water > 0 {
        lhs += &format!(" + {water} H2O");
    }
    if protons < 0 {
        lhs += &format!(" + {} H+", -protons);
    }
    if electrons < 0 {
        lhs += &format!(" + {} e-", -electrons);
    }
    if protons > 0 {
        rhs += &format!(" + {protons} H+");
    }
    if water < 0 {
        rhs += &format!(" + {} H2O", -water);
    }
    if electrons > 0 {
        rhs += &format!(" + {electrons} e-");
    }
    Some(format!("{lhs} = {rhs}"))
}

/// The oxidation state of an element's primary master: the bare cation's
/// charge, or else the tagged state whose master IS the primary species
/// (minteq.v4 writes chromium's primary as `CrO4-2`, the same species as
/// `Cr(6)`).
pub(super) fn primary_state(
    base: &str,
    primary: &str,
    masters: &BTreeMap<String, crate::dbindex::MasterSpecies>,
) -> Option<i32> {
    simple_cation_charge(base, primary).or_else(|| {
        masters
            .iter()
            .filter(|(key, master)| {
                key.split_once('(').is_some_and(|(b, _)| b == base) && master.species == primary
            })
            .find_map(|(key, _)| tagged_state(key))
    })
}

/// The oxidation state written into an element key: `Mn(7)` → 7, `Fe` → None.
pub(super) fn tagged_state(key: &str) -> Option<i32> {
    let (_, rest) = key.split_once('(')?;
    rest.trim_end_matches(')').parse().ok()
}

/// Whether this vessel has a redox problem worth solving, and what the
/// electron budget is.
///
/// Needs at least two coupled elements *in different oxidation states than
/// each other would settle at*. A water-inert couple can also constrain the
/// potential on its own when a prior reaction left both oxidation states.
/// Solving its electron budget keeps a native reaction step from spending
/// the excess oxidant on water while reporting the species distribution.
pub(super) fn redox_coupling(problem: &Problem, db_tag: &str) -> Option<RedoxCoupling> {
    let coupling = redox_coupling_totals(&problem.totals, db_tag)?;
    // Solids take part too: tin(II) hydroxide gives electrons to dichromate.
    (coupling.held_only || can_exchange_electrons(&phase_inclusive_totals(problem), db_tag))
        .then_some(coupling)
}

/// Whether one element here can give electrons and another take them.
/// Permanganate beside iron(III) and copper(II) cannot react: all three are in
/// their highest states, and an electron search only finds the solvent.
pub(super) fn can_exchange_electrons(totals: &[(String, f64)], db_tag: &str) -> bool {
    /// Smaller amounts leave no mark on the balance (its verdict is 1e-4).
    const TRACE_SHARE: f64 = 1e-6;
    let idx = derived::index_for(db_tag);
    let held: Vec<(&str, i32, f64)> = totals
        .iter()
        .filter_map(|(key, moles)| {
            let base = redox_base(key);
            if !FAST_REDOX.contains(&base) || !idx.redox_elements.contains(base) {
                return None;
            }
            let state = tagged_state(key).or_else(|| {
                let ion = derived::booking_ion(base)?;
                Some(kerotakis_core::stoich::parse_formula(ion).ok()?.charge as i32)
            })?;
            Some((base, state, *moles))
        })
        .collect();
    let trace = TRACE_SHARE * held.iter().map(|(_, _, moles)| moles).sum::<f64>();
    let other_states = |base: &str| {
        idx.masters
            .keys()
            .filter(|master| master.contains('(') && redox_base(master) == base)
            .filter_map(|master| tagged_state(master))
            .collect::<Vec<_>>()
    };
    let any = |side: fn(&i32, &i32) -> bool| {
        held.iter().any(|(base, state, moles)| {
            *moles > trace && other_states(base).iter().any(|other| side(other, state))
        })
    };
    any(|other, held| other > held) && any(|other, held| other < held)
}

/// Whether the database, as the engine gets it, has no reaction between the
/// states of this element (`native_namespace`): nothing to pin or to find.
pub(super) fn states_are_components(base: &str, db_tag: &str) -> bool {
    db_tag == "pitzer" && crate::brine_metals::SEPARATE.contains(&base)
}

pub(super) fn redox_base(key: &str) -> &str {
    key.split('(').next().unwrap_or(key)
}

/// Oxidation-state inventory used for admission and pinning, not solution input.
/// Supplied solids remain in EQUILIBRIUM_PHASES; adding them to SOLUTION would
/// count their matter twice. Zero-amount precipitation candidates add no stock.
pub(super) fn phase_inclusive_totals(problem: &Problem) -> Vec<(String, f64)> {
    let mut totals = problem.totals.clone();
    for (name, moles, _) in &problem.phases {
        if *moles <= 0.0 {
            continue;
        }
        let Some(phase) = derived::phase_by_name(name) else {
            continue;
        };
        for (element, coefficient) in &phase.elements {
            let amount = coefficient * moles;
            if let Some((_, existing)) = totals.iter_mut().find(|(key, _)| key == element) {
                *existing += amount;
            } else {
                totals.push((element.clone(), amount));
            }
        }
    }
    totals
}

pub(super) fn redox_coupling_totals(
    totals: &[(String, f64)],
    db_tag: &str,
) -> Option<RedoxCoupling> {
    let idx = derived::index_for(db_tag);
    let mut target = 0.0;
    let mut scale = 0.0;
    let mut coupled: Vec<&str> = Vec::new();
    for (key, moles) in totals {
        let base = key.split('(').next().unwrap_or(key);
        if !FAST_REDOX.contains(&base) || !idx.redox_elements.contains(base) {
            continue;
        }
        // The oxidation state this element went in at. Usually the key
        // carries it — `Mn(7)` from permanganate — but a simple salt books
        // as a bare element, and then the state is the charge on the ion it
        // books as: iron(II) sulfate gives `Fe`, which books as Fe+2.
        // Without this, adding permanganate to iron(II) sulfate found no
        // electron budget at all and the two sat side by side unreacted.
        let state = match tagged_state(key) {
            Some(n) => n,
            None => derived::booking_ion(base)
                .and_then(|ion| kerotakis_core::stoich::parse_formula(ion).ok())
                .map(|f| f.charge as i32)?,
        };
        target += state as f64 * moles;
        scale += (state as f64 * moles).abs();
        if !coupled.contains(&base) {
            coupled.push(base);
        }
    }
    let water_inert_ceiling = water_inert_ceiling(totals, &coupled)
        .filter(|_| !water_oxidation_hold_block(db_tag).is_empty());
    match coupled.as_slice() {
        [] => return None,
        [base] => {
            let states = held_states(totals, base);
            if water_inert_ceiling.is_none()
                || states.len() < 2
                || !can_pose_held_split(totals, db_tag, base, &states)
            {
                return None;
            }
        }
        _ => {}
    }
    let mut columns: Vec<String> = Vec::new();
    for master in idx.masters.keys() {
        let Some((base, _)) = master.split_once('(') else {
            continue;
        };
        if coupled.contains(&base) && !columns.contains(master) {
            columns.push(master.clone());
        }
    }
    Some(RedoxCoupling {
        target,
        columns,
        scale,
        water_inert_ceiling,
        held_only: coupled.len() == 1,
    })
}

/// Σ (oxidation state × moles) the coupled elements moved INTO posed
/// equilibrium phases during a solve: final minus initial amount of each
/// phase, times the oxidation state of every coupled element in its
/// formula unit.
///
/// `oxidation_sum` reads dissolved totals only, and the electron target is
/// struck over dissolved totals as added (supplied solids sit in
/// `EQUILIBRIUM_PHASES`, not in `totals`). An answer that precipitated
/// iron(III) hydroxide therefore had electrons in the solid the balance did
/// not see, and the pe search compensated by leaving too much oxidant: an
/// acid-starved HCl flask with 0.005 mol FeSO4 and 0.0015 mol KMnO4 stood
/// at 0.635 mmol MnO4- instead of the 0.5 mmol stoichiometry gives
/// (2026-11-28 sweep, S1c). Counting the change in each phase closes the
/// books for any solid, at any pe.
///
/// The state comes from the phase's derived elements, which carry it in
/// the tag the dissolution books (`Fe(3)` for Fe(OH)3, fixed by the
/// hydroxide's own stoichiometry in `contribution_from_counts`). A phase
/// whose amount changed and whose composition is unknown, or which holds a
/// coupled element without a tagged state, cannot close the ledger: `None`,
/// which refuses the trial rather than guessing.
pub(super) fn solid_oxidation_delta(
    rows: &[Vec<String>],
    phases: &[(String, f64, f64)],
    columns: &[String],
) -> Option<f64> {
    let (Some(header), Some(last)) = (rows.first(), rows.last()) else {
        return Some(0.0);
    };
    let coupled = |element: &str| {
        let base = element.split('(').next().unwrap_or(element);
        columns
            .iter()
            .any(|column| column.split('(').next() == Some(base))
    };
    let mut sum = 0.0;
    for (name, initial, _) in phases {
        let Some(i) = header.iter().position(|h| h == name) else {
            continue;
        };
        let final_moles: f64 = last.get(i)?.parse().ok()?;
        if !final_moles.is_finite() || final_moles < 0.0 {
            return None;
        }
        let moved = final_moles - initial.max(0.0);
        if moved == 0.0 {
            continue;
        }
        let Some(phase) = derived::phase_by_name(name) else {
            // A gas has no entry. Carbon dioxide that fizzes off carries no
            // electrons of the coupled elements; oxygen or hydrogen would.
            let gas = kerotakis_core::stoich::parse_formula(name.strip_suffix("(g)")?).ok()?;
            let carries_electrons = gas.counts.len() == 1 || gas.counts.keys().any(|e| coupled(e));
            if carries_electrons {
                return None;
            }
            continue;
        };
        for (element, coefficient) in &phase.elements {
            if !coupled(element) {
                continue;
            }
            let state = tagged_state(element)? as f64;
            sum += state * coefficient * moved;
        }
        if !sum.is_finite() {
            return None;
        }
    }
    Some(sum)
}

/// PHREEQC's solved water mass, kg, from the last selected-output row, when
/// the run reported one.
pub(super) fn solved_water_kg(rows: &[Vec<String>]) -> Option<f64> {
    let (header, last) = (rows.first()?, rows.last()?);
    let i = header.iter().position(|h| h == "mass_H2O")?;
    let kg: f64 = last.get(i)?.parse().ok()?;
    (kg.is_finite() && kg > 0.0).then_some(kg)
}

/// Whether any coupled element is held in two oxidation states, each above what
/// two passes can tell apart. Only then does the solution set its own pe.
pub(super) fn holds_a_couple(rows: &[Vec<String>], columns: &[String]) -> bool {
    let (Some(header), Some(last)) = (rows.first(), rows.last()) else {
        return false;
    };
    let present: Vec<&str> = columns
        .iter()
        .filter(|column| {
            header
                .iter()
                .position(|h| h == *column)
                .and_then(|i| last.get(i)?.parse::<f64>().ok())
                .is_some_and(|molality| molality > 1e-10)
        })
        .filter_map(|column| column.split('(').next())
        .collect();
    present
        .iter()
        .enumerate()
        .any(|(i, element)| present[..i].contains(element))
}

/// Σ (oxidation state × moles) read back from a solved distribution.
pub(super) fn oxidation_sum(rows: &[Vec<String>], columns: &[String], kgw: f64) -> Option<f64> {
    if rows.len() < 2 || columns.is_empty() || !kgw.is_finite() || kgw <= 0.0 {
        return None;
    }
    let header = rows.first()?;
    let last = rows.last()?;
    let mut sum = 0.0;
    for (requested, column) in columns.iter().enumerate() {
        // A partial or ambiguous projection cannot close an electron ledger.
        if columns[..requested].contains(column) {
            return None;
        }
        let i = header.iter().position(|h| h == column)?;
        if header[i + 1..].contains(column) {
            return None;
        }
        let molality: f64 = last.get(i)?.parse().ok()?;
        if !molality.is_finite() || molality < 0.0 {
            return None;
        }
        let state = tagged_state(column)? as f64;
        sum += state * molality * kgw;
        if !sum.is_finite() {
            return None;
        }
    }
    Some(sum)
}

/// The per-oxidation-state totals worth asking for.
///
/// PHREEQC will report an element split across its oxidation states if you
/// name them — `-totals Fe(2) Fe(3)` — and that split *is* the observable
/// of every redox experiment: half the iron oxidised, all the manganese
/// reduced. The states themselves come from the database's master-species
/// block rather than a list of ours, so a database that knows more redox
/// chemistry than we do is not silently cut down to what we thought of.
pub(super) fn valence_totals(problem: &Problem, db_tag: &str) -> Vec<String> {
    let idx = derived::index_for(db_tag);
    let present: Vec<&str> = problem
        .elements
        .iter()
        .map(|el| el.split('(').next().unwrap_or(el))
        .filter(|el| idx.redox_elements.contains(*el))
        // Hydrogen and oxygen have oxidation states in every database and
        // are in every aqueous solution; reporting their split would be
        // noise, not chemistry.
        .filter(|el| *el != "H" && *el != "O")
        .collect();
    let mut out: Vec<String> = Vec::new();
    for master in idx.masters.keys() {
        let Some((base, _)) = master.split_once('(') else {
            continue;
        };
        if present.contains(&base) && !out.contains(master) {
            out.push(master.clone());
        }
    }
    out
}

/// The charge-balanced pH line every built `SOLUTION` carries; 7 is only
/// the starting estimate for the charge-balance unknown.
#[cfg(feature = "engine")]
pub(super) const INITIAL_PH_ESTIMATE_LINE: &str = "    pH        7  charge\n";
/// Starting estimates tried, in order, when the initial solution refuses
/// to converge from pH 7 (see `run_raw`).
#[cfg(feature = "engine")]
pub(super) const ALTERNATE_INITIAL_PH_LINES: [&str; 5] = [
    "    pH        11  charge\n",
    "    pH        3  charge\n",
    "    pH        1  charge\n",
    "    pH        5  charge\n",
    "    pH        9  charge\n",
];

pub(super) fn build_input(vessel: &Vessel, problem: &Problem, db_tag: &str) -> String {
    build_input_at(vessel, problem, db_tag, None)
}

/// The name `db_tag` must be asked about to pose the solid the candidate
/// list calls `name`, or `None` when that database cannot represent it at
/// all.
///
/// The candidate list is database-blind on purpose; the input is not. A
/// name the routed database defines passes through — this includes gases
/// like `CO2(g)`, which the mineral map never holds. A name it lacks is
/// translated to that database's own polymorph of the same solid: the fix
/// for iron hydroxide sitting at SI +27 while the input asked wateq4f for a
/// phase only minteq defines. No polymorph but a reviewed foreign
/// definition (injected by `foreign_phase_definitions`) → posed as itself.
/// No definition at all → `None`, and that is exactly the case where the
/// honesty pass's supersaturation note is the right answer.
///
/// Every path that poses a phase goes through here. They did not used to:
/// the MIX builder kept only names the routed database defines natively, so
/// two solutions combined by fraction could not grow a precipitate the same
/// reagents in one beaker did.
pub(super) fn posed_phase<'a>(name: &'a str, db_tag: &str) -> Option<&'a str> {
    if derived::index_for(db_tag).has_phase(name) {
        Some(name)
    } else if let Some(alt) = derived::phase_in_db(name, db_tag) {
        Some(alt)
    } else if derived::foreign_phase_definition(name, db_tag).is_some() {
        Some(name)
    } else {
        None
    }
}

/// The `PHASES` blocks a routed database needs before anything in the input
/// may reference a reviewed foreign phase.
///
/// PHREEQC accepts PHASES blocks in the input stream, and the injected
/// definition carries the home database's log K (see
/// `derived::foreign_phase_definition`). This is how ferrous hydroxide is
/// posable on wateq4f, which does not define it, without rerouting the
/// whole solve — rerouting made the answer depend on the order reagents
/// were added in.
pub(super) fn foreign_phase_definitions(phases: &[(String, f64, f64)], db_tag: &str) -> String {
    let mut block = String::new();
    for (phase, ..) in phases {
        if let Some(definition) = derived::foreign_phase_definition(phase, db_tag) {
            if !block.contains(definition.as_str()) {
                block.push_str(&definition);
            }
        }
    }
    block
}

pub(super) fn phase_input_precision(vessel: &Vessel) -> bool {
    vessel.temperature.0 <= kerotakis_core::states::WATER_FREEZING_K
        || vessel
            .contents
            .iter()
            .any(|portion| portion.species.0 == "water" && portion.phase == Phase::Solid)
}

/// Build a PHREEQC input that defines two solutions and mixes them.
///
/// The input defines SOLUTION 1 from vessel A and SOLUTION 2 from vessel B,
/// each with their own END block so they are speciated independently. Then
/// a MIX block combines them by the given fractions into solution 3, which
/// is saved and read back through SELECTED_OUTPUT.
///
/// `merged` is the mixture's own `Problem`: its phases have already been
/// reconciled with the routed database by `posed_phase`, exactly as
/// `setup_problem` reconciles the direct path's candidates, and the names
/// there are the names PHREEQC is asked about and the names the readback
/// reads back.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_mix_input(
    vessel_a: &Vessel,
    problem_a: &Problem,
    vessel_b: &Vessel,
    problem_b: &Problem,
    frac_a: f64,
    frac_b: f64,
    db_tag: &str,
    merged: &Problem,
    phase_precision: bool,
) -> String {
    use std::fmt::Write;
    let mut input = String::new();
    // One cold/icy source or receiver makes the entire MIX transaction
    // phase-sensitive: preserve both sources' analytical water budgets.
    let phase_precision =
        phase_precision || phase_input_precision(vessel_a) || phase_input_precision(vessel_b);
    // A reviewed foreign phase is defined before anything references it —
    // the same injection the direct path makes.
    input.push_str(&foreign_phase_definitions(&merged.phases, db_tag));
    // And the same pin, over the merged totals. Posing a phase is what
    // makes it necessary — PHREEQC's reaction step redistributes an
    // uncoupled element across its states against pe on any step that has
    // one — so this path acquired the gap the moment it started posing
    // phases at all: iron poured in as iron(III) came back part iron(II),
    // and that part was outside the mass balance the readback closes.
    // Where the merged problem would be *coupled* the direct path pins
    // nothing and bisects pe instead; MIX has no coupled solve, so it
    // leaves that case exactly as it was rather than pinning an answer the
    // direct path would have solved for.
    if redox_coupling(merged, db_tag).is_none() {
        input.push_str(&fast_redox_pin_block(&merged.totals, db_tag));
    }
    // A fast element the merged ledger holds in two states is posed from
    // that split, not from an O2(g) pe — the same rule as `build_input_at`.
    let held = held_redox_split(&merged.totals, db_tag);
    if let Some(block) = held_split_isolation_block(&held, db_tag) {
        input.push_str(&block);
    }

    // SELECTED_OUTPUT is stated *before* the first simulation, and that
    // placement is load-bearing rather than cosmetic.
    //
    // A `SELECTED_OUTPUT` definition outlives the input that made it: it
    // survives `DELETE -all` (which clears numbered reactants, not output
    // definitions) and therefore the whole reset the engine pool does
    // between runs. This input is three simulations in one run, and with
    // the block written last the first two punched their rows under
    // *whatever the previous solve on this engine instance had defined* —
    // so the accumulated selected output opened with a stale heading row
    // and only later carried this input's own. `rows.first()` is the
    // heading and `rows.last()` is the answer, and they came from
    // different definitions: the readback then asked for a column by the
    // wrong name ("selected output lacks column 'Na'") or, worse, read a
    // real number from the wrong column. Stated up front, one definition
    // covers every punch in the run and heading and answer agree.
    //
    // This is why the MIX solve had never once completed: `Bench` treats a
    // failed MIX as advisory and re-solves the target through the direct
    // path, so the only symptom was a second engine call.
    input.push_str(&mix_selected_output(merged, db_tag));

    // SOLUTION 1 — vessel A.
    let temp_a_c = vessel_a.temperature.to_celsius();
    writeln!(input, "SOLUTION 1").unwrap();
    writeln!(input, "    units     mol/kgw").unwrap();
    if phase_precision {
        writeln!(input, "    temp      {temp_a_c:.16e}").unwrap();
    } else {
        writeln!(input, "    temp      {temp_a_c:.4}").unwrap();
    }
    writeln!(input, "    pH        7  charge").unwrap();
    // Molalities below use the unrounded kgw; write that same solvent mass.
    writeln!(input, "    water     {:.16e}", problem_a.kgw).unwrap();
    if vessel_a.uses_atmospheric_reservoir()
        && derived::index_for(db_tag).has_phase(ATMOSPHERIC_OXYGEN)
        && held.posed.is_empty()
    {
        writeln!(
            input,
            "    pe        4  {ATMOSPHERIC_OXYGEN}  {ATMOSPHERIC_LOG_PO2}"
        )
        .unwrap();
    }
    for (el, moles) in &problem_a.totals {
        let el = held_split_key(el, &held);
        writeln!(input, "    {el} {:.12e}", moles / problem_a.kgw).unwrap();
    }
    writeln!(input, "END").unwrap();

    // SOLUTION 2 — vessel B.
    let temp_b_c = vessel_b.temperature.to_celsius();
    writeln!(input, "SOLUTION 2").unwrap();
    writeln!(input, "    units     mol/kgw").unwrap();
    if phase_precision {
        writeln!(input, "    temp      {temp_b_c:.16e}").unwrap();
    } else {
        writeln!(input, "    temp      {temp_b_c:.4}").unwrap();
    }
    writeln!(input, "    pH        7  charge").unwrap();
    writeln!(input, "    water     {:.16e}", problem_b.kgw).unwrap();
    if vessel_b.uses_atmospheric_reservoir()
        && derived::index_for(db_tag).has_phase(ATMOSPHERIC_OXYGEN)
        && held.posed.is_empty()
    {
        writeln!(
            input,
            "    pe        4  {ATMOSPHERIC_OXYGEN}  {ATMOSPHERIC_LOG_PO2}"
        )
        .unwrap();
    }
    for (el, moles) in &problem_b.totals {
        let el = held_split_key(el, &held);
        writeln!(input, "    {el} {:.12e}", moles / problem_b.kgw).unwrap();
    }
    writeln!(input, "END").unwrap();

    // MIX — combine them by fraction.
    writeln!(input, "MIX 1").unwrap();
    writeln!(input, "    1  {frac_a:.12e}").unwrap();
    writeln!(input, "    2  {frac_b:.12e}").unwrap();
    writeln!(input, "SAVE solution 3").unwrap();

    // Candidate equilibrium phases for the mixed solution.
    if !merged.phases.is_empty() {
        writeln!(input, "EQUILIBRIUM_PHASES 1").unwrap();
        for (phase, ..) in &merged.phases {
            writeln!(input, "    {phase} 0 0").unwrap();
        }
    }

    writeln!(input, "END").unwrap();
    input
}

/// The `SELECTED_OUTPUT` block the MIX readback reads: the mixture's own
/// columns, asked for by the names `merged` carries.
pub(super) fn mix_selected_output(merged: &Problem, db_tag: &str) -> String {
    use std::fmt::Write;
    let mut block = String::new();
    writeln!(block, "SELECTED_OUTPUT").unwrap();
    writeln!(block, "    -reset    false").unwrap();
    writeln!(block, "    -high_precision true").unwrap();
    writeln!(block, "    -ph       true").unwrap();
    writeln!(block, "    -pe       true").unwrap();
    writeln!(block, "    -ionic_strength true").unwrap();
    writeln!(block, "    -water    true").unwrap();
    // Phase equilibrium needs numerical activity, not the four-digit report.
    writeln!(block, "    -activities H2O").unwrap();
    // Element totals, plus the per-oxidation-state split for any redox
    // element present — the same columns the direct path asks for. Without
    // the split, an element that moves between states inside the solve is
    // read back short by exactly the mass that moved.
    let mut totals: Vec<String> = Vec::new();
    for e in merged
        .elements
        .iter()
        .cloned()
        .chain(valence_totals(merged, db_tag))
    {
        if !totals.contains(&e) {
            totals.push(e);
        }
    }
    if !totals.is_empty() {
        writeln!(block, "    -totals   {}", totals.join(" ")).unwrap();
    }
    // The protonation split, on the same terms as the direct path: a
    // mixture that carries reduced nitrogen has to come back knowing
    // whether it is ammonia or ammonium, or decanting one beaker into
    // another would rename what is in it.
    let mut molalities: Vec<&str> = vec!["H+", "OH-"];
    for total in &totals {
        for (species, _) in derived::protonation_split(total).unwrap_or(&[]) {
            for name in derived::native_spellings(species) {
                if !molalities.contains(&name) {
                    molalities.push(name);
                }
            }
        }
        for pair in ion_pairs::holding(db_tag, total) {
            if pair.can_form(&merged.elements) && !molalities.contains(&pair.name.as_str()) {
                molalities.push(&pair.name);
            }
        }
    }
    if !molalities.is_empty() {
        writeln!(block, "    -molalities {}", molalities.join(" ")).unwrap();
    }
    if !merged.phases.is_empty() {
        let names: Vec<&str> = merged.phases.iter().map(|(p, ..)| p.as_str()).collect();
        writeln!(block, "    -equilibrium_phases {}", names.join(" ")).unwrap();
    }
    append_particle_census(&mut block);
    block
}

/// The `SOLUTION_SPECIES` block that keeps an uncoupled fast-redox element
/// in the state it was added in, or the empty string when nothing needs
/// pinning.
///
/// An uncoupled element keeps the oxidation state it was added in (see
/// FAST_REDOX) — but PHREEQC's reaction step redistributes a trace
/// across states against pe whenever any equilibrium phase is posed,
/// and the trace is not free: iron(III) formed this way hydrolyses,
/// and the water it consumed leaked from the ledger on every solve —
/// 7.6e-5 mol per pass, caught by the displacement metamorphic test as
/// an answer that depended on the order reagents were added in. The
/// state is pinned *inside* the solve instead: the couple's own log K
/// is redefined in the input stream to ±50, far enough that the other
/// state cannot carry mass. Every master holding one atom of the element
/// with only O and H is synthesized, balanced with water and protons
/// against the primary master (`pin_equation`) — also where the primary
/// itself is an oxyanion: minteq.v4 writes chromium's primary as
/// `CrO4-2`, and while that skipped the pin, acidified dichromate in an
/// open beaker was speciated as Cr(III) at the air's pe (drawn blue, not
/// orange) although the ledger kept Cr(VI).
///
/// Taken over the *problem's* totals rather than a vessel's, because the
/// MIX path needs the same pin over the merged totals of two solutions and
/// emitted none: it began posing phases before it carried this, and a
/// posed phase is exactly what makes the redistribution fire.
pub(super) fn fast_redox_pin_block(totals: &[(String, f64)], db_tag: &str) -> String {
    use std::fmt::Write;
    let idx = derived::index_for(db_tag);
    let mut pinned: Vec<&str> = Vec::new();
    let mut block = String::new();
    for (el, _) in totals {
        let base = el.split('(').next().unwrap_or(el);
        if !FAST_REDOX.contains(&base)
            || !idx.redox_elements.contains(base)
            || states_are_components(base, db_tag)
            || pinned.contains(&base)
        {
            continue;
        }
        pinned.push(base);
        // The states this element was added in, over every totals key
        // of the base. More than one distinct state without a redox
        // partner is left to the database's own equilibrium.
        let mut added: Vec<i32> = totals
            .iter()
            .filter(|(k, _)| k.split('(').next().unwrap_or(k) == base)
            .filter_map(|(k, _)| match tagged_state(k) {
                Some(s) => Some(s),
                None => derived::booking_ion(base)
                    .and_then(|ion| kerotakis_core::stoich::parse_formula(ion).ok())
                    .map(|f| f.charge as i32),
            })
            .collect();
        added.sort_unstable();
        added.dedup();
        let [s_add] = added[..] else { continue };
        // The primary master carries the element's mole balance; the
        // tagged states are defined against it by electron count.
        let Some(primary) = idx.masters.get(base) else {
            continue;
        };
        let Some(q_prim) = primary_state(base, &primary.species, &idx.masters) else {
            continue;
        };
        for (key, master) in &idx.masters {
            let Some((b, _)) = key.split_once('(') else {
                continue;
            };
            if b != base {
                continue;
            }
            let Some(s) = tagged_state(key) else { continue };
            if s == q_prim {
                continue;
            }
            let Some(equation) = pin_equation(base, q_prim, &primary.species, s, &master.species)
            else {
                continue;
            };
            // The pin must beat the electron and proton terms of the
            // half reaction at the solve's own pe and pH: Mn(2) -> MnO4-
            // moves five electrons and eight protons, and at the
            // atmospheric pe of an acid solution a flat 50 left ~1 % of a
            // finished permanganate titration's Mn2+ as purple MnO4- once
            // a manganese(II) phase was posed. 50 per electron moved holds
            // every state for any pe/pH an aqueous solve reaches.
            let per_electron = 50.0 * f64::from((s - q_prim).unsigned_abs().max(1));
            let log_k = if s == s_add {
                per_electron
            } else {
                -per_electron
            };
            writeln!(block, "    {equation}\n        log_k {log_k}").unwrap();
        }
    }
    if block.is_empty() {
        return String::new();
    }
    format!("SOLUTION_SPECIES\n{block}")
}

/// Redox elements that may sit beside a held two-state fast-redox element
/// when that element's own couple, not atmospheric oxygen, sets the solve's
/// pe (see `held_redox_split`).
///
/// Sulfate/sulfide and carbonate/methane are the slow couples `FAST_REDOX`
/// already holds as added, and neither is reduced at the potential of the
/// Fe(III)/Fe(II), Cu(II)/Cu(I), Mn or Cr couples in acidic to neutral
/// water: on the redox ladder both lie far below those couples (Stumm &
/// Morgan, *Aquatic Chemistry*, 3rd ed., Wiley 1996, ISBN 0-471-51185-4,
/// ch. 8, Fig. 8.6 / Table 8.6 — qualitative ordering only, no number is
/// taken from it here). Nitrogen would trade electrons there (nitrate to
/// nitrogen, ammonium to nitrate), but its states are separate conserved
/// components of every database posed here (`redox_isolation`), so nitrate,
/// nitrite and ammonium stand beside the split as they do on the bench. Every
/// other redox element (As, Se, U, V, …) refuses the respeciation with a typed
/// reason instead of guessing.
pub(super) const RESPECIATION_SAFE_PARTNERS: &[&str] = &["S", "C", "N"];

/// The tagged oxidation states a fast-redox element can be posed in on
/// `db_tag`, i.e. the `Base(n)` master species that database defines.
/// Public so the coverage table (`docs/redox-respeciation-coverage-20261111.json`)
/// can be held to the runtime.
pub fn posable_fast_redox_states(db_tag: &str, base: &str) -> Vec<i32> {
    let idx = derived::index_for(db_tag);
    let mut states: Vec<i32> = idx
        .masters
        .keys()
        .filter(|key| key.split('(').next() == Some(base) && key.contains('('))
        .filter_map(|key| tagged_state(key))
        .collect();
    states.sort_unstable();
    states.dedup();
    states
}

/// The elements `FAST_REDOX` holds as curated fast couples, for the
/// coverage table.
pub fn fast_redox_elements() -> &'static [&'static str] {
    FAST_REDOX
}

/// The redox partners admitted beside a respeciated held split, for the
/// coverage table.
pub fn respeciation_safe_partners() -> &'static [&'static str] {
    RESPECIATION_SAFE_PARTNERS
}

/// A fast-redox element the ledger holds in two or more oxidation states
/// with no second fast element to couple to — iron(II) and iron(III) after
/// the curated `2 Fe³⁺ + 2 I⁻ → 2 Fe²⁺ + I₂` step, whose iodine the
/// databases cannot speciate (wateq4f/minteq define iodine only as I⁻).
///
/// The ledger is the authority for that split: a reaction the bench ran
/// produced it. Before 2026-11-11 the solve still fixed pe from atmospheric
/// oxygen, so PHREEQC's reaction step re-oxidised part of the ferrous iron
/// with dissolved O2 the bench never booked — the readback kept the ledger
/// split (`FAST_REDOX` law) but the reported speciation, redox block and
/// pe were a different beaker: 47% ferric in the view against 20% in the
/// ledger (RX-004), 28% against 1.4% (EC-008), and the UV-vis refusal was
/// drawn from the ferric-rich view. Iron(II) oxygenation is slow below
/// pH ~4 (Singer & Stumm, Science 167 (1970) 1121, doi:10.1126/science.167.3921.1121),
/// so the atmospheric pe is not the bench-timescale answer either.
///
/// `posed`: bases whose every held state is a master species on this
/// database and whose only other redox partners are `RESPECIATION_SAFE_PARTNERS`.
/// Their totals are written valence-tagged and pe is left to the held couple
/// (no O2(g) pin), so the speciation is solved from the reacted inventory.
/// `refused`: bases held in several states that cannot be posed that way;
/// they keep the previous input and the view says so
/// (`not-modeled.redox-split-not-respeciated`).
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct HeldRedoxSplit {
    pub(super) posed: Vec<String>,
    pub(super) refused: Vec<String>,
    /// The ledger holds every oxidation state the database can put a posed
    /// element in, so without an outside partner there is no state left for
    /// it to move to. True of Fe(II)/Fe(III); not of Mn(II) beside
    /// permanganate, which could still meet at Mn(III).
    pub(super) complete: bool,
}

pub(super) fn held_state(key: &str, base: &str) -> Option<i32> {
    tagged_state(key).or_else(|| {
        derived::booking_ion(base)
            .and_then(|ion| kerotakis_core::stoich::parse_formula(ion).ok())
            .map(|f| f.charge as i32)
    })
}

pub(super) fn held_states(totals: &[(String, f64)], base: &str) -> Vec<i32> {
    let mut states: Vec<i32> = totals
        .iter()
        .filter(|(key, moles)| *moles > 0.0 && key.split('(').next() == Some(base))
        .filter_map(|(key, _)| held_state(key, base))
        .collect();
    states.sort_unstable();
    states.dedup();
    states
}

pub(super) fn can_pose_held_split(
    totals: &[(String, f64)],
    db_tag: &str,
    base: &str,
    states: &[i32],
) -> bool {
    let index = derived::index_for(db_tag);
    let posable = posable_fast_redox_states(db_tag, base);
    states.iter().all(|state| posable.contains(state))
        && totals.iter().all(|(key, moles)| {
            let partner = key.split('(').next().unwrap_or(key);
            *moles <= 0.0
                || partner == base
                || partner == "H"
                || partner == "O"
                || !index.redox_elements.contains(partner)
                || RESPECIATION_SAFE_PARTNERS.contains(&partner)
        })
}

pub(super) fn held_redox_split(totals: &[(String, f64)], db_tag: &str) -> HeldRedoxSplit {
    let mut split = HeldRedoxSplit {
        complete: true,
        ..HeldRedoxSplit::default()
    };
    // A coupled problem bisects pe over every fast element; nothing is held.
    if redox_coupling_totals(totals, db_tag).is_some() {
        return split;
    }
    let idx = derived::index_for(db_tag);
    for base in FAST_REDOX {
        if !idx.redox_elements.contains(*base) {
            continue;
        }
        let states = held_states(totals, base);
        if states.len() < 2 {
            continue;
        }
        if can_pose_held_split(totals, db_tag, base, &states) {
            split.complete &= states.len() == posable_fast_redox_states(db_tag, base).len();
            split.posed.push(base.to_string());
        } else {
            split.refused.push(base.to_string());
        }
    }
    split
}

/// The PHREEQC totals key for `el` when its base is a posed held split: the
/// untagged booking key (`Fe`, booked as Fe²⁺) is written with its state so
/// each held state carries its own mass balance.
pub(super) fn held_split_key(el: &str, split: &HeldRedoxSplit) -> String {
    let base = el.split('(').next().unwrap_or(el);
    if tagged_state(el).is_none() && split.posed.iter().any(|b| b.as_str() == base) {
        if let Some(state) = held_state(el, base) {
            return format!("{base}({state})");
        }
    }
    el.to_string()
}

/// Marks an input whose solution stands beside an organic layer. The browser's
/// pool of engines reads it too.
pub(crate) const BETWEEN_LAYERS: &str = "# beside an organic layer";

/// What an organic layer holds of each acid here, as further uncharged species:
/// `K V_organic / V_aqueous` of the molecule, and its pairs. So the ions, the
/// solid and the layer come to rest together. An acid without a coefficient is
/// put out of reach, since a definition stays in the engine.
pub(super) fn organic_layer_block(vessel: &Vessel, problem: &Problem, db_tag: &str) -> String {
    use std::fmt::Write;
    let mut block = String::new();
    if db_tag != "minteq.v4" || kerotakis_core::layers::layers(vessel).is_none() {
        return block;
    }
    for (element, split) in derived::PROTONATION_SPLITS {
        if !problem.elements.iter().any(|e| e == element) {
            continue;
        }
        let Some((molecule, key, (single, pair))) = split.iter().find_map(|(name, key)| {
            derived::in_an_organic_layer(name).map(|names| (name, key, names))
        }) else {
            continue;
        };
        let (alone, paired) =
            kerotakis_core::layers::taken_per_kg_of_water(vessel, key).unwrap_or_default();
        let log = |amount: f64| if amount > 0.0 { amount.log10() } else { -99.0 };
        writeln!(
            block,
            "{molecule} = {single}\n    log_k {:.6}\n    -gamma 0 0\n\
             2 {molecule} = {pair}\n    log_k {:.6}\n    -gamma 0 0",
            log(alone),
            log(paired / 2.0),
        )
        .unwrap();
    }
    if !block.is_empty() {
        block.insert_str(0, &format!("SOLUTION_SPECIES {BETWEEN_LAYERS}\n"));
    }
    block
}

/// The input, optionally with the fast-redox elements coupled at a trial pe.
///
/// Coupling is done by *removing* the valence tag: `Mn(7) 5e-4` pins
/// manganese in its own mass balance, while `Mn 5e-4` lets pe decide where
/// it sits. The elements left tagged stay pinned on purpose — see
/// `FAST_REDOX`.
pub(super) fn build_input_at(
    vessel: &Vessel,
    problem: &Problem,
    db_tag: &str,
    couple: Option<(f64, &RedoxCoupling)>,
) -> String {
    use std::fmt::Write;
    let mut input = String::new();
    // A reviewed foreign phase is defined before anything references it.
    input.push_str(&foreign_phase_definitions(&problem.phases, db_tag));
    let beside_a_layer = organic_layer_block(vessel, problem, db_tag);
    input.push_str(&beside_a_layer);
    // An uncoupled element keeps the oxidation state it was added in; a
    // coupled solve is bisecting pe and must not have its own answer pinned
    // out from under it. See `fast_redox_pin_block`.
    if couple.is_none() {
        input.push_str(&fast_redox_pin_block(
            &phase_inclusive_totals(problem),
            db_tag,
        ));
    }
    // A trial above the water ceiling exists only for a water-inert
    // oxidant in excess (`WATER_INERT_OXIDANTS`); water's oxidation is held.
    if let Some((pe, coupling)) = couple {
        let held = methane_hold(db_tag);
        if !held.is_empty() {
            input.push_str("SOLUTION_SPECIES\n");
            input.push_str(held);
        }
        if pe > WATER_OXIDATION_PE_CEILING && coupling.water_inert_ceiling.is_some() {
            input.push_str(&water_oxidation_hold_block(db_tag));
        }
    }
    // Only consulted on the uncoupled path; a coupled solve holds nothing.
    let held = if couple.is_none() {
        held_redox_split(&problem.totals, db_tag)
    } else {
        HeldRedoxSplit::default()
    };
    let isolation = held_split_isolation_block(&held, db_tag);
    if let Some(block) = &isolation {
        input.push_str(block);
    }
    let temp_c = vessel.temperature.to_celsius();
    writeln!(input, "SOLUTION 1").unwrap();
    writeln!(input, "    units     mol/kgw").unwrap();
    let phase_precision = phase_input_precision(vessel);
    if phase_precision {
        writeln!(input, "    temp      {temp_c:.16e}").unwrap();
    } else {
        writeln!(input, "    temp      {temp_c:.4}").unwrap();
    }
    writeln!(input, "    pH        7  charge").unwrap();
    // Every total below is n/kgw. Rounding only kgw changes the amount
    // supplied to PHREEQC before equilibrium, including warm open water.
    writeln!(input, "    water     {:.16e}", problem.kgw).unwrap();
    match couple {
        // Solving for the electron balance: pe is the unknown being
        // bisected, so it is stated outright.
        Some((pe, _)) => writeln!(input, "    pe        {pe:.12}").unwrap(),
        // Otherwise the beaker is open to the room, and the air above it is
        // what sets its redox state. PHREEQC's default of pe 4 is not a
        // measurement, it is a placeholder, and it is mildly *reducing*:
        // left at 4 the engine turned copper(II) into copper(I) and reduced
        // sulfate to sulfide — real chemistry that needs bacteria and
        // geological time, reported as the contents of a beaker. Fixing pe
        // from atmospheric oxygen gives pe ≈ 19.6 at pH 1, copper stays
        // copper(II) and sulfate stays sulfate, which is what is in the
        // glass. log P(O2) = −0.68 is the atmosphere's own partial
        // pressure, and it is the same reservoir the gas-venting path
        // already equilibrates against.
        // Only where the database defines the phase. pitzer.dat is a
        // major-ion brine model and carries no O2(g) at all — asking it for
        // one is an error, and it has no redox chemistry to get wrong
        // anyway.
        //
        // A held fast-redox split sets its own pe and must not see oxygen:
        // `held_split_isolation_block`.
        None if isolation.is_none()
            && vessel.uses_atmospheric_reservoir()
            && derived::index_for(db_tag).has_phase(ATMOSPHERIC_OXYGEN) =>
        {
            writeln!(
                input,
                "    pe        4  {ATMOSPHERIC_OXYGEN}  {ATMOSPHERIC_LOG_PO2}"
            )
            .unwrap()
        }
        None => {}
    }
    // Merge totals that lose their valence tag: Fe(2) and Fe(3) both become
    // Fe, and PHREEQC takes one line per element.
    let mut totals: Vec<(String, f64)> = Vec::new();
    for (el, moles) in &problem.totals {
        let base = el.split('(').next().unwrap_or(el);
        let key = match couple {
            Some(_) if FAST_REDOX.contains(&base) => base.to_string(),
            Some(_) => el.clone(),
            None => held_split_key(el, &held),
        };
        match totals.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 += moles,
            None => totals.push((key, *moles)),
        }
    }
    for (el, moles) in &totals {
        writeln!(input, "    {el} {:.12e}", moles / problem.kgw).unwrap();
    }
    if !problem.phases.is_empty() {
        writeln!(input, "EQUILIBRIUM_PHASES 1").unwrap();
        for (phase, moles, target_si) in &problem.phases {
            // The candidate list is database-blind; the input is not.
            // `posed_phase` is that reconciliation, and a `None` is the
            // case the honesty note keeps.
            let Some(posed) = posed_phase(phase, db_tag) else {
                continue;
            };
            // A hydrate that is past its melting point may still dissolve.
            let one_way = derived::phase_by_name(phase)
                .is_some_and(|p| p.waters > 0.0 && !hydrate_can_form(vessel, p.species));
            let direction = if one_way { " dissolve_only" } else { "" };
            writeln!(input, "    {posed} {target_si} {moles:.12e}{direction}").unwrap();
        }
    }
    if !problem.gases.is_empty() {
        // GAS_PHASE's pressure initializer uses the database's gas EOS.
        // P=nRT/V therefore supplies the wrong finite moles when a phase
        // carries Peng-Robinson parameters (CO2 in pitzer.dat). Raw native
        // gas state accepts owned component moles directly and still lets
        // the solver apply its reviewed EOS during equilibrium.
        let volume = match vessel.headspace {
            Headspace::Sealed { volume } | Headspace::PressureControlled { volume, .. } => volume.0,
            _ => unreachable!("gas components require a material-closed headspace"),
        };
        let amounts: Vec<_> = problem
            .gases
            .iter()
            .map(|(phase, species, _)| {
                let moles: f64 = vessel
                    .contents
                    .iter()
                    .filter(|p| p.phase == Phase::Gas && p.species.0 == *species)
                    .map(|p| p.moles.0)
                    .sum();
                (phase, moles)
            })
            .collect();
        let total_moles: f64 = amounts.iter().map(|(_, moles)| moles).sum();
        // total_p is required by the raw reader; it is a starting estimate,
        // not an inventory initializer or a reported physical prediction.
        let pressure_guess: f64 = problem.gases.iter().map(|(_, _, p)| p).sum();
        writeln!(input, "GAS_PHASE_RAW 1").unwrap();
        writeln!(input, "    -type 1").unwrap(); // native GP_VOLUME
        writeln!(input, "    -total_p {pressure_guess:.12e}").unwrap();
        writeln!(input, "    -volume {volume:.12e}").unwrap();
        // The native raw-state temperature is Kelvin, unlike GAS_PHASE.
        writeln!(input, "    -temperature {:.12e}", vessel.temperature.0).unwrap();
        writeln!(input, "    -new_def 0").unwrap();
        writeln!(input, "    -solution_equilibria 0").unwrap();
        writeln!(input, "    -total_moles {total_moles:.12e}").unwrap();
        for (phase, moles) in amounts {
            writeln!(input, "    -component {phase}\n        -moles {moles:.12e}").unwrap();
        }
        writeln!(input, "USE gas_phase 1").unwrap();
    }

    if !problem.surfaces.is_empty() {
        let total_mass: f64 = problem.surfaces.iter().map(|surface| surface.mass.0).sum();
        let total_area: f64 = problem
            .surfaces
            .iter()
            .map(|surface| surface.mass.0 * surface.specific_area_m2_per_g)
            .sum();
        let specific_area = total_area / total_mass;
        let strong_capacity: f64 = problem
            .surfaces
            .iter()
            .map(|surface| surface.strong_capacity.0)
            .sum();
        let weak_capacity: f64 = problem
            .surfaces
            .iter()
            .map(|surface| surface.weak_capacity.0)
            .sum();
        writeln!(input, "SURFACE 1").unwrap();
        writeln!(
            input,
            "    Hfo_sOH {:.12e} {:.12e} {:.12e}",
            strong_capacity, specific_area, total_mass
        )
        .unwrap();
        writeln!(input, "    Hfo_wOH {:.12e}", weak_capacity).unwrap();
        writeln!(input, "    -equilibrate 1").unwrap();
    }
    if !problem.exchanges.is_empty() {
        writeln!(input, "EXCHANGE 1").unwrap();
        for ion in [
            ExchangeIon::Hydrogen,
            ExchangeIon::Sodium,
            ExchangeIon::Calcium,
            ExchangeIon::Magnesium,
        ] {
            let moles: f64 = problem
                .exchanges
                .iter()
                .map(|exchange| exchange.bound(ion).0)
                .sum();
            if moles > TRACE {
                writeln!(
                    input,
                    "    {} {:.12e}",
                    phreeqc_exchange_species(ion),
                    moles
                )
                .unwrap();
            }
        }
    }
    if let Some(solid_solution) = problem.solid_solutions.first() {
        writeln!(input, "SOLID_SOLUTIONS 1").unwrap();
        writeln!(input, "    Kerotakis_CaSrCO3").unwrap();
        match solid_solution.model {
            SolidSolutionModel::AragoniteStrontianite => {
                let calcium = solid_solution
                    .moles_of(SolidSolutionComponent::CalciumCarbonate)
                    .0;
                let strontium = solid_solution
                    .moles_of(SolidSolutionComponent::StrontiumCarbonate)
                    .0;
                writeln!(input, "        -comp1 Aragonite {calcium:.12e}").unwrap();
                writeln!(input, "        -comp2 Strontianite {strontium:.12e}").unwrap();
                // PHREEQC example 10's dimensionless Guggenheim parameters
                // for the reviewed non-ideal Ca(x)Sr(1-x)CO3 pair.
                writeln!(input, "        -Gugg_nondimensional 3.43 -1.82").unwrap();
            }
        }
    }
    writeln!(input, "SELECTED_OUTPUT").unwrap();
    writeln!(input, "    -reset    false").unwrap();
    // Default selected-output prints ~5 significant digits, which leaks into
    // the mass balance; high precision prints 12.
    writeln!(input, "    -high_precision true").unwrap();
    writeln!(input, "    -ph       true").unwrap();
    // pe is computed on every solve and was being discarded. It is the
    // redox axis — the electron analogue of pH — and without it the lab
    // cannot say anything about oxidation and reduction at all.
    writeln!(input, "    -pe       true").unwrap();
    writeln!(input, "    -ionic_strength true").unwrap();
    writeln!(input, "    -water    true").unwrap();
    // Phase equilibrium needs numerical activity, not the four-digit report.
    writeln!(input, "    -activities H2O").unwrap();
    let mut elements: Vec<String> = problem.elements.to_vec();
    // Per-oxidation-state totals for anything redox-active: the split
    // between them is what a redox experiment is *about*.
    elements.extend(valence_totals(problem, db_tag));
    // Element totals, plus the per-oxidation-state split for any redox
    // element present. The split is the observable of every redox
    // experiment and PHREEQC will report it if asked by name.
    let mut totals: Vec<String> = Vec::new();
    for e in elements
        .iter()
        .map(|e| e.to_string())
        .chain(valence_totals(problem, db_tag))
    {
        if !totals.contains(&e) {
            totals.push(e);
        }
    }
    if !totals.is_empty() {
        writeln!(input, "    -totals   {}", totals.join(" ")).unwrap();
    }
    if !problem.phases.is_empty() {
        let phases: Vec<&str> = problem.phases.iter().map(|(p, ..)| p.as_str()).collect();
        writeln!(input, "    -equilibrium_phases {}", phases.join(" ")).unwrap();
    }
    if !problem.gases.is_empty() {
        let gases: Vec<&str> = problem
            .gases
            .iter()
            .map(|(phase, ..)| phase.as_str())
            .collect();
        writeln!(input, "    -gases    {}", gases.join(" ")).unwrap();
    }
    // One `-molalities` line, not one per reason to want species columns.
    // Three separate needs had grown three separate lines in the same
    // block, and whether PHREEQC accumulates or replaces a repeated
    // identifier is not something this input should be resting on: a
    // vessel with both a surface and an exchanger would have been staking
    // its readback on the answer. Columns are read by name, so a single
    // combined list is right under either reading.
    // Heat and catalyst gates need numerical output, not the rounded text
    // report used for human-readable speciation.
    let mut in_the_layer: Vec<String> = Vec::new();
    let mut molalities: Vec<&str> = vec!["H+", "OH-"];
    if !problem.surfaces.is_empty() {
        molalities.extend(["Hfo_sOZn+", "Hfo_wOZn+", "Hfo_wSO4-", "Hfo_wOHSO4-2"]);
        if db_tag == "minteq.v4" {
            molalities.extend(["Hfo_sSO4-", "Hfo_sOHSO4-2"]);
        }
    }
    if !problem.exchanges.is_empty() {
        molalities.extend(["HX", "NaX", "CaX2", "MgX2"]);
    }
    // The protonation split needs the individual species, not the state
    // total: N(-3) is one number and ammonia-or-ammonium is the question
    // it cannot answer. Asked for only when that state is actually in the
    // problem, so no other input grows a column.
    for total in &totals {
        for (species, _) in derived::protonation_split(total).unwrap_or(&[]) {
            for name in derived::native_spellings(species) {
                if !molalities.contains(&name) {
                    molalities.push(name);
                }
            }
        }
        if !beside_a_layer.is_empty() {
            for (species, _) in derived::protonation_split(total).unwrap_or(&[]) {
                if let Some((single, pair)) = derived::in_an_organic_layer(species) {
                    in_the_layer.extend([single, pair]);
                }
            }
        }
        for pair in ion_pairs::holding(db_tag, total) {
            if pair.can_form(&problem.elements) && !molalities.contains(&pair.name.as_str()) {
                molalities.push(&pair.name);
            }
        }
    }
    molalities.extend(in_the_layer.iter().map(String::as_str));
    if !molalities.is_empty() {
        writeln!(input, "    -molalities {}", molalities.join(" ")).unwrap();
    }
    if !problem.solid_solutions.is_empty() {
        writeln!(input, "    -solid_solutions Aragonite Strontianite").unwrap();
    }
    append_particle_census(&mut input);
    if !beside_a_layer.is_empty() {
        // What the layer holds is not dissolved in the water.
        input = input.replace(
            "20 PUNCH particles",
            "12 FOR i = 1 TO count\n14 IF MID$(names$(i), 1, 1) = \"(\" THEN particles = particles - amounts(i)\n16 NEXT i\n20 PUNCH particles",
        );
    }
    writeln!(input, "END").unwrap();
    input
}

/// Numerical aqueous particle census on the native solvent-mass basis.
/// USGS SYS("aq", ...) enumerates aqueous species, excluding solvent water,
/// surface/exchange species and held solids (pinned IPhreeqc system_total_aq).
/// A scalar avoids using rounded report molalities or a second engine solve.
pub(super) fn append_particle_census(input: &mut String) {
    input.push_str("USER_PUNCH 1\n    -headings particle_molality\n    -start\n10 particles = SYS(\"aq\", count, names$, types$, amounts)\n20 PUNCH particles / TOT(\"water\")\n    -end\n");
}

/// Require one finite nonnegative numerical particle census from a new solve.
/// Rounded report rows remain presentation data, never this scalar's source.
pub(super) fn numerical_particle_molality(rows: &[Vec<String>]) -> Result<f64, SolveError> {
    let invalid = || {
        SolveError::NotConverged {
        reason: Some(Box::new(AqueousReason::SelectedNumberInvalid.phrase())),
        solver: "phreeqc-aqueous".to_string(),
        detail: "numerical aqueous particle molality is missing or invalid in the final selected-output row".to_string(),
    }
    };
    let header = rows.first().ok_or_else(invalid)?;
    let columns: Vec<_> = header
        .iter()
        .enumerate()
        .filter_map(|(index, name)| (name == "particle_molality").then_some(index))
        .collect();
    if columns.len() != 1 || rows.len() < 2 {
        return Err(invalid());
    }
    rows.last()
        .and_then(|row| row.get(columns[0]))
        .and_then(|cell| cell.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .ok_or_else(invalid)
}

/// Parse the report's "Saturation indices" block into (phase, SI) pairs.
///
/// This is the one place PHREEQC volunteers information about phases we did
/// *not* ask about: it lists every mineral the loaded database could build
/// from the elements in solution, saturated or not. That makes it exactly
/// the right source for the honesty question "is the solution you are
/// looking at one that could not survive contact with a phase this lab
/// cannot name?".
///
/// Block shape, stable across PHREEQC 3.x:
/// `Phase   SI**  log IAP   log K(298 K, 1 atm)  [formula]`
pub(super) fn parse_saturation_indices(output: &str) -> Vec<(String, f64)> {
    let Some(start) = output.rfind("Saturation indices") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in output[start..].lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.starts_with("-----") && !out.is_empty() {
            break;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        // name, SI, log IAP, log K — headers and rules have neither shape.
        if tokens.len() < 4 || tokens[0] == "Phase" {
            continue;
        }
        let Ok(si) = tokens[1].parse::<f64>() else {
            continue;
        };
        out.push((tokens[0].to_string(), si));
    }
    out
}

/// Keep the report as presentation, but obtain the phase solver's water
/// activity and particle census from final numerical selected output. Four
/// significant report digits create a discontinuous liquidus and freeze/melt
/// cycles, even when every individual phase transfer conserves enthalpy.
/// Native direct, recast, redox and MIX results all pass this boundary.
pub(super) fn numerical_species_distribution(
    report: &str,
    rows: &[Vec<String>],
) -> Result<Vec<SpeciesDetail>, SolveError> {
    let mut species = parse_species_distribution(report);
    apply_numerical_water_activity(&mut species, rows)?;
    numerical_particle_molality(rows)?;
    Ok(species)
}

/// A missing column is allowed for an imported, older answer; a present but
/// malformed numerical answer must never be replaced by a rounded report.
pub(super) fn selected_nonnegative_molality(
    rows: &[Vec<String>],
    name: &str,
) -> Result<Option<f64>, SolveError> {
    let invalid = || SolveError::NotConverged {
        reason: Some(Box::new(AqueousReason::SelectedNumberInvalid.phrase())),
        solver: "phreeqc-aqueous".to_string(),
        detail: format!("invalid final numerical {name} molality"),
    };
    let header = rows.first().ok_or_else(invalid)?;
    let mut indices = header
        .iter()
        .enumerate()
        .filter_map(|(index, column)| (column == name).then_some(index));
    let Some(index) = indices.next() else {
        return Ok(None);
    };
    if indices.next().is_some() {
        return Err(invalid());
    }
    let amount = rows
        .last()
        .filter(|_| rows.len() >= 2)
        .and_then(|row| row.get(index))
        .and_then(|cell| cell.parse::<f64>().ok())
        .filter(|amount| amount.is_finite() && *amount >= 0.0)
        .ok_or_else(invalid)?;
    Ok(Some(amount))
}

/// Persist meters from the same precise native row as the accepted solve.
/// The inventory's solute charge and physical portions remain untouched.
pub(super) fn refresh_measured_coordinates(
    vessel: &mut Vessel,
    rows: &[Vec<String>],
    report_species: &[SpeciesDetail],
    solvent_kg: f64,
) -> Result<(), SolveError> {
    if !solvent_kg.is_finite() || solvent_kg <= 0.0 {
        return Err(SolveError::NotConverged {
            reason: Some(Box::new(AqueousReason::SolventMassInvalid.phrase())),
            solver: "phreeqc-aqueous".to_string(),
            detail: "invalid numerical solvent mass for measured coordinates".to_string(),
        });
    }
    let hydroxide = selected_nonnegative_molality(rows, "m_OH-")?.map_or_else(
        || free_hydroxide_moles(Some(report_species), solvent_kg),
        |molality| molality * solvent_kg,
    );
    let proton = selected_nonnegative_molality(rows, "m_H+")?.map_or_else(
        || measured_species_moles(Some(report_species), "H+", solvent_kg),
        |molality| molality * solvent_kg,
    );
    let co2 = selected_nonnegative_molality(rows, "m_CO2")?;
    let hydrated_co2 = selected_nonnegative_molality(rows, "m_H2CO3")?;
    let co2_molality = if co2.is_some() || hydrated_co2.is_some() {
        co2.unwrap_or(0.0) + hydrated_co2.unwrap_or(0.0)
    } else {
        // Older imported rows may lack both columns. Their report remains
        // the only available diagnostic, with its original precision limit.
        (measured_species_moles(Some(report_species), "CO2", solvent_kg)
            + measured_species_moles(Some(report_species), "H2CO3", solvent_kg))
            / solvent_kg
    };
    if !hydroxide.is_finite()
        || hydroxide < 0.0
        || !proton.is_finite()
        || proton < 0.0
        || !co2_molality.is_finite()
        || co2_molality < 0.0
    {
        return Err(SolveError::NotConverged {
            reason: Some(Box::new(AqueousReason::MeasuredCoordinateInvalid.phrase())),
            solver: "phreeqc-aqueous".to_string(),
            detail: "nonfinite measured aqueous coordinates".to_string(),
        });
    }
    let pressure = kerotakis_core::properties::henry_lookup("CO2").map(|coeff| {
        co2_molality / kerotakis_core::properties::henry_at_t(coeff, vessel.temperature.0).value
    });
    if pressure.is_some_and(|value| !value.is_finite() || value < 0.0) {
        return Err(SolveError::NotConverged {
            reason: Some(Box::new(AqueousReason::Co2PressureInvalid.phrase())),
            solver: "phreeqc-aqueous".to_string(),
            detail: "invalid numerical CO2 pressure".to_string(),
        });
    }
    vessel.free_hydroxide = hydroxide;
    vessel.free_proton = proton;
    vessel.co2_partial_pressure_atm = pressure;
    Ok(())
}

pub(super) fn apply_numerical_water_activity(
    species: &mut [SpeciesDetail],
    rows: &[Vec<String>],
) -> Result<(), SolveError> {
    let invalid = || SolveError::NotConverged {
        reason: Some(Box::new(AqueousReason::WaterActivityInvalid.phrase())),
        solver: "phreeqc-aqueous".to_string(),
        detail: "numerical H2O activity is missing or invalid in the final selected-output row"
            .to_string(),
    };
    let header = rows.first().ok_or_else(invalid)?;
    let columns: Vec<usize> = header
        .iter()
        .enumerate()
        .filter_map(|(index, name)| (name == "la_H2O").then_some(index))
        .collect();
    if columns.len() != 1 || rows.len() < 2 {
        return Err(invalid());
    }
    let log_activity: f64 = rows
        .last()
        .and_then(|row| row.get(columns[0]))
        .and_then(|cell| cell.parse().ok())
        .filter(|value: &f64| value.is_finite())
        .ok_or_else(invalid)?;
    // This value drives the next ice split. A one-bit difference in the
    // host's pow changes both the temperature and the remaining solvent
    // in the next full-precision input. Use the same power on both hosts.
    let activity = libm::pow(10.0, log_activity);
    if !activity.is_finite() || activity <= 0.0 {
        return Err(invalid());
    }
    let water = species
        .iter_mut()
        .find(|species| species.name == "H2O")
        .ok_or_else(invalid)?;
    water.activity = activity;
    Ok(())
}

/// Parse the last "Distribution of species" block of a PHREEQC output
/// report into (name, molality, activity) triples, molality > 1e-9,
/// descending. The block's shape is stable across PHREEQC 3.x: a header,
/// element-total lines (2 columns), and species lines (>= 6 columns:
/// name, molality, activity, log m, log a, log gamma[, volume]).
pub(crate) fn parse_species_distribution(output: &str) -> Vec<SpeciesDetail> {
    let Some(start) = output.rfind("Distribution of species") else {
        return Vec::new();
    };
    let mut result: Vec<SpeciesDetail> = Vec::new();
    for line in output[start..].lines().skip(1) {
        let trimmed = line.trim();
        // The next report section begins with a dashed rule.
        if trimmed.starts_with("-----") {
            break;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 6 {
            continue;
        }
        let (Ok(molality), Ok(activity)) = (tokens[1].parse::<f64>(), tokens[2].parse::<f64>())
        else {
            continue;
        };
        // Log columns must also parse, or this is a header/stray line.
        if tokens[3].parse::<f64>().is_err() {
            continue;
        }
        // A species appears once per element section it contains (AgCl is
        // listed under both Ag and Cl); keep it once.
        // A metal's free ion sets an electrode's potential at any amount: in
        // brine beside silver chloride nearly all the silver is in complexes.
        let floor = if kerotakis_core::displacement::SERIES
            .iter()
            .any(|couple| couple.oxidised == tokens[0] && couple.oxidised != "H+")
        {
            1e-20
        } else {
            1e-9
        };
        // The share of an organic layer is not in the water.
        if tokens[0].starts_with('(') {
            continue;
        }
        if molality > floor && !result.iter().any(|r| r.name == tokens[0]) {
            result.push(SpeciesDetail {
                name: tokens[0].to_string(),
                molality,
                activity,
            });
        }
    }
    result.sort_by(|a, b| b.molality.total_cmp(&a.molality));
    result
}
