# Anibeam for desktop

<!--
The app shows this file in What's new, and anibeam.app/whats-new/ builds from it.
Write for people who use Anibeam, not as a commit log:
- Pull requests do not add lines here. Curate each release from git history before
  shipping (`scripts/changelog-draft.sh desktop`), or update the newest heading as a
  living draft for major milestones.
- Start a release with a warm, natural intro saying what we're happy to bring to the
  app, followed by a short list of the actual highlights (`- **Feature.** ...`), an
  optional `### Heads up` when users need to know something, and a 1-2 line
  `### Fixes & polish` roundup for smaller fixes. Tiny patch releases can be a single
  paragraph.
- The newest heading matches the workspace version in the root Cargo.toml, with an
  optional title of at most 40 characters: `## 2.5.0 · Watch together · 2026-11-21`.
- No em or en dashes. Keep lists tight (15 items at most; aim for 3-8).
The rules in full: CONTRIBUTING.md, under Patch notes.
-->

## 2.8.0 · 2026-12-28

## 2.7.0 · Your devices, casting & Settings · 2026-12-28

We're happy to bring your devices together in one library, full-quality casting, and redrawn Settings to Anibeam, along with faster launches, rewatches, and a new Watch together panel.

- **Your devices together.** Pair two Anibeams by comparing a six-digit code, and turn on hosting from one Host switch in Settings > Connections. Without Tailscale, Share on home network in Settings > Advanced does it over your own network. Shows on your other devices sit beside your own with a tag showing where their episodes live, and you can match, fix, and edit them from here. On Downloads, pick whether downloads and subscriptions go to this device or a host, follow that host's live transfers, or right-click a local episode to send it over.
- **Linked, full-quality casting.** Your TV stays linked until you disconnect, so you can browse other pages, pick another episode, or control playback, volume, audio, and subtitles from the casting panel. Episodes start right away in original quality without waiting to prepare the whole file first, including episodes held on another computer.
- **Redrawn Settings & custom themes.** Settings shows its choices as pictures, and your shortcuts as keys on one screen. In Appearance, pick themes from grouped families, try the quieter off-white Anibeam Light, or build your own light and dark themes live with Create your own. In Player settings, drag subtitles directly on the picture to set their position and size.
- **Faster startup & page switching.** Anibeam starts faster, and every page opens at once with its posters already there.
- **New Watch together panel.** Starting, joining, and running a room now share one panel where you can paste a six-letter code or a full room link to join. Room codes and QR codes stay hidden until you choose to show them, so you can copy an invite link while sharing your screen, and Privacy mode swaps the QR code for a placeholder link.
- **Rewatches.** Playing an episode of a completed show now asks in the player if you are starting a rewatch, moving it to Rewatching from that episode on AniList, MyAnimeList, or your local list. While a rewatch is under way, Continue picks up from your rewatch progress, and Stop rewatching returns the show to Completed without adding to your rewatch count.
- **Refreshed Home & Library.** Home adds a Coming up schedule with recently aired episodes and a Recently added row beside Start something new, On hold, and Recommended for you. Library gets a redesigned header, stacked franchise cards, and titles below the posters if you pick Below poster in Settings > Appearance. Series pages now list the MyAnimeList score beside AniList and IMDb, and with ffmpeg installed they grab a frame from each episode's own file when it has no still.
- **Black bar cropping & next-season playback.** With ffmpeg installed, the player finds black bars burned into a video and crops them, with a switch in Settings > Player. Finishing a season now continues straight into the next season in your library from the player's Next button, the series page, and Home.

### Heads up

Your library, stats, and settings now live in three files instead of one: `library.db`, `stats.db`, and `settings.db`. Anibeam moves everything over by itself at first start and leaves the old `anibeam.db` where it is as a backup. An older version can still open that old file, though changes saved there will not carry into 2.7.0. On Linux x86_64 AppImage, `.deb`, and `.rpm` packages, the built-in qBittorrent client is no longer bundled inside the app. Instead, Anibeam downloads and verifies it once the first time the built-in client needs to start, unless `qbittorrent-nox` is already installed on your system or you use your own client.

The separate search helper is gone, and Anibeam does all searching itself. What you follow stays, but a source you added only in the helper's own settings has to be added in Anibeam. The accent color setting is gone from Appearance too: each theme brings its own, and Create your own lets you pick one.

### Fixes & polish

Stats adds a Most watched row, color-coded monthly and ranked charts, and a Score distribution chart for the selected year. Every part of Settings, the tour, and Get show is now translated in all 13 languages. On Windows, you can now install Anibeam from a terminal using PowerShell or Scoop.

