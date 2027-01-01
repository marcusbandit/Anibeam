# Anibeam

A local anime library: it scans folders, matches what it finds against AniList and Jikan, plays the files, and keeps trackers up to date. The native line splits the app into one core and one shell per platform; this glossary is the vocabulary both halves share.

## Language

### Architecture

**Core**:
The Rust crate that holds every rule: scanning, matching, trackers, franchise graph, playback rules, storage. There is one, and every shell uses it.
_Avoid_: backend, unified backend, engine

**Shell**:
A per-platform app that owns the window, the input and the video surface, and nothing with a rule in it.
_Avoid_: frontend, client, renderer

**Bridge**:
The generated binding layer between the core and one shell. cxx-qt is the Linux bridge, uniffi the macOS one.
_Avoid_: binding layer, FFI layer, IPC

**Call**:
A request a shell sends to the core, expressed as plain data (an enum variant with fields), never a function reference, so the same call can travel in-process or over a socket.
_Avoid_: command, request, message, IPC channel

**Reply**:
What a call returns at once: the data asked for, or the id of the job it started.
_Avoid_: response, result, return value

**Event**:
A fact the core pushes to every subscribed shell. Events reach a shell through a subscription.
_Avoid_: push, notification, signal, callback

**Job**:
Long-running work started by a call that returns at once and reports through events until it finishes: a scan, a match sweep, a crawl.
_Avoid_: task, sweep, operation

**Catalog**:
The Fluent files under `i18n/` that hold every word a person reads, one folder per language, English the source. Code asks for a message by its ID through `tr`; no shell writes a word of its own.
_Avoid_: translations, strings file, locale files

**Message ID**:
The stable name of one message in the catalog, saying where it shows and what it says (`player-skip-intro`), never the English text.
_Avoid_: key, string key, label

### Playback

**Session**:
One run of a player over one file, from the open call to the close call. Ticks belong to a session, and the view and mark rules fire at most once per session.
_Avoid_: playback, play, run

**Tick**:
A playback position report from the player. The single input to the view, mark and completion rules.
_Avoid_: progress report, time-pos update, heartbeat

**View**:
The outcome of the 30 second rule: enough forward playback happened that the episode counts as seen, recorded locally in view history.
_Avoid_: watched, seen, play

**Mark**:
The outcome of the 85 percent rule: the episode is reported as completed to a connected tracker.
_Avoid_: complete, progress update, sync

**On hold**:
A tracker list: AniList calls it Paused, MAL calls it On Hold. With the On hold switch on, which is the default, the core moves a Watching entry there once nothing has touched it for the set number of days, 60 unless changed. A touch is any change either tracker dates, or a play here. An episode past the entry's progress coming out starts the count again, and an entry waiting for its next episode never moves. The check runs after each tracker refresh: at launch, on Sync, on a new connection, and when the switch goes on. Each entry is read live from its tracker just before it moves. A view of the series here, or a mark, puts the entry back on Watching. The desktop runs all of this and the phone none of it. Home shows the series on hold after Continue, in the same row, whenever Continue leaves room there, and a card on hold says so in a tag.
_Avoid_: paused, idle, stale, backlog

**Local list**:
The list status and score kept on this device for a series no connected tracker carries: someone with no account, a show matched to a tracker whose account is not connected, a TVmaze show, an unmatched folder. The status menu and the score picker write it at once with no job; a card shows it wherever no tracker entry says otherwise, and a tracker's entry always wins. Export carries it as `series[].list`. Nothing in it leaves the device until the person confirms moving it to a tracker: once a tracker connects and its list is read, a sheet shows each show it would change, this computer's side beside the tracker's, and Move sends them; Not now leaves a pointer under Settings, Accounts. The rows stay after a move, and the tracker's entry wins from then on.
_Avoid_: offline list, guest list

