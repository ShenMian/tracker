use jiff::{SignedDuration, Timestamp};

use crate::{
    astro::{epoch_from_utc, gmst_from_jd_utc},
    coordinates::{Lla, Teme},
};

const SECONDS_PER_DAY: f64 = 24.0 * 60.0 * 60.0;

/// A satellite object with orbital elements.
#[derive(Clone, Debug)]
pub struct Object {
    epoch: Timestamp,
    orbital_period: SignedDuration,
    elements: sgp4::Elements,
    constants: sgp4::Constants,
}

impl Object {
    /// Creates a new `Object` from SGP4 elements.
    ///
    /// # Errors
    ///
    /// Returns [`sgp4::ElementsError`] if the elements cannot be initialized by
    /// SGP4.
    pub fn from_elements(elements: sgp4::Elements) -> Result<Self, sgp4::ElementsError> {
        let orbital_period =
            SignedDuration::from_secs((SECONDS_PER_DAY / elements.mean_motion) as i64);

        let datetime = elements.datetime.and_utc();
        let epoch = Timestamp::new(
            datetime.timestamp(),
            datetime.timestamp_subsec_nanos() as i32,
        )
        .unwrap();

        Ok(Self {
            epoch,
            orbital_period,
            constants: sgp4::Constants::from_elements(&elements)?,
            elements,
        })
    }

    /// Returns the name of the object.
    pub fn name(&self) -> Option<&str> {
        self.elements.object_name.as_deref()
    }

    /// Returns the UTC timestamp of the elements.
    pub fn epoch(&self) -> Timestamp {
        self.epoch
    }

    /// Returns the orbital period of the object.
    pub fn orbital_period(&self) -> SignedDuration {
        self.orbital_period
    }

    /// Returns the SGP4 elements of the object.
    pub fn elements(&self) -> &sgp4::Elements {
        &self.elements
    }

