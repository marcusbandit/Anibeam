include!("../trackers/env_local.rs");

/// `phone_os`, as in library/build.rs, and fanart.tv's key. The build's version is not
/// compiled in here: each binary names it at run time (`build_version.rs`, #1633), so a new
/// version or commit never rebuilds this crate or the ones above it.
fn main() {
    // `phone_os`: the target is a phone's, Android or iOS. The phone's clients resolve
    // over HTTPS and keep a front's cookies (lib.rs). library/build.rs makes the same
    // switch for the library; a new phone platform is one line in each.
    println!("cargo::rustc-check-cfg=cfg(phone_os)");
    let phone = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android" || os == "ios");
    if phone {
        println!("cargo::rustc-cfg=phone_os");
    }
    // fanart.tv's project key (fanart.rs), read the way trackers/build.rs reads the tracker apps.
    bundle(&["ANIBEAM_FANART_KEY"]);
}
