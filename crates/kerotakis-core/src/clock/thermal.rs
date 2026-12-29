//! Glassware thermal geometry, ambient conductance, and free-surface transfer rates.

use crate::units::Kelvin;
use crate::vessel::Vessel;

/// The room the bench stands in.
///
/// One number, and the same one `Kelvin::STANDARD` uses, because a
/// teaching bench has exactly one room and every reagent on the shelf is
/// tabulated at it. A settable room temperature is a real feature and this
/// is not it: it would need a `Regulate`-style operator, a saved field and
/// a story about what a "room" is when two benches are open at once.
pub const ROOM_TEMPERATURE: Kelvin = Kelvin(298.15);

/// Below this a temperature move is not announced.
///
/// The same 0.01 K the reconciliation pass in `bench.rs` uses to drop a
/// stale `TemperatureChanged`; stated here so the clock does not emit an
/// event that pass would silently remove.
pub const TEMPERATURE_EVENT_FLOOR_K: f64 = 0.01;

/// Natural-convection heat-transfer coefficient for bench glassware in
/// still room air, W/(m²·K).
///
/// **Where the number comes from.** Bahrami, *Natural Convection*, ENSC
/// 388 (F09) lecture notes, Simon Fraser University
/// (<https://www.sfu.ca/~mbahrami/ENSC%20388/Notes/Natural%20Convection.pdf>,
/// opened 2026-09-06) gives the isothermal vertical plate as
/// `Nu = 0.59 Ra^(1/4)` for `1e4 ≤ Ra ≤ 1e9`, with
/// `Ra = g β (Ts − T∞) L³ / ν² · Pr` and `β = 1/T_film` for an ideal gas.
/// Take a beaker wall as a vertical plate of its own height, `L = 0.095 m`,
/// at `Ts = 70 °C` in a `25 °C` room: the film is 320.7 K, so
/// `β = 3.12e-3 1/K`, and with air at that film temperature
/// (`k = 0.0278 W/(m·K)`, `ν = 17.9e-6 m²/s`, `Pr = 0.703`)
///
/// ```text
/// Ra = 9.81 · 3.12e-3 · 45 · 0.095³ / (17.9e-6)² · 0.703 = 2.6e6
/// Nu = 0.59 · (2.6e6)^(1/4)                             = 23.7
/// h  = Nu · k / L = 23.7 · 0.0278 / 0.095               = 6.9 W/(m²·K)
/// ```
///
/// which is why the constant is 7 and why the familiar "5 to 25 W/(m²·K)
/// for free convection in air" band is the right one to land in. The
/// value is held CONSTANT rather than recomputed per step, and that is an
/// approximation with a direction: `h ∝ ΔT^(1/4)`, so a beaker only two
/// kelvin from the room really loses heat about a third more slowly than
/// this says, and a red-hot one rather faster.
///
/// **Radiation is not modelled at all**, and that is the larger boundary.
/// At 2500 °C a glowing crucible sheds far more by radiation than by
/// convection (σT⁴ against h·ΔT crosses over near 300 °C), so this bench
/// cools a very hot vessel more slowly than a real one. It is stated
/// rather than fudged: adding an emissivity would be a second curated
/// constant and a second claim.
pub const NATURAL_CONVECTION_H_W_PER_M2K: f64 = 7.0;

/// Specific heat capacity of the glass the vessel itself is made of,
/// J/(g·K).
///
/// Borosilicate 3.3 — the laboratory glass a beaker is — is tabulated at
/// about 0.83 kJ/(kg·K) near room temperature by its makers, and the
/// porcelain a crucible is made of is close enough to the same number that
/// this bench does not carry a second one. PENDING REVIEW: no positively
/// identified datasheet page was opened for this row.
pub const WALL_SPECIFIC_HEAT_J_PER_G_K: f64 = 0.83;

