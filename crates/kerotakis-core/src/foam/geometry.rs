//! Upright glassware, in the same coordinates as the bench. Each consecutive
//! pair of [y, inner diameter] stations bounds a circular frustum. The table
//! runs from floor to rim, with y decreasing. Capacity and height set the
//! physical scales independently so changing the drawing scale has no effect.
//!
//! The beaker is the 250 mL low form of ISO 3819:2015, table 1: 70 mm across
//! with a 1.1 mm wall, 95 mm high. That gives 36 cm², and 0.33 L to the rim
//! after the base and its rounded edge. Other pieces are teaching estimates.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::vessel::{MouthClosure, Vessel};

#[derive(serde::Deserialize)]
pub(crate) struct Glass {
    pub(super) capacity_ml: f64,
    pub(super) height_cm: f64,
    pub(super) profile: Vec<[f64; 2]>,
}

static GLASSES: LazyLock<BTreeMap<String, Glass>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../web/glassware.json"))
        .expect("built-in glassware profiles")
});

// Common factor π/12 cancels when a volume is divided by rim capacity.
fn section(a: f64, b: f64) -> f64 {
    a * a + a * b + b * b
}

pub(super) fn segment_volume(pair: &[[f64; 2]]) -> f64 {
    let [bottom, a] = pair[0];
    let [top, b] = pair[1];
    (bottom - top) * section(a, b)
}

/// The same fixed-capacity construction as the bench. Work in millimetres
/// here. From the bottom up the glass has a 3 mm heel, a cylindrical body,
/// a tapered shoulder and a straight neck. Integrating their cross sections
/// gives a quadratic in body diameter, so no rescaling changes the bore.
pub(crate) fn custom_flask(label: &str) -> Option<Glass> {
    if label.starts_with("flask_p_") {
        return super::profile(label).map(|p| p.glass);
    }
    let [mouth, neck, shoulder, capacity_ml, height] = crate::vessel::flask_dimensions(label)?;
    let heel = 3.0;
    let foot = 0.84;
    let straight = height - neck - shoulder - heel;
    let a = straight + (heel * section(foot, 1.0) + shoulder) / 3.0;
    let b = shoulder * mouth / 3.0;
    let c = (neck + shoulder / 3.0) * mouth * mouth - 4000.0 * capacity_ml / std::f64::consts::PI;
    let body = ((b * b - 4.0 * a * c).sqrt() - b) / (2.0 * a);
    Some(Glass {
        capacity_ml,
        height_cm: height / 10.0,
        profile: vec![
            [height, foot * body],
            [height - heel, body],
            [neck + shoulder, body],
            [neck, mouth],
            [0.0, mouth],
        ],
    })
}

impl Glass {
    pub(crate) fn opening(&self, liters: f64) -> (f64, f64) {
        let width = self.profile.last().unwrap()[1] / 1000.0;
        (
            width,
            (self.height_cm - self.level_cm(liters)).max(0.0) / 100.0,
        )
    }

    /// Series diffusion resistance of the gas column expressed as metres
    /// of tubing at the mouth bore. For a linear taper, the integral of
    /// 1/diameter² over a segment is length / (bottom * top diameter).
    /// Custom profiles use mm measured downwards from the rim.
    pub(crate) fn air_path_m(&self, below: f64) -> f64 {
        let bore = self.profile.last().unwrap()[1];
        let mut length = 0.0;
        for pair in self.profile.windows(2).rev() {
            let [bottom, a] = pair[0];
            let [top, b] = pair[1];
            let depth = (below * 1000.0).min(bottom) - top;
            if depth <= 0.0 {
                break;
            }
            let d = b + (a - b) * depth / (bottom - top);
            length += depth * bore * bore / (d * b);
        }
        length / 1000.0
    }

