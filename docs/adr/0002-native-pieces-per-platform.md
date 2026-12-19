# Each platform gets a few native UI pieces, gradually

Status: direction, 2026-12-20. Nothing is built yet.

## Context

The desktop app is one QML shell on Linux, macOS and Windows, over the shared Rust core. That keeps
every screen the same everywhere and keeps the work small. On a Mac, a few controls still feel
foreign next to native ones: menus, sheets, pickers and the window chrome follow Qt's idea of the
platform, not Apple's.

## Decision

The shared QML app stays the core on every platform, Windows included. Most of the app stays QML.

Over time, each platform may get a small number of native UI pieces of its own where native feels
clearly better: Swift on macOS, and the equivalent on other platforms when a piece earns it. A
native piece replaces one control or one surface, never a whole screen flow, and the QML app
keeps working without it.

## Consequences

- No rewrite and no second app. The QML shell remains the one place a feature is built first.
- A native piece sits behind the same calls and events the QML uses, so the core does not learn
  about platforms.
- Candidates are picked one at a time, when a control is bad enough on a platform to justify the
  extra code to maintain.
