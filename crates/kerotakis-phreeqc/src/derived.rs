//! The derivation layer: how registry species participate in aqueous
//! problems, computed from their chemical formulas and the embedded
//! databases — not maintained by hand.
//!
//! What remains curated here, deliberately and documented:
//! - `OXYANION_GROUPS`: ~six rows of real chemistry (a sulfate group is
//!   S(6)) that give formulas their valence mapping;
//! - `BOOKING_OVERRIDES`: the protonation state dissolved element totals
//!   are booked as at teaching pH (bicarbonate rather than the database's
//!   carbonate master, dihydrogen phosphate rather than PO4-3);
//! - `ATMOSPHERIC`: physical constants — log10 partial pressures and registry
//!   identities for gases exchanged across an external boundary.
//!
//! Everything else (which compounds map to which elements, which mineral
//! phases exist where, their stoichiometry, hydrate waters, polymorph
//! choice) is derived.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use kerotakis_core::species::{self, Phase};

use crate::databases;
use crate::dbindex::{parse_formula, split_hydrate, DbIndex};

#[derive(Debug, Clone)]
pub enum DerivedRole {
    Solvent,
    /// Element contributions when dissolved (freely soluble or ionic).
    Dissolves(Vec<(String, f64)>),
    /// Enters as an amount-limited mineral phase.
    Mineral {
        phase: String,
        elements: Vec<(String, f64)>,
    },
}

#[derive(Debug, Clone)]
pub struct DerivedPhase {
    pub name: String,
    /// Registry key of the solid this phase is booked as.
    pub species: &'static str,
    /// Waters of crystallisation moved between liquid and crystal.
    pub waters: f64,
    /// Elements the dissolution reaction exchanges with solution.
    pub elements: Vec<(String, f64)>,
    /// log K of the dissolution reaction, from the database that defines
    /// this phase. Carried so a reviewed phase can be posed outside its
    /// home database (see `foreign_phase_definition`).
    pub log_k: Option<f64>,
}

/// Gas phases an open vessel exchanges, with registry identity and log10
/// atmospheric partial pressure. Physical constants, not chemistry the
/// databases know.
pub const ATMOSPHERIC: &[(&str, &str, f64)] = &[
    ("CO2(g)", "CO2", -3.408),
    // Room air holds no hydrogen sulfide at bench resolution. log10 p = -12
    // atm is a numerical stand-in for "absent", not a measured abundance:
    // it makes the open boundary a sink only. The row is admitted solely
    // when the vessel holds reduced sulfur (`atmospheric_gate`), never for
    // sulfate, sulfite or thiosulfate.
    ("H2S(g)", "hydrogen_sulfide", -12.0),
];

/// The valence-tagged component an `ATMOSPHERIC` row requires, where its
/// gas formula alone would name the wrong pool. `H2S` parses to bare S, but
/// sulfate books `S(6)` and the native namespace keeps every sulfur state
/// a separate conserved component (`redox_isolation`): a hydrogen sulfide
/// sink offered to a sulfate solution could only ever see zero.
pub fn atmospheric_gate(phase: &str) -> Option<&'static str> {
    match phase {
        "H2S(g)" => Some("S(-2)"),
        _ => None,
    }
}

/// Whether an `ATMOSPHERIC` row applies to a problem holding `elements`
/// (the partition's component names, valence-tagged where booked so).
pub fn atmospheric_row_applies(phase: &str, elements: &[String]) -> bool {
    if let Some(tag) = atmospheric_gate(phase) {
        return elements.iter().any(|e| e == tag);
    }
    let gas_formula = phase.trim_end_matches("(g)");
    let required = parse_formula(gas_formula).unwrap_or_default();
    required
        .keys()
        .filter(|el| *el != "O" && *el != "H")
        .all(|el| elements.iter().any(|e| e == el))
}

/// Reviewed gas/liquid equilibrium capabilities, independent of an ambient
/// reservoir. A finite supplied gas is not an infinite atmospheric source.
/// HBr's phase data and applicability are recorded with the gas data slice.
pub const EQUILIBRIUM_GASES: &[(&str, &str)] = &[("CO2(g)", "CO2"), ("HBr(g)", "HBr")];

/// Reviewed gas/liquid equilibria admitted ONLY against a finite owned
/// headspace: never as an open-vessel dose and never as an atmospheric
/// reservoir. SO2(g) is the Goldberg-Parker (1985) slice on minteq.v4's
/// `Sulfite` pseudo-element (`aqueous_gases::sulfur_dioxide`). An open
/// beaker keeps its dissolved S(IV): room air holds none at bench
/// resolution and no reviewed escape rate exists, so no instantaneous
/// sink is offered (docs/gas-phase-coverage-20261027.md).
pub const FINITE_EQUILIBRIUM_GASES: &[(&str, &str)] = &[("SO2(g)", "SO2")];

/// Every gas the native solve may equilibrate with a finite headspace.
pub fn finite_headspace_gases() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    EQUILIBRIUM_GASES.iter().chain(FINITE_EQUILIBRIUM_GASES)
}

/// Non-H/O analytical components a gas phase moves between headspace and
/// solution, per mole of gas. Read from the phase name for ordinary gases;
/// SO2(g) is the exception and the reason this exists: its sulfur is the
/// `Sulfite` pseudo-element (decoupled from sulfur redox), never bare `S`,
/// which the redox-coupled routes would speciate as sulfate or sulfide.
/// The H2O its native formula `H2(Sulfite)` carries beyond physical SO2 is
/// not an analytical component: `inventory::complete_basis` closes H/O
/// from the conserved ledger, where the gas is booked as registry SO2.
pub fn gas_component_elements(phase: &str) -> Option<BTreeMap<String, f64>> {
    if phase == "SO2(g)" {
        return Some(BTreeMap::from([("Sulfite".to_string(), 1.0)]));
    }
    let mut formula = parse_formula(phase.trim_end_matches("(g)"))?;
    formula.retain(|element, _| element != "H" && element != "O");
    Some(formula)
}

/// The rows of [`oxyanion_groups`] that are cations: a formula holding one
/// of them has a cation to balance its anions and is not a free acid.
const CATIONIC_GROUPS: &[&str] = &["NH4"];

/// Oxyanion groups: the valence-carrying units formulas decompose into.
/// (Element-count signatures; order matters — longest/most specific first.)
fn oxyanion_groups() -> &'static [(&'static str, &'static str)] {
    &[
        // Ammonium is a valence-carrying unit exactly as an oxyanion is:
        // the nitrogen in NH4Cl is N(-III), and entering it as bare "N"
        // would both hand PHREEQC the nitrate master species and leave the
        // element coupled to pe — an open beaker's air would then oxidise
        // a school salt to nitrate before anything was added to it.
        ("NH4", "N(-3)"),
        // Ammonia is the same valence-carrying unit one proton lighter,
        // and both shipped databases that carry nitrogen speciate it:
        // `NH4+ = NH3 + H+`, with N(-3) mastered by NH4+. Without this row
        // the nitrogen fell through to the residue rules, where bare N is
        // not allowed, and a bottle of household ammonia could not compute
        // its own pH — the one thing a solution of a weak base is for.
        //
        // It must be tried AFTER NH4, and that ordering is chemistry
        // rather than tidiness: ammonium chloride is N,H4,Cl, and NH3 taken
        // first would extract the base and leave a stray proton, booking a
        // school salt as ammonia plus hydrochloric acid. Checked by
        // simulating both tables over all 141 registry compositions on
        // 2026-09-03: exactly one formula changes, and it is this one.
        ("NH3", "N(-3)"),
        // Before the smaller skeletons that fit inside them: C7H5O2 lies in
        // potassium hydrogen phthalate and in salicylic acid.
        ("C9H7O4", "Acetylsalicylate"),
        ("C8H4O4", "Phthalate"),
        ("C7H4O3", "Salicylate"),
        ("C7H5O2", "Benzoate"),
        // Tartrate: tartaric acid C4H6O6 is a dicarboxylate whose C4H4O6
        // unit is mastered by minteq.v4 as Tartarate-2 (with both reviewed
        // protonation constants in the vendored USGS database). Try it
        // before malate/acetate so the skeleton is never mis-split.
        ("C4H4O6", "Tartarate"),
        // Malate before citrate/acetate: malic acid C4H6O5 is a
        // dicarboxylate whose C4H4O5 unit would otherwise be split into
        // two acetates by arithmetic. The reviewed minteq extension above
        // carries both protonation constants.
        ("C4H4O5", "Malate"),
        // Citrate before acetate, because "longest/most specific first" is
        // load-bearing here rather than cosmetic: citric acid's C6H8O7
        // admits two whole acetate units by pure arithmetic, and taking
        // them would book the tribasic acid as something it is not.
        // minteq.v4 is the only shipped database that defines Citrate, and
        // it carries all three protonation constants (log K 6.396, 11.157,
        // 14.285 — pKa 3.13, 4.76, 6.40), so this row is what lets a
        // citric-acid solution compute its own pH instead of refusing.
        ("C6H5O7", "Citrate"),
        // Lactate before acetate, same "most specific first" rule: lactic
        // acid is C3H6O3 and an acetate unit is C2H3O2, which fits inside
        // it by arithmetic and leaves CH3O — not a residue any database
        // can place, so the extraction would refuse rather than mis-book.
        // The order makes that a non-question instead of a near miss.
        ("C3H5O3", "Lactate"),
        ("C2H3O2", "Acetate"), // CH3COO
        // Hypochlorite is NOT here, deliberately — see
        // `extract_hypochlorite` below for why greedy extraction is the
        // wrong shape for it.
        ("HCO3", "C"),
        ("CO3", "C"),
        ("NO3", "N(5)"),
        // Nitrite after nitrate, so a nitrate's three oxygens are never read
        // as a nitrite plus a stray oxygen. wateq4f.dat (`N(+3) NO2-`) and
        // minteq.v4.dat both master N(III) as NO2-, so sodium nitrite books
        // as N(III) rather than as bare N coupled to pe (H3, 2026-11-21).
        ("NO2", "N(3)"),
        ("SO4", "S(6)"),
        ("PO4", "P"),
        ("MnO4", "Mn(7)"),
        // Chromium(VI), 2026-11-26. minteq.v4.dat masters `Cr(6)` as
        // `CrO4-2` and carries `CrO4-2 + H+ = HCrO4-` and
        // `2 CrO4-2 + 2 H+ = Cr2O7-2 + H2O` itself, so a dichromate or
        // chromate formula is a chromium(VI) total and the solve owns the
        // yellow/orange equilibrium. Dichromate first ("most specific
        // first"): its seven oxygens must not be read as one chromate plus
        // a stray CrO3. A group carrying two atoms of its element counts
        // two (see the extraction loop).
        ("Cr2O7", "Cr(6)"),
        ("CrO4", "Cr(6)"),
    ]
}

/// Elements allowed as bare residue after group extraction: those whose
/// aqueous identity is unambiguous (simple cations and halides). Anything
/// else left over (N, S, C, P outside a group; unbalanced O) means the
/// compound's aqueous chemistry is not derivable — honestly unmappable.
///
/// Iodine joined 2026-10-27: wateq4f.dat line 39 and minteq.v4.dat line 51
/// both define `I` with master species `I-` and no other oxidation state,
/// so a bare iodine residue is iodide exactly as a bare bromine residue is
/// bromide. Before this, potassium iodide was "an ionic solute without an
/// aqueous component mapping" and every iodide rate law matched only a
/// bottle name. pitzer.dat has no iodine, so `has_element` keeps an iodide
/// vessel off that route automatically.
///
/// Aluminium joined 2026-11-21 (soluble-salt class A2): wateq4f.dat and
/// minteq.v4.dat both master `Al` as `Al+3` with no other oxidation state,
/// so a bare aluminium residue is the trivalent cation, and its hydrolysis
/// (AlOH+2, Al(OH)2+, ...) is the database's own. pitzer.dat has no
/// aluminium, so `has_element` keeps such a vessel off that route.
/// Aluminium is deliberately NOT in `CATION_RESIDUE`: its oxide and
/// hydroxides are insoluble at bench pH, and the oxide-as-water rule
/// below would dissolve corundum whole.
///
/// Cobalt joined 2026-11-24 (cobalt(II) chloride): minteq.v4.dat masters
/// `Co` as `Co+2` (its Co+3 is a separate redox master), so a bare cobalt
/// residue beside halides is the divalent cation and its hydrolysis and
/// complexes are the database's own; wateq4f.dat and pitzer.dat have no
/// cobalt, so `has_element` keeps such a vessel on a route that does. Like
/// aluminium it is not in `CATION_RESIDUE`: no cobalt oxide is admitted to
/// dissolve as water.
///
/// Chromium joined 2026-11-25 (chromium(III), the product of dichromate
/// reductions): minteq.v4.dat masters `Cr` as chromate (`CrO4-2`, Cr(6))
/// with `Cr(3)` (`Cr(OH)2+`) a separate redox state, so a chromium(III)
/// residue is booked as `Cr+3` and its hydrolysis is the database's own;
/// wateq4f.dat and pitzer.dat have no chromium. Chromium(VI) is NOT
/// admitted: potassium dichromate and chromate still dissolve without
/// speciation, because booking a Cr(6) total back as `Cr+3` would be a
/// silent reduction.
///
/// Nickel joined 2026-11-27 (nickel(II) hydroxide): wateq4f.dat (line 54)
/// and minteq.v4.dat (line 66) both master `Ni` as `Ni+2` with no other
/// oxidation state, so a bare nickel residue is the divalent cation and its
/// hydrolysis and complexes are the database's own; pitzer.dat has no
/// nickel. Like aluminium it is not in `CATION_RESIDUE`: no nickel oxide is
/// admitted to dissolve as water.
///
/// Tin joined 2026-12-23, as tin(II), the one state `Sn` has once
/// `crate::tin` has given tin(IV) an element of its own.
const RESIDUE_OK: &[&str] = &[
    "Na", "K", "Ca", "Mg", "Ag", "Li", "Sr", "Ba", "Cl", "Br", "I", "F", "Cu", "Mn", "Fe", "Zn",
    "Pb", "Al", "Co", "Cr", "Ni", "Sn",
];

/// The subset of `RESIDUE_OK` that forms simple cations.
///
/// Oxygen left over after the hydrogen is accounted for is *oxide* oxygen
/// when the only thing beside it is a metal: CuO dissolves as Cu²⁺ + H₂O,
/// the oxide leaving as water exactly as hydroxide does, and PHREEQC's
/// `pH charge` recovers the protons it consumed. With a halogen residue the
/// same arithmetic would be wrong — the oxygen in hypochlorite is bound to
/// chlorine and is not available as water — which is what the original
/// oxygen guard was protecting against, rather more broadly than it needed
/// to: it rejected every simple metal oxide in the databases.
const CATION_RESIDUE: &[&str] = &[
    "Na", "K", "Ca", "Mg", "Ag", "Li", "Sr", "Ba", "Cu", "Mn", "Fe", "Zn", "Pb",
];

/// The subset of `RESIDUE_OK` that carries exactly one negative charge in
/// solution, so a metal halide's stoichiometry fixes the metal's state.
const HALIDE_RESIDUE: &[&str] = &["Cl", "Br", "I", "F"];

/// Every metal of `RESIDUE_OK`. Cobalt and nickel are left out of
/// `CATION_RESIDUE` because its oxide rule would let their dense oxides form
/// where a beaker gives the hydroxide; a sulfide has no such rival.
fn is_cation_residue(element: &str) -> bool {
    RESIDUE_OK.contains(&element) && !HALIDE_RESIDUE.contains(&element)
}

/// Acids this lab can name but no shipped database can speciate.
///
/// A carboxylic acid that dissolves and leaves the solution at pH 7.00 is
/// the exact failure this table exists to prevent. Where a database
/// carries the anion, nothing is needed here — citrate is in minteq.v4
/// and computes its own pH through `oxyanion_groups`. Where no database
/// carries it, the acid still dissolves (it genuinely does dissolve) but
/// its protons are not in the speciation, and the solver must say so
/// instead of returning a neutral answer that looks like a result.
///
/// Malate is in none of the roughly forty PHREEQC databases vendored with
/// iphreeqc, let alone the four this lab ships — checked by name against
/// every `.dat` in `vendor/iphreeqc/database` on 2026-08-29. minteq.v4
/// carries tartrate and citrate and a dozen other organic ligands, and
/// simply does not carry this one.
///
/// Each row is (registry key, what is missing). The message the solver
/// builds from it names the substance, so a reader is told which bottle
/// on the bench the caveat is about.
pub const UNSPECIATED_ACIDS: &[(&str, &str)] = &[
    (
        "gluconic_acid",
        "no shipped database defines a gluconate species, so its acid proton is missing from this pH",
    ),
    (
        "maltobionic_acid",
        "no shipped database defines a maltobionate species, so its acid proton is missing from this pH",
    ),
    (
        "lactobionic_acid",
        "no shipped database defines a lactobionate species, so its acid proton is missing from this pH",
    ),
];