    /// Approximate the outside by the inside wall when thickness is unknown.
    pub(crate) fn wall_m2(&self) -> f64 {
        let base = self.profile[0][1].powi(2) / 4.0;
        let sides: f64 = self
            .profile
            .windows(2)
            .map(|p| {
                let [y, a] = p[0];
                let [z, b] = p[1];
                (a + b) * 0.5 * (y - z).hypot((a - b) * 0.5)
            })
            .sum();
        std::f64::consts::PI * (base + sides) / 1e6
    }

    fn level_cm(&self, liters: f64) -> f64 {
        let fraction = liters * 1000.0 / self.capacity_ml;
        if fraction <= 0.0 {
            return 0.0;
        }
        if fraction >= 1.0 {
            return self.height_cm;
        }
        let floor = self.profile[0][0];
        let rim = self.profile[self.profile.len() - 1][0];
        let mut left = fraction * self.profile.windows(2).map(segment_volume).sum::<f64>();
        for pair in self.profile.windows(2) {
            let volume = segment_volume(pair);
            if left > volume {
                left -= volume;
                continue;
            }
            let [bottom, a] = pair[0];
            let [top, b] = pair[1];
            let x = left / volume;
            // In a frustum, diameter cubed is linear in volume. Divide the
            // filled volume by its own mean area to get the filled length,
            // avoiding subtraction of nearly equal diameters at a slight taper.
            let t = if a == b || x == 0.0 {
                x
            } else {
                let d = ((1.0 - x) * a.powi(3) + x * b.powi(3)).cbrt();
                x * section(a, b) / section(a, d)
            };
            return self.height_cm * (floor - bottom + t * (bottom - top)) / (floor - rim);
        }
        self.height_cm
    }
}

