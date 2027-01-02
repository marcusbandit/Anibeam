// A release build on Windows is a GUI program: no console window opens beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod add;
mod addons;
mod app_icon;
mod args;
mod bridge;
mod control;
mod dbus;
mod devstats;
mod discord_link;
mod format;
mod home_view;
mod hosting;
mod i18n_watch;
mod icons;
mod inhibit;
#[cfg(target_os = "macos")]
mod iokit;
mod json;
mod library_view;
#[cfg(target_os = "macos")]
mod macnp;
mod media;
mod nowplaying;
mod paths;
mod player_config;
mod problem;
mod qml_watch;
mod read_cache;
mod runtime;
mod scan_summary;
mod scheme;
mod serve;
mod theme;
#[cfg(windows)]
mod winpower;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

pub const APP_ID: &str = "com.marcusrosado.Anibeam";
pub const MAIN_QML: &str = "qrc:/qt/qml/com/marcusrosado/Anibeam/qml/Main.qml";

/// Debug builds and the `dev-qml` feature only: ANIBEAM_QML_DIR=qml (relative to where it runs;
/// shoot.sh and drive.sh make it absolute) loads the QML from disk, so a QML-only edit shows up on the next run with no
/// cargo build. A directory without Main.qml is almost certainly a mistyped or wrongly
/// relative path, so it warns and keeps the compiled QML instead of claiming a disk load.
#[cfg(any(debug_assertions, feature = "dev-qml"))]
fn install_dev_qml_dir(
    mut engine: std::pin::Pin<&mut QQmlApplicationEngine>,
) -> std::pin::Pin<&mut QQmlApplicationEngine> {
    let Some(dir) = std::env::var_os("ANIBEAM_QML_DIR") else {
        return engine;
    };
    let dir = std::path::Path::new(&dir);
    if !dir.join("Main.qml").is_file() {
        eprintln!(
            "anibeam: ANIBEAM_QML_DIR={} has no Main.qml; using the compiled QML",
            dir.display()
        );
        return engine;
    }
    eprintln!("anibeam: loading QML from {}", dir.display());
    qml_watch::install_dir(dir.to_path_buf());
    icons::set_dev_qml_dir(dir);
    bridge::helpers::ffi::install_qml_dir(engine.as_mut(), &QString::from(&*dir.to_string_lossy()));
    engine
}

