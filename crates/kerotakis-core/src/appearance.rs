//! What a vessel looks like.
//!
//! The first thing a nine-year-old does is *look*, not measure — so this
//! turns state into what the eye would report: a colour, how cloudy it is,
//! what has settled, and whether anything is bubbling.
//!
//! Colour is computed, not tinted. Each dissolved species contributes its
//! molar absorptivity spectrum ε(λ); the absorbances add, Beer–Lambert
//! turns the total into a transmittance, and `crate::spectrum` integrates
//! what is left against the CIE 1931 observer. So mixtures compose the way
//! a beaker composes them, concentration changes hue rather than only
//! depth, and the depth of liquid the light crosses is a parameter.
//!
//! Two things stay curated, for reasons rather than convenience. ε(λ)
//! itself must: the ions that are actually coloured owe it to d–d and
//! charge-transfer transitions, and no dataset we can ship — nor any
//! affordable calculation, TD-DFT least of all here — delivers those
//! honestly. And the colour of a *solid* stays a plain sRGB value, because
//! a white powder is white by scattering, not by transmission; running it
//! through Beer–Lambert would be the wrong physics wearing the right
//! equations. Turbidity comes from suspended solid volume.

use serde::{Deserialize, Serialize};

use crate::i18n::Locale;
use crate::phrase::{compose, Phrase, Slot};
use crate::species::{self, Colour, Phase};
use crate::vessel::Vessel;

/// What the eye reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    /// Species whose optical contribution could not be computed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spectral_gaps: Vec<String>,
    /// Known indicator spectra lacking a finite aqueous pH prerequisite.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optical_ph_gaps: Vec<String>,
    /// The liquid's colour, sRGB.
    pub liquid: Option<Colour>,
    /// 0 = clear, 1 = opaque. Suspended solid, before it settles.
    pub cloudiness: f64,
    /// Solid sitting at the bottom, with its colour.
    pub deposit: Option<(String, Colour)>,
    /// Whether anything is visibly not-liquid-not-settled: bubbles.
    pub bubbling: bool,
    /// A plain-words summary, which is what a young reader actually wants.
    ///
    /// English, always: this is the source text, the value every existing
    /// consumer reads, and the fallback when a language has not translated
    /// a clause. The reader's own language comes from [`Appearance::say`],
    /// which recomposes it from [`Appearance::clauses`].
    pub words: String,
    /// The same summary as a recipe rather than a string, so a host can
    /// say it in the reader's language. See [`Phrase`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clauses: Vec<Phrase>,
    /// Sentences that stand outside the summary — the spectral-gap
    /// admission, which is a caveat about the description rather than a
    /// clause of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Phrase>,
}

impl Appearance {
    /// The whole observation as prose, in `locale`.
    ///
    /// An `Appearance` from before this field existed — a replayed event,
    /// a hand-built fixture — has no clauses, and gets its English
    /// `words` back rather than an empty string.
    pub fn say(&self, locale: Locale) -> String {
        if self.clauses.is_empty() && self.notes.is_empty() {
            return self.words.clone();
        }
        let mut text = compose(&self.clauses, locale);
        for note in &self.notes {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&note.render(locale));
        }
        text
    }
}

/// How much suspended solid counts as fully opaque, in moles per litre of
/// liquid. A precipitate is visible long before it is thick.
const OPAQUE_AT: f64 = 0.05;

/// Whether a sealed/pressure-controlled headspace still holds only trapped
/// room air (or a nitrogen-only swept headspace): N2 with at most air-like
/// O2 enrichment and only trace CO2. Such a headspace is a static gas cap,
/// not effervescence; a sealed reaction that evolves O2, CO2 or another gas
/// leaves this air-like envelope and reads as bubbling.
fn headspace_is_unreacted_air(vessel: &Vessel) -> bool {
    if !vessel.owns_headspace_gas() {
        return false;
    }
    let mut n2 = 0.0;
    let mut o2 = 0.0;
    let mut co2 = 0.0;
    let mut total = 0.0;
    for p in &vessel.contents {
        if p.phase != Phase::Gas || p.moles.0 <= 0.0 {
            continue;
        }
        match p.species.0.as_str() {
            "N2" => n2 += p.moles.0,
            "O2" => o2 += p.moles.0,
            "CO2" => co2 += p.moles.0,
            _ if p.moles.0 <= 1e-9 => {}
            _ => return false,
        }
        total += p.moles.0;
    }
    if total <= 0.0 || n2 <= 0.0 {
        return false;
    }
    if o2 <= 0.0 && co2 <= 0.0 {
        return true;
    }
    // Room air is O2/N2 ~ 0.265; allow oxygen depletion (corrosion) and
    // reject oxygen enrichment or a significant CO2 product.
    o2 / n2 <= 0.35 && co2 / total <= 0.002
}

fn copper_citrate_solution(vessel: &Vessel) -> bool {
    let citrate = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > 1e-9
            && (p.species.0 == "C6H5O7-3"
                || p.species.0 == "citric_acid"
                || p.species.0.contains("Citrate"))
    });
    let copper = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > 1e-9
            && (p.species.0 == "Cu+2" || p.species.0.starts_with("Cu"))
    });
    let copper_solid = vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && (p.species.0 == "Cu(OH)2" || p.species.0 == "CuO" || p.species.0.starts_with("Cu"))
    });
    citrate && copper && !copper_solid
}

