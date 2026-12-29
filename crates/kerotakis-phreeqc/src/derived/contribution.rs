//! Formula-to-master-species decomposition, oxyanion extraction, and redox-valence pinning.

use std::collections::BTreeMap;

use kerotakis_core::species;

use super::{
    extract_hexacyanoferrate, is_cation_residue, oxyanion_groups, BOOKING_OVERRIDES,
    CATIONIC_GROUPS, CATION_RESIDUE, HALIDE_RESIDUE, RESIDUE_OK,
};
use crate::dbindex::{parse_formula, split_hydrate, DbIndex};

/// An oxide of one element, with no hydrogen.
pub(super) fn one_element_oxide(formula: &str) -> bool {
    parse_formula(formula)
        .is_some_and(|f| f.len() == 2 && f.contains_key("O") && !f.contains_key("H"))
}

/// A hydroxide of an alkali metal: a strong base, freely soluble. Its ions
/// carry no anion for [`soluble_by_ion_rules`] to judge.
pub(super) fn alkali_hydroxide(formula: &str) -> bool {
    parse_formula(formula).is_some_and(|f| {
        f.len() == 3
            && f.get("O") == Some(&1.0)
            && f.get("H") == Some(&1.0)
            && ["Li", "Na", "K"].iter().any(|m| f.get(*m) == Some(&1.0))
    })
}

/// A bulk solid's phase books a redox-active metal at the valence it holds
/// in the solid (Pyrochroite and Rhodochrosite are Mn(2)), not as the bare
/// element. A bare `Mn` total lets PHREEQC redistribute every manganese in
/// the solution over all its states at the solution's pe, which turned the
/// Mn2+ of a finished permanganate/oxalate titration back into purple
/// MnO4- the moment a manganese(II) phase was posed. The valence is the
/// charge of the element's booking ion; the bare element stays where the
/// database defines no such state.
pub(super) fn pin_bulk_phase_valences(
    elements: Vec<(String, f64)>,
    indexes: [&DbIndex; 3],
) -> Vec<(String, f64)> {
    elements
        .into_iter()
        .map(|(element, k)| {
            if element.contains('(') {
                return (element, k);
            }
            let state = cation_charge(&element, indexes)
                .filter(|c| *c > 0.0 && c.fract() == 0.0)
                .map(|c| format!("{element}({})", c as i64))
                .filter(|state| indexes.iter().any(|idx| idx.has_element(state)));
            (state.unwrap_or(element), k)
        })
        .collect()
}

/// Electrons that a solid lacks once the ions it is booked as, water, H+ and
/// OH- are taken out of it. `None` where an ion has no formula.
pub(super) fn electrons_short(
    formula: &str,
    contribution: &[(String, f64)],
    bookings: &BTreeMap<String, &'static str>,
) -> Option<f64> {
    let parse = |formula: &str| kerotakis_core::stoich::parse_formula(formula).ok();
    let whole = parse(formula)?;
    let of = |counts: &BTreeMap<String, f64>, el: &str| counts.get(el).copied().unwrap_or(0.0);
    let unpaired = |formula: &kerotakis_core::stoich::Formula| {
        of(&formula.counts, "H") - 2.0 * of(&formula.counts, "O") - formula.charge
    };
    contribution
        .iter()
        .try_fold(unpaired(&whole), |short, (element, n)| {
            let ion = parse(species::lookup_key(bookings.get(element)?)?.formula)?;
            Some(short - n * unpaired(&ion))
        })
}

/// Decompose a formula into element contributions: greedy oxyanion-group
/// extraction, then residue rules (drop hydroxide OH pairs and acid
/// protons; anything else unaccounted → unmappable).
pub(super) fn derive_contribution(
    formula: &str,
    indexes: [&DbIndex; 3],
) -> Option<Vec<(String, f64)>> {
    let (base, _) = split_hydrate(formula);
    let neutral_formula =
        kerotakis_core::stoich::parse_formula(&base).is_ok_and(|formula| formula.charge == 0.0);
    let mut counts = parse_formula(&base)?;
    // Preserve the explicitly written ligand identity, not an empirical
    // C/N/S coincidence (thiourea, for example, is not ammonium thiocyanate).
    // Counterions and multiplicities still go through the generic parser.
    if base.contains("Fe(CN)6") {
        return extract_hexacyanoferrate(&counts, indexes).flatten();
    }
    if base.contains("SCN") {
        let ligands = ["S", "C", "N"]
            .iter()
            .map(|el| counts.get(*el).copied().unwrap_or(0.0))
            .fold(f64::INFINITY, f64::min);
        if ligands > 0.0 && ligands.is_finite() {
            for el in ["S", "C", "N"] {
                let left = counts.get(el).copied().unwrap_or(0.0) - ligands;
                if left == 0.0 {
                    counts.remove(el);
                } else {
                    counts.insert(el.into(), left);
                }
            }
            let mut result = if counts.is_empty() {
                Vec::new()
            } else {
                contribution_from_counts(counts, indexes, neutral_formula)?
            };
            result.push(("Thiocyanate".into(), ligands));
            return Some(result);
        }
    }
    // CO2 is a complete molecular identity, not an extractable functional
    // group. Greedily subtracting it from arbitrary organic formulas would
    // turn malic acid into acetate plus carbon dioxide.
    if counts.len() == 2 && counts.get("C") == Some(&1.0) && counts.get("O") == Some(&2.0) {
        return Some(vec![("C".into(), 1.0)]);
    }
    // Nitrogen beside carbon is an amine, an amide or a dye's, unless the
    // formula writes an ammonium: caffeine holds none, and betanin's empirical
    // formula can be cut into three phthalates, ammonia and water.
    if counts.contains_key("C") && counts.contains_key("N") && !base.contains("NH4") {
        return None;
    }
    contribution_from_counts(counts, indexes, neutral_formula)
}