    /// Predicts the state of the object at the given time.
    ///
    /// # Errors
    ///
    /// Returns [`sgp4::Error`] if SGP4 propagation fails.
    pub fn predict(&self, time: &Timestamp) -> Result<State, sgp4::Error> {
        let minutes_since_epoch = time.duration_since(self.epoch).as_secs_f64() / 60.0;

        let prediction = self
            .constants
            .propagate(sgp4::MinutesSinceEpoch(minutes_since_epoch))?;

        let teme = Teme::from(prediction.position);
        let epoch = epoch_from_utc(time);
        let gmst = gmst_from_jd_utc(epoch.to_jde_utc_days());
        let ecef = teme.to_ecef(gmst);

        Ok(State {
            position: ecef.to_lla(),
            velocity: prediction.velocity.into(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct State {
    /// The position of the object in geodetic coordinates in km.
    pub position: Lla,
    /// The velocity of the object in km/s.
    pub velocity: Teme,
}

impl State {
    /// Returns the latitude of the object in degrees.
    pub fn latitude(&self) -> f64 {
        self.position.lat
    }

    /// Returns the longitude of the object in degrees.
    pub fn longitude(&self) -> f64 {
        self.position.lon
    }

    /// Returns the altitude of the object in km.
    pub fn altitude(&self) -> f64 {
        self.position.alt
    }

    /// Returns the speed of the object in km/s.
    pub fn speed(&self) -> f64 {
        (self.velocity.x.powi(2) + self.velocity.y.powi(2) + self.velocity.z.powi(2)).sqrt()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use jiff::tz::TimeZone;

    const ISS_LINE1: &str = "1 25544U 98067A   20194.88612269 -.00002218  00000-0 -31515-4 0  9992";
    const ISS_LINE2: &str = "2 25544  51.6461 221.2784 0001413  89.1723 280.4612 15.49507896236008";

    pub(crate) fn iss() -> Object {
        let elements = sgp4::Elements::from_tle(
            Some("ISS (ZARYA)".to_owned()),
            ISS_LINE1.as_bytes(),
            ISS_LINE2.as_bytes(),
        )
        .expect("ISS TLE should parse");
        Object::from_elements(elements).expect("ISS elements should initialize SGP4")
    }

    #[test]
    fn from_elements_derives_metadata() {
        let iss = iss();
        assert_eq!(iss.name(), Some("ISS (ZARYA)"));

        let epoch = iss.epoch().to_zoned_datetime(TimeZone::UTC).datetime();
        assert_eq!(epoch.year(), 2020);
        assert_eq!(epoch.month(), 7);
        assert_eq!(epoch.day(), 12);

        // TLE mean motion is revolutions per day; allow the 1-second
        // truncation in Object::from_elements.
        let expected_period_secs = 86_400.0 / iss.elements().mean_motion;
        let period_secs = iss.orbital_period().as_secs_f64();
        assert!(
            (period_secs - expected_period_secs).abs() < 1.0,
            "orbital period {period_secs} s, expected about {expected_period_secs} s"
        );
    }

    #[test]
    fn speed_is_the_magnitude_of_velocity() {
        let state = State {
            position: Lla::new(0.0, 0.0, 400.0),
            velocity: Teme::new(3.0, 4.0, 0.0),
        };
        assert!((state.speed() - 5.0).abs() < 1e-12);
    }

    #[test]
    fn predict_velocity_matches_sgp4_reference() {
        // SGP4 verification TLE from Vallado et al. Expected TEME velocities
        // were generated with the independent Python sgp4 2.27 package using
        // the WGS84 gravity model (matching sgp4::Constants::from_elements).
        let elements = sgp4::Elements::from_tle(
            Some("VANGUARD 1".to_owned()),
            b"1 00005U 58002B   00179.78495062  .00000023  00000-0  28098-4 0  4753",
            b"2 00005  34.2682 348.7242 1859667 331.7664  19.3264 10.82419157413667",
        )
        .expect("Vanguard TLE should parse");
        let object = Object::from_elements(elements).expect("elements should initialize SGP4");

        let cases = [
            (0, [1.893831080679, 6.405894872518, 4.534806700953]),
            (360, [4.741886113778, -4.151823664357, -2.093940214788]),
            (720, [-4.113791542441, -2.911916882772, -2.557323420821]),
        ];
        for (minutes, expected) in cases {
            let time = object.epoch() + SignedDuration::from_mins(minutes);
            let state = object.predict(&time).expect("propagation should succeed");
            let actual = [state.velocity.x, state.velocity.y, state.velocity.z];
            for (component, (actual, expected)) in actual.iter().zip(expected).enumerate() {
                assert!(
                    (actual - expected).abs() < 1e-6,
                    "t={minutes} min component {component}: {actual}, expected {expected}"
                );
            }
        }
    }

    #[test]
    fn predict_position_matches_skyfield_reference() {
        // Generated with Skyfield 1.55 + sgp4 2.27 using the fixed ISS TLE
        // above; coordinates are WGS84 geodetic at the satellite subpoint.
        // Tolerances account for the simplified UTC-for-UT1 GMST model.
        let iss = iss();
        let cases = [
            (
                SignedDuration::ZERO,
                7.497842586274016,
                -23.005573725387574,
                418.06980119084443,
            ),
            (
                SignedDuration::from_hours(6),
                -26.85843198570414,
                -143.91810877098004,
                426.50633069298584,
            ),
            (
                SignedDuration::from_hours(12),
                -50.592249444110706,
                74.80459253066844,
                436.4286552194518,
            ),
        ];

        for (offset, expected_lat, expected_lon, expected_alt) in cases {
            let state = iss.predict(&(iss.epoch() + offset)).unwrap();
            assert!(
                (state.latitude() - expected_lat).abs() < 0.005,
                "latitude {} vs {expected_lat}",
                state.latitude()
            );
            assert!(
                (state.longitude() - expected_lon).abs() < 0.005,
                "longitude {} vs {expected_lon}",
                state.longitude()
            );
            assert!(
                (state.altitude() - expected_alt).abs() < 0.1,
                "altitude {} vs {expected_alt}",
                state.altitude()
            );
        }
    }
}