/// The geometry the ambient exchange reads off a vessel.
///
/// `VESSEL_KINDS` in `vessel.rs` already turns a label into an optical
/// path length; this is the same idea for heat. Each row is one nominal
/// piece of school glassware, as an equivalent upright cylinder: an
/// outside diameter, a height, and what the empty piece weighs. Nothing
/// here is fitted — they are catalogue dimensions for the commonest size
/// of each kind, and the area and wall heat capacity are arithmetic on
/// them, so a reviewer can check both with a ruler and a balance.
#[derive(Debug, Clone, Copy)]
pub struct GlasswareThermal {
    /// The `Vessel::label` this describes.
    pub kind: &'static str,
    /// Equivalent-cylinder outside diameter, m.
    pub diameter_m: f64,
    /// Height of the wall that faces the room, m.
    pub height_m: f64,
    /// Mass of the empty piece, g.
    pub wall_mass_g: f64,
    pub provenance: &'static str,
}

/// One row per drawable glassware kind, keyed the way `VESSEL_KINDS` is.
pub const GLASSWARE_THERMAL: &[GlasswareThermal] = &[
    GlasswareThermal {
        kind: "beaker",
        diameter_m: 0.070,
        height_m: 0.095,
        wall_mass_g: 100.0,
        provenance: "A 250 mL Griffin low-form borosilicate beaker: 70 mm outside diameter, 95 mm high, about 100 g empty. Side wall plus base is pi*0.070*0.095 + pi*0.070^2/4 = 0.0247 m^2, which is the 0.02 m^2 order of magnitude a bench sheet quotes for one",
    },
    GlasswareThermal {
        kind: "flask",
        diameter_m: 0.065,
        height_m: 0.145,
        wall_mass_g: 120.0,
        provenance: "A 250 mL Erlenmeyer flask, 85 mm across the base and 145 mm high. It is a cone, so the equivalent cylinder takes the MEAN diameter, 65 mm, rather than the base: using the base would over-state the wall by a third",
    },
    GlasswareThermal {
        kind: "tube",
        diameter_m: 0.016,
        height_m: 0.125,
        wall_mass_g: 15.0,
        provenance: "A 16 x 150 mm test tube, about 15 g empty, with 125 mm of it out of the rack and facing the room",
    },
    GlasswareThermal {
        kind: "cylinder",
        diameter_m: 0.026,
        height_m: 0.230,
        wall_mass_g: 90.0,
        provenance: "A 100 mL graduated cylinder, 26 mm across and 230 mm tall on its foot, about 90 g empty",
    },
    GlasswareThermal {
        kind: "crucible",
        diameter_m: 0.040,
        height_m: 0.035,
        wall_mass_g: 25.0,
        provenance: "A 30 mL porcelain crucible, 40 mm across the rim and 35 mm deep, about 25 g. Porcelain, not borosilicate, but its specific heat is within a tenth of the same number and this bench does not carry a second one",
    },
];

/// The geometry for a vessel label; an unknown label reads as the classic
/// beaker, exactly as `vessel::path_cm_for` does for the light path.
pub fn glassware_thermal(label: &str) -> &'static GlasswareThermal {
    // The flask pair varies the bore while holding the thermal model fixed.
    let label = crate::vessel::glassware_family(label);
    let label = if label == "wide_flask" {
        "flask"
    } else {
        label
    };
    GLASSWARE_THERMAL
        .iter()
        .find(|row| row.kind == label)
        .unwrap_or(&GLASSWARE_THERMAL[0])
}

/// Wall area facing the room, m²: an upright cylinder's side plus its base.
///
/// The open mouth is not counted. What evaporates there takes its heat along,
/// which is most of what a hot beaker loses upward ([`crate::drying`]); the
/// warmth the air itself carries off is left out.
pub fn exchange_area_m2(label: &str) -> f64 {
    if let Some(glass) = crate::foam::custom_flask(label) {
        return glass.wall_m2();
    }
    let g = glassware_thermal(label);
    std::f64::consts::PI * g.diameter_m * g.height_m
        + std::f64::consts::PI * g.diameter_m * g.diameter_m / 4.0
}

