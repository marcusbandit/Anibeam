//! What an Anibeam host serves over a tailnet, and what the phone app reads.
//!
//! The desktop app, with "Share over Tailscale" on, listens on its Tailscale
//! addresses only. Every device on the tailnet is answered unless the person
//! switched it off on the host, and a switched-off device gets `403` with
//! `{"error": ...}` on every route; nothing off the tailnet is answered. Nothing a
//! client sends changes the library itself: the routes are `GET`s, apart from
//! the playback calls below, which keep watch history. Two documents and one
//! kind of file:
//!
//! - [`HELLO`]: who answers ([`Hello`]), and whose progress it answers the
//!   asking device with ([`Hello::profile`]). Cheap; a client uses it to tell
//!   "host is up" from "host is down".
//! - [`SNAPSHOT`]: everything a client keeps ([`Snapshot`]): the library, the
//!   subscriptions, the torrents. A client stores the last one it got and shows
//!   it while the host is away; the airing times in it stay true without the
//!   host, and the AniList ids let a client refresh them from AniList itself.
//! - [`poster_path`]: one series' poster, as the host cached it (jpeg, png or
//!   webp; the `Content-Type` says which). [`Series::poster`] changes whenever
//!   the image does, so it doubles as the client's cache key.
//!
//! A host that lists [`FEATURE_STREAM`] in [`Hello::features`] also serves its
//! episodes, so a client plays them where it is:
//!
//! - [`file_path`]: the file as it is, honouring a `Range`, for a player that
//!   seeks by byte. [`sidecar_path`] is one of its external subtitle files.
//! - [`probe_path`]: what is in the file ([`Probe`]), for the client to pick
//!   between the file and a conversion.
//! - [`hls_path`], with [`FEATURE_CONVERT`]: the file converted as it plays to
//!   8-bit H.264 and stereo AAC at a height the client picks, as HLS. The host
//!   converts only the part being watched, so a seek costs a few seconds.
//! - [`CALL`]: `POST` one playback call of the core's contract as JSON, and
//!   read its reply. Only the calls a player makes pass, and the two for Not
//!   interested ([`PLAYER_CALLS`]), so an episode watched on the client keeps
//!   its place, its history and its tracker progress on the host, as if it had
//!   played there, and a show marked not interested is hidden on both.
//!
//! A host that lists [`FEATURE_DOWNLOADS`] also takes [`DOWNLOAD_CALLS`] on
//! [`CALL`], from the owner's own devices only: a release picked on the phone
//! downloads on the host, into its library, as its own Downloads page would
//! put it there. The reply comes once the host's job is done, so it says
//! whether the torrents went in.
//!
//! A host that lists [`FEATURE_EDITS`] also takes [`EDIT_CALLS`] on [`CALL`], from the
//! owner's own devices only (#1979): a show's page, its match, quick fixes, notes, hiding,
//! rewatch and deletes, in the host's own ids, as if its own window had made them. A call
//! that would start a job answers once the job has ended, so the device that sent it hears
//! how it went. A call that names a show the host itself only reads from another device is
//! refused: nothing is handed on twice.
//!
//! A host that lists [`FEATURE_PICTURES`] also answers [`picture_path`], to the owner's own
//! devices only (#2008): the pictures that page names, by the names of their files.
//!
//! A host that lists [`FEATURE_TRACKERS`] also takes [`TRACKER_CALLS`] on
//! [`CALL`], from every device, each for the person it belongs to
//! ([`Hello::profile`]): a device hands over a tracker sign-in it made itself
//! (`HandOverTracker`), reads and signs out of that person's accounts, and
//! sets their progress, score and list status, which land on their own lists
//! and never on the owner's.
//!
//! A host that does not know whose computer it is does not list that, and refuses every
//! [`CALL`] with a sentence that says why and an error under the code [`UNDECIDED`]
//! (#1830). It took nothing, so a device sends what must not be lost again later.
//!
//! A host that lists [`FEATURE_PEERS`] answers [`PEERS`]: the other Anibeams
//! it sees on the tailnet ([`Peers`]), for a phone, which cannot list tailnet
//! devices itself.
//!
//! A host that lists [`FEATURE_HISTORY`] answers [`HISTORY`]: its watch
//! history, resume points and matches as an `anibeam-export` document (the
//! desktop's own export format, without sources, accounts, fixes or
//! preferences), for another Anibeam computer of the same person to merge with
//! its own. It is listed to, and answered for, only the devices the tailnet
//! says are the owner's.
//!
//! A host that lists [`FEATURE_PROOF`] says its key in [`Hello::key`], and a
//! client may sign each request with its own key ([`proof`], with the `proof`
//! feature): a request whose proof does not check out is refused, and one from
//! a key the host paired with is known to be that device.
//!
//! A host shared on the home network (#558) also listens on this machine's
//! private LAN addresses. A device there that is not paired reaches only
//! [`HELLO`] and the pairing routes: its hello says [`Hello::limited`] and
//! lists only [`FEATURE_PROOF`] and [`FEATURE_PAIR`]. A paired device signs
//! its hello there too, and is then answered as on the tailnet. Since a video
//! player cannot sign each range request, a device off the tailnet asks for a
//! [`Ticket`] for one file at [`tickets_query`] when its hello says
//! [`Hello::tickets`], and plays that file's routes under [`ticket_base`].
//! The connection there is not encrypted, so a signed request also names the
//! address it was sent to and the hash of its body ([`proof`]), the hello signs
//! the host's clock when asked at [`hello_query`], and [`DOWNLOAD_CALLS`] and
//! [`TRACKER_CALLS`], which can carry keys and tokens, are neither offered nor
//! taken.
//!
//! A host that lists [`FEATURE_LIBRARY`] answers [`LIBRARY`] (#1919): the library by
//! change, for a client that keeps the last one. Only what changed since the revision the
//! client names crosses, gzipped, and with `wait` the host holds an unchanged answer until
//! something changes. [`poster_path`] with `?w=` ([`poster_sized_path`]) answers the poster
//! scaled to that width; a host from before ignores the query.
//!
//! Times are Unix seconds. Every optional field may be absent or `null`, and a
//! client must ignore fields it does not know: [`API_VERSION`] only moves for a
//! change an old client would misread.

