// One build script, no CMake. cxx-qt-build finds Qt through qmake6, runs moc, rcc,
// qmlcachegen and qmltyperegistrar, compiles the C++ beside the generated bridge and
// links the pacman Qt. MpvQt has no .pc file, so its two libraries are named here.
//
// On Arch both live under /usr. Elsewhere (the macOS workflow builds MpvQt from source
// into its own prefix and takes mpv from Homebrew) MPVQT_PREFIX and MPV_PREFIX say where.
use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    #[cfg(windows)]
    version_info();
    let app_icon_file = app_icon();
    let icon = format!("assets/{app_icon_file}");
    println!("cargo:rerun-if-env-changed=MPVQT_PREFIX");
    println!("cargo:rerun-if-env-changed=MPV_PREFIX");
    let mpvqt_prefix = std::env::var("MPVQT_PREFIX").unwrap_or_else(|_| "/usr".to_string());
    // The prefixes the system does not already search. /usr is never named: -I/usr/include
    // breaks libstdc++'s #include_next, and /usr/lib is on the linker's path anyway.
    let mut extra: Vec<String> = [Some(mpvqt_prefix.clone()), std::env::var("MPV_PREFIX").ok()]
        .into_iter()
        .flatten()
        .filter(|p| p != "/usr")
        .collect();
    extra.dedup();
    let mut builder = CxxQtBuilder::new_qml_module(
        QmlModule::new("com.marcusrosado.Anibeam")
            .version(1, 0)
            .qml_file("qml/Main.qml")
            .qml_file("qml/dev/Driver.qml")
            .qml_file("qml/dev/Control.qml")
            .qml_file("qml/ui/Tokens.qml")
            .qml_file("qml/ui/Words.qml")
            .qml_file("qml/dev/TokensPage.qml")
            .qml_file("qml/ui/Corner.qml")
            .qml_file("qml/ui/Frost.qml")
            .qml_file("qml/ui/PrivacyBlur.qml")
            .qml_file("qml/ui/Blocker.qml")
            .qml_file("qml/ui/WheelStep.qml")
            .qml_file("qml/ui/Label.qml")
            .qml_file("qml/ui/Icon.qml")
            .qml_file("qml/ui/Chip.qml")
            .qml_file("qml/ui/Seg.qml")
            .qml_file("qml/ui/Choice.qml")
            .qml_file("qml/ui/Picture.qml")
            .qml_file("qml/ui/PosterImage.qml")
            .qml_file("qml/ui/Sheet.qml")
            .qml_file("qml/ui/SectionHead.qml")
            .qml_file("qml/ui/PageHead.qml")
            .qml_file("qml/ui/PressArea.qml")
            .qml_file("qml/ui/FocusRing.qml")
            .qml_file("qml/pages/LibraryTabs.qml")
            .qml_file("qml/pages/LibraryHeader.qml")
            .qml_file("qml/pages/FranchiseStackCard.qml")
            .qml_file("qml/pages/SeasonPicker.qml")
            .qml_file("qml/ui/Switch.qml")
            .qml_file("qml/ui/Button.qml")
            .qml_file("qml/ui/Field.qml")
            .qml_file("qml/ui/Dropdown.qml")
            .qml_file("qml/ui/SliderRow.qml")
            .qml_file("qml/settings/SettingAct.qml")
            .qml_file("qml/settings/SettingCell.qml")
            .qml_file("qml/settings/SettingDial.qml")
            .qml_file("qml/settings/SettingFlip.qml")
            .qml_file("qml/settings/SettingGrid.qml")
            .qml_file("qml/settings/SettingRow.qml")
            .qml_file("qml/ui/Panel.qml")
            .qml_file("qml/shell/Frame.qml")
            .qml_file("qml/shell/StartFailed.qml")
            .qml_file("qml/shell/Nav.qml")
            .qml_file("qml/ui/Menu.qml")
            .qml_file("qml/ui/Tooltip.qml")
            .qml_file("qml/ui/InlineConfirm.qml")
            .qml_file("qml/shell/WhatsNew.qml")
            .qml_file("qml/shell/ScanSummary.qml")
            .qml_file("qml/shell/Onboarding.qml")
            .qml_file("qml/shell/TourOverlay.qml")
            .qml_file("qml/shell/UpdateNotice.qml")
            .qml_file("qml/shell/DiscordAsk.qml")
            .qml_file("qml/shell/PairAsk.qml")
            .qml_file("qml/ui/EmptyState.qml")
            .qml_file("qml/pages/LibraryEmpty.qml")
            .qml_file("qml/ui/ErrorLine.qml")
            .qml_file("qml/ui/PagePlaceholder.qml")
            .qml_file("qml/ui/ThinScrollBar.qml")
            .qml_file("qml/ui/GridKeys.qml")
            .qml_file("qml/ui/PageScroll.qml")
            .qml_file("qml/shell/Rail.qml")
            .qml_file("qml/shell/StatusStrip.qml")
            .qml_file("qml/ui/SearchField.qml")
            .qml_file("qml/ui/Card.qml")
            .qml_file("qml/pages/LibraryPage.qml")
            .qml_file("qml/pages/HomePage.qml")
            .qml_file("qml/ui/PosterTone.qml")
            .qml_file("qml/pages/FeedPage.qml")
            .qml_file("qml/pages/WatchingPage.qml")
            .qml_file("qml/pages/StatsPage.qml")
            .qml_file("qml/pages/AiringPage.qml")
            .qml_file("qml/pages/MetadataPage.qml")
            .qml_file("qml/series/MatchPanel.qml")
            .qml_file("qml/series/ScheduleSheet.qml")
            .qml_file("qml/series/NotesSheet.qml")
            .qml_file("qml/series/AboutEpisodeSheet.qml")
            .qml_file("qml/series/SendToHostSheet.qml")
            .qml_file("qml/series/FixSheet.qml")
            .qml_file("qml/series/EpisodesPane.qml")
            .qml_file("qml/ui/ConnectSheet.qml")
            .qml_file("qml/ui/TrackerNudge.qml")
            .qml_file("qml/ui/ConnectButton.qml")
            .qml_file("qml/ui/StatusDot.qml")
            .qml_file("qml/series/ScorePicker.qml")
            .qml_file("qml/shell/ActivityColumn.qml")
            .qml_file("qml/series/GetShow.qml")
            .qml_file("qml/series/HeadArt.qml")
            .qml_file("qml/series/HeadPill.qml")
            .qml_file("qml/series/EpisodeCubes.qml")
            .qml_file("qml/series/EpisodeRow.qml")
            .qml_file("qml/series/PersonCard.qml")
            .qml_file("qml/pages/RecommendationCard.qml")
            .qml_file("qml/pages/RecommendedCard.qml")
            .qml_file("qml/pages/RecommendedHover.qml")
            .qml_file("qml/pages/RecommendedPage.qml")
            .qml_file("qml/series/ShowPage.qml")
            .qml_file("qml/series/SeriesPage.qml")
            .qml_file("qml/player/PlayerButton.qml")
            .qml_file("qml/player/SeekBar.qml")
            .qml_file("qml/player/TrackPicker.qml")
            .qml_file("qml/player/PlayerDelays.qml")
            .qml_file("qml/player/CastLink.qml")
            .qml_file("qml/player/CastPage.qml")
            .qml_file("qml/player/CastBar.qml")
            .qml_file("qml/room/Room.qml")
            .qml_file("qml/room/RoomPanel.qml")
            .qml_file("qml/room/RoomGate.qml")
            .qml_file("qml/room/RoomQr.qml")
            .qml_file("qml/room/RoomSetting.qml")
            .qml_file("qml/room/RevealButton.qml")
            .qml_file("qml/room/CodeDots.qml")
            .qml_file("qml/room/CodeField.qml")
            .qml_file("qml/room/RoomCode.qml")
            .qml_file("qml/room/Said.qml")
            .qml_file("qml/ui/Notice.qml")
            .qml_file("qml/player/KeyHelp.qml")
            .qml_file("qml/player/PlayerChrome.qml")
            .qml_file("qml/player/PlayerKeys.qml")
            .qml_file("qml/player/PlayerPage.qml")
            .qml_file("qml/shell/ActivityDrawer.qml")
            .qml_file("qml/ui/Tile.qml")
            .qml_file("qml/ui/Tiles.qml")
            .qml_file("qml/ui/ToggleChip.qml")
            .qml_file("qml/ui/LibraryPicker.qml")
            .qml_file("qml/ui/UsageBar.qml")
            .qml_file("qml/settings/SettingsTab.qml")
            .qml_file("qml/settings/SettingsPair.qml")
            .qml_file("qml/settings/HostPanel.qml")
            .qml_file("qml/settings/ComputersPanel.qml")
            .qml_file("qml/settings/ComputerRow.qml")
            .qml_file("qml/settings/Hosting.qml")
            .qml_file("qml/settings/SourceRow.qml")
            .qml_file("qml/settings/TrackerRow.qml")
            .qml_file("qml/settings/SettingsPage.qml")
            .qml_file("qml/settings/SettingsLibraryTab.qml")
            .qml_file("qml/settings/SettingsHiddenAiringTab.qml")
            .qml_file("qml/settings/SettingsAppearanceTab.qml")
            .qml_file("qml/settings/ThemeEditor.qml")
            .qml_file("qml/settings/SubtitlePreview.qml")
            .qml_file("qml/settings/SettingsPlayerTab.qml")
            .qml_file("qml/settings/SettingsTrackingTab.qml")
            .qml_file("qml/settings/SettingsConnectionsTab.qml")
            .qml_file("qml/settings/SettingsPluginsTab.qml")
            .qml_file("qml/settings/SettingsBrowseTab.qml")
            .qml_file("qml/settings/SettingsStorageTab.qml")
            .qml_file("qml/settings/SettingsSecurityTab.qml")
            .qml_file("qml/settings/SettingsAdvancedTab.qml")
            .qml_file("qml/settings/SettingsKeysTab.qml")
            .qml_file("qml/settings/SettingsAboutTab.qml")
            .qml_file("qml/settings/SettingsSupportersTab.qml")
            .qml_file("qml/settings/UsagePreview.qml")
            .qml_file("qml/settings/SettingsDownloadsTab.qml")
            .qml_file("qml/downloads/EndpointReposPanel.qml")
            .qml_file("qml/downloads/SourceAttach.qml")
            .qml_file("qml/downloads/DownloadsPage.qml")
            .qml_file("qml/downloads/ReleaseTable.qml")
            .qml_file("qml/downloads/SearchProgress.qml")
            .qml_file("qml/downloads/ShowCard.qml")
            .qml_file("qml/downloads/ShowRow.qml")
            .qml_file("qml/downloads/ShowDetail.qml")
            .qml_file("qml/downloads/RemoveSheet.qml")
            .qml_file("qml/ui/MoveListsSheet.qml")
            .qml_file("qml/downloads/StartSourceSheet.qml")
            .qml_file("qml/downloads/TorrentRow.qml")
            .qml_file("qml/downloads/RollControls.qml")
            .qml_file("qml/dev/DevRecorder.qml")
            .qml_file("qml/dev/DevHud.qml")
            .qml_file("qml/dev/HitboxOverlay.qml")
            .qml_file("qml/settings/SettingsDeveloperTab.qml")
            .qml_file("qml/settings/SettingsExperimentalTab.qml")
            .qml_file("qml/ui/LazyTile.qml")
            .qml_file("qml/ui/Later.qml"),
    )
    .qt_module("Quick")
    .files([
        "src/bridge/dev.rs",
        "src/bridge/door.rs",
        "src/bridge/fmt.rs",
        "src/bridge/helpers.rs",
        "src/bridge/icons.rs",
        "src/bridge/player.rs",
        "src/bridge/shell.rs",
        "src/bridge/theme.rs",
        "src/bridge/tr.rs",
    ])
    .include_dir("cpp")
    // mpvqt_export.h includes mpvqt_version.h bare; CMake's target used to supply this.
    .include_dir(format!("{mpvqt_prefix}/include/MpvQt"))
    .cpp_files([
        "cpp/helpers.cpp",
        "cpp/devtools.cpp",
        "cpp/art.h",
        "cpp/art.cpp",
        "cpp/cardface.h",
        "cpp/cardface.cpp",
        "cpp/videoitem.h",
        "cpp/videoitem.cpp",
        "cpp/keyboard.h",
        "cpp/keyboard.cpp",
    ])
    // qrc:/qt/qml/com/marcusrosado/Anibeam/assets/...: the fixed files below, then every SVG in
    // assets/icons, read from the folder so an icon added there always ships (a dev build
    // reads and watches the checkout's folder, src/icons.rs, so it shows before any rebuild,
    // and a hand-kept list could leave it out).
    .qrc_resources(
        [
            "shaders/poster.vert.qsb",
            "shaders/poster.frag.qsb",
            // The Default icon this kind of build shows, and Dark.
            icon.as_str(),
            "assets/icon-dark.png",
            // What Icon.qml shows for a name nothing resolves (src/icons.rs)
            "assets/icon-placeholder.svg",
            "assets/fonts/Archivo-Variable-Regular.ttf",
            "assets/fonts/Archivo-Variable-SemiBold.ttf",
            "assets/fonts/Archivo-Variable-ExtraBold.ttf",
            "assets/fonts/B612-Regular.ttf",
            "assets/fonts/B612-Bold.ttf",
        ]
        .into_iter()
        .map(String::from)
        .chain(icon_resources()),
    );
    // The Mac's Now Playing and media keys are Objective-C++ (cpp/nowplaying.mm), a library
    // of its own because ARC is a flag for a whole build: on cxx-qt's it would reach every
    // .cpp too. clang takes the language from the extension; the C++ side is set as
    // cxx-qt sets its own, which also links libc++. The cc::Build is cloned from cxx-qt's,
    // still untouched here, which is how this script reaches the cc crate with no
    // dependency of its own. The frameworks are linked from src/macnp.rs.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // The icons on the Mac grid, for the Dock and the Dark bundle icon: the other
        // platforms keep the full-bleed ones above.
        builder = builder.qrc_resources([
            format!("assets/mac/{app_icon_file}").as_str(),
            "assets/mac/icon-dark.png",
        ]);
        println!("cargo:rerun-if-changed=cpp/nowplaying.mm");
        // SAFETY: only copies cxx-qt's cc::Build; the original is left as it was.
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.clone()
                    .cpp(true)
                    .std("c++17")
                    .file("cpp/nowplaying.mm")
                    .flag("-fobjc-arc")
                    .compile("anibeam_nowplaying");
            })
        };
    }
    // Without it MSVC turns a star or a Japanese letter in a literal into "?" on its way to
    // UTF-16, since the machine's own code page has none.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // SAFETY: only adds a flag to cxx-qt's own cc::Build.
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.flag("/utf-8");
            })
        };
    }
    // include_dir() copies a directory's headers into the build rather than adding a -I, and
    // skips names with no extension (MpvQt/MpvAbstractItem), so a prefix the compiler does
    // not search already goes in as a real -I.
    for prefix in &extra {
        let dir = format!("{prefix}/include");
        // SAFETY: only adds an include path to cxx-qt's own cc::Build.
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include(&dir);
            })
        };
    }
    // Printed before build() prints Qt's, because the linker and dyld both take the first
    // match: Qt's directory on a Mac is Homebrew's lib, and a Mac with Homebrew's mpv
    // installed would otherwise link and load that libmpv rather than the prefix's.
    for prefix in &extra {
        println!("cargo:rustc-link-search=native={prefix}/lib");
        // Both install names are @rpath/... on a Mac; the bundle step rewrites them to the
        // app's own Frameworks, and this rpath is how a bare cargo run finds them.
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{prefix}/lib");
        }
    }
    builder.build();

    println!("cargo:rustc-link-lib=MpvQt");
    println!("cargo:rustc-link-lib=mpv");
}

