# aoe4-anticheat

**Community fair-play companion for Age of Empires IV.**

Ranked AoE4 has a cheating problem (map hacks, resource boosts, script injectors) and enforcement is slow. This project gives honest players better information and better evidence, **without touching the game**.

> ⚠️ This tool never reads game memory, never injects code, and never talks to Relic or Microsoft servers. It only reads public data from [aoe4world.com](https://aoe4world.com). That keeps it safe to run alongside the game's own anticheat, and it is a hard rule for every contribution.

## What it does today

`aoe4ac` checks a player's public ranked profile for patterns that are *unusual*:

| Signal | Example |
|---|---|
| New account at a high rank | Diamond after 12 games |
| Very high win rate on a small sample | 92% over 25 games |
| Rapid climb | +500 rating within 7 days |
| Season jump | 400+ above their best earlier season |
| High drop rate | 20% of games disconnected |

**None of these proves cheating.** Smurfs, returning veterans and pros on new accounts trip them too. The tool says "worth a closer look", never "cheater".

## Usage

Your profile ID is the number in your aoe4world URL: `aoe4world.com/players/<profile_id>`.

**Easiest:** double-click `aoe4ac.exe`, type your profile ID and press Enter. It watches for your games. If it stops with an error, the window stays open until you press Enter.

From a terminal:

```text
aoe4ac                              # asks for your profile ID, then watches
aoe4ac watch <profile_id>           # leave running; checks the others when a game starts
aoe4ac watch <id> <id> <id>         # watch a group of friends
aoe4ac watch --file friends.txt     # same, with the IDs in a file
aoe4ac check <profile_id> [mode]    # one-off check (mode: rm_solo, rm_team, qm_1v1, ...)
```

When you watch several players, everyone in their games is checked except the watched players themselves. The limit is 50 IDs.

The file has one profile ID per line. Anything after `#` is a comment:

```text
# friends
<profile_id>
<profile_id>   # a comment can follow an ID
```

Example output:

```text
=== Game 123456 on Waterholes (rm_solo) ===
[!!!] FreshSmurf (111) - very unusual - save the replay
      - Rank diamond_3 after only 24 games (could be a smurf or a returning player)
      - 92% win rate over 24 games
      - Gained 650 rating within 7 days
```

### JSON output

Add `--json` to `check` or `watch` for bots and other tools. Each result is one line on standard output; status messages and errors go to standard error. `check` prints one player (wrapped here for reading):

```json
{"player":"FreshSmurf","profile_id":111,"mode":"rm_solo","level":"high",
 "signals":[{"id":"rapid_climb","severity":"strong","detail":"Gained 650 rating within 7 days"}]}
```

`watch` prints one line per game: `{"game_id":...,"map":...,"mode":...,"players":[...]}`. Each entry in `players` looks like the `check` result, or has `player`, `profile_id` and `error` if that profile could not be loaded.

`level` is `normal`, `low`, `medium`, `high` or `no_data`. `severity` is `weak`, `moderate` or `strong`.

A single ~2 MB `.exe`, a few MB of RAM. `watch` asks for games once every 30 seconds, however many players you watch, and reuses a fetched profile for 10 minutes.

## Roadmap

See [ROADMAP.md](ROADMAP.md). Next up: Discord integration.

## Rules of the project

1. **Never touch the game.** No memory reading, injection, hooking or packet tampering.
2. **Never publish names.** No public list of "cheaters". Evidence goes to Relic support only.
3. **Explain every signal.** If a check can't say *why* it fired, it doesn't ship.
4. **Be a polite API client.** Cache, poll slowly, send our User-Agent. aoe4world is a free fan project.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: [SECURITY.md](SECURITY.md).

## Credits

Player data from [AoE4 World](https://aoe4world.com), a fan-made, non-profit project not associated with Microsoft. This project is likewise unofficial and not endorsed by Microsoft, Relic or World's Edge.

## License

MIT
