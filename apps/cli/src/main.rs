use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use anibeam_core::trackers::Secrets;
use anibeam_core::{
    Call, Core, CoreError, CorePaths, Direction, Event, EventBody, JobPhase, Level, Reply, Sort,
    Tab,
};
use anibeam_service::Remote;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "anibeam-cli", version = anibeam_core::VERSION, about = "Anibeam's core from the terminal")]
struct Cli {
    /// Put every directory under this root instead of the XDG paths.
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Send any call and print the reply as JSON.
    Call {
        name: String,
        #[arg(long)]
        json: Option<String>,
        /// Print the events of the jobs the call starts. The CLI waits for them either way.
        #[arg(long)]
        wait: bool,
    },
    /// Print recent events, then the live stream with --follow.
    Events {
        #[arg(long)]
        follow: bool,
        #[arg(long, default_value = "info")]
        level: String,
    },
    /// The sources: id, path, available, series count.
    Sources,
    /// Run a scan to its end; with --wait, print its events on the way.
    Scan {
        #[arg(long)]
        source: Option<u64>,
        #[arg(long)]
        wait: bool,
    },
    /// One line per card: id, code, title, watched/total.
    List {
        #[arg(long, default_value = "all")]
        tab: String,
        #[arg(long, default_value = "alpha")]
        sort: String,
        #[arg(long, default_value = "asc")]
        direction: String,
        #[arg(long, default_value = "")]
        query: String,
    },
    /// One series page as JSON.
    Show { series: u64 },
    /// The jobs running right now: id, kind, started, progress.
    Jobs,
    /// Read an anibeam-export document into this library.
    Import {
        file: String,
        #[arg(long)]
        wait: bool,
    },
    /// Write this library out as an anibeam-export document.
    Export {
        file: String,
        /// Also carry the accounts, the keys, the history and the preferences.
        #[arg(long)]
        private: bool,
        #[arg(long)]
        wait: bool,
    },
    /// The usage log: counts of calls, pages and errors per day, kept on this machine.
    Usage {
        #[command(subcommand)]
        action: UsageCommand,
    },
    /// Translations on disk: the folder, a new language, a check of one.
    I18n {
        #[command(subcommand)]
        action: I18nCommand,
    },
    /// Hold the library and the tailnet host with no window, until SIGTERM or SIGINT. A
    /// window opened meanwhile takes the library over and hands it back when it closes, and
    /// the other subcommands send their calls here while it serves.
    Serve,
}

#[derive(Subcommand)]
enum I18nCommand {
    /// Print the folder the app reads translations from.
    Dir,
    /// Every language, shipped and from disk: code and name.
    List,
    /// Start a translation in <dir>/<code>/: the English (or a shipped language's own) words,
    /// turned off, so only the messages turned on and edited replace the live ones.
    New {
        code: String,
        /// The language's name in itself, as the language picker shows it.
        #[arg(long)]
        name: Option<String>,
    },
    /// What a language lacks next to English, what it has that English does not, and any
    /// file that does not read.
    Check { code: String },
}

#[derive(Subcommand)]
enum UsageCommand {
    /// Print the log exactly as a send would carry it.
    Show,
    /// Write the log to a file.
    Export { file: String },
    /// Send the log once to the collection point. Only after the owner has read it.
    Send {
        /// The owner read the log and agreed to send it.
        #[arg(long)]
        yes: bool,
    },
    /// Empty the log and remove its file.
    Clear,
}

/// What `usage send` says without `--yes`.
const SEND_NEEDS_YES: &str = "usage send needs --yes. The owner must first see the log \
(anibeam-cli usage show or usage export <file>) and agree to send it.";

/// What `call SendUsage` says: the generic route never sends the log, so `--yes` is the one
/// way it leaves.
const CALL_SEND_REFUSED: &str = "call SendUsage does not send the usage log. Use anibeam-cli \
usage send --yes, once the owner has seen the log (usage show or usage export <file>) and \
agreed to send it.";

