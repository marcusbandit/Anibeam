//! The socket, both ends of it, and the service's loop.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_core::{Call, Core, CoreError, Event, JobPhase};

use crate::lock::{self, Lock};
use crate::send::{self, Remote};
use crate::wire::{self, Line};
use crate::{ALREADY_RUNNING, State, TellWindow};

/// How long one side waits for the other's line. A yield waits longer: the service
/// closes its core first, which gives its tasks a couple of seconds to finish.
/// A status read runs on the window's GUI thread, so it gets far less than the yield.
const ANSWER: Duration = Duration::from_millis(500);
const YIELD: Duration = Duration::from_secs(15);
/// Asked off the GUI thread, of a service that may be busy.
const BUILD: Duration = Duration::from_secs(5);
/// How often a connection following events looks up from them to see whether the core it
/// follows is still the service's.
const TICK: Duration = Duration::from_millis(250);
/// How long a closing core waits for the calls still running on it.
const DRAIN: Duration = Duration::from_secs(5);
/// The room in `sun_path`, terminator included: 108 bytes on Linux, 104 on a Mac.
const SOCKET_PATH_MAX: usize = if cfg!(target_os = "macos") { 104 } else { 108 };

enum Step {
    /// The lock is ours: open the core and serve.
    Locked(Lock),
    /// A window wants the library.
    Yield(UnixStream),
    /// The window that took the library has closed its end.
    Gone,
    /// SIGTERM or SIGINT.
    Stop,
}

/// One question, one line back.
fn ask(socket: &Path, question: &str, wait: Duration) -> Option<(String, UnixStream)> {
    ask_on(UnixStream::connect(socket).ok()?, question, wait)
}

fn ask_on(mut conn: UnixStream, question: &str, wait: Duration) -> Option<(String, UnixStream)> {
    conn.set_read_timeout(Some(wait)).ok()?;
    conn.write_all(format!("{question}\n").as_bytes()).ok()?;
    let mut line = String::new();
    BufReader::new(&conn).read_line(&mut line).ok()?;
    // Only a yield's connection is read again. A Mac refuses this with EINVAL once the
    // service has closed its end, which a status answer always has.
    let _ = conn.set_read_timeout(None);
    Some((line.trim().to_string(), conn))
}

/// What the service on this socket is doing, or `None` when none answers.
pub fn status(socket: &Path) -> Option<State> {
    match ask(socket, "status", ANSWER)?.0.as_str() {
        "serving" => Some(State::Serving),
        "waiting" => Some(State::Waiting),
        _ => None,
    }
}

/// Whether a service is on this socket and runs another build than this one. One from before
/// it could be asked hangs up without an answer, and one that says nothing in time is taken
/// for another build too: restarting a service for nothing costs a moment.
pub fn other_build(socket: &Path) -> bool {
    let Ok(conn) = UnixStream::connect(socket) else {
        return false;
    };
    ask_on(conn, wire::VERSION, BUILD).is_none_or(|(version, _)| version != anibeam_core::VERSION)
}

/// Asks the service to let the library go. `Some` once it has: the lock is free, and the
/// caller holds the connection until it is done with the library.
pub fn ask_to_yield(socket: &Path) -> Option<UnixStream> {
    match ask(socket, "yield", YIELD)? {
        (answer, conn) if answer == "ok" => Some(conn),
        _ => None,
    }
}

/// Runs `call` on the service's core. `None` when no service answers or it holds no core,
/// so the caller opens its own; an error once the call has gone in, so it never runs twice.
pub fn call(socket: &Path, call: &Call) -> Option<std::io::Result<Remote>> {
    let json = serde_json::to_string(call).ok()?;
    request(socket, &format!("{} {json}", wire::CALL))
}

/// Sends the usage log from the service's core, as `call` never will.
pub fn send_usage(socket: &Path) -> Option<std::io::Result<Remote>> {
    request(socket, wire::SEND_USAGE)
}

