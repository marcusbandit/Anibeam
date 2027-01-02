# Rust core crates

Shared Rust libraries that implement all Anibeam business logic behind `anibeam-core`. See [ARCHITECTURE.md](../ARCHITECTURE.md) for the dependency graph and cross-cutting invariants.

## Layers (bottom to top)

- Leaves with zero workspace dependencies: `contract` (public API and `i18n/` loader), `host-api` (Tailscale wire protocol and Ed25519 proofs), `room` (Watch Together protocol and state machine), and `recs` (recommendation ranking).
- Platform infrastructure: `foundation` (SQLite store and migrations, bus, jobs, prefs, profiles, secrets) and `net` (rate-limited HTTP clients, DoH, fronting, image cache), and over `foundation`, `remux` (an episode cut into HLS pieces for a TV, nothing re-encoded) and `host-client` (the client for another Anibeam's host, shared with the phone app).
- Domain crates: `library`, then `releases` and `metadata`, then `trackers`, then `downloads`, then `playback` and `host`.
- Core facade: `core` (`anibeam-core`: `Core`, call router, launch, updater, changelog, schedule agent, stats, UniFFI exports, and end-to-end integration tests in `core/tests/`).
- Above the core, for the desktop and the CLI only: `service` (`anibeam-service`: the headless host service, its single-instance lock and its socket).

Iterate on a single crate directly instead of the whole workspace:

```bash
cargo test -p anibeam-library
cargo clippy -p anibeam-library --all-targets -- -D warnings
```
