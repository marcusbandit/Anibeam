//! Languages, by every way a file spells them. A release tags its English subtitles `en`,
//! `eng`, `en-US` or with the word English, and some leave the tag out and say it in the
//! track's title. They are all one language here (#1857), so one pick in Settings covers
//! a library that mixes them, and `tracks` picks by the same rule the scan counts by.
//!
//! The scan is the second half: which languages the library's files really carry, so
//! Settings can offer those. ffprobe reads each file once, when a person asks for it and
//! never on a timer, and what it said is kept in one file in the cache folder with the
//! video's size and modified time beside it.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use anibeam_contract::i18n::tr;
use anibeam_contract::{
    CoreError, EventBody, JobKind, Level, LibraryLanguage, LibraryLanguages, Reply,
};
use anibeam_foundation::jobs::Finished;
use anibeam_foundation::services::Services;
use anibeam_library::{frames, sidecar};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

struct Language {
    /// What a language order stores.
    code: &'static str,
    /// The other codes a file may carry for it.
    codes: &'static [&'static str],
    /// The words for it, in English and in the language itself, lower case.
    words: &'static [&'static str],
    /// Its name in the catalog.
    id: &'static str,
}

const fn language(
    code: &'static str,
    codes: &'static [&'static str],
    words: &'static [&'static str],
    id: &'static str,
) -> Language {
    Language {
        code,
        codes,
        words,
        id,
    }
}

/// The languages a library like this one carries. A code not in the list still matches
/// itself and shows as it came.
#[rustfmt::skip]
const LANGUAGES: [Language; 30] = [
    language("en", &["eng"], &["english"], "core-playback-lang-english"),
    language("ja", &["jpn", "jap", "jp"], &["japanese", "日本語", "nihongo"], "core-playback-lang-japanese"),
    language("es", &["spa", "esp"], &["spanish", "español", "espanol", "castellano"], "core-playback-lang-spanish"),
    language("pt", &["por"], &["portuguese", "português", "portugues"], "core-playback-lang-portuguese"),
    language("fr", &["fre", "fra"], &["french", "français", "francais"], "core-playback-lang-french"),
    language("de", &["ger", "deu"], &["german", "deutsch"], "core-playback-lang-german"),
    language("it", &["ita"], &["italian", "italiano"], "core-playback-lang-italian"),
    language("ru", &["rus"], &["russian", "русский"], "core-playback-lang-russian"),
    language("zh", &["chi", "zho", "chs", "cht", "cmn"], &["chinese", "mandarin", "中文", "简体中文", "繁體中文"], "core-playback-lang-chinese"),
    language("ko", &["kor"], &["korean", "한국어"], "core-playback-lang-korean"),
    language("ar", &["ara"], &["arabic", "العربية"], "core-playback-lang-arabic"),
    language("hi", &["hin"], &["hindi", "हिन्दी"], "core-playback-lang-hindi"),
    language("id", &["ind"], &["indonesian"], "core-playback-lang-indonesian"),
    language("ms", &["may", "msa"], &["malay", "melayu"], "core-playback-lang-malay"),
    language("th", &["tha"], &["thai", "ไทย"], "core-playback-lang-thai"),
    language("vi", &["vie"], &["vietnamese"], "core-playback-lang-vietnamese"),
    language("pl", &["pol"], &["polish", "polski"], "core-playback-lang-polish"),
    language("tr", &["tur"], &["turkish", "türkçe"], "core-playback-lang-turkish"),
    language("nl", &["dut", "nld"], &["dutch", "nederlands"], "core-playback-lang-dutch"),
    language("sv", &["swe"], &["swedish", "svenska"], "core-playback-lang-swedish"),
    language("no", &["nor", "nb", "nob", "nn", "nno"], &["norwegian", "norsk"], "core-playback-lang-norwegian"),
    language("da", &["dan"], &["danish", "dansk"], "core-playback-lang-danish"),
    language("fi", &["fin"], &["finnish", "suomi"], "core-playback-lang-finnish"),
    language("he", &["heb"], &["hebrew", "עברית"], "core-playback-lang-hebrew"),
    language("uk", &["ukr"], &["ukrainian", "українська"], "core-playback-lang-ukrainian"),
    language("cs", &["cze", "ces"], &["czech", "čeština"], "core-playback-lang-czech"),
    language("hu", &["hun"], &["hungarian", "magyar"], "core-playback-lang-hungarian"),
    language("el", &["gre", "ell"], &["greek", "ελληνικά"], "core-playback-lang-greek"),
    language("ro", &["rum", "ron"], &["romanian", "română"], "core-playback-lang-romanian"),
    language("fil", &["tl", "tgl"], &["filipino", "tagalog"], "core-playback-lang-filipino"),
];