**Rewatch**:
Watching a completed show again. AniList keeps a rewatch under way as the Repeating list; MAL keeps it as a flag on Watching. The rewatch count goes up one when a rewatch finishes: a mark completes a Repeating entry, or the last episode of a completed show is marked after its first episode was watched to the end here since the list last changed. A film counts when its list has stood still for twelve hours. Playing only the last episode again is not a rewatch, and the status menu never counts one. Playing an episode of a completed show brings a card down over the picture that asks whether it is a rewatch: pressing it puts the show on Rewatching with the episodes before that one counted as seen again, on every connected tracker or on the local list, which keeps where the rewatch began. While it is under way only what the rewatch has reached reads as watched, Continue goes on from there, and Stop rewatching puts the show back on Completed without counting it. Home holds a show on Rewatching in Continue, and a completed one while it is played again here: an episode finished here before, or any episode played over an hour after its list entry last changed, within the week, until the last episode is finished again.
_Avoid_: repeat, rerun

**List dates**:
The start and finish dates on a tracker's list entry. A write fills one in when the list has none, dated the UTC day: the start when the entry goes onto Watching or its first episode is marked, the finish when it goes onto Completed. A date already there is never moved.
_Avoid_: watch dates, history dates

**List notes**:
Free text on a tracker's list entry: AniList's notes, MAL's comments, at most 2000 characters. Written from the series page to every connected tracker, read back with each list refresh. Not the schedule notes, which are about a season's dates.
_Avoid_: comments, schedule notes

**Schedule agent**:
The coding agent on this computer that looks a show's episode dates up from the Episodes and dates sheet (#419): Claude Code today, run as a live session over its own stream protocol in an empty folder with only web search and web fetch, safe mode and nothing saved. It gets the show and the dates the library has, says what it does as it goes, and answers in lines the schedule parser reads; the answer lands in the sheet's paste box, so the tiles preview it and nothing is kept until Save. Found on the machine, never shipped; with none, the sheet only says what one would do. ACP, and Codex through it, comes next.
_Avoid_: AI, assistant, bot

**Resume point**:
The position playback restarts from the next time an episode opens. Not recorded for a session the player never reported on.
_Avoid_: position, progress, bookmark

**Completion**:
The outcome of the end rule: the episode played into its known outro, or past 85 percent when none is known, or the position reached the last 30 seconds or the end of the file, so the resume point is cleared and the episode is recorded as completed. A film plays into its credits chapter, whatever its length, or past 90 percent when its file names none.
_Avoid_: finished, done, watched to the end

**Profile**:
One person's own progress on a computer they share over the tailnet: their history, resume points and tracker accounts. A profile is the Tailscale user a device belongs to, so nobody signs in. The first profile is the person the computer belongs to. On a computer tagged in the tailnet that person is picked in Settings, Advanced; until then, and while Tailscale cannot say whose the computer is, a device has no profile (#1830). The library and the metadata are everyone's.
_Avoid_: account, user, login

**Watch log**:
Every finish of an episode, each with its own time and where it came from: played here, set by hand, or imported. A completion records the latest finish for the series page and the cards, and adds one more to the log. Stats reads the log and leaves out what was set by hand. History from before the log came in as one finish per episode.
_Avoid_: watch history, play log, finishes table

**Skip window**:
A span of an episode the player offers to jump over, an intro or an outro, taken from the file's chapters first and from AniSkip otherwise.
_Avoid_: skip times, OP/ED range, chapter

**Track choice**:
The audio and subtitle track a series remembers from the user's last pick in the player, applied to every later file of that series. Off is a choice too.
_Avoid_: preferred track, track preference, aid/sid

**Subtitle defaults**:
The one global set of subtitle options every session starts from, each one an mpv option. There is no per-file or per-series style.
_Avoid_: subtitle style, style record, sub settings

### Library

**Source**:
A folder the core scans. Every series lives under exactly one source. A source whose path is missing is unavailable, not gone: it stays in the library and its series attach again when the path returns.
_Avoid_: folder source, root, watch folder, library folder

**Series**:
One entry in the library: a show, which is a folder, or a film, which is a single file. The word covers films too, a wart inherited from the Electron line.
_Avoid_: show, title, entry, anime, media

**Match**:
The link from a series to one provider record: AniList (carrying the MAL id when known), MAL alone, TVmaze, which holds the series AniList has no entry for, western animation and live-action television, or TMDB, which holds the films and the series TVmaze lacks. A TMDB match is made by hand only: a search, a themoviedb.org link, or an IMDb link TVmaze has nothing behind. It needs a build that carries TMDB's key; without one, a TMDB match an import brings is kept with nothing behind it. A series has at most one match. The auto-match tries the providers in the user's provider order, AniList then TVmaze by default, and keeps the first that matches. A match the user applied or imported is confirmed, and the auto-match sweep never replaces it. A match the user cleared keeps the auto-match off the series until they pick one, whatever matcher version comes later. A TVmaze match carries no tracker ids, so it is never marked or synced.
_Avoid_: mapping, source mapping, metadata link

