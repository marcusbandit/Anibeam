//! `anibeam add <name>` (#1743): a voice assistant or any other agent on this machine gets a
//! show's episodes with no clicking. The command asks the window that is open (starting one
//! when none is) over its control socket; the window's own core does the work, so nothing
//! here opens a second core.
//!
//! The window finds the show on AniList, asks every source that is on for its releases, and
//! lays each source's answer out as the show view's grid does (`releases::grid`). When one
//! row is the plain choice (`grid::auto_pick`) it gets it the way Get does, following new
//! episodes for a show still airing, and the window opens on the show. When the choice is
//! not plain it gets nothing and answers the options, so the asker can pick one and run the
//! command again with `--pick`.
//!
//! The answer is one line of JSON on stdout and an exit code; `HELP` lists both.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_core::releases::grid::{self, AutoPick, Row, SourceGrid};
use anibeam_core::{
    AiringStatus, Call, Core, DownloadOptions, Event, EventBody, EventListener, JobPhase, Provider,
    Release, ReleaseFacts, Reply, SearchResult, SeriesCard, ShowPage, TitleLanguage,
};
use serde_json::{Value, json};

/// The guide `anibeam add --help` prints.
pub const HELP: &str = r#"anibeam add: get a show's episodes into the library, by name

usage: anibeam add <name ...> [--dry-run] [--pick <id>] [--root <dir>]
       anibeam add --anilist <id> [--dry-run] [--pick <id>] [--root <dir>]

Finds the show on AniList, asks every source that is on for its releases and gets the
plain choice: one trusted group that has every episode the library lacks, at the best
quality any source offers. A show still airing is followed for new episodes too. The
window then opens on the show. With no window open, one starts.

When the choice is not plain, nothing is fetched and the options are printed instead;
run the command again with --pick <id> to take one.

  --anilist <id>   the show by its AniList id, no name search
  --pick <id>      take this option from an earlier answer
  --dry-run        search and choose, fetch nothing, leave the window where it is
  --root <dir>     the window started with this root (a sandbox)

stdout is one line of JSON with a "status":
  getting      the episodes are on their way                           exit 0
  would-get    --dry-run: what it would get                            exit 0
  have-all     the library has every episode, or they are on the way   exit 0
  options      no plain choice; "options" lists them, each with an id  exit 5
  no-match     no one AniList show fits the name; "options" lists the
               close ones for --anilist                                exit 4
  nothing      no source is on, or none has the missing episodes       exit 6
  error        "error" says why                                        exit 1
A usage mistake exits 2.
"#;

/// How long the whole add may take: a few searches on a few sources.
const BUDGET: Duration = Duration::from_secs(600);
/// One search, one read, one send.
const STEP: Duration = Duration::from_secs(120);
/// How much longer the command waits than the window works, so the window's own answer
/// to a slow add arrives rather than a bare timeout.
const SLACK: Duration = Duration::from_secs(30);
/// How close a second show's name score may come to the best before the name is not
/// plain enough to act on.
const TIE: f64 = 0.005;
/// What a wait that ran out answers.
const TOO_LONG: &str = "it took too long; try again";
/// Release names searched per source, best first.
const MAX_QUERIES: usize = 3;
/// Options an answer lists.
const MAX_OPTIONS: usize = 12;

#[derive(Debug, Default, PartialEq)]
struct Opts {
    query: String,
    anilist: Option<u64>,
    pick: Option<String>,
    dry: bool,
    help: bool,
}

fn parse(argv: &[String]) -> Result<Opts, String> {
    let mut o = Opts::default();
    let mut words: Vec<String> = Vec::new();
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--" => {
                words.extend(it.cloned());
                break;
            }
            "--help" | "-h" => o.help = true,
            "--dry-run" => o.dry = true,
            "--anilist" => {
                let id = it.next().ok_or("--anilist needs an AniList id")?;
                o.anilist = Some(
                    id.trim()
                        .parse()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("--anilist needs a number")?,
                );
            }
            "--pick" => {
                let id = it.next().ok_or("--pick needs an option id")?;
                o.pick = Some(id.clone());
            }
            flag if flag.starts_with("--") => return Err(format!("unknown flag {flag}")),
            word => words.push(word.to_string()),
        }
    }
    o.query = words.join(" ").trim().to_string();
    if !o.help && o.anilist.is_none() && o.query.chars().count() < 2 {
        return Err("name the show, or give --anilist <id>".into());
    }
    Ok(o)
}

