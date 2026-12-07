//! Episode out on the Linux desktop (#212): org.freedesktop.Notifications on the session
//! bus, the spec every desktop's notification daemon answers, so nothing here knows which
//! compositor or shell is running. One notification per episode; a click on it comes back
//! as ActionInvoked with the id Notify handed out, and the window then opens the series, or
//! Get episodes when the library does not have it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_core::i18n::{Arg, tr};
use futures_util::StreamExt;
use zbus::Connection;
use zbus::zvariant::Value;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// The same patience the other bus calls in the shell have.
const BUS_TIMEOUT: Duration = Duration::from_secs(2);

/// What a click on a notification opens.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub series: Option<u64>,
    pub anilist_id: u64,
    pub title: String,
}

/// The two lines a notification says: the news, and what a click does, in the language
/// the app speaks when it is shown (#792).
pub fn words(episode: u32, target: &Target) -> (String, String) {
    let summary = tr(
        "notify-episode-out",
        &[
            ("episode", Arg::from(episode.to_string())),
            ("title", Arg::from(target.title.as_str())),
        ],
    );
    let body = match target.series {
        Some(_) => tr("notify-click-open", &[]),
        None => tr("notify-click-get", &[]),
    };
    (summary, body)
}

/// The label of the notification's one action, for a daemon that shows actions as buttons.
fn action_label(target: &Target) -> String {
    match target.series {
        Some(_) => tr("action-open", &[]),
        None => tr("notify-get-episodes", &[]),
    }
}

/// Called with what to open and the xdg-activation token the daemon handed over for the
/// click (empty when it sent none), which lets the window come to the front on Wayland.
type OnClick = Arc<dyn Fn(Target, String) + Send + Sync>;

/// The connection and what each shown notification opens. One per process, made on the
/// first notification, so a run that never shows one never touches the bus for it.
pub struct Notifier {
    conn: Option<Connection>,
    /// The click listener runs once per connection.
    listening: bool,
    open: Arc<Mutex<HashMap<u32, Target>>>,
}

impl Notifier {
    pub fn new() -> Self {
        Notifier {
            conn: None,
            listening: false,
            open: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// The connection, with the listener for clicks and closes started beside it.
    async fn connection(&mut self, on_click: OnClick) -> zbus::Result<Connection> {
        let c = match &self.conn {
            Some(c) => c.clone(),
            None => Connection::session().await?,
        };
        self.conn = Some(c.clone());
        if self.listening {
            return Ok(c);
        }
        // One stream for all three signals, so they come in the order the bus delivered
        // them. Spec 1.2: a token just before the ActionInvoked it belongs to, and a click
        // is followed by the close it causes; three streams would lose that order.
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(NAME)?
            .path(PATH)?
            .build();
        let mut signals = zbus::MessageStream::for_match_rule(rule, &c, None).await?;
        let open = self.open.clone();
        tokio::spawn(async move {
            let mut token: HashMap<u32, String> = HashMap::new();
            while let Some(msg) = signals.next().await {
                let Ok(msg) = msg else { continue };
                let header = msg.header();
                let Some(member) = header.member() else {
                    continue;
                };
                match member.as_str() {
                    "ActivationToken" => {
                        if let Ok((id, t)) = msg.body().deserialize::<(u32, String)>() {
                            token.insert(id, t);
                        }
                    }
                    "NotificationClosed" => {
                        if let Ok((id, _)) = msg.body().deserialize::<(u32, u32)>() {
                            open.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                            token.remove(&id);
                        }
                    }
                    "ActionInvoked" => {
                        let Ok((id, action)) = msg.body().deserialize::<(u32, String)>() else {
                            continue;
                        };
                        if action != "default" {
                            continue;
                        }
                        let target = open.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                        let t = token.remove(&id).unwrap_or_default();
                        if let Some(target) = target {
                            on_click(target, t);
                        }
                    }
                    _ => {}
                }
            }
        });
        self.listening = true;
        Ok(c)
    }

    /// Shows one notification. A desktop with no notification daemon, or no session bus,
    /// says so on stderr once per try and shows nothing.
    pub async fn show(&mut self, target: Target, episode: u32, on_click: OnClick) {
        let conn = match self.connection(on_click).await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("anibeam: notifications: {e}");
                self.conn = None;
                self.listening = false;
                return;
            }
        };
        let (summary, body) = words(episode, &target);
        let mut hints: HashMap<&str, Value> = HashMap::new();
        hints.insert("desktop-entry", Value::from(crate::APP_ID));
        let label = action_label(&target);
        let actions = vec!["default", label.as_str()];
        let payload = (
            "Anibeam",
            0u32,
            crate::APP_ID,
            summary.as_str(),
            body.as_str(),
            actions,
            hints,
            -1i32,
        );
        let call = conn.call_method(Some(NAME), PATH, Some(NAME), "Notify", &payload);
        match tokio::time::timeout(BUS_TIMEOUT, call).await {
            Ok(Ok(reply)) => {
                if let Ok(id) = reply.body().deserialize::<u32>() {
                    self.open
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(id, target);
                }
            }
            Ok(Err(e)) => eprintln!("anibeam: notifications: {e}"),
            Err(_) => eprintln!("anibeam: notifications: the notification daemon did not answer"),
        }
    }
}