use serde::{Deserialize, Serialize};

/// Bumped only for a change an older client would misread.
pub const API_VERSION: u32 = 1;

mod library;
pub use library::*;

#[cfg(feature = "proof")]
pub mod pair;
#[cfg(feature = "proof")]
pub mod proof;
/// The port a host listens on unless told otherwise.
pub const DEFAULT_PORT: u16 = 8790;
/// `GET`: [`Hello`].
pub const HELLO: &str = "/api/v1/hello";
/// The [`HELLO`] request of a client that wants the host's clock signed
/// ([`Hello::seal`]): `nonce` is letters and digits, new each time.
pub fn hello_query(nonce: &str) -> String {
    format!("{HELLO}?nonce={nonce}")
}

/// `GET`: [`Snapshot`].
pub const SNAPSHOT: &str = "/api/v1/snapshot";
/// What [`Hello::app`] says, so a client knows it reached Anibeam and not
/// something else on the port.
pub const APP: &str = "anibeam";

/// `POST`: one playback call ([`PLAYER_CALLS`]) as the core's `Call` JSON.
/// The answer is the core's `Reply` JSON, or `{"error": ...}` with a status
/// that is not 200.
pub const CALL: &str = "/api/v1/call";
/// The [`CALL`] query key that names a call to count once (#1919): [`call_once_path`].
pub const ONCE: &str = "once";
/// In [`Hello::features`] when the host counts a call once by its [`ONCE`] id. A client
/// sends a call that only timed out again only to such a host: one from before takes it
/// again.
pub const FEATURE_ONCE: &str = "once";

/// [`CALL`] for a call that must count once however often it is sent: a close or a mark a
/// client may send again after an answer that never came. A host that took a call with
/// this id answers the next one with the core's `Ok` and does nothing, an open included, so
/// a close sent later as an open and a close counts once. A host from before reads past
/// the query and takes every call; a call without one is taken every time.
pub fn call_once_path(once: &str) -> String {
    format!("{CALL}?{ONCE}={once}")
}

/// The [`CALL`] query key that asks for a tracker call to be answered once its job has
/// ended (#1979), as [`EDIT_CALLS`] always are: [`call_path`]. A host from before reads
/// past it and answers with the job's id.
pub const END: &str = "end";

/// [`CALL`] with an id to count it once by ([`call_once_path`]), and asking with `end` for
/// the reply once the job it starts has ended ([`END`]).
pub fn call_path(once: Option<&str>, end: bool) -> String {
    let mut query = Vec::new();
    if let Some(once) = once {
        query.push(format!("{ONCE}={once}"));
    }
    if end {
        query.push(format!("{END}=1"));
    }
    if query.is_empty() {
        CALL.to_string()
    } else {
        format!("{CALL}?{}", query.join("&"))
    }
}

