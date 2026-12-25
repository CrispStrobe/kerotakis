//! # kerotakis-safety
//!
//! The L0 reactivity screen: runs before any chemistry, on the *prospective*
//! vessel state (PLAN.md, L0).
//!
//! This is a pedagogical tool, so known hazards produce a **strong warning
//! and then proceed** — being precise about what would happen is the lesson,
//! and the virtual lab is the one place it can be watched safely. The actual
//! outcome (chloramine gas, chlorine gas) is computed by the curated
//! reaction layer; this screen's job is to make sure the warning always
//! comes first. `Veto` is reserved for the product-safety boundary.
//!
//! The matrix is our own reimplementation of the reactive-group
//! compatibility methodology published by NOAA's Office of Response and
//! Restoration (see PLAN.md for sourcing and the legal position). Every
//! entry is our own encoding of published, non-copyrightable reactivity
//! facts.
//!
//! CAP-11: every registry species has an explicit reactive-group row
//! (totality enforced by CI); the incompatibility matrix covers
//! the groups those species populate.

use kerotakis_core::{SafetyScreen, SafetyVerdict, Severity, Vessel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactiveGroup {
    AcidStrong,
    BaseStrong,
    OxidizerStrong,
    OxidizerHypochlorite,
    ReducingAgent,
    ActiveMetal,
    FlammableLiquid,
    FlammableGas,
    WaterReactive,
    AmmoniaAmines,
    Carbonate,
    /// A sulfide that strong acid turns into hydrogen sulfide gas: sodium
    /// sulfide and the ion a solved vessel books it as (`HS-`). The group
    /// exists for one rule, `acid-sulfide-h2s`, the analogue of
    /// `acid-carbonate-co2`; the gas it is about is toxic and flammable
    /// (ILO/WHO ICSC 0165, hydrogen sulfide). Hydrogen sulfide itself is
    /// not a member: it is the product, not something acid releases a gas
    /// from.
    Sulfide,
    /// A fluoride that acid turns into hydrogen fluoride. Hydrofluoric acid
    /// is weak (pKa 3.2), so vinegar is enough: the group meets both acid
    /// groups. The product is toxic and corrosive (ILO/WHO ICSC 0283,
    /// hydrogen fluoride; ICSC 0951, sodium fluoride, for its reaction with
    /// acids).
    Fluoride,
    /// A salt whose solution is acidic by hydrolysis rather than by
    /// dissociation: iron(III) chloride reaches about pH 2 at 0.1 mol/L
    /// and etches metals, but it is not a strong acid and does not carry
    /// `AcidStrong`'s rules. The group states what the substance is; the
    /// mixture rules stay with the chemistry that is modelled.
    AcidicSalt,
    /// A vessel holding acid that is mostly UNDISSOCIATED — vinegar, citric
    /// acid, a soft drink. Never carried by a species key: it is a property
    /// of the beaker, computed from how much of its acidity is free.
    ///
    /// `AcidStrong` means "essentially all of it is dissociated", which is
    /// what makes its rules right; vinegar is about 6% dissociated and
    /// putting it in that group would attach a "strong acid" warning to
    /// every school experiment that uses it. But bleach does not care how
    /// strong the acid is. Household bleach and household vinegar is one of
    /// the commonest domestic poisonings there is, and this bench was silent
    /// on it, so the hypochlorite rule takes this group as well and nothing
    /// else does.
    AcidTitratable,
    /// A soluble salt whose *dissolved ion* is an acute systemic
    /// toxicant. NOAA's methodology screens mixtures, not intrinsic
    /// toxicity, so this row is the same kind of extension
    /// `AmmoniaAmines`'s "toxic" label already is: our own encoding of a
    /// published, non-copyrightable fact about the substance, carried so
    /// the shelf cannot show a soluble barium salt with no hazard on it.
    /// Membership follows solubility — barite is the counter-example, and
    /// deliberately not a member.
    ///
    /// EXP-39 widened it from *cation* to *ion*: soluble oxalate is an
    /// acute systemic toxicant by exactly the same argument as soluble
    /// barium — it is absorbed and it interferes with calcium — and which
    /// end of the salt carries the toxicity is not a distinction the
    /// shelf label should turn on. The solubility test is unchanged, and
    /// so is the barite counter-example.
    ToxicSoluble,
}

/// Intrinsic handling hazards that are not chemical incompatibility groups.
/// They affect storage, supervision and warnings without participating in the
/// NOAA-derived reactive-group matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HandlingHazard {
    Cryogen,
    Asphyxiant,
    /// Acutely toxic by inhalation (a gas or a fuming liquid).
    Toxic,
    /// Corrodes skin and eyes on contact without being a strong acid or
    /// base class.
    Corrosive,
    /// A recognised human carcinogen (IARC Group 1).
    Carcinogen,
}

pub fn handling_hazards(species_key: &str) -> &'static [HandlingHazard] {
    use HandlingHazard::*;
    match species_key {
        // This first slice is deliberately narrow: the authored investigation
        // handles liquid nitrogen. Dry ice and compressed inert gases need
        // their own quantity/container policy before this metadata should
        // change their Story availability.
        "liquid_nitrogen" => &[Cryogen, Asphyxiant],
        // ICSC 0930 / 1311: nitrogen dioxide and monoxide are toxic by
        // inhalation (lung oedema; methaemoglobin for NO).
        "NO2" | "NO" => &[Toxic],
        // ICSC 0107: bromine is "very toxic by inhalation" and corrosive to
        // the eyes, skin and respiratory tract.
        "Br2" => &[Toxic, Corrosive],
        // IARC Monographs vol. 100C (2012): chromium(VI) compounds are
        // carcinogenic to humans (Group 1). The classification is of the
        // hexavalent element, so the dissolved ions a solved vessel books
        // the bottles as carry it too.
        "K2Cr2O7" | "K2CrO4" | "Cr2O7-2" | "CrO4-2" | "HCrO4-" | "CrO3" => &[Carcinogen],
        // The same monograph names lead chromate among the evaluated
        // chromium(VI) compounds; the sparingly soluble silver and barium
        // chromates are hexavalent chromium too, and the classification is of
        // the element's state, not of its solubility.
        "PbCrO4" | "Ag2CrO4" | "BaCrO4" => &[Carcinogen],
        // IARC Monographs vol. 100C (2012): nickel compounds are
        // carcinogenic to humans (Group 1). As for chromium(VI), the
        // classification is of the element's compounds, so the precipitate
        // and the dissolved ion a solved vessel books both carry it.
        "Ni(OH)2" | "Ni+2" => &[Carcinogen],
        // IARC Monographs vol. 100F (2012): formaldehyde is carcinogenic to
        // humans (Group 1). ICSC 0275: toxic by inhalation.
        "formaldehyde" => &[Toxic, Carcinogen],
        // ICSC 0485: corrosive to the eyes, the skin and the respiratory
        // tract. It is a weak acid all the same, so it is in no acid group.
        "formic_acid" => &[Corrosive],
        // ICSC 0283: hydrogen fluoride is corrosive to the eyes, the skin and
        // the respiratory tract, and its burns may not hurt at first.
        "HF" => &[Corrosive],
        _ => &[],
    }
}

pub fn hazard_labels(species_key: &str) -> Vec<&'static str> {
    let (labels, _) = hazard_assessment(species_key);
    labels
}

#[derive(Debug, Clone, Serialize)]
pub struct HazardInfo {
    pub assessed: bool,
    pub classes: Vec<&'static str>,
}

pub fn hazard_assessment(species_key: &str) -> (Vec<&'static str>, bool) {
    // A bulk reagent or a reaction product outside the curated registry is
    // assessed when somebody wrote it a row.
    let assessed = COVERED_KEYS.contains(&species_key)
        || !groups(species_key).is_empty()
        || !handling_hazards(species_key).is_empty();
    let mut labels: Vec<&'static str> = groups(species_key)
        .iter()
        .map(|g| match g {
            ReactiveGroup::AcidStrong => "corrosive",
            ReactiveGroup::BaseStrong => "corrosive",
            ReactiveGroup::OxidizerStrong => "oxidiser",
            ReactiveGroup::OxidizerHypochlorite => "oxidiser",
            ReactiveGroup::ReducingAgent => "reducing_agent",
            ReactiveGroup::ActiveMetal => "flammable_solid",
            ReactiveGroup::FlammableLiquid => "flammable",
            ReactiveGroup::FlammableGas => "flammable",
            ReactiveGroup::WaterReactive => "water_reactive",
            ReactiveGroup::AmmoniaAmines => "toxic",
            ReactiveGroup::Carbonate => "irritant",
            ReactiveGroup::Sulfide => "toxic",
            ReactiveGroup::Fluoride => "toxic",
            ReactiveGroup::AcidicSalt => "irritant",
            // No species key carries this one — it is a property of a
            // vessel, not of a bottle on the shelf, so this arm exists to
            // keep the match total rather than to label anything. If a
            // species ever does carry it, "irritant" is what a weak acid
            // is.
            ReactiveGroup::AcidTitratable => "irritant",
            ReactiveGroup::ToxicSoluble => "toxic",
        })
        .collect();
    labels.extend(
        handling_hazards(species_key)
            .iter()
            .map(|hazard| match hazard {
                HandlingHazard::Cryogen => "cryogen",
                HandlingHazard::Asphyxiant => "asphyxiant",
                HandlingHazard::Toxic => "toxic",
                HandlingHazard::Corrosive => "corrosive",
                HandlingHazard::Carcinogen => "carcinogen",
            }),
    );
    // Two groups can carry the same label; the shelf shows it once.
    let mut seen = std::collections::BTreeSet::new();
    labels.retain(|label| seen.insert(*label));
    (labels, assessed)
}