/// `anibeam add ...`: the exit code.
pub fn cli(argv: &[String]) -> i32 {
    let o = match parse(argv) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("anibeam add: {e}\nanibeam add --help shows how");
            return 2;
        }
    };
    if o.help {
        print!("{HELP}");
        return 0;
    }
    if cfg!(not(unix)) {
        return say(&json!({"status": "error",
                           "error": "add needs the window's control socket, which this system has not got yet"}));
    }
    let socket = crate::runtime::paths().control_socket();
    let was_open = crate::control::alive(&socket);
    if !was_open && let Err(e) = crate::control::ensure_running(&socket, false) {
        return say(&json!({"status": "error", "error": e}));
    }
    let req = json!({
        "add": {
            "query": o.query,
            "anilist": o.anilist,
            "pick": o.pick,
            "dry": o.dry,
            "off": sources_off(&socket),
        },
        "timeout": BUDGET.as_millis() as u64,
    });
    let mut answer = match crate::control::request(&socket, &req, BUDGET + SLACK) {
        Ok(reply) if reply["ok"] == json!(true) => reply["result"].clone(),
        // A window from before `add` reads every request as steps
        Ok(reply)
            if reply["error"]
                .as_str()
                .is_some_and(|e| e.contains("{\"steps\"")) =>
        {
            json!({
                "status": "error",
                "error": "the Anibeam that is open is too old for add; update it or close it",
            })
        }
        Ok(reply) => json!({
            "status": "error",
            "error": reply["error"].as_str().unwrap_or("the window gave no reason"),
        }),
        Err(e) => json!({"status": "error", "error": e.to_string()}),
    };
    if let Some(props) = answer.as_object_mut().and_then(|m| m.remove("open")) {
        answer["opened"] = json!(open_on(&socket, &props, was_open));
    }
    say(&answer)
}

/// Prints the answer and turns its status into the exit code.
fn say(answer: &Value) -> i32 {
    println!("{answer}");
    match answer["status"].as_str().unwrap_or("error") {
        "getting" | "would-get" | "have-all" => 0,
        "no-match" => 4,
        "options" => 5,
        "nothing" => 6,
        _ => 1,
    }
}

