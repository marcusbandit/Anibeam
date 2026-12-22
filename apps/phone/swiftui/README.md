# SwiftUI design skeleton

A beta design skeleton for the SwiftUI iPhone app (#1893, part of #1174). It
shows the look on iOS 26 Liquid Glass with the phone app's own palettes and
fonts, so the design can be reviewed without touching the core.

It is not wired to the core. #1174 waits on #854 and #990 to settle what Swift
binds to, and until then every view reads placeholder data from `FakeData`
through the `LibrarySource` protocol (`Sources/Model`). The records are shaped
like `crates/host-api`, so wiring replaces the data source, not the views. There
is no networking and no Rust here, and Cargo and CI do not build it.

The tabs, settings sections and strings follow `apps/phone/ui` and
`i18n/en/android.ftl`: Home, Calendar, Library, Downloads, More. More > Your
computer > Use as default library decides which library Home, Library and
Calendar open on.

Everything answers: search, lists, scores, notes, marking and deleting episodes,
downloads, and every setting. It all lives in `Store` and is forgotten when the
app closes. Shows, people and sources are made up, and a poster is a gradient
with the show's initials.

Not designed here: the player, setup, the full release list (batches, best fit),
and picking any season in Airing now.

## Generate, build, run

Needs Xcode 26 and xcodegen. From this folder:

```sh
xcodegen generate
xcodebuild -project AnibeamSkeleton.xcodeproj -scheme AnibeamSkeleton \
  -destination 'id=<simulator UUID>' -derivedDataPath .build build
xcrun simctl install <UUID> .build/Build/Products/Debug-iphonesimulator/AnibeamSkeleton.app
xcrun simctl launch <UUID> com.marcusrosado.anibeam.swiftui-skeleton
```

Launch arguments: `-palette <id>` picks one of the app's palettes (default
`graphite-dark`; also `tokyo-night`, `catppuccin-mocha`, `nord`, `gruvbox-dark`,
`graphite-light`, `catppuccin-latte`, `gruvbox-light`), `-tab
home|calendar|library|downloads|more` opens a tab, `-section <name>` opens a
section of More (`MoreSection` has the names), `-computerDefault YES` starts on
the computer's library, and `-show 1` opens a series page from Library.
