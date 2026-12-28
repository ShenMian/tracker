use rust_i18n::i18n;

i18n!("locales", fallback = "en");

pub mod app;
pub mod astro;
pub mod catalog;
pub mod celestrak;
pub mod config;
pub mod coordinates;
pub mod event;
pub mod geocoder;
pub mod group;
pub mod object;
pub mod orbit;
pub mod shared_state;
pub mod tui;
pub mod widgets;