/// The sources switched off by hand in the window for this session, which a search leaves
/// out as the Downloads page does. Nothing when the window cannot say.
fn sources_off(socket: &Path) -> Vec<String> {
    let req = json!({"steps": [{"eval": "frame.downloadsSources"}], "timeout": 5000});
    let Ok(reply) = crate::control::request(socket, &req, Duration::from_secs(5)) else {
        return Vec::new();
    };
    reply["result"]
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(_, on)| **on == json!(false))
                .map(|(name, _)| name.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Moves the window to the show on Downloads and raises it, the way a second launch does.
/// A window this command started is up front already.
fn open_on(socket: &Path, props: &Value, was_open: bool) -> bool {
    let moved = crate::control::go(socket, "downloads", Some(&props.to_string())).is_ok();
    if was_open {
        let _ = crate::runtime::runtime().block_on(crate::dbus::instance::hand_off(None, None));
    }
    moved
}

// ---- The window's side

/// Answers an `{"add": {...}}` request inside the window. Runs on the control socket's own
/// thread and blocks it; the core does the work on its runtime.
pub fn serve(req: &Value) -> Value {
    let dry = req["dry"].as_bool().unwrap_or(false);
    let mut answer = serve_ask(req);
    // A dry run leaves the window where it is
    if dry && let Some(m) = answer.as_object_mut() {
        m.remove("open");
    }
    answer
}

fn serve_ask(req: &Value) -> Value {
    let started = Instant::now();
    let Some(core) = wait_core(STEP) else {
        return json!({"status": "error", "error": "the library did not open"});
    };
    let (tx, rx) = mpsc::channel();
    let torrents = Arc::new(AtomicBool::new(false));
    let _sub = core.subscribe(Arc::new(Listener {
        tx: Mutex::new(tx),
        torrents: torrents.clone(),
    }));
    let mut w = Work {
        core,
        rx,
        torrents,
        until: started + BUDGET,
        held: Vec::new(),
    };
    let ask = Ask {
        query: req["query"].as_str().unwrap_or("").trim().to_string(),
        anilist: req["anilist"].as_u64(),
        pick: req["pick"].as_str().map(str::to_string),
        dry: req["dry"].as_bool().unwrap_or(false),
        off: req["off"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
    };
    w.add(&ask)
        .unwrap_or_else(|e| json!({"status": "error", "error": e}))
}

struct Ask {
    query: String,
    anilist: Option<u64>,
    pick: Option<String>,
    dry: bool,
    off: Vec<String>,
}

fn wait_core(limit: Duration) -> Option<&'static Arc<Core>> {
    let (tx, rx) = mpsc::channel();
    crate::runtime::when_core(move |ok| {
        let _ = tx.send(ok);
    });
    match rx.recv_timeout(limit) {
        Ok(true) => crate::runtime::opened_core(),
        _ => None,
    }
}

/// Passes on how jobs ended, and the client's torrents only while the add waits for them:
/// the Downloads page reads them every few seconds.
struct Listener {
    tx: Mutex<Sender<Event>>,
    torrents: Arc<AtomicBool>,
}

impl EventListener for Listener {
    fn on_event(&self, event: Event) {
        let keep = (self.torrents.load(Ordering::Relaxed)
            && matches!(
                event.body,
                EventBody::TorrentsRead { .. } | EventBody::DownloadsUnavailable { .. }
            ))
            || event
                .job
                .as_ref()
                .is_some_and(|j| j.phase == JobPhase::Finished);
        if keep && let Ok(tx) = self.tx.lock() {
            let _ = tx.send(event);
        }
    }
}

/// What one source answered for the show, laid out as its grid.
struct Found {
    endpoint: String,
    query: String,
    followable: bool,
    items: Vec<Release>,
    facts: Vec<ReleaseFacts>,
    rows: Vec<Row>,
    library: Vec<char>,
    total: u32,
}

/// What the sources answered: a grid for each that has the show, how many were on, and
/// the ones that did not answer.
struct Searched {
    found: Vec<Found>,
    known: usize,
    on: usize,
    failed: Vec<String>,
}

/// The show as the add found it: its grid shape, and what the window opens on.
struct Show {
    grid: grid::Show,
    anilist: u64,
    series: Option<u64>,
    open: Value,
}

struct Work {
    core: &'static Arc<Core>,
    rx: Receiver<Event>,
    until: Instant,
    /// On while the add waits for the client's torrents
    torrents: Arc<AtomicBool>,
    /// Every torrent the client holds, by info-hash, once read: a release already there is
    /// not sent again
    held: Vec<String>,
}

impl Work {
    fn left(&self) -> Duration {
        self.until
            .saturating_duration_since(Instant::now())
            .min(STEP)
    }

    /// Fails once the add has used its time, so nothing is got after the command gave up.
    fn in_time(&self) -> Result<(), String> {
        if Instant::now() >= self.until {
            return Err(TOO_LONG.into());
        }
        Ok(())
    }

    fn call(&self, call: Call) -> Result<Reply, String> {
        self.core.call(call).map_err(|e| e.to_string())
    }

    /// Starts a job and waits for how it ended.
    fn job(&self, call: Call) -> Result<EventBody, String> {
        match self.call(call)? {
            Reply::Started { job } => self.ended(job),
            other => Err(format!("the core answered {other:?} where a job was due")),
        }
    }

    fn ended(&self, job: u64) -> Result<EventBody, String> {
        let until = Instant::now() + self.left();
        loop {
            let wait = until.saturating_duration_since(Instant::now());
            let event = self
                .rx
                .recv_timeout(wait)
                .map_err(|_| TOO_LONG.to_string())?;
            if event.job.as_ref().is_none_or(|j| j.id != job) {
                continue;
            }
            return match event.body {
                EventBody::JobFailed { error } => Err(error.to_string()),
                EventBody::JobCancelled => Err("it was cancelled".into()),
                body => Ok(body),
            };
        }
    }

    fn add(&mut self, ask: &Ask) -> Result<Value, String> {
        let show = match self.find_show(ask)? {
            Ok(show) => show,
            Err(no_match) => return Ok(no_match),
        };
        let about = json!({
            "anilist_id": show.anilist,
            "title": show.grid.title,
            "episodes": show.grid.total,
            "airing": show.grid.airing,
            "in_library": show.series.is_some(),
        });
        let Searched {
            found,
            known,
            on,
            failed,
        } = self.search(&show, &ask.off)?;
        if on == 0 {
            let reason = if known == 0 {
                "there is no source; add a source list in Downloads"
            } else {
                "every source is switched off or not running"
            };
            return Ok(json!({"status": "nothing", "show": about, "reason": reason}));
        }
        if found.is_empty() && !failed.is_empty() {
            return Ok(json!({"status": "error", "show": about,
                             "error": "the sources did not answer; try again",
                             "failed": failed}));
        }
        // Sources skipped for want of time would leave the choice half made
        self.in_time()?;
        let groups = anibeam_core::releases::native::trusted_groups(
            &anibeam_core::releases::repos::runnable(self.core.services()),
        );
        let grids: Vec<SourceGrid> = found
            .iter()
            .map(|f| SourceGrid {
                rows: &f.rows,
                library: &f.library,
                total: f.total,
                source: &f.endpoint,
            })
            .collect();
        let out = grid::episodes_out(&grids, show.grid.airing);
        let options = options_of(&found, &groups, out);
        let chosen = match &ask.pick {
            Some(id) => match find_option(&found, id) {
                Some(at) => at,
                None => {
                    return Ok(json!({"status": "options", "show": about,
                                     "reason": "that option is not there any more; pick again",
                                     "options": options}));
                }
            },
            None => match grid::auto_pick(&grids, &groups, show.grid.airing) {
                // A source that did not answer may have had the better choice
                AutoPick::Get { .. } if !failed.is_empty() => {
                    return Ok(json!({"status": "options", "show": about,
                                     "reason": "not every source answered, so the best choice is not certain",
                                     "failed": failed,
                                     "options": options}));
                }
                AutoPick::Get { source, row } => (source, row),
                AutoPick::HaveAll => {
                    return Ok(json!({"status": "have-all", "show": about, "open": show.open}));
                }
                AutoPick::Nothing => {
                    return Ok(json!({"status": "nothing", "show": about,
                                     "reason": "no source has the episodes the library lacks",
                                     "failed": failed}));
                }
                AutoPick::Choose => {
                    return Ok(json!({"status": "options", "show": about,
                                     "reason": "no trusted group has every missing episode at the best quality on offer",
                                     "options": options}));
                }
            },
        };
        self.get(&show, about, &found[chosen.0], chosen.1, out, ask.dry)
    }

    /// The show by its AniList id, or by the name's best AniList match; the inner Err is
    /// the no-match answer.
    fn find_show(&self, ask: &Ask) -> Result<Result<Show, Value>, String> {
        let (id, hit) = match ask.anilist {
            Some(id) => (id, None),
            None => {
                let results = match self.job(Call::SearchProvider {
                    provider: Provider::Anilist,
                    query: ask.query.clone(),
                    limit: 10,
                })? {
                    EventBody::SearchFinished { results } => results,
                    _ => Vec::new(),
                };
                let ranked = anibeam_core::metadata::automatch::rank_results(&ask.query, &results);
                let picked = anibeam_core::metadata::automatch::pick_result(&ask.query, &results);
                // Two shows that fit the name as well (a remake under its original's
                // title) are the asker's to tell apart, not the first AniList listed
                let tied = picked.is_some_and(|(hit, score)| {
                    ranked
                        .iter()
                        .any(|(h, s)| h.id != hit.id && *s >= score - TIE)
                });
                match picked {
                    Some((hit, _)) if !tied => (hit.id, Some(hit.clone())),
                    _ => {
                        let reason = if tied {
                            "more than one show fits the name as well; pick one with --anilist"
                        } else {
                            "no show fits the name well enough; pick one with --anilist"
                        };
                        let close: Vec<Value> = ranked
                            .into_iter()
                            .take(5)
                            .map(|(h, score)| {
                                json!({
                                    "anilist_id": h.id,
                                    "title": h.title,
                                    "english": h.english,
                                    "format": h.format,
                                    "year": h.year,
                                    "episodes": h.episodes,
                                    "score": (score * 100.0).round() / 100.0,
                                })
                            })
                            .collect();
                        return Ok(Err(json!({"status": "no-match", "query": ask.query,
                                             "reason": reason, "options": close})));
                    }
                }
            }
        };
        let page = self.show_page(id)?;
        if hit.is_none() && !page.known {
            return Err(format!("AniList has no show {id} the library can read"));
        }
        let card = match page.owned {
            Some(series) => match self.call(Call::GetSeries { series })? {
                Reply::SeriesDetail { detail } => Some(detail.card),
                _ => None,
            },
            None => None,
        };
        Ok(Ok(match card {
            Some(card) => show_of_card(id, &card),
            None => show_of_anilist(id, &page, hit.as_ref(), self.title_language()),
        }))
    }

    /// The title language set in Settings, which names a new show's folder.
    fn title_language(&self) -> TitleLanguage {
        match self.call(Call::GetPreferences) {
            Ok(Reply::Preferences { preferences }) => preferences.title_language,
            _ => TitleLanguage::Romaji,
        }
    }

    /// The show page, read from AniList first when the core has not got it.
    fn show_page(&self, id: u64) -> Result<ShowPage, String> {
        let read = || match self.call(Call::GetShowPage { anilist_id: id })? {
            Reply::ShowPage { page, reading } => Ok((*page, reading)),
            other => Err(format!("the core answered {other:?} for a show page")),
        };
        let (page, reading) = read()?;
        match reading {
            Some(job) if !page.known => {
                // A read that fails leaves the page as the core had it; the search hit
                // carries the rest
                let _ = self.ended(job);
                Ok(read()?.0)
            }
            _ => Ok(page),
        }
    }

    /// Asks every source that is on for the show's releases: by each of its names in turn
    /// until one answers something that is this show. The count is how many were on.
    fn search(&mut self, show: &Show, off: &[String]) -> Result<Searched, String> {
        let endpoints = match self.call(Call::GetDownloads)? {
            Reply::Downloads { status } => status.endpoints,
            _ => Vec::new(),
        };
        let known = endpoints.len();
        let on: Vec<_> = endpoints
            .into_iter()
            .filter(|e| !off.contains(&e.name))
            .filter(|e| e.on_demand.is_none() || e.running == Some(true))
            .collect();
        let flight = grid::in_flight(&self.torrents_of(show));
        let mut found: Vec<Found> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        for e in &on {
            self.in_time()?;
            for query in show.grid.queries.iter().take(MAX_QUERIES) {
                let search = match self.job(Call::SearchReleases {
                    query: query.clone(),
                    endpoint: Some(e.name.clone()),
                }) {
                    Ok(EventBody::ReleasesFound { search }) => search,
                    // A source that cannot be reached is one of several: the rest still
                    // count, and the answer says which did not
                    Ok(_) | Err(_) => {
                        failed.push(e.name.clone());
                        break;
                    }
                };
                // An empty source falls back to another one's first page: for this source
                // that is nothing, and the other gets its own full search in its turn, as
                // the Downloads page does
                if search.endpoint != e.name {
                    continue;
                }
                let keep = grid::kept(
                    &show.grid,
                    &search
                        .items
                        .iter()
                        .map(|i| i.title.as_str())
                        .collect::<Vec<_>>(),
                    &search.facts,
                );
                if keep.is_empty() {
                    continue;
                }
                let items: Vec<Release> = keep.iter().map(|i| search.items[*i].clone()).collect();
                let facts: Vec<ReleaseFacts> =
                    keep.iter().map(|i| search.facts[*i].clone()).collect();
                let total = grid::total(&show.grid, &facts, &flight);
                let library = grid::library(&show.grid, total, &flight);
                let rows = grid::rows(&items, &facts, total, &search.endpoint);
                let followable = on
                    .iter()
                    .find(|x| x.name == search.endpoint)
                    .is_none_or(|x| x.followable);
                found.push(Found {
                    endpoint: search.endpoint,
                    query: search.query,
                    followable,
                    items,
                    facts,
                    rows,
                    library,
                    total,
                });
                break;
            }
        }
        Ok(Searched {
            found,
            known,
            on: on.len(),
            failed,
        })
    }

    /// Every torrent in the client, None when it cannot say in time.
    fn read_torrents(&self) -> Option<Vec<anibeam_core::Torrent>> {
        self.call(Call::ListTorrents).ok()?;
        let until = Instant::now() + self.left().min(Duration::from_secs(15));
        loop {
            let wait = until.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(wait) {
                Ok(Event {
                    body: EventBody::TorrentsRead { torrents, .. },
                    ..
                }) => return Some(torrents),
                Ok(Event {
                    body: EventBody::DownloadsUnavailable { .. },
                    ..
                })
                | Err(_) => return None,
                Ok(_) => continue,
            }
        }
    }

    /// The show's torrents in the client: linked to its series, or saved under a folder
    /// named as it is. None when the client cannot say in time.
    fn torrents_of(&mut self, show: &Show) -> Vec<anibeam_core::Torrent> {
        self.torrents.store(true, Ordering::Relaxed);
        let read = self.read_torrents();
        self.torrents.store(false, Ordering::Relaxed);
        let Some(torrents) = read else {
            return Vec::new();
        };
        self.held = torrents.iter().map(|t| t.hash.to_lowercase()).collect();
        let want: Vec<String> = [&show.grid.folder, &show.grid.title]
            .into_iter()
            .map(|s| key_of(s))
            .filter(|k| !k.is_empty())
            .collect();
        torrents
            .into_iter()
            .filter(|t| {
                (show.series.is_some() && t.series_id == show.series)
                    || want.contains(&key_of(base_name(&t.save_path)))
                    || want.contains(&key_of(base_name(&t.content_path)))
            })
            .collect()
    }

    /// Gets `rows[row]` of `f` the way Get does, and follows the show when it airs.
    fn get(
        &self,
        show: &Show,
        about: Value,
        f: &Found,
        row: usize,
        out: u32,
        dry: bool,
    ) -> Result<Value, String> {
        let r = &f.rows[row];
        let picks = grid::pick_row(r, &f.library, f.total, false);
        // A picked option whose episodes came in since it was listed
        if picks.map.is_empty() {
            return Ok(json!({"status": "have-all", "show": about,
                             "reason": "the library has every episode this option holds",
                             "open": show.open}));
        }
        let plan = grid::plan(
            &show.grid,
            &f.query,
            &f.items,
            &f.facts,
            &f.rows,
            &picks,
            &f.library,
            false,
            &f.endpoint,
        );
        let follow = show.grid.airing && f.followable && !plan.follow_items.is_empty();
        // A torrent the client has already, its files not known yet, shows on no episode:
        // it is left out rather than sent again
        let items: Vec<Release> = plan
            .items
            .iter()
            .filter(|i| anibeam_core::magnet::hash(&i.link).is_none_or(|h| !self.held.contains(&h)))
            .cloned()
            .collect();
        let mut answer = json!({
            "status": if dry { "would-get" } else { "getting" },
            "show": about,
            "source": f.endpoint,
            "pick": option_of(f, r, out),
            "episodes": grid::runs(&plan.episodes),
            "torrents": items.len(),
            "bytes": plan.bytes,
            "follow": follow,
        });
        if items.is_empty() && !follow {
            answer["status"] = json!("have-all");
            answer["reason"] = json!(if plan.items.is_empty() {
                "the library has every episode this option holds"
            } else {
                "the client has these torrents already"
            });
            answer["open"] = show.open.clone();
            return Ok(answer);
        }
        if dry {
            return Ok(answer);
        }
        if !items.is_empty() {
            self.in_time()?;
            match self.job(Call::DownloadReleasesWith {
                items: items.clone(),
                name: Some(plan.name.clone()),
                options: DownloadOptions {
                    provider: f.endpoint.clone(),
                    series: show.series,
                    ..Default::default()
                },
            }) {
                Ok(EventBody::TorrentsAdded { result }) => answer["added"] = json!(result.count),
                Ok(_) => answer["added"] = json!(items.len()),
                // The core goes on adding them: they are on their way, only slow to say so
                Err(e) if e == TOO_LONG => {
                    answer["added"] = json!(items.len());
                    answer["note"] = json!("the client is still adding them");
                }
                Err(e) => return Err(e),
            }
        }
        if follow {
            self.in_time()?;
            let followed = self.job(Call::Subscribe {
                query: plan.follow_query.clone(),
                endpoint: f.endpoint.clone(),
                items: plan.follow_items.clone(),
                name: Some(plan.name.clone()),
                wire_query: (f.query != plan.follow_query).then(|| f.query.clone()),
                series: show.series,
                to: Vec::new(),
            });
            // The episodes are on their way either way; the answer says what did not happen
            if let Err(e) = followed {
                answer["follow"] = json!(false);
                answer["follow_error"] = json!(e);
            }
        }
        answer["open"] = show.open.clone();
        Ok(answer)
    }
}

/// A library show, as the Downloads page opens it from its card.
fn show_of_card(anilist: u64, c: &SeriesCard) -> Show {
    let names = own_names([
        c.titles.romaji.as_deref(),
        c.titles.english.as_deref(),
        Some(c.title.as_str()),
        c.titles.native.as_deref(),
    ]);
    let first = c.titles.romaji.clone().unwrap_or_else(|| c.title.clone());
    let mut queries = vec![first];
    queries.extend(names.iter().cloned());
    Show {
        grid: grid::Show {
            title: c.title.clone(),
            queries: grid::search_names(dedupe(queries)),
            total: c.total_episodes.unwrap_or(0),
            airing: c.status == Some(AiringStatus::Releasing) || c.next_airing.is_some(),
            cubes: c.cubes.clone(),
            here: Some(c.episodes_here.clone()),
            folder: base_name(&c.path).to_string(),
            anilist: true,
            names,
        },
        anilist,
        series: Some(c.id),
        open: json!({"series": c.id}),
    }
}

/// A show the library does not have yet, from its AniList hit when the name search found
/// it, else from the show page. Saved under the name the Downloads page opens it by, as Get
/// there saves it: the one the title language picks, never the native one.
fn show_of_anilist(
    id: u64,
    page: &ShowPage,
    hit: Option<&SearchResult>,
    lang: TitleLanguage,
) -> Show {
    let pick = |a: Option<&String>, b: &Option<String>| a.cloned().or_else(|| b.clone());
    let romaji = pick(hit.and_then(|h| h.romaji.as_ref()), &page.romaji);
    let english = pick(hit.and_then(|h| h.english.as_ref()), &page.english);
    let native = pick(hit.and_then(|h| h.native.as_ref()), &page.native);
    let title = hit.map_or_else(|| page.title.clone(), |h| h.title.clone());
    let names = own_names([
        romaji.as_deref(),
        english.as_deref(),
        Some(title.as_str()),
        native.as_deref(),
    ]);
    let mut queries: Vec<String> = names
        .iter()
        .filter(|n| Some(*n) != native.as_ref())
        .cloned()
        .collect();
    // At most two synonyms a release name could carry: latin script, long enough not to
    // match everything
    let latin = |n: &str| {
        n.chars()
            .all(|c| c.is_ascii() || (c.is_alphabetic() && (c as u32) < 0x0250))
    };
    for s in hit
        .map(|h| h.synonyms.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|s| s.chars().count() >= 5 && latin(s))
        .take(2)
    {
        queries.push(s.clone());
    }
    let total = hit.and_then(|h| h.episodes).or(page.episodes).unwrap_or(0);
    let airing = hit.map_or_else(
        || {
            matches!(
                page.status.as_deref(),
                Some("RELEASING") | Some("NOT_YET_RELEASED")
            )
        },
        |h| h.airing,
    );
    let shown = preferred_name(
        lang,
        romaji.as_deref(),
        english.as_deref(),
        native.as_deref(),
        &title,
    );
    let save = if native.as_deref() == Some(shown.as_str()) {
        romaji.clone().or(english.clone()).unwrap_or(title.clone())
    } else {
        shown.clone()
    };
    let open = json!({"hit": {
        "id": id,
        "title": title,
        "romaji": romaji.clone().unwrap_or_default(),
        "english": english.clone().unwrap_or_default(),
        "native": native.clone().unwrap_or_default(),
        "cover_url": hit.and_then(|h| h.cover_url.clone()).or(page.poster.clone()).unwrap_or_default(),
        "episodes": total,
        "format": hit.and_then(|h| h.format.clone()).or(page.format.clone()).unwrap_or_default(),
        "year": hit.and_then(|h| h.year).unwrap_or(0),
    }});
    Show {
        grid: grid::Show {
            folder: folder_name(&save),
            title: shown,
            queries: grid::search_names(dedupe(queries)),
            total,
            airing,
            cubes: "g".repeat(total.min(400) as usize),
            here: None,
            anilist: true,
            names,
        },
        anilist: id,
        series: None,
        open,
    }
}

/// The name a show goes by under the title language: `preferredOfHit` on the Downloads
/// page.
fn preferred_name(
    lang: TitleLanguage,
    romaji: Option<&str>,
    english: Option<&str>,
    native: Option<&str>,
    title: &str,
) -> String {
    let name = match lang {
        TitleLanguage::Native if native.is_some() => native,
        TitleLanguage::English => english.or(romaji),
        _ => romaji,
    };
    name.unwrap_or(title).to_string()
}

fn own_names<'a>(names: impl IntoIterator<Item = Option<&'a str>>) -> Vec<String> {
    dedupe(names.into_iter().flatten().map(str::to_string).collect())
}

