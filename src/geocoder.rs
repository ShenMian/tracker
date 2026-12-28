use std::sync::LazyLock;

use reverse_geocoder::ReverseGeocoder;

use crate::coordinates::Lla;

/// Reverse geocoder instance used to convert coordinates to location names.
static GEOCODER: LazyLock<ReverseGeocoder> = LazyLock::new(ReverseGeocoder::new);

/// Returns the nearest city name for the given geodetic position.
pub fn city(position: &Lla) -> String {
    GEOCODER
        .search((position.lat, position.lon))
        .record
        .name
        .to_owned()
}

/// Returns the country and city name for the given geodetic position.
pub fn country_city(position: &Lla) -> (String, String) {
    let record = GEOCODER.search((position.lat, position.lon)).record;
    let city = &record.name;
    let country = match isocountry::CountryCode::for_alpha2(&record.cc) {
        Ok(code) => code.name(),
        Err(_) => "Unknown",
    };
    (country.to_owned(), city.to_owned())
}
