//! aoe4ac - check Age of Empires IV opponents' public profiles for unusual patterns.
//!
//!   aoe4ac                             ask for your profile id, then watch (double-click)
//!   aoe4ac check <profile_id> [mode]   one-off check (mode defaults to rm_solo)
//!   aoe4ac watch <id> [<id>...]        when a watched player's game starts, check the others
//!   aoe4ac watch --file <path>         same, ids from a file (one per line, # comments)
//!
//! Add --json to check or watch for machine-readable output.
//!
//! Uses only the public aoe4world.com API. Never touches the game.

use aoe4ac_core::{assess, Assessment, Game, GamesPage, Level, Profile, API_BASE, USER_AGENT};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    env, fs, io,
    io::BufRead,
    process::ExitCode,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// One request per poll, however many players; 30s keeps us a polite client.
const POLL_SECS: u64 = 30;
/// Most ids `/games?profile_ids=` accepts.
const MAX_WATCHED: usize = 50;
/// First poll looks this far back, to catch a game already running.
const FIRST_LOOKBACK_SECS: u64 = 2 * 3600;
/// Later polls overlap by this much. aoe4world advises about a minute; the extra
/// is slack for a PC clock that runs fast, since the server compares its own time.
const OVERLAP_SECS: u64 = 5 * 60;
/// Pause before each profile request, so a big group does not send a burst.
const FETCH_GAP: Duration = Duration::from_millis(500);
/// How long `watch` reuses a fetched profile.
const CACHE_TTL: Duration = Duration::from_secs(10 * 60);

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let json = take_json_flag(&mut args);
    let result = match args.first().map(String::as_str) {
        Some("check") => match args.get(1).and_then(|a| a.parse().ok()) {
            Some(id) => check(id, args.get(2).map_or("rm_solo", String::as_str), json),
            None => usage(),
        },
        Some("watch") if args.len() > 1 => {
            watched_ids(&args[1..]).and_then(|ids| watch(&ids, json))
        }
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
    let code = report(read_id(&mut io::stdin().lock()).and_then(|id| watch(&[id], false)));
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
    parse_id(line.trim())
}

fn parse_id(text: &str) -> Result<u64, String> {
    match text.parse() {
        Ok(id) if id > 0 => Ok(id),
        _ => Err(format!("'{text}' is not a profile id")),
    }
}

/// One id per line; blank lines and anything after `#` are ignored.
fn parse_id_list(text: &str) -> Result<Vec<u64>, String> {
    // Notepad and PowerShell may start a file with a byte-order mark.
    let text = text.trim_start_matches('\u{feff}');
    let mut ids = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let entry = line.split('#').next().unwrap_or_default().trim();
        if !entry.is_empty() {
            ids.push(parse_id(entry).map_err(|e| format!("line {}: {e}", number + 1))?);
        }
    }
    Ok(ids)
}