/// Each name once, told apart by its letters and digits alone, empty ones left out.
fn dedupe(names: Vec<String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for n in names {
        let k = key_of(&n);
        if k.is_empty() || seen.contains(&k) {
            continue;
        }
        seen.push(k);
        out.push(n);
    }
    out
}

fn key_of(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn base_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
}

/// A title as a folder name: a slash would make it a path, so it becomes a space, and
/// control characters go. The phone's rule.
fn folder_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| if c == '/' || c == '\\' { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    let folded = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    match folded.as_str() {
        "" | "." | ".." => "Show".to_string(),
        _ => folded,
    }
}

/// An option's id: its source, then its group and quality for a row of episodes, or the
/// batch's own name for a batch, so the same id finds the same row in a later search.
fn option_id(f: &Found, r: &Row) -> String {
    if r.batch {
        let title = r
            .eps
            .values()
            .next()
            .map(|i| f.items[*i].title.as_str())
            .unwrap_or("");
        format!("{}/batch/{:08x}", f.endpoint, fnv(title))
    } else {
        format!("{}/{}/{}", f.endpoint, r.group, r.resolution)
    }
}

/// FNV-1a: a short, stable fingerprint of a name.
fn fnv(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x0100_0193)
    })
}

/// How many episodes that are out (`grid::episodes_out`) the library lacks.
fn missing_now(f: &Found, out: u32) -> usize {
    (1..=out)
        .filter(|n| !grid::have(&f.library, *n) && f.library.get(*n as usize - 1) != Some(&'f'))
        .count()
}

