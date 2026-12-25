//! Salts melting together.
//!
//! Two salts ground together melt far below either of them alone. Table salt
//! melts at 801 °C and potassium chloride at 770 °C, an equal mixture at
//! 660 °C; sodium and potassium nitrate give a melt that is still liquid at
//! 220 °C. One rule covers all of it. A crystal stands in a melt when the salt
//! gains as much by mixing into the liquid as it loses by coming apart below
//! its own melting point:
//!
//! ```text
//! ΔH_fus (1 − T/T_m) + R T ln(x γ) = R T ln(x_s γ_s)
//! ```
//!
//! with `x` its share of the melt and `x_s` its share of its own crystal: 1
//! where the salts crystallise apart, less where they form mixed crystals.
//! The activity coefficients are those of a regular solution, one energy per
//! pair and phase, worked out here from the measured points in
//! `data/solutions/salt-melts-v1.toml`. A pair nobody measured counts as
//! ideal, with crystals that stay apart.
//!
//! Temperature and amount of melt are found together from one heat balance,
//! so a mixture warms, stays put or crawls along as a real one does, and
//! gives everything back on freezing. The heat two melts give off on mixing
//! follows from the same energies. The few kilojoules it costs to build a
//! mixed crystal are left out, because the vessel's list of contents does not
//! say whether grains lie side by side or have grown together.
//!
//! Limits: at most two salts share a crystal; double salts are not known;
//! two finished melts poured together give no heat; and nothing here
//! undercools or forms a glass.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::constants::GAS_CONSTANT;
use crate::ops::Event;
use crate::species::{Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::Vessel;

const ZERO_CELSIUS_K: f64 = 273.15;
const REFERENCE_K: f64 = 298.15;
const TRACE: f64 = 1e-12;
/// Two temperatures this close, K, are the same one.
const HAIR_K: f64 = 1e-3;
/// No mixture here is liquid below this share of its lowest melting point.
const COLD: f64 = 0.45;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    schema: u32,
    source: Vec<Source>,
    salt: Vec<SaltRow>,
    apart: Vec<ApartRow>,
    together: Vec<TogetherRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub citation: String,
    pub url: String,
    pub licence: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaltRow {
    species: String,
    melting_k: Option<f64>,
    fusion_kj_per_mol: Option<f64>,
    source: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApartRow {
    salts: [String; 2],
    pure: [f64; 2],
    first: Vec<[f64; 2]>,
    second: Vec<[f64; 2]>,
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TogetherRow {
    salts: [String; 2],
    pure: [f64; 2],
    lowest: f64,
    unmixing: Option<f64>,
    melt_kj_per_mol: Option<f64>,
    source: String,
}

fn file() -> &'static DataFile {
    static FILE: OnceLock<DataFile> = OnceLock::new();
    FILE.get_or_init(|| {
        let file: DataFile =
            toml::from_str(include_str!("../../../data/solutions/salt-melts-v1.toml"))
                .expect("the salt melts table parses");
        assert_eq!(file.schema, 1, "salt melts schema");
        let named = file
            .salt
            .iter()
            .filter_map(|row| row.source.as_ref())
            .chain(file.apart.iter().map(|row| &row.source))
            .chain(file.together.iter().map(|row| &row.source));
        for id in named {
            assert!(
                file.source.iter().any(|source| source.id == *id),
                "unknown source {id}"
            );
        }
        file
    })
}

/// The works the numbers were read from.
pub fn sources() -> &'static [Source] {
    &file().source
}

/// Heat of fusion of a salt from the melt table, J/mol.
pub(crate) fn fusion_j_per_mol(species: &str) -> Option<f64> {
    let row = file().salt.iter().find(|row| row.species == species)?;
    row.fusion_kj_per_mol.map(|kj| kj * 1000.0)
}

/// Melting point of a salt from the melt table, K.
pub(crate) fn melting_k(species: &str) -> Option<f64> {
    let row = file().salt.iter().find(|row| row.species == species)?;
    row.melting_k
}

fn is_salt(species: &str) -> bool {
    file().salt.iter().any(|row| row.species == species)
}

/// How two salts get on with one another, J/mol.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pair {
    melt: f64,
    /// The mixed crystal's, where there is one.
    crystal: Option<f64>,
}

