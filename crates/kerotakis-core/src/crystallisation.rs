//! Crystallisation heat on cooling: the solid a cooled solution owes, and
//! the heat it gives back, in the SAME energy ledger as the cooling.
//!
//! TH-007 is the case that put this here: 30 g KNO3 in 50 g water, cooled
//! by 12 kJ. Potassium nitrate's solubility falls about sixteen-fold
//! between 90 °C and 0 °C, so a cooled feed must deposit crystals, and
//! every mole that crystallises hands back its enthalpy of dissolution
//! (~35 kJ/mol). The bench instead moved the thermometer alone: no
//! crystals, and the 12 kJ bought a temperature drop the real beaker cannot
//! reach because crystallisation pays part of the bill.
//!
//! # Where the parts are
//!
//! What crystallises, and at which temperature it stops, is one rule for all
//! salts: [`crate::solubility::crystallise`] by the common table of measured
//! solubilities, with [`crate::hmix::let_crystals_out`] for the heat of it
//! when a dose of cooling is taken at once. The curves below feed that table.
//! Here are the curves themselves, how much of a salt still dissolves by
//! them, and the price of dissolving: from the one pricer the routed aqueous
//! engine registers ([`register_dissolution_pricer`]), else the registry's
//! curated `dissolution_enthalpy_kj`. A salt without a price does not
//! crystallise on a dose of cooling: crystals without their heat would be the
//! defect this module was made for.
//!
//! Solvent freezing is NOT duplicated here: brine freezing with its latent
//! heat and the 252 K admissibility cap is owned by
//! [`crate::solve::StateEquilibrator`] (PRs #852/#857).

use crate::{species, Moles, Phase, SpeciesId, Vessel};
use std::sync::OnceLock;

/// One measured point: °C, grams of anhydrous salt per 100 g of water.
pub type CurvePoint = (f64, f64);