/// Registry-key → reactive groups. Assignment is total over the registry;
/// the CI totality test (`tests/totality.rs`) fails if a species is added
/// without a row here. Inert species (solvents, spectator ions, salts,
/// indicators) get `&[]`.
///
/// Provenance: each assignment follows from the species' chemical identity
/// and the published NOAA reactive-group definitions. Acids dissociate
/// completely ⇒ AcidStrong; metals above hydrogen in the activity series
/// ⇒ ActiveMetal; etc. No database exports are used.
pub fn groups(species_key: &str) -> &'static [ReactiveGroup] {
    use ReactiveGroup::*;
    match species_key {
        // ── strong acids ──────────────────────────────────────────
        "HCl" | "HI" | "HBr" => &[AcidStrong],
        "NO2-" => &[ToxicSoluble, ReducingAgent],
        // Thiocyanate is not cyanide; its oxidation chemistry is reviewed in
        // USBM IC 9429 ch.7. Do not assign Cyanide merely from the CN substring.
        "KSCN" | "SCN-" => &[ToxicSoluble, ReducingAgent],
        "CO3-2" => &[Carbonate],
        "H2SO4" | "NaHSO4" => &[AcidStrong],
        // Potassium hydrogen sulfate is the potassium twin of NaHSO4: its
        // solution is a strong acid (ILO/WHO ICSC, potassium hydrogen sulfate).
        "KHSO4" => &[AcidStrong],
        // Pyrosulfates turn back into the hydrogen sulfates in water.
        "K2S2O7" | "Na2S2O7" => &[AcidStrong],
        // Pure nitric acid is both a strong acid and a strong oxidising
        // acid (NOAA reactive group "Acids, Strong Oxidizing"; ICSC 0183:
        // "strong oxidant, reacts violently with combustible and reducing
        // materials"), so it carries both rows.
        "HNO3" => &[AcidStrong, OxidizerStrong],

        // ── strong bases ──────────────────────────────────────────
        "NaOH" => &[BaseStrong],
        "KOH" => &[BaseStrong],
        "OH-" => &[BaseStrong],
        // The analytical base equivalents the aqueous tail books to close
        // a solved vessel's H/O balance. They were published as `OH-` until
        // 2026-09-16, and this screen read them as a strong base; the
        // rename would have taken the lye warning off every beaker of
        // dissolved sodium hydroxide, because a solved lye vessel holds
        // `Na+` and this coordinate and no `NaOH` key at all.
        //
        // So the row moves with the name, unchanged. It over-warns — an
        // acetate buffer carries a few hundred micromoles of these and is
        // not caustic — exactly as it did before, and the fix for that is
        // the one the acid half already has a few dozen lines below: a
        // contextual screen that reads the vessel's pH and its measured
        // base rather than a key. That is a behaviour change, and this
        // commit is a rename.
        kerotakis_core::species::BASE_EQUIVALENTS => &[BaseStrong],
        "Ca(OH)2" => &[BaseStrong],
        // Barium hydroxide is both: a strong base and a soluble barium
        // salt. Both rows fire.
        "Ba(OH)2" => &[BaseStrong, ToxicSoluble],

        // ── strong oxidizers ──────────────────────────────────────
        // K51/cold packs: ammonium nitrate is sold as an instant cold pack
        // and dissolves endothermically, which is the only thing this bench
        // does with it. It is still a strong oxidiser, and the shelf's other
        // nitrates being ungrouped is not a reason to repeat that here:
        // NaNO3 and KNO3 need a fuel and a match, and ammonium nitrate
        // carries its own fuel in the cation. The group states what the
        // substance IS.
        "NH4NO3" => &[OxidizerStrong],
        "H2O2" => &[OxidizerStrong],
        "KMnO4" | "KIO3" | "IO3-" | "AgIO3" => &[OxidizerStrong],
        // Potassium chlorate (2026-12-01 sweep, D8): a class 5.1 oxidiser
        // (UN 1485) that forms sensitive explosive mixtures with sulfur,
        // sugar, charcoal and other fuels (HSDB via PubChem CID 6426889).
        "KClO3" | "ClO3-" | "ClO4-" => &[OxidizerStrong],
        // H3 (2026-11-21). Dichromate and chromate are chromium(VI): strong
        // oxidisers (UN 3086/UN 1479, class 5.1) and soluble acute
        // toxicants whose hazard is the dissolved anion, the same argument
        // EXP-39 made for oxalate. Sodium nitrite is a class 5.1 oxidiser
        // (UN 1500) and acutely toxic when swallowed (methaemoglobinaemia).
        // The hazard is the dissolved chromium(VI) anion, so the ions a
        // solved vessel holds (dichromate, chromate, hydrogen chromate in
        // whatever proportion the pH dictates) carry the bottles' row, as
        // the hypochlorite and sulfite rows do.
        "K2Cr2O7" | "K2CrO4" | "Cr2O7-2" | "CrO4-2" | "HCrO4-" => &[OxidizerStrong, ToxicSoluble],
        "NaNO2" => &[OxidizerStrong, ToxicSoluble],
        // Potassium nitrite (2026-11-28, the residue of heated saltpetre):
        // a class 5.1 oxidiser (UN 1488) and toxic when swallowed, the
        // sodium salt's hazard for the same anion.
        "KNO2" => &[OxidizerStrong, ToxicSoluble],
        "Cl2" => &[OxidizerStrong],
        // Liquid bromine (ICSC 0107: "strong oxidant, reacts violently with
        // combustible and reducing materials"); its toxicity and
        // corrosiveness are handling hazards below.
        "Br2" => &[OxidizerStrong],
        // Nitrogen dioxide is an oxidant (ICSC 0930: "strong oxidant");
        // its inhalation toxicity is a handling hazard below. Nitrogen
        // monoxide is not an oxidising-material class (ICSC 1311).
        "NO2" => &[OxidizerStrong],
        "NO" => &[],
        // Copper(II) nitrate is an oxidising nitrate salt (ILO/WHO ICSC,
        // copper(II) nitrate: "the substance is a strong oxidant").
        "Cu(NO3)2" => &[OxidizerStrong],
        // Chromium(III) salts are not the hexavalent hazard: no oxidising
        // class, no carcinogen classification (IARC Group 3).
        "Cr+3" => &[],
        // Molecular iodine is an oxidising reagent, but it is not a strong
        // oxidising-material class comparable to permanganate.  Assigning it
        // that incompatibility group falsely labelled ordinary iodine/hexane
        // partitioning (and iodine/iodide solutions) as an ignition or
        // explosion hazard.
        "I2" => &[],
        "MnO4-" => &[OxidizerStrong],

        // ── hypochlorite (specific sub-class of oxidizer) ─────────
        //
        // The two ions carry the class as well as the bottle does, and
        // that is now load-bearing rather than thorough: since the aqueous
        // tail speciates bleach, a beaker of it holds `ClO-` and `HClO`
        // and no longer holds `NaOCl` at all. Screening only the bottle
        // would have withdrawn the chloramine and chlorine warnings from
        // every vessel that had been through a solve — which is every
        // vessel a learner pours a second reagent into.
        "NaOCl" | "ClO-" | "HClO" => &[OxidizerHypochlorite],

        // ── reducing agents ───────────────────────────────────────
        // Both bottles and both ions, for the reason spelled out on the
        // hypo row below. Sulfite needs FOUR names where hypo needed two,
        // because the element is split: the bench stocks `Na2SO3` and
        // `NaHSO3`, and a solved vessel holds `Na+` with `SO3-2` and
        // `HSO3-` in whatever proportion the pH dictates. Screening only
        // the bottles would mean a beaker of sodium sulfite stopped being
        // a reducing agent the moment anybody put water in it.
        "Na2SO3" | "NaHSO3" | "SO3-2" | "HSO3-" => &[ReducingAgent],
        // The bottle and the ion it becomes carry the same screen. Once
        // the tail speciates hypo the vessel holds `S2O3-2` and no
        // `Na2S2O3`, and a hazard that depended on which name the ledger
        // happened to be using would not be a hazard anybody could learn.
        "Na2S2O3" | "S2O3-2" => &[ReducingAgent],
        // Sodium sulfide, after ILO/WHO ICSC 1047 (and its GHS H314
        // causes severe skin burns, H311 toxic in contact with skin):
        // a strongly alkaline, freely soluble, toxic reducing agent. The
        // bottle and the ion a solved vessel books it as (`HS-`) both
        // reduce; only the salt carries the strong-base row, because the
        // alkalinity is the solution's and the vessel screen sees it through
        // the salt, as `NaOH` is the bottle and not `OH-`.
        //
        // Both also carry `Sulfide`, so strong acid on either raises
        // `acid-sulfide-h2s` (toxic, flammable hydrogen sulfide) rather
        // than being screened only as a corrosive base meeting an acid.
        "Na2S" => &[BaseStrong, ReducingAgent, ToxicSoluble, Sulfide],
        "HS-" => &[ReducingAgent, ToxicSoluble, Sulfide],
        // The other two members of the solved S(-2) split. `S-2` is the
        // same reduced sulfur at high pH. `H2S(aq)` is the dissolved
        // NEUTRAL share, the form strong acid has already produced: it is
        // what leaves as the gas, but the gas row `hydrogen_sulfide`
        // (flammable, toxic by inhalation) stays the gas's own and is not
        // given to the solute, which neither burns nor fills a room until
        // it has left the liquid. It keeps `Sulfide` so further acid still
        // raises `acid-sulfide-h2s`.
        "S-2" | "H2S(aq)" => &[ReducingAgent, ToxicSoluble, Sulfide],
        // Zinc sulfide (sphalerite) dissolves in dilute strong acid and
        // releases hydrogen sulfide, which is how the qualitative-analysis
        // scheme separates it from the acid-insoluble copper and lead
        // sulfides. Insoluble in water, so not `ToxicSoluble`.
        "ZnS" => &[ReducingAgent, Sulfide],
        // Iron(II) sulfide (sweep-B, 2026-12-01, the iron + sulfur
        // synthesis product): dilute acid on it is the classic laboratory
        // source of hydrogen sulfide (Kipp's apparatus), so it raises the
        // same acid-sulfide screen as zinc sulfide. Insoluble in water.
        "FeS" => &[ReducingAgent, Sulfide],
        // Iodide speciates since 2026-10-27; the bottle and its ion carry
        // the same screen, as hypo and `S2O3-2` do.
        "KI" | "I-" => &[ReducingAgent],
        "ascorbic_acid" => &[ReducingAgent],
        // EXP-39's primary standard. Both rows follow from identity:
        // oxalic acid is the reductant the permanganate titration is
        // *for* — that is what its five electrons per two permanganate
        // are — and soluble oxalate is an acute systemic toxicant. It is
        // deliberately NOT `AcidStrong`: pKa1 1.25 is a moderately strong
        // acid, not a dissociating one, and AcidStrong's mixture rules
        // describe the latter.
        "H2C2O4" | "oxalic_acid_dihydrate" | "Na2C2O4" | "K2C2O4·H2O" | "(NH4)2C2O4·H2O" => {
            &[ReducingAgent, ToxicSoluble]
        }

        // ── active metals (above H in activity series) ────────────
        "Al" => &[ActiveMetal],
        "Mg" => &[ActiveMetal],
        "Zn" => &[ActiveMetal],
        "Fe" => &[ActiveMetal],
        "Pb" => &[ActiveMetal],
        // Alkali and alkaline-earth metals take hydrogen out of water
        // itself, exothermically (see `displacement::WATER_REACTIVE`), so
        // they are both an active metal and water-reactive.
        "Na" | "K" | "Ca" => &[ActiveMetal, WaterReactive],
        // th-122's block of uranium. The row is chemistry and only
        // chemistry: uranium sits above hydrogen in the activity series and
        // displaces it from acid exactly as the five metals above do, and
        // finely divided uranium is pyrophoric, which is what
        // `ActiveMetal` already labels `flammable_solid`. THE L0 SCREEN HAS
        // NO RADIOLOGICAL CLASS, so the one property this species was added
        // for is the one property this screen does not see. That is wrong
        // about the world in precisely the way the lead row already says it
        // is, and it is written down here rather than hidden behind an
        // empty group list.
        "uranium" => &[ActiveMetal],

        // ── flammable liquids ─────────────────────────────────────
        "ethanol" | "isopropanol" => &[FlammableLiquid],
        "methanol" => &[FlammableLiquid],
        "hexane" => &[FlammableLiquid],
        "propanone" => &[FlammableLiquid],
        "ethyl_acetate" => &[FlammableLiquid],
        "bromoethane" | "tert_butyl_bromide" => &[FlammableLiquid],
        "tert_butanol" => &[FlammableLiquid],
        // The two diesel-surrogate alkanes. They burn, and on this bench
        // that is their whole hazard: neither does anything to anything
        // else in a beaker, which is what the rest of this matrix screens
        // for. `FlammableLiquid` is a slightly HARSHER reading than the
        // fuel deserves and it is taken deliberately: by flash point a
        // real diesel is a combustible liquid rather than a flammable
        // one — about 325 K against petrol's 230 K — and this matrix has
        // no combustible-liquid row to make that distinction. Erring
        // towards the stricter label is the right direction for a shelf
        // warning; the recipe's own lot assumptions record that the
        // flash point itself is not modelled.
        "dodecane" | "hexadecane" => &[FlammableLiquid],

        // ── flammable gas ─────────────────────────────────────────
        "H2" => &[FlammableGas],
        "ethene" | "isobutylene" => &[FlammableGas],
        // The three fuel gases a kitchen, a caravan and a lighter run on.
        // Each is a light alkane whose whole hazard on this bench is that
        // it burns; none of them does anything to anything else in a
        // beaker, which is what the rest of this matrix screens for.
        "methane" | "propane" | "butane" => &[FlammableGas],
        // Carbon monoxide burns, and `FlammableGas` is the only row this
        // matrix has for it. That is NOT the whole truth and the gap is
        // recorded here rather than papered over: carbon monoxide's real
        // hazard is acute inhalation toxicity — odourless, and binding
        // haemoglobin some two hundred times more tightly than oxygen
        // does — and it does not qualify for `ToxicSoluble`, whose
        // membership test is free solubility in water, because it is
        // barely soluble at all (about 0.003 g per 100 mL at 20 °C).
        // Hydrogen sulfide could take that group honestly; this gas
        // cannot. Filing it there anyway would break the group's own
        // stated test, and the matrix has no acute-inhalation row to file
        // it in instead. So the shelf shows this gas as flammable, that
        // is less than it deserves, and this comment says so.
        "CO" => &[FlammableGas],

        // ── flammable and acutely toxic ───────────────────────────
        // Hydrogen sulfide is both, and both rows follow from identity.
        // It burns like the other gases above; it is also an acute
        // systemic toxicant at a few hundred ppm, by inhibiting the same
        // respiratory enzyme cyanide does, and it is freely soluble in
        // water — which is the membership test `ToxicSoluble` states.
        // That group is the only row in this matrix that carries the
        // "toxic" label for something which is not an amine, and filing
        // this gas anywhere else would leave the shelf showing a
        // fatally toxic substance as merely flammable. What is NOT
        // claimed here is the warning a person actually gets in a room,
        // which is the smell: this bench has no odour entry for it.
        "hydrogen_sulfide" => &[FlammableGas, ToxicSoluble],

        // ── water-reactive ────────────────────────────────────────
        "CaO" => &[WaterReactive],
        // The oxides `oxide_hydration` turns into strong lye or acid (ICSC
        // 0769, 0545 and 1202: "reacts violently with water"). Boron oxide
        // takes water up too, but calmly, to a weak acid.
        "Li2O" | "Na2O" | "K2O" | "SrO" => &[BaseStrong, WaterReactive],
        "BaO" => &[BaseStrong, WaterReactive, ToxicSoluble],
        "P4O10" | "SO3" => &[AcidStrong, WaterReactive],
        "Sr(OH)2" => &[BaseStrong],
        // ICSC 1194: a strong oxidant whose solution is a strong acid.
        "CrO3" => &[OxidizerStrong, ToxicSoluble, AcidStrong],

        // ── ammonia / amines ──────────────────────────────────────
        "NH3" => &[AmmoniaAmines],

        // ── carbonates (vigorous CO₂ release with strong acid) ────
        "CaCO3" => &[Carbonate],
        "Na2CO3" => &[Carbonate],
        "NaHCO3" => &[Carbonate],
        // The registry-solid coverage lane's two heavy-metal carbonates.
        // Strong acid releases CO2 from them exactly as from chalk; the
        // metal's own toxicity is not a mixture rule, as `Pb(NO3)2` below.
        "Ag2CO3" => &[Carbonate],
        "PbCO3" => &[Carbonate],
        // The decomposition-class lane's carbonates (G4): acid releases CO2
        // from magnesite, smithsonite and malachite exactly as from chalk.
        "MgCO3" => &[Carbonate],
        "ZnCO3" => &[Carbonate],
        "Cu2(OH)2CO3" => &[Carbonate],
        // Witherite gets the carbonate row only. `ToxicSoluble`'s stated
        // membership test is free solubility in water, which witherite
        // fails as barite does; that stomach acid dissolves it to Ba2+ is a
        // real hazard this matrix has no row for, and the gap is recorded
        // here rather than filed under a group whose own test it breaks.
        "BaCO3" => &[Carbonate],

        // ── acidic salts (hydrolysis, not dissociation) ───────────
        "FeCl3" => &[AcidicSalt],
        // Aluminium sulfate hydrolyses the same way (Al+3 + H2O = AlOH+2 +
        // H+): its solution is acidic, which is what the alum in water
        // treatment and the old "acid" fire extinguishers relied on.
        "Al2(SO4)3" => &[AcidicSalt],

        // ── soluble barium: acutely toxic by ingestion ────────────
        // BRD-012's P2 gate. These are virtual-lab reagents; nothing in
        // the material packs presents them as household supplies, and the
        // shelf shows them as toxic wherever it shows hazards at all.
        // BaSO4 is deliberately absent: the insoluble sulfate is the form
        // people swallow for a radiograph, and that contrast is the
        // pedagogical point of the sulfate test.
        "BaCl2" => &[ToxicSoluble],
        "Ba+2" => &[ToxicSoluble],
        // Soluble cobalt(II): harmful if swallowed, a skin and respiratory
        // sensitiser and a suspected carcinogen (ILO/WHO ICSC 0783, cobalt(II)
        // chloride). The shelf shows it as toxic for the same reason as barium.
        "CoCl2" => &[ToxicSoluble],
        "Co+2" => &[ToxicSoluble],
        // Dissolved nickel(II): soluble nickel compounds are harmful if
        // swallowed, skin sensitisers and carcinogens (IARC 100C, Group 1);
        // shown as toxic for the same reason as soluble cobalt(II).
        "Ni+2" => &[ToxicSoluble],
        // Dissolved fluoride is toxic, and with acids it gives toxic and
        // corrosive fumes (ILO/WHO ICSC 0951, sodium fluoride).
        "F-" | "HF" | "LiF" | "NaF" | "KF" | "NH4F" => &[ToxicSoluble, Fluoride],
        // Fluorspar is nearly insoluble, so it is not `ToxicSoluble`, yet
        // strong acid makes hydrogen fluoride from it.
        "CaF2" => &[Fluoride],
        // The aldehydes a hot oxide leaves from an alcohol, booked as vapour.
        // Extremely flammable: ILO/WHO ICSC 0275 (formaldehyde), 0009
        // (acetaldehyde), 0550 (propanal).
        "formaldehyde" | "acetaldehyde" | "propanal" => &[FlammableGas],
        // Cobalt(II) nitrate and its hexahydrate: the same soluble cobalt(II)
        // hazard as cobalt(II) chloride (soluble cobalt(II) salts).
        "Co(NO3)2" => &[ToxicSoluble],
        "cobalt_nitrate_hexahydrate" => &[ToxicSoluble],

        // Cuprite has no group in this limited compatibility matrix. Do
        // not label the insoluble oxide ToxicSoluble or ActiveMetal merely
        // because it contains copper. This is not a harmlessness claim:
        // ILO/WHO ICSC 0421 (Nov 2023) identifies inhalation/ingestion, eye,
        // aquatic and aluminium-powder incompatibility hazards which this
        // matrix does not encode. https://inchem.org/documents/icsc/icsc/eics0421.htm
        "Cu2O" => &[],

        // ── inert: solvents, salts, oxides, ions, indicators ──────
        "water"
        | "NaCl"
        | "AgNO3"
        | "AgCl"
        | "catalase"
        | "MnO2"
        | "S"
        | "SO2"
        | "Cu(OH)2"
        | "Fe(OH)2"
        | "Fe(OH)3"
        | "Fe2O3"
        | "Mg(OH)2"
        | "Zn(OH)2"
        | "CuO"
        // The decomposition-class lane's two oxides read as CuO and MgO do:
        // nothing in this mixture screen's matrix is about them.
        | "ZnO"
        | "Al2O3"
        | "Na+"
        | "Br-"
        | "Cl-"
        | "Ag+"
        | "NO3-"
        | "NH2Cl"
        | "CH3COOH"
        | "NaOAc"
        | "CH3COO-"
        | "CO2"
        | "CO2(aq)"
        // Analytical proton equivalents are not a strong-acid bottle.
        // The contextual acidity screen below uses pH and titratable acid.
        | "H+"
        | "HCO3-"
        | "H3PO4"
        | "H2PO4-"
        | "HPO4-2"
        | "PO4-3"
        | "KCl"
        | "CaCl2"
        | "MgSO4"
        | "epsomite"
        | "gypsum"
        | "K+"
        | "Ca+2"
        | "Mg+2"
        | "Sr+2"
        | "Li+"
        | "SO4-2"
        | "Cu"
        | "Ag"
        | "MgO"
        | "C"
        | "O2"
        | "N2"
        | "CuSO4"
        | "chalcanthite"
        // K40: the copper hydroxy-sulfates and -chloride that patina is made
        // of. Chalcanthite above is the same metal in the same oxidation
        // state with the same counter-ion, and these are less soluble than
        // it: whatever this screen says about copper(II) sulfate is true of
        // them with less of it in solution.
        | "antlerite"
        | "brochantite"
        | "langite"
        | "atacamite"
        | "Cu+2"
        | "FeSO4"
        | "Fe+2"
        | "Fe+3"
        | "Cu+1"
        | "Mn+2"
        | "MnO4-2"
        | "Mn+3"
        | "phenolphthalein"
        | "methyl_orange"
        | "bromothymol_blue"
        | "Zn+2"
        | "ZnSO4"
        // Soluble-salt class (A2). Potassium bromide and copper(II)
        // chloride read as KCl and CuSO4 already do. Trisodium phosphate's
        // alkalinity (pH about 12 at bench strength) is a property of the
        // solution, which the contextual pH screen reads; no reactive group
        // in this matrix is claimed for the bottle. The aluminium ion is
        // the dissolved form of the acidic salt above.
        | "KBr"
        | "CuCl2"
        | "Na3PO4"
        | "Al+3"
        | "Sn+2"
        | "Sn+4"
        // Missing-species lane (2026-11-24): magnesium chloride and its
        // hexahydrate read as CaCl2 does; magnetite is an insoluble oxide;
        // urea is a neutral molecular solute.
        | "MgCl2"
        | "bischofite"
        | "Fe3O4"
        | "urea"
        // Generic-Cp lane (2026-11-25): calcium acetate reads as NaOAc does;
        // litmus and its bleached form are indicator dyes, as bromothymol
        // blue is.
        | "Ca(CH3COO)2"
        | "litmus"
        | "litmus_ox"
        // Complex-salts lane (2026-11-25): the hexacyanoferrates hold their
        // cyanide in an inert Fe(CN)6 core and are not treated as free
        // cyanide; HCN from hot concentrated acid is a real hazard this
        // key-level screen does not model. Their insoluble
        // iron, copper and zinc salts are pigments/precipitates.
        | "K4Fe(CN)6"
        | "K3Fe(CN)6"
        | "Fe(CN)6-4"
        | "Fe(CN)6-3"
        | "Prussian_blue"
        | "Cu2Fe(CN)6"
        | "Zn2Fe(CN)6"
        | "Pb+2"
        | "Pb(NO3)2"
        | "PE"
        | "PP"
        | "PET"
        | "PS"
        | "betanin"
        | "betanin_ox"
        // KID-8: a food pigment. Red cabbage is eaten; its anthocyanins
        // carry no reactive group this screen knows, and saying so
        // explicitly is what makes the row *assessed* rather than merely
        // unlabelled.
        | "anthocyanin"
        | "anthocyanin_ox"
        // KID-14: poly(vinyl alcohol) is school glue. Borax is a mild
        // irritant a child should not eat, but it carries no reactive group
        // this screen knows, and the L0 screen is about what a mixture does
        // to another substance rather than about ingestion.
        | "PVA"
        | "Na2B4O7"
        // The borate couple the aqueous engine now books dissolved boron
        // between. Same screen, same answer as the salt they come from:
        // boric acid is a mild irritant and not for swallowing, and it
        // reacts with nothing on this bench. Assessed and clean is a
        // stronger statement than unlisted, which is why they are named
        // here rather than left to the default arm.
        | "H3BO3"
        | "H2BO3-"
        // Dissolved silica, what a silicate solution or water glass holds.
        | "H4SiO4"
        // KID-12: a wax burns, which is a hazard of temperature rather than
        // of mixing. The L0 screen classes substances by what they do to
        // each other, and paraffin does nothing to anything here.
        | "paraffin"
        | "curcumin"
        | "curcumin_ox"
        | "indigo_carmine"
        | "indigo_carmine_ox"
        | "NaNO3"
        | "KNO3"
        | "dehydroascorbic_acid"
        | "starch"
        | "sucrose"
        | "amylase"
        | "maltose"
        | "SiO2"
        // Two allotropes of the carbon already listed above as "C". Neither
        // dissolves, neither reacts at bench temperature, and the difference
        // between them is structure rather than anything this screen reads.
        | "graphite"
        | "diamond"
        // Ammonium chloride and sodium sulfate are the school shelf's
        // neutral-to-mildly-acidic salts: no NOAA reactive group of their
        // own. With bleach or a strong base an ammonium salt does have a
        // hazard; those two rules ask [`is_ammonium`], so the salts are not
        // filed under `AmmoniaAmines`, whose rules describe ammonia itself.
        | "NH4Cl"
        | "NH4+"
        // Ammonium sulfate (sweep-D, 2026-12-02): the same ammonium salt
        // class as ammonium chloride, for the same reason.
        | "(NH4)2SO4"
        | "Na2SO4"
        | "K2SO4"
        // The insoluble sulfate: barium that cannot be absorbed.
        | "BaSO4"
        // The registry-solid coverage lane's sparingly soluble halides,
        // phosphate and sulfate. They read as silver chloride and lead
        // nitrate already do: nothing in this mixture screen's matrix is
        // about them, and the absence is a gap in the matrix (no heavy-metal
        // toxicity group) rather than a finding that they are harmless.
        | "AgBr"
        | "AgI"
        | "Ag3PO4"
        | "PbSO4"
        | "PbI2"
        // Iodoform (haloform lane, 2026-11-28): a sparingly soluble yellow
        // organic solid; nothing in this mixture matrix is about it.
        | "CHI3"
        // Lead(II) oxide (2026-11-30, the residue of heated lead nitrate):
        // its hazard is lead toxicity, carried by `handling_hazards`, not a
        // mixture reaction this matrix rates.
        | "PbO"
        // Silver(I) oxide (sweep-D, 2026-12-02, the precipitate of silver
        // nitrate with hydroxide): a mild oxidant that nothing in this
        // mixture matrix rates; the absence is a gap in the matrix.
        | "Ag2O"
        // Copper(I) sulfide (sweep-B, 2026-12-01, the copper + sulfur
        // synthesis product): like CuS it is not attacked by dilute
        // non-oxidising acid at bench scale, so no gas-release group.
        | "Cu2S"
        // The sparingly soluble chromates (C1 chromate lane, 2026-11-27):
        // their hazard is chromium(VI) toxicity and carcinogenicity, carried
        // by `handling_hazards`, not a mixture reaction this matrix rates.
        // Unlike the dissolved dichromate they are not filed as a strong
        // oxidizer: that row describes the soluble salt in acid.
        | "PbCrO4"
        | "Ag2CrO4"
        | "BaCrO4"
        // Hydroxide-redissolution lane (2026-11-27): aluminium hydroxide is
        // inert in this matrix as Zn(OH)2 is; nickel(II) hydroxide's hazard
        // is carcinogenicity, carried by `handling_hazards`, not a mixture
        // reaction this matrix rates.
        | "Al(OH)3"
        | "Ni(OH)2"
        // Copper(II) and lead(II) sulfide (C1 sulfur lane): not attacked by
        // dilute non-oxidising acid at bench scale (they are the
        // acid-insoluble sulfide group), so no gas-release group.
        | "CuS"
        | "PbS"
        // BRD-012.S03's food chemistry. The two sugars and the polymer are
        // inert by the same reading that already covers sucrose, maltose
        // and starch.
        //
        // Malic and citric acid get no reactive group either, and that is
        // a deliberate reading of the matrix rather than an oversight.
        // They are weak carboxylic acids: they do not dissociate
        // completely, so `AcidStrong` — whose incompatibility rules are
        // written for acids that do — would overstate them badly, and
        // this lab already files acetic and ascorbic acid the same way.
        // `AcidicSalt` is wrong too: it describes a salt acidic by
        // hydrolysis, and these are acids outright. The honest position
        // is the one BRD-012.S02 took for ammonium salts: the matrix has
        // no weak-organic-acid row, so none is claimed here rather than
        // approximated by a row that means something else. What the
        // engine DOES say about their acidity lives in the aqueous
        // solver, where citrate is computed and malate is refused aloud.
        | "malic_acid"
        // Lactic acid joins them for the same reading: a weak carboxylic
        // acid, filed with acetic and ascorbic rather than given a strong-
        // acid row whose incompatibility rules would overstate it.
        | "lactic_acid"
        // The lactate ion reads exactly as acetate does, two rows above:
        // the conjugate base of a weak carboxylic acid is a spectator in
        // a mixture screen. It gets its own line rather than riding the
        // acid's, because the acid and its anion are separate keys and
        // this matrix is keyed by species — and because a solve rewrites
        // one into the other, so an absent row here would have appeared
        // only after a pH was measured.
        | "lactate"
        // The three calcium phosphates. They read as the insoluble sulfate
        // three rows above does: a sparingly soluble salt of a group-2
        // metal and a weak acid's fully deprotonated anion, with nothing
        // to say to anything else in a mixture screen. They DO dissolve in
        // a strong acid, which every insoluble phosphate and carbonate on
        // this shelf does; the difference from `Carbonate` is that no gas
        // comes off, and `Carbonate`'s rules are written about the gas. So
        // no group is claimed rather than one that means something else,
        // exactly as the ammonium salts and the weak organic acids above.
        // They are here at all because the aqueous tail can now precipitate
        // them, so a vessel can hold one without anybody having dispensed
        // it — and an absent row would have appeared only after a solve.
        | "hydroxylapatite"
        | "Ca3(PO4)2"
        | "octacalcium_phosphate"
        | "citric_acid"
        | "C6H5O7-3"
        | "glucose"
        | "fructose"
        | "cellulose"
        | "NaBr"
        // Helium is the one substance on this shelf that is inert in the
        // strongest sense the word has: a closed shell, no compounds at
        // bench conditions, and nothing to say in a mixture screen. The
        // hazard it does carry — asphyxiation, by displacing air — is
        // about a room rather than about a beaker, and this matrix
        // classifies what substances do to each other.
        | "helium"
        // The leaf pigment and a polyamide. Neither has a NOAA reactive
        // group: chlorophyll is a plant metabolite that does nothing to
        // anything in a mixture screen, and nylon joins the other polymers
        // already listed above. Nylon IS attacked by hot concentrated acid,
        // and that is a reaction the matrix has no row for -- as with
        // naphthalene below, the absence is a gap in this matrix rather
        // than a finding that the pair is safe.
        | "chlorophyll"
        | "nylon"
        // The hair pigment and its bleached product. A melanin surrogate is
        // a biological pigment with nothing to say in a mixture screen, and
        // the oxidised form has less; the OXIDANT that bleaches it is
        // hydrogen peroxide, which carries `Oxidizer` on its own row, so the
        // pair that matters is already screened and neither of these two
        // adds to it. What this matrix cannot say is that concentrated
        // peroxide on skin and hair is a burn hazard — that is a claim about
        // a person, not about two substances in a beaker — and the absence
        // is recorded here rather than read as a finding of safety.
        | "hair_pigment"
        | "hair_pigment_ox"
        // Activated charcoal. `C` is already on this shelf with no
        // reactive group and this row inherits that reading: elemental
        // carbon is a combustible solid, and there is no
        // combustible-solid group here any more than there is one for
        // naphthalene below. What THIS row adds over `C` is surface area,
        // and a large surface area is a real hazard the matrix cannot
        // express either — finely divided carbon dust is an explosion
        // hazard, and a spent carbon loaded with an oxidiser can heat
        // itself. Neither is a claim about two substances in a beaker, so
        // no group is entered, and the absence is a gap rather than a
        // finding that a jar of powdered carbon is harmless.
        | "activated_charcoal"
        // Naphthalene burns and is a toxic, sensitising solid whose
        // vapour is the point of a mothball. Neither fact has a row in
        // this matrix: there is no combustible-organic-solid group, and
        // `FlammableLiquid`'s rules are written about a liquid's vapour
        // above a pool. So no group is claimed here rather than one that
        // means something else — the same reading `paraffin` already
        // gets — and this comment records that the absence is a gap in
        // the matrix and not a finding that a mothball is harmless.
        | "naphthalene"
        // Dry ice is carbon dioxide, and this shelf already files carbon
        // dioxide with no reactive group — the chemistry is the same
        // substance's. What is different is the hazard, and this matrix
        // has a row for neither half of it: a cryogenic contact burn at
        // -78.5 °C, and the fact that a subliming block displaces air in
        // a small room faster than anything else a kitchen holds. There
        // is no cryogen group and no asphyxiant group, and helium above
        // records the same absence for the same reason. So no group is
        // claimed here rather than one that means something else, and
        // this comment says that the absence is a gap in the matrix and
        // not a finding that a block of dry ice is safe to hold.
        | "dry_ice"
        // Liquid nitrogen is nitrogen, and nitrogen is the gas this
        // matrix already files with no reactive group: it is what a
        // vessel is PURGED with, the thing that does nothing. Its
        // hazards are the same two dry ice's are and this matrix has a
        // row for neither - a contact burn at -196 °C, and displacing
        // the air in a room as it boils, at roughly seven hundred litres
        // of gas per litre of liquid. There is no cryogen group and no
        // asphyxiant group, so none is claimed rather than one that
        // means something else, and this comment says that the absence
        // is a gap in the matrix and not a finding that a dewar is safe
        // to pour over your hand.
        | "liquid_nitrogen" => &[],

        // The bulk shelf has no rows of its own. What strong acid does to a
        // carbonate follows from the formula.
        _ if is_solid_carbonate(species_key) => &[Carbonate],
        _ => &[],
    }
}