struct Interaction {
    salts: [String; 2],
    pair: Pair,
}

/// What a salt loses, per mole, by being liquid at `t` instead of solid.
fn cost_of_melting(fusion: f64, melting: f64, t: f64) -> f64 {
    fusion * (1.0 - t / melting)
}

/// The melting curve's minimum for a pair that crystallises together, from
/// `gap`, how much worse the salts get on in the crystal than in the melt:
/// `(mole fraction of the second, K)`.
fn minimum(first: (f64, f64), second: (f64, f64), gap: f64) -> (f64, f64) {
    let at =
        |(fusion, melting): (f64, f64), other: f64| melting * (1.0 - gap * other * other / fusion);
    let (mut low, mut high) = (0.0, 1.0);
    // The first salt's curve falls with the second's share, the other rises.
    for _ in 0..60 {
        let x = 0.5 * (low + high);
        if at(first, x) > at(second, 1.0 - x) {
            low = x;
        } else {
            high = x;
        }
    }
    let x = 0.5 * (low + high);
    (x, at(first, x))
}

fn interactions() -> &'static [Interaction] {
    static PAIRS: OnceLock<Vec<Interaction>> = OnceLock::new();
    PAIRS.get_or_init(|| {
        let of = |salt: &str| {
            (
                crate::phase_route::fusion_enthalpy(salt)
                    .unwrap_or_else(|| panic!("{salt} has no heat of fusion")),
                crate::phase_route::melts_at(salt)
                    .unwrap_or_else(|| panic!("{salt} has no melting point")),
            )
        };
        // Authors' thermometers differ by up to 20 K at 800 °C. Each diagram
        // is moved so that its ends meet the melting points used here.
        let moved = |celsius: f64, x: f64, pure: [f64; 2], a: f64, b: f64| {
            let off_a = a - (pure[0] + ZERO_CELSIUS_K);
            let off_b = b - (pure[1] + ZERO_CELSIUS_K);
            celsius + ZERO_CELSIUS_K + off_a * (1.0 - x) + off_b * x
        };
        let apart = file().apart.iter().map(|row| {
            let (a, b) = (of(&row.salts[0]), of(&row.salts[1]));
            // Least squares in the energy each point asks for.
            let (mut top, mut bottom) = (0.0, 0.0);
            let first = row.first.iter().map(|p| (p, a, 1.0 - p[1]));
            let second = row.second.iter().map(|p| (p, b, p[1]));
            for ([celsius, x], (fusion, melting), own) in first.chain(second) {
                let t = moved(*celsius, *x, row.pure, a.1, b.1);
                let wanted = -(cost_of_melting(fusion, melting, t) + GAS_CONSTANT * t * own.ln());
                let weight = (1.0 - own) * (1.0 - own);
                top += wanted * weight;
                bottom += weight * weight;
            }
            Interaction {
                salts: row.salts.clone(),
                pair: Pair {
                    melt: top / bottom,
                    crystal: None,
                },
            }
        });
        let together = file().together.iter().map(|row| {
            let (a, b) = (of(&row.salts[0]), of(&row.salts[1]));
            let (mut low, mut high) = (0.0, 60_000.0);
            for _ in 0..60 {
                let gap = 0.5 * (low + high);
                let (x, t) = minimum(a, b, gap);
                if t > moved(row.lowest, x, row.pure, a.1, b.1) {
                    low = gap;
                } else {
                    high = gap;
                }
            }
            let gap = 0.5 * (low + high);
            // A regular solution falls apart below ω/2R.
            let crystal = match (row.unmixing, row.melt_kj_per_mol) {
                (Some(celsius), None) => 2.0 * GAS_CONSTANT * (celsius + ZERO_CELSIUS_K),
                (None, Some(kj)) => gap + 1000.0 * kj,
                _ => panic!("{:?}: one of unmixing and melt_kj_per_mol", row.salts),
            };
            Interaction {
                salts: row.salts.clone(),
                pair: Pair {
                    melt: crystal - gap,
                    crystal: Some(crystal),
                },
            }
        });
        apart.chain(together).collect()
    })
}