/// Whether `once` is an id a host keeps ([`call_once_path`]): 8 to 64 letters, digits and
/// dashes.
pub fn is_once(once: &str) -> bool {
    (8..=64).contains(&once.len()) && once.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
/// In [`Hello::features`] when the host serves its files and playback calls.
pub const FEATURE_STREAM: &str = "stream";
/// In [`Hello::features`] when the host can also convert ([`hls_path`]).
pub const FEATURE_CONVERT: &str = "convert";
/// In [`Hello::features`] when the host reads request proofs in the scheme
/// [`Hello::key`] is for. The scheme's version is the first word of each
/// proof, so a newer one adds a new feature beside this.
pub const FEATURE_PROOF: &str = "proof-v1";
/// `GET`: [`Peers`], with [`FEATURE_PEERS`].
pub const PEERS: &str = "/api/v1/peers";
/// In [`Hello::features`] when the host answers [`PEERS`].
pub const FEATURE_PEERS: &str = "peers";
/// `GET`: an `anibeam-export` document of the host's series and history, with
/// [`FEATURE_HISTORY`], to the owner's own devices only. Its shape is versioned by the
/// document's own `version`.
pub const HISTORY: &str = "/api/v1/history";
/// In [`Hello::features`] when the host answers [`HISTORY`].
pub const FEATURE_HISTORY: &str = "history";
/// In [`Hello::features`] when the host pairs with a device that asks, in the
/// scheme of [`pair`]. A new scheme gets a new word beside it.
pub const FEATURE_PAIR: &str = "pair-v1";
/// `POST`, signed: a device asks to pair. The query carries
/// `commit=<hex>` ([`pair::commit`]) and `name=<percent-encoded name>`; the
/// answer is [`PairStarted`]. Only one device pairs at a time: another one
/// gets `409`. After a pairing that did not end paired the next one waits,
/// and gets `429` until then.
pub const PAIR_START: &str = "/api/v1/pair/start";
/// The status [`PAIR_START`] answers while no window is open on the host to
/// show the code.
pub const PAIR_NO_WINDOW: u16 = 423;
/// `POST`, signed: the device's nonce, `nonce=<hex>`, which must match its
/// commit. The answer is [`PairStarted`] again, and from now on the host
/// shows the code.
pub const PAIR_REVEAL: &str = "/api/v1/pair/reveal";
/// How long a pairing waits for both sides, in seconds.
pub const PAIR_LASTS_SECS: u64 = 120;
/// How long after a pairing ended paired the host still says so to its device, in
/// seconds. Longer than a device waits on a request that went silent, so one that
/// lost the answer can ask again.
pub const PAIR_KEPT_SECS: u64 = 300;
/// `POST`, signed: the device's own answer, `host_nonce=<hex>&trust=1` (or
/// `0`). The host holds the request until its person answers too, or the
/// pairing runs out, and answers [`PairOutcome`]. A `0` after a `1` takes the
/// Trust back while the pairing waits, and so does hanging up; a device that
/// lost the answer asks again with the same nonce, for [`PAIR_KEPT_SECS`] after
/// the end.
pub const PAIR_ANSWER: &str = "/api/v1/pair/answer";
/// `POST`, signed by a paired device, `?file=<id>` required
/// ([`tickets_query`]): a [`Ticket`] for that file's routes, [`file_path`]
/// and everything under it.
pub const TICKETS: &str = "/api/v1/tickets";
/// What every path under a ticket starts with: `/t/<token>/api/v1/files/...`.
pub const TICKET_PREFIX: &str = "/t/";

/// The [`TICKETS`] request for a ticket to `file`.
pub fn tickets_query(file: u64) -> String {
    format!("{TICKETS}?file={file}")
}

/// The base the ticket's file routes are played under with ticket `token`:
/// a player puts [`file_path`] of the ticket's file and the rest after it.
pub fn ticket_base(token: &str) -> String {
    format!("{TICKET_PREFIX}{token}")
}

/// The `Call` variants [`CALL`] takes: the ones a player makes, and the two that keep
/// Not interested the same on a client as on the host.
pub const PLAYER_CALLS: &[&str] = &[
    "OpenPlayback",
    "ReportChapters",
    "Tick",
    "ClosePlayback",
    "MarkEpisode",
    "SetTrackChoice",
    "SetNotInterested",
    "ListNotInterested",
];
/// In [`Hello::features`] when the host takes [`DOWNLOAD_CALLS`].
pub const FEATURE_DOWNLOADS: &str = "downloads";
/// The `Call` variants [`CALL`] also takes with [`FEATURE_DOWNLOADS`], from the
/// owner's devices: the desktop's own download and subscribe.
pub const DOWNLOAD_CALLS: &[&str] = &[
    "DownloadReleasesWith",
    "DownloadMovie",
    "Subscribe",
    "ListTorrents",
];
/// In [`Hello::features`] beside [`FEATURE_DOWNLOADS`] when `ListTorrents` is among the
/// [`DOWNLOAD_CALLS`] the host takes (#1978): what its torrent client is doing, so a device
/// that sent it a download can show how far it is. The answer is the list itself.
pub const FEATURE_TORRENTS: &str = "download-progress";
/// In [`Hello::features`] beside [`FEATURE_DOWNLOADS`] when `DownloadMovie` is among the
/// [`DOWNLOAD_CALLS`] the host takes (#1779). A host from before it takes the other two
/// alone and refuses a film.
pub const FEATURE_FILMS: &str = "download-film";
/// `POST`: an [`Offer`] of one episode from another of the owner's devices (#1779),
/// with [`FEATURE_RECEIVE`]. The answer is [`Received`]: its history merged, or a
/// [`Received::token`] to `PUT` the file's bytes to at [`receive_path`].
pub const RECEIVE: &str = "/api/v1/receive";
/// In [`Hello::features`] when the host takes episodes sent to it at [`RECEIVE`]. Like
/// downloads, said only to the owner's devices, the only ones it takes them from.
pub const FEATURE_RECEIVE: &str = "receive";
/// In [`Hello::features`] when the host takes [`EDIT_CALLS`], said only to the owner's
/// devices, the only ones it takes them from.
pub const FEATURE_EDITS: &str = "edits";
/// The `Call` variants [`CALL`] also takes with [`FEATURE_EDITS`]: a show's page and
/// everything it changes, from the owner's devices (#1979). `SetProgress`, `SetScore` and
/// `SetListStatus` are among the [`TRACKER_CALLS`].
pub const EDIT_CALLS: &[&str] = &[
    "GetSeries",
    "GetSeriesPage",
    "GetFranchiseGraph",
    "ApplyMatch",
    "ClearMatch",
    "RefreshSeries",
    "RefreshAiring",
    "RescanSeries",
    "SetHidden",
    "SetSeriesLogo",
    "SetEpisodeCount",
    "SetScheduleNotes",
    "SetSeriesNotes",
    "StartRewatch",
    "StopRewatch",
    "FixFiles",
    "ReportFix",
    "DeleteEpisodes",
];
/// In [`Hello::features`] when the host takes [`TRACKER_CALLS`].
pub const FEATURE_TRACKERS: &str = "trackers";
/// The `Call` variants [`CALL`] also takes with [`FEATURE_TRACKERS`], from any
/// device, answered for the person the device belongs to.
pub const TRACKER_CALLS: &[&str] = &[
    "GetTrackers",
    "HandOverTracker",
    "DisconnectTracker",
    "SetProgress",
    "SetScore",
    "SetListStatus",
];
/// The heights a conversion comes in. A client asking for another gets the
/// nearest one below it.
pub const CONVERT_HEIGHTS: &[u32] = &[1080, 720, 480];

/// `GET` this for the poster of the series with this [`Series::id`].
pub fn poster_path(series_id: u64) -> String {
    format!("/api/v1/posters/{series_id}")
}

/// [`poster_path`] scaled down to `width` pixels where the host can (#1919). A host
/// rounds the width up to a step of its own, and sends a poster no wider than that as it
/// is; one older than this sends every poster as it is.
pub fn poster_sized_path(series_id: u64, width: u32) -> String {
    format!("/api/v1/posters/{series_id}?w={width}")
}

/// In [`Hello::features`] when the host answers [`picture_path`], said only to the owner's
/// devices, the only ones it answers.
pub const FEATURE_PICTURES: &str = "pictures";

/// `GET` this for a picture a show's page names, by its [`picture_name`].
pub fn picture_path(name: &str) -> String {
    format!("/api/v1/pictures/{name}")
}

/// The name of the picture at `path` on a host, on either kind of system: the hash of the
/// url an image came from, or of the video a frame was taken from. None for any other file,
/// so the name is safe to use as one.
pub fn picture_name(path: &str) -> Option<&str> {
    let name = path.rsplit(['/', '\\']).next()?;
    let (hash, ext) = name.split_once('.')?;
    let hex = hash
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let known = match hash.len() {
        64 => matches!(
            ext,
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "trim.png"
        ),
        16 => ext == "jpg",
        _ => false,
    };
    (hex && known).then_some(name)
}

/// `GET` the episode file with this [`Episode::file`], ranges honoured.
pub fn file_path(file: u64) -> String {
    format!("/api/v1/files/{file}")
}

/// `GET` the external subtitle file at this index of the file's sidecars, in
/// the order the playback session lists them.
pub fn sidecar_path(file: u64, index: usize) -> String {
    format!("/api/v1/files/{file}/sidecars/{index}")
}

/// `GET` the skip windows found so far for a session opened through [`CALL`],
/// as the core's `SkipWindow` JSON list. The host finds them after the
/// player reports its chapters, a few seconds into the episode.
pub fn skip_path(session: u64) -> String {
    format!("/api/v1/sessions/{session}/skip")
}

/// `GET` the text subtitle track at this index of [`Probe::subtitles`] as an ASS file,
/// for a client playing a conversion, which carries none. A bitmap track has none.
pub fn subtitle_path(file: u64, index: usize) -> String {
    format!("/api/v1/files/{file}/subtitles/{index}")
}

/// `GET`: [`Probe`] of the episode file.
pub fn probe_path(file: u64) -> String {
    format!("/api/v1/files/{file}/probe")
}

/// `GET` the HLS playlist of the file converted to `height` lines, with the
/// audio track `audio` (an index into [`Probe::audio`], or the file's default
/// when `None`). Subtitles stay out: a client that wants them loads the
/// file's own tracks from [`file_path`] or a sidecar. With `burn` set to a
/// [`Probe::subtitles`] index, that track is drawn into the picture instead,
/// styling and all, for a receiver that cannot draw it.
pub fn hls_path(file: u64, height: u32, audio: Option<usize>, burn: Option<usize>) -> String {
    let mut path = format!("/api/v1/files/{file}/hls/{height}/index.m3u8");
    let mut sep = '?';
    if let Some(a) = audio {
        path.push_str(&format!("{sep}audio={a}"));
        sep = '&';
    }
    if let Some(b) = burn {
        path.push_str(&format!("{sep}burn={b}"));
    }
    path
}

/// `GET` the HLS playlist of the file as it is, for a TV: every frame of its video and of the
/// audio track `audio` (an index into [`Probe::audio`], or the file's first when `None`)
/// untouched, and its text subtitles beside them, the one at index `subtitles` of
/// [`Probe::subtitles`] on. A host answers 415 for a file no TV plays as it is, and an older
/// one 404; either way there is [`hls_path`].
pub fn cast_path(file: u64, audio: Option<usize>, subtitles: Option<usize>) -> String {
    let mut path = format!("/api/v1/files/{file}/cast/index.m3u8");
    let mut sep = '?';
    if let Some(a) = audio {
        path.push_str(&format!("{sep}audio={a}"));
        sep = '&';
    }
    if let Some(s) = subtitles {
        path.push_str(&format!("{sep}subs={s}"));
    }
    path
}

/// Beside [`cast_path`]'s playlist, and beside [`hls_path`]'s: `GET` the picture at `?t=`
/// seconds as a JPEG.
pub const CAST_STILL: &str = "still.jpg";

/// The code of the error a host refuses a [`CALL`] with while it does not know whose
/// computer it is.
pub const UNDECIDED: &str = "undecided";

/// Seconds per piece of the playlist [`hls_path`] answers. Every piece starts
/// on a keyframe the host forces at its start.
pub const HLS_PIECE: f64 = 6.0;

/// The longest episode the host converts: a day. A probe that says more read
/// a broken header, and listing its pieces would run the host out of memory.
pub const HLS_LONGEST: f64 = 86_400.0;

/// A last piece of this long or less is folded into the one before it. The
/// probe's length runs a hair past the last frame's start, so a piece that
/// short holds no frame and ffmpeg never writes it.
pub const HLS_SLIVER: f64 = 0.1;

/// Whether an episode `duration` seconds long can be listed as pieces: a
/// finite, positive length of [`HLS_LONGEST`] at most. A probe that found no
/// duration reads as 0.
pub fn hls_converts(duration: f64) -> bool {
    duration.is_finite() && duration > 0.0 && duration <= HLS_LONGEST
}

/// How many pieces an episode `duration` seconds long comes in, one at least,
/// or None when [`hls_converts`] refuses the length.
pub fn hls_pieces(duration: f64) -> Option<u32> {
    if !hls_converts(duration) {
        return None;
    }
    Some(((duration - HLS_SLIVER) / HLS_PIECE).ceil().max(1.0) as u32)
}

/// The playlist [`hls_path`] answers for an episode `duration` seconds long:
/// every piece of the whole episode up front, so a player seeks it like a
/// file. Piece `n` is `seg<n>.ts` with `query` after it, so each piece asks
/// for the same conversion the playlist did. A computer casting a conversion
/// to a TV reads the pieces back out of this text. None when
/// [`hls_converts`] refuses the length.
pub fn hls_playlist(duration: f64, query: &str) -> Option<String> {
    let count = hls_pieces(duration)?;
    let mut out = String::from("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-PLAYLIST-TYPE:VOD\n");
    out.push_str(&format!(
        "#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-INDEPENDENT-SEGMENTS\n",
        HLS_PIECE.ceil() as u32
    ));
    for i in 0..count {
        // The last piece keeps a sliver past it, so the lengths add up.
        let len = if i + 1 == count {
            duration - f64::from(i) * HLS_PIECE
        } else {
            HLS_PIECE
        };
        out.push_str(&format!("#EXTINF:{len:.3},\nseg{i}.ts{query}\n"));
    }
    out.push_str("#EXT-X-ENDLIST\n");
    Some(out)
}

/// `PUT` the file of an [`Offer`] here, with the [`Received::token`] the host answered.
/// The token is good for one file, of exactly [`Offer::size`] bytes, put in order in
/// chunks. `DELETE` the same path to give up, and the host drops what it wrote.
pub fn receive_path(token: &str) -> String {
    format!("{RECEIVE}/{token}")
}

/// `POST /api/v1/receive`: one episode a device sends its host (#1779).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// An `anibeam-export` document, as JSON text, with the episode's series alone and
    /// the history of that episode alone, by the paths on the sending device.
    pub document: String,
    /// The library's own name for the series there, from its folders: which of the folders
    /// below is the show's, when the library read straight through one.
    #[serde(default)]
    pub name: String,
    /// The series' folder under its library folder there, `/` between folders
    /// (`Show/Season 2`): where a show the host does not hold goes here. A film's is the
    /// folder it has to itself in a Movies folder, or empty.
    #[serde(default)]
    pub folder: String,
    /// Whether the document's match is only the sending device's guess: the host places
    /// the file by it and keeps nothing of it.
    #[serde(default)]
    pub guessed: bool,
    /// Whether the series holds several seasons there, so its match is the first one's and
    /// not this episode's.
    #[serde(default)]
    pub spans: bool,
    /// The file's path under its series' folder there, `/` between folders: where it
    /// goes under the same series here. A film's is its file name.
    pub file: String,
    /// The episode's number and season there; an extra has no number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    #[serde(default)]
    pub extra: bool,
    /// The file's size in bytes, which the `PUT` must bring exactly; 0 without a copy.
    pub size: u64,
    /// Whether the file comes too. Without it only the history merges, which needs
    /// the series here already.
    pub copy: bool,
}