/// The charge this element books into solution as, resolved without
/// touching `derived()` — see the note at the call site.
pub(super) fn cation_charge(element: &str, indexes: [&DbIndex; 3]) -> Option<f64> {
    let ion = BOOKING_OVERRIDES
        .iter()
        .find(|(el, _)| *el == element)
        .map(|(_, ion)| (*ion).to_string())
        .or_else(|| {
            indexes
                .iter()
                .find_map(|idx| idx.masters.get(element).map(|m| m.species.clone()))
        })?;
    kerotakis_core::stoich::parse_formula(&ion)
        .ok()
        .map(|f| f.charge)
}

/// Hypochlorite, extracted by its own rule rather than by
/// `oxyanion_groups`, because greedy extraction is the wrong shape for it
/// and the wrongness is not hypothetical.
///
/// `ClO` as a greedy group takes one chlorine and one oxygen out of ANY
/// formula that has both. Atacamite is `Cu2ClH3O3` — a hydroxychloride,
/// the green that grows on copper near the sea — and the greedy rule
/// booked its chloride and one of its three hydroxide oxygens as
/// hypochlorite, which cost the phase its registry match and put the
/// `copper-patina` lesson back to "nothing can precipitate out of it
/// here". The shipped databases are full of the same shape:
/// `Zn2(OH)3Cl`, `Zn5(OH)8Cl2`, `CdOHCl`, `Pb2(OH)3Cl`,
/// `Fe(OH)2.7Cl.3`.
///
/// What actually identifies hypochlorite is that its oxygen is bound to
/// the chlorine and there is EXACTLY ONE of each: `O == Cl`, with nothing
/// left over for a hydroxide to claim. Spare oxygen means something else —
/// a chlorate, a perchlorate, or a hydroxide salt — and this returns
/// `false` for all of them, leaving them to the `o > h` guard to refuse.
///
/// Hydrogen decides the last case. `HClO` is the free acid and carries one
/// proton per chlorine; `CdOHCl` has the same three counts plus a metal,
/// and its hydrogen is a hydroxide's. So a formula with a cation in it may
/// carry no hydrogen at all.
fn extract_hypochlorite(counts: &mut BTreeMap<String, f64>) -> Option<f64> {
    let cl = counts.get("Cl").copied().unwrap_or(0.0);
    let o = counts.get("O").copied().unwrap_or(0.0);
    let h = counts.get("H").copied().unwrap_or(0.0);
    if cl < 1.0 || o != cl {
        return None;
    }
    let has_cation = counts
        .keys()
        .any(|el| CATION_RESIDUE.contains(&el.as_str()));
    let protonation_fits = if has_cation {
        h == 0.0
    } else {
        h == 0.0 || h == cl
    };
    if !protonation_fits {
        return None;
    }
    counts.remove("Cl");
    counts.remove("O");
    if h == cl {
        counts.remove("H");
    }
    Some(cl)
}