/// Ids from `watch` arguments (numbers and `--file <path>`), without repeats.
fn watched_ids(args: &[String]) -> Result<Vec<u64>, String> {
    let mut ids = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--file" {
            let path = args.next().ok_or("--file needs a path")?;
            let text = fs::read_to_string(path).map_err(|e| match e.kind() {
                // Windows PowerShell's `>` writes UTF-16, which lands here.
                io::ErrorKind::InvalidData => {
                    format!("could not read {path}: save the file as UTF-8 text")
                }
                _ => format!("could not read {path}: {e}"),
            })?;
            ids.extend(parse_id_list(&text).map_err(|e| format!("{path}, {e}"))?);
        } else {
            ids.push(parse_id(arg)?);
        }
    }
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(*id));
    match ids.len() {
        0 => Err("no profile ids to watch".into()),
        n if n > MAX_WATCHED => Err(format!("{n} ids given; the limit is {MAX_WATCHED}")),
        _ => Ok(ids),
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
         aoe4ac watch <id> [<id>...]\n  \
         aoe4ac watch --file <path>   (one id per line, # comments; up to 50)\n  \
         Add --json to check or watch for machine-readable output.\n\n\
         Your profile id is the number in your URL: aoe4world.com/players/<profile_id>",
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

/// Profiles fetched recently, kept in memory only.
#[derive(Default)]
struct ProfileCache(HashMap<u64, (Instant, Profile)>);

impl ProfileCache {
    /// Returns the cached profile, or calls `fetch`. Failures are not cached.
    fn get_or_fetch(
        &mut self,
        id: u64,
        now: Instant,
        fetch: impl FnOnce() -> Result<Profile, String>,
    ) -> Result<Profile, String> {
        // Dropping old entries here also stops a long-running watch from growing.
        self.0
            .retain(|_, (fetched, _)| now.duration_since(*fetched) < CACHE_TTL);
        if let Some((_, profile)) = self.0.get(&id) {
            return Ok(profile.clone());
        }
        let profile = fetch()?;
        self.0.insert(id, (now, profile.clone()));
        Ok(profile)
    }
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

fn games_path(ids: &[u64], updated_since: u64) -> String {
    let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
    format!(
        "/games?profile_ids={}&updated_since={updated_since}&order=updated_at",
        ids.join(",")
    )
}

/// Running games not reported before; remembers them in `seen`.
fn new_games(games: Vec<Game>, seen: &mut HashSet<u64>) -> Vec<Game> {
    games
        .into_iter()
        .filter(|g| g.ongoing && seen.insert(g.game_id))
        .collect()
}

fn unix_now() -> u64 {
    // A clock set before 1970 just means "look back as far as possible".
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A mistyped id would otherwise watch nothing without saying so.
fn check_id_exists(agent: &ureq::Agent, id: u64) -> Result<(), String> {
    match agent.get(&format!("{API_BASE}/players/{id}")).call() {
        Err(ureq::Error::Status(404, _)) => Err(format!("no aoe4world player has the id {id}")),
        // Anything else may be a passing network problem; the watch loop retries.
        _ => Ok(()),
    }
}

fn watch(ids: &[u64], json: bool) -> Result<(), String> {
    let agent = agent();
    let who = match ids {
        [id] => {
            check_id_exists(&agent, *id)?;
            "your next game".to_string()
        }
        _ => format!("games of {} players", ids.len()),
    };
    let banner = format!("Watching for {who} (checking every {POLL_SECS}s). Ctrl+C to stop.");
    // In JSON mode stdout carries nothing but JSON.
    if json {
        eprintln!("{banner}");
    } else {
        println!("{banner}");
    }
    let mut seen = HashSet::new();
    let mut cache = ProfileCache::default();
    let mut since = unix_now().saturating_sub(FIRST_LOOKBACK_SECS);
    loop {
        let started = unix_now();
        match get_json::<GamesPage>(&agent, &games_path(ids, since)) {
            Ok(page) => {
                // shortcut: only the first page (50 games) is read; follow next_page if this shows up.
                if page.next_page.is_some() {
                    eprintln!("warning: too many recent games for one request; some were skipped");
                }
                for game in new_games(page.games, &mut seen) {
                    report_game(&agent, &mut cache, &game, ids, json)?;
                }
                // Only moves on after a success, so an outage leaves no gap.
                since = started.saturating_sub(OVERLAP_SECS);
            }
            // Network hiccups shouldn't kill a long-running watcher.
            Err(e) => eprintln!("(will retry) {e}"),
        }
        thread::sleep(Duration::from_secs(POLL_SECS));
    }
}

fn report_game(
    agent: &ureq::Agent,
    cache: &mut ProfileCache,
    game: &Game,
    ids: &[u64],
    json: bool,
) -> Result<(), String> {
    let mode = game.mode_key();
    if !json {
        println!(
            "\n=== Game {} on {} ({}) ===",
            game.game_id,
            clean(game.map.as_deref().unwrap_or("unknown map")),
            clean(mode)
        );
    }
    let mut players = Vec::new();
    for p in game.others(ids) {
        let id = p.profile_id;
        let fetch = || {
            thread::sleep(FETCH_GAP);
            fetch_profile(agent, id)
        };
        match cache.get_or_fetch(id, Instant::now(), fetch) {
            Ok(profile) => {
                let a = assess(&profile, mode);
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
            Err(e) => eprintln!("  {}: could not load profile ({e})", clean(&p.name)),
        }
    }
    if json {
        let line = to_json_line(&GameReport {
            game_id: game.game_id,
            map: game.map.as_deref(),
            mode,
            players,
        })?;
        println!("{line}");
    }
    Ok(())
}

/// Text from the API goes to a terminal: drop control and text-direction codes,
/// which could fake or hide result lines.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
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
        clean(&a.player),
        a.profile_id,
        a.level.label()
    );
    for s in &a.signals {
        println!("      - {}", clean(&s.detail));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn id_list_skips_comments_blanks_and_bom_and_names_the_bad_line() {
        let text = "\u{feff}# friends\r\n111\r\n\r\n  222  # me\r\n";
        assert_eq!(parse_id_list(text), Ok(vec![111, 222]));
        let err = parse_id_list("111\nabc\n").unwrap_err();
        assert!(err.starts_with("line 2:"), "{err}");
    }

    #[test]
    fn watched_ids_merges_file_and_arguments_without_repeats() {
        let path = env::temp_dir().join(format!("aoe4ac-test-{}.txt", std::process::id()));
        fs::write(&path, "2\n3 # again below\n").unwrap();
        let ids = watched_ids(&strings(&["1", "--file", path.to_str().unwrap(), "3"]));
        fs::remove_file(&path).unwrap();
        assert_eq!(ids, Ok(vec![1, 2, 3]));
    }

    #[test]
    fn watched_ids_rejects_bad_input() {
        for bad in [
            &["abc"][..],
            &["0"],
            &["--file"],
            &["--file", "no/such/file"],
        ] {
            assert!(watched_ids(&strings(bad)).is_err(), "accepted {bad:?}");
        }
        let many: Vec<String> = (1..=51).map(|n| n.to_string()).collect();
        assert!(watched_ids(&many[..50]).is_ok());
        assert!(watched_ids(&many).is_err());
    }

    #[test]
    fn games_path_lists_every_id_in_one_request() {
        assert_eq!(
            games_path(&[1, 2, 3], 1000),
            "/games?profile_ids=1,2,3&updated_since=1000&order=updated_at"
        );
    }

    #[test]
    fn a_running_game_is_reported_once_and_finished_games_never() {
        let game = |game_id, ongoing| Game {
            game_id,
            ongoing,
            ..Game::default()
        };
        let mut seen = HashSet::new();
        let ids = |games: Vec<Game>| games.iter().map(|g| g.game_id).collect::<Vec<_>>();
        let first = new_games(vec![game(1, true), game(2, false)], &mut seen);
        assert_eq!(ids(first), [1]);
        let second = new_games(vec![game(1, true), game(3, true)], &mut seen);
        assert_eq!(ids(second), [3]);
    }

    #[test]
    fn cache_reuses_a_profile_for_ten_minutes() {
        let mut cache = ProfileCache::default();
        let start = Instant::now();
        let mut fetches = 0;
        let mut get = |after_secs| {
            cache
                .get_or_fetch(1, start + Duration::from_secs(after_secs), || {
                    fetches += 1;
                    Ok(Profile::default())
                })
                .unwrap();
            fetches
        };
        assert_eq!(get(0), 1);
        assert_eq!(get(599), 1);
        assert_eq!(get(600), 2);
    }

    #[test]
    fn cache_does_not_remember_failures() {
        let mut cache = ProfileCache::default();
        let now = Instant::now();
        assert!(cache
            .get_or_fetch(1, now, || Err("timeout".into()))
            .is_err());
        assert!(cache
            .get_or_fetch(1, now, || Ok(Profile::default()))
            .is_ok());
    }

    #[test]
    fn clean_removes_terminal_codes_and_keeps_ordinary_names() {
        assert_eq!(clean("a\u{1b}[2J\r\nb\u{9b}\u{202e}c"), "a[2Jbc");
        assert_eq!(clean("Žofia 王 [CLAN]"), "Žofia 王 [CLAN]");
    }

    #[test]
    fn a_utf16_id_file_says_to_save_as_utf8() {
        let path = env::temp_dir().join(format!("aoe4ac-utf16-{}.txt", std::process::id()));
        fs::write(&path, [0xFF, 0xFE, b'1', 0]).unwrap();
        let result = watched_ids(&strings(&["--file", path.to_str().unwrap()]));
        fs::remove_file(&path).unwrap();
        let err = result.unwrap_err();
        assert!(err.contains("UTF-8"), "{err}");
    }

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
