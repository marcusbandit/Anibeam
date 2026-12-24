//! Every read the app asks through the door, against a library big on purpose: 1500 series
//! and about 20 000 files, spread over the phone and three computers, every name invented.
//! For each ask it prints the time, the SQL statements run, the rows they returned, the
//! rows SQLite stepped through in full scans, and the bytes that cross JNI.
//!
//! ```bash
//! cargo bench --locked --bench reads            # the table
//! BENCH_SQL=1 cargo bench --locked --bench reads  # and each ask's statements
//! BENCH_PLAN=1 cargo bench --locked --bench reads # and every statement that scans a table
//! ```
//!
//! A later change runs it again and compares. Writes and network asks (`find`,
//! `discover-search`, `discover-airing`, the host actions, `settings-set`, `show-dates`, the
//! player) are left out.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam::door;
use anibeam_core::{Call, Core, Reply, Tab};
use anibeam_host_api as wire;
use rusqlite::{Connection, ffi, params};

const TITLES: usize = 1500;
const DAY: i64 = 86400;
/// Runs of each ask, cold and warm; the table shows the fastest of each, which a busy box
/// disturbs least.
const COLD: usize = 9;
const WARM: usize = 9;

// ---------------------------------------------------------------------------------------
// Counting SQL: every connection any thread opens gets a trace that counts statements,
// the rows they return and the rows full scans stepped through.

static QUERIES: AtomicU64 = AtomicU64::new(0);
static ROWS: AtomicU64 = AtomicU64::new(0);
static SCANNED: AtomicU64 = AtomicU64::new(0);
static KEEP_SQL: AtomicBool = AtomicBool::new(false);
static SQL: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());

unsafe extern "C" fn trace(kind: c_uint, _: *mut c_void, p: *mut c_void, x: *mut c_void) -> c_int {
    match kind {
        ffi::SQLITE_TRACE_STMT => {
            // SAFETY: for a statement trace X is its SQL text, NUL ended.
            let text = unsafe { CStr::from_ptr(x as *const c_char) }.to_string_lossy();
            // A trigger's statements come prefixed with "--"; they belong to the write
            if !text.starts_with("--") {
                QUERIES.fetch_add(1, Relaxed);
                if KEEP_SQL.load(Relaxed) {
                    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    *SQL.lock().unwrap().entry(one).or_default() += 1;
                }
            }
        }
        ffi::SQLITE_TRACE_ROW => {
            ROWS.fetch_add(1, Relaxed);
        }
        ffi::SQLITE_TRACE_PROFILE => {
            // SAFETY: for a profile trace P is the statement that just ran.
            let stmt = p as *mut ffi::sqlite3_stmt;
            let full =
                unsafe { ffi::sqlite3_stmt_status(stmt, ffi::SQLITE_STMTSTATUS_FULLSCAN_STEP, 1) };
            SCANNED.fetch_add(full as u64, Relaxed);
        }
        _ => {}
    }
    0
}

unsafe extern "C" fn on_open(
    db: *mut ffi::sqlite3,
    _: *mut *mut c_char,
    _: *const ffi::sqlite3_api_routines,
) -> c_int {
    let mask =
        (ffi::SQLITE_TRACE_STMT | ffi::SQLITE_TRACE_ROW | ffi::SQLITE_TRACE_PROFILE) as c_uint;
    // SAFETY: `db` is the connection SQLite is opening.
    unsafe { ffi::sqlite3_trace_v2(db, mask, Some(trace), std::ptr::null_mut()) };
    ffi::SQLITE_OK
}

fn count_sql() {
    // SAFETY: registered once, before any connection opens.
    unsafe { ffi::sqlite3_auto_extension(Some(on_open)) };
}

#[derive(Clone, Copy, Default)]
struct Counts {
    queries: u64,
    rows: u64,
    scanned: u64,
}

