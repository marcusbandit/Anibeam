// The bundled credentials' reader, shared by the build scripts of the crates that compile
// one in: this crate's (the tracker apps), the playback's (Discord) and the net's (fanart.tv
// and TMDB).
// Each `include!`s it, so `.env.local` is read one way. It is not a module of the crate; only build scripts use it.

use std::path::{Path, PathBuf};

/// Each of `names` from the environment first, so a packaging script or CI can set one
/// without a file, then from `.env.local` (`env_local`), handed to the crate this
/// build script compiles for `option_env!`. A value that comes out empty is not passed on
/// at all, which `option_env!` reads as no credential.
fn bundle(names: &[&str]) {
    let file = env_local();
    // Watched only when it exists: Cargo reads a missing file as changed, which would rerun
    // this script and rebuild the crate on every build of a clone without one. The cost is
    // that a newly created .env.local goes unnoticed until the scripts that read it are
    // touched: `touch crates/trackers/build.rs crates/playback/build.rs crates/net/build.rs`.
    if file.exists() {
        println!("cargo:rerun-if-changed={}", file.display());
    }
    let local = std::fs::read_to_string(&file).unwrap_or_default();
    for &name in names {
        println!("cargo:rerun-if-env-changed={name}");
        let value = std::env::var(name)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .or_else(|| dotenv_value(&local, name))
            .unwrap_or_default();
        if !value.is_empty() {
            println!("cargo:rustc-env={name}={value}");
        }
    }
}

/// `.env.local` at the workspace root, or the main checkout's when this is a linked worktree
/// without one: the file is gitignored, so `git worktree add` never brings it along, and the
/// build would come out with no credentials and no word of it (#1909).
fn env_local() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let own = root.join(".env.local");
    if own.exists() {
        return own;
    }
    main_checkout(&root)
        .map(|main| main.join(".env.local"))
        .filter(|shared| shared.exists())
        .unwrap_or(own)
}

/// The main checkout of the linked worktree at `root`, whose `.git` is a file reading
/// `gitdir: <main>/.git/worktrees/<name>`. None for anything else, a submodule included.
fn main_checkout(root: &Path) -> Option<PathBuf> {
    let link = std::fs::read_to_string(root.join(".git")).ok()?;
    // Git may write the path relative to the worktree; `join` keeps an absolute one
    let git_dir = root.join(link.strip_prefix("gitdir:")?.trim());
    let worktrees = git_dir.parent()?;
    if worktrees.file_name()? != "worktrees" {
        return None;
    }
    Some(worktrees.parent()?.parent()?.to_path_buf())
}

/// One `KEY=VALUE` line's value, the way a dotenv file is read: comments and blank lines
/// skipped, an `export ` prefix allowed, whitespace trimmed, one pair of matching quotes
/// around the value stripped, and on an unquoted value a ` #` comment after it dropped.
/// The last line naming the key wins, as it does for Vite.
fn dotenv_value(text: &str, name: &str) -> Option<String> {
    let mut found = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != name {
            continue;
        }
        let value = value.trim();
        let quoted = ['"', '\'']
            .iter()
            .find_map(|q| value.strip_prefix(*q).and_then(|v| v.strip_suffix(*q)));
        let value = match quoted {
            Some(inner) => inner,
            None => value.split_once(" #").map_or(value, |(v, _)| v),
        };
        found = Some(value.trim().to_string());
    }
    found.filter(|v| !v.is_empty())
}
