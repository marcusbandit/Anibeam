//! The catalog (#792): every word a person reads, in every language the app speaks.
//!
//! The words live in Fluent files at the repo root, `i18n/<lang>/<file>.ftl`, one file per
//! part of the app so each can be edited alone: `core.ftl` for what the core says,
//! `desktop.ftl` for the Qt shell and `android.ftl` for the phone. Every file of a language
//! goes into one bundle, so an ID or a `-term` in one file is seen from the others.
//! English is the source; any other language may lack an ID, and then the English is shown.
//!
//! The 13 languages the app ships are built into the binary, so no shell needs files on
//! disk. On top of them the catalog reads folders a shell hands it with [`set_dirs`] (#1583):
//! `<dir>/<code>/*.ftl`, later folders winning. A file there overrides single IDs of a
//! language the app ships, and a folder with a code the app does not ship is a language of
//! its own, named by its `language-name` message. [`reload`] reads the folders again, so a
//! shell that watches them shows an edit without a restart; [`generation`] counts reloads.
//!
//! A shell sets the language with [`set_lang`] and asks for words with [`tr`], from any
//! thread.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use fluent_syntax::ast::{Entry, Pattern, PatternElement};
use unic_langid::LanguageIdentifier;

/// A language the app speaks: one of the 13 it ships, or one a folder on disk added.
///
/// The shipped ones are constants (`Lang::Da`), so code that names a language reads as
/// before; one from disk is only ever found by its code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lang(u16);

#[allow(non_upper_case_globals)]
impl Lang {
    pub const En: Lang = Lang(0);
    pub const Da: Lang = Lang(1);
    pub const De: Lang = Lang(2);
    pub const Es: Lang = Lang(3);
    pub const Fr: Lang = Lang(4);
    pub const PtBr: Lang = Lang(5);
    pub const It: Lang = Lang(6);
    pub const Nl: Lang = Lang(7);
    pub const Pl: Lang = Lang(8);
    pub const Ru: Lang = Lang(9);
    pub const Ja: Lang = Lang(10);
    pub const Ko: Lang = Lang(11);
    pub const ZhCn: Lang = Lang(12);

    /// Every language the app ships, English first, in the order a picker lists them.
    /// [`languages`] adds the ones found on disk.
    pub const ALL: [Lang; 13] = [
        Lang::En,
        Lang::Da,
        Lang::De,
        Lang::Es,
        Lang::Fr,
        Lang::PtBr,
        Lang::It,
        Lang::Nl,
        Lang::Pl,
        Lang::Ru,
        Lang::Ja,
        Lang::Ko,
        Lang::ZhCn,
    ];

    /// The BCP 47 tag, which is also the language's folder under `i18n/`.
    pub fn code(self) -> &'static str {
        info(self).code
    }

    /// The language's name in itself, as a picker shows it: "Dansk", "日本語".
    pub fn native_name(self) -> &'static str {
        info(self).name
    }

    /// Whether the app ships this language, rather than a folder on disk adding it.
    pub fn is_builtin(self) -> bool {
        (self.0 as usize) < BUILTIN.len()
    }

    /// The language a locale string asks for, in any of the shapes systems hand out:
    /// `da_DK.UTF-8`, `pt-BR`, `zh-Hans-CN`, `en_US@euro`. A language from disk whose code
    /// is the whole tag wins; otherwise only the language subtag decides: every Portuguese
    /// gets Brazilian, every Chinese gets Simplified. A language the app does not speak,
    /// and `C` or `POSIX`, give English.
    pub fn from_locale(locale: &str) -> Lang {
        let tag = locale.split(['.', '@']).next().unwrap_or_default();
        if let Some(own) = Lang::from_code(&tag.replace('_', "-"))
            && !own.is_builtin()
        {
            return own;
        }
        let lang = tag
            .split(['_', '-'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match lang.as_str() {
            "pt" => Lang::PtBr,
            "zh" => Lang::ZhCn,
            "en" | "" => Lang::En,
            other => Lang::ALL
                .into_iter()
                .find(|l| l.code() == other)
                .or_else(|| Lang::from_code(other))
                .unwrap_or(Lang::En),
        }
    }

    /// The language with this exact code from [`Lang::code`], as a saved setting holds it.
    pub fn from_code(code: &str) -> Option<Lang> {
        let reg = registry().read().unwrap_or_else(|e| e.into_inner());
        (reg.langs.iter().position(|l| l.code == code)).map(|i| Lang(i as u16))
    }

    /// The mark between a number's whole part and its fraction: "1,5 GB" in Danish, German
    /// and most of Europe, "1.5 GB" in English and the three East Asian languages.
    pub fn decimal_mark(self) -> char {
        info(self).decimal
    }

    /// The language's place in the catalog: [`Lang::ALL`]'s order, then the ones from disk.
    fn index(self) -> usize {
        self.0 as usize
    }
}

/// One argument to a message: text, or a number, which also picks the plural form.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg<'a> {
    Str(Cow<'a, str>),
    Num(f64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(s: &'a str) -> Self {
        Arg::Str(Cow::Borrowed(s))
    }
}

impl From<String> for Arg<'_> {
    fn from(s: String) -> Self {
        Arg::Str(Cow::Owned(s))
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(s: &'a String) -> Self {
        Arg::Str(Cow::Borrowed(s.as_str()))
    }
}

macro_rules! num_arg {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg<'_> {
            fn from(n: $t) -> Self {
                Arg::Num(n as f64)
            }
        }
    )*};
}
num_arg!(i32, i64, u32, u64, usize, f32, f64);