**Episode details**:
What ani.zip adds to an AniList match, asked by AniList id beside the match: each episode's title, synopsis, still, runtime and air date, the show's artwork, and the MAL id when AniList has none. Its title wins over AniList's streaming title, which wins over Jikan's; a placeholder such as "Episode 5" never wins. A still is the episode's picture, a clear logo the show's name drawn as a transparent image. The clear logo the series page draws is fanart.tv's when it has one, else ani.zip's, else one from TheTVDB's own pages, each picked by the logo language. A season ani.zip has not mapped yet takes them from TVmaze instead, found through the TheTVDB id ani.zip gives a nearby season of the franchise, and borrows the nearest season's logo; ani.zip still wins once it answers. An outage costs nothing: the last answer's rows stay.
_Avoid_: episode metadata, thumbnails

**Backdrop**:
The wide picture behind the Home hero and the series head: of the show's background from ani.zip (TheTVDB's fanart, usually 1920x1080) and its AniList banner, whichever are on disk, the one with more pixels across; a tie goes to the background. Only with neither do the shells draw the poster blurred in its place. The backgrounds of the series Continue may show are fetched up front and kept; any other series' is fetched when its page opens.
_Avoid_: hero image, wallpaper

**Provider order**:
The order the auto-match tries the match providers in, and the one the match panel offers first. Every match provider appears in it exactly once; it reorders them and never switches one off.
_Avoid_: provider priority, fallback list

**Missing**:
A series whose path is gone while its source is available. It keeps its match, its flags and its history, leaves every list but the Metadata table, and attaches again when the path returns. An import creates a missing series for a path it cannot find. A series whose folder or film file got a new name is not missing: it goes on at the new path when all its files are there, unchanged.
_Avoid_: orphaned, stale, deleted, dead

**Forget**:
Removing a missing series with everything it holds. The only way a series leaves the library other than its source being removed.
_Avoid_: delete, purge, remove series

**Export**:
The JSON file that carries a library out of one Anibeam and into another. A library export holds sources and series with their matches; a full export adds private data. The same file is the native app's backup.
_Avoid_: backup, dump, migration file

**Private data**:
What the full export adds: tracker accounts and their tokens, API keys, history, preferences.
_Avoid_: secrets, credentials, settings

**Usage log**:
Counts of what this Anibeam was used for, per UTC day: each call by name, each page by its id, each error by its kind. Kept on the machine in `usage.json` for 90 days, nothing personal in it, and sent only when the owner presses send, once, with a fresh random id.
_Avoid_: telemetry, analytics, tracking

**Dev endpoint**:
The project's own Worker at `dev.anibeam.app` (`relay/dev/`), endpoints only. Apps post usage log sends to it; every other route is for the owner and needs the read token.
_Avoid_: telemetry server, analytics backend, collector

**Import**:
The job that merges an export into the library. The file wins for matches, flags, accounts and preferences; the newer timestamp wins for history; nothing is deleted.
_Avoid_: restore, load, sync

**Reading**:
What the core takes a file to be: an episode with its number and season, or an extra (an opening, ending, preview, special or other) with its index. The scan reads it from the file's name, then from the series' own record, where a run of specials or OVAs reads its numbered specials as its episodes, then from any quick fix.
_Avoid_: classification, label, parse

**Quick fix**:
The user saying what a file's reading should be when its name read wrong. It is stored by the file's path, so it outlives every scan, and the file's history follows it to its new key. The series page offers one by itself when it sees a likely misreading, and applying one can file it as a GitHub issue, triaged first by Claude Code or Codex when one is installed.
_Avoid_: override, correction, remap, manual match

**Airing now**:
Every show AniList has on air, not only the library's, read whole from AniList and kept apart from the library's own tables, so a show only browsed never reaches the franchise graph or the image fill. Its other pick is the next season by name. Along the top sits Out now, the episodes out in the last 24 hours, newest first.
_Avoid_: seasonal, schedule, calendar, discover

