//! Registry-key to reactive-group lookup table and totality coverage inventory.

use crate::ReactiveGroup;

/// Registry-key → reactive groups. Assignment is total over the registry;
/// the CI totality test (`tests/totality.rs`) fails if a species is added
/// without a row here. Inert species (solvents, spectator ions, salts,
/// indicators) get `&[]`.
///
/// Provenance: each assignment follows from the species' chemical identity
/// and the published NOAA reactive-group definitions. Acids dissociate
/// completely ⇒ AcidStrong; metals above hydrogen in the activity series
/// ⇒ ActiveMetal; etc. No database exports are used.
pub(crate) fn groups_for_key(species_key: &str) -> &'static [ReactiveGroup] {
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
pub(crate) fn is_solid_carbonate(species_key: &str) -> bool {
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