fn counts() -> Counts {
    Counts {
        queries: QUERIES.load(Relaxed),
        rows: ROWS.load(Relaxed),
        scanned: SCANNED.load(Relaxed),
    }
}

impl std::ops::Sub for Counts {
    type Output = Counts;
    fn sub(self, o: Counts) -> Counts {
        Counts {
            queries: self.queries - o.queries,
            rows: self.rows - o.rows,
            scanned: self.scanned - o.scanned,
        }
    }
}

// ---------------------------------------------------------------------------------------
// The library: invented titles, deterministic, the same every run.

const FIRST: [&str; 24] = [
    "Lantern", "Harbor", "Velvet", "Iron", "Paper", "Quiet", "Orbit", "Copper", "Hollow", "Amber",
    "Cinder", "Marble", "Signal", "Willow", "Static", "Comet", "Ember", "Glass", "Meadow", "Rust",
    "Silver", "Thistle", "Vapor", "Zephyr",
];
const SECOND: [&str; 16] = [
    "Garden",
    "Academy",
    "Express",
    "Frontier",
    "Parade",
    "Workshop",
    "Lighthouse",
    "Circuit",
    "Bakery",
    "Orchestra",
    "Station",
    "Archive",
    "Kingdom",
    "District",
    "Voyage",
    "Club",
];
const THIRD: [&str; 6] = ["", " Chronicle", " Days", " Tales", " Zero", " Revival"];
const GENRES: [&str; 10] = [
    "Action",
    "Comedy",
    "Drama",
    "Fantasy",
    "Mystery",
    "Romance",
    "Sci-Fi",
    "Slice of Life",
    "Sports",
    "Thriller",
];

#[derive(Clone)]
struct Title {
    i: usize,
    anilist: u64,
    name: String,
    movie: bool,
    episodes: u32,
    /// How many are out: all of them unless it is airing.
    out: u32,
    releasing: bool,
    /// When episode 1 aired.
    began: i64,
    score: u32,
    year: u32,
    season: &'static str,
}

fn titles(now: i64) -> Vec<Title> {
    (0..TITLES)
        .map(|i| {
            let movie = i % 11 == 0;
            let episodes = if movie {
                1
            } else {
                [12, 13, 12, 24, 12, 13, 10, 6][i % 8]
            };
            let releasing = !movie && i % 9 == 0;
            let out = if releasing { episodes / 2 } else { episodes };
            let began = if releasing {
                now - i64::from(out) * 7 * DAY + DAY
            } else {
                now - (400 + i as i64 * 3) * DAY
            };
            Title {
                i,
                anilist: 200_000 + i as u64,
                name: format!(
                    "{} {}{}",
                    FIRST[i % FIRST.len()],
                    SECOND[(i / FIRST.len()) % SECOND.len()],
                    THIRD[(i / (FIRST.len() * SECOND.len())) % THIRD.len()]
                ),
                movie,
                episodes,
                out,
                releasing,
                began,
                score: 50 + (i as u32 * 37) % 45,
                year: 1995 + (i as u32 % 31),
                season: ["WINTER", "SPRING", "SUMMER", "FALL"][i % 4],
            }
        })
        .collect()
}

/// Which titles each place holds. Every title is somewhere; many are in two places.
fn on_desk(t: &Title) -> bool {
    t.i < 950
}
fn on_server(t: &Title) -> bool {
    (500..1350).contains(&t.i)
}
fn on_laptop(t: &Title) -> bool {
    (1350..1440).contains(&t.i) || t.i.is_multiple_of(25)
}
fn on_phone(t: &Title) -> bool {
    t.i >= 1440 || t.i.is_multiple_of(15)
}

/// What the person's tracker says: a list over half the titles.
fn listed(t: &Title) -> Option<(&'static str, u32)> {
    if !t.i.is_multiple_of(2) {
        return None;
    }
    Some(match t.i % 10 {
        0 => ("CURRENT", t.out.saturating_sub(2 + (t.i as u32 % 3))),
        2 | 4 => ("COMPLETED", t.episodes),
        6 => ("PLANNING", 0),
        _ => ("PAUSED", t.out / 3),
    })
}