/// Every event the service's core sends from now on, or `None` when it holds none.
pub fn events(socket: &Path) -> Option<impl Iterator<Item = Event> + use<>> {
    status(socket)?;
    let mut conn = UnixStream::connect(socket).ok()?;
    conn.write_all(format!("{}\n", wire::EVENTS).as_bytes())
        .ok()?;
    let mut reader = BufReader::new(conn);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    (first.trim() == "ok").then(|| event_lines(reader))
}

fn request(socket: &Path, line: &str) -> Option<std::io::Result<Remote>> {
    use std::io::{Error, ErrorKind};
    // A service that does not answer its status in time (stopped, or stuck) is no service:
    // the caller runs the call itself rather than wait on a read with no end. A call's own
    // answer has no deadline, as a call may take long.
    status(socket)?;
    let mut conn = UnixStream::connect(socket).ok()?;
    conn.write_all(format!("{line}\n").as_bytes()).ok()?;
    let mut reader = BufReader::new(conn);
    let mut first = String::new();
    match reader.read_line(&mut first) {
        Ok(0) => {
            return Some(Err(Error::new(
                ErrorKind::UnexpectedEof,
                "the host service closed the connection without answering; \
                 it may be older than this build",
            )));
        }
        Ok(_) => {}
        Err(e) => return Some(Err(e)),
    }
    if first.trim() == wire::WAITING {
        return None;
    }
    let remote = match serde_json::from_str::<Line>(&first) {
        Ok(Line::Reply { reply, jobs }) => Remote {
            answer: Ok(reply),
            jobs: jobs.into_iter().collect(),
            events: Box::new(event_lines(reader)),
        },
        Ok(Line::Error(e)) => Remote {
            answer: Err(e),
            jobs: HashSet::new(),
            events: Box::new(std::iter::empty()),
        },
        Ok(Line::Event(_)) | Err(_) => {
            return Some(Err(Error::new(
                ErrorKind::InvalidData,
                format!("the host service answered {:?}", first.trim()),
            )));
        }
    };
    Some(Ok(remote))
}

/// The events on a connection, until it ends or says something else.
fn event_lines(reader: BufReader<UnixStream>) -> impl Iterator<Item = Event> + Send {
    reader
        .lines()
        .map_while(Result::ok)
        .map_while(|l| match serde_json::from_str::<Line>(&l) {
            Ok(Line::Event(e)) => Some(e),
            _ => None,
        })
}

/// The service's whole life: binds the socket, stops on SIGTERM or SIGINT, and serves
/// with the cores `open` hands it. Returns the exit code.
pub fn run(
    lock_path: PathBuf,
    socket: PathBuf,
    tell: TellWindow,
    open: impl Fn() -> Result<Arc<Core>, CoreError>,
) -> i32 {
    let service = match Service::bind(lock_path, socket.clone(), tell) {
        Ok(s) => s,
        Err((code, e)) => {
            eprintln!("anibeam: {e}");
            return code;
        }
    };
    watch_signals(service.stopper());
    eprintln!("anibeam: host service on {}", socket.display());
    service.run(open)
}

/// The core the service holds, if any, for the connections that run calls on it. Each
/// closing of a core moves the epoch on, which tells a connection following that core's
/// events to stop.
#[derive(Default)]
struct Held {
    core: Mutex<Option<Arc<Core>>>,
    epoch: AtomicU64,
}

impl Held {
    fn core(&self) -> Option<Arc<Core>> {
        self.core.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn serving(&self) -> bool {
        self.core
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }
    fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }
    fn put(&self, core: Arc<Core>) {
        *self.core.lock().unwrap_or_else(|e| e.into_inner()) = Some(core);
    }
    /// Takes the core away from the connections, so no new call starts on it, then closes it
    /// once the calls still running on it have let it go, or a while has passed.
    fn close(&self) {
        let taken = self.core.lock().unwrap_or_else(|e| e.into_inner()).take();
        self.epoch.fetch_add(1, Ordering::SeqCst);
        let Some(core) = taken else { return };
        let deadline = Instant::now() + DRAIN;
        while Arc::strong_count(&core) > 1 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        core.shutdown();
    }
}

