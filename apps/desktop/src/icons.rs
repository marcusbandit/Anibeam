//! Icons by name, found at run time (docs/addons/README.md), so a new glyph needs no
//! rebuild. A name is `prefix:glyph` (`lucide:snowflake`); a bare `snowflake` means
//! `lucide:snowflake`. A prefix belongs to an icon provider, which an add-on declares in its
//! manifest. The default UI declares Lucide the same way, through the same `register` call,
//! so the built-in icons have no path an add-on lacks.
//!
//! A name is looked for, first hit wins:
//!
//! 1. the provider's own folder: the default UI's are the binary's resources (and, in a build
//!    that reads QML from disk, the checkout's `assets/icons` before them);
//! 2. the person's folder, `<config>/icons/<prefix>/<glyph>.svg`;
//! 3. the cache, `<cache>/icons/<prefix>/<version>/<glyph>.svg`, where fetched glyphs stay,
//!    with the library's licence beside them;
//! 4. the provider's `fetch` address, once: the glyph is checked, kept in the cache and
//!    shown, and from then on works offline. A name no step finds shows a faint placeholder,
//!    never a broken image.
//!
//! The folders under `<config>` are watched: dropping an SVG or an add-on in shows it without
//! a restart.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};

use anibeam_core::net::{Http, HttpRequest};

use crate::addons::{self, Manifest};

/// Where the binary's QML module keeps its resources.
const RESOURCES: &str = "qrc:/qt/qml/com/marcusrosado/Anibeam/";

/// What a name that resolves to nothing shows.
pub const PLACEHOLDER: &str = "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/icon-placeholder.svg";

/// The prefix a bare name takes: the icon set the default UI draws with.
const DEFAULT_PREFIX: &str = "lucide";

/// The glyphs in `assets/icons`, compiled in, sorted (build.rs).
const BUNDLED: &[&str] = include!(concat!(env!("OUT_DIR"), "/bundled_icons.rs"));

/// The largest SVG taken from a fetch or a folder. Lucide's run to about one kilobyte.
const MAX_SVG: u64 = 256 * 1024;

/// One fetch's ceiling, body included.
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);

/// Where an add-on's files are: a folder on disk, or the binary's own resources, which only
/// the default UI has (Rust cannot list a qrc folder, so its one icon folder is the
/// compiled-in list above).
#[derive(Clone, Debug, PartialEq)]
pub enum Root {
    Resources,
    Disk(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
enum Folder {
    Resources(String),
    Disk(PathBuf),
}

#[derive(Clone, Debug)]
struct Provider {
    prefix: String,
    addon: String,
    folders: Vec<Folder>,
    fetch: Option<String>,
    version: String,
    license: Option<String>,
    license_text: Option<String>,
}

/// The folders a registry reads, from the shell's paths.
#[derive(Clone, Debug)]
pub struct Layout {
    /// `<config>/addons`: one folder per add-on.
    pub addons: PathBuf,
    /// `<config>/icons`: the person's own glyphs, one folder per prefix.
    pub user: PathBuf,
    /// `<cache>/icons`: fetched glyphs.
    pub cache: PathBuf,
    /// The checkout or install folder the QML is read from in a dev build, whose
    /// `assets/icons` comes before the compiled-in one.
    pub dev_root: Option<PathBuf>,
}

/// What one name comes to right now.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Show this URL.
    Show(String),
    /// A fetch for it is under way; show nothing yet.
    Wait,
    /// Start this fetch and show nothing yet.
    Fetch(Fetch),
}

/// A glyph to fetch and where it goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Fetch {
    pub key: String,
    pub url: String,
    pub dest: PathBuf,
    /// The licence file beside it and its text.
    pub license: Option<(PathBuf, String)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Seen {
    At(String),
    Pending,
    Missing,
}

pub struct Registry {
    layout: Layout,
    providers: Vec<Provider>,
    seen: HashMap<String, Seen>,
    problems: Vec<String>,
}

impl Registry {
    /// The default UI's providers, then every add-on's in load order.
    pub fn load(layout: Layout) -> Registry {
        let mut r = Registry {
            layout,
            providers: Vec::new(),
            seen: HashMap::new(),
            problems: Vec::new(),
        };
        r.reload();
        r
    }