/// Molecular carboxylic acids whose anion minteq.v4 masters, by registry
/// key. A formula cannot say this: propanoic acid is C3H6O2 and so is methyl
/// acetate. minteq.v4 carries `H+ + Formate- = H(Formate)` at log K 3.745,
/// propionate at 4.874 and butyrate at 4.819, each with its enthalpy and each
/// from NIST 46. The total books back under the acid, as malate's does.
const MOLECULAR_ACIDS: &[(&str, &str)] = &[
    ("formic_acid", "Formate"),
    ("propanoic_acid", "Propionate"),
    ("butanoic_acid", "Butyrate"),
    // The zwitterion is minteq.v4's H(Glycine), pKa 2.35 and 9.78.
    ("glycine", "Glycine"),
    // By key, because half the sugar acids share its formula.
    ("ascorbic_acid", "Ascorbate"),
];

/// Substances no shipped database can speciate AT ALL.
///
/// `UNSPECIATED_ACIDS` above is about a missing acidity: the substance
/// dissolves and its protons are absent from the pH. This is the total
/// case — nothing gives the thing an aqueous role, so it sits in the water
/// and the solver has nothing whatever to say about it.
///
/// Until this table existed it said nothing, and that was the defect. A
/// beaker of bleach and water produced, in full:
///
/// ```text
/// v1: +27.6714 mol water
/// v1: +0.0050 mol bleach (sodium hypochlorite)
/// v1: the pH meter reads nothing — no aqueous solution has been
///     characterised in this vessel
/// ```
///
/// Every line true, and between them they never say the bleach is why. A
/// learner is told an instrument failed.
///
/// **The table is empty, and the way its one row left is the point.** That
/// row was bleach, and the sentence it carried said that "no thermodynamic
/// database defines a hypochlorite species … and the `ClO-` matches are
/// all perchlorate". Both halves were false, and the file that falsifies
/// them was already vendored here:
/// `vendor/iphreeqc/database/llnl.dat` line 107 is
/// `Cl(1)     ClO-      0         Cl`, with perchlorate three lines below
/// it as `Cl(7)`, and line 4493 is `H+ + ClO- = HClO`, `log_k 7.5692`. The
/// search that sentence claimed to have run cannot have reached llnl.dat,
/// and its second half — that the `ClO-` matches "are all perchlorate" —
/// is not a search result at all but a guess about what a search would
/// have found. It shipped to learners for three days. A refusal is a claim
/// about the world and can be wrong in exactly the way a computed number
/// can be wrong, only worse: nobody re-derives it.
/// `databases::minteq_v4()` now borrows the couple, and the beaker of
/// bleach reads pH 9.8.
///
/// The machinery is kept rather than deleted because the case it exists
/// for is real and recurs; the empty slice is the honest current state of
/// it. Each row carries its whole sentence rather than a fragment, because
/// the reason differs in kind between rows and a shared wrapper would
/// flatten them. Membership is a strong claim — it must be checked against
/// every `.dat` vendored with iphreeqc, and `grep -n` in that directory is
/// the check, not memory of an earlier search — and it is what earns the
/// `NotInAnyDatabase` cause: not in our gift, and not in anybody's.
pub const UNSPECIATED_SOLUTES: &[(&str, &str)] = &[];

/// How dissolved element totals are booked back into the vessel inventory:
/// the database's master species, unless overridden by the documented
/// protonation-state choice.
const BOOKING_OVERRIDES: &[(&str, &str)] = &[
    ("C", "HCO3-"),
    // minteq.v4 masters bare `Co` as `Co+3` (with `Co(2)`/`Co(3)` as its
    // redox states). The bench's cobalt is cobalt(II) — the chloride and
    // nitrate on a shelf — so, as for iron, "cobalt" means Co+2.
    ("Co", "Co+2"),
    // minteq.v4 masters bare `Cr` as chromate, Cr(6). The only chromium
    // admitted to a solve is chromium(III) (see `RESIDUE_OK`), so it books
    // back as Cr+3.
    ("Cr", "Cr+3"),
    // minteq.v4 masters tin(II) as Sn(OH)2, which is a solid's name here.
    ("Sn", "Sn+2"),
    (crate::tin::TIN_FOUR, "Sn+4"),
    ("Cr(3)", "Cr+3"),
    // Chromium(VI) books on its master, chromate; the protonation split
    // below names the hydrogen chromate and dichromate shares.
    ("Cr(6)", "CrO4-2"),
    ("P", "H2PO4-"),
    ("Acetate", "CH3COO-"),
    // Lactate's master species is `Lactate-`, which is not a registry key;
    // the registry pairs the ion with its acid as `lactate` / `lactic_acid`,
    // word keys rather than formulae, which is how that pair was already
    // named. Frozen with kerotakis-59 before the registry row was written,
    // because `PROTONATION_SPLITS` below hard-codes the string and a later
    // rename would be a silent mis-book rather than a compile error.
    ("Lactate", "lactate"),
    // Malate books its total under malic_acid; all three native protolytic
    // states return to that one registry identity, while pH still comes
    // from the native distribution. The registry has no separate malate
    // salt row, and protonation-specific names would add no observation
    // here. The split below keeps the native shares visible in the ledger.
    ("Malate", "malic_acid"),
    // Tartrate's total books under the free acid identity; its three
    // protolytic states share that registry row, matching the malate
    // convention and the minteq.v4 protonation split below.
    ("Tartarate", "tartaric_acid"),
    // Oxalate, on the same convention: salts and acid book as the acid, the
    // key the permanganate titration reads.
    ("Oxalate", "H2C2O4"),
    // `MOLECULAR_ACIDS`, on the same convention.
    ("Formate", "formic_acid"),
    ("Propionate", "propanoic_acid"),
    ("Butyrate", "butanoic_acid"),
    ("Glycine", "glycine"),
    ("Ascorbate", "ascorbic_acid"),
    ("Acetylsalicylate", "aspirin"),
    ("Benzoate", "benzoic_acid"),
    ("Salicylate", "salicylic_acid"),
    ("Phthalate", "phthalic_acid"),
    ("Phenolate", "phenol"),
    ("Naphtholate", "naphthol"),
    ("Vanillinate", "vanillin"),
    ("Paracetamolate", "paracetamol"),
    ("Aniline", "aniline"),
    // minteq.v4's citrate master species is `Citrate-3`, which is not a
    // registry key; the registry books the fully deprotonated ion under
    // its formula, exactly as acetate books as CH3COO-. Without this the
    // rebuild would find no booking ion for the Citrate element and
    // panic rather than return the citrate mass to the vessel.
    ("Citrate", "C6H5O7-3"),
    // Hypochlorite's master species in the borrowed block is
    // `Hypochlorite-`, which PHREEQC insists on and no chemist writes; the
    // registry's word for the same ion is `ClO-`, added with this change so
    // that a solved bleach solution has somewhere honest to book. Required
    // rather than optional: the master-species fallback would book matter
    // into `Hypochlorite-`, which nothing downstream can resolve.
    ("Hypochlorite", "ClO-"),
    ("Chlorate", "ClO3-"),
    ("Perchlorate", "ClO4-"),
    // Without a split, as thiosulfate: only strong acid protonates it.
    ("Iodate", "IO3-"),
    // Thiosulfate's master species in the borrowed block is
    // `Thiosulfate-2`, which PHREEQC insists on because a master species
    // must contain its element's name; the registry - and every chemist -
    // writes `S2O3-2`. There is no protonation split beside it, and that
    // is the citrate precedent rather than an omission: the couple's pKa
    // is 1.01, so above pH 3 the anion is the whole of the element and
    // naming the total after it loses nothing. In the practical's beaker
    // a small fraction is `H(Thiosulfate)-`, which the pH accounts for
    // and the ledger books under the anion, exactly as minteq's three
    // citrate constants all book back as `C6H5O7-3`.
    ("Thiosulfate", "S2O3-2"),
    // Tetrathionate's master species in the borrowed block is
    // `Tetrathionate-2` for the same PHREEQC naming reason; the registry
    // writes `S4O6-2`. No protonated form exists in any vendored database
    // (llnl.dat line 1306 defines only the dianion), so no split.
    ("Tetrathionate", "S4O6-2"),
    // Reduced sulfur. wateq4f masters `S(-2)` as `H2S`, which is not a
    // registry key (the gas is `hydrogen_sulfide`), and minteq.v4 as
    // `HS-`; without this row the booking would depend on which database
    // the derivation happens to read first. `HS-` is the aqueous-basis ion
    // added with sodium sulfide. It stays the booking ion whenever the
    // `PROTONATION_SPLITS` columns are absent (pitzer has no S(-2)); where
    // they are present the split below divides the total between H2S(aq),
    // HS- and S-2.
    ("S(-2)", "HS-"),
    // Sulfite's master species in the borrowed block is `Sulfite-2` for
    // the same PHREEQC reason; the registry writes `SO3-2`. UNLIKE
    // thiosulfate this row does NOT stand alone - there is a
    // `PROTONATION_SPLITS` entry beside it, because the bench stocks two
    // sulfite bottles that sit on opposite sides of pKa 7.20: sodium
    // sulfite hydrolyses to pH 9.70 and is almost all `SO3-2`, sodium
    // bisulfite reads pH 4.17 and is almost all `HSO3-`. One booking ion
    // would book one of them as a species it is barely any of, which is
    // the acetate bug, not the citrate case.
    ("Sulfite", "SO3-2"),
    // Same shape, for the reviewed ligand slice: PHREEQC's component is
    // `Thiocyanate`, the registry's word for the ion is `SCN-`.
    ("Thiocyanate", "SCN-"),
    // The conserved hexacyanoferrate anions (complexation's minteq.v4 slice).
    ("Ferrocyanide", "Fe(CN)6-4"),
    ("Ferricyanide", "Fe(CN)6-3"),
    ("Mn(7)", "MnO4-"),
    // Bare manganese books as the reduced ion, which is what the databases
    // treat as the master species and what dissolved manganese actually is
    // at bench conditions. Needed once MnO2 entered the registry: it is the
    // first substance to put Mn in solution as anything but permanganate.
    ("Mn", "Mn+2"),
    // Iron books as the reduced ion, which is the databases' master
    // species and what dissolving an iron(II) salt actually gives.
    ("Fe", "Fe+2"),
    ("Cu", "Cu+2"),
];

// Database presence alone does not establish a realizable solid. Powell
// et al. (IUPAC, 2009), §7.1, find that nominal solid Pb(OH)2 preparations
// are basic salts or oxide mixtures and cannot establish the pure phase.
// Keep the database match visible in the crosswalk without posing it as
// an aqueous equilibrium solid. Pb(OH)2(aq) is a separate native species.
// https://doi.org/10.1351/PAC-REP-09-03-05
//
// Sand neither dissolves in lye nor grows out of water glass in an afternoon,
// and no other silica the databases have is the grain on the shelf. What falls
// out of a silicate solution is `silica_gel`.
const UNADMITTED_AQUEOUS_SOLIDS: &[&str] = &["Pb(OH)2", "SiO2"];

pub struct Derived {
    pub wateq4f: DbIndex,
    pub minteq: DbIndex,
    pub pitzer: DbIndex,
    /// sit.dat, indexed for the activity-model routes only. Deliberately
    /// NOT in [`DB_TAGS`]: it contributes no candidate phases, roles or
    /// crosswalk rows, so every derived table stays exactly as it was.
    pub sit: DbIndex,
    roles: BTreeMap<&'static str, DerivedRole>,
    phases: Vec<DerivedPhase>,
    /// Every matched polymorph across every database, resolvable by
    /// name — readback must recognise Fe(OH)3(a) even though the
    /// deduped candidate list carries Ferrihydrite.
    all_phases: Vec<DerivedPhase>,
    /// (species, db_tag) → the stablest polymorph name IN that
    /// database. The dedupe above is database-blind by design (one
    /// candidate per solid); this map is how an input written for a
    /// specific database poses that database's own polymorph.
    db_best: BTreeMap<(String, &'static str), String>,
    bookings: BTreeMap<String, &'static str>,
}

static DERIVED: OnceLock<Derived> = OnceLock::new();

pub fn derived() -> &'static Derived {
    DERIVED.get_or_init(Derived::build)
}

pub fn role(key: &str) -> Option<&'static DerivedRole> {
    derived().roles.get(key)
}

pub fn candidate_phases() -> &'static [DerivedPhase] {
    &derived().phases
}

/// Every phase that is a registry solid, under each of its database names.
pub fn all_phases() -> &'static [DerivedPhase] {
    &derived().all_phases
}

/// The stablest admitted phase `db_tag` defines for registry solid `key`.
/// `None` also covers phases excluded by aqueous component/oxidation-state
/// or separately owned phase rules; it does not establish database absence.
pub fn routed_phase_for_solid(key: &str, db_tag: &str) -> Option<&'static str> {
    let tag: &'static str = DB_TAGS.iter().find(|t| **t == db_tag).copied()?;
    derived()
        .db_best
        .get(&(key.to_string(), tag))
        .map(String::as_str)
}

/// A non-gas phase the database defines for this registry solid, whether
/// or not the aqueous route may pose it. Exact composition/hydrate matching
/// is the crosswalk's identity test; the lowest log K selects a polymorph.
/// This is diagnostic database presence, NEVER an aqueous admission grant.
pub fn defined_phase_for_solid(key: &str, db_tag: &str) -> Option<&'static str> {
    let tag = DB_TAGS.iter().find(|tag| **tag == db_tag).copied()?;
    index_for(tag)
        .phases
        .iter()
        .filter(|(_, info)| {
            !info.is_gas && registry_solid_matching(&info.composition, info.waters) == Some(key)
        })
        .min_by(|(name_a, a), (name_b, b)| {
            a.log_k
                .unwrap_or(f64::MAX)
                .total_cmp(&b.log_k.unwrap_or(f64::MAX))
                .then_with(|| name_a.cmp(name_b))
        })
        .map(|(name, _)| name.as_str())
}

pub fn phase_by_name(name: &str) -> Option<&'static DerivedPhase> {
    let d = derived();
    d.phases
        .iter()
        .find(|p| p.name == name)
        .or_else(|| d.all_phases.iter().find(|p| p.name == name))
}

/// The phase name to pose in `db_tag` for whatever solid `name` names:
/// the name itself if that database defines it, else the database's own
/// stablest polymorph of the same registry solid, else None — and a
/// None is exactly the case where the honesty pass's supersaturation
/// note is the right answer.
pub fn phase_in_db(name: &str, db_tag: &str) -> Option<&'static str> {
    let d = derived();
    let tag: &'static str = DB_TAGS.iter().find(|t| **t == db_tag).copied()?;
    if index_for(tag).has_phase(name) {
        return d
            .all_phases
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.name.as_str());
    }
    let species = phase_by_name(name)?.species;
    d.db_best
        .get(&(species.to_string(), tag))
        .map(String::as_str)
}

