//! # kerotakis-phreeqc
//!
//! Safe Rust interface to IPhreeqc (USGS, public domain) — the L2
//! aqueous-equilibrium engine: speciation, mineral saturation, gas
//! partitioning, redox and ionic strength, solved simultaneously from
//! thermodynamic databases embedded in this binary.
//!
//! The entire interaction is string-in / value-out and never touches the
//! filesystem (`LoadDatabaseString`, `RunString`, selected-output strings) —
//! the property that makes the engine portable to every target (PLAN.md,
//! "PHREEQC runs on a phone").

#[cfg(feature = "engine")]
use std::ffi::{CStr, CString};

pub mod acceptance;
pub mod acid_endpoint_acceptance;
pub mod activity_range;
pub mod activity_routes;
mod aqueous;
pub mod aqueous_gases;
mod brine_metals;
pub mod charge_analogs;
pub mod complexation;
pub mod continuation_acceptance;
pub mod crystallisation_route;
pub mod dbindex;
pub mod derived;
pub mod dissolution_reference;
pub mod enthalpy;
pub mod gas_phases;
pub mod hydroxide_heats;
mod inventory;
pub mod ion_pairs;
mod ligand_heats;
pub mod ligand_routing;
mod native_namespace;
mod phase_diagnostics;
pub mod phase_selection;
pub mod pourbaix;
mod redox_isolation;
pub mod solubility_anchor;
pub mod tin;
/// Held-split respeciation coverage surface (`docs/redox-respeciation-coverage-20261111.json`).
pub use aqueous::{fast_redox_elements, posable_fast_redox_states, respeciation_safe_partners};
pub use aqueous::{
    CacheData, CacheEntry, PathOutcome, PathResult, PeAuthority, PhreeqcEquilibrator, SolveHook,
    SolveOutput,
};

/// The exact native database namespace expected by an external solver hook.
/// Hosts must load this version rather than an unextended upstream file.
pub fn aqueous_database(tag: &str) -> Result<String, String> {
    native_namespace::database(tag).map(|db| String::from_utf8_lossy(&db.database).into_owned())
}

#[cfg(feature = "engine")]
mod ffi {
    use std::os::raw::{c_char, c_int};

    // IPhreeqc's flat C API (src/IPhreeqc.h in the vendored source). Only the
    // string-based surface is declared — the VAR union API is deliberately
    // avoided.
    extern "C" {
        pub fn CreateIPhreeqc() -> c_int;
        pub fn DestroyIPhreeqc(id: c_int) -> c_int;
        pub fn LoadDatabaseString(id: c_int, input: *const c_char) -> c_int;
        pub fn RunString(id: c_int, input: *const c_char) -> c_int;
        pub fn GetErrorString(id: c_int) -> *const c_char;
        pub fn SetOutputFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetErrorFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetLogFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetDumpFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetSelectedOutputFileOn(id: c_int, value: c_int) -> c_int;
        pub fn SetSelectedOutputStringOn(id: c_int, value: c_int) -> c_int;
        pub fn GetSelectedOutputString(id: c_int) -> *const c_char;
        pub fn GetUserGraphJson(id: c_int) -> *const c_char;
        pub fn GetSelectedOutputStringLineCount(id: c_int) -> c_int;
        pub fn GetSelectedOutputStringLine(id: c_int, n: c_int) -> *const c_char;
        pub fn GetSpeciesDeltaH(id: c_int, name: *const c_char, delta_h: *mut f64) -> c_int;
        pub fn SetOutputStringOn(id: c_int, value: c_int) -> c_int;
        pub fn GetOutputString(id: c_int) -> *const c_char;
    }
}

/// Thermodynamic databases embedded in the binary: the upstream files carry
/// the USGS User Rights Notice; the shared ligand extension is independently
/// reviewed U.S. Bureau of Mines public-domain data.
///
/// Stored as bytes: some upstream files carry Latin-1 characters in comments
/// (e.g. the degree sign in pitzer.dat), so they are not valid UTF-8. PHREEQC
/// itself is encoding-agnostic.
pub mod databases {
    /// Core aqueous set — most teaching chemistry.
    pub const PHREEQC: &[u8] = include_bytes!("../../../vendor/iphreeqc/database/phreeqc.dat");
    /// Extended natural-water species (incl. Ag, trace metals).
    pub const WATEQ4F: &[u8] = include_bytes!("../../../vendor/iphreeqc/database/wateq4f.dat");
    /// Metals, complexation, sorption. PRIVATE on purpose: everything
    /// goes through [`minteq_v4()`], which adds the reviewed lactate,
    /// hypochlorite and thiosulfate definitions and the shared reviewed
    /// ligand slice. Reading
    /// these bytes directly would give a caller a database the engine is not
    /// running.
    pub const MINTEQ_V4: &[u8] = include_bytes!("../../../vendor/iphreeqc/database/minteq.v4.dat");
    /// Pitzer model — brines, high ionic strength.
    pub const PITZER: &[u8] = include_bytes!("../../../vendor/iphreeqc/database/pitzer.dat");
    /// ThermoChimie-style SIT database — specific ion interaction theory.
    /// Reached only through the reviewed rows of
    /// [`crate::activity_routes::ACTIVITY_MODEL_ROUTES`].
    pub const SIT: &[u8] = include_bytes!("../../../vendor/iphreeqc/database/sit.dat");

    /// The SIT database with its salts anchored to measured solubilities.
    pub fn sit() -> &'static [u8] {
        use std::sync::OnceLock;
        static ANCHORED: OnceLock<Vec<u8>> = OnceLock::new();
        ANCHORED.get_or_init(|| anchored("sit"))
    }

    /// A route's database before [`crate::solubility_anchor`].
    pub(crate) fn unanchored(tag: &str) -> Vec<u8> {
        match tag {
            "sit" => super::complexation::insert_before_end(
                &with_held_states(SIT),
                &[super::complexation::COBALT_CHLORIDE_SIT],
            ),
            _ => super::gas_phases::reconcile(tag, route_base(tag)),
        }
    }

    fn anchored(tag: &str) -> Vec<u8> {
        super::complexation::insert_before_end(
            &unanchored(tag),
            &[super::solubility_anchor::block(tag)],
        )
    }

    /// One reviewed species added to minteq.v4: lactate.
    ///
    /// A lactic fermentation is the commonest acid a kitchen makes, and
    /// none of the three databases this lab loads defines its anion — so
    /// the carboxylic proton of the acid the yoghurt just made was absent
    /// from the pH, and the vessel was refused a characterisation
    /// altogether rather than report a pH missing its only acid.
    ///
    /// The constant is llnl-organics' own — that file writes the
    /// dissociation `C3H6O3 = C3H5O3- + H+` at `log_k -3.8629`, which is
    /// pKa 3.86 and is lactic acid's measured value — sign-flipped into
    /// the association direction minteq.v4 writes its acids in. Alkalinity
    /// and formula weight follow minteq's own `Acetate  Acetate-  1
    /// 59.045` line; lactate is likewise monoprotic, at 89.07 g/mol.
    ///
    /// **No enthalpy, deliberately.** llnl-organics states `-delta_h
    /// +164.070 kcal/mol` for this reaction, which is 686 kJ/mol where
    /// minteq's acetate dissociation is 0.41 — that column is LLNL's
    /// formation-from-basis convention, not a dissociation enthalpy, and
    /// carrying it across would have handed the heat balance a number
    /// three orders of magnitude wrong. A step that moves lactate declines
    /// its heat by name instead, which is the honest answer while nobody
    /// has reviewed one.
    ///
    /// This is the same trade `derived::FOREIGN_POSABLE` already makes for
    /// phases: take the log K, leave the enthalpy, and say so.
    const LACTATE_EXTENSION: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Lactate   Lactate-  1   89.07   89.07
