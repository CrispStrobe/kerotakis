//! Brines below the freezing point of water.
//!
//! Where a solution of several salts begins to freeze, which crystals come out
//! beside the ice and in what order, and at what temperature the last drop is
//! gone, all follow from one thing: of all the ways to share the water and the
//! ions out between liquid, ice and crystals, the one with the least Gibbs
//! energy is taken. The activities in the liquid and the solubility products
//! are those of Toner and Catling's model for sodium, potassium, calcium,
//! magnesium, chloride and sulfate (`data/thermo/coldchem.dat`), Pitzer's
//! equations with constants that hold down to the coldest brines. No point of
//! any mixture is stored.
//!
//! One vessel has one such state at each temperature, and so one at each
//! content of heat. Cooling, thawing, and the cold of salt thrown on ice are
//! that state read at another heat.
//!
//! A solution of a single salt keeps its measured lowest point
//! ([`crate::cryohydrate`]); it comes here for the crystals that only the cold
//! knows, such as the dihydrate that table salt forms below 0.1 °C.

use std::sync::OnceLock;

use crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
use crate::ops::Event;
use crate::species::{Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::{Portion, ThermalMode, Vessel};

const IONS: [&str; 6] = ["Na+", "K+", "Ca+2", "Mg+2", "Cl-", "SO4-2"];
const CHARGES: [f64; 6] = [1.0, 1.0, 2.0, 2.0, -1.0, -2.0];
/// The first of the anions among the ions.
const ANIONS: usize = 4;
type PerIon = [f64; 6];

const R: f64 = crate::constants::GAS_CONSTANT;
/// The temperature the parameters are expanded around, K.
const REFERENCE_K: f64 = 298.15;
/// Where the constants are read at the most, and at the least: colder than any
/// brine of these salts is liquid.
const READ_K: (f64, f64) = (215.0, 298.15);
/// Below this the aqueous engine leaves the crystals to this module: the
/// warmest at which one of them forms that its databases do not have, is that
/// of the dihydrate of table salt.
const COLD_K: f64 = 273.3;
/// What else may be dissolved, as a share of these ions.
const FOREIGN: f64 = 0.02;
/// An ion that is less than this share of all is no salt of its own.
const A_SALT: f64 = 0.01;
/// Moles that are too few to matter, as a share of the water.
const TRACE: f64 = 1e-10;

#[derive(Clone, Copy)]
struct Solid {
    key: &'static str,
    phase: &'static str,
    ions: PerIon,
    waters: f64,
}

const fn solid(key: &'static str, phase: &'static str, ions: PerIon, waters: f64) -> Solid {
    Solid {
        key,
        phase,
        ions,
        waters,
    }
}

/// The crystals of the bench, by their names in the file. Double salts such as
/// carnallite are not on the shelf; the single ones stand in for them.
const SOLIDS: [Solid; 14] = [
    solid("water", "Ice(s)", [0.0; 6], 1.0),
    solid("NaCl", "Halite", [1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 0.0),
    solid(
        "NaCl·2H2O",
        "Hydrohalite",
        [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        2.0,
    ),
    solid("KCl", "Sylvite", [0.0, 1.0, 0.0, 0.0, 1.0, 0.0], 0.0),
    solid(
        "bischofite",
        "Bischofite",
        [0.0, 0.0, 0.0, 1.0, 2.0, 0.0],
        6.0,
    ),
    solid(
        "MgCl2·8H2O",
        "MgCl2:8H2O",
        [0.0, 0.0, 0.0, 1.0, 2.0, 0.0],
        8.0,
    ),
    solid(
        "MgCl2·12H2O",
        "MgCl2:12H2O",
        [0.0, 0.0, 0.0, 1.0, 2.0, 0.0],
        12.0,
    ),
    solid(
        "CaCl2·6H2O",
        "Antarcticite",
        [0.0, 0.0, 1.0, 0.0, 2.0, 0.0],
        6.0,
    ),
    solid("Na2SO4", "Thenardite", [2.0, 0.0, 0.0, 0.0, 0.0, 1.0], 0.0),
    solid(
        "Na2SO4·10H2O",
        "Mirabilite",
        [2.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        10.0,
    ),
    solid("K2SO4", "Arcanite", [0.0, 2.0, 0.0, 0.0, 0.0, 1.0], 0.0),
    solid("epsomite", "Epsomite", [0.0, 0.0, 0.0, 1.0, 0.0, 1.0], 7.0),
    solid(
        "MgSO4·11H2O",
        "Meridianiite",
        [0.0, 0.0, 0.0, 1.0, 0.0, 1.0],
        11.0,
    ),
    solid("gypsum", "Gypsum", [0.0, 0.0, 1.0, 0.0, 0.0, 1.0], 2.0),
];
const ICE: usize = 0;
/// Crystals that no database of the aqueous engine has.
const ONLY_IN_THE_COLD: [&str; 4] = ["NaCl·2H2O", "MgCl2·8H2O", "MgCl2·12H2O", "MgSO4·11H2O"];
type PerSolid = [f64; SOLIDS.len()];

/// Pitzer's parameters, each as six coefficients of temperature.
#[derive(Default)]
struct Pitzer {
    a_phi: [f64; 6],
    /// Per cation and anion: the first, second and third virial coefficient,
    /// the fourth, and the two exponents.
    pairs: [[[[f64; 6]; 4]; 2]; 4],
    alphas: [[[f64; 2]; 2]; 4],
    theta: [[[f64; 6]; 6]; 6],
    psi: Vec<([usize; 3], [f64; 6])>,
}

struct Model {
    pitzer: Pitzer,
    /// The coefficients of each solubility product.
    log_k: [[f64; 6]; SOLIDS.len()],
}

fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| read(include_str!("../../../data/thermo/coldchem.dat")))
}

fn coefficients<'a>(words: impl Iterator<Item = &'a str>) -> [f64; 6] {
    let mut out = [0.0; 6];
    for (slot, word) in out.iter_mut().zip(words) {
        *slot = word.parse().expect("a coefficient of the cold brines");
    }
    out
}

fn read(text: &str) -> Model {
    let mut pitzer = Pitzer::default();
    let mut constants: Vec<(String, [f64; 6])> = Vec::new();
    let (mut in_phases, mut in_pitzer) = (false, false);
    let (mut section, mut phase) = (String::new(), String::new());
    let ion = |word: &str| IONS.iter().position(|ion| *ion == word);
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let mut words = line.split_whitespace().peekable();
        let Some(first) = words.peek().copied() else {
            continue;
        };
        match first {
            "PHASES" => (in_phases, in_pitzer) = (true, false),
            "PITZER" => (in_phases, in_pitzer) = (false, true),
            _ if in_phases => {
                if first.eq_ignore_ascii_case("-analytic") {
                    constants.push((phase.clone(), coefficients(words.skip(1))));
                } else if !line.contains('=') && !first.starts_with('-') {
                    phase = first.to_string();
                }
            }
            _ if in_pitzer => {
                let named = first
                    .strip_prefix('-')
                    .filter(|name| name.starts_with(|c: char| c.is_ascii_alphabetic()));
                if let Some(name) = named {
                    section = name.to_ascii_uppercase();
                    continue;
                }
                let mut of = Vec::new();
                while let Some(at) = words.peek().and_then(|word| ion(word)) {
                    of.push(at);
                    words.next();
                }
                let c = coefficients(words);
                match (section.as_str(), of.as_slice()) {
                    ("APHI", _) => pitzer.a_phi = c,
                    ("ALPHAS", [a, b]) => {
                        pitzer.alphas[*a.min(b)][a.max(b) - ANIONS] = [c[0], c[1]];
                    }
                    ("THETA", [a, b]) => {
                        pitzer.theta[*a][*b] = c;
                        pitzer.theta[*b][*a] = c;
                    }
                    ("PSI", [a, b, d]) => pitzer.psi.push(([*a, *b, *d], c)),
                    (name, [a, b]) => {
                        let order = ["B0", "B1", "B2", "C0"].iter().position(|n| *n == name);
                        if let Some(order) = order {
                            pitzer.pairs[*a.min(b)][a.max(b) - ANIONS][order] = c;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let log_k = SOLIDS.map(|solid| {
        constants
            .iter()
            .find(|(name, _)| name == solid.phase)
            .unwrap_or_else(|| panic!("{} is not in the file", solid.phase))
            .1
    });
    Model { pitzer, log_k }
}

/// The parameters at one temperature.
struct Cold {
    a_phi: f64,
    pairs: [[[f64; 4]; 2]; 4],
    theta: [[f64; 6]; 6],
    psi: Vec<([usize; 3], f64)>,
    /// Natural logarithms of the solubility products.
    ln_k: PerSolid,
}

fn on_expansion(c: &[f64; 6], t: f64) -> f64 {
    let r = REFERENCE_K;
    c[0] + c[1] * (1.0 / t - 1.0 / r)
        + c[2] * (t / r).ln()
        + c[3] * (t - r)
        + c[4] * (t * t - r * r)
        + c[5] * (1.0 / (t * t) - 1.0 / (r * r))
}

fn log_k(c: &[f64; 6], t: f64) -> f64 {
    c[0] + c[1] * t + c[2] / t + c[3] * t.log10() + c[4] / (t * t) + c[5] * t * t
}

impl Cold {
    fn at(kelvin: f64) -> Self {
        let model = model();
        let t = kelvin.clamp(READ_K.0, READ_K.1);
        let p = &model.pitzer;
        Self {
            a_phi: on_expansion(&p.a_phi, t),
            pairs: p.pairs.map(|a| a.map(|b| b.map(|c| on_expansion(&c, t)))),
            theta: p.theta.map(|a| a.map(|c| on_expansion(&c, t))),
            psi: p
                .psi
                .iter()
                .map(|(ions, c)| (*ions, on_expansion(c, t)))
                .collect(),
            ln_k: std::array::from_fn(|i| log_k(&model.log_k[i], t) * std::f64::consts::LN_10),
        }
    }

    /// Natural logarithms of the activity coefficients of the ions and of the
    /// activity of the water, at `m` moles of each in a kilogram of water.
    fn activities(&self, m: &PerIon) -> (PerIon, f64) {
        const B: f64 = 1.2;
        let strength: f64 = 0.5 * (0..6).map(|i| m[i] * CHARGES[i].powi(2)).sum::<f64>();
        let total: f64 = m.iter().sum();
        if strength <= 0.0 {
            return ([0.0; 6], 0.0);
        }
        let root = strength.sqrt();
        let charge: f64 = (0..6).map(|i| m[i] * CHARGES[i].abs()).sum();
        let mut f = -self.a_phi * (root / (1.0 + B * root) + 2.0 / B * (1.0 + B * root).ln());
        let mut osmotic = -self.a_phi * strength * root / (1.0 + B * root);
        let mut first = [[0.0; 2]; 4];
        let mut fourth = [[0.0; 2]; 4];
        let mut all_fourth = 0.0;
        for c in 0..ANIONS {
            for a in 0..2 {
                let both = m[c] * m[ANIONS + a];
                let [b0, b1, b2, c0] = self.pairs[c][a];
                let [x1, x2] = model().pitzer.alphas[c][a].map(|alpha| alpha * root);
                first[c][a] = b0 + b1 * fades(x1) + b2 * fades(x2);
                fourth[c][a] = c0 / (2.0 * (CHARGES[c] * CHARGES[ANIONS + a]).abs().sqrt());
                f += both * (b1 * slope(x1) + b2 * slope(x2)) / strength;
                osmotic +=
                    both * (b0 + b1 * (-x1).exp() + b2 * (-x2).exp() + charge * fourth[c][a]);
                all_fourth += both * fourth[c][a];
            }
        }
        let mut alike = [[0.0; 6]; 6];
        for i in 0..6 {
            for j in (i + 1)..6 {
                if CHARGES[i] * CHARGES[j] < 0.0 || m[i] * m[j] == 0.0 {
                    continue;
                }
                let (uneven, uneven_slope) = self.uneven(CHARGES[i], CHARGES[j], strength);
                let phi = self.theta[i][j] + uneven;
                alike[i][j] = phi;
                alike[j][i] = phi;
                f += m[i] * m[j] * uneven_slope;
                osmotic += m[i] * m[j] * (phi + strength * uneven_slope);
            }
        }
        let mut ln_gamma: PerIon = std::array::from_fn(|i| {
            let mut sum = CHARGES[i].powi(2) * f + CHARGES[i].abs() * all_fourth;
            for j in 0..6 {
                sum += 2.0 * m[j] * alike[i][j];
                let (c, a) = (i.min(j), i.max(j));
                if c < ANIONS && a >= ANIONS {
                    let a = a - ANIONS;
                    sum += m[j] * (2.0 * first[c][a] + charge * fourth[c][a]);
                }
            }
            sum
        });
        for ([i, j, k], psi) in &self.psi {
            let (i, j, k) = (*i, *j, *k);
            osmotic += m[i] * m[j] * m[k] * psi;
            ln_gamma[i] += m[j] * m[k] * psi;
            ln_gamma[j] += m[i] * m[k] * psi;
            ln_gamma[k] += m[i] * m[j] * psi;
        }
        (
            ln_gamma,
            -(total + 2.0 * osmotic) * WATER_MOLAR_MASS_KG_PER_MOL,
        )
    }

    /// What two ions of like sign and unlike charge do to each other by their
    /// charges alone, and its slope with the ionic strength.
    fn uneven(&self, z: f64, y: f64, strength: f64) -> (f64, f64) {
        if z == y {
            return (0.0, 0.0);
        }
        let x = |a: f64, b: f64| 6.0 * a * b * self.a_phi * strength.sqrt();
        let (xy, zz, yy) = (x(z, y), x(z, z), x(y, y));
        let value =
            z * y / (4.0 * strength) * (cluster(xy).0 - 0.5 * cluster(zz).0 - 0.5 * cluster(yy).0);
        let slope = -value / strength
            + z * y / (8.0 * strength * strength)
                * (xy * cluster(xy).1 - 0.5 * zz * cluster(zz).1 - 0.5 * yy * cluster(yy).1);
        (value, slope)
    }
}

fn fades(x: f64) -> f64 {
    if x < 1e-6 {
        1.0
    } else {
        2.0 * (1.0 - (1.0 + x) * (-x).exp()) / (x * x)
    }
}

fn slope(x: f64) -> f64 {
    if x < 1e-6 {
        0.0
    } else {
        -2.0 * (1.0 - (1.0 + x + 0.5 * x * x) * (-x).exp()) / (x * x)
    }
}

/// Pitzer's integral for ions of one sign, in his closed form, and its slope.
fn cluster(x: f64) -> (f64, f64) {
    let power = 4.581 * x.powf(-0.7237) * (-0.0120 * x.powf(0.528)).exp();
    let below = 4.0 + power;
    let bends = power * (-0.7237 / x - 0.0120 * 0.528 * x.powf(0.528 - 1.0));
    (x / below, 1.0 / below - x * bends / (below * below))
}

/// The matter of a brine, wherever it is: in the liquid, in the ice or in the
/// crystals.
#[derive(Clone, Copy, Debug)]
struct Matter {
    ions: PerIon,
    water: f64,
}

/// How that matter is shared out: moles of each solid, the rest is liquid.
type Shared = PerSolid;

impl Matter {
    fn liquid(&self, solids: &Shared) -> Self {
        let mut left = *self;
        for (solid, moles) in SOLIDS.iter().zip(solids) {
            if *moles != 0.0 {
                left.water -= solid.waters * moles;
                for (ion, count) in left.ions.iter_mut().zip(solid.ions) {
                    *ion -= count * moles;
                }
            }
        }
        left
    }

    fn molalities(&self) -> PerIon {
        let kg = self.water * WATER_MOLAR_MASS_KG_PER_MOL;
        self.ions.map(|moles| moles.max(0.0) / kg)
    }

    /// Whether these ions can make this solid.
    fn makes(&self, solid: usize) -> bool {
        (0..6).all(|i| SOLIDS[solid].ions[i] == 0.0 || self.ions[i] > 0.0)
    }

    /// The Gibbs energy in RT, against ions and water by themselves, and by
    /// how much it rises with a mole of each solid.
    fn energy(&self, cold: &Cold, solids: &Shared) -> (f64, PerSolid) {
        let left = self.liquid(solids);
        let m = left.molalities();
        let (ln_gamma, ln_water) = cold.activities(&m);
        let ln_active: PerIon = std::array::from_fn(|i| m[i].max(1e-300).ln() + ln_gamma[i]);
        let mut energy = left.water * ln_water;
        for (moles, active) in left.ions.iter().zip(&ln_active) {
            energy += moles.max(0.0) * active;
        }
        for (moles, ln_k) in solids.iter().zip(&cold.ln_k) {
            energy += moles * ln_k;
        }
        let climbs = std::array::from_fn(|s| {
            if !self.makes(s) {
                return f64::INFINITY;
            }
            let mut ln_product = SOLIDS[s].waters * ln_water;
            for (count, active) in SOLIDS[s].ions.iter().zip(&ln_active) {
                if *count > 0.0 {
                    ln_product += count * active;
                }
            }
            cold.ln_k[s] - ln_product
        });
        (energy, climbs)
    }

    /// A start with nearly all the salt in crystals, whichever they are, and
    /// the rest a thin solution.
    fn mostly_crystals(&self) -> Shared {
        let mut solids = [0.0; SOLIDS.len()];
        let mut left = *self;
        // Least water first: every pair of ions has one of these.
        let mut order: Vec<usize> = (1..SOLIDS.len()).collect();
        order.sort_by(|a, b| SOLIDS[*a].waters.total_cmp(&SOLIDS[*b].waters));
        for s in order {
            let Solid { ions, waters, .. } = SOLIDS[s];
            let units = (0..6)
                .filter(|i| ions[*i] > 0.0)
                .map(|i| left.ions[i] / ions[i])
                .chain((waters > 0.0).then(|| 0.5 * left.water / waters))
                .fold(f64::INFINITY, f64::min);
            if units > 0.0 {
                solids[s] = units;
                left.water -= waters * units;
                for (ion, count) in left.ions.iter_mut().zip(ions) {
                    *ion = (*ion - count * units).max(0.0);
                }
            }
        }
        // As much in solution as makes a tenth of a mole in the kilogram.
        let all: f64 = self.ions.iter().sum();
        let kg = left.water * WATER_MOLAR_MASS_KG_PER_MOL;
        let dissolved = (0.1 * kg / all).clamp(1e-6, 0.5);
        solids.map(|moles| moles * (1.0 - dissolved))
    }

    /// The solids of least Gibbs energy at this temperature.
    ///
    /// Newton's method finds it among the solids that are there; then the one
    /// that would lower the energy most is let in, and those that are used up
    /// drop out. Every step has to lower the energy.
    fn settled_at(&self, cold: &Cold) -> Shared {
        const NEAR: f64 = 1e-9;
        const PASSES: usize = 400;
        let mut solids = self.mostly_crystals();
        let (mut energy, mut climbs) = self.energy(cold, &solids);
        for _ in 0..PASSES {
            let mut free: Vec<usize> = (0..SOLIDS.len()).filter(|s| solids[*s] > 0.0).collect();
            if free.iter().all(|s| climbs[*s].abs() < NEAR) {
                let steepest = (0..SOLIDS.len())
                    .filter(|s| solids[*s] <= 0.0)
                    .min_by(|a, b| climbs[*a].total_cmp(&climbs[*b]));
                match steepest {
                    Some(s) if climbs[s] < -NEAR => free.push(s),
                    _ => break,
                }
            }
            let left = self.liquid(&solids);
            let mut step = self.newton(cold, &solids, &climbs, &free, left.water);
            let along = |step: &[f64]| -> f64 {
                free.iter().zip(step).map(|(s, by)| climbs[*s] * by).sum()
            };
            if along(&step) >= 0.0 {
                // The energy bends the wrong way here: straight down, then.
                step = free
                    .iter()
                    .map(|s| -0.01 * left.water * climbs[*s])
                    .collect();
            }
            let down = along(&step);
            // As far as the first solid is used up, and never to the last of
            // the liquid.
            let mut far: f64 = 1.0;
            let mut used_up = None;
            for (s, by) in free.iter().zip(&step) {
                if *by < 0.0 && solids[*s] < -by * far {
                    far = -solids[*s] / by;
                    used_up = Some(*s);
                }
            }
            let mut full = [0.0; SOLIDS.len()];
            for (s, by) in free.iter().zip(&step) {
                full[*s] = *by;
            }
            let taken = Self {
                ions: [0.0; 6],
                water: 0.0,
            }
            .liquid(&full);
            let drains = |there: f64, by: f64| {
                if by < 0.0 {
                    0.9 * there / -by
                } else {
                    f64::MAX
                }
            };
            let mut brim = drains(left.water, taken.water);
            for i in 0..6 {
                if self.ions[i] > 0.0 {
                    brim = brim.min(drains(left.ions[i], taken.ions[i]));
                }
            }
            if brim < far {
                far = brim;
                used_up = None;
            }
            let mut moved = false;
            while far > 1e-14 {
                let mut there = solids;
                for (s, by) in free.iter().zip(&step) {
                    there[*s] = (there[*s] + far * by).max(0.0);
                }
                if let Some(s) = used_up {
                    there[s] = 0.0;
                }
                let next = self.energy(cold, &there);
                // Within rounding of the lowest there is nothing to compare.
                let rounding = 1e-13 * (energy.abs() + self.water);
                if next.0 <= energy + 1e-4 * far * down + rounding {
                    solids = there;
                    (energy, climbs) = next;
                    moved = true;
                    break;
                }
                far *= 0.5;
                used_up = None;
            }
            if !moved {
                break;
            }
            let left = self.liquid(&solids);
            if left.water < TRACE * self.water {
                return self.last_drop(solids);
            }
        }
        solids
    }

    /// Newton's step for the solids in `free`.
    fn newton(
        &self,
        cold: &Cold,
        solids: &Shared,
        climbs: &PerSolid,
        free: &[usize],
        water: f64,
    ) -> Vec<f64> {
        let n = free.len();
        let small = 1e-5 * water;
        let mut rows = vec![vec![0.0; n + 1]; n];
        for (column, s) in free.iter().enumerate() {
            let ions = SOLIDS[*s].ions;
            let left = self.liquid(solids);
            // Not more than a sliver of the scarcest ion.
            let h = (0..6)
                .filter(|i| ions[*i] > 0.0)
                .map(|i| 1e-5 * left.ions[i] / ions[i])
                .fold(small, f64::min);
            let moved = |by: f64| {
                let mut moved = *solids;
                moved[*s] += by;
                self.energy(cold, &moved).1
            };
            let (less, more) = (moved(-h), moved(h));
            for (row, t) in free.iter().enumerate() {
                rows[row][column] = (more[*t] - less[*t]) / (2.0 * h);
            }
        }
        let largest = (0..n).map(|i| rows[i][i].abs()).fold(0.0, f64::max);
        for (row, s) in free.iter().enumerate() {
            // Along two forms of one salt, or liquid of one composition, the
            // energy runs straight; the step is then long, and ends where one
            // is used up.
            rows[row][row] += 1e-7 * largest;
            rows[row][n] = -climbs[*s];
        }
        solve(rows)
    }

    /// The last trace of liquid goes to the solids that are there.
    fn last_drop(&self, mut solids: Shared) -> Shared {
        for _ in 0..SOLIDS.len() {
            let left = self.liquid(&solids);
            let units = |s: usize| {
                (0..6)
                    .filter(|i| SOLIDS[s].ions[*i] > 0.0)
                    .map(|i| left.ions[i] / SOLIDS[s].ions[i])
                    .fold(f64::INFINITY, f64::min)
            };
            let next = (1..SOLIDS.len())
                .filter(|s| solids[*s] > 0.0 && units(*s) > 0.0)
                .max_by(|a, b| units(*a).total_cmp(&units(*b)));
            let Some(s) = next else { break };
            solids[s] += units(s);
        }
        solids[ICE] = (solids[ICE] + self.liquid(&solids).water).max(0.0);
        solids
    }
}

/// Gauss with pivots; the last column is the right-hand side.
fn solve(mut rows: Vec<Vec<f64>>) -> Vec<f64> {
    let n = rows.len();
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|a, b| rows[*a][column].abs().total_cmp(&rows[*b][column].abs()))
            .unwrap_or(column);
        rows.swap(column, pivot);
        let head = rows[column].clone();
        if head[column] == 0.0 {
            continue;
        }
        for row in rows.iter_mut().skip(column + 1) {
            let factor = row[column] / head[column];
            for (cell, above) in row.iter_mut().zip(&head).skip(column) {
                *cell -= factor * above;
            }
        }
    }
    let mut out = vec![0.0; n];
    for i in (0..n).rev() {
        let known: f64 = ((i + 1)..n).map(|j| rows[i][j] * out[j]).sum();
        out[i] = if rows[i][i] == 0.0 {
            0.0
        } else {
            (rows[i][n] - known) / rows[i][i]
        };
    }
    out
}

fn moles(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == phase && p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

/// The solids of this module that lie in the vessel.
fn lying_in(vessel: &Vessel) -> Shared {
    std::array::from_fn(|s| moles(vessel, SOLIDS[s].key, Phase::Solid))
}

/// The brine in this vessel, if these ions are all there is to it.
fn brine(vessel: &Vessel) -> Option<Matter> {
    let ours = |p: &Portion| match p.phase {
        Phase::Liquid => p.species.0 == "water",
        Phase::Aqueous => IONS.contains(&p.species.0.as_str()),
        Phase::Solid | Phase::Gas => true,
    };
    let foreign: f64 = vessel
        .contents
        .iter()
        .filter(|p| !ours(p))
        .map(|p| p.moles.0)
        .sum();
    let solids = lying_in(vessel);
    let mut all = Matter {
        ions: IONS.map(|ion| moles(vessel, ion, Phase::Aqueous)),
        water: moles(vessel, "water", Phase::Liquid),
    };
    for (solid, there) in SOLIDS.iter().zip(solids) {
        all.water += solid.waters * there;
        for (ion, count) in all.ions.iter_mut().zip(solid.ions) {
            *ion += count * there;
        }
    }
    // What balances the charge of something else stays out.
    let positive: f64 = (0..ANIONS).map(|i| all.ions[i] * CHARGES[i]).sum();
    let negative: f64 = (ANIONS..6).map(|i| -all.ions[i] * CHARGES[i]).sum();
    if positive <= 0.0 || negative <= 0.0 || all.water <= 0.0 {
        return None;
    }
    let balanced = positive.min(negative);
    let left_over = positive.max(negative) - balanced;
    for (i, ion) in all.ions.iter_mut().enumerate() {
        *ion *= balanced / if i < ANIONS { positive } else { negative };
    }
    let salts: f64 = all.ions.iter().sum();
    (salts > 1e-9 && foreign.max(left_over) <= FOREIGN * salts).then_some(all)
}

/// More than one salt: a second ion on one side, and not just a trace.
fn is_mixture(all: &Matter) -> bool {
    let salts: f64 = all.ions.iter().sum();
    let on = |ions: std::ops::Range<usize>| ions.filter(|i| all.ions[*i] > A_SALT * salts).count();
    on(0..ANIONS) > 1 || on(ANIONS..6) > 1
}

/// Whether a colder vessel than this would be this module's to answer for.
pub fn reaches(vessel: &Vessel) -> bool {
    brine(vessel).is_some_and(|all| is_mixture(&all))
}

/// Whether what is liquid, ice and crystal in this vessel is for [`settle`] to
/// say, and nobody else's.
pub fn owns(vessel: &Vessel) -> bool {
    let kelvin = vessel.temperature.0;
    let there = lying_in(vessel);
    let of_the_cold = |solids: &Shared| {
        (0..SOLIDS.len()).any(|s| solids[s] > TRACE && ONLY_IN_THE_COLD.contains(&SOLIDS[s].key))
    };
    let strange = of_the_cold(&there);
    if kelvin > COLD_K && there[ICE] <= 0.0 && !strange {
        return false;
    }
    let Some(all) = brine(vessel) else {
        return false;
    };
    if is_mixture(&all) {
        // A liquid that stays one is the aqueous engine's.
        return there.iter().any(|moles| *moles > 0.0)
            || all
                .settled_at(&Cold::at(kelvin))
                .iter()
                .any(|moles| *moles > TRACE * all.water);
    }
    // One salt with ice beside it has its own measured course.
    let settled_by_table = |s: usize| {
        crate::cryohydrate::CRYOHYDRATES
            .iter()
            .any(|row| row.salt == SOLIDS[s].key)
    };
    let as_measured = (1..SOLIDS.len()).all(|s| there[s] <= 0.0 || settled_by_table(s));
    if there[ICE] > 0.0 && as_measured {
        // Frozen solid, and too cold for a drop: no other engine has a say.
        return strange
            && moles(vessel, "water", Phase::Liquid) <= 0.0
            && kelvin < freezes_solid_at(&all) - 0.1;
    }
    strange || of_the_cold(&all.settled_at(&Cold::at(kelvin)))
}

/// Whether how much of this solid lies in the vessel is settled here.
pub fn settles(vessel: &Vessel, key: &str) -> bool {
    SOLIDS.iter().any(|solid| solid.key == key) && owns(vessel)
}

/// Whether this crystal comes apart by the rule here when it gets too warm.
pub fn melts(key: &str) -> bool {
    ONLY_IN_THE_COLD.contains(&key)
}

/// Where the last of the liquid freezes, K.
fn freezes_solid_at(all: &Matter) -> f64 {
    let (mut low, mut high) = (READ_K.0, 274.0);
    while high - low > 1e-3 {
        let middle = 0.5 * (low + high);
        let left = all.liquid(&all.settled_at(&Cold::at(middle)));
        if left.water > 1e-6 * all.water {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// The temperature at which this liquid begins to freeze, K.
pub fn freezing_k(vessel: &Vessel) -> Option<f64> {
    let liquid = moles(vessel, "water", Phase::Liquid);
    let all = brine(vessel).filter(|all| liquid > 0.0 && is_mixture(all))?;
    Some(begins_to_freeze(
        &all.liquid(&lying_in(vessel)).molalities(),
    ))
}

/// The same for a solution of this strength.
fn begins_to_freeze(m: &PerIon) -> f64 {
    let freezes = |kelvin: f64| {
        let cold = Cold::at(kelvin);
        cold.ln_k[ICE] < cold.activities(m).1
    };
    let (mut low, mut high) = (READ_K.0, 274.0);
    for _ in 0..40 {
        let middle = 0.5 * (low + high);
        if freezes(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// Heat one mole of the solid takes up as it melts or dissolves into much
/// water at 25 °C, J.
fn heat_of_dissolving(s: usize) -> f64 {
    if s == ICE {
        let zero = crate::states::WATER_FREEZING_K;
        let warming = |phase| {
            crate::species::lookup_key("water").map_or(0.0, |data| {
                crate::states::enthalpy_between(data, phase, zero, Kelvin::STANDARD.0)
            })
        };
        let fusion = crate::water_fusion::enthalpy_down_to(zero, zero).unwrap_or(f64::NAN);
        return fusion + warming(Phase::Liquid) - warming(Phase::Solid);
    }
    crate::crystallisation::dissolution_enthalpy_kj(SOLIDS[s].key)
        .map_or_else(|| by_its_constant(s, READ_K.1), |kj| 1000.0 * kj)
}

/// Heat of solution of a crystal that only the cold knows, kJ/mol at 25 °C.
/// The model is the only one to have it.
pub(crate) fn dissolution_enthalpy_kj(key: &str) -> Option<f64> {
    let s = SOLIDS.iter().position(|solid| solid.key == key)?;
    melts(key).then(|| by_its_constant(s, READ_K.1) / 1000.0)
}

/// The same from the slope of the solubility product, J.
fn by_its_constant(s: usize, kelvin: f64) -> f64 {
    const H: f64 = 0.01;
    let c = &model().log_k[s];
    let slope = (log_k(c, kelvin + H) - log_k(c, kelvin - H)) / (2.0 * H);
    R * kelvin * kelvin * std::f64::consts::LN_10 * slope
}

/// The vessel with these solids in it, at this temperature.
fn with_solids(start: &Vessel, solids: &Shared, all: &Matter, kelvin: f64) -> Vessel {
    let mut vessel = start.clone();
    let there = lying_in(start);
    let mut shift = |key: &str, phase: Phase, by: f64| {
        let key = SpeciesId::new(key);
        if by > 0.0 {
            vessel.deposit(key, Moles(by), phase);
        } else if by < 0.0 {
            vessel.withdraw_phase(&key, Moles(-by), phase);
        }
    };
    let mut into_liquid = Matter {
        ions: [0.0; 6],
        water: 0.0,
    };
    for s in 0..SOLIDS.len() {
        let more = solids[s] - there[s];
        shift(SOLIDS[s].key, Phase::Solid, more);
        into_liquid.water -= SOLIDS[s].waters * more;
        for i in 0..6 {
            into_liquid.ions[i] -= SOLIDS[s].ions[i] * more;
        }
    }
    shift("water", Phase::Liquid, into_liquid.water);
    for (ion, by) in IONS.iter().zip(into_liquid.ions) {
        shift(ion, Phase::Aqueous, by);
    }
    // Rounding leaves no drop behind.
    let grain = 10.0 * TRACE * all.water;
    let wet = moles(&vessel, "water", Phase::Liquid) > grain;
    vessel.contents.retain(|p| match p.phase {
        Phase::Liquid => p.moles.0 > grain,
        Phase::Aqueous => p.moles.0 > 0.0 && (wet || p.moles.0 > grain),
        Phase::Solid => p.moles.0 > 0.0,
        Phase::Gas => true,
    });
    vessel.temperature = Kelvin(kelvin);
    vessel.set_solution_heat(if wet {
        crate::hmix::settled_heat(&vessel).unwrap_or(start.solution_heat())
    } else {
        Default::default()
    });
    vessel
}

/// Heat of the vessel against liquid water and dissolved ions at 25 °C, J.
fn enthalpy_j(vessel: &Vessel, dissolving: &PerSolid) -> f64 {
    let bound: f64 = lying_in(vessel)
        .iter()
        .zip(dissolving)
        .map(|(moles, heat)| moles * heat)
        .sum();
    vessel.energy_between(Kelvin::STANDARD.0, vessel.temperature.0) + vessel.excess_enthalpy_j
        - bound
}

/// Bring a cold brine to the state that belongs to its heat, or in a bath to
/// its temperature.
pub fn settle(vessel: &mut Vessel) -> Vec<Event> {
    let Some(all) = brine(vessel) else {
        return Vec::new();
    };
    let at = |kelvin: f64| all.settled_at(&Cold::at(kelvin));
    let settled = if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
        let dissolving: PerSolid = std::array::from_fn(heat_of_dissolving);
        let heat = enthalpy_j(vessel, &dissolving);
        let too_hot = |solids: &Shared, kelvin: f64| {
            enthalpy_j(&with_solids(vessel, solids, &all, kelvin), &dissolving) - heat
        };
        // The warmer, the more heat: one temperature fits.
        let (mut low, mut high) = (1.0, vessel.temperature.0.max(COLD_K) + 60.0);
        let mut below = at(low);
        let mut above = at(high);
        while high - low > 1e-8 {
            let middle = 0.5 * (low + high);
            let solids = at(middle);
            if too_hot(&solids, middle) > 0.0 {
                (high, above) = (middle, solids);
            } else {
                (low, below) = (middle, solids);
            }
        }
        // Where a solid melts at one temperature the two sides differ, and
        // the heat says how much of the way it has gone.
        let (cooler, warmer) = (too_hot(&below, low), too_hot(&above, high));
        let share = if warmer > cooler {
            (-cooler / (warmer - cooler)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let between = std::array::from_fn(|s| below[s] + share * (above[s] - below[s]));
        with_solids(vessel, &between, &all, 0.5 * (low + high))
    } else {
        with_solids(
            vessel,
            &at(vessel.temperature.0),
            &all,
            vessel.temperature.0,
        )
    };
    commit(vessel, settled, &all)
}

/// Take over the settled vessel and say what changed.
fn commit(vessel: &mut Vessel, mut settled: Vessel, all: &Matter) -> Vec<Event> {
    let (before, after) = (lying_in(vessel), lying_in(&settled));
    let from = vessel.temperature;
    let to = settled.temperature;
    let still = 1e-7 * all.water;
    let warmed = (to.0 - from.0).abs() > 1e-6;
    if !warmed && (0..SOLIDS.len()).all(|s| (after[s] - before[s]).abs() < still) {
        return Vec::new();
    }
    settled.invalidate_aqueous_diagnostics();
    if let Some(start) = settled.step_start.as_mut() {
        start.rebase(&vessel.contents, &settled.contents);
    }
    let id = vessel.id;
    let mut events = Vec::new();
    for s in 1..SOLIDS.len() {
        let grown = after[s] - before[s];
        let species = SpeciesId::new(SOLIDS[s].key);
        if grown > still.max(crate::OBSERVABLE_MOLES) {
            events.push(Event::Precipitated {
                vessel: id,
                species,
                moles: Moles(grown),
                dry: false,
            });
        } else if grown < -still.max(crate::OBSERVABLE_MOLES) {
            events.push(Event::Dissolved {
                vessel: id,
                species,
                moles: Moles(-grown),
            });
        }
    }
    let ice = after[ICE] - before[ICE];
    if ice.abs() > still {
        let (out_of, into) = if ice < 0.0 {
            (Phase::Solid, Phase::Liquid)
        } else {
            (Phase::Liquid, Phase::Solid)
        };
        // The ice formed or melted on the way: as far down as there was
        // liquid, as far up as there was ice.
        let mut at = to.0;
        if moles(&settled, "water", Phase::Liquid) <= 0.0 {
            at = at.max(freezes_solid_at(all));
        } else if after[ICE] <= 0.0 {
            at = at.min(begins_to_freeze(&all.liquid(&after).molalities()));
        }
        events.push(Event::state_changed(
            id,
            SpeciesId::new("water"),
            out_of,
            into,
            Kelvin(at),
            at - crate::states::WATER_FREEZING_K,
            Moles(ice.abs()),
        ));
    }
    *vessel = settled;
    if warmed {
        events.push(Event::TemperatureChanged {
            vessel: id,
            from,
            to,
        });
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    const KG: f64 = 1.0 / WATER_MOLAR_MASS_KG_PER_MOL;

    fn salts(of: &[(&str, f64)]) -> Matter {
        let mut all = Matter {
            ions: [0.0; 6],
            water: KG,
        };
        for (key, moles) in of {
            let solid = SOLIDS.iter().find(|s| s.key == *key).unwrap();
            for (ion, count) in all.ions.iter_mut().zip(solid.ions) {
                *ion += count * moles;
            }
        }
        all
    }

    #[test]
    fn the_file_holds_every_solid_and_every_pair() {
        let model = model();
        for (solid, log_k) in SOLIDS.iter().zip(model.log_k) {
            assert!(log_k[0] != 0.0, "{}", solid.phase);
            let charge: f64 = solid.ions.iter().zip(CHARGES).map(|(n, z)| n * z).sum();
            assert_eq!(charge, 0.0, "{}", solid.key);
            assert!(
                crate::species::lookup_key(solid.key).is_some(),
                "{}",
                solid.key
            );
            if solid.key != "water" {
                assert_eq!(crate::solubility::crystal_water(solid.key), solid.waters);
            }
        }
        for pair in model.pitzer.pairs.iter().flatten() {
            assert!(pair.iter().all(|c| c[0] != 0.0));
        }
        assert_eq!(model.pitzer.psi.len(), 16);
    }

    /// Celsius, as measured: Linke's and the International Critical Tables'.
    #[test]
    fn single_salts_and_mixtures_freeze_solid_where_they_were_measured_to() {
        for (of, measured) in [
            (&[("NaCl", 2.0)][..], -21.1),
            (&[("KCl", 1.0)], -10.7),
            (&[("bischofite", 1.0)], -33.5),
            (&[("CaCl2·6H2O", 1.0)], -50.5),
            (&[("Na2SO4", 0.2)], -1.2),
            (&[("epsomite", 1.0)], -3.8),
            (&[("NaCl", 2.0), ("KCl", 1.0)], -22.9),
            (&[("NaCl", 2.0), ("bischofite", 1.0)], -35.0),
            (&[("NaCl", 1.0), ("CaCl2·6H2O", 2.0)], -52.0),
        ] {
            let got = freezes_solid_at(&salts(of)) - 273.15;
            assert!((got - measured).abs() < 0.7, "{of:?}: {got}, {measured}");
        }
    }

    /// However much of either salt there is, the last drop goes at one point.
    #[test]
    fn a_mixture_has_one_lowest_point() {
        let half = freezes_solid_at(&salts(&[("NaCl", 2.0), ("KCl", 1.0)]));
        for (a, b) in [(4.0, 0.3), (0.5, 3.0), (8.0, 5.0)] {
            let got = freezes_solid_at(&salts(&[("NaCl", a), ("KCl", b)]));
            assert!((got - half).abs() < 3e-3, "{a} {b}: {got}, {half}");
        }
    }

    /// Below 0.1 C the dihydrate, above it dry salt: 6.1 mol/kg either way.
    #[test]
    fn table_salt_binds_water_in_the_cold() {
        let all = salts(&[("NaCl", 8.0)]);
        for (celsius, dihydrate, dissolved) in [(-10.0, true, 5.6), (5.0, false, 6.1)] {
            let solids = all.settled_at(&Cold::at(celsius + 273.15));
            assert_eq!(solids[2] > 0.0, dihydrate, "{celsius}");
            assert_eq!(solids[1] > 0.0, !dihydrate, "{celsius}");
            let m = all.liquid(&solids).molalities()[0];
            assert!((m / dissolved - 1.0).abs() < 0.02, "{celsius}: {m}");
        }
    }

    /// At rest no solid that is there wants to go, and none that is not wants
    /// to come; and nothing got lost.
    #[test]
    fn the_least_energy_is_found_from_any_mixture() {
        let mixtures = [
            [3.0, 1.0, 0.0, 0.5, 0.0],
            [0.5, 0.1, 0.3, 1.5, 0.05],
            [6.0, 4.0, 2.0, 2.0, 0.5],
            [0.01, 0.01, 0.0, 0.01, 0.005],
            [0.48, 0.01, 0.01, 0.05, 0.028],
        ];
        for [na, k, ca, mg, sulfate] in mixtures {
            let mut all = salts(&[("NaCl", na), ("KCl", k), ("CaCl2·6H2O", ca)]);
            all.ions[3] += mg;
            all.ions[4] += 2.0 * (mg - sulfate);
            all.ions[5] += sulfate;
            for celsius in [-60.0, -40.0, -23.0, -15.0, -5.0, -1.0, 0.0, 10.0] {
                let cold = Cold::at(celsius + 273.15);
                let solids = all.settled_at(&cold);
                let left = all.liquid(&solids);
                assert!(solids.iter().all(|moles| *moles >= 0.0));
                assert!(left.water > -1e-6, "{celsius}: {left:?}");
                if left.water < 1e-6 {
                    assert!(left.ions.iter().all(|ion| ion.abs() < 1e-6), "{left:?}");
                    continue;
                }
                let climbs = all.energy(&cold, &solids).1;
                for s in 0..SOLIDS.len() {
                    let rests = if solids[s] > 0.0 {
                        climbs[s].abs() < 1e-6
                    } else {
                        climbs[s] > -1e-6
                    };
                    assert!(rests, "{na} {k} {celsius} {}: {}", SOLIDS[s].key, climbs[s]);
                }
            }
        }
    }

    /// The heat of dissolving follows from the constants; the measured ones
    /// are the NBS tables'.
    #[test]
    fn the_constants_know_the_heats() {
        for (s, measured) in [(1, 3.88), (3, 17.22), (9, 78.5)] {
            let got = by_its_constant(s, 298.0) / 1000.0;
            assert!((got - measured).abs() < 1.2, "{}: {got}", SOLIDS[s].key);
        }
    }
}