/// The socket bound and the loop's channel, before the lock is asked for.
pub struct Service {
    lock_path: PathBuf,
    socket: PathBuf,
    tx: Sender<Step>,
    rx: Receiver<Step>,
    held: Arc<Held>,
    tell: TellWindow,
    /// The service's own lock, held for its whole life.
    _own: Lock,
}

/// Ends a running service, from a signal handler or a test.
pub struct Stopper(Sender<Step>);

impl Stopper {
    pub fn stop(&self) {
        let _ = self.0.send(Step::Stop);
    }
}

impl Service {
    /// Takes the service's own lock, binds the socket and starts answering on it. Fails
    /// with `ALREADY_RUNNING` when another service holds that lock.
    pub fn bind(
        lock_path: PathBuf,
        socket: PathBuf,
        tell: TellWindow,
    ) -> Result<Service, (i32, String)> {
        let own_path = socket.with_file_name("anibeam-host.lock");
        let own = match lock::try_lock(&own_path) {
            Ok(Some(lock)) => lock,
            Ok(None) => {
                return Err((
                    ALREADY_RUNNING,
                    format!("another anibeam serve is running on {}", socket.display()),
                ));
            }
            Err(e) => return Err((1, format!("lock {}: {e}", own_path.display()))),
        };
        let listener = bind(&socket).map_err(|e| (1, e))?;
        let (tx, rx) = mpsc::channel();
        let held = Arc::new(Held::default());
        {
            let (tx, held) = (tx.clone(), held.clone());
            std::thread::spawn(move || answer(listener, tx, held));
        }
        Ok(Service {
            lock_path,
            socket,
            tx,
            rx,
            held,
            tell,
            _own: own,
        })
    }

    pub fn stopper(&self) -> Stopper {
        Stopper(self.tx.clone())
    }

    /// Takes the lock, opens the core with `open` and serves until stopped, stepping
    /// aside for each window that asks. Returns the exit code.
    pub fn run(self, open: impl Fn() -> Result<Arc<Core>, CoreError>) -> i32 {
        let Service {
            lock_path,
            socket,
            tx,
            rx,
            held,
            tell,
            _own,
        } = self;
        wait_for_lock(&lock_path, &tx, &tell);
        let mut lock: Option<Lock> = None;
        let code = loop {
            let Ok(event) = rx.recv() else { break 0 };
            match event {
                Step::Locked(taken) => match open() {
                    Ok(core) => {
                        held.put(core);
                        lock = Some(taken);
                        eprintln!("anibeam: the library is open and the host is on");
                    }
                    Err(e) => {
                        eprintln!("anibeam: {e}");
                        break 2;
                    }
                },
                Step::Yield(mut conn) => match lock.take() {
                    Some(taken) => {
                        held.close();
                        drop(taken);
                        eprintln!("anibeam: a window took the library; waiting for it to close");
                        if conn.write_all(b"ok\n").is_ok() {
                            let tx = tx.clone();
                            std::thread::spawn(move || {
                                // Any byte or the end: the window has nothing to send.
                                let _ = conn.read(&mut [0u8; 1]);
                                let _ = tx.send(Step::Gone);
                            });
                        } else {
                            wait_for_lock(&lock_path, &tx, &tell);
                        }
                    }
                    None => {
                        let _ = conn.write_all(b"waiting\n");
                    }
                },
                Step::Gone => wait_for_lock(&lock_path, &tx, &tell),
                Step::Stop => break 0,
            }
        };
        match lock.take() {
            Some(taken) => {
                held.close();
                drop(taken);
            }
            // A window may be holding the host on the service's behalf.
            None => tell(false),
        }
        let _ = std::fs::remove_file(&socket);
        eprintln!("anibeam: stopped");
        code
    }
}