/// The answer to an [`Offer`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Received {
    /// Where to `PUT` the file ([`receive_path`]); absent when none is wanted: no copy
    /// was asked for, or the host has the same file already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// The history rows the host took, once it merged them: at the offer when no file
    /// comes, in the answer to the `PUT` when one does.
    #[serde(default)]
    pub merged: u64,
    /// Set when the host had the same file, so nothing was copied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub had: bool,
}

/// The query of a [`PAIR_START`] request.
pub fn pair_start_query(commit: &str, name: &str) -> String {
    format!("{PAIR_START}?commit={commit}&name={}", encode(name))
}

/// The query of a [`PAIR_REVEAL`] request.
pub fn pair_reveal_query(nonce: &str) -> String {
    format!("{PAIR_REVEAL}?nonce={nonce}")
}

/// The query of a [`PAIR_ANSWER`] request.
pub fn pair_answer_query(host_nonce: &str, trust: bool) -> String {
    format!(
        "{PAIR_ANSWER}?host_nonce={host_nonce}&trust={}",
        u8::from(trust)
    )
}

/// The value of `key` in a query (`a=1&b=2`), percent-decoded. None when it
/// is not there or does not decode to UTF-8.
pub fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (k == key).then(|| decode(v)).flatten()
    })
}

/// Percent-encodes everything but the unreserved characters, so the text
/// stays one query value whatever it holds.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = text.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// [`PAIR_START`] and [`PAIR_REVEAL`] answer this.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairStarted {
    /// The host's nonce, in hex: what the code is made from beside the
    /// device's own.
    pub host_nonce: String,
    /// Seconds left before the pairing runs out.
    pub expires_in: u64,
}

