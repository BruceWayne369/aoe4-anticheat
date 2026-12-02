//! Data shapes returned by the public aoe4world API (https://aoe4world.com/api).
//!
//! Every field is optional or defaulted: the API is community-run and can add,
//! drop or null fields at any time, and we would rather show partial results
//! than crash.

use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// `#[serde(default)]` covers a missing field only; this also covers `null`.
/// One bad entry must not make a whole page of games unreadable.
fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

/// `GET /api/v0/players/:profile_id`
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Profile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub profile_id: u64,
    #[serde(default)]
    pub modes: BTreeMap<String, Option<ModeStats>>,
}

/// One leaderboard/mode block inside a profile, e.g. `rm_solo`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ModeStats {
    pub rating: Option<i64>,
    pub max_rating: Option<i64>,
    pub rank: Option<i64>,
    pub rank_level: Option<String>,
    #[serde(default)]
    pub games_count: u64,
    #[serde(default)]
    pub wins_count: u64,
    #[serde(default)]
    pub losses_count: u64,
    #[serde(default)]
    pub drops_count: u64,
    pub win_rate: Option<f64>,
    pub season: Option<i64>,
    /// Keyed by unix timestamp (as a string).
    #[serde(default)]
    pub rating_history: BTreeMap<String, RatingPoint>,
    #[serde(default)]
    pub previous_seasons: Vec<PreviousSeason>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RatingPoint {
    pub rating: Option<i64>,
    pub games_count: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PreviousSeason {
    pub season: Option<i64>,
    pub rating: Option<i64>,
    pub rank_level: Option<String>,
    #[serde(default)]
    pub games_count: u64,
}

/// `GET /api/v0/games?profile_ids=...&updated_since=...`
#[derive(Debug, Clone, Deserialize)]
pub struct GamesPage {
    // Not defaulted: a response without it must be an error, not "no games".
    pub games: Vec<Game>,
    /// Set when more results exist than fit on this page.
    pub next_page: Option<u64>,
}

/// One entry of [`GamesPage::games`].
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Game {
    #[serde(default, deserialize_with = "null_default")]
    pub game_id: u64,
    #[serde(default, deserialize_with = "null_default")]
    pub ongoing: bool,
    #[serde(default, deserialize_with = "null_default")]
    pub just_finished: bool,
    pub map: Option<String>,
    pub kind: Option<String>,
    pub leaderboard: Option<String>,
    /// Array of teams; each team is an array of player entries.
    #[serde(default, deserialize_with = "null_default")]
    pub teams: Vec<Vec<GamePlayer>>,
}

/// aoe4world sometimes wraps each team member as `{ "player": {...} }`
/// and sometimes returns the player object directly; accept both.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum GamePlayer {
    Wrapped { player: PlayerRef },
    Plain(PlayerRef),
}

impl GamePlayer {
    pub fn get(&self) -> &PlayerRef {
        match self {
            GamePlayer::Wrapped { player } => player,
            GamePlayer::Plain(p) => p,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlayerRef {
    #[serde(default, deserialize_with = "null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_default")]
    pub profile_id: u64,
    pub civilization: Option<String>,
    pub rating: Option<i64>,
}

impl Game {
    /// Everyone in this game except the `watched` players.
    pub fn others(&self, watched: &[u64]) -> Vec<&PlayerRef> {
        self.teams
            .iter()
            .flatten()
            .map(GamePlayer::get)
            .filter(|p| !watched.contains(&p.profile_id) && p.profile_id != 0)
            .collect()
    }

    /// The profile mode key to look at for this game (e.g. `rm_solo`).
    pub fn mode_key(&self) -> &str {
        self.leaderboard
            .as_deref()
            .or(self.kind.as_deref())
            .unwrap_or("rm_solo")
    }
}
