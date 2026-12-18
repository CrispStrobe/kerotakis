//! Bounded paper-substrate observations for classroom spot tests, strips,
//! capillary wicks, radial flow, ink charring and paper-towel cells.
//!
//! These are geometry/observation models, not a pore-scale transport solver:
//! the chemistry stays in the ordinary vessel inventory (and in the aqueous
//! solver), while this module turns recognised combinations on a declared
//! paper device into what a learner sees on the paper. A paper device is a
//! new vessel kind (`new paper_sheet`, `new filter_paper_strip`, ...).

use crate::phrase::Phrase;
use crate::species::Phase;
use crate::vessel::Vessel;

pub const PAPER_KINDS: &[&str] = &[
    "paper_sheet",
    "folded_paper",
    "perforated_paper",
    "filter_paper",
    "filter_paper_strip",
    "writing_paper_strip",
    "paper_towel",
];

pub fn is_paper(vessel: &Vessel) -> bool {
    PAPER_KINDS.contains(&vessel.label.as_str())
}

fn moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

fn any_moles(vessel: &Vessel, predicate: impl Fn(&str) -> bool) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| predicate(&p.species.0))
        .map(|p| p.moles.0)
        .sum()
}

fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-9
}

fn has_ferro(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "K4Fe(CN)6" | "Fe(CN)6-4" | "HFe(CN)6-3" | "H2Fe(CN)6-2" | "Na4Fe(CN)6"
        ) || k.contains("Fe(CN)6")
    }) > 1e-9
        || vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && (p.species.0 == "Prussian_blue" || p.species.0.contains("Cu2Fe(CN)6"))
        })
}

fn has_ferri(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(k, "K3Fe(CN)6" | "Fe(CN)6-3" | "Na3Fe(CN)6")
    }) > 1e-9
}

fn has_iron(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        !is_iron_metal_key(k) && is_dissolved_iron_key(k)
    }) > 1e-9
        || vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && p.species.0 == "Prussian_blue"
        })
}

fn has_dissolved_copper(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k != "Cu" && (k.starts_with("Cu+") || k.starts_with("Cu(") || k.starts_with("CuSO4"))
    }) > 1e-9
}

fn has_copper(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k == "Cu"
            || k.starts_with("Cu+")
            || k.starts_with("Cu(")
            || k.starts_with("CuSO4")
            || k == "Cu(OH)2"
            || k == "CuO"
    }) > 1e-9
}

fn is_iron_metal_key(k: &str) -> bool {
    k == "Fe"
}

fn is_dissolved_iron_key(k: &str) -> bool {
    !k.contains("Fe(CN)6")
        && (k.starts_with("Fe+")
            || k.starts_with("Fe(")
            || k.contains("FeSO4")
            || k.contains("NH4Fe")
            || k.starts_with("FeOH")
            || k == "Fe(OH)3")
}

fn has_carbonate(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "CO3-2" | "HCO3-" | "CO2(aq)"
        )
    }) > 1e-9
}

fn has_salt(vessel: &Vessel) -> bool {
    moles(vessel, "NaCl") > 1e-4
}

fn has_sugar(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(k, "sucrose" | "glucose" | "fructose" | "table_sugar")
    }) > 1e-6
}

fn has_citrate(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k.contains("Citrate") || k == "citric_acid" || k == "C6H5O7-3"
    }) > 1e-9
}

fn has_acid_ink(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(k, "CH3COOH" | "acetic_acid" | "HCH3COO" | "CH3COO-")
    }) > 1e-9
}

fn has_organic_ink(vessel: &Vessel) -> bool {
    has_acid_ink(vessel)
        || any_moles(vessel, |k| {
            matches!(
                k,
                "citric_acid" | "malic_acid" | "lactic_acid" | "glucose" | "fructose" | "sucrose"
            )
        }) > 1e-6
}

fn has_blue_solid(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && (p.species.0 == "Prussian_blue" || p.species.0.contains("Prussian_blue"))
    })
}

fn has_brown_solid(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && p.species.0.contains("Cu2Fe(CN)6")
    })
}

fn has_char(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.species.0 == "C" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    })
}

fn has_dye(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "betanin" | "curcumin" | "indigo_carmine" | "anthocyanin" | "black_ink"
        )
    }) > 1e-9
}

