//! Axisymmetric cross-sections, specified from the floor upward. The same
//! bounded token travels in scripts, snapshots, recordings and the designer.
use super::geometry::{segment_volume, Glass};

pub(crate) struct Profile {
    pub glass: Glass,
    pub thickness_m: f64,
    pub pet: bool,
}

impl Profile {
    // Thin uniform shell. Material references and limits in FOAM-READINGS.md.
    pub fn capacity_j_k(&self) -> f64 {
        let volumetric = if self.pet {
            1370.0 * 1100.0
        } else {
            2230.0 * 830.0
        };
        self.glass.wall_m2() * self.thickness_m * volumetric
    }

    pub fn conductance(&self, h: f64) -> f64 {
        let conductivity = if self.pet { 0.24 } else { 1.2 };
        self.glass.wall_m2() / (h.recip() + self.thickness_m / conductivity)
    }
}

fn number(field: &str) -> Option<f64> {
    if field.is_empty()
        || field.len() > 3
        || (field.len() > 1 && field.starts_with('0'))
        || !field.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    field.parse::<u16>().ok().map(f64::from)
}

pub(crate) fn profile(label: &str) -> Option<Profile> {
    let mut fields = label.strip_prefix("flask_p_")?.split('_');
    let pet = match fields.next()? {
        "pet" => true,
        "glass" => false,
        _ => return None,
    };
    let tenths = number(fields.next()?)?;
    if !(1.0..=30.0).contains(&tenths) {
        return None;
    }
    let mut stations = Vec::new();
    let mut height = 0.0;
    let mut widest: f64 = 0.0;
    for field in fields {
        let (y, d) = field.split_once('x')?;
        let (y, d) = (number(y)?, number(d)?);
        if stations.len() >= 12
            || !(12.0..=100.0).contains(&d)
            || (if stations.is_empty() {
                y != 0.0
            } else {
                y <= height
            })
        {
            return None;
        }
        height = y;
        widest = widest.max(d);
        stations.push([y, d]);
    }
    if !(100.0..=300.0).contains(&height) || widest * 119.0 > 94.0 * height {
        return None;
    }
    for station in &mut stations {
        station[0] = height - station[0];
    }
    let capacity_ml =
        stations.windows(2).map(segment_volume).sum::<f64>() * std::f64::consts::PI / 12000.0;
    if !(150.0..=1500.0).contains(&capacity_ml) {
        return None;
    }
    Some(Profile {
        glass: Glass {
            capacity_ml,
            height_cm: height / 10.0,
            profile: stations,
        },
        thickness_m: tenths / 10000.0,
        pet,
    })
}

pub(crate) fn flask_summary(label: &str) -> Option<[f64; 3]> {
    if let Some([mouth, _, _, ml, h]) = crate::vessel::flask_dimensions(label) {
        return Some([mouth, ml, h]);
    }
    let g = profile(label)?.glass;
    Some([g.profile.last()?[1], g.capacity_ml, g.height_cm * 10.0])
}

#[cfg(test)]
mod tests {
    use crate::{clock, scene_vessel, script::parse_op, Vessel, VesselId};
    #[test]
    fn measured_cylinder_uses_its_bore_volume_and_wall() {
        let label = "flask_p_pet_3_0x60_180x60";
        let glass = "flask_p_glass_12_0x60_180x60";
        let area = std::f64::consts::PI * 0.03_f64.powi(2);
        let ml = area * 180000.0;
        assert!(parse_op(&format!("new {label}")).is_ok());
        let mut v = Vessel::new(VesselId(0), label);
        v.foam.volume_liters = 0.6;
        let restored: Vessel = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        let scene = scene_vessel(&restored);
        assert_eq!(scene.label, label);
        assert!(!restored.geometry.thin_glass);
        let head = scene.foam.unwrap();
        assert!((head.height_cm - 18.0).abs() < 1e-10);
        assert!((head.overflow_liters - (0.6 - ml / 1000.0)).abs() < 1e-10);
        assert!((clock::free_surface_area_m2(label) - area).abs() < 1e-12);
        let wall = area + std::f64::consts::PI * 0.06 * 0.18;
        assert!(
            (clock::wall_heat_capacity_j_per_k(label) - wall * 0.0003 * 1370.0 * 1100.0).abs()
                < 1e-9
        );
        assert!(
            clock::wall_heat_capacity_j_per_k(glass) > clock::wall_heat_capacity_j_per_k(label)
        );
        assert!(
            clock::ambient_conductance_w_per_k(label) < clock::ambient_conductance_w_per_k(glass)
        );
    }
    #[test]
    fn reject_invalid_profiles_before_creating_a_vessel() {
        for bad in [
            "glass_0_0x60_180x60",
            "glass_3_0x60_0x60_180x60",
            "pet_3_1x60_180x60",
            "pet_03_0x60_180x60",
            "pet_3_0x12_180x12",
            "pet_3_0x60_180x60_",
            "pet_3_0x60_180x60_120x60",
            "steel_2_0x60_180x60",
        ] {
            assert!(parse_op(&format!("new flask_p_{bad}")).is_err());
        }
    }
}
