use jiff::{SignedDuration, Timestamp};

use crate::{
    coordinates::{Lla, Teme},
    utils::*,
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
        let gmst = gmst_from_jd_tt(epoch.to_jde_tt_days());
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