/// One language's code and its files, in the order they are added to its bundle.
macro_rules! files {
    ($code:literal) => {
        (
            $code,
            [
                (
                    "core.ftl",
                    include_str!(concat!("../../../i18n/", $code, "/core.ftl")),
                ),
                (
                    "desktop.ftl",
                    include_str!(concat!("../../../i18n/", $code, "/desktop.ftl")),
                ),
                (
                    "android.ftl",
                    include_str!(concat!("../../../i18n/", $code, "/android.ftl")),
                ),
            ],
        )
    };
}

/// Every file of every language the app ships, in [`Lang::ALL`]'s order; a test holds each
/// code to its place.
const CATALOG: [(&str, [(&str, &str); 3]); 13] = [
    files!("en"),
    files!("da"),
    files!("de"),
    files!("es"),
    files!("fr"),
    files!("pt-BR"),
    files!("it"),
    files!("nl"),
    files!("pl"),
    files!("ru"),
    files!("ja"),
    files!("ko"),
    files!("zh-CN"),
];

/// What the catalog knows of each shipped language besides its words: its name in itself,
/// its decimal mark and the locale chrono names months in. English reads the British way.
const BUILTIN: [(&str, char, chrono::Locale); 13] = {
    use chrono::Locale as L;
    [
        ("English", '.', L::en_GB),
        ("Dansk", ',', L::da_DK),
        ("Deutsch", ',', L::de_DE),
        ("Español", ',', L::es_ES),
        ("Français", ',', L::fr_FR),
        ("Português (Brasil)", ',', L::pt_BR),
        ("Italiano", ',', L::it_IT),
        ("Nederlands", ',', L::nl_NL),
        ("Polski", ',', L::pl_PL),
        ("Русский", ',', L::ru_RU),
        ("日本語", '.', L::ja_JP),
        ("한국어", '.', L::ko_KR),
        ("简体中文", '.', L::zh_CN),
    ]
};

/// The messages a language from disk describes itself with. They are read as plain text,
/// so they hold no arguments.
pub const NAME_ID: &str = "language-name";
pub const DECIMAL_ID: &str = "language-decimal-mark";
pub const LOCALE_ID: &str = "language-locale";

type Bundle = FluentBundle<FluentResource>;

/// One language as the catalog holds it. Codes and names live for the whole run, since a
/// language is never removed, only added; a folder that goes away leaves its language
/// speaking English.
#[derive(Clone, Copy)]
struct Info {
    code: &'static str,
    name: &'static str,
    decimal: char,
    locale: chrono::Locale,
}

struct Registry {
    langs: Vec<Info>,
    /// Each language's bundle, built the first time it is asked for and dropped on a reload
    bundles: Vec<OnceLock<Arc<Bundle>>>,
    dirs: Vec<PathBuf>,
    /// What went wrong reading the folders the last time: one line per file
    problems: Vec<String>,
}

fn registry() -> &'static RwLock<Registry> {
    static REGISTRY: OnceLock<RwLock<Registry>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let langs = (CATALOG.iter().zip(BUILTIN))
            .map(|((code, _), (name, decimal, locale))| Info {
                code,
                name,
                decimal,
                locale,
            })
            .collect::<Vec<_>>();
        RwLock::new(Registry {
            bundles: langs.iter().map(|_| OnceLock::new()).collect(),
            langs,
            dirs: Vec::new(),
            problems: Vec::new(),
        })
    })
}