/// The foam layer *in* the glass, and the excess that can leave its mouth.
/// Excess is a snapshot of the foam inventory, never cumulative liquid loss.
pub(crate) fn project(vessel: &Vessel, liquid_l: f64) -> (f64, f64) {
    let foam_l = vessel.foam.volume_liters;
    if foam_l <= 0.0 {
        return (0.0, 0.0);
    }
    let custom = custom_flask(&vessel.label);
    let glass = custom
        .as_ref()
        .or_else(|| GLASSES.get(&vessel.label))
        .unwrap_or(&GLASSES["beaker"]);
    let height = (glass.level_cm(liquid_l + foam_l) - glass.level_cm(liquid_l)).max(0.0);
    let overflow = if vessel.uses_atmospheric_reservoir() && vessel.closure == MouthClosure::Open {
        // A liquid already above the rim must not be reported as extra foam.
        (liquid_l + foam_l - glass.capacity_ml / 1000.0).clamp(0.0, foam_l)
    } else {
        0.0
    };
    (height, overflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::VesselId;

    #[test]
    fn custom_flasks_keep_their_capacity_and_bore_at_all_corners() {
        for mouth in [12, 42] {
            for neck in [10, 45] {
                for shoulder in [10, 60] {
                    let kind = format!("flask_{mouth}_{neck}_{shoulder}");
                    let glass = custom_flask(&kind).unwrap();
                    let integral: f64 = glass.profile.windows(2).map(segment_volume).sum();
                    let ml = integral * std::f64::consts::PI / 12_000.0;
                    assert!((ml - 250.0).abs() < 1e-10, "{kind}: {ml}");
                    assert!(glass.profile.windows(2).all(|p| segment_volume(p) > 0.0));
                    let area = std::f64::consts::PI * f64::from(mouth).powi(2) / 4.0;
                    let top = glass.level_cm(0.249);
                    assert!((12.5 - top - 100.0 / area).abs() < 1e-10, "{kind}");
                }
            }
        }
    }

    #[test]
    fn sized_flasks_share_the_bench_ruler_and_exchange_through_the_bore() {
        for (suffix, ml, cm, at_125) in [
            ("", 250.0, 12.5, 3.6402701646293636),
            ("_500_200", 500.0, 20.0, 3.7208304936447183),
            ("_750_250", 750.0, 25.0, 3.3190534175666926),
        ] {
            let kind = format!("flask_18_30_45{suffix}");
            let glass = custom_flask(&kind).unwrap();
            let integral: f64 = glass.profile.windows(2).map(segment_volume).sum();
            assert!((integral * std::f64::consts::PI / 12_000.0 - ml).abs() < 1e-10);
            assert!((glass.level_cm(0.125) - at_125).abs() < 1e-9);
            let (width, below) = glass.opening(0.125);
            assert_eq!(width, 0.018);
            assert!((below * 100.0 - (cm - at_125)).abs() < 1e-9);
            assert_eq!(crate::clock::exchange_area_m2(&kind), glass.wall_m2());
            let area = crate::clock::free_surface_area_m2(&kind);
            assert!((area - std::f64::consts::PI * 0.009_f64.powi(2)).abs() < 1e-14);
            let mut vessel = Vessel::new(VesselId(0), kind.as_str());
            vessel.foam.volume_liters = 0.005;
            let (height, overflow) = project(&vessel, ml / 1000.0 - 0.002);
            assert!((height - 0.0002 / area).abs() < 1e-9);
            assert!((overflow - 0.003).abs() < 1e-12);
        }
    }

    #[test]
    fn saved_custom_flask_keeps_its_label_and_foam_projection() {
        let kind = "flask_18_30_45";
        let mut vessel = Vessel::new(VesselId(0), kind);
        vessel.foam.volume_liters = 0.005;
        let json = serde_json::to_string(&vessel).unwrap();
        let restored: Vessel = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.label, kind);
        assert!(restored.geometry.thin_glass);
        let (height, overflow) = project(&restored, 0.248);
        let expected = 200.0 / (std::f64::consts::PI * 9.0 * 9.0);
        assert!((height - expected).abs() < 1e-10);
        assert!((overflow - 0.003).abs() < 1e-12);
        assert_eq!(crate::vessel::path_cm_for(kind), 3.5);
    }

    #[test]
    fn invert_the_volume_of_a_cone_from_both_ends() {
        let mut cone = Glass {
            capacity_ml: 100.0,
            height_cm: 10.0,
            profile: vec![[100.0, 0.0], [0.0, 20.0]],
        };
        assert!((cone.level_cm(0.0125) - 5.0).abs() < 1e-12);
        cone.profile = vec![[100.0, 20.0], [0.0, 0.0]];
        assert!((cone.level_cm(0.0875) - 5.0).abs() < 1e-12);
    }

    #[test]
    fn every_glass_fills_monotonically_from_floor_to_rim() {
        for (kind, glass) in GLASSES.iter() {
            assert!(glass.profile.len() > 1);
            for pair in glass.profile.windows(2) {
                assert!(pair[0][0] > pair[1][0]);
                assert!(pair.iter().all(|station| station[1] >= 0.0));
                assert!(segment_volume(pair) > 0.0);
            }
            let mut last = glass.level_cm(0.0);
            assert_eq!(last, 0.0);
            for i in 1..=100 {
                let next = glass.level_cm(glass.capacity_ml * f64::from(i) / 100_000.0);
                assert!(next > last, "{kind} at {i}%");
                last = next;
            }
            assert_eq!(last, glass.height_cm);
        }
    }

    #[test]
    fn equal_volume_in_a_narrower_neck_stands_taller() {
        let mut glass = Vessel::new(VesselId(0), "flask");
        glass.foam.volume_liters = 0.002;
        let narrow = project(&glass, 0.248);
        glass.label = "wide_flask".into();
        let wide = project(&glass, 0.248);
        assert!(narrow.0 > 2.0 * wide.0);
        assert_eq!((narrow.1, wide.1), (0.0, 0.0));
        glass.label = "beaker".into();
        assert!((project(&glass, 0.1).0 - 2.0 / 36.0).abs() < 1e-12);
    }
}
