# Roadmap

Plans change as we learn from real data. Each phase ships as reviewed pull requests.

## ✅ Phase 1: Foundation (done)

- Profile risk signals from the public aoe4world API: new account at high rank, high win rate on a small sample, rapid climb, season jump, high drop rate
- `aoe4ac check <profile_id>` and `aoe4ac watch <your_profile_id>`
- CI on Windows and Linux, CodeQL scanning, Dependabot, protected `main`

## ✅ Phase 2: Easy to use, light on the API (done)

- ✅ **Double-click mode:** running the `.exe` with no arguments asks for your profile ID, starts watching, and keeps the window open if it stops with an error
- ✅ **`--json` output** so bots and other tools can use the results in any language
- ✅ **Batched watching:** watch many players with one request using `/games?profile_ids=...&updated_since=...` instead of one request per player
- ✅ **Caching:** don't re-fetch a profile we checked minutes ago
- ✅ **Simple config file** for a list of profile IDs to watch (`watch --file`, for friend groups)

## Phase 3: Discord integration (next)

- Connect to an existing community AoE4 Discord bot via `--json`
- Risk cards go **privately** (DM, or an opt-in private channel), never to public channels
- Wording stays "unusual profile – save the replay", never "cheater"

## Phase 4: Calibrate on real data

- Use aoe4world's **official seasonal data dumps** (no crawling) to measure how often each signal fires on ordinary players
- Tune thresholds to keep false alarms low; publish the method and results in `docs/`

## Phase 5: Evidence reports

- One-click, timestamped evidence summary to paste into a Relic support ticket
- Per-match timelines (resources, workers, APM) exist on aoe4world's match summary pages but not in the documented API. **We will ask aoe4world for permission/access first; no scraping.**

## Phase 6: Post-match economy check (depends on Phase 5 data access)

- Compare resources spent against resources gathered over time; flag impossible gaps
- Must explain every flag and handle edge cases (AFK/dropped players, trade, relics, civ bonuses)

## Phase 7: Desktop app

- Tray app with desktop notifications (Tauri), same core library
- Signed releases built only by GitHub Actions

## Phase 8: Private-lobby check (opt-in)

- For friend groups and community tournaments: everyone agrees to run a check for known cheat programs before a private match
- Process-list check only; never touches the game

## Not planned (by design)

- ❌ Reading or modifying game memory, injection, hooking, drivers
- ❌ Public lists of player names or IDs
- ❌ Automated mass reporting to Relic
- ❌ Crawling or scanning players in bulk through aoe4world's API