/// A reviewed binary salt–water solubility curve.
#[derive(Debug, Clone, Copy)]
pub struct SolubilityCurve {
    /// Registry key of the anhydrous solid that crystallises.
    pub salt: &'static str,
    /// Ledger keys of the cation and anion it dissolves into, and their
    /// stoichiometric counts per formula unit.
    pub cation: (&'static str, f64),
    pub anion: (&'static str, f64),
    /// Measured points, strictly increasing in temperature.
    pub points: &'static [CurvePoint],
    pub source: &'static str,
    /// Whether the bench may crystallise against this curve at runtime.
    /// The primary solubility source is the routed database's own phase
    /// (`kerotakis_phreeqc::crystallisation_route`); a measured curve is a
    /// VALIDATION reference unless it is explicitly admitted, which it may be
    /// only for a salt no routed database owns.
    pub runtime_admitted: bool,
}

/// Every reviewed curve. A row is a claim that the curve was READ from the
/// cited measurement; nothing here is fitted, smoothed or extrapolated.
/// (Seidell's tables are averages of the determinations each row names.)
pub const CURVES: &[SolubilityCurve] = &[
    SolubilityCurve {
        salt: "KNO3",
        cation: ("K+", 1.0),
        anion: ("NO3-", 1.0),
        // Column II ("Solubility", parts of salt per 100 parts of water) of
        // the potassium nitrate table. The boiling-point row (311.64) is not
        // carried: the paper gives no temperature for it.
        points: &[
            (0.40, 13.43),
            (14.90, 25.78),
            (30.80, 47.52),
            (44.75, 74.50),
            (60.05, 111.18),
            (76.00, 156.61),
            (91.65, 210.20),
        ],
        source: "Earl of Berkeley, 'On some physical constants of saturated solutions', \
             Phil. Trans. R. Soc. Lond. A 203 (1904) 189-215, doi:10.1098/rsta.1904.0020, \
             potassium nitrate table, column II (parts of salt per 100 parts water); read \
             2026-10-27 from the open scan https://archive.org/details/philosophicaltr203royauoft \
             (public domain, 1904). Each point is the mean of an approach from super- and \
             undersaturation. The scan's OCR prints the sixth temperature as '7G-00'; it is \
             read as 76.00 C, consistent with the neighbouring points and with the Comey \
             comparison column (159.0) printed beside it.",
        // ADMITTED (S6, 2026-11-28 sweep). No routed database (wateq4f,
        // minteq.v4, pitzer) defines Niter, and llnl.dat's Niter under the
        // default route's Debye-Hueckel activities misses this curve by 51-74%
        // (tests/crystallisation_validation.rs in kerotakis-phreeqc, still
        // pinned): the PHREEQC phase stays refused until a reviewed
        // concentrated K+/NO3- activity model exists. This measured curve needs
        // no activity model: it IS the saturation measurement. Speciation of
        // the remaining brine is still the routed engine's, with its own
        // concentrated-load notice; the crystallised amount does not depend
        // on it.
        runtime_admitted: true,
    },
    SolubilityCurve {
        salt: "NH4Cl",
        cation: ("NH4+", 1.0),
        anion: ("Cl-", 1.0),
        points: crate::thermal_chemistry::NH4CL_SOLUBILITY,
        source: crate::thermal_chemistry::NH4CL_SOLUBILITY_SOURCE,
        runtime_admitted: true,
    },
SolubilityCurve {
    salt: "KMnO4",
    cation: ("K+", 1.0),
    anion: ("MnO4-", 1.0),
    points: &[
        (0.0, 2.83),
        (9.8, 4.31),
        (19.8, 6.34),
        (24.8, 7.59),
        (29.8, 9.03),
        (34.8, 10.67),
        (40.0, 12.56),
        (45.0, 14.58),
        (50.0, 16.89),
        (55.0, 19.33),
        (65.0, 25.03),
    ],
    source: "A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (Van Nostrand, New York, 1919), public domain, https://archive.org/details/2ndsolubilitieso00seiduoft , table 'Potassium permanganate, solubility in water' (Baxter, Boylston and Hubbard 1906; Patterson 1906); read 2026-12-23 from the scan's text, each row checked against the per-cent-of-solution column printed beside it",
    runtime_admitted: true,
},
SolubilityCurve {
    salt: "NaNO3",
    cation: ("Na+", 1.0),
    anion: ("NO3-", 1.0),
    // The first of the two columns printed (the second is Berkeley's own, 88 at
    // 20 and 96.2 at 30 degrees). The scan has lost the 50 and 60 degree rows.
    points: &[
        (0.0, 73.0),
        (10.0, 80.8),
        (20.0, 87.6),
        (25.0, 91.0),
        (30.0, 94.9),
        (40.0, 102.0),
        (80.0, 148.0),
        (100.0, 180.0),
    ],
    source: "A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (Van Nostrand, New York, 1919), public domain, https://archive.org/details/2ndsolubilitieso00seiduoft , table 'Sodium nitrate, solubility in water' (Mulder; Berkeley 1904; Ditte 1875; Maumene 1864; Etard 1894); read 2026-12-23 from the scan's text, each row checked against the per-cent-of-solution column printed beside it",
    runtime_admitted: true,
},
SolubilityCurve {
    salt: "KBr",
    cation: ("K+", 1.0),
    anion: ("Br-", 1.0),
    points: &[
        (0.0, 53.5),
        (10.0, 59.5),
        (20.0, 65.2),
        (25.0, 67.7),
        (30.0, 70.6),
        (40.0, 75.5),
        (50.0, 80.2),
        (60.0, 85.5),
        (70.0, 90.0),
        (80.0, 95.0),
        (90.0, 99.2),
        (100.0, 104.0),
    ],
    source: "A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (Van Nostrand, New York, 1919), public domain, https://archive.org/details/2ndsolubilitieso00seiduoft , table 'Potassium bromide, solubility in water' (average curve from Meusser 1905, Etard 1894, de Coppet 1883, Tilden and Shenstone 1884); read 2026-12-23 from the scan's text, each row checked against the per-cent-of-solution column printed beside it",
    runtime_admitted: true,
},
SolubilityCurve {
    salt: "KI",
    cation: ("K+", 1.0),
    anion: ("I-", 1.0),
    points: &[
        (0.0, 127.5),
        (10.0, 136.0),
        (20.0, 144.0),
        (25.0, 148.0),
        (30.0, 152.0),
        (40.0, 160.0),
        (50.0, 168.0),
        (60.0, 176.0),
        (70.0, 184.0),
        (80.0, 192.0),
        (90.0, 200.0),
        (100.0, 208.0),
    ],
    source: "A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (Van Nostrand, New York, 1919), public domain, https://archive.org/details/2ndsolubilitieso00seiduoft , table 'Potassium iodide, solubility in water' (Mulder; de Coppet 1883; Etard 1894; Meusser 1905); read 2026-12-23 from the scan's text, each row checked against the per-cent-of-solution column printed beside it",
    runtime_admitted: true,
},
SolubilityCurve {
    salt: "AgNO3",
    cation: ("Ag+", 1.0),
    anion: ("NO3-", 1.0),
    points: &[
        (0.0, 122.0),
        (10.0, 170.0),
        (20.0, 222.0),
        (25.0, 257.0),
        (30.0, 300.0),
        (40.0, 376.0),
        (50.0, 455.0),
        (60.0, 525.0),
        (80.0, 669.0),
        (100.0, 952.0),
    ],
    source: "A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (Van Nostrand, New York, 1919), public domain, https://archive.org/details/2ndsolubilitieso00seiduoft , table 'Silver nitrate, solubility in water' (Etard 1894; Kremers 1854; Tilden and Shenstone 1884); read 2026-12-23 from the scan's text, each row checked against the per-cent-of-solution column printed beside it",
    runtime_admitted: true,
},
SolubilityCurve {
    salt: "Pb(NO3)2",
    cation: ("Pb+2", 1.0),
    anion: ("NO3-", 2.0),
    // The printed average of Mulder and Kremers, given there per 100 g of
    // solution (35.2 at 20 degrees) and converted. Le Blanc and Noyes (1890)
    // read 55.8 at 20 degrees on their own.
    points: &[
        (0.0, 37.6),
        (10.0, 46.2),
        (20.0, 54.3),
        (25.0, 58.5),
        (30.0, 63.4),
        (40.0, 72.1),
        (50.0, 81.8),
        (60.0, 91.6),
        (80.0, 111.4),
        (100.0, 133.1),
    ],
    source: "A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (Van Nostrand, New York, 1919), public domain, https://archive.org/details/2ndsolubilitieso00seiduoft , table 'Lead nitrate, solubility in water' (Mulder; Kremers 1854; Michel and Kraft; Euler 1904); read 2026-12-23 from the scan's text, each row checked against the per-cent-of-solution column printed beside it",
    runtime_admitted: true,
},
];

/// The reviewed curve for a registry salt, if one is shipped.
pub fn curve_for(salt: &str) -> Option<&'static SolubilityCurve> {
    CURVES.iter().find(|c| c.salt == salt)
}

impl SolubilityCurve {
    /// Lowest and highest measured temperature, K.
    pub fn domain_k(&self) -> (f64, f64) {
        let first = self.points.first().map(|p| p.0).unwrap_or(f64::NAN);
        let last = self.points.last().map(|p| p.0).unwrap_or(f64::NAN);
        (first + 273.15, last + 273.15)
    }