pub fn observe(vessel: &Vessel) -> Appearance {
    let litres = crate::layers::solution_litres(vessel).max(1e-9);

    // --- Colour: Beer–Lambert over the solutes' absorption spectra.
    //
    // Absorbances add, so mixtures compose correctly; concentration and
    // path length enter the same way they do in a real beaker. A species
    // with no curated spectrum contributes nothing rather than being
    // guessed at.
    let mut absorbance =
        crate::solution_optics::absorbance(vessel, crate::vessel::path_cm_for(&vessel.label));
    let starch_iodine_complex_moles = crate::starch_iodine::add_absorbance(
        vessel,
        litres,
        crate::vessel::path_cm_for(&vessel.label),
        &mut absorbance,
    );
    let biuret_complex_moles = crate::biuret::add_absorbance(
        vessel,
        litres,
        crate::vessel::path_cm_for(&vessel.label),
        &mut absorbance,
    );
    // A dry residue may still carry aqueous ions after the last water has
    // evaporated; that is a solid, not a liquid. The observation needs an
    // actual liquid solvent/phase to say "the liquid is ...".
    let has_liquid = vessel.liquid_volume().0 > 1e-12;
    let pigment_layers = vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe = crate::material::lookup(&portion.material, None)?;
            let optics = crate::material::pigment_optics(&recipe)?;
            Some((optics, portion.amount))
        })
        .collect::<Vec<_>>();
    let pigment_amounts = pigment_layers
        .iter()
        .map(|(optics, amount)| crate::pigment::PigmentAmount {
            key: &optics.key,
            amount: *amount,
            optics: Some(optics),
        })
        .collect::<Vec<_>>();
    let pigment_colour = (!pigment_amounts.is_empty())
        .then(|| crate::pigment::opaque_mixture_colour(&pigment_amounts).ok())
        .flatten();
    let mut liquid = pigment_colour
        .or_else(|| has_liquid.then(|| crate::spectrum::transmitted_colour(&absorbance)))
        .map(|rgb| Colour {
            r: rgb.r,
            g: rgb.g,
            b: rgb.b,
            strength: 0.0,
        });
    if let Some(trace) = crate::food::liquid_colour_trace(vessel) {
        // Bounded Beer-Lambert-like tint: blending away from white toward
        // the declared trace sRGB as concentration rises, so dilution fades
        // the colour continuously instead of keeping or losing it abruptly.
        let alpha = (trace.strength * 0.88).clamp(0.0, 1.0);
        let mix = |base: u8, tint: u8| -> u8 {
            ((base as f64 * (1.0 - alpha) + tint as f64 * alpha).round()).clamp(0.0, 255.0) as u8
        };
        let base = liquid.unwrap_or(Colour {
            r: 255,
            g: 255,
            b: 255,
            strength: 0.0,
        });
        liquid = Some(Colour {
            r: mix(base.r, trace.srgb[0]),
            g: mix(base.g, trace.srgb[1]),
            b: mix(base.b, trace.srgb[2]),
            strength: 0.0,
        });
    }
    // Tannin + iron(III) gives the black iron-gall ink; citrate/lemon
    // lightens it to a yellow-brown solution. A bounded classroom colour
    // observable, never a molecular dye speciation claim.
    match crate::tannin::colour(vessel) {
        crate::tannin::TanninColour::BlackInk => {
            liquid = Some(Colour {
                r: 14,
                g: 12,
                b: 10,
                strength: 0.0,
            });
        }
        crate::tannin::TanninColour::Lightened | crate::tannin::TanninColour::HeldByOxalate => {
            liquid = Some(Colour {
                r: 220,
                g: 190,
                b: 70,
                strength: 0.0,
            });
        }
        crate::tannin::TanninColour::None => {}
    }
    if crate::reducing_sugar::complex_moles(vessel) > 0.0
        && crate::biuret::complex_moles(vessel) <= 0.0
    {
        liquid = Some(Colour {
            r: 15,
            g: 80,
            b: 45,
            strength: 0.0,
        });
    }
    if copper_citrate_solution(vessel) {
        liquid = Some(Colour {
            r: 18,
            g: 55,
            b: 175,
            strength: 0.0,
        });
    }
    if let Some(strength) = crate::solution_optics::copper_sulfate_trace_blue(vessel) {
        // Surface hydration of anhydrous white copper sulfate by a trace of
        // water in alcohol: a weak pale blue wash, bounded teaching tint.
        let mix = |base: u8, tint: u8, a: f64| -> u8 {
            ((base as f64 * (1.0 - a) + tint as f64 * a).round()).clamp(0.0, 255.0) as u8
        };
        let base = liquid.unwrap_or(Colour {
            r: 255,
            g: 255,
            b: 255,
            strength: 0.0,
        });
        let a = (0.35 * strength).clamp(0.0, 0.8);
        liquid = Some(Colour {
            r: mix(base.r, 90, a),
            g: mix(base.g, 140, a),
            b: mix(base.b, 220, a),
            strength: 0.0,
        });
    }
    let trace_hexacyanoferrate = crate::solution_optics::trace_hexacyanoferrate_green(vessel);
    if let Some(deep) = trace_hexacyanoferrate {
        let base = liquid.unwrap_or(Colour {
            r: 250,
            g: 250,
            b: 235,
            strength: 0.0,
        });
        let mix = |base: u8, tint: u8, a: f64| -> u8 {
            ((base as f64 * (1.0 - a) + tint as f64 * a).round()).clamp(0.0, 255.0) as u8
        };
        let (tr, tg, tb, a) = if deep {
            (55.0, 130.0, 85.0, 0.72)
        } else {
            (105.0, 160.0, 115.0, 0.42)
        };
        liquid = Some(Colour {
            r: mix(base.r, tr as u8, a),
            g: mix(base.g, tg as u8, a),
            b: mix(base.b, tb as u8, a),
            strength: 0.0,
        });
    }
    let manganese_chloride_heated = vessel.thermal_state.manganese_chloride_heated
        && vessel.contents.iter().any(|p| {
            matches!(
                p.species.0.as_str(),
                "Mn+2" | "MnCl+" | "MnCl2" | "MnCl3-" | "MnO4-"
            ) && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
        })
        && vessel.contents.iter().any(|p| {
            matches!(p.species.0.as_str(), "Cl-" | "HCl")
                && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
        });
    if has_liquid && manganese_chloride_heated {
        liquid = Some(Colour {
            r: 135,
            g: 66,
            b: 42,
            strength: 0.0,
        });
    }
    let copper_hexacyanoferrate = vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && p.species.0.contains("Cu2Fe(CN)6")
    });
    if copper_hexacyanoferrate && has_liquid {
        liquid = Some(Colour {
            r: 150,
            g: 92,
            b: 52,
            strength: 0.0,
        });
    }
    let colloid = crate::material::colloid_observation(vessel);
    if let (Some(colloid), Some(colour)) = (colloid, &mut liquid) {
        let opacity = colloid.cloudiness;
        // The computed dye spectrum still absorbs light in an opaque,
        // scattering medium. Modulate the colloid's scattered-white base by
        // that spectral result before applying opacity; painting the base
        // over it at opacity=1 would make stirred food colouring disappear.
        // Localized surface dye is excluded from `colour` above, so untouched
        // milk remains warm white.
        let tint = |transmitted: u8, base: u8| transmitted as f64 * base as f64 / 255.0;
        colour.r = ((colour.r as f64 * (1.0 - opacity) + tint(colour.r, colloid.srgb[0]) * opacity)
            .round()) as u8;
        colour.g = ((colour.g as f64 * (1.0 - opacity) + tint(colour.g, colloid.srgb[1]) * opacity)
            .round()) as u8;
        colour.b = ((colour.b as f64 * (1.0 - opacity) + tint(colour.b, colloid.srgb[2]) * opacity)
            .round()) as u8;
    }

    // --- Cloudiness and deposit from suspended solid.
    let mut solid_moles = 0.0;
    let mut biggest: Option<(&str, f64, Colour)> = None;
    // KID-5: every settled solid, not only the largest.
    //
    // A nail rusting in salt water ends with grey iron and reddish-brown
    // iron(III) oxide side by side at the bottom, and the description named
    // the iron and stopped — so the one thing the experiment exists to show
    // was in the ledger, drawn nowhere, and spoken of by nobody. That is the
    // same defect the particle view already refuses to commit: a picture
    // that silently omits a species teaches that the species is not there.
    let mut settled: Vec<(&str, f64, Colour)> = Vec::new();
    // KID-19b: a solid lighter than the liquid is at the TOP, and saying it
    // is at the bottom is not a simplification, it is the wrong answer to
    // the question K32 asks. The registry knew every plastic's density all
    // along; nothing put it beside the liquid's.
    let mut floating: Vec<(&str, f64, Colour)> = Vec::new();
    // Powder stirred into the liquid and still hanging in it: moles and the
    // mole-weighted solid colour, so the cloud takes the solid's colour.
    let mut suspended_tint = (0.0_f64, [0.0_f64; 3]);
    let liquid_density = crate::buoyancy::liquid_density_g_per_ml(vessel);
    let oil_layer_present = !crate::material::immiscible_liquid_layers(vessel).is_empty();
    let oil_emulsion = crate::emulsion::observe(vessel);
    let oil_dispersed = oil_emulsion
        .as_ref()
        .is_some_and(|emulsion| emulsion.dispersed_fraction > 0.05);
    let charcoal_present = vessel.contents.iter().any(|p| {
        p.species.0 == "activated_charcoal"
            && p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
    });
    let charcoal_in_oil = oil_layer_present && charcoal_present && !oil_dispersed;
    let dirty_oil_emulsion = oil_layer_present && charcoal_present && oil_dispersed;
    if dirty_oil_emulsion {
        if let Some(colour) = &mut liquid {
            let charcoal_moles: f64 = vessel
                .contents
                .iter()
                .filter(|p| p.species.0 == "activated_charcoal" && p.phase == Phase::Solid)
                .map(|p| p.moles.0)
                .sum();
            let dispersed = oil_emulsion
                .as_ref()
                .map(|e| e.dispersed_fraction)
                .unwrap_or(0.0);
            let weight = (charcoal_moles / 0.01).clamp(0.25, 0.85) * dispersed;
            let mix = |own: u8, tint: u8| {
                (own as f64 * (1.0 - weight) + tint as f64 * weight).round() as u8
            };
            colour.r = mix(colour.r, 64);
            colour.g = mix(colour.g, 64);
            colour.b = mix(colour.b, 62);
        }
    }
    for p in &vessel.contents {
        if p.phase != Phase::Solid {
            continue;
        }
        // Porous boiling chips are an apparatus surface, not a suspended
        // cloud or a pile of white deposit; their solid inventory stays in
        // the ledger but is not painted as cloudiness.
        if vessel.lots.iter().any(|lot| {
            lot.species == p.species
                && lot.phase == Phase::Solid
                && lot
                    .source
                    .as_deref()
                    .is_some_and(|source| source.contains("boiling-chips"))
        }) {
            continue;
        }
        if charcoal_in_oil && p.species.0 == "activated_charcoal" {
            continue;
        }
        if vessel.geometry.candle_soot && p.species.0 == "CuO" && p.phase == Phase::Solid {
            continue;
        }
        // Dried copper sulfate writing on paper is an invisible ink until
        // developed; it is not painted as a visible white solid pile.
        if crate::paper::is_paper(vessel) && crate::paper::hides_solid_deposit(vessel, &p.species.0)
        {
            continue;
        }
        // Copper(II) hydroxide the biuret chelate has taken back into
        // solution is not at the bottom of the tube.
        if biuret_complex_moles > 0.0 && crate::biuret::covers_solid(vessel, &p.species) {
            continue;
        }
        // A reducing sugar in alkali keeps Cu(OH)2 as a clear green/blue
        // complex until the mixture is warmed.
        if crate::reducing_sugar::covers_solid(vessel, &p.species) {
            continue;
        }
        let rises = liquid_density
            .and_then(|density| crate::buoyancy::floats_in(&p.species, density))
            .unwrap_or(false);
        // A plated metal is not a suspension.
        //
        // Every solid used to count towards turbidity, so copper displaced
        // onto a magnesium ribbon made the beaker "so cloudy you cannot see
        // through it" — but displaced metal deposits on the surface it grew
        // on, or settles as a coherent sponge. It is the most *visible*
        // thing in the beaker and the least cloudy. Silver chloride
        // genuinely does hang in the water and still counts.
        //
        // It still names itself as the deposit below: what changes is that
        // you can see through the liquid to look at it.
        let tracked_suspension = vessel.suspended_fraction_of(&p.species);
        // Neither a plated metal nor something sitting on the surface is a
        // suspension: five grams of floating polystyrene made the water
        // "so cloudy you cannot see through it", which is the same defect
        // the plated-metal branch below was written to fix.
        if !crate::displacement::is_elemental_metal(&p.species.0) && !rises {
            solid_moles += p.moles.0 * tracked_suspension.unwrap_or(1.0);
        }
        let data = species::lookup(&p.species);
        let colour = if p.species.0 == "starch" && starch_iodine_complex_moles > 0.0 {
            Colour {
                r: 15,
                g: 20,
                b: 48,
                strength: 0.0,
            }
        } else {
            thermochromic_colour(&p.species.0, vessel.temperature.0)
                .or_else(|| data.and_then(|d| d.colour))
                .or_else(|| {
                    data.and_then(|d| d.appearance)
                        .and_then(appearance_word_colour)
                })
                .unwrap_or(Colour {
                    r: 220,
                    g: 220,
                    b: 220,
                    strength: 0.0,
                })
        };
        // The cloud is the powder itself spread through the liquid, so it has
        // the powder's colour: nickel(II) hydroxide shaken into water is a
        // green cloud and lead(II) iodide a yellow one. This takes exactly
        // the solids `solid_moles` counted as cloud above, in the amounts it
        // counted them, tracked or not. Until GUI-139 an untracked coloured
        // solid clouded the liquid without tinting it, so every freshly made
        // precipitate was "white and so cloudy" with its own colour named
        // only at the bottom.
        //
        // A white powder does not tint: its cloud is already the scattering
        // white `liquid_colour_word` reports, and greying it would lose that.
        // A dark one does: black particles absorb, they do not scatter white
        // (carbon charred out of sugar by sulfuric acid, sweep E, G-E15).
        let white = colour_word(&colour, true) == "white";
        if has_liquid && !rises && !white && !crate::displacement::is_elemental_metal(&p.species.0)
        {
            let m = p.moles.0 * tracked_suspension.unwrap_or(1.0);
            suspended_tint.0 += m;
            suspended_tint.1[0] += m * colour.r as f64;
            suspended_tint.1[1] += m * colour.g as f64;
            suspended_tint.1[2] += m * colour.b as f64;
        }
        let name = data.map(|d| d.name).unwrap_or(p.species.0.as_str());
        // Nothing is SUSPENDED in a beaker with no liquid in it.
        //
        // Surfaced by I18N-7, which turned the composed sentence into a
        // clause list and made an empty one visible: `filter v1 v2` leaves
        // 0.079 mol of quartz and no water behind, the suspended fraction
        // stays at the value it had while there was water, and the sand
        // was therefore neither settled nor floating nor named. The
        // description of that beaker was the single character ".".
        //
        // The picture had it right all along — `solids` carries the
        // quartz, and `settled_fraction` reads 0.0 — so this is the words
        // disagreeing with the scene about a beaker the reader is looking
        // at. With no liquid, all of it is simply there.
        let settled_moles = if has_liquid {
            p.moles.0 * tracked_suspension.map(|f| 1.0 - f).unwrap_or(1.0)
        } else {
            p.moles.0
        };
        // A floating solid is not settled, so `settled_moles` is the wrong
        // measure of it — a tracked suspension makes that term zero and the
        // plastic would be named nowhere at all, which is the silent miss
        // K32 recorded. What floats is all of it.
        // Below the observable floor nothing is "at the bottom": a decant
        // that carried 11 µmol of antlerite across was told there was green
        // solid in the receiving beaker.
        if rises && p.moles.0 >= crate::OBSERVABLE_MOLES {
            floating.push((name, p.moles.0, colour));
        } else if settled_moles >= crate::OBSERVABLE_MOLES {
            {
                settled.push((name, settled_moles, colour));
                let heap = (name, settled_moles, colour);
                if biggest.is_none_or(|other| more_first(&heap, &other).is_lt()) {
                    biggest = Some(heap);
                }
            }
        }
    }
    let particle_cloudiness = if pigment_colour.is_some() {
        1.0
    } else if has_liquid {
        (solid_moles / litres / OPAQUE_AT).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Scattering by the suspended powder carries its colour into the
    // liquid in proportion to how opaque the suspension makes it, the same
    // blend the colloid branch above applies to its scattered base.
    if pigment_colour.is_none() && suspended_tint.0 > 0.0 && solid_moles > 0.0 {
        if let Some(colour) = &mut liquid {
            let weight = particle_cloudiness * (suspended_tint.0 / solid_moles).clamp(0.0, 1.0);
            let mix = |own: u8, tint: f64| {
                (own as f64 * (1.0 - weight) + (tint / suspended_tint.0) * weight).round() as u8
            };
            colour.r = mix(colour.r, suspended_tint.1[0]);
            colour.g = mix(colour.g, suspended_tint.1[1]);
            colour.b = mix(colour.b, suspended_tint.1[2]);
        }
    }
    let emulsion_cloudiness = oil_emulsion
        .as_ref()
        .map(|emulsion| 0.78 * emulsion.dispersed_fraction)
        .unwrap_or(0.0);
    let colloid_cloudiness = colloid.map(|colloid| colloid.cloudiness).unwrap_or(0.0);
    let protein_cloudiness = crate::protein::observe(vessel)
        .iter()
        .filter(|protein| protein.coagulated)
        .map(|protein| protein.denatured_fraction)
        .fold(0.0_f64, f64::max);
    let cloudiness = particle_cloudiness
        .max(emulsion_cloudiness)
        .max(colloid_cloudiness)
        .max(protein_cloudiness);
    let deposit = biggest.map(|(name, _, colour)| (name.to_string(), colour));
    // Ordered by how much of it there is, and cut where a solid stops being
    // worth mentioning: a tenth of the largest heap is still a heap, a
    // thousandth is a contaminant nobody would point at. `deposit` keeps its
    // single-value shape so the scene contract is unchanged; the extra names
    // reach the reader through the words.
    settled.sort_by(more_first);
    let visible_floor = settled.first().map(|(_, m, _)| m * 0.1).unwrap_or(0.0);
    let deposits: Vec<(String, Colour)> = settled
        .iter()
        .filter(|(_, moles, _)| *moles >= visible_floor)
        .take(3)
        .map(|(name, _, colour)| ((*name).to_string(), *colour))
        .collect();

    floating.sort_by(more_first);
    let floats: Vec<(String, Colour)> = floating
        .iter()
        .take(3)
        .map(|(name, _, colour)| ((*name).to_string(), *colour))
        .collect();

    // Gas in a vessel that also holds liquid is gas coming *out* of the
    // liquid, which is the single most visible thing in a school kinetics
    // practical. This field existed and was hardcoded `false`, so a flask
    // holding 0.05 mol of oxygen was described as "colourless and clear".
    //
    // "Observable" in the ledger sense (a micromole) is not "visible" to the
    // eye: 2 µmol of oxygen from slow peroxide decomposition is 0.05 mL of
    // gas, and the look said "bubbles of gas are rising" (D9, 2026-12-01
    // sweep). The clause now needs the gas to make a visible volume,
    // [`BUBBLES_VISIBLE_ML`] at the vessel's temperature and 1 atm.
    let gas_moles: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Gas)
        .map(|p| p.moles.0)
        .sum();
    // Over an open vessel the gas does not stay to be seen: it is the gas
    // that just crossed the boundary (`gas_boundary`) that rose as bubbles.
    // In a sealed vessel the trapped room air is not bubbling either; only
    // a gas inventory that is more than the trapped air-like N2/O2/CO2
    // mixture, or gas newly evolved at the boundary, is actively rising.
    let bubbling = has_liquid
        && (crate::gas_boundary::evolved_volume_ml(vessel) >= BUBBLES_VISIBLE_ML
            || (!headspace_is_unreacted_air(vessel)
                && gas_volume_ml(gas_moles, vessel.temperature.0) >= BUBBLES_VISIBLE_ML));

    let clauses = describe(
        LiquidState {
            colour: &liquid,
            cloudiness,
            present: has_liquid,
            density: liquid_density,
        },
        &deposits,
        &floats,
        bubbling,
        vessel,
    );
    let coverage = crate::solution_optics::coverage(vessel);
    let spectral_gaps = coverage.missing_spectra.clone();
    let mut notes: Vec<Phrase> = if coverage.missing_spectra.is_empty() {
        Vec::new()
    } else {
        vec![Phrase::new(
            "look.spectral-gap",
            "Colour is incomplete: no absorption spectrum for {species}.",
            vec![(
                "species".to_string(),
                Slot::List {
                    items: coverage
                        .missing_spectra
                        .iter()
                        .map(|name| Slot::term("species", name.clone()))
                        .collect(),
                },
            )],
        )]
    };
    let editorial = crate::solution_optics::editorial_complexes(vessel);
    if has_liquid && !editorial.is_empty() {
        notes.push(crate::complex_optics::editorial_note(editorial));
    }
    if biuret_complex_moles > 0.0 {
        notes.push(crate::biuret::note());
    }
    if !coverage.missing_ph.is_empty() {
        notes.push(Phrase::new(
            "look.indicator-optics-missing-ph",
            "Colour is incomplete: a finite aqueous pH is required for {species}.",
            vec![(
                "species".to_string(),
                Slot::terms("species", coverage.missing_ph.clone()),
            )],
        ));
    }
    let mut words = compose(&clauses, Locale::EN);
    for note in &notes {
        words.push(' ');
        words.push_str(&note.render(Locale::EN));
    }
    Appearance {
        spectral_gaps,
        optical_ph_gaps: coverage.missing_ph,
        liquid,
        cloudiness,
        deposit,
        bubbling,
        words,
        clauses,
        notes,
    }
}