Films now finish once they reach their credits chapter or 90% when none is marked, films saved inside a show's folder no longer read as episode 1, and release group or codec numbers are no longer mistaken for episode numbers. External drives plugged in later are watched again automatically, subtitles added beside a video later appear without a full rescan, symlinked library folders work on macOS, and TVmaze shows now fetch logos, episode stills, and cast. An episode you watch while AniList or MyAnimeList is down reaches your list once it answers again. Also fixed Windows download folder names, magnet link replacements trashing the old file, release searches missing episodes from a group, HTML tags showing in TMDB synopses, deleting a show on Windows leaving an episode behind, and a crash when quitting on Linux after a file dialog, while Downloads now names antivirus quarantines on Windows and explains what is blocking transfers in every state.

## 2.6.0 · Series pages, Home & artwork · 2026-11-22

We're happy to bring redesigned series pages, a quieter Home carousel, and episode titles, stills, and show logos to Anibeam, along with Privacy mode, an optional usage log, and cleaner Downloads.

- **Redesigned series pages.** Headers now fill with the show's banner and line up the logo, facts, genres, studio, and actions, with a sharp background showing while the small banner loads. Show logos appear in your title language at one height (with a setting and a per-show switch between the logo and the title), and a new Seasons & relations tab lines up seasons on their banners and every related show on its poster.
- **Refreshed Home & Continue watching.** Continue watching is now a looping carousel of episode cards beneath a quieter hero that cycles through it, and shows On hold leave the top.
- **Episode titles, stills, and artwork.** ani.zip fills in episode titles, episode stills, and show artwork. Seasons ani.zip has not mapped yet take their episodes and logo from their franchise, and episodes without a still pick a frame from their own file.
- **Cleaner Downloads & sources.** Sources are now listed once right under the search where you can switch them on and off, and Settings > Source lists shows the search helper's own sources as read-only. "Delete watched" now lives in Settings > Downloads and stands out on Downloaded, and a show followed more than once says so and keeps the subscription you pick.
- **Privacy mode.** Turn on Privacy mode in Settings to blur personal details, handy for screenshots and streaming.
- **Optional usage log.** Anibeam keeps a local usage log (counts of calls, pages, and errors, nothing personal) that you can choose to send once. Nothing is sent unless you choose to.
- **Discord & tracker sign-in.** Discord presence now says it is Anibeam and includes a Get Anibeam button, and tracker sign-in pages in the browser look nicer and name the account you signed in with.

### Fixes & polish

Delete all on a followed show now stops following it and stops episodes or films still downloading, following a show again keeps one subscription and one card, rolling downloads handle partly failed adds, and Airing and Following posters match Downloaded's size. Also fixed Airing now keeping every Not interested mark, shows matched by two folders updating both cards, pasted links with `#fragments` still matching, an anime original's manga showing as its adaptation, a film's single file being read as the film, failed self-updates cleaning up their download, Join from Discord starting a closed Anibeam on Linux package installs, and attention dots being read aloud by screen readers as "Needs attention".

## 2.5.1 · Source list links & download fixes · 2026-11-22

We're glad to follow up 2.5.0 with one-tap source list links and a few fixes for downloads and season matching.

- **One-tap source list links.** Opening an `anibeam://add-repo?url=...` link from a web page or guide opens Settings > Downloads and shows the list's address with Add and Cancel. Nothing is added until you press Add, and non-HTTPS links are refused.

### Fixes & polish

Get for a show's first season no longer picks a batch from another season, sequels named by a subtitle or a single mark keep their own releases instead of mixing with the first season's, and built-in download jobs no longer crash while reading the Linux keyring.

## 2.5.0 · Watch together · 2026-11-21

We're happy to bring Watch together to Anibeam, along with 13 languages, personalized recommendations on Home, and a much cleaner layout across the app.

- **Watch together.** Start a room before or during an episode and invite friends with a six-letter code, a `rooms.anibeam.app` link, or a QR code. Friends who don't have the episode can grab the host's copy directly in the room, and playback can wait until everyone is ready.
- **Simpler navigation.** The sidebar is down to four tabs (Home, Library, Airing, Downloads), with Watching, Stats, and Show info folded into Library and Settings reorganized into seven cleaner sections.
- **Recommendations on Home.** Get show suggestions ranked from your own ratings, and open shows outside your library on their own page to grab their episodes.
- **13 languages.** Pick your language during setup or in Settings > Appearance.
- **Easier Linux installs.** Official apt (Ubuntu and Debian) and dnf (Fedora) repositories, a one-line installer on anibeam.app, and a much smaller AppImage.
- **Smoother downloads & setup.** Paste a source list once to turn on its sources, right-click active downloads to open their folder, and open magnet links on Linux or paste them into Downloads search, matched to a show. Built-in qBittorrent now saves straight into your library folder.
- **Terminal control.** Drive an open Anibeam window from scripts or agents with `anibeam ctl`.

### Heads up