    /// g per 100 g water at `t_k`, `None` outside the measured range. Between
    /// two points the logarithm is interpolated, as in [`crate::solubility`],
    /// where the same points decide what crystallises.
    pub fn grams_per_100g_water(&self, t_k: f64) -> Option<f64> {
        let t_c = t_k - 273.15;
        let (lo, hi) = self.domain_k();
        if t_k.is_nan() || t_k < lo - 1e-9 || t_k > hi + 1e-9 {
            return None;
        }
        // Clamp in the curve's own unit: `lo - 273.15` is not exactly the
        // first point after a round trip through kelvin, and a floor read
        // 2e-14 C below it found no interval (hosted run of b720949).
        let t_c = t_c.clamp(self.points.first()?.0, self.points.last()?.0);
        self.points.windows(2).find_map(|w| {
            let ((t0, s0), (t1, s1)) = (w[0], w[1]);
            (t_c >= t0 && t_c <= t1).then_some(s0 * (s1 / s0).powf((t_c - t0) / (t1 - t0)))
        })
    }

    /// Moles of salt `water_g` grams of water hold at `t_k`.
    ///
    /// Above the measured range a solution holding no more than the
    /// highest measured point is certainly unsaturated (every shipped
    /// curve rises; [`audit_curves`]), so it answers that bound; inside the
    /// range it answers the curve; below it, `None`.
    pub fn capacity_mol(&self, water_g: f64, t_k: f64) -> Option<f64> {
        let molar_mass = species::lookup_key(self.salt)?.molar_mass;
        let (_, hi) = self.domain_k();
        let grams = if t_k > hi {
            self.points.last()?.1
        } else {
            self.grams_per_100g_water(t_k)?
        };
        Some(grams * water_g / 100.0 / molar_mass)
    }
}

/// Structural checks every curve must pass: at least two points, strictly
/// increasing temperature, strictly increasing solubility (the bisection's
/// monotonicity rests on it), finite positive values, a registry solid and
/// a charge-balanced ion pair. Returns the failures, empty when sound.
pub fn audit_curves() -> Vec<String> {
    let mut bad = Vec::new();
    for c in CURVES {
        if c.points.len() < 2 {
            bad.push(format!("{}: fewer than two points", c.salt));
        }
        for w in c.points.windows(2) {
            if w[1].0 <= w[0].0 {
                bad.push(format!("{}: temperatures not increasing", c.salt));
            }
            if w[1].1 <= w[0].1 {
                bad.push(format!("{}: solubility not increasing", c.salt));
            }
        }
        if c.points
            .iter()
            .any(|p| !(p.0.is_finite() && p.1.is_finite() && p.1 > 0.0))
        {
            bad.push(format!("{}: non-finite or non-positive point", c.salt));
        }
        if species::lookup_key(c.salt).is_none_or(|d| d.standard_phase != Phase::Solid) {
            bad.push(format!("{}: not a registry solid", c.salt));
        }
        let charge = |key: &str| {
            species::lookup_key(key)
                .and_then(|d| crate::stoich::parse_formula(d.formula).ok())
                .map(|f| f.charge)
        };
        match (charge(c.cation.0), charge(c.anion.0)) {
            (Some(qc), Some(qa)) if (qc * c.cation.1 + qa * c.anion.1).abs() < 1e-12 => {}
            _ => bad.push(format!("{}: ion pair not charge balanced", c.salt)),
        }
    }
    bad
}

/// The enthalpy of dissolution of a solid, kJ/mol (positive endothermic).
pub type DissolutionPricer = fn(&str) -> Option<f64>;

static PRICER: OnceLock<DissolutionPricer> = OnceLock::new();

/// Register the routed aqueous engine's dissolution pricer. The first
/// registration wins; later ones are ignored, so a process has one price
/// for a solid, not two.
pub fn register_dissolution_pricer(pricer: DissolutionPricer) {
    let _ = PRICER.set(pricer);
}

/// Heat of a reaction of dissolved species with each other and with water,
/// given as what it makes (positive) and uses up (negative) but the water,
/// kJ/mol (positive endothermic).
pub type SolutionPricer = fn(&[(&str, f64)]) -> Option<f64>;

static IN_SOLUTION: OnceLock<SolutionPricer> = OnceLock::new();

/// Register what the routed aqueous engine takes for it, so that crystals give
/// back what their ions were charged with.
pub fn register_solution_pricer(pricer: SolutionPricer) {
    let _ = IN_SOLUTION.set(pricer);
}

/// That heat as this process prices it, kJ/mol: the engine's, or that of the
/// heats of formation, with `waters` made.
pub(crate) fn solution_enthalpy_kj(made: &[(&str, f64)], waters: f64) -> Option<f64> {
    let kj = |key: &str, phase| crate::formation::enthalpy_kj(key, phase);
    let formed = || {
        let ions: Option<f64> = made
            .iter()
            .map(|(key, count)| Some(count * kj(key, Phase::Aqueous)?))
            .sum();
        Some(ions? + waters * kj("water", Phase::Liquid)?)
    };
    IN_SOLUTION
        .get()
        .and_then(|price| price(made))
        .or_else(formed)
        .filter(|h| h.is_finite())
}

/// The enthalpy of dissolution this process prices a solid at, kJ/mol.
pub fn dissolution_enthalpy_kj(salt: &str) -> Option<f64> {
    PRICER
        .get()
        .and_then(|price| price(salt))
        .or_else(|| species::lookup_key(salt).and_then(|d| d.dissolution_enthalpy_kj))
        .or_else(|| crate::cold_brine::dissolution_enthalpy_kj(salt))
        .filter(|h| h.is_finite())
}

/// Something else is dissolved beside the curve salt, or more of one of its
/// own ions than of the other: the pure-water curve is not exact here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotBinary {
    pub salt: &'static str,
}