/// Liquid-side mass transfer velocity for CO₂ across a STILL water
/// surface, m/s.
///
/// Cole & Caraco (1998), *Limnology and Oceanography* 43, 647–656,
/// measured gas transfer on Mirror Lake, New Hampshire with an SF₆
/// tracer and fitted
///
/// ```text
/// k600 = 2.07 + 0.215 * U10^1.7      cm/h,   for U10 < 9 m/s
/// ```
///
/// The intercept is the still-air value — 2.07 cm/h = 5.75e-6 m/s — and
/// it is the one a bench wants, because there is no wind over a beaker.
/// The Schmidt number 600 the fit is normalised to IS CO₂ in fresh water
/// at 20 °C, so this already is a CO₂ velocity and needs no gas-to-gas
/// conversion. That is the only reason a limnology number can be carried
/// across without a second conversion nobody checked.
///
/// It is held CONSTANT with temperature, and that is an approximation with
/// a direction rather than an identity. `k_L ∝ Sc^(-1/2)`, and CO₂'s
/// Schmidt number in fresh water falls from 600 at 20 °C to about 510 at
/// 25 °C, so the room-temperature velocity is really some 8 % higher than
/// this, and a beaker of hot water higher again. Left flat deliberately: a
/// temperature-dependent `k_L` is a second correlation and a second claim,
/// and 8 % is far inside the lake-versus-beaker boundary below.
///
/// **It is a lake at low wind and not a beaker, and that is the
/// boundary.** A lake surface at nominally zero wind still has convective
/// overturn and some fetch; a 70 mm beaker has neither, and its walls
/// suppress what little circulation is left. So this is an UPPER bound,
/// and an open vessel here drifts toward the room somewhat faster than a
/// real still one would. Nothing was fitted to make a test pass.
///
/// **Chemical enhancement is not modelled**, and it is the larger
/// omission. In a strongly alkaline solution `CO2 + OH- -> HCO3-` is fast
/// enough to consume CO₂ at the interface and steepen the gradient that
/// drives it; a real bottle of sodium hydroxide skins over with carbonate
/// far faster than this says, by a factor reaching an order of magnitude
/// near pH 12. This clock carries the physical film transfer alone, so it
/// UNDER-states the carbonation of a strong base. Stated rather than
/// fudged, exactly as radiation is for the ambient exchange above.
pub const STILL_SURFACE_K_L_M_PER_S: f64 = 5.75e-6;

/// Partial pressure of CO₂ in room air, atm.
///
/// 3.9083e-4 atm, i.e. 391 ppm. The aqueous adapter has carried this as a
/// log₁₀ for as long as it has had a CO₂ reservoir (`ATMOSPHERIC` in
/// `derived.rs`, −3.408); this is the same number in the units a rate
/// wants, and a test in that crate asserts the two still agree, so a
/// later edit cannot move one without the other.
///
/// It sits a little below the current global mean, which passed 420 ppm
/// some years ago. Left where it was deliberately: raising it moves the
/// equilibrium pH of every open vessel on the bench, which is a decision
/// about the whole corpus and not a detail of this clock.
pub const ATMOSPHERIC_CO2_ATM: f64 = 3.9083e-4;

/// The free liquid surface an open vessel exchanges gas across, m².
///
/// The mouth of the equivalent cylinder, `pi*d^2/4` — the one face
/// [`exchange_area_m2`] deliberately does NOT count, because for heat it
/// is a plume rather than a wall. For gas it is the whole story:
/// dissolved CO₂ leaves, and room CO₂ arrives, through the top and
/// nowhere else.
///
/// It is the vessel's MOUTH and not the liquid's own surface, so a beaker
/// holding 5 mL is credited the same area as one holding 200. That is
/// exact for the cylinder each row is modelled as, and for the conical
/// flask it inherits the same mean-diameter approximation already taken
/// for heat. Adjustable flasks instead specify the actual bore.
pub fn free_surface_area_m2(label: &str) -> f64 {
    if let Some([mouth, ..]) = crate::foam::flask_summary(label) {
        return std::f64::consts::PI * (mouth / 2000.0).powi(2);
    }
    let g = glassware_thermal(label);
    std::f64::consts::PI * g.diameter_m * g.diameter_m / 4.0
}

