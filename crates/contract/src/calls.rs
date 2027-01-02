use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum MatchTarget {
    Anilist {
        id: u64,
        season: Option<u32>,
    },
    Mal {
        id: u64,
    },
    Tvmaze {
        id: u64,
    },
    /// A film or a series on TMDB (#1625).
    Tmdb {
        kind: TmdbKind,
        id: u64,
    },
}

/// What `ActOnSeries` does to every series it names (#208).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum SeriesAction {
    Hide {
        hidden: bool,
    },
    /// One scan over every pick's folder.
    Rescan,
    /// Out of ten on every connected tracker; None clears it.
    Score {
        score: Option<f64>,
    },
    ListStatus {
        status: ListStatus,
    },
    /// A search for each pick with no match yet, a cleared one included;
    /// a pick that has one is left alone.
    FindMatch,
}

// uniffi packs this enum into one 32 KB buffer, its `///` comments included, and stops the
// build with "BUF_SIZE" when it is full. So the longest comments below are plain `//` ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum Call {
    // The long comments below are `//` and not `///`: uniffi keeps every doc comment in one
    // fixed buffer per enum, and this one is full.
    // Library
    ListSources,
    AddSource {
        path: String,
    },
    RemoveSource {
        source: u64,
    },
    /// The source's folder now sits at `path`, as a phone app's does after a reinstall
    /// moves its container. The source keeps its id, and everything under it follows.
    MoveSource {
        source: u64,
        path: String,
    },
    ForgetSeries {
        series: u64,
    },
    Scan {
        source: Option<u64>,
    },
    RescanSeries {
        series: u64,
    },
    Lookup {
        path: String,
    },
    ListSeries {
        tab: Tab,
        query: String,
        sort: Sort,
        direction: Direction,
        reveal_hidden: bool,
    },
    /// The library page in one read: `ListSeries`'s answer, the airing
    /// rail (`ListAiring` with no limit) and every tab's count, all off one
    /// snapshot. `reveal_hidden` is the shell's tab visibility, as on
    /// `ListSeries`.
    ListLibrary {
        tab: Tab,
        query: String,
        sort: Sort,
        direction: Direction,
        reveal_hidden: bool,
    },
    ListAiring {
        offset: u64,
        limit: u64,
    },
    GetSeries {
        series: u64,
    },
    /// `GetSeries` for the series page: the same `SeriesDetail`, and every
    /// episode on disk with no still is framed from its own file, where
    /// `GetSeries` frames only the one a Continue card shows (#1653).
    GetSeriesPage {
        series: u64,
    },
    SetHidden {
        series: u64,
        hidden: bool,
    },
    /// This show's page draws its logo (true) or its title in text (false)
    /// whatever `Preferences::series_logos` says; None follows the setting
    /// again (#1463). Answers `Ok`.
    SetSeriesLogo {
        series: u64,
        #[serde(default)]
        logo: Option<bool>,
    },
    /// One action over several series at once, the library's picking
    /// (#208), with one line in the activity log however many it names.
    /// Hide answers `Ok`; the rest `Started` with their one job. A pick a
    /// tracker write cannot reach is left out and counted, and when none
    /// can be reached the call is refused as a single write would be.
    ActOnSeries {
        series: Vec<u64>,
        action: SeriesAction,
    },
    /// Sets how many episodes a series has, by hand (#239), or clears it with
    /// None. Nothing past it is predicted until an aired episode or a file goes
    /// past it. Ends in `SeriesChanged`.
    SetEpisodeCount {
        series: u64,
        count: Option<u32>,
    },
    /// Reads a pasted release list ("Episode 8 - TBC in 2027", "Episode 4 -
    /// Wednesday 21 October 2026") into schedule notes, by rule, saving
    /// nothing (#418). `season` is the one the text names, if it names one.
    ParseSchedule {
        text: String,
    },
    /// The coding agent on this computer that can look a schedule up, by the
    /// name the shell shows, or none (#419). Answers `Agent`.
    ScheduleAgent,
    /// Opens a session of that agent on one series' schedule. Started with
    /// the job: what it says on the way arrives as `AgentSaid`, its answer as
    /// `AgentAnswered`, for the schedule sheet's paste box. Saves nothing.
    AskScheduleAgent {
        series: u64,
    },
    /// Replaces a series' schedule notes for one season with `notes`, an
    /// empty list clearing them (#418). `season` None means the card's own
    /// season; a record numbering without seasons ignores it. Ends in
    /// `SeriesChanged`.
    SetScheduleNotes {
        series: u64,
        season: Option<u32>,
        notes: Vec<ScheduleNote>,
    },
    ListFeed {
        sort: FeedSort,
    },
    ListMetadata {
        filter: MetadataFilter,
        query: String,
        reveal_hidden: bool,
    },
    // Metadata
    /// The providers this build can search and match on, in the order the
    /// match panel offers them: AniList and TVmaze always, TMDB when the
    /// build carries its key (#1625). Replies `MatchProviders`.
    GetMatchProviders,
    SearchProvider {
        provider: Provider,
        query: String,
        limit: u32,
    },
    ResolveLink {
        url: String,
    },
    ApplyMatch {
        series: u64,
        target: MatchTarget,
    },
    ClearMatch {
        series: u64,
    },
    RefreshSeries {
        series: u64,
    },
    RefreshAll,
    AutoMatch,
    RefreshAiring {
        series: u64,
    },
    GetStorage,
    ClearImages,
    /// Whether the person gave their own fanart.tv key, and whether this
    /// build asks fanart.tv at all. Replies `FanartKey`.
    GetFanartKey,
    /// Saves the person's own fanart.tv key, sent beside the project's with
    /// every logo ask (#1576); an empty one removes it. Replies `FanartKey`.
    SetFanartKey {
        key: String,
    },
    // Trackers
    GetTrackers,
    /// `client_secret`: absent keeps the stored secret, empty removes it,
    /// anything else replaces it.
    SetTrackerCredentials {
        tracker: Tracker,
        client_id: String,
        client_secret: Option<String>,
    },
    ConnectTracker {
        tracker: Tracker,
    },
    DisconnectTracker {
        tracker: Tracker,
    },
    /// A tracker sign-in a device made itself, handed to this computer for the
    /// person the device belongs to (#632): the host's own sign-in listens on
    /// its loopback, out of another device's reach. The token is checked with
    /// the tracker before it is kept. `expires_at` is Unix seconds; `client_id`
    /// is the app the token was issued to, this build's own when absent.
    /// Replies `Trackers`, as that person sees them.
    HandOverTracker {
        tracker: Tracker,
        access_token: String,
        refresh_token: Option<String>,
        expires_at: Option<i64>,
        client_id: Option<String>,
    },
    SetMainTracker {
        tracker: Tracker,
    },
    /// The line a launch left for the owner about their tracker accounts
    /// (#1416). Reading it does not clear it. Replies `TrackerNotice`.
    GetTrackerNotice,
    /// The user closed that notice.
    DismissTrackerNotice,
    MarkEpisode {
        series: u64,
        episode: f64,
    },
    SetProgress {
        series: u64,
        progress: u32,
        /// The season the count is within, for a series no tracker knows: its watched
        /// episodes are kept per season here. None is season 1.
        #[serde(default)]
        season: Option<u32>,
    },
    SetScore {
        series: u64,
        score: Option<f64>,
    },
    /// Sets one list status on every connected tracker. Started with the job;
    /// Ok with none when no connected tracker carries the series and the
    /// status is kept on this device instead (#213). `SetScore` the same.
    SetListStatus {
        series: u64,
        status: ListStatus,
    },
    /// Puts a series on Rewatching with the episodes before `episode` counted
    /// as seen again (#1915), on every connected tracker, or on the list kept
    /// here. `season` is the file's own, for the list kept here, which holds a
    /// whole folder; a tracker's entry is one season. Answers as
    /// `SetListStatus` does.
    StartRewatch {
        series: u64,
        episode: f64,
        #[serde(default)]
        season: Option<u32>,
    },
    /// Ends a rewatch without counting it: a series on Rewatching goes back to
    /// Completed, and one only played again here leaves Continue, as does
    /// what is played in the same sitting. Answers as `SetListStatus` does.
    StopRewatch {
        series: u64,
    },
    /// What moving the list kept on this device up to `tracker` would
    /// change, one row a series, read off the cache (#580). Nothing is sent.
    PreviewListMove {
        tracker: Tracker,
    },
    /// Moves the named series' status and score from the list kept here up
    /// to `tracker`, the one write that sends that list anywhere, and only
    /// on the person's confirm. Started with the job, which ends in
    /// `ListsMoved`.
    MoveLists {
        tracker: Tracker,
        series: Vec<u64>,
    },
    /// Writes the series' notes to every connected tracker, AniList's notes
    /// and MAL's comments; blank clears them. Started with the job, which
    /// ends in `NotesSet` (#211).
    SetSeriesNotes {
        series: u64,
        notes: String,
    },
    RefreshProgress {
        tracker: Option<Tracker>,
    },
    ListWatching,
    /// A year of watching added up (#216), off the history and the records:
    /// hours, episodes and series finished by month, the top genres, studios
    /// and seasons, and the shows watched most. `year` None is this year;
    /// `utc_offset` is the shell's, in seconds east of UTC, so a month is the
    /// person's own. Reads only.
    GetStats {
        year: Option<i32>,
        utc_offset: i32,
        /// The thirteen local midnights (Unix seconds) that open each month
        /// of `year` and the next January, so a month keeps its edges across
        /// a daylight saving change. Empty places everything by `utc_offset`.
        #[serde(default)]
        month_starts: Vec<i64>,
    },
    /// Starts the AniList watching refresh when the cached list is older
    /// than five minutes, or always with `force`. `Started` with the job
    /// (the running one if a refresh is under way), or `Ok` when the cache
    /// is fresh or AniList is not connected. The job ends in
    /// `WatchingRefreshed`.
    RefreshWatching {
        force: bool,
    },
    /// The AniList entries on Planning (#210), off the cache the watching
    /// refresh fills, in the watching list's shape and order. Reads only;
    /// `RefreshWatching` brings both lists. `owned` says the library has it.
    ListPlanning,
    // Airing now
    /// The season as last read, at once, and the id of a refresh already
    /// running. Reads only; `RefreshAiringNow` goes to AniList.
    ListAiringNow {
        season: SeasonPick,
    },
    /// Starts the read of a season from AniList when the cached one is older
    /// than half an hour, or always with `force`. `Started` with the job
    /// (the running one if any), or `Ok` when the cache is fresh. The job
    /// ends in `AiringNowRefreshed`.
    RefreshAiringNow {
        season: SeasonPick,
        force: bool,
    },
    /// Marks one AniList entry not interested, or takes the mark back. One
    /// entry and nothing related to it. `Ok`.
    SetNotInterested {
        anilist_id: u64,
        not_interested: bool,
    },
    ListNotInterested,
    /// Drops the marks of shows that no season read the Airing page still
    /// holds carries any more, checked against the cached reads only, then
    /// lists what is left the way `ListNotInterested` does. Nothing goes to
    /// AniList. With no cached read of what is on air it drops nothing (#1012).
    PruneNotInterested,
    /// Puts a show on Airing now on Planning, on every connected tracker
    /// that does not list it yet. `Started` with the job.
    PlanToWatch {
        anilist_id: u64,
    },
    // Recommended for you
    /// The ranked shows as last fitted, held to `scope` and to what the user
    /// has not watched, best first, and the id of a fit already running.
    /// Reads only; `RefreshRecommended` goes to AniList.
    ListRecommended {
        scope: RecommendedScope,
    },
    /// Starts the job that reads what the recommender is missing from
    /// AniList and fits it again, when the last fit is older than twelve
    /// hours or `force` says so. `Started` with the job (the running one if
    /// any), or `Ok` when the fit is fresh. The job ends in
    /// `RecommendedRefreshed`.
    RefreshRecommended {
        force: bool,
    },
    /// The page for one AniList show, in the library or not, off what the
    /// core holds, and the id of the read it started for what the page adds
    /// (relations, AniList's own recommendations, the trailer) when that
    /// read was never made or is a week old. The read ends in
    /// `ShowPageRead`.
    GetShowPage {
        anilist_id: u64,
    },
    /// A list status for a show the library does not have, on every
    /// connected tracker. `Started` with the job.
    SetShowListStatus {
        anilist_id: u64,
        status: ListStatus,
    },
    /// A score out of 10 for a show the library does not have, on every
    /// connected tracker; nought clears it. `Started` with the job.
    SetShowScore {
        anilist_id: u64,
        score: f64,
    },
    // Franchise
    GetFranchiseGraph {
        series: u64,
    },
    // Playback
    OpenPlayback {
        file: u64,
    },
    ReportChapters {
        session: u64,
        chapters: Vec<Chapter>,
        duration: f64,
    },
    Tick {
        session: u64,
        position: f64,
        paused: bool,
    },
    ClosePlayback {
        session: u64,
        position: f64,
        reason: CloseReason,
    },
    SetTrackChoice {
        series: u64,
        audio: Option<TrackRef>,
        subtitle: Option<SubtitleChoice>,
    },
    // Store
    About,
    GetPreferences,
    SetPreferences {
        preferences: Preferences,
    },
    /// The tailnet host's state as last known: off, waiting for Tailscale,
    /// or serving and on which URLs. Never touches the network; changes
    /// arrive as `HostChanged`.
    GetHost,
    /// A page that shows the library opened (#1778): the other Anibeams' libraries are
    /// read again when the last read is a minute old. Answers at once; a read that
    /// changes the cards says so with `SeriesChanged` and `SeriesRemoved`.
    LookAtHosts,
    // The hosts a download or an episode can go to (#1779), from the last read of the
    // host libraries: replies `Targets`. Only the owner's own devices. Starts a read when
    // the last is a minute old, as `LookAtHosts` does. Empty while no host is read.
    ListTargets,
    // What a host holds of a show and what it is downloading of it, from the last read of
    // its library and the last `ListTargetTorrents`: replies `TargetShow`. One the last
    // read did not find is looked for again, so a page that waits asks again. `series` is
    // the show's id here, when this library has it.
    TargetHas {
        to: Target,
        series: Option<u64>,
        anilist: Option<u64>,
        names: Vec<String>,
    },
    // What a host's torrent client is doing, asked of the host now (#1978). Replies `Ok` at
    // once and always ends in one `TargetTorrentsRead`. Not a job: the page polls it while
    // that host is the one downloads go to.
    ListTargetTorrents {
        to: Target,
    },
    // Sends one episode of this device to a host (#1779): its history and resume point
    // merge into the host's, and with `copy` the file goes too, straight from this
    // device to the host over the tailnet, never through a relay. Nothing here is
    // deleted, so no finish is taken back on either side. Ends in `SentToHost`.
    SendToHost {
        file: u64,
        to: Target,
        copy: bool,
    },
    // The libraries this device can show (#2353): this computer first, then each computer
    // added by hand, with how its last read went and whether it is shown. Replies
    // `Computers`.
    ListComputers,
    // Adds a computer to read, by its address (`desk:8790`, `100.64.0.2:8790`). One already
    // added stays as it is. Replies `Computers`.
    AddComputer {
        address: String,
    },
    // Stops reading an added computer and forgets its key; its cards go. Replies
    // `Computers`.
    ForgetComputer {
        address: String,
    },
    // Asks the computer at `address` once whether it serves its library to this device,
    // added or not. Waits on the network. Replies `ComputerTested`.
    TestComputer {
        address: String,
    },
    // Adds the computer and asks it to pair, as `name` (empty: this computer's name).
    // Replies `ComputerPairing` once the code is on both screens.
    PairComputer {
        address: String,
        name: String,
    },
    // This device's answer to the pairing on screen. Trusting waits up to two minutes for
    // the person at the computer, so a shell sends it off its UI thread. Replies
    // `ComputerPaired`.
    TrustComputer {
        trust: bool,
    },
    // Reads every added computer again now. Replies `Ok`; ends in `HostsRead`.
    RetryComputers,
    // Which libraries Library and Home show for the rest of this run: this computer's
    // when `here`, and the added computers named by address. Nothing at all is refused.
    // Replies `Computers` and emits `LibrariesChanged`.
    SetShownLibraries {
        here: bool,
        computers: Vec<String>,
    },
    /// The devices on the tailnet as `tailscale status` last named them, each
    /// with whether the host answers it, and the people they belong to. Never waits on `tailscale`: it starts
    /// a fresh read, which arrives as `TailnetDevicesChanged`. Empty until the
    /// first read, and when `tailscale` is not there.
    ListTailnetDevices,
    /// Switches one tailnet device on or off for the host, by its id from
    /// `ListTailnetDevices`. Every device is on until switched off; one that
    /// is off gets a refusal on every route.
    SetTailnetDeviceTrust {
        device: String,
        trusted: bool,
    },
    /// Every profile, the owner's first, for the Experimental section of Settings
    /// (#1785), with whether this computer is tagged and so has its owner picked
    /// (`SetTailnetOwner`). Never waits on `tailscale`: device counts are as last
    /// read, and a fresh read arrives as `TailnetDevicesChanged`. Answers `Profiles`.
    ListProfiles,
    // On a computer tagged in the tailnet's ACLs, names the Tailscale user this
    // computer belongs to (#663), by the user id the status gives: profile 1 takes
    // them, and every other person's devices get their own profile. Empty forgets
    // the pick, so every device is the owner's again. Ignored on an untagged
    // computer, which reads its user from the status. The saved preferences arrive
    // as `PreferencesChanged`.
    SetTailnetOwner {
        user: String,
    },
    /// The Anibeams this one is paired with (#557), newest first.
    ListPairedDevices,
    /// Forgets the pairing with the device whose public key is `key`: from now
    /// on its proofs open nothing here. Answers `PairedDevices`.
    UnpairDevice {
        key: String,
    },
    /// The pairing a device is asking for right now, if any: whose it is and
    /// the code to compare. Changes arrive as `PairRequested` and
    /// `PairRequestEnded`.
    GetPairRequest,
    /// This side's answer to the pairing with this id: Trust once the code
    /// matches what the device shows, or refuse. The device is kept once it
    /// trusted this one too. Answers `PairRequest` with what is still asking.
    AnswerPairRequest {
        id: u64,
        trust: bool,
    },
    /// Whether this build can show what plays on Discord, and whether it is
    /// talking to a Discord client right now. Never touches the socket.
    GetPresence,
    /// The answer to a `DiscordJoinAsk`. Yes lets them in: into the room open now, or a
    /// room started for what plays (none, when nothing does). No closes the ask and
    /// never shows that person again on this machine. Answers `Room`.
    DiscordAnswer {
        user_id: String,
        allow: bool,
    },
    /// The people who were told no on Discord, newest first.
    DiscordBlocked,
    /// Lets one person, or with `None` everyone, ask again. Answers `DiscordBlocked`.
    DiscordUnblock {
        user_id: Option<String>,
    },
    /// Whether anyone on Discord may join the room this person is in without asking.
    /// Each room starts invite only. Answers `Presence`.
    DiscordSetRoomOpen {
        open: bool,
    },
    /// Discord launched the app to hand over a join: stay connected for a moment with
    /// nothing to show so it can. Answers `Presence`.
    DiscordListen,
    /// The room Discord last asked this app to join, once: a window that opens after the
    /// join came (Discord launched the app for it) takes it here. Answers `DiscordJoin`.
    DiscordTakeJoin,
    GetSettings,
    SetSubtitleDefaults {
        defaults: SubtitleDefaults,
    },
    SetAutoSkip {
        intro: bool,
        outro: bool,
    },
    /// Reads which languages the library's files carry, one job over every
    /// file that was not read before (#1857). Only a person's click starts it.
    ScanLanguages,
    /// What the last language scan found. Answers `Languages`.
    GetLanguages,
    SetProviderOrder {
        order: Vec<Provider>,
    },
    Export {
        path: String,
        private: bool,
    },
    Import {
        path: String,
    },
    RecentEvents {
        limit: u64,
    },
    ClearEvents,
    /// The machine woke from a suspend, which stopped the clock the core's timers sleep on.
    /// The episode out alarm is set again at once, so an episode that aired during the
    /// suspend is said now, not when the alarm would have woken (#594). Answers Ok, and does
    /// nothing on a core that is not started.
    Resumed,
    ListJobs,
    CancelJob {
        job: u64,
    },
    // Downloads (search and the torrent client)
    /// The status as last known, settings and endpoints included. Never
    /// touches the network; `ConnectDownloads` is what moves it.
    GetDownloads,
    /// Reads the core's own sources as the endpoints and tries the torrent
    /// client. Ends in `DownloadsStatusChanged`.
    ConnectDownloads,
    /// Searches an endpoint (the first one when `None`), falling through
    /// to the others when it is empty or unreachable, and analyses the
    /// result. Ends in `ReleasesFound`.
    SearchReleases {
        query: String,
        endpoint: Option<String>,
    },
    /// One refine step over the state the shell holds. Ends in
    /// `ReleasesRefined`.
    RefineReleases {
        query: String,
        endpoint: String,
        items: Vec<Release>,
        op: RefineOp,
    },
    /// What subscribing to this state would register, without doing it.
    /// Ends in `SubscriptionPreviewed`.
    PreviewSubscription {
        query: String,
        endpoint: String,
        items: Vec<Release>,
    },
    // Registers an RSS feed and an auto-download rule in qBittorrent,
    // through its Web API. `name` defaults to the show name parsed off the first
    // item. `wire_query` is the query the endpoint itself was last asked,
    // when the page narrowed past it on the engine's side: the
    // subscription then reads that query's feed and keeps the narrowing
    // words in its rule. `series` is the library show it is for: the
    // rule then saves into that show's folder instead of a new one under
    // the save base. Ends in `Subscribed`.
    Subscribe {
        query: String,
        endpoint: String,
        items: Vec<Release>,
        name: Option<String>,
        #[serde(default)]
        wire_query: Option<String>,
        #[serde(default)]
        series: Option<u64>,
        // Where the subscription lives, as `DownloadOptions::to`: a host first
        // subscribes there, and its own client follows the feed.
        #[serde(default)]
        to: Vec<Target>,
    },
    /// Hands these releases to qBittorrent now, under `<save_base>/<name>`,
    /// through its Web API. Ends in `TorrentsAdded`.
    DownloadReleases {
        items: Vec<Release>,
        name: Option<String>,
    },
    // `DownloadReleases` with options: download in order, and episodes the
    // new torrents replace (see `downloads::replace`). Ends in
    // `TorrentsAdded`.
    DownloadReleasesWith {
        items: Vec<Release>,
        name: Option<String>,
        options: DownloadOptions,
    },
    // One link into the movie folder, no subdirectory. With `needs_video`
    // a torrent with no video in it moves to the Downloads folder instead,
    // as `DownloadOptions::needs_video` says. Ends in `TorrentsAdded`.
    DownloadMovie {
        link: String,
        #[serde(default)]
        needs_video: bool,
        // The source it was found on, as `DownloadOptions::provider`.
        #[serde(default)]
        provider: String,
        // Where the film goes, as `DownloadOptions::to`.
        #[serde(default)]
        to: Vec<Target>,
    },
    /// What a magnet link names, read at once: replies `Magnet`.
    ReadMagnet {
        link: String,
    },
    /// Reads the subscriptions from qBittorrent's rules. Replies `Ok` at once; the list arrives as
    /// `SubscriptionsRead`, or `DownloadsUnavailable` when it could not be
    /// read. Not a job: the page asks on open and after every change, and a
    /// read is not work worth a line in the log.
    ListSubscriptionRules,
    /// Reads every torrent and the transfer totals from the torrent client
    /// directly. Replies `Ok` at once; the list arrives as `TorrentsRead`,
    /// or `DownloadsUnavailable`. Not a job, for the same reason: the page
    /// polls this while it is open.
    ListTorrents,
    /// Reads a subscription's feed itself (the RSS its subscription
    /// registered), so the page can show what it holds. Replies `Ok` at
    /// once; the entries arrive as `FeedRead` under the caller's `tag`, a
    /// failure as `DownloadsUnavailable` with `what` set to `feed`. Not a
    /// job: opening a show reads it.
    ReadFeed {
        url: String,
        /// Echoed in `FeedRead`, so a late answer for a feed since closed can
        /// be told apart without the event naming the feed.
        #[serde(default)]
        tag: String,
    },
    /// Mends a subscription whose feed finds nothing because it asks a
    /// generic RSS endpoint for more words than the endpoint can match:
    /// drops words from the end of the feed's search until the endpoint
    /// answers, and keeps the dropped words in the rule. Ends in
    /// `SubscriptionRepaired`.
    RepairSubscription {
        name: String,
    },
    /// Reads a subscription's rule from the torrent client, with the
    /// articles it accepts. Replies `Ok` at once; ends in `RuleRead`, or
    /// `DownloadsUnavailable` with `what` set to `rule`. Not a job.
    ReadRule {
        name: String,
    },
    // Deletes episodes' files, with their subtitle sidecars, from a library series: to
    // the trash on a desktop, outright on a phone. Each file must belong to `series`
    // and sit inside a library folder, or nothing is removed. Starts a scan of the
    // series and replies with its job. With `stop_following` (Delete all, #1483) every
    // subscription whose folder is the series goes too, so its next episode is not
    // downloaded again; each one removed ends in `SubscriptionRemoved`. Each episode in
    // `stop_downloading` (Delete all, #1495) that a torrent is still writing loses that
    // torrent, unfinished files and all, so it does not finish and bring the series back.
    DeleteEpisodes {
        series: u64,
        files: Vec<u64>,
        #[serde(default)]
        stop_following: bool,
        #[serde(default)]
        stop_downloading: Vec<u32>,
    },
    /// Deletes across the whole library (#266), as `DeleteEpisodes` does: every
    /// watched episode's file, or with `finished_shows` every file of each show
    /// confirmed done with (`SeriesCard::finished_watched`). A torrent that held
    /// one of the files leaves the client. Replies `Deleted` with what went.
    DeleteWatched {
        finished_shows: bool,
    },
    /// Says what files of a series are, against how the scan read their names
    /// (#170): each fix is stored by the file's path, so every later scan reads
    /// the file the same way, and its watch history moves to the new key. A fix
    /// with no reading hands the file back to the scan. Every file must belong
    /// to `series`. Starts a scan of the series and replies with its job.
    FixFiles {
        series: u64,
        fixes: Vec<FileFix>,
    },
    /// A filled in GitHub issue for the fixes on `files` of `series`, for the
    /// user to read and send. With Claude Code or Codex installed, it runs one
    /// read only triage first and the issue carries what it found; that can
    /// take minutes, so call it off the shell's own thread.
    ReportFix {
        series: u64,
        files: Vec<u64>,
        /// The app's version as its shell reports it, for the issue; the
        /// core's own when None.
        #[serde(default)]
        app: Option<String>,
    },
    /// Which coding agent `ReportFix` would ask for a triage, if any.
    TriageAgent,
    // Takes a show out of downloads in one go, as far as asked: the
    // subscription (`rule`: its feed and download rule), with `torrents`
    // the client's torrents for it (`hashes`), and with `files` what they
    // downloaded and the library series' folder (`series`), moved to the
    // trash rather than deleted. `files` implies `torrents`. Every file
    // target is checked before anything is removed: a library root, the
    // home folder or anything holding one is refused and nothing changes.
    // `title` names the show in the log. Ends in `ShowRemoved`.
    RemoveShow {
        title: String,
        rule: Option<String>,
        hashes: Vec<String>,
        torrents: bool,
        files: bool,
        series: Option<u64>,
    },
    /// Of the rules that follow one show, keeps `keep` and removes the rules
    /// in `others`, rules only: their torrents and files stay, and a feed
    /// `keep` still reads stays too. A rule of `others` already gone is
    /// passed over. `title` names the show in the log. Ends in
    /// `SubscriptionKept`.
    KeepSubscription {
        title: String,
        keep: String,
        others: Vec<String>,
    },
    /// Stops, starts or deletes torrents by info-hash. Ends in
    /// `TorrentsControlled`.
    ControlTorrents {
        hashes: Vec<String>,
        action: TorrentAction,
    },
    /// Changes a rolling download: how many episodes it keeps ahead,
    /// whether watched ones leave the disk, or `on: false` to stop rolling
    /// and fetch everything. Replies `Ok`; the torrents read anew after.
    SetRoll {
        id: u64,
        ahead: Option<u32>,
        on: Option<bool>,
        delete_watched: Option<bool>,
    },
    /// Fetches `count` more episodes of a rolling download now, past its
    /// window; watching carries on from there. Replies `Ok`.
    RollMore {
        id: u64,
        count: u32,
    },
    /// How downloads roll, the `rolling` part of the downloads settings,
    /// for a shell that sets nothing else there (the phone). Replies
    /// `RollingSettings`.
    GetRollingSettings,
    /// Saves how downloads roll and nothing else of the downloads settings.
    /// Replies `RollingSettings` with what was saved.
    SetRollingSettings {
        rolling: RollingSettings,
    },
    /// Saves the downloads settings. The password has three answers: `None`
    /// keeps what is stored, `Some("")` removes it, anything else replaces
    /// it. Emits `DownloadsStatusChanged`.
    SetDownloadSettings {
        settings: DownloadSettings,
        torrent_password: Option<String>,
    },
    /// Where a show that is not in the library yet downloads to on the core's own engine:
    /// a folder of its own under `folder`, which must be absolute. `None` or an empty folder
    /// goes back to the default, the first library folder for Anibeam's own qBittorrent.
    /// Emits `DownloadsStatusChanged`.
    SetSaveFolder {
        folder: Option<String>,
    },
    /// Tries the torrent client with the saved settings. Ends in
    /// `DownloadsStatusChanged`.
    TestTorrentClient,
    /// Switches the downloads to another torrent client: the saved client
    /// `id`, or Anibeam's own when `id` is `None`. Emits
    /// `DownloadsStatusChanged`.
    UseTorrentClient {
        id: Option<String>,
    },
    /// Asks every on-demand endpoint whether it is up. No source starts on
    /// demand since the anirss engine went (#1418), so there is nothing to
    /// ask. Ends in `DownloadsStatusChanged`.
    CheckEndpoints,
    /// Started the service behind an on-demand endpoint. No source starts on
    /// demand any more (#1418), so every name is refused as `Invalid`.
    StartEndpoint {
        name: String,
    },
    /// Reads the `.torrent` behind a release's link and counts the episodes
    /// in its file list, for a batch whose title names no range. Not a job:
    /// replies `Ok`, the count arrives as `ReleaseInspected`.
    InspectRelease {
        link: String,
    },
    // The phone's own downloads: search and a torrent engine inside the
    // core, no qBittorrent. Built with the `phone` feature;
    // without it each answers `Unsupported`. Not jobs: they block the
    // calling thread, so a shell calls them off its UI thread.
    /// The sources the phone searches, in order.
    PhoneSources,
    SetPhoneSources {
        sources: Vec<PhoneSource>,
    },
    /// The phone's show search, the desktop's suggestions under the Downloads field:
    /// AniList's hits for `query`, with the covers that came in time.
    PhoneFindShows {
        query: String,
        limit: u32,
    },
    /// The desktop's search on the phone: one source (else the first) with fallback
    /// to the others, auto-resolution, the refine groups and best fit, as
    /// `SearchReleases` gives them, from the core's own engine.
    PhoneSearch {
        query: String,
        endpoint: Option<String>,
        /// Try the other sources when this one has nothing; the show view asks each source
        /// on its own and turns this off.
        fallback: bool,
    },
    /// One refine step, as `RefineReleases`.
    PhoneRefine {
        query: String,
        endpoint: String,
        items: Vec<Release>,
        op: RefineOp,
    },
    /// Downloads releases into the library folder under `name`, else the show's own
    /// name. `limit_bytes`, when set, refuses what would take the library past it.
    /// `rolling` is `DownloadOptions::rolling`: hold the download to a window of
    /// episodes (`downloads::rolling`), `None` as the rolling settings say.
    PhoneDownload {
        items: Vec<Release>,
        name: Option<String>,
        limit_bytes: Option<u64>,
        #[serde(default)]
        rolling: Option<bool>,
    },
    /// Subscribes to a search, as `Subscribe`: its feed and rule are kept by the core,
    /// which checks the feed and downloads each new episode once.
    PhoneSubscribe {
        query: String,
        endpoint: String,
        items: Vec<Release>,
        name: Option<String>,
    },
    PhoneRules,
    /// Takes subscriptions out; with `files`, the downloads they added and their episodes
    /// too, never one got by hand. Answers `PhoneUnsubscribed`.
    PhoneUnsubscribe {
        names: Vec<String>,
        files: bool,
    },
    PhoneTorrents,
    /// Checks each layer between the phone and the sources: DNS, DNS over HTTPS, TCP, HTTPS.
    PhoneNetCheck,
    PhoneControl {
        hashes: Vec<String>,
        action: PhoneAction,
    },
    /// Holds every download (no Wi-Fi and no consent for mobile data), or
    /// lets them run again.
    SetPhoneHeld {
        held: bool,
    },
    /// The phone's sources and the endpoints installed from repos, in the order a search
    /// tries them, with secrets left out of each address.
    PhoneSearchSources,
    // Whether GitHub has a phone release newer than `current`, the version the phone runs,
    // on its track: nightly hears of nightlies and the stable release they lead up to,
    // stable of stable releases only. `nightly` is the track the phone keeps, so a nightly
    // user who took a stable release stays on nightlies; without it the track is the
    // running build's. Blocks the calling thread on one request; answers `PhoneUpdate`
    // (#809).
    CheckPhoneUpdate {
        current: String,
        #[serde(default)]
        nightly: Option<bool>,
    },
    // Endpoint repos (#143). Not jobs: the ones that fetch block the calling thread, so a
    // shell calls them off its UI thread.
    /// The repos, what they offer and what is installed.
    ListRepoEndpoints,
    /// Fetches and checks a repo's index and replies with it, unsaved, for the person to
    /// compare its fingerprint. `url` is an https address, or a local path to the file.
    AddEndpointRepo {
        url: String,
    },
    /// Adds a repo in one step (#1003): fetches and checks its index, pins its key, and
    /// installs every endpoint it offers that asks for no value and is not NSFW in a repo
    /// that is not. A repo already saved under another key is refused, as on a refresh.
    /// Replies with the catalog; the endpoints that ask for a value stay offered.
    AttachEndpointRepo {
        url: String,
    },
    /// Saves a repo, pinning `key`, the one the preview showed.
    TrustEndpointRepo {
        url: String,
        key: String,
    },
    /// Forgets a repo. What was installed from it stays.
    RemoveEndpointRepo {
        url: String,
    },
    /// Fetches every repo's index again. One that fails keeps its last good index.
    RefreshEndpointRepos,
    /// Installs an endpoint from a trusted repo, with a value for each of its `auth` fields.
    InstallEndpoint {
        repo: String,
        id: String,
        credentials: Vec<EndpointCredential>,
    },
    /// Takes the repo's newer version. `credentials` is needed when `update_asks` says so.
    UpdateEndpoint {
        install: String,
        credentials: Vec<EndpointCredential>,
    },
    RemoveEndpoint {
        install: String,
    },
    SetEndpointCredentials {
        install: String,
        credentials: Vec<EndpointCredential>,
    },
    SetEndpointEnabled {
        install: String,
        enabled: bool,
    },
    /// Whether what is downloaded from it from now on seeds once it is done (#2286).
    SetEndpointSeeds {
        install: String,
        seeds: bool,
    },
    /// Adds an endpoint by hand, outside any repo: a name, and an address with `{query}`
    /// where the search goes. A secret in the address (a
    /// `user:password@` login, or a key such as `apikey=`, `token=`, `passkey=`, `rsskey=`;
    /// the full list is `redact::SECRET_PARAMS`) moves to the secret store; other
    /// placeholders take their value from `credentials`.
    AddCustomEndpoint {
        name: String,
        url: String,
        credentials: Vec<EndpointCredential>,
    },
    /// Changes a source added by hand. A secret in the new address replaces the stored one.
    EditCustomEndpoint {
        install: String,
        name: String,
        url: String,
    },
    // Casting
    /// The devices found so far; asking starts a look around the network, and what turns up
    /// arrives as `CastDevicesChanged`.
    CastDevices,
    /// Plays a file on a device from `start` seconds, with one audio track (a Matroska track
    /// number; the first when None) and the subtitles. Refused with the reason when the
    /// device cannot decode the file, or a subtitle track is asked for out of a file that is
    /// not Matroska.
    CastStart {
        device: String,
        file: u64,
        start: f64,
        audio_track: Option<u64>,
        subtitle: CastSubtitle,
    },
    /// Plays an HLS stream another machine serves on a device, through this one: the
    /// device reaches this machine on the local network, and this machine fetches every
    /// playlist and piece from `url`, which the device may have no route to (a tailnet
    /// address). For an episode another Anibeam converts as it plays.
    CastStartStream {
        device: String,
        url: String,
        title: String,
        start: f64,
        duration: f64,
    },
    CastPlay,
    CastPause,
    CastSeek {
        to: f64,
    },
    /// Ends the cast and the link with it: the TV goes back to its own screen.
    CastStop,
    CastStatus,
    // A linked TV (#1977). Once linked, this machine is the TV's remote until `CastStop` or
    // the TV ends it, whatever plays and whichever page is open. The core plays the episode
    // as a player would: it opens the session, keeps the place, skips and goes on to the
    // next. Every change arrives as `CastLinkChanged`.
    /// Links to a device, and answers `CastLink`. What plays on another one stops.
    CastConnect {
        device: String,
    },
    /// Plays an episode on the linked TV, from its resume point when `from` is None. The
    /// file may be one another computer holds.
    CastEpisode {
        file: u64,
        from: Option<f64>,
    },
    /// Changes the audio on the TV, by a `CastItem::audio` id, and keeps it for the series.
    CastAudio {
        track: u64,
    },
    /// Changes the subtitles on the TV, by a `CastItem::subtitles` id, off when None, and
    /// keeps it for the series.
    CastSubtitles {
        track: Option<u64>,
    },
    /// The TV's own volume, 0 to 1.
    CastVolume {
        level: f64,
    },
    CastMute {
        muted: bool,
    },
    GetCastLink,
    // Watch together (#846). One room at a time; every room call answers `Room`.
    /// Makes a room on the relay for the episode `session` plays, and joins it as the
    /// host with that session attached. With no session the room starts with nothing
    /// picked (#922), and the first session the host attaches picks its episode. A
    /// room already joined is left first.
    RoomCreate {
        #[serde(default)]
        session: Option<u64>,
    },
    /// Joins a room by its code, as typed: case, spaces and dashes do not matter. What to
    /// open follows as `RoomEpisode`. A room already joined is left first.
    RoomJoin {
        code: String,
    },
    /// The playback session the room drives from now on. From the host, a session on
    /// another episode moves the whole room there, and in a room with nothing picked
    /// yet it picks that episode.
    RoomAttach {
        session: u64,
    },
    /// Play, pause or seek for everyone, at a position in seconds on this member's own
    /// file. While detached it moves nobody else (`RoomDetach`).
    RoomCommand {
        action: RoomAction,
        position: f64,
    },
    /// This member's offset in seconds, kept for the attached file.
    RoomSetOffset {
        offset: f64,
    },
    /// This member's player leaves the room's play state for now (#1639): its own
    /// play, pause and seek move only it, and the room no longer corrects it. A member
    /// whose room only the host controls detaches on its own first `RoomCommand`.
    RoomDetach,
    /// A detached player goes back to the room: it jumps to where the room is and plays
    /// or pauses with it, and follows it again.
    RoomResync,
    /// The host chooses who may play, pause and seek for the room (#1639).
    RoomSetControl {
        control: RoomControl,
    },
    RoomLeave,
    RoomStatus,
    // Get media (#889): asks the host for the room's episode this library lacks. The
    // host's app answers, sealed so a relay that only passes it on cannot read it, with
    // the torrent it came from or the release's name, and this core downloads it through
    // the downloads engine. `RoomChanged` follows it: `fetch`, then everyone's view of
    // the progress. With `more`, other episodes of the show follow it (#922, #1619):
    // the host's release group and resolution where the sources have them, else the
    // best release of the same show, through the downloads engine.
    RoomGetMedia {
        #[serde(default)]
        more: RoomMore,
    },
    /// More episodes of the room's show for a member who has the room's episode
    /// (#1619), from this member's own sources, without asking the host. `can_get_more`
    /// says when it can start.
    RoomGetMore {
        more: RoomMore,
    },
    /// The host's answer to the ready gate (#922): start for everyone now, or with
    /// `wait`, start on its own once everyone has the episode open.
    RoomStart {
        #[serde(default)]
        wait: bool,
    },
    /// The host removes `member`, by its id in `RoomInfo::members`, from the room
    /// (#1627). The relay refuses that member's rejoin key for the rest of the room,
    /// and their core leaves the room and says why. Only the host, never themselves,
    /// and only while connected: `unreachable` otherwise.
    RoomKick {
        member: u32,
    },
    // The usage log (#1532): counts only, kept on this machine, sent only by `SendUsage`.
    /// The shell opened a page. `page` is a short fixed id (`library`, `settings`), never
    /// a title or a path: anything else is refused.
    NoteUsage {
        page: String,
    },
    /// The usage log as `SendUsage` would send it, with how many days and events it holds.
    GetUsage,
    /// Writes the usage log's text to `path`: `text` when given, the text a preview
    /// showed, else the log as it is now.
    ExportUsage {
        path: String,
        text: Option<String>,
    },
    /// Empties the usage log and removes its file.
    ClearUsage,
    /// Sends the usage log once to the collection route on the rooms relay, with a fresh
    /// random id that is never kept. Nothing else ever sends it. `text` is the log a
    /// preview showed, so what goes out is what the person saw; without it, the log as it
    /// is now. Text that is not a usage log is refused.
    SendUsage {
        text: Option<String>,
    },
}

