#![allow(dead_code)]
use std::ops::Deref;
use std::sync::Arc;
use std::time::Duration;

use anibeam_core::events::{Collector, Subscription};
use anibeam_core::net::Http;
use anibeam_core::trackers::Secrets;
use anibeam_core::{
    Call, Core, CorePaths, Direction, Event, JobPhase, Reply, SeriesCard, Sort, Tab,
};

/// Owns the test's temp directory and the subscription collecting its
/// events, so the subscription lives exactly as long as the test's `dir`
/// binding: the caller never has to remember to keep it alive separately,
/// and it unsubscribes when `dir` drops at the end of the test.
pub struct Dir {
    dir: tempfile::TempDir,
    _sub: Arc<Subscription>,
}

impl Deref for Dir {
    type Target = tempfile::TempDir;

    fn deref(&self) -> &tempfile::TempDir {
        &self.dir
    }
}

/// Every core a test opens keeps its secrets in the temp directory's own
/// `secrets.json`: the file store is chosen here rather than probed for, so
/// no test ever reaches the machine's real keyring or puts a prompt on the
/// owner's screen. It has no qbittorrent-nox of its own either: the real one
/// on the PATH would keep running after the test (#1489), so a test of that
/// start pins a fake with `use_own_qbittorrent`.
pub fn open_core() -> (Dir, Arc<Core>, Arc<Collector>) {
    let dir = tempfile::tempdir().unwrap();
    let paths = CorePaths::under(dir.path());
    let secrets = Secrets::file_only(paths.secrets_path());
    let core = Core::open_with_secrets(paths, secrets).unwrap();
    core.use_own_qbittorrent(None);
    let collector = Arc::new(Collector::default());
    let sub = core.subscribe(collector.clone());
    (Dir { dir, _sub: sub }, core, collector)
}

/// The same core with the network swapped for canned replies. A test that
/// drives a provider job keeps its own handle on the `FakeHttp` to queue
/// replies and read back the requests.
pub fn open_core_with_http(http: Arc<dyn Http>) -> (Dir, Arc<Core>, Arc<Collector>) {
    let dir = tempfile::tempdir().unwrap();
    let paths = CorePaths::under(dir.path());
    let secrets = Secrets::file_only(paths.secrets_path());
    let core = Core::open_with_http_and_secrets(paths, http, secrets).unwrap();
    core.use_own_qbittorrent(None);
    let collector = Arc::new(Collector::default());
    let sub = core.subscribe(collector.clone());
    (Dir { dir, _sub: sub }, core, collector)
}

/// Blocks until some event collected so far satisfies `pred`, then returns
/// the first such event. Built on `Collector::wait_for`'s condvar, so this
/// never sleep-polls. Panics with every event seen on timeout.
pub fn wait_for(c: &Collector, pred: impl Fn(&Event) -> bool, timeout: Duration) -> Event {
    let arrived = c.wait_for(|events| events.iter().any(&pred), timeout);
    if !arrived {
        panic!("timed out waiting; saw {:#?}", c.events());
    }
    c.events()
        .into_iter()
        .find(|e| pred(e))
        .expect("just confirmed present")
}

/// The contract's "await job N": the first event of that job whose phase is
/// Finished.
pub fn wait_job(c: &Collector, job: u64) -> Event {
    wait_for(
        c,
        |e| {
            e.job
                .as_ref()
                .is_some_and(|j| j.id == job && j.phase == JobPhase::Finished)
        },
        Duration::from_secs(30),
    )
}

/// Serves the host's routes on loopback as if every request came from `from`, on a
/// listener that is a `home` network one or a tailnet one, and gives the base URL.
pub fn serve_host(
    rt: &tokio::runtime::Runtime,
    core: &std::sync::Arc<Core>,
    from: &str,
    home: bool,
) -> String {
    use std::net::{IpAddr, SocketAddr};
    let from = SocketAddr::new(from.parse::<IpAddr>().unwrap(), 40000);
    let from = axum::extract::connect_info::MockConnectInfo(from);
    let app = core.host_router().layer(from);
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        let listening = anibeam_core::host::server::Listening::new(at, home);
        let app = app.layer(axum::Extension(listening));
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}")
    })
}

/// Serves the host's routes as a home network listener does, behind TLS with the host's
/// own key (#1811), on loopback, as if every request came from `from`. Gives the address.
pub fn serve_host_sealed(
    rt: &tokio::runtime::Runtime,
    core: &std::sync::Arc<Core>,
    from: &str,
) -> std::net::SocketAddr {
    use anibeam_core::host::sealed;
    use axum::serve::ListenerExt;
    use std::net::{IpAddr, SocketAddr};
    let config = core.host_tls().unwrap();
    let from = SocketAddr::new(from.parse::<IpAddr>().unwrap(), 40000);
    let from = axum::extract::connect_info::MockConnectInfo(from);
    let app = core.host_router().layer(from);
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        let listening = anibeam_core::host::server::Listening::new(at, true);
        let app = app.layer(axum::Extension(listening));
        let l = sealed::Sealed::new(l, config).tap_io(|_: &mut sealed::Io| {});
        tokio::spawn(async move { axum::serve(l, app).await });
        at
    })
}

/// A library show in a folder of its own: two episodes on disk, scanned,
/// so it is series 1. Returns that folder.
pub fn library_show(dir: &std::path::Path, core: &Core, c: &Collector) -> String {
    let show = dir.join("lib").join("Show");
    std::fs::create_dir_all(&show).unwrap();
    for n in 1..=2 {
        std::fs::write(
            show.join(format!("[Group] Show - {n:02} (1080p).mkv")),
            b"x",
        )
        .unwrap();
    }
    core.call(anibeam_core::Call::AddSource {
        path: dir.join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    wait_for(
        c,
        |e| matches!(e.body, anibeam_core::EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    show.to_string_lossy().into_owned()
}

/// Runs a call that starts a job and returns the job's id.
pub fn started(core: &Core, call: Call) -> u64 {
    job_of(core.call(call).unwrap())
}

/// The job id out of a `Reply::Started`; any other reply fails the test.
pub fn job_of(reply: Reply) -> u64 {
    match reply {
        Reply::Started { job } => job,
        other => panic!("{other:?}"),
    }
}

/// The library's cards on one tab, in the default A to Z order.
pub fn cards(core: &Core, tab: Tab, reveal_hidden: bool) -> Vec<SeriesCard> {
    let call = Call::ListSeries {
        tab,
        query: String::new(),
        sort: Sort::Alpha,
        direction: Direction::Asc,
        reveal_hidden,
    };
    match core.call(call).unwrap() {
        Reply::Series { series } => series,
        other => panic!("{other:?}"),
    }
}