fn progress(t: &Title) -> u32 {
    listed(t).map(|(_, p)| p).unwrap_or(0)
}

/// The phone's own database: its downloads, the metadata of every title, the tracker's
/// list, history and resume points.
fn fill_phone(db: &Path, library: &Path, titles: &[Title], now: i64) -> (usize, usize) {
    let mut c = Connection::open(db).unwrap();
    let tx = c.transaction().unwrap();
    let (mut series, mut files) = (0, 0);
    tx.execute(
        "INSERT OR IGNORE INTO sources (id, path, available, added_at, scanned_at) VALUES (1, ?1, 1, ?2, ?2)",
        params![library.to_string_lossy(), now - 300 * DAY],
    )
    .unwrap();
    tx.execute(
        "INSERT OR REPLACE INTO tracker_accounts (profile_id, tracker, user_id, username, connected_at, synced_at, progress_fetched_at, secret_store)
         VALUES (1, 'anilist', 1, 'example', ?1, ?1, ?1, 'file')",
        params![now - DAY],
    )
    .unwrap();
    for t in titles {
        let genres = format!(r#"["{}","{}"]"#, GENRES[t.i % 10], GENRES[(t.i / 10) % 10]);
        tx.execute(
            "INSERT INTO anilist_media (id, media_type, title_romaji, title_english, synonyms, format, status, season, year,
                episodes, duration, description, average_score, genres, studio, cover_url, banner_url, fetched_at, relations_fetched_at, airing_refreshed_at)
             VALUES (?1, 'ANIME', ?2, ?2, '[]', ?3, ?4, ?5, ?6, ?7, 24, ?8, ?9, ?10, 'Studio Example', ?11, ?12, ?13, ?13, ?13)",
            params![
                t.anilist as i64,
                t.name,
                if t.movie { "MOVIE" } else if t.i % 17 == 0 { "OVA" } else { "TV" },
                if t.releasing { "RELEASING" } else { "FINISHED" },
                t.season,
                t.year,
                t.episodes,
                format!("An invented story about {} and the people in it.", t.name),
                t.score,
                genres,
                format!("https://img.example.com/cover/{}.jpg", t.anilist),
                format!("https://img.example.com/banner/{}.jpg", t.anilist),
                now - DAY,
            ],
        )
        .unwrap();
        // Every cover and banner already in the image cache, so no read asks for a fill
        for (kind, bytes) in [("cover", 92_000), ("banner", 140_000)] {
            tx.execute(
                "INSERT INTO images (url, path, bytes, fetched_at, used_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![
                    format!("https://img.example.com/{kind}/{}.jpg", t.anilist),
                    format!("{:02x}/{kind}-{}.jpg", t.i % 256, t.anilist),
                    bytes,
                    now - DAY,
                ],
            )
            .unwrap();
        }
        if t.releasing {
            for n in 1..=t.episodes {
                tx.execute(
                    "INSERT INTO anilist_episodes (anilist_id, number, aired_at) VALUES (?1, ?2, ?3)",
                    params![t.anilist as i64, n, t.began + i64::from(n - 1) * 7 * DAY],
                )
                .unwrap();
            }
        }
        if let Some((status, progress)) = listed(t) {
            tx.execute(
                "INSERT INTO tracker_entries (profile_id, tracker, media_id, status, progress, score, updated_at, fetched_at)
                 VALUES (1, 'anilist', ?1, ?2, ?3, ?4, ?5, ?6)",
                params![t.anilist as i64, status, progress, (t.score / 10) as f64, now - t.i as i64 * 3600, now - 60],
            )
            .unwrap();
        }
    }
    // A franchise of three, sequel after sequel
    for t in titles.iter().filter(|t| t.i % 3 != 2 && t.i + 1 < TITLES) {
        tx.execute(
            "INSERT INTO relations (from_id, to_id, relation) VALUES (?1, ?2, 'SEQUEL'), (?2, ?1, 'PREQUEL')",
            params![t.anilist as i64, t.anilist as i64 + 1],
        )
        .unwrap();
    }
    for t in titles.iter().filter(|t| on_phone(t)) {
        let path = library.join(&t.name);
        tx.execute(
            "INSERT INTO series (source_id, kind, path, folder_name, added_at, provider, anilist_id, confirmed, matched_at)
             VALUES (1, ?1, ?2, ?3, ?4, 'anilist', ?5, 1, ?4)",
            params![
                if t.movie { "movie" } else { "show" },
                path.to_string_lossy(),
                t.name,
                now - (t.i as i64 % 90) * DAY,
                t.anilist as i64
            ],
        )
        .unwrap();
        let id = tx.last_insert_rowid();
        series += 1;
        let seen = progress(t);
        for n in 1..=t.out {
            let file = path.join(format!("{} - {n:02} (1080p).mkv", t.name));
            tx.execute(
                "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, seen_at)
                 VALUES (?1, ?2, 734003200, ?3, 'episode', ?4, ?5, ?6, ?3)",
                params![id, file.to_string_lossy(), now - (t.i as i64 % 90) * DAY, f64::from(n), format!("Episode {n}"), n.to_string()],
            )
            .unwrap();
            files += 1;
            if n <= seen {
                tx.execute(
                    "INSERT INTO completed (profile_id, series_id, episode_key, at) VALUES (1, ?1, ?2, ?3)",
                    params![id, n.to_string(), now - (t.i as i64) * 3600 - i64::from(n) * 60],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO watch_log (profile_id, series_id, episode_key, at, how) VALUES (1, ?1, ?2, ?3, 'played')",
                    params![id, n.to_string(), now - (t.i as i64) * 3600 - i64::from(n) * 60],
                )
                .unwrap();
            }
        }
        if seen > 0 && seen < t.out {
            tx.execute(
                "INSERT INTO views (profile_id, series_id, episode_key, at) VALUES (1, ?1, ?2, ?3)",
                params![id, (seen + 1).to_string(), now - (t.i as i64) * 3600],
            )
            .unwrap();
            if t.i % 2 == 0 {
                tx.execute(
                    "INSERT INTO resume_points (profile_id, series_id, episode_key, position, duration, at) VALUES (1, ?1, ?2, 600, 1420, ?3)",
                    params![id, (seen + 1).to_string(), now - (t.i as i64) * 3600],
                )
                .unwrap();
            }
        }
    }
    tx.commit().unwrap();
    (series, files)
}