/// Plain words for a colour — a child says "blue", not "#286ED2".
///
/// `solid` picks the right word for an uncoloured thing: a powder is
/// *white*, a liquid is *colourless*, and calling either by the other's
/// name is the sort of small wrongness a child notices immediately.
/// Saturation below which a bright yellow-hued solid is named cream.
const CREAM_MAX_SATURATION: f64 = 0.3;

pub(crate) fn colour_word(c: &Colour, solid: bool) -> &'static str {
    let (r, g, b) = (c.r as f64, c.g as f64, c.b as f64);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    // KID-5: a solid with a hue nobody can see is not that hue.
    //
    // Zinc is rgb(186, 196, 200) — a chroma of 14, which clears the
    // absolute cut-off below by two, and a *saturation* of 0.07, which is
    // grey by any measure. The hue arithmetic duly reported "blue-green
    // zinc". Chroma alone cannot separate a pale metal from a pale colour
    // because it does not know how bright the sample is; saturation does,
    // and it is the same quantity the pink/purple rule below already
    // relies on. Applied to solids only: a dilute coloured *solution* is
    // genuinely pale-coloured, and Beer–Lambert has already said so.
    let achromatic_solid = solid && chroma / max.max(1.0) < 0.12;
    if chroma < 12.0 || achromatic_solid {
        return match (max, solid) {
            (m, true) if m > 200.0 => "white",
            (m, false) if m > 200.0 => "colourless",
            (m, _) if m > 120.0 => "grey",
            _ => "black",
        };
    }
    // Hue angle, the standard way round the colour wheel.
    let hue = if max == r {
        60.0 * (((g - b) / chroma) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / chroma + 2.0)
    } else {
        60.0 * ((r - g) / chroma + 4.0)
    };
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    let dark = max < 120.0;
    // Saturation, which is what separates pink from purple: they are the
    // same hue. Dilute permanganate and concentrated permanganate are one
    // spectrum at two concentrations, and a chemist calls the first pink
    // and the second purple — so the word has to follow the washing-out,
    // not the hue angle, or the whole point of computing the colour from
    // ε(λ) is thrown away at the last step.
    let saturation = chroma / max.max(1.0);
    match hue {
        h if !(15.0..330.0).contains(&h) => {
            // KID-5: the pink/red split is a *transmission* rule. It exists
            // because dilute and concentrated permanganate are one spectrum
            // at two path-lengths, and a chemist calls the first pink and
            // the second purple — washing-out, not hue. A solid's colour is
            // scattering, and there the same rule is the wrong physics:
            // iron(III) oxide is rgb(145, 66, 54), a saturation of 0.63,
            // and it came out "pink". Rust is not pink, and a child looking
            // at a rusted nail is the reader who would notice first.
            if solid {
                if saturation < 0.75 {
                    "reddish brown"
                } else {
                    "red"
                }
            } else if saturation < 0.7 {
                "pink"
            } else {
                "red"
            }
        }
        h if h < 45.0 => {
            // A dark, red-leaning solid is the reddish-brown of copper(II)
            // hexacyanoferrate or rust, not the bright orange of chromium(VI)
            // or lead(II) oxide. The hue alone cannot separate them; the
            // value (max) can.
            if solid && max < 160.0 {
                "reddish brown"
            } else {
                "orange"
            }
        }
        // A bright solid with only a trace of yellow is cream, not yellow:
        // silver bromide (#F2E6B0, saturation 0.27) is the "cream
        // precipitate" of the halide test, beside yellow silver iodide
        // (#F0E08C, 0.42). Solids only — a dilute yellow solution is pale
        // yellow, and the transmission vocabulary has no cream.
        h if h < 70.0 && solid && saturation < CREAM_MAX_SATURATION && max > 200.0 => "cream",
        h if h < 70.0 => "yellow",
        h if h < 160.0 => "green",
        // Hue 180 is cyan/teal; the blue side begins past it, for a solution
        // a little sooner. The mark is hydrated copper(II), the blue solution
        // of every textbook: from its measured spectrum it stands at 187
        // however thin it is, and moves on towards 210 as it deepens.
        h if h < if solid { 190.0 } else { 185.0 } => "blue-green",
        // Past 240 there is more red than green in it. In a strong solution
        // little else than the ends of the spectrum comes through, and that
        // much red already looks violet: iodine in hexane.
        h if h < if dark && !solid { 242.0 } else { 250.0 } => "blue",
        _ if saturation < 0.7 => "pink",
        _ if dark => "deep purple",
        _ => "purple",
    }
}