/// How far down the polymorph order a database phase sorts, added to its
/// log K: `-1e6` (always first) for the AMORPHOUS / freshly precipitated
/// form of a binary metal sulfide, `0` for everything else.
///
/// The stablest-polymorph rule (lowest log K) is the right default for a
/// mineral added as itself, but a metal sulfide precipitated from solution
/// at room temperature is not sphalerite: it is the fresh, poorly
/// crystalline solid, orders of magnitude more soluble. That is the basis
/// of the classical H2S separation: ZnS stays dissolved in ~0.3 M and
/// stronger HCl while CuS and PbS precipitate. With sphalerite (wateq4f
/// log K -11.618 for ZnS + H+ = Zn+2 + HS-) the bench put ZnS down from
/// 1 M HCl. The same databases carry the fresh solid, wateq4f `ZnS(a)` and
/// minteq.v4 `ZnS(am)` (log K -9.052; J. W. Ball and D. K. Nordstrom,
/// WATEQ4F, USGS Open-File Report 91-183, 1991), which stays dissolved
/// there. Only polymorphs the databases themselves define are chosen
/// between; nothing is invented, and a sulfide with no amorphous entry
/// (CuS covellite, PbS galena) keeps its crystal.
///
/// The same holds for a binary metal hydroxide M(OH)n: what forms when lye
/// or ammonia meets a metal salt at room temperature is the gelatinous,
/// amorphous hydroxide, not an aged crystal. wateq4f `Zn(OH)2-a` (log K
/// 12.45) and minteq.v4 `Zn(OH)2(am)` (12.474) against epsilon-Zn(OH)2
/// (11.5 / 11.534) are the databases' own fresh entries (Ball and
/// Nordstrom 1991, above). With the aged crystal the bench left 89% of a
/// zinc hydroxide precipitate standing in 0.7 M NaOH, where the classical
/// amphoteric test dissolves it to zincate, Zn(OH)4 2-; the more soluble
/// fresh solid redissolves through the very same Zn(OH)4-2 and ammine
/// mass action, with no constant added. A hydroxide with a single entry
/// (Ni(OH)2) is unaffected, as is any oxide. Aluminium hydroxide
/// takes the same route: wateq4f `Al(OH)3(a)` and minteq.v4 `Al(OH)3(am)`
/// (log K 10.8 each) over gibbsite (8.11 / 8.291).
///
/// Iron(II) carbonate and copper(II) hydroxide have no such entry in the
/// databases; `complexation` adds `FeCO3(fresh)` and `Cu(OH)2(fresh)`.
///
/// Silica, alumina and other oxides stay out: sand and corundum on the
/// shelf are crystalline and kinetically inert, and those polymorph
/// choices need their own review.
pub fn fresh_precipitate_rank(registry_key: &str, phase_name: &str) -> f64 {
    const NONMETALS: &[&str] = &[
        "H", "O", "C", "N", "S", "P", "F", "Cl", "Br", "I", "B", "Se", "Si", "As", "Te",
    ];
    // wateq4f spells its one amorphous hydroxide `Zn(OH)2-a`.
    // `(alpha)` and `(pnk)` are the forms hydrogen sulfide first gives with
    // nickel, cobalt and manganese; the aged forms no longer redissolve in acid.
    // An extension of ours that says so is the fresh solid of any kind.
    if phase_name.ends_with("(fresh)") {
        return -1.0e6;
    }
    let fresh = ["(a)", "(am)", "-a", "(alpha)", "(pnk)"];
    if !fresh.iter().any(|suffix| phase_name.ends_with(suffix)) {
        return 0.0;
    }
    let Some(data) = species::REGISTRY.iter().find(|s| s.key == registry_key) else {
        return 0.0;
    };
    let Ok(f) = kerotakis_core::stoich::parse_formula(data.formula) else {
        return 0.0;
    };
    let binary_metal_sulfide = f.counts.len() == 2
        && f.counts.contains_key("S")
        && f.counts
            .keys()
            .all(|e| e == "S" || !NONMETALS.contains(&e.as_str()));
    // M(OH)n: exactly one metal, and oxygen and hydrogen in equal counts.
    let binary_metal_hydroxide = f.counts.len() == 3
        && f.counts
            .get("O")
            .is_some_and(|o| f.counts.get("H") == Some(o))
        && f.counts
            .keys()
            .all(|e| e == "O" || e == "H" || !NONMETALS.contains(&e.as_str()));
    if binary_metal_sulfide || binary_metal_hydroxide {
        -1.0e6
    } else {
        0.0
    }
}

/// A `PHASES` input block for a solid the routed database lacks under every
/// name, as the database that has it writes it.
///
/// A solid that cannot be posed is dissolved whole: 20 g of barium carbonate
/// vanished in a beaker of water on `pitzer.dat`, and 5 g of magnesium fluoride
/// on `wateq4f.dat`. A solubility product is a statement about ion activities,
/// so it carries over wherever the ions are the same species. That is the
/// condition here: the solid dissolves to nothing but ions both files have as
/// masters, and the entry comes with its own temperature terms. Redox
/// reactions and complexes stay at home. Salts with a measured solubility
/// (`solubility-v1.toml`) are held to that instead.
pub fn foreign_phase_definition(name: &str, db_tag: &str) -> Option<String> {
    static BORROWED: OnceLock<BTreeMap<&'static str, BTreeMap<String, String>>> = OnceLock::new();
    BORROWED
        .get_or_init(|| {
            DB_TAGS
                .iter()
                .chain(&["sit"])
                .map(|tag| (*tag, borrowed_phases(tag)))
                .collect()
        })
        .get(db_tag)?
        .get(name)
        .cloned()
}

fn borrowed_phases(tag: &'static str) -> BTreeMap<String, String> {
    let d = derived();
    let routed = index_for(tag);
    let homes = [databases::wateq4f(), databases::minteq_v4()].map(String::from_utf8_lossy);
    let mut out = BTreeMap::new();
    for phase in &d.all_phases {
        if routed.has_phase(&phase.name)
            || d.db_best.contains_key(&(phase.species.to_string(), tag))
            || kerotakis_core::solubility::row_for(phase.species).is_some()
            || !matches!(
                d.roles.get(phase.species),
                Some(DerivedRole::Mineral { .. })
            )
        {
            continue;
        }
        let entry = homes
            .iter()
            .find_map(|text| phase_entry(text, &phase.name))
            .filter(|entry| dissolves_to_shared_ions(&entry[0], routed));
        if let Some(entry) = entry {
            out.insert(
                phase.name.clone(),
                format!(
                    "PHASES\n    {}\n        {}\n",
                    phase.name,
                    entry.join("\n        ")
                ),
            );
        }
    }
    out
}

/// The reaction and constants of a phase, line by line, as a database file
/// writes them. `None` without a constant.
fn phase_entry(database: &str, name: &str) -> Option<Vec<String>> {
    let mut lines = database
        .lines()
        .skip_while(|line| line.trim() != "PHASES")
        .map(|line| line.split('#').next().unwrap_or("").trim_end());
    lines.find(|line| {
        !line.starts_with(char::is_whitespace) && line.split_whitespace().next() == Some(name)
    })?;
    let mut lines = lines.map(str::trim).filter(|line| !line.is_empty());
    let reaction = lines.next().filter(|line| line.contains('='))?;
    let mut entry = vec![reaction.to_string()];
    entry.extend(
        lines
            .take_while(|line| {
                let word = line.trim_start_matches('-').to_ascii_lowercase();
                ["log_k", "delta_h", "analytic"]
                    .iter()
                    .any(|key| word.starts_with(key))
            })
            .map(str::to_string),
    );
    (entry.len() > 1).then_some(entry)
}

/// Whether a dissolution reaction names only water, its ions and master
/// species of `index`, apart from the solid it starts with.
fn dissolves_to_shared_ions(reaction: &str, index: &DbIndex) -> bool {
    let Some((left, right)) = reaction.split_once('=') else {
        return false;
    };
    let shared = |term: &str| {
        let species = term
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        matches!(species, "H2O" | "H+" | "OH-") || index.species_element.contains_key(species)
    };
    left.split(" + ").skip(1).all(shared) && right.split(" + ").all(shared)
}

/// Element states whose registry name is a question about protonation
/// rather than about oxidation.
///
/// The readback books an element total as one ion. That is the right shape
/// for a state whose identity is settled — dissolved chloride is Cl⁻ at
/// every pH this bench reaches — and the wrong shape for reduced nitrogen,
/// which is ammonia above pKa 9.25 and ammonium below it. Both are registry
/// species, both are what the beaker actually holds, and which one it is
/// decides whether the solution smells: `senses::waft` walks the vessel
/// looking for NH3 by key. Booking a bottle of household ammonia as
/// ammonium would have stopped it smelling of ammonia the moment its pH
/// was measured — the model would have been right about the number and
/// wrong about the thing.
///
/// Each row is (element state, &[(database species, registry key)]). The
/// species are asked for by name in `SELECTED_OUTPUT` and the state's total
/// is divided between the registry keys in proportion to the molalities
/// that come back, so the split is the solve's own and not a curated guess
/// about teaching pH. A state listed here still needs its booking ion:
/// that stays the answer whenever the columns are absent — pitzer carries
/// no nitrogen at all.
/// Note the asymmetry in each row: the database's spelling on the left,
/// the registry's on the right, and they are not the same word. minteq.v4
/// writes undissociated acetic acid `H(Acetate)`; this lab writes
/// `CH3COOH`. Asking PHREEQC for the registry key, or booking the database
/// name, would each fail silently in its own direction.
pub const PROTONATION_SPLITS: &[(&str, &[(&str, &str)])] = &[
    (
        "C",
        &[
            ("CO2", "CO2(aq)"),
            // MINTEQ's hydrated neutral-carbon basis. Solvent completion
            // supplies the H2O difference; water has zero basis enthalpy.
            ("H2CO3", "CO2(aq)"),
            ("HCO3-", "HCO3-"),
            ("CO3-2", "CO3-2"),
        ],
    ),
    (
        "P",
        &[
            ("H3PO4", "H3PO4"),
            ("H2PO4-", "H2PO4-"),
            ("HPO4-2", "HPO4-2"),
            ("PO4-3", "PO4-3"),
        ],
    ),
    ("N(-3)", &[("NH3", "NH3"), ("NH4+", "NH4+")]),
    // pKa 3.2. A fluoride in strong acid is hydrogen fluoride, which is what
    // burns, and what lets more of the salt dissolve.
    ("F", &[("HF", "HF"), ("F-", "F-")]),
    // Acetate. The consequence is larger than the row: booking the whole
    // element total as `CH3COO-` left undissociated acetic acid out of the
    // ledger entirely, and two curated reactions name it as a reactant —
    // `NaHCO₃ + CH₃COOH` and `CaCO₃ + 2 CH₃COOH`, vinegar and baking soda
    // and vinegar on an eggshell. Both were unable to fire in a beaker with
    // water in it, because by the time the second reagent arrived the acid
    // in their reactant list was no longer there. See
    // `tests/curated_reactants_survive_a_solve.rs`, which now enforces that
    // a curated reaction can find its own reactants after a solve.
    (
        "Acetate",
        &[("H(Acetate)", "CH3COOH"), ("Acetate-", "CH3COO-")],
    ),
    // Lactate, for the same reason acetate is here: booking the whole
    // element total as the anion would drop the undissociated acid out of
    // the ledger, and a lactic fermentation makes nothing else. The
    // database spelling is on the left and the registry's on the right,
    // and as with acetate they are not the same word.
    (
        "Lactate",
        &[("H(Lactate)", "lactic_acid"), ("Lactate-", "lactate")],
    ),
    // Malate: the two carboxyl protons are real in the bench range. All
    // three native states book to malic_acid so the conserved inventory is
    // one named acid; the fractions record the solve's protonation split.
    (
        "Malate",
        &[
            ("H2(Malate)", "malic_acid"),
            ("H(Malate)-", "malic_acid"),
            ("Malate-2", "malic_acid"),
        ],
    ),
    (
        "Tartarate",
        &[
            ("H2(Tartarate)", "tartaric_acid"),
            ("H(Tartarate)-", "tartaric_acid"),
            ("Tartarate-2", "tartaric_acid"),
        ],
    ),
    (
        "Oxalate",
        &[
            ("H2(Oxalate)", "H2C2O4"),
            ("H(Oxalate)-", "H2C2O4"),
            ("Oxalate-2", "H2C2O4"),
        ],
    ),
    (
        "Formate",
        &[("H(Formate)", "formic_acid"), ("Formate-", "formic_acid")],
    ),
    (
        "Propionate",
        &[
            ("H(Propionate)", "propanoic_acid"),
            ("Propionate-", "propanoic_acid"),
        ],
    ),
    (
        "Butyrate",
        &[
            ("H(Butyrate)", "butanoic_acid"),
            ("Butyrate-", "butanoic_acid"),
        ],
    ),
    (
        "Glycine",
        &[
            ("H2(Glycine)+", "glycine"),
            ("H(Glycine)", "glycine"),
            ("Glycine-", "glycine"),
        ],
    ),
    // Silica: every state books as the acid, like malate.
    (
        "Si",
        &[
            ("H4SiO4", "H4SiO4"),
            ("H3SiO4-", "H4SiO4"),
            ("H2SiO4-2", "H4SiO4"),
        ],
    ),
    (
        "Ascorbate",
        &[
            ("H2(Ascorbate)", "ascorbic_acid"),
            ("H(Ascorbate)-", "ascorbic_acid"),
            ("Ascorbate-2", "ascorbic_acid"),
        ],
    ),
    (
        "Acetylsalicylate",
        &[
            ("H(Acetylsalicylate)", "aspirin"),
            ("Acetylsalicylate-", "aspirin"),
        ],
    ),
    (
        "Benzoate",
        &[
            ("H(Benzoate)", "benzoic_acid"),
            ("Benzoate-", "benzoic_acid"),
        ],
    ),
    (
        "Salicylate",
        &[
            ("H2(Salicylate)", "salicylic_acid"),
            ("H(Salicylate)-", "salicylic_acid"),
            ("Salicylate-2", "salicylic_acid"),
        ],
    ),
    (
        "Phthalate",
        &[
            ("H2(Phthalate)", "phthalic_acid"),
            ("H(Phthalate)-", "phthalic_acid"),
            ("Phthalate-2", "phthalic_acid"),
        ],
    ),
    (
        "Phenolate",
        &[("H(Phenolate)", "phenol"), ("Phenolate-", "phenol")],
    ),
    (
        "Naphtholate",
        &[("H(Naphtholate)", "naphthol"), ("Naphtholate-", "naphthol")],
    ),
    (
        "Vanillinate",
        &[("H(Vanillinate)", "vanillin"), ("Vanillinate-", "vanillin")],
    ),
    (
        "Paracetamolate",
        &[
            ("H(Paracetamolate)", "paracetamol"),
            ("Paracetamolate-", "paracetamol"),
        ],
    ),
    (
        "Aniline",
        &[("Aniline", "aniline"), ("H(Aniline)+", "aniline")],
    ),
    // Hypochlorite, and here the split is not a convenience: pKa 7.57 sits
    // in the middle of the range a bench works in, so which member the
    // beaker holds is a real question at every step rather than a formality
    // at the extremes. Diluted bleach at pH 9.8 is 99% the anion; the same
    // bleach with a descaler poured into it is almost entirely the
    // undissociated acid, which is the form that then makes chlorine. A
    // single booking ion would have named both of those `ClO-` and lost the
    // distinction the hazard turns on.
    //
    // The asymmetry is at its widest in this row, and it is PHREEQC's
    // doing rather than a choice: a master species must contain its
    // element's name, so the borrowed block spells the couple
    // `Hypochlorite-` and `H(Hypochlorite)` where the registry — and every
    // chemist — writes `ClO-` and `HClO`.
    (
        "Hypochlorite",
        &[("H(Hypochlorite)", "HClO"), ("Hypochlorite-", "ClO-")],
    ),
    // Sulfite, and this is the row the whole change turns on. Thiosulfate
    // took the citrate precedent and had NO split: at pKa 1.01 the anion is
    // the whole of the element anywhere a bench works, so naming the total
    // after it lost nothing.
    //
    // Sulfite needs the split for a reason that is NOT "pKa 7.20 is in the
    // working range so the beaker is half and half". Measured, a sulfite
    // beaker is not half and half: the salt hydrolyses to pH 9.70 and is
    // 99.86 % `SO3-2`. The reason is that the bench stocks BOTH bottles,
    // and they straddle the constant - `NaHSO3` reads pH 4.17 and is
    // 99.83 % `HSO3-`. A single booking ion is wrong for one of the two
    // whichever one is picked. Acidify the sulfite and both forms are real
    // in one vessel as well: 0.002 mol of HCl gives pH 7.04, 60/40.
    (
        "Sulfite",
        &[
            // Neutral S(IV), Goldberg-Parker slice: booked as the
            // registry's SO2 (dissolved), the H2O of `H2(Sulfite)` closed
            // by the H/O basis like MINTEQ's H2CO3 -> CO2(aq).
            ("H2(Sulfite)", "SO2"),
            ("H(Sulfite)-", "HSO3-"),
            ("Sulfite-2", "SO3-2"),
        ],
    ),
    // Boron, and this split is the borax buffer itself. `H3BO3 = H2BO3- +
    // H+` is log K −9.236 in minteq.v4 (line 4912) and −9.24 in wateq4f
    // (line 335), so pKa 9.24 — and a borax solution sits AT that pKa by
    // construction rather than near it: dissolving Na₂B₄O₇ books four
    // borons against two sodiums, the charge balance asks for two moles of
    // anion out of four moles of boron, and half-neutralised is the
    // definition of a buffer at its pKa. Booking the element total under a
    // single ion would have named a 50:50 mixture after one of its halves.
    //
    // Unlike hypochlorite, no spelling is borrowed here: `H3BO3` and
    // `H2BO3-` are the names both routed databases that carry the couple
    // already use, and they are the registry's keys unchanged. pitzer
    // spells the same pair `B(OH)3`/`B(OH)4-`; `OTHER_SPELLINGS` below
    // carries that, so the brine route reports the same split.
    ("B", &[("H3BO3", "H3BO3"), ("H2BO3-", "H2BO3-")]),
    // Chromium(VI) (2026-11-26): chromate, hydrogen chromate and the
    // dimer, all minteq.v4's own species (`CrO4-2 + H+ = HCrO4-` log K
    // 6.51, `2 CrO4-2 + 2 H+ = Cr2O7-2 + H2O` log K 14.56, both NIST46.4
    // as minteq.v4.dat cites them), so adding
    // acid turns a chromate solution to dichromate and base turns it back
    // without any route of ours. The readback weights each share by the
    // chromium it carries, so the dimer is not double counted. The
    // database's ion pairs and mixed complexes (KCrO4-, NaCrO4-,
    // CrO3Cl-, CrO3SO4-2, H2CrO4) have no registry key and are named
    // with these three in proportion; minteq is the only shipped
    // database with chromium, so no route lacks the columns.
    (
        "Cr(6)",
        &[
            ("CrO4-2", "CrO4-2"),
            ("HCrO4-", "HCrO4-"),
            ("Cr2O7-2", "Cr2O7-2"),
        ],
    ),
    // Reduced sulfur. pKa1 about 7 sits in the bench range, so a sodium
    // sulfide solution (mostly HS-) and the same solution acidified (mostly
    // dissolved H2S) are different substances in one ledger. The neutral
    // share books under its own aqueous-basis key `H2S(aq)`, not under the
    // gas key `hydrogen_sulfide`: the gas has no derived role, so booking
    // the dissolved share there would lose the element on the next step.
    //
    // Both routes have the second constant of minteq.v4, log K -17.3
    // (`databases::hydrosulfide_as_revised`): bare S-2 is a trace.
    // pitzer carries no S(-2): all-or-nothing falls back to `HS-`.
    (
        "S(-2)",
        &[("H2S", "H2S(aq)"), ("HS-", "HS-"), ("S-2", "S-2")],
    ),
];