/// A solid salt with a carbonate or hydrogen carbonate ion in its formula.
fn is_solid_carbonate(species_key: &str) -> bool {
    kerotakis_core::species::lookup_key(species_key).is_some_and(|data| {
        data.standard_phase == kerotakis_core::species::Phase::Solid && data.formula.contains("CO3")
    })
}

/// Every species key covered by `groups()`. The totality test checks
/// this set against `species::registry()` — a new species without an
/// entry here fails CI.
pub const COVERED_KEYS: &[&str] = &[
    "Na",
    "K",
    "Ca",
    "H+",
    "CO2(aq)",
    "CO3-2",
    "HPO4-2",
    "PO4-3",
    "NO2-",
    "KSCN",
    "SCN-",
    "Ag",
    "Ag+",
    "AgCl",
    "AgIO3",
    "AgBr",
    "AgI",
    "Ag2CO3",
    "Ag3PO4",
    "Al",
    "Na2B4O7",
    "PVA",
    "paraffin",
    "anthocyanin",
    "anthocyanin_ox",
    "betanin",
    "betanin_ox",
    "AgNO3",
    "Ba+2",
    "Ba(OH)2",
    "BaCl2",
    "KBr",
    "CuCl2",
    "Na3PO4",
    "Al2(SO4)3",
    "Al+3",
    "Sn+2",
    "Sn+4",
    "Al(OH)3",
    "Ni(OH)2",
    "Ni+2",
    "MgCl2",
    "bischofite",
    "CoCl2",
    "Co(NO3)2",
    "cobalt_nitrate_hexahydrate",
    "Ca(CH3COO)2",
    "litmus",
    "litmus_ox",
    "Co+2",
    "Fe3O4",
    "urea",
    "K4Fe(CN)6",
    "K3Fe(CN)6",
    "Fe(CN)6-4",
    "Fe(CN)6-3",
    "Prussian_blue",
    "Cu2Fe(CN)6",
    "Zn2Fe(CN)6",
    "BaSO4",
    "BaCO3",
    "Br-",
    "C",
    "C6H5O7-3",
    "CO",
    "CO2",
    "Ca(OH)2",
    "amylase",
    "antlerite",
    "ascorbic_acid",
    "atacamite",
    "brochantite",
    "bromoethane",
    "bromothymol_blue",
    "Ca+2",
    "CaCO3",
    "CaCl2",
    "CaO",
    "CH3COO-",
    "CH3COOH",
    "Cl-",
    "Cl2",
    "Cu",
    "Cu+1",
    "curcumin",
    "curcumin_ox",
    "Cu+2",
    "CuO",
    "Cu2O",
    "Cu(OH)2",
    "CuSO4",
    "chalcanthite",
    "Fe",
    "Fe+2",
    "Fe+3",
    "Fe(OH)2",
    "Fe(OH)3",
    "Fe2O3",
    "FeCl3",
    "FeSO4",
    "H2",
    "H2C2O4",
    "H2O2",
    "H2PO4-",
    "H2SO4",
    "H3PO4",
    "HCl",
    "HBr",
    "HCO3-",
    "HI",
    "I2",
    "K+",
    "KCl",
    "KI",
    "I-",
    "KIO3",
    "KClO3",
    "ClO3-",
    "ClO4-",
    "IO3-",
    "KMnO4",
    "K2Cr2O7",
    "K2CrO4",
    "Cr2O7-2",
    "CrO4-2",
    "HCrO4-",
    "KNO3",
    "Mg",
    "Mg+2",
    "Mg(OH)2",
    "MgO",
    "MgSO4",
    "Mn+2",
    "Mn+3",
    "MnO2",
    "MnO4-",
    "MnO4-2",
    "N2",
    "NH2Cl",
    "NH3",
    "NH4+",
    "NH4Cl",
    "NO3-",
    "Na+",
    "NaBr",
    "Na2CO3",
    "Na2S2O3",
    "S2O3-2",
    "S4O6-2",
    "Na2SO3",
    "SO3-2",
    "HSO3-",
    "Na2S",
    "HS-",
    "S-2",
    "H2S(aq)",
    "Na2SO4",
    "NaCl",
    "NaNO3",
    "NaNO2",
    "KNO2",
    "NaHCO3",
    "NaHSO3",
    "NaHSO4",
    "KHSO4",
    "K2SO4",
    "HNO3",
    "Br2",
    "NO",
    "NO2",
    "Cu(NO3)2",
    "Cr+3",
    "NaOAc",
    "NaOCl",
    "ClO-",
    "HClO",
    "H3BO3",
    "H2BO3-",
    "KOH",
    "NaOH",
    "OH-",
    "O2",
    "Pb",
    "Pb(NO3)2",
    "PbCO3",
    "PbSO4",
    "CuS",
    "PbS",
    "ZnS",
    "PbI2",
    "CHI3",
    "PbO",
    "Ag2O",
    "(NH4)2SO4",
    "FeS",
    "Cu2S",
    "PbCrO4",
    "Ag2CrO4",
    "BaCrO4",
    "Pb+2",
    "PE",
    "PET",
    "PP",
    "PS",
    "S",
    "SiO2",
    "SO2",
    "SO4-2",
    "Sr+2",
    "Li+",
    "F-",
    "HF",
    "H4SiO4",
    "Zn",
    "Zn(OH)2",
    "Zn+2",
    "ZnO",
    "ZnCO3",
    "MgCO3",
    "Al2O3",
    "Cu2(OH)2CO3",
    "ZnSO4",
    "amylase",
    "antlerite",
    "ascorbic_acid",
    "atacamite",
    "brochantite",
    "bromoethane",
    "bromothymol_blue",
    "catalase",
    "cellulose",
    "citric_acid",
    "dehydroascorbic_acid",
    "dodecane",
    "diamond",
    "dry_ice",
    "liquid_nitrogen",
    "ethanol",
    "ethene",
    "ethyl_acetate",
    "epsomite",
    "fructose",
    "glucose",
    "graphite",
    "hexadecane",
    "gypsum",
    "hexane",
    "indigo_carmine",
    "indigo_carmine_ox",
    "isobutylene",
    "isopropanol",
    "lactate",
    "lactic_acid",
    "langite",
    "malic_acid",
    "maltose",
    "methanol",
    "methyl_orange",
    "NH4NO3",
    "phenolphthalein",
    "propanone",
    "starch",
    "sucrose",
    "tert_butanol",
    "tert_butyl_bromide",
    "water",
    "butane",
    "helium",
    "hydrogen_sulfide",
    "methane",
    "naphthalene",
    "propane",
    "chlorophyll",
    "nylon",
    "uranium",
    "hair_pigment",
    "hair_pigment_ox",
    "activated_charcoal",
    "hydroxylapatite",
    "Ca3(PO4)2",
    "octacalcium_phosphate",
    "(NH4)2CO3",
    "lactose",
    "tartaric_acid",
    "luminol",
    "casein",
];