/// Solids whose colour depends on temperature: one row per species, the
/// temperature at and above which the hot colour is drawn, and that colour.
/// Below the row's temperature the registry colour applies unchanged. A new
/// thermochromic solid is a new row here, nothing else.
///
/// Zinc oxide: white cold, yellow hot, reverting on cooling, from a small
/// loss of oxygen to non-stoichiometric Zn(1+x)O (Greenwood & Earnshaw,
/// Chemistry of the Elements, 2nd ed., zinc oxide; English Wikipedia
/// `Zinc oxide`, which states x = 0.00007 at 800 °C). 800 °C is the
/// temperature at which the source states the yellow phase; no earlier
/// onset is claimed. The RGB is CSS `gold`, a rendering of the cited word
/// "yellow", not a measured reflectance.
pub(crate) const THERMOCHROMIC_SOLIDS: &[(&str, f64, (u8, u8, u8))] =
    &[("ZnO", 1073.15, (255, 215, 0))];

/// The hot colour of a [`THERMOCHROMIC_SOLIDS`] row at `t_kelvin`, if any.
pub(crate) fn thermochromic_colour(species: &str, t_kelvin: f64) -> Option<Colour> {
    THERMOCHROMIC_SOLIDS
        .iter()
        .find(|(key, hot_from_k, _)| *key == species && t_kelvin >= *hot_from_k)
        .map(|(_, _, (r, g, b))| Colour {
            r: *r,
            g: *g,
            b: *b,
            strength: 0.0,
        })
}

/// A bright scattering liquid is visibly white rather than "colourless".
/// Transmission-only liquids retain the ordinary colour vocabulary.
/// A species with a curated one-word appearance but no reflectance
/// measurement (cuprous oxide is recorded as "red") is drawn in that named
/// colour rather than the default off-white. The RGB is the CSS Color
/// Module named colour for the word, a rendering convention and not a
/// measured reflectance.
fn appearance_word_colour(word: &str) -> Option<Colour> {
    // One data-driven rendering of a curated appearance word into a
    // reflective sRGB swatch. These are rendering conventions (CSS named
    // colour family), not measured reflectances; a species with a reviewed
    // `colour` field always uses that field first.
    let lower = word.to_lowercase();
    let (r, g, b) = if lower.contains("reddish brown") || lower.contains("red-brown") {
        (150, 75, 55)
    } else if lower.contains("dark brown") || lower.contains("brown") {
        (110, 70, 45)
    } else if lower.contains("black") {
        (26, 22, 20)
    } else if lower.contains("grey") || lower.contains("gray") {
        (128, 128, 124)
    } else if lower.contains("white") {
        (245, 245, 240)
    } else if lower.contains("colourless") || lower.contains("colorless") {
        return None;
    } else if lower.contains("yellow-green") || lower.contains("greenish yellow") {
        (173, 188, 55)
    } else if lower.contains("blue-green") || lower.contains("greenish blue") {
        (0, 128, 128)
    } else if lower.contains("violet") || lower.contains("purple") {
        (128, 0, 128)
    } else if lower.contains("pink") {
        (225, 150, 170)
    } else if lower.contains("blue") {
        (40, 80, 190)
    } else if lower.contains("green") {
        (45, 130, 65)
    } else if lower.contains("orange") {
        (235, 140, 30)
    } else if lower.contains("yellow") || lower.contains("cream") {
        (240, 220, 90)
    } else if lower.contains("red") {
        (178, 34, 34)
    } else {
        return None;
    };
    Some(Colour {
        r,
        g,
        b,
        strength: 0.0,
    })
}

/// The least gas, mL at the vessel's temperature and 1 atm, that the look
/// calls "bubbles rising".
///
/// An editorial visibility floor, not a measurement: a tenth of a
/// millilitre is a few dozen bubbles of the 1-2 mm a school demonstration
/// shows (one 1.5 mm bubble is about 0.002 mL), which is roughly where a
/// learner watching the beaker would say anything is happening at all.
pub const BUBBLES_VISIBLE_ML: f64 = 0.1;

/// The larger heap first; equal ones by name. Amounts that agree to six
/// figures are equal, or round-off from the order of adding would decide.
fn more_first(a: &(&str, f64, Colour), b: &(&str, f64, Colour)) -> std::cmp::Ordering {
    if (a.1 - b.1).abs() <= 1e-6 * a.1.abs().max(b.1.abs()) {
        a.0.cmp(b.0)
    } else {
        b.1.total_cmp(&a.1)
    }
}

/// Ideal-gas volume of `moles` at `t_k` and 101 325 Pa, mL.
pub fn gas_volume_ml(moles: f64, t_k: f64) -> f64 {
    const R: f64 = 8.314_462_618;
    moles * R * t_k / 101_325.0 * 1e6
}

pub(crate) fn liquid_colour_word(c: &Colour, cloudiness: f64) -> &'static str {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    if cloudiness > 0.6 && max > 220 && max - min < 15 {
        "white"
    } else {
        colour_word(c, false)
    }
}

/// The colour word `look` gives the liquid, or `None` where it names none.
pub(crate) fn seen_liquid_word(vessel: &crate::vessel::Vessel) -> Option<String> {
    observe(vessel)
        .clauses
        .iter()
        .find(|clause| clause.key == "look.liquid")
        .and_then(|clause| {
            clause.slots.iter().find_map(|(name, slot)| match slot {
                Slot::Term { en, .. } if name == "colour" => Some(en.clone()),
                _ => None,
            })
        })
}

struct LiquidState<'a> {
    colour: &'a Option<Colour>,
    cloudiness: f64,
    present: bool,
    density: Option<f64>,
}

/// The names of the melts that make up ALL of this vessel's liquid, or
/// nothing: every liquid portion is a species whose standard state is
/// solid (it is here only because it melted), with no absorption spectrum
/// to colour it. Any solvent, solution or ordinary liquid beside it, and
/// the existing colour words stand.
fn unrecorded_melts(vessel: &Vessel) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for p in &vessel.contents {
        if p.moles.0 <= crate::OBSERVABLE_MOLES {
            continue;
        }
        match p.phase {
            Phase::Aqueous => return Vec::new(),
            Phase::Liquid => {
                let Some(data) = species::lookup(&p.species) else {
                    return Vec::new();
                };
                if data.standard_phase != Phase::Solid
                    || data.spectrum.is_some()
                    || crate::indicator::lookup(&p.species.0).is_some()
                    || vessel.thermal_state.unpriced_melts.contains(&p.species.0)
                {
                    return Vec::new();
                }
                let name = data.name.to_string();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            _ => {}
        }
    }
    names
}