    /// Reads the manifests again and forgets every answer, for a change in a watched folder.
    pub fn reload(&mut self) {
        self.providers.clear();
        self.seen.clear();
        self.problems.clear();
        let mut roots = Vec::new();
        if let Some(dev) = &self.layout.dev_root {
            roots.push(Root::Disk(dev.clone()));
        }
        roots.push(Root::Resources);
        match addons::parse(addons::BUILT_IN) {
            Ok(m) => self.register(&m, &roots),
            Err(e) => self.problems.push(format!("built-in add-on: {e}")),
        }
        let (found, problems) = addons::discover(&self.layout.addons);
        self.problems.extend(problems);
        for (m, folder) in found {
            if self.providers.iter().any(|p| p.addon == m.addon.id) {
                self.problems.push(format!(
                    "add-on {}: id {} is already loaded",
                    folder.display(),
                    m.addon.id
                ));
                continue;
            }
            self.register(&m, &[Root::Disk(folder)]);
        }
    }

    /// Adds a manifest's icon providers. The one call every add-on goes through, the default
    /// UI included. A prefix already taken stays with whoever took it first: an add-on brings
    /// a library of its own, it never swaps the glyphs out from under another.
    pub fn register(&mut self, m: &Manifest, roots: &[Root]) {
        for p in &m.icon_providers {
            if let Some(owner) = self.providers.iter().find(|q| q.prefix == p.prefix) {
                self.problems.push(format!(
                    "add-on {}: icon prefix {} already belongs to {}",
                    m.addon.id, p.prefix, owner.addon
                ));
                continue;
            }
            let folders = match &p.folder {
                None => Vec::new(),
                Some(f) => roots
                    .iter()
                    .map(|root| match root {
                        Root::Resources => Folder::Resources(f.clone()),
                        Root::Disk(dir) => Folder::Disk(dir.join(f)),
                    })
                    .collect(),
            };
            let license_text = p
                .license_file
                .as_deref()
                .and_then(|f| roots.iter().find_map(|root| read_text(root, f)));
            self.providers.push(Provider {
                prefix: p.prefix.clone(),
                addon: m.addon.id.clone(),
                folders,
                fetch: p.fetch.clone(),
                version: p.version.clone().unwrap_or_else(|| "any".into()),
                license: p.license.clone(),
                license_text,
            });
        }
        self.seen.clear();
    }

    /// What the manifests got wrong, one line each, for the log.
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// The prefixes that resolve, in load order, each with the add-on that brought it.
    pub fn prefixes(&self) -> Vec<(String, String)> {
        self.providers
            .iter()
            .map(|p| (p.prefix.clone(), p.addon.clone()))
            .collect()
    }

    pub fn resolve(&mut self, raw: &str) -> Step {
        match self.seen.get(raw) {
            Some(Seen::At(url)) => return Step::Show(url.clone()),
            Some(Seen::Pending) => return Step::Wait,
            Some(Seen::Missing) => return Step::Show(PLACEHOLDER.into()),
            None => {}
        }
        let step = self.find(raw);
        let seen = match &step {
            Step::Show(url) if url == PLACEHOLDER => Seen::Missing,
            Step::Show(url) => Seen::At(url.clone()),
            Step::Wait | Step::Fetch(_) => Seen::Pending,
        };
        self.seen.insert(raw.to_string(), seen);
        step
    }

    /// A fetch is over. A kept glyph is found in the cache by the next `resolve`; a failed
    /// one shows the placeholder until a folder changes or the app starts again.
    pub fn finish(&mut self, key: &str, kept: bool) {
        if kept {
            self.seen.remove(key);
        } else {
            self.seen.insert(key.to_string(), Seen::Missing);
        }
    }