/// Ions treated as solvent traces rather than solutes for the binary test.
const SOLVENT_TRACE_IONS: &[&str] = &["H+", "OH-"];
/// Moles below which another solute does not break the binary domain.
const BINARY_TRACE_MOLES: f64 = 1e-6;
/// Fraction of the curve salt's own dissolved amount allowed for trace
/// hydrolysis and spectator ions the aqueous solver produces from that same
/// salt (NH4+ hydrolysis gives H+ and NH3 at the 1e-4 level). A genuinely
/// added second salt is orders of magnitude larger and still refuses.
const BINARY_RELATIVE_TRACE: f64 = 1e-3;

fn aqueous(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

fn liquid_water_g(vessel: &Vessel) -> f64 {
    let mol: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid && p.species.0 == "water")
        .map(|p| p.moles.0)
        .sum();
    mol * crate::constants::WATER_MOLAR_MASS_G_PER_MOL
}

/// The curve salt this vessel's solution is a binary solution of, with the
/// amount dissolved, or `None` when no curve salt is dissolved here.
/// `Err` when one is dissolved but the solution is not binary.
pub fn binary_solution(
    vessel: &Vessel,
) -> Option<Result<(&'static SolubilityCurve, f64), NotBinary>> {
    let curve = CURVES.iter().find(|c| {
        aqueous(vessel, c.cation.0) > BINARY_TRACE_MOLES
            && aqueous(vessel, c.anion.0) > BINARY_TRACE_MOLES
    })?;
    let units_c = aqueous(vessel, curve.cation.0) / curve.cation.1;
    let units_a = aqueous(vessel, curve.anion.0) / curve.anion.1;
    let paired = units_c.min(units_a);
    let unpaired = (units_c - units_a).abs();
    let trace = BINARY_TRACE_MOLES.max(paired * BINARY_RELATIVE_TRACE);
    let others = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous)
        .filter(|p| {
            p.species.0 != curve.cation.0
                && p.species.0 != curve.anion.0
                && !SOLVENT_TRACE_IONS.contains(&p.species.0.as_str())
        })
        .map(|p| p.moles.0)
        .sum::<f64>();
    if others > trace || unpaired > trace {
        return Some(Err(NotBinary { salt: curve.salt }));
    }
    Some(Ok((curve, paired)))
}