/// The observation as clauses, in the order a person would say them.
///
/// Returns the recipe, not the sentence: nothing here knows or needs to
/// know what language it will be read in. `observe` composes the English
/// for `words`; a host composes the reader's language from the same list.
fn describe(
    liquid: LiquidState<'_>,
    deposits: &[(String, Colour)],
    floats: &[(String, Colour)],
    bubbling: bool,
    vessel: &Vessel,
) -> Vec<Phrase> {
    let LiquidState {
        colour,
        cloudiness,
        present: has_liquid,
        density: liquid_density,
    } = liquid;
    let place = vessel_place(vessel);
    // A scorched or stained sheet keeps its mark when nothing loose is left.
    let marks = if vessel.is_empty() {
        crate::paper::clauses(vessel)
    } else {
        Vec::new()
    };
    if !marks.is_empty() {
        return marks;
    }
    if vessel.is_empty() {
        let mut parts = vec![match &place {
            Some(place) => Phrase::new(
                "look.empty-in",
                "there is nothing {place}",
                vec![("place".to_string(), place.clone())],
            ),
            None => Phrase::bare("look.empty", "the beaker is empty"),
        }];
        parts.extend(crate::locality::clauses(vessel));
        parts.extend(crate::apparatus_geometry::clauses(vessel));
        return parts;
    }
    let mut parts: Vec<Phrase> = Vec::new();
    // A liquid that is nothing but melted solids — copper(I) oxide in a
    // crucible at 1500 °C — has no absorption spectrum in this bench, and
    // "the liquid is colourless and clear" was a claim about a melt nobody
    // recorded (sweep D, G-D2, 2026-12-02). Name the melt and say its
    // colour is not recorded, rather than call it colourless.
    let melts = unrecorded_melts(vessel);
    if has_liquid && !melts.is_empty() {
        parts.push(Phrase::new(
            "look.melt-colour-unrecorded",
            "there is a melt of {species}; the colour of the melt is not recorded",
            vec![("species".to_string(), Slot::terms("species", melts))],
        ));
    } else if has_liquid {
        let iron_rusting = vessel.contents.iter().any(|p| {
            p.species.0 == "Fe" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
        }) && vessel.contents.iter().any(|p| {
            p.species.0 == "Fe2O3" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
        });
        let dirty_oil_emulsion = vessel.contents.iter().any(|p| {
            p.species.0 == "activated_charcoal"
                && p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
        }) && !crate::material::immiscible_liquid_layers(vessel)
            .is_empty()
            && crate::emulsion::observe(vessel)
                .is_some_and(|emulsion| emulsion.dispersed_fraction > 0.05);
        let manganese_chloride_heated = vessel.thermal_state.manganese_chloride_heated
            && vessel.contents.iter().any(|p| {
                matches!(
                    p.species.0.as_str(),
                    "Mn+2" | "MnCl+" | "MnCl2" | "MnCl3-" | "MnO4-"
                ) && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            })
            && vessel.contents.iter().any(|p| {
                matches!(p.species.0.as_str(), "Cl-" | "HCl")
                    && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            });
        let word = if manganese_chloride_heated {
            "reddish-brown"
        } else if crate::solution_optics::trace_hexacyanoferrate_green(vessel).is_some() {
            "green"
        } else if crate::solution_optics::copper_peroxide_blue(vessel) {
            "dark blue"
        } else if crate::solution_optics::copper_ammine_present(vessel) {
            "deep blue"
        } else if crate::thermal_chemistry::bisulfate_melt_yellow_brown(vessel) {
            "yellow-brown"
        } else if crate::biuret::complex_moles(vessel) > 0.0 {
            "purple"
        } else if crate::starch_iodine::complex_moles(vessel) > 0.0 {
            "blue-black"
        } else if let Some(word) = crate::solution_optics::iodine_colour_word(vessel) {
            word
        } else if let Some(word) = crate::solution_optics::indicator_colour_word(vessel) {
            // An active pH indicator's sourced hue is not hidden by a weak
            // trace colourant in the same liquid (for example litmus turns
            // red in diluted cola even though its caramel tint is still
            // weak brown); the trace-colour clause is still emitted.
            word
        } else if let Some(word) = crate::food::liquid_colour_word(vessel) {
            word
        } else if iron_rusting && cloudiness > 0.15 {
            "brown"
        } else if dirty_oil_emulsion {
            "grey"
        } else {
            colour
                .as_ref()
                .map(|c| liquid_colour_word(c, cloudiness))
                .unwrap_or("colourless")
        };
        // Four clarities, each its own key rather than one key with a
        // "clear"/"cloudy" word slotted in: German says *und klar* but
        // *und so trüb, dass du nicht hindurchsehen kannst*, which is a
        // clause and not an adjective.
        let clarity = if cloudiness > 0.6 {
            Phrase::bare(
                "look.clarity-opaque",
                "and so cloudy you cannot see through it",
            )
        } else if cloudiness > 0.15 {
            Phrase::bare("look.clarity-cloudy", "and cloudy")
        } else if cloudiness > 0.01 {
            Phrase::bare("look.clarity-hazy", "and very slightly hazy")
        } else {
            Phrase::bare("look.clarity-clear", "and clear")
        };
        parts.push(Phrase::new(
            "look.liquid",
            "the liquid is {colour} {clarity}",
            vec![
                ("colour".to_string(), Slot::term("appearance", word)),
                ("clarity".to_string(), Slot::phrase(clarity)),
            ],
        ));
        // The sentence above is about the water. The other layer, where it
        // took a coloured solute, has a colour of its own.
        if let (Some(pair), Some(colour)) = (
            crate::layers::layers(vessel),
            crate::layers::organic_colour(vessel),
        ) {
            let slots = vec![
                ("solvent".to_string(), Slot::term("species", pair.organic)),
                (
                    "colour".to_string(),
                    Slot::term("appearance", colour_word(&colour, false)),
                ),
            ];
            parts.push(if pair.organic_on_top {
                Phrase::new(
                    "look.upper-layer",
                    "the {solvent} layer on top is {colour}",
                    slots,
                )
            } else {
                Phrase::new(
                    "look.lower-layer",
                    "the {solvent} layer below is {colour}",
                    slots,
                )
            });
        }
    }
    let copper_hexacyanoferrate = vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && p.species.0.contains("Cu2Fe(CN)6")
    });
    if has_liquid && crate::paper::is_paper(vessel) {
        // Paper observations have their own clause vocabulary below.
    } else if has_liquid
        && vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && p.species.0 == "Prussian_blue"
        })
    {
        if let Some(deep) = crate::solution_optics::trace_hexacyanoferrate_green(vessel) {
            if deep {
                parts.push(Phrase::bare(
                    "look.trace-hexacyanoferrate-green-deepened",
                    "the trace iron gives a slight green hexacyanoferrate colour that becomes noticeably deeper and more intense as the hydrogen peroxide acts",
                ));
            } else {
                parts.push(Phrase::bare(
                    "look.trace-hexacyanoferrate-green",
                    "hexacyanoferrate(II) solution gives a slightly green colour in the filtrate from the trace dissolved iron",
                ));
            }
            // A bulk trace-green filtrate can coexist with local deep Berlin
            // blue where a solid iron piece supplies iron at its surface.
            if vessel.contents.iter().any(|p| {
                p.phase == Phase::Solid
                    && p.moles.0 > crate::OBSERVABLE_MOLES
                    && p.species.0 == "Fe"
            }) {
                parts.push(Phrase::bare(
                    "look.berlin-blue-in-liquid",
                    "a deep Berlin blue colour spreads through the liquid around the iron",
                ));
            }
        } else {
            parts.push(Phrase::bare(
                "look.berlin-blue-in-liquid",
                "a deep Berlin blue colour spreads through the liquid around the iron",
            ));
        }
    }
    if has_liquid && copper_hexacyanoferrate {
        parts.push(Phrase::bare(
            "look.copper-hexacyanoferrate-cloud",
            "a brown cloudiness of copper hexacyanoferrate hangs in the liquid",
        ));
    }
    if has_liquid && copper_citrate_solution(vessel) {
        parts.push(Phrase::bare(
            "look.copper-citrate",
            "the deep blue colour comes from dissolved copper(II) citrate",
        ));
    }
    if has_liquid && crate::solution_optics::copper_peroxide_blue(vessel) {
        parts.push(Phrase::bare(
            "look.copper-peroxide-blue",
            "the dark blue colour comes from a dissolved copper-carbonate-peroxide complex while oxygen bubbles form",
        ));
    }
    if has_liquid
        && vessel.solution.as_ref().is_some_and(|solution| {
            solution.species.iter().any(|sp| {
                sp.molality > 1e-9 && (sp.name.starts_with("Cu(NH3)") || sp.name.contains("CuNH3"))
            })
        })
    {
        parts.push(Phrase::bare(
            "look.copper-ammine-blue",
            "the clear deep blue colour comes from the dissolved copper(II) ammine complex",
        ));
    }
    if crate::biuret::complex_moles(vessel) > 0.0 {
        if crate::biuret::development_fraction(vessel) < 0.9 {
            parts.push(Phrase::bare(
                "look.biuret-developing",
                "the purple biuret colour is still developing and will grow stronger and deeper as the copper-peptide complex forms",
            ));
        } else {
            parts.push(Phrase::bare(
                "look.biuret-deepening",
                "the purple biuret colour has grown stronger and deeper as the copper-peptide complex develops",
            ));
        }
    }
    if crate::reducing_sugar::copper_reduced_to_cuprous_oxide(vessel) {
        parts.push(Phrase::bare(
            "look.fehling-colour-sequence",
            "on heating, the blue Fehling solution turns green, then yellow, and finally deposits a brick-red to reddish-brown copper(I) oxide precipitate",
        ));
    }
    if vessel.thermal_state.manganese_chloride_heated
        && vessel.contents.iter().any(|p| {
            matches!(p.species.0.as_str(), "Mn+2" | "MnO4-" | "MnCl+")
                && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
        })
    {
        parts.push(Phrase::bare(
            "look.permanganate-chloride-reddish-brown",
            "on heating, the violet permanganate colour slowly changes to reddish-brown as chlorine is evolved",
        ));
    }
    if bubbling {
        parts.push(Phrase::bare(
            "look.bubbling",
            "bubbles of gas are rising through it",
        ));
    }
    let oil_layer_present = !crate::material::immiscible_liquid_layers(vessel).is_empty();
    let charcoal_present = vessel.contents.iter().any(|p| {
        p.species.0 == "activated_charcoal"
            && p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
    });
    let oil_dispersed =
        crate::emulsion::observe(vessel).is_some_and(|emulsion| emulsion.dispersed_fraction > 0.05);
    if oil_layer_present && charcoal_present && !oil_dispersed {
        parts.push(Phrase::bare(
            "look.charcoal-in-oil",
            "the charcoal collects in the oil layer and the water below stays clear, while the oil droplets and the oil layer turn gray to black with the collected dirt",
        ));
    }
    if oil_layer_present && charcoal_present && oil_dispersed {
        parts.push(Phrase::bare(
            "look.dirty-oil-emulsion",
            "the entire contents turn a dirty gray colour as the charcoal is dispersed through the oil-in-water emulsion",
        ));
    }
    if crate::solution_optics::copper_sulfate_trace_blue(vessel).is_some() {
        parts.push(Phrase::bare(
            "look.copper-sulfate-trace-blue",
            "the white copper sulfate slowly turns a weak blue where it takes up the trace water from the alcohol",
        ));
    }
    if crate::solution_optics::indicator_colour_is_deep(vessel) {
        parts.push(Phrase::bare(
            "look.dye-colour-deep",
            "the colour is deeper and more intense where more indicator dye is present, without changing hue",
        ));
    }
    let rusting = vessel.contents.iter().any(|p| {
        p.species.0 == "Fe" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    }) && vessel.contents.iter().any(|p| {
        p.species.0 == "Fe2O3" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    });
    if has_liquid && rusting {
        parts.push(Phrase::bare(
            "look.iron-rust-brown-coating",
            "the iron turns reddish-brown in places where it rusts",
        ));
    }
    if vessel.foam.volume_liters > 1e-4 {
        parts.push(Phrase::bare(
            "look.foam-layer",
            "a layer of white foam stands above the liquid",
        ));
    } else if vessel.foam.removed_with_spoon {
        parts.push(Phrase::bare(
            "look.foam-removed-with-spoon",
            "the white foam layer has been removed from the surface with the spoon, leaving the bubbling liquid behind",
        ));
    }
    let carbon_solid = vessel.contents.iter().any(|p| {
        p.species.0 == "C" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    });
    if carbon_solid && crate::material::charring_catalyst_fraction(vessel).is_some() {
        parts.push(Phrase::bare(
            "look.char-from-catalysed-burning",
            "black carbon char remains from the partially burned fuel",
        ));
    }
    if carbon_solid {
        if let Some(blade) = crate::material::soot_collector(vessel) {
            parts.push(Phrase::new(
                "look.soot-on-surface",
                "black soot coats the {material}",
                vec![("material".to_string(), Slot::term("material", blade))],
            ));
        }
    }
    if vessel.geometry.candle_soot
        && vessel
            .contents
            .iter()
            .any(|p| (p.species.0 == "Cu" || p.species.0 == "CuO") && p.phase == Phase::Solid)
    {
        parts.push(Phrase::bare(
            "look.candle-soot-coated-copper",
            "the copper wire becomes covered with a layer of black soot from the candle flame",
        ));
    }
    for protein in crate::protein::observe(vessel)
        .into_iter()
        .filter(|protein| protein.coagulated && !crate::thermal_chemistry::protein_charred(vessel))
    {
        parts.push(Phrase::new(
            "look.protein-coagulated",
            "the protein in {material} has denatured and coagulated into an opaque white solid",
            vec![(
                "material".to_string(),
                Slot::term("material", protein.material),
            )],
        ));
    }
    if vessel.contents.iter().any(|p| {
        p.species.0 == "chalcanthite"
            && p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
    }) {
        parts.push(Phrase::bare(
            "look.crystal-parallelogram",
            "the blue crystals are little parallelograms",
        ));
    }
    if vessel.contents.iter().any(|p| {
        p.species.0 == "stearic_acid"
            && p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
    }) {
        parts.push(Phrase::bare(
            "look.fatty-acid-precipitate",
            "a light-coloured fatty-acid precipitate separates from the soap solution",
        ));
    }
    // Fresh iron(III) hydroxide is the yellow-brown gelatinous precipitate
    // every school manual calls it, not the generic orange the reflectance
    // RGB rounds to; copper(II) hydroxide is the pale blue solid that a
    // copper sulfate/carbonate mixture shows, not its sky-blue RGB read as
    // blue-green. Both keep the same deposited-solid bookkeeping and only
    // the named solid gets its standard descriptive colour word.
    let iron_hydroxide = deposits
        .iter()
        .any(|(name, _)| name == "iron(III) hydroxide");
    let copper_hydroxide = deposits
        .iter()
        .any(|(name, _)| name == "copper(II) hydroxide");
    if iron_hydroxide {
        parts.push(Phrase::new(
            if has_liquid {
                "look.feoh3-precipitate"
            } else {
                "look.feoh3-precipitate-dry"
            },
            if has_liquid {
                "a yellow-brown precipitate of iron(III) hydroxide is at the bottom"
            } else {
                "there is a yellow-brown precipitate of iron(III) hydroxide"
            },
            Vec::new(),
        ));
    }
    if copper_hydroxide {
        parts.push(Phrase::new(
            if has_liquid {
                "look.cuoh2-precipitate"
            } else {
                "look.cuoh2-precipitate-dry"
            },
            if has_liquid {
                "a pale blue precipitate of copper(II) hydroxide is at the bottom"
            } else {
                "there is a pale blue precipitate of copper(II) hydroxide"
            },
            Vec::new(),
        ));
    }
    let other_deposits: Vec<(String, Colour)> = deposits
        .iter()
        .filter(|(name, _)| name != "iron(III) hydroxide" && name != "copper(II) hydroxide")
        .cloned()
        .collect();
    if !other_deposits.is_empty() {
        let list = coloured_list(&other_deposits);
        parts.push(if has_liquid {
            Phrase::new(
                "look.deposit-in-liquid",
                "there is {what} at the bottom",
                vec![("what".to_string(), list)],
            )
        } else if let Some(place) = &place {
            Phrase::new(
                "look.deposit-dry-in",
                "there is {what} {place}",
                vec![
                    ("what".to_string(), list),
                    ("place".to_string(), place.clone()),
                ],
            )
        } else {
            Phrase::new(
                "look.deposit-dry",
                "there is {what} in the beaker",
                vec![("what".to_string(), list)],
            )
        });
        let has_dry_solid = |key: &str| {
            vessel.contents.iter().any(|p| {
                p.species.0 == key && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
            })
        };
        if !has_liquid && has_dry_solid("NaCl") {
            parts.push(Phrase::bare(
                "look.crystal-cubic",
                "the tiny crystals are cubes",
            ));
        }
    }
    // A shallow open dish of lime water exposed to air grows a matte
    // calcium-carbonate skin from absorbed atmospheric CO2. This is a
    // bounded surface observable: no channels are drawn, and rocking or
    // stirring is not required to show the skin.
    let atmospheric_chalk_moles: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "CaCO3" && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    if has_liquid
        && matches!(vessel.headspace, crate::vessel::Headspace::Open)
        && atmospheric_chalk_moles > 0.0
        && atmospheric_chalk_moles <= 5.0e-6
        && !vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "Ca(OH)2" && p.phase == Phase::Solid && p.moles.0 > 0.0)
    {
        parts.push(Phrase::bare(
            "look.carbonate-skin",
            "a matte skin of calcium carbonate covers the surface, with channels where it has broken",
        ));
    }
    // A powder that sits ON the water is at the top of it too, and it is
    // named by its recipe rather than by a species: the grains are
    // conserved unresolved matter, which is exactly why nothing was
    // saying they were there.
    for float in crate::material::surface_floaters(vessel) {
        let material = Slot::term("material", float.material);
        parts.push(if float.coverage >= 0.999 {
            Phrase::new(
                "look.surface-skin",
                "a skin of {material} covers the surface",
                vec![("material".to_string(), material)],
            )
        } else {
            Phrase::new(
                "look.surface-grains",
                "grains of {material} float on the surface",
                vec![("material".to_string(), material)],
            )
        });
    }
    if crate::tannin::colour(vessel) == crate::tannin::TanninColour::Lightened {
        parts.push(Phrase::bare(
            "look.tannin-lightened",
            "the black ink has lightened and a fine brownish precipitate hangs in the liquid",
        ));
    }
    if crate::tannin::colour(vessel) == crate::tannin::TanninColour::HeldByOxalate {
        parts.push(Phrase::bare(
            "look.tannin-iron-in-oxalate",
            "the black ink has lightened because oxalate holds its iron in a soluble complex",
        ));
    }
    // KID-19b: and what is lighter than the liquid is at the top of it.
    if !floats.is_empty() && has_liquid {
        parts.push(Phrase::new(
            "look.floats-on-top",
            "{what} floats on top",
            vec![("what".to_string(), coloured_list(floats))],
        ));
    }
    // A named object is governed by its whole-object bulk density. Comparing
    // only its resolved ingredients gets porous pumice, foam and fruit wrong:
    // the trapped air that lowers their bulk density is not a species.
    for solid in crate::material::conserved_unresolved_solids(vessel) {
        if crate::material::is_surface_tension_object(&solid.recipe_id) {
            continue;
        }
        let position = liquid_density
            .zip(solid.bulk_density_g_per_ml)
            .map(|(liquid, object)| object < liquid);
        let what = Slot::phrase(coloured(
            &solid.colour_word,
            Slot::term("material", solid.material.clone()),
        ));
        parts.push(piece_clause(has_liquid, position, what, place.as_ref()));
    }
    for object in crate::material::bulk_solid_objects(vessel) {
        // Role-backed conserved solids were already described above with
        // their reviewed colour; do not name the same raisin twice.
        if crate::material::conserved_unresolved_solids(vessel)
            .iter()
            .any(|solid| solid.recipe_id == object.recipe_id)
        {
            continue;
        }
        let position = liquid_density.map(|liquid| object.bulk_density_g_per_ml < liquid);
        parts.push(piece_clause(
            has_liquid,
            position,
            Slot::term("material", object.material),
            place.as_ref(),
        ));
    }
    // Whole coherent objects (a naked egg, a slice of apple) live in
    // material_objects rather than the unresolved-material list. A density
    // comparison still tells whether the piece floats or sits at the bottom;
    // without one it is named, with no colour or buoyancy invented.
    for object in &vessel.material_objects {
        let recipe = crate::material::lookup_versioned(&object.recipe_id, object.recipe_version);
        let name = recipe
            .as_ref()
            .map_or_else(|| object.material.clone(), |recipe| recipe.name.clone());
        let position = recipe
            .as_ref()
            .and_then(|recipe| recipe.bulk_density.as_ref())
            .and_then(|density| liquid_density.map(|liquid| density.value < liquid));
        parts.push(piece_clause(
            has_liquid,
            position,
            Slot::term("material", name),
            place.as_ref(),
        ));
        // A fresh cut has nothing to report yet.
        let percent = (object.state.browned_fraction * 100.0).round();
        let browns = recipe.as_ref().is_some_and(|recipe| {
            recipe
                .roles
                .iter()
                .any(|role| matches!(role, crate::material::MaterialRole::BrowningSurface))
        });
        if browns && percent >= 1.0 {
            // This is the stored bounded surface response, not an inferred
            // RGB colour, enzyme mechanism or food-safety assessment.
            parts.push(Phrase::new(
                "look.prepared-surface-browned",
                "its cut surface is {percent}% browned",
                vec![("percent".to_string(), Slot::number(format!("{percent:.0}")))],
            ));
        }
    }
    // A vessel that is not empty and has nothing to look at.
    //
    // A sealed flask of warm gas is the case: no liquid, no solid, nothing
    // drawn — and the description was the single character ".", because
    // `parts` was empty and the old code appended a full stop to the join
    // regardless. `tools/…` conformance requires `words` to be non-empty
    // and was satisfied by that full stop for as long as it existed, which
    // is a gate passing on a string with no content in it.
    //
    // "Nothing to see" is the true sentence, not a placeholder: this bench
    // does not colour a gas, so a flask of it looks like an empty flask
    // and saying so is the honest answer rather than the absent one.
    parts.extend(thermal_clauses(vessel));
    parts.extend(crate::food::clauses(vessel));
    let base_empty = parts.is_empty();
    parts.extend(crate::electrochem::clauses(vessel));
    parts.extend(crate::chemiluminescence::clauses(vessel));
    parts.extend(crate::paper::clauses(vessel));
    parts.extend(crate::surface_tension::clauses(vessel));
    parts.extend(crate::kit_apparatus::clauses(vessel));
    parts.extend(crate::locality::clauses(vessel));
    parts.extend(crate::apparatus_geometry::clauses(vessel));
    if base_empty && parts.is_empty() {
        parts.push(match &place {
            Some(place) => Phrase::new(
                "look.nothing-visible-in",
                "there is nothing to see {place}",
                vec![("place".to_string(), place.clone())],
            ),
            None => Phrase::bare(
                "look.nothing-visible",
                "there is nothing to see in the beaker",
            ),
        });
    }
    parts
}