**Not interested**:
The user saying one AniList entry should stay off Airing now. It covers that entry and nothing related to it, so the next season of the same show is a new entry and appears again. Settings, Library lists every one with a way back.
_Avoid_: hidden, ignored, blocked, dismissed

**Recommended**:
The shows ranked for the user from their own list, best first: Home's Recommended for you row and its See all page. A show is in it while the user has yet to watch it, which is on no list, on Planning, or on Watching or On hold with a first episode or two seen. All holds every such show; In library only those the library has files for; On list only those on one of the user's lists, whether the library has them or not. Not interested keeps a show off it too. The ranking is learnt again after every tracker refresh, from a cache of AniList reads that stays apart from the library's tables, the way Airing now's does.
_Avoid_: suggestions, picks, discover, for you feed

**Forecast**:
The percentage on a recommended show: the share of the user's rated shows it is predicted to beat. 84% means the predicted score sits above 84% of what they rated.
_Avoid_: match, match score, compatibility, rating

**Hidden tag**:
A tag AniList marks as a spoiler. It counts toward the ranking like any other, and nothing names it: the app only says how many the user loves are behind a show, as "A hidden tag you love".
_Avoid_: spoiler tag (in the interface), secret tag

**Show page**:
The page for one AniList show the library does not have: what the core holds for it, the user's list entry, and Get episodes. Once files for the show land in the library it becomes that series' page.
_Avoid_: external series page, ghost page, AniList page

**Main line**:
A franchise's run of sequels the series being read is in, in watch order: its seasons. The series page draws them in one row on their banners, and every other entry of the franchise, a side story, a film, a spin-off, the manga it came from, as a relation that hangs off the nearest season.
_Avoid_: timeline, spine, watch order list

**Episode out**:
The moment an episode of a show on the Watching list airs, said once by the core from the schedule it keeps, with no polling. The desktop shows it as a notification unless Settings turned that off.
_Avoid_: new episode alert, release notification, reminder

**Stats**:
A year of watching added up from the watch log: hours, episodes and series finished by month, the top genres, studios and seasons. The recap is the one card for the year that saves as an image.
_Avoid_: analytics, insights, wrapped, report

**Planning list**:
The shows on the AniList Planning list, read off the same refresh as the watching list and shown as the second tab of Watching. Each says whether the library has it; Start watching moves one to Watching and plays its first episode.
_Avoid_: plan to watch list, backlog, queue

**Pick**:
A card chosen on a page that acts on several at once: Library and Airing now. Ctrl+click, a held press or Ctrl+Space picks one; Shift picks a run of them. A bar at the foot acts on every pick in one go, and the activity log says it once.
_Avoid_: select, selection, checked, bulk

### Look

**Token**:
One named value the shell styles from. Every colour, size, radius and spacing in the shell is a token; nothing is set inline.
_Avoid_: variable, style constant, CSS var

**Terminal palette**:
The sixteen ANSI colours plus foreground and background the user's terminal draws with, read from the terminal's own config. It is what the system colour source means by "the user's colours".
_Avoid_: neofetch colours, system colours, Xresources, scheme.json

**Colour source**:
Where the colour tokens come from: the system, meaning the terminal palette and, failing that, the portal's scheme and accent, or a theme.
_Avoid_: override, provider, colour mode

**Theme**:
A named palette file that fills the colour tokens, shipped with the app or dropped into the user's config directory. Two themes are chosen at a time, one per mode.
_Avoid_: skin, colour scheme, style, look

**Mode**:
Dark or light. The setting adds system, which resolves to one of the two.
_Avoid_: scheme, appearance, variant, colour-scheme

**Accent**:
The one colour that marks attention: selection, focus, the active item, progress.
_Avoid_: highlight, primary, brand colour

**Density**:
The spacing setting: compact, normal or comfortable. It scales spacing, control heights and radii, never type or poster size.
_Avoid_: scale, zoom, compact mode

### Downloads

**Release**:
One entry a search endpoint returns: a title, a link (a magnet or a `.torrent` URL) and whatever the feed carries beside them. A count the feed did not carry is unknown, never nought.
_Avoid_: torrent (that is what it becomes once added), result, item, entry