/// The pH at or below which a solved vessel counts as strongly acidic.
///
/// A strong acid at any concentration a school bench dispenses is below
/// this: 0.01 mol/L hydrochloric acid reads pH 2, and the 0.1 mol/L the
/// lessons use reads 1. Above it a solution may still be acidic — a
/// copper sulfate solution sits near 3.7 by hydrolysis, vinegar near 2.4
/// — and neither is a bottle of acid. The gate only ever fires on a
/// vessel a solver has characterised, so it is the measurement talking
/// and not a guess.
const STRONG_ACID_PH: f64 = 2.0;

struct Incompatibility {
    a: ReactiveGroup,
    b: ReactiveGroup,
    severity: Severity,
    /// Stable machine identity, carried through `ExposureFinding` and
    /// `SafetyVerdict::Warn` into the `HazardWarning` event so contracts
    /// and tests can recognise WHICH rule fired without matching
    /// localized prose.
    rule: &'static str,
    hazard: &'static str,
    real_world: &'static str,
    /// Whether a solved (post-equilibration) state is screened for this
    /// rule. Rule metadata, not a separate whitelist: see [`RULE_METADATA`].
    final_screen: FinalScreen,
}

/// How the final (post-equilibration) screen treats one rule.
///
/// Every rule this crate can emit carries one of these, and
/// `every_emitted_rule_has_final_screen_metadata` fails when a rule is
/// added without deciding. `Exempt` must say why, so "not screened" is a
/// reviewed state rather than an omission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalScreen {
    Screened,
    Exempt(&'static str),
}

/// One rule this crate can emit, with its final-screen decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleMetadata {
    pub rule: &'static str,
    pub final_screen: FinalScreen,
}

/// The water-reactive rule is a special case of the pair scan, not a row of
/// [`INCOMPATIBLE`]; its metadata lives here so it cannot be forgotten.
const WATER_REACTIVE_SLAKING: RuleMetadata = RuleMetadata {
    rule: "water-reactive-slaking",
    final_screen: FinalScreen::Screened,
};

/// The cryogen handling rule is a per-species check, not a pair. On the
/// final screen it fires only when liquid nitrogen is NEWLY present after
/// equilibration (a bottle that was already in the vessel was warned about
/// prospectively, exactly as the pair rules compare with the prior state).
const LIQUID_NITROGEN_HANDLING: RuleMetadata = RuleMetadata {
    rule: "liquid-nitrogen-handling",
    final_screen: FinalScreen::Screened,
};

/// Every rule this crate can emit, derived from the rule definitions
/// themselves: the incompatibility matrix plus the two special-case rules.
pub fn rule_metadata() -> Vec<RuleMetadata> {
    INCOMPATIBLE
        .iter()
        .map(|inc| RuleMetadata {
            rule: inc.rule,
            final_screen: inc.final_screen,
        })
        .chain([
            WATER_REACTIVE_SLAKING,
            LIQUID_NITROGEN_HANDLING,
            AMMONIUM_BASE,
        ])
        .collect()
}

/// Whether the final screen covers `rule`. Unknown rules are not screened
/// (and cannot be emitted: see the completeness test).
fn final_screened(rule: &str) -> bool {
    rule_metadata()
        .iter()
        .any(|meta| meta.rule == rule && meta.final_screen == FinalScreen::Screened)
}

fn has_liquid_nitrogen(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|portion| portion.species.0 == "liquid_nitrogen" && portion.moles.0 > 1e-12)
}

fn liquid_nitrogen_warning() -> SafetyVerdict {
    SafetyVerdict::Warn {
        severity: Severity::Danger,
        rule: LIQUID_NITROGEN_HANDLING.rule.to_string(),
        hazard: "liquid nitrogen is a cryogen and its boil-off displaces breathable air"
            .to_string(),
        real_world: "Virtual investigation only. Real liquid nitrogen requires trained supervision, eye and face protection, cryogenic gloves, ventilation, and an open pressure-relief path; never seal it in glass or handle it in an unventilated room."
            .to_string(),
    }
}

/// Every species of the compiled registry whose own reactive groups make it
/// a strong acid. Derived from [`groups`], so a strong acid added to the
/// registry and classified there is projected without editing a list.
fn is_registry_strong_acid(key: &str) -> bool {
    key != "H+" && groups(key).contains(&ReactiveGroup::AcidStrong)
}

/// One precisely attributed hazard found across exposed material.
///
/// Unlike [`SafetyVerdict`], this record retains the species and locations
/// that triggered the rule. Spill handling uses that attribution to explain
/// whether the danger was already present in one puddle or was created when
/// material reached an occupied spill compartment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExposureFinding {
    pub severity: Severity,
    /// Stable machine identity of the rule (untranslated across locales;
    /// additive, defaults empty on older serialized findings).
    #[serde(default)]
    pub rule: String,
    pub hazard: String,
    pub real_world: String,
    /// The two species participating in the rule. For a water-reactive rule,
    /// these are the water-reactive species and water, in that order.
    pub species: [String; 2],
    /// Stable caller-provided location labels corresponding to `species`.
    pub locations: [String; 2],
}

/// Reactive groups whose hazard is a gas the acid drives out, with the gas
/// it is. A DISSOLVED member of such a group can only effervesce once the
/// solution holds more of the gas than it can keep in solution at one
/// atmosphere (Henry's law, the registry's own coefficient at the vessel's
/// temperature). Below that the gas stays dissolved and nothing fizzes:
/// plain water carries a few micromoles of carbonate from the room's CO2,
/// and acidifying it releases no froth. Solids are never floored — a lump
/// of chalk in acid fizzes however little acid there is.
const GAS_RELEASING_GROUPS: &[(ReactiveGroup, &str)] = &[(ReactiveGroup::Carbonate, "CO2")];

/// Hydrogen fluoride or fluoride below this (mol/L) raises no rule. Our own
/// choice, not a published limit: fluorspar and drinking water stay below it
/// (0.2 mmol/L or less), a spoonful of any soluble fluoride is far above.
const FLUORIDE_FLOOR: f64 = 1e-3;

/// log K of H⁺ + F⁻ = HF at 25 °C, the value in the shipped `wateq4f.dat`.
const LOG_K_HF: f64 = 3.18;

fn is_dissolved_fluoride(key: &str) -> bool {
    matches!(key, "F-" | "HF")
}

