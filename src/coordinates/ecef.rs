use super::Lla;

/// A position in ECEF frame.
#[derive(Clone, PartialEq, Debug)]
pub struct Ecef {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Ecef {
    /// Creates a new `Ecef`.
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Ecef { x, y, z }
    }

    /// Converts the position to a geodetic position.
    ///
    /// <https://en.wikipedia.org/wiki/Geographic_coordinate_conversion#From_ECEF_to_geodetic_coordinates>
    pub fn to_lla(&self) -> Lla {
        use super::wgs84::*;

        // Calculate longitude
        let longitude = self.y.atan2(self.x);

        // Calculate latitude
        let p = (self.x.powi(2) + self.y.powi(2)).sqrt();
        let theta = (self.z * A).atan2(p * B);
        let (sin_theta, cos_theta) = theta.sin_cos();
        let latitude = (self.z + EP2 * B * sin_theta.powi(3)).atan2(p - E2 * A * cos_theta.powi(3));

        // Calculate altitude using the more stable axis away from the equator.
        let (sin_lat, cos_lat) = latitude.sin_cos();
        let n = A / (1.0 - E2 * sin_lat.powi(2)).sqrt();
        let altitude = if cos_lat.abs() > sin_lat.abs() {
            p / cos_lat - n
        } else {
            self.z / sin_lat - n * (1.0 - E2)
        };

        Lla::new(latitude.to_degrees(), longitude.to_degrees(), altitude)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinates::wgs84;

    fn assert_close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn to_lla_converts_known_points() {
        let equator = Ecef::new(wgs84::A, 0.0, 0.0).to_lla();
        assert_close(equator.lat, 0.0, 1e-9);
        assert_close(equator.lon, 0.0, 1e-9);
        assert_close(equator.alt, 0.0, 1e-9);

        let east = Ecef::new(0.0, wgs84::A, 0.0).to_lla();
        assert_close(east.lat, 0.0, 1e-9);
        assert_close(east.lon, 90.0, 1e-9);
        assert_close(east.alt, 0.0, 1e-9);

        let north_pole = Ecef::new(0.0, 0.0, wgs84::B).to_lla();
        assert_close(north_pole.lat, 90.0, 1e-9);
        assert_close(north_pole.lon, 0.0, 1e-9);
        assert_close(north_pole.alt, 0.0, 1e-6);

        let south_pole = Ecef::new(0.0, 0.0, -wgs84::B).to_lla();
        assert_close(south_pole.lat, -90.0, 1e-9);
        assert_close(south_pole.lon, 0.0, 1e-9);
        assert_close(south_pole.alt, 0.0, 1e-6);
    }
}
