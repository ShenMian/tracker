use jiff::{SignedDuration, Timestamp};
use rayon::prelude::*;

use crate::{astro::wrap_longitude_deg, coordinates::Lla, object::Object};

/// Minimum elevation in degrees for reliable signal reception; the visibility
/// cutoff.
pub const MIN_VISIBLE_ELEVATION: f64 = 10.0;

/// Calculates ground track points of the object.
///
/// Returns a vector of `(longitude, latitude)` pairs.
pub fn calculate_ground_track(object: &Object, time: &Timestamp) -> Vec<(f64, f64)> {
    (1..object.orbital_period().as_mins())
        .into_par_iter()
        .filter_map(|mins| {
            let state = object
                .predict(&(*time + SignedDuration::from_mins(mins)))
                .ok()?;
            Some((state.longitude(), state.latitude()))
        })
        .collect()
}

/// Calculates the visibility circle for a point on the Earth's surface.
///
/// See <https://en.wikipedia.org/wiki/Great-circle_distance>.
pub fn calculate_visibility_area(position: &Lla) -> Vec<(f64, f64)> {
    const AZIMUTH_STEP: usize = 10;

    let lat0_rad = position.lat.to_radians();
    let lon0_rad = position.lon.to_radians();
    let earth_radius = 6371.0088_f64; // mean Earth radius in km
    let radius_ratio = earth_radius / (earth_radius + position.alt.max(0.1));
    let mask_rad = MIN_VISIBLE_ELEVATION.to_radians();
    // cos(c + mask) = R / (R + h) * cos(mask)
    let central_angle_rad = (radius_ratio * mask_rad.cos()).acos() - mask_rad;
    let mut points = Vec::with_capacity(360 / AZIMUTH_STEP);
    for az in (-180..=180)
        .step_by(AZIMUTH_STEP)
        .map(|az| (az as f64).to_radians())
    {
        let lat_rad = (lat0_rad.sin() * central_angle_rad.cos()
            + lat0_rad.cos() * central_angle_rad.sin() * az.cos())
        .asin();
        let y = az.sin() * central_angle_rad.sin() * lat0_rad.cos();
        let x = central_angle_rad.cos() - lat0_rad.sin() * lat_rad.sin();
        let lon_rad = lon0_rad + y.atan2(x);
        let lat_deg = lat_rad.to_degrees();
        let lon_deg = wrap_longitude_deg(lon_rad.to_degrees());
        points.push((lon_deg, lat_deg));
    }
    points
}

/// Calculates sky track points `(azimuth, elevation)` in degrees for the
/// object as seen from a ground station.
pub fn calculate_sky_track(
    object: &Object,
    ground_station: &Lla,
    time: &Timestamp,
) -> Vec<(f64, f64)> {
    const WINDOW_MINUTES: i64 = 30;
    const STEP_MIN: usize = 1;

    (-WINDOW_MINUTES..=WINDOW_MINUTES)
        .step_by(STEP_MIN)
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter_map(|mins| {
            let state = object
                .predict(&(*time + SignedDuration::from_mins(mins)))
                .ok()?;
            let (az, el) = state.position.az_el(ground_station);
            if el < MIN_VISIBLE_ELEVATION {
                return None;
            }
            Some((az, el))
        })
        .collect()
}

/// Calculates satellite pass time segments within a given time window.
pub fn calculate_pass_times(
    object: &Object,
    observer: &Lla,
    start_time: &Timestamp,
    end_time: &Timestamp,
) -> Vec<(Timestamp, Timestamp)> {
    debug_assert!(start_time <= end_time);

    const TIME_STEP: SignedDuration = SignedDuration::from_mins(1);

    let mut pass_segments = Vec::new();
    let mut current_pass_start: Option<Timestamp> = None;

    let mut time = *start_time;
    while time <= *end_time {
        // Treat unresolvable steps as not visible.
        let is_visible = object
            .predict(&time)
            .is_ok_and(|state| state.position.az_el(observer).1 >= MIN_VISIBLE_ELEVATION);

        match (current_pass_start, is_visible) {
            (None, true) => {
                // Start of a new pass
                current_pass_start = Some(time);
            }
            (Some(start), false) => {
                // End of current pass
                pass_segments.push((start, time - TIME_STEP));
                current_pass_start = None;
            }
            _ => {}
        }

        time += TIME_STEP;
    }

    if let Some(start) = current_pass_start {
        pass_segments.push((start, *end_time));
    }

    pass_segments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::tests::iss;

    #[test]
    fn pass_times_match_skyfield_reference() {
        // Skyfield 1.55 + sgp4 2.27 for the ISS TLE above and an observer at
        // 0°N, 0°E, 0 m: one pass over 12 hours, with the 10° elevation
        // threshold crossed continuously at +35885.942 s (rising) and
        // +36285.097 s (setting), corresponding to 1-minute samples 599..=604.
        let iss = iss();
        let observer = Lla::new(0.0, 0.0, 0.0);
        let start = iss.epoch();
        let end = start + SignedDuration::from_hours(12);
        let passes = calculate_pass_times(&iss, &observer, &start, &end);

        assert_eq!(passes.len(), 1, "unexpected passes: {passes:?}");
        let start_offset = passes[0].0.duration_since(start).as_secs_f64();
        let end_offset = passes[0].1.duration_since(start).as_secs_f64();
        assert!((start_offset - 599.0 * 60.0).abs() < 1e-6);
        assert!((end_offset - 604.0 * 60.0).abs() < 1e-6);
    }

    #[test]
    fn az_el_matches_skyfield_reference() {
        // Skyfield 1.55 for the same TLE and observer at +600 minutes:
        // azimuth 309.8460859819°, altitude 30.9521700685° (unrefracted).
        let iss = iss();
        let observer = Lla::new(0.0, 0.0, 0.0);
        let time = iss.epoch() + SignedDuration::from_mins(600);
        let state = iss.predict(&time).unwrap();
        let (az, el) = state.position.az_el(&observer);
        assert!((az - 309.8460859819).abs() < 0.02, "az {az}");
        assert!((el - 30.9521700685).abs() < 0.02, "el {el}");
    }
}