/// Why the generic `call` route will not run the call named `name`, if it will not.
/// Checked on the name, before its fields are read, so no spelling of them gets past.
fn refused(name: &str) -> Option<&'static str> {
    (name == "SendUsage").then_some(CALL_SEND_REFUSED)
}

/// Builds a Call from its variant name and an optional JSON object of fields.
pub fn parse_call(name: &str, json: Option<&str>) -> Result<Call, String> {
    let value = match json {
        Some(j) => {
            let mut fields: serde_json::Value =
                serde_json::from_str(j).map_err(|e| format!("bad --json: {e}"))?;
            absolute_paths(&mut fields);
            serde_json::json!({ name: fields })
        }
        None => serde_json::Value::String(name.to_string()),
    };
    serde_json::from_value(value).map_err(|e| format!("unknown call {name}: {e}"))
}

/// A run under `--root` keeps its secrets in that root's own
/// `secrets.json` and never probes the machine's keyring: a sandbox is
/// asked for precisely so it touches nothing outside itself, and a keyring
/// prompt on the owner's screen is the opposite of that. Without a root the
/// core makes the choice itself, keyring first. A root gives the downloads a
/// home of its own inside it (#637); unattended changes stay off all the same, as the
/// desktop's sandbox runs do: no pruning, no endpoint writes.
fn try_open(root: Option<&Path>) -> Result<Arc<Core>, CoreError> {
    let core = match root {
        Some(r) => {
            let paths = CorePaths::under(r);
            let secrets = Secrets::file_only(paths.secrets_path());
            Core::open_with_secrets(paths, secrets)?
        }
        None => Core::open(CorePaths::xdg()?)?,
    };
    if root.is_some() {
        core.disable_unattended_changes();
    }
    Ok(core)
}

fn open(root: Option<&Path>) -> Arc<Core> {
    let core = try_open(root).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2);
    });
    // The computers the desktop added for this root, so AddComputer, PairComputer and the
    // rest work here too (#2353). A device key that does not read leaves them unsigned.
    if let Err(e) = core.use_saved_computers() {
        eprintln!("anibeam-cli: {e}");
    }
    core
}

/// `anibeam-cli serve`: the same host service `anibeam serve` runs, at the same lock and
/// socket, so a window hands the library to and from either. There is no window to tell
/// anything: one open before this started keeps the host only if it was asked to.
fn serve(root: Option<&Path>) -> i32 {
    let dir = match anibeam_service::runtime_dir(root) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("anibeam-cli: {e}");
            return 2;
        }
    };
    let (lock, socket) = (
        anibeam_service::lock_path(&dir),
        anibeam_service::socket_path(&dir),
    );
    anibeam_service::run(lock, socket, anibeam_service::tell_nobody(), || {
        let core = try_open(root)?;
        anibeam_service::start_serving(&core, root.is_some())?;
        Ok(core)
    })
}

/// Where the calls go. While a host service holds the library, every call runs on its core,
/// so the service and the CLI never keep two copies of the preferences and the download
/// settings. Otherwise, or while a window has the library and the service waits, the CLI
/// opens a core of its own, as it always has, and keeps using it for the rest of the run.
struct Link {
    root: Option<PathBuf>,
    socket: Option<PathBuf>,
    local: OnceLock<Arc<Core>>,
}

impl Link {
    fn new(root: Option<PathBuf>) -> Link {
        let socket = anibeam_service::runtime_dir(root.as_deref())
            .ok()
            .map(|d| anibeam_service::socket_path(&d));
        Link {
            root,
            socket,
            local: OnceLock::new(),
        }
    }

    fn local(&self) -> &Arc<Core> {
        self.local.get_or_init(|| open(self.root.as_deref()))
    }