/// State-driven observations from the generic thermal/phase models.
fn thermal_clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    out.extend(crate::thermal_chemistry::dissolution_clauses(vessel));
    for (acid, key, en) in [
        (
            "HCl",
            "look.fumes-hydrogen-chloride",
            "sharp-smelling white fumes of hydrogen chloride drift out of the mouth and turn moist blue litmus paper red",
        ),
        (
            "HBr",
            "look.fumes-hydrogen-bromide",
            "sharp-smelling white fumes of hydrogen bromide drift out of the mouth and turn moist blue litmus paper red",
        ),
    ] {
        let ml: f64 = vessel
            .gas_evolution
            .iter()
            .filter(|gas| gas.species.0 == acid)
            .map(|gas| gas_volume_ml(gas.moles, vessel.temperature.0))
            .sum();
        if ml >= BUBBLES_VISIBLE_ML {
            out.push(Phrase::bare(key, en));
        }
    }
    let bisulfate_held = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "NaHSO4" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum::<f64>()
        > crate::OBSERVABLE_MOLES;
    if bisulfate_held
        && vessel
            .thermal_state
            .unpriced_melts
            .iter()
            .any(|key| key == "NaHSO4")
    {
        if crate::thermal_chemistry::bisulfate_melt_yellow_brown(vessel) {
            out.push(Phrase::bare(
                "look.bisulfate-iron-melt-yellow-brown",
                "the sodium bisulfate and iron oxide mixture has melted to a yellow-brown melt giving off pungent sulfur dioxide vapour",
            ));
        } else {
            out.push(Phrase::bare(
                "look.bisulfate-melt-clear",
                "the sodium bisulfate has melted to a clear molten salt",
            ));
        }
    }
    let overburned =
        crate::thermal_chemistry::overburned_anhydrite_moles(vessel) > crate::OBSERVABLE_MOLES;
    if overburned && vessel.liquid_volume().0 > 1e-9 {
        out.push(Phrase::bare(
            "look.overburned-anhydrite-non-setting-paste",
            "the over-burned anhydrite mixed with water forms a loose non-setting paste that does not harden again into a solid",
        ));
    }
    if vessel.thermal_state.hot_contact_hiss {
        if vessel.thermal_state.copper_reduced_from_oxide {
            out.push(Phrase::bare(
                "look.hot-copper-oxide-hiss",
                "the hot black copper(II) oxide hisses sharply as the alcohol strikes it, and gas bubbles hiss away from the shiny copper",
            ));
        } else {
            out.push(Phrase::bare(
                "look.hot-solid-hiss",
                "the hot solid hisses sharply as the liquid strikes it",
            ));
        }
    }
    let solid_moles = |key: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
            .map(|p| p.moles.0)
            .sum()
    };
    if crate::thermal_chemistry::gypsum_paste_hardened(vessel) {
        out.push(Phrase::bare(
            "look.plaster-set-hard",
            "the plaster paste has set into a completely hard solid",
        ));
    } else if crate::thermal_chemistry::gypsum_paste_thick(vessel) {
        out.push(Phrase::bare(
            "look.plaster-thick-paste",
            "the plaster mixed with a little water forms a thick white paste",
        ));
    }
    if crate::thermal_chemistry::lime_paste_hardened(vessel) {
        out.push(Phrase::bare(
            "look.lime-paste-hard",
            "the white lime paste has set hard into shaped solid balls of mortar",
        ));
    }
    if crate::thermal_chemistry::protein_charred(vessel) {
        out.push(Phrase::bare(
            "look.protein-charred",
            "the coagulated protein has fried to a crisp and turned black in the flame",
        ));
    }
    if crate::thermal_chemistry::starch_iodine_cooling_front(vessel) {
        out.push(Phrase::bare(
            "look.starch-iodine-cooling-front",
            "the blue-black starch-iodine colour returns in the lower part of the tube with a clear boundary above it",
        ));
    } else if crate::thermal_chemistry::starch_iodine_hot_bleached(vessel) {
        out.push(Phrase::bare(
            "look.starch-iodine-hot-bleached",
            "heating has bleached the blue-black starch-iodine colour away",
        ));
    }
    if vessel.thermal_state.sugar_ignition_barrier
        && solid_moles("sucrose") > crate::OBSERVABLE_MOLES
    {
        out.push(Phrase::bare(
            "look.sugar-ignition-barrier",
            "the plain crystalline sugar does not catch from the burning match and stays white; a sugar piece held to a match is difficult or impossible to light",
        ));
    }
    if vessel.thermal_state.sucrose_charred {
        out.push(Phrase::bare(
            "look.sugar-charred",
            "the sugar melts into a foaming yellow mass that turns brown and darker to a black porous carbon residue, giving off vapour",
        ));
        if solid_moles("Na2CO3") > crate::OBSERVABLE_MOLES
            || solid_moles("NaHCO3") > crate::OBSERVABLE_MOLES
        {
            out.push(Phrase::bare(
                "look.sugar-soda-carbon-snake",
                "the burning sugar-baking soda mixture puffs up into black carbon balls and a growing crumbly black carbon mass",
            ));
        }
    } else if vessel.thermal_state.sucrose_caramelized
        && solid_moles("caramel") <= crate::OBSERVABLE_MOLES
    {
        out.push(Phrase::bare(
            "look.sugar-caramelized",
            "the sugar has melted into a foaming yellow-brown caramel that darkens and gives off vapour",
        ));
    }
    if vessel.thermal_state.dry_residue_charred {
        out.push(Phrase::bare(
            "look.dry-residue-charred",
            "the heated residue has turned brown to black and gives off a burning smell",
        ));
    }
    if vessel.thermal_state.bisulfate_fusion {
        if vessel.temperature.0 >= 455.0 {
            out.push(Phrase::bare(
                "look.bisulfate-fusion-melt",
                "the fused salt is a gray to bluish-green melt, giving off pungent sulfur dioxide vapour",
            ));
        } else {
            out.push(Phrase::bare(
                "look.bisulfate-fusion-solid",
                "after cooling the gray to bluish-green fused salt has hardened into a solid mass",
            ));
        }
    }
    if vessel.thermal_state.copper_reduced_from_oxide
        && solid_moles("Cu") > crate::OBSERVABLE_MOLES
        && solid_moles("CuO") <= crate::OBSERVABLE_MOLES
    {
        out.push(Phrase::bare(
            "look.copper-oxide-reduced-shiny",
            "the black copper(II) oxide has been reduced back to shiny metallic copper with gas bubbles",
        ));
    }
    let aqueous = |key: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
            .map(|p| p.moles.0)
            .sum()
    };
    if solid_moles("Cu") > crate::OBSERVABLE_MOLES
        && solid_moles("Fe") > crate::OBSERVABLE_MOLES
        && aqueous("Fe+2") > crate::OBSERVABLE_MOLES
    {
        out.push(Phrase::bare(
            "look.copper-plated-on-iron",
            "a reddish-brown coating of copper plates out onto the iron, which is partly eaten away",
        ));
    }
    if solid_moles("CuCl2") > crate::OBSERVABLE_MOLES
        && solid_moles("Cu") > crate::OBSERVABLE_MOLES
        && vessel.temperature.0 >= 373.0
    {
        out.push(Phrase::bare(
            "look.copper-chloride-green-flame",
            "the black copper(II) oxide is gone, shiny copper is revealed and the flame burns green where copper(II) chloride volatilises",
        ));
    }
    out
}

