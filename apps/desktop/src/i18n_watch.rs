//! Translation folders on disk (#1583): where the catalog reads words from besides the
//! built-in ones, and a watcher that reloads them on every edit so the window shows the new
//! words without a restart.
//!
//! Two folders, read in this order so the second wins:
//!
//! - a development folder: `ANIBEAM_I18N_DIR`, or, in a build that reads QML from disk, the
//!   `i18n/` beside `ANIBEAM_QML_DIR` (an install folder) or at the repo root (a checkout);
//! - the person's own: `i18n/` in the config folder, made on first start so it is there to
//!   put a language in.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notify_debouncer_full::notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, new_debouncer};

use anibeam_core::i18n;

/// The person's own translation folder under the config folder.
pub fn user_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("i18n")
}

/// The development folder, when this run has one.
fn dev_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ANIBEAM_I18N_DIR") {
        return Some(PathBuf::from(dir));
    }
    #[cfg(any(debug_assertions, feature = "dev-qml"))]
    if let Some(qml) = std::env::var_os("ANIBEAM_QML_DIR") {
        return beside_qml(Path::new(&qml));
    }
    None
}

/// The `i18n/` that goes with a QML folder: next to it in an install folder, or two levels
/// further up in a checkout (`apps/desktop/qml`).
fn beside_qml(qml: &Path) -> Option<PathBuf> {
    let qml = std::fs::canonicalize(qml).unwrap_or_else(|_| qml.to_path_buf());
    [qml.join("../i18n"), qml.join("../../../i18n")]
        .into_iter()
        .find(|d| d.join("en").is_dir())
        .map(|d| std::fs::canonicalize(&d).unwrap_or(d))
}

/// Hand the catalog its folders and read them. main() calls this before the saved language
/// is read, so a language from disk can be the saved one.
pub fn install(config_dir: &Path) {
    let user = user_dir(config_dir);
    let _ = std::fs::create_dir_all(&user);
    let dirs: Vec<PathBuf> = dev_dir().into_iter().chain([user]).collect();
    i18n::set_dirs(dirs);
    // `anibeam ctl` runs this binary once per command; only the window says what is wrong
    if crate::runtime::args().ctl.is_none() {
        report();
    }
}

fn report() {
    for p in i18n::problems() {
        eprintln!("anibeam: translation problem: {p}");
    }
}

/// Whether a path is something the catalog reads: a `.ftl` file, or a folder (a language
/// folder made or removed).
fn matters(path: &Path) -> bool {
    let hidden = path
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|n| n.starts_with('.'));
    !hidden && (path.extension().is_some_and(|e| e == "ftl") || path.extension().is_none())
}

/// Watch every folder the catalog reads. On a change, read them again and move
/// `Shell.wordsGeneration`, which every `words.t()` binding reads.
pub fn start(shell: cxx_qt::CxxQtThread<crate::bridge::shell::qobject::Shell>) {
    let args = crate::runtime::args();
    if args.shoot.is_some() || args.drive.is_some() {
        return;
    }
    // Only folders there now are watched; one made later is read on the next restart
    let (dirs, missing): (Vec<PathBuf>, Vec<PathBuf>) =
        i18n::dirs().into_iter().partition(|d| d.is_dir());
    for d in missing {
        eprintln!(
            "anibeam: translation folder {} does not exist, not watched",
            d.display()
        );
    }
    if dirs.is_empty() {
        return;
    }
    crate::runtime::runtime().spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<()>();
        let mut debouncer = match new_debouncer(
            Duration::from_millis(150),
            None,
            move |res: DebounceEventResult| {
                let Ok(events) = res else { return };
                let changed = events.iter().any(|ev| {
                    crate::qml_watch::is_write_event(&ev.kind)
                        && ev.paths.iter().any(|p| matters(p))
                });
                if changed {
                    let _ = tx.send(());
                }
            },
        ) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("anibeam: translation watcher could not start: {e}");
                return;
            }
        };
        for dir in &dirs {
            if let Err(e) = debouncer.watch(dir, RecursiveMode::Recursive) {
                eprintln!(
                    "anibeam: translation watcher could not watch {}: {e}",
                    dir.display()
                );
            }
        }
        while rx.recv().await.is_some() {
            i18n::reload();
            report();
            let generation = i18n::generation() as i32;
            let sent = shell.queue(move |s| s.set_words_generation(generation));
            if sent.is_err() {
                break;
            }
        }
        drop(debouncer);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_translation_files_and_folders_matter() {
        assert!(matters(Path::new("/x/i18n/da/desktop.ftl")));
        assert!(matters(Path::new("/x/i18n/tlh")));
        assert!(!matters(Path::new("/x/i18n/da/.desktop.ftl.swp")));
        assert!(!matters(Path::new("/x/i18n/da/desktop.ftl~")));
        assert!(!matters(Path::new("/x/i18n/da/notes.txt")));
    }

    #[test]
    fn a_checkout_s_qml_finds_the_repo_catalog() {
        let qml = Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
        let found = beside_qml(&qml).expect("the repo has i18n/");
        assert!(found.join("en/desktop.ftl").is_file());
    }
}
