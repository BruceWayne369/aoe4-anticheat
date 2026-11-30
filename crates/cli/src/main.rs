//! aoe4ac - check Age of Empires IV opponents' public profiles for unusual patterns.
//!
//!   aoe4ac                             ask for your profile id, then watch (double-click)
//!   aoe4ac check <profile_id> [mode]   one-off check (mode defaults to rm_solo)
//!   aoe4ac watch <your_profile_id>     wait for your next game, then check everyone in it
//!
//! Uses only the public aoe4world.com API. Never touches the game.

use aoe4ac_core::{assess, Assessment, Game, Level, Profile, API_BASE, USER_AGENT};
use std::{env, io, io::BufRead, process::ExitCode, thread, time::Duration};

/// aoe4world caches `games/last` server-side; 30s keeps us a polite client.
const POLL_SECS: u64 = 30;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("check") => match args.get(1).and_then(|a| a.parse().ok()) {
            Some(id) => check(id, args.get(2).map_or("rm_solo", String::as_str)),
            None => usage(),
        },
        Some("watch") => match args.get(1).and_then(|a| a.parse().ok()) {
            Some(id) => watch(id),
            None => usage(),
        },
        None => return double_click(),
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
    let code = report(read_id(&mut io::stdin().lock()).and_then(watch));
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

fn usage() -> Result<(), String> {
    eprintln!(
        "aoe4ac {}\n\n\
         Usage:\n  \
         aoe4ac   (no arguments: asks for your profile id, then watches)\n  \
         aoe4ac check <profile_id> [mode]   (mode: rm_solo, rm_team, qm_1v1, ...)\n  \
         aoe4ac watch <your_profile_id>\n\n\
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

fn check(id: u64, mode: &str) -> Result<(), String> {
    let agent = agent();
    let profile = fetch_profile(&agent, id)?;
    print_assessment(&assess(&profile, mode));
    Ok(())
}

fn watch(me: u64) -> Result<(), String> {
    let agent = agent();
    let mut last_seen: Option<u64> = None;
    println!("Watching for your next game (checking every {POLL_SECS}s). Ctrl+C to stop.");
    loop {
        match get_json::<Game>(&agent, &format!("/players/{me}/games/last")) {
            Ok(game) if game.ongoing && last_seen != Some(game.game_id) => {
                last_seen = Some(game.game_id);
                let mode = game.mode_key().to_string();
                println!(
                    "\n=== Game {} on {} ({mode}) ===",
                    game.game_id,
                    game.map.as_deref().unwrap_or("unknown map")
                );
                for p in game.others(me) {
                    match fetch_profile(&agent, p.profile_id) {
                        Ok(profile) => print_assessment(&assess(&profile, &mode)),
                        Err(e) => eprintln!("  {}: could not load profile ({e})", p.name),
                    }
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
    fn read_id_accepts_a_number_and_rejects_the_rest() {
        assert_eq!(read_id(&mut " 123 \r\n".as_bytes()), Ok(123));
        for bad in ["", "\n", "0\n", "-5\n", "abc\n", "12 34\n"] {
            assert!(read_id(&mut bad.as_bytes()).is_err(), "accepted {bad:?}");
        }
    }
}