Anibeam is now spelled with a lowercase `b` and uses a new app ID, so you may need to re-pin it to your dock or taskbar. On macOS, allow it once more in Privacy & Security if prompted; on apt, run `apt update --allow-releaseinfo-change` once for the renamed repository.

### Fixes & polish

Fixes for multi-season episode tracking, season-pack folders, batch episode counts when getting episodes, long-running shows, Jikan outages, AniList syncing, casting, converted streams, Mac dock icons, keyboard navigation, and narrow-window layouts.

## 2.4.0 · Quality of life · 2026-10-30

This is a huge quality-of-life update. Anibeam now streams to your phone over Tailscale, casts to your TV, searches and follows shows on its own built-in engine, and feels faster and clearer from first launch on.

- **Stream to your phone & cast to TV.** Share your library over Tailscale (even as a background service with no window open) with automatic transcoding, per-person progress, and downloads sent from your phone. You can also cast directly from the player to Chromecast and DLNA TVs.
- **Built-in downloads & richer sources.** Search and follow shows natively in Anibeam without needing an external helper, with Torznab (Prowlarr and Jackett) and JSON source support in endpoint repos.
- **First-run setup & clearer Settings.** A new setup walkthrough helps create or pick your library folder, connect a tracker, and match unmatched shows. Settings now has a searchable sidebar, and plain wording replaces jargon across the app.
- **Local lists, Stats, and Discord.** Track status and scores locally without an account, log start/finish dates, rewatches, and notes on AniList and MyAnimeList, explore your watching stats and year recap, export airing times to a calendar app, and show what you're watching on Discord.
- **Upgraded player & library.** Hold the video to play at 2x, jump between chapter markers, save screenshots with `S`, adjust audio and subtitle delay, pick between multiple files for the same episode, multi-select shows in Library and Airing, and customize episode schedules under Fixes.
- **Faster & self-updating.** Library, Airing, and Feed open 2 to 4x faster, in-app updates install and restart automatically (with a Stable or Nightly toggle), and screen readers and adjustable text sizes are supported throughout.

### Fixes & polish

Dozens of fixes across episode and special parsing, skip-intro timing, multi-release counts, Nvidia transcode seeking, credential masking in logs and URLs, tracker and qBittorrent error handling, keyboard shortcuts, and responsive layouts.

## 2.3.0 · 2026-10-27

Anibeam arrives on Windows, adds Airing now to browse the current season, and introduces rolling downloads for long-running shows.

- **Windows support.** Install for your user with the new Windows installer, or run the portable zip from anywhere.
- **Rolling downloads.** Keep long shows a set number of episodes ahead (12 by default), grabbing the next episode as you watch and clearing older watched files automatically.
- **Airing now.** Browse everything airing this season, mark shows Not interested, and plan or download episodes straight from the page.
- **Update notices & macOS media keys.** Get notified when a new release is out, control playback with Mac media keys and Control Centre, and right-click shows to move episodes to the trash.

### Fixes & polish

More reliable episode folder routing, Rip quality tags in release tables, a nine-day This week calendar, and fixes for airing statuses and "On disk" badges.

## 2.2.0 · 2026-10-26

Manage sources through endpoint repos, act on episodes straight from a series page, and see what changed after every update.

- **Endpoint repos.** Add source repositories in Settings > Downloads, add custom endpoints by hand, and update source tokens in place.
- **Series page tools.** Download episodes, move files to the trash, and fix misidentified episode files right from a series page.
- **What's new & On hold.** Release notes open automatically after an update, and shows untouched for 60 days move to On hold beside Continue.

### Fixes & polish

Double-click to toggle fullscreen, episode runtimes on series pages, and fixes for numbered specials, OVAs, and remote watch counts.

## 2.1.0 · 2026-10-24

Built-in Downloads arrives in the native app, the legacy Electron shell is retired, and browsing and playback get a thorough round of polish.

- **Downloads page.** Search releases by show, subscribe to airing series, and watch active downloads right inside Anibeam.
- **Richer series pages.** Added IMDb scores, episode cubes (including missing and upcoming episodes with predicted air dates), a Dropped shelf, and season sorting.
- **Keyboard & Homebrew.** Move between cards with arrow keys (`Return` to open, `Space` to play), and install on macOS with Homebrew.

### Fixes & polish

Natural browser-style scrolling, sharper Retina posters, display sleep prevention during playback, better episode filename parsing, and fixes for seeking, watch thresholds, and seasonal tracker sync. The Electron app and scroll speed slider have been removed.

## 2.0.0 · 2026-10-13

Anibeam has been rebuilt from the ground up as a fast native app, with a slim sidebar, Home's Continue row and week ahead, a single-grid Library with genre filtering, and TVmaze fallback matching. Also fixed shows without a known episode count being marked complete on their latest episode.

## 1.0.0 · 2026-09-03

The first release of Anibeam, with MyAnimeList search by default, subfolder library scanning, and a 1080p default window.