SOLUTION_SPECIES
    Lactate- = Lactate-
        log_k 0
    H+ + Lactate- = H(Lactate)
        log_k 3.8629
";

    /// One reviewed anion added to minteq.v4: malate, the hydroxy
    /// dicarboxylate that carries apple juice's acidity.
    ///
    /// Malate is absent from every vendored PHREEQC database (the same
    /// audit that found lactate absent). The two stepwise constants are
    /// malic acid's standard aqueous pKa values at 25 °C: pKa1 3.40 and
    /// pKa2 5.20 (Lide, CRC Handbook, 97th ed., dissociation constants of
    /// organic acids). They are written in the association direction
    /// minteq.v4 uses: H+ + Malate-2 = H(Malate)- at log K 5.20, and
    /// 2 H+ + Malate-2 = H2(Malate) at log K 8.60. No enthalpy is carried,
    /// for the same reason as lactate: no reviewed dissociation enthalpy
    /// has been installed, so heat is declined by name.
    const MALATE_EXTENSION: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Malate   Malate-2  2   132.07   132.07
SOLUTION_SPECIES
    Malate-2 = Malate-2
        log_k 0
    H+ + Malate-2 = H(Malate)-
        log_k 5.20
    2 H+ + Malate-2 = H2(Malate)
        log_k 8.60
";

    /// Two more acids of the kitchen and the medicine chest that no vendored
    /// database has, added like malate.
    ///
    /// Ascorbic acid: pKa 4.2 at 25 C and no ionic strength, and 11.6 (Wagner
    /// and Buettner, Adv. Redox Res. 9 (2023) 100077, a review). The total is
    /// the reduced acid only; what oxidises it is decided elsewhere.
    /// Acetylsalicylic acid: 3.49 (as collected by Danil de Namor and others,
    /// Int. J. Mol. Sci. 23 (2022) 11750, who measured 3.76 themselves).
    ///
    /// No source for either gives a heat of ionisation, so none is stated and
    /// the constants keep their value when the beaker is warmed.
    const MEDICINE_ACIDS: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Ascorbate   Ascorbate-2  2   174.108   174.108
    Acetylsalicylate   Acetylsalicylate-  1   179.150   179.150
SOLUTION_SPECIES
    Ascorbate-2 = Ascorbate-2
        log_k 0
    H+ + Ascorbate-2 = H(Ascorbate)-
        log_k 11.6
    2 H+ + Ascorbate-2 = H2(Ascorbate)
        log_k 15.8
    Acetylsalicylate- = Acetylsalicylate-
        log_k 0
    H+ + Acetylsalicylate- = H(Acetylsalicylate)
        log_k 3.49
";

    /// Phenols, which strong lye takes up, and aniline, which acid takes up.
    /// No vendored database has any of them. All constants at 25 C and no
    /// ionic strength.
    ///
    /// Phenol: 9.998 (Biggs and Robinson 1961, in R. A. Robinson, J. Res. Natl.
    /// Bur. Stand. 71A (1967) 213, public domain). 2-Naphthol: 9.51 (PubChem,
    /// CID 8663). Paracetamol: 9.5 (Kalantzi and others, J. Pharm. Sci. 95
    /// (2006) 4). Vanillin: 7.38, and 7.27 at 37 C (Christensen and Hansen 1976,
    /// as tabulated in PMC9968495). The anilinium ion:
    /// 4.601 (Martell and Smith 1976, in D. Harvey, Analytical Chemistry 2.1,
    /// appendix 11).
    ///
    /// The heats are calorimetric, of the last century but one: phenol and
    /// vanillin in dilute soda lye give off 8.0 and 9.3 Cal and crystals of
    /// 2-naphthol 2.2 (M. Berthelot, Thermochimie, vol. 2 (1897), pp. 485, 525
    /// and 507), against 13.7 for hydrochloric acid; aniline in that acid gives
    /// off 7.74 (J. Thomsen, Thermochemistry (1908), p. 121). For vanillin that
    /// is 18.4 kJ/mol, near the 16 of its two constants. For paracetamol nothing
    /// was found, and it is given the heat of phenol: an assumption.
    const PHENOLS_AND_ANILINE: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Phenolate   Phenolate-  1   93.105   93.105
    Naphtholate   Naphtholate-  1   143.165   143.165
    Vanillinate   Vanillinate-  1   151.141   151.141
    Paracetamolate   Paracetamolate-  1   150.157   150.157
    Aniline   Aniline  1   93.129   93.129
SOLUTION_SPECIES
    Phenolate- = Phenolate-
        log_k 0
    H+ + Phenolate- = H(Phenolate)
        log_k 9.998
        delta_h -23.8 kJ
    Naphtholate- = Naphtholate-
        log_k 0
    H+ + Naphtholate- = H(Naphtholate)
        log_k 9.51
        delta_h -19.0 kJ
    Vanillinate- = Vanillinate-
        log_k 0
    H+ + Vanillinate- = H(Vanillinate)
        log_k 7.38
        delta_h -18.4 kJ
    Paracetamolate- = Paracetamolate-
        log_k 0
    H+ + Paracetamolate- = H(Paracetamolate)
        log_k 9.5
        delta_h -23.8 kJ
    Aniline = Aniline
        log_k 0
    H+ + Aniline = H(Aniline)+
        log_k 4.601
        delta_h -32.4 kJ
";

    /// One reviewed couple added to minteq.v4: hypochlorite / hypochlorous
    /// acid, which is what household bleach is.
    ///
    /// The gap this closes was not a gap at all but a wrong claim. The
    /// bench used to tell a learner that "no thermodynamic database defines
    /// a hypochlorite species … and the `ClO-` matches are all
    /// perchlorate". Both halves are false, and the file that falsifies
    /// them is vendored in this repository:
    /// `vendor/iphreeqc/database/llnl.dat` line 107 reads
    /// `Cl(1)     ClO-      0         Cl` — perchlorate is `Cl(7)`, three
    /// lines below it — line 898 writes the formation of `ClO-`, and line
    /// 4493 writes `H+ + ClO- = HClO` at `log_k 7.5692`. So the number was
    /// on the shelf the whole time; nothing had gone and read it.
    ///
    /// That pKa of 7.57 is the entire answer to "does diluted bleach stay
    /// alkaline". Hypochlorite is the conjugate base of a weak acid whose
    /// pKa sits above neutral, so a hypochlorite solution hydrolyses:
    /// 0.01 mol/L of it is about pH 9.8, and the couple buffers it there.
    ///
    /// **A pseudo-element, not chlorine's `Cl(1)` redox state.** llnl.dat
    /// couples `ClO-` to chloride through oxygen —
    /// `Cl- + 0.5 O2 = ClO-`, log K −15.1 — so entering it as a redox state
    /// of Cl would hand the solver an open beaker's atmospheric pe and let
    /// it decide how much of the bleach has already reduced itself to
    /// chloride. That is thermodynamically defensible and pedagogically
    /// useless: a bottle of bleach is a bottle of bleach, and its
    /// hypochlorite is kinetically persistent for months. `Hypochlorite`
    /// is therefore its own element with no redox partner, exactly as
    /// `Lactate` above is its own element rather than a state of carbon.
    /// The identifier it borrows settles the ACID–BASE behaviour of the
    /// couple and NOTHING ELSE: not its oxidising strength, not the rate at
    /// which it bleaches a dye, not its decomposition to chlorate. Every
    /// oxidation this bench does with bleach is still curated, and stays
    /// curated.
    ///
    /// **No enthalpy, deliberately** — the same trade `LACTATE_EXTENSION`
    /// makes, and for a sharper reason: llnl.dat states `-delta_H 0` for
    /// this protonation with the comment "Not possible to calculate
    /// enthalpy of reaction HClO". Zero there means *unknown*, not
    /// *athermal*, and carrying it across as a number would have turned an
    /// absent datum into a claim that protonating hypochlorite releases no
    /// heat.
    ///
    /// Alkalinity 1 and 51.4521 g/mol follow minteq.v4's own convention for
    /// a monoprotic anion (`Acetate  Acetate-  1  59.045`); the mass is
    /// Cl 35.4527 + O 15.9994 from IUPAC/CIAAW 2021, and agrees with
    /// PubChem CID 61739 to the second decimal.
    /// **The spelling is PHREEQC's, not chemistry's.** A master species must
    /// contain its element's name as written — `ClO-` for an element called
    /// `Hypochlorite` is rejected outright ("Master species, ClO- must
    /// contain the element, Hypochlorite"), which is why minteq.v4 writes
    /// acetate as `Acetate-` and `H(Acetate)` rather than `CH3COO-` and
    /// `CH3COOH`. So the couple goes in as `Hypochlorite-` and
    /// `H(Hypochlorite)`, and `derived::PROTONATION_SPLITS` maps those two
    /// names onto the registry's `ClO-` and `HClO`. The log K is llnl.dat's
    /// number unchanged; only the names are PHREEQC's.
    const HYPOCHLORITE_EXTENSION: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Hypochlorite   Hypochlorite-   1   51.4521   51.4521