    fn find(&self, raw: &str) -> Step {
        let Some((prefix, glyph)) = split(raw) else {
            return Step::Show(PLACEHOLDER.into());
        };
        let provider = self.providers.iter().find(|p| p.prefix == prefix);
        for folder in provider.into_iter().flat_map(|p| &p.folders) {
            match folder {
                Folder::Resources(dir) => {
                    if dir == "assets/icons" && BUNDLED.binary_search(&glyph).is_ok() {
                        return Step::Show(format!("{RESOURCES}{dir}/{glyph}.svg"));
                    }
                }
                Folder::Disk(dir) => {
                    if let Some(url) = disk_url(&dir.join(format!("{glyph}.svg"))) {
                        return Step::Show(url);
                    }
                }
            }
        }
        let user = self.layout.user.join(prefix).join(format!("{glyph}.svg"));
        if let Some(url) = disk_url(&user) {
            return Step::Show(url);
        }
        let Some(p) = provider else {
            return Step::Show(PLACEHOLDER.into());
        };
        let kept = self.layout.cache.join(prefix).join(&p.version);
        let dest = kept.join(format!("{glyph}.svg"));
        if let Some(url) = disk_url(&dest) {
            return Step::Show(url);
        }
        let Some(template) = &p.fetch else {
            return Step::Show(PLACEHOLDER.into());
        };
        let license = p.license.as_ref().map(|spdx| {
            let text = match &p.license_text {
                Some(t) => t.clone(),
                None => format!("{spdx}\n"),
            };
            (kept.join("LICENSE"), text)
        });
        Step::Fetch(Fetch {
            key: raw.to_string(),
            url: template.replace("{name}", glyph),
            dest,
            license,
        })
    }
}

/// `lucide:snowflake` as its two parts; a bare name takes the default prefix.
fn split(raw: &str) -> Option<(&str, &str)> {
    let (prefix, glyph) = raw.split_once(':').unwrap_or((DEFAULT_PREFIX, raw));
    (addons::is_token(prefix, 32) && addons::is_token(glyph, 64)).then_some((prefix, glyph))
}

/// A file to show, as a URL that changes when the file does, so an edited glyph is never
/// served from Qt's image cache.
fn disk_url(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_SVG {
        return None;
    }
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis());
    let url = crate::bridge::fmt::file_url(&path.to_string_lossy(), cfg!(windows));
    Some(format!("{url}?v={stamp}"))
}

/// A text file of an add-on. The default UI's licence is compiled in.
fn read_text(root: &Root, file: &str) -> Option<String> {
    match root {
        Root::Resources => {
            (file == "assets/icons/LICENSE").then(|| include_str!("../assets/icons/LICENSE").into())
        }
        Root::Disk(dir) => std::fs::read_to_string(dir.join(addons::inside(file)?)).ok(),
    }
}

/// A fetched SVG made safe to keep and ready to tint. It has to be an SVG, small, and
/// self-contained: no script, no foreign content, no entity, and no reference that reaches
/// outside the file. `currentColor` becomes black, which QtSvg draws and Icon.qml's
/// ColorImage then tints like a bundled glyph.
pub fn clean_svg(body: &[u8]) -> Result<Vec<u8>, String> {
    if body.len() as u64 > MAX_SVG {
        return Err(format!("{} bytes is too large for an icon", body.len()));
    }
    let text = std::str::from_utf8(body).map_err(|_| "not UTF-8 text".to_string())?;
    let lower = text.to_ascii_lowercase();
    if !lower.contains("<svg") {
        return Err("not an SVG".into());
    }
    for banned in [
        "<script",
        "<foreignobject",
        "<image",
        "<!entity",
        "<!doctype",
        "<iframe",
    ] {
        if lower.contains(banned) {
            return Err(format!("an icon may not hold {banned}"));
        }
    }
    let outside = |key: &str| {
        lower.match_indices(key).any(|(at, _)| {
            let rest = lower[at + key.len()..].trim_start_matches(['"', '\'', ' ']);
            !rest.starts_with('#')
        })
    };
    if outside("href=") || outside("url(") {
        return Err("an icon may not refer to anything outside itself".into());
    }
    Ok(text.replace("currentColor", "#000000").into_bytes())
}

/// Fetches one glyph and keeps it, licence first. Written to a temporary name and moved
/// into place, so a dropped connection never leaves half a file that would read as an icon.
pub async fn fetch(http: &dyn Http, job: &Fetch) -> Result<(), String> {
    let req = HttpRequest::get(&job.url).timeout(FETCH_TIMEOUT);
    let res = http.send(req).await.map_err(|e| e.message)?;
    if !res.is_success() {
        return Err(format!("answered {}", res.status));
    }
    let svg = clean_svg(&res.body)?;
    keep(job, &svg).map_err(|e| e.to_string())
}