fn info(lang: Lang) -> Info {
    let reg = registry().read().unwrap_or_else(|e| e.into_inner());
    let i = reg.langs.get(lang.index()).unwrap_or(&reg.langs[0]);
    *i
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Read the words from these folders as well as the built-in ones, later folders winning,
/// and read them now. A folder that does not exist yet is kept, and read by the first
/// [`reload`] after it appears.
pub fn set_dirs(dirs: Vec<PathBuf>) {
    registry().write().unwrap_or_else(|e| e.into_inner()).dirs = dirs;
    reload();
}

/// The folders [`set_dirs`] gave, in the order they are read.
pub fn dirs() -> Vec<PathBuf> {
    let reg = registry().read().unwrap_or_else(|e| e.into_inner());
    reg.dirs.clone()
}

/// Read the folders again: find languages added since, and rebuild every bundle from the
/// files as they are now. Words already on screen stay until the shell asks again, which
/// it knows to do from [`generation`].
pub fn reload() {
    // The folders are read and parsed without the lock, so a shell asking for words while
    // a save is read never waits on the disk
    let (dirs, known) = {
        let reg = registry().read().unwrap_or_else(|e| e.into_inner());
        let known: Vec<&'static str> = reg.langs.iter().map(|l| l.code).collect();
        (reg.dirs.clone(), known)
    };
    let mut problems = Vec::new();
    // Each disk language's own description, read on every reload so an edit to its name
    // or decimal mark shows at once
    let mut found = Vec::new();
    for code in codes_in(&dirs) {
        let builtin = Lang::ALL.iter().any(|l| CATALOG[l.index()].0 == code);
        if builtin {
            continue;
        }
        let texts = disk_files(&dirs, &code, &mut Vec::new());
        let plain = |id: &str| texts.iter().find_map(|(_, text)| plain_message(text, id));
        let name = plain(NAME_ID).unwrap_or_else(|| code.clone());
        let decimal = plain(DECIMAL_ID)
            .and_then(|m| m.chars().next())
            .unwrap_or('.');
        let locale = plain(LOCALE_ID)
            .or_else(|| Some(code.replace('-', "_")))
            .and_then(|l| chrono::Locale::try_from(l.as_str()).ok())
            .unwrap_or(chrono::Locale::en_GB);
        found.push((code, name, decimal, locale));
    }
    // Every file parses here once, so a mistake is reported on the reload that brought it
    let mut codes: Vec<&str> = known.clone();
    codes.extend(
        found
            .iter()
            .map(|(c, ..)| c.as_str())
            .filter(|c| !known.contains(c)),
    );
    for code in codes {
        disk_files(&dirs, code, &mut problems);
    }

    let mut reg = registry().write().unwrap_or_else(|e| e.into_inner());
    for (code, name, decimal, locale) in found {
        match reg.langs.iter_mut().find(|l| l.code == code) {
            Some(info) => {
                if info.name != name {
                    info.name = Box::leak(name.into_boxed_str());
                }
                info.decimal = decimal;
                info.locale = locale;
            }
            None => reg.langs.push(Info {
                code: Box::leak(code.into_boxed_str()),
                name: Box::leak(name.into_boxed_str()),
                decimal,
                locale,
            }),
        }
    }
    reg.bundles = reg.langs.iter().map(|_| OnceLock::new()).collect();
    reg.problems = problems;
    for p in &reg.problems {
        tracing::warn!("i18n: {p}");
    }
    drop(reg);
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// How many times the words have been read again. A shell re-asks for every word on screen
/// when it changes.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// What went wrong reading the folders the last time: a file that does not parse, an ID
/// that does not, one line each. Empty when all is well.
pub fn problems() -> Vec<String> {
    let reg = registry().read().unwrap_or_else(|e| e.into_inner());
    reg.problems.clone()
}

/// Every language: the shipped ones in [`Lang::ALL`]'s order, then the ones from disk.
pub fn languages() -> Vec<Lang> {
    let reg = registry().read().unwrap_or_else(|e| e.into_inner());
    (0..reg.langs.len()).map(|i| Lang(i as u16)).collect()
}

/// The codes of the language folders under `dirs`, sorted: every folder named by a
/// language tag that holds at least one `.ftl` file.
fn codes_in(dirs: &[PathBuf]) -> Vec<String> {
    let mut codes = std::collections::BTreeSet::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(code) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            // A folder named like `da.bak` or `notes` is not a language
            if !valid_code(code) || !path.is_dir() || ftl_files(&path).is_empty() {
                continue;
            }
            codes.insert(code.to_string());
        }
    }
    codes.into_iter().collect()
}

/// The `.ftl` files directly in `dir`, sorted by name.
fn ftl_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "ftl")
                && !p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with('.'))
        })
        .collect();
    files.sort();
    files
}

/// Every file on disk for language `code`, folder by folder, as (path, text). A file that
/// cannot be read or has parse errors is noted in `problems`.
fn disk_files(dirs: &[PathBuf], code: &str, problems: &mut Vec<String>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in dirs {
        for path in ftl_files(&dir.join(code)) {
            let shown = path.display().to_string();
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    if let Err((_, errors)) = FluentResource::try_new(text.clone()) {
                        for e in errors {
                            let line =
                                text[..e.pos.start.min(text.len())].matches('\n').count() + 1;
                            problems.push(format!("{shown}:{line}: {}", e.kind));
                        }
                    }
                    out.push((shown, text));
                }
                Err(e) => problems.push(format!("{shown}: {e}")),
            }
        }
    }
    out
}

/// The plain text of message `id` in `text`, when it has no placeables.
fn plain_message(text: &str, id: &str) -> Option<String> {
    let resource = fluent_syntax::parser::parse(text).unwrap_or_else(|(r, _)| r);
    resource.body.iter().find_map(|entry| match entry {
        Entry::Message(m) if m.id.name == id => {
            let value = m.value.as_ref()?;
            let mut out = String::new();
            for el in &value.elements {
                match el {
                    PatternElement::TextElement { value } => out.push_str(value),
                    PatternElement::Placeable { .. } => return None,
                }
            }
            let out = out.trim().to_string();
            (!out.is_empty()).then_some(out)
        }
        _ => None,
    })
}

/// One language's bundle, built the first time it is asked for after a (re)load: the
/// built-in files, then each folder's, each ID from a later file replacing the earlier one.
/// A message that fails to parse is dropped and the rest of its file still loads; the
/// catalog tests catch it in the shipped files, and [`problems`] names it in the others.
fn bundle(lang: Lang) -> Arc<Bundle> {
    let reg = registry().read().unwrap_or_else(|e| e.into_inner());
    let i = if lang.index() < reg.langs.len() {
        lang.index()
    } else {
        0
    };
    reg.bundles[i]
        .get_or_init(|| {
            let info = &reg.langs[i];
            build_bundle(info, i, &reg.dirs)
        })
        .clone()
}