/// Dissolved fluoride, protonated or not (mol/L). A solver without the acid
/// among its species books both as `F-`.
fn dissolved_fluoride(vessel: &Vessel) -> f64 {
    let volume_l = vessel.liquid_volume().0;
    if volume_l <= 0.0 {
        return 0.0;
    }
    let fluoride = |p: &&kerotakis_core::Portion| is_dissolved_fluoride(&p.species.0);
    let moles = vessel.contents.iter().filter(fluoride).map(|p| p.moles.0);
    moles.sum::<f64>() / volume_l
}

/// Whether the solved liquid holds a harmful amount of hydrogen fluoride. The
/// pH decides, not a list of acids: ammonium makes next to none, citric acid
/// makes plenty.
fn holds_hydrogen_fluoride(vessel: &Vessel) -> bool {
    vessel.solution.as_ref().is_some_and(|solved| {
        let share = 1.0 / (1.0 + 10f64.powf(solved.ph - LOG_K_HF));
        dissolved_fluoride(vessel) * share >= FLUORIDE_FLOOR
    })
}

/// The groups of [`GAS_RELEASING_GROUPS`] whose dissolved amount in this
/// vessel is too small to leave solution as a gas.
fn dissolved_groups_below_gas_floor(vessel: &Vessel) -> Vec<ReactiveGroup> {
    let volume_l = vessel.liquid_volume().0;
    GAS_RELEASING_GROUPS
        .iter()
        .filter(|(group, gas)| {
            let Some(coeff) = kerotakis_core::properties::henry_lookup(gas) else {
                return false;
            };
            let k_h = kerotakis_core::properties::henry_at_t(coeff, vessel.temperature.0).value;
            let floor = k_h * volume_l;
            let dissolved: f64 = vessel
                .contents
                .iter()
                .filter(|p| p.phase != kerotakis_core::Phase::Solid)
                .filter(|p| groups(p.species.0.as_str()).contains(group))
                .map(|p| p.moles.0)
                .sum();
            dissolved < floor
        })
        .map(|(group, _)| *group)
        .collect()
}

#[derive(Debug, Clone)]
struct PresentSpecies<'a> {
    key: &'a str,
    location: &'a str,
    groups: &'static [ReactiveGroup],
}

/// Assess all material sharing an exposed area, including incompatibilities
/// whose two reactants came from different vessels or spill deposits.
///
/// `location` is deliberately an opaque stable label: core can pass a spill
/// destination while tests and other clients can use their own identifiers.
/// Findings are deterministic, deduplicated, and retain enough attribution
/// for a precise safety event or notebook entry.
pub fn assess_exposures<'a>(
    exposures: impl IntoIterator<Item = (&'a str, &'a Vessel)>,
) -> Vec<ExposureFinding> {
    let mut present = Vec::new();
    let mut without_hydrogen_fluoride = Vec::new();
    for (location, vessel) in exposures {
        let below_gas_floor = dissolved_groups_below_gas_floor(vessel);
        for portion in &vessel.contents {
            if portion.moles.0 <= 1e-12 {
                continue;
            }
            if portion.phase != kerotakis_core::Phase::Solid
                && groups(portion.species.0.as_str())
                    .iter()
                    .any(|g| below_gas_floor.contains(g))
            {
                continue;
            }
            if is_dissolved_fluoride(&portion.species.0)
                && vessel.liquid_volume().0 > 0.0
                && dissolved_fluoride(vessel) < FLUORIDE_FLOOR
            {
                continue;
            }
            present.push(PresentSpecies {
                key: portion.species.0.as_str(),
                location,
                groups: groups(portion.species.0.as_str()),
            });
        }
        let hydrogen_fluoride = holds_hydrogen_fluoride(vessel);
        if !hydrogen_fluoride {
            without_hydrogen_fluoride.push(location);
        }
        // Acidity is a property of the vessel, not of a species in it.
        //
        // `groups()` recognises an acid by key — `HCl`, `H2SO4` — and the
        // aqueous readback replaces those keys the moment the vessel is
        // solved: hydrochloric acid is booked as `Cl⁻` plus a charge
        // imbalance, and chloride is not an acid. So the bleach-and-acid
        // warning, the one that names chlorine as a chemical weapon, went
        // silent whenever the acid had been in the beaker long enough to be
        // solved. Pour bleach into acid and nothing was said; pour acid
        // into bleach and it warned. A hazard that depends on which bottle
        // you pick up first is not a hazard anyone can learn.
        //
        // The dissociated part only. That is what a STRONG acid leaves
        // behind, which is what this group means — a weak acid holds its
        // protons and is not covered here, exactly as `CH3COOH` is absent
        // from the key list above.
        let titratable = kerotakis_core::displacement::unspent_acidity(vessel);
        let dissociated = (-vessel.solute_charge).max(0.0);
        if titratable > 1e-9 || hydrogen_fluoride {
            // Which group it is, decided by the chemistry rather than by a
            // list: a strong acid is one that has essentially all come
            // apart. Hydrochloric acid reads 1.0 here and vinegar reads
            // about 0.06, so the two are nowhere near the line.
            //
            // The dissociated FRACTION is not the whole test, though, and
            // taking it for the whole test is what put a strong-acid
            // warning on a beaker of copper sulfate. `solute_charge` is a
            // charge imbalance over the solved portions, and a solution
            // whose cation has partly hydrolysed or partly plated out
            // carries one: 0.2 mol/L copper sulfate with iron in it read a
            // 2 mmol deficit, called it wholly dissociated, and warned
            // that "strong acid dissolves this metal" at pH 3.7. So where
            // a solver has actually characterised the solution, the pH has
            // the last word — a strong acid in water is strongly acidic,
            // and if it is not then whatever the ledger is carrying is not
            // a bottle of hydrochloric acid. An uncharacterised vessel
            // keeps the fraction test alone, because the alternative there
            // is silence about a real hazard.
            let strongly_acidic = vessel
                .solution
                .as_ref()
                .is_none_or(|solved| solved.ph <= STRONG_ACID_PH);
            present.push(PresentSpecies {
                key: "H+",
                location,
                groups: if dissociated > 0.5 * titratable && strongly_acidic {
                    &[ReactiveGroup::AcidStrong]
                } else {
                    &[ReactiveGroup::AcidTitratable]
                },
            });
        }
    }

    let mut findings = Vec::new();
    // Preserve the historical screen priority: water-reactive exposure is
    // reported first even if another incompatible pair appears earlier in
    // vessel order.
    for (index, a) in present.iter().enumerate() {
        for b in present.iter().skip(index + 1) {
            let water_reactive =
                if a.key == "water" && b.groups.contains(&ReactiveGroup::WaterReactive) {
                    Some((b, a))
                } else if b.key == "water" && a.groups.contains(&ReactiveGroup::WaterReactive) {
                    Some((a, b))
                } else {
                    None
                };
            if let Some((reactive, water)) = water_reactive {
                // The real-world sentence belongs to the substance, not to
                // the rule: sodium in water was told about quicklime (D9,
                // 2026-12-01 sweep). Metals that make hydrogen get their
                // own sentence; the oxide keeps the slaking one.
                let finding = if reactive.groups.contains(&ReactiveGroup::ActiveMetal) {
                    ExposureFinding {
                        severity: Severity::Caution,
                        rule: WATER_REACTIVE_SLAKING.rule.to_string(),
                        hazard: "this substance reacts violently with water, releasing a large amount of heat".to_string(),
                        real_world: "Reactive metals such as sodium, potassium and calcium react with water to give flammable hydrogen and caustic hydroxide; sodium and potassium release enough heat to ignite the hydrogen, so only a piece the size of a lentil is used, behind a safety screen.".to_string(),
                        species: [reactive.key.to_string(), water.key.to_string()],
                        locations: [reactive.location.to_string(), water.location.to_string()],
                    }
                } else {
                    ExposureFinding {
                        severity: Severity::Caution,
                        rule: WATER_REACTIVE_SLAKING.rule.to_string(),
                        hazard: "this substance reacts violently with water, releasing a large amount of heat".to_string(),
                        real_world: if reactive.key == "CaO" {
"Quicklime (CaO) in water can reach 100 °C and cause severe burns. Always add the solid to the water slowly, never the reverse."
} else {
"Oxides that take up water, such as sodium, barium or phosphorus(V) oxide, can make it boil and spatter, and leave strong lye or acid. Add small portions to much cold water, never water to the oxide, and wear goggles and gloves."
}.to_string(),
                        species: [reactive.key.to_string(), water.key.to_string()],
                        locations: [reactive.location.to_string(), water.location.to_string()],
                    }
                };
                push_unique(&mut findings, finding);
            }
        }
    }

    let ammonia = present
        .iter()
        .any(|p| p.groups.contains(&ReactiveGroup::AmmoniaAmines));
    for (index, a) in present.iter().enumerate() {
        for b in present.iter().skip(index + 1) {
            if frees_ammonia(a, b) || frees_ammonia(b, a) {
                push_unique(
                    &mut findings,
                    ExposureFinding {
                        severity: Severity::Caution,
                        rule: AMMONIUM_BASE.rule.to_string(),
                        hazard: "a strong base drives ammonia gas out of an ammonium salt".to_string(),
                        real_world: "Ammonia stings the eyes and the airways and makes you cough. In a school lab this is done with very small amounts, in a fume hood or by an open window, and the gas is only ever fanned towards the nose.".to_string(),
                        species: [a.key.to_string(), b.key.to_string()],
                        locations: [a.location.to_string(), b.location.to_string()],
                    },
                );
            }
            for inc in INCOMPATIBLE {
                // Ammonia solution holds ammonium too; one finding is enough.
                let bleached_ammonium = |a: &PresentSpecies, b: &PresentSpecies| {
                    inc.rule == BLEACH_AMMONIA
                        && !ammonia
                        && a.groups.contains(&ReactiveGroup::OxidizerHypochlorite)
                        && is_ammonium(b.key)
                };
                // Within one vessel the solved pH says whether a weak acid
                // has made hydrogen fluoride; the final screen reports it.
                if inc.rule == WEAK_ACID_FLUORIDE
                    && a.location == b.location
                    && without_hydrogen_fluoride.contains(&a.location)
                {
                    continue;
                }
                if a.groups.contains(&inc.a) && b.groups.contains(&inc.b)
                    || a.groups.contains(&inc.b) && b.groups.contains(&inc.a)
                    || bleached_ammonium(a, b)
                    || bleached_ammonium(b, a)
                {
                    push_unique(
                        &mut findings,
                        ExposureFinding {
                            severity: inc.severity,
                            rule: inc.rule.to_string(),
                            hazard: inc.hazard.to_string(),
                            real_world: inc.real_world.to_string(),
                            species: [a.key.to_string(), b.key.to_string()],
                            locations: [a.location.to_string(), b.location.to_string()],
                        },
                    );
                }
            }
        }
    }
    findings
}

fn push_unique(findings: &mut Vec<ExposureFinding>, finding: ExposureFinding) {
    // By RULE, not by the sentence the rule says. Two rules that happened to
    // word their hazard identically would have deduplicated to one here, and
    // the one silently dropped would be a safety warning a learner never saw.
    // No two rules share wording today, so this changes nothing now — which
    // is the moment to change it, rather than after the first collision.
    let duplicate = findings.iter().any(|existing| {
        existing.rule == finding.rule
            && ((existing.species == finding.species && existing.locations == finding.locations)
                || (existing.species == [finding.species[1].clone(), finding.species[0].clone()]
                    && existing.locations
                        == [finding.locations[1].clone(), finding.locations[0].clone()]))
    });
    if !duplicate {
        findings.push(finding);
    }
}

const BLEACH_AMMONIA: &str = "bleach-ammonia-chloramine";
/// Ammonium in any bottle: an alkaline bleach frees ammonia from it, and
/// from there on it is the bleach-and-ammonia accident.
fn is_ammonium(key: &str) -> bool {
    key.starts_with("NH4") || key.starts_with("(NH4)")
}

const AMMONIUM_BASE: RuleMetadata = RuleMetadata {
    rule: "ammonium-strong-base-ammonia",
    final_screen: FinalScreen::Exempt(
        "every ammonia solution holds ammonium and hydroxide: only the bottles tell this mixing from a solution at rest",
    ),
};
/// Is this a strong base out of a bottle, not the hydroxide any alkaline
/// solution holds?
fn is_bottled_base(p: &PresentSpecies) -> bool {
    p.groups.contains(&ReactiveGroup::BaseStrong)
        && p.key != "OH-"
        && p.key != kerotakis_core::species::BASE_EQUIVALENTS
}
/// A strong base takes the proton off ammonium and ammonia leaves. One of
/// the two must come out of its bottle; the other may already be dissolved.
fn frees_ammonia(base: &PresentSpecies, salt: &PresentSpecies) -> bool {
    base.groups.contains(&ReactiveGroup::BaseStrong)
        && is_ammonium(salt.key)
        && (is_bottled_base(base) || salt.key != "NH4+")
}

const WEAK_ACID_FLUORIDE: &str = "weak-acid-fluoride-hf";
const HYDROGEN_FLUORIDE_REAL_WORLD: &str = "Hydrofluoric acid can burn the skin without hurting at first, and it poisons the body through the burn. Even a small splash needs medical help at once. Never mix fluorides with acids, not even with weak ones.";