fn option_of(f: &Found, r: &Row, out: u32) -> Value {
    let wanted = grid::wanted(r, &f.library, f.total);
    let missing = missing_now(f, out);
    let mut o = json!({
        "id": option_id(f, r),
        "source": f.endpoint,
        "group": r.group,
        "resolution": r.resolution,
        "batch": r.batch,
        "fills": grid::runs(&wanted),
        "fills_count": wanted.len(),
        "missing_count": missing,
        "seeders": r.seeds,
        "bytes": r.size,
    });
    if r.batch
        && let Some(i) = r.eps.values().next()
    {
        o["release"] = json!(f.items[*i].title);
    }
    o
}

/// Every row that fills a gap, across the sources: the most gaps first, then the better
/// quality, then the better seeded.
fn options_of(found: &[Found], groups: &[String], out: u32) -> Vec<Value> {
    let mut all: Vec<(usize, u32, i64, Value)> = Vec::new();
    for f in found {
        for r in &f.rows {
            let fills = grid::wanted(r, &f.library, f.total).len();
            if fills == 0 {
                continue;
            }
            let mut o = option_of(f, r, out);
            o["trusted"] = json!(grid::trusted(r, &f.endpoint, groups));
            all.push((fills, grid::resolution_number(&r.resolution), r.seeds, o));
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(b.2.cmp(&a.2)));
    all.into_iter().take(MAX_OPTIONS).map(|x| x.3).collect()
}

fn find_option(found: &[Found], id: &str) -> Option<(usize, usize)> {
    found.iter().enumerate().find_map(|(s, f)| {
        f.rows
            .iter()
            .position(|r| option_id(f, r) == id)
            .map(|r| (s, r))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn a_new_show_goes_by_the_name_the_title_language_picks() {
        let (r, e, n) = (
            Some("Yojouhan Shinwa Taikei"),
            Some("The Tatami Galaxy"),
            Some("四畳半神話大系"),
        );
        let name = |lang| preferred_name(lang, r, e, n, "Yojouhan Shinwa Taikei");
        assert_eq!(name(TitleLanguage::Romaji), "Yojouhan Shinwa Taikei");
        assert_eq!(name(TitleLanguage::English), "The Tatami Galaxy");
        assert_eq!(name(TitleLanguage::Native), "四畳半神話大系");
        // No English title: the romaji one
        assert_eq!(
            preferred_name(TitleLanguage::English, r, None, n, "x"),
            "Yojouhan Shinwa Taikei"
        );
    }

    #[test]
    fn the_name_is_every_word_and_the_flags_stand_anywhere() {
        let o = parse(&argv("The Tatami Galaxy --dry-run")).unwrap();
        assert_eq!(o.query, "The Tatami Galaxy");
        assert!(o.dry);
        let o = parse(&argv("--pick tracker/Lumen/1080p frieren")).unwrap();
        assert_eq!(o.pick.as_deref(), Some("tracker/Lumen/1080p"));
        assert_eq!(o.query, "frieren");
        assert_eq!(parse(&argv("--anilist 7785")).unwrap().anilist, Some(7785));
        assert!(parse(&argv("--help")).unwrap().help);
        assert_eq!(parse(&argv("-- --dry-run")).unwrap().query, "--dry-run");
        assert!(parse(&argv("")).is_err());
        assert!(parse(&argv("x")).is_err());
        assert!(parse(&argv("--anilist abc")).is_err());
        assert!(parse(&argv("--anilist 0")).is_err());
        assert!(parse(&argv("frieren --what")).is_err());
    }

    #[test]
    fn a_status_is_an_exit_code() {
        for (status, code) in [
            ("getting", 0),
            ("would-get", 0),
            ("have-all", 0),
            ("no-match", 4),
            ("options", 5),
            ("nothing", 6),
            ("error", 1),
        ] {
            assert_eq!(say(&json!({"status": status})), code, "{status}");
        }
    }

    #[test]
    fn names_and_folders_read_plainly() {
        assert_eq!(folder_name("Fate/Zero"), "Fate Zero");
        assert_eq!(folder_name(" .. "), "Show");
        assert_eq!(base_name("/media/anime/Frieren/"), "Frieren");
        assert_eq!(
            dedupe(vec![
                "Frieren".into(),
                "frieren!".into(),
                "".into(),
                "Sousou".into()
            ]),
            vec!["Frieren".to_string(), "Sousou".to_string()]
        );
        assert_eq!(fnv("a"), fnv("a"));
        assert_ne!(fnv("a"), fnv("b"));
    }
}