/// Salt-equivalent moles of this curve salt in solution, counting both the
/// undissociated aqueous molecule the saturation ledger books and the
/// paired ions the aqueous solver returns after speciation.
pub fn dissolved_moles(vessel: &Vessel, curve: &SolubilityCurve) -> f64 {
    let molecular = aqueous(vessel, curve.salt);
    let paired = (aqueous(vessel, curve.cation.0) / curve.cation.1)
        .min(aqueous(vessel, curve.anion.0) / curve.anion.1);
    molecular + paired
}

/// Species withdrawals that take `moles` of the salt out of solution,
/// without mutating the vessel; returns the plan and salt-equivalent amount
/// actually covered. Used by both the direct and delta solvers.
pub fn withdrawal_plan(
    vessel: &Vessel,
    curve: &SolubilityCurve,
    moles: f64,
) -> (Vec<(SpeciesId, Phase, f64)>, f64) {
    let mut left = moles.max(0.0);
    let mut plan = Vec::new();
    let molecular = aqueous(vessel, curve.salt);
    if molecular > 0.0 && left > 0.0 {
        let take = molecular.min(left);
        plan.push((SpeciesId::new(curve.salt), Phase::Aqueous, take));
        left -= take;
    }
    if left > 0.0 {
        let units_c = aqueous(vessel, curve.cation.0) / curve.cation.1;
        let units_a = aqueous(vessel, curve.anion.0) / curve.anion.1;
        let take = left.min(units_c).min(units_a);
        if take > 0.0 {
            plan.push((
                SpeciesId::new(curve.cation.0),
                Phase::Aqueous,
                take * curve.cation.1,
            ));
            plan.push((
                SpeciesId::new(curve.anion.0),
                Phase::Aqueous,
                take * curve.anion.1,
            ));
            left -= take;
        }
    }
    let withdrawn = moles.max(0.0) - left;
    (plan, withdrawn)
}

/// Move `moles` of a curve salt out of solution onto the solid, keeping
/// every element and the charge balance.
pub fn apply(vessel: &mut Vessel, curve: &SolubilityCurve, moles: f64) {
    let (plan, withdrawn) = withdrawal_plan(vessel, curve, moles);
    for (species, phase, amount) in plan {
        vessel.withdraw_phase(&species, Moles(amount), phase);
    }
    vessel.deposit(SpeciesId::new(curve.salt), Moles(withdrawn), Phase::Solid);
}