/// Which logo the window, the Rail and Appearance's Default tile show, as ANIBEAM_ICON_FILE
/// under assets/ (the one of the three that is in the qrc; a Mac also carries its Mac-grid
/// twin under assets/mac/): the release mark, the nightly's graph paper, or the dev blueprint,
/// so a nightly or a build from a checkout is never mistaken for a release (assets/logo/). A build
/// CI ships names its version in ANIBEAM_RELEASE_VERSION: 2.5.0 is a release, 2.5.0-nightly.*
/// a nightly, and a pull request's 2.5.0-pr.* is unmerged code, so dev. Without one it is a
/// build from source, dev too. ANIBEAM_ICON=release, nightly or dev picks by hand, which the
/// AUR's source package does.
fn app_icon() -> String {
    println!("cargo:rerun-if-env-changed=ANIBEAM_ICON");
    println!("cargo:rerun-if-env-changed=ANIBEAM_RELEASE_VERSION");
    let version = std::env::var("ANIBEAM_RELEASE_VERSION").unwrap_or_default();
    let version = version.trim();
    let icon = match std::env::var("ANIBEAM_ICON").unwrap_or_default().trim() {
        "" if version.is_empty() || version.contains("-pr.") => "dev",
        "" if version.contains("-nightly") => "nightly",
        "" => "release",
        pick @ ("release" | "nightly" | "dev") => pick,
        other => panic!("ANIBEAM_ICON is {other:?}; it takes release, nightly or dev"),
    }
    .to_string();
    let file = match icon.as_str() {
        "release" => "icon.png".to_string(),
        kind => format!("icon-{kind}.png"),
    };
    println!("cargo:rustc-env=ANIBEAM_ICON_FILE={file}");
    // The channel itself, which the Mac bundle step reads back out of the binary.
    println!("cargo:rustc-env=ANIBEAM_ICON_KIND={icon}");
    file
}