/// Binds the socket, for its owner alone. The caller holds the service's own lock, so a
/// file already there was left by a service that died, and is cleared.
fn bind(socket: &Path) -> Result<UnixListener, String> {
    if let Some(dir) = socket.parent() {
        crate::private_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    // $XDG_RUNTIME_DIR always fits; a deep --root may not.
    if socket.as_os_str().len() >= SOCKET_PATH_MAX {
        return Err(format!(
            "{} is too long for a socket; pick a shorter --root",
            socket.display()
        ));
    }
    let _ = std::fs::remove_file(socket);
    let listener = UnixListener::bind(socket).map_err(|e| format!("{}: {e}", socket.display()))?;
    // $XDG_RUNTIME_DIR is the owner's alone already; a --root directory need not be, and
    // the socket runs calls on the library.
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", socket.display()))?;
    Ok(listener)
}

/// Takes the lock. A window holding it is told to keep the host on, here on the loop's
/// thread so a later `release-host` can never overtake it, and a thread of its own then
/// blocks until that window is gone.
fn wait_for_lock(path: &Path, tx: &Sender<Step>, tell: &TellWindow) {
    let (path, tx): (PathBuf, _) = (path.to_path_buf(), tx.clone());
    match lock::try_lock(&path) {
        Ok(Some(lock)) => {
            let _ = tx.send(Step::Locked(lock));
            return;
        }
        Ok(None) => tell(true),
        Err(e) => {
            eprintln!("anibeam: lock {}: {e}", path.display());
            let _ = tx.send(Step::Stop);
            return;
        }
    }
    std::thread::spawn(move || match lock::wait_lock(&path) {
        Ok(lock) => {
            let _ = tx.send(Step::Locked(lock));
        }
        Err(e) => {
            eprintln!("anibeam: lock {}: {e}", path.display());
            let _ = tx.send(Step::Stop);
        }
    });
}

/// One thread per connection: read the question, answer it or hand it to the loop.
fn answer(listener: UnixListener, tx: Sender<Step>, held: Arc<Held>) {
    for conn in listener.incoming() {
        let mut conn = match conn {
            Ok(conn) => conn,
            Err(e) => {
                eprintln!("anibeam: the service socket could not accept: {e}");
                // Out of descriptors, most likely: give some back before the next try.
                std::thread::sleep(ANSWER);
                continue;
            }
        };
        let (tx, held) = (tx.clone(), held.clone());
        std::thread::spawn(move || {
            let _ = conn.set_read_timeout(Some(ANSWER));
            let mut line = String::new();
            let Ok(reader) = conn.try_clone() else { return };
            if BufReader::new(reader).read_line(&mut line).is_err() {
                return;
            }
            let _ = conn.set_read_timeout(None);
            let line = line.trim();
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match word {
                "status" => {
                    let state = match held.serving() {
                        true => State::Serving,
                        false => State::Waiting,
                    };
                    let _ = conn.write_all(format!("{}\n", state.word()).as_bytes());
                }
                wire::VERSION => {
                    let _ = conn.write_all(format!("{}\n", anibeam_core::VERSION).as_bytes());
                }
                "yield" => {
                    let _ = tx.send(Step::Yield(conn));
                }
                wire::CALL => {
                    let call = match serde_json::from_str::<Call>(rest) {
                        Ok(call) => call,
                        Err(e) => {
                            let error = CoreError::internal(format!("not a call: {e}"));
                            let _ = conn.write_all(Line::Error(error).to_line().as_bytes());
                            return;
                        }
                    };
                    if let Some(why) = wire::refused(&call) {
                        let error = CoreError::internal(why);
                        let _ = conn.write_all(Line::Error(error).to_line().as_bytes());
                        return;
                    }
                    let _ = run_call(&mut conn, &held, call);
                }
                wire::SEND_USAGE => {
                    let _ = run_call(&mut conn, &held, Call::SendUsage { text: None });
                }
                wire::EVENTS => {
                    let _ = stream(&mut conn, &held);
                }
                _ => {}
            }
        });
    }
}

/// Runs one call on the held core and writes its answer, then the events of the jobs it
/// started until the last of them finishes. The core is let go as soon as the call has
/// returned, so a window asking for the library never waits on a job's events.
fn run_call(conn: &mut UnixStream, held: &Held, call: Call) -> std::io::Result<()> {
    let epoch = held.epoch();
    let Some(core) = held.core() else {
        return conn.write_all(format!("{}\n", wire::WAITING).as_bytes());
    };
    let sent = send::send(&core, call);
    drop(core);
    let sent = match sent {
        Ok(sent) => sent,
        Err(e) => return conn.write_all(Line::Error(e).to_line().as_bytes()),
    };
    let mut jobs = sent.jobs;
    let reply = Line::Reply {
        reply: sent.reply,
        jobs: jobs.iter().copied().collect(),
    };
    conn.write_all(reply.to_line().as_bytes())?;
    while !jobs.is_empty() {
        match sent.events.recv_timeout(TICK) {
            Ok(event) => {
                let Some(job) = event.job.as_ref().filter(|j| jobs.contains(&j.id)) else {
                    continue;
                };
                if job.phase == JobPhase::Finished {
                    jobs.remove(&job.id);
                }
                conn.write_all(Line::Event(event).to_line().as_bytes())?;
            }
            // The core closed under the jobs: the asker hears the connection end with them
            // unfinished.
            Err(RecvTimeoutError::Timeout) if held.epoch() == epoch => {}
            Err(_) => return Ok(()),
        }
    }
    Ok(())
}

/// Every event of the held core, until the asker hangs up or the core closes.
fn stream(conn: &mut UnixStream, held: &Held) -> std::io::Result<()> {
    let epoch = held.epoch();
    let Some(core) = held.core() else {
        return conn.write_all(format!("{}\n", wire::WAITING).as_bytes());
    };
    let (_sub, events) = send::subscribe(&core);
    drop(core);
    conn.write_all(b"ok\n")?;
    loop {
        match events.recv_timeout(TICK) {
            Ok(event) => conn.write_all(Line::Event(event).to_line().as_bytes())?,
            Err(RecvTimeoutError::Timeout) if held.epoch() == epoch => {}
            Err(_) => return Ok(()),
        }
    }
}

/// SIGTERM and SIGINT stop the service, on a thread of their own with a runtime of its own,
/// so neither binary has to lend one.
fn watch_signals(stopper: Stopper) {
    use tokio::signal::unix::{SignalKind, signal};
    let spawned = std::thread::Builder::new()
        .name("anibeam-signals".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .build()
            {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("anibeam: no signal handler ({e}); stop the service with SIGKILL");
                    return;
                }
            };
            runtime.block_on(async move {
                let (Ok(mut term), Ok(mut int)) = (
                    signal(SignalKind::terminate()),
                    signal(SignalKind::interrupt()),
                ) else {
                    eprintln!("anibeam: no signal handler; stop the service with SIGKILL");
                    return;
                };
                tokio::select! {
                    _ = term.recv() => {}
                    _ = int.recv() => {}
                }
                stopper.stop();
            });
        });
    if let Err(e) = spawned {
        eprintln!("anibeam: no signal handler ({e}); stop the service with SIGKILL");
    }
}

