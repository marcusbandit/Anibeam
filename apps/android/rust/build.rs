//! Links the player's libmpv on Android, out of `vendor/mpv/<abi>`, which
//! `scripts/fetch-mpv.sh` fills. Its ffmpeg libraries load by name from the APK beside it,
//! and libavcodec is linked too because the player hands it the Java VM before mpv starts.
//! `cfg(libmpv)` tells `player/mpv.rs` that libmpv is there; without it (the tests, on the
//! desktop) the player opens nothing and the rest of the crate builds all the same.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(libmpv)");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    let abi = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64-v8a",
        Ok("x86_64") => "x86_64",
        other => panic!("no libmpv for {other:?}"),
    };
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = manifest.join("../vendor/mpv").join(abi);
    assert!(
        dir.join("libmpv.so").is_file(),
        "{} has no libmpv.so: run scripts/fetch-mpv.sh",
        dir.display()
    );
    println!("cargo::rustc-cfg=libmpv");
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=dylib=mpv");
    println!("cargo:rustc-link-lib=dylib=avcodec");
    println!("cargo:rerun-if-changed={}", dir.join(".tag").display());
}