impl Call {
    /// The variant name, the externally tagged JSON key, without formatting the call: a
    /// call can carry paths, and the usage log counts calls by this name alone.
    pub fn name(&self) -> &'static str {
        match self {
            Call::ListSources => "ListSources",
            Call::AddSource { .. } => "AddSource",
            Call::RemoveSource { .. } => "RemoveSource",
            Call::MoveSource { .. } => "MoveSource",
            Call::ForgetSeries { .. } => "ForgetSeries",
            Call::Scan { .. } => "Scan",
            Call::RescanSeries { .. } => "RescanSeries",
            Call::Lookup { .. } => "Lookup",
            Call::ListSeries { .. } => "ListSeries",
            Call::ListLibrary { .. } => "ListLibrary",
            Call::ListAiring { .. } => "ListAiring",
            Call::GetSeries { .. } => "GetSeries",
            Call::GetSeriesPage { .. } => "GetSeriesPage",
            Call::SetHidden { .. } => "SetHidden",
            Call::SetSeriesLogo { .. } => "SetSeriesLogo",
            Call::ActOnSeries { .. } => "ActOnSeries",
            Call::SetEpisodeCount { .. } => "SetEpisodeCount",
            Call::ParseSchedule { .. } => "ParseSchedule",
            Call::ScheduleAgent => "ScheduleAgent",
            Call::AskScheduleAgent { .. } => "AskScheduleAgent",
            Call::SetScheduleNotes { .. } => "SetScheduleNotes",
            Call::ListFeed { .. } => "ListFeed",
            Call::ListMetadata { .. } => "ListMetadata",
            Call::GetMatchProviders => "GetMatchProviders",
            Call::SearchProvider { .. } => "SearchProvider",
            Call::ResolveLink { .. } => "ResolveLink",
            Call::ApplyMatch { .. } => "ApplyMatch",
            Call::ClearMatch { .. } => "ClearMatch",
            Call::RefreshSeries { .. } => "RefreshSeries",
            Call::RefreshAll => "RefreshAll",
            Call::AutoMatch => "AutoMatch",
            Call::RefreshAiring { .. } => "RefreshAiring",
            Call::GetStorage => "GetStorage",
            Call::ClearImages => "ClearImages",
            Call::GetFanartKey => "GetFanartKey",
            Call::SetFanartKey { .. } => "SetFanartKey",
            Call::GetTrackers => "GetTrackers",
            Call::SetTrackerCredentials { .. } => "SetTrackerCredentials",
            Call::ConnectTracker { .. } => "ConnectTracker",
            Call::DisconnectTracker { .. } => "DisconnectTracker",
            Call::HandOverTracker { .. } => "HandOverTracker",
            Call::SetMainTracker { .. } => "SetMainTracker",
            Call::GetTrackerNotice => "GetTrackerNotice",
            Call::DismissTrackerNotice => "DismissTrackerNotice",
            Call::MarkEpisode { .. } => "MarkEpisode",
            Call::SetProgress { .. } => "SetProgress",
            Call::SetScore { .. } => "SetScore",
            Call::SetListStatus { .. } => "SetListStatus",
            Call::StartRewatch { .. } => "StartRewatch",
            Call::StopRewatch { .. } => "StopRewatch",
            Call::PreviewListMove { .. } => "PreviewListMove",
            Call::MoveLists { .. } => "MoveLists",
            Call::SetSeriesNotes { .. } => "SetSeriesNotes",
            Call::RefreshProgress { .. } => "RefreshProgress",
            Call::ListWatching => "ListWatching",
            Call::GetStats { .. } => "GetStats",
            Call::RefreshWatching { .. } => "RefreshWatching",
            Call::ListPlanning => "ListPlanning",
            Call::ListAiringNow { .. } => "ListAiringNow",
            Call::RefreshAiringNow { .. } => "RefreshAiringNow",
            Call::SetNotInterested { .. } => "SetNotInterested",
            Call::ListNotInterested => "ListNotInterested",
            Call::PruneNotInterested => "PruneNotInterested",
            Call::PlanToWatch { .. } => "PlanToWatch",
            Call::ListRecommended { .. } => "ListRecommended",
            Call::RefreshRecommended { .. } => "RefreshRecommended",
            Call::GetShowPage { .. } => "GetShowPage",
            Call::SetShowListStatus { .. } => "SetShowListStatus",
            Call::SetShowScore { .. } => "SetShowScore",
            Call::GetFranchiseGraph { .. } => "GetFranchiseGraph",
            Call::OpenPlayback { .. } => "OpenPlayback",
            Call::ReportChapters { .. } => "ReportChapters",
            Call::Tick { .. } => "Tick",
            Call::ClosePlayback { .. } => "ClosePlayback",
            Call::SetTrackChoice { .. } => "SetTrackChoice",
            Call::About => "About",
            Call::GetPreferences => "GetPreferences",
            Call::SetPreferences { .. } => "SetPreferences",
            Call::GetHost => "GetHost",
            Call::LookAtHosts => "LookAtHosts",
            Call::ListTargets => "ListTargets",
            Call::TargetHas { .. } => "TargetHas",
            Call::ListTargetTorrents { .. } => "ListTargetTorrents",
            Call::SendToHost { .. } => "SendToHost",
            Call::ListComputers => "ListComputers",
            Call::AddComputer { .. } => "AddComputer",
            Call::ForgetComputer { .. } => "ForgetComputer",
            Call::TestComputer { .. } => "TestComputer",
            Call::PairComputer { .. } => "PairComputer",
            Call::TrustComputer { .. } => "TrustComputer",
            Call::RetryComputers => "RetryComputers",
            Call::SetShownLibraries { .. } => "SetShownLibraries",
            Call::ListTailnetDevices => "ListTailnetDevices",
            Call::SetTailnetDeviceTrust { .. } => "SetTailnetDeviceTrust",
            Call::SetTailnetOwner { .. } => "SetTailnetOwner",
            Call::ListPairedDevices => "ListPairedDevices",
            Call::UnpairDevice { .. } => "UnpairDevice",
            Call::GetPairRequest => "GetPairRequest",
            Call::AnswerPairRequest { .. } => "AnswerPairRequest",
            Call::ListProfiles => "ListProfiles",
            Call::GetPresence => "GetPresence",
            Call::DiscordAnswer { .. } => "DiscordAnswer",
            Call::DiscordBlocked => "DiscordBlocked",
            Call::DiscordUnblock { .. } => "DiscordUnblock",
            Call::DiscordSetRoomOpen { .. } => "DiscordSetRoomOpen",
            Call::DiscordListen => "DiscordListen",
            Call::DiscordTakeJoin => "DiscordTakeJoin",
            Call::GetSettings => "GetSettings",
            Call::SetSubtitleDefaults { .. } => "SetSubtitleDefaults",
            Call::SetAutoSkip { .. } => "SetAutoSkip",
            Call::ScanLanguages => "ScanLanguages",
            Call::GetLanguages => "GetLanguages",
            Call::SetProviderOrder { .. } => "SetProviderOrder",
            Call::Export { .. } => "Export",
            Call::Import { .. } => "Import",
            Call::RecentEvents { .. } => "RecentEvents",
            Call::ClearEvents => "ClearEvents",
            Call::Resumed => "Resumed",
            Call::ListJobs => "ListJobs",
            Call::CancelJob { .. } => "CancelJob",
            Call::GetDownloads => "GetDownloads",
            Call::ConnectDownloads => "ConnectDownloads",
            Call::SearchReleases { .. } => "SearchReleases",
            Call::RefineReleases { .. } => "RefineReleases",
            Call::PreviewSubscription { .. } => "PreviewSubscription",
            Call::Subscribe { .. } => "Subscribe",
            Call::DownloadReleases { .. } => "DownloadReleases",
            Call::DownloadReleasesWith { .. } => "DownloadReleasesWith",
            Call::DownloadMovie { .. } => "DownloadMovie",
            Call::ReadMagnet { .. } => "ReadMagnet",
            Call::ListSubscriptionRules => "ListSubscriptionRules",
            Call::ListTorrents => "ListTorrents",
            Call::ReadFeed { .. } => "ReadFeed",
            Call::RepairSubscription { .. } => "RepairSubscription",
            Call::ReadRule { .. } => "ReadRule",
            Call::DeleteEpisodes { .. } => "DeleteEpisodes",
            Call::DeleteWatched { .. } => "DeleteWatched",
            Call::FixFiles { .. } => "FixFiles",
            Call::ReportFix { .. } => "ReportFix",
            Call::TriageAgent => "TriageAgent",
            Call::RemoveShow { .. } => "RemoveShow",
            Call::KeepSubscription { .. } => "KeepSubscription",
            Call::ControlTorrents { .. } => "ControlTorrents",
            Call::SetRoll { .. } => "SetRoll",
            Call::RollMore { .. } => "RollMore",
            Call::GetRollingSettings => "GetRollingSettings",
            Call::SetRollingSettings { .. } => "SetRollingSettings",
            Call::SetDownloadSettings { .. } => "SetDownloadSettings",
            Call::SetSaveFolder { .. } => "SetSaveFolder",
            Call::TestTorrentClient => "TestTorrentClient",
            Call::UseTorrentClient { .. } => "UseTorrentClient",
            Call::CheckEndpoints => "CheckEndpoints",
            Call::StartEndpoint { .. } => "StartEndpoint",
            Call::InspectRelease { .. } => "InspectRelease",
            Call::PhoneSources => "PhoneSources",
            Call::SetPhoneSources { .. } => "SetPhoneSources",
            Call::PhoneFindShows { .. } => "PhoneFindShows",
            Call::PhoneSearch { .. } => "PhoneSearch",
            Call::PhoneRefine { .. } => "PhoneRefine",
            Call::PhoneDownload { .. } => "PhoneDownload",
            Call::PhoneSubscribe { .. } => "PhoneSubscribe",
            Call::PhoneRules => "PhoneRules",
            Call::PhoneUnsubscribe { .. } => "PhoneUnsubscribe",
            Call::PhoneTorrents => "PhoneTorrents",
            Call::PhoneNetCheck => "PhoneNetCheck",
            Call::PhoneControl { .. } => "PhoneControl",
            Call::SetPhoneHeld { .. } => "SetPhoneHeld",
            Call::PhoneSearchSources => "PhoneSearchSources",
            Call::CheckPhoneUpdate { .. } => "CheckPhoneUpdate",
            Call::ListRepoEndpoints => "ListRepoEndpoints",
            Call::AddEndpointRepo { .. } => "AddEndpointRepo",
            Call::AttachEndpointRepo { .. } => "AttachEndpointRepo",
            Call::TrustEndpointRepo { .. } => "TrustEndpointRepo",
            Call::RemoveEndpointRepo { .. } => "RemoveEndpointRepo",
            Call::RefreshEndpointRepos => "RefreshEndpointRepos",
            Call::InstallEndpoint { .. } => "InstallEndpoint",
            Call::UpdateEndpoint { .. } => "UpdateEndpoint",
            Call::RemoveEndpoint { .. } => "RemoveEndpoint",
            Call::SetEndpointCredentials { .. } => "SetEndpointCredentials",
            Call::SetEndpointEnabled { .. } => "SetEndpointEnabled",
            Call::SetEndpointSeeds { .. } => "SetEndpointSeeds",
            Call::AddCustomEndpoint { .. } => "AddCustomEndpoint",
            Call::EditCustomEndpoint { .. } => "EditCustomEndpoint",
            Call::CastDevices => "CastDevices",
            Call::CastStart { .. } => "CastStart",
            Call::CastStartStream { .. } => "CastStartStream",
            Call::CastPlay => "CastPlay",
            Call::CastPause => "CastPause",
            Call::CastSeek { .. } => "CastSeek",
            Call::CastStop => "CastStop",
            Call::CastStatus => "CastStatus",
            Call::CastConnect { .. } => "CastConnect",
            Call::CastEpisode { .. } => "CastEpisode",
            Call::CastAudio { .. } => "CastAudio",
            Call::CastSubtitles { .. } => "CastSubtitles",
            Call::CastVolume { .. } => "CastVolume",
            Call::CastMute { .. } => "CastMute",
            Call::GetCastLink => "GetCastLink",
            Call::RoomCreate { .. } => "RoomCreate",
            Call::RoomJoin { .. } => "RoomJoin",
            Call::RoomAttach { .. } => "RoomAttach",
            Call::RoomCommand { .. } => "RoomCommand",
            Call::RoomSetOffset { .. } => "RoomSetOffset",
            Call::RoomDetach => "RoomDetach",
            Call::RoomResync => "RoomResync",
            Call::RoomSetControl { .. } => "RoomSetControl",
            Call::RoomLeave => "RoomLeave",
            Call::RoomStatus => "RoomStatus",
            Call::RoomGetMedia { .. } => "RoomGetMedia",
            Call::RoomGetMore { .. } => "RoomGetMore",
            Call::RoomStart { .. } => "RoomStart",
            Call::RoomKick { .. } => "RoomKick",
            Call::NoteUsage { .. } => "NoteUsage",
            Call::GetUsage => "GetUsage",
            Call::ExportUsage { .. } => "ExportUsage",
            Call::ClearUsage => "ClearUsage",
            Call::SendUsage { .. } => "SendUsage",
        }
    }
}

