use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

use anibeam_core::trackers::Secrets;
use anibeam_core::{
    Call, Core, CorePaths, Direction, Event, EventBody, EventListener, JobPhase, Level, Reply,
    Sort, Tab,
};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "anibeam-cli", version = anibeam_build_info::VERSION, about = "Anibeam's core from the terminal")]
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
            let fields: serde_json::Value =
                serde_json::from_str(j).map_err(|e| format!("bad --json: {e}"))?;
            serde_json::json!({ name: fields })
        }
        None => serde_json::Value::String(name.to_string()),
    };
    serde_json::from_value(value).map_err(|e| format!("unknown call {name}: {e}"))
}

/// Forwards every event it sees into a channel. Following a call's jobs and
/// `events --follow` both read from the other end with a blocking `recv`, so
/// neither ever sleep-polls.
struct ChannelListener(Sender<Event>);

impl EventListener for ChannelListener {
    fn on_event(&self, event: Event) {
        // Nowhere useful to report a closed receiver; the caller has
        // already stopped listening on purpose.
        let _ = self.0.send(event);
    }
}

/// A run under `--root` keeps its secrets in that root's own
/// `secrets.json` and never probes the machine's keyring: a sandbox is
/// asked for precisely so it touches nothing outside itself, and a keyring
/// prompt on the owner's screen is the opposite of that. Without a root the
/// core makes the choice itself, keyring first. A root gives anirss a home of
/// its own inside it (#637); unattended changes stay off all the same, as the
/// desktop's sandbox runs do: no pruning, no endpoint writes.
fn open(root: Option<PathBuf>) -> Arc<Core> {
    let sandbox = root.is_some();
    let opened = match root {
        Some(r) => {
            let paths = CorePaths::under(&r);
            let secrets = Secrets::file_only(paths.secrets_path());
            Core::open_with_secrets(paths, secrets)
        }
        None => {
            let paths = CorePaths::xdg().unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(2);
            });
            Core::open(paths)
        }
    };
    let core = opened.unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2);
    });
    if sandbox {
        core.disable_unattended_changes();
    }
    core
}

/// Sends one call and prints the reply as JSON, then follows every job the
/// call started to its finish: the reply's own `Started` job, and any job it
/// started on the side, such as the scan behind `AddSource`. `main` shuts the
/// core down after this returns and the shutdown cancels whatever is still
/// running, so nothing is left behind. `wait` only decides whether the jobs'
/// events are printed on the way. Returns the exit code: 1 when the call or
/// one of its jobs failed or was cancelled.
fn send(core: &Core, call: Call, wait: bool) -> i32 {
    // Subscribed before the call goes in, so a fast job's first events are
    // never missed racing the reply.
    let (tx, rx) = mpsc::channel::<Event>();
    let _sub = core.subscribe(Arc::new(ChannelListener(tx)));

    // A job is registered as running before the call that starts it
    // returns, so the difference between these two lists is what the call
    // started.
    let before = running_jobs(core);
    match core.call(call) {
        Ok(reply) => {
            println!("{}", serde_json::to_string_pretty(&reply).unwrap());
            let mut jobs: HashSet<u64> = running_jobs(core).difference(&before).copied().collect();
            // Listed even when it already finished, or joined a run that was
            // going before the call: its Finished event is still on its way.
            if let Reply::Started { job } = reply {
                jobs.insert(job);
            }
            if jobs.is_empty() {
                0
            } else {
                follow(rx, jobs, wait)
            }
        }
        Err(e) => {
            eprintln!("{}", serde_json::to_string_pretty(&e).unwrap());
            1
        }
    }
}

fn running_jobs(core: &Core) -> HashSet<u64> {
    match core.call(Call::ListJobs) {
        Ok(Reply::Jobs { jobs }) => jobs.into_iter().map(|j| j.id).collect(),
        _ => HashSet::new(),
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
    // Only when the event stream closes with jobs unfinished. The CLI's own
    // subscription keeps it open today, so this is a guard, not a path.
    eprintln!("the core stopped before its jobs finished");
    1
}

fn run_call(core: &Core, name: &str, json: Option<&str>, wait: bool) -> i32 {
    if let Some(why) = refused(name) {
        eprintln!("{why}");
        return 2;
    }
    let call = parse_call(name, json).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2);
    });
    send(core, call, wait)
}