fn build_bundle(info: &Info, index: usize, dirs: &[PathBuf]) -> Arc<Bundle> {
    let id: LanguageIdentifier = info.code.parse().unwrap_or_default();
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // Qt and Slint draw the isolation marks Fluent puts around arguments as boxes,
    // and every language here runs left to right.
    bundle.set_use_isolating(false);
    // A number argument with a fraction takes the language's decimal mark ("12,5")
    if info.decimal == ',' {
        bundle.set_formatter(Some(decimal_comma));
    }
    if let Some((_, files)) = CATALOG.get(index) {
        for (name, text) in files {
            let resource = FluentResource::try_new(text.to_string()).unwrap_or_else(|(r, e)| {
                tracing::warn!("i18n/{}/{name}: {} parse errors", info.code, e.len());
                r
            });
            if let Err(e) = bundle.add_resource(resource) {
                tracing::warn!("i18n/{}/{name}: {} clashing IDs", info.code, e.len());
            }
        }
    }
    for (_, text) in disk_files(dirs, info.code, &mut Vec::new()) {
        let resource = FluentResource::try_new(text).unwrap_or_else(|(r, _)| r);
        bundle.add_resource_overriding(resource);
    }
    Arc::new(bundle)
}

/// The locale chrono names months and weekdays in, for a date pattern from the catalog
/// formatted with `format_localized`. English reads the British way: 17 Oct, 24-hour.
pub fn chrono_locale(lang: Lang) -> chrono::Locale {
    info(lang).locale
}

/// Fluent's formatter for a language that writes "12,5": every number with a fraction.
fn decimal_comma<M>(value: &FluentValue, _: &M) -> Option<String> {
    match value {
        FluentValue::Number(n) => {
            let s = n.as_string();
            s.contains('.').then(|| s.replace('.', ","))
        }
        _ => None,
    }
}

/// `text`, a number already written with a point ("1.5"), with the current language's
/// decimal mark instead.
pub fn decimal(text: &str) -> String {
    match lang().decimal_mark() {
        '.' => text.to_string(),
        mark => text.replace('.', &mark.to_string()),
    }
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Switch every later [`tr`] to `lang`. Words already on screen stay as they are until
/// the shell asks again.
pub fn set_lang(lang: Lang) {
    CURRENT.store(lang.index(), Ordering::Relaxed);
}

/// The language [`tr`] speaks now, English until a shell sets one.
pub fn lang() -> Lang {
    Lang(CURRENT.load(Ordering::Relaxed) as u16)
}

/// The words for message `id` in the current language, with `args` filled in.
///
/// `id` names a message (`player-skip-intro`) or one of its attributes
/// (`player-skip-intro.tip`). An ID the language lacks comes out in English; one English
/// lacks too comes out as the ID itself, so a gap shows on screen instead of a blank.
pub fn tr(id: &str, args: &[(&str, Arg)]) -> String {
    tr_in(lang(), id, args)
}

/// [`tr`] in a given language, whatever the current one is. A translation that does not
/// format cleanly, such as one naming a variable English does not pass, gives way to the
/// English rather than showing `{$cout}`.
pub fn tr_in(lang: Lang, id: &str, args: &[(&str, Arg)]) -> String {
    let own = (lang != Lang::En).then(|| bundle(lang));
    words_from(own.as_deref(), &bundle(Lang::En), id, args)
}

/// The words for `id` from `own`, a language's bundle, or else from `english`, or else the
/// ID itself. A translation that does not format cleanly gives way to the English.
fn words_from(own: Option<&Bundle>, english: &Bundle, id: &str, args: &[(&str, Arg)]) -> String {
    if let Some((text, clean)) = own.and_then(|b| format(b, id, args)) {
        if clean {
            return text;
        }
        tracing::warn!("i18n: {id} does not format, shown in English");
    }
    format(english, id, args)
        .map(|(text, _)| text)
        .unwrap_or_else(|| id.to_string())
}

/// Whether English has message `id` (or `id.attr`). The catalog check and the tests use
/// it to prove every ID the code asks for exists.
pub fn exists(id: &str) -> bool {
    lookup(&bundle(Lang::En), id).is_some()
}

/// Every message and attribute ID one language has, built-in files and folders together.
pub fn ids(lang: Lang) -> std::collections::BTreeSet<String> {
    let mut texts: Vec<String> = CATALOG
        .get(lang.index())
        .map(|(_, files)| files.iter().map(|(_, t)| t.to_string()).collect())
        .unwrap_or_default();
    texts.extend(
        disk_files(&dirs(), lang.code(), &mut Vec::new())
            .into_iter()
            .map(|(_, t)| t),
    );
    let mut out = std::collections::BTreeSet::new();
    for text in texts {
        let resource = fluent_syntax::parser::parse(text.as_str()).unwrap_or_else(|(r, _)| r);
        for entry in &resource.body {
            let Entry::Message(m) = entry else { continue };
            if m.value.is_some() {
                out.insert(m.id.name.to_string());
            }
            for a in &m.attributes {
                out.insert(format!("{}.{}", m.id.name, a.id.name));
            }
        }
    }
    out
}

/// Whether chrono names months in `locale` (`sv_SE`), the shape `language-locale` takes.
pub fn locale_known(locale: &str) -> bool {
    chrono::Locale::try_from(locale).is_ok()
}

/// Whether `code` can name a language folder: a BCP 47 tag such as `sv` or `en-GB`.
pub fn valid_code(code: &str) -> bool {
    // BCP 47 allows a 5 to 8 letter language subtag, so `notes` would parse; every real
    // language here has a 2 or 3 letter one
    code.parse::<LanguageIdentifier>()
        .is_ok_and(|id| (2..=3).contains(&id.language.as_str().len()))
}

/// Every message and attribute ID the shipped English has, read once: the set a language
/// someone adds is measured against, whatever an `en/` folder on disk adds.
pub fn shipped_english_ids() -> &'static std::collections::BTreeSet<String> {
    static IDS: OnceLock<std::collections::BTreeSet<String>> = OnceLock::new();
    IDS.get_or_init(|| {
        let mut out = std::collections::BTreeSet::new();
        for (_, text) in builtin_files(Lang::En) {
            out.extend(ids_in(text));
        }
        out
    })
}