/// Borate, extracted by its own exact rule rather than by
/// `oxyanion_groups`, for the same reason `extract_hypochlorite` above has
/// one: the greedy machinery cannot spell this group.
///
/// **Boron was never refused by the databases. Nothing asked them.** All
/// three datasets this lab routes define the element outright —
/// `wateq4f.dat` line 16 `B  H3BO3  0  10.81  10.81`, `minteq.v4.dat`
/// line 17 `B  H3BO3  0  B  10.81`, `pitzer.dat` `B  B(OH)3  0  B  10.81`
/// — and both of the first two carry the dissociation that gives borax its
/// pH: `H3BO3 = H2BO3- + H+`, `log_k -9.236` at minteq.v4 line 4912 and
/// `-9.24` at wateq4f line 335, with the polyborates, the alkali and
/// alkaline-earth borate pairs and Hfo sorption beside them. What was
/// missing was three lines in THIS file. `Na2B4O7` decomposes to Na₂B₄O₇,
/// no group in `oxyanion_groups` contains boron, `B` is not in
/// `RESIDUE_OK`, so `derive_contribution` returned `None` and the salt got
/// the `dissolves_without_speciation` fallback — and the registry then
/// wrote down "no shipped database is asked for it", which is a true
/// sentence about the wiring that shipped as a claim about the world. The
/// borosilicate recipe made the stronger claim outright: "no shipped
/// database defines a borate that would let it dissolve or react". That
/// one was simply false.
///
/// **Why a group cannot spell it.** `oxyanion_groups` contributes ONE
/// element unit per matched group, so a group has to contain exactly one
/// boron; but boron's oxygen in a solid is 1.5 per B (the oxide unit is
/// B₂O₃), and "BO1.5" is not a formula. Halving it to `BO2` is not the
/// same rule: on Na₂B₄O₇ it fits three times and leaves `Na2BO`, booking
/// three quarters of the boron and stranding the fourth.
///
/// **What the rule is, exactly.** All boron here is boron(III) and its
/// oxygen is oxide oxygen, so this takes ALL of the boron or none of it,
/// together with exactly 1.5 O per boron, and hands whatever is left to
/// the residue rules unchanged. Those rules then do the charge arithmetic
/// they already do for a metal oxide: Na₂B₄O₇ leaves `Na2O`, whose
/// implied cation charge is (2·1 − 0)/2 = +1 and matches sodium's, so the
/// orphan oxygen leaves as water and PHREEQC's `pH charge` recovers the
/// two protons — which is the borax buffer, 4 mol B against 2 mol Na
/// sitting at pKa 9.24 by construction.
///
/// **What it excludes, by name.** A formula with less than 1.5 O per B is
/// not a borate and is refused whole: `NaBH4` (borohydride, O = 0) and
/// `BF3` and `B2H6` never reach the residue rules at all. A formula
/// carrying any element that is neither boron, oxygen, hydrogen nor a
/// simple cation is refused before any oxygen is taken, which is what
/// keeps this from being greedy in the way #530's first `ClO` attempt
/// was: a borate-sulfate or a boronic acid would otherwise have had 1.5
/// oxygens per boron pulled out from under another group's feet. It runs
/// AFTER `oxyanion_groups` so that a sulfate's or a carbonate's oxygen is
/// already spoken for, and AFTER the free-acid guard because that guard
/// counts fitted group units and this is not a fit: B₂O₃ is two borons
/// because it has two borons, not because two units happened to fit.
///
/// Silicon(IV) follows the same rule with two oxygens to each: sodium
/// metasilicate is `Na2O` and `SiO2`, and gives silicic acid and two hydroxides.
/// Chromium(VI) oxide follows it with three; chromium(III) oxide has too few.
fn extract_acid_oxide(
    counts: &mut BTreeMap<String, f64>,
    element: &str,
    oxygens: f64,
) -> Option<f64> {
    let atoms = counts.get(element).copied().unwrap_or(0.0);
    if atoms <= 0.0 {
        return None;
    }
    let o = counts.get("O").copied().unwrap_or(0.0);
    let needed = oxygens * atoms;
    if o < needed {
        return None;
    }
    // Nothing but the element, its oxygen, hydrogen and simple cations may be
    // present. Anything else means the oxygen is contested and this rule
    // has no business deciding whose it is.
    if counts
        .keys()
        .any(|el| el != element && el != "O" && el != "H" && !CATION_RESIDUE.contains(&el.as_str()))
    {
        return None;
    }
    counts.remove(element);
    let rest = o - needed;
    if rest > 0.0 {
        counts.insert("O".to_string(), rest);
    } else {
        counts.remove("O");
    }
    Some(atoms)
}

/// Thiosulfate, by an exact rule for the reason `extract_hypochlorite`
/// has one: the greedy machinery would reach into another oxyanion's
/// oxygen, and #530 proved that is not hypothetical.
///
/// What identifies thiosulfate is that it is EXACTLY two sulfurs and
/// three oxygens - one sulfate-like centre with one of its oxygens
/// replaced by the second sulfur, which is the whole of why the anion
/// falls apart into sulfur when it is acidified. A greedy `S2O3` group
/// would take those counts out of any formula that could spare them, and
/// the shipped databases are full of formulas that can: `S2O8-2`,
/// `S2O6-2`, `S2O5-2`, `S2O4-2` and `S4O6-2` all carry two or more
/// sulfurs and three or more oxygens and none of them is thiosulfate.
///
/// **What it excludes, by name.** Sulfite and sulfate (one sulfur, so the
/// count is wrong before the oxygen is looked at - and sulfite now has its
/// own exact rule in `extract_sulfite` below, so the two matchers must
/// stay disjoint by that sulfur count and `sulfite_and_thiosulfate_never_
/// claim_each_other` holds them to it), metabisulfite `S2O5`,
/// dithionite `S2O4`, persulfate `S2O8`, tetrathionate `S4O6`, pyrite
/// `FeS2` (no oxygen), and any formula carrying an element that is neither
/// sulfur, oxygen, hydrogen nor a simple cation - which is what stops it
/// claiming the oxygen of a nitrate or a carbonate in the same salt. It
/// runs BEFORE the group loop, like hypochlorite, because the counts it
/// demands are exact: nothing it accepts could have been claimed by `SO4`
/// first, which needs four oxygens per sulfur where this has one and a
/// half.
///
/// Hydrogen decides the last case exactly as it does for hypochlorite:
/// `H2S2O3` is the free acid and carries two protons, while a salt carries
/// a cation instead and no hydrogen of its own.
fn extract_thiosulfate(counts: &mut BTreeMap<String, f64>) -> Option<f64> {
    let sulfur = counts.get("S").copied().unwrap_or(0.0);
    let oxygen = counts.get("O").copied().unwrap_or(0.0);
    let hydrogen = counts.get("H").copied().unwrap_or(0.0);
    if sulfur != 2.0 || oxygen != 3.0 {
        return None;
    }
    if counts
        .keys()
        .any(|el| el != "S" && el != "O" && el != "H" && !CATION_RESIDUE.contains(&el.as_str()))
    {
        return None;
    }
    let has_cation = counts
        .keys()
        .any(|el| CATION_RESIDUE.contains(&el.as_str()));
    let protonation_fits = if has_cation {
        hydrogen == 0.0
    } else {
        hydrogen == 0.0 || hydrogen == 2.0
    };
    if !protonation_fits {
        return None;
    }
    counts.remove("S");
    counts.remove("O");
    if hydrogen == 2.0 {
        counts.remove("H");
    }
    Some(1.0)
}

