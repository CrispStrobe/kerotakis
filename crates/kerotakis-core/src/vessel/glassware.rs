//! Vessel glassware kinds, optical paths, wall heat capacities, and adjustable-flask geometry.

/// The drawable glassware kinds `new` accepts, each with the light path
/// its geometry gives Beer–Lambert. This is why choosing a vessel is a
/// chemistry decision: the same permanganate is pale in a slim tube and
/// deep purple in a beaker, and the colour pipeline uses THIS number.
pub const VESSEL_KINDS: &[(&str, f64)] = &[
    ("beaker", 4.0),
    ("flask", 3.5),
    ("wide_flask", 3.5),
    ("tube", 1.2),
    ("cylinder", 2.2),
    ("crucible", 3.0),
    // corpus A kit devices: paper substrates (spots, strips, radial flow,
    // paper-towel cells), gas-collection glassware and air-pressure pieces.
    // Their observable behaviour is owned by the named device modules; the
    // optical path is the thin wet-paper layer rather than a beaker: filter
    // paper is 0.18 mm thick, and light scattered in it crosses it a few times.
    ("paper_sheet", 0.1),
    ("folded_paper", 0.1),
    ("perforated_paper", 0.1),
    ("filter_paper", 0.1),
    ("filter_paper_strip", 0.1),
    ("writing_paper_strip", 0.1),
    ("paper_towel", 0.1),
    ("collection_tube", 1.2),
    ("gas_jar", 3.0),
    ("inverted_tube", 1.2),
    ("angled_tube", 1.2),
    ("siphon", 1.5),
    ("liquid_column_thermometer", 1.2),
    ("candle_jar", 4.0),
    ("tea_light", 3.0),
];

/// Heat capacity of an empty porcelain crucible, J/K: a typical 30 mL
/// school crucible of about 25 g (estimated: catalogue mass, not a weighed
/// vessel) times technical porcelain's specific heat, 0.85 J/(g K)
/// (secondary: midpoint of the IEC 60672 class C110 range 0.75-0.9).
///
/// A crucible holds a gram or two of dry charge, about 1 J/K, beside about
/// 21 J/K of porcelain: the burner heats the crucible and the crucible the
/// charge. Billing the charge alone sent 0.005 mol of malachite past CuO to
/// molten Cu2O at the 1500 C flame ceiling on a 10 kJ dose (corpus n31-n34)
/// instead of a few hundred degrees. Glassware holding a liquid carries a
/// wall that is a small fraction of its contents and is not counted yet.
pub const CRUCIBLE_WALL_HEAT_CAPACITY_J_PER_K: f64 = 25.0 * 0.85;

/// Reject negative or overflowing capacities, including in imported logs.
/// The wall integral must remain finite across the entire thermal domain.
pub(crate) fn valid_wall_capacity(c: f64) -> bool {
    c >= 0.0 && (c * 1.0e6).is_finite()
}

/// The heat capacity of the vessel itself that warms and cools with its
/// contents, J/K: the crucible's porcelain, zero for other kinds. Counted
/// only while the vessel holds something, so an empty crucible carries no
/// temperature of its own.
pub fn wall_heat_capacity(label: &str) -> f64 {
    match label {
        "crucible" => CRUCIBLE_WALL_HEAT_CAPACITY_J_PER_K,
        _ => 0.0,
    }
}

/// Adjustable flasks use one canonical token in a command and its snapshot.
/// Dimensions are whole millimetres: inside bore, straight neck, shoulder.
/// The optional pair is rim capacity (mL) and inside height (mm).
/// Only offer sizes that fit the whole range of necks and shoulders.
pub(crate) fn flask_dimensions(kind: &str) -> Option<[f64; 5]> {
    let mut fields = kind.strip_prefix("flask_")?.split('_');
    let mut next = |range: std::ops::RangeInclusive<u8>| {
        let field = fields.next()?;
        if field.len() != 2 || !field.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let value = field.parse::<u8>().ok()?;
        range.contains(&value).then_some(f64::from(value))
    };
    let (mouth, neck, shoulder) = (next(12..=42)?, next(10..=45)?, next(10..=60)?);
    let (capacity, height) = match (fields.next(), fields.next()) {
        (None, None) => (250.0, 125.0),
        (Some("500"), Some("200")) => (500.0, 200.0),
        (Some("750"), Some("250")) => (750.0, 250.0),
        _ => return None,
    };
    fields
        .next()
        .is_none()
        .then_some([mouth, neck, shoulder, capacity, height])
}

/// Preserve the original label on the vessel for the scene and replay.
/// Family-level properties use the same defaults as a stock flask.
pub(crate) fn glassware_family(kind: &str) -> &str {
    if crate::foam::flask_summary(kind).is_some() {
        "flask"
    } else {
        kind
    }
}

/// Keep command and save-file identifiers out of the default English text.
pub(crate) fn glassware_name(kind: &str) -> &str {
    match glassware_family(kind) {
        "wide_flask" => "wide-neck flask",
        family => family,
    }
}

/// The Beer–Lambert path for a vessel label; unknown labels read as the
/// classic beaker rather than guessing.
pub fn path_cm_for(label: &str) -> f64 {
    let label = glassware_family(label);
    VESSEL_KINDS
        .iter()
        .find(|(k, _)| *k == label)
        .map(|(_, p)| *p)
        .unwrap_or(4.0)
}