/// Where "in the beaker" is, said with the vessel's own noun (D9,
/// 2026-12-01 sweep: a crucible was called "the beaker").
///
/// `None` for the beaker itself and for any label that is not a drawable
/// kind, which keep the original beaker clauses word for word. The place is
/// a term of the `in-vessel` table rather than "in the {vessel}", because
/// German and French inflect it with the noun (im Tiegel, dans
/// l'éprouvette).
fn vessel_place(vessel: &Vessel) -> Option<Slot> {
    let kind = crate::vessel::VESSEL_KINDS
        .iter()
        .map(|(kind, _)| *kind)
        .find(|kind| *kind == vessel.label && *kind != "beaker")?;
    let name = crate::vessel::glassware_name(kind);
    Some(Slot::term("in-vessel", format!("in the {name}")))
}

/// `{colour} {name}` — one clause, because the two words are not
/// independent.
///
/// French orders them the other way and German inflects the colour to the
/// noun's gender. Both are expressible as a template and neither is
/// expressible by translating the colour on its own, which is why this is
/// a key rather than a `format!`.
fn coloured(colour: &str, name: Slot) -> Phrase {
    Phrase::new(
        "look.coloured",
        "{colour} {name}",
        vec![
            ("colour".to_string(), Slot::term("appearance", colour)),
            ("name".to_string(), name),
        ],
    )
}

fn coloured_list(items: &[(String, Colour)]) -> Slot {
    Slot::List {
        items: items
            .iter()
            .map(|(name, colour)| {
                Slot::phrase(coloured(
                    colour_word(colour, true),
                    Slot::term("species", name.clone()),
                ))
            })
            .collect(),
    }
}