/// Chlorate, perchlorate and iodate: a halogen with exactly three or four oxygens
/// each, beside simple cations and at most the one proton of the free acid. A basic
/// chloride has hydrogen for its oxygens and stays out.
fn extract_halogen_oxyanion(counts: &mut BTreeMap<String, f64>) -> Option<(&'static str, f64)> {
    let count = |el: &str| counts.get(el).copied().unwrap_or(0.0);
    let halogen = if count("I") >= 1.0 { "I" } else { "Cl" };
    let (central, oxygen, hydrogen) = (count(halogen), count("O"), count("H"));
    if central < 1.0 {
        return None;
    }
    let element = match (halogen, oxygen / central) {
        ("Cl", 3.0) => "Chlorate",
        ("Cl", 4.0) => "Perchlorate",
        ("I", 3.0) => "Iodate",
        _ => return None,
    };
    let cations = |el: &String| CATION_RESIDUE.contains(&el.as_str());
    let others = counts
        .keys()
        .filter(|el| ![halogen, "O", "H"].contains(&el.as_str()));
    let salt = others.clone().all(cations);
    if !salt || hydrogen > 0.0 && (hydrogen != central || others.count() > 0) {
        return None;
    }
    counts.remove(halogen);
    counts.remove("O");
    Some((element, central))
}

/// Tetrathionate, by an exact rule disjoint from thiosulfate and sulfite:
/// EXACTLY four sulfurs and six oxygens, no hydrogen (tetrathionic acid is
/// strong and no vendored database defines a protonated form), and nothing
/// beside it but simple cations. Runs before the greedy `SO4` group, which
/// would otherwise take one sulfate out of `S4O6` and leave unmappable
/// sulfur behind.
fn extract_tetrathionate(counts: &mut BTreeMap<String, f64>) -> Option<f64> {
    let sulfur = counts.get("S").copied().unwrap_or(0.0);
    let oxygen = counts.get("O").copied().unwrap_or(0.0);
    let hydrogen = counts.get("H").copied().unwrap_or(0.0);
    if sulfur != 4.0 || oxygen != 6.0 || hydrogen != 0.0 {
        return None;
    }
    if counts
        .keys()
        .any(|el| el != "S" && el != "O" && !CATION_RESIDUE.contains(&el.as_str()))
    {
        return None;
    }
    counts.remove("S");
    counts.remove("O");
    Some(1.0)
}

/// Oxalate, by an exact rule: two carbons and four oxygens whose charge of -2
/// the rest of the formula pays with metal ions, ammonium and protons.
///
/// A `C2O4` row among the greedy groups would reach into every salt with two
/// carbonates (dolomite, azurite). The charge test also keeps calcium formate
/// out, Ca(HCOO)2 being C2O4 with a metal ion AND two hydrogens.
fn extract_oxalate(counts: &mut BTreeMap<String, f64>, indexes: [&DbIndex; 3]) -> Option<f64> {
    let of = |el: &str| counts.get(el).copied().unwrap_or(0.0);
    if of("C") != 2.0 || of("O") != 4.0 {
        return None;
    }
    let ammonium = of("N");
    let protons = of("H") - 4.0 * ammonium;
    if protons < 0.0 {
        return None;
    }
    let mut paid = ammonium + protons;
    for (el, n) in counts.iter() {
        match el.as_str() {
            "C" | "O" | "H" | "N" => {}
            metal if CATION_RESIDUE.contains(&metal) => {
                paid += cation_charge(metal, indexes)? * n;
            }
            _ => return None,
        }
    }
    if paid != 2.0 {
        return None;
    }
    counts.remove("C");
    counts.remove("O");
    counts.insert("H".to_string(), 4.0 * ammonium);
    counts.retain(|_, n| *n > 0.0);
    Some(1.0)
}

