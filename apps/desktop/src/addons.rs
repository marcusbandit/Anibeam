//! Add-on manifests (docs/addons/README.md). An add-on is a folder with an `addon.toml` in
//! it. The default UI is one too: its manifest is `apps/desktop/addon.toml`, compiled in, and
//! it goes through the same parser and the same registration calls as any add-on, so it can
//! do nothing an add-on cannot.
//!
//! Only what the shell acts on today is read: who the add-on is and the icon providers it
//! brings. A table or key a later version adds is ignored here, so an add-on written for a
//! newer Anibeam still loads its icons; one that asks for a newer `api` is skipped whole.

use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

/// The add-on API this build speaks. A manifest that asks for more is skipped.
pub const API: u32 = 1;

/// The file that makes a folder an add-on.
pub const MANIFEST: &str = "addon.toml";

/// The default UI's own manifest.
pub const BUILT_IN: &str = include_str!("../addon.toml");

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Manifest {
    pub addon: Addon,
    #[serde(default, rename = "icon_provider")]
    pub icon_providers: Vec<IconProvider>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Addon {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    pub api: u32,
}

/// An icon library: the prefix its names carry (`lucide` in `lucide:snowflake`), a folder in
/// the add-on that holds `<name>.svg` files, and where to fetch a name the folder lacks.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct IconProvider {
    pub prefix: String,
    /// A folder inside the add-on, relative to its `addon.toml`.
    pub folder: Option<String>,
    /// An `https://` address with `{name}` where the glyph's name goes.
    pub fetch: Option<String>,
    /// The library's version, which names the cache folder fetched glyphs are kept in, so a
    /// new version never mixes with an old one.
    pub version: Option<String>,
    /// The library's licence as an SPDX name. Required with `fetch`: it is written beside
    /// every glyph kept in the cache.
    pub license: Option<String>,
    /// The licence's full text, a file inside the add-on.
    pub license_file: Option<String>,
}

/// Reads and checks a manifest. Every rule an add-on can break is named in the error.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let m: Manifest = toml::from_str(text).map_err(|e| e.message().to_string())?;
    if m.addon.api == 0 || m.addon.api > API {
        return Err(format!(
            "asks for add-on API {}; this Anibeam speaks {API}",
            m.addon.api
        ));
    }
    if !is_id(&m.addon.id) {
        return Err(format!(
            "id {:?} is not lower-case letters, digits, '.', '_' and '-'",
            m.addon.id
        ));
    }
    let mut prefixes = Vec::new();
    for p in &m.icon_providers {
        if !is_token(&p.prefix, 32) {
            return Err(format!(
                "icon prefix {:?} is not lower-case letters, digits and '-'",
                p.prefix
            ));
        }
        if prefixes.contains(&&p.prefix) {
            return Err(format!("icon prefix {:?} is declared twice", p.prefix));
        }
        prefixes.push(&p.prefix);
        for (key, path) in [("folder", &p.folder), ("license_file", &p.license_file)] {
            if let Some(path) = path
                && inside(path).is_none()
            {
                return Err(format!(
                    "{key} {path:?} of icon prefix {:?} leaves the add-on's folder",
                    p.prefix
                ));
            }
        }
        if let Some(fetch) = &p.fetch {
            if !fetch.starts_with("https://") || fetch.matches("{name}").count() != 1 {
                return Err(format!(
                    "fetch of icon prefix {:?} must be an https:// address with one {{name}}",
                    p.prefix
                ));
            }
            if p.license.as_deref().is_none_or(str::is_empty) {
                return Err(format!(
                    "icon prefix {:?} fetches glyphs but names no license",
                    p.prefix
                ));
            }
        }
        if let Some(v) = &p.version
            && (!(1..=32).contains(&v.len())
                || !v
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".+_-".contains(c))
                || v.chars().all(|c| c == '.'))
        {
            return Err(format!(
                "version {v:?} of icon prefix {:?} is not a plain version",
                p.prefix
            ));
        }
    }
    Ok(m)
}

/// Every add-on under `dir`, one folder each, in the order of their folder names, which is
/// the order they load in. A folder whose manifest does not read is skipped and named in
/// the problems, so one broken add-on never stops the others.
pub fn discover(dir: &Path) -> (Vec<(Manifest, PathBuf)>, Vec<String>) {
    let mut found = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (found, problems);
    };
    let mut folders: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.join(MANIFEST).is_file())
        .collect();
    folders.sort();
    for folder in folders {
        let path = folder.join(MANIFEST);
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| parse(&t))
        {
            Ok(m) => found.push((m, folder)),
            Err(e) => problems.push(format!("add-on {}: {e}", path.display())),
        }
    }
    (found, problems)
}

