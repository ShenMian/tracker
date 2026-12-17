use std::sync::LazyLock;

use reverse_geocoder::ReverseGeocoder;
use serde::Deserialize;

use super::Ecef;

/// Reverse geocoder instance used to convert coordinates to location names.
static GEOCODER: LazyLock<ReverseGeocoder> = LazyLock::new(ReverseGeocoder::new);

/// A position in geodetic coordinates.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct Lla {
    /// Latitude in degrees.
    pub lat: f64,
    /// Longitude in degrees.
    pub lon: f64,
    /// Altitude in km.
    pub alt: f64,
}

impl Lla {
    pub fn new(lat: f64, lon: f64, alt: f64) -> Self {
        debug_assert!((-90.0..=90.0).contains(&lat));
        debug_assert!((-180.0..=180.0).contains(&lon));
        debug_assert!(alt >= 0.0);
        Lla { lat, lon, alt }
    }

    /// Converts the position to a ECEF position.
    ///
    /// <https://en.wikipedia.org/wiki/Geographic_coordinate_conversion#From_geodetic_to_ECEF_coordinates>
    pub fn to_ecef(&self) -> Ecef {
        use super::wgs84::*;

        let lat = self.lat.to_radians();
        let lon = self.lon.to_radians();
        let alt = self.alt;

        let sin_lat = lat.sin();
        let cos_lat = lat.cos();
        let cos_lon = lon.cos();
        let sin_lon = lon.sin();

        let n = A / (1.0 - E2 * sin_lat.powi(2)).sqrt();
        let x = (n + alt) * cos_lat * cos_lon;
        let y = (n + alt) * cos_lat * sin_lon;
        let z = (n * (1.0 - E2) + alt) * sin_lat;

        Ecef::new(x, y, z)
    }

    /// Computes the azimuth and elevation from the observer's position to this
    /// point.
    pub fn az_el(&self, observer: &Lla) -> (f64, f64) {
        // Observer and target in ECEF
        let obs_ecef = observer.to_ecef();
        let tgt_ecef = self.to_ecef();

        // Vector from observer to target in ECEF
        let dx = tgt_ecef.x - obs_ecef.x;
        let dy = tgt_ecef.y - obs_ecef.y;
        let dz = tgt_ecef.z - obs_ecef.z;

        // Convert delta vector to local ENU coordinates at observer
        let lat0 = observer.lat.to_radians();
        let lon0 = observer.lon.to_radians();
        let sin_lat0 = lat0.sin();
        let cos_lat0 = lat0.cos();
        let sin_lon0 = lon0.sin();
        let cos_lon0 = lon0.cos();

        // <https://en.wikipedia.org/wiki/Geographic_coordinate_conversion#From_ECEF_to_ENU>
        let east = -sin_lon0 * dx + cos_lon0 * dy;
        let north = -sin_lat0 * cos_lon0 * dx - sin_lat0 * sin_lon0 * dy + cos_lat0 * dz;
        let up = cos_lat0 * cos_lon0 * dx + cos_lat0 * sin_lon0 * dy + sin_lat0 * dz;

        // Azimuth: angle from north towards east, range [0, 360)
        let az_rad = east.atan2(north);
        let az_deg = az_rad.to_degrees().rem_euclid(360.0);

        // Elevation: angle between local horizontal plane and line-of-sight
        let horizontal_dist = (east.powi(2) + north.powi(2)).sqrt();
        let el_rad = up.atan2(horizontal_dist);
        let el_deg = el_rad.to_degrees();

        // If target is exactly at observer position
        if horizontal_dist == 0.0 && up == 0.0 {
            return (f64::NAN, f64::NAN);
        }

        (az_deg, el_deg)
    }

    /// Returns the city and country name.
    pub fn country_city(&self) -> (String, String) {
        let record = GEOCODER.search((self.lat, self.lon)).record;
        let city = &record.name;
        let country = match isocountry::CountryCode::for_alpha2(&record.cc) {
            Ok(code) => code.name(),
            Err(_) => "Unknown",
        };
        (country.to_owned(), city.to_owned())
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
    fn to_ecef_converts_reference_points() {
        let equatorial = Lla::new(0.0, 0.0, 0.0).to_ecef();
        assert_close(equatorial.x, wgs84::A, 1e-9);
        assert_close(equatorial.y, 0.0, 1e-9);
        assert_close(equatorial.z, 0.0, 1e-9);

        let east = Lla::new(0.0, 90.0, 0.0).to_ecef();
        assert_close(east.x, 0.0, 1e-9);
        assert_close(east.y, wgs84::A, 1e-9);
        assert_close(east.z, 0.0, 1e-9);

        let north_pole = Lla::new(90.0, 0.0, 0.0).to_ecef();
        assert_close(north_pole.x, 0.0, 1e-9);
        assert_close(north_pole.y, 0.0, 1e-9);
        assert_close(north_pole.z, wgs84::B, 1e-9);

        let elevated = Lla::new(0.0, 0.0, 400.0).to_ecef();
        assert_close(elevated.x, wgs84::A + 400.0, 1e-9);
        assert_close(elevated.y, 0.0, 1e-9);
        assert_close(elevated.z, 0.0, 1e-9);
    }

    #[test]
    fn to_ecef_matches_epsg_wgs84_example() {
        // EPSG Guidance Note 7-2 example (WGS84 geodetic to geocentric),
        // independently reproduced with pyproj 3.8.0 / PROJ 9.8.1:
        // 53°48'33.82"N, 2°07'46.38"E, h = 73 m.
        let lla = Lla::new(
            53.0 + 48.0 / 60.0 + 33.82 / 3600.0,
            2.0 + 7.0 / 60.0 + 46.38 / 3600.0,
            0.073,
        );
        let ecef = lla.to_ecef();

        assert_close(ecef.x, 3771.793967641783, 1e-6);
        assert_close(ecef.y, 140.25334189961312, 1e-6);
        assert_close(ecef.z, 5124.304349350536, 1e-6);
    }

    #[test]
    fn az_el_reports_cardinal_directions_at_the_equator() {
        let observer = Lla::new(0.0, 0.0, 0.0);
        let cases = [
            (Lla::new(1.0, 0.0, 0.0), 0.0),
            (Lla::new(0.0, 1.0, 0.0), 90.0),
            (Lla::new(-1.0, 0.0, 0.0), 180.0),
            (Lla::new(0.0, -1.0, 0.0), 270.0),
        ];

        for (target, expected_az) in cases {
            let (az, _) = target.az_el(&observer);
            assert_close(az, expected_az, 1e-9);
        }
    }

    #[test]
    fn az_el_reports_zenith_for_an_overhead_target() {
        let observer = Lla::new(35.0, 139.0, 0.0);
        let target = Lla::new(35.0, 139.0, 400.0);
        let (az, el) = target.az_el(&observer);
        assert!(az.is_finite());
        assert!(el > 89.999, "expected zenith, got elevation {el}");
    }
}