fn find(base: &str) -> Option<&'static Language> {
    LANGUAGES
        .iter()
        .find(|l| l.code == base || l.codes.contains(&base) || l.words.contains(&base))
}

/// A tag's language and region, lower case: `pt-BR` is `pt` and `br`, and `English (US)`
/// is `english` and `us`.
fn parts(tag: &str) -> (String, Option<String>) {
    let lower = tag.trim().to_lowercase();
    let mut parts = lower
        .split(['-', '_', ' ', '(', ')', '[', ']'])
        .filter(|p| !p.is_empty())
        .map(String::from);
    let base = parts.next().unwrap_or_default();
    (base, parts.next())
}

/// One tag down to the code its language is stored under, with the region gone and mpv's
/// `und`, undetermined, down to nothing.
pub fn canon(tag: &str) -> String {
    let (base, _) = parts(tag);
    // The whole code, not a substring: a replace would reach inside any code that happened
    // to spell those three letters, and it left an undetermined track unable to match even
    // the ref taken from itself.
    if base == "und" {
        return String::new();
    }
    // A tag can put the region first: `Simplified Chinese`
    find(&base)
        .or_else(|| in_title(tag))
        .map_or(base, |l| l.code.to_string())
}

/// The language a title names. Whole words only, and never a code: a title that says "it"
/// or "no" is not Italian or Norwegian.
fn in_title(title: &str) -> Option<&'static Language> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .find_map(|w| LANGUAGES.iter().find(|l| l.words.contains(&w)))
}

/// The language a track is in: its tag's, else the one its title names. None when neither
/// says.
pub fn of_track(tag: Option<&str>, title: Option<&str>) -> Option<String> {
    tag.map(canon)
        .filter(|c| !c.is_empty())
        .or_else(|| in_title(title?).map(|l| l.code.to_string()))
}

/// A language tag as a person says it: `eng` and `en` are English, `pt-BR` is Portuguese
/// (Brazil). None for `und` and for a tag not in the list, which the label then shows as it
/// came.
pub fn name(tag: &str) -> Option<String> {
    let (base, region) = parts(tag);
    let (language, region) = match find(&base) {
        Some(l) => (l, region),
        None => (in_title(tag)?, Some(base)),
    };
    let region = match region.as_deref() {
        Some("br") | Some("brazilian") => Some("core-playback-region-brazil"),
        Some("pt") => Some("core-playback-region-portugal"),
        Some("419") | Some("la") => Some("core-playback-region-latin-america"),
        Some("es") if language.code == "es" => Some("core-playback-region-spain"),
        Some("hans") | Some("cn") | Some("simplified") => Some("core-playback-region-simplified"),
        Some("hant") | Some("tw") | Some("hk") | Some("traditional") => {
            Some("core-playback-region-traditional")
        }
        _ => None,
    };
    let name = tr(language.id, &[]);
    Some(match region {
        Some(r) => tr(
            "core-playback-lang-region",
            &[("name", name.into()), ("region", tr(r, &[]).into())],
        ),
        None => name,
    })
}

// ---- The scan

/// How long one ffprobe run may take.
const RUN_LIMIT: Duration = Duration::from_secs(30);

/// How many files are read at once.
const AT_ONCE: usize = 4;

/// The kept file is written again after this many files, so a crash halfway loses little. A
/// scan that is stopped keeps all of what it read, see [`Keeper`].
const SAVE_EVERY: usize = 200;

/// A track's language tag and title as the file has them. Kept raw, so a language the
/// table learns later counts without reading the files again.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Tag {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Read {
    size: u64,
    mtime: i64,
    audio: Vec<Tag>,
    subtitles: Vec<Tag>,
}

/// What the scans have read, by path.
type Kept = HashMap<String, Read>;

