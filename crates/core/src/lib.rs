//! aoe4ac-core: fair-play risk signals for Age of Empires IV.
//!
//! This crate never touches the game: no memory reading, no injection, no
//! network traffic to Relic/Microsoft servers. It only interprets public data
//! from aoe4world.com. Keep it that way - see CONTRIBUTING.md.

pub mod models;
pub mod risk;

pub use models::{Game, GamesPage, Profile};
pub use risk::{assess, Assessment, Level, Severity, Signal};

/// Base URL of the public aoe4world API.
pub const API_BASE: &str = "https://aoe4world.com/api/v0";

/// aoe4world asks API users to identify themselves with contact info.
pub const USER_AGENT: &str = concat!(
    "aoe4-anticheat/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/BruceWayne369/aoe4-anticheat)"
);