**Release facts**:
What the core reads off a release's title beside the feed's fields: the episode (and season), whether it is a batch, the release group, the resolution, the size in bytes, and whether the library series the search names already has that episode (On disk). A file whose torrent the core has seen (its file origin, recorded from the torrent client after a scan brings files in or when the Downloads page reads the client) is on disk only for that torrent, matched by the magnet's hash or by the torrent's name; a file with no origin is matched by its name. A title the core cannot read gets no episode, never episode 1. The date each release was posted, and a torznab feed's counts, come from the core's own read of the feed the search used, after the search answers.
_Avoid_: metadata, parsed info

**Pasted magnet**:
A magnet link put straight into Downloads, pasted or typed into the search field or opened from the desktop's magnet handler. It searches nothing: its name (the `dn`) is read as a release title, the shows it matches are offered (the library's first, then AniList's, the best match picked) beside Film, and it downloads into the one picked. Once the torrent client knows its files, one with no video anywhere in it is said to be nothing Anibeam plays and moves to the person's Downloads folder, when the client keeps its files on this machine.
_Avoid_: magnet search, quick add

**Repo link**:
An `anibeam://add-repo?url=<percent-encoded address>` link, written the way Mihon's extension repo links are, that a guide site hands out to add an endpoint repo in one tap. It only asks: the app shows the list's host and its address, and adds it the way its Settings field does only once the person says Add, so a web page never adds a list on its own. A link with no address, one whose address cannot be read, or one not on https adds nothing and says why (#1406).
_Avoid_: install link, one-click add

**Endpoint**:
One site a search goes to, from an endpoint repo or added by hand, read through one of the core's endpoint kinds: an RSS search built from a site's address with a category and a filter, any RSS search URL, a torznab feed or a JSON feed. They sit in an order; a search that finds nothing on one falls through to the next.
_Avoid_: tracker site, indexer, source

**Search state**:
What the Downloads page holds while a search is up: the endpoint, the query and the releases, plus the groups and the best fit the last step returned, and a trail of earlier states for Back. The core keeps none of it; every step sends the whole state back.
_Avoid_: session, result set, context

**Group**:
A token, or a few tokens with one membership, that split the releases: a release group, a resolution, a codec. Picking one is a step.
_Avoid_: facet, filter, tag

**Step**:
One narrowing of the search state: a group's tokens, a term to keep, a term to drop, or the best fit. A step that would change nothing says why and leaves the state as it is. Back is the page's own, popping the trail.
_Avoid_: refine, filter, apply

**Best fit**:
The step that pins the profile of the best release on offer (its group, resolution, source and audio) by the core's ranking: trusted groups first, then size, source, resolution, subtitles and audio.
_Avoid_: auto-pick, recommended

**Subscription**:
An RSS feed and an auto-download rule registered in the torrent client under one name, so every new release that matches lands under that name's folder. The core registers and removes them in the client itself.
_Avoid_: rule, feed, watch

**Episode watch**:
What the core adds to a subscription whose folder is a library show (#215): a one-shot timer for the episode that airs next, and for one that aired in the last three days and is not here. A little after it airs the core asks the torrent client to read the show's feed now; it looks again six hours and a day on, reading only the library and asking the feed again when the episode is still missing; three days on it says once in the activity log that the episode has not turned up, and the subscription goes on looking. The followed shows are kept from the last read of the client's rules, so the timers are set at launch without reaching the client, and a feed is only ever asked through a client already running.
_Avoid_: poll, auto-download, follow job

**Wire query**:
The query an endpoint itself was last asked. On a generic RSS endpoint (a site reached through a search proxy) the core narrows a search on its own side, so the page's query can hold words the endpoint never saw, and a feed built from them finds nothing. Subscribing hands the core the wire query too: the subscription's feed reads that, and the narrowing words go into the rule's own filters (its "keeps" and "drops"). A feed found empty later can be repaired the same way: its search shortened from the end until the endpoint answers, the dropped words kept in the rule.
_Avoid_: base query, raw query

**Complete subscription**:
A subscription whose show has finished airing (or was cancelled) with every episode from 1 to the total on disk, counted by distinct episode number so a v2 beside its v1 counts once. Nothing more will come, so the subscription has nothing left to do: the rail counts these in red and the page offers to unsubscribe from all of them at once. A film is complete once its file is there. An estimated or unknown total is never complete.
_Avoid_: finished, done, stale

**Unsubscribe**:
Taking a subscription away: its feed and its download rule always leave the torrent client; ticked, its torrents go too, and ticked again its files go to the trash (which takes the torrents along). Three answers, never more: the rule; the rule and the torrents; the rule, the torrents and the files. Files are never deleted for good, only moved to the trash on their own drive.
_Avoid_: remove RSS, delete subscription

**Downloaded show**:
Every torrent the client holds for one folder, as one entry: the series that folder fills when the library has it, else the folder by name. Its state is what the client is doing with the torrents: downloading, seeding, done, stopped, or files missing (the torrents point at a folder that is not there). Removing it takes the torrents, and ticked, the files to the trash; a subscription it has stays.
_Avoid_: group, torrent list

**Save folder**:
Where a show that is not in the library yet downloads to: a folder of its own under it. The first that has one wins: a folder picked in Settings, then, for the managed torrent client, the first library folder still on disk (#1005), then the save folder in an anirss config, then the client's own default, or for the managed client the folder Anibeam gives it when that default is missing. For the managed client the anirss config's folder counts only while it is on this machine, and a new show waits for the drive when every library folder is out and one scanned on this machine is gone from the disk (#1193). A show already in the library downloads into its own folder instead. The user's own client never gets the library folder.
_Avoid_: save base, download folder

**Show link**:
How a subscription or a torrent finds its library series: by the save folder's exact path, else its last component, else that component with case and punctuation dropped. A client can name the library's folder under another mount, and a rule can spell its folder a little differently.
_Avoid_: match (that is the metadata match), mapping

**Transfer**:
A torrent as the torrent client reports it: its state, progress and speed. The one thing in the app that is polled, and only while the Downloads page is up: every two seconds while one is moving, every fifteen while none is.
_Avoid_: download, job, task

**anirss config**:
A `~/.config/anirss/config.toml` left from a setup that ran anirss, the search program Anibeam once bundled. The core reads it when one is there, for the save folder, the best-fit preferences and the qBittorrent address, and never writes it. A `--root` run reads `<root>/state/home/.config/anirss/config.toml` instead. Endpoints written only into it are not read; they come in through an endpoint repo or by hand. Anibeam no longer ships, fetches, starts or talks to anirss.
_Avoid_: search helper, sidecar, engine

**Torrent client**:
The program that holds the torrents and the subscriptions: qBittorrent today. The core reaches it directly for everything: adding torrents and rules, the transfers, and stopping, starting and removing one.
_Avoid_: downloader, qBittorrent (as the general word), client

### Frame

**Frame**:
The parts of the window every page shares: the rail, the page area and the status strip. The player is the one page that takes the whole window.
_Avoid_: chrome, layout, main window

**Rail**:
The column at the window's left edge that lists the pages (Home and Library large, then Feed, Watching, Metadata, Downloads and Settings as glyphs) and carries the title language switch and the version.
_Avoid_: sidebar, nav, tab bar

**Status strip**:
The bar in the bottom left corner of every page but the player: a running job's phase and the unseen errors. Clicking it opens the activity panel, and clicking it again closes it.
_Avoid_: status bar, footer, toast

**Activity panel**:
What happened, per show and day, in a panel that rises from the status strip: episodes watched, lists, ratings, downloads and problems.

**Activity log**:
The event stream at Info and above, the panel's Log tab when developer options are on. The core writes every line; the shell filters, groups and shows them.
_Avoid_: console, log panel, notification centre

**Unseen errors**:
Error events that arrived since the activity panel was last open, counted on the status strip. Opening the panel clears the count, and it starts at zero on every launch.
_Avoid_: badge, unread, error count

**Inline confirm**:
The guard on a destructive action: the row's controls give way to a line naming the consequence, a red confirm button and Keep. There is no modal dialog.
_Avoid_: confirm dialog, modal, alert

**Patch notes**:
An app's curated `CHANGELOG.md`, newest version first: a short, natural intro saying what we're happy to bring to the app, a concise list of highlights, an optional Heads up, and a 1-2 line Fixes & polish roundup. The desktop and the phone keep their own, since each has its own version, and each build carries its own copy. Curated before shipping rather than dumped PR by PR; GitHub Releases holds the full PR list.
_Avoid_: release notes (the GitHub page), changelog entry, commit log

**First run**:
The walkthrough a fresh desktop install opens with instead of an empty library: what Anibeam is, the anime folder (or a new Anime folder in the videos folder), the tracker, how Downloads works, and what is left for later. Every step can be skipped. It shows once; an install that was already in use never sees it, and Settings, About runs it again.
_Avoid_: onboarding wizard, tour, setup assistant

**What's new**:
The sheet that shows the patch notes. It opens by itself once after an update, with a line at the version the install came from; the rail's version, Settings and More open it again. Closing it marks the notes read.
_Avoid_: changelog dialog, update popup, splash

### Devices

**Tailnet host**:
The core serving its library, downloads and episodes to the person's other devices on Tailscale while Share over Tailscale is on. While it does not know who the computer belongs to, a device reads the library and its files and gets nothing that changes something or shows a person's own records (#1830).
_Avoid_: server, sync server

**Host service**:
The tailnet host run without a window: `anibeam-cli serve`, or the user service the Host switch in Settings, Connections starts so the host keeps answering after logout and restarts. When the window opens on the same computer the service hands it the library, and takes it back when the window closes.
_Avoid_: daemon, background server

**Trusted device**:
A device the tailnet host answers. Every device on the tailnet is trusted until the person switches it off in Settings, Advanced; nothing off the tailnet is.
_Avoid_: allowed device, whitelisted device

**Device key**:
The key pair each Anibeam makes once and keeps with its secrets. The tailnet host says its public key in its hello; a phone or another Anibeam signs each request to it with its own.
_Avoid_: token, password, certificate

**Proof**:
The signature a request carries of the device key that sent it, good for that one request to that one host, around the time it was made, once. A request whose proof does not check out is refused wherever it comes from.
_Avoid_: auth header, token

**Paired device**:
A device whose device key the host keeps. Its requests are answered on any network the host listens on, unless the person switched it off on the tailnet.
_Avoid_: linked device, registered device

**Pairing**:
How a device becomes a paired device: it asks the host, both show the same pairing code, and the person taps Trust on both. Either side refusing, the device going away after its Trust, or two minutes passing, ends it, and the device may still refuse after its Trust. The host needs a window open to show the code, so the headless service refuses at once. One device pairs at a time, and after a pairing that did not end paired the next waits, longer each time in a row (#557).
_Avoid_: linking, registration, handshake

**Home network sharing**:
The tailnet host also listening on the computer's private home network addresses, skipping the container, VM and VPN adapters it knows, while Share on home network is on (#558). A device there that is not a paired device reaches only the hello and pairing; once paired, its signed requests are answered as on the tailnet, as the same person and only while it is switched on there, but for downloads and trackers, which stay on the tailnet. A device paired there that the tailnet never named is the owner's. Off by default, and per machine.
_Avoid_: LAN mode, local sharing, Wi-Fi sharing

**Ticket**:
A short-lived token a paired device off the tailnet asks the host for, so its video player can fetch one episode file without signing each request. It works only from the address that asked, only for that file's routes, lapses after an hour unused once the episode is closed, or a day in all, and ends when the device is unpaired or switched off.
_Avoid_: session token, stream key, link

**Pairing code**:
The six digits both sides show during a pairing, made from both device keys and a random number from each side. The asking device commits to its number before it hears the host's, so a device in the middle cannot choose its way to a match.
_Avoid_: PIN, passcode, verification code

**Host library**:
Another Anibeam's library as this device last read it from that tailnet host's snapshot, laid over this device's own: a series both hold is one card, an episode both hold is one row, and what only the host holds plays from the host directly. Nothing of it goes into this device's tables; it is read when the core starts and when a library page opens, never on a timer.
_Avoid_: remote library, shared library, synced library

**Place**:
One device that holds files of an episode, or of some of a series' episodes: this device, or a named host. Cards and episode rows carry their places while a host library is read, and none otherwise.
_Avoid_: source, origin, copy

**Location**:
The list of places an episode or a series lives in: this device, a host, or several.
_Avoid_: storage, where-stored

**Location tag**:
The tag a card or an episode row shows for its location once a host holds some of it ("On desk", "Also on desk"). Something on this device alone shows none. Never called a mark, which is the tracker's 85 percent rule.
_Avoid_: location mark, badge, pin

**Target**:
Where a download or a subscription goes: this device, or a host by name. Downloads hold an ordered list of targets and the first one decides; an empty list is this device, as on a device with no host. Picked once on the Downloads page and kept.
_Avoid_: destination, download location, save to

**Send to host**:
Moving an episode's history and progress from this device to a host, and its file too when the person leaves Copy the file on. The file goes straight from this device to the host over the tailnet, never through anibeam.app or a relay; this device keeps its own copy and rows.
_Avoid_: upload, move, sync, transfer

### Watch together

**Room**:
Up to 10 people watching the same episode at once, each playing their own copy. A room holds the episode's identity, the play state and who is in it, never video or where to get it. It has a 6 character code, and its host moves it to the next episode.
_Avoid_: party, session, lobby, watch party

**Relay**:
The server rooms live on: it hands out codes, passes the play state between members and serves the join page a room link opens. `anibeam-relay` is the native one, for self-hosting and tests; the Cloudflare Worker is the one the app uses by default.
_Avoid_: room server, sync server, backend

**Offset**:
How far one person's file is from the host's, in seconds, so the same moment plays at the same time: local position is the room's position plus the offset. Kept per file, and suggested from the openings when both are known.
_Avoid_: delay, drift, sync offset

**Control**:
Who may play, pause and seek for the whole room: everyone, or only the host. The host chooses, a room starts with everyone, and the relay refuses anyone else's command while only the host controls it.
_Avoid_: permissions, lock, host mode

**Detach**:
A member's player leaving the room's play state for a while: its own play, pause and seek move only it, the room no longer corrects it, and the seek bar shows the room's place as a ghost. Re-sync takes it back to where the room is. A member who pauses or seeks while only the host controls the room detaches on its own.
_Avoid_: desync, free mode, solo, unsync

**Get media**:
What a room member without the episode presses to get it from the host. The host's app answers with the torrent its copy came from while its torrent client still seeds it, else the release's name, and the member downloads it through Downloads: the torrent itself, or the same release found on the member's own sources. The answer is sealed between the two apps, so a relay that only passes it on cannot read it; one that swapped the members' keys could (#982). Everyone in the room sees the download's progress, time left, speed and peers, and which way it comes: the host's torrent from its public swarm, the same release from the member's own sources, or the host's own seed, which lets in the room alone (#1637) and which the host turns on first (#2286). The status names only that way, never the torrent or an address.
_Avoid_: share, send file, sync download

### Route

**Parity checklist**:
The list of behaviours the Electron app has that the native shell must reproduce, in build order. It lives on its ticket and the spec lifts it.
_Avoid_: feature list, backlog, roadmap, scope

**Switch line**:
The first part of the parity checklist. When every item in it is green, the launcher entry points at the native binary and Electron stays installed beside it.
_Avoid_: MVP, daily-driver build, phase 2 exit

**Retire line**:
The rest of the parity checklist. When it is green too, Electron is deleted. That happened on 2026-10-19 (#70).
_Avoid_: full parity, phase 3 gate, the remainder

**App id**:
The one name a shell's window, its launcher entry, its icon and its bus name share, so the desktop can pair them. Each shell has its own. The Linux shell's is not Electron's, so the two stood side by side until the retire line.
_Avoid_: window class, WM_CLASS, desktop file id, bundle id

**Install**:
A build of the checkout put on a machine. Every install carries a version unique to the commit it came from, so a build is a version, never just a file.
_Avoid_: deploy, release build, dev build

### On screen

The words above are for the code and the docs. The app says these instead, so a person never needs the glossary:

| Here | On screen |
| --- | --- |
| Metadata page | Show info |
| Unmatched series | Not recognized |
| Missing | Folder not found |
| Forget | Remove |
| Endpoint | source |
| Endpoint repo | source list |
| Best fit | Best match |
| Rolling download | Rolling downloads |
| Sequential download | Download in episode order |
| Tracker | your anime lists, or AniList and MyAnimeList by name |
| Managed torrent client | Built-in, Built-in client |
