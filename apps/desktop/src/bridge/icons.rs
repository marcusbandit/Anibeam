//! Icons: the singleton QML resolves a glyph name through (src/icons.rs). It is the one
//! public way to an icon: Icon.qml, the default UI's own component, asks it exactly as an
//! add-on's QML would.
//!
//! `source(name, revision)` answers at once from the registry. A glyph that has to be
//! fetched answers "" until the fetch lands, then `revision` moves and every binding that
//! passed it asks again. `revision` moves on a change in the person's icon or add-on folders
//! too.

use core::pin::Pin;
use std::sync::{Arc, OnceLock};

use cxx_qt::Threading;
use cxx_qt_lib::QString;
use tokio::sync::Semaphore;

use crate::icons::{self, Step};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(i32, revision)]
        type Icons = super::IconsRust;

        /// The URL to show for `name` (`lucide:snowflake`, or a bare Lucide name). Pass
        /// `Icons.revision` as `revision`, so the binding asks again when it moves.
        #[qinvokable]
        fn source(self: &Self, name: &QString, revision: i32) -> QString;

        /// The prefixes that resolve, each as `prefix add-on`, in load order.
        #[qinvokable]
        fn prefixes(self: &Self) -> QString;
    }

    impl cxx_qt::Threading for Icons {}
    impl cxx_qt::Initialize for Icons {}
}

#[derive(Default)]
pub struct IconsRust {
    revision: i32,
}

/// At most this many glyphs come down at once; a page of new names waits its turn.
static FETCHES: Semaphore = Semaphore::const_new(4);

/// One client for every fetch, built on the first.
fn http() -> Result<Arc<anibeam_core::net::ReqwestHttp>, String> {
    static HTTP: OnceLock<Result<Arc<anibeam_core::net::ReqwestHttp>, String>> = OnceLock::new();
    HTTP.get_or_init(|| {
        anibeam_core::net::ReqwestHttp::new(std::time::Duration::from_secs(15))
            .map(Arc::new)
            .map_err(|e| e.to_string())
    })
    .clone()
}

impl cxx_qt::Initialize for qobject::Icons {
    fn initialize(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        icons::watch(move || {
            qt.queue(|icons: Pin<&mut qobject::Icons>| icons.bump())
                .ok();
        });
    }
}

impl qobject::Icons {
    fn bump(mut self: Pin<&mut Self>) {
        let next = self.revision().wrapping_add(1);
        self.as_mut().set_revision(next);
    }

    pub fn source(&self, name: &QString, _revision: i32) -> QString {
        let name = name.to_string();
        if name.is_empty() {
            return QString::default();
        }
        let step = icons::registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .resolve(&name);
        match step {
            Step::Show(url) => QString::from(&url),
            Step::Wait => QString::default(),
            Step::Fetch(job) => {
                let qt = self.qt_thread();
                crate::runtime::runtime().spawn(async move {
                    let outcome = match FETCHES.acquire().await {
                        Ok(_turn) => match http() {
                            Ok(http) => icons::fetch(http.as_ref(), &job).await,
                            Err(e) => Err(icons::FetchError::Unreachable(e)),
                        },
                        Err(e) => Err(icons::FetchError::Unreachable(e.to_string())),
                    };
                    if let Err(e) = &outcome {
                        eprintln!("anibeam: icon {}: {} {e}", job.key, job.url);
                    }
                    let retry = icons::registry()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .finish(&job, &outcome);
                    let bump = |qt: &cxx_qt::CxxQtThread<qobject::Icons>| {
                        qt.queue(|icons: Pin<&mut qobject::Icons>| icons.bump())
                            .ok();
                    };
                    bump(&qt);
                    // Asked again once the wait is over: offline at start is not offline for good
                    if let Some(delay) = retry {
                        tokio::time::sleep(delay).await;
                        bump(&qt);
                    }
                });
                QString::default()
            }
        }
    }

    pub fn prefixes(&self) -> QString {
        let r = icons::registry().lock().unwrap_or_else(|e| e.into_inner());
        let lines: Vec<String> = r
            .prefixes()
            .into_iter()
            .map(|(prefix, addon)| format!("{prefix} {addon}"))
            .collect();
        QString::from(&lines.join("\n"))
    }
}
