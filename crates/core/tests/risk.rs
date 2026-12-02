use aoe4ac_core::{assess, Game, GamesPage, Level, Profile};

fn load<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn suspicious_profile_is_flagged_high() {
    let p: Profile = load("suspicious.json");
    let a = assess(&p, "rm_solo");
    let ids: Vec<_> = a.signals.iter().map(|s| s.id).collect();
    assert_eq!(a.level, Level::High, "{ids:?}");
    for want in [
        "new_account_high_rank",
        "high_winrate_small_sample",
        "rapid_climb",
        "season_jump",
        "high_drop_rate",
    ] {
        assert!(ids.contains(&want), "missing {want} in {ids:?}");
    }
}

#[test]
fn ordinary_profile_is_normal() {
    let p: Profile = load("normal.json");
    let a = assess(&p, "rm_solo");
    assert_eq!(a.level, Level::Normal, "{:?}", a.signals);
}

#[test]
fn missing_or_null_mode_is_no_data() {
    let p: Profile = load("normal.json");
    assert_eq!(assess(&p, "qm_1v1").level, Level::NoData);
    assert_eq!(assess(&p, "rm_4v4").level, Level::NoData);
}

#[test]
fn assessment_serializes_with_stable_field_names() {
    let p: Profile = load("suspicious.json");
    let v = serde_json::to_value(assess(&p, "rm_solo")).unwrap();
    assert_eq!(v["player"], "FreshSmurf");
    assert_eq!(v["profile_id"], 111);
    assert_eq!(v["mode"], "rm_solo");
    assert_eq!(v["level"], "high");
    assert_eq!(v["signals"][0]["id"], "new_account_high_rank");
    assert_eq!(v["signals"][0]["severity"], "moderate");
    assert!(v["signals"][0]["detail"].is_string());
    let none = serde_json::to_value(assess(&p, "qm_4v4")).unwrap();
    assert_eq!(none["level"], "no_data");
}

#[test]
fn game_parses_both_player_shapes_and_excludes_me() {
    let g: Game = load("game_ongoing.json");
    assert!(g.ongoing);
    assert_eq!(g.mode_key(), "rm_solo");
    let others = g.others(&[222]);
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].profile_id, 111);
}

#[test]
fn batched_games_response_parses_and_excludes_every_watched_player() {
    let page: GamesPage = load("games_batch.json");
    assert_eq!(page.next_page, None);
    assert_eq!(page.games.len(), 2);
    assert!(page.games[0].ongoing);
    assert_eq!(page.games[0].mode_key(), "rm_solo");
    assert!(!page.games[1].ongoing);
    let ids: Vec<_> = page.games[1]
        .others(&[222, 333])
        .iter()
        .map(|p| p.profile_id)
        .collect();
    assert_eq!(ids, [444, 555, 666]);
}

#[test]
fn null_fields_in_one_game_do_not_break_the_page() {
    let page: GamesPage = serde_json::from_str(
        r#"{"next_page":null,"games":[
            {"game_id":null,"ongoing":null,"just_finished":null,"teams":null},
            {"game_id":2,"ongoing":true,"teams":[[{"player":{"name":null,"profile_id":null}}]]}
        ]}"#,
    )
    .unwrap();
    assert!(!page.games[0].ongoing);
    assert!(page.games[1].ongoing);
    assert!(page.games[1].others(&[]).is_empty());
}

#[test]
fn response_without_a_games_list_is_an_error() {
    assert!(serde_json::from_str::<GamesPage>(r#"{"error":"nope"}"#).is_err());
}