/// The message and attribute IDs one Fluent text defines.
fn ids_in(text: &str) -> std::collections::BTreeSet<String> {
    let resource = fluent_syntax::parser::parse(text).unwrap_or_else(|(r, _)| r);
    let mut out = std::collections::BTreeSet::new();
    for entry in &resource.body {
        let Entry::Message(m) = entry else { continue };
        if m.value.is_some() {
            out.insert(m.id.name.to_string());
        }
        for a in &m.attributes {
            out.insert(format!("{}.{}", m.id.name, a.id.name));
        }
    }
    out
}

/// The language folders directly in `dir`, by code, sorted: what a person added there.
pub fn language_folders(dir: &Path) -> Vec<String> {
    codes_in(&[dir.to_path_buf()])
}

/// The message and attribute IDs the `.ftl` files directly in `folder` define, and how many
/// mistakes in them kept part of a file from loading.
pub fn folder_ids(folder: &Path) -> (std::collections::BTreeSet<String>, usize) {
    let mut ids = std::collections::BTreeSet::new();
    let mut mistakes = 0;
    for path in ftl_files(folder) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            mistakes += 1;
            continue;
        };
        let resource = match fluent_syntax::parser::parse(text.as_str()) {
            Ok(r) => r,
            Err((r, errors)) => {
                mistakes += errors.len();
                r
            }
        };
        for entry in &resource.body {
            let Entry::Message(m) = entry else { continue };
            if m.value.is_some() {
                ids.insert(m.id.name.to_string());
            }
            for a in &m.attributes {
                ids.insert(format!("{}.{}", m.id.name, a.id.name));
            }
        }
    }
    (ids, mistakes)
}

/// The files the app ships for `lang`, as (file name, text); empty for one from disk. A new
/// translation starts as a copy of these.
pub fn builtin_files(lang: Lang) -> &'static [(&'static str, &'static str)] {
    CATALOG
        .get(lang.index())
        .map(|(_, f)| f.as_slice())
        .unwrap_or(&[])
}

/// The IDs `lang` has whose words still read exactly as the English: a copy not yet
/// translated, or a word that is the same in both.
pub fn same_as_english(lang: Lang) -> Vec<String> {
    let (own, english) = (bundle(lang), bundle(Lang::En));
    let raw = |b: &Bundle, id: &str| {
        let pattern = lookup(b, id)?;
        Some(
            b.format_pattern(pattern, None, &mut Vec::new())
                .into_owned(),
        )
    };
    ids(lang)
        .into_iter()
        .filter(|id| raw(&own, id).is_some_and(|t| raw(&english, id) == Some(t)))
        .collect()
}

/// The pattern behind `id`: the message's value, or the attribute after a dot.
fn lookup<'b>(bundle: &'b Bundle, id: &str) -> Option<&'b Pattern<&'b str>> {
    let (name, attr) = match id.split_once('.') {
        Some((name, attr)) => (name, Some(attr)),
        None => (id, None),
    };
    let message = bundle.get_message(name)?;
    match attr {
        Some(attr) => Some(message.get_attribute(attr)?.value()),
        None => message.value(),
    }
}