    /// What the service answered, or `None` to run it here. A connection that breaks once
    /// the call went in ends the run, so no call ever runs twice.
    fn remote(&self, ask: impl FnOnce(&Path) -> Option<std::io::Result<Remote>>) -> Option<Remote> {
        if self.local.get().is_some() {
            return None;
        }
        match ask(self.socket.as_deref()?)? {
            Ok(remote) => Some(remote),
            Err(e) => {
                eprintln!("anibeam-cli: {e}");
                std::process::exit(1);
            }
        }
    }

    /// Sends one call and prints the reply as JSON, then follows every job the
    /// call started to its finish: the reply's own `Started` job, and any job it
    /// started on the side, such as the scan behind `AddSource`. `wait` only
    /// decides whether the jobs' events are printed on the way. On a core of the
    /// CLI's own, `close` cancels whatever is still running, so nothing is left
    /// behind. Returns the exit code: 1 when the call or one of its jobs failed or
    /// was cancelled.
    fn send(&self, call: Call, wait: bool) -> i32 {
        if let Some(remote) = self.remote(|s| anibeam_service::call(s, &call)) {
            return report(remote.answer, remote.jobs, remote.events, wait);
        }
        self.send_here(call, wait)
    }

    fn send_here(&self, call: Call, wait: bool) -> i32 {
        match anibeam_service::send::send(self.local(), call) {
            Ok(sent) => report(
                Ok(sent.reply.clone()),
                sent.jobs.clone(),
                sent.events.iter(),
                wait,
            ),
            Err(e) => report(Err(e), HashSet::new(), std::iter::empty(), wait),
        }
    }

    /// `usage send --yes`: the one way the usage log leaves, which the generic route
    /// refuses on the service as it does here.
    fn send_usage(&self) -> i32 {
        if let Some(remote) = self.remote(anibeam_service::send_usage) {
            return report(remote.answer, remote.jobs, remote.events, false);
        }
        self.send_here(Call::SendUsage { text: None }, false)
    }

    fn call(&self, call: Call) -> Result<Reply, CoreError> {
        match self.remote(|s| anibeam_service::call(s, &call)) {
            Some(remote) => remote.answer,
            None => self.local().call(call),
        }
    }

    /// Every event from now on: the service's, or the CLI's own core's.
    fn follow_events(&self) -> Box<dyn Iterator<Item = Event>> {
        if self.local.get().is_none()
            && let Some(events) = self.socket.as_deref().and_then(anibeam_service::events)
        {
            return Box::new(events);
        }
        let (sub, events) = anibeam_service::send::subscribe(self.local());
        // The closure owns the subscription, so the events flow for as long as they are read
        Box::new(events.into_iter().inspect(move |_| {
            let _ = &sub;
        }))
    }

    fn close(self) {
        if let Some(core) = self.local.get() {
            core.shutdown();
        }
    }
}

/// A file named on the command line, made absolute: a service runs the call from its own
/// working directory, not this one.
fn here(file: String) -> String {
    std::path::absolute(&file).map_or(file, |p| p.display().to_string())
}

/// The paths in a call's `--json` (`AddSource`, `MoveSource`, `Lookup`, `Import`, `Export`,
/// `ExportUsage` name a `path`, `SetSaveFolder` a `folder`), made absolute the same way, so
/// `call AddSource --json '{"path":"."}'` means the folder the command ran in.
fn absolute_paths(fields: &mut serde_json::Value) {
    let Some(map) = fields.as_object_mut() else {
        return;
    };
    for key in ["path", "folder"] {
        if let Some(serde_json::Value::String(p)) = map.get_mut(key)
            && !p.is_empty()
            && !p.contains("://")
            && !std::path::Path::new(p.as_str()).is_absolute()
        {
            *p = here(std::mem::take(p));
        }
    }
}