/// A relative path that stays inside its add-on: no root, no drive, no `..`.
pub fn inside(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    let ok = !path.is_empty()
        && !path.contains('\\')
        && p.components().all(|c| matches!(c, Component::Normal(_)));
    ok.then(|| p.to_path_buf())
}

/// An add-on id: `anibeam.default`, `my-icons`.
fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

/// A name part, a prefix or a glyph: lower-case letters, digits and inner dashes, as Lucide
/// spells its names, or underscores, at most `max` long.
pub fn is_token(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len())
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
        [addon]
        id = "my-icons"
        name = "My icons"
        api = 1

        [[icon_provider]]
        prefix = "ph"
        folder = "icons"
        fetch = "https://example.com/ph@2.1.0/{name}.svg"
        version = "2.1.0"
        license = "MIT"
        license_file = "LICENSE"

        # A table a later Anibeam reads, which this one leaves alone
        [[page]]
        id = "later"
    "#;

    #[test]
    fn the_built_in_manifest_reads_and_brings_lucide() {
        let m = parse(BUILT_IN).unwrap();
        assert_eq!(m.addon.id, "anibeam.default");
        let lucide = &m.icon_providers[0];
        assert_eq!(lucide.prefix, "lucide");
        assert_eq!(lucide.folder.as_deref(), Some("assets/icons"));
        assert_eq!(lucide.license.as_deref(), Some("ISC"));
        assert!(lucide.fetch.as_deref().unwrap().contains("@1.41.0/"));
    }

    #[test]
    fn a_manifest_with_unknown_tables_still_reads() {
        let m = parse(GOOD).unwrap();
        assert_eq!(m.icon_providers.len(), 1);
        assert_eq!(m.icon_providers[0].prefix, "ph");
    }

    #[test]
    fn every_broken_rule_is_refused_with_a_reason() {
        let cases = [
            (GOOD.replace("api = 1", "api = 2"), "API 2"),
            (GOOD.replace("api = 1", "api = 0"), "API 0"),
            (GOOD.replace("my-icons", "My Icons"), "id"),
            (GOOD.replace("\"ph\"", "\"../ph\""), "prefix"),
            (GOOD.replace("\"icons\"", "\"../outside\""), "leaves"),
            (GOOD.replace("\"icons\"", "\"/etc\""), "leaves"),
            (GOOD.replace("\"LICENSE\"", "\"a/../../b\""), "leaves"),
            (GOOD.replace("https://", "http://"), "https"),
            (GOOD.replace("{name}.svg", "x.svg"), "{name}"),
            (GOOD.replace("license = \"MIT\"", ""), "license"),
            (
                format!("{GOOD}\n[[icon_provider]]\nprefix = \"ph\""),
                "twice",
            ),
            (GOOD.replace("\"2.1.0\"", "\"../2\""), "plain version"),
            (GOOD.replace("\"2.1.0\"", "\"..\""), "plain version"),
        ];
        for (text, needle) in cases {
            let err = parse(&text).unwrap_err();
            assert!(err.contains(needle), "{needle:?} not in {err:?}");
        }
    }

    #[test]
    fn discover_loads_in_folder_order_and_skips_the_broken_one() {
        let dir = tempfile::tempdir().unwrap();
        for (folder, text) in [
            ("b-second", GOOD.replace("my-icons", "second")),
            ("a-first", GOOD.replace("my-icons", "first")),
            ("c-broken", "[addon]\nid = \"x\"".to_string()),
        ] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
            std::fs::write(dir.path().join(folder).join(MANIFEST), text).unwrap();
        }
        std::fs::create_dir_all(dir.path().join("no-manifest")).unwrap();
        let (found, problems) = discover(dir.path());
        let ids: Vec<_> = found.iter().map(|(m, _)| m.addon.id.as_str()).collect();
        assert_eq!(ids, ["first", "second"]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("c-broken"));
    }

    #[test]
    fn names_are_lucide_spellings_and_nothing_else() {
        for ok in ["snowflake", "flower-2", "circle-question-mark", "a_b"] {
            assert!(is_token(ok, 64), "{ok}");
        }
        for bad in [
            "",
            "-x",
            "x-",
            "X",
            "a/b",
            "..",
            "a.b",
            "a b",
            &"x".repeat(65),
        ] {
            assert!(!is_token(bad, 64), "{bad}");
        }
    }
}