/// Sulfite, by an exact rule for the same reason thiosulfate and
/// hypochlorite have one, and with one extra case they do not.
///
/// What identifies sulfite is EXACTLY one sulfur and three oxygens. The
/// neighbouring oxyanion is sulfate at one sulfur and FOUR, so the two
/// cannot be confused by a counting rule - which is why the greedy `SO4`
/// group in `oxyanion_groups()` cannot claim a sulfite and why this rule
/// can run before it safely.
///
/// **The extra case is a protonated SALT.** Thiosulfate and hypochlorite
/// could assume that a formula with a cation carries no hydrogen of its
/// own, because sodium hypochlorite and sodium thiosulfate are the only
/// salts of theirs a bench holds. Sulfite has two: `Na2SO3` AND `NaHSO3`,
/// sodium bisulfite, which is `Na1 H1 O3 S1` and is the reagent the
/// Landolt clock is actually run with. So a cation permits zero or one
/// hydrogen here where the older rules permit only zero, and the hydrogen
/// is consumed when it is there.
///
/// **What it excludes, by name.** Sulfate and bisulfate (four oxygens; bare `SO2` is admitted as the anhydride, below),
/// metabisulfite `S2O5`, dithionite `S2O4` and
/// thiosulfate itself (two sulfurs, rejected before the oxygen is looked
/// at), and any formula carrying an element that is neither sulfur, oxygen,
/// hydrogen nor a simple cation. That last clause is what stops it claiming
/// the three oxygens of `methyl_orange`, which is `C14 H14 N3 Na1 O3 S1` -
/// exactly one sulfur and three oxygens, and the ONLY registry formula that
/// passes the count while not being a sulfite. It is refused on its carbon
/// and nitrogen, deliberately and not by accident: a greedy `("SO3",
/// "Sulfite")` row in `oxyanion_groups()` would have booked the dye's
/// sulfonate as a bottle of sulfite, which is exactly the atacamite failure
/// #530 was written about.
fn extract_sulfite(counts: &mut BTreeMap<String, f64>) -> Option<f64> {
    let sulfur = counts.get("S").copied().unwrap_or(0.0);
    let oxygen = counts.get("O").copied().unwrap_or(0.0);
    let hydrogen = counts.get("H").copied().unwrap_or(0.0);
    // Sulfur dioxide is the anhydride of the same S(IV) (SO2 + H2O =
    // H2SO3, Goldberg and Parker 1985 Table 10 note c), and since the
    // reviewed neutral species `H2(Sulfite)` exists it books here too:
    // bare SO2 only, no cation, no hydrogen. The H2O difference is closed
    // by the H/O basis, exactly as CO2(aq) books against MINTEQ's H2CO3.
    if sulfur == 1.0 && oxygen == 2.0 && hydrogen == 0.0 && counts.len() == 2 {
        counts.remove("S");
        counts.remove("O");
        return Some(1.0);
    }
    if sulfur != 1.0 || oxygen != 3.0 {
        return None;
    }
    if counts
        .keys()
        .any(|el| el != "S" && el != "O" && el != "H" && !CATION_RESIDUE.contains(&el.as_str()))
    {
        return None;
    }
    let has_cation = counts
        .keys()
        .any(|el| CATION_RESIDUE.contains(&el.as_str()));
    // `Na2SO3` and `NaHSO3` with a cation; `SO3-2`, `HSO3-` and the free
    // acid `H2SO3` without one.
    let protonation_fits = if has_cation {
        hydrogen == 0.0 || hydrogen == 1.0
    } else {
        hydrogen == 0.0 || hydrogen == 1.0 || hydrogen == 2.0
    };
    if !protonation_fits {
        return None;
    }
    counts.remove("S");
    counts.remove("O");
    if hydrogen > 0.0 {
        counts.remove("H");
    }
    Some(1.0)
}

/// Reduced sulfur, S(-2), by an exact charge-balance rule - never by a
/// residue rule.
///
/// The tempting rule "sulfur without oxygen is sulfide" is wrong twice on
/// this bench's own shelf: elemental sulfur `S` would enter solution as
/// sulfide out of nothing, and pyrite `FeS2` - a DISulfide, iron(II) with
/// `S2-2` - would be booked as two sulfides against one ferrous iron, which
/// is four negative charges against two positive ones. So bare `S` stays
/// off `RESIDUE_OK` and `oxyanion_groups()` gains no `S` row.
///
/// What identifies a monosulfide is that its own formula pays for every
/// sulfur's two negative charges: `sum(cation charge) + H == 2 * S`, with
/// the cation charge being the charge this lab books that cation as
/// (`cation_charge`, the same statement `BOOKING_OVERRIDES` makes for iron
/// and copper). Accepted by that test, and by nothing looser:
///
/// - `H2S` (two protons, no cation), `NaHS` (one cation charge, one proton);
/// - `Na2S`, `K2S`, `FeS`, `ZnS`, `CuS`, `PbS`, `MnS`, `Ag2S` and the
///   database monosulfide minerals of the same shape.
///
/// Refused, by name: elemental `S` (no charge paid), `FeS2`/`Na2S2`
/// polysulfides (half paid), `Cu2S` (the lab books copper as Cu(2), so
/// two coppers would pay four: chalcocite is copper(I) and has no Cu(1)
/// booking here), anything carrying oxygen (a sulfoxy anion, which the
/// sulfite/thiosulfate/tetrathionate/`SO4` rules own), carbon, nitrogen
/// (`SCN` is claimed earlier by its own rule) or a halide, and any route
/// set that has no `S(-2)` master species at all. Ions are not counted
/// here: the formula parser drops charge, so `S-2` and elemental `S` have
/// the same counts; a registry ion reaches its element through the
/// database-master branch in `build`, not through this rule.
///
/// The counts are consumed only on success; a refusal leaves them intact.
fn extract_sulfide(counts: &mut BTreeMap<String, f64>, indexes: [&DbIndex; 3]) -> Option<f64> {
    let sulfur = counts.get("S").copied().unwrap_or(0.0);
    if sulfur <= 0.0 || sulfur.fract() != 0.0 {
        return None;
    }
    if !indexes.iter().any(|idx| idx.has_element("S(-2)")) {
        return None;
    }
    if counts
        .keys()
        .any(|el| el != "S" && el != "H" && !is_cation_residue(el))
    {
        return None;
    }
    let hydrogen = counts.get("H").copied().unwrap_or(0.0);
    let mut paid = hydrogen;
    for (el, n) in counts.iter() {
        if el == "S" || el == "H" {
            continue;
        }
        let q = cation_charge(el, indexes)?;
        if q <= 0.0 {
            return None;
        }
        paid += q * n;
    }
    if (paid - 2.0 * sulfur).abs() > 1e-9 {
        return None;
    }
    counts.remove("S");
    counts.remove("H");
    Some(sulfur)
}