SOLUTION_SPECIES
    Hypochlorite- = Hypochlorite-
        log_k 0
    H+ + Hypochlorite- = H(Hypochlorite)
        log_k 7.5692
";

    /// One reviewed anion added to minteq.v4: thiosulfate, the salt the
    /// disappearing-cross practical is run with.
    ///
    /// Another refusal that was a claim about the world, and wrong.
    /// `species.rs` said "Sodium thiosulfate is in no PHREEQC database we
    /// ship" and `codex/rates.toml` told a learner the same thing.
    /// `vendor/iphreeqc/database/llnl.dat` is shipped in this repository
    /// and carries, at line 229, `S(+2)     S2O3-2    0         S`, with
    /// the formation at line 739 and `H+ + S2O3-2 = HS2O3-`, `log_k
    /// 1.0139`, at line 4585. Vendored and not routed is a fair thing to
    /// say; "in no database we ship" is not.
    ///
    /// **A pseudo-element, not sulfur's `S(+2)`.** The same trade
    /// `HYPOCHLORITE_EXTENSION` makes, and the reason is sharper here.
    /// llnl enters thiosulfate as a redox STATE of sulfur, one of nine it
    /// defines between `S(-2)` and `S(+8)`; the three datasets this lab
    /// routes define exactly two, `S(-2)` and `S(6)`, coupled through pe by
    /// `SO4-2 + 9 H+ + 8 e- = HS- + 4 H2O`. An open beaker's pe is pinned
    /// from atmospheric oxygen at about 19.6, and sulfur is not in
    /// `aqueous::FAST_REDOX`, so nothing would hold the state: the engine
    /// would oxidise the bottle of hypo to sulfate before the acid arrived
    /// and report it as the contents of the beaker. Thermodynamically
    /// defensible over geological time, useless for a practical that runs
    /// in forty seconds. `Thiosulfate` is therefore its own element with no
    /// redox partner, as `Lactate` and `Hypochlorite` are. What the
    /// borrowed number settles is the ACID-BASE behaviour of the anion and
    /// NOTHING ELSE: not its reducing strength, not the iodine titration,
    /// not the rate at which acid decomposes it to sulfur. Those are
    /// curated and stay curated.
    ///
    /// **Alkalinity 0, and it is llnl's own column.** Hypochlorite takes 1
    /// because its acid is weak with pKa 7.57. Thiosulfuric acid is not:
    /// pKa2 is 1.01 by the constant borrowed here (1.6-1.7 in the
    /// handbooks), so at the alkalinity endpoint the anion accepts no
    /// protons at all, exactly as sulfate does. llnl's own row writes 0 in
    /// that column and this copies it rather than reasoning to it.
    ///
    /// **No enthalpy, deliberately** - llnl states `-delta_H 0` for this
    /// protonation with the comment "Not possible to calculate enthalpy of
    /// reaction HS2O3-". Zero there means unknown, not athermal, and it is
    /// the same trade the two extensions above make.
    ///
    /// 112.1302 g/mol is 2 S 32.066 + 3 O 15.9994 from IUPAC/CIAAW 2021,
    /// and agrees with PubChem CID 1084's 112.13. The spelling is
    /// PHREEQC's, not chemistry's: a master species must contain its
    /// element's name, so the couple goes in as `Thiosulfate-2` and
    /// `H(Thiosulfate)-` and `derived::BOOKING_OVERRIDES` maps the element
    /// onto the registry's `S2O3-2`.
    const THIOSULFATE_EXTENSION: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Thiosulfate   Thiosulfate-2   0   112.1302   112.1302
SOLUTION_SPECIES
    Thiosulfate-2 = Thiosulfate-2
        log_k 0
    H+ + Thiosulfate-2 = H(Thiosulfate)-
        log_k 1.0139
";

    /// One reviewed anion added to minteq.v4: tetrathionate, the product of
    /// the iodometric titration `I2 + 2 S2O3-2 -> 2 I- + S4O6-2`.
    ///
    /// `vendor/iphreeqc/database/llnl.dat` line 1306 defines `S4O6-2` as a
    /// redox state of sulfur and defines NO protonated form. It enters here
    /// as its own pseudo-element for the reason [`THIOSULFATE_EXTENSION`]
    /// gives: entered as a sulfur state, an open beaker's pe would oxidise
    /// it to sulfate. Without this block the curated titration product would
    /// be a dianion no routed database holds, and its four counter-sodiums
    /// would read as free base in the charge balance.
    ///
    /// **No constant is borrowed or invented.** The master species with
    /// `log_k 0` is an identity; there is no protonation row because none
    /// exists in any vendored database (tetrathionic acid is strong).
    /// Alkalinity 0, as sulfate and thiosulfate. 224.2604 g/mol is
    /// 4 S 32.066 + 6 O 15.9994, the atomic weights the thiosulfate row uses.
    const TETRATHIONATE_EXTENSION: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Tetrathionate   Tetrathionate-2   0   224.2604   224.2604
SOLUTION_SPECIES
    Tetrathionate-2 = Tetrathionate-2
        log_k 0
