use jiff::{SignedDuration, Timestamp};

use crate::{
    catalog::{NoradId, SatelliteCatalog},
    config::SkyConfig,
    coordinates::Lla,
    geocoder,
    object::Object,
};

/// Shared state accessible by all widgets.
#[derive(Default)]
pub struct SharedState {
    /// Deduplicated collection of objects loaded from the selected satellite
    /// groups.
    pub catalog: SatelliteCatalog,
    /// Selected satellite NORAD ID.
    pub selected_id: Option<NoradId>,
    /// Hovered satellite NORAD ID.
    pub hovered_id: Option<NoradId>,
    /// Simulation time state.
    pub time: TimeState,
    /// Configured ground station.
    pub ground_station: Option<Station>,
}

impl SharedState {
    pub fn with_config(sky_config: SkyConfig) -> Self {
        let ground_station = sky_config.ground_station.map(|station| Station {
            name: station
                .name
                .unwrap_or_else(|| geocoder::city(&station.position)),
            position: station.position,
        });

        Self {
            ground_station,
            ..Self::default()
        }
    }

    /// Returns the currently selected satellite object, if still loaded.
    pub fn selected_object(&self) -> Option<&Object> {
        self.selected_id.and_then(|id| self.catalog.get(id))
    }

    /// Returns the currently hovered satellite object, if still loaded.
    pub fn hovered_object(&self) -> Option<&Object> {
        self.hovered_id.and_then(|id| self.catalog.get(id))
    }

    /// Clears selection or hover IDs that are no longer present in the catalog.
    pub fn prune_selection(&mut self) {
        if self
            .selected_id
            .is_some_and(|id| !self.catalog.contains(id))
        {
            self.selected_id = None;
        }
        if self.hovered_id.is_some_and(|id| !self.catalog.contains(id)) {
            self.hovered_id = None;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{GroundStationConfig, SkyConfig};

    #[test]
    fn time_state_tracks_and_mutates_offset() {
        let mut time = TimeState::default();
        assert_eq!(time.time_offset(), SignedDuration::ZERO);

        time.advance_time(SignedDuration::from_hours(2));
        assert_eq!(time.time_offset(), SignedDuration::from_hours(2));

        time.rewind_time(SignedDuration::from_mins(30));
        assert_eq!(time.time_offset(), SignedDuration::from_mins(90));

        time.set_time_offset(SignedDuration::from_mins(-15));
        assert_eq!(time.time_offset(), SignedDuration::from_mins(-15));
    }

    #[test]
    fn with_config_uses_configured_ground_station() {
        let position = Lla::new(35.0, 139.0, 0.0);
        let shared = SharedState::with_config(SkyConfig {
            ground_station: Some(GroundStationConfig {
                name: Some("Tokyo".to_owned()),
                position: position.clone(),
            }),
        });

        let station = shared
            .ground_station
            .expect("ground station should be configured");
        assert_eq!(station.name, "Tokyo");
        assert_eq!(station.position, position);
    }

    #[test]
    fn with_config_without_ground_station_leaves_it_unset() {
        let shared = SharedState::with_config(SkyConfig::default());
        assert!(shared.ground_station.is_none());
    }
}