/// Registry ions that are neither a database master species nor derivable
/// from their formula: the formula parser drops charge, so `S-2` parses as
/// elemental sulfur, which `extract_sulfide` rightly refuses. The element
/// state is stated here instead.
const ION_ELEMENT_STATES: &[(&str, &str)] = &[
    ("S-2", "S(-2)"),
    ("Co+2", "Co(2)"),
    ("Cr+3", "Cr(3)"),
    ("Sn+4", crate::tin::TIN_FOUR),
    // The conserved hexacyanoferrate anions are their own pseudo-elements.
    ("Fe(CN)6-4", "Ferrocyanide"),
    ("Fe(CN)6-3", "Ferricyanide"),
];

/// What else a database calls a species of a protonation split: the same
/// molecule, or the same with its water written in (B(OH)4- is H2BO3- + H2O).
const OTHER_SPELLINGS: &[(&str, &str)] = &[("H3BO3", "B(OH)3"), ("H2BO3-", "B(OH)4-")];

/// Every name one split species goes by in the shipped databases.
pub fn native_spellings(species: &'static str) -> impl Iterator<Item = &'static str> {
    std::iter::once(species).chain(
        OTHER_SPELLINGS
            .iter()
            .filter(move |(name, _)| *name == species)
            .map(|(_, other)| *other),
    )
}

/// The names under which the share of an organic layer stands beside the
/// uncharged `H2(Phthalate)`: the molecule alone, and two of them joined.
pub fn in_an_organic_layer(species: &str) -> Option<(String, String)> {
    let (hydrogen, rest) = species.split_once('(')?;
    let stem = rest.strip_suffix(')')?;
    let protons: u32 = match hydrogen.strip_prefix('H')? {
        "" => 1,
        digits => digits.parse().ok()?,
    };
    Some((
        format!("({stem}){hydrogen}"),
        format!("({stem})2H{}", 2 * protons),
    ))
}

/// The protonation split for an element state, if it has one.
pub fn protonation_split(element: &str) -> Option<&'static [(&'static str, &'static str)]> {
    PROTONATION_SPLITS
        .iter()
        .find(|(el, _)| *el == element)
        .map(|(_, species)| *species)
}

/// Registry key an element total is booked as. `None` means the element has
/// no registry ion to book into (a registry gap, surfaced by tests).
pub fn booking_ion(element: &str) -> Option<&'static str> {
    derived().bookings.get(element).copied()
}

/// The datasets the router chooses between, in the order `explain` reports
/// them.
pub const DB_TAGS: [&str; 3] = ["wateq4f", "minteq.v4", "pitzer"];

/// How much of the mineral world each dataset admits, and how much of it
/// they agree on.
///
/// Asking the same question of every dataset is one of the honest things
/// the bench does, but three answers are not three opinions about one
/// question unless the models are choosing from the same shelf — and they
/// are not. Most phases exist in only one dataset, so part of any
/// disagreement is not a disagreement about thermodynamics at all: it is
/// one dataset being unable to precipitate a solid another one defines.
/// A renderer that shows the three answers should be able to say so.
///
/// Gas phases are excluded. The claim being made is about which *solids* a
/// dataset may form, and `CO2(g)` is not one — it is also one of the 22
/// names all three datasets happen to share, so counting it would inflate
/// exactly the number the sentence leans on.
#[derive(Debug, Clone)]
pub struct PhaseCoverage {
    /// Distinct mineral names across every dataset.
    pub total: usize,
    /// Mineral names present in *every* dataset.
    pub shared: usize,
    /// `(tag, count)` per dataset, in `DB_TAGS` order.
    pub per_database: Vec<(&'static str, usize)>,
}

/// Computed on demand rather than cached: it is cheap, and a `OnceLock`
/// reachable from `derived()` is how we deadlocked this module once before.
pub fn phase_coverage() -> PhaseCoverage {
    let idx: Vec<&DbIndex> = DB_TAGS.iter().map(|t| index_for(t)).collect();
    fn minerals(i: &'static DbIndex) -> Vec<&'static str> {
        i.phases
            .iter()
            .filter(|(_, info)| !info.is_gas)
            .map(|(n, _)| n.as_str())
            .collect()
    }
    let mut names: BTreeSet<&str> = BTreeSet::new();
    for i in &idx {
        names.extend(minerals(i));
    }
    PhaseCoverage {
        shared: names
            .iter()
            .filter(|n| idx.iter().all(|i| i.has_phase(n)))
            .count(),
        total: names.len(),
        per_database: DB_TAGS
            .iter()
            .zip(&idx)
            .map(|(t, i)| (*t, minerals(i).len()))
            .collect(),
    }
}

/// One registry solid and every shipped database phase that IS that solid.
///
/// A registry key and a database phase name do not compare by equality, and
/// nothing about this repository ever suggested they would: this bench
/// writes silver chloride `AgCl`, wateq4f and minteq.v4 both write it
/// `Cerargyrite`, and manganese dioxide is spelled three different ways
/// across the two files. The crosswalk between the two namespaces is
/// therefore a real question about two datasets this repository ships, and
/// the answer is *derived from both of them* — the same composition match
/// [`Derived::build`] already uses to pair a phase with a solid — rather
/// than written down. A hand-kept list of the pairs would be the same
/// mistake as a lint whose denominator came from the catalogue instead of
/// the source.
///
/// Three things are normal and are reported rather than hidden:
///
/// * **A registry solid that is no database phase.** Most of the shelf:
///   sucrose, the polymers, the laboratory salts nobody precipitates.
/// * **A database phase that is no registry solid.** The overwhelming
///   majority of the ~700 minerals the three files define.
/// * **One solid spelled by several phase names.** `Pyrolusite`,
///   `Birnessite` and `Nsutite` are all MnO₂ and the row carries all
///   three; picking one would be a claim about mineralogy this table is
///   not entitled to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrosswalkRow {
    /// Registry key of the solid.
    pub species: &'static str,
    /// `(database tag, phase name)`, in [`DB_TAGS`] order then name order.
    pub phases: Vec<(&'static str, String)>,
    /// Whether this solid may be posed as an equilibrium phase at all.
    /// Matches the actual candidate inventory, including electron/oxidation
    /// state admission. A database phase name alone does not establish that
    /// the aqueous route can book its composition without a redox step.
    pub posable: bool,
    /// Whether the registry holds a reviewed `aqueous-solubility-g-per-100-ml`
    /// for this solid — which is exactly what decides whether the routing
    /// estimate's cap can bite on it (see `aqueous::potential_molality`).
    pub reviewed_solubility: bool,
}

/// The crosswalk, read out of the shipped databases and the shipped
/// registry every time it is asked for.
///
/// Computed on demand rather than cached, for the reason [`phase_coverage`]
/// states: it is cheap, and a `OnceLock` reachable from [`derived`] is how
/// this module deadlocked once before.
pub fn mineral_crosswalk() -> Vec<CrosswalkRow> {
    let mut rows: BTreeMap<&'static str, Vec<(&'static str, String)>> = BTreeMap::new();
    for tag in DB_TAGS {
        let idx = index_for(tag);
        for (name, info) in &idx.phases {
            if info.is_gas {
                continue;
            }
            let Some(species) = registry_solid_matching(&info.composition, info.waters) else {
                continue;
            };
            let entry = rows.entry(species).or_default();
            if !entry.iter().any(|(t, n)| *t == tag && n == name) {
                entry.push((tag, name.clone()));
            }
        }
    }
    rows.into_iter()
        .map(|(species, phases)| CrosswalkRow {
            posable: candidate_phases()
                .iter()
                .any(|phase| phase.species == species),
            reviewed_solubility: species::lookup_key(species)
                .and_then(|d| d.aqueous_solubility_g_per_100_ml)
                .is_some(),
            species,
            phases,
        })
        .collect()
}

/// How much of the routing cap's data actually exists, counted from the
/// two datasets rather than from anybody's expectation of them.
///
/// `aqueous::potential_molality` caps what an equilibrium phase may
/// contribute by the reviewed solubility of the solid it is booked as, and
/// falls back to counting the solid in full where the registry has none —
/// on purpose, because that fallback is what keeps a real brine routing to
/// pitzer. So the cap bites exactly where [`CrosswalkRow::reviewed_solubility`]
/// is true and nowhere else, and this is the size of "nowhere else".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolubilityGap {
    /// Solid species in the shipped registry, and liquids with a phase.
    pub registry_solids: usize,
    /// Of those, how many are a phase in at least one shipped database.
    pub database_phases: usize,
    /// Of those, how many carry a reviewed aqueous solubility.
    pub with_reviewed_solubility: usize,
    /// Of those, how many do not — the gap.
    pub without_reviewed_solubility: usize,
    /// Registry solids that are no database phase. Normal, not a gap.
    pub not_a_database_phase: usize,
    /// Non-gas phase names across the three databases that are no registry
    /// solid. Also normal: the files are natural-water mineralogy.
    pub phases_without_a_registry_solid: usize,
    /// Crosswalk rows carrying more than one distinct phase name.
    pub several_phase_names: usize,
    /// Crosswalk rows that are database phases but are deliberately never
    /// posed as equilibrium phases (see [`CrosswalkRow::posable`]).
    pub not_posable: usize,
}

/// The gap, counted from the shipped databases and the shipped registry.
pub fn solubility_gap() -> SolubilityGap {
    let rows = mineral_crosswalk();
    let named: BTreeSet<&str> = rows
        .iter()
        .flat_map(|r| r.phases.iter().map(|(_, n)| n.as_str()))
        .collect();
    let mut every: BTreeSet<&str> = BTreeSet::new();
    for tag in DB_TAGS {
        every.extend(
            index_for(tag)
                .phases
                .iter()
                .filter(|(_, info)| !info.is_gas)
                .map(|(n, _)| n.as_str()),
        );
    }
    // Curated solids plus the bulk solids that declare a database phase
    // (the only bulk rows the crosswalk can pair).
    let registry_solids = species::REGISTRY
        .iter()
        .chain(
            kerotakis_core::precision::bulk_registry()
                .iter()
                .filter(|s| {
                    kerotakis_core::precision::bulk_database_phases(s.key)
                        .next()
                        .is_some()
                }),
        )
        .filter(|s| s.standard_phase == Phase::Solid)
        .count()
        + rows
            .iter()
            .filter_map(|row| species::lookup_key(row.species))
            .filter(|s| s.standard_phase == Phase::Liquid)
            .count();
    let with = rows.iter().filter(|r| r.reviewed_solubility).count();
    SolubilityGap {
        registry_solids,
        database_phases: rows.len(),
        with_reviewed_solubility: with,
        without_reviewed_solubility: rows.len() - with,
        not_a_database_phase: registry_solids - rows.len(),
        phases_without_a_registry_solid: every.len() - named.len(),
        several_phase_names: rows
            .iter()
            .filter(|r| {
                r.phases
                    .iter()
                    .map(|(_, n)| n.as_str())
                    .collect::<BTreeSet<_>>()
                    .len()
                    > 1
            })
            .count(),
        not_posable: rows.iter().filter(|r| !r.posable).count(),
    }
}

pub fn index_for(db_tag: &str) -> &'static DbIndex {
    let d = derived();
    match db_tag {
        "minteq.v4" => &d.minteq,
        "pitzer" => &d.pitzer,
        "sit" => &d.sit,
        _ => &d.wateq4f,
    }
}

impl Derived {
    fn build() -> Derived {
        let wateq4f = DbIndex::parse(databases::wateq4f());
        let minteq = DbIndex::parse(databases::minteq_v4());
        let pitzer = DbIndex::parse(databases::pitzer());
        let indexes = [&wateq4f, &minteq, &pitzer];

        // --- Candidate phases: database phases whose formula matches a
        // solid registry species exactly (including hydrate waters), deduped
        // per species by stability (lowest log_k = least soluble polymorph).
        let mut phases: Vec<(DerivedPhase, f64)> = Vec::new();
        for idx in indexes {
            for (name, info) in &idx.phases {
                if info.is_gas || phases.iter().any(|(p, _)| p.name == *name) {
                    continue;
                }
                let pseudo = expand_pseudo_elements(&info.composition).1;
                let Some(reg) = registry_solid_matching(&info.composition, info.waters) else {
                    continue;
                };
                if UNADMITTED_AQUEOUS_SOLIDS.contains(&reg) {
                    continue;
                }
                // wateq4f defines AgMetal, CuMetal and ZnMetal, and the
                // moment elemental silver entered the registry the matcher
                // paired them — so PHREEQC began plating silver out of
                // silver nitrate with no reductant in the beaker, at
                // whatever electron activity it happened to be holding.
                // Found by the conservation fuzz test (kerotakis-de,
                // 2026-08-20): 6.16 mol of silver became 3.88. The
                // metallic state is `kerotakis_core::displacement`'s, which
                // accounts for the electrons; these phases stay out of the
                // candidate list, and the database's log_k for them serves
                // as the independent check on that module's E° table.
                if kerotakis_core::displacement::is_elemental_metal(reg) {
                    continue;
                }
                // The same exclusion, for the same reason, one class over.
                // `dry_ice` is a registry solid whose formula is CO2, and
                // this matcher pairs registry solids with database phases
                // by composition — so the moment dry ice reached the shelf
                // it became a candidate "mineral" for any phase written
                // with carbon and two oxygens, and a carbonate solution
                // could have precipitated it at 25 °C. A condensed gas is
                // not a mineral: it is the other phase of something this
                // registry also ships as a gas, it exists so a beaker can
                // hold it, and its stability is a temperature threshold in
                // `kerotakis_core::phase_route`, not a solubility product.
                // Pinned by `a_carbonate_solution_never_precipitates_dry_ice`.
                if kerotakis_core::phase_route::is_condensed_gas(reg) {
                    continue;
                }
                // Elements from the formula's own composition through the
                // same group decomposition as registry formulas — robust
                // against per-database equation quirks (e.g. wateq4f's
                // alkalinity conventions).
                // A phase written over a conserved pseudo-element (the
                // hexacyanoferrate salts) books exactly the master species
                // its own dissolution reaction releases.
                let elements = if pseudo {
                    info.elements.clone()
                } else {
                    let Some(elements) =
                        contribution_from_counts(info.composition.clone(), indexes, false)
                    else {
                        continue;
                    };
                    if kerotakis_core::precision::is_bulk(reg) {
                        pin_bulk_phase_valences(elements, indexes)
                    } else {
                        elements
                    }
                };
                // Sort key: a freshly precipitated sulfide ranks ahead of
                // every crystalline polymorph (`fresh_precipitate_rank`),
                // then the lowest log K.
                let order = fresh_precipitate_rank(reg, name) + info.log_k.unwrap_or(f64::MAX);
                phases.push((
                    DerivedPhase {
                        name: name.clone(),
                        species: reg,
                        waters: info.waters,
                        elements,
                        log_k: info.log_k,
                    },
                    order,
                ));
            }
        }
        // Dedupe polymorphs: keep the stablest phase per solid species.
        // Per-database stablest polymorph, and the full resolvable set:
        // collected BEFORE the global dedupe so readback can name any
        // database's polymorph and input-building can pose the routed
        // database's own.
        let mut db_best: BTreeMap<(String, &'static str), String> = BTreeMap::new();
        let mut all_phases: Vec<DerivedPhase> = Vec::new();
        for (tag, idx) in DB_TAGS.iter().zip(indexes.iter()) {
            let mut per_db: Vec<(&DerivedPhase, f64)> = phases
                .iter()
                .filter(|(p, _)| idx.has_phase(&p.name))
                .map(|(p, k)| (p, *k))
                .collect();
            per_db.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (p, _) in per_db {
                db_best
                    .entry((p.species.to_string(), *tag))
                    .or_insert_with(|| p.name.clone());
            }
        }
        for (p, _) in &phases {
            if !all_phases.iter().any(|q| q.name == p.name) {
                all_phases.push(p.clone());
            }
        }

        phases.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut seen: Vec<&str> = Vec::new();
        let phases: Vec<DerivedPhase> = phases
            .into_iter()
            .filter_map(|(p, _)| {
                if seen.contains(&p.species) {
                    None
                } else {
                    seen.push(p.species);
                    Some(p)
                }
            })
            .collect();

        // --- Bookings: master species per element (must exist as a registry
        // key), with the documented protonation overrides.
        let mut bookings: BTreeMap<String, &'static str> = BTreeMap::new();
        for idx in indexes {
            for (element, master) in &idx.masters {
                if bookings.contains_key(element) {
                    continue;
                }
                let over = BOOKING_OVERRIDES
                    .iter()
                    .find(|(el, _)| el == element)
                    .map(|(_, ion)| *ion);
                let candidate: Option<&'static str> = over.or_else(|| {
                    species::REGISTRY
                        .iter()
                        .find(|s| s.key == master.species)
                        .map(|s| s.key)
                });
                if let Some(ion) = candidate {
                    bookings.insert(element.clone(), ion);
                }
            }
        }