/// [`PAIR_ANSWER`] answers this once both sides answered, or the pairing
/// ran out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairOutcome {
    /// Both tapped Trust: the host keeps the device's key now.
    pub paired: bool,
}

/// [`TICKETS`] answers this: a token a player puts in front of the file
/// routes ([`ticket_base`]). It works only from the address that asked, for
/// the person the device was answered as, and only for the routes of the one
/// file it was asked for. It lapses once unused for `idle_for` seconds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub token: String,
    /// The file the ticket opens.
    #[serde(default)]
    pub file: u64,
    /// Seconds unused before the ticket lapses.
    #[serde(default)]
    pub idle_for: u64,
}

/// `GET /api/v1/hello`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    /// Always [`APP`].
    pub app: String,
    /// The host's [`API_VERSION`].
    pub api: u32,
    /// The Anibeam version, as its About page shows it.
    pub version: String,
    /// The machine's name, for a client to show ("desk").
    pub host: String,
    /// The host's clock, so a client can tell how far apart they are.
    pub now: i64,
    /// What the host serves past the snapshot: [`FEATURE_STREAM`],
    /// [`FEATURE_CONVERT`]. Empty from a host older than streaming.
    #[serde(default)]
    pub features: Vec<String>,
    /// The host's public key, in hex, with [`FEATURE_PROOF`]: what a client
    /// signs its requests to, and the key it pairs with. Absent from an older
    /// host.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// Set when the person switched streaming off on the host: it leaves
    /// [`FEATURE_STREAM`] and [`FEATURE_CONVERT`] out and refuses the file
    /// routes, while the snapshot and posters still answer. Absent from a
    /// host older than the switch, which streams whenever it shares.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub streaming_off: bool,
    /// Set when the host's Tailscale is talking to the asking device with no
    /// direct path, carrying it through a DERP relay, as far as `tailscale
    /// status` last said. A client spends less over such a path: a conversion
    /// rather than the file. Absent from an older host, and when the host
    /// cannot tell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub relayed: bool,
    /// Whose progress the host answers the asking device with: the person the
    /// device belongs to on the tailnet. Absent from a host older than
    /// profiles, and when the host cannot name the person, so a client says
    /// nothing rather than a guess.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<Profile>,
    /// Set when the host answers the asking device only as far as pairing:
    /// it asked from the home network and is not a paired device. Such a hello
    /// carries the host, its key and the proof and pair features, nothing
    /// more. A paired device signs its hello to be answered in full. Absent
    /// from an older host.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub limited: bool,
    /// Set when the asking device is off the tailnet: the file routes need a
    /// [`Ticket`] from [`TICKETS`], since a player cannot sign them. Absent
    /// from an older host, and on the tailnet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tickets: bool,
    /// The host's signature over [`Hello::now`] and the nonce the client sent
    /// ([`hello_query`]), in hex (`proof::hello_sealed`). Absent when the client
    /// sent none, and from an older host.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub seal: String,
}