/// One computer's snapshot, as its host would serve it.
fn snapshot(
    name: &str,
    titles: &[Title],
    holds: fn(&Title) -> bool,
    now: i64,
) -> (wire::Snapshot, usize) {
    let mut files = 0;
    let series = titles
        .iter()
        .filter(|t| holds(t))
        .map(|t| {
            let seen = progress(t);
            let episodes: Vec<wire::Episode> = (1..=t.out)
                .map(|n| wire::Episode {
                    key: n.to_string(),
                    file: Some(t.i as u64 * 1000 + u64::from(n)),
                    number: f64::from(n),
                    season: None,
                    code: format!("E{n:02}"),
                    title: None,
                    watched: n <= seen,
                    aired_at: Some(t.began + i64::from(n - 1) * 7 * DAY),
                    ..Default::default()
                })
                .collect();
            files += episodes.len();
            let upcoming: Vec<wire::Airing> = if t.releasing {
                (t.out + 1..=t.episodes)
                    .map(|n| wire::Airing {
                        episode: n,
                        season: None,
                        at: t.began + i64::from(n - 1) * 7 * DAY,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            wire::Series {
                id: t.i as u64 + 1,
                kind: if t.movie {
                    wire::Kind::Movie
                } else {
                    wire::Kind::Show
                },
                title: t.name.clone(),
                titles: wire::Titles {
                    romaji: Some(t.name.clone()),
                    english: Some(t.name.clone()),
                    native: None,
                },
                status: Some(if t.releasing { "Releasing" } else { "Finished" }.into()),
                format: Some(if t.movie { "MOVIE" } else { "TV" }.into()),
                year: Some(t.year),
                season: Some(format!("{} {}", t.season, t.year)),
                anilist_id: Some(t.anilist),
                mal_id: None,
                tvmaze_id: None,
                total_episodes: Some(t.episodes),
                episodes_on_disk: u64::from(t.out),
                progress: listed(t).map(|(_, p)| p),
                next_airing: upcoming.first().cloned(),
                upcoming,
                poster: Some(format!("p{}", t.i)),
                episodes,
                added_at: now - (t.i as i64 % 200) * DAY,
                latest_activity_at: now - (t.i as i64 % 50) * DAY,
                last_watched_at: (seen > 0).then(|| now - t.i as i64 * 3600),
                genres: vec![GENRES[t.i % 10].into(), GENRES[(t.i / 10) % 10].into()],
                score: Some(f64::from(t.score) / 10.0),
                ..Default::default()
            }
        })
        .collect();
    let snap = wire::Snapshot {
        api: wire::API_VERSION,
        host: name.into(),
        version: "3.0.0".into(),
        generated_at: now,
        series,
        subscriptions: Vec::new(),
        torrents: Some(Vec::new()),
        problems: Vec::new(),
    };
    (snap, files)
}

/// A computer on loopback that answers a hello and a snapshot, and no poster.
fn serve(name: &'static str, snap: wire::Snapshot) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let hello = serde_json::to_vec(&serde_json::json!({
        "app": wire::APP,
        "api": wire::API_VERSION,
        "version": "3.0.0",
        "host": name,
        "now": anibeam_core::time::now_secs(),
    }))
    .unwrap();
    let snap = Arc::new(serde_json::to_vec(&snap).unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (hello, snap) = (hello.clone(), snap.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                let _ = reader.read_line(&mut line);
                // The rest of the request
                let mut skip = String::new();
                while reader.read_line(&mut skip).map(|n| n > 2).unwrap_or(false) {
                    skip.clear();
                }
                let path = line.split_whitespace().nth(1).unwrap_or("");
                let (status, body): (&str, &[u8]) = if path == wire::HELLO {
                    ("200 OK", &hello)
                } else if path == wire::SNAPSHOT {
                    ("200 OK", &snap)
                } else {
                    ("404 Not Found", b"")
                };
                let mut out = &stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = out.write_all(body);
            });
        }
    });
    base
}