";

    /// Chlorate and perchlorate, the anions of strong acids: identities only, no
    /// constant. Iodate with the acid it is weak enough to show, pKa 0.8 from
    /// `PHREEQC_ThermoddemV1.10_15Dec2020.dat`, `HIO3`. They are elements of their own for the reason
    /// [`HYPOCHLORITE_EXTENSION`] gives; llnl.dat has both as states of chlorine
    /// (`Cl(5)`, `Cl(7)`) and iodate as one of iodine, which an open beaker's pe
    /// would turn into halide, while in water without a catalyst they last for
    /// years. What does take iodate's oxygen has its own routes in the core.
    const HALOGEN_OXYANION_EXTENSION: &[u8] =
        include_bytes!("../../../data/thermo/halogen-oxyanions-minteq.dat");

    /// One reviewed anion added to minteq.v4: sulfite, and unlike the three
    /// above it MOVES THE pH OF EVERY VESSEL THAT HAS EVER HELD THE SALT.
    ///
    /// `vendor/iphreeqc/database/llnl.dat` line 231 is
    /// `S(+4)     SO3-2     0         S` and line 4591 is
    /// `SO3-2 + H+ = HSO3-`, `log_k 7.2054`. Same borrow as lactate (#448),
    /// hypochlorite (#530) and thiosulfate (#536); same reason it is a
    /// borrow rather than a refusal.
    ///
    /// **A pseudo-element, not sulfur's `S(+4)`, and here the argument is
    /// strongest of the four.** llnl enters sulfite as a redox STATE of
    /// sulfur; the three datasets this lab routes define two, `S(-2)` and
    /// `S(6)`, coupled through pe. An open beaker's pe is pinned near 19.6
    /// by atmospheric oxygen and sulfur is not in `aqueous::FAST_REDOX`, so
    /// nothing would hold the state. For thiosulfate that was already fatal.
    /// For sulfite it is worse, because the oxidation is not a modelling
    /// artefact but the substance's actual headline chemistry: llnl's own
    /// line 1348 is `SO4-2 = SO3-2 + 0.5 O2`, and
    /// `kerotakis-safety` classes `Na2SO3` as a `ReducingAgent`. Entered as
    /// `S(+4)` the engine would air-oxidise the bottle to sulfate the
    /// instant it dissolved and report SULFATE as the contents of the
    /// beaker - thermodynamically defensible on a long enough view, and a
    /// lie about what is in front of the learner.
    ///
    /// **What that choice costs, stated rather than hidden.** As its own
    /// element sulfite has no redox partner, so this bench cannot compute
    /// sulfite reducing anything, cannot compute it slowly going off in air,
    /// and cannot compute the iodine or permanganate titrations from
    /// thermodynamics. What the borrowed number settles is the ACID-BASE
    /// behaviour of the anion and nothing else. Every one of those other
    /// claims is curated today and stays curated; none of them silently
    /// becomes wrong, because none of them was ever routed through the
    /// equilibrium solver.
    ///
    /// **Alkalinity 1, and this is the one number here that is NOT a
    /// transcription.** llnl writes 0 in that column. That is inconsistent
    /// with the very constant this block borrows: alkalinity counts the
    /// protons a species accepts down to the CO2 endpoint near pH 4.5, and
    /// at pH 4.5 sulfite is protonated, because its pKa is 7.20. Thiosulfate
    /// took llnl's 0 and the reasoning agreed with it, pKa2 being 1.01;
    /// hypochlorite takes 1 at pKa 7.57 and minteq's own `Acetate` takes 1
    /// at 4.76. Sulfite at 7.20 is the hypochlorite case, not the
    /// thiosulfate one. Copying the 0 would import llnl's inconsistency and
    /// make sulfite the only weak-acid anion on this bench that contributes
    /// nothing to alkalinity. If that judgement is wrong, this is the line
    /// to change.
    ///
    /// **The enthalpy IS carried, and that is new.** The other three
    /// extensions dropped `-delta_H` because llnl said "Not possible to
    /// calculate" and zero there means unknown. Line 4593 says
    /// `-delta_H 9.33032 kJ/mol # Calculated enthalpy of reaction HSO3-`,
    /// which is a datum rather than a hole, so it comes across and the
    /// couple is temperature-dependent by van't Hoff. Dropping it would
    /// have been the claim that protonating sulfite is athermal.
    ///
    /// **llnl's `-analytic` is deliberately NOT taken.** Line 4595 carries a
    /// five-term fit which evaluates to 7.2316 at 25 C against the stated
    /// `log_k 7.2054` - llnl's row disagrees with itself by 0.026 log units.
    /// PHREEQC prefers `-analytic` when present, so including it would
    /// silently borrow a different constant from the one this change is
    /// reviewed on. The stated log K is what goes in.
    ///
    /// **The second protonation is NOT borrowed.** llnl line 4343 has
    /// `2 H+ + SO3-2 = H2SO3`, `log_k 9.2132`, implying pKa1 2.01 for
    /// sulfurous acid. It is left out of this change and the consequence is
    /// real and bounded: below about pH 3 this bench will report HSO3- where
    /// some of the sulfur is really H2SO3 (and, physically, dissolved SO2).
    /// That is one review's worth of work on its own, it needs the SO2
    /// degassing question answered with it, and it does not affect the
    /// near-neutral vessels this change is about.
    ///
    /// 80.0642 g/mol is S 32.066 + 3 O 15.9994 (IUPAC/CIAAW 2021). The
    /// spelling is PHREEQC's: a master species must contain its element's
    /// name, so the couple goes in as `Sulfite-2` and `H(Sulfite)-`, and
    /// `derived::BOOKING_OVERRIDES` and `derived::PROTONATION_SPLITS` map
    /// them onto the registry's `SO3-2` and `HSO3-`.
    ///
    /// **A protonation split is REQUIRED here, where thiosulfate needed
    /// none, and the reason is NOT the one you would guess.** The tempting
    /// argument is that pKa 7.20 sits in the bench's range so a sulfite
    /// beaker is half anion and half acid. That is wrong, and the harvest
    /// in `sulfite_speciation.rs` says so: a salt of a weak acid
    /// HYDROLYSES, so 0.05 M sodium sulfite settles at pH 9.70 - two and a
    /// half units ABOVE the pKa - and is 99.86 % `SO3-2`. On its own that
    /// would argue FOR the thiosulfate treatment of a single booking ion.
    ///
    /// The real reason is that this bench stocks TWO bottles and they sit
    /// on OPPOSITE SIDES of the constant. Sodium sulfite reads pH 9.70 and
    /// is essentially all dianion; sodium bisulfite, `NaHSO3`, reads pH
    /// 4.17 and is 99.83 % `HSO3-`. One booking ion cannot serve both:
    /// whichever were chosen, the other bottle would be booked as a
    /// species it is almost none of. And the moment a sulfite solution is
    /// acidified the split is real in a single vessel too - 0.002 mol of
    /// HCl into that beaker gives pH 7.04 and a genuine 60/40 mixture.
    /// Booking either bottle under one name would be the acetate bug that
    /// `curated_reactants_survive_a_solve` exists to catch.
    const SULFITE_EXTENSION: &[u8] = b"
SOLUTION_MASTER_SPECIES
    Sulfite   Sulfite-2   1   80.0642   80.0642
SOLUTION_SPECIES
    Sulfite-2 = Sulfite-2
        log_k 0
    H+ + Sulfite-2 = H(Sulfite)-
        log_k 7.2054
        -delta_H 9.33032 kJ/mol
