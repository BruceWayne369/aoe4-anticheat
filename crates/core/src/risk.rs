//! Risk signals computed from a player's PUBLIC aoe4world profile.
//!
//! IMPORTANT: none of these signals proves cheating. Smurfs, returning
//! veterans, pros on new accounts and simply very good players can all trip
//! them. The output is "worth a closer look", never "this person cheats".
//! Every signal must carry a plain-language explanation of WHY it fired.

use crate::models::{ModeStats, Profile};
use serde::Serialize;

/// Thresholds live in one place so contributors can tune them in a reviewed PR.
pub mod thresholds {
    /// "New account" = fewer ranked games than this in the mode.
    pub const NEW_ACCOUNT_GAMES: u64 = 30;
    /// Ranks treated as "high" for the new-account check.
    pub const HIGH_RANK_PREFIXES: &[&str] = &["diamond", "conqueror"];
    /// Win-rate check only applies inside this games window (small samples
    /// are noise; large samples with high win rate are usually just pros).
    pub const WINRATE_MIN_GAMES: u64 = 15;
    pub const WINRATE_MAX_GAMES: u64 = 60;
    pub const WINRATE_HIGH: f64 = 85.0;
    /// Rating gained inside any 7-day window.
    pub const CLIMB_WINDOW_SECS: i64 = 7 * 24 * 3600;
    pub const CLIMB_MEDIUM: i64 = 300;
    pub const CLIMB_HIGH: i64 = 500;
    /// Current rating above the best previous-season rating.
    pub const SEASON_JUMP: i64 = 400;
    pub const SEASON_JUMP_MIN_PREV_GAMES: u64 = 20;
    /// Share of games that ended in a drop / disconnect.
    pub const DROP_RATE: f64 = 0.15;
    pub const DROP_MIN_GAMES: u64 = 10;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Weak = 1,
    Moderate = 2,
    Strong = 3,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Signal {
    pub id: &'static str,
    pub severity: Severity,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Normal,
    Low,
    Medium,
    High,
    NoData,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Normal => "nothing unusual",
            Level::Low => "slightly unusual",
            Level::Medium => "unusual - worth watching",
            Level::High => "very unusual - save the replay",
            Level::NoData => "no ranked data for this mode",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Assessment {
    pub player: String,
    pub profile_id: u64,
    pub mode: String,
    pub level: Level,
    pub signals: Vec<Signal>,
}

/// Assess one profile for one mode (e.g. `rm_solo`).
pub fn assess(profile: &Profile, mode: &str) -> Assessment {
    let stats = profile.modes.get(mode).and_then(|m| m.as_ref());
    let signals = match stats {
        Some(s) => signals_for(s),
        None => Vec::new(),
    };
    let level = match stats {
        None => Level::NoData,
        Some(_) => level_for(&signals),
    };
    Assessment {
        player: profile.name.clone(),
        profile_id: profile.profile_id,
        mode: mode.to_string(),
        level,
        signals,
    }
}

fn level_for(signals: &[Signal]) -> Level {
    let score: u32 = signals.iter().map(|s| s.severity as u32).sum();
    match score {
        0 => Level::Normal,
        1..=2 => Level::Low,
        3..=4 => Level::Medium,
        _ => Level::High,
    }
}

pub fn signals_for(s: &ModeStats) -> Vec<Signal> {
    use thresholds::*;
    let mut out = Vec::new();

    // 1. New account already at a high rank.
    if let Some(rank) = &s.rank_level {
        let high = HIGH_RANK_PREFIXES.iter().any(|p| rank.starts_with(p));
        if high && s.games_count < NEW_ACCOUNT_GAMES {
            out.push(Signal {
                id: "new_account_high_rank",
                severity: Severity::Moderate,
                detail: format!(
                    "Rank {rank} after only {} games (could be a smurf or a returning player)",
                    s.games_count
                ),
            });
        }
    }

    // 2. Very high win rate on a smallish sample.
    if let Some(wr) = s.win_rate {
        if (WINRATE_MIN_GAMES..=WINRATE_MAX_GAMES).contains(&s.games_count) && wr >= WINRATE_HIGH {
            out.push(Signal {
                id: "high_winrate_small_sample",
                severity: Severity::Moderate,
                detail: format!("{wr:.0}% win rate over {} games", s.games_count),
            });
        }
    }

    // 3. Fast climb: biggest rating gain inside any 7-day window.
    if let Some(gain) = max_gain_in_window(s, CLIMB_WINDOW_SECS) {
        if gain >= CLIMB_HIGH {
            out.push(Signal {
                id: "rapid_climb",
                severity: Severity::Strong,
                detail: format!("Gained {gain} rating within 7 days"),
            });
        } else if gain >= CLIMB_MEDIUM {
            out.push(Signal {
                id: "rapid_climb",
                severity: Severity::Moderate,
                detail: format!("Gained {gain} rating within 7 days"),
            });
        }
    }

    // 4. Big jump over every previous season.
    if let Some(cur) = s.rating {
        let best_prev = s
            .previous_seasons
            .iter()
            .filter(|p| p.games_count >= SEASON_JUMP_MIN_PREV_GAMES)
            .filter_map(|p| p.rating)
            .max();
        if let Some(prev) = best_prev {
            if cur - prev >= SEASON_JUMP {
                out.push(Signal {
                    id: "season_jump",
                    severity: Severity::Moderate,
                    detail: format!(
                        "Now {cur}, best earlier season was {prev} (+{})",
                        cur - prev
                    ),
                });
            }
        }
    }

    // 5. Many dropped games (weak on its own: bad internet does this too).
    if s.games_count >= DROP_MIN_GAMES {
        let rate = s.drops_count as f64 / s.games_count as f64;
        if rate >= DROP_RATE {
            out.push(Signal {
                id: "high_drop_rate",
                severity: Severity::Weak,
                detail: format!(
                    "{} of {} games dropped ({:.0}%)",
                    s.drops_count,
                    s.games_count,
                    rate * 100.0
                ),
            });
        }
    }

    out
}

/// Largest (later rating - earlier rating) where both points fall within `window` seconds.
fn max_gain_in_window(s: &ModeStats, window: i64) -> Option<i64> {
    let mut pts: Vec<(i64, i64)> = s
        .rating_history
        .iter()
        .filter_map(|(ts, p)| Some((ts.parse::<i64>().ok()?, p.rating?)))
        .collect();
    if pts.len() < 2 {
        return None;
    }
    pts.sort_unstable();
    let mut best: Option<i64> = None;
    let mut lo = 0;
    for hi in 0..pts.len() {
        while pts[hi].0 - pts[lo].0 > window {
            lo += 1;
        }
        // Lowest rating in [lo, hi) before this point.
        if let Some(min) = pts[lo..hi].iter().map(|p| p.1).min() {
            let gain = pts[hi].1 - min;
            best = Some(best.map_or(gain, |b| b.max(gain)));
        }
    }
    best
}