fn load(file: &Path) -> Kept {
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(file: &Path, kept: &Kept) -> Result<(), CoreError> {
    let bytes = serde_json::to_vec(kept).map_err(|e| CoreError::internal(e.to_string()))?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| CoreError::io_at(dir.to_string_lossy(), e))?;
    }
    anibeam_foundation::atomic_file::write(file, bytes)
        .map_err(|e| CoreError::internal(e.to_string()))
}

/// What a scan has read so far. A cancel drops the job's body where it stands, so what is
/// not written yet is written on the way out.
struct Keeper {
    file: PathBuf,
    kept: Kept,
    /// Reads since the last write
    fresh: usize,
}

impl Keeper {
    fn write(&mut self) -> Result<(), CoreError> {
        self.fresh = 0;
        save(&self.file, &self.kept)
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        if self.fresh > 0
            && let Err(e) = self.write()
        {
            tracing::warn!("languages read so far not kept: {e}");
        }
    }
}

/// One library file, as the store has it.
struct Row {
    path: String,
    size: u64,
    mtime: i64,
    sidecars: Vec<Tag>,
}

fn rows(services: &Services) -> Result<Vec<Row>, CoreError> {
    services.store.read(|c| {
        let mut stmt = c.prepare("SELECT path, size, mtime, sidecars FROM files ORDER BY path")?;
        let rows = stmt.query_map([], |r| {
            Ok(Row {
                path: r.get(0)?,
                size: r.get::<_, i64>(1)?.max(0) as u64,
                mtime: r.get(2)?,
                sidecars: sidecar::sidecars_of(&r.get::<_, String>(3)?)
                    .into_iter()
                    .map(|s| Tag {
                        lang: s.language,
                        title: s.title,
                    })
                    .collect(),
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

/// Counts each language once a file, whatever the spelling and however many tracks.
#[derive(Default)]
struct Count {
    by_code: BTreeMap<String, (u32, BTreeMap<String, u32>)>,
}

impl Count {
    fn file<'a>(&mut self, tags: impl Iterator<Item = &'a Tag>) {
        let mut seen: Vec<String> = Vec::new();
        for t in tags {
            let Some(code) = of_track(t.lang.as_deref(), t.title.as_deref()) else {
                continue;
            };
            let entry = self.by_code.entry(code.clone()).or_default();
            let spelling = t
                .lang
                .as_deref()
                .filter(|l| !canon(l).is_empty())
                .or(t.title.as_deref())
                .unwrap_or_default();
            *entry.1.entry(spelling.to_string()).or_default() += 1;
            if !seen.contains(&code) {
                entry.0 += 1;
                seen.push(code);
            }
        }
    }

    fn list(self) -> Vec<LibraryLanguage> {
        let mut out: Vec<LibraryLanguage> = self
            .by_code
            .into_iter()
            .map(|(code, (files, spellings))| {
                let mut spellings: Vec<(String, u32)> = spellings.into_iter().collect();
                spellings.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                LibraryLanguage {
                    name: name(&code).unwrap_or_else(|| code.clone()),
                    code,
                    files,
                    spellings: spellings.into_iter().map(|(s, _)| s).collect(),
                }
            })
            .collect();
        out.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.name.cmp(&b.name)));
        out
    }
}

fn summed(rows: &[Row], kept: &Kept) -> LibraryLanguages {
    let (mut audio, mut subtitles, mut scanned) = (Count::default(), Count::default(), 0);
    for row in rows {
        let Some(read) = kept.get(&row.path) else {
            continue;
        };
        scanned += 1;
        audio.file(read.audio.iter());
        subtitles.file(read.subtitles.iter().chain(&row.sidecars));
    }
    LibraryLanguages {
        scanned,
        subtitles: subtitles.list(),
        audio: audio.list(),
    }
}

/// What the scans so far found in the files the library has now.
pub fn read(services: &Services) -> Result<Reply, CoreError> {
    let kept = load(&services.paths.languages_file());
    let languages = if kept.is_empty() {
        LibraryLanguages::default()
    } else {
        summed(&rows(services)?, &kept)
    };
    Ok(Reply::Languages { languages })
}

enum Failed {
    /// ffprobe is not here.
    Missing,
    /// This file could not be read; the next scan tries it again.
    Other(String),
}

/// ffprobe's streams as the tracks the scan counts.
fn parse(json: &[u8]) -> Option<(Vec<Tag>, Vec<Tag>)> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let (mut audio, mut subtitles) = (Vec::new(), Vec::new());
    for s in v.get("streams")?.as_array()? {
        // A tag's name comes in either case, by container
        let tag = |key: &str| {
            s.get("tags")?
                .as_object()?
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))?
                .1
                .as_str()
                .map(String::from)
        };
        let t = Tag {
            lang: tag("language"),
            title: tag("title"),
        };
        match s.get("codec_type").and_then(|c| c.as_str()) {
            Some("audio") => audio.push(t),
            Some("subtitle") => subtitles.push(t),
            _ => {}
        }
    }
    Some((audio, subtitles))
}

async fn probe(path: PathBuf) -> Result<(Vec<Tag>, Vec<Tag>), Failed> {
    let mut cmd = frames::low("ffprobe");
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type:stream_tags=language,title",
        "-of",
        "json",
    ])
    .arg(&path)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    let out = match tokio::time::timeout(RUN_LIMIT, cmd.output()).await {
        Err(_) => return Err(Failed::Other("timed out".into())),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return Err(Failed::Missing),
        Ok(Err(e)) => return Err(Failed::Other(e.to_string())),
        Ok(Ok(out)) => out,
    };
    match out.status.code() {
        Some(0) => {
            parse(&out.stdout).ok_or_else(|| Failed::Other("ffprobe said nothing usable".into()))
        }
        // `nice` exits 127 when the program it was asked to start is not there
        Some(127) if cfg!(unix) => Err(Failed::Missing),
        code => Err(Failed::Other(format!("exited with {code:?}"))),
    }
}