/// The incompatibility matrix. Symmetric; checked both ways.
const INCOMPATIBLE: &[Incompatibility] = &[
    // ── toxic-gas producers ───────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::AmmoniaAmines,
        severity: Severity::Danger,
        rule: "bleach-ammonia-chloramine",
        hazard: "mixing bleach with ammonia makes chloramine, a toxic gas",
        real_world: "People are hospitalised every year from mixing bleach with \
                     ammonia-based household cleaners.",
        final_screen: FinalScreen::Screened,
    },
    // Bleach does not care how strong the acid is, and the commonest
    // version of this accident at home uses vinegar. Same hazard, same
    // words; only the trigger is wider.
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::AcidTitratable,
        severity: Severity::Danger,
        rule: "bleach-weak-acid-chlorine",
        hazard: "mixing bleach with vinegar or another weak acid releases \
                 chlorine, a toxic gas",
        real_world: "Bleach mixed with an acid such as vinegar is one of the \
                     commonest household poisonings there is — both are \
                     ordinary kitchen bottles, which is exactly why people mix \
                     them.",
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::AcidStrong,
        severity: Severity::Danger,
        rule: "bleach-acid-chlorine",
        hazard: "mixing bleach with acid releases chlorine, a toxic gas",
        real_world: "Chlorine gas was used as a chemical weapon; even \
                     small amounts damage lungs.",
        final_screen: FinalScreen::Screened,
    },
    // ── fire / explosion risks ────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::OxidizerStrong,
        b: ReactiveGroup::FlammableLiquid,
        severity: Severity::Danger,
        rule: "oxidizer-flammable-liquid",
        hazard: "a strong oxidizer mixed with a flammable liquid \
                 can ignite or explode",
        real_world: "Strong oxidizers can ignite flammable liquids on contact — \
                     potassium permanganate with glycerol is the classic \
                     demonstration; such mixtures cause laboratory fires.",
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::OxidizerStrong,
        b: ReactiveGroup::FlammableGas,
        severity: Severity::Danger,
        rule: "oxidizer-flammable-gas",
        hazard: "a strong oxidizer in the presence of a flammable gas \
                 creates an explosion risk",
        real_world: "A flammable gas mixed with a strong oxidizer can explode \
                     from a spark, a flame or even bright light — hydrogen with \
                     chlorine is the textbook example.",
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::OxidizerStrong,
        b: ReactiveGroup::ReducingAgent,
        severity: Severity::Danger,
        rule: "oxidizer-reducer",
        hazard: "mixing a strong oxidizer with a reducing agent can \
                 cause a violent, potentially explosive reaction",
        real_world: "Strong oxidizers and reducing agents can react vigorously \
                     and release heat quickly; at scale, such mixtures can \
                     detonate.",
        final_screen: FinalScreen::Screened,
    },
    // Hypochlorite is its own group (its acid and ammonia rules are
    // specific to it), so `oxidizer-reducer` never saw it: bleach with
    // sulfite, thiosulfate, iodide or ascorbic acid was silent. The pair
    // is the ordinary way bleach is quenched, so it is a Caution, not the
    // Danger of the general oxidizer row; the heat is the hazard.
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::ReducingAgent,
        severity: Severity::Caution,
        rule: "hypochlorite-reducer",
        hazard: "mixing bleach with a reducing agent reacts quickly and releases heat",
        real_world: "Bleach is a strong oxidiser: with a reducing agent it \
                     reacts fast and gives off heat, and concentrated \
                     solutions can boil and spatter.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + metal → hydrogen gas ───────────────────────────────
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::ActiveMetal,
        severity: Severity::Caution,
        rule: "acid-metal-hydrogen",
        hazard: "strong acid dissolves this metal, releasing hydrogen \
                 gas which is flammable",
        // The anecdote used to be magnesium ribbon in hydrochloric acid,
        // named as though that were what the beaker held. It was printed
        // over iron in copper sulfate, which is neither reagent, and a
        // learner reading a warning that names two substances not in front
        // of them learns to skip warnings. Neither string can carry the
        // actual pair — both are looked up by their exact English to be
        // translated, so a template would break every locale — so the
        // sentence says what is true of every acid-and-metal pair and
        // gives the school demo as the example it is.
        real_world: "Any metal above hydrogen in the activity series \
                     gives off hydrogen gas in acid; magnesium ribbon in \
                     hydrochloric acid is the school version, where the \
                     gas pops with a lit splint. The gas is genuinely \
                     flammable whichever metal and acid made it.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + carbonate → CO₂ ────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::Carbonate,
        severity: Severity::Caution,
        rule: "acid-carbonate-co2",
        hazard: "strong acid and carbonate fizz vigorously, releasing \
                 carbon dioxide — the mixture can spatter",
        real_world: "Adding acid to a carbonate such as chalk or baking soda \
                     foams over if the vessel is too small. CO₂ displaces air \
                     in enclosed spaces.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + sulfide → H₂S ──────────────────────────────────────
    // The analogue of `acid-carbonate-co2`, but the gas is the hazard
    // rather than the froth: hydrogen sulfide is acutely toxic by
    // inhalation, deadens the sense of smell at harmful concentrations,
    // and is extremely flammable (ILO/WHO ICSC 0165; GHS H220, H330).
    // Danger, as the other toxic-gas row `bleach-acid-chlorine` is.
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::Sulfide,
        severity: Severity::Danger,
        rule: "acid-sulfide-h2s",
        hazard: "strong acid and a sulfide release hydrogen sulfide, \
                 a toxic and flammable gas",
        real_world: "Hydrogen sulfide smells of rotten eggs at low levels, \
                     but at harmful levels it deadens the sense of smell, \
                     so the smell is no warning. It is also highly \
                     flammable.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + fluoride → HF ──────────────────────────────────────
    // The hazard outlives the gas: hydrogen fluoride stays in the liquid as
    // hydrofluoric acid, whose burns can be painless at first and which
    // lowers blood calcium (ILO/WHO ICSC 0283).
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::Fluoride,
        severity: Severity::Danger,
        rule: "acid-fluoride-hf",
        hazard: "strong acid turns a fluoride into hydrogen fluoride, which is toxic and corrosive",
        real_world: HYDROGEN_FLUORIDE_REAL_WORLD,
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::AcidTitratable,
        b: ReactiveGroup::Fluoride,
        severity: Severity::Danger,
        rule: "weak-acid-fluoride-hf",
        hazard:
            "even a weak acid turns a fluoride into hydrogen fluoride, which is toxic and corrosive",
        real_world: HYDROGEN_FLUORIDE_REAL_WORLD,
        final_screen: FinalScreen::Screened,
    },
    // ── water-reactive ────────────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::WaterReactive,
        b: ReactiveGroup::BaseStrong,
        severity: Severity::Caution,
        rule: "water-reactive-base",
        hazard: "this water-reactive substance already reacted with \
                 water; combining with a strong base adds further heat",
        real_world: "Quicklime (CaO) generates enough heat on contact with \
                     water to cause burns; adding a strong base on top is \
                     reckless.",
        final_screen: FinalScreen::Screened,
    },
];

// Final-safety identity is deliberately limited to the reporting aliases
// covered by the frozen production identity controls. Do not equate every
// member of a reactive group: a newly introduced second oxidizer or fuel
// must still warn even when the rule ID was already present.
fn final_species_identity(key: &str) -> &str {
    match key {
        "ClO-" | "HClO" => "NaOCl",
        "MnO4-" => "KMnO4",
        "HF" | "LiF" | "NaF" | "KF" | "NH4F" | "CaF2" => "F-",
        _ => key,
    }
}

fn same_final_finding(before: &ExposureFinding, after: &ExposureFinding) -> bool {
    let matches = |before_index: usize, after_index: usize| {
        let prior_species = before.species[before_index].as_str();
        let final_species = after.species[after_index].as_str();
        // Only the reviewed forward reporting projections are equivalent.
        // Named acids remain distinct, and the partner/location must match.
        let strong_acid_projection = final_species == "H+"
            && is_registry_strong_acid(prior_species)
            && matches!(
                before.rule.as_str(),
                "bleach-acid-chlorine"
                    | "acid-metal-hydrogen"
                    | "acid-carbonate-co2"
                    | "acid-sulfide-h2s"
                    | "acid-fluoride-hf"
            );
        (final_species_identity(prior_species) == final_species_identity(final_species)
            || strong_acid_projection)
            && before.locations[before_index] == after.locations[after_index]
    };
    // Fluoride takes up a strong acid's protons and leaves a weak one; that is
    // still the mixture the strong-acid rule named.
    let one_fluoride_hazard = before.rule == "acid-fluoride-hf" && after.rule == WEAK_ACID_FLUORIDE;
    one_fluoride_hazard && before.locations == after.locations
        || before.rule == after.rule
            && ((matches(0, 0) && matches(1, 1)) || (matches(0, 1) && matches(1, 0)))
}

/// The L0 screen: warns (strongly, precisely) on states whose species carry
/// incompatible reactive groups; the simulation then shows what happens.
///
/// Water-reactive species are also checked against the presence of water
/// in the vessel — this is not a group-vs-group rule but a special case.
pub struct ReactiveGroupScreen;

impl SafetyScreen for ReactiveGroupScreen {
    fn assess_equilibrated(&self, before: &Vessel, after: &Vessel) -> SafetyVerdict {
        if final_screened(LIQUID_NITROGEN_HANDLING.rule)
            && has_liquid_nitrogen(after)
            && !has_liquid_nitrogen(before)
        {
            return liquid_nitrogen_warning();
        }
        let prior = assess_exposures([("vessel", before)]);
        for finding in assess_exposures([("vessel", after)]) {
            // Final coverage is derived from each rule's metadata
            // (`final_screen`), never from a hand-kept list.
            if !final_screened(&finding.rule)
                || prior.iter().any(|old| same_final_finding(old, &finding))
            {
                continue;
            }
            return SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            };
        }
        SafetyVerdict::Allow
    }

    fn assess_settled(&self, before: &Vessel, after: &Vessel, warned: &[&str]) -> SafetyVerdict {
        let told = [WEAK_ACID_FLUORIDE, "acid-fluoride-hf"]
            .iter()
            .any(|rule| warned.contains(rule));
        if told || holds_hydrogen_fluoride(before) || !holds_hydrogen_fluoride(after) {
            return SafetyVerdict::Allow;
        }
        assess_exposures([("vessel", after)])
            .into_iter()
            .find(|finding| finding.rule == WEAK_ACID_FLUORIDE)
            .map_or(SafetyVerdict::Allow, |finding| SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            })
    }

    fn assess(&self, vessel: &Vessel) -> SafetyVerdict {
        if has_liquid_nitrogen(vessel) {
            return liquid_nitrogen_warning();
        }
        if let Some(finding) = assess_exposures([("vessel", vessel)]).into_iter().next() {
            return SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            };
        }
        SafetyVerdict::Allow
    }

    fn assess_pour(&self, before: &Vessel, after: &Vessel) -> SafetyVerdict {
        let present_before = |key: &str| {
            before
                .contents
                .iter()
                .any(|portion| portion.species.0.as_str() == key && portion.moles.0 > 1e-12)
        };
        for finding in assess_exposures([("vessel", after)]) {
            let [a, b] = &finding.species;
            let arrived_together = !present_before(a) && !present_before(b);
            if arrived_together && co_shipped_in_one_bottle(a, b) {
                continue;
            }
            return SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            };
        }
        SafetyVerdict::Allow
    }
}

/// KID-3: do these two species come out of a single reviewed bottle?
///
/// The reactivity matrix asks whether two *reactive groups* are compatible,
/// which is the right question about a mixture someone made and the wrong
/// question about a manufactured reagent. This exception was introduced
/// after a stable pharmacy reagent raised a Danger-level warning merely
/// because two components arrived together. It remains necessary for other
/// reviewed multi-component bottles even though molecular iodine is now
/// correctly outside the strong-oxidiser group.
///
/// The recipes are the authority: if a reviewed `MaterialRecipe` lists both
/// species as components of one bottle, that pairing was reviewed when the
/// recipe was, and it is not something the pour created. Every other pair
/// still warns, and two species poured from two bottles always warn even
/// when some third bottle happens to contain both.
fn co_shipped_in_one_bottle(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    kerotakis_core::material::all().iter().any(|recipe| {
        let has = |key: &str| {
            recipe
                .components
                .iter()
                .any(|component| component.species_id == key)
        };
        has(a) && has(b)
    })
}

#[cfg(test)]
mod tests {
    fn finding(rule: &str, hazard: &str) -> ExposureFinding {
        ExposureFinding {
            severity: Severity::Danger,
            rule: rule.to_string(),
            hazard: hazard.to_string(),
            real_world: "somewhere real".to_string(),
            species: ["A".to_string(), "B".to_string()],
            locations: ["v1".to_string(), "v1".to_string()],
        }
    }

    #[test]
    fn two_rules_wording_a_hazard_the_same_way_both_survive() {
        // The case that used to lose one silently. Deduplicating on the
        // SENTENCE meant a rule whose wording matched another's was dropped,
        // and the thing dropped was a safety warning nobody saw go.
        let mut findings = Vec::new();
        push_unique(
            &mut findings,
            finding("acid-metal-hydrogen", "this gives off a flammable gas"),
        );
        push_unique(
            &mut findings,
            finding("acid-carbonate-co2", "this gives off a flammable gas"),
        );
        assert_eq!(
            findings.len(),
            2,
            "one rule's warning was suppressed by another's wording"
        );
    }

    #[test]
    fn the_same_rule_twice_is_still_one_finding_however_it_is_worded() {
        let mut findings = Vec::new();
        push_unique(
            &mut findings,
            finding("bleach-ammonia-chloramine", "chloramine gas"),
        );
        push_unique(
            &mut findings,
            finding("bleach-ammonia-chloramine", "reworded, same rule"),
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn every_incompatibility_rule_id_is_unique_so_it_can_be_the_key() {
        // Deduplicating by id is only sound while ids identify rules. This
        // is the invariant that makes the line above correct, so it is
        // checked rather than assumed.
        let mut seen = std::collections::BTreeSet::new();
        for rule in INCOMPATIBLE.iter().map(|inc| inc.rule) {
            assert!(
                seen.insert(rule),
                "duplicate incompatibility rule id: {rule}"
            );
        }
        assert!(seen.len() >= 4, "the matrix looks empty: {}", seen.len());
    }

    #[test]
    fn no_two_rules_share_hazard_wording_today() {
        // Not required for correctness any more — it is required for the
        // claim that switching the key changed no behaviour. If this ever
        // fails, the switch is what stopped a warning being lost.
        let mut byword = std::collections::BTreeMap::<&str, Vec<&str>>::new();
        for inc in INCOMPATIBLE {
            byword.entry(inc.hazard).or_default().push(inc.rule);
        }
        let shared: Vec<_> = byword.iter().filter(|(_, rules)| rules.len() > 1).collect();
        assert!(shared.is_empty(), "rules sharing wording: {shared:?}");
    }

    use super::*;
    use kerotakis_core::*;

    fn vessel_with(keys: &[&str]) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "test");
        for k in keys {
            v.deposit(SpeciesId::new(k), Moles(0.1), Phase::Liquid);
        }
        v
    }