// ---------------------------------------------------------------------------------------

struct Row {
    name: String,
    /// The first read after a change: nothing kept from an earlier read.
    cold: Duration,
    /// A read that follows in the same beat.
    warm: Duration,
    sent: usize,
    back: usize,
    cold_counts: Counts,
    warm_counts: Counts,
    ok: bool,
}

fn once(core: &Core, name: &str, body: &str) -> (Duration, Counts, Vec<u8>) {
    let before = counts();
    let t = Instant::now();
    let answer = door::ask(core, name, body.as_bytes());
    (t.elapsed(), counts() - before, answer)
}

fn measure(core: &Core, label: &str, name: &str, body: &str) -> Row {
    let show_sql = std::env::var_os("BENCH_SQL").is_some();
    let plan = std::env::var_os("BENCH_PLAN").is_some();
    core.set_snapshot_cache(false);
    if show_sql {
        SQL.lock().unwrap().clear();
    }
    KEEP_SQL.store(show_sql || plan, Relaxed);
    let (mut cold, cold_counts, answer) = once(core, name, body);
    KEEP_SQL.store(false, Relaxed);
    for _ in 1..COLD {
        cold = cold.min(once(core, name, body).0);
    }
    let ok = answer.first() == Some(&door::OK);
    if !ok {
        eprintln!("{label}: {}", String::from_utf8_lossy(&answer[1..]));
    }
    if show_sql {
        let sql = SQL.lock().unwrap();
        eprintln!("--- {label}: {} statements", cold_counts.queries);
        for (text, n) in sql.iter() {
            let short: String = text.chars().take(160).collect();
            eprintln!("  {n:>5}x {short}");
        }
    }
    // As the app runs: one load kept for the reads of a beat
    core.set_snapshot_cache(true);
    let _ = door::ask(core, name, body.as_bytes());
    let mut warm_counts = Counts::default();
    let mut warm = Duration::MAX;
    for _ in 0..WARM {
        let (t, c, _) = once(core, name, body);
        warm_counts = c;
        warm = warm.min(t);
    }
    Row {
        name: label.into(),
        cold,
        warm,
        sent: name.len() + body.len(),
        back: answer.len(),
        cold_counts,
        warm_counts,
        ok,
    }
}

