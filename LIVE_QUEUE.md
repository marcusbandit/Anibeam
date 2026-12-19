# Live session queue

Items that need a Rust or C++ change and a rebuild. Newest first.

## AnibeamComponents: Anibeam's public QML component library, with the season picker and Tooltip first

- Ask: Anibeam's own reusable QML library, module `AnibeamComponents`. It is for Anibeam only, not a library shared with other projects. Generic UI pieces live there with a clean API and the app imports them. Lands with the next rebuild (the runtime icons work needs one anyway). Live-editing of QML continues as usual until then.
- Parity rule (the Blender approach): add-on authors get exactly the APIs and tools the built-in UI has. The default UI has no private hooks and is built only on the public add-on API, as if it were an add-on on an empty shell. So `AnibeamComponents` is a public, documented API: everything Anibeam's own UI takes from it, an add-on imports the same way. No internal-only properties or components that the built-in UI relies on. The API stays stable and the module carries a version number so add-ons can depend on it.
- Why a rebuild: a new QML module has to be registered in `apps/desktop/build.rs` (QML files are listed there) and imported from `Main.qml` and the pages, and `Main.qml` edits need a restart. Dev's `dev-qml` loads QML from disk, so the pieces can keep being edited live inside the module afterwards.
- Plan:
  1. Skeleton under `apps/desktop/qml/AnibeamComponents/` (module URI `AnibeamComponents`, `qmldir`, a version, a short README saying what it is and the parity rule), registered in `build.rs`.
  2. Move `pages/SeasonPicker.qml` (the glass picker) in as `SeasonPicker`, and `ui/Tooltip.qml` with `Tooltip.Group` as `Tooltip`. Keep them free of Anibeam page logic: the picker takes its words, the current value and the range as properties (today it reads `words.t`, `Shell`, `frame.escapeStack` and the Airing season naming); Tooltip takes its tip host (the overlay that draws tips) as a property instead of finding `frame`. Anibeam passes those in from a thin wrapper that stays in `ui/`.
  3. Document every public property, signal and function in the README; keep helpers private to the module by not exposing them as properties of the public types.
  4. Anibeam imports `AnibeamComponents` and uses only that public surface for the moved pieces. Check by building the same pieces from a throwaway add-on-style file that imports only the module.
- Open question for Marcus: the module version scheme (semantic version in the README and `qmldir`, bumped when a public property changes).
- Done live so far: the glass season picker and `Tooltip.Group` are already written in a shape that moves cleanly (the picker's year grid, glass buttons and season capsule use only theme tokens and the `pop`/`root` properties they were built with).

## Airing now, Out now: real pictures for shows from an earlier season

- Ask: every Out now tile shows a real picture, never a black box.
- Cause: `crates/metadata/src/airing_now.rs`. `AIRED_SQL` reads `season_aired`, which also holds shows that began in an earlier season and still air (for example a show from last season with a new episode today). `SHOWS_SQL` only lists the picked season's `season_shows`, so those episodes have no `AiringShow`, the page's `showOf()` returns null and the tile has no image source. Nothing ever fetches their cover or banner either: the refresh job only calls `images.ensure` for the season's shows.
- Plan: in `list()`, for each aired episode with no row in the picked season, look up `anilist_media` (cover_url, banner_url) and the library series poster, and return it as a poster and banner for the episode (a small `AiredEpisode.poster/banner` field in `crates/contract/src/records.rs`). In the refresh job, add those covers and banners to the `ensure` lists. The Out now tile then reads the picture from the episode itself, with the show as fallback.
- Done live, QML only: a tile with no picture shows a steady per-show tint under the shade instead of black (`pages/AiringPage.qml`). The real image needs the item above.

## Standing rule: popups grow from their opener

Every popup, dropdown, menu and sheet animates out of the element that opened it (its centre, mapped
into the popup's own coordinates, never the raw click point), scales and fades in from there, and
collapses back into it on close. The base popup in AnibeamComponents carries this itself
(`toggle(from)` / `open(from)`, a `grow` property, a `Scale` transform on the content). Done so far:
the season picker and its year grid, `ui/Dropdown.qml`, `ui/Menu.qml` (opened with
`{ from: element }`; a right-click menu with no opener grows from its anchor point) and the Library
Display popup. The remaining popups and sheets (TrackPicker, ScorePicker, RemoveSheet and the like)
still follow their own entrance; move them over when touched.

## Liquid popups (experiment, season dropdown first)

`Ctrl+Shift+M` flips `frame.liquidPopups`; the next season dropdown open then stretches the trigger
into the pane with a smooth-minimum shape (`ui/morph.frag`, compiled to `ui/morph.frag.qsb` with
`qsb --glsl "100es,120,150" --hlsl 50 --msl 12`), borrowed from banditshell's blob field. Off by
default; the grow-from-origin animation is the fallback. In a built app the `.qsb` has to be added
to the embedded resources in `apps/desktop/build.rs` (the dev install reads it from disk), and the
shader must be rebuilt when the `.frag` changes. If Marcus keeps it: move it into the popup base
of AnibeamComponents and give Dropdown and Menu the same body.