/// The formatted words, and whether they formatted without an error.
fn format(bundle: &Bundle, id: &str, args: &[(&str, Arg)]) -> Option<(String, bool)> {
    let pattern = lookup(bundle, id)?;
    let mut fluent_args = FluentArgs::new();
    for (key, arg) in args {
        let value = match arg {
            Arg::Str(s) => FluentValue::from(s.to_string()),
            Arg::Num(n) => FluentValue::from(*n),
        };
        fluent_args.set(*key, value);
    }
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, Some(&fluent_args), &mut errors);
    if !errors.is_empty() {
        tracing::debug!("i18n {id}: {errors:?}");
    }
    Some((text.into_owned(), errors.is_empty()))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use fluent_syntax::ast::{self, Entry};

    use super::*;

    #[test]
    fn a_locale_in_any_shape_picks_its_language() {
        assert_eq!(Lang::from_locale("da_DK.UTF-8"), Lang::Da);
        assert_eq!(Lang::from_locale("pt_BR"), Lang::PtBr);
        assert_eq!(Lang::from_locale("pt-PT"), Lang::PtBr);
        assert_eq!(Lang::from_locale("zh-Hans-CN"), Lang::ZhCn);
        assert_eq!(Lang::from_locale("ja"), Lang::Ja);
        assert_eq!(Lang::from_locale("DE-at"), Lang::De);
        assert_eq!(Lang::from_locale("en_US@euro"), Lang::En);
        assert_eq!(Lang::from_locale("nb-NO"), Lang::En);
        assert_eq!(Lang::from_locale("C"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }

    #[test]
    fn every_code_names_one_language_and_parses_as_a_tag() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
            assert_eq!(Lang::from_locale(lang.code()), lang);
            assert!(lang.code().parse::<LanguageIdentifier>().is_ok());
        }
        assert_eq!(Lang::from_code("pt-br"), None);
    }

    #[test]
    fn the_catalog_lists_each_language_at_its_place() {
        for (i, lang) in Lang::ALL.into_iter().enumerate() {
            assert_eq!(lang.index(), i);
            assert_eq!(CATALOG[i].0, lang.code());
        }
    }

    #[test]
    fn every_file_parses_and_no_id_is_defined_twice() {
        for lang in Lang::ALL {
            let mut bundle: Bundle = FluentBundle::new_concurrent(vec![]);
            for (name, text) in CATALOG[lang.index()].1 {
                let resource = FluentResource::try_new(text.to_string())
                    .unwrap_or_else(|(_, e)| panic!("i18n/{}/{name}: {e:?}", lang.code()));
                bundle
                    .add_resource(resource)
                    .unwrap_or_else(|e| panic!("i18n/{}/{name}: {e:?}", lang.code()));
            }
        }
    }

    /// Every message and attribute of one language, by `id` or `id.attr`, with the
    /// variables it reads.
    fn patterns(lang: Lang) -> Vec<(String, &'static str, BTreeSet<String>)> {
        let mut out = Vec::new();
        for (name, text) in CATALOG[lang.index()].1 {
            let resource = FluentResource::try_new(text.to_string()).unwrap();
            for entry in resource.entries() {
                let Entry::Message(m) = entry else { continue };
                if let Some(value) = &m.value {
                    out.push((m.id.name.to_string(), name, vars(value)));
                }
                for a in &m.attributes {
                    let id = format!("{}.{}", m.id.name, a.id.name);
                    out.push((id, name, vars(&a.value)));
                }
            }
        }
        out
    }

    fn vars(value: &ast::Pattern<&str>) -> BTreeSet<String> {
        fn inline(e: &ast::InlineExpression<&str>, out: &mut BTreeSet<String>) {
            match e {
                ast::InlineExpression::VariableReference { id } => {
                    out.insert(id.name.to_string());
                }
                ast::InlineExpression::FunctionReference { arguments, .. } => call(arguments, out),
                ast::InlineExpression::TermReference {
                    arguments: Some(arguments),
                    ..
                } => call(arguments, out),
                ast::InlineExpression::Placeable { expression } => expr(expression, out),
                _ => {}
            }
        }
        fn call(a: &ast::CallArguments<&str>, out: &mut BTreeSet<String>) {
            a.positional.iter().for_each(|e| inline(e, out));
            a.named.iter().for_each(|n| inline(&n.value, out));
        }
        fn expr(e: &ast::Expression<&str>, out: &mut BTreeSet<String>) {
            match e {
                ast::Expression::Inline(e) => inline(e, out),
                ast::Expression::Select { selector, variants } => {
                    inline(selector, out);
                    for v in variants {
                        pattern(&v.value, out);
                    }
                }
            }
        }
        fn pattern(p: &ast::Pattern<&str>, out: &mut BTreeSet<String>) {
            for el in &p.elements {
                if let ast::PatternElement::Placeable { expression } = el {
                    expr(expression, out);
                }
            }
        }
        let mut out = BTreeSet::new();
        pattern(value, &mut out);
        out
    }

    #[test]
    fn every_translation_has_an_english_source_and_reads_only_its_variables() {
        let english: BTreeMap<String, BTreeSet<String>> = patterns(Lang::En)
            .into_iter()
            .map(|(id, _, vars)| (id, vars))
            .collect();
        for lang in Lang::ALL {
            for (id, file, vars) in patterns(lang) {
                let Some(source) = english.get(&id) else {
                    panic!("i18n/{}/{file}: {id} is not in English", lang.code());
                };
                let extra: Vec<_> = vars.difference(source).collect();
                assert!(
                    extra.is_empty(),
                    "i18n/{}/{file}: {id} reads {extra:?}, which English never passes",
                    lang.code()
                );
            }
        }
    }

    fn patterns_of(lang: Lang) -> Vec<String> {
        patterns(lang).into_iter().map(|(id, _, _)| id).collect()
    }

    /// The `-terms` a pattern refers to, however deep in a select or a call.
    fn terms_in(p: &ast::Pattern<&str>, out: &mut BTreeSet<String>) {
        fn inline(e: &ast::InlineExpression<&str>, out: &mut BTreeSet<String>) {
            match e {
                ast::InlineExpression::TermReference { id, arguments, .. } => {
                    out.insert(id.name.to_string());
                    if let Some(a) = arguments {
                        call(a, out);
                    }
                }
                ast::InlineExpression::FunctionReference { arguments, .. } => call(arguments, out),
                ast::InlineExpression::Placeable { expression } => expr(expression, out),
                _ => {}
            }
        }
        fn call(a: &ast::CallArguments<&str>, out: &mut BTreeSet<String>) {
            a.positional.iter().for_each(|e| inline(e, out));
            a.named.iter().for_each(|n| inline(&n.value, out));
        }
        fn expr(e: &ast::Expression<&str>, out: &mut BTreeSet<String>) {
            match e {
                ast::Expression::Inline(e) => inline(e, out),
                ast::Expression::Select { selector, variants } => {
                    inline(selector, out);
                    variants.iter().for_each(|v| terms_in(&v.value, out));
                }
            }
        }
        for el in &p.elements {
            if let ast::PatternElement::Placeable { expression } = el {
                expr(expression, out);
            }
        }
    }

    #[test]
    fn every_term_a_language_uses_is_defined_in_that_language() {
        // A bundle reads only its own language's files, so a `-term` defined in English alone
        // is an error everywhere else, and the whole message falls back to English
        for lang in Lang::ALL {
            let (mut defined, mut used) = (BTreeSet::new(), BTreeSet::new());
            for (_, text) in CATALOG[lang.index()].1 {
                let resource = FluentResource::try_new(text.to_string()).unwrap();
                for entry in resource.entries() {
                    match entry {
                        Entry::Term(t) => {
                            defined.insert(t.id.name.to_string());
                            terms_in(&t.value, &mut used);
                        }
                        Entry::Message(m) => {
                            if let Some(v) = &m.value {
                                terms_in(v, &mut used);
                            }
                            m.attributes
                                .iter()
                                .for_each(|a| terms_in(&a.value, &mut used));
                        }
                        _ => {}
                    }
                }
            }
            let missing: Vec<_> = used.difference(&defined).collect();
            assert!(
                missing.is_empty(),
                "i18n/{} uses {missing:?} without defining them",
                lang.code()
            );
        }
    }

    #[test]
    fn a_message_that_does_not_format_says_so() {
        let mut bundle: Bundle = FluentBundle::new_concurrent(vec![]);
        bundle.set_use_isolating(false);
        let text = "broken = { $cout } shows\nfine = { $count } shows\n";
        bundle
            .add_resource(FluentResource::try_new(text.to_string()).unwrap())
            .unwrap();
        let args = [("count", Arg::from(2))];
        assert!(!format(&bundle, "broken", &args).unwrap().1);
        assert_eq!(
            format(&bundle, "fine", &args),
            Some(("2 shows".to_string(), true))
        );
    }

    #[test]
    fn a_date_names_its_month_in_the_language() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 10, 17).unwrap();
        let month = |lang| {
            day.format_localized("%-d %b", chrono_locale(lang))
                .to_string()
        };
        assert_eq!(month(Lang::En), "17 Oct");
        assert_eq!(month(Lang::De), "17 Okt");
        assert!(month(Lang::Ru).contains("окт"));
    }

    #[test]
    fn a_fraction_takes_the_language_s_decimal_mark() {
        let ep = |lang| tr_in(lang, "episode-number", &[("number", 12.5.into())]);
        assert_eq!(ep(Lang::En), "Episode 12.5");
        assert!(ep(Lang::Da).contains("12,5"), "{}", ep(Lang::Da));
        assert!(ep(Lang::Ja).contains("12.5"), "{}", ep(Lang::Ja));
        let whole = tr_in(Lang::De, "episode-number", &[("number", 12.into())]);
        assert!(whole.contains("12") && !whole.contains(','), "{whole}");
    }

    #[test]
    fn a_number_picks_the_plural_its_language_uses() {
        let eps = |lang, n: u64| tr_in(lang, "count-episodes", &[("count", n.into())]);
        assert_eq!(eps(Lang::En, 1), "1 episode");
        assert_eq!(eps(Lang::En, 5), "5 episodes");
        assert_eq!(eps(Lang::Da, 1), "1 afsnit");
        assert_eq!(eps(Lang::Pl, 1), "1 odcinek");
        assert_eq!(eps(Lang::Pl, 3), "3 odcinki");
        assert_eq!(eps(Lang::Pl, 5), "5 odcinków");
        assert_eq!(eps(Lang::Pl, 22), "22 odcinki");
    }

    #[test]
    fn a_missing_id_falls_back_to_english_then_to_itself() {
        let made = |ftl: &str| {
            let mut b: Bundle = FluentBundle::new_concurrent(vec![]);
            b.set_use_isolating(false);
            b.add_resource(FluentResource::try_new(ftl.to_string()).unwrap())
                .unwrap();
            b
        };
        let english = made("only-english = Hello\nboth = Hello both\nbroken = { $n } left\n");
        let own = made("both = Hej begge\nbroken = { $m } tilbage\n");
        let n = [("n", Arg::from(2))];
        assert_eq!(words_from(Some(&own), &english, "both", &[]), "Hej begge");
        assert_eq!(
            words_from(Some(&own), &english, "only-english", &[]),
            "Hello"
        );
        assert_eq!(words_from(Some(&own), &english, "broken", &n), "2 left");
        assert_eq!(words_from(Some(&own), &english, "nowhere", &[]), "nowhere"); // i18n: none

        let args = [("count", Arg::from(2))];
        // Any message one language lacks reads as the English, while translations are partial
        for lang in Lang::ALL {
            let missing = (patterns_of(Lang::En).into_iter())
                .find(|id| !id.contains('.') && lookup(&bundle(lang), id).is_none());
            if let Some(id) = missing {
                assert_eq!(tr_in(lang, &id, &[]), tr_in(Lang::En, &id, &[]), "{id}");
            }
        }
        assert_eq!(tr_in(Lang::De, "no-such-message", &[]), "no-such-message"); // i18n: none
        let attr = tr_in(Lang::En, "count-episodes.tip", &args); // i18n: none
        assert_eq!(attr, "count-episodes.tip");
        assert!(exists("count-episodes"));
        assert!(!exists("no-such-message"));
    }

    /// The folders are global, so one test covers the whole disk round: load, override,
    /// add a language, edit, reload, report a broken file.
    #[test]
    fn words_on_disk_override_and_add_languages_and_reload() {
        let root = std::env::temp_dir().join(format!("anibeam-i18n-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("da")).unwrap();
        std::fs::create_dir_all(root.join("tlh")).unwrap();
        for junk in ["da.bak", "notes"] {
            std::fs::create_dir_all(root.join(junk)).unwrap();
            std::fs::write(root.join(junk).join("old.ftl"), "x = y\n").unwrap();
        }
        std::fs::write(
            root.join("da/mine.ftl"),
            "core-agent-none = { $count } stykker\n",
        )
        .unwrap();
        std::fs::write(
            root.join("tlh/words.ftl"),
            "language-name = tlhIngan Hol\nlanguage-decimal-mark = ,\nepisode-number = Qagh { $number }\n",
        )
        .unwrap();
        let before = generation();
        set_dirs(vec![root.clone(), root.join("missing")]);
        assert!(generation() > before);

        let n = [("count", Arg::from(3))];
        assert_eq!(tr_in(Lang::Da, "core-agent-none", &n), "3 stykker");
        // An ID the file does not name still comes from the built-in Danish
        assert_eq!(tr_in(Lang::Da, "count-episodes", &n), "3 afsnit");
        assert!(tr_in(Lang::Da, "episode-number", &[("number", 2.into())]).contains('2'));

        let tlh = Lang::from_code("tlh").expect("a folder is a language");
        assert!(!tlh.is_builtin());
        assert_eq!(tlh.native_name(), "tlhIngan Hol");
        assert_eq!(tlh.decimal_mark(), ',');
        assert!(languages().contains(&tlh));
        assert_eq!(Lang::from_code("da.bak"), None);
        assert!(valid_code("en-pirate") && valid_code("pt-BR") && valid_code("tlh"));
        assert!(!valid_code("notes") && !valid_code("") && !valid_code("x-pirate"));
        assert_eq!(Lang::from_locale("tlh"), tlh);
        assert_eq!(
            tr_in(tlh, "episode-number", &[("number", 1.5.into())]),
            "Qagh 1,5"
        );
        assert_eq!(tr_in(tlh, "count-episodes", &n), "3 episodes");
        assert!(ids(tlh).contains("episode-number"));
        assert_eq!(
            language_folders(&root),
            vec!["da".to_string(), "tlh".to_string()]
        );
        let (found, mistakes) = folder_ids(&root.join("tlh"));
        assert!(found.contains("episode-number") && mistakes == 0);
        assert!(shipped_english_ids().contains("episode-number"));
        assert!(!shipped_english_ids().contains("language-name"));

        std::fs::write(
            root.join("da/mine.ftl"),
            "core-agent-none = { $count } ting\n",
        )
        .unwrap();
        std::fs::write(
            root.join("tlh/broken.ftl"),
            "fine = ok\nthis is not fluent\n",
        )
        .unwrap();
        reload();
        assert!(
            folder_ids(&root.join("tlh")).1 > 0,
            "a broken file counts as a mistake"
        );
        assert_eq!(tr_in(Lang::Da, "core-agent-none", &n), "3 ting");
        assert_eq!(
            tr_in(tlh, "episode-number", &[("number", 2.into())]),
            "Qagh 2"
        );
        assert_eq!(
            problems()
                .iter()
                .filter(|p| p.contains("broken.ftl:2"))
                .count(),
            1,
            "{:?}",
            problems()
        );
        // A disk language's own description follows an edit too
        std::fs::write(
            root.join("tlh/words.ftl"),
            "language-name = Klingon\nepisode-number = Qagh { $number }\n",
        )
        .unwrap();
        reload();
        assert_eq!(tlh.native_name(), "Klingon");
        assert_eq!(tlh.decimal_mark(), '.');

        set_dirs(Vec::new());
        assert!(!tr_in(Lang::Da, "core-agent-none", &n).contains("ting"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
