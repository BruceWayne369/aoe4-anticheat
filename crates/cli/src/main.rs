//! aoe4ac - check Age of Empires IV opponents' public profiles for unusual patterns.
//!
//!   aoe4ac                             ask for your profile id, then watch (double-click)
//!   aoe4ac check <profile_id> [mode]   one-off check (mode defaults to rm_solo)
//!   aoe4ac watch <your_profile_id>     wait for your next game, then check everyone in it
//!
//! Add --json to check or watch for machine-readable output.
//!
//! Uses only the public aoe4world.com API. Never touches the game.

use aoe4ac_core::{assess, Assessment, Game, Level, Profile, API_BASE, USER_AGENT};
use serde::Serialize;
use std::{env, io, io::BufRead, process::ExitCode, thread, time::Duration};

/// aoe4world caches `games/last` server-side; 30s keeps us a polite client.
const POLL_SECS: u64 = 30;

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let json = take_json_flag(&mut args);
    let result = match args.first().map(String::as_str) {
        Some("check") => match args.get(1).and_then(|a| a.parse().ok()) {
            Some(id) => check(id, args.get(2).map_or("rm_solo", String::as_str), json),
            None => usage(),
        },
        Some("watch") => match args.get(1).and_then(|a| a.parse().ok()) {
            Some(id) => watch(id, json),
            None => usage(),
        },
        None if !json => return double_click(),
        _ => usage(),
    };
    report(result)
}

fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// No arguments: most likely the .exe was double-clicked, so ask for the id
/// and keep the window open long enough to read what happened.
// shortcut: Ctrl+C or a panic still closes the window at once; catching Ctrl+C needs a crate.
fn double_click() -> ExitCode {
    println!("Enter your aoe4world profile id (the number in aoe4world.com/players/<id>):");
    let code = report(read_id(&mut io::stdin().lock()).and_then(|id| watch(id, false)));
    println!("Press Enter to close.");
    // Nothing left to do if stdin is gone, so the result is ignored.
    let _ = io::stdin().lock().read_line(&mut String::new());
    code
}

fn read_id(input: &mut impl BufRead) -> Result<u64, String> {
    let mut line = String::new();
    input
        .read_line(&mut line)
        .map_err(|e| format!("could not read input: {e}"))?;
    match line.trim().parse() {
        Ok(id) if id > 0 => Ok(id),
        _ => Err(format!("'{}' is not a profile id", line.trim())),
    }
}

/// Removes every `--json` from `args`, wherever it is, and says if one was there.
fn take_json_flag(args: &mut Vec<String>) -> bool {
    let before = args.len();
    args.retain(|a| a != "--json");
    args.len() != before
}

/// One line of `watch --json` output.
#[derive(Serialize)]
struct GameReport<'a> {
    game_id: u64,
    map: Option<&'a str>,
    mode: &'a str,
    players: Vec<PlayerReport>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum PlayerReport {
    Assessed(Assessment),
    Failed {
        player: String,
        profile_id: u64,
        error: String,
    },
}

fn to_json_line(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| format!("could not write JSON: {e}"))
}

fn usage() -> Result<(), String> {
    eprintln!(
        "aoe4ac {}\n\n\
         Usage:\n  \
         aoe4ac   (no arguments: asks for your profile id, then watches)\n  \
         aoe4ac check <profile_id> [mode]   (mode: rm_solo, rm_team, qm_1v1, ...)\n  \
         aoe4ac watch <your_profile_id>\n  \
         Add --json to check or watch for machine-readable output.\n\n\
         Find your profile id in your aoe4world.com URL, e.g. aoe4world.com/players/8354416",
        env!("CARGO_PKG_VERSION")
    );
    Err("missing or invalid arguments".into())
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()
}

fn get_json<T: serde::de::DeserializeOwned>(agent: &ureq::Agent, path: &str) -> Result<T, String> {
    let url = format!("{API_BASE}{path}");
    agent
        .get(&url)
        .call()
        .map_err(|e| format!("request to {url} failed: {e}"))?
        .into_json::<T>()
        .map_err(|e| format!("could not read response from {url}: {e}"))
}

