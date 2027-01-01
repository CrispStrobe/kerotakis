//! EXP-33: melting-point and boiling-point apparatus and purity verdict
//! readback.

use serde::{Deserialize, Serialize};

use crate::species::{Phase, SpeciesId};
use crate::vessel::Vessel;

use super::{InstrumentContract, InstrumentMode, Reading};

// ── EXP-33: the melting-point apparatus ────────────────────────────

/// Which transition the apparatus is set up to find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionRead {
    /// A capillary of dry solid in the block: the melting point.
    Melting,
    /// A flask of liquid with a thermometer in the vapour: the boiling point.
    Boiling,
}

impl TransitionRead {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Melting => "melting point",
            Self::Boiling => "boiling point",
        }
    }
    /// The phase the technique needs in the sample holder.
    fn wanted_phase(&self) -> Phase {
        match self {
            Self::Melting => Phase::Solid,
            Self::Boiling => Phase::Liquid,
        }
    }
}

/// Why the apparatus did or did not produce a sharp number.
///
/// The refusals are the pedagogy. "Mixture: no sharp point" is the single
/// most useful thing a melting-point apparatus tells a chemist, and a bench
/// that answered a mixture with the pure substance's constant would be
/// teaching the opposite of the lesson.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PurityVerdict {
    /// One substance, and the registry has its transition temperature.
    Pure,
    /// More than one substance in the sample holder.
    Mixture,
    /// One substance, but wet — or dissolved in something. The technique
    /// needs an isolated sample, and packing a damp solid is the classic
    /// way to get a low, broad, wrong answer.
    NotIsolated,
    /// One substance, isolated, but no transition temperature is curated.
    NoData,
    /// One material that has no melting point but a sourced melting RANGE
    /// (a wax blend, a semicrystalline polymer): `range_c` carries it and
    /// `value_c` stays empty, because there is no point to report.
    MeltingRange,
    /// Nothing of the right phase is in the vessel at all.
    NothingToTest,
}

/// The threshold above which a second substance stops being a trace and
/// starts being a mixture, as a mole fraction of the sample.
///
/// A stated model choice, deliberately stricter than a real apparatus: a
/// capillary broadens visibly somewhere near a mole per cent, so refusing
/// at a tenth of one errs towards calling a sample impure. The engine would
/// rather withhold a sharp number it is not entitled to than print one.
pub const PURITY_TRACE_FRACTION: f64 = 1e-3;

/// What the apparatus found. Everything the renderer needs, including the
/// citation — a transition temperature is curated data, and a number shown
/// without the book it came from is not evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionReading {
    pub kind: TransitionRead,
    pub verdict: PurityVerdict,
    /// The one substance in the holder, where there is one.
    pub species: Option<SpeciesId>,
    /// The temperature in °C, where the apparatus is entitled to one.
    pub value_c: Option<f64>,
    /// What the sample actually does there — it is not always melting.
    pub outcome: Option<crate::species::TransitionOutcome>,
    /// Per-record citation for `value_c`.
    pub source: Option<String>,
    /// Everything of the wanted phase, in registry order. For a mixture this
    /// is the answer: these are the things that are in the way.
    pub components: Vec<SpeciesId>,
    /// The lowest pure melting point among the components — for a mixture
    /// that is miscible in the melt, the bound its own range begins below
    /// (direction only; see `boundary`); for an immiscible blend, simply
    /// the lowest component's own value, NOT a depressed onset.
    pub lowest_component_c: Option<f64>,
    /// What the reading does NOT claim.
    pub boundary: Option<String>,
    /// The phase the sample is actually in while it is read. Equal to the
    /// technique's wanted phase in the classic case; different when the
    /// apparatus reports the curated constant of a sample that is already
    /// past it (a liquid alcohol's melting point, a solid alcohol's boiling
    /// point). The renderer states it, so a value is never mistaken for an
    /// observed crossing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_phase: Option<Phase>,
    /// The sourced lower end of a `MeltingRange`, °C, where one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range_low_c: Option<f64>,
    /// The sourced upper end of a `MeltingRange`, °C: nothing of the
    /// material stays solid above it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range_high_c: Option<f64>,
    /// A mixture whose components are all sourced as immiscible in the
    /// melt (`melting_range::IMMISCIBLE_MELTS`): each melts over its own
    /// range and the blend is NOT depressed below its lowest component.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub immiscible_blend: bool,
}

/// The phases, in priority order, the apparatus takes its sample from when
/// nothing of the technique's own phase is in the vessel: the other
/// condensed phase first, then gas. Dissolved matter is never the sample —
/// it is what makes a sample "not isolated".
fn fallback_phases(kind: TransitionRead) -> [Phase; 2] {
    match kind {
        TransitionRead::Melting => [Phase::Liquid, Phase::Gas],
        TransitionRead::Boiling => [Phase::Solid, Phase::Gas],
    }
}