    /// Every hazard sentence the matrix can raise has German.
    ///
    /// The other half of `kerotakis-core/tests/i18n_coverage.rs`, which
    /// cannot walk this table: `INCOMPATIBLE` is private to this crate,
    /// so the only place that can enumerate it is a unit test inside it.
    ///
    /// These two strings are the most important prose in the app to not
    /// leave in English — they say what the danger is and why it matters
    /// outside the simulation — and they are looked up by their English
    /// text, so a new row added without German warns a German reader in a
    /// language they may not read. Nothing reports it: `localize_event`
    /// returns the English unchanged, which is indistinguishable from a
    /// sentence somebody chose to leave alone.
    #[test]
    fn every_incompatibility_warns_in_german() {
        let de = kerotakis_core::Locale::parse("de");
        let mut missing: Vec<String> = Vec::new();
        for rule in INCOMPATIBLE {
            if de.lookup(&format!("hazard.{}", rule.hazard)).is_none() {
                missing.push(format!("[hazard] \"{}\"", rule.hazard));
            }
            if de
                .lookup(&format!("real_world.{}", rule.real_world))
                .is_none()
            {
                missing.push(format!("[real_world] \"{}\"", rule.real_world));
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "{} hazard sentence(s) have no German. Add each to \
             crates/kerotakis-core/i18n/de.toml:\n  {}",
            missing.len(),
            missing.join("\n  ")
        );
    }

    /// …and so does every hazard sentence written OUTSIDE the matrix.
    ///
    /// The test above walks `INCOMPATIBLE`, which is the right inventory
    /// for the nine rules that are rows in it and no inventory at all for
    /// the two that are not. `water-reactive-slaking` and
    /// `liquid-nitrogen-handling` are constructed inline, and the blind
    /// spot was exactly the size of the bug: slaking happened to have
    /// German, liquid nitrogen happened not to, and no test could tell
    /// them apart. A German learner met the one Danger-severity rule about
    /// a cryogen as a German `real_world` sentence wrapped around an
    /// English `hazard` clause.
    ///
    /// So this reads the file instead. Every `hazard:` and `real_world:`
    /// literal is a sentence somebody will see, wherever it was written,
    /// and the source is the only inventory that includes the ones nobody
    /// remembered to put in a table.
    #[test]
    fn every_hazard_sentence_in_this_file_has_german() {
        const WHOLE_FILE: &str = include_str!("lib.rs");
        // Stop at this module. Its fixtures say "somewhere real", which is
        // not a sentence anyone reads and not one anybody should translate.
        let source = match WHOLE_FILE.find("\n#[cfg(test)]") {
            Some(cut) => &WHOLE_FILE[..cut],
            None => WHOLE_FILE,
        };
        let de = kerotakis_core::Locale::parse("de");
        let mut missing: Vec<String> = Vec::new();
        let mut found = 0usize;
        for (field, table) in [("hazard:", "hazard"), ("real_world:", "real_world")] {
            let mut rest = source;
            while let Some(at) = rest.find(field) {
                rest = &rest[at + field.len()..];
                let head = rest.trim_start();
                // Only a literal. `hazard: rule.hazard.clone()` forwards
                // a sentence written somewhere else, and somewhere else is
                // where it gets checked.
                if !head.starts_with('"') {
                    continue;
                }
                let body = &head[1..];
                let Some(end) = body.find('"') else { continue };
                let sentence = &body[..end];
                // `.to_string()` is what marks a sentence written HERE.
                // The matrix's own rows are `&'static str` fields and have
                // no such call, which is exactly right: they are covered
                // by the test above, from the table, and counting them
                // twice would only make this one's arithmetic lie about
                // what it is guarding.
                if !body[end + 1..].trim_start().starts_with(".to_string()") {
                    continue;
                }
                found += 1;
                if de.lookup(&format!("{table}.{sentence}")).is_none() {
                    missing.push(format!("[{table}] \"{sentence}\""));
                }
            }
        }
        assert!(
            found >= 4,
            "only {found} hazard sentence(s) found in the source — the shape \
             they are written in must have changed, and this gate is now \
             checking nothing"
        );
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "{} hazard sentence(s) written outside the matrix have no German. \
             Add each to crates/kerotakis-core/i18n/de.toml:\n  {}",
            missing.len(),
            missing.join("\n  ")
        );
    }

    // ── existing tests ────────────────────────────────────────────

    #[test]
    fn bleach_and_ammonia_warns_and_proceeds() {
        let v = vessel_with(&["water", "NaOCl", "NH3"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn { hazard, .. } => assert!(hazard.contains("chloramine")),
            other => panic!("expected Warn, got {other:?}"),
        }
    }

    #[test]
    fn bleach_and_acid_warns() {
        let v = vessel_with(&["NaOCl", "HCl"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn { hazard, .. } => assert!(hazard.contains("chlorine")),
            other => panic!("expected Warn, got {other:?}"),
        }
    }

    #[test]
    fn exposed_material_is_assessed_across_locations_with_precise_sources() {
        let bleach = vessel_with(&["water", "NaOCl"]);
        let acid = vessel_with(&["HCl"]);
        let findings = assess_exposures([("bench", &bleach), ("tray", &acid)]);

        let chlorine = findings
            .iter()
            .find(|finding| finding.hazard.contains("chlorine"))
            .expect("cross-location chlorine hazard");
        assert_eq!(chlorine.severity, Severity::Danger);
        assert_eq!(chlorine.species, ["NaOCl", "HCl"]);
        assert_eq!(chlorine.locations, ["bench", "tray"]);
    }

    #[test]
    fn exposure_findings_round_trip_for_save_and_notebook_evidence() {
        let lime = vessel_with(&["CaO"]);
        let water = vessel_with(&["water"]);
        let finding = assess_exposures([("new spill", &lime), ("old spill", &water)])
            .into_iter()
            .next()
            .expect("water-reactive finding");

        assert_eq!(finding.species, ["CaO", "water"]);
        let encoded = serde_json::to_string(&finding).expect("serialize finding");
        let decoded: ExposureFinding = serde_json::from_str(&encoded).expect("restore finding");
        assert_eq!(decoded, finding);
    }

    #[test]
    fn acid_and_base_is_allowed() {
        let v = vessel_with(&["water", "HCl", "NaOH"]);
        assert_eq!(ReactiveGroupScreen.assess(&v), SafetyVerdict::Allow);
    }

    #[test]
    fn benign_mixtures_pass() {
        let v = vessel_with(&["water", "NaCl", "AgNO3"]);
        assert_eq!(ReactiveGroupScreen.assess(&v), SafetyVerdict::Allow);
    }

    // ── CAP-11 new rules ──────────────────────────────────────────

    #[test]
    fn permanganate_and_ethanol_warns() {
        let v = vessel_with(&["KMnO4", "ethanol"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Danger);
                assert!(hazard.contains("oxidizer"));
            }
            other => panic!("expected Danger, got {other:?}"),
        }
    }

    #[test]
    fn peroxide_and_isopropanol_warns() {
        let v = vessel_with(&["H2O2", "isopropanol"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Danger);
                assert!(hazard.contains("flammable"));
            }
            other => panic!("expected Danger, got {other:?}"),
        }
    }