        // --- Roles from formulas.
        let mut roles: BTreeMap<&'static str, DerivedRole> = BTreeMap::new();
        // Bulk reagent rows (WS-A) get roles by the same formula rules as
        // curated ones. Without this a bulk salt (NiSO4, MnSO4, Na2C2O4,
        // PbCl2) had no role at all and passed through every solve as an
        // inert solid, and a bulk solid posed as a database phase became,
        // once precipitated, an inert portion no later step could touch.
        for s in species::all_species() {
            if UNADMITTED_AQUEOUS_SOLIDS.contains(&s.key) {
                continue;
            }
            if s.key == "water" {
                roles.insert(s.key, DerivedRole::Solvent);
                continue;
            }
            if s.standard_phase == Phase::Gas
                && !finite_headspace_gases().any(|(_, species)| *species == s.key)
            {
                continue;
            }
            // A metal is not its cation. Deriving a role for magnesium
            // ribbon from its formula booked it as Mg²⁺ on contact with
            // water, spending two moles of electrons per mole before any
            // electron balance saw them. The metallic state is modelled
            // by `kerotakis_core::displacement`, which moves the electrons
            // by the activity series and hands this engine the *ions* it
            // produces; the metal itself stays an inventory solid that
            // passes through a solve untouched.
            if kerotakis_core::displacement::is_elemental_metal(s.key) {
                continue;
            }
            // Mineral: a candidate phase books as this species.
            if can_be_a_phase(s) {
                if let Some(p) = phases.iter().find(|p| p.species == s.key) {
                    roles.insert(
                        s.key,
                        DerivedRole::Mineral {
                            phase: p.name.clone(),
                            elements: p.elements.clone(),
                        },
                    );
                    continue;
                }
            }
            // A bulk row with no database phase gets a freely dissolving
            // role only where its data or the solubility rules say so.
            if let Some((_, anion)) = MOLECULAR_ACIDS.iter().find(|(key, _)| *key == s.key) {
                if indexes.iter().any(|idx| idx.has_element(anion)) {
                    roles.insert(
                        s.key,
                        DerivedRole::Dissolves(vec![(anion.to_string(), 1.0)]),
                    );
                }
                continue;
            }
            if kerotakis_core::precision::is_bulk(s.key) && !bulk_freely_soluble(s, indexes) {
                continue;
            }
            // An element with no registry ion could go into solution and never
            // be named again; such a salt stays a solid the bench reports.
            if kerotakis_core::precision::is_bulk(s.key)
                && derive_contribution(s.formula, indexes)
                    .is_some_and(|c| c.iter().any(|(element, _)| !bookings.contains_key(element)))
            {
                continue;
            }
            // A species that *is* one of the database's master species
            // carries its oxidation state in its element name: Mn+2 is
            // "Mn(2)", not "Mn". Deriving the element from the formula
            // instead loses that, and then a vessel holding both
            // permanganate and manganese(II) writes `Mn(7)` and `Mn` into
            // the same input — which PHREEQC reads as the same element
            // entered twice and refuses outright.
            if let Some((_, element)) = ION_ELEMENT_STATES.iter().find(|(k, _)| *k == s.key) {
                if indexes.iter().any(|idx| idx.has_element(element)) {
                    roles.insert(
                        s.key,
                        DerivedRole::Dissolves(vec![(element.to_string(), 1.0)]),
                    );
                }
                continue;
            }
            let as_master = indexes
                .iter()
                .find_map(|idx| idx.species_element.get(s.key))
                .filter(|el| el.contains('('));
            if let Some(element) = as_master {
                roles.insert(s.key, DerivedRole::Dissolves(vec![(element.clone(), 1.0)]));
                continue;
            }
            // A soluble solid whose dissolution this bench BOUNDS with a
            // curated number keeps that bound, and does not get a
            // `Dissolves` role.
            //
            // `Dissolves` is phase-blind on purpose — `partition` enters
            // its element totals whatever phase the portion is in — so a
            // solid handed this role dissolves ENTIRELY, however much of
            // it is in the beaker. That is right for the salts it was
            // written for, which have no curated limit and are freely
            // soluble at bench doses. It is wrong for a bottle whose whole
            // interest is that most of it sits on the bottom.
            //
            // Where a routed database defines the solid there is no
            // conflict: the `Mineral` branch above claims it first, the
            // portion goes into `EQUILIBRIUM_PHASES`, and the saturation
            // index does the bounding. This guard is for the other case,
            // and boron is what put it here. Every one of the three
            // datasets defines the element (`B  H3BO3`) and two of them
            // carry `H3BO3 = H2BO3- + H+`, so `extract_acid_oxide` now derives
            // a contribution for `Na2B4O7` where nothing did before — and
            // NONE of the three spells a sodium borate SOLID. minteq.v4
            // and wateq4f have `Pb(BO2)2`, `Zn(BO2)2`, `Cd(BO2)2` and
            // (minteq only) `Co(BO2)2`, which is the entire boron mineral
            // shelf on the routes that carry the couple. Without this
            // guard, 25 g of borax into 100 mL of water entered the engine
            // as 0.497 mol of boron in 0.1 kg of solvent, the crystals on
            // the bottom of the snowflake beaker stopped existing, and
            // nothing said so: `saturation_moves` had already done the
            // honest arithmetic (2.5 g/100 mL at 20 °C, 27.4 at 100) and
            // the tail undid it on the same step.
            //
            // The curated limit is the registry's own statement that this
            // bench bounds the dissolution itself. It is not evidence
            // against speciating the DISSOLVED part. A salt whose curve
            // names its ions (`solubility::row_for`) is speciated and
            // bounded at once, and borax itself is one since 2026-12-23.
            // The same holds for a bounded LIQUID (bromine, 2026-11-25): its
            // dissolved part is the molecule, and a `Dissolves` role would
            // book its element total as bromide, a silent reduction.
            let contribution = derive_contribution(s.formula, indexes);
            // A freely soluble organic acid whose single anion skeleton is
            // now defined (malic acid -> Malate) must speciate rather than
            // sit as a neutral unresolved solid; the old bounded-solid guard
            // exists for sparingly soluble salts such as borax. Keep the
            // guard for anything below 20 g/100 mL, and for any formula that
            // does not yield exactly one reviewed organic anion skeleton.
            // Oxalic acid is below that line, but its dihydrate is a phase of
            // the minteq.v4 extension and the solve itself holds the bound.
            let free_soluble_organic_acid =
                s.aqueous_solubility_g_per_100_ml.is_some_and(|solubility| {
                    solubility >= 20.0 || kerotakis_core::solubility::held_by_the_engine(s.key)
                }) && contribution.as_ref().is_some_and(|parts| {
                    parts.len() == 1
                        && parts[0].1 == 1.0
                        && matches!(
                            parts[0].0.as_str(),
                            "Malate" | "Tartarate" | "Lactate" | "Citrate" | "Acetate" | "Oxalate"
                        )
                });
            let bounded_solid = matches!(s.standard_phase, Phase::Solid | Phase::Liquid)
                && s.aqueous_solubility_g_per_100_ml.is_some()
                && kerotakis_core::solubility::row_for(s.key).is_none()
                && !free_soluble_organic_acid;
            if bounded_solid {
                continue;
            }
            if let Some(contrib) = contribution {
                let contrib = if kerotakis_core::precision::is_bulk(s.key) {
                    pin_bulk_phase_valences(contrib, indexes)
                } else {
                    contrib
                };
                // Persulfate is not two sulfates: a salt that has other
                // electrons than its ions is not dissolved as them.
                if electrons_short(s.formula, &contrib, &bookings)
                    .is_some_and(|short| short.abs() > 1e-9)
                {
                    continue;
                }
                roles.insert(s.key, DerivedRole::Dissolves(contrib));
            }
            // else: honestly unmappable — no role, the honesty pass speaks.
        }

        Derived {
            wateq4f,
            minteq,
            pitzer,
            sit: DbIndex::parse(databases::sit()),
            roles,
            phases,
            all_phases,
            db_best,
            bookings,
        }
    }
}

/// Conserved pseudo-elements that stand for a whole inert complex anion,
/// with the real atoms they hold. A database phase written over one is
/// matched against a registry solid by its real composition.
pub const PSEUDO_ELEMENT_ATOMS: &[(&str, &[(&str, f64)])] = &[
    ("Ferrocyanide", &[("Fe", 1.0), ("C", 6.0), ("N", 6.0)]),
    ("Ferricyanide", &[("Fe", 1.0), ("C", 6.0), ("N", 6.0)]),
    ("Oxalate", &[("C", 2.0), ("O", 4.0)]),
    ("Acetylsalicylate", &[("C", 9.0), ("H", 7.0), ("O", 4.0)]),
    ("Benzoate", &[("C", 7.0), ("H", 5.0), ("O", 2.0)]),
    ("Salicylate", &[("C", 7.0), ("H", 4.0), ("O", 3.0)]),
    ("Phthalate", &[("C", 8.0), ("H", 4.0), ("O", 4.0)]),
    ("Phenolate", &[("C", 6.0), ("H", 5.0), ("O", 1.0)]),
    ("Naphtholate", &[("C", 10.0), ("H", 7.0), ("O", 1.0)]),
    ("Vanillinate", &[("C", 8.0), ("H", 7.0), ("O", 3.0)]),
    (
        "Paracetamolate",
        &[("C", 8.0), ("H", 8.0), ("N", 1.0), ("O", 2.0)],
    ),
    ("Aniline", &[("C", 6.0), ("H", 7.0), ("N", 1.0)]),
    ("Iodate", &[("I", 1.0), ("O", 3.0)]),
    ("Sulfite", &[("S", 1.0), ("O", 3.0)]),
    (crate::tin::TIN_FOUR, &[("Sn", 1.0)]),
];

/// Expand pseudo-elements into atoms; also whether any was present.
pub fn expand_pseudo_elements(
    composition: &BTreeMap<String, f64>,
) -> (BTreeMap<String, f64>, bool) {
    let mut out = BTreeMap::new();
    let mut pseudo = false;
    for (element, n) in composition {
        if let Some((_, atoms)) = PSEUDO_ELEMENT_ATOMS.iter().find(|(p, _)| p == element) {
            pseudo = true;
            for (atom, k) in *atoms {
                *out.entry(atom.to_string()).or_insert(0.0) += k * n;
            }
        } else {
            *out.entry(element.clone()).or_insert(0.0) += n;
        }
    }
    (out, pseudo)
}

/// Hexacyanoferrate units in a registry formula, booked as the conserved
/// anion whose charge balances the remaining cations: K4[Fe(CN)6] is
/// hexacyanoferrate(II), K3[Fe(CN)6] hexacyanoferrate(III). Anything that
/// does not balance to exactly one of the two is unmappable.
fn extract_hexacyanoferrate(
    counts: &BTreeMap<String, f64>,
    indexes: [&DbIndex; 3],
) -> Option<Option<Vec<(String, f64)>>> {
    let c = counts.get("C").copied().unwrap_or(0.0);
    let n = counts.get("N").copied().unwrap_or(0.0);
    let fe = counts.get("Fe").copied().unwrap_or(0.0);
    let units = c / 6.0;
    if c == 0.0 || c != n || units.fract() != 0.0 || fe < units {
        return None;
    }
    let mut rest = counts.clone();
    rest.remove("C");
    rest.remove("N");
    if fe == units {
        rest.remove("Fe");
    } else {
        rest.insert("Fe".into(), fe - units);
    }
    // Remaining atoms are simple cations; Fe outside the anion would be
    // booked as Fe+2 here, which is not how Prussian blue's iron(III) is
    // held, so such salts are left to their database phase.
    if rest.contains_key("Fe") || rest.is_empty() {
        return Some(None);
    }
    let mut charge = 0.0;
    for (element, k) in &rest {
        charge += cation_charge(element, indexes)? * k;
    }
    let per_unit = charge / units;
    let anion = if (per_unit - 4.0).abs() < 1e-9 {
        "Ferrocyanide"
    } else if (per_unit - 3.0).abs() < 1e-9 {
        "Ferricyanide"
    } else {
        return Some(None);
    };
    let mut result = contribution_from_counts(rest, indexes, false)?;
    result.push((anion.to_string(), units));
    Some(Some(result))
}

/// What a substance that a database phase stands for is beside its solution:
/// aniline is a liquid at any time, phenol is one above 41 C.
pub fn undissolved_phase(key: &str, kelvin: f64) -> Phase {
    let Some(data) = species::lookup_key(key) else {
        return Phase::Solid;
    };
    let molten = kerotakis_core::precision::is_bulk(key)
        && kerotakis_core::solubility::held_by_the_engine(key)
        && data
            .transitions
            .and_then(|t| t.melting_k)
            .is_some_and(|melts| kelvin > melts);
    if data.standard_phase == Phase::Liquid || molten {
        Phase::Liquid
    } else {
        Phase::Solid
    }
}

/// Whether a substance is one that a database phase can stand for: a solid,
/// or a liquid whose row declares the phase.
fn can_be_a_phase(data: &species::SpeciesData) -> bool {
    data.standard_phase == Phase::Solid
        || (data.standard_phase == Phase::Liquid
            && kerotakis_core::precision::bulk_database_phases(data.key)
                .next()
                .is_some())
}

/// A solid registry species whose formula matches this composition and
/// hydrate count exactly.
/// The registry solid a database phase's composition IS, if any — the one
/// judgement the mineral crosswalk rests on, exposed so a test can check
/// the crosswalk's rows against the shipped databases directly rather than
/// against a list of what we expected to find there.
pub fn registry_solid_for(
    composition: &BTreeMap<String, f64>,
    waters: f64,
) -> Option<&'static str> {
    registry_solid_matching(composition, waters)
}

pub(crate) fn registry_solid_matching(
    composition: &BTreeMap<String, f64>,
    waters: f64,
) -> Option<&'static str> {
    // A phase written over a conserved pseudo-element (Fe4(Ferrocyanide)3)
    // is matched by the real atoms it holds.
    let (expanded, _) = expand_pseudo_elements(composition);
    let composition = &expanded;
    struct SolidIdentity {
        key: &'static str,
        waters: f64,
        composition: BTreeMap<String, f64>,
    }
    // Registry formulas are immutable. Matching hundreds of database phases
    // must not reparse every solid on each lookup. Keep registry order so
    // equal compositions retain the same first identity as the uncached scan.
    // This initializer uses only the registry and formula parser, never the
    // derived database index: it cannot recurse into Derived::build.
    static SOLIDS: OnceLock<Vec<SolidIdentity>> = OnceLock::new();
    SOLIDS
        .get_or_init(|| {
            // A bulk reagent solid (WS-A) is paired with a database phase
            // only when its row DECLARES that phase (`dbphase` column of
            // data/registry/bulk/reagents-v1.tsv). The pairing is still the
            // exact-composition test below; the declaration makes each new
            // posed phase a reviewed data row rather than a side effect of
            // the import (tests/bulk_database_phases.rs checks both ways).
            species::REGISTRY
                .iter()
                .chain(
                    kerotakis_core::precision::bulk_registry()
                        .iter()
                        .filter(|s| {
                            kerotakis_core::precision::bulk_database_phases(s.key)
                                .next()
                                .is_some()
                        }),
                )
                .filter(|s| can_be_a_phase(s))
                .filter_map(|s| {
                    let (base, waters) = split_hydrate(s.formula);
                    Some(SolidIdentity {
                        key: s.key,
                        waters,
                        composition: parse_formula(&base)?,
                    })
                })
                .collect()
        })
        .iter()
        .find(|s| s.waters == waters && &s.composition == composition)
        .map(|s| s.key)
}

/// Moles of crystal water in a mole of a registry solid.
pub(crate) fn crystal_water(key: &str) -> f64 {
    species::lookup_key(key).map_or(0.0, |data| split_hydrate(data.formula).1)
}

/// Alkali metals and ammonium, as the databases name them.
const ALKALI: &[&str] = &["Li", "Na", "K", "N(-3)"];