/// The service against a sandbox core, driven from the window's side by hand: the socket
/// line and the flock the real window takes. The cores bind the host on a loopback port
/// of their own, where the env var would be shared by every test in the process.
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::net::{SocketAddr, TcpListener, TcpStream};

    use anibeam_core::trackers::Secrets;
    use anibeam_core::{CorePaths, EventBody, Reply};

    struct Running {
        stopper: Stopper,
        done: std::thread::JoinHandle<i32>,
    }

    fn free_addr() -> SocketAddr {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
    }

    fn lock_path(root: &Path) -> PathBuf {
        crate::lock_path(&crate::runtime_dir(Some(root)).unwrap())
    }

    fn socket(root: &Path) -> PathBuf {
        crate::socket_path(&crate::runtime_dir(Some(root)).unwrap())
    }

    /// What the service told the window, in order.
    type Told = Arc<std::sync::Mutex<Vec<bool>>>;

    fn bind(root: &Path, told: &Told) -> Result<Service, (i32, String)> {
        let told = told.clone();
        let tell: TellWindow = Arc::new(move |hold| told.lock().unwrap().push(hold));
        Service::bind(lock_path(root), socket(root), tell)
    }

    fn start(root: &Path, addr: SocketAddr) -> (Running, Told) {
        let told = Told::default();
        let service = bind(root, &told).unwrap();
        let stopper = service.stopper();
        let root = root.to_path_buf();
        let done = std::thread::spawn(move || {
            service.run(move || {
                let paths = CorePaths::under(&root);
                let secrets = Secrets::file_only(paths.secrets_path());
                let core = Core::open_with_secrets(paths, secrets)?;
                core.use_own_qbittorrent(None);
                core.set_host_bind(Some(addr.to_string()));
                crate::start_serving(&core, true)?;
                Ok(core)
            })
        });
        (Running { stopper, done }, told)
    }

    fn stop(running: Running) -> i32 {
        running.stopper.stop();
        running.done.join().unwrap()
    }

    /// The hello route's body, or `None` while nothing answers on the port.
    fn hello(addr: SocketAddr) -> Option<String> {
        let mut conn = TcpStream::connect_timeout(&addr, Duration::from_millis(500)).ok()?;
        conn.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let ask = format!("GET /api/v1/hello HTTP/1.0\r\nHost: {addr}\r\n\r\n");
        conn.write_all(ask.as_bytes()).ok()?;
        let mut reply = String::new();
        conn.read_to_string(&mut reply).ok()?;
        reply
            .lines()
            .next()
            .is_some_and(|l| l.starts_with("HTTP/1.") && l.contains(" 200 "))
            .then(|| reply.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
    }

    fn state(root: &Path) -> Option<State> {
        let answer = status(&socket(root));
        if answer.is_none() {
            eprintln!("no status: {}", probe(&socket(root)));
        }
        answer
    }

    /// Why a status read came back empty, for a failure on a machine the test cannot
    /// be run on by hand.
    fn probe(socket: &Path) -> String {
        let mut conn = match UnixStream::connect(socket) {
            Ok(c) => c,
            Err(e) => return format!("connect {}: {e}", socket.display()),
        };
        let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
        if let Err(e) = conn.write_all(b"status\n") {
            return format!("write: {e}");
        }
        let mut line = String::new();
        match BufReader::new(&conn).read_line(&mut line) {
            Ok(_) => format!("answered {line:?} given 5 s"),
            Err(e) => format!("read: {e}"),
        }
    }

    /// Polls `check` until it holds: the service and its host work on threads of their
    /// own, a beat after they are asked.
    fn eventually(what: &str, check: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !check() {
            assert!(Instant::now() < deadline, "never: {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn open_lock(root: &Path) -> File {
        std::fs::create_dir_all(root.join("runtime")).unwrap();
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path(root))
            .unwrap()
    }

    #[test]
    fn the_service_serves_steps_aside_for_a_window_and_stops_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let addr = free_addr();
        let (running, told) = start(root, addr);

        eventually("the host answers", || hello(addr).is_some());
        let body = hello(addr).unwrap();
        assert!(body.contains("\"app\":\"anibeam\""), "{body}");
        assert_eq!(state(root), Some(State::Serving));
        assert!(
            open_lock(root).try_lock().is_err(),
            "the service holds the lock"
        );
        let mode = std::fs::metadata(socket(root))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "only the owner may connect");
        let dir_mode = std::fs::metadata(root.join("runtime"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(dir_mode & 0o777, 0o700, "nor reach the socket's directory");

        assert!(!other_build(&socket(root)), "it says it is this build");

        // A second service on the same socket is refused and says why.
        let (code, second) = bind(root, &Told::default()).err().unwrap();
        assert_eq!(code, ALREADY_RUNNING);
        assert!(
            second.contains("another anibeam serve is running"),
            "{second}"
        );
        assert_eq!(state(root), Some(State::Serving), "the first is untouched");

        // A window asks for the library: the service closes its core and lets the lock
        // go before it answers. The lock can still read held for a beat after that, while
        // a process another test forks carries a copy of the service's open file (#577),
        // so the window's lock is waited for, not assumed.
        let window = ask_to_yield(&socket(root)).expect("the service steps aside");
        let window_lock = open_lock(root);
        eventually("the lock is free for the window", || {
            window_lock.try_lock().is_ok()
        });
        eventually("the service's host stops", || hello(addr).is_none());
        assert_eq!(state(root), Some(State::Waiting));
        assert!(
            ask_to_yield(&socket(root)).is_none(),
            "nothing left to give"
        );
        // A call while the window has the library is the caller's to run itself.
        assert!(call(&socket(root), &Call::GetHost).is_none());

        // The window closes, its lock and its connection with it: the service serves again.
        drop(window_lock);
        drop(window);
        eventually("the service serves again", || {
            state(root) == Some(State::Serving)
        });
        eventually("the host answers again", || hello(addr).is_some());

        assert_eq!(stop(running), 0);
        assert!(!socket(root).exists(), "the socket is cleared");
        assert!(hello(addr).is_none());
        let after = open_lock(root);
        eventually("the lock is free after stopping", || {
            after.try_lock().is_ok()
        });
        drop(after);
        assert_eq!(state(root), None);
        assert!(call(&socket(root), &Call::GetHost).is_none(), "no service");
        // The window it stepped aside for asked, so it was never told anything.
        assert!(told.lock().unwrap().is_empty());
        bind(root, &Told::default()).expect("a new service starts once this one is gone");
    }

    /// A service from before `version` hangs up on it; one of another build names itself.
    #[test]
    fn a_service_of_another_build_is_told_apart() {
        let empty = tempfile::tempdir().unwrap();
        assert!(
            !other_build(&empty.path().join("host.sock")),
            "nobody is there"
        );
        for (says, other) in [("", true), ("0.0.1", true), (anibeam_core::VERSION, false)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("host.sock");
            let listener = UnixListener::bind(&path).unwrap();
            let service = std::thread::spawn(move || {
                let (mut conn, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(conn.try_clone().unwrap())
                    .read_line(&mut line)
                    .unwrap();
                assert_eq!(line, "version\n");
                if !says.is_empty() {
                    conn.write_all(format!("{says}\n").as_bytes()).unwrap();
                }
            });
            assert_eq!(other_build(&path), other, "{says:?}");
            service.join().unwrap();
        }
    }

    #[test]
    fn a_call_runs_on_the_service_core_and_its_jobs_report_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let addr = free_addr();
        let (running, _told) = start(root, addr);
        eventually("the service serves", || state(root) == Some(State::Serving));

        // The host is on in the service's core, which only a started core holding it has.
        let host = call(&socket(root), &Call::GetHost).unwrap().unwrap();
        let Ok(Reply::Host { status }) = host.answer else {
            panic!("{:?}", host.answer)
        };
        assert!(status.enabled, "{status:?}");

        // A call that starts a job: its events come back until it finishes.
        let out = root.join("export.json");
        let export = Call::Export {
            path: out.display().to_string(),
            private: false,
        };
        let remote = call(&socket(root), &export).unwrap().unwrap();
        let Ok(Reply::Started { job }) = remote.answer else {
            panic!("{:?}", remote.answer)
        };
        assert!(remote.jobs.contains(&job));
        let last = remote.events.last().expect("the job's events");
        let finished = last.job.as_ref().unwrap();
        assert_eq!((finished.id, finished.phase), (job, JobPhase::Finished));
        assert!(
            !matches!(last.body, EventBody::JobFailed { .. }),
            "{last:?}"
        );
        assert!(out.exists(), "the service wrote the export");

        // The generic route never sends the usage log, and an error comes back as one.
        let refused = call(&socket(root), &Call::SendUsage { text: None })
            .unwrap()
            .unwrap();
        assert!(refused.answer.is_err());
        let bad = request(&socket(root), "call {\"NoSuchCall\":{}}")
            .unwrap()
            .unwrap();
        assert!(bad.answer.is_err());

        assert_eq!(stop(running), 0);
    }
}