/// Where a named object sits, if anywhere: floating, sunk, or simply here.
fn piece_clause(
    has_liquid: bool,
    floats: Option<bool>,
    what: Slot,
    place: Option<&Slot>,
) -> Phrase {
    let mut slots = vec![("what".to_string(), what)];
    match (has_liquid, floats) {
        (true, Some(true)) => Phrase::new(
            "look.piece-floats",
            "a piece of {what} floats on top",
            slots,
        ),
        (true, Some(false)) => Phrase::new(
            "look.piece-bottom",
            "a piece of {what} is at the bottom",
            slots,
        ),
        _ => match place {
            Some(place) => {
                slots.push(("place".to_string(), place.clone()));
                Phrase::new("look.piece-here-in", "a piece of {what} is {place}", slots)
            }
            None => Phrase::new(
                "look.piece-here",
                "a piece of {what} is in the beaker",
                slots,
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    fn vessel_with(items: &[(&str, f64, Phase)]) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        for (key, moles, phase) in items {
            v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
        }
        v
    }

    /// Sweep D, G-D2: a crucible of molten copper(I) oxide is a melt whose
    /// colour this bench does not know, not a "colourless and clear" liquid.
    #[test]
    fn a_melt_of_a_solid_is_not_called_colourless() {
        let mut v = vessel_with(&[("Cu2O", 0.005, Phase::Liquid)]);
        v.temperature = Kelvin(1600.0);
        let a = observe(&v);
        assert!(a.words.contains("melt of"), "{}", a.words);
        assert!(!a.words.contains("colourless"), "{}", a.words);
        // Water beside it: the ordinary words stand.
        let w = vessel_with(&[("water", 2.0, Phase::Liquid)]);
        assert!(observe(&w).words.contains("colourless"));
    }

    /// D9 (2026-12-01 sweep): a dry crucible is called a crucible, in
    /// every language; the beaker keeps its original clause.
    #[test]
    fn a_crucible_is_not_called_the_beaker() {
        let mut crucible = Vessel::new(VesselId(0), "crucible");
        crucible.deposit(SpeciesId::new("CuO"), Moles(0.01), Phase::Solid);
        let look = observe(&crucible);
        assert!(look.words.contains("in the crucible"), "{}", look.words);
        assert!(!look.words.contains("beaker"), "{}", look.words);
        let de = compose(&look.clauses, Locale::parse("de"));
        assert!(de.contains("Tiegel"), "{de}");
        let fr = compose(&look.clauses, Locale::parse("fr"));
        assert!(fr.contains("creuset"), "{fr}");

        let mut beaker = Vessel::new(VesselId(0), "beaker");
        beaker.deposit(SpeciesId::new("CuO"), Moles(0.01), Phase::Solid);
        assert!(observe(&beaker)
            .clauses
            .iter()
            .any(|c| c.key == "look.deposit-dry"));
        for (kind, _) in crate::vessel::VESSEL_KINDS {
            let v = Vessel::new(VesselId(0), *kind);
            let words = compose(&observe(&v).clauses, Locale::parse("de"));
            assert!(!words.contains("in the"), "{kind}: {words}");
        }
    }

    /// D9 (2026-12-01 sweep): a trace of gas is not bubbles; a visible
    /// volume is.
    #[test]
    fn trace_gas_is_not_bubbles_but_a_visible_volume_is() {
        let looks = |o2: f64| {
            let v = vessel_with(&[("water", 2.775, Phase::Liquid), ("O2", o2, Phase::Gas)]);
            observe(&v).clauses.iter().any(|c| c.key == "look.bubbling")
        };
        assert!(!looks(2.1e-6), "2 µmol O2 (0.05 mL) is not bubbling");
        assert!(looks(1e-4), "0.1 mmol O2 (2.4 mL) is");
        assert!((gas_volume_ml(1.0, 273.15) - 22_413.97).abs() < 0.1);
    }

    /// Silver bromide is the cream halide precipitate; silver iodide, a
    /// more saturated yellow, stays yellow (sweep S7).
    #[test]
    fn silver_bromide_is_cream_and_silver_iodide_yellow() {
        let agbr = species::lookup(&SpeciesId::new("AgBr"))
            .unwrap()
            .colour
            .unwrap();
        let agi = species::lookup(&SpeciesId::new("AgI"))
            .unwrap()
            .colour
            .unwrap();
        assert_eq!(colour_word(&agbr, true), "cream");
        assert_eq!(colour_word(&agi, true), "yellow");
        // A solution of the same tint is not called cream.
        assert_ne!(colour_word(&agbr, false), "cream");
    }

    /// Zinc oxide is drawn yellow hot and white cold (sweep S7).
    #[test]
    fn zinc_oxide_is_yellow_only_when_hot() {
        let mut v = vessel_with(&[("ZnO", 0.01, Phase::Solid)]);
        let cold = observe(&v);
        assert!(cold.words.contains("white"), "{}", cold.words);
        assert!(!cold.words.contains("yellow"), "{}", cold.words);
        v.temperature = Kelvin(1173.15);
        let hot = observe(&v);
        assert!(hot.words.contains("yellow"), "{}", hot.words);
        assert!(thermochromic_colour("ZnO", 1000.0).is_none());
        assert!(thermochromic_colour("CuO", 1173.15).is_none());
    }

    #[test]
    fn water_is_colourless_and_clear() {
        let a = observe(&vessel_with(&[("water", 5.55, Phase::Liquid)]));
        assert!(a.words.contains("colourless"), "{}", a.words);
        assert!(a.words.contains("clear"), "{}", a.words);
        assert!(a.cloudiness < 0.01);
    }

    #[test]
    fn copper_sulfate_solution_is_blue() {
        let a = observe(&vessel_with(&[
            ("water", 5.55, Phase::Liquid),
            ("Cu+2", 0.05, Phase::Aqueous),
        ]));
        let c = a.liquid.expect("a colour");
        assert!(c.b > c.r, "blue channel dominates: {c:?}");
        assert!(a.words.contains("blue"), "{}", a.words);
    }

    #[test]
    fn a_short_path_azure_copper_solution_is_not_blue_green() {
        let mut v = Vessel::new(VesselId(1), "tube");
        v.deposit(SpeciesId::new("water"), Moles(0.5534), Phase::Liquid);
        v.deposit(SpeciesId::new("Cu+2"), Moles(0.00313), Phase::Aqueous);
        v.deposit(SpeciesId::new("SO4-2"), Moles(0.00313), Phase::Aqueous);
        let a = observe(&v);
        assert_eq!(
            colour_word(&a.liquid.expect("a colour"), false),
            "blue",
            "{}",
            a.words
        );
    }

    #[test]
    fn permanganate_is_visible_at_a_tiny_concentration() {
        // The point of the strength parameter: you can see permanganate at
        // a concentration where copper would be invisible.
        let faint = observe(&vessel_with(&[
            ("water", 5.55, Phase::Liquid),
            ("MnO4-", 0.00001, Phase::Aqueous),
        ]));
        assert_ne!(colour_word(&faint.liquid.unwrap(), false), "colourless");

        let copper_same = observe(&vessel_with(&[
            ("water", 5.55, Phase::Liquid),
            ("Cu+2", 0.00001, Phase::Aqueous),
        ]));
        assert_eq!(
            colour_word(&copper_same.liquid.unwrap(), false),
            "colourless"
        );
    }

    /// A plated metal is the most visible thing in the beaker and the
    /// least cloudy.
    ///
    /// Displaced copper grows on the surface it came out on, or settles as
    /// a coherent sponge; it does not hang in the water. Counting every
    /// solid as turbidity made a magnesium ribbon in copper sulfate report
    /// a liquid "so cloudy you cannot see through it", which is the one
    /// thing that beaker is not.
    #[test]
    fn a_plated_metal_does_not_cloud_the_liquid() {
        let a = observe(&vessel_with(&[
            ("water", 5.55, Phase::Liquid),
            ("Cu", 0.01, Phase::Solid),
        ]));
        assert!(a.cloudiness < 0.01, "cloudiness {}", a.cloudiness);
        assert!(!a.words.contains("cloudy"), "{}", a.words);
        // Still seen, still named — it is the deposit, not a suspension.
        assert!(a.words.contains("copper"), "{}", a.words);
    }

    #[test]
    fn a_black_suspension_is_not_a_white_cloud() {
        // Charred sugar in a little liquid (sweep E, G-E15): the cloud is
        // carbon, and carbon is black.
        let a = observe(&vessel_with(&[
            ("water", 0.1, Phase::Liquid),
            ("C", 0.1, Phase::Solid),
        ]));
        assert!(a.cloudiness > 0.6, "cloudiness {}", a.cloudiness);
        assert!(!a.words.contains("white"), "{}", a.words);
        assert!(a.words.contains("black"), "{}", a.words);
    }

    /// GUI-139: a cloud is the colour of the powder that makes it, whether or
    /// not anything has settled it yet, and only a white powder makes a white
    /// one.
    #[test]
    fn a_coloured_precipitate_is_not_a_white_cloud() {
        let word = |key: &str| {
            let v = vessel_with(&[("water", 5.55, Phase::Liquid), (key, 0.01, Phase::Solid)]);
            let a = observe(&v);
            assert!(a.cloudiness > 0.6, "{key}: cloudiness {}", a.cloudiness);
            seen_liquid_word(&v).unwrap_or_else(|| panic!("{key}: no colour in {}", a.words))
        };
        assert_eq!(word("PbI2"), "yellow");
        assert_eq!(word("AgCl"), "white");
        for key in ["Fe(OH)3", "Cu(OH)2", "Ni(OH)2"] {
            assert!(
                !["white", "colourless"].contains(&word(key).as_str()),
                "{key}"
            );
        }
    }

    #[test]
    fn a_precipitate_makes_it_cloudy() {
        let a = observe(&vessel_with(&[
            ("water", 5.55, Phase::Liquid),
            ("AgCl", 0.01, Phase::Solid),
        ]));
        assert!(a.cloudiness > 0.1, "cloudiness {}", a.cloudiness);
        assert!(a.words.contains("cloudy"), "{}", a.words);
        assert!(a.words.contains("silver chloride"), "{}", a.words);
    }

    #[test]
    fn permanganate_goes_from_pink_to_purple_as_it_concentrates() {
        // The payoff of computing colour from a spectrum rather than
        // tinting: one substance, one ε(λ), and the *word* changes with
        // concentration exactly as it does in a beaker.
        let word_at = |c: f64| {
            let a = observe(&vessel_with(&[
                ("water", 55.5, Phase::Liquid),
                ("MnO4-", c, Phase::Aqueous),
            ]));
            colour_word(&a.liquid.expect("a colour"), false)
        };
        assert_eq!(word_at(1e-5), "pink", "dilute permanganate is pink");
        assert_eq!(
            word_at(1e-3),
            "purple",
            "concentrated permanganate is purple"
        );
    }

    #[test]
    fn an_empty_beaker_says_so() {
        let a = observe(&Vessel::new(VesselId(0), "beaker"));
        assert!(a.words.contains("empty"));
    }
}
