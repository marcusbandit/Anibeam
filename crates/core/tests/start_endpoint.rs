//! No source starts on demand since the anirss engine went (#1418): `StartEndpoint` refuses
//! every name as `Invalid`, even one an old anirss config gives a `start` command, and runs
//! nothing; `CheckEndpoints` asks nobody. The anirss config is the one in the core's own
//! sandboxed home.

mod common;
use common::started;

use std::path::Path;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;

/// An anirss config with a plain tracker endpoint and a proxied one that has a `start`, in
/// the home the core under `dir` would give anirss.
fn on_demand_config(dir: &Path, start: &str) {
    let anirss = dir.join("state/home/.config/anirss");
    std::fs::create_dir_all(&anirss).unwrap();
    std::fs::write(
        anirss.join("config.toml"),
        format!(
            "[[endpoint]]\nname = \"tracker\"\nkind = \"rss\"\nurl = \"https://tracker.example/?q={{query}}\"\n\n[[endpoint]]\nname = \"proxied\"\nkind = \"rss\"\nurl = \"http://127.0.0.1:9117/x?q={{query}}\"\nstart = '{start}'\nready = \"http://127.0.0.1:9117/caps\"\ntimeout = 5\n"
        ),
    )
    .unwrap();
}

#[test]
fn no_endpoint_starts_on_demand_and_a_check_asks_nobody() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let marker = dir.path().join("started");
    on_demand_config(dir.path(), &format!("echo started > {}", marker.display()));

    for name in ["tracker", "proxied", "nowhere"] {
        let refused = core.call(Call::StartEndpoint {
            name: name.to_string(),
        });
        assert!(
            matches!(refused, Err(CoreError::Invalid { ref field, .. }) if field == "name"),
            "{name}: {refused:?}"
        );
    }

    let done = common::wait_job(&c, started(&core, Call::CheckEndpoints));
    assert!(
        matches!(done.body, EventBody::DownloadsStatusChanged { .. }),
        "{:?}",
        done.body
    );
    assert!(!marker.exists(), "a start command ran");
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}
