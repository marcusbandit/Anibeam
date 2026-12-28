//! Settings: every choice the phone has, read in one ask and changed in another.
//!
//! The choices live where the Slint app kept them, so an update keeps them: the core's own
//! preferences, subtitle defaults, skips and rolling downloads, and beside the core's folder
//! `phone.json` (downloads, streaming, what was read), `language.json` and `update.json`.
//! Those files are rewritten with what they held, so a field this build does not know stays.

use std::path::{Path, PathBuf};

use anibeam_core::changelog::{self, Seen, WhatsNew};
use anibeam_core::i18n::Lang;
use anibeam_core::{
    AssOverride, Call, Core, CoreError, Preferences, Reply, RollingSettings,
    Settings as CoreSettings, Tracker, TrackerAccount, TrackerState,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The phone's own patch notes, apps/android/CHANGELOG.md, built in.
const NOTES: &str = include_str!("../../../CHANGELOG.md");

/// Where the Slint app kept its files: the folder that holds the core's.
pub(crate) fn files(core: &Core) -> Result<PathBuf, CoreError> {
    match core.call(Call::About)? {
        // `files/core/data`: two up is `files`
        Reply::About { about } => Path::new(&about.data_dir)
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .ok_or_else(|| CoreError::internal("no files folder above the core")),
        _ => Err(CoreError::internal("About answered something else")),
    }
}

pub(crate) fn load(dir: &Path, name: &str) -> Map<String, Value> {
    std::fs::read(dir.join(name))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

fn keep(dir: &Path, name: &str, map: Map<String, Value>) -> Result<(), CoreError> {
    let bytes = serde_json::to_vec_pretty(&Value::Object(map))
        .map_err(|e| CoreError::internal(e.to_string()))?;
    anibeam_core::atomic_file::write_private(&dir.join(name), bytes)
        .map_err(|e| CoreError::internal(e.to_string()))
}

fn flag(map: &Map<String, Value>, key: &str, or: bool) -> bool {
    map.get(key).and_then(Value::as_bool).unwrap_or(or)
}

/// `phone.json`'s downloads, streaming and notes, with the Slint app's defaults.
struct Phone(Map<String, Value>);

impl Phone {
    fn wifi_only(&self) -> bool {
        flag(&self.0, "wifi_only", true)
    }
    fn cap_on(&self) -> bool {
        flag(&self.0, "limit_on", false)
    }
    fn cap_gb(&self) -> f64 {
        self.0
            .get("limit_gb")
            .and_then(Value::as_f64)
            .unwrap_or(SUGGESTED_CAP_GB)
    }
    fn quality(&self) -> Quality {
        self.0
            .get("stream_quality")
            .and_then(|v| Quality::deserialize(v).ok())
            .unwrap_or_default()
    }
    /// What's new as read so far, for a build whose notes are `version`'s.
    fn seen(&self, version: &str) -> Seen {
        self.0
            .get("notes")
            .and_then(|v| Seen::deserialize(v).ok())
            .unwrap_or_default()
            .on(version)
    }
}

/// 12 episodes at about 1.5 GB each, as the Slint app offers.
pub const SUGGESTED_CAP_GB: f64 = 18.0;

/// How an episode from a computer plays, as `phone.json` has kept it since the Slint app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    #[default]
    Auto,
    Original,
    P1080,
    P720,
    P480,
}

#[derive(Debug, Serialize)]
pub struct Account {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    on: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Unix seconds of the last sync.
    #[serde(skip_serializing_if = "Option::is_none")]
    synced: Option<u64>,
    /// This build can sign in to it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    can: bool,
}

impl From<&TrackerAccount> for Account {
    fn from(a: &TrackerAccount) -> Account {
        Account {
            on: a.connected,
            name: a.username.clone().filter(|n| !n.is_empty()),
            synced: a
                .last_sync
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
            can: !a.client_id.is_empty() || a.bundled_credentials,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Language {
    code: &'static str,
    /// In itself: "Dansk".
    name: &'static str,
}

/// What the Settings pages draw, all of it: a few hundred bytes.
#[derive(Debug, Serialize)]
pub struct Read {
    main: Tracker,
    anilist: Account,
    mal: Account,
    on_hold: bool,
    on_hold_days: u32,
    mark_after: bool,
    airing_time: bool,
    subs: Vec<String>,
    audio: Vec<String>,
    subs_scale: f64,
    styled: AssOverride,
    skip_intro: bool,
    skip_outro: bool,
    quality: Quality,
    episodes_out: bool,
    wifi_only: bool,
    cap_on: bool,
    cap_gb: f64,
    to_computer: bool,
    rolling: RollingSettings,
    images: u64,
    image_bytes: u64,
    /// What the episodes on this phone take, in bytes.
    episodes: u64,
    usage: bool,
    /// A catalog code, or empty to follow the phone.
    language: String,
    languages: Vec<Language>,
    /// The track updates follow.
    nightly: bool,
    /// The newest notes are not read yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    news: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// This build's version, which What's new is read against.
    version: String,
}

/// The version whose notes a build reads: 2.7.0 for `2.7.0-nightly.20270113.41`, since the
/// notes are written per version and compare as three numbers.
fn noted(version: &str) -> String {
    changelog::version_of(version).unwrap_or_else(|| version.to_owned())
}

/// The phone's own settings, and whether this version's notes are not read yet. A fresh
/// install has seen this version's notes, so a later change to phone.json never makes it
/// look like an older install.
fn notes(dir: &Path, version: &str) -> Result<(Phone, bool), CoreError> {
    let used_before = crate_used_before(dir);
    let version = &noted(version);
    let mut phone = Phone(load(dir, "phone.json"));
    // A version main has only just moved to has no lines yet. Counting it as read, or opening
    // it, would keep its notes shut once they are written.
    let written = changelog::has_lines(&changelog::parse(NOTES), version);
    if written && let Some(seen) = phone.seen(version).started(version, used_before) {
        let _held = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let mut kept = load(dir, "phone.json");
        kept.insert(
            "notes".into(),
            serde_json::to_value(seen).unwrap_or_default(),
        );
        keep(dir, "phone.json", kept.clone())?;
        phone = Phone(kept);
    }
    let news = written && phone.seen(version).due(version, used_before);
    Ok((phone, news))
}

/// Whether What's new has notes not read yet, which the app opens once at its start.
#[derive(Debug, Serialize)]
pub struct News {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    news: bool,
}

pub fn news(core: &Core, ask: Ask) -> Result<News, CoreError> {
    let (_, news) = notes(&files(core)?, &ask.version)?;
    Ok(News { news })
}

pub fn read(core: &Core, ask: Ask) -> Result<Read, CoreError> {
    let dir = files(core)?;
    let prefs = preferences(core)?;
    let settings = core_settings(core)?;
    let trackers = match core.call(Call::GetTrackers)? {
        Reply::Trackers { state } => state,
        _ => return Err(CoreError::internal("GetTrackers answered something else")),
    };
    let rolling = match core.call(Call::GetRollingSettings) {
        Ok(Reply::RollingSettings { rolling }) => rolling,
        _ => RollingSettings::default(),
    };
    let (images, image_bytes) = match core.call(Call::GetStorage) {
        Ok(Reply::Storage {
            image_count,
            image_bytes,
        }) => (image_count, image_bytes),
        _ => (0, 0),
    };
    let (phone, news) = notes(&dir, &ask.version)?;
    let TrackerState { main, anilist, mal } = trackers;
    let subs = settings.subtitle_defaults;
    Ok(Read {
        main,
        anilist: (&anilist).into(),
        mal: (&mal).into(),
        on_hold: prefs.on_hold_auto,
        on_hold_days: prefs.on_hold_days,
        mark_after: prefs.track_update_after_watching,
        airing_time: prefs.track_show_airing_time,
        subs: subs.subtitle_languages,
        audio: subs.audio_languages,
        subs_scale: subs.scale,
        styled: subs.ass_override,
        skip_intro: settings.auto_skip.intro,
        skip_outro: settings.auto_skip.outro,
        quality: phone.quality(),
        episodes_out: prefs.episode_notifications,
        wifi_only: phone.wifi_only(),
        cap_on: phone.cap_on(),
        cap_gb: phone.cap_gb(),
        // The same rule Get follows, so the switch shows where Get goes
        to_computer: super::downloads::to_computer(
            phone.0.get("download_to_desk").and_then(Value::as_bool),
            !super::downloads::sendable(core)?.is_empty(),
        ),
        rolling,
        images,
        image_bytes,
        episodes: size_of(&dir.join(crate::open::LIBRARY_DIR)),
        usage: prefs.usage_log,
        language: load(&dir, "language.json")
            .get("pick")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        languages: Lang::ALL
            .iter()
            .map(|l| Language {
                code: l.code(),
                name: l.native_name(),
            })
            .collect(),
        nightly: flag(&load(&dir, "update.json"), "nightly", false),
        news,
    })
}

/// The Slint app wrote `phone.json` on its first run, so a phone that has one was in use
/// before the notes existed for it.
fn crate_used_before(dir: &Path) -> bool {
    dir.join("phone.json").exists()
}

fn preferences(core: &Core) -> Result<Preferences, CoreError> {
    match core.call(Call::GetPreferences)? {
        Reply::Preferences { preferences } => Ok(preferences),
        _ => Err(CoreError::internal(
            "GetPreferences answered something else",
        )),
    }
}

fn core_settings(core: &Core) -> Result<CoreSettings, CoreError> {
    match core.call(Call::GetSettings)? {
        Reply::Settings { settings } => Ok(settings),
        _ => Err(CoreError::internal("GetSettings answered something else")),
    }
}

/// Bytes under `dir`, links not followed. A phone's library is a few hundred files.
fn size_of(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size_of(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// One or more choices changed. Each field given is applied; the rest stay as they are.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Change {
    on_hold: Option<bool>,
    on_hold_days: Option<u32>,
    mark_after: Option<bool>,
    airing_time: Option<bool>,
    episodes_out: Option<bool>,
    usage: Option<bool>,
    subs: Option<Vec<String>>,
    audio: Option<Vec<String>>,
    subs_scale: Option<f64>,
    styled: Option<AssOverride>,
    skip_intro: Option<bool>,
    skip_outro: Option<bool>,
    quality: Option<Quality>,
    wifi_only: Option<bool>,
    cap_on: Option<bool>,
    cap_gb: Option<f64>,
    to_computer: Option<bool>,
    rolling: Option<RollingSettings>,
    language: Option<String>,
    nightly: Option<bool>,
    /// What's new was read, for this version.
    read_notes: Option<String>,
    /// Onboarding ran to its end, or was closed.
    onboarded: Option<bool>,
}

/// One change at a time: each reads, edits and writes whole preferences and files.
static FILES: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn change(core: &Core, c: Change) -> Result<(), CoreError> {
    let _held = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let dir = files(core)?;

    if c.on_hold.is_some()
        || c.on_hold_days.is_some()
        || c.mark_after.is_some()
        || c.airing_time.is_some()
        || c.episodes_out.is_some()
        || c.usage.is_some()
    {
        let mut p = preferences(core)?;
        set(&mut p.on_hold_auto, c.on_hold);
        set(&mut p.on_hold_days, c.on_hold_days.map(|d| d.clamp(1, 365)));
        set(&mut p.track_update_after_watching, c.mark_after);
        set(&mut p.track_show_airing_time, c.airing_time);
        set(&mut p.episode_notifications, c.episodes_out);
        set(&mut p.usage_log, c.usage);
        core.call(Call::SetPreferences { preferences: p })?;
    }

    if c.subs.is_some() || c.audio.is_some() || c.subs_scale.is_some() || c.styled.is_some() {
        let mut d = core_settings(core)?.subtitle_defaults;
        set(&mut d.subtitle_languages, c.subs);
        set(&mut d.audio_languages, c.audio);
        set(&mut d.scale, c.subs_scale.map(|s| s.clamp(0.5, 3.0)));
        set(&mut d.ass_override, c.styled);
        core.call(Call::SetSubtitleDefaults { defaults: d })?;
    }

    if c.skip_intro.is_some() || c.skip_outro.is_some() {
        let mut skip = core_settings(core)?.auto_skip;
        set(&mut skip.intro, c.skip_intro);
        set(&mut skip.outro, c.skip_outro);
        core.call(Call::SetAutoSkip {
            intro: skip.intro,
            outro: skip.outro,
        })?;
    }

    if let Some(rolling) = c.rolling {
        core.call(Call::SetRollingSettings { rolling })?;
    }

    let mut phone = load(&dir, "phone.json");
    let before = phone.clone();
    let put = |m: &mut Map<String, Value>, key: &str, v: Option<Value>| {
        if let Some(v) = v {
            m.insert(key.into(), v);
        }
    };
    put(&mut phone, "wifi_only", c.wifi_only.map(Value::from));
    put(&mut phone, "limit_on", c.cap_on.map(Value::from));
    put(
        &mut phone,
        "limit_gb",
        c.cap_gb.map(|gb| Value::from(snap_cap(gb))),
    );
    put(
        &mut phone,
        "download_to_desk",
        c.to_computer.map(Value::from),
    );
    put(&mut phone, "onboarded", c.onboarded.map(Value::from));
    put(
        &mut phone,
        "stream_quality",
        c.quality.and_then(|q| serde_json::to_value(q).ok()),
    );
    if let Some(version) = c.read_notes {
        let version = noted(&version);
        // Opened by hand before its notes are written, a version is not read yet
        if changelog::has_lines(&changelog::parse(NOTES), &version) {
            let seen = Phone(phone.clone()).seen(&version).closed(&version);
            put(&mut phone, "notes", serde_json::to_value(seen).ok());
        }
    }
    if phone != before {
        keep(&dir, "phone.json", phone)?;
    }

    if let Some(pick) = c.language {
        if !pick.is_empty() && Lang::from_code(&pick).is_none() {
            return Err(CoreError::internal(format!("no language {pick}")));
        }
        let mut lang = load(&dir, "language.json");
        lang.insert("pick".into(), Value::from(pick));
        keep(&dir, "language.json", lang)?;
    }

    if let Some(nightly) = c.nightly {
        let mut update = load(&dir, "update.json");
        update.insert("nightly".into(), Value::from(nightly));
        // The person picked, so a build no longer moves the track
        update.insert("picked".into(), Value::from(true));
        keep(&dir, "update.json", update)?;
    }
    Ok(())
}

fn set<T>(slot: &mut T, to: Option<T>) {
    if let Some(v) = to {
        *slot = v;
    }
}

/// A slid cap: half gigabytes up to 100 GB, whole ones past it, as the Slint app snaps it.
pub fn snap_cap(gb: f64) -> f64 {
    let gb = gb.max(1.0);
    if gb < 100.0 {
        (gb * 2.0).round() / 2.0
    } else {
        gb.round()
    }
}

/// What's new for this build, read against what the phone has read.
pub fn whats_new(core: &Core, ask: Ask) -> Result<WhatsNew, CoreError> {
    let dir = files(core)?;
    let version = if ask.version.is_empty() {
        anibeam_core::VERSION.to_owned()
    } else {
        noted(&ask.version)
    };
    let seen = Phone(load(&dir, "phone.json")).seen(&version);
    Ok(changelog::whats_new(
        &changelog::parse(NOTES),
        &version,
        &seen,
        crate_used_before(&dir),
    ))
}

/// The activity log as text, newest last, for a file the person sends on.
#[derive(Debug, Serialize)]
pub struct Log {
    text: String,
}

pub fn log(core: &Core) -> Result<Log, CoreError> {
    let events = match core.call(Call::RecentEvents { limit: 2000 })? {
        Reply::Events { events } => events,
        _ => return Err(CoreError::internal("RecentEvents answered something else")),
    };
    let mut text = format!("Anibeam {}\n", anibeam_core::VERSION);
    for e in events.iter().rev() {
        let at =
            e.at.duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
        let words = e.plain.as_deref().unwrap_or(&e.message);
        text.push_str(&format!("{at} {:?} {words}\n", e.level));
    }
    Ok(Log { text })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> (std::sync::Arc<Core>, PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("anibeam-settings-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (crate::open::core(&dir).unwrap(), dir)
    }

    #[test]
    fn a_fresh_phone_reads_the_slint_defaults() {
        let (core, _dir) = core();
        let r = read(&core, Ask::default()).unwrap();
        assert!(r.wifi_only && !r.cap_on && r.cap_gb == SUGGESTED_CAP_GB);
        assert_eq!(r.quality, Quality::Auto);
        assert_eq!(r.languages.len(), 13);
        assert!(r.language.is_empty());
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.len() < 1200, "{} bytes: {json}", json.len());
    }

    #[test]
    fn the_slint_apps_choices_carry_over_and_unknown_fields_stay() {
        let (core, dir) = core();
        std::fs::write(
            dir.join("phone.json"),
            r#"{"onboarded":true,"wifi_only":false,"limit_on":true,"limit_gb":31.5,"stream_quality":"P720","desk_name":"Den"}"#,
        )
        .unwrap();
        std::fs::write(dir.join("language.json"), r#"{"pick":"da"}"#).unwrap();
        let r = read(&core, Ask::default()).unwrap();
        assert!(!r.wifi_only && r.cap_on);
        assert_eq!(
            (r.cap_gb, r.quality, r.language.as_str()),
            (31.5, Quality::P720, "da")
        );

        change(
            &core,
            serde_json::from_str(r#"{"wifi_only":true,"cap_gb":31.27,"language":""}"#).unwrap(),
        )
        .unwrap();
        let phone = load(&dir, "phone.json");
        assert_eq!(phone["desk_name"], "Den");
        assert_eq!(phone["onboarded"], true);
        assert_eq!(phone["limit_gb"], 31.5);
        let r = read(&core, Ask::default()).unwrap();
        assert!(r.wifi_only && r.language.is_empty());
    }

    #[test]
    fn core_choices_are_written_through_the_core() {
        let (core, _dir) = core();
        change(
            &core,
            serde_json::from_str(
                r#"{"on_hold":false,"on_hold_days":9999,"skip_intro":true,"subs":["de","en"],"styled":"Force","usage":false}"#,
            )
            .unwrap(),
        )
        .unwrap();
        let r = read(&core, Ask::default()).unwrap();
        assert!(!r.on_hold && r.on_hold_days == 365 && r.skip_intro && !r.usage);
        assert_eq!(r.subs, ["de", "en"]);
        assert_eq!(r.styled, AssOverride::Force);
    }

    #[test]
    fn a_language_the_app_does_not_speak_is_refused() {
        let (core, _dir) = core();
        assert!(change(&core, serde_json::from_str(r#"{"language":"xx"}"#).unwrap()).is_err());
        assert!(serde_json::from_str::<Change>(r#"{"nothing":1}"#).is_err());
    }

    /// The newest version with notes written: main's own has none right after a release.
    fn with_notes() -> String {
        changelog::parse(NOTES)
            .into_iter()
            .find(|n| !n.blocks.is_empty())
            .expect("a version with notes")
            .version
    }

    #[test]
    fn whats_new_reads_the_phones_notes_and_closes() {
        let (core, dir) = core();
        let version = with_notes();
        let w = whats_new(
            &core,
            Ask {
                version: version.clone(),
            },
        )
        .unwrap();
        assert!(!w.versions.is_empty());
        std::fs::write(dir.join("phone.json"), "{}").unwrap();
        assert!(
            read(
                &core,
                Ask {
                    version: version.clone()
                }
            )
            .unwrap()
            .news
        );
        let ask = || Ask {
            version: version.clone(),
        };
        assert!(news(&core, ask()).unwrap().news);
        change(
            &core,
            Change {
                read_notes: Some(version.clone()),
                ..Change::default()
            },
        )
        .unwrap();
        assert!(!news(&core, ask()).unwrap().news);
        assert!(!read(&core, Ask { version }).unwrap().news);
    }

    /// A nightly's version is not three numbers, which hid every version from its own notes.
    #[test]
    fn a_nightly_reads_the_notes_of_its_version() {
        let (core, dir) = core();
        let version = with_notes();
        let nightly = format!("{version}-nightly.20270113.41");
        let ask = || Ask {
            version: nightly.clone(),
        };
        assert_eq!(
            whats_new(&core, ask()).unwrap().versions[0].version,
            version
        );

        // A phone that ran a build numbered 3.0.0 (#2017): the notes open once, with only this
        // version's above the line, then stay closed
        for old in ["3.0.0-nightly.20261225.424", "3.0.0"] {
            // The real 3.0.0 keeps its own record
            if old == version {
                continue;
            }
            let phone = format!(r#"{{"notes":{{"from":"","version":"{old}"}}}}"#);
            std::fs::write(dir.join("phone.json"), phone).unwrap();
            assert!(news(&core, ask()).unwrap().news, "{old}");
            let due = whats_new(&core, ask()).unwrap();
            assert_eq!((due.above, due.line.as_str()), (1, "Before this update"));
            change(
                &core,
                Change {
                    read_notes: Some(nightly.clone()),
                    ..Change::default()
                },
            )
            .unwrap();
            assert!(!news(&core, ask()).unwrap().news, "{old}");
            let kept = load(&dir, "phone.json");
            assert_eq!(kept["notes"]["version"].as_str(), Some(version.as_str()));
            assert_eq!(kept["notes"]["from"].as_str(), Some(""));
        }
    }

    /// Main moves to the next version before its notes are written.
    #[test]
    fn a_version_without_notes_yet_does_not_open_them() {
        let (core, dir) = core();
        let old = r#"{"notes":{"from":"","version":"2.7.0"}}"#;
        std::fs::write(dir.join("phone.json"), old).unwrap();
        let version = "99.0.0-nightly.20270113.41";
        let ask = Ask {
            version: version.into(),
        };
        assert!(!news(&core, ask).unwrap().news);

        // Nor does opening the page by hand mark it read, or they never would
        change(
            &core,
            Change {
                read_notes: Some(version.into()),
                ..Change::default()
            },
        )
        .unwrap();
        let kept = load(&dir, "phone.json");
        assert_eq!(kept["notes"]["version"].as_str(), Some("2.7.0"));

        // A fresh install has not seen them either
        std::fs::remove_file(dir.join("phone.json")).unwrap();
        news(
            &core,
            Ask {
                version: version.into(),
            },
        )
        .unwrap();
        assert!(load(&dir, "phone.json").get("notes").is_none());
    }

    #[test]
    fn a_fresh_install_hears_of_no_news_after_a_change() {
        let (core, _dir) = core();
        let version = changelog::parse(NOTES)[0].version.clone();
        let ask = || Ask {
            version: version.clone(),
        };
        assert!(!read(&core, ask()).unwrap().news);
        change(
            &core,
            Change {
                wifi_only: Some(false),
                ..Change::default()
            },
        )
        .unwrap();
        assert!(!read(&core, ask()).unwrap().news);
    }

    #[test]
    fn onboarding_is_kept_where_the_slint_app_kept_it() {
        let (core, dir) = core();
        std::fs::write(dir.join("phone.json"), r#"{"wifi_only":false}"#).unwrap();
        change(
            &core,
            Change {
                onboarded: Some(true),
                ..Change::default()
            },
        )
        .unwrap();
        let kept = load(&dir, "phone.json");
        assert_eq!(kept["onboarded"].as_bool(), Some(true));
        assert_eq!(kept["wifi_only"].as_bool(), Some(false));
    }

    #[test]
    fn the_track_is_kept_as_picked() {
        let (core, dir) = core();
        change(
            &core,
            Change {
                nightly: Some(true),
                ..Change::default()
            },
        )
        .unwrap();
        let kept = load(&dir, "update.json");
        assert_eq!(
            (kept["nightly"].as_bool(), kept["picked"].as_bool()),
            (Some(true), Some(true))
        );
        assert!(read(&core, Ask::default()).unwrap().nightly);
    }

    #[test]
    fn a_cap_snaps_as_the_slint_app_did() {
        assert_eq!(snap_cap(31.27), 31.5);
        assert_eq!(snap_cap(0.2), 1.0);
        assert_eq!(snap_cap(212.6), 213.0);
    }

    #[test]
    fn the_log_is_text() {
        let (core, _dir) = core();
        assert!(log(&core).unwrap().text.starts_with("Anibeam "));
    }
}