/// Every statement the asks ran whose plan steps through a whole table or sorts in a
/// temporary tree, with the plan's lines that say so.
fn plans(db: &Path) {
    let c = Connection::open(db).unwrap();
    for text in SQL.lock().unwrap().keys() {
        let Ok(mut stmt) = c.prepare(&format!("EXPLAIN QUERY PLAN {text}")) else {
            continue;
        };
        let lines: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(3))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default();
        let bad: Vec<&String> = lines
            .iter()
            .filter(|l| {
                (l.starts_with("SCAN ") && !l.contains("CONSTANT ROW")) || l.contains("TEMP B-TREE")
            })
            .collect();
        if !bad.is_empty() {
            let short: String = text.chars().take(200).collect();
            println!("- `{short}`");
            for l in bad {
                println!("  - {l}");
            }
        }
    }
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

fn main() {
    // `cargo bench` passes `--bench`; nothing to filter
    count_sql();
    let started = Instant::now();
    let dir = std::env::temp_dir().join(format!("anibeam-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let now = anibeam_core::time::now_secs();
    let titles = titles(now);

    let core = anibeam::open::core(&dir).unwrap();
    let db = anibeam_core::CorePaths::under(&dir.canonicalize().unwrap().join("core")).db_path();
    let library = dir.join(anibeam::open::LIBRARY_DIR).canonicalize().unwrap();
    // Adding the library folder started a scan of it, empty; one that ended after the
    // writes below would call every series missing
    let scanned = Instant::now();
    while Connection::open(&db)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM sources WHERE scanned_at IS NULL",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
        > 0
    {
        assert!(
            scanned.elapsed() < Duration::from_secs(30),
            "the first scan ends"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let (phone_series, phone_files) = fill_phone(&db, &library, &titles, now);

    let mut bases = Vec::new();
    let mut host_files = 0;
    for (name, holds) in [
        ("Desk", on_desk as fn(&Title) -> bool),
        ("Server", on_server),
        ("Laptop", on_laptop),
    ] {
        let (snap, files) = snapshot(name, &titles, holds, now);
        host_files += files;
        bases.push(serve(name, snap));
    }
    // A read that misses a computer is read again: every number below assumes all three
    for _ in 0..5 {
        core.read_host_libraries(bases.clone());
        if core.host().libraries.libraries().len() == bases.len() {
            break;
        }
    }
    assert_eq!(
        core.host().libraries.libraries().len(),
        bases.len(),
        "every computer read"
    );
    let cards = match core.call(Call::ListLibrary {
        tab: Tab::All,
        query: String::new(),
        sort: anibeam_core::Sort::Alpha,
        direction: anibeam_core::Direction::Asc,
        reveal_hidden: false,
    }) {
        Ok(Reply::Library { series, .. }) => series,
        other => panic!("ListLibrary: {other:?}"),
    };
    let generated = started.elapsed();
    println!(
        "library: {} series on the phone with {} files, {} on three computers with {} files; {} cards in All; made in {} ms",
        phone_series,
        phone_files,
        TITLES,
        host_files,
        cards.len(),
        generated.as_millis()
    );

    let local = cards
        .iter()
        .find(|c| c.id < anibeam_core::library::overlay::REMOTE && c.places.len() > 1)
        .map(|c| c.id)
        .unwrap();
    let remote = cards
        .iter()
        .find(|c| c.id >= anibeam_core::library::overlay::REMOTE)
        .map(|c| c.id)
        .unwrap();
    let anilist = titles[3].anilist;
    let today = now - now.rem_euclid(DAY);
    let week: Vec<String> = (0..=7).map(|d| (today + d * DAY).to_string()).collect();
    let month: Vec<String> = (0..=35)
        .map(|d| (today - 7 * DAY + d * DAY).to_string())
        .collect();
    let asks: Vec<(&str, &str, String)> = vec![
        ("home", "home", "{}".into()),
        ("library All", "library", r#"{"tab":"All"}"#.into()),
        (
            "library Series by score",
            "library",
            r#"{"tab":"Series","sort":"CommunityScore","direction":"Desc"}"#.into(),
        ),
        (
            "library Related",
            "library",
            r#"{"tab":"All","arrange":"Related"}"#.into(),
        ),
        (
            "library Season",
            "library",
            r#"{"tab":"All","arrange":"Season"}"#.into(),
        ),
        (
            "library query",
            "library",
            r#"{"tab":"All","query":"harbor"}"#.into(),
        ),
        (
            "show here and away",
            "show",
            format!(r#"{{"series":{local}}}"#),
        ),
        (
            "show away only",
            "show",
            format!(r#"{{"series":{remote}}}"#),
        ),
        (
            "show-rows",
            "show-rows",
            format!(r#"{{"series":{local},"from":0}}"#),
        ),
        (
            "show-family",
            "show-family",
            format!(r#"{{"series":{local}}}"#),
        ),
        ("listing", "listing", format!(r#"{{"anilist":{anilist}}}"#)),
        (
            "schedule week",
            "schedule",
            format!(r#"{{"days":[{}]}}"#, week.join(",")),
        ),
        (
            "schedule month, all",
            "schedule",
            format!(r#"{{"all":true,"days":[{}]}}"#, month.join(",")),
        ),
        (
            "schedule-file",
            "schedule-file",
            format!(r#"{{"series":{local},"episode":1}}"#),
        ),
        ("discover-lists", "discover-lists", "{}".into()),
        (
            "discover-next",
            "discover-next",
            format!(r#"{{"series":{local}}}"#),
        ),
        (
            "discover-stats",
            "discover-stats",
            r#"{"utc_offset":0}"#.into(),
        ),
        ("discover-recommended", "discover-recommended", "{}".into()),
        ("remove", "remove", format!(r#"{{"series":{local}}}"#)),
        ("hosts", "hosts", "{}".into()),
        ("downloads", "downloads", "{}".into()),
        ("downloads.storage", "downloads.storage", "{}".into()),
        ("settings", "settings", r#"{"version":"3.0.0"}"#.into()),
        ("news", "news", r#"{"version":"3.0.0"}"#.into()),
        ("whats-new", "whats-new", r#"{"version":"3.0.0"}"#.into()),
        ("log", "log", "{}".into()),
        ("activity", "activity", "{}".into()),
        ("info", "info", "{}".into()),
        ("call GetPreferences", "call", r#""GetPreferences""#.into()),
    ];
    let rows: Vec<Row> = asks
        .iter()
        .map(|(label, name, body)| measure(&core, label, name, body))
        .collect();

    println!();
    println!(
        "| ask | cold ms | warm ms | queries | rows | scanned | warm queries | bytes in | bytes out |"
    );
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for r in &rows {
        println!(
            "| {}{} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.name,
            if r.ok { "" } else { " (refused)" },
            ms(r.cold),
            ms(r.warm),
            r.cold_counts.queries,
            r.cold_counts.rows,
            r.cold_counts.scanned,
            r.warm_counts.queries,
            r.sent,
            r.back
        );
    }
    // Where a warm Library read goes, piece by piece
    core.set_snapshot_cache(true);
    let fastest = |f: &dyn Fn()| {
        f();
        (0..WARM)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed()
            })
            .min()
            .unwrap()
    };
    let list = || Call::ListLibrary {
        tab: Tab::All,
        query: String::new(),
        sort: anibeam_core::Sort::Alpha,
        direction: anibeam_core::Direction::Asc,
        reveal_hidden: false,
    };
    let every = anibeam_core::library::reads::all_cards(core.library()).unwrap();
    let mut here: Vec<_> = every
        .iter()
        .filter(|c| c.id < anibeam_core::library::overlay::REMOTE)
        .cloned()
        .collect();
    for c in &mut here {
        c.places.clear();
    }
    let hosts = core.host().libraries.libraries();
    let parts: [(&str, &dyn Fn()); 6] = [
        ("clone every card", &|| {
            let _ = std::hint::black_box(every.clone());
        }),
        ("lay the hosts over the phone's cards", &|| {
            let mut cards = here.clone();
            anibeam_core::library::overlay::overlay_cards(
                &mut cards,
                &hosts,
                std::time::SystemTime::now(),
            );
            std::hint::black_box(cards);
        }),
        ("every card, hosts laid over", &|| {
            let _ = anibeam_core::library::reads::all_cards(core.library());
        }),
        ("call ListLibrary", &|| {
            let _ = core.call(list());
        }),
        ("call ListLibrary, as JSON", &|| {
            let _ = door::ask(&core, "call", &serde_json::to_vec(&list()).unwrap());
        }),
        ("library", &|| {
            let _ = door::ask(&core, "library", br#"{"tab":"All"}"#);
        }),
    ];
    // Where a batch of Continue goes
    let sixteen: Vec<u64> = every
        .iter()
        .filter(|c| c.id < anibeam_core::library::overlay::REMOTE)
        .take(16)
        .map(|c| c.id)
        .collect();
    let store = &core.services().store;
    let images = core.services().paths.images_dir();
    use anibeam_core::library::{franchises, seasons, snapshot::Snapshot};
    let batch: [(&str, &dyn Fn()); 6] = [
        ("series_to_play, 16", &|| {
            let _ = core.series_to_play(&sixteen);
        }),
        ("scoped load of 16", &|| {
            let _ = store
                .read(|c| Snapshot::load(c, &images, std::time::SystemTime::now(), Some(&sixteen)));
        }),
        ("scoped load of 1", &|| {
            let _ = store.read(|c| {
                Snapshot::load(
                    c,
                    &images,
                    std::time::SystemTime::now(),
                    Some(&sixteen[..1]),
                )
            });
        }),
        ("whole-library franchises", &|| {
            let _ = store.read(|c| franchises::load(c, anibeam_core::TitleLanguage::Romaji));
        }),
        ("whole-library seasons", &|| {
            let _ = store.read(seasons::load);
        }),
        ("whole-library load", &|| {
            let _ = store.read(|c| Snapshot::load(c, &images, std::time::SystemTime::now(), None));
        }),
    ];
    println!();
    println!("| a Continue batch | ms |");
    println!("| --- | ---: |");
    for (label, f) in batch {
        println!("| {label} | {} |", ms(fastest(f)));
    }

    println!();
    println!("| a warm Library read | ms |");
    println!("| --- | ---: |");
    for (label, f) in parts {
        println!("| {label} | {} |", ms(fastest(f)));
    }

    if std::env::var_os("BENCH_PLAN").is_some() {
        println!();
        println!("Statements that scan or sort:");
        plans(&db);
    }
    println!();
    println!("whole run {} s", started.elapsed().as_secs());
    core.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
