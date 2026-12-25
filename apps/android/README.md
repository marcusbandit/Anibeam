# Anibeam for Android

Kotlin and Jetpack Compose over the same Rust core the desktop app runs (#1919). From 3.0.0 it
is the Android app every build ships, in place of the Slint app in `apps/phone`, which stays as
the iPhone app. Same application ID, same files, same signing key, a higher versionCode: it
installs over the old one.

What the phone is for, in order: watching what a computer of yours holds, knowing what comes
next, and only then downloading to the phone itself.

## Build and look

```bash
scripts/build.sh                 # build/Anibeam-debug.apk for an emulator, Rust included
scripts/build.sh --kotlin        # the same, with the Rust half as it was last built
scripts/build.sh --release       # build/Anibeam.apk for a phone: minified, arm64
scripts/build.sh --dist          # what a release ships: arm64 and x86_64, dist/Anibeam-<version>.apk
scripts/build.sh --bundle --dist # the Play bundle, dist/Anibeam-<version>.aab
scripts/emulator.sh              # start the emulator, headless
scripts/run.sh [--no-build]      # install and launch
scripts/fold.sh fold|unfold      # the hinge; scripts/shot.sh <name> for a picture
```

Every page is drawn in the JVM in all the ways the phone is held, no emulator needed:

```bash
scripts/build.sh gradle :app:testDebugUnitTest -Proborazzi.test.record=true
```

The pictures land in `captures/screens`. `Held` in `Screens.kt` lists the postures. On the
emulator, `scripts/shot.sh <name>` takes a picture and `adb shell input tap|text|keyevent`
does what a finger would; there is no control channel of its own.

## Version and releases

The phone's one version is `version` in `rust/Cargo.toml`, and the iPhone app in `apps/phone`
builds as it too. `scripts/version.sh` turns it, or what CI ships the build as in
`ANIBEAM_RELEASE_VERSION`, into the versionName and versionCode, and the notes both apps show
are `CHANGELOG.md` here. CI's `android-apk.yml` builds `--dist` and `--bundle --dist` signed
with the project's key for the nightly, a release and a pull request's test build; the files
keep the names every installed Anibeam's update check looks for. `docs/releasing.md` has the
whole line.

## How it fits together

| | |
| --- | --- |
| `rust/src/door.rs` | The table of asks. `call` passes any contract `Call` through; every other name is a read shaped for one screen in `views/`. |
| `rust/src/events.rs` | What the core says. Changed series go over as one line of ids per beat. |
| `core/Core.kt` | The Kotlin side: `core.view("library", ask)`, `core.call<R>("GetTrackers")`, `core.live { }` for a read that follows changes. |
| `core/Words.kt` | `tr("home-continue")`, from the catalog in `i18n/` every shell shares. |
| `ui/shell` | The side menu, the floating tab bar (a rail when wide), Edit tabs, routes, Back, and how the phone is held (`LocalPosture`, `LocalPageInsets`). Every place in `Tab` keeps its own stack; `TabStore` remembers which four are in the bar. |
| `ui/theme` | The app's themes and accents as a Material `ColorScheme`, plus `MaterialTheme.marks` for the few colours that mean something (watched, airing, rating). |
| `ui/parts` | What pages share, on Material 3: `PageFrame` and its top bar, `Panes` for two halves, buttons, chips, sheets, `SearchField`, `Empty`, `Busy`. |
| `home`, `schedule`, `library`, ... | One folder a page: the page, its model, its data. |
| `player`, `rust/src/player` | libmpv drawing straight into a SurfaceView. The Rust half keeps the session and every rule; the page draws its `Shown` and asks through `player`. `scripts/fetch-mpv.sh` brings libmpv, pinned by hash. |

## Rules

- A page is a stateless composable over a `ViewModel` that reads through `core.live`. No page
  loads the native library or parses JSON itself.
- What crosses JNI is what the page draws. A new screen gets its own view, not a contract reply
  passed through and trimmed in Kotlin.
- Nothing on the main thread that can wait: no core call, no file, no decode.
- Lists have keys and content types. Data classes in state are `@Immutable`.
- Material 3 for every control. Colour, type and shape come from `MaterialTheme`; a page draws its own
  only where Material has nothing, such as a chart.
- A page draws under the system bars and pads by `LocalPageInsets`. Nothing to read or tap sits
  on `LocalPosture.current.seam`.
- Back undoes one step, and a posture change moves things without swapping the tree.