/// Is a SOLID portion of this curve salt held by this ledger rather than
/// handed to an aqueous engine to dissolve? Yes exactly when the solution
/// is already saturated with it at the vessel's temperature: re-dissolving
/// such crystals in the next aqueous step would undo the crystallisation
/// (and, on a priced route, charge its heat back).
pub fn holds_solid(vessel: &Vessel, salt: &str) -> bool {
    if crate::cryohydrate::holds_solid(vessel, salt) {
        return true;
    }
    let Some(curve) = curve_for(salt).filter(|c| c.runtime_admitted) else {
        return false;
    };
    let dissolved = dissolved_moles(vessel, curve);
    let water_g = liquid_water_g(vessel);
    let capacity = curve
        .capacity_mol(water_g, vessel.temperature.0)
        .or_else(|| {
            // Outside the curve's measured domain the solid already present
            // is still the ledger's crystal rather than food for the aqueous
            // engine: hold it when the solution is at least saturated at the
            // nearest measured point (the eutectic physics is refused, not
            // guessed).
            let (lo, hi) = curve.domain_k();
            curve.capacity_mol(water_g, vessel.temperature.0.clamp(lo, hi))
        });
    let Some(capacity) = capacity else {
        return false;
    };
    // Trace hydrolysis of the curve salt can leave the paired ion count a
    // few parts in 10^5 below the curve capacity after a crystallisation
    // solve; the crystals are still the saturated ledger's crystals, not
    // food to re-dissolve on the next aqueous pass.
    if dissolved < capacity * (1.0 - BINARY_RELATIVE_TRACE) {
        return false;
    }
    let ions_present = aqueous(vessel, curve.cation.0) > BINARY_TRACE_MOLES
        && aqueous(vessel, curve.anion.0) > BINARY_TRACE_MOLES;
    if ions_present {
        return matches!(
            binary_solution(vessel),
            Some(Ok((found, _))) if found.salt == curve.salt
        );
    }
    // Before speciation the saturation ledger books the dissolved part as
    // the molecular aqueous species. It is still the same saturated
    // solution, provided nothing else is dissolved alongside it.
    let molecular = aqueous(vessel, curve.salt);
    if molecular <= 0.0 {
        return false;
    }
    let others = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous)
        .filter(|p| {
            p.species.0 != curve.salt && !SOLVENT_TRACE_IONS.contains(&p.species.0.as_str())
        })
        .map(|p| p.moles.0)
        .sum::<f64>();
    others <= BINARY_TRACE_MOLES.max(dissolved * BINARY_RELATIVE_TRACE)
}

/// Whether a curve salt is the only one in this solution, dissolved already or
/// not. Its curve was measured in pure water and is exact only then.
pub fn alone_in_solution(vessel: &Vessel, salt: &str) -> bool {
    match binary_solution(vessel) {
        Some(Ok((found, _))) => found.salt == salt,
        Some(Err(_)) => false,
        None => {
            let others: f64 = vessel
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Aqueous && p.species.0 != salt)
                .filter(|p| !SOLVENT_TRACE_IONS.contains(&p.species.0.as_str()))
                .map(|p| p.moles.0)
                .sum();
            others <= BINARY_TRACE_MOLES
        }
    }
}

/// How much of `solid_moles` of a curve salt the water still has room for at
/// the vessel's own temperature.
///
/// Dissolving most of these salts chills the water, and the chilled water
/// holds less. That coupling belongs to the caller: the routed aqueous engine
/// iterates on the temperature and asks again at each trial, and the settled
/// pair is the root of `dissolved + x = capacity(T(x))`. Only the dissolved
/// amount is charged, so 0.5 mol KNO3 in 50 mL water settles near 11 C with
/// most of the salt undissolved instead of dissolving entirely and chilling
/// the beaker to 197 K. (An answer that already allowed for its own chill,
/// asked again at the chilled trial, counted the chill twice: 0.078 mol
/// where the curve holds 0.108.)
///
/// Past an end of the measured range the solubility there answers.
///
/// `None` without an admitted curve or without water.
pub fn dissolvable_moles(vessel: &Vessel, salt: &str, solid_moles: f64) -> Option<f64> {
    let curve = curve_for(salt).filter(|c| c.runtime_admitted)?;
    if solid_moles.is_nan() || solid_moles <= 0.0 {
        return None;
    }
    // Beside other salts the pure-water figure still bounds it, as it does a
    // bulk salt (`derived::undissolvable_moles`): not exact, but no licence
    // to dissolve without end. Crystallising out of a mixture stays refused.
    let dissolved = dissolved_moles(vessel, curve);
    let water_g = liquid_water_g(vessel);
    if water_g <= 0.0 {
        return None;
    }
    let (lowest, highest) = curve.domain_k();
    let capacity = curve.capacity_mol(water_g, vessel.temperature.0.clamp(lowest, highest))?;
    Some((capacity - dissolved).clamp(0.0, solid_moles))
}