/// Prints a call's reply, or its error, and follows the jobs it started.
fn report(
    answer: Result<Reply, CoreError>,
    jobs: HashSet<u64>,
    events: impl IntoIterator<Item = Event>,
    wait: bool,
) -> i32 {
    let written = answer.and_then(|reply| {
        serde_json::to_string_pretty(&reply)
            .map_err(|e| CoreError::internal(format!("the reply could not be written: {e}")))
    });
    match written {
        Ok(reply) => {
            println!("{reply}");
            if jobs.is_empty() {
                0
            } else {
                follow(events, jobs, wait)
            }
        }
        Err(e) => {
            eprintln!("{}", serde_json::to_string_pretty(&e).unwrap());
            1
        }
    }
}

/// Reads events until every job in `jobs` reaches its `Finished` phase,
/// printing theirs when `print` is set, and returns 1 when any of them
/// failed or was cancelled. A failure puts its error on stderr whether or
/// not the events were printed.
fn follow(events: impl IntoIterator<Item = Event>, mut jobs: HashSet<u64>, print: bool) -> i32 {
    let mut code = 0;
    for event in events {
        let Some(j) = event.job.as_ref().filter(|j| jobs.contains(&j.id)) else {
            continue;
        };
        if print {
            println!("{}", serde_json::to_string(&event).unwrap());
        }
        if j.phase != JobPhase::Finished {
            continue;
        }
        match &event.body {
            EventBody::JobFailed { error } => {
                eprintln!("{}", serde_json::to_string_pretty(error).unwrap());
                code = 1;
            }
            EventBody::JobCancelled => {
                eprintln!("job {} was cancelled", j.id);
                code = 1;
            }
            _ => {}
        }
        jobs.remove(&j.id);
        if jobs.is_empty() {
            return code;
        }
    }
    // The event stream closed with jobs unfinished: the host service let the library go
    // to a window, or stopped, while they ran. The CLI's own core never closes it.
    eprintln!("the core stopped before its jobs finished");
    1
}

fn run_call(link: &Link, name: &str, json: Option<&str>, wait: bool) -> i32 {
    if let Some(why) = refused(name) {
        eprintln!("{why}");
        return 2;
    }
    let call = parse_call(name, json).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2);
    });
    link.send(call, wait)
}

/// A call whose reply the view formats itself. An error ends the process
/// the same way `send` does.
fn ask(link: &Link, call: Call) -> Reply {
    link.call(call).unwrap_or_else(|e| {
        eprintln!("{}", serde_json::to_string_pretty(&e).unwrap());
        std::process::exit(1);
    })
}

/// A column with nothing in it reads as a dash, so every line has the same
/// shape and splits on tabs.
fn dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "-".to_string())
}

fn bad(what: &str, value: &str) -> ! {
    eprintln!("unknown {what}: {value}");
    std::process::exit(2);
}

fn run_sources(link: &Link) {
    if let Reply::Sources { sources } = ask(link, Call::ListSources) {
        for s in sources {
            println!("{}\t{}\t{}\t{}", s.id, s.path, s.available, s.series_count);
        }
    }
}

fn run_list(link: &Link, tab: &str, sort: &str, direction: &str, query: &str) {
    let tab = Tab::from_column(tab).unwrap_or_else(|| bad("tab", tab));
    let sort = Sort::from_column(sort).unwrap_or_else(|| bad("sort", sort));
    let direction =
        Direction::from_column(direction).unwrap_or_else(|| bad("direction", direction));
    let call = Call::ListSeries {
        tab,
        query: query.to_string(),
        sort,
        direction,
        reveal_hidden: false,
    };
    if let Reply::Series { series } = ask(link, call) {
        for c in series {
            let watched = dash(c.watched.map(|w| w.to_string()));
            let total = dash(c.total_episodes.map(|t| t.to_string()));
            println!("{}\t{}\t{}\t{watched}/{total}", c.id, dash(c.code), c.title);
        }
    }
}