fn keep(job: &Fetch, svg: &[u8]) -> std::io::Result<()> {
    let dir = job.dest.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    if let Some((path, text)) = &job.license
        && !path.is_file()
    {
        std::fs::write(path, text)?;
    }
    let tmp = dir.join(format!(
        ".{}.part",
        job.dest.file_name().unwrap_or_default().to_string_lossy()
    ));
    std::fs::write(&tmp, svg)?;
    std::fs::rename(&tmp, &job.dest)
}

static DEV_ROOT: OnceLock<PathBuf> = OnceLock::new();
static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();

/// The folder a dev build reads its QML from has the default UI's `assets/` beside it: a
/// checkout's `apps/desktop`, or an install folder. main() calls this before the engine
/// loads. Only a build that can read QML from disk calls it.
#[cfg_attr(not(any(debug_assertions, feature = "dev-qml")), allow(dead_code))]
pub fn set_dev_qml_dir(qml: &Path) {
    let qml = std::fs::canonicalize(qml).unwrap_or_else(|_| qml.to_path_buf());
    if let Some(root) = qml.parent().filter(|r| r.join("assets/icons").is_dir()) {
        let _ = DEV_ROOT.set(root.to_path_buf());
    }
}

/// The layout this run reads, the two folders the person adds to made if missing, so they
/// are there to drop things in and to watch.
pub fn layout() -> Layout {
    let paths = crate::runtime::paths();
    let layout = Layout {
        addons: paths.addons_dir(),
        user: paths.user_icons_dir(),
        cache: paths.icon_cache_dir(),
        dev_root: DEV_ROOT.get().cloned(),
    };
    let _ = std::fs::create_dir_all(&layout.addons);
    let _ = std::fs::create_dir_all(&layout.user);
    layout
}

/// The registry the `Icons` singleton answers from.
pub fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(|| {
        let r = Registry::load(layout());
        report(&r);
        Mutex::new(r)
    })
}

pub fn report(r: &Registry) {
    for p in r.problems() {
        eprintln!("anibeam: {p}");
    }
}

/// Watches the person's two folders. On a change the manifests are read again, every answer
/// forgotten, and `changed` runs, which moves `Icons.revision` so every icon looks again.
pub fn watch(changed: impl Fn() + Send + 'static) {
    use notify_debouncer_full::notify::RecursiveMode;
    use notify_debouncer_full::{DebounceEventResult, new_debouncer};

    let args = crate::runtime::args();
    if args.shoot.is_some() || args.drive.is_some() || args.ctl.is_some() {
        return;
    }
    let l = layout();
    crate::runtime::runtime().spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<()>();
        let matters = |p: &Path| {
            let hidden = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            // A glyph, a manifest, or a folder made or removed
            !hidden && p.extension().is_none_or(|e| e == "svg" || e == "toml")
        };
        let mut debouncer = match new_debouncer(
            Duration::from_millis(150),
            None,
            move |res: DebounceEventResult| {
                let Ok(events) = res else { return };
                let hit = events.iter().any(|ev| {
                    crate::qml_watch::is_write_event(&ev.kind)
                        && ev.paths.iter().any(|p| matters(p))
                });
                if hit {
                    let _ = tx.send(());
                }
            },
        ) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("anibeam: icon folder watcher could not start: {e}");
                return;
            }
        };
        for dir in [&l.addons, &l.user] {
            if let Err(e) = debouncer.watch(dir, RecursiveMode::Recursive) {
                eprintln!("anibeam: could not watch {}: {e}", dir.display());
            }
        }
        while rx.recv().await.is_some() {
            {
                let mut r = registry().lock().unwrap_or_else(|e| e.into_inner());
                r.reload();
                report(&r);
            }
            changed();
        }
        drop(debouncer);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_core::net::{BoxFuture, HttpError, HttpResponse};

    const SNOWFLAKE: &str = r#"<!-- @license lucide-static v1.41.0 - ISC -->