/// How much of `solid_moles` goes in when the water is left to chill as it
/// does: the root `x` of `dissolved + x = capacity(T(x))`, for the saturation
/// ledger, which moves the salt once and does not iterate on the temperature.
/// Capacity falls and the dissolved amount rises with `x`, so the root is
/// unique. A vessel in a bath, or a salt without a priced heat, stays at its
/// temperature.
pub fn dissolvable_moles_chilled(vessel: &Vessel, salt: &str, solid_moles: f64) -> Option<f64> {
    let at_this_temperature = dissolvable_moles(vessel, salt, solid_moles)?;
    let curve = curve_for(salt)?;
    let (lowest, _) = curve.domain_k();
    let (dissolved, water_g) = (dissolved_moles(vessel, curve), liquid_water_g(vessel));
    Some(dissolving_until_chilled(
        vessel,
        salt,
        at_this_temperature,
        |chilled, x| {
            curve
                .capacity_mol(water_g, chilled.max(lowest))
                .is_some_and(|capacity| dissolved + x <= capacity)
        },
    ))
}

/// How much of `most` moles goes in before the solution, chilled by it, is
/// full. `has_room` says whether a solution at a temperature holds as much.
pub(crate) fn dissolving_until_chilled(
    vessel: &Vessel,
    solute: &str,
    most: f64,
    has_room: impl Fn(f64, f64) -> bool,
) -> f64 {
    let Some(dh_kj) = dissolution_enthalpy_kj(solute).filter(|dh| *dh > 0.0) else {
        return most;
    };
    if matches!(vessel.thermal_mode, crate::ThermalMode::Thermostatted(_)) {
        return most;
    }
    let has_room = |x: f64| has_room(vessel.temperature_after(-x * dh_kj * 1000.0), x);
    let (mut low, mut high) = (0.0, most);
    if has_room(high) {
        return high;
    }
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if has_room(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// The part of `solid_moles` that goes in whatever its own chill does: what
/// the water holds at the coldest measured point. A curveless solid, or one
/// in a waterless liquid, has no such floor and is returned whole. Beside ice
/// and its own saturated solution a salt rests, and nothing goes in.
pub fn certainly_dissolvable_moles(vessel: &Vessel, salt: &str, solid_moles: f64) -> f64 {
    // In a melt how much of it is solid is settled with the rest.
    if crate::own_water::settles(vessel, salt) {
        return 0.0;
    }
    if crate::cryohydrate::holds_solid(vessel, salt) {
        return 0.0;
    }
    let Some(curve) = curve_for(salt).filter(|c| c.runtime_admitted) else {
        return solid_moles;
    };
    let water_g = liquid_water_g(vessel);
    if water_g <= 0.0 {
        return solid_moles;
    }
    let (lowest, _) = curve.domain_k();
    curve
        .capacity_mol(water_g, lowest)
        .map_or(solid_moles, |cap| {
            (cap - dissolved_moles(vessel, curve)).clamp(0.0, solid_moles)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shipped_curve_passes_its_structural_audit() {
        assert!(audit_curves().is_empty(), "{:?}", audit_curves());
    }

    #[test]
    fn kno3_curve_reads_the_measured_points_and_refuses_outside_them() {
        let c = curve_for("KNO3").unwrap();
        assert!((c.grams_per_100g_water(273.15 + 30.80).unwrap() - 47.52).abs() < 1e-9);
        assert!((c.grams_per_100g_water(273.15 + 91.65).unwrap() - 210.20).abs() < 1e-9);
        assert!(c.grams_per_100g_water(273.15).is_none());
        assert!(c.grams_per_100g_water(273.15 + 95.0).is_none());
        assert!(curve_for("NaCl").is_none(), "halite is the routed engine's");
    }
}