/// Whether an ionic compound is soluble in water by the common solubility
/// rules, read off the ions its formula dissolves into. `None` when it is not
/// a salt (no cation, or no anion: molecules, acids, oxides).
///
/// The rules are the general-chemistry ones, as tabulated for instance in
/// Flowers et al., Chemistry 2e, section 4.2, Table 4.1 (read 2026-12-22):
/// compounds of the alkali metals and ammonium dissolve; nitrates and
/// acetates dissolve; chlorides, bromides and iodides except with Ag and Pb;
/// fluorides except with Pb, Fe(III) and group 2; sulfates except with Ag, Pb,
/// Ca, Sr and Ba; anything else (phosphate, chromate, sulfide, silicate, ...)
/// only with an alkali metal or ammonium. A double salt needs every pair of
/// its ions to pass.
fn soluble_by_ion_rules(contribution: &[(String, f64)]) -> Option<bool> {
    const OTHER_CATIONS: &[&str] = &[
        "Mg", "Ca", "Sr", "Ba", "Al", "Zn", "Cu", "Fe", "Ni", "Co", "Mn", "Cr", "Pb", "Sn", "Ag",
        "Cd", "Bi",
    ];
    let base = |element: &str| element.split('(').next().unwrap_or(element).to_string();
    // Permanganate, manganate and chromate books are anions of those metals.
    let oxyanion = |element: &str| {
        matches!(
            element,
            "Mn(7)" | "Mn(6)" | "Cr(6)" | "Mn(+7)" | "Mn(+6)" | "Cr(+6)"
        )
    };
    let (mut alkali, mut metals, mut anions) = (false, Vec::new(), Vec::new());
    for (element, _) in contribution {
        if ALKALI.contains(&element.as_str()) {
            alkali = true;
        } else if !oxyanion(element) && OTHER_CATIONS.contains(&base(element).as_str()) {
            metals.push(element.as_str());
        } else {
            anions.push(element.as_str());
        }
    }
    if anions.is_empty() || !(alkali || !metals.is_empty()) {
        return None;
    }
    let pair_dissolves = |metal: &str, anion: &str| {
        let m = base(metal);
        match anion {
            "N(5)" | "Acetate" | "Chlorate" | "Perchlorate" => true,
            "Iodate" => !matches!(m.as_str(), "Ag" | "Pb" | "Ca" | "Sr" | "Ba"),
            "Cl" | "Br" | "I" => !matches!(m.as_str(), "Ag" | "Pb"),
            "F" => !matches!(m.as_str(), "Pb" | "Fe" | "Mg" | "Ca" | "Sr" | "Ba"),
            "S(6)" => !matches!(m.as_str(), "Ag" | "Pb" | "Ca" | "Sr" | "Ba"),
            _ => false,
        }
    };
    Some(
        metals
            .iter()
            .all(|metal| anions.iter().all(|anion| pair_dissolves(metal, anion))),
    )
}

/// The temperature a bulk row's solubility is given near.
const ROOM_SOLUBILITY_K: f64 = 293.15;
/// Up to here a room-temperature solubility bounds a salt whose heat of
/// dissolving is not known.
const WARMEST_ROOM_K: f64 = 308.15;

/// How much more of a salt its solution holds at `kelvin` than at room
/// temperature: d ln s / dT = dH / (nu R T^2), with the heat of dissolving of
/// one mole and the `nu` ions it makes. The heat is that at great dilution
/// and the solution is not, so this is an estimate, held within the change
/// that a steep salt such as alum shows between ice and steam.
///
/// A salt that warms its water is saturated beside a hydrate, or is one that
/// holds nearly the same at every temperature, as aluminium chloride does.
/// Its own heat is mostly that of the water going on, so it says nothing of
/// the slope, and the figure stands as it is.
fn solubility_ratio(key: &str, ions: f64, kelvin: f64) -> Option<f64> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static HEATS: OnceLock<Mutex<HashMap<String, Option<f64>>>> = OnceLock::new();
    const STEEPEST: f64 = 30.0;
    let known = HEATS.get_or_init(Default::default);
    let cached = known.lock().ok()?.get(key).copied();
    let heat_kj = match cached {
        Some(heat) => heat,
        None => {
            let heat = crate::enthalpy::dissolution_enthalpy_kj(key);
            known.lock().ok()?.insert(key.to_string(), heat);
            heat
        }
    }?;
    let gas = kerotakis_core::constants::GAS_CONSTANT;
    let slope = heat_kj.max(0.0) * 1000.0 / (ions * gas);
    let ratio = (slope * (1.0 / ROOM_SOLUBILITY_K - 1.0 / kelvin)).exp();
    Some(ratio.clamp(1.0 / STEEPEST, STEEPEST))
}

/// Moles of a bulk salt that its solution has no room for.
///
/// A bulk salt without a database phase dissolves by formula, with nothing
/// in the solver to stop it. Its sourced solubility near 20 °C (g of
/// anhydrous salt per 100 g water) does, carried to the temperature of the
/// solution by the salt's own heat of dissolving. Where that is not known,
/// the same figure stands in the cold, since a salt that chills its water
/// holds less there, never more, and letting go of the bound sent such salts
/// to -40 °C; above 35 °C such a
/// salt dissolves freely. What counts as
/// already dissolved is the amount of the salt the solution's ions make up,
/// so a common ion does not lower the bound. A hydrate brings its own water.
///
/// A salt with a measured curve goes by that curve, at every temperature.
pub(crate) fn undissolvable_moles(vessel: &kerotakis_core::vessel::Vessel, key: &str) -> f64 {
    if let Some(moles) = kerotakis_core::solubility::undissolvable_moles(vessel, key) {
        return moles;
    }
    if !kerotakis_core::precision::is_bulk(key) {
        return 0.0;
    }
    let (Some(grams), Some(DerivedRole::Dissolves(elements)), Some(data)) = (
        kerotakis_core::precision::solubility_g_per_100g_20c(key),
        role(key),
        species::lookup_key(key),
    ) else {
        return 0.0;
    };
    let ions = elements.iter().map(|(_, count)| count).sum();
    let kelvin = vessel.temperature.0;
    let ratio = match solubility_ratio(key, ions, kelvin) {
        Some(ratio) => ratio,
        None if kelvin <= WARMEST_ROOM_K => 1.0,
        None => return 0.0,
    };
    let water_molar_mass = kerotakis_core::constants::WATER_MOLAR_MASS_G_PER_MOL;
    let hydrate_water_g = split_hydrate(data.formula).1 * water_molar_mass;
    let salt_g = data.molar_mass - hydrate_water_g;
    let (mut water_g, mut solid) = (0.0, 0.0);
    let mut dissolved = vec![0.0; elements.len()];
    for p in &vessel.contents {
        if p.species.0 == "water" && p.phase == Phase::Liquid {
            water_g += p.moles.0 * water_molar_mass;
        } else if p.species.0 == key && p.phase == Phase::Solid {
            solid += p.moles.0;
        } else if p.phase == Phase::Aqueous {
            // Dissolved boric acid is booked under the key of its solid.
            let Some(
                DerivedRole::Dissolves(found)
                | DerivedRole::Mineral {
                    elements: found, ..
                },
            ) = role(&p.species.0)
            else {
                continue;
            };
            for (total, (element, per_salt)) in dissolved.iter_mut().zip(elements) {
                let here = found.iter().find(|(e, _)| e == element);
                *total += here.map_or(0.0, |(_, n)| n * p.moles.0 / per_salt);
            }
        }
    }
    let dissolved = dissolved.into_iter().fold(f64::INFINITY, f64::min);
    let fraction = grams * ratio / 100.0;
    // Dissolving x moles needs (dissolved + x) salt_g <= fraction * water,
    // and the water grows by x moles of hydrate water.
    let per_mole = salt_g - fraction * hydrate_water_g;
    if !dissolved.is_finite() || per_mole <= 0.0 {
        return 0.0;
    }
    let room = ((fraction * water_g - dissolved * salt_g) / per_mole).max(0.0);
    (solid - room).max(0.0)
}

/// Saturated molality (20 °C) past which a routed database's solubility
/// product is not used for a salt whose solubility has been reviewed.
///
/// The Davies activity expression of the wateq4f and minteq.v4 routes is good
/// to an ionic strength of about 0.5 mol/kg. A saturated potassium dichromate
/// solution stands well past that and the solubility product let 26 g into
/// 100 mL at 25 °C, where 15 g goes in.
const DAVIES_SATURATION_MOLAL: f64 = 0.25;

/// A curated solid whose reviewed solubility, not the routed database, says
/// how much gets into solution (`solve::saturation_moves`). What that ledger
/// left on the bottom is not the aqueous engine's to dissolve.
///
/// It is a molecule that dissolves whole, or a very soluble salt whose only phase stands on a route without a
/// brine model ([`DAVIES_SATURATION_MOLAL`]).
pub(crate) fn bounded_by_saturation_ledger(key: &str) -> bool {
    if kerotakis_core::solubility::row_for(key).is_some() {
        return false;
    }
    let Some(data) = species::lookup_key(key) else {
        return false;
    };
    if kerotakis_core::solubility::held_by_the_engine(key) {
        return false;
    }
    if kerotakis_core::solubility::is_molecule(key) {
        return data.standard_phase == Phase::Solid;
    }
    if kerotakis_core::precision::is_bulk(key) {
        return false;
    }
    let Some(solubility) = data.aqueous_solubility_g_per_100_ml else {
        return false;
    };
    if data.standard_phase != Phase::Solid {
        return false;
    }
    match role(key) {
        Some(DerivedRole::Mineral { phase, .. }) => {
            solubility * 10.0 / data.molar_mass > DAVIES_SATURATION_MOLAL
                && !index_for("pitzer").phases.contains_key(phase.as_str())
        }
        _ => false,
    }
}

/// Whether a bulk reagent row (WS-A) with no database phase may take a
/// `Dissolves` role, which enters ALL of it into solution.
///
/// `Dissolves` is phase-blind and unbounded, which is right only for a
/// freely soluble salt. A row's own sourced room-temperature solubility (or
/// that of its anhydrous form, for a hydrate) decides where there is one: at
/// least 1 g per 100 g water. A row without a datum is a salt like any other
/// and follows [`soluble_by_ion_rules`]; demanding a datum had left iron
/// alum, iron(III) chloride hexahydrate and some thirty more lying in water
/// as inert crystals. Molecules, oxides and sparingly soluble salts with no
/// database phase stay solids the honesty pass names.
fn bulk_freely_soluble(s: &species::SpeciesData, indexes: [&DbIndex; 3]) -> bool {
    const FREELY_SOLUBLE_G_PER_100G: f64 = 1.0;
    if s.standard_phase != Phase::Solid {
        return false;
    }
    let (base, _) = split_hydrate(s.formula);
    let contribution = derive_contribution(s.formula, indexes);
    let by_rule = contribution.as_deref().and_then(|ions| {
        soluble_by_ion_rules(ions).or_else(|| alkali_hydroxide(&base).then_some(true))
    });
    // The oxide of an acid has no cation for those rules to judge either.
    let is_known = by_rule.is_some() || (contribution.is_some() && one_element_oxide(&base));
    let measured = kerotakis_core::precision::solubility_g_per_100g_20c(s.key).or_else(|| {
        kerotakis_core::precision::bulk_registry()
            .iter()
            .chain(species::REGISTRY.iter())
            .filter(|b| b.formula == base)
            .find_map(|b| kerotakis_core::precision::solubility_g_per_100g_20c(b.key))
    });
    match measured {
        // A measured solubility says nothing about ions: a sugar has one too.
        // One with a measured curve is bounded by that, however little it is.
        Some(g) => {
            is_known
                && (g >= FREELY_SOLUBLE_G_PER_100G
                    || kerotakis_core::solubility::row_for(s.key).is_some())
        }
        // A curve is a measurement like any other.
        None => {
            by_rule == Some(true)
                || (contribution.is_some() && kerotakis_core::solubility::row_for(s.key).is_some())
        }
    }
}

/// An oxide of one element, with no hydrogen.
fn one_element_oxide(formula: &str) -> bool {
    parse_formula(formula)
        .is_some_and(|f| f.len() == 2 && f.contains_key("O") && !f.contains_key("H"))
}

