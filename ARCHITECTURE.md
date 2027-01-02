# Architecture

Anibeam is a local anime library, video player, and tracker built around one Rust core and thin per-platform shells. All business rules (scanning, matching, tracker sync, downloads, playback rules, watch-together rooms, and Tailscale streaming) live in Rust library crates. Shells handle windows, UI, input, OS integration, and the video surface.

For domain vocabulary shared across code and docs, see [CONTEXT.md](CONTEXT.md).

## Repository map

```text
anibeam/
├── apps/                    # User-facing applications
│   ├── desktop/             #   Desktop app: Qt 6 + QML (Linux, macOS, Windows)
│   ├── android/             #   Android app: Kotlin + Jetpack Compose over a Rust half
│   ├── phone/               #   iPhone app: Slint + companion crate
│   └── cli/                 #   Terminal CLI over anibeam-core
├── crates/                  # 16 layered Rust crates (listed below)
├── relay/                   # Watch Together relays and the dev Worker
│   ├── server/              #   Self-hosted native Rust relay (anibeam-relay)
│   ├── worker/              #   Cloudflare Worker WASM relay (rooms.anibeam.app)
│   └── dev/                 #   Cloudflare Worker for developer endpoints (dev.anibeam.app)
├── i18n/                    # Fluent (.ftl) catalog for all 13 languages
├── assets/                  # Canonical brand logos & icon generators
├── site/                    # anibeam.app website, wiki, and installer scripts
├── promo/                   # The promo video, drawn by code
├── marketing/               # Screenshots for use outside the app, with their credits
├── scripts/                 # Developer & CI scripts (`local-ci.sh`, `ci/*`)
├── docs/                    # Living guides, ADRs, safety audit, and README media
├── Casks/                   # Homebrew cask (pinned at root for `brew tap`)
├── bucket/                  # Scoop manifest (pinned at root for `scoop bucket add`)
├── build.sh                 # One-command desktop build script
└── Cargo.toml               # Root Rust workspace manifest
```

### UI directory layout

- Desktop QML lives in `apps/desktop/qml/`, with `Main.qml` at the root and subfolders `shell/` (frame, nav, rail, drawers, onboarding), `ui/` (tokens, i18n, shared primitives), `pages/` (top-level rail pages), `series/`, `player/`, `room/`, `downloads/`, `settings/`, and `dev/` (drive, ctl, and HUD tools).
- Android Compose lives in `apps/android/app/src/main/kotlin/com/marcusrosado/anibeam/`, one folder a page (`home/`, `library/`, `show/`, `schedule/`, `settings/`, ...) beside `core/` (the JNI door, words), `ui/shell/` (tabs, routes, Back, postures), `ui/theme/` and `ui/parts/`; the reads behind each page are Rust, in `apps/android/rust/src/views/`.
- iPhone Slint lives in `apps/phone/ui/`, with `app.slint` at the root and subfolders `core/` (theme, i18n, data, widgets, sheets), `pages/` (main tabs and player), `show/` (series and show detail sheets and sections), and `more/` (settings, stats, and backup sub-views), plus `fonts/` and `icons/`.

## Crate layers

The Rust workspace is split into focused crates arranged in strict dependency layers so you can build and test one area (`cargo test -p anibeam-library`) without rebuilding the whole app:

```text
  Apps & Services     apps/desktop (anibeam) · apps/android · apps/phone · apps/cli · relay/server · relay/worker · relay/dev
                             │                                           │
  Host Service        service (anibeam-service: lock, socket, serve loop; desktop and CLI only)
                             │
  Core Facade         core (anibeam-core: Core router, launch, update, changelog, stats, agent, tests/)
                             │
  Domain Crates       host ──┬── playback ──┬── downloads ──┬── trackers ──┬── metadata   releases
                             │              │               │              │       │          │
                             └──────────────┴───────────────┴──────────────┴───► library ◄────┘
                                                                                   │
  Platform            net (rate-limited APIs, DoH, image cache) ──────────► foundation (SQLite, bus, jobs, secrets, prefs) ◄── remux
                                                                                   │
  Pure Leaves         contract (Calls, Replies, Events, Errors, i18n) · host-api · room · recs
```

| Crate | Package | Responsibility |
| --- | --- | --- |
| `crates/contract/` | `anibeam-contract` | Public shell/core boundary: `Call`, `Reply`, `Event`, `Error`, records, and the `i18n/` Fluent catalog loader. |
| `crates/host-api/` | `anibeam-host-api` | Wire records and Ed25519 request-proof auth for Tailscale host and phone communication. |
| `crates/host-client/` | `anibeam-host-client` | The client for another Anibeam's host: the typed address, signed requests, pairing, pinned keys and tickets, and the device key. Shared by the phone app and the host crate. |
| `crates/room/` | `anibeam-room` | Pure, I/O-free Watch Together room protocol, state machine, rate limits, and join HTML page. Shared by desktop, phone, native relay, and Cloudflare Worker. |
| `crates/recs/` | `anibeam-recs` | Pure recommendation scoring and ranking algorithm. |
| `crates/remux/` | `anibeam-remux` | Matroska read and cut into HLS pieces for a TV with nothing re-encoded: the file's Cues, fragmented MP4 and WebVTT. Used by the cast on the machine that has the file and by the host for one that does not. |
| `crates/foundation/` | `anibeam-foundation` | Shared infrastructure: SQLite store and migrations (`src/store/sql/`), event bus, job tracker, paths, prefs, profiles, OS keyring and file secrets, secret redaction, and `Services`. |
| `crates/net/` | `anibeam-net` | Rate-limited HTTP clients (`src/limiter.rs`) for AniList, MAL, Jikan, TVmaze, TMDB, AniSkip, ani.zip, fanart.tv, TheTVDB's site, IMDb, and Wikidata, plus DoH, domain fronting, and image caching. |
| `crates/library/` | `anibeam-library` | Sources, folder walk, filesystem watcher, episode filename classifier, quick fixes, history, delete and trash, and library read models (cards, details, snapshot). |
| `crates/releases/` | `anibeam-releases` | Release title parsing, RSS/Torznab/JSON feed readers, best-fit ranking, refinement grid, rules, tracker scrape stats, and signed endpoint repos. |
| `crates/metadata/` | `anibeam-metadata` | Auto-matching, metadata fetching, franchise crawl and closure (`src/franchise/`), Airing now, calendar feed, and Recommendations wiring (`src/recommended/`). |
| `crates/trackers/` | `anibeam-trackers` | AniList and MyAnimeList OAuth, list cache, two-way writes, local lists, Watching, move-up, On hold, and Planning lists. |
| `crates/downloads/` | `anibeam-downloads` | Built-in native downloads engine, qBittorrent client, rolling downloads, episode watch, pruning, the kept `.torrent` of each library file (`src/kept.rs`), the contained seed a room host gives a member (`src/seed.rs`), and phone torrent engine (`src/phone/` behind `phone` feature). |
| `crates/playback/` | `anibeam-playback` | Session rules (30s view, 85% mark, completion), track memory, skip windows, mpv options, Discord Rich Presence (`src/presence/`), Chromecast/DLNA casting (`src/cast/`, `cast` feature; `link.rs` is the link a shell shows and sends calls to), and Watch Together room client (`src/room/`). |
| `crates/host/` | `anibeam-host` | Tailscale library host server, peer trust, ffmpeg transcoding, streaming, and JSON library export/import (`src/transfer/`). |
| `crates/service/` | `anibeam-service` | The headless host service `anibeam serve` and `anibeam-cli serve` both run: the single-instance lock, the service socket (`status`, `version`, `yield`, and the CLI's forwarded calls), and the serve loop that hands the library to and from a window. No Qt. |
| `crates/core/` | `anibeam-core` | Top-level facade assembling all crates into `Core` and its call router, plus launch, auto-updater, changelog parser, schedule agent, watching stats, UniFFI exports, and end-to-end integration tests (`crates/core/tests/`). |

## Standalone Cargo workspaces

Four directories intentionally define their own `[workspace]` and `Cargo.lock` so `cargo test --workspace` at the repo root stays fast and does not require mobile NDKs or WASM toolchains:

- `apps/android/rust/` builds the native library of the Android app on top of `anibeam-core` with `--features phone,cast`. Its screens are Kotlin and reach it over JNI; see [apps/android/README.md](apps/android/README.md).
- `apps/phone/` (members `.` and `companion/`) builds the iPhone executable on top of `anibeam-core`, with the same features.
- `relay/worker/` builds the `wasm32-unknown-unknown` Cloudflare Worker on top of `anibeam-room`.
- `relay/dev/` builds the `wasm32-unknown-unknown` Cloudflare Worker for the developer endpoints at `dev.anibeam.app` (the usage log's collection point), with no workspace crates.

## Where to make changes

| Task | Start here |
| --- | --- |
| A desktop screen, control, or theme | `apps/desktop/qml/`, `apps/desktop/themes/`, and `apps/desktop/src/bridge/` |
| Icons by name, icon providers, add-on manifests | `apps/desktop/src/icons.rs`, `apps/desktop/src/addons.rs`, `apps/desktop/addon.toml`, [docs/addons/README.md](docs/addons/README.md) |
| Desktop video player or C++/Obj-C++ glue | `apps/desktop/cpp/` (`videoitem.*`, `nowplaying.mm`) and `apps/desktop/mpv.conf` |
| Desktop installers / OS packaging | `apps/desktop/packaging/{linux,macos,windows,aur,brew}/` and `Casks/anibeam.rb` |
| An Android screen | `apps/android/app/src/main/kotlin/` and the read behind it in `apps/android/rust/src/views/` |
| An iPhone screen or iOS setup | `apps/phone/ui/`, `apps/phone/src/`, `apps/phone/ios/` |
| Phone Tailscale companion client | `apps/phone/companion/src/`, `crates/host-client/src/` and `crates/host-api/src/` |
| Any user-visible text or translation | `i18n/en/{core,desktop,android}.ftl` (then other `i18n/<lang>/` folders) |
| A new core Call, Reply, or Event | `crates/contract/src/{calls,records,events}.rs`, routed in `crates/core/src/core.rs` |
| SQLite schema or a new migration | `crates/foundation/src/store/sql/` and `crates/foundation/src/store/migrations.rs`, one list each for the library (`sql/`), the stats (`sql/stats/`) and the settings (`sql/settings/`) |
| Episode filename parsing / quick fixes | `crates/library/src/classifier.rs`, `crates/library/src/readings.rs`, `crates/library/src/fixes.rs` |
| External API client or rate limit | `crates/net/src/` (always through `crates/net/src/limiter.rs`) |
| Auto-matching or franchise relation graph | `crates/metadata/src/automatch.rs` and `crates/metadata/src/franchise/` |
| AniList / MyAnimeList sync or OAuth | `crates/trackers/src/` |
| Release parsing, feeds, or endpoint repos | `crates/releases/src/` |
| Torrent client, rolling downloads, or phone torrents | `crates/downloads/src/` |
| Playback rules, skip windows, Cast, Discord, or Rooms | `crates/playback/src/` |
| What a TV is given of a file (HLS pieces, codecs, subtitles as text) | `crates/remux/src/` |
| Tailscale host server or backup export/import | `crates/host/src/` |
| Headless host service, its lock and socket | `crates/service/src/` |
| Watch Together relay servers | `relay/server/` (self-hosted) and `relay/worker/` (Cloudflare Worker) |
| Developer endpoints (`dev.anibeam.app`, usage log sends) | `relay/dev/` and [docs/agents/dev-endpoint.md](docs/agents/dev-endpoint.md) |
| Website, wiki, or What's new pages | `site/` (`apps/desktop/CHANGELOG.md` and `apps/android/CHANGELOG.md` feed What's new) |
| Testing the published build in the cloud | `scripts/testbed`, `scripts/bed/`, [docs/agents/testbed.md](docs/agents/testbed.md) |
| Security and trust surface audit | [docs/safety-audit.md](docs/safety-audit.md) |

## Cross-cutting invariants

Every contributor (human or AI) should preserve these rules:

- A device keeps three databases, opened as one by `crates/foundation/src/store/files.rs`: `library.db` (shows, files, progress, scores, notes, tracker lists, metadata), `stats.db` (the watch log and the activity log) and `settings.db` (preferences and endpoints). No two name a table alike, and nothing in one may depend on a foreign key into another. Up to schema 37 they were one `anibeam.db`, which `store/one_file.rs` still reads once from any version and never writes.
- Every outbound provider call (AniList, MAL, Jikan, TVmaze, AniSkip, and the rest of `crates/net/src/`) goes through the shared rate limiter in `crates/net/src/limiter.rs`. Never bypass it.
- Start every child process through `crates/foundation/src/process.rs` and build every HTTP client in `crates/net/src/`, so an audit of what the app executes or connects to reads two modules. Enforced by `scripts/ci/fences.py`.
- Keep the activity log signal-only: record state changes, never per-asset, per-candidate, or per-browse chatter.
- Preserve franchise closure boundaries: `crates/metadata/src/franchise/closure.rs` draws `CHARACTER` and `OTHER` edges but never walks across them, preventing crossover cameos from merging unrelated franchises.
- Keep provider score scales on write: store `average_score` as received from the provider and normalize it at read time.
- Never poll the library on a timer: rely on the filesystem watcher plus a catch-up scan at launch, with no periodic rescan intervals. The one look that repeats on a timer is at a source, or a folder inside one, that is away on a mounted network share, since nothing says its server is back (`ShareWait` in `crates/library/src/mounts.rs`). A folder a drive failed to give is asked for again three times in all, six when scans are cancelled on the way, and then left (`ask_again` in `crates/library/src/scan.rs`).
- Keep playback in one window and playing when hidden: never open a second window or external mpv process, and never auto-pause when the window is hidden.
- Keep desktop behavior self-contained with no compositor-specific coupling (such as `hyprctl` or Hyprland window rules).
- Keep desktop scrolling native: every `Flickable` uses `apps/desktop/qml/ui/WheelStep.qml` wheel handling (100 px per notch glided to one target).
- Ship no download sources: nothing in this repo names or points at a download site, in code, defaults, tests, fixtures, or docs. The core defines generic endpoint kinds (RSS, Torznab, JSON) only, and users add signed endpoint repos themselves. Enforced by `scripts/ci/no-site-names.sh`.
- Keep all UI copy in `i18n/`: shells never hardcode user-facing English strings and look up Fluent message IDs instead. Enforced by `scripts/ci/strings-check.py`.
- Keep patch notes curated for people: regular PRs do not edit `CHANGELOG.md`. Curate `apps/desktop/CHANGELOG.md` and `apps/android/CHANGELOG.md` (the phone's, shared by the Android and iPhone apps) before releases; `site/whats-new.py` builds `anibeam.app/whats-new/` directly from them.
