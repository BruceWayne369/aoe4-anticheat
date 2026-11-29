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

Find your profile ID in your aoe4world URL, e.g. `aoe4world.com/players/8354416` → `8354416`.

```text
aoe4ac watch <your_profile_id>      # leave running; checks your opponents when a game starts
aoe4ac check <profile_id> [mode]    # one-off check (mode: rm_solo, rm_team, qm_1v1, ...)
```

Example output:

```text
=== Game 262122771 on Waterholes (rm_solo) ===
[!!!] FreshSmurf (111) - very unusual - save the replay
      - Rank diamond_3 after only 24 games (could be a smurf or a returning player)
      - 92% win rate over 24 games
      - Gained 650 rating within 7 days
```

A single ~2 MB `.exe`, a few MB of RAM, one small web request every 30 seconds.

## Roadmap

- [x] Profile risk signals (public aoe4world API)
- [x] `watch` mode: check opponents automatically when your game starts
- [ ] Tray app with desktop notifications (Tauri)
- [ ] One-click evidence summary for Relic support tickets
- [ ] Post-match economy check (needs per-match data: talking to aoe4world)
- [ ] Opt-in friend-lobby check for known cheat programs (private games only)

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