/// One line per running job. `started` is unix seconds, the same shape the
/// events carry, and a job with nothing to report yet has a dash for its
/// progress rather than an empty column.
fn run_jobs(link: &Link) {
    if let Reply::Jobs { jobs } = ask(link, Call::ListJobs) {
        for j in jobs {
            let progress = j.progress.map_or_else(
                || "-".to_string(),
                |p| {
                    let total = dash(p.total.map(|t| t.to_string()));
                    format!("{}/{total} {}", p.done, p.label)
                },
            );
            println!(
                "{}\t{}\t{}\t{progress}",
                j.id,
                j.kind.as_str(),
                anibeam_core::time::to_secs(j.started_at)
            );
        }
    }
}

fn run_show(link: &Link, series: u64) {
    if let Reply::SeriesDetail { detail } = ask(link, Call::GetSeries { series }) {
        println!("{}", serde_json::to_string_pretty(&detail).unwrap());
    }
}

/// Prints the ring's recent events at or above `level`, then with `follow`
/// set, blocks on the live stream until the channel closes (Ctrl-C ends
/// the process through the default handler).
fn run_events(link: &Link, follow: bool, level: &str) -> i32 {
    let min = Level::from_column(level).unwrap_or(Level::Info);
    if let Ok(Reply::Events { events }) = link.call(Call::RecentEvents { limit: 2000 }) {
        for e in events.into_iter().filter(|e| e.level >= min) {
            println!("{}", serde_json::to_string(&e).unwrap());
        }
    }
    if follow {
        for event in link.follow_events() {
            if event.level >= min {
                println!("{}", serde_json::to_string(&event).unwrap());
            }
        }
        // The CLI's own core never ends its stream; the service's ends when it lets the
        // library go to a window, or stops.
        eprintln!("anibeam-cli: the host service let the library go; no more events");
        return 1;
    }
    0
}

/// The usage subcommands. A send without `--yes` sends nothing and exits 2.
fn run_usage(link: &Link, action: UsageCommand) -> i32 {
    match action {
        UsageCommand::Show => {
            if let Reply::Usage { usage } = ask(link, Call::GetUsage) {
                println!("{}", usage.text);
            }
            0
        }
        UsageCommand::Export { file } => link.send(
            Call::ExportUsage {
                path: here(file),
                text: None,
            },
            false,
        ),
        UsageCommand::Send { yes: false } => {
            eprintln!("{SEND_NEEDS_YES}");
            2
        }
        UsageCommand::Send { yes: true } => link.send_usage(),
        UsageCommand::Clear => link.send(Call::ClearUsage, false),
    }
}

fn main() {
    let cli = Cli::parse();
    if let Command::I18n { action } = cli.command {
        std::process::exit(run_i18n(cli.root.as_deref(), action));
    }
    if let Command::Serve = cli.command {
        std::process::exit(serve(cli.root.as_deref()));
    }
    let link = Link::new(cli.root);
    let code = match cli.command {
        Command::Call { name, json, wait } => run_call(&link, &name, json.as_deref(), wait),
        Command::Events { follow, level } => run_events(&link, follow, &level),
        Command::Sources => {
            run_sources(&link);
            0
        }
        Command::Scan { source, wait } => link.send(Call::Scan { source }, wait),
        Command::List {
            tab,
            sort,
            direction,
            query,
        } => {
            run_list(&link, &tab, &sort, &direction, &query);
            0
        }
        Command::Show { series } => {
            run_show(&link, series);
            0
        }
        Command::Jobs => {
            run_jobs(&link);
            0
        }
        Command::Import { file, wait } => link.send(Call::Import { path: here(file) }, wait),
        Command::Export {
            file,
            private,
            wait,
        } => link.send(
            Call::Export {
                path: here(file),
                private,
            },
            wait,
        ),
        Command::Usage { action } => run_usage(&link, action),
        Command::I18n { .. } => unreachable!("i18n runs before the core opens"),
        Command::Serve => unreachable!("serve runs before the link"),
    };
    link.close();
    std::process::exit(code);
}