fn heated(vessel: &Vessel) -> bool {
    vessel.temperature.0 > 340.0 || !has_liquid(vessel)
}

pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    if !is_paper(vessel) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let liquid = has_liquid(vessel);
    let blue = has_blue_solid(vessel);
    let brown = has_brown_solid(vessel);
    let iron = has_iron(vessel);
    let copper = has_copper(vessel);
    let dissolved_copper = has_dissolved_copper(vessel);
    let ferro = has_ferro(vessel) || has_ferri(vessel);
    let carbonate = has_carbonate(vessel);
    let salt = has_salt(vessel);
    let sugar = has_sugar(vessel);
    let dye = has_dye(vessel);
    let char = has_char(vessel);
    let label = vessel.label.as_str();
    let litmus_dye = moles(vessel, "litmus") > 1e-9;
    let anthocyanin_dye = moles(vessel, "anthocyanin") > 1e-9;
    let paper_ph = vessel
        .solution
        .as_ref()
        .map(|solution| solution.ph)
        .filter(|ph| ph.is_finite());
    let _ = &anthocyanin_dye;
    if label != "paper_towel" {
        if litmus_dye {
            if let Some(ph) = paper_ph {
                if ph <= 5.0 {
                    out.push(Phrase::bare(
                        "look.litmus-paper-red",
                        "the moist blue litmus paper turns red in the acidic solution",
                    ));
                } else if ph >= 7.5 {
                    out.push(Phrase::bare(
                        "look.litmus-paper-blue",
                        "the moist red litmus paper turns blue in the alkaline solution",
                    ));
                } else {
                    out.push(Phrase::bare(
                        "look.litmus-paper-neutral",
                        "the moist litmus paper stays purple-blue in the neutral solution",
                    ));
                }
            } else if !liquid {
                out.push(Phrase::bare(
                    "look.litmus-paper-dry",
                    "the dried litmus-impregnated test paper is ready for dipping or moistening",
                ));
            }
        }
        if anthocyanin_dye {
            if let Some(ph) = paper_ph {
                let (key, text) = if ph < 3.0 {
                    (
                        "look.anthocyanin-paper-red",
                        "the anthocyanin-impregnated paper turns red in the acidic solution",
                    )
                } else if ph < 5.5 {
                    (
                        "look.anthocyanin-paper-red-violet",
                        "the anthocyanin-impregnated paper turns red-violet in the acidic solution",
                    )
                } else if ph < 7.5 {
                    (
                        "look.anthocyanin-paper-purple",
                        "the anthocyanin-impregnated paper turns purple near neutral pH",
                    )
                } else if ph < 9.5 {
                    (
                        "look.anthocyanin-paper-blue-green",
                        "the anthocyanin-impregnated paper turns blue-green in the alkaline solution",
                    )
                } else {
                    (
                        "look.anthocyanin-paper-yellow-green",
                        "the anthocyanin-impregnated paper turns yellow-green in the strongly alkaline solution",
                    )
                };
                out.push(Phrase::bare(key, text));
            } else if !liquid {
                out.push(Phrase::bare(
                    "look.anthocyanin-paper-dry",
                    "the dried anthocyanin-impregnated test paper is ready for dipping or moistening",
                ));
            }
        }
    }

    if label == "paper_towel" {
        let ferrous_hydroxide = vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "Fe(OH)2" && p.moles.0 > crate::OBSERVABLE_MOLES);
        let ferric_hydroxide = vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "Fe(OH)3" && p.moles.0 > crate::OBSERVABLE_MOLES);
        if ferric_hydroxide {
            out.push(Phrase::bare(
                "look.paper-cell-ferric-brown",
                "the damp paper towel spot turns brown with iron(III) hydroxide",
            ));
        } else if ferrous_hydroxide {
            out.push(Phrase::bare(
                "look.paper-cell-ferrous-green",
                "the damp paper towel turns greenish where iron(II) hydroxide forms at the iron contact",
            ));
        }
        if dissolved_copper && ferro {
            out.push(Phrase::bare(
                "look.paper-cell-copper-imprint",
                "a greenish imprint of dissolved copper appears under the copper contact and turns brownish-red where hexacyanoferrate solution reaches it",
            ));
        } else if dissolved_copper && liquid {
            out.push(Phrase::bare(
                "look.paper-cell-copper",
                "a greenish copper imprint develops on the damp paper towel around the positive contact",
            ));
        }
        if iron && !dissolved_copper && ferro {
            out.push(Phrase::bare(
                "look.paper-cell-iron-imprint",
                "the iron dissolved at the positive pole gives a blue hexacyanoferrate colour on the paper towel",
            ));
        } else if iron && !dissolved_copper && liquid {
            out.push(Phrase::bare(
                "look.paper-cell-iron",
                "a pale imprint develops on the damp paper towel around the iron positive pole",
            ));
        }
        let litmus = moles(vessel, "litmus") > 1e-9;
        let alkaline = vessel
            .solution
            .as_ref()
            .is_some_and(|solution| solution.ph >= 8.5);
        if litmus && alkaline {
            out.push(Phrase::bare(
                "look.paper-cell-litmus-blue",
                "the red litmus solution turns faint blue on the marked negative-pole spot, showing an alkaline substance formed there",
            ));
        } else if litmus && cupric_or_iron_present(dissolved_copper, iron) {
            out.push(Phrase::bare(
                "look.paper-cell-litmus-red",
                "the litmus stays red away from the negative pole",
            ));
        }
        return out;
    }

    match label {
        "folded_paper" => {
            if iron && ferro {
                out.push(Phrase::bare(
                    "look.paper-folded-mirror",
                    "opening the pressed folded sheet shows a mirror-inverted Berlin blue copy of the drawing",
                ));
            } else if liquid {
                out.push(Phrase::bare(
                    "look.paper-folded-damp",
                    "the folded sheet is damp where the two solutions met across the fold",
                ));
            }
        }
        "perforated_paper" => {
            if dye && liquid {
                out.push(Phrase::bare(
                    "look.paper-holes-radial",
                    "the cut diamond holes alter the pattern of the dye as water spreads radially across the paper",
                ));
            } else if liquid {
                out.push(Phrase::bare(
                    "look.paper-holes-spread",
                    "water spreads radially through the perforated paper, following the cut pattern",
                ));
            }
        }
        "filter_paper" => {
            if liquid && !dye && !iron && !copper && !carbonate {
                out.push(Phrase::bare(
                    "look.filter-paper-fast",
                    "water runs quickly through the filter paper",
                ));
            }
        }
        "paper_sheet" => {
            if liquid && !dye && !iron && !copper && !carbonate && !sugar {
                out.push(Phrase::bare(
                    "look.writing-paper-holds",
                    "the writing paper holds the water back and only softens where it is wet",
                ));
            }
        }
        "filter_paper_strip" | "writing_paper_strip" => {
            if label == "writing_paper_strip" && liquid && !dye {
                out.push(Phrase::bare(
                    "look.writing-strip-softens",
                    "the writing-paper strip only softens where it is dipped into the water and holds the water back",
                ));
            }
            if label == "filter_paper_strip" && liquid && !dye && !iron && !copper {
                out.push(Phrase::bare(
                    "look.filter-strip-climbs",
                    "water climbs the filter-paper strip and wets it well above the dipped part",
                ));
            }
            if iron && copper && ferro {
                out.push(Phrase::bare(
                    "look.paper-strip-separated-spots",
                    "the copper salt climbs farther than the iron salt on the filter-paper strip; pressing hexacyanoferrate paper reveals separate reddish copper and dark iron spots",
                ));
            } else if iron && copper && !ferro {
                out.push(Phrase::bare(
                    "look.paper-strip-climb-order",
                    "the copper salt climbs farther than the iron salt on the filter-paper strip",
                ));
            }
        }
        _ => {}
    }

    // Spot-test and ink observations shared by sheets and strips.
    if carbonate && iron && ferro && (blue || salt) {
        if salt {
            out.push(Phrase::bare(
                "look.paper-jagged-ring",
                "a deep-blue jagged ring forms away from the centre while carbonate prevents the blue from forming in the centre",
            ));
        } else {
            out.push(Phrase::bare(
                "look.paper-carbonate-clears",
                "the blue writing disappears when dabbed with sodium carbonate solution",
            ));
        }
    } else if iron && copper && ferro {
        out.push(Phrase::bare(
            "look.paper-mixed-stain",
            "the mixture gives a dark stain on the paper with a brownish edge after a short delay",
        ));
    } else if blue {
        if iron || copper || ferro {
            out.push(Phrase::bare(
                "look.paper-berlin-blue-spot",
                "a deep Berlin blue spot forms where the drops meet on the paper",
            ));
        }
    } else if brown {
        out.push(Phrase::bare(
            "look.paper-copper-brown-spot",
            "a reddish-brown copper hexacyanoferrate spot appears on the paper",
        ));
    } else if copper && ferro {
        out.push(Phrase::bare(
            "look.paper-copper-brown-test",
            "the copper salt gives a reddish-brown spot on the hexacyanoferrate test paper",
        ));
    }

    if iron && ferro && carbonate && !blue && !has_citrate(vessel) && !salt {
        out.push(Phrase::bare(
            "look.paper-carbonate-removes-blue",
            "the blue writing disappears when dabbed with sodium carbonate solution",
        ));
    }
    // Carbonate + citrate after Berlin blue: carbonate removes the blue and
    // citric acid does not restore it.
    if iron && ferro && carbonate && has_citrate(vessel) && !blue {
        out.push(Phrase::bare(
            "look.paper-blue-not-restored",
            "the blue writing disappears when dabbed with sodium carbonate and the citric acid leaves only a pale yellow spot, not a restored blue message",
        ));
    }

    // Invisible iron-salt ink on paper.
    if paper_sheet_like(label)
        && iron
        && !ferro
        && !blue
        && !copper
        && !liquid
        && !has_organic_ink(vessel)
    {
        out.push(Phrase::bare(
            "look.paper-invisible-iron-ink",
            "the dried iron-salt writing is invisible on paper and can be developed later with hexacyanoferrate solution",
        ));
    }

    // Test strips soaked in ferrocyanide and dried.
    if matches!(label, "filter_paper_strip" | "paper_sheet")
        && ferro
        && !iron
        && !copper
        && !liquid
        && !dye
    {
        out.push(Phrase::bare(
            "look.paper-test-strips-ready",
            "dried hexacyanoferrate-impregnated test strips are ready for later spot tests",
        ));
    }

    // Organic ink charring by heat.
    if has_organic_ink(vessel) && heated(vessel) {
        if has_acid_ink(vessel) {
            out.push(Phrase::bare(
                "look.paper-vinegar-char",
                "heating makes the dried vinegar writing appear slowly as a brown char",
            ));
        } else if sugar {
            out.push(Phrase::bare(
                "look.paper-onion-char",
                "heating the dried onion-juice writing turns it brown/black and visible",
            ));
        } else {
            out.push(Phrase::bare(
                "look.paper-organic-char",
                "heating makes the dried organic writing appear as a brown char",
            ));
        }
    }
    if char && paper_sheet_like(label) {
        out.push(Phrase::bare(
            "look.paper-char",
            "the writing appears as a brown-black char on the paper",
        ));
    }

    // Radial dye demonstrations.
    if paper_sheet_like(label) && dye && liquid {
        if salt {
            out.push(Phrase::bare(
                "look.paper-saline-holds-dye",
                "saline solution delays the red dye and leaves it behind the advancing front",
            ));
        } else if label == "paper_sheet" {
            out.push(Phrase::bare(
                "look.paper-radial-dye-rings",
                "water spreads radially from the centre of the paper and separates the mixed dye into rings",
            ));
        }
    }

    // Drops on solid heaps on white paper.
    if paper_sheet_like(label) && copper && !iron && !ferro {
        if salt {
            out.push(Phrase::bare(
                "look.paper-heap-salt-green",
                "copper sulfate solution turns green on the salt heap",
            ));
        } else if sugar {
            out.push(Phrase::bare(
                "look.paper-heap-sugar-blue",
                "copper sulfate solution stays light blue on the sugar heap",
            ));
        }
    }

    out
}

fn paper_sheet_like(label: &str) -> bool {
    matches!(
        label,
        "paper_sheet" | "folded_paper" | "perforated_paper" | "filter_paper"
    )
}

fn cupric_or_iron_present(copper: bool, iron: bool) -> bool {
    copper || iron
}
