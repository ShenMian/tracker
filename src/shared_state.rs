use jiff::{SignedDuration, Timestamp};

use crate::{config::SkyConfig, coordinates::Lla, object::Object};

/// Shared state accessible by all widgets.
#[derive(Default)]
pub struct SharedState {
    /// Collection of objects loaded from the selected satellite groups.
    pub objects: Vec<Object>,
    /// Selected satellite object.
    pub selected_object: Option<Object>,
    /// Hovered satellite object.
    pub hovered_object: Option<Object>,
    /// Simulation time state.
    pub time: TimeState,
    /// Configured ground station.
    pub ground_station: Option<Station>,
}

impl SharedState {
    pub fn with_config(key_config: SkyConfig) -> Self {
        let ground_station = key_config.ground_station.map(|station| Station {
            name: station
                .name
                .unwrap_or_else(|| station.position.country_city().1),
            position: station.position,
        });

        Self {
            ground_station,
            ..Self::default()
        }
    }
}

/// Shared time state.
#[derive(Default)]
pub struct TimeState {
    /// Time offset from the current UTC time for time simulation.
    time_offset: SignedDuration,
}

impl TimeState {
    /// Returns the current simulation time.
    pub fn time(&self) -> Timestamp {
        Timestamp::now() + self.time_offset
    }

    /// Sets the current simulation time.
    pub fn set_time(&mut self, time: Timestamp) {
        self.time_offset = time.duration_since(Timestamp::now());
    }

    /// Returns the time offset.
    pub fn time_offset(&self) -> SignedDuration {
        self.time_offset
    }

    /// Sets the time offset directly.
    pub fn set_time_offset(&mut self, offset: SignedDuration) {
        self.time_offset = offset;
    }

    /// Advances the simulation time.
    pub fn advance_time(&mut self, delta: SignedDuration) {
        self.time_offset += delta;
    }

    /// Rewinds the simulation time.
    pub fn rewind_time(&mut self, delta: SignedDuration) {
        self.time_offset -= delta;
    }
}

/// Ground station.
pub struct Station {
    pub name: String,
    pub position: Lla,
}