/// The person a host answers a device as ([`Hello::profile`]), named as
/// Tailscale names them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// The name Tailscale shows for them ("Alex Doe").
    pub name: String,
    /// Their Tailscale login, "someone@example.com" or a GitHub login. May be
    /// empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub login: String,
    /// Set when they are the person the host belongs to, so the device sees the
    /// host's own history rather than a guest's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owner: bool,
}

/// `GET` [`PEERS`]: the other Anibeams the host sees on the tailnet, for a
/// client that cannot list tailnet devices itself. Only devices the host
/// trusts and that answered their hello as Anibeam a moment ago; neither the
/// host nor the device asking is among them. A host that cannot read its
/// tailnet answers `503` instead of an empty list, so a client keeps the list
/// it had.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Peers {
    #[serde(default)]
    pub hosts: Vec<PeerHost>,
}

/// One Anibeam on the tailnet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PeerHost {
    /// Its machine name, from its own hello.
    #[serde(default)]
    pub name: String,
    /// `http://<tailnet address>:<port>`, where it answered.
    pub url: String,
    /// Its Anibeam version.
    #[serde(default)]
    pub version: String,
}

/// `GET` [`probe_path`]: what one episode file holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Probe {
    /// Seconds.
    pub duration: f64,
    /// Bytes.
    pub size: u64,
    /// Bits per second over the whole file.
    pub bitrate: u64,
    /// ffmpeg's codec name: `h264`, `hevc`, `av1`.
    #[serde(default)]
    pub video_codec: Option<String>,
    /// `main`, `high`, `high 10`.
    #[serde(default)]
    pub video_profile: Option<String>,
    /// 8, 10.
    #[serde(default)]
    pub bit_depth: Option<u32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub audio: Vec<Track>,
    #[serde(default)]
    pub subtitles: Vec<Track>,
    /// Empty from a host older than the field, too.
    #[serde(default)]
    pub chapters: Vec<Chapter>,
}

/// One chapter of a [`Probe`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    #[serde(default)]
    pub title: String,
    /// Seconds.
    pub start: f64,
}

/// One audio or subtitle track of a [`Probe`], in the file's order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// ffmpeg's codec name: `aac`, `flac`, `ass`, `subrip`.
    pub codec: String,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub default: bool,
}

/// `GET /api/v1/snapshot`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub api: u32,
    pub host: String,
    pub version: String,
    /// When the host put this together.
    pub generated_at: i64,
    /// The library as its Home page shows it, hidden series left out.
    pub series: Vec<Series>,
    /// The subscriptions. Empty when there are none, and also when the
    /// Downloads half could not be read: [`Snapshot::problems`] says which.
    #[serde(default)]
    pub subscriptions: Vec<Subscription>,
    /// What the torrent client holds. `None` when it could not be read, which
    /// is not the same as holding nothing.
    #[serde(default)]
    pub torrents: Option<Vec<Torrent>>,
    /// One plain sentence per part the host could not read this time
    /// ("qBittorrent is not running"). A client shows them as they are.
    #[serde(default)]
    pub problems: Vec<String>,
}