/// What this apparatus is and is not, said once so every register can say it.
pub const APPARATUS_BOUNDARY: &str =
    "the block does not simulate the melt: it reports the curated literature constant for \
     the substance the bench knows is in the capillary, to the precision a school apparatus \
     resolves. A real determination is the evidence for an identity; here the identity is \
     the evidence for the number, and only the refusals are computed from the sample";

/// The mixture refusal's own boundary — the one number this bench will not
/// invent.
pub const MIXTURE_BOUNDARY: &str =
    "the direction is claimed only for components that dissolve in each other's melt (a \
     solution or eutectic system): such a mixture melts below its lowest-melting pure \
     component and over a range, not at a point. Components that do not mix when molten \
     (most polymer pairs) are not depressed: each melts over its own range. The SIZE of the \
     depression is not claimed — that needs the cryoscopic constant and enthalpy of fusion \
     of the major component, and this registry curates neither for solids other than water";

/// The boundary of a blend whose components are all sourced as immiscible
/// in the melt (po-009): no depression law applies.
pub const IMMISCIBLE_BLEND_BOUNDARY: &str =
    "these components are immiscible in the melt, so the blend is not a solution and no \
     melting-point depression is claimed: each component melts over its own range as it \
     would alone, and the blend shows each component's own melting rather than one lowered \
     transition. A single returned value is not evidence of miscibility";

