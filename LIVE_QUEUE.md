# Live session queue

Items that need a Rust or C++ change and a rebuild. Newest first.

## Airing now, Out now: real pictures for shows from an earlier season

- Ask: every Out now tile shows a real picture, never a black box.
- Cause: `crates/metadata/src/airing_now.rs`. `AIRED_SQL` reads `season_aired`, which also holds shows that began in an earlier season and still air (for example a show from last season with a new episode today). `SHOWS_SQL` only lists the picked season's `season_shows`, so those episodes have no `AiringShow`, the page's `showOf()` returns null and the tile has no image source. Nothing ever fetches their cover or banner either: the refresh job only calls `images.ensure` for the season's shows.
- Plan: in `list()`, for each aired episode with no row in the picked season, look up `anilist_media` (cover_url, banner_url) and the library series poster, and return it as a poster and banner for the episode (a small `AiredEpisode.poster/banner` field in `crates/contract/src/records.rs`). In the refresh job, add those covers and banners to the `ensure` lists. The Out now tile then reads the picture from the episode itself, with the show as fallback.
- Done live, QML only: a tile with no picture shows a steady per-show tint under the shade instead of black (`pages/AiringPage.qml`). The real image needs the item above.