/// A call whose reply the view formats itself. An error ends the process
/// the same way `send` does.
fn ask(core: &Core, call: Call) -> Reply {
    core.call(call).unwrap_or_else(|e| {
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

fn run_sources(core: &Core) {
    if let Reply::Sources { sources } = ask(core, Call::ListSources) {
        for s in sources {
            println!("{}\t{}\t{}\t{}", s.id, s.path, s.available, s.series_count);
        }
    }
}

fn run_list(core: &Core, tab: &str, sort: &str, direction: &str, query: &str) {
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
    if let Reply::Series { series } = ask(core, call) {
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
fn run_jobs(core: &Core) {
    if let Reply::Jobs { jobs } = ask(core, Call::ListJobs) {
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

fn run_show(core: &Core, series: u64) {
    if let Reply::SeriesDetail { detail } = ask(core, Call::GetSeries { series }) {
        println!("{}", serde_json::to_string_pretty(&detail).unwrap());
    }
}

/// Prints the ring's recent events at or above `level`, then with `follow`
/// set, blocks on the live stream until the channel closes (Ctrl-C ends
/// the process through the default handler).
fn run_events(core: &Core, follow: bool, level: &str) {
    let min = Level::from_column(level).unwrap_or(Level::Info);
    if let Ok(Reply::Events { events }) = core.call(Call::RecentEvents { limit: 2000 }) {
        for e in events.into_iter().filter(|e| e.level >= min) {
            println!("{}", serde_json::to_string(&e).unwrap());
        }
    }
    if follow {
        let (tx, rx) = mpsc::channel::<Event>();
        let _sub = core.subscribe(Arc::new(ChannelListener(tx)));
        for event in rx {
            if event.level >= min {
                println!("{}", serde_json::to_string(&event).unwrap());
            }
        }
    }
}

/// The usage subcommands. A send without `--yes` sends nothing and exits 2.
fn run_usage(core: &Core, action: UsageCommand) -> i32 {
    match action {
        UsageCommand::Show => {
            if let Reply::Usage { usage } = ask(core, Call::GetUsage) {
                println!("{}", usage.text);
            }
            0
        }
        UsageCommand::Export { file } => send(
            core,
            Call::ExportUsage {
                path: file,
                text: None,
            },
            false,
        ),
        UsageCommand::Send { yes: false } => {
            eprintln!("{SEND_NEEDS_YES}");
            2
        }
        UsageCommand::Send { yes: true } => send(core, Call::SendUsage { text: None }, false),
        UsageCommand::Clear => send(core, Call::ClearUsage, false),
    }
}

fn main() {
    anibeam_core::name_build(anibeam_build_info::VERSION, anibeam_build_info::RELEASE);
    let cli = Cli::parse();
    if let Command::I18n { action } = cli.command {
        std::process::exit(run_i18n(cli.root.as_deref(), action));
    }
    let core = open(cli.root);
    let code = match cli.command {
        Command::Call { name, json, wait } => run_call(&core, &name, json.as_deref(), wait),
        Command::Events { follow, level } => {
            run_events(&core, follow, &level);
            0
        }
        Command::Sources => {
            run_sources(&core);
            0
        }
        Command::Scan { source, wait } => send(&core, Call::Scan { source }, wait),
        Command::List {
            tab,
            sort,
            direction,
            query,
        } => {
            run_list(&core, &tab, &sort, &direction, &query);
            0
        }
        Command::Show { series } => {
            run_show(&core, series);
            0
        }
        Command::Jobs => {
            run_jobs(&core);
            0
        }
        Command::Import { file, wait } => send(&core, Call::Import { path: file }, wait),
        Command::Export {
            file,
            private,
            wait,
        } => send(
            &core,
            Call::Export {
                path: file,
                private,
            },
            wait,
        ),
        Command::Usage { action } => run_usage(&core, action),
        Command::I18n { .. } => unreachable!("i18n runs before the core opens"),
    };
    core.shutdown();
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
    use super::{Cli, follow, parse_call, refused};
    use anibeam_core::{
        Call, CoreError, Event, EventBody, JobKind, JobPhase, JobRef, Level, Reply, Stage,
    };
    use clap::Parser;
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
    fn parse_call_builds_unit_and_field_variants() {
        assert_eq!(parse_call("ListSources", None).unwrap(), Call::ListSources);
        assert_eq!(
            parse_call("Scan", Some(r#"{"source": null}"#)).unwrap(),
            Call::Scan { source: None }
        );
        assert!(parse_call("Nope", None).is_err());
    }

    #[test]
    fn usage_send_parses_with_and_without_yes() {
        assert!(Cli::try_parse_from(["anibeam-cli", "usage", "send"]).is_ok());
        assert!(Cli::try_parse_from(["anibeam-cli", "usage", "send", "--yes"]).is_ok());
        assert!(Cli::try_parse_from(["anibeam-cli", "usage", "export", "out.json"]).is_ok());
        assert!(Cli::try_parse_from(["anibeam-cli", "usage", "export"]).is_err());
    }

    #[test]
    fn call_send_usage_is_refused_and_points_at_usage_send() {
        let why = refused("SendUsage").unwrap();
        assert!(why.contains("usage send --yes"), "{why}");
        for name in ["GetUsage", "ClearUsage", "ListSources"] {
            assert_eq!(refused(name), None);
        }
        // Refused before anything is parsed or sent: the core sees no call at all
        let dir = tempfile::tempdir().unwrap();
        let core = super::open(Some(dir.path().to_path_buf()));
        for json in [None, Some("{}"), Some(r#"{"text": null}"#)] {
            assert_eq!(super::run_call(&core, "SendUsage", json, false), 2);
        }
        let Reply::Usage { usage } = core.call(Call::GetUsage).unwrap() else {
            panic!()
        };
        assert!(!usage.text.contains("SendUsage"));
        core.shutdown();
    }

    #[test]
    fn usage_send_without_yes_sends_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let core = super::open(Some(dir.path().to_path_buf()));
        let code = super::run_usage(&core, super::UsageCommand::Send { yes: false });
        assert_eq!(code, 2);
        core.shutdown();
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