/// Reads every file not read before, or changed since, a few at a time. Files that left
/// the library are forgotten on the way out.
pub fn start_scan(services: &Arc<Services>) -> u64 {
    let owner = services.clone();
    services
        .jobs
        .clone()
        .start(JobKind::ScanLanguages, move |ctx| async move {
            let file = owner.paths.languages_file();
            let rows = rows(&owner)?;
            let mut kept = load(&file);
            kept.retain(|path, _| rows.binary_search_by(|r| r.path.as_str().cmp(path)).is_ok());
            let mut keeper = Keeper {
                file,
                kept,
                fresh: 0,
            };
            let todo: Vec<(String, u64, i64)> = rows
                .iter()
                .filter(|r| {
                    keeper
                        .kept
                        .get(&r.path)
                        .is_none_or(|k| k.size != r.size || k.mtime != r.mtime)
                })
                .map(|r| (r.path.clone(), r.size, r.mtime))
                .collect();
            let total = todo.len() as u64;
            ctx.progress(0, Some(total), "");
            let mut reads = futures_util::stream::iter(todo.into_iter().map(
                |(path, size, mtime)| async move {
                    let read = probe(PathBuf::from(&path)).await;
                    (path, size, mtime, read)
                },
            ))
            .buffer_unordered(AT_ONCE);
            let mut done = 0u64;
            while let Some((path, size, mtime, read)) = reads.next().await {
                match read {
                    Ok((audio, subtitles)) => {
                        keeper.kept.insert(
                            path,
                            Read {
                                size,
                                mtime,
                                audio,
                                subtitles,
                            },
                        );
                        keeper.fresh += 1;
                    }
                    Err(Failed::Missing) => {
                        return Err(CoreError::invalid(
                            "ffprobe",
                            tr("core-playback-languages-no-ffprobe", &[]),
                        ));
                    }
                    Err(Failed::Other(why)) => {
                        tracing::debug!("languages of {path} not read: {why}");
                    }
                }
                done += 1;
                ctx.progress(done, Some(total), "");
                if keeper.fresh >= SAVE_EVERY {
                    keeper.write()?;
                }
            }
            keeper.write()?;
            let files = keeper.kept.len() as u64;
            Ok(Finished {
                plain: None,
                level: Level::Info,
                message: format!("Languages read from {files} files"),
                body: EventBody::LanguagesScanned { files },
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(lang: &str, title: &str) -> Tag {
        let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
        Tag {
            lang: some(lang),
            title: some(title),
        }
    }

    #[test]
    fn every_spelling_of_english_is_english() {
        for tag in [
            "en",
            "eng",
            "EN",
            "en-US",
            "en_GB",
            "English",
            "English (US)",
        ] {
            assert_eq!(canon(tag), "en", "{tag}");
        }
        assert_eq!(canon("pt-BR"), "pt");
        assert_eq!(canon("Brazilian Portuguese"), "pt", "the region first");
        assert_eq!(canon("Simplified Chinese"), "zh");
        assert_eq!(name("Simplified Chinese"), name("zh-Hans"));
        assert_eq!(canon("und"), "");
        assert_eq!(canon("xyz"), "xyz", "a code not in the list matches itself");
    }

    #[test]
    fn an_untagged_track_is_in_the_language_its_title_names() {
        assert_eq!(
            of_track(None, Some("Full English Subs")).as_deref(),
            Some("en")
        );
        assert_eq!(
            of_track(Some("und"), Some("[English]")).as_deref(),
            Some("en")
        );
        assert_eq!(
            of_track(Some("spa"), Some("English")).as_deref(),
            Some("es"),
            "the tag wins"
        );
        assert_eq!(
            of_track(None, Some("Let it go, no signs")),
            None,
            "never a code in a title"
        );
        assert_eq!(of_track(None, None), None);
    }

    #[test]
    fn no_two_languages_share_a_spelling() {
        let mut seen = std::collections::HashSet::new();
        for l in &LANGUAGES {
            for s in std::iter::once(&l.code).chain(l.codes).chain(l.words) {
                assert!(seen.insert(*s), "{s} is in the list twice");
            }
        }
    }

    #[test]
    fn a_file_counts_once_a_language_and_the_spellings_go_together() {
        let mut c = Count::default();
        c.file([tag("eng", "Signs"), tag("eng", "Dialogue"), tag("spa", "")].iter());
        c.file([tag("English", "")].iter());
        c.file([tag("", "Styled English"), tag("", "")].iter());
        let list = c.list();
        assert_eq!(
            list.iter()
                .map(|l| (l.code.as_str(), l.files))
                .collect::<Vec<_>>(),
            [("en", 3), ("es", 1)]
        );
        assert_eq!(list[0].spellings, ["eng", "English", "Styled English"]);
    }

    #[test]
    fn a_scan_dropped_halfway_keeps_what_it_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("languages.json");
        let mut keeper = Keeper {
            file: file.clone(),
            kept: Kept::new(),
            fresh: 0,
        };
        keeper.kept.insert("a".into(), Read::default());
        keeper.fresh = 1;
        drop(keeper);
        assert_eq!(load(&file).len(), 1);
    }

    #[test]
    fn parse_takes_audio_and_subtitles_and_leaves_the_rest() {
        let json = br#"{"programs":[],"streams":[
            {"codec_type":"video"},
            {"codec_type":"audio","tags":{"language":"jpn"}},
            {"codec_type":"subtitle","tags":{"LANGUAGE":"eng","title":"Full"}},
            {"codec_type":"subtitle"},
            {"codec_type":"attachment","tags":{"title":"font.ttf"}}]}"#;
        let (audio, subtitles) = parse(json).unwrap();
        assert_eq!(audio, [tag("jpn", "")]);
        assert_eq!(subtitles, [tag("eng", "Full"), tag("", "")]);
    }

    #[test]
    fn only_files_the_library_has_and_the_scan_read_count() {
        let row = |path: &str, sidecars: Vec<Tag>| Row {
            path: path.into(),
            size: 1,
            mtime: 1,
            sidecars,
        };
        let read = |lang: &str| Read {
            size: 1,
            mtime: 1,
            audio: vec![tag("ja", "")],
            subtitles: vec![tag(lang, "")],
        };
        let kept = Kept::from([("a".into(), read("en")), ("gone".into(), read("fr"))]);
        let l = summed(&[row("a", vec![tag("da", "")]), row("b", vec![])], &kept);
        assert_eq!(l.scanned, 1);
        let codes: Vec<&str> = l.subtitles.iter().map(|l| l.code.as_str()).collect();
        assert_eq!(codes, ["da", "en"], "a sidecar counts as the file's");
    }
}