<svg class="lucide" xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M2 12h20" /></svg>
"#;

    fn layout(dir: &Path) -> Layout {
        Layout {
            addons: dir.join("config/addons"),
            user: dir.join("config/icons"),
            cache: dir.join("cache/icons"),
            dev_root: None,
        }
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn shown(step: Step) -> String {
        match step {
            Step::Show(url) => url,
            other => panic!("expected a URL, got {other:?}"),
        }
    }

    #[test]
    fn a_bundled_glyph_comes_from_the_resources_with_or_without_its_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Registry::load(layout(dir.path()));
        assert!(r.problems().is_empty(), "{:?}", r.problems());
        let url = format!("{RESOURCES}assets/icons/snowflake.svg");
        assert_eq!(shown(r.resolve("snowflake")), url);
        assert_eq!(shown(r.resolve("lucide:snowflake")), url);
    }

    #[test]
    fn the_season_glyphs_ship_with_the_app() {
        for glyph in ["snowflake", "flower", "flower-2", "sun", "leaf"] {
            assert!(BUNDLED.binary_search(&glyph).is_ok(), "{glyph}");
        }
    }

    #[test]
    fn a_name_nothing_has_or_that_is_not_a_name_shows_the_placeholder() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Registry::load(layout(dir.path()));
        for raw in [
            "nobody:thing",
            "../../etc/passwd",
            "lucide:",
            "Sun",
            "a:b:c",
        ] {
            assert_eq!(shown(r.resolve(raw)), PLACEHOLDER, "{raw}");
        }
    }

    #[test]
    fn the_persons_folder_comes_before_the_cache_and_a_fetch() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Registry::load(layout(dir.path()));
        let mine = dir.path().join("config/icons/lucide/cherry.svg");
        write(&mine, SNOWFLAKE);
        let url = shown(r.resolve("lucide:cherry"));
        assert!(url.starts_with("file://"), "{url}");
        assert!(url.contains("/config/icons/lucide/cherry.svg?v="), "{url}");
        // A prefix no add-on registered still reads from the person's folder
        write(&dir.path().join("config/icons/mine/star.svg"), SNOWFLAKE);
        assert!(shown(r.resolve("mine:star")).contains("/mine/star.svg"));
    }

    #[test]
    fn a_glyph_nowhere_on_disk_is_fetched_once_with_its_licence() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Registry::load(layout(dir.path()));
        let Step::Fetch(job) = r.resolve("lucide:cherry") else {
            panic!("expected a fetch")
        };
        assert_eq!(
            job.url,
            "https://cdn.jsdelivr.net/npm/lucide-static@1.41.0/icons/cherry.svg"
        );
        assert_eq!(
            job.dest,
            dir.path().join("cache/icons/lucide/1.41.0/cherry.svg")
        );
        let (license, text) = job.license.clone().unwrap();
        assert_eq!(
            license,
            dir.path().join("cache/icons/lucide/1.41.0/LICENSE")
        );
        assert!(text.starts_with("ISC License"));
        // A second ask while it runs starts nothing
        assert_eq!(r.resolve("lucide:cherry"), Step::Wait);
    }

    struct Fake(u16, &'static str);
    impl Http for Fake {
        fn send(&self, _req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
            let res = HttpResponse {
                status: self.0,
                headers: Vec::new(),
                body: self.1.as_bytes().to_vec(),
            };
            Box::pin(async move { Ok(res) })
        }
    }

    fn block<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(f)
    }

    #[test]
    fn a_fetched_glyph_is_kept_tintable_and_then_found_offline() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Registry::load(layout(dir.path()));
        let Step::Fetch(job) = r.resolve("cherry") else {
            panic!("expected a fetch")
        };
        block(fetch(&Fake(200, SNOWFLAKE), &job)).unwrap();
        r.finish(&job.key, true);
        let kept = std::fs::read_to_string(&job.dest).unwrap();
        assert!(kept.contains("stroke=\"#000000\"") && !kept.contains("currentColor"));
        assert!(job.dest.with_file_name("LICENSE").is_file());
        let url = shown(r.resolve("cherry"));
        assert!(
            url.contains("/cache/icons/lucide/1.41.0/cherry.svg?v="),
            "{url}"
        );
        // A new registry, as after a restart with no network, finds it the same way
        let mut again = Registry::load(layout(dir.path()));
        assert_eq!(shown(again.resolve("cherry")), url);
    }

    #[test]
    fn a_failed_fetch_keeps_nothing_and_shows_the_placeholder() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Registry::load(layout(dir.path()));
        let Step::Fetch(job) = r.resolve("no-such-glyph") else {
            panic!("expected a fetch")
        };
        assert!(block(fetch(&Fake(404, "Not found"), &job)).is_err());
        assert!(block(fetch(&Fake(200, "<html>a captive portal</html>"), &job)).is_err());
        r.finish(&job.key, false);
        assert!(!job.dest.exists());
        assert_eq!(shown(r.resolve("no-such-glyph")), PLACEHOLDER);
    }

    #[test]
    fn an_svg_that_reaches_outside_itself_is_refused() {
        let wrap = |inner: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inner}</svg>");
        for bad in [
            wrap("<script>alert(1)</script>"),
            wrap("<image href=\"file:///etc/passwd\"/>"),
            wrap("<use href=\"https://example.com/a.svg#x\"/>"),
            wrap("<use xlink:href='other.svg#x'/>"),
            wrap("<path style=\"fill:url(https://example.com/x)\"/>"),
            wrap("<foreignObject/>"),
            format!("<!DOCTYPE svg [<!ENTITY a \"b\">]>{}", wrap("")),
            "x".repeat(MAX_SVG as usize + 1),
        ] {
            assert!(clean_svg(bad.as_bytes()).is_err(), "{bad:.60}");
        }
        let ok = wrap("<use href=\"#a\"/><path fill=\"url(#g)\"/>");
        assert!(clean_svg(ok.as_bytes()).is_ok());
    }

    #[test]
    fn an_add_on_registers_a_library_through_the_same_call() {
        let dir = tempfile::tempdir().unwrap();
        let addon = dir.path().join("config/addons/my-icons");
        write(
            &addon.join("addon.toml"),
            r#"
            [addon]
            id = "my-icons"
            api = 1
            [[icon_provider]]
            prefix = "ph"
            folder = "glyphs"
            fetch = "https://example.com/ph@2.1.0/{name}.svg"
            version = "2.1.0"
            license = "MIT"
            license_file = "LICENSE"
            # Lucide is the default UI's: this one is refused, the rest of the add-on loads
            [[icon_provider]]
            prefix = "lucide"
            folder = "glyphs"
            "#,
        );
        write(&addon.join("LICENSE"), "MIT License, in full\n");
        write(&addon.join("glyphs/house.svg"), SNOWFLAKE);
        let mut r = Registry::load(layout(dir.path()));
        assert_eq!(
            r.prefixes(),
            [
                ("lucide".to_string(), "anibeam.default".to_string()),
                ("ph".to_string(), "my-icons".to_string())
            ]
        );
        assert_eq!(r.problems().len(), 1);
        assert!(r.problems()[0].contains("already belongs to anibeam.default"));
        assert!(shown(r.resolve("ph:house")).contains("/my-icons/glyphs/house.svg"));
        // Lucide's own house still comes from the resources
        assert!(shown(r.resolve("lucide:house")).starts_with(RESOURCES));
        let Step::Fetch(job) = r.resolve("ph:acorn") else {
            panic!("expected a fetch")
        };
        assert_eq!(job.url, "https://example.com/ph@2.1.0/acorn.svg");
        assert_eq!(job.license.unwrap().1, "MIT License, in full\n");
    }

    #[test]
    fn a_dev_checkout_reads_its_own_folder_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut l = layout(dir.path());
        l.dev_root = Some(dir.path().join("checkout"));
        write(
            &dir.path().join("checkout/assets/icons/brand-new.svg"),
            SNOWFLAKE,
        );
        let mut r = Registry::load(l);
        assert!(shown(r.resolve("brand-new")).contains("/checkout/assets/icons/brand-new.svg"));
    }

    #[test]
    fn a_reload_forgets_answers_so_a_dropped_file_shows() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Registry::load(layout(dir.path()));
        assert_eq!(shown(r.resolve("mine:dot")), PLACEHOLDER);
        write(&dir.path().join("config/icons/mine/dot.svg"), SNOWFLAKE);
        r.reload();
        assert!(shown(r.resolve("mine:dot")).contains("/mine/dot.svg"));
    }
}