/// The translation folder under the config folder, the same one the desktop reads.
fn i18n_dir(root: Option<&std::path::Path>) -> Result<PathBuf, String> {
    let paths = match root {
        Some(r) => CorePaths::under(r),
        None => CorePaths::xdg().map_err(|e| e.to_string())?,
    };
    Ok(PathBuf::from(paths.config_dir).join("i18n"))
}

/// A new language's folder: a `language.ftl` describing it, then the English files to
/// translate.
fn new_language(into: &std::path::Path, code: &str, name: Option<&str>) -> std::io::Result<()> {
    use anibeam_core::i18n::{self, Lang};
    let locale = code.replace('-', "_");
    let known = anibeam_core::i18n::locale_known(&locale);
    let about = format!(
        "# What the language picker shows, the mark before a fraction (\".\" or \",\"), and the\n\
         # locale months and weekdays are named in, with its region (sv_SE, pt_PT).\n\
         {} = {}\n{} = .\n{}{} = {}\n",
        i18n::NAME_ID,
        name.unwrap_or(code),
        i18n::DECIMAL_ID,
        if known { "" } else { "# " },
        i18n::LOCALE_ID,
        if known {
            locale
        } else {
            format!("{locale}_XX")
        },
    );
    std::fs::write(into.join("language.ftl"), about)?;
    // The English stays turned off, so every message not yet translated reads the live
    // English, fixes included, instead of a copy frozen today
    for (file, text) in i18n::builtin_files(Lang::En) {
        let head = "# The English words, turned off with \"# \". Remove the \"# \" from a message\n\
                    # (all its lines) and translate it; a message left off shows in English.\n";
        std::fs::write(into.join(file), turned_off(head, text))?;
    }
    Ok(())
}