fn main() {
    // Before anything formats a word: the core, the bridges and QML all read it.
    bridge::tr::language_from_env();
    let argv: Vec<String> = std::env::args().collect();
    let args = match args::parse(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("anibeam: {e}");
            std::process::exit(2);
        }
    };
    if args.version {
        println!("anibeam {}", anibeam_core::VERSION);
        return;
    }
    if args.help {
        print!("{}", args::HELP);
        return;
    }
    if player_config::is_silent_run(
        args.drive.is_some() || args.shoot.is_some(),
        std::env::var_os("ANIBEAM_SILENT").as_deref(),
    ) {
        for (name, value) in player_config::SILENT_ENV {
            // SAFETY: called from main before the core's runtime or Qt starts a thread.
            unsafe { std::env::set_var(name, value) };
        }
    }
    // A drive script that is not one fails here, before a window or the core exists, with
    // the same marker every later drive failure prints.
    if let Some(script) = args.drive.as_deref() {
        if let Err(e) = args::load_drive(std::path::Path::new(script)) {
            eprintln!("DRIVE FAIL: {e}");
            std::process::exit(1);
        }
        let out = args::drive_out(args.out.as_deref(), std::env::var("ANIBEAM_CAPTURES").ok());
        if let Err(e) = std::fs::create_dir_all(&out) {
            eprintln!("DRIVE FAIL: cannot create {}: {e}", out.display());
            std::process::exit(1);
        }
    }
    let serving = args.serve;
    let paths = match paths::ShellPaths::resolve(args.root.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("anibeam: {e}");
            std::process::exit(2);
        }
    };
    // Installed before the lock, because the names the hand-off targets are the sandbox's
    // under --root and the arguments are where that is read from. Nothing else looks at
    // either until the engine loads.
    devstats::startup_mark("main");
    runtime::install_paths(paths);
    runtime::install_args(args);
    // The translation folders on disk, then the language again: either may name one only
    // a folder there adds (#1583)
    i18n_watch::install(&runtime::paths().config_dir());
    bridge::tr::language_from_env();
    // The saved language before the engine loads, so the first frame is already in it
    bridge::tr::language_from_settings(&runtime::paths().config_dir().join("shell.conf"));
    if serving {
        std::process::exit(serve::run());
    }
    if let Some(ctl) = runtime::args().ctl.as_deref() {
        std::process::exit(control::cli(ctl));
    }
    if let Some(add) = runtime::args().add.as_deref() {
        std::process::exit(add::cli(add));
    }

    // Spec 4.5: the flock is the single-instance guarantee and it is taken before
    // anything else opens. A second launch that loses it hands its activation token to the
    // running window and leaves; the bus is only how the raise travels, so a hand-off that
    // cannot reach the bus still exits rather than opening a second window.
    let lock_path = runtime::paths().lock_path();
    // A headless `anibeam serve` holding the lock steps aside when asked: it closes its
    // core, lets the lock go and takes it back once this window is gone. The connection
    // that asked is held for the life of the process, which is how the service knows.
    let mut service = None;
    let lock = match dbus::instance::try_lock(&lock_path) {
        Ok(Some(lock)) => Some(lock),
        Ok(None) => {
            let socket = runtime::paths().service_socket();
            if let Some(conn) = serve::ask_to_yield(&socket) {
                service = Some(conn);
                match dbus::instance::try_lock(&lock_path) {
                    Ok(Some(lock)) => Some(lock),
                    _ => {
                        eprintln!(
                            "anibeam: the host service let the library go, but another Anibeam took it first"
                        );
                        std::process::exit(1);
                    }
                }
            } else if serve::status(&socket) == Some(serve::State::Serving) {
                // The service holds the library and did not let it go in time; there is no
                // window to raise.
                eprintln!("anibeam: the host service did not hand over the library; try again");
                std::process::exit(1);
            } else {
                None
            }
        }
        Err(e) => {
            eprintln!("anibeam: lock {}: {e}", lock_path.display());
            std::process::exit(2);
        }
    };
    let Some(lock) = lock else {
        let result = runtime::runtime().block_on(dbus::instance::hand_off(
            runtime::args().action.as_deref(),
            runtime::args().link.as_deref(),
        ));
        match result {
            Ok(()) => {}
            Err(e) => {
                eprintln!("anibeam: another Anibeam is running and {e}");
                std::process::exit(1);
            }
        }
        // `anibeam --page <name>` with a window open moves that window there. The raise has
        // worked either way, so a window that cannot take it (an older build) only warns.
        let a = runtime::args();
        if let Some(page) = a.page.as_deref()
            && a.shoot.is_none()
            && a.drive.is_none()
            && let Err(e) =
                control::go(&runtime::paths().control_socket(), page, a.props.as_deref())
        {
            eprintln!("anibeam: the open window stayed where it was: {e}");
        }
        std::process::exit(0);
    };

    // These have to run before the core does: set_render_loop_env is a setenv, as is naming
    // the bundled helpers, and
    // setenv is not safe once another thread exists, which the core's tokio runtime is.
    // The one setenv that cannot obey this rule is raise_window's, in cpp/helpers.cpp;
    // the comment there says why Qt leaves no other way and what the risk comes to.
    bridge::helpers::ffi::set_render_loop_env();
    bridge::helpers::ffi::use_opengl_scene_graph();
    paths::name_bundled_helpers();
    // anibeam:// and magnet links come here when nothing else takes them (#888). A
    // thread, so after the setenvs above.
    scheme::ensure();
    discord_link::ensure();

    let mut app = QGuiApplication::new();
    devstats::startup_mark("application");
    bridge::helpers::ffi::warm_up();
    bridge::helpers::ffi::set_desktop_file_name(&QString::from(APP_ID));

    // The core opens on its own thread while the engine loads and the window shows its logo
    // (#1623); the Door attaches to it once it is there. It starts after QGuiApplication,
    // whose platform plugin unsets the activation variables, so no getenv on that thread
    // races them; Qt's own start is a few ms.
    HOLD_HOST.store(
        service.is_some() || serve::status(&runtime::paths().service_socket()).is_some(),
        std::sync::atomic::Ordering::SeqCst,
    );
    open_in_background();

    bridge::helpers::ffi::dev_enable_qml_profiling();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        bridge::helpers::ffi::install_dev_tools(engine.as_mut());
        let pictures = runtime::paths().cache_dir().join("pictures");
        bridge::helpers::ffi::install_art(
            engine.as_mut(),
            &QString::from(&*pictures.to_string_lossy()),
        );
        #[cfg(any(debug_assertions, feature = "dev-qml"))]
        let engine = install_dev_qml_dir(engine);
        engine.load(&QUrl::from(MAIN_QML));
        devstats::startup_mark("Main.qml loaded");
    }
    // The engine goes first: dropping it destroys the Door, which drops the event
    // subscription, so nothing is still listening when the core closes its store.
    let code = match app.as_mut() {
        Some(app) => app.exec(),
        None => 1,
    };
    drop(engine);
    bridge::helpers::ffi::delete_deferred();
    // A window closed before the core finished opening still waits for it, so the store is
    // closed properly; a core that never opened has nothing to close
    runtime::join_openings();
    // A window that said the library did not open ends as a failed start, however it closed,
    // a Try again still under way included
    let code = if code == 0 && runtime::opened_core().is_none() && runtime::failure().is_some() {
        2
    } else {
        code
    };
    if let Some(core) = runtime::opened_core() {
        core.shutdown();
    }
    // Held until here on purpose: the lock is released by closing the file, so this is the
    // line that says the process is done being the one instance.
    drop(lock);
    drop(service);
    // An update readied in this run finishes once this process is gone, by a helper that
    // waits for it; started last, so the new version finds the lock free.
    bridge::shell::finish_update();
    std::process::exit(code);
}