fn fetch_profile(agent: &ureq::Agent, id: u64) -> Result<Profile, String> {
    get_json(agent, &format!("/players/{id}"))
}

fn check(id: u64, mode: &str, json: bool) -> Result<(), String> {
    let agent = agent();
    let assessment = assess(&fetch_profile(&agent, id)?, mode);
    if json {
        println!("{}", to_json_line(&assessment)?);
    } else {
        print_assessment(&assessment);
    }
    Ok(())
}

fn watch(me: u64, json: bool) -> Result<(), String> {
    let agent = agent();
    let mut last_seen: Option<u64> = None;
    let banner =
        format!("Watching for your next game (checking every {POLL_SECS}s). Ctrl+C to stop.");
    // In JSON mode stdout carries nothing but JSON.
    if json {
        eprintln!("{banner}");
    } else {
        println!("{banner}");
    }
    loop {
        match get_json::<Game>(&agent, &format!("/players/{me}/games/last")) {
            Ok(game) if game.ongoing && last_seen != Some(game.game_id) => {
                last_seen = Some(game.game_id);
                let mode = game.mode_key().to_string();
                if !json {
                    println!(
                        "\n=== Game {} on {} ({mode}) ===",
                        game.game_id,
                        game.map.as_deref().unwrap_or("unknown map")
                    );
                }
                let mut players = Vec::new();
                for p in game.others(me) {
                    match fetch_profile(&agent, p.profile_id) {
                        Ok(profile) => {
                            let a = assess(&profile, &mode);
                            if json {
                                players.push(PlayerReport::Assessed(a));
                            } else {
                                print_assessment(&a);
                            }
                        }
                        Err(error) if json => players.push(PlayerReport::Failed {
                            player: p.name.clone(),
                            profile_id: p.profile_id,
                            error,
                        }),
                        Err(e) => eprintln!("  {}: could not load profile ({e})", p.name),
                    }
                }
                if json {
                    let line = to_json_line(&GameReport {
                        game_id: game.game_id,
                        map: game.map.as_deref(),
                        mode: &mode,
                        players,
                    })?;
                    println!("{line}");
                }
            }
            Ok(_) => {}
            // Network hiccups shouldn't kill a long-running watcher.
            Err(e) => eprintln!("(will retry) {e}"),
        }
        thread::sleep(Duration::from_secs(POLL_SECS));
    }
}

fn print_assessment(a: &Assessment) {
    let marker = match a.level {
        Level::High => "[!!!]",
        Level::Medium => "[!! ]",
        Level::Low => "[!  ]",
        Level::Normal | Level::NoData => "[   ]",
    };
    println!(
        "{marker} {} ({}) - {}",
        a.player,
        a.profile_id,
        a.level.label()
    );
    for s in &a.signals {
        println!("      - {}", s.detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_flag_is_found_anywhere_and_removed() {
        let mut args: Vec<String> = ["check", "--json", "5"].map(String::from).to_vec();
        assert!(take_json_flag(&mut args));
        assert_eq!(args, ["check", "5"]);
        assert!(!take_json_flag(&mut args));
    }

    #[test]
    fn game_report_is_one_json_line_even_with_newlines_in_names() {
        let line = to_json_line(&GameReport {
            game_id: 7,
            map: None,
            mode: "rm_solo",
            players: vec![
                PlayerReport::Assessed(assess(&Profile::default(), "rm_solo")),
                PlayerReport::Failed {
                    player: "two\nlines".into(),
                    profile_id: 9,
                    error: "timeout".into(),
                },
            ],
        })
        .unwrap();
        assert!(!line.contains('\n'), "{line}");
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["game_id"], 7);
        assert_eq!(v["players"][0]["level"], "no_data");
        assert_eq!(v["players"][1]["error"], "timeout");
    }

    #[test]
    fn read_id_accepts_a_number_and_rejects_the_rest() {
        assert_eq!(read_id(&mut " 123 \r\n".as_bytes()), Ok(123));
        for bad in ["", "\n", "0\n", "-5\n", "abc\n", "12 34\n"] {
            assert!(read_id(&mut bad.as_bytes()).is_err(), "accepted {bad:?}");
        }
    }
}