/// One series or film in the library.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Series {
    /// The host's id for it. Stable for the life of the host's library, and
    /// the key for [`poster_path`].
    pub id: u64,
    pub kind: Kind,
    /// In the language the host's user picked.
    pub title: String,
    #[serde(default, skip_serializing_if = "Titles::is_empty")]
    pub titles: Titles,
    /// AniList's words: `Releasing`, `Finished`, `NotYetReleased`,
    /// `Cancelled`, `Hiatus`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// `TV`, `MOVIE`, `OVA` and so on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    /// "Fall 2025".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anilist_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mal_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tvmaze_id: Option<u64>,
    /// How many episodes the show has or will have, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_episodes: Option<u32>,
    /// Episodes on the host's disk.
    pub episodes_on_disk: u64,
    /// The episode count the user's tracker (AniList or MAL) says they have
    /// watched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<u32>,
    /// The next episode to air, when one is scheduled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_airing: Option<Airing>,
    /// Every scheduled episode the host knows of, soonest first, the next one
    /// included. A client keeps counting down through these while the host
    /// is away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upcoming: Vec<Airing>,
    /// Set when the host has a poster: a tag that changes whenever the image
    /// does. Fetch it from [`poster_path`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    /// The episodes on disk, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub episodes: Vec<Episode>,
    pub added_at: i64,
    /// The newest of: added, a new file, watched.
    pub latest_activity_at: i64,
    /// The episode last left partway, and where (#1919): what Continue picks up. Absent
    /// with none, and from an older host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<Resume>,
    /// When an episode of it last played on the host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_watched_at: Option<i64>,
    /// Its genres, as the match names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    /// The community's score, 0 to 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// The score the person gave it on their tracker, on that tracker's own scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub my_score: Option<f64>,
}

/// Where an episode was left ([`Series::resume`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Resume {
    /// The episode, by [`Episode::key`].
    pub key: String,
    /// Seconds in, and how long the episode is.
    pub position: f64,
    #[serde(default)]
    pub duration: f64,
    /// When it was left.
    #[serde(default)]
    pub at: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Show,
    Movie,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Titles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub romaji: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub english: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<String>,
}

impl Titles {
    pub fn is_empty(&self) -> bool {
        self.romaji.is_none() && self.english.is_none() && self.native.is_none()
    }
}

/// One episode's air time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Airing {
    pub episode: u32,
    /// Set for a second or later season numbered on its own (TVmaze shows).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    pub at: i64,
}

/// One episode file on the host.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    /// The host's episode key: `"7"`, or `"S02E01"` past the first season. Left out of a
    /// [`LIBRARY`] answer where it follows from the number ([`fill_episode`]). Never
    /// empty in a [`Snapshot`], which a client older than that reads and needs it in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// The host's id for the file, for [`file_path`] and the playback calls.
    /// Absent from a host older than streaming.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<u64>,
    pub number: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    /// What the app shows for it: `"E07"`, `"S02E01"`. Left out of a [`LIBRARY`] answer
    /// where it follows from the number; never empty in a [`Snapshot`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub watched: bool,
    /// Played to the end on the host, and not `watched` by its tracker's progress alone
    /// (#2155). Absent when it was not, and from an older host.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aired_at: Option<i64>,
    /// Every file of this episode when the host has it more than once, two
    /// releases of it, each named by its release; empty when there is one.
    /// Each copy of the episode carries the same list. Absent from a host
    /// older than versions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<EpisodeVersion>,
    /// Where it was left on the host, seconds in of how long it is (#1919). Absent when
    /// it was not, and from an older host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<[f64; 2]>,
}

/// One file of an episode the host has more than once.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EpisodeVersion {
    /// The host's id for the file, as [`Episode::file`].
    pub file: u64,
    /// The release, `group, 1080p WEB-DL H264`, or the file name where two
    /// would otherwise read alike.
    pub label: String,
}

/// One subscription: a feed qBittorrent downloads from by itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Subscription {
    /// The rule's name in qBittorrent.
    pub name: String,
    /// The RSS feed the rule reads. A client may read it directly to see new
    /// releases while the host is away.
    pub feed_url: String,
    /// What was searched for to make it.
    #[serde(default)]
    pub query: String,
    pub enabled: bool,
    pub torrent_count: u64,
    pub file_count: u64,
    /// The library series its folder fills, when there is one.
    #[serde(default)]
    pub series_id: Option<u64>,
    /// That series' title, or the rule's name when there is no series.
    pub title: String,
    #[serde(default)]
    pub next_airing: Option<Airing>,
    /// Every aired episode is on disk and the show has finished.
    #[serde(default)]
    pub complete: bool,
    /// Aired episode numbers that are not on disk.
    #[serde(default)]
    pub missing: Vec<u32>,
    /// The season those numbers are in, when the show numbers by season
    /// (#1091). None from a host that predates it, or for numbers that
    /// carry no season.
    #[serde(default)]
    pub missing_season: Option<u32>,
}