    #[test]
    fn peroxide_and_hexane_warns() {
        let v = vessel_with(&["H2O2", "hexane"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Danger);
                assert!(hazard.contains("flammable"));
            }
            other => panic!("expected Danger, got {other:?}"),
        }
    }

    #[test]
    fn chlorine_and_hydrogen_warns() {
        let v = vessel_with(&["Cl2", "H2"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Danger);
                assert!(hazard.contains("explosion"));
            }
            other => panic!("expected Danger, got {other:?}"),
        }
    }

    #[test]
    fn oxidizer_and_reducing_agent_warns() {
        let v = vessel_with(&["KMnO4", "Na2SO3"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Danger);
                assert!(hazard.contains("violent"));
            }
            other => panic!("expected Danger, got {other:?}"),
        }
    }

    #[test]
    fn acid_and_metal_warns() {
        let v = vessel_with(&["HCl", "Mg"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Caution);
                assert!(hazard.contains("hydrogen"));
            }
            other => panic!("expected Caution, got {other:?}"),
        }
    }

    #[test]
    fn acid_and_carbonate_warns() {
        let v = vessel_with(&["HCl", "CaCO3"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Caution);
                assert!(hazard.contains("carbonate"));
            }
            other => panic!("expected Caution, got {other:?}"),
        }
    }

    /// Dissolved carbonate at the level room air leaves in water stays in
    /// solution when acidified: no fizz hazard (sweep S7).
    #[test]
    fn acid_in_water_with_trace_dissolved_carbonate_does_not_fizz() {
        let mut v = Vessel::new(VesselId(0), "test");
        v.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
        v.deposit(SpeciesId::new("HCl"), Moles(0.02), Phase::Liquid);
        v.deposit(SpeciesId::new("CO3-2"), Moles(1e-6), Phase::Aqueous);
        if let SafetyVerdict::Warn { rule, .. } = ReactiveGroupScreen.assess(&v) {
            assert_ne!(rule, "acid-carbonate-co2");
        }
    }

    /// Dissolved carbonate above what 50 mL can hold as CO2 at 1 atm still
    /// warns, as does a solid carbonate however small.
    #[test]
    fn acid_with_dissolved_carbonate_above_henry_floor_still_fizzes() {
        let mut v = Vessel::new(VesselId(0), "test");
        v.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
        v.deposit(SpeciesId::new("HCl"), Moles(0.02), Phase::Liquid);
        v.deposit(SpeciesId::new("CO3-2"), Moles(0.01), Phase::Aqueous);
        assert!(matches!(
            ReactiveGroupScreen.assess(&v),
            SafetyVerdict::Warn { ref rule, .. } if rule == "acid-carbonate-co2"
        ));
        let mut solid = Vessel::new(VesselId(1), "test");
        solid.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
        solid.deposit(SpeciesId::new("HCl"), Moles(0.02), Phase::Liquid);
        solid.deposit(SpeciesId::new("CaCO3"), Moles(1e-6), Phase::Solid);
        assert!(matches!(
            ReactiveGroupScreen.assess(&solid),
            SafetyVerdict::Warn { ref rule, .. } if rule == "acid-carbonate-co2"
        ));
    }

    #[test]
    fn acid_and_sulfide_warns_of_hydrogen_sulfide() {
        let v = vessel_with(&["water", "Na2S", "HCl"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity,
                rule,
                hazard,
                ..
            } => {
                assert_eq!(rule, "acid-sulfide-h2s");
                assert_eq!(severity, Severity::Danger);
                assert!(hazard.contains("hydrogen sulfide"));
            }
            other => panic!("expected Danger, got {other:?}"),
        }
        // The booking ion carries the same row as the bottle.
        assert!(groups("HS-").contains(&ReactiveGroup::Sulfide));
    }

    #[test]
    fn sulfide_alone_or_sulfate_with_acid_does_not_raise_h2s() {
        let raised = |keys: &[&str]| {
            assess_exposures([("vessel", &vessel_with(keys))])
                .iter()
                .any(|finding| finding.rule == "acid-sulfide-h2s")
        };
        assert!(!raised(&["water", "Na2S"]), "sulfide alone");
        assert!(
            !raised(&["water", "Na2SO4", "HCl"]),
            "sulfate is not sulfide"
        );
        assert!(raised(&["water", "Na2S", "HCl"]));
    }

    #[test]
    fn a_fluoride_warns_with_any_acid_and_with_nothing_else() {
        let raised = |keys: &[&str]| {
            assess_exposures([("vessel", &vessel_with(keys))])
                .into_iter()
                .any(|f| f.rule == "acid-fluoride-hf" && f.severity == Severity::Danger)
        };
        for salt in ["LiF", "NaF", "KF", "NH4F", "CaF2", "F-", "HF"] {
            assert!(raised(&["water", salt, "HCl"]), "{salt}");
            assert!(!raised(&["water", salt, "NaOH"]), "{salt}");
        }
        assert!(!raised(&["water", "NaCl", "HCl"]));
    }

    #[test]
    fn hydrofluoric_acid_is_toxic_and_corrosive() {
        let (labels, assessed) = hazard_assessment("HF");
        assert!(assessed);
        assert_eq!(labels, ["toxic", "corrosive"]);
    }

    /// D9 (2026-12-01 sweep): sodium in water is told about sodium, and
    /// quicklime keeps its own sentence.
    #[test]
    fn water_reactive_real_world_text_names_the_substance() {
        let real_world = |keys: &[&str]| {
            assess_exposures([("vessel", &vessel_with(keys))])
                .into_iter()
                .find(|finding| finding.rule == WATER_REACTIVE_SLAKING.rule)
                .map(|finding| finding.real_world)
                .unwrap()
        };
        let sodium = real_world(&["Na", "water"]);
        assert!(
            sodium.contains("sodium") && !sodium.contains("Quicklime"),
            "{sodium}"
        );
        let lime = real_world(&["CaO", "water"]);
        assert!(lime.contains("Quicklime"), "{lime}");
    }

    #[test]
    fn quicklime_and_water_warns() {
        let v = vessel_with(&["CaO", "water"]);
        match ReactiveGroupScreen.assess(&v) {
            SafetyVerdict::Warn {
                severity, hazard, ..
            } => {
                assert_eq!(severity, Severity::Caution);
                assert!(hazard.contains("water"));
            }
            other => panic!("expected Caution, got {other:?}"),
        }
    }

    #[test]
    fn all_inert_species_allow() {
        let v = vessel_with(&["water", "NaCl", "KCl", "CaCl2", "phenolphthalein", "N2"]);
        assert_eq!(ReactiveGroupScreen.assess(&v), SafetyVerdict::Allow);
    }

    #[test]
    fn liquid_nitrogen_has_separate_handling_hazards_and_warns() {
        assert!(groups("liquid_nitrogen").is_empty());
        let (labels, assessed) = hazard_assessment("liquid_nitrogen");
        assert!(assessed);
        assert_eq!(labels, vec!["cryogen", "asphyxiant"]);
        let v = vessel_with(&["liquid_nitrogen"]);
        assert!(matches!(
            ReactiveGroupScreen.assess(&v),
            SafetyVerdict::Warn { rule, .. } if rule == "liquid-nitrogen-handling"
        ));
    }

    #[test]
    fn liquid_nitrogen_warning_precedes_bench_mutation_events() {
        use kerotakis_core::{
            Bench, CuratedEquilibrator, Event, MixingEquilibrator, Moles, Operator,
            PhaseRouteEquilibrator, SolverStack, SpeciesId, VesselId,
        };

        let mut bench = Bench::new();
        let mut solvers = SolverStack::new(vec![
            Box::new(MixingEquilibrator),
            Box::new(CuratedEquilibrator),
            Box::new(PhaseRouteEquilibrator),
        ]);
        let events = bench
            .step_with(
                Operator::Add {
                    vessel: VesselId(0),
                    species: SpeciesId::new("liquid_nitrogen"),
                    moles: Moles(1.0),
                    at: None,
                },
                &mut solvers,
                &ReactiveGroupScreen,
            )
            .expect("virtual cryogen addition proceeds after warning");

        assert!(matches!(
            events.first(),
            Some(Event::HazardWarning { rule, .. }) if rule == "liquid-nitrogen-handling"
        ));
        assert!(bench
            .vessel(VesselId(0))
            .unwrap()
            .contents
            .iter()
            .any(|portion| portion.species.0 == "liquid_nitrogen" && portion.moles.0 > 0.0));
    }

    #[test]
    fn every_emitted_rule_has_final_screen_metadata() {
        // Enumerate rule ids written in the non-test source rather than
        // trusting a list: a new `rule: "..."` without metadata fails here.
        const WHOLE_FILE: &str = include_str!("lib.rs");
        let source = &WHOLE_FILE[..WHOLE_FILE.find("\n#[cfg(test)]").unwrap()];
        let metadata = rule_metadata();
        let mut ids: Vec<&str> = metadata.iter().map(|meta| meta.rule).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len(), "duplicate rule metadata: {ids:?}");
        let mut emitted = Vec::new();
        let mut rest = source;
        while let Some(at) = rest.find("rule: \"") {
            rest = &rest[at + "rule: \"".len()..];
            let end = rest.find('"').unwrap();
            emitted.push(&rest[..end]);
        }
        assert!(emitted.len() >= 11, "rule literals not found: {emitted:?}");
        for rule in &emitted {
            assert!(
                metadata.iter().any(|meta| meta.rule == *rule),
                "rule {rule} has no final-screen metadata"
            );
        }
        for meta in &metadata {
            assert!(
                emitted.contains(&meta.rule),
                "metadata for unknown rule {}",
                meta.rule
            );
            if let FinalScreen::Exempt(reason) = meta.final_screen {
                assert!(
                    !reason.trim().is_empty(),
                    "{} exempt without reason",
                    meta.rule
                );
            }
        }
        // The rule the old hand-written whitelist forgot.
        assert!(final_screened("liquid-nitrogen-handling"));
        assert!(!final_screened("no-such-rule"));
    }

    #[test]
    fn final_screen_warns_on_newly_present_liquid_nitrogen_only() {
        let empty = vessel_with(&["water"]);
        let cryogen = vessel_with(&["water", "liquid_nitrogen"]);
        assert!(matches!(
            ReactiveGroupScreen.assess_equilibrated(&empty, &cryogen),
            SafetyVerdict::Warn { rule, .. } if rule == "liquid-nitrogen-handling"
        ));
        // Already present before equilibration: warned prospectively, not again.
        assert_eq!(
            ReactiveGroupScreen.assess_equilibrated(&cryogen, &cryogen.clone()),
            SafetyVerdict::Allow
        );
        // Boiled off entirely: nothing to warn about.
        assert_eq!(
            ReactiveGroupScreen.assess_equilibrated(&cryogen, &empty),
            SafetyVerdict::Allow
        );
    }

    // ── BRD-012.S02: the barium gate ──────────────────────────────

    #[test]
    fn soluble_barium_is_labelled_toxic_and_barite_is_not() {
        for key in ["BaCl2", "Ba(OH)2", "Ba+2"] {
            let (labels, assessed) = hazard_assessment(key);
            assert!(assessed, "{key} must carry a safety row");
            assert!(
                labels.contains(&"toxic"),
                "{key} must show as toxic on every shelf that shows hazards, got {labels:?}"
            );
        }
        // The precipitate is the form that is swallowed for a radiograph.
        let (labels, assessed) = hazard_assessment("BaSO4");
        assert!(assessed, "barite must still be assessed, not unknown");
        assert!(
            !labels.contains(&"toxic"),
            "the insoluble sulfate is not the toxic form: {labels:?}"
        );
    }

    #[test]
    fn barium_hydroxide_is_a_strong_base_as_well() {
        let (labels, _) = hazard_assessment("Ba(OH)2");
        assert!(labels.contains(&"corrosive"), "{labels:?}");
        assert!(labels.contains(&"toxic"), "{labels:?}");
    }

    /// The GUI-080 safety-audit mission recognises hazards by these rule
    /// ids (`outcomeMission.ts`), and they cross the locale boundary
    /// untranslated. Renaming one silently breaks a shipped mission
    /// contract — this test is the tripwire.
    #[test]
    fn rule_ids_are_stable_contract_surface() {
        let cases: &[(&[&str], &str)] = &[
            (&["NaOCl", "NH3"], "bleach-ammonia-chloramine"),
            (&["NaOCl", "NH4NO3"], "bleach-ammonia-chloramine"),
            (&["(NH4)2SO4", "ClO-"], "bleach-ammonia-chloramine"),
            (&["NaOH", "NH4Cl"], "ammonium-strong-base-ammonia"),
            (&["Ca(OH)2", "NH4+"], "ammonium-strong-base-ammonia"),
            (&["(NH4)2SO4", "OH-"], "ammonium-strong-base-ammonia"),
            (&["NaOCl", "HCl"], "bleach-acid-chlorine"),
            (&["KMnO4", "ethanol"], "oxidizer-flammable-liquid"),
            (&["HCl", "Mg"], "acid-metal-hydrogen"),
            (&["HCl", "CaCO3"], "acid-carbonate-co2"),
            (&["HCl", "Na2S"], "acid-sulfide-h2s"),
            (&["HCl", "NaF"], "acid-fluoride-hf"),
            (&["CaO", "water"], "water-reactive-slaking"),
        ];
        for (keys, expected) in cases {
            match ReactiveGroupScreen.assess(&vessel_with(keys)) {
                SafetyVerdict::Warn { rule, .. } => {
                    assert_eq!(rule, *expected, "for {keys:?}");
                }
                other => panic!("expected a warning for {keys:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn iron_iii_chloride_is_not_silently_harmless() {
        let (labels, assessed) = hazard_assessment("FeCl3");
        assert!(assessed);
        assert!(labels.contains(&"irritant"), "{labels:?}");
    }

    #[test]
    fn sodium_sulfide_and_its_booking_ion_are_screened() {
        assert!(COVERED_KEYS.contains(&"Na2S"));
        assert!(COVERED_KEYS.contains(&"HS-"));
        let (labels, assessed) = hazard_assessment("Na2S");
        assert!(assessed);
        for label in ["corrosive", "reducing_agent", "toxic"] {
            assert!(labels.contains(&label), "{labels:?}");
        }
        assert!(groups("HS-").contains(&ReactiveGroup::ReducingAgent));
        assert!(!groups("HS-").contains(&ReactiveGroup::BaseStrong));
        for key in ["S-2", "H2S(aq)"] {
            assert!(COVERED_KEYS.contains(&key));
            assert!(groups(key).contains(&ReactiveGroup::Sulfide), "{key}");
            assert!(!groups(key).contains(&ReactiveGroup::FlammableGas), "{key}");
        }
    }

    #[test]
    fn cuprite_has_explicit_matrix_coverage_without_false_soluble_or_metal_groups() {
        assert!(COVERED_KEYS.contains(&"Cu2O"));
        let row = groups("Cu2O");
        assert!(!row.contains(&ReactiveGroup::ToxicSoluble));
        assert!(!row.contains(&ReactiveGroup::ActiveMetal));
        // An empty compatibility row is a documented model gap, not a
        // general handling-safety or complete GHS assessment.
    }

    #[test]
    fn totality_of_covered_keys() {
        let registry_keys: std::collections::HashSet<&str> = kerotakis_core::species::registry()
            .iter()
            .map(|s| s.key)
            .collect();
        let safety_keys: std::collections::HashSet<&str> = COVERED_KEYS.iter().copied().collect();

        let missing: Vec<&&str> = registry_keys.difference(&safety_keys).collect();
        assert!(
            missing.is_empty(),
            "registry species without safety row: {missing:?}"
        );

        let extra: Vec<&&str> = safety_keys.difference(&registry_keys).collect();
        assert!(
            extra.is_empty(),
            "safety rows for species not in registry: {extra:?}"
        );
    }

    // ── real_world names only what the rule guarantees ───────────────

    /// The reason sentence must not name a reagent the beaker may not hold.
    ///
    /// `oxidizer-reducer` used to say "Permanganate and sulfite solutions
    /// react vigorously" over hydrogen peroxide and sodium sulfite, or
    /// chlorine water and thiosulfate — a warning about two substances not
    /// on the bench. The sentences are looked up by their exact English to
    /// be translated, so they cannot carry the actual pair; each says what
    /// is true of the whole group pair and names a substance only as an
    /// example ("such as", "the classic demonstration", "the textbook
    /// example", "the school version") or when the rule's group holds
    /// nothing else (bleach for hypochlorite rows, quicklime for the
    /// water-reactive row, whose only member is CaO).
    #[test]
    fn real_world_names_substances_only_as_examples_or_when_guaranteed() {
        const NAMED: &[&str] = &[
            "permanganate",
            "sulfite",
            "thiosulfate",
            "glycerol",
            "ethanol",
            "hydrogen and",
            "chlorine mixtures",
            "vinegar",
            "chalk",
            "baking soda",
            "caustic soda",
            "magnesium",
            "hydrochloric",
            "peroxide",
            "ammonia",
        ];
        const EXAMPLE: &[&str] = &[
            "such as",
            "classic demonstration",
            "textbook example",
            "school version",
            "ammonia-based",
        ];
        for inc in INCOMPATIBLE {
            let text = inc.real_world.to_lowercase();
            let framed = EXAMPLE.iter().any(|marker| text.contains(marker));
            for name in NAMED {
                assert!(
                    !text.contains(name) || framed,
                    "rule {} names \"{name}\" as though it were present: {}",
                    inc.rule,
                    inc.real_world
                );
            }
        }
        // Guaranteed-name rows: the group really is that one substance.
        assert!(groups("CaO").contains(&ReactiveGroup::WaterReactive));
        for key in ["NaOCl", "ClO-", "HClO"] {
            assert!(groups(key).contains(&ReactiveGroup::OxidizerHypochlorite));
        }
    }

    fn real_world_of(keys: &[&str]) -> Option<(String, String)> {
        match ReactiveGroupScreen.assess(&vessel_with(keys)) {
            SafetyVerdict::Warn {
                rule, real_world, ..
            } => Some((rule, real_world)),
            _ => None,
        }
    }

    /// The reported case: hypochlorous acid and sodium sulfite. Whatever
    /// fires, it must not talk about permanganate.
    #[test]
    fn hypochlorous_acid_and_sodium_sulfite_do_not_mention_permanganate() {
        if let Some((rule, real_world)) = real_world_of(&["water", "HClO", "Na2SO3"]) {
            assert!(
                !real_world.to_lowercase().contains("permanganate"),
                "{rule} names permanganate over HClO + Na2SO3: {real_world}"
            );
        }
    }

    #[test]
    fn oxidizer_reducer_without_permanganate_or_sulfite_names_neither() {
        for pair in [
            ["H2O2", "Na2SO3"],
            ["Cl2", "Na2S2O3"],
            ["H2O2", "KI"],
            ["KIO3", "ascorbic_acid"],
        ] {
            let (rule, real_world) = real_world_of(&pair).expect("oxidizer-reducer warns");
            assert_eq!(rule, "oxidizer-reducer", "{pair:?}");
            let lower = real_world.to_lowercase();
            assert!(!lower.contains("permanganate"), "{pair:?}: {real_world}");
            assert!(!lower.contains("sulfite"), "{pair:?}: {real_world}");
        }
    }

    /// Hypochlorite is classed apart from `OxidizerStrong`, so it needs its
    /// own reducer row. Every hypochlorite key against every kind of
    /// reducing agent warns under it, and the sentence names no reducer.
    #[test]
    fn hypochlorite_and_reducing_agents_warn() {
        for oxidant in ["NaOCl", "ClO-", "HClO"] {
            for reducer in ["Na2SO3", "Na2S2O3", "KI", "ascorbic_acid"] {
                let v = vessel_with(&["water", oxidant, reducer]);
                let finding = assess_exposures([("vessel", &v)])
                    .into_iter()
                    .find(|f| f.rule == "hypochlorite-reducer")
                    .unwrap_or_else(|| panic!("{oxidant} + {reducer} warns"));
                assert_eq!(finding.severity, Severity::Caution, "{oxidant} + {reducer}");
                let lower = finding.real_world.to_lowercase();
                for absent in [
                    "sulfite",
                    "thiosulfate",
                    "iodide",
                    "ascorbic",
                    "permanganate",
                ] {
                    assert!(!lower.contains(absent), "{oxidant} + {reducer}: {lower}");
                }
            }
        }
        // Alone with the reducer, the first verdict is this rule.
        let (rule, _) = real_world_of(&["water", "NaOCl", "Na2SO3"]).expect("warns");
        assert_eq!(rule, "hypochlorite-reducer");
    }

    /// Negative control: bleach with a spectator salt raises no reducer rule.
    #[test]
    fn hypochlorite_without_a_reducer_does_not_warn_as_reducer() {
        for keys in [["water", "NaOCl", "NaCl"], ["water", "HClO", "Na2SO4"]] {
            let v = vessel_with(&keys);
            assert!(
                assess_exposures([("vessel", &v)])
                    .iter()
                    .all(|f| f.rule != "hypochlorite-reducer"),
                "{keys:?}"
            );
        }
    }

    /// Positive control: the real permanganate + sulfite pair still warns
    /// under the same rule, with the generic sentence.
    #[test]
    fn permanganate_and_sulfite_still_warn_as_oxidizer_reducer() {
        let (rule, real_world) =
            real_world_of(&["KMnO4", "Na2SO3"]).expect("oxidizer-reducer warns");
        assert_eq!(rule, "oxidizer-reducer");
        assert!(real_world.contains("reducing agents"), "{real_world}");
    }

    #[test]
    fn every_solid_carbonate_of_the_shelf_fizzes_with_acid() {
        let shelf = kerotakis_core::species::all_species();
        let solids = |held: bool| {
            shelf
                .iter()
                .filter(|d| d.standard_phase == kerotakis_core::species::Phase::Solid)
                // Malachite has its formula written as a sum, its key not.
                .filter(move |d| (d.formula.contains("CO3") || d.key.contains("CO3")) == held)
        };
        let silent: Vec<_> = solids(true)
            .filter(|d| !groups(d.key).contains(&ReactiveGroup::Carbonate))
            .map(|d| d.key)
            .collect();
        assert!(silent.is_empty(), "{silent:?}");
        for key in ["CaMg(CO3)2", "K2CO3", "FeCO3"] {
            assert!(groups(key).contains(&ReactiveGroup::Carbonate), "{key}");
        }
        // An oxalate or a formate is no carbonate.
        let wrong: Vec<_> = solids(false)
            .filter(|d| groups(d.key).contains(&ReactiveGroup::Carbonate))
            .map(|d| (d.key, d.formula))
            .collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
