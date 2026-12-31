fn main() {
    // The phone's version lives in one place, apps/android/rust/Cargo.toml: the Android app
    // and this iPhone app ride one release train (`android-v2.7.0`) until #1174. The notes
    // and About read it as ANIBEAM_TRAIN. CI may say what a build ships as instead
    // (2.7.0-nightly.20270113.41) in ANIBEAM_PHONE_VERSION.
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let train_file = manifest.join("../android/rust/Cargo.toml");
    println!("cargo:rerun-if-changed={}", train_file.display());
    let train = std::fs::read_to_string(&train_file)
        .unwrap_or_else(|e| panic!("{}: {e}", train_file.display()))
        .lines()
        .find_map(|l| {
            Some(
                l.strip_prefix("version = \"")?
                    .strip_suffix('"')?
                    .to_string(),
            )
        })
        .expect("a version in apps/android/rust/Cargo.toml");
    println!("cargo:rustc-env=ANIBEAM_TRAIN={train}");
    for (key, fallback) in [
        ("ANIBEAM_PHONE_VERSION", train),
        ("ANIBEAM_VERSION_CODE", "0".to_string()),
    ] {
        println!("cargo:rerun-if-env-changed={key}");
        let value = std::env::var(key).unwrap_or(fallback);
        println!("cargo:rustc-env={key}={value}");
    }
    // The player links libmpv, static on the iPhone, out of vendor/mpv-ios/{device,sim},
    // which scripts/fetch-mpv-ios.sh fills. `cfg(libmpv)` tells mpv.rs, video.rs and
    // thumbs.rs that libmpv and the platform's GL are there; without it they stand in for a
    // player that never opens.
    println!("cargo::rustc-check-cfg=cfg(libmpv)");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        ios_mpv(&manifest);
        ios_swift(&manifest);
    }
    // A debug build, the tests' among them, keeps each element's name, which lets a test find
    // the elements of a page laid out headless and measure them (#874).
    let mut config = slint_build::CompilerConfiguration::new();
    if std::env::var("PROFILE").as_deref() == Ok("debug") {
        config = config.with_debug_info(true);
    }
    slint_build::compile_with_config("ui/app.slint", config).unwrap();
}

/// MPVKit's static archives, every one in the slice's folder, then the system frameworks
/// and libraries they and video/metal.rs call. ld64 reads static archives in any order.
fn ios_mpv(manifest: &std::path::Path) {
    println!("cargo::rustc-cfg=libmpv");
    let root = manifest.join("vendor/mpv-ios");
    let slice = if std::env::var("CARGO_CFG_TARGET_ABI").as_deref() == Ok("sim") {
        "sim"
    } else {
        "device"
    };
    let dir = root.join(slice);
    let mut archives: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some(name.strip_prefix("lib")?.strip_suffix(".a")?.to_string())
        })
        .collect();
    archives.sort();
    assert!(
        archives.iter().any(|a| a == "Libmpv"),
        "{} has no libLibmpv.a: run scripts/fetch-mpv-ios.sh",
        dir.display()
    );
    println!("cargo:rerun-if-changed={}", root.join(".tag").display());
    println!("cargo:rustc-link-search=native={}", dir.display());
    for a in &archives {
        println!("cargo:rustc-link-lib=static:-bundle={a}");
    }
    for f in [
        "AudioToolbox",
        "AVFoundation",
        "CoreAudio",
        "CoreFoundation",
        "CoreGraphics",
        "CoreMedia",
        "CoreText",
        "CoreVideo",
        "Foundation",
        "IOSurface",
        "Metal",
        "OpenGLES",
        "QuartzCore",
        "Security",
        "UIKit",
        "VideoToolbox",
    ] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
    for l in ["bz2", "c++", "expat", "iconv", "resolv", "xml2", "z"] {
        println!("cargo:rustc-link-lib=dylib={l}");
    }
}

/// The iPhone's tab bar is UIKit's, in Swift (ios/Native/, #1992). The app's executable is
/// this crate's, so the Swift is compiled here into a static library it links, with the
/// SDK's Swift libraries, which iOS 17 carries in /usr/lib/swift, and the toolchain's
/// back-deployment shims on the search path for the library's autolink entries.
fn ios_swift(manifest: &std::path::Path) {
    let sim = std::env::var("CARGO_CFG_TARGET_ABI").as_deref() == Ok("sim");
    let (sdk, triple) = if sim {
        ("iphonesimulator", "arm64-apple-ios17.0-simulator")
    } else {
        ("iphoneos", "arm64-apple-ios17.0")
    };
    let dir = manifest.join("ios/Native");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut sources: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "swift"))
        .collect();
    sources.sort();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let xcrun = |args: &[&str]| -> String {
        let run = std::process::Command::new("xcrun")
            .args(["--sdk", sdk])
            .args(args)
            .output()
            .unwrap_or_else(|e| panic!("xcrun {args:?}: {e}"));
        assert!(
            run.status.success(),
            "xcrun {args:?}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8(run.stdout).unwrap().trim().to_string()
    };
    let library = out.join("libanibeam_native.a");
    let status = std::process::Command::new("xcrun")
        .args([
            "--sdk",
            sdk,
            "swiftc",
            "-parse-as-library",
            "-swift-version",
            "5",
            "-O",
        ])
        .args(["-target", triple, "-module-name", "AnibeamNative"])
        .args(["-emit-library", "-static", "-o"])
        .arg(&library)
        .args(&sources)
        .status()
        .expect("xcrun swiftc");
    assert!(status.success(), "swiftc could not build ios/Native");
    let sdk_path = xcrun(&["--show-sdk-path"]);
    let swiftc = std::path::PathBuf::from(xcrun(&["-f", "swiftc"]));
    let shims = swiftc.parent().unwrap().join("../lib/swift").join(sdk);
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static:-bundle=anibeam_native");
    println!("cargo:rustc-link-search=native={sdk_path}/usr/lib/swift");
    println!("cargo:rustc-link-search=native={}", shims.display());
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