/// The variant name of a call, for messages: the externally tagged JSON key.
/// Beside `Call`, so a team that names a call in an error imports no front
/// door.
pub fn call_name(call: &Call) -> String {
    call.name().to_string()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum Reply {
    Ok,
    /// What `DeleteWatched` took: the series it touched, their episodes, and the
    /// bytes, extras included.
    Deleted {
        series: u64,
        episodes: u64,
        bytes: u64,
    },
    Started {
        job: u64,
    },
    Sources {
        sources: Vec<Source>,
    },
    Source {
        source: Source,
    },
    Lookup {
        series: Option<u64>,
        file: Option<u64>,
    },
    Series {
        series: Vec<SeriesCard>,
    },
    Library {
        series: Vec<SeriesCard>,
        airing: Vec<SeriesCard>,
        counts: TabCounts,
        /// The Completed series being rewatched, played here within the
        /// week, newest play first, whatever the tab: the tabs file them
        /// away, Home's Continue holds them (#1677).
        #[serde(default)]
        rewatching: Vec<SeriesCard>,
    },
    SeriesDetail {
        detail: Box<SeriesDetail>,
    },
    // What `ListComputers` found, this computer first (#2353).
    Computers {
        computers: Vec<LibrarySource>,
    },
    // What `TestComputer` found.
    ComputerTested {
        result: ComputerTest,
    },
    // The code `PairComputer` put on both screens.
    ComputerPairing {
        offer: PairOffer,
    },
    // Whether `TrustComputer` paired: both sides trusted.
    ComputerPaired {
        paired: bool,
    },
    /// What `ListTargets` found: the hosts, in the order they were read.
    Targets {
        hosts: Vec<HostTarget>,
    },
    /// What `TargetHas` found: the host's series for the show, as an id a download names
    /// it by, and the episodes it has. None and empty when the host does not hold it, and
    /// when `read` is false: the last read did not find the host, so what it has is not
    /// known. `downloading` is the episodes in its unfinished torrents, by the last
    /// `ListTargetTorrents` (#1829); one that has just landed stays in it at 1 until the
    /// host's library is read with it. Empty before the first such read.
    TargetShow {
        read: bool,
        series: Option<u64>,
        episodes: Vec<u32>,
        downloading: Vec<EpisodeDownload>,
    },
    /// `ListTorrents` answered to another of the owner's devices, which hears no events.
    Torrents {
        now: TorrentsNow,
    },
    /// What `ReadMagnet` read.
    Magnet {
        magnet: MagnetLink,
    },
    /// What `ParseSchedule` read.
    Schedule {
        season: Option<u32>,
        notes: Vec<ScheduleNote>,
    },
    Feed {
        cards: Vec<FeedCard>,
    },
    Metadata {
        rows: Vec<MetadataRow>,
        counts: FilterCounts,
    },
    Storage {
        image_count: u64,
        image_bytes: u64,
    },
    Trackers {
        state: TrackerState,
    },
    /// In the user's language; none when there is nothing to say.
    TrackerNotice {
        message: Option<String>,
    },
    ListMove {
        rows: Vec<MoveRow>,
    },
    Agent {
        name: Option<String>,
    },
    Watching {
        list: WatchingList,
        refreshing: Option<u64>,
    },
    Stats {
        stats: Stats,
    },
    Planning {
        list: WatchingList,
    },
    AiringNow {
        now: AiringNow,
        refreshing: Option<u64>,
    },
    NotInterested {
        shows: Vec<NotInterestedShow>,
    },
    Recommended {
        recommended: Recommended,
        refreshing: Option<u64>,
    },
    ShowPage {
        page: Box<ShowPage>,
        reading: Option<u64>,
    },
    Graph {
        layout: Option<FranchiseLayout>,
    },
    Playback {
        session: Box<PlaybackSession>,
    },
    About {
        about: About,
    },
    /// What `GetUsage` read.
    Usage {
        usage: UsageLog,
    },
    Preferences {
        preferences: Preferences,
    },
    Host {
        status: HostStatus,
    },
    Profiles {
        profiles: Vec<ProfileEntry>,
        /// This computer is tagged in the tailnet's ACLs, so whose it is comes from
        /// a pick (`SetTailnetOwner`, #663) rather than from the status.
        tagged: bool,
        /// The people the tailnet names who could own it, for the pick: every
        /// Tailscale user with a device that is not tagged.
        users: Vec<TailnetPerson>,
        /// The Tailscale user id picked, or empty.
        owner_user: String,
    },
    TailnetDevices {
        devices: Vec<TailnetDevice>,
        /// Whose devices they are, the owner first (#633). Empty while the tailnet
        /// names no person.
        #[serde(default)]
        people: Vec<TailnetPerson>,
    },
    PairedDevices {
        devices: Vec<PairedDevice>,
    },
    PairRequest {
        request: Option<PairRequest>,
    },
    /// `available` is false for a build with no Discord application id,
    /// where the switch can do nothing.
    Presence {
        available: bool,
        connected: bool,
        /// The room this person is in can be joined from Discord without asking.
        #[serde(default)]
        room_open: bool,
        /// Why Discord shows nothing, while the switch is on and the last try
        /// to reach it failed (#1029). None while it shows, or nothing was tried.
        #[serde(default)]
        problem: Option<PresenceProblem>,
    },
    DiscordBlocked {
        people: Vec<DiscordPerson>,
    },
    MatchProviders {
        providers: Vec<Provider>,
    },
    FanartKey {
        saved: bool,
        /// Whether this build asks fanart.tv at all: one without the
        /// project's key never does, so a key of the person's does nothing.
        enabled: bool,
    },
    DiscordJoin {
        code: Option<String>,
    },
    Settings {
        settings: Settings,
    },
    Languages {
        languages: LibraryLanguages,
    },
    Events {
        events: Vec<Event>,
    },
    Jobs {
        jobs: Vec<JobInfo>,
    },
    Downloads {
        status: DownloadsStatus,
    },
    PhoneSources {
        sources: Vec<PhoneSource>,
    },
    PhoneSearch {
        search: ReleaseSearch,
    },
    /// AniList's hits, and beside each the path of its cached cover, empty
    /// when it has none or the fetch failed.
    PhoneShows {
        shows: Vec<SearchResult>,
        posters: Vec<String>,
    },
    PhoneRefined {
        refinement: Refinement,
    },
    PhoneSubscribed {
        subscribed: Subscribed,
    },
    PhoneRules {
        rules: Vec<SubscriptionRule>,
    },
    /// What `PhoneUnsubscribe` took off the phone: the downloads the subscriptions had
    /// added, none without `files` (#654).
    PhoneUnsubscribed {
        removed: u64,
    },
    PhoneNetCheck {
        checks: Vec<NetCheck>,
    },
    /// The newer phone release, none when the phone is up to date.
    PhoneUpdate {
        update: Option<PhoneUpdate>,
    },
    PhoneTorrents {
        torrents: Vec<Torrent>,
        held: bool,
    },
    RollingSettings {
        rolling: RollingSettings,
    },
    EndpointCatalog {
        catalog: EndpointCatalog,
    },
    EndpointRepoPreview {
        preview: EndpointRepoPreview,
    },
    CastDevices {
        devices: Vec<CastDevice>,
    },
    CastState {
        state: Option<CastState>,
    },
    CastLink {
        link: Option<CastLink>,
    },
    FixReport {
        report: FixReport,
    },
    /// `Claude Code`, `Codex`, or None.
    TriageAgent {
        name: Option<String>,
    },
    /// The watch together room, None when not in one.
    Room {
        room: Option<RoomInfo>,
    },
}
