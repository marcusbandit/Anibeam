// The build's version, for a binary's build script: desktop, CLI and phone each include it
// in a module (`mod version { include!("../../crates/net/build_version.rs"); }`) and call
// `version::emit()`, then name the build with `anibeam_core::name_build!()` first thing in
// main. It sets ANIBEAM_VERSION, the describe string or the shipped version, and
// ANIBEAM_RELEASE, the shipped version or the workspace's, for `version()` and `release()`
// in anibeam-net.
//
// It lives in the binaries, not in anibeam-net's own build script, so a new version or a new
// commit rebuilds only the binary. With the version compiled into net, every crate above it
// was rebuilt for each nightly, and a nightly that changed only the QML could not reuse the
// last build's compiled core (#1633).

use std::path::Path;
use std::process::Command;

pub fn emit() {
    let phone = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android" || os == "ios");
    watch_git();
    rerun_when_head_moves();
    let fallback = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    // A build CI ships says what it is: 2.4.0, 2.4.0-nightly.20261030.12 or 2.4.0-pr.280.3,
    // and is named by it. A build without it (a checkout, the AUR) describes itself from git.
    println!("cargo:rerun-if-env-changed=ANIBEAM_RELEASE_VERSION");
    let shipped = std::env::var("ANIBEAM_RELEASE_VERSION")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    // `release()`: what the update check reads its track and its age from. A build CI did
    // not make counts as the workspace version.
    let release = shipped.clone().unwrap_or_else(|| fallback.clone());
    // Each app describes itself from its own tags only: the desktop's v2.3.0, the phone's
    // android-v2.1.1 (on Android and the iPhone alike). Any other tag never names a version.
    // A nightly's or test build's tag (v2.4.0-nightly.20261030.12) is never one to describe
    // from: only a stable version is.
    let (pattern, exclude, prefix) = if phone {
        ("android-v[0-9]*", "android-v*-*", "android-v")
    } else {
        ("v[0-9]*", "v*-*", "v")
    };
    let describe = Command::new("git")
        .args([
            "describe",
            "--tags",
            "--match",
            pattern,
            "--exclude",
            exclude,
            "--dirty",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    // The same rewrite the PKGBUILD's pkgver() applies: v2.0.0-14-g1a2b3c4-dirty
    // becomes 2.0.0.r14.g1a2b3c4.dirty, so the binary and pacman agree.
    let version = describe
        .map(|d| {
            let d = d.strip_prefix(prefix).unwrap_or(&d).to_string();
            let d = d.replace("-dirty", ".dirty");
            let d = match d.find("-g") {
                Some(i) => {
                    let (head, tail) = d.split_at(i);
                    let head = match head.rfind('-') {
                        Some(j) => format!("{}.r{}", &head[..j], &head[j + 1..]),
                        None => head.to_string(),
                    };
                    format!("{head}.{}", &tail[1..])
                }
                None => d,
            };
            d.replace('-', ".")
        })
        .unwrap_or(fallback);
    let version = shipped.unwrap_or(version);
    println!("cargo:rustc-env=ANIBEAM_VERSION={version}");
    println!("cargo:rustc-env=ANIBEAM_RELEASE={release}");
}

/// On a branch, `.git/HEAD` names the ref and never changes when a commit lands; the ref
/// file does. Watch HEAD in the git dir (a worktree's own), the ref it points to in the
/// common dir, and packed-refs, so the described hash is never stale. Only files that
/// exist are named: cargo reruns a script on every build for a missing one.
fn rerun_when_head_moves() {
    let rev_parse = |arg: &str| {
        Command::new("git")
            .args(["rev-parse", arg])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| std::path::PathBuf::from(s.trim()))
    };
    let (Some(git_dir), Some(common)) = (rev_parse("--git-dir"), rev_parse("--git-common-dir"))
    else {
        return;
    };
    let head = git_dir.join("HEAD");
    let mut watch = vec![head.clone(), common.join("packed-refs")];
    if let Ok(text) = std::fs::read_to_string(&head)
        && let Some(r) = text.trim().strip_prefix("ref: ")
    {
        watch.push(common.join(r));
    }
    for path in watch.into_iter().filter(|p| p.exists()) {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

/// The version below changes with HEAD and the tags, so those are watched. Asked of git
/// rather than spelled `../.git/HEAD`: in a worktree `.git` is a file and HEAD lives under
/// the main checkout's `.git/worktrees/`, and a path that does not exist reads to Cargo as
/// changed on every build. Without git there is nothing to watch.
fn watch_git() {
    let paths = Command::new("git")
        .args(["rev-parse", "--git-path", "HEAD", "--git-path", "refs/tags"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    for path in paths.lines().map(str::trim).filter(|p| !p.is_empty()) {
        if Path::new(path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}