/// Read a melting or boiling point off a vessel.
///
/// The whole method is: find out whether the sample is one substance, and
/// only then look the constant up.
pub fn read_transition(vessel: &Vessel, kind: TransitionRead) -> TransitionReading {
    // The sample is what is in the technique's own phase. Where there is
    // none, the apparatus still reports the curated constant of what IS
    // there — a liquid's melting point, a solid's boiling point — and says
    // which phase the sample is in (transition-points lane, 2026-11-10):
    // "nothing to test" for a beaker of isopropanol answered a question
    // the registry can answer. In that fallback only dissolved matter makes
    // the sample impure; a gas headspace beside a condensed sample does not.
    let collect = |phase: Phase, impure: &dyn Fn(Phase) -> bool| {
        let mut holder: Vec<(SpeciesId, f64)> = Vec::new();
        let mut elsewhere = 0.0f64;
        for p in &vessel.contents {
            if p.moles.0 <= 0.0 {
                continue;
            }
            if p.phase == phase {
                match holder.iter_mut().find(|(s, _)| *s == p.species) {
                    Some((_, n)) => *n += p.moles.0,
                    None => holder.push((p.species.clone(), p.moles.0)),
                }
            } else if impure(p.phase) {
                elsewhere += p.moles.0;
            }
        }
        (holder, elsewhere)
    };
    let wanted = kind.wanted_phase();
    let (mut holder, mut elsewhere) = collect(wanted, &|_| true);
    let mut sample_phase = wanted;
    if holder.is_empty() {
        for phase in fallback_phases(kind) {
            let (h, e) = collect(phase, &|q| q == Phase::Aqueous);
            if !h.is_empty() {
                holder = h;
                elsewhere = e;
                sample_phase = phase;
                break;
            }
        }
    }
    let total: f64 = holder.iter().map(|(_, n)| n).sum();
    let mut reading = TransitionReading {
        kind,
        verdict: PurityVerdict::NothingToTest,
        species: None,
        value_c: None,
        outcome: None,
        source: None,
        components: holder.iter().map(|(s, _)| s.clone()).collect(),
        lowest_component_c: None,
        boundary: None,
        sample_phase: None,
        range_low_c: None,
        range_high_c: None,
        immiscible_blend: false,
    };
    if total <= 0.0 {
        return reading;
    }
    reading.sample_phase = Some(sample_phase);

    // The lowest pure point among whatever is in the holder — the mixture
    // message's one grounded number, and harmless to compute either way.
    reading.lowest_component_c = holder
        .iter()
        .filter_map(|(s, _)| {
            let curated = crate::species::lookup(s)?
                .transitions
                .and_then(|t| match kind {
                    TransitionRead::Melting => t.melting_reading(),
                    TransitionRead::Boiling => t.boiling_reading(),
                });
            let k = match (curated, kind) {
                (Some((k, _)), _) => k,
                // A material with a sourced melting RANGE melts from its
                // lower bound, which is the honest bound for a blend.
                (None, TransitionRead::Melting) => {
                    let row = crate::melting_range::range(&s.0)?;
                    row.lower_k.unwrap_or(row.upper_k)
                }
                (None, TransitionRead::Boiling) => return None,
            };
            Some(k - 273.15)
        })
        .fold(None, |acc: Option<f64>, c| {
            Some(acc.map_or(c, |a| a.min(c)))
        });

    let significant: Vec<&(SpeciesId, f64)> = holder
        .iter()
        .filter(|(_, n)| n / total > PURITY_TRACE_FRACTION)
        .collect();
    if significant.len() > 1 {
        reading.verdict = PurityVerdict::Mixture;
        let keys: Vec<&str> = significant.iter().map(|(s, _)| s.0.as_str()).collect();
        if crate::melting_range::all_immiscible(&keys) {
            reading.immiscible_blend = true;
            reading.boundary = Some(IMMISCIBLE_BLEND_BOUNDARY.to_string());
        } else {
            reading.boundary = Some(MIXTURE_BOUNDARY.to_string());
        }
        return reading;
    }
    let (only, _) = significant
        .first()
        .copied()
        .expect("a positive total has at least one significant component");
    reading.species = Some(only.clone());

    // Anything of another phase in the same vessel means the sample was not
    // isolated: a damp solid, or a liquid with something dissolved in it.
    // Both give a low, broad, wrong answer on a real bench, which is why the
    // technique insists on a dry, isolated sample rather than tolerating one.
    if elsewhere > 0.0 {
        reading.verdict = PurityVerdict::NotIsolated;
        reading.boundary = Some(MIXTURE_BOUNDARY.to_string());
        return reading;
    }

    let Some(data) = crate::species::lookup(only) else {
        reading.verdict = PurityVerdict::NoData;
        return reading;
    };
    let found = data.transitions.and_then(|t| match kind {
        TransitionRead::Melting => t.melting_reading().map(|r| (r, t)),
        TransitionRead::Boiling => t.boiling_reading().map(|r| (r, t)),
    });
    match found {
        Some(((k, outcome), t)) => {
            reading.verdict = PurityVerdict::Pure;
            reading.value_c = Some(k - 273.15);
            reading.outcome = Some(outcome);
            reading.source = Some(t.source.to_string());
            reading.boundary = Some(match t.boundary {
                Some(extra) => format!("{APPARATUS_BOUNDARY}. {extra}"),
                None => APPARATUS_BOUNDARY.to_string(),
            });
            // BRD-032: a boiling point is read at the vessel's own
            // pressure. The cleared correlation (BRD-031 pack, by the
            // species' InChIKey) supplies the shift and the curated normal
            // boiling point stays the anchor, so an open flask at one
            // atmosphere reads exactly what it read before; a vacuum flask
            // reads lower, and says which model moved it. Where the pack
            // cannot answer — no row, or a pressure outside the cleared
            // window — the curated value stands and the refusal is named
            // rather than the fit extrapolated.
            if kind == TransitionRead::Boiling {
                let pressure_kpa = vessel.pressure.0 / 1000.0;
                let (shift, route) =
                    crate::states::boiling_shift_for_k(data.inchikey, pressure_kpa);
                if route.routed() {
                    reading.value_c = Some(k - 273.15 + shift);
                    let model = kerotakis_thermo::pack::row_by_inchikey(data.inchikey)
                        .and_then(|row| row.saturation_model())
                        .unwrap_or("cleared correlation");
                    reading.source = Some(format!(
                        "{} at 1 atm; shifted {shift:+.2} K to {pressure_kpa:.2} kPa by the {model} \
                         correlation of the BRD-031 pack",
                        t.source
                    ));
                } else if route != crate::states::BoilingRoute::NormalBoilingPoint {
                    reading.boundary = Some(format!(
                        "{}. Read as the normal boiling point although the vessel stands at \
                         {pressure_kpa:.2} kPa: {}",
                        reading.boundary.as_deref().unwrap_or(APPARATUS_BOUNDARY),
                        route.as_str()
                    ));
                }
            }
        }
        None => match (kind, crate::melting_range::range(&only.0)) {
            (TransitionRead::Melting, Some(row)) => {
                reading.verdict = PurityVerdict::MeltingRange;
                reading.range_low_c = row.lower_k.map(|k| k - 273.15);
                reading.range_high_c = Some(row.upper_k - 273.15);
                reading.outcome = Some(crate::species::TransitionOutcome::Melts);
                reading.source = Some(row.source.to_string());
                reading.boundary = Some(format!("{APPARATUS_BOUNDARY}. {}", row.boundary));
            }
            _ => reading.verdict = PurityVerdict::NoData,
        },
    }
    reading
}

/// The INST-001 face of the apparatus: a scalar reading where there is one.
pub struct MeltingPointApparatus(pub TransitionRead);

impl InstrumentContract for MeltingPointApparatus {
    fn name(&self) -> &'static str {
        match self.0 {
            TransitionRead::Melting => "melting-point apparatus",
            TransitionRead::Boiling => "boiling-point apparatus",
        }
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        !matches!(
            read_transition(vessel, self.0).verdict,
            PurityVerdict::NothingToTest
        )
    }

    fn mode(&self) -> InstrumentMode {
        // The capillary is charged from the bulk and the bulk is untouched:
        // the sample in the tube is an aliquot too small for the ledger.
        InstrumentMode::Passive
    }

    fn measure(&self, vessel: &Vessel) -> Option<Reading> {
        let reading = read_transition(vessel, self.0);
        Some(Reading {
            observable: reading.kind.as_str().to_string(),
            value: reading.value_c?,
            unit: "°C".into(),
            // A school block resolves half a degree; the curated constants
            // are quoted no finer, so claiming more would be theatre.
            precision: Some(0.5),
            in_range: true,
        })
    }
}
