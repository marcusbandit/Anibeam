# Anibeam for iPhone

The iPhone app, in [Slint](https://slint.dev) over the same core as the desktop
(`anibeam-core` from `crates/core/`). It runs its own library, so what you keep on the phone is
the phone's, and only tracking is shared through AniList and MyAnimeList. It can also show
another Anibeam's library over your tailnet.

This was the Android app too until 3.0.0, when Android moved to the native Compose app in
[`apps/android`](../android/README.md) (#1919). It stays here as the iPhone app until #1174.
It rides the Android app's release train: it builds as the phone's one version, in
`apps/android/rust/Cargo.toml`, ships on the same `android-v*` release as an IPA, and shows the
same notes, `apps/android/CHANGELOG.md`.

## What it does

The look is the desktop's Downloads page at phone size: flat glass panes with hairline
edges, pills for every control, page and section titles in Archivo's tall condensed cut with
a dim line of fact beside them, and B612 for figures. Slint cannot set a variable font's
axes, so `scripts/cut-fonts.py` cuts each of the desktop's Archivo roles into a static font
under `ui/fonts/`.

Four tabs:

- **Home** is this phone's: the next episode to air, this week with a dot on each day
  something airs, and the recently watched and recently downloaded shelves.
- **Library** is every show on the phone as a poster with the desktop's episode cubes, with
  search. When another Anibeam on the tailnet has answered, a switcher above shows its
  library instead. Tap a poster for its series page: the facts, the cubes, the synopsis,
  every episode, Play for the next one up, and Get episodes, which opens the show in
  Downloads. A tap on any whole episode plays it.
- **Downloads** works the way the desktop's does, shows first. Typing lists shows, the
  library's and then AniList's; a show opens its view: where to get it (every source and
  what it answered), its releases as rows of episode cubes to tap, and a plan that says
  what Get and Follow will do. Return searches release names instead, with the desktop's
  refine steps and best fit. With nothing typed it shows what is downloading, what finished,
  and four lenses: Gaps, Airing, Following, Downloaded.
- **More** holds the settings: storage and its cap (a slider up to the phone's whole
  storage), Wi-Fi only, the sources (a filtered RSS search, and any RSS feed, such as one that needs a token, with your own
  address), tracker sign-in, the other device's address, and the version.

**Onboarding** runs once: AniList and MAL sign-in, Wi-Fi only (on by default; turning it
off asks first), the storage cap, suggested at 18 GB and off unless chosen, and the
download notification, shown as it will look before the phone asks for it. More can run it
again. Turned down, the notification has a row in More and a line in Downloads while
something downloads, both opening the app's notification settings.

**The player** is the desktop's, on the same libmpv: the core opens the session, keeps the
resume point and the history, and marks the trackers; the track pick and Anibeam's mpv
options are the core's too, so a file plays the same on both. The screen turns to landscape
with the system bars hidden. The controls island has the time, the groove with the skip
windows on it, previous, play and next, Skip intro or outro while inside one, the audio and
subtitle pickers, speed and Mark watched; the auto-next pill rises at the outro and counts
five seconds, and Replay sits on the last frame. A tap shows or hides the controls, and a
double tap on either side jumps ten seconds. mpv draws each frame through its render API
into an IOSurface that Slint shows as a Metal texture (`src/video/metal.rs`).

**Casting** is a link to a TV, not a mode of the player. The cast button on Home, Library and
the player looks for Chromecasts (mDNS) and DLNA TVs (SSDP) on the Wi-Fi while its sheet is
up. Once linked, whatever is played anywhere in the app plays on the TV, the phone's own
episodes and the other device's alike, and the control panel (`ui/pages/cast.slint`) steers
it: the poster and what plays, the bar with the skip windows, previous and next, ten seconds
either way, audio, subtitles and the TV's volume. A strip over the tabs leads back to it from
every page. The core keeps the link and runs the episode (`crates/playback/src/cast/`), so the
history, the trackers, auto-skip and the next episode work as they do in the player;
`src/cast.rs` shows it, and `src/away.rs` answers the core for the other device's episodes.

The video is never encoded again when the TV can play it: a Chromecast gets the file's own
video cut on keyframes, with subtitles as text (WebVTT), so ASS styling is lost. A TV that
refuses it, or Hi10P, gets a conversion from the other device where there is one.

`crates/core/examples/cast_drive.rs` drives a whole cast from the desktop.

Downloads run in the core's own torrent engine (`librqbit`, the core's `phone` feature),
held while the phone is off Wi-Fi unless mobile data was allowed. A finished download stops:
the phone does not seed.

The core keeps its database and cache in the app's own folder, beside one library folder for
episodes. The other device's snapshot and posters are cached
too, so its library still shows when it is off.

## Building

The app builds for the iPhone. Slint draws through winit
there, and `src/main.rs` is the executable that `ios/cargo.sh`, the Xcode project's build
step, puts in the bundle. You need a Mac with Xcode, xcodegen (`brew install xcodegen`)
and the simulator target (`rustup target add aarch64-apple-ios-sim`).

```sh
scripts/build-ios.sh                       # build/ios/Build/Products/Debug-iphonesimulator/Anibeam.app
xcrun simctl install booted build/ios/Build/Products/Debug-iphonesimulator/Anibeam.app
xcrun simctl launch --console-pty booted com.marcusrosado.anibeam
```

`scripts/build-ios.sh ipa` builds `build/ios/Anibeam.ipa` for a device, unsigned: AltStore and
LiveContainer sign it themselves when they install it. It needs the `aarch64-apple-ios` target.
A PR's test build comment carries Add to AltStore, SideStore and LiveContainer links: they open
`site/install/`, which hands the IPA's release URL to the app's `<app>://install?url=` scheme.

Info.plist asks for the local network (`NSLocalNetworkUsageDescription`), which the host
and casting need, and declares `_googlecast._tcp` under `NSBonjourServices`. Finding devices
to cast to still needs more on a sideloaded build: the core's Chromecast search (mDNS) and
DLNA search (SSDP) send their own multicast, which iOS only allows an app holding the
`com.apple.developer.networking.multicast` entitlement. Apple grants it on request to a
paid developer account's provisioning profile, so an AltStore or LiveContainer install
never carries it, and the plist cannot add it. Until then the iPhone finds no Chromecast or
DLNA renderer on its own.

`librqbit-dualstack-sockets` 0.7.0 does not build for iOS, so Cargo.toml pins the fix
from its pull request #7 under `[patch.crates-io]`. Drop the pin once a release has it.

## Checks

This directory is its own Cargo workspace, so the root's checks skip it. Its tests and clippy
run on Linux, where they are cheap; CI runs them when a file here changes
(`.github/workflows/phone.yml`), and `ios.yml` builds it for the simulator on macOS:

```sh
cargo fmt --check -p anibeam-android -p anibeam-companion
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Builds for people come from CI, never from a checkout: see `docs/releasing.md`.

## Layout

```text
companion/          the logic, no UI: client, store, AniList, Next up rows, On disk rows,
                    sync. Tests run on the desktop.
src/                the app: the UI thread (app.rs), the phone's core (local.rs, phone.rs),
                    the other device (remote.rs, worker.rs), the phone's settings (prefs.rs)
src/platform/       everything that differs by platform: ios.rs holds ios_main, the hinge,
                    and the language and light or dark setting; other.rs stands in on every
                    other target, the tests' included
src/main.rs         the iPhone's executable
ios/                the iPhone's Xcode project (project.yml for xcodegen), Info.plist
                    and cargo.sh, the build step that runs cargo
ui/                 the Slint screens; ui/core/theme.slint is the one token file, fonts/ holds
                    Archivo and B612 as on the desktop
fonts/              Liberation Sans, the font libass takes a subtitle's missing glyphs from
scripts/            the iPhone build, its libmpv, and the font cutter
```

The wire format is the `anibeam-host-api` crate in `crates/host-api/`,
shared with the desktop's server. This directory is its own Cargo workspace, so desktop
builds and CI never compile it.