/// One torrent in the client.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Torrent {
    pub hash: String,
    pub name: String,
    /// qBittorrent's state word: `downloading`, `uploading`, `stalledDL`,
    /// `pausedUP` and the rest.
    pub state: String,
    /// 0 to 1.
    pub progress: f64,
    /// Bytes.
    pub size: u64,
    /// Bytes per second.
    #[serde(default)]
    pub download_speed: u64,
    /// Seconds left, when the client has an estimate.
    #[serde(default)]
    pub eta: Option<i64>,
    pub added_on: i64,
    #[serde(default)]
    pub completed_on: Option<i64>,
    /// The library series it fills, when there is one.
    #[serde(default)]
    pub series_id: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_once_id_rides_in_the_query_and_only_a_plain_one_is_kept() {
        let path = call_once_path("0123456789abcdef");
        assert_eq!(path, "/api/v1/call?once=0123456789abcdef");
        let query = path.split_once('?').unwrap().1;
        assert_eq!(
            query_value(query, ONCE).as_deref(),
            Some("0123456789abcdef")
        );
        assert!(is_once("0123456789abcdef"));
        assert!(is_once("a1b2c3d4-e5f6"));
        for bad in [
            "",
            "short",
            "has space here",
            "semi;colon00",
            &"a".repeat(65),
        ] {
            assert!(!is_once(bad), "{bad}");
        }
    }

    #[test]
    fn a_length_that_is_not_a_sane_one_lists_nothing() {
        for d in [0.0, -6.0, f64::NAN, f64::INFINITY, HLS_LONGEST + 1.0, 1e12] {
            assert_eq!(hls_pieces(d), None, "{d}");
            assert_eq!(hls_playlist(d, ""), None, "{d}");
        }
        assert_eq!(hls_pieces(HLS_LONGEST), Some(14_400));
        assert_eq!(hls_pieces(0.04), Some(1));
    }

    #[test]
    fn a_sliver_past_the_last_piece_is_no_piece_of_its_own() {
        assert_eq!(hls_pieces(1440.0), Some(240));
        assert_eq!(hls_pieces(1440.0004), Some(240));
        assert_eq!(hls_pieces(1440.5), Some(241));
        let list = hls_playlist(1440.0004, "").unwrap();
        assert!(!list.contains("seg240.ts"));
        assert!(list.contains("#EXTINF:6.000,\nseg239.ts\n"));
        let total: f64 = list
            .lines()
            .filter_map(|l| l.strip_prefix("#EXTINF:"))
            .map(|l| l.trim_end_matches(',').parse::<f64>().unwrap())
            .sum();
        assert!((total - 1440.0).abs() < 0.01, "{total}");
    }

    #[test]
    fn unknown_fields_and_missing_optionals_are_fine() {
        let text = r#"{"api": 1, "host": "h", "version": "2.1.0", "generated_at": 1,
            "series": [{"id": 1, "kind": "movie", "title": "T", "episodes_on_disk": 1,
                        "added_at": 1, "latest_activity_at": 1, "from_the_future": true}],
            "something_new": [1, 2]}"#;
        let snapshot: Snapshot = serde_json::from_str(text).unwrap();
        assert_eq!(snapshot.series[0].kind, Kind::Movie);
        assert!(snapshot.torrents.is_none());
        assert!(snapshot.subscriptions.is_empty());
    }

    #[test]
    fn a_hello_says_limited_and_tickets_only_when_set() {
        let hello = Hello {
            app: APP.into(),
            api: API_VERSION,
            version: "2.7.0".into(),
            host: "desk".into(),
            now: 1,
            features: vec![FEATURE_PROOF.into(), FEATURE_PAIR.into()],
            key: "ab".into(),
            streaming_off: false,
            relayed: false,
            profile: None,
            limited: false,
            tickets: false,
            seal: String::new(),
        };
        let text = serde_json::to_string(&hello).unwrap();
        assert!(
            !text.contains("limited") && !text.contains("tickets") && !text.contains("seal"),
            "{text}"
        );
        let limited = Hello {
            limited: true,
            tickets: true,
            ..hello.clone()
        };
        let text = serde_json::to_string(&limited).unwrap();
        assert!(text.contains(r#""limited":true"#), "{text}");
        assert!(text.contains(r#""tickets":true"#), "{text}");
        // An older host says neither.
        let old: Hello = serde_json::from_str(
            r#"{"app": "anibeam", "api": 1, "version": "2.0.0", "host": "desk", "now": 1}"#,
        )
        .unwrap();
        assert!(!old.limited && !old.tickets);
        assert_eq!(ticket_base("abc"), "/t/abc");
        assert_eq!(tickets_query(7), "/api/v1/tickets?file=7");
        assert_eq!(
            format!("{}{}", ticket_base("abc"), file_path(7)),
            "/t/abc/api/v1/files/7"
        );
    }

    #[test]
    fn a_picture_is_named_for_its_file_and_nothing_else_is_one() {
        let image = "a1".repeat(32);
        let frame = "0f".repeat(8);
        for (path, name) in [
            (format!("/c/images/a1/{image}.jpg"), format!("{image}.jpg")),
            (format!("{image}.trim.png"), format!("{image}.trim.png")),
            (format!(r"C:\c\frames\{frame}.jpg"), format!("{frame}.jpg")),
        ] {
            assert_eq!(picture_name(&path), Some(name.as_str()), "{path}");
        }
        for path in [
            String::new(),
            "/c/images/..".into(),
            "/data/secrets.json".into(),
            format!("{frame}.miss"),
            format!("{frame}.png"),
            format!("{image}.jpg.tmp"),
            format!("{}.jpg", "A1".repeat(32)),
            format!("{}.jpg", "é".repeat(32)),
            image,
        ] {
            assert_eq!(picture_name(&path), None, "{path}");
        }
    }

    #[test]
    fn a_conversion_path_asks_only_for_what_it_names() {
        let hls = |audio, burn| hls_path(7, 720, audio, burn);
        assert_eq!(hls(None, None), "/api/v1/files/7/hls/720/index.m3u8");
        assert_eq!(
            hls(Some(1), None),
            "/api/v1/files/7/hls/720/index.m3u8?audio=1"
        );
        assert_eq!(
            hls(None, Some(0)),
            "/api/v1/files/7/hls/720/index.m3u8?burn=0"
        );
        assert_eq!(
            hls(Some(2), Some(3)),
            "/api/v1/files/7/hls/720/index.m3u8?audio=2&burn=3"
        );
    }
}
