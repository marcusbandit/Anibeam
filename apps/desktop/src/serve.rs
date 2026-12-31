//! `anibeam serve`: the host service (#381), run from the desktop binary. The service itself,
//! its lock, its socket and its loop, is the `anibeam-service` crate, which `anibeam-cli
//! serve` runs too (#1756). What the desktop adds is the one thing a window needs told: a
//! window that was open before the service started never asks it for the library, so the
//! service tells it over the window's own org.freedesktop.Application: `hold-host` while it
//! waits, so the devices keep their host, and `release-host` when it stops waiting without
//! taking over.

use std::sync::Arc;

pub use anibeam_service::{State, ask_to_yield, other_build, status};

use crate::dbus::instance;
use crate::runtime;

/// The actions the service sends a running window: keep the host on in the service's
/// place, or hand it back to the preference.
pub const HOLD_HOST: &str = "hold-host";
pub const RELEASE_HOST: &str = "release-host";

/// The service's whole life. Returns the exit code.
pub fn run() -> i32 {
    // A setenv, so before the core's runtime starts a thread, as in `main`.
    crate::paths::name_bundled_helpers();
    let paths = runtime::paths();
    let tell: anibeam_service::TellWindow = Arc::new(|hold| {
        let action = if hold { HOLD_HOST } else { RELEASE_HOST };
        // No window, or no session bus: nobody to tell, which is fine.
        let _ = runtime::runtime().block_on(instance::hand_off(Some(action), None));
    });
    let sandbox = runtime::args().root.is_some();
    anibeam_service::run(paths.lock_path(), paths.service_socket(), tell, || {
        let core = runtime::open_core()?;
        anibeam_service::start_serving(&core, sandbox)?;
        Ok(core)
    })
}