/// How much water a dissolving gas saturates per second through the surface, m³/s.
///
/// Still water has the film of [`STILL_SURFACE_K_L_M_PER_S`], or its own depth
/// if that is thinner: over damp metal a gas has next to nothing to cross.
/// Stirring renews the surface about once in the time the liquid takes across
/// the vessel, and each renewal takes up gas by diffusion (penetration theory).
/// The surface is taken to move as fast as the stirrer's tip, an upper bound.
///
/// Oil floating on still water is a second film in series with the water's: its
/// thickness over [`OIL_PERMEABILITY_M2_PER_S`]. Stirring breaks it into drops.
pub(crate) fn surface_transfer_m3_per_s(
    vessel: &Vessel,
    diffusivity_m2_per_s: f64,
    tip_speed_m_s: f64,
) -> f64 {
    let area = free_surface_area_m2(&vessel.label);
    let depth = vessel.liquid_volume().0 / 1000.0 / area;
    if depth <= 0.0 {
        return 0.0;
    }
    let across = 2.0 * (area / std::f64::consts::PI).sqrt();
    let stirred = 2.0
        * (diffusivity_m2_per_s * tip_speed_m_s.max(0.0) / (std::f64::consts::PI * across)).sqrt();
    let film = STILL_SURFACE_K_L_M_PER_S
        .max(diffusivity_m2_per_s / depth)
        .max(stirred);
    let oil_m = if tip_speed_m_s > 0.0 {
        0.0
    } else {
        crate::material::floating_oil_l(vessel) / 1000.0 / area
    };
    area / (1.0 / film + oil_m / OIL_PERMEABILITY_M2_PER_S)
}

/// Oxygen through oil, m2/s, counted in water: its diffusivity in olive oil at
/// 298 K, 2.3e-10 m2/s, times how much more of it oil dissolves than water,
/// 1.69e-3 cm3 (STP) per cm3 and kPa over water's 2.79e-4 (Table 3, values from
/// a molecular simulation, of "Antioxidant Behavior Affected by Polarity in the
/// Olive Oil", ACS Omega 2021, 6, 7119, doi:10.1021/acsomega.1c00120). A measurement gives five times for
/// sunflower oil (HAL hal-01530780, abstract). Used for every oil.
const OIL_PERMEABILITY_M2_PER_S: f64 = 2.3e-10 * 1.69e-3 / 2.79e-4;

/// What the empty vessel itself can hold, J/K.
pub fn wall_heat_capacity_j_per_k(label: &str) -> f64 {
    if let Some(profile) = crate::foam::profile(label) {
        return profile.capacity_j_k();
    }
    // Estimate a constant glass mass per wall area from the stock flask.
    let scale = if crate::vessel::flask_dimensions(label).is_some() {
        exchange_area_m2(label) / exchange_area_m2("flask")
    } else {
        1.0
    };
    glassware_thermal(label).wall_mass_g * scale * WALL_SPECIFIC_HEAT_J_PER_G_K
}

/// `h·A` for a vessel, W/K — the whole ambient model in one number.
///
/// For the default beaker: 7.0 W/(m²·K) × 0.0247 m² = 0.173 W/K, so a
/// beaker 45 K above the room sheds about 7.8 W and a block of dry ice
/// 103.5 K below it takes about 17.9 W.
pub fn ambient_conductance_w_per_k(label: &str) -> f64 {
    if let Some(profile) = crate::foam::profile(label) {
        return profile.conductance(NATURAL_CONVECTION_H_W_PER_M2K);
    }
    NATURAL_CONVECTION_H_W_PER_M2K * exchange_area_m2(label)
}