/// Whether the window keeps the host on in the service's place; read by every opening.
static HOLD_HOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Starts opening the core on a thread of its own: at launch, and again when the window's
/// Try again asks after a failed open.
pub fn open_in_background() {
    let opening = std::thread::Builder::new()
        .name("anibeam-core-open".into())
        .spawn(move || {
            let hold_host = HOLD_HOST.load(std::sync::atomic::Ordering::SeqCst);
            // A panic here would otherwise leave the window on its logo for good
            if std::panic::catch_unwind(|| open_core(hold_host)).is_err() {
                eprintln!("anibeam: the core panicked while opening");
                runtime::fail_core(problem::cannot_open(&anibeam_core::CoreError::internal(
                    "the core panicked while opening",
                )));
            }
        })
        .expect("the core's opening thread starts");
    runtime::keep_opening(opening);
}

/// Opens the core and everything that has to read it before the Door starts it, then hands
/// it over. Runs on its own thread. A core that cannot open says why here on stderr, and the
/// window says it on screen; a capture or an offscreen run ends with code 2 from the Qt
/// thread, so Qt is never torn down under its own threads.
fn open_core(hold_host: bool) {
    let core = match runtime::open_core() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("anibeam: {e}");
            runtime::fail_core(problem::cannot_open(&e));
            return;
        }
    };
    // While `anibeam serve` exists on this machine, other devices expect the host whether
    // or not the window is open, so the window keeps it on in the service's place.
    if hold_host {
        core.hold_host(true);
    }
    // This window has PairAsk.qml; the headless service has nowhere to show a request.
    core.show_pairings(true);
    // The computers this desktop reads, added by hand in Settings (#2353), before the start
    // so its first read has them. One that read the tailnet's Anibeams before starts its
    // list from one sweep of the tailnet; a sandbox under --root never sweeps.
    let config = runtime::paths().config_dir();
    if let Err(e) = core.use_computers(
        config.join("computers.json"),
        &config.join("computers"),
        None,
    ) {
        eprintln!("anibeam: {e}");
    }
    if runtime::args().root.is_none() {
        core.seed_computers_from_tailnet();
    }
    // What's new: whether the app started here before and the version it last logged, read
    // now because the Door's start logs this run's.
    let starts = core.earlier_starts();
    runtime::install_earlier(runtime::Earlier {
        started: !starts.is_empty(),
        version: starts
            .iter()
            .find_map(|v| anibeam_core::changelog::version_of(v)),
    });
    // A drive or a shot runs against the owner's real qBittorrent, so nothing may
    // change there on its own: no unsubscribing, no replacing. A sandbox root is covered by
    // `open_core`.
    let args = runtime::args();
    if args.drive.is_some() || args.shoot.is_some() {
        core.disable_unattended_changes();
    }
    // Discord launched the app to hand over a join (#966): listen for it
    if args.link.as_deref().is_some_and(args::is_discord_link) {
        let _ = core.call(anibeam_core::Call::DiscordListen);
    }
    devstats::startup_mark("core open");
    // Read here, while Qt still loads the window, so the first page finds it waiting. Only a
    // launch that opens on Home asks for it.
    let home = args.page.as_deref().is_none_or(|p| p == "home");
    if home {
        home_view::warming();
    }
    runtime::install_core(core);
    if home {
        home_view::warm();
        devstats::startup_mark("home read");
    }
    // Only now that the library is open, so the service finds in place what this build moved
    // in it. On this thread, which the end of `main` waits for: a window closed at once must
    // not leave the old service to take the library back.
    hosting::follow();
}