/// Every SVG in assets/icons as a resource path, sorted so the generated qrc is stable. The
/// glyph names go to `$OUT_DIR/bundled_icons.rs` too: the icon registry (src/icons.rs) reads
/// the default UI's resource folder from that list, since Rust cannot list a qrc directory.
fn icon_resources() -> Vec<String> {
    println!("cargo:rerun-if-changed=assets/icons");
    let mut names: Vec<String> = std::fs::read_dir("assets/icons")
        .expect("assets/icons is readable")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter_map(|n| n.strip_suffix(".svg").map(str::to_string))
        .collect();
    names.sort();
    let list: String = names.iter().map(|n| format!("    {n:?},\n")).collect();
    let out = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"))
        .join("bundled_icons.rs");
    std::fs::write(&out, format!("&[\n{list}]\n")).expect("OUT_DIR is writable");
    names
        .iter()
        .map(|n| format!("assets/icons/{n}.svg"))
        .collect()
}

/// The version information Windows shows for anibeam.exe (#1748). SignPath checks the
/// product name and version before it signs a file, and Explorer shows them under
/// Properties. The build script runs on the host, so this is only there on a Windows build.
#[cfg(windows)]
fn version_info() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set("ProductName", "Anibeam")
        .set("FileDescription", "Anibeam")
        .set("InternalName", "anibeam")
        .set("OriginalFilename", "anibeam.exe")
        .set("LegalCopyright", "GPL-3.0");
    if let Err(e) = res.compile() {
        panic!("cannot embed anibeam.exe's version information: {e}");
    }
}