/// A hydroxide of an alkali metal: a strong base, freely soluble. Its ions
/// carry no anion for [`soluble_by_ion_rules`] to judge.
fn alkali_hydroxide(formula: &str) -> bool {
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
fn pin_bulk_phase_valences(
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
fn electrons_short(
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
fn derive_contribution(formula: &str, indexes: [&DbIndex; 3]) -> Option<Vec<(String, f64)>> {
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
fn cation_charge(element: &str, indexes: [&DbIndex; 3]) -> Option<f64> {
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

fn contribution_from_counts(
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

/// ΔH of `HCO₃⁻ + H⁺ → H₂O(l) + CO₂(g)` in kJ/mol, positive endothermic,
/// assembled by Hess's law from the routed database's own `delta_h` rows.
///
/// This is the reaction under a bicarbonate meeting an acid — the school
/// volcano, and the reason it gets COLD. The bench had no number for it:
/// `aqueous.rs` discounts the carbonate route out of the neutralisation
/// heat precisely because charging it the strong-acid-strong-base enthalpy
/// gave the wrong magnitude and the wrong sign, and there was nothing
/// honest to charge instead.
///
/// Derived, not curated, and not transcribed from a book we do not have
/// open. In minteq.v4 the two rows are
///
/// ```text
///     H+ + CO3-2 = HCO3-        delta_h -14.6 kJ   # source: NIST46.4
///     CO2(g): CO2 + H2O = 2 H+ + CO3-2   delta_h 4.06 kJ
/// ```
///
/// and the target is the first reversed plus the second reversed:
///
/// ```text
///     HCO3-        -> H+ + CO3-2      +14.60
///     2H+ + CO3-2  -> CO2(g) + H2O     -4.06
///     ------------------------------------------
///     HCO3- + H+   -> CO2(g) + H2O    +10.54 kJ/mol
/// ```
///
/// Only minteq.v4 is answered, and deliberately so. The algebra above
/// depends on the SHAPE of the phase equation, not just its number:
/// wateq4f writes its CO2(g) dissolution as `CO2 = CO2` — gas to an
/// aqueous CO2 species rather than to the carbonate master species and a
/// proton — so the same subtraction there would be a different reaction
/// wearing this one's name. `carbonate_rows_are_the_shape_the_algebra_assumes`
/// pins both lines against the shipped file, so a database update that
/// changes either fails loudly instead of silently returning a number for
/// the wrong cycle.
///
/// Standard state, 25 °C: the phase enthalpy has no engine accessor to
/// temperature-correct it through, so neither side is corrected and the
/// pair stays consistent. Over the 0–100 °C a beaker sees, ΔH for this
/// reaction moves by a few percent — small against being absent.
pub fn carbonate_acid_enthalpy_kj(db_tag: &str) -> Option<f64> {
    if db_tag != "minteq.v4" {
        return None;
    }
    let idx = index_for(db_tag);
    let hco3 = idx.species_delta_h_kj.get("HCO3-")?;
    let co2_gas = idx.phases.get("CO2(g)")?.delta_h_kj?;
    Some(-hco3 - co2_gas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_metal_sulfide_is_posed_amorphous_and_other_solids_keep_the_stablest() {
        // ZnS: the databases' own amorphous entries, not sphalerite.
        assert_eq!(routed_phase_for_solid("ZnS", "wateq4f"), Some("ZnS(a)"));
        assert_eq!(routed_phase_for_solid("ZnS", "minteq.v4"), Some("ZnS(am)"));
        // CuS and PbS have no amorphous entry and keep their crystal.
        assert_eq!(routed_phase_for_solid("CuS", "wateq4f"), Some("Covellite"));
        assert_eq!(routed_phase_for_solid("PbS", "wateq4f"), Some("Galena"));
        // The rule is sulfide-only: amorphous silica does not displace quartz.
        assert_eq!(fresh_precipitate_rank("SiO2", "SiO2(a)"), 0.0);
        assert_eq!(fresh_precipitate_rank("ZnS", "Sphalerite"), 0.0);
        assert!(fresh_precipitate_rank("ZnS", "ZnS(am)") < 0.0);
    }

    #[test]
    fn a_fresh_metal_hydroxide_is_posed_amorphous_and_oxides_keep_the_crystal() {
        // Zn(OH)2: the databases' own amorphous entries, not epsilon.
        assert_eq!(
            routed_phase_for_solid("Zn(OH)2", "wateq4f"),
            Some("Zn(OH)2-a")
        );
        assert_eq!(
            routed_phase_for_solid("Zn(OH)2", "minteq.v4"),
            Some("Zn(OH)2(am)")
        );
        // Copper(II) hydroxide has its fresh entry from `complexation`.
        assert_eq!(
            routed_phase_for_solid("Cu(OH)2", "wateq4f"),
            Some("Cu(OH)2(fresh)")
        );
        assert!(fresh_precipitate_rank("Zn(OH)2", "Zn(OH)2-a") < 0.0);
        assert_eq!(fresh_precipitate_rank("Zn(OH)2", "Zn(OH)2-e"), 0.0);
        // Al(OH)3: amorphous over gibbsite on both routes; Ni(OH)2 single.
        assert_eq!(
            routed_phase_for_solid("Al(OH)3", "wateq4f"),
            Some("Al(OH)3(a)")
        );
        assert_eq!(
            routed_phase_for_solid("Al(OH)3", "minteq.v4"),
            Some("Al(OH)3(am)")
        );
        assert_eq!(
            routed_phase_for_solid("Ni(OH)2", "wateq4f"),
            Some("Ni(OH)2")
        );
        // An oxide is not a hydroxide: zinc oxide keeps zincite.
        assert_eq!(fresh_precipitate_rank("ZnO", "ZnO(a)"), 0.0);
    }

    #[test]
    fn corpus_a_ferric_sulfate_ammonium_alum_and_calcium_acetate_roles() {
        // A database defines this solid, so it is posed as that phase with
        // the same ions, not dissolved without limit.
        let mut ferric = match role("Fe2(SO4)3") {
            Some(DerivedRole::Mineral { elements, .. }) => elements.clone(),
            other => panic!("expected the database phase, got {other:?}"),
        };
        ferric.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(ferric
            .iter()
            .any(|(el, n)| el == "Fe(3)" && (*n - 2.0).abs() < 1e-9));
        let mut alum = dissolves("NH4Fe(SO4)2·12H2O");
        alum.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(alum
            .iter()
            .any(|(el, n)| el == "Fe(3)" && (*n - 1.0).abs() < 1e-9));
        assert!(matches!(
            role("Ca(CH3COO)2"),
            Some(DerivedRole::Dissolves(_))
        ));
    }

    #[test]
    fn a_bulk_salt_without_a_solubility_datum_follows_the_solubility_rules() {
        for salt in [
            "FeCl3·6H2O",
            "FeCl2·4H2O",
            "Fe(NO3)3·9H2O",
            "Al(NO3)3·9H2O",
            "AlCl3·6H2O",
            "CuCl2·2H2O",
            "Cu(NO3)2·3H2O",
            "BaCl2·2H2O",
            "SrCl2·6H2O",
            "Mg(NO3)2·6H2O",
            "Ca(NO3)2·4H2O",
            "Na2S2O3·5H2O",
            "Na3PO4·12H2O",
            "NaCH3COO·3H2O",
            "Pb(CH3COO)2·3H2O",
            "Zn(CH3COO)2·2H2O",
            "NH4Fe(SO4)2·12H2O",
        ] {
            assert!(
                matches!(role(salt), Some(DerivedRole::Dissolves(_))),
                "{salt}: {:?}",
                role(salt)
            );
        }
        // Insoluble salts, oxides and molecules must not dissolve entirely.
        for solid in [
            "CaF2",
            "SrCO3",
            "FeO",
            "TiO2",
            "Bi2O3",
            "camphor",
            "cholesterol",
        ] {
            assert!(
                !matches!(role(solid), Some(DerivedRole::Dissolves(_))),
                "{solid}: {:?}",
                role(solid)
            );
        }
        let books = |parts: &[(&str, f64)]| {
            soluble_by_ion_rules(
                &parts
                    .iter()
                    .map(|(e, n)| (e.to_string(), *n))
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(books(&[("Ba", 1.0), ("S(6)", 1.0)]), Some(false));
        assert_eq!(books(&[("Pb", 1.0), ("I", 2.0)]), Some(false));
        assert_eq!(books(&[("K", 2.0), ("Cr(6)", 1.0)]), Some(true));
        assert_eq!(books(&[("Pb", 1.0), ("Cr(6)", 1.0)]), Some(false));
        assert_eq!(books(&[("C", 1.0)]), None);
    }

    fn dissolves(key: &str) -> Vec<(String, f64)> {
        match role(key) {
            Some(DerivedRole::Dissolves(c)) => c.clone(),
            other => panic!("{key}: expected Dissolves, got {other:?}"),
        }
    }

    /// What a salt is booked as, whether or not a database has its crystal.
    fn booked(key: &str) -> Vec<(String, f64)> {
        match role(key) {
            Some(DerivedRole::Dissolves(c)) => c.clone(),
            Some(DerivedRole::Mineral { elements, .. }) => elements.clone(),
            other => panic!("{key}: expected a salt, got {other:?}"),
        }
    }

    /// A condensed gas is not a mineral, and the matcher must not make
    /// one of it.
    ///
    /// `registry_solid_matching` pairs registry solids with database
    /// phases by composition, and `dry_ice` is a registry solid whose
    /// formula is CO2. Without the guard above, any database phase
    /// written with one carbon and two oxygens would have adopted it —
    /// and a carbonate solution could then precipitate "dry ice" at
    /// 25 °C, which is not a saturation index, it is a category error.
    /// This test walks the whole matched set rather than checking dry ice
    /// alone, so the next condensed gas the shelf gains is covered before
    /// anyone thinks about it.
    #[test]
    fn a_condensed_gas_is_never_a_database_mineral() {
        use kerotakis_core::phase_route::is_condensed_gas;
        // The predicate has to mean something, or the loop below passes
        // by being vacuous.
        assert!(
            is_condensed_gas("dry_ice"),
            "dry ice must be recognised as the condensed phase of a shipped gas"
        );
        assert!(!is_condensed_gas("CaCO3"), "chalk is a mineral");
        assert!(!is_condensed_gas("CO2"), "the gas itself is not condensed");

        for phase in derived().all_phases.iter().chain(&derived().phases) {
            assert!(
                !is_condensed_gas(phase.species),
                "{} was paired with the database phase {}",
                phase.species,
                phase.name
            );
        }
        assert!(
            !matches!(role("dry_ice"), Some(DerivedRole::Mineral { .. })),
            "dry ice must not carry a mineral role: {:?}",
            role("dry_ice")
        );
    }

    #[test]
    fn cuprite_is_named_without_inventing_aqueous_copper_i_coverage() {
        assert_eq!(
            registry_solid_for(&parse_formula("Cu2O").unwrap(), 0.0),
            Some("Cu2O")
        );
        assert!(
            role("Cu2O").is_none(),
            "Cu(I) oxide must not book as Cu(II)"
        );
        assert!(!candidate_phases().iter().any(|p| p.species == "Cu2O"));
        for tag in ["wateq4f", "minteq.v4"] {
            assert_eq!(defined_phase_for_solid("Cu2O", tag), Some("Cuprite"));
            assert_eq!(
                routed_phase_for_solid("Cu2O", tag),
                None,
                "database presence must not grant Cu(I) aqueous admission"
            );
        }
        assert_eq!(defined_phase_for_solid("Cu2O", "unknown-route"), None);
        let rows = mineral_crosswalk();
        let cuprite = rows.iter().find(|r| r.species == "Cu2O").unwrap();
        assert!(cuprite.phases.iter().any(|(_, name)| name == "Cuprite"));
        assert!(!cuprite.posable);
        assert!(!cuprite.reviewed_solubility);
        // A positive companion prevents a blanket copper-oxide exclusion.
        assert!(rows.iter().find(|r| r.species == "CuO").unwrap().posable);
        for row in rows {
            assert_eq!(
                row.posable,
                candidate_phases().iter().any(|p| p.species == row.species),
                "crosswalk must describe actual aqueous admission for {}",
                row.species
            );
        }
    }

    #[test]
    fn roles_are_derived_correctly() {
        // Minerals found by formula match, stablest polymorph chosen.
        for (key, phase) in [
            ("NaCl", "Halite"),
            ("AgCl", "Cerargyrite"),
            ("CaCO3", "Calcite"),
            ("gypsum", "Gypsum"),
        ] {
            match role(key) {
                Some(DerivedRole::Mineral { phase: p, .. }) => assert_eq!(p, phase, "{key}"),
                other => panic!("{key}: expected Mineral, got {other:?}"),
            }
        }

        // Freely-soluble compounds decomposed by group + residue.
        assert_eq!(
            dissolves("AgNO3"),
            vec![("N(5)".into(), 1.0), ("Ag".into(), 1.0)]
        );
        assert_eq!(dissolves("HCl"), vec![("Cl".into(), 1.0)]);
        assert_eq!(dissolves("NaOH"), vec![("Na".into(), 1.0)]);
        assert_eq!(
            dissolves("CaCl2"),
            vec![("Ca".into(), 1.0), ("Cl".into(), 2.0)]
        );
        assert_eq!(dissolves("H3PO4"), vec![("P".into(), 1.0)]);
        assert_eq!(dissolves("CH3COOH"), vec![("Acetate".into(), 1.0)]);
        // NaHCO3 may be Nahcolite-backed (derived from the databases) or
        // freely soluble; either way its elements are Na + C.
        let mut nahco3: Vec<String> = match role("NaHCO3").expect("NaHCO3 has a role") {
            DerivedRole::Dissolves(c) | DerivedRole::Mineral { elements: c, .. } => {
                c.iter().map(|(el, _)| el.clone()).collect()
            }
            DerivedRole::Solvent => panic!("NaHCO3 is not the solvent"),
        };
        nahco3.sort();
        assert_eq!(nahco3, vec!["C".to_string(), "Na".to_string()]);

        // Ions map through their formulas.
        assert_eq!(dissolves("SO4-2"), vec![("S(6)".into(), 1.0)]);
        assert_eq!(dissolves("HCO3-"), vec![("C".into(), 1.0)]);

        // BRD-012.S02. Ammonium is a valence-carrying group like an
        // oxyanion: the nitrogen goes in reduced, not as the nitrate
        // master species an untagged "N" would select.
        assert_eq!(
            booked("NH4Cl"),
            vec![("N(-3)".into(), 1.0), ("Cl".into(), 1.0)]
        );
        assert_eq!(dissolves("NH4+"), vec![("N(-3)".into(), 1.0)]);
        // Sweep D: two ammonium units are a cation, not a free acid.
        let mut sulfate = booked("(NH4)2SO4");
        sulfate.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(sulfate, vec![("N(-3)".into(), 2.0), ("S(6)".into(), 1.0)]);
        // A metal halide's stoichiometry fixes the metal's oxidation
        // state — three chlorides mean iron(III), whatever this lab's
        // default for bare iron is.
        assert_eq!(
            dissolves("FeCl3"),
            vec![("Cl".into(), 3.0), ("Fe(3)".into(), 1.0)]
        );
        // …and only where the halide says so: the sulfate is still the
        // lab's iron(II).
        assert_eq!(
            dissolves("FeSO4"),
            vec![("S(6)".into(), 1.0), ("Fe(2)".into(), 1.0)]
        );
        // Barium is not redox-active in these databases, so no tag.
        assert_eq!(
            dissolves("BaCl2"),
            vec![("Ba".into(), 1.0), ("Cl".into(), 2.0)]
        );
        assert_eq!(dissolves("Ba(OH)2"), vec![("Ba".into(), 1.0)]);

        // Ammonia is reduced nitrogen, exactly as ammonium is. This used
        // to assert `is_none()` — the gap was documented as though it were
        // a limit, and it was a missing table row: both shipped databases
        // that carry nitrogen speciate `NH4+ = NH3 + H+`.
        assert_eq!(dissolves("NH3"), vec![("N(-3)".into(), 1.0)]);
        // And the ordering that makes that safe. Group extraction is
        // greedy, so NH3 taken before NH4 would strip the base out of
        // ammonium chloride and leave a proton behind — booking a school
        // salt as ammonia plus hydrochloric acid. One ammonium, one
        // chloride, no stray hydrogen.
        assert_eq!(
            booked("NH4Cl"),
            vec![("N(-3)".into(), 1.0), ("Cl".into(), 1.0)]
        );

        // Bleach is NOT on this list any more, and the comment that used
        // to put it here is why it is worth saying so. It claimed that
        // "every `.dat` vendored with iphreeqc was searched by name on
        // 2026-09-03 for HClO, ClO-, Cl(1) and the word hypochlorite: not
        // one of them defines the species". llnl.dat, in this repository,
        // defines all three spellings — `Cl(1)  ClO-` at line 107, the
        // formation at 898, `H+ + ClO- = HClO  log_k 7.5692` at 4493. The
        // `o > h` guard's refusal was sound and is still what refuses
        // NaClO3; the claim built on top of it was not. Bleach dissolves as
        // sodium and hypochlorite now.
        assert_eq!(
            dissolves("NaOCl"),
            vec![("Hypochlorite".into(), 1.0), ("Na".into(), 1.0)]
        );
        assert_eq!(dissolves("ClO-"), vec![("Hypochlorite".into(), 1.0)]);
        assert_eq!(dissolves("HClO"), vec![("Hypochlorite".into(), 1.0)]);

        // And the thing `extract_hypochlorite` exists to protect. Atacamite
        // is Cu2ClH3O3 — a hydroxychloride, not an oxychlorine — and the
        // first version of this, a greedy `ClO` group in
        // `oxyanion_groups`, took its chloride and one of its three
        // hydroxide oxygens and called them hypochlorite. The phase lost
        // its registry match and `copper-patina.lab` went back to saying
        // nothing could precipitate. The databases are full of the same
        // shape: `Zn2(OH)3Cl`, `CdOHCl`, `Pb2(OH)3Cl`.
        assert!(
            matches!(role("atacamite"), Some(DerivedRole::Mineral { .. })),
            "atacamite is a mineral, not a hypochlorite salt: {:?}",
            role("atacamite")
        );

        // Honestly unmappable: organics (residual C), gases.
        assert!(role("ethanol").is_none());
        assert!(role("Cl2").is_none());
        // These roles describe already-aqueous analytical feeds. Physical
        // gas portions still enter through the separate finite-gas owner.
        assert_eq!(dissolves("CO2"), vec![("C".into(), 1.0)]);
        assert_eq!(dissolves("HBr"), vec![("Br".into(), 1.0)]);
    }

    #[test]
    fn bookings_cover_every_derivable_element() {
        // Every element any derived role can produce must have a booking ion
        // that exists in the registry.
        let mut elements: Vec<String> = Vec::new();
        // Bulk reagents count: checking only the curated rows let
        // sodium fluoride and lithium chloride panic on dissolving.
        for s in species::all_species() {
            match role(s.key) {
                Some(DerivedRole::Dissolves(c))
                | Some(DerivedRole::Mineral { elements: c, .. }) => {
                    for (el, _) in c {
                        if !elements.contains(el) {
                            elements.push(el.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        let missing: Vec<_> = elements
            .iter()
            .filter(|el| booking_ion(el).is_none())
            .collect();
        assert!(missing.is_empty(), "no booking ion for {missing:?}");
        for el in &elements {
            let ion = booking_ion(el).unwrap_or_else(|| panic!("no booking ion for {el}"));
            assert!(
                species::lookup_key(ion).is_some(),
                "booking ion {ion} for {el} missing from registry"
            );
        }
    }

    #[test]
    fn phase_table_is_derived() {
        let sylvite = phase_by_name("Sylvite").expect("Sylvite derived from pitzer");
        assert_eq!(sylvite.species, "KCl");
        let gypsum = phase_by_name("Gypsum").expect("Gypsum derived");
        assert_eq!(gypsum.waters, 2.0);
        let epsomite = phase_by_name("Epsomite").expect("Epsomite derived");
        assert_eq!(epsomite.species, "epsomite");
        assert_eq!(epsomite.waters, 7.0);
        // BRD-012.S02: the sulfate test's solid is the database's own
        // Barite phase, paired to the registry by formula alone.
        let barite = phase_by_name("Barite").expect("Barite derived from wateq4f");
        assert_eq!(barite.species, "BaSO4");
        assert_eq!(barite.waters, 0.0);
        assert!(candidate_phases().iter().any(|p| p.name == "Barite"));
        // Aragonite lost the polymorph dedupe to calcite, so it is not a
        // *candidate* — but it stays resolvable by name, because readback
        // must be able to name whatever polymorph a routed database posed.
        assert!(!candidate_phases().iter().any(|p| p.name == "Aragonite"));
        let aragonite = phase_by_name("Aragonite").expect("polymorphs stay resolvable");
        assert_eq!(aragonite.species, "CaCO3");
        assert!(phase_by_name("Calcite").is_some());
    }

    /// Pinned to the vendored databases. These numbers are rendered to the
    /// reader, so a vendor bump that moves them should be noticed and the
    /// sentence re-read, not silently re-printed.
    ///
    /// Re-pinned 672 → 683 on 2026-08-23 (OPT-8): the unified formula
    /// parser reads nested parentheses and decimal solid-solution
    /// occupancies the old dbindex parser was blind to — eleven real
    /// minerals (the cobalt ammine complexes, jarosite and its
    /// hydronium/sodium family, the autunites) joined the index, each
    /// hand-verified against its formula.
    ///
    /// 690 → 699 on 2026-12-23: the nine oxalates of `oxalate-minteq.dat`;
    /// 703 with two sulfites, boric acid and fresh iron(II) carbonate.
    /// Thermonatrite joins pitzer and is then in all three. 705 with the
    /// crystals of ammonium chloride and sulfate on pitzer, 706 with ammonium
    /// hydrogencarbonate on the other two, 707 with calcium sulfite without water, 710 with the
    /// crystals of benzoic, salicylic and phthalic acid, 712 with aspirin and
    /// silica gel, which is in all three, 713 with fresh
    /// copper(II) hydroxide, 714 with silver iodate, 719 with phenol,
    /// 2-naphthol, vanillin, paracetamol and liquid aniline.
    #[test]
    fn phase_coverage_reports_how_little_the_datasets_share() {
        let c = phase_coverage();
        assert_eq!(c.total, 719, "distinct minerals across all three datasets");
        assert_eq!(c.shared, 25, "minerals every dataset defines");
        assert_eq!(
            c.per_database,
            vec![("wateq4f", 301), ("minteq.v4", 581), ("pitzer", 70)]
        );
        // Gases are excluded, and one of them would otherwise land in the
        // shared count: all three datasets define CO2(g). Counting phases
        // rather than minerals reads as 23 of 712, which overstates both
        // the agreement and the shelf it is agreement about.
        let idx: Vec<_> = DB_TAGS.iter().map(|t| index_for(t)).collect();
        let mut every: BTreeSet<&str> = BTreeSet::new();
        for i in &idx {
            every.extend(i.phases.keys().map(String::as_str));
        }
        // 696 → 707 with OPT-8: the same eleven parser-dividend minerals,
        // counted here before polymorph dedupe.
        // The reviewed HBr gas adds one phase, not a shelf mineral; so
        // does the Goldberg-Parker SO2(g) on minteq.v4 (708 -> 709). The
        // hexacyanoferrate slice adds seven precipitates (709 -> 716), the
        // oxalate slice nine (716 -> 725); two sulfites, boric acid and
        // fresh iron(II) carbonate follow (725 -> 729), and
        // the two ammonium salts (729 -> 731), then the hydrogencarbonate (732)
        // and calcium sulfite without water (733), then three acids (736),
        // aspirin and silica gel (738), and fresh copper(II) hydroxide (739),
        // and silver iodate (740), and four phenols with aniline (745).
        assert_eq!(every.len(), 745, "phases, gases included");
        assert_eq!(every.iter().filter(|n| n.ends_with("(g)")).count(), 26);
        assert!(
            idx.iter().all(|i| i.has_phase("CO2(g)")),
            "CO2(g) is shared by all three, so it inflates the shared count"
        );
        // The point the renderer needs to be able to make: agreement is the
        // exception, so three answers are partly about three different
        // shelves of admissible solids.
        assert!(c.shared * 10 < c.total);
    }

    #[test]
    fn citric_acid_is_one_citrate_and_not_two_acetates() {
        // C6H8O7 admits two whole C2H3O2 units by arithmetic, which is
        // why the citrate row has to come first in the group table. What
        // the databases actually define is Citrate, and minteq.v4 alone
        // defines it.
        assert_eq!(dissolves("citric_acid"), vec![("Citrate".into(), 1.0)]);
        assert!(
            index_for("minteq.v4").has_element("Citrate"),
            "minteq.v4 is the only shipped database with citrate chemistry"
        );
        for tag in ["wateq4f", "pitzer"] {
            assert!(
                !index_for(tag).has_element("Citrate"),
                "{tag} is not expected to define Citrate"
            );
        }
        // The citrate the solve books back has to be a registry species,
        // or the rebuild panics instead of returning the mass.
        assert_eq!(booking_ion("Citrate"), Some("C6H5O7-3"));
    }

    #[test]
    fn sugars_and_malic_acid_are_not_decomposed_into_acetate() {
        // The free-acid guard. Each of these is a whole number of acetate
        // units plus protons, and before the guard each of them entered
        // solution as acetate and acidified it:
        //   glucose/fructose C6H12O6 = 3 x C2H3O2 + 3 H
        //   malic acid       C4H6O5  = 2 x C2H3O2 + O
        // None of them has a cation to balance those units, so none of
        // them is that salt.
        //   lactic acid      C3H6O3  = one and a half acetate units, which
        //                              is not a whole number of them, so
        //                              the arithmetic cannot even reach for
        //                              the salt — and the residue rules
        //                              reject the leftover carbon anyway.
        // Lactic acid is NOT in this list any more, and the distinction is
        // the point of the guard rather than an exception to it. The guard
        // rejects a molecule that would enter as SEVERAL anion skeletons —
        // glucose as three acetates, malic acid as two — because a free
        // acid carries one. Lactic acid carries exactly one lactate, so it
        // was never the arithmetic-dressed-as-speciation case; it was
        // simply an anion no loaded database defined. Now that
        // `databases::minteq_v4()` defines it, the honest answer is one
        // lactate, and `lactate_is_defined_in_exactly_one_loaded_database`
        // asserts it.
        for key in ["glucose", "fructose"] {
            assert!(
                role(key).is_none(),
                "{key} must have no derived aqueous role, got {:?}",
                role(key)
            );
        }
        assert_eq!(dissolves("malic_acid"), vec![("Malate".into(), 1.0)]);
        // Cellulose has none either, but for the ordinary reason: its
        // residue simply is not derivable.
        assert!(role("cellulose").is_none());
        // The guard must not have cost the salts anything: a real acetate
        // and a real acetate salt still decompose.
        assert_eq!(dissolves("CH3COOH"), vec![("Acetate".into(), 1.0)]);
        assert_eq!(
            dissolves("NaOAc"),
            vec![("Acetate".into(), 1.0), ("Na".into(), 1.0)]
        );
        // And lactic acid enters as ONE lactate, not as an acetate unit
        // plus a leftover the residue rules would have to swallow.
        assert_eq!(dissolves("lactic_acid"), vec![("Lactate".into(), 1.0)]);
    }

    #[test]
    fn oxalate_is_read_from_its_salts_and_from_nothing_else() {
        assert_eq!(dissolves("H2C2O4"), vec![("Oxalate".into(), 1.0)]);
        let indexes = || ["wateq4f", "minteq.v4", "pitzer"].map(index_for);
        for (formula, others) in [
            ("Na2C2O4", vec![("Na", 2.0)]),
            ("KHC2O4", vec![("K", 1.0)]),
            ("(NH4)2C2O4", vec![("N(-3)", 2.0)]),
            ("CaC2O4", vec![("Ca", 1.0)]),
        ] {
            let mut want = vec![("Oxalate".to_string(), 1.0)];
            want.extend(others.into_iter().map(|(e, n)| (e.to_string(), n)));
            want.sort_by(|a, b| a.0.cmp(&b.0));
            let mut got = derive_contribution(formula, indexes()).expect(formula);
            got.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(got, want, "{formula}");
        }
        // Two carbonates, two formates and an acetate hold the same atoms.
        for formula in ["CaMg(CO3)2", "Ca(HCO3)2", "Ca(HCOO)2", "NaCH3COO"] {
            let got = derive_contribution(formula, indexes()).unwrap_or_default();
            assert!(
                !got.iter().any(|(e, _)| e == "Oxalate"),
                "{formula}: {got:?}"
            );
        }
    }

    #[test]
    fn malate_is_defined_in_exactly_one_loaded_database() {
        // Malic acid's two carboxyl protons are now modelled by the reviewed
        // malate extension on minteq.v4, the same shape as lactate.
        assert!(
            index_for("minteq.v4").has_element("Malate"),
            "the malate extension is not reaching the parsed minteq.v4 index"
        );
        for tag in ["wateq4f", "pitzer"] {
            assert!(
                !index_for(tag).has_element("Malate"),
                "{tag} is not expected to define Malate"
            );
        }
        assert!(
            !UNSPECIATED_ACIDS.iter().any(|(k, _)| *k == "malic_acid"),
            "malic acid can be speciated; it must leave UNSPECIATED_ACIDS"
        );
    }

    #[test]
    fn lactate_is_defined_in_exactly_one_loaded_database() {
        // This test used to assert the opposite, and said so: "if a loaded
        // database ever gains the species this test says the refusal must
        // go." It has, so it did.
        //
        // The species is not in the vendored file. `databases::minteq_v4()`
        // is minteq.v4 plus one reviewed lactate definition, taken from
        // llnl-organics' own log K — see that constant for why the
        // enthalpy is deliberately left behind. So the assertion is
        // narrow on purpose: exactly one database has it, because that is
        // the one this lab extended, and the other two must not silently
        // acquire it.
        assert!(
            index_for("minteq.v4").has_element("Lactate"),
            "the lactate extension is not reaching the parsed index — a \
             species the engine has and the ledger does not is worse than \
             one neither has"
        );
        for tag in ["wateq4f", "pitzer"] {
            assert!(
                !index_for(tag).has_element("Lactate"),
                "{tag} now defines Lactate; the extension is meant for minteq.v4 alone"
            );
        }
        // And the refusal is gone, because the acidity is modelled now.
        assert!(
            !UNSPECIATED_ACIDS.iter().any(|(k, _)| *k == "lactic_acid"),
            "lactic acid can be speciated; its UNSPECIATED_ACIDS row is a \
             false statement about what this bench cannot do"
        );
        // Malate has also left UNSPECIATED_ACIDS.
        assert!(!UNSPECIATED_ACIDS.iter().any(|(k, _)| *k == "malic_acid"));
    }

    /// EXP-57: the atmospheric CO2 pressure exists in two places now —
    /// here as a log10, because a saturation index is what PHREEQC wants,
    /// and in `kerotakis_core::clock` as an absolute pressure, because
    /// that is what a rate multiplies. They are ONE physical constant, and
    /// somebody editing either has no way to see the other. This notices.
    ///
    /// The same discipline as the enthalpy basis: a number that has been
    /// derived a second way is only trustworthy while something still
    /// compares the two.
    #[test]
    fn the_atmospheric_co2_pressure_agrees_with_the_clock() {
        let (_, _, log_p) = ATMOSPHERIC
            .iter()
            .find(|(phase, ..)| *phase == "CO2(g)")
            .expect("CO2 is the atmospheric reservoir");
        let as_atm = 10f64.powf(*log_p);
        let clock = kerotakis_core::clock::ATMOSPHERIC_CO2_ATM;
        assert!(
            (as_atm - clock).abs() < clock * 1e-3,
            "10^{log_p} is {as_atm} atm but the gas-exchange clock drives \
             at {clock} atm; they are the same constant"
        );
    }

    fn sulfide_contribution(formula: &str) -> Option<Vec<(String, f64)>> {
        let d = derived();
        let indexes = [&d.wateq4f, &d.minteq, &d.pitzer];
        derive_contribution(formula, indexes)
    }

    /// Reduced sulfur reaches solution only through an explicit,
    /// charge-balanced monosulfide formula. Elemental sulfur, pyrite and
    /// polysulfides stay refused, and the sulfoxy rules keep their own
    /// formulas. See `extract_sulfide`.
    #[test]
    fn monosulfides_map_to_s_minus_2_and_nothing_else_does() {
        assert!(index_for("wateq4f").has_element("S(-2)"));
        assert!(index_for("minteq.v4").has_element("S(-2)"));
        assert_eq!(
            sulfide_contribution("H2S"),
            Some(vec![("S(-2)".into(), 1.0)])
        );
        assert_eq!(
            sulfide_contribution("Na2S"),
            Some(vec![("S(-2)".into(), 1.0), ("Na".into(), 2.0)])
        );
        assert_eq!(
            sulfide_contribution("NaHS"),
            Some(vec![("S(-2)".into(), 1.0), ("Na".into(), 1.0)])
        );
        // Redox-active cations keep the state the lab books them as.
        assert_eq!(
            sulfide_contribution("FeS"),
            Some(vec![("S(-2)".into(), 1.0), ("Fe(2)".into(), 1.0)])
        );
        for formula in ["ZnS", "PbS", "CuS"] {
            let c = sulfide_contribution(formula).unwrap_or_else(|| panic!("{formula}"));
            assert!(c.contains(&("S(-2)".into(), 1.0)), "{formula}: {c:?}");
        }
        // Refused: elemental sulfur, disulfides, a copper(I) sulfide the
        // lab cannot book, and sulfoxy salts that other rules own.
        for formula in ["S", "S8", "FeS2", "Na2S2", "Cu2S"] {
            let c = sulfide_contribution(formula);
            assert!(
                !c.iter().flatten().any(|(el, _)| el == "S(-2)"),
                "{formula} must not book sulfide: {c:?}"
            );
        }
        assert_eq!(sulfide_contribution("S"), None);
        assert_eq!(sulfide_contribution("FeS2"), None);
        assert_eq!(
            sulfide_contribution("Na2SO4"),
            Some(vec![("S(6)".into(), 1.0), ("Na".into(), 2.0)])
        );
        assert_eq!(
            sulfide_contribution("Na2SO3"),
            Some(vec![("Sulfite".into(), 1.0), ("Na".into(), 2.0)])
        );
    }

    /// Sodium sulfide is the shelf's sulfide source: the anhydrous salt
    /// books one S(-2) and two sodiums, the aqueous-basis ion `HS-` is the
    /// S(-2) booking ion and books as S(-2) itself, and nothing else on the
    /// shelf books reduced sulfur (elemental sulfur, sulfate, sulfite,
    /// thiosulfate and the gas keep their own roles or none).
    #[test]
    fn sodium_sulfide_books_reduced_sulfur_and_nothing_else_does() {
        match role("Na2S") {
            Some(DerivedRole::Dissolves(c)) => {
                assert_eq!(
                    *c,
                    vec![("S(-2)".to_string(), 1.0), ("Na".to_string(), 2.0)]
                )
            }
            other => panic!("Na2S role {other:?}"),
        }
        assert_eq!(booking_ion("S(-2)"), Some("HS-"));
        match role("HS-") {
            Some(DerivedRole::Dissolves(c)) => assert_eq!(*c, vec![("S(-2)".to_string(), 1.0)]),
            other => panic!("HS- role {other:?}"),
        }
        assert!(!matches!(role("S"), Some(DerivedRole::Dissolves(_))));
        assert!(role("hydrogen_sulfide").is_none());
        for key in ["H2S(aq)", "S-2"] {
            match role(key) {
                Some(DerivedRole::Dissolves(c)) => {
                    assert_eq!(*c, vec![("S(-2)".to_string(), 1.0)], "{key}")
                }
                other => panic!("{key} role {other:?}"),
            }
        }
        assert_eq!(
            protonation_split("S(-2)"),
            Some(&[("H2S", "H2S(aq)"), ("HS-", "HS-"), ("S-2", "S-2")][..])
        );
        // The metal sulfides of the C1 sulfur lane (covellite, galena,
        // sphalerite; 2026-11-24) are S(-2) minerals by definition, and so
        // is troilite, FeS (sweep-B, 2026-12-01). Chalcocite, Cu2S, is not
        // booked: the lab has no copper(I).
        let metal_sulfides = ["CuS", "PbS", "ZnS", "FeS"];
        for s in species::REGISTRY {
            if metal_sulfides.contains(&s.key) {
                continue;
            }
            if matches!(s.key, "Na2S" | "HS-" | "H2S(aq)" | "S-2") {
                continue;
            }
            if let Some(DerivedRole::Dissolves(c))
            | Some(DerivedRole::Mineral { elements: c, .. }) = role(s.key)
            {
                assert!(
                    !c.iter().any(|(el, _)| el == "S(-2)"),
                    "{} books S(-2) unexpectedly",
                    s.key
                );
            }
        }
    }

    /// The open-boundary hydrogen sulfide sink keys on reduced sulfur only.
    /// Sulfate (`S(6)`), sulfite and thiosulfate never admit it; carbon
    /// dioxide's ungated row is unchanged. Not executed in the authoring
    /// lane (no compiler run); expected to pass by reading.
    #[test]
    fn hydrogen_sulfide_room_sink_is_gated_on_reduced_sulfur_only() {
        let own = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let (_, key, log_p) = ATMOSPHERIC
            .iter()
            .find(|(phase, ..)| *phase == "H2S(g)")
            .expect("H2S(g) row");
        assert_eq!(*key, "hydrogen_sulfide");
        assert_eq!(*log_p, -12.0);
        let gas = species::lookup_key(key).expect("registry hydrogen sulfide");
        assert_eq!(gas.formula, "H2S");
        assert!(atmospheric_row_applies("H2S(g)", &own(&["Na", "S(-2)"])));
        for other in [
            own(&["Na", "S(6)"]),
            own(&["Na", "Sulfite"]),
            own(&["Na", "Thiosulfate"]),
            own(&["S"]),
            own(&[]),
        ] {
            assert!(!atmospheric_row_applies("H2S(g)", &other), "{other:?}");
        }
        assert!(atmospheric_row_applies("CO2(g)", &own(&["C"])));
        assert!(!atmospheric_row_applies("CO2(g)", &own(&["Na"])));
        assert_eq!(atmospheric_gate("CO2(g)"), None);
        // Both sulfide routes carry the native phase the row names.
        for tag in ["wateq4f", "minteq.v4"] {
            assert!(index_for(tag).has_phase("H2S(g)"), "{tag}");
        }
    }
}