/// `text` with every line turned off by `# `, after `head`.
fn turned_off(head: &str, text: &str) -> String {
    let mut out = String::from(head);
    for line in text.lines() {
        out.push_str("# ");
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn run_i18n(root: Option<&std::path::Path>, action: I18nCommand) -> i32 {
    use anibeam_core::i18n::{self, Lang};
    let dir = match i18n_dir(root) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    i18n::set_dirs(vec![dir.clone()]);
    match action {
        I18nCommand::Dir => println!("{}", dir.display()),
        I18nCommand::List => {
            for lang in i18n::languages() {
                let from = if lang.is_builtin() { "shipped" } else { "disk" };
                println!("{}\t{}\t{from}", lang.code(), lang.native_name());
            }
        }
        I18nCommand::New { code, name } => {
            if !i18n::valid_code(&code) {
                eprintln!("{code} is not a language tag, such as sv or en-GB");
                return 2;
            }
            let into = dir.join(&code);
            if into.is_dir() && std::fs::read_dir(&into).is_ok_and(|mut d| d.next().is_some()) {
                eprintln!("{} already holds files", into.display());
                return 1;
            }
            let shipped = Lang::from_code(&code).filter(|l| l.is_builtin());
            if let Err(e) = std::fs::create_dir_all(&into) {
                eprintln!("{}: {e}", into.display());
                return 1;
            }
            let written = match shipped {
                // Only the IDs put here replace the shipped words, so later fixes to the
                // rest still reach this language
                Some(lang) => {
                    let head = format!(
                        "# Words of {} to change. Every line below is the shipped words, turned\n\
                         # off with \"# \". Remove the \"# \" from a message (all its lines) and edit\n\
                         # it; every message left off keeps the shipped words, fixes included.\n",
                        lang.native_name()
                    );
                    let shipped: String = (i18n::builtin_files(lang).iter())
                        .map(|(_, t)| format!("{t}\n"))
                        .collect();
                    std::fs::write(into.join("overrides.ftl"), turned_off(&head, &shipped))
                }
                None => new_language(&into, &code, name.as_deref()),
            };
            if let Err(e) = written {
                eprintln!("{e}");
                return 1;
            }
            println!("{}", into.display());
        }
        I18nCommand::Check { code } => {
            let Some(lang) = Lang::from_code(&code) else {
                eprintln!(
                    "no language {code}: neither shipped nor in {}",
                    dir.display()
                );
                return 1;
            };
            let english = i18n::ids(Lang::En);
            let own = i18n::ids(lang);
            let about = [i18n::NAME_ID, i18n::DECIMAL_ID, i18n::LOCALE_ID];
            let missing: Vec<_> = english.difference(&own).collect();
            let unknown: Vec<_> = (own.difference(&english))
                .filter(|id| !about.contains(&id.as_str()))
                .collect();
            for id in &missing {
                println!("missing\t{id}");
            }
            for id in &unknown {
                println!("unknown\t{id}");
            }
            let own_dir = dir.join(&code);
            let problems: Vec<_> = (i18n::problems().into_iter())
                .filter(|p| std::path::Path::new(p).starts_with(&own_dir))
                .collect();
            let untouched = if lang == Lang::En {
                Vec::new()
            } else {
                i18n::same_as_english(lang)
            };
            for id in &untouched {
                println!("english\t{id}");
            }
            for p in &problems {
                println!("problem\t{p}");
            }
            eprintln!(
                "{code}: {} of {} present, {} still read as English, {} unknown, {} problems",
                english.len() - missing.len(),
                english.len(),
                untouched.len(),
                unknown.len(),
                problems.len()
            );
            return i32::from(!unknown.is_empty() || !problems.is_empty());
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::{follow, refused};
    use anibeam_core::{
        Call, CoreError, Event, EventBody, JobKind, JobPhase, JobRef, Level, Reply, Stage,
    };
    use std::collections::HashSet;

    fn event(job: u64, phase: JobPhase, body: EventBody) -> Event {
        Event {
            seq: 0,
            at: std::time::SystemTime::now(),
            level: Level::Info,
            stage: Stage::Store,
            message: String::new(),
            plain: None,
            plain_words: None,
            job: Some(JobRef {
                id: job,
                kind: JobKind::Export,
                phase,
            }),
            body,
        }
    }

    #[test]
    fn usage_log_never_leaves_without_usage_send_yes() {
        let why = refused("SendUsage").unwrap();
        assert!(why.contains("usage send --yes"), "{why}");
        for name in ["GetUsage", "ClearUsage", "ListSources"] {
            assert_eq!(refused(name), None);
        }
        // Refused before anything is parsed or sent: the core sees no call at all
        let dir = tempfile::tempdir().unwrap();
        let link = super::Link::new(Some(dir.path().to_path_buf()));
        for json in [None, Some("{}"), Some(r#"{"text": null}"#)] {
            assert_eq!(super::run_call(&link, "SendUsage", json, false), 2);
        }
        let Reply::Usage { usage } = link.call(Call::GetUsage).unwrap() else {
            panic!()
        };
        assert!(!usage.text.contains("SendUsage"));
        // `usage send` without --yes is refused too: the owner's consent gate
        let code = super::run_usage(&link, super::UsageCommand::Send { yes: false });
        assert_eq!(code, 2);
        link.close();
    }

    /// A CLI service in a sandbox, with its host on a loopback port of its own, and a second
    /// CLI run whose calls it answers: the second run never opens a core, and what one call
    /// changes the next one reads back from the service's.
    // "/srv/anime" is not absolute on Windows, which wants a drive.
    #[cfg(unix)]
    #[test]
    fn paths_in_a_calls_json_resolve_where_the_cli_runs() {
        let here = std::env::current_dir().unwrap();
        let Call::AddSource { path } =
            super::parse_call("AddSource", Some(r#"{"path":"lib"}"#)).unwrap()
        else {
            panic!()
        };
        assert_eq!(std::path::PathBuf::from(path), here.join("lib"));
        let Call::AddSource { path } =
            super::parse_call("AddSource", Some(r#"{"path":"/srv/anime"}"#)).unwrap()
        else {
            panic!()
        };
        assert_eq!(path, "/srv/anime", "an absolute path stays as typed");
    }

    #[cfg(unix)]
    #[test]
    fn calls_go_to_a_running_service_and_never_open_a_second_core() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let runtime = anibeam_service::runtime_dir(Some(&root)).unwrap();
        let addr = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let service = anibeam_service::Service::bind(
            anibeam_service::lock_path(&runtime),
            anibeam_service::socket_path(&runtime),
            anibeam_service::tell_nobody(),
        )
        .unwrap();
        let stopper = service.stopper();
        let served = root.clone();
        let done = std::thread::spawn(move || {
            service.run(move || {
                let core = super::try_open(Some(&served))?;
                core.set_host_bind(Some(addr.to_string()));
                anibeam_service::start_serving(&core, true)?;
                Ok(core)
            })
        });
        let socket = anibeam_service::socket_path(&runtime);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while anibeam_service::status(&socket) != Some(anibeam_service::State::Serving) {
            assert!(
                std::time::Instant::now() < deadline,
                "the service never served"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        let link = super::Link::new(Some(root.clone()));
        let Reply::Host { status } = link.call(Call::GetHost).unwrap() else {
            panic!()
        };
        assert!(status.enabled, "the service's started core holds the host");
        let Reply::Preferences { mut preferences } = link.call(Call::GetPreferences).unwrap()
        else {
            panic!()
        };
        preferences.library_show_watched = !preferences.library_show_watched;
        let wanted = preferences.library_show_watched;
        assert_eq!(link.send(Call::SetPreferences { preferences }, false), 0);
        let Reply::Preferences { preferences } = link.call(Call::GetPreferences).unwrap() else {
            panic!()
        };
        assert_eq!(preferences.library_show_watched, wanted);
        // A call that starts a job waits for its end through the service.
        let out = root.join("export.json");
        let export = Call::Export {
            path: out.display().to_string(),
            private: false,
        };
        assert_eq!(link.send(export, true), 0);
        assert!(out.exists());
        assert_eq!(super::run_call(&link, "SendUsage", None, false), 2);
        assert!(link.local.get().is_none(), "no second core was opened");
        link.close();

        stopper.stop();
        assert_eq!(done.join().unwrap(), 0);
        // With the service gone, the CLI opens its own core again.
        let link = super::Link::new(Some(root));
        let Reply::Preferences { preferences } = link.call(Call::GetPreferences).unwrap() else {
            panic!()
        };
        assert_eq!(
            preferences.library_show_watched, wanted,
            "the service saved it"
        );
        assert!(link.local.get().is_some());
        link.close();
    }

    #[test]
    fn follow_waits_for_every_job_and_fails_if_any_did() {
        let started = |id| {
            event(
                id,
                JobPhase::Started,
                EventBody::JobStarted {
                    kind: JobKind::Export,
                },
            )
        };
        let done = |id| event(id, JobPhase::Finished, EventBody::Notice);
        let failed = |id| {
            event(
                id,
                JobPhase::Finished,
                EventBody::JobFailed {
                    error: CoreError::internal("disk full"),
                },
            )
        };
        let cancelled = |id| event(id, JobPhase::Finished, EventBody::JobCancelled);
        let set = |ids: &[u64]| ids.iter().copied().collect::<HashSet<u64>>();

        // A job the call did not start finishing is not its result.
        assert_eq!(follow([started(1), done(9), done(1)], set(&[1]), false), 0);
        assert_eq!(
            follow([started(1), done(9), failed(1)], set(&[1]), false),
            1
        );
        assert_eq!(follow([started(1), cancelled(1)], set(&[1]), false), 1);
        // A side job failing after the reply's job succeeded still fails.
        assert_eq!(follow([done(1), failed(2)], set(&[1, 2]), false), 1);
        assert_eq!(follow([failed(2), done(1)], set(&[1, 2]), false), 1);
        // A second job still running keeps the CLI waiting.
        assert_eq!(follow([done(1)], set(&[1, 2]), false), 1);
    }
}