";

    /// Byte offset of the final `END` line, which is where a database
    /// stops being read. `None` when the file has none, in which case the
    /// end of the file is the right place after all.
    pub(super) fn find_last_end(text: &[u8]) -> Option<usize> {
        let mut at = None;
        let mut line_start = 0usize;
        // Include the final unterminated line; appending after a bare trailing
        // END would otherwise silently discard every extension definition.
        for line in text.split_inclusive(|b| *b == b'\n') {
            let start = line
                .iter()
                .position(|c| !c.is_ascii_whitespace())
                .unwrap_or(line.len());
            let end = line
                .iter()
                .rposition(|c| !c.is_ascii_whitespace())
                .map(|p| p + 1)
                .unwrap_or(start);
            if line[start..end].eq_ignore_ascii_case(b"END") {
                at = Some(line_start);
            }
            line_start += line.len();
        }
        at
    }

    /// minteq.v4 as this lab runs it: the vendored file plus
    /// [`LACTATE_EXTENSION`], [`HYPOCHLORITE_EXTENSION`],
    /// [`THIOSULFATE_EXTENSION`], [`SULFITE_EXTENSION`],
    /// [`TETRATHIONATE_EXTENSION`], the reviewed reference-temperature
    /// ligand slice, the Goldberg-Parker neutral S(IV)/SO2(g) slice
    /// (`aqueous_gases::sulfur_dioxide`) and the gas phases imported by
    /// [`crate::gas_phases::reconcile`] (NH3(g), H2(g) from wateq4f).
    ///
    /// Everything that loads or PARSES the database goes through here, so
    /// the engine, the derived index, the element bookings and the
    /// provenance string all describe the same database. Reading the
    /// vendored bytes anywhere else would give the ledger an element the
    /// engine has and it does not.
    pub fn minteq_v4() -> &'static [u8] {
        use std::sync::OnceLock;
        static RECONCILED: OnceLock<Vec<u8>> = OnceLock::new();
        RECONCILED.get_or_init(|| anchored("minteq.v4"))
    }

    /// minteq.v4 before gas reconciliation.
    fn minteq_v4_base() -> &'static [u8] {
        use std::sync::OnceLock;
        static EXTENDED: OnceLock<Vec<u8>> = OnceLock::new();
        EXTENDED.get_or_init(|| {
            // BEFORE the file's trailing `END`, not after it. PHREEQC stops
            // reading a database at `END`, so an appended block is not a
            // block the engine ignores loudly — it is one it never sees.
            // The element went in as a 0.0038 mol total and came back as
            // exactly 0.0, and the acid's mass left the ledger with it.
            let split = super::tin::split(&by_the_davies_equation(&without_unbalanced(MINTEQ_V4)));
            let text = split.as_slice();
            let insert_at = find_last_end(text).unwrap_or(text.len());
            let mut bytes = Vec::with_capacity(
                text.len()
                    + LACTATE_EXTENSION.len()
                    + MALATE_EXTENSION.len()
                    + MEDICINE_ACIDS.len()
                    + PHENOLS_AND_ANILINE.len()
                    + HYPOCHLORITE_EXTENSION.len()
                    + THIOSULFATE_EXTENSION.len()
                    + SULFITE_EXTENSION.len()
                    + TETRATHIONATE_EXTENSION.len()
                    + HALOGEN_OXYANION_EXTENSION.len(),
            );
            bytes.extend_from_slice(&text[..insert_at]);
            bytes.extend_from_slice(LACTATE_EXTENSION);
            bytes.extend_from_slice(MALATE_EXTENSION);
            bytes.extend_from_slice(MEDICINE_ACIDS);
            bytes.extend_from_slice(PHENOLS_AND_ANILINE);
            bytes.extend_from_slice(HYPOCHLORITE_EXTENSION);
            bytes.extend_from_slice(THIOSULFATE_EXTENSION);
            bytes.extend_from_slice(SULFITE_EXTENSION);
            bytes.extend_from_slice(TETRATHIONATE_EXTENSION);
            bytes.extend_from_slice(HALOGEN_OXYANION_EXTENSION);
            bytes.extend_from_slice(&text[insert_at..]);
            // The reviewed neutral S(IV)/SO2(g) slice extends the Sulfite
            // pseudo-element defined above, so it goes on this route only.
            let extended = super::ligand_heats::complete(&super::aqueous_gases::append_to(
                &super::aqueous_gases::sulfur_dioxide::append_to(
                    &super::complexation::append_minteq_borrows(&super::complexation::append_to(
                        &bytes,
                    )),
                ),
            ));
            let own = carbonate_with_sodium_and_potassium(&lime_by_its_own_ions(extended));
            with_values(&own, MINTEQ_VALUES)
        })
    }

    /// WATEQ4F plus the reviewed 25 C copper/thiocyanate ligand slice.
    /// The unmodified `WATEQ4F` bytes remain available for upstream-oracle tests.
    pub fn wateq4f() -> &'static [u8] {
        use std::sync::OnceLock;
        static RECONCILED: OnceLock<Vec<u8>> = OnceLock::new();
        RECONCILED.get_or_init(|| anchored("wateq4f"))
    }

    fn wateq4f_base() -> &'static [u8] {
        use std::sync::OnceLock;
        static EXTENDED: OnceLock<Vec<u8>> = OnceLock::new();
        EXTENDED.get_or_init(|| {
            let extended = super::ligand_heats::complete(&super::aqueous_gases::append_to(
                &super::complexation::insert_before_end(
                    &super::complexation::append_to(&hydrosulfide_as_revised(&without_unbalanced(
                        WATEQ4F,
                    ))),
                    &[super::complexation::POLYBORATES],
                ),
            ));
            let own = carbonate_with_sodium_and_potassium(&lime_by_its_own_ions(extended));
            with_values(&own, WATEQ4F_VALUES)
        })
    }

    /// Pitzer plus reviewed gas uptake, added anions, and acids for traces.
    pub fn pitzer() -> &'static [u8] {
        use std::sync::OnceLock;
        static RECONCILED: OnceLock<Vec<u8>> = OnceLock::new();
        RECONCILED.get_or_init(|| anchored("pitzer"))
    }

    fn pitzer_base() -> &'static [u8] {
        use std::sync::OnceLock;
        static EXTENDED: OnceLock<Vec<u8>> = OnceLock::new();
        EXTENDED.get_or_init(|| {
            let own = super::complexation::append_pitzer(&with_values(
                &with_phase_heats(PITZER),
                PITZER_VALUES,
            ));
            // What minteq.v4 is given above, for the little of it a brine may
            // hold (`complexation::TRACE_ACIDS_PITZER`).
            let with_traces = super::complexation::insert_before_end(
                &own,
                &[
                    LACTATE_EXTENSION,
                    MALATE_EXTENSION,
                    MEDICINE_ACIDS,
                    HYPOCHLORITE_EXTENSION,
                    THIOSULFATE_EXTENSION,
                    SULFITE_EXTENSION,
                    TETRATHIONATE_EXTENSION,
                    super::complexation::TRACE_ACIDS_PITZER,
                ],
            );
            let with_metals =
                super::brine_metals::append_to(&with_traces, wateq4f_base(), minteq_v4_base());
            super::aqueous_gases::as_real_gases(&super::aqueous_gases::append_to(
                &super::aqueous_gases::sulfur_dioxide::append_to(
                    &super::charge_analogs::append_to(&with_metals),
                ),
            ))
        })
    }

    /// Solids to which `pitzer.dat` gives a solubility at 25 °C and nothing
    /// about how it changes: as shipped, slaked lime dissolved as well in
    /// boiling water as in cold, where it is half as soluble. The heat of
    /// each reaction as the file writes it, in kJ/mol, is the difference of
    /// the heats of formation in the NBS tables (Wagman et al. 1982): the
    /// solids Ca(OH)2 -986.09, NaHCO3 -950.81 and KHCO3 -963.2, the ions as in
    /// `kerotakis_core::formation`. Soda and boric acid have theirs in
    /// `complexation`.
    const PHASE_HEATS: &[(&str, f64)] = &[
        ("Portlandite", -16.73),
        ("Nahcolite", 33.55),
        ("Kalicinite", 33.68),
    ];

    /// Slaked lime written with the hydroxide it gives off instead of the acid
    /// that would take it up, with the same constant at 25 °C. Written with
    /// acid, the reaction is mostly the neutralisation of water, whose heat
    /// falls by a fifth on the way to 90 °C; a constant heat for it made
    /// hot limewater a third weaker than it is. `log_k` is the file's own
    /// less twice 14.00, the heat is the one of [`PHASE_HEATS`].
    fn lime_by_its_own_ions(database: Vec<u8>) -> Vec<u8> {
        let mut out = Vec::with_capacity(database.len());
        let mut left = 0;
        let mut placed = false;
        for line in database.split_inclusive(|b| *b == b'\n') {
            if left > 0 {
                left -= 1;
                if let Some(at) = line.windows(5).position(|w| w == b"log_k") {
                    let log_k: f64 = String::from_utf8_lossy(&line[at + 5..])
                        .trim()
                        .parse()
                        .expect("Portlandite states a log_k");
                    out.extend_from_slice(
                        format!(
                            "\tCa(OH)2 = Ca+2 + 2 OH-\n\tlog_k {:.3}\n\tdelta_h -16.73 kJ\n",
                            log_k - 28.0
                        )
                        .as_bytes(),
                    );
                    placed = true;
                }
                continue;
            }
            out.extend_from_slice(line);
            if line.starts_with(b"Portlandite") {
                left = 3;
            }
        }
        assert!(placed, "Portlandite is missing from the database");
        out
    }

    /// How sodium and potassium hold on to carbonate, as the USGS has it in
    /// the current `phreeqc.dat`. `wateq4f.dat` and `minteq.v4.dat` carry an
    /// older pair of sodium with carbonate, log K 1.27, which puts the buffer
    /// of 0.025 mol/kg each of sodium hydrogen carbonate and carbonate at pH
    /// 9.87 where the National Bureau of Standards certified 10.012; the
    /// revision has no such pair and gives 10.02. The constants are the
    /// file's own at 25 °C: `-analytic -3.589 7.94e-3 273` for sodium, with
    /// the heat that follows from its slope, and the stated ones for
    /// potassium.
    const CARBONATE_PAIRS: &str = "\
Na+ + HCO3- = NaHCO3
\tlog_k -0.306
\tdelta_h 8.29 kJ
\t-gamma 0 0.151
K+ + HCO3- = KHCO3
\tlog_k -0.35
\tdelta_h 12 kJ
\t-gamma 0 0.1
";

    /// Put [`CARBONATE_PAIRS`] in place of the database's own.
    fn carbonate_with_sodium_and_potassium(database: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(database.len() + CARBONATE_PAIRS.len());
        let (mut dropping, mut dropped) = (false, 0);
        for line in database.split_inclusive(|b| *b == b'\n') {
            let text = String::from_utf8_lossy(line);
            let text = text.split('#').next().unwrap_or("").trim();
            if let Some((_, made)) = text.split_once('=') {
                dropping = matches!(made.trim(), "NaCO3-" | "NaHCO3");
                if dropping {
                    if dropped == 0 {
                        out.extend_from_slice(CARBONATE_PAIRS.as_bytes());
                    }
                    dropped += 1;
                }
            }
            if !dropping {
                out.extend_from_slice(line);
            }
        }
        assert_eq!(dropped, 2, "the pairs of sodium with carbonate are missing");
        out
    }

    /// The pairs of nickel with carbonate. `wateq4f.dat` gives the first log K
    /// 6.87, which is the solubility product of the solid with its sign
    /// turned: a mole of nickel carbonate per litre would dissolve as the pair
    /// alone. `minteq.v4.dat` (NIST 46) has 4.57 and `sit.dat` 4.20. For the
    /// second pair, 10.11 here, only `sit.dat` has another value, 6.2 (Baeyens
    /// and others 2003). A comparison of every complex the files share found no
    /// other metal pair this far off that a solid here depends on.
    ///
    /// The hydroxide is the third: 10.8 in `wateq4f.dat` is the aged crystal
    /// (`sit.dat` has 11.02 for it), 12.794 in `minteq.v4.dat` the solid that
    /// falls out of a beaker. With the crystal, a tenth-molar nickel salt went
    /// cloudy at pH 5.9 instead of 6.9, and nickel carbonate turned into it.
    ///
    /// Its heat, 127 kJ/mol taken up, is the wrong way round: the NBS formation
    /// heats and `minteq.v4.dat` have 96 given off. So is that of the first
    /// salt after it, 73 against 11 given off, and the phosphate's is 109 off.
    const WATEQ4F_VALUES: &[Value] = &[
        ("Ni+2 + CO3-2 = NiCO3", LOG_K, 4.5718),
        ("Ni+2 + 2 CO3-2 = Ni(CO3)2-2", LOG_K, 6.2),
        ("Ni(OH)2 + 2 H+ = Ni+2 + 2 H2O", LOG_K, 12.794),
        ("Ni(OH)2 + 2 H+ = Ni+2 + 2 H2O", HEAT, -95.96),
        ("MnCl2:4H2O = Mn+2 + 2 Cl- + 4 H2O", HEAT, -11.0),
        ("Mn3(PO4)2 = 3 Mn+2 + 2 PO4-3", HEAT, -100.3),
    ];

    /// Heats in `minteq.v4.dat` that the NBS formation heats contradict, by
    /// 150 kJ/mol for copper(I) oxide, where `wateq4f.dat` agrees with them.
    /// The magnesium phosphate's is a zero that stands for none. Magnesite's
    /// is from `wateq4f.dat`; the NBS solid gives off more.
    const MINTEQ_VALUES: &[Value] = &[
        ("Cu2O + 2 H+ = 2 Cu+ + H2O", HEAT, 26.13),
        ("Mg3(PO4)2 = 3 Mg+2 + 2 PO4-3", HEAT, -176.4),
        ("Mn3(PO4)2 = 3 Mn+2 + 2 PO4-3", HEAT, -100.3),
        ("PbF2 = Pb+2 + 2 F-", HEAT, -3.0),
        ("MgCO3 = Mg+2 + CO3-2", HEAT, -25.81),
    ];

    /// A reaction as the file writes it, the line under it, and what goes there.
    type Value = (&'static str, &'static str, f64);
    const LOG_K: &str = "log_k";
    /// In kJ/mol.
    const HEAT: &str = "delta_h";

    /// Put measured values in place of the file's own.
    fn with_values(database: &[u8], values: &[Value]) -> Vec<u8> {
        let mut out = Vec::with_capacity(database.len());
        let (mut reaction, mut placed) = (String::new(), 0);
        for line in database.split_inclusive(|b| *b == b'\n') {
            let text = String::from_utf8_lossy(line);
            let text = text.trim();
            if text.contains(" = ") {
                reaction = text.to_string();
            }
            let value = values
                .iter()
                .find(|(of, field, _)| *of == reaction && text.starts_with(field));
            let Some((_, field, value)) = value else {
                out.extend_from_slice(line);
                continue;
            };
            let unit = if *field == HEAT { " kJ" } else { "" };
            out.extend_from_slice(format!("\t{field} {value}{unit}\n").as_bytes());
            placed += 1;
        }
        assert_eq!(placed, values.len(), "a reaction to correct is missing");
        out
    }

    /// Borate and its larger ions: `pitzer.dat` writes a zero for their heats,
    /// so its borax buffer kept one pH from freezing to boiling. In kJ/mol for
    /// the reactions as the file writes them: borate from `wateq4f.dat`, the
    /// ion of three from `minteq.v4.dat` (NIST database 46.4). Nobody states
    /// the ion of four; twice the first is an estimate.
    const PITZER_VALUES: &[Value] = &[
        ("B(OH)3 + H2O = B(OH)4- + H+", HEAT, 13.489),
        ("3 B(OH)3 = B3O3(OH)4- + 2 H2O + H+", HEAT, 29.4),
        ("4 B(OH)3 = B4O5(OH)4-2 + 3 H2O + 2 H+", HEAT, 26.978),
    ];

    /// Leave out the species whose reactions do not balance, which the files
    /// mark `-no_check`: polysulfides and their complexes, and nothing else.
    /// `HS- = S5-2 + H+` takes its other four sulfurs from solid sulfur, there
    /// or not. In alkaline sulfide without any, the five ions took nearly all
    /// of the hydrosulfide, and the solution read as sulfide ion beside free
    /// acid. What sulfur dissolves in sulfide is not modelled.
    fn without_unbalanced(database: &[u8]) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::with_capacity(database.len());
        // Where the definition being read began, until the next one or the
        // next block.
        let mut from: Option<usize> = None;
        let mut unbalanced = false;
        let mut dropped = 0;
        for line in database.split_inclusive(|b| *b == b'\n') {
            let text = String::from_utf8_lossy(line);
            let text = text.split('#').next().unwrap_or("").trim_end();
            let heading = text.starts_with(|c: char| c.is_ascii_uppercase())
                && text.chars().all(|c| c.is_ascii_uppercase() || c == '_');
            if heading || text.contains('=') {
                if let (true, Some(from)) = (unbalanced, from) {
                    out.truncate(from);
                    dropped += 1;
                }
                unbalanced = false;
                from = (!heading).then_some(out.len());
            }
            unbalanced |= text.trim() == "-no_check";
            out.extend_from_slice(line);
        }
        assert!(dropped >= 8, "{dropped} unbalanced reactions");
        out
    }

    /// `sit.dat` without the species that electrons alone would make.
    ///
    /// The bench holds the oxidation state of a total, and the other databases
    /// have chloride, iodide and sulfide only as such. This one also lets
    /// chloride become chlorine and perchlorate, iodide iodate, and sulfide the
    /// chains `5 HS- = S5-2 + 5 H+ + 8 e-`, which it goes on counting as
    /// sulfide. In oxygenated acid the hydrogen sulfide of a metal sulfide went
    /// into those. Persulfate and the polythionates are counted likewise.
    fn with_held_states(database: &[u8]) -> Vec<u8> {
        const OXIDISED_HALOGENS: [&str; 9] = [
            "Cl2",
            "ClO4-",
            "I3-",
            "ICl2-",
            "IO-",
            "IO3-",
            "IO4-",
            "UO2(IO3)2",
            "UO2IO3+",
        ];
        let text = String::from_utf8_lossy(database);
        let mut dropped = 0;
        let kept: Vec<&str> = text
            .split("\n\n")
            .filter(|entry| {
                let equation = entry
                    .lines()
                    .find(|line| !line.starts_with('#') && line.contains('='))
                    .unwrap_or("");
                let mut words = equation.split_whitespace();
                let leaves = words.any(|word| OXIDISED_HALOGENS.contains(&word))
                    || (equation.contains(" e- ") && entry.contains("species will be in the S("));
                dropped += usize::from(leaves);
                !leaves
            })
            .collect();
        assert_eq!(dropped, 29, "species made by electrons");
        // Their master species and their interaction coefficients.
        let names_one = |line: &&str| {
            line.split_whitespace()
                .take(2)
                .any(|word| OXIDISED_HALOGENS.contains(&word))
        };
        let joined = kept.join("\n\n");
        let mut out: Vec<&str> = joined.lines().filter(|line| !names_one(line)).collect();
        out.push("");
        out.join("\n").into_bytes()
    }

    /// Give the species of `minteq.v4.dat` the activity equation their constants
    /// were made with.
    ///
    /// Over 1150 of them carry `-gamma 0 0`. In the EPA's file two zeros stand for no
    /// ion size, and the program falls back on the Davies equation: "All such
    /// activity coefficients used in this database review were computed from
    /// the Davies Equation" (MINTEQA2 User Manual Supplement for Version 4.0,
    /// section 5.2, 1999). PHREEQC takes the zeros as they stand and is left
    /// with the bare limiting law, which only fits below 0.01 mol/kg. In 2 mol/kg
    /// of acid it held AgCl4-3 for 10^8 times as stable as it is, so silver
    /// phosphate gave no silver chloride, and in lye phosphate read as hydrogen
    /// phosphate. The free ions of the same file have no such line and always
    /// went by Davies. Without the line PHREEQC goes by Davies too, and by
    /// 0.1 times the ionic strength for a neutral molecule.
    fn by_the_davies_equation(database: &[u8]) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::with_capacity(database.len());
        let mut dropped = 0;
        for line in database.split_inclusive(|b| *b == b'\n') {
            if line.trim_ascii() == b"-gamma 0 0" {
                dropped += 1;
            } else {
                out.extend_from_slice(line);
            }
        }
        assert_eq!(dropped, 1152, "species without an ion size");
        out
    }

    /// The second proton of hydrogen sulfide as `minteq.v4.dat` has it (NIST
    /// database 2.1.1). `wateq4f.dat` keeps the older log K of -12.918, by
    /// which a third of the sulfide in a strong solution would be bare; no
    /// later measurement found any.
    fn hydrosulfide_as_revised(database: &[u8]) -> Vec<u8> {
        let text = String::from_utf8_lossy(database);
        let old = "log_k -12.918\n\tdelta_h 12.1 kcal\n";
        let old = if text.contains(old) {
            old.to_string()
        } else {
            old.replace('\t', "        ")
        };
        assert_eq!(text.matches(&old).count(), 1, "HS- = S-2 + H+");
        text.replace(&old, "log_k -17.3\n\tdelta_h 49.4 kJ\n")
            .into_bytes()
    }

    /// Put each of [`PHASE_HEATS`] behind the `log_k` of its phase.
    fn with_phase_heats(database: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(database.len() + 40 * PHASE_HEATS.len());
        let mut heat = None;
        let mut placed = 0;
        for line in database.split_inclusive(|b| *b == b'\n') {
            out.extend_from_slice(line);
            let text = String::from_utf8_lossy(line);
            if let Some((_, kj)) = PHASE_HEATS
                .iter()
                .find(|(name, _)| *name == text.trim_end())
            {
                heat = Some(*kj);
            } else if text.trim_start().starts_with("log_k") {
                if let Some(kj) = heat.take() {
                    out.extend_from_slice(format!("\tdelta_h {kj} kJ\n").as_bytes());
                    placed += 1;
                }
            }
        }
        assert_eq!(
            placed,
            PHASE_HEATS.len(),
            "a phase is missing from pitzer.dat"
        );
        out
    }

    /// A route's database before gas reconciliation (for the coverage audit).
    pub(crate) fn route_base(route: &str) -> &'static [u8] {
        match route {
            "minteq.v4" => minteq_v4_base(),
            "pitzer" => pitzer_base(),
            _ => wateq4f_base(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PhreeqcError {
    #[error("could not create IPhreeqc instance")]
    Create,
    #[error("input contained an interior NUL byte")]
    Nul,
    /// PHREEQC refused or failed — honest, first-class, never a crash
    /// (PLAN.md: "Solver failure is a first-class result").
    #[error("PHREEQC: {0}")]
    Engine(String),
    #[error("species {0:?} is not present in the loaded PHREEQC database")]
    UnknownSpecies(String),
    #[error("PHREEQC returned a non-finite enthalpy for species {0:?}")]
    NonFiniteSpeciesDeltaH(String),
}

#[cfg(feature = "engine")]
/// One IPhreeqc instance with a loaded database. All file output is disabled
/// at construction; results are read from the selected-output string.
pub struct Phreeqc {
    id: i32,
    /// The solids the last input opened with, which stay defined.
    phases: String,
}

/// Renderer-neutral data produced by PHREEQC `USER_GRAPH` blocks.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserGraphData {
    pub charts: Vec<UserGraphChart>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserGraphChart {
    pub user_number: i32,
    pub title: String,
    pub axis_titles: Vec<String>,
    pub series: Vec<UserGraphSeries>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserGraphSeries {
    pub id: String,
    pub color: String,
    pub symbol: String,
    pub line_width: f64,
    pub symbol_size: f64,
    pub y_axis: i32,
    pub points: Vec<[f64; 2]>,
}

// IPhreeqc instances are independent; the id is only used from the owning
// wrapper.
#[cfg(feature = "engine")]
unsafe impl Send for Phreeqc {}

/// Whether an input defines solids somewhere.
#[cfg(feature = "engine")]
fn has_phases(input: &str) -> bool {
    input.lines().any(|line| line.trim() == "PHASES")
}

/// The solids an input opens with, and the solution that follows them.
#[cfg(feature = "engine")]
fn opening_phases(input: &str) -> (&str, &str) {
    let body = input.trim_start();
    match body.find("\nSOLUTION ") {
        Some(end) if body.starts_with("PHASES\n") => {
            let (phases, rest) = body.split_at(end + 1);
            let solids_only = phases.lines().all(|line| {
                line.trim() == "PHASES" || line.is_empty() || line.starts_with(char::is_whitespace)
            });
            if solids_only {
                (phases, rest)
            } else {
                ("", input)
            }
        }
        _ => ("", input),
    }
}

#[cfg(all(test, feature = "engine"))]
mod repeated_solids {
    use super::*;

    const LIME: &str = "\nPHASES\n    Lime\n        CaO + 2 H+ = Ca+2 + H2O\n        log_k 32.7\n";
    const REST: &str = "SOLUTION 1\n    Ca 1e-3\n    Cl 2e-3 charge\nSELECTED_OUTPUT\n    -reset false\n    -saturation_indices Lime\nEND\n";

    fn index(engine: &mut Phreeqc, input: &str) -> f64 {
        engine.run(input).unwrap();
        engine.selected_output().last().unwrap()[0].parse().unwrap()
    }

    #[test]
    fn a_block_given_twice_goes_in_once_and_a_changed_one_again() {
        assert_eq!(opening_phases(&format!("{LIME}{REST}")).1, REST);
        let species = format!("{LIME}SOLUTION_SPECIES\n    H+ = H+\n{REST}");
        assert_eq!(opening_phases(&species).0, "", "a redefinition stays");
        let mut engine = Phreeqc::with_database(databases::wateq4f()).unwrap();
        let first = index(&mut engine, &format!("{LIME}{REST}"));
        assert!(!engine.phases.is_empty());
        assert_eq!(first, index(&mut engine, &format!("{LIME}{REST}")));
        let other = LIME.replace("32.7", "30.7");
        let moved = index(&mut engine, &format!("{other}{REST}"));
        assert!((moved - first - 2.0).abs() < 1e-6, "{first} {moved}");
        assert_eq!(first, index(&mut engine, &format!("{LIME}{REST}")));
    }
}

#[cfg(feature = "engine")]
impl Phreeqc {
    /// Create an instance and load a thermodynamic database from memory
    /// (see [`databases`]).
    pub fn with_database(database: impl AsRef<[u8]>) -> Result<Self, PhreeqcError> {
        let id = unsafe { ffi::CreateIPhreeqc() };
        if id < 0 {
            return Err(PhreeqcError::Create);
        }
        let this = Phreeqc {
            id,
            phases: String::new(),
        };
        unsafe {
            ffi::SetOutputFileOn(id, 0);
            ffi::SetErrorFileOn(id, 0);
            ffi::SetLogFileOn(id, 0);
            ffi::SetDumpFileOn(id, 0);
            ffi::SetSelectedOutputFileOn(id, 0);
            // Full run output to memory: the "Distribution of species"
            // block is the expert register's raw material.
            ffi::SetOutputStringOn(id, 1);
        }
        let db = CString::new(database.as_ref()).map_err(|_| PhreeqcError::Nul)?;
        let errors = unsafe { ffi::LoadDatabaseString(id, db.as_ptr()) };
        if errors != 0 {
            return Err(PhreeqcError::Engine(this.error_string()));
        }
        // Loading a database resets the selected-output string flag
        // (IPhreeqc.cpp clears SelectedOutputStringOn in its load path), so
        // it must be enabled after the load — and again before every run for
        // robustness.
        unsafe {
            ffi::SetSelectedOutputStringOn(id, 1);
        }
        Ok(this)
    }

    /// Run a PHREEQC input block. On success, selected output (if the input
    /// requested any) is available via [`Self::selected_output`].
    ///
    /// Solids an input opens with stay defined for the life of the instance.
    /// Given again, the engine sorts every interaction coefficient anew, which
    /// took most of the time of a long wait; so the same block goes in once.
    pub fn run(&mut self, input: &str) -> Result<(), PhreeqcError> {
        let (phases, rest) = opening_phases(input);
        let repeated = !phases.is_empty() && phases == self.phases;
        let outcome = self.run_as_given(if repeated { rest } else { input });
        if !repeated && has_phases(input) {
            self.phases.clear();
            if outcome.is_ok() && !has_phases(rest) {
                self.phases.push_str(phases);
            }
        }
        outcome
    }

    fn run_as_given(&mut self, input: &str) -> Result<(), PhreeqcError> {
        let input = CString::new(input).map_err(|_| PhreeqcError::Nul)?;
        let errors = unsafe {
            ffi::SetSelectedOutputStringOn(self.id, 1);
            ffi::RunString(self.id, input.as_ptr())
        };
        if errors != 0 {
            return Err(PhreeqcError::Engine(self.error_string()));
        }
        Ok(())
    }

    /// The selected-output block of the last run as rows of tab-separated
    /// columns: first row is the headings.
    pub fn selected_output(&self) -> Vec<Vec<String>> {
        let count = unsafe { ffi::GetSelectedOutputStringLineCount(self.id) };
        (0..count)
            .filter_map(|n| {
                let ptr = unsafe { ffi::GetSelectedOutputStringLine(self.id, n) };
                if ptr.is_null() {
                    return None;
                }
                let line = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
                Some(
                    line.split('\t')
                        .map(|cell| cell.trim().to_string())
                        .collect(),
                )
            })
            .collect()
    }

    /// The selected-output stream exactly as emitted by IPhreeqc.
    ///
    /// Unlike [`Self::selected_output`], this preserves tabs, leading spaces,
    /// and embedded newlines. It is useful for PHREEQC programs that generate
    /// another PHREEQC input through `USER_PUNCH`.
    pub fn selected_output_string(&self) -> String {
        let ptr = unsafe { ffi::GetSelectedOutputString(self.id) };
        if ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned()
        }
    }

    /// Renderer-neutral chart metadata and points emitted by `USER_GRAPH`.
    /// A CLI can serialize this directly; a Tauri frontend can render it with
    /// any native or web plotting library without coupling PHREEQC to a GUI.
    pub fn user_graph_data(&self) -> Result<UserGraphData, PhreeqcError> {
        let ptr = unsafe { ffi::GetUserGraphJson(self.id) };
        if ptr.is_null() {
            return Ok(UserGraphData::default());
        }
        let json = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
        serde_json::from_str(&json).map_err(|error| {
            PhreeqcError::Engine(format!("invalid USER_GRAPH JSON from IPhreeqc: {error}"))
        })
    }

    /// Value of a named selected-output column in the last data row.
    pub fn last_value(&self, column: &str) -> Option<f64> {
        let rows = self.selected_output();
        let idx = rows.first()?.iter().position(|h| h == column)?;
        rows.last()?.get(idx)?.parse().ok()
    }

    /// Reaction enthalpy for an aqueous species, in kJ/mol, evaluated by
    /// PHREEQC's native thermodynamic implementation at its current
    /// temperature and pressure state.
    ///
    /// Run a `SOLUTION` first when a state other than PHREEQC's initial
    /// 25 °C, 1 atm defaults is required.
    pub fn species_delta_h(&mut self, species: &str) -> Result<f64, PhreeqcError> {
        let name = CString::new(species).map_err(|_| PhreeqcError::Nul)?;
        let mut value = f64::NAN;
        let status = unsafe { ffi::GetSpeciesDeltaH(self.id, name.as_ptr(), &mut value) };
        if status == -3 {
            return Err(PhreeqcError::UnknownSpecies(species.to_string()));
        }
        if status != 0 {
            return Err(PhreeqcError::Engine(self.error_string()));
        }
        if !value.is_finite() {
            return Err(PhreeqcError::NonFiniteSpeciesDeltaH(species.to_string()));
        }
        Ok(value)
    }

    /// The complete PHREEQC output of the last run (the report a desktop
    /// PHREEQC user would read), from memory.
    pub fn output_string(&self) -> String {
        let ptr = unsafe { ffi::GetOutputString(self.id) };
        if ptr.is_null() {
            return String::new();
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }

    fn error_string(&self) -> String {
        let ptr = unsafe { ffi::GetErrorString(self.id) };
        if ptr.is_null() {
            return "unknown error".to_string();
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(feature = "engine")]
impl Drop for Phreeqc {
    fn drop(&mut self) {
        unsafe {
            ffi::DestroyIPhreeqc(self.id);
        }
    }
}