fn pair(a: &str, b: &str) -> Option<Pair> {
    interactions()
        .iter()
        .find(|row| {
            let [first, second] = &row.salts;
            (first == a && second == b) || (first == b && second == a)
        })
        .map(|row| row.pair)
}

/// The salts of one mixture, with everything the balance needs to know.
struct Mixture {
    keys: Vec<String>,
    amounts: Vec<f64>,
    fusion: Vec<f64>,
    melting: Vec<f64>,
    /// ω of the melt, by position.
    melt: Vec<Vec<f64>>,
    /// The crystal each salt can share, and ω in it.
    partner: Vec<Option<(usize, f64)>>,
}

impl Mixture {
    fn new(parts: &[(&str, f64)]) -> Self {
        let n = parts.len();
        let mut mixture = Mixture {
            keys: parts.iter().map(|(key, _)| key.to_string()).collect(),
            amounts: parts.iter().map(|(_, moles)| *moles).collect(),
            fusion: Vec::with_capacity(n),
            melting: Vec::with_capacity(n),
            melt: vec![vec![0.0; n]; n],
            partner: vec![None; n],
        };
        for (key, _) in parts {
            mixture
                .fusion
                .push(crate::phase_route::fusion_enthalpy(key).unwrap_or(f64::INFINITY));
            mixture
                .melting
                .push(crate::phase_route::melts_at(key).unwrap_or(f64::INFINITY));
        }
        // The largest pair chooses its crystal first.
        let mut sharing = Vec::new();
        for i in 0..n {
            for j in i + 1..n {
                let Some(pair) = pair(parts[i].0, parts[j].0) else {
                    continue;
                };
                mixture.melt[i][j] = pair.melt;
                mixture.melt[j][i] = pair.melt;
                if let Some(crystal) = pair.crystal {
                    sharing.push((parts[i].1.min(parts[j].1), i, j, crystal));
                }
            }
        }
        sharing.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, i, j, crystal) in sharing {
            if mixture.partner[i].is_none() && mixture.partner[j].is_none() {
                mixture.partner[i] = Some((j, crystal));
                mixture.partner[j] = Some((i, crystal));
            }
        }
        mixture
    }

    fn len(&self) -> usize {
        self.keys.len()
    }

    fn total(&self) -> f64 {
        self.amounts.iter().sum()
    }

    /// The heat the melt has taken up by mixing, J (negative: given off).
    fn mixing_j(&self, liquid: &[f64]) -> f64 {
        let whole: f64 = liquid.iter().sum();
        if whole <= 0.0 {
            return 0.0;
        }
        let mut joules = 0.0;
        for i in 0..self.len() {
            for j in i + 1..self.len() {
                joules += self.melt[i][j] * liquid[i] * liquid[j] / whole;
            }
        }
        joules
    }

    /// `ln γ` in the melt.
    fn ln_gamma(&self, share: &[f64], t: f64) -> Vec<f64> {
        let mut common = 0.0;
        for i in 0..self.len() {
            for j in i + 1..self.len() {
                common += self.melt[i][j] * share[i] * share[j];
            }
        }
        (0..self.len())
            .map(|i| {
                let own: f64 = (0..self.len()).map(|j| self.melt[i][j] * share[j]).sum();
                (own - common) / (GAS_CONSTANT * t)
            })
            .collect()
    }

    /// How the salts divide between crystals and a melt of `whole` moles, for
    /// given `k`, melt share over crystal share: moles liquid of each.
    fn divide(&self, k: &[f64], whole: f64) -> Vec<f64> {
        let mut liquid = vec![0.0; self.len()];
        for i in 0..self.len() {
            let (z, a) = (self.amounts[i], k[i] * whole);
            match self.partner[i] {
                None => liquid[i] = z.min(a),
                Some((j, _)) => {
                    let (other, b) = (self.amounts[j], k[j] * whole);
                    // Σ z/(S + kL) = 1 for the moles S of the shared crystal.
                    let p = a + b - z - other;
                    let q = a * b - z * b - other * a;
                    let crystal = 0.5 * (-p + (p * p - 4.0 * q).max(0.0).sqrt());
                    liquid[i] = if q < 0.0 && crystal > 0.0 {
                        z * a / (crystal + a)
                    } else {
                        z
                    };
                }
            }
        }
        liquid
    }

    /// Moles of each salt that are liquid at `t`.
    fn liquid_at(&self, t: f64) -> Vec<f64> {
        let n = self.len();
        let whole = self.total();
        if self.melting.iter().all(|melting| t >= *melting) {
            return self.amounts.clone();
        }
        // Heat taken out in one go can ask about temperatures near zero.
        if t < COLD * self.melting.iter().copied().fold(f64::INFINITY, f64::min) {
            return vec![0.0; n];
        }
        let driving: Vec<f64> = (0..n)
            .map(|i| -cost_of_melting(self.fusion[i], self.melting[i], t) / (GAS_CONSTANT * t))
            .collect();
        let mut share: Vec<f64> = self.amounts.iter().map(|z| z / whole).collect();
        let mut crystal: Vec<f64> = (0..n)
            .map(|i| match self.partner[i] {
                Some((j, _)) => self.amounts[i] / (self.amounts[i] + self.amounts[j]),
                None => 1.0,
            })
            .collect();
        let mut liquid = vec![0.0; n];
        for _ in 0..200 {
            let gamma = self.ln_gamma(&share, t);
            let k: Vec<f64> = (0..n)
                .map(|i| {
                    let in_crystal = self.partner[i].map_or(0.0, |(_, omega)| {
                        omega * (1.0 - crystal[i]) * (1.0 - crystal[i]) / (GAS_CONSTANT * t)
                    });
                    (driving[i] - gamma[i] + in_crystal).exp()
                })
                .collect();
            // The most melt that its own salts can make up.
            let over = |melt: f64| self.divide(&k, melt).iter().sum::<f64>() - melt;
            let speck = 1e-9 * whole;
            liquid = if over(speck) <= 0.0 {
                vec![0.0; n]
            } else {
                let (mut low, mut high) = (speck, whole);
                for _ in 0..60 {
                    let mid = 0.5 * (low + high);
                    if over(mid) > 0.0 {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                self.divide(&k, high)
            };
            let melt: f64 = liquid.iter().sum();
            // Shares for the next round. A phase that is not there yet is
            // asked about in the composition its first speck would have.
            let next_share: Vec<f64> = if melt > 0.0 {
                liquid.iter().map(|n| n / melt).collect()
            } else {
                let first: Vec<f64> = (0..n).map(|i| k[i] * crystal[i]).collect();
                let sum: f64 = first.iter().sum();
                first.iter().map(|x| x / sum).collect()
            };
            let next_crystal: Vec<f64> = (0..n)
                .map(|i| {
                    let Some((j, _)) = self.partner[i] else {
                        return 1.0;
                    };
                    let left = |i: usize| (self.amounts[i] - liquid[i]).max(0.0);
                    let sum = left(i) + left(j);
                    if sum > 1e-9 * whole {
                        left(i) / sum
                    } else {
                        let first = |i: usize| liquid[i] / k[i];
                        first(i) / (first(i) + first(j))
                    }
                })
                .collect();
            let mut change: f64 = 0.0;
            for i in 0..n {
                change = change
                    .max((next_share[i] - share[i]).abs())
                    .max((next_crystal[i] - crystal[i]).abs());
                share[i] = 0.5 * (share[i] + next_share[i]);
                crystal[i] = 0.5 * (crystal[i] + next_crystal[i]);
            }
            if change < 1e-10 {
                break;
            }
        }
        liquid
    }
}

fn moles_in(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

/// The salts that melt together in this vessel, with their amounts. Empty
/// with fewer than two of them, or while there is water to dissolve them.
fn ingredients(vessel: &Vessel) -> Vec<(&str, f64)> {
    let mut parts: Vec<(&str, f64)> = Vec::new();
    for portion in &vessel.contents {
        if portion.moles.0 <= TRACE {
            continue;
        }
        if portion.phase == Phase::Aqueous
            || (portion.phase == Phase::Liquid && portion.species.0 == "water")
        {
            return Vec::new();
        }
        let key = portion.species.0.as_str();
        if !matches!(portion.phase, Phase::Solid | Phase::Liquid) || !is_salt(key) {
            continue;
        }
        match parts.iter_mut().find(|(known, _)| *known == key) {
            Some(entry) => entry.1 += portion.moles.0,
            None => parts.push((key, portion.moles.0)),
        }
    }
    if parts.len() < 2 {
        parts.clear();
    }
    parts
}

/// Whether this salt melts as part of a mixture here, and not on its own.
pub(crate) fn melts_with_others(vessel: &Vessel, species: &str) -> bool {
    is_salt(species) && ingredients(vessel).iter().any(|(key, _)| *key == species)
}

/// Whether salts have melted into one another here.
pub fn holds_a_mixed_melt(vessel: &Vessel) -> bool {
    ingredients(vessel)
        .iter()
        .any(|(key, _)| moles_in(vessel, key, Phase::Liquid) > TRACE)
}

/// The vessel with `liquid` moles of each salt molten and the rest solid.
fn with_melt(vessel: &Vessel, mixture: &Mixture, liquid: &[f64]) -> Vessel {
    let mut after = vessel.clone();
    for (key, target) in mixture.keys.iter().zip(liquid) {
        let id = SpeciesId::new(key);
        let more = target - moles_in(vessel, key, Phase::Liquid);
        let (from, to) = if more > 0.0 {
            (Phase::Solid, Phase::Liquid)
        } else {
            (Phase::Liquid, Phase::Solid)
        };
        let moved = after.withdraw_phase(&id, Moles(more.abs()), from);
        after.deposit(id, moved, to);
    }
    after
}

/// Melt or freeze a mixture of salts until temperature, melt and heat agree.
pub fn settle(vessel: &mut Vessel) -> Vec<Event> {
    let mixture = {
        let parts = ingredients(vessel);
        if parts.is_empty() {
            return Vec::new();
        }
        Mixture::new(&parts)
    };
    let before: Vec<f64> = mixture
        .keys
        .iter()
        .map(|key| moles_in(vessel, key, Phase::Liquid))
        .collect();
    let t0 = vessel.temperature.0;
    let coldest = mixture
        .melting
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    if t0 < COLD * coldest && before.iter().all(|moles| *moles <= TRACE) {
        return Vec::new();
    }
    let at_t0 = mixture.liquid_at(t0);
    let speck = 1e-9 * mixture.total();
    // Where the melt comes in one step, any amount of it stands at that one
    // temperature: settled is what lies between a hair colder and hotter.
    let (colder, hotter) = (
        mixture.liquid_at(t0 - HAIR_K),
        mixture.liquid_at(t0 + HAIR_K),
    );
    if before
        .iter()
        .zip(colder.iter().zip(&hotter))
        .all(|(now, (cold, hot))| *now >= cold.min(*hot) - speck && *now <= cold.max(*hot) + speck)
    {
        return Vec::new();
    }

    // Heat content as a function of temperature and what is molten, counted
    // from one reference temperature so that no path can win heat. The heat
    // of fusion there is the one at the melting point less the difference the
    // two phases' heat capacities make on the way.
    let fusion_at_reference: Vec<f64> = (0..mixture.len())
        .map(|i| {
            let warmed = |phase| {
                crate::species::lookup(&SpeciesId::new(&mixture.keys[i])).map_or(0.0, |data| {
                    crate::states::enthalpy_between(data, phase, REFERENCE_K, mixture.melting[i])
                })
            };
            mixture.fusion[i] - (warmed(Phase::Liquid) - warmed(Phase::Solid))
        })
        .collect();
    let content = |vessel: &Vessel, liquid: &[f64], t: f64| {
        vessel.energy_between(REFERENCE_K, t)
            + liquid
                .iter()
                .zip(&fusion_at_reference)
                .map(|(moles, fusion)| moles * fusion)
                .sum::<f64>()
            + mixture.mixing_j(liquid)
    };
    let (settled, liquid, t1) =
        if matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
            && vessel.heat_capacity() > 0.0
        {
            let held = content(vessel, &before, t0);
            let surplus = |liquid: &[f64], t: f64| {
                let trial = with_melt(vessel, &mixture, liquid);
                held - content(&trial, liquid, t)
            };
            let hottest = mixture.melting.iter().copied().fold(t0, f64::max);
            let (mut low, mut high) = ((COLD * coldest).min(t0), hottest);
            // Everything molten and heat to spare: only the temperature is left.
            if surplus(&mixture.amounts, high) >= 0.0 {
                low = high;
            }
            while high - low > 1e-6 {
                let mid = 0.5 * (low + high);
                if surplus(&mixture.liquid_at(mid), mid) > 0.0 {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            // At a eutectic the melt appears in one step. What the heat pays for
            // lies between the two sides of it.
            let t1 = 0.5 * (low + high);
            let (cold, hot) = (mixture.liquid_at(low), mixture.liquid_at(high));
            let between = |part: f64| -> Vec<f64> {
                cold.iter()
                    .zip(&hot)
                    .map(|(a, b)| a + part * (b - a))
                    .collect()
            };
            let (mut less, mut more) = (0.0, 1.0);
            for _ in 0..50 {
                let part = 0.5 * (less + more);
                if surplus(&between(part), t1) > 0.0 {
                    less = part;
                } else {
                    more = part;
                }
            }
            let liquid = between(0.5 * (less + more));
            let settled = with_melt(vessel, &mixture, &liquid);
            // The last joules, over the contents as they now are.
            let short = held - content(&settled, &liquid, t1);
            let t1 = settled.temperature_after_from(t1, short);
            (settled, liquid, t1)
        } else {
            (with_melt(vessel, &mixture, &at_t0), at_t0, t0)
        };

    let solidus = mixture.solidus();
    let mut events = Vec::new();
    for (i, key) in mixture.keys.iter().enumerate() {
        let more = liquid[i] - before[i];
        if more.abs() <= TRACE {
            continue;
        }
        let (from, to) = if more > 0.0 {
            (Phase::Solid, Phase::Liquid)
        } else {
            (Phase::Liquid, Phase::Solid)
        };
        // A melt cooled right through freezes on the way, not at the end.
        let at = if liquid.iter().sum::<f64>() > speck {
            t1.min(mixture.melting[i])
        } else {
            solidus
        };
        events.push(Event::state_changed(
            vessel.id,
            SpeciesId::new(key),
            from,
            to,
            Kelvin(at),
            at - mixture.melting[i],
            Moles(more.abs()),
        ));
    }
    *vessel = settled;
    if (t1 - t0).abs() > 1e-9 {
        vessel.temperature = Kelvin(t1);
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from: Kelvin(t0),
            to: Kelvin(t1),
        });
    }
    vessel.refresh_pressure();
    events
}

impl Mixture {
    /// Where the first melt appears, K.
    fn solidus(&self) -> f64 {
        let coldest = self.melting.iter().copied().fold(f64::INFINITY, f64::min);
        let (mut low, mut high) = (COLD * coldest, coldest);
        while high - low > 1e-3 {
            let mid = 0.5 * (low + high);
            if self.liquid_at(mid).iter().sum::<f64>() > 0.0 {
                high = mid;
            } else {
                low = mid;
            }
        }
        high
    }

    /// Where the last crystal goes, K.
    #[cfg(test)]
    fn liquidus(&self) -> f64 {
        let hottest = self.melting.iter().copied().fold(0.0, f64::max);
        let (mut low, mut high) = (self.solidus(), hottest);
        while high - low > 1e-3 {
            let mid = 0.5 * (low + high);
            let melt: f64 = self.liquid_at(mid).iter().sum();
            if melt < self.total() * (1.0 - 1e-7) {
                low = mid;
            } else {
                high = mid;
            }
        }
        high
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixture(a: &str, b: &str, x: f64) -> Mixture {
        Mixture::new(&[(a, 1.0 - x), (b, x)])
    }

    /// Every measured point against the curve drawn from all of them.
    #[test]
    fn the_curves_run_through_the_measured_points() {
        for row in &file().apart {
            let [a, b] = &row.salts;
            let off = |celsius: f64, x: f64, t: f64| {
                let shift = |salt: &str, pure: f64| {
                    crate::phase_route::melts_at(salt).unwrap() - pure - ZERO_CELSIUS_K
                };
                let moved = celsius + shift(a, row.pure[0]) * (1.0 - x) + shift(b, row.pure[1]) * x;
                t - ZERO_CELSIUS_K - moved
            };
            for [celsius, x] in row.first.iter().chain(&row.second) {
                let off = off(*celsius, *x, mixture(a, b, *x).liquidus());
                println!("{a} {b} {x}: {celsius} °C, off by {off:.1} K");
                assert!(off.abs() < 30.0, "{a} {b} {x}: {off:.1} K");
            }
        }
    }

    /// Points that went into nothing: the rest of the NaCl–KCl curve
    /// (International Critical Tables IV, p. 68), whose lowest point and
    /// unmixing temperature are all the table holds.
    #[test]
    fn the_salt_curve_away_from_its_minimum() {
        for (x, celsius) in [(0.15, 760.0), (0.30, 697.0), (0.60, 665.0), (0.80, 700.0)] {
            let t = mixture("NaCl", "KCl", x).liquidus() - ZERO_CELSIUS_K;
            assert!(
                (t - celsius).abs() < 17.0,
                "{x}: {t:.0} against {celsius} °C"
            );
        }
    }

    #[test]
    fn a_eutectic_has_one_melting_point_whatever_the_mixture() {
        let at = |x: f64| mixture("LiCl", "KCl", x).solidus();
        assert!((at(0.2) - at(0.7)).abs() < 0.1, "{} {}", at(0.2), at(0.7));
        let celsius = at(0.41) - ZERO_CELSIUS_K;
        assert!((340.0..365.0).contains(&celsius), "{celsius} °C");
    }

    /// A trace must not matter, and a pure salt melts at its own point.
    #[test]
    fn a_trace_of_the_other_changes_nothing() {
        let t = mixture("NaNO3", "KNO3", 1e-7).liquidus();
        let pure = crate::phase_route::melts_at("NaNO3").unwrap();
        assert!((t - pure).abs() < 0.01, "{t} against {pure}");
    }

    fn crucible(parts: &[(&str, f64)]) -> Vessel {
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "v1");
        for (key, moles) in parts {
            vessel.deposit(SpeciesId::new(key), Moles(*moles), Phase::Solid);
        }
        vessel
    }

    fn heat(vessel: &mut Vessel, joules: f64) {
        vessel.temperature = Kelvin(vessel.temperature_after(joules));
        settle(vessel);
    }

    /// What was put in comes back, in one go or in many small steps.
    #[test]
    fn heat_comes_back_whichever_way_it_went() {
        for parts in [
            [("NaCl", 0.1), ("KCl", 0.1)],
            [("LiCl", 0.12), ("KCl", 0.08)],
            [("NaNO3", 0.03), ("KNO3", 0.17)],
        ] {
            let mut once = crucible(&parts);
            heat(&mut once, 9000.0);
            let mut steps = crucible(&parts);
            for _ in 0..30 {
                heat(&mut steps, 300.0);
            }
            let (a, b) = (once.temperature.0, steps.temperature.0);
            assert!((a - b).abs() < 0.05, "{parts:?}: {a} against {b}");
            // In steps: at once it is more than the melt holds as warmth, and
            // the heat of freezing only comes out as it freezes.
            for _ in 0..6 {
                heat(&mut once, -1500.0);
            }
            let back = once.temperature.0;
            assert!((back - 298.15).abs() < 0.05, "{parts:?}: back at {back}");
        }
    }

    #[test]
    fn three_salts_melt_below_any_two() {
        let t = Mixture::new(&[("LiCl", 0.55), ("KCl", 0.37), ("NaF", 0.08)]).solidus();
        let two = mixture("LiCl", "KCl", 0.41).solidus();
        assert!(t < two, "{t} against {two}");
    }
}