fn group_formula_charge(group_formula: &str) -> Option<f64> {
    match group_formula {
        "NH4" => Some(1.0),
        "NH3" => Some(0.0),
        "C6H5O7" => Some(-3.0),
        "C4H4O6" => Some(-2.0),
        "C4H4O5" => Some(-2.0),
        "C3H5O3" => Some(-1.0),
        "C2H3O2" => Some(-1.0),
        "HCO3" => Some(-1.0),
        "CO3" => Some(-2.0),
        "NO3" => Some(-1.0),
        "NO2" => Some(-1.0),
        "SO4" => Some(-2.0),
        "PO4" => Some(-3.0),
        "MnO4" => Some(-1.0),
        "Cr2O7" => Some(-2.0),
        "CrO4" => Some(-2.0),
        _ => None,
    }
}

pub(super) fn contribution_from_counts(
    mut counts: BTreeMap<String, f64>,
    indexes: [&DbIndex; 3],
    neutral_formula: bool,
) -> Option<Vec<(String, f64)>> {
    let mut contrib: Vec<(String, f64)> = Vec::new();

    if let Some(n) = extract_hypochlorite(&mut counts) {
        contrib.push(("Hypochlorite".to_string(), n));
    }

    if let Some((element, n)) = extract_halogen_oxyanion(&mut counts) {
        contrib.push((element.to_string(), n));
    }

    if let Some(n) = extract_thiosulfate(&mut counts) {
        contrib.push(("Thiosulfate".to_string(), n));
    }

    if let Some(n) = extract_tetrathionate(&mut counts) {
        contrib.push(("Tetrathionate".to_string(), n));
    }

    if let Some(n) = extract_sulfite(&mut counts) {
        contrib.push(("Sulfite".to_string(), n));
    }

    if indexes.iter().any(|idx| idx.has_element("Oxalate")) {
        if let Some(n) = extract_oxalate(&mut counts, indexes) {
            contrib.push(("Oxalate".to_string(), n));
        }
    }

    // Reduced sulfur, by charge balance (see `extract_sulfide`). Runs
    // after the sulfoxy rules but cannot compete with them: it refuses any
    // formula carrying oxygen.
    if let Some(n) = extract_sulfide(&mut counts, indexes) {
        contrib.push(("S(-2)".to_string(), n));
    }

    // Group units fitted, for the free-acid guard below (a dichromate is
    // ONE unit carrying two chromium atoms).
    let mut fitted_units: Vec<f64> = contrib.iter().map(|(_, n)| *n).collect();
    let mut cationic_group = false;
    // Net charge contributed by the fitted groups, when every fitted group
    // has a known charge. Used to recognise a ferric salt whose iron is
    // fixed by charge balance (Fe2(SO4)3, ferric ammonium alum) rather than
    // by a halide stoichiometry. `None` means do not infer from charge.
    let mut group_charge: Option<f64> = if contrib.is_empty() { Some(0.0) } else { None };
    // Choose the group unit that consumes the most atoms first, rather than
    // trusting a fixed list order. Lactate (C3H5O3) and acetate (C2H3O2)
    // overlap arithmetically: two acetates (C4H6O4) in calcium acetate are
    // also one lactate plus a stray CHO, and the greedy fixed-order pass
    // took the lactate and then refused the formula. Comparing consumed
    // atoms picks two acetates for Ca(CH3COO)2 and one lactate for lactic
    // acid, and leaves every non-overlapping group unchanged.
    let mut group_candidates: Vec<(&'static str, &'static str)> = oxyanion_groups().to_vec();
    loop {
        let mut best: Option<(usize, &'static str, &'static str, f64, f64, f64)> = None;
        // A free acid leaves only its acidic protons after one anion
        // skeleton is removed (malic acid -> one C4H4O5 + H2, citric acid
        // -> one C6H5O7 + H3). Prefer that clean skeleton over two or more
        // smaller units whose arithmetic happens to consume more atoms.
        let mut best_clean = false;
        for (index, (group_formula, element)) in group_candidates.iter().enumerate() {
            let sig = parse_formula(group_formula).expect("group formulas parse");
            let fit = sig
                .iter()
                .map(|(el, n)| (counts.get(el).copied().unwrap_or(0.0) / n).floor())
                .fold(f64::INFINITY, f64::min);
            if fit < 1.0 {
                continue;
            }
            // Bicarbonate and hydroxide do not share a salt: a basic
            // carbonate such as malachite, Cu2(OH)2CO3, holds carbonate. Its
            // oxygen left over is more than its hydrogen can take as water.
            if *group_formula == "HCO3" {
                let left = |el: &str| {
                    counts.get(el).copied().unwrap_or(0.0)
                        - fit * sig.get(el).copied().unwrap_or(0.0)
                };
                if left("O") > 0.5 * left("H") + 1e-9 {
                    continue;
                }
            }
            // Nor is a basic nitrate an ammine: beside its nitrate,
            // Cu2(OH)3NO3 has one oxygen for each hydrogen.
            if *group_formula == "NH3" {
                let of = |el: &str| counts.get(el).copied().unwrap_or(0.0);
                let beside_nitrate = of("O") - 3.0 * of("N");
                if beside_nitrate > 0.0 && (beside_nitrate - of("H")).abs() < 1e-9 {
                    continue;
                }
            }
            let atom_count: f64 = sig.values().sum();
            let consumed = fit * atom_count;
            let clean_free_acid = fit == 1.0
                && counts.iter().all(|(el, n)| {
                    let left = *n - sig.get(el).copied().unwrap_or(0.0);
                    left <= 1e-9 || el == "H"
                })
                && (!neutral_formula
                    || group_formula_charge(group_formula).is_none_or(|charge| {
                        let leftover_h = counts
                            .iter()
                            .map(|(el, n)| {
                                if el == "H" {
                                    (*n - sig.get(el).copied().unwrap_or(0.0)).max(0.0)
                                } else {
                                    0.0
                                }
                            })
                            .sum::<f64>();
                        charge >= 0.0 || (leftover_h + charge).abs() <= 1e-9
                    }));
            let replace = match best {
                None => true,
                Some((_, _, _, _, best_consumed, best_atoms)) => {
                    if clean_free_acid != best_clean {
                        clean_free_acid
                    } else {
                        consumed > best_consumed + 1e-9
                            || ((consumed - best_consumed).abs() <= 1e-9 && atom_count > best_atoms)
                    }
                }
            };
            if replace {
                best_clean = clean_free_acid;
                best = Some((index, group_formula, element, fit, consumed, atom_count));
            }
        }
        let Some((index, group_formula, element, fit, _, _)) = best else {
            break;
        };
        let sig = parse_formula(group_formula).expect("group formulas parse");
        for (el, n) in &sig {
            let c = counts.get_mut(el).unwrap();
            *c -= n * fit;
        }
        let base = element.split('(').next().unwrap_or(element);
        let atoms = sig.get(base).copied().unwrap_or(1.0);
        contrib.push((element.to_string(), fit * atoms));
        fitted_units.push(fit);
        cationic_group |= CATIONIC_GROUPS.contains(&group_formula);
        let unit_charge = group_formula_charge(group_formula);
        group_charge = match (group_charge, unit_charge) {
            (Some(total), Some(charge)) => Some(total + charge * fit),
            _ => None,
        };
        group_candidates.remove(index);
    }
    counts.retain(|_, n| *n > 0.0);

    // A free acid carries exactly one of its anion skeleton.
    //
    // Group extraction is pure arithmetic, and on a molecule made only of
    // carbon, hydrogen and oxygen the arithmetic will happily find units
    // that are not there. Glucose is C6H12O6, which is three times
    // C2H3O2 plus three protons — so without this guard the sugar entered
    // solution as three acetates and acidified it, and malic acid entered
    // as two. Both are formula arithmetic dressed as speciation, and both
    // were silent.
    //
    // The chemistry that rules them out: a compound with no cation to
    // balance the charge is the *free acid* of its anion, and a free acid
    // contains one anion skeleton, not several. Where a cation residue
    // does exist the count is real and stays unrestricted — a diacetate
    // salt is two acetates because the metal says so. Only the
    // no-cation case is constrained, and only per group, so a mixed salt
    // like NH4NO3 (one ammonium, one nitrate) is untouched.
    //
    // A cationic group fitted above (ammonium) IS a cation, so a salt of
    // it is not a free acid: (NH4)2SO4 is two ammonium units and one
    // sulfate because the ammonium says so, exactly as Na2SO4 is two
    // sodium. Before sweep D (2026-12-02) only metal residues counted, and
    // ammonium sulfate was refused here and stayed undissolved, silently.
    let no_cation_residue = !cationic_group
        && !counts
            .keys()
            .any(|el| el != "H" && el != "O" && RESIDUE_OK.contains(&el.as_str()));
    if no_cation_residue && fitted_units.iter().any(|fit| *fit > 1.0) {
        return None;
    }

    // Borate, after the guard above rather than before it: the guard
    // counts fitted group units and refuses a no-cation formula that
    // yielded more than one, which is right for glucose-as-three-acetates
    // and wrong for B2O3-as-two-borons. See `extract_acid_oxide` for why this
    // is not an `oxyanion_groups` row and for what it excludes.
    for (element, oxygens, booked) in [("B", 1.5, "B"), ("Si", 2.0, "Si"), ("Cr", 3.0, "Cr(6)")] {
        if let Some(n) = extract_acid_oxide(&mut counts, element, oxygens) {
            if !indexes.iter().any(|idx| idx.has_element(booked)) {
                return None;
            }
            contrib.push((booked.to_string(), n));
        }
    }

    // Hydroxide pairs and acid protons drop out: they live in the water /
    // charge-balance domain, and PHREEQC's `pH charge` recovers them.
    let h = counts.remove("H").unwrap_or(0.0);
    let o = counts.remove("O").unwrap_or(0.0);
    // A pure hydroxide (equal O and H, one residue cation) fixes the
    // metal's oxidation state by its own stoichiometry: n·q = h. Booking
    // charge is the right tag for a simple salt, but Fe(OH)3 is iron(III)
    // no matter that this lab books bare iron as iron(II) — tagging it
    // Fe(2) posed a ferric solid against ferrous totals, and PHREEQC
    // obligingly ran the redox conversion the engine had stood down.
    let hydroxide_state: Option<i32> = if o > 0.0 && o == h && counts.len() == 1 {
        // Beside another anion (malachite, brochantite) the metal carries
        // that charge as well as the hydroxide's.
        counts
            .iter()
            .next()
            .zip(group_charge)
            .and_then(|((_, n), charge)| {
                let implied = (h - charge) / n;
                (implied.fract() == 0.0 && implied > 0.0).then_some(implied as i32)
            })
    } else {
        None
    };
    // A simple halide says the same thing by the same arithmetic: in MXₙ
    // the halide count per metal atom IS the metal's oxidation state.
    // Without this, iron(III) chloride entered as the lab's default
    // iron(II) — three chlorides balanced against a divalent cation, with
    // PHREEQC's `pH charge` quietly inventing the acid that made up the
    // difference. The salt's own stoichiometry is the evidence; nothing is
    // curated per compound.
    let halide_state: Option<i32> = if h == 0.0 && o == 0.0 && counts.len() == 2 {
        let cation = counts
            .iter()
            .find(|(el, _)| CATION_RESIDUE.contains(&el.as_str()))
            .map(|(_, n)| *n);
        let halide = counts
            .iter()
            .find(|(el, _)| HALIDE_RESIDUE.contains(&el.as_str()))
            .map(|(_, n)| *n);
        match (cation, halide) {
            (Some(metal), Some(halide)) if metal > 0.0 => {
                let implied = halide / metal;
                (implied.fract() == 0.0 && implied > 0.0).then_some(implied as i32)
            }
            _ => None,
        }
    } else {
        None
    };
    if o > h {
        // Oxide oxygen may be dropped as water only when doing so conserves
        // electrons. Treating O as −2 and each O–H pair as hydroxide, the
        // metal's oxidation state in the solid is (2·O − H) per metal atom;
        // it must equal the charge on the ion the element books as.
        //
        // CuO booked as Cu²⁺ balances, so tenorite dissolves as itself.
        // MnO2 booked as Mn²⁺ does not — that is Mn(IV) + 2e⁻ with no
        // oxidant anywhere, and the orphaned oxygen leaves as alkalinity:
        // 5 g of manganese dioxide dissolving completely to give a
        // cation-only solution reading pH 13.55, which is not chemistry.
        //
        // Excluding every redox-active element instead was the first
        // attempt and was too blunt: it took copper with it, and copper's
        // oxide is not a redox problem at all.
        let balanced = counts.len() == 1
            && counts.iter().all(|(el, n)| {
                if !CATION_RESIDUE.contains(&el.as_str()) || *n <= 0.0 {
                    return false;
                }
                let implied = (2.0 * o - h) / n;
                // Resolved from the indexes in hand, never through
                // `booking_ion`: this runs inside the `derived()` one-time
                // initialiser, and asking `derived()` for anything from in
                // here deadlocks on its own lock.
                cation_charge(el, indexes).is_some_and(|q| (q - implied).abs() < 1e-9)
            });
        if !balanced {
            // Either an oxyanion (hypochlorite's oxygen is bound to
            // chlorine, not available as water) or an oxide whose
            // dissolution would be a redox step we do not model. Not
            // derivable, and said so rather than guessed at.
            return None;
        }
    }

    let counts_len_after_groups = counts.len();
    for (el, n) in counts {
        if !RESIDUE_OK.contains(&el.as_str()) {
            return None;
        }
        if !indexes.iter().any(|idx| idx.has_element(&el)) {
            return None;
        }
        // A redox-active element goes in carrying its oxidation state.
        // Entered plainly it is coupled to pe, and an open beaker's pe is
        // set by the air above it — so dissolving iron(II) sulfate produced
        // iron(III) before any reagent was added, because the atmosphere
        // had already oxidised it. That is thermodynamically true and
        // kinetically wrong: a titration is run with fresh iron(II)
        // solution precisely because it oxidises slowly. Tagging pins it.
        //
        // The state is the charge on the ion this lab books the element as,
        // which is the curated statement BOOKING_OVERRIDES already makes —
        // "when we say iron, we mean iron(II)". A compound that contained
        // the element in another state would need its own entry.
        let redox_active = indexes.iter().any(|idx| idx.redox_elements.contains(&el));
        // For a simple ferric salt of a known anion (Fe2(SO4)3, ammonium
        // iron(III) sulfate) the cation charge balance fixes Fe as +3. Only
        // a formula whose residue is a single iron count is accepted here;
        // mixed residues keep the lab's default iron(II).
        let oxyanion_state: Option<i32> = if el == "Fe" && counts_len_after_groups == 1 {
            group_charge.and_then(|charge| {
                let implied = -charge / n;
                (implied > 0.0 && implied.fract() == 0.0).then_some(implied as i32)
            })
        } else {
            None
        };
        let tagged = if redox_active {
            match hydroxide_state.or(halide_state).or(oxyanion_state) {
                Some(state) => {
                    let key = format!("{el}({state})");
                    if indexes.iter().any(|idx| idx.has_element(&key)) {
                        Some(key)
                    } else {
                        // The state the stoichiometry demands has no
                        // aqueous master species anywhere — dissolving this
                        // would be a redox step we do not model. Refused,
                        // like MnO2 above.
                        return None;
                    }
                }
                None => cation_charge(&el, indexes)
                    .filter(|q| *q > 0.0)
                    .map(|q| format!("{el}({})", q as i32)),
            }
        } else {
            None
        };
        contrib.push((tagged.unwrap_or(el), n));
    }
    if contrib.is_empty() {
        None
    } else {
        Some(contrib)
    }
}
