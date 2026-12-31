//! qBittorrent over its WebUI API (`/api/v2`): the live transfer, the
//! client's version as proof that the saved settings work, stopping,
//! starting or deleting a torrent, and the torrents and rules the core's
//! engine (`backend`) adds.
//!
//! The session is a cookie from `auth/login` (`SID` on 4.x, `QBT_SID_<port>`
//! on 5.x, so the name is whatever the server said); reqwest here has no
//! cookie store, so the cookie is carried by hand as the `name=value` pair. A 403 mid-call means
//! the session expired: one re-login, one retry. qBittorrent bans an
//! address after a few failed logins, so a rejected password is not
//! retried until the client is rebuilt from new settings. Version 5
//! renamed `pause`/`resume` to `stop`/`start`; both names are tried, the
//! new one first, so a 4.x server still works.

use std::sync::{Arc, Mutex};

use serde_json::Value;

use anibeam_contract::*;
use anibeam_foundation::sync::recover;
use anibeam_net::{Body, FilePart, Http, HttpRequest, HttpResponse, Method};

use crate::seeding::{Share, is_stopped};

/// How `CoreError::Service` names this service.
pub const SERVICE: &str = "qBittorrent";

/// How many info-hashes go in one address: 41 characters each, under 4 KB together.
const NAMED_AT_ONCE: usize = 90;

pub struct QbtClient {
    /// `http://host:port`, no trailing slash.
    base: String,
    username: String,
    password: String,
    http: Arc<dyn Http>,
    sid: Mutex<Option<String>>,
    /// Set once the server said the password is wrong, so no later call
    /// walks into the ban.
    rejected: Mutex<bool>,
    /// Its major version, once read (`share`).
    major: Mutex<Option<u32>>,
}

impl QbtClient {
    /// `http://host:port`: which client this is.
    pub fn address(&self) -> &str {
        &self.base
    }

    pub fn new(base: &str, username: &str, password: &str, http: Arc<dyn Http>) -> QbtClient {
        QbtClient {
            base: base.trim_end_matches('/').to_string(),
            username: username.to_string(),
            password: password.to_string(),
            http,
            sid: Mutex::new(None),
            rejected: Mutex::new(false),
            major: Mutex::new(None),
        }
    }

    pub async fn version(&self) -> Result<String, CoreError> {
        let r = self.call("app/version", None).await?;
        let version = String::from_utf8_lossy(&r.body).trim().to_string();
        *recover(&self.major) = Some(major_of(&version));
        Ok(version)
    }

    pub async fn transfer(&self) -> Result<TransferRate, CoreError> {
        let r = self.call("transfer/info", None).await?;
        let v: Value = r.json()?;
        Ok(TransferRate {
            dl_speed: num(&v["dl_info_speed"]),
            up_speed: num(&v["up_info_speed"]),
            connection_status: v["connection_status"].as_str().unwrap_or("").to_string(),
            dht_nodes: num(&v["dht_nodes"]),
        })
    }

    pub async fn torrents(&self) -> Result<Vec<Torrent>, CoreError> {
        let r = self.call("torrents/info", None).await?;
        let v: Value = r.json()?;
        Ok(v.as_array()
            .map(|a| a.iter().map(torrent).collect())
            .unwrap_or_default())
    }

    /// The torrents with these info-hashes, and no others. Asked for in parts, since a proxy
    /// before the client refuses an address that is too long.
    pub async fn torrents_named(&self, hashes: &[String]) -> Result<Vec<Torrent>, CoreError> {
        let mut named = Vec::new();
        for part in hashes.chunks(NAMED_AT_ONCE) {
            let r = self
                .call(&format!("torrents/info?hashes={}", part.join("|")), None)
                .await?;
            let v: Value = r.json()?;
            named.extend(v.as_array().into_iter().flatten().map(torrent));
        }
        Ok(named)
    }

    /// The torrent's magnet link with every tracker it has (`magnet_uri`),
    /// as qBittorrent writes it. None when the client no longer has it, and
    /// for a private torrent: its trackers carry this person's passkey, and
    /// it has no other way to find peers.
    pub async fn magnet(&self, hash: &str) -> Result<Option<String>, CoreError> {
        Ok(match self.held(hash).await? {
            Held::Public { magnet, .. } => Some(magnet),
            Held::Absent | Held::Private => None,
        })
    }

    /// Whether the client holds the torrent, and its magnet when it is not a
    /// private one, in one read. qBittorrent 5 says `private` in the list; an
    /// older one says `is_private` in the torrent's properties.
    pub async fn held(&self, hash: &str) -> Result<Held, CoreError> {
        let r = self
            .call(&format!("torrents/info?hashes={hash}"), None)
            .await?;
        let v: Value = r.json()?;
        let Some(t) = v.as_array().and_then(|a| {
            a.iter()
                .find(|t| text(&t["hash"]).eq_ignore_ascii_case(hash))
        }) else {
            return Ok(Held::Absent);
        };
        let private = match t["private"].as_bool() {
            Some(p) => p,
            None => self.is_private(hash).await.unwrap_or(false),
        };
        let magnet = text(&t["magnet_uri"]);
        Ok(if private {
            Held::Private
        } else if magnet.starts_with("magnet:") {
            Held::Public {
                magnet,
                stopped: is_stopped(&text(&t["state"])),
            }
        } else {
            Held::Absent
        })
    }

    /// The torrent's `.torrent` bytes, as qBittorrent exports them (WebAPI 2.8.14,
    /// qBittorrent 4.5). None when the client no longer has it, or has no metadata
    /// for it yet.
    pub async fn export(&self, hash: &str) -> Result<Option<Vec<u8>>, CoreError> {
        match self
            .call(&format!("torrents/export?hash={hash}"), None)
            .await
        {
            Ok(r) => Ok(Some(r.body).filter(|b| b.first() == Some(&b'd'))),
            Err(CoreError::Service { code, .. }) if code == "http_404" || code == "http_409" => {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    /// Tells qBittorrent to connect the torrent to these peers (WebAPI 2.3).
    pub async fn add_peers(
        &self,
        hash: &str,
        peers: &[std::net::SocketAddr],
    ) -> Result<(), CoreError> {
        if peers.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = peers.iter().map(ToString::to_string).collect();
        let form = vec![
            ("hashes".to_string(), hash.to_string()),
            ("peers".to_string(), list.join("|")),
        ];
        self.call("torrents/addPeers", Some(form)).await.map(|_| ())
    }

    /// Whether qBittorrent's properties call the torrent private.
    async fn is_private(&self, hash: &str) -> Result<bool, CoreError> {
        let r = self
            .call(&format!("torrents/properties?hash={hash}"), None)
            .await?;
        let v: Value = r.json()?;
        Ok(v["is_private"].as_bool().unwrap_or(false))
    }

    /// The files inside one torrent, in qBittorrent's order.
    pub async fn files(&self, hash: &str) -> Result<Vec<TorrentFile>, CoreError> {
        let r = self
            .call(&format!("torrents/files?hash={hash}"), None)
            .await?;
        let v: Value = r.json()?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|f| TorrentFile {
                        name: text(&f["name"]),
                        size: num(&f["size"]),
                        progress: f["progress"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0),
                        priority: int(&f["priority"]),
                        episode: None,
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Where qBittorrent saves a torrent added without a path.
    pub async fn default_save_path(&self) -> Result<String, CoreError> {
        let r = self.call("app/defaultSavePath", None).await?;
        Ok(String::from_utf8_lossy(&r.body).trim().to_string())
    }

    // ---- Seeding (#2286)

    /// How a torrent or a rule is handed over, so that it seeds or does not.
    ///
    /// qBittorrent does what it is set to at a limit, and one set to remove torrents
    /// there would take a finished download away, its files too. Version 5 lets a
    /// torrent name what happens to it; an older client is only given a limit when it
    /// stops torrents at one, and is left to its own limits when it does anything else.
    pub async fn share(&self, seeds: bool) -> Result<Share, CoreError> {
        if seeds {
            let limits = self.limits().await?;
            return Ok(if limits.stops_at_once {
                Share::Always
            } else {
                Share::Client
            });
        }
        if self.major().await? >= 5 || self.limits().await?.stops {
            return Ok(Share::Never);
        }
        tracing::warn!("this qBittorrent removes a torrent at its share limit, so none is set");
        Ok(Share::Client)
    }

    async fn major(&self) -> Result<u32, CoreError> {
        if let Some(known) = *recover(&self.major) {
            return Ok(known);
        }
        self.version().await.map(|v| major_of(&v))
    }

    async fn limits(&self) -> Result<Limits, CoreError> {
        let v: Value = self.call("app/preferences", None).await?.json()?;
        let at_once = |on: &str, limit: &str| {
            v[on].as_bool() == Some(true) && v[limit].as_f64().is_some_and(|n| n == 0.0)
        };
        Ok(Limits {
            stops: v["max_ratio_act"].as_i64() == Some(0),
            stops_at_once: at_once("max_ratio_enabled", "max_ratio")
                || at_once("max_seeding_time_enabled", "max_seeding_time")
                || at_once(
                    "max_inactive_seeding_time_enabled",
                    "max_inactive_seeding_time",
                ),
        })
    }

    /// Has the client stop every torrent that is done and has no limit of its own, the
    /// ones it seeds now too. For Anibeam's own client: the person's keeps its settings.
    pub async fn seed_nothing(&self) -> Result<(), CoreError> {
        let prefs = serde_json::json!({
            "max_ratio_enabled": true,
            "max_ratio": 0,
            "max_ratio_act": 0,
        });
        let form = vec![("json".to_string(), prefs.to_string())];
        self.call("app/setPreferences", Some(form))
            .await
            .map(|_| ())
    }

    /// Seeds finished torrents, because the person asked for it, until they are stopped. The
    /// limit that stopped them goes first, and the client's own does not count either: one the
    /// torrent has passed would stop it again within seconds, or remove it.
    pub async fn seed(&self, hashes: &[String]) -> Result<(), CoreError> {
        self.set_share(hashes, Share::Always).await?;
        self.start(hashes).await
    }

    /// Sets how torrents already in the client share.
    pub async fn set_share(&self, hashes: &[String], share: Share) -> Result<(), CoreError> {
        let mut form = vec![("hashes".to_string(), hashes.join("|"))];
        form.extend(share.set_fields());
        self.call("torrents/setShareLimits", Some(form))
            .await
            .map(|_| ())
    }

    /// Adds magnet and http(s) links, saved into `save_path`. qBittorrent
    /// fetches a web link itself. Tags go as one comma-separated field, and
    /// none at all when there are none, so the client's own defaults apply.
    pub async fn add_urls(
        &self,
        urls: &[String],
        save_path: &str,
        tags: &[String],
        share: Share,
    ) -> Result<(), CoreError> {
        let mut form = vec![
            ("urls".to_string(), urls.join("\n")),
            ("savepath".to_string(), save_path.to_string()),
        ];
        form.extend(tags_field(tags));
        form.extend(share.add_fields());
        let r = self.call("torrents/add", Some(form)).await?;
        added_or_not(&r)
    }

    /// Uploads one .torrent file's bytes, saved into `save_path`: a URL
    /// only works for a link qBittorrent can fetch itself. A torrent it
    /// already has answers 409, which is no failure here.
    pub async fn add_file(
        &self,
        bytes: Vec<u8>,
        file_name: &str,
        save_path: &str,
        tags: &[String],
        share: Share,
    ) -> Result<(), CoreError> {
        let mut fields = vec![("savepath".to_string(), save_path.to_string())];
        fields.extend(tags_field(tags));
        fields.extend(share.add_fields());
        let file_name = if file_name.is_empty() {
            "file.torrent"
        } else {
            file_name
        };
        let body = Body::Multipart {
            fields,
            files: vec![FilePart {
                field: "torrents".to_string(),
                file_name: file_name.to_string(),
                content_type: "application/x-bittorrent".to_string(),
                bytes,
            }],
        };
        match self.call_with("torrents/add", Some(body)).await {
            Ok(r) => added_or_not(&r),
            Err(CoreError::Service { code, .. }) if code == "http_409" => Ok(()),
            Err(e) => Err(e),
        }
    }

    // ---- RSS: the engine that subscribes creates the feeds and rules; the
    // core reads them, and rewires one when the feed would come back empty
    // (see `downloads::rewire`)

    /// Every auto-download rule by name, as qBittorrent writes them.
    pub async fn rules(&self) -> Result<Value, CoreError> {
        self.call("rss/rules", None).await?.json()
    }

    /// Replaces the named rule with `def` whole.
    pub async fn set_rule(&self, name: &str, def: &Value) -> Result<(), CoreError> {
        let form = vec![
            ("ruleName".to_string(), name.to_string()),
            ("ruleDef".to_string(), def.to_string()),
        ];
        self.call("rss/setRule", Some(form)).await.map(|_| ())
    }

    /// Every feed as (path, url): the tree flattened, folders joined with
    /// qBittorrent's own `\`.
    pub async fn feeds(&self) -> Result<Vec<(String, String)>, CoreError> {
        let v: Value = self.call("rss/items", None).await?.json()?;
        let mut out = Vec::new();
        flatten_feeds(&v, "", &mut out);
        Ok(out)
    }

    /// Adds a feed at `path`. False when qBittorrent already has a feed at
    /// that path or with that URL (409), which is no failure here.
    pub async fn add_feed(&self, url: &str, path: &str) -> Result<bool, CoreError> {
        let form = vec![
            ("url".to_string(), url.to_string()),
            ("path".to_string(), path.to_string()),
        ];
        match self.call("rss/addFeed", Some(form)).await {
            Ok(_) => Ok(true),
            Err(CoreError::Service { code, .. }) if code == "http_409" => Ok(false),
            Err(e) => Err(e),
        }
    }

    pub async fn remove_item(&self, path: &str) -> Result<(), CoreError> {
        let form = vec![("path".to_string(), path.to_string())];
        self.call("rss/removeItem", Some(form)).await.map(|_| ())
    }

    /// Asks qBittorrent to read one feed now rather than at its next
    /// interval; `path` is the feed's path in its RSS tree.
    pub async fn refresh_feed(&self, path: &str) -> Result<(), CoreError> {
        let form = vec![("itemPath".to_string(), path.to_string())];
        self.call("rss/refreshItem", Some(form)).await.map(|_| ())
    }

    pub async fn remove_rule(&self, name: &str) -> Result<(), CoreError> {
        let form = vec![("ruleName".to_string(), name.to_string())];
        self.call("rss/removeRule", Some(form)).await.map(|_| ())
    }

    /// The titles of the articles in the rule's feeds that the rule accepts,
    /// as qBittorrent judges them now.
    pub async fn matching_articles(&self, rule: &str) -> Result<Vec<String>, CoreError> {
        let path = format!(
            "rss/matchingArticles?ruleName={}",
            anibeam_foundation::percent::encode(rule)
        );
        let v: Value = self.call(&path, None).await?.json()?;
        let mut out = Vec::new();
        if let Some(feeds) = v.as_object() {
            for titles in feeds.values() {
                for t in titles.as_array().into_iter().flatten() {
                    if let Some(t) = t.as_str() {
                        out.push(t.to_string());
                    }
                }
            }
        }
        Ok(out)
    }

    pub async fn stop(&self, hashes: &[String]) -> Result<(), CoreError> {
        self.either("torrents/stop", "torrents/pause", hashes).await
    }

    pub async fn start(&self, hashes: &[String]) -> Result<(), CoreError> {
        self.either("torrents/start", "torrents/resume", hashes)
            .await
    }

    /// Download in order on or off. qBittorrent only has a toggle, so the
    /// current setting is read first and the toggle pressed for the torrents
    /// that differ; asking for what is already so changes nothing.
    pub async fn set_sequential(&self, hashes: &[String], on: bool) -> Result<(), CoreError> {
        self.set_flag("torrents/toggleSequentialDownload", hashes, on, |t| {
            t.seq_dl
        })
        .await
    }

    /// First and last pieces first on or off, set the same way.
    pub async fn set_first_last(&self, hashes: &[String], on: bool) -> Result<(), CoreError> {
        self.set_flag("torrents/toggleFirstLastPiecePrio", hashes, on, |t| {
            t.f_l_piece_prio
        })
        .await
    }

    async fn set_flag(
        &self,
        toggle: &str,
        hashes: &[String],
        on: bool,
        current: fn(&Torrent) -> bool,
    ) -> Result<(), CoreError> {
        let known = self.torrents_named(hashes).await?;
        let differ: Vec<String> = known
            .iter()
            .filter(|t| current(t) != on)
            .map(|t| t.hash.clone())
            .collect();
        if differ.is_empty() {
            return Ok(());
        }
        let form = vec![("hashes".to_string(), differ.join("|"))];
        self.call(toggle, Some(form)).await.map(|_| ())
    }

    /// Sets the priority of files inside one torrent by index (0 skips them).
    pub async fn set_file_priority(
        &self,
        hash: &str,
        ids: &[usize],
        priority: i64,
    ) -> Result<(), CoreError> {
        if ids.is_empty() {
            return Ok(());
        }
        let ids: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
        let form = vec![
            ("hash".to_string(), hash.to_string()),
            ("id".to_string(), ids.join("|")),
            ("priority".to_string(), priority.to_string()),
        ];
        self.call("torrents/filePrio", Some(form)).await.map(|_| ())
    }

    /// Moves the torrents, and what they wrote, into `location`.
    pub async fn set_location(&self, hashes: &[String], location: &str) -> Result<(), CoreError> {
        let form = vec![
            ("hashes".to_string(), hashes.join("|")),
            ("location".to_string(), location.to_string()),
        ];
        self.call("torrents/setLocation", Some(form))
            .await
            .map(|_| ())
    }

    /// Has the client check the torrents' data against their hashes again.
    pub async fn recheck(&self, hashes: &[String]) -> Result<(), CoreError> {
        let form = vec![("hashes".to_string(), hashes.join("|"))];
        self.call("torrents/recheck", Some(form)).await.map(|_| ())
    }

    pub async fn delete(&self, hashes: &[String], files: bool) -> Result<(), CoreError> {
        let form = vec![
            ("hashes".to_string(), hashes.join("|")),
            ("deleteFiles".to_string(), files.to_string()),
        ];
        self.call("torrents/delete", Some(form)).await.map(|_| ())
    }

    /// The 5.x route, then the 4.x one when the server has no such path.
    async fn either(&self, new: &str, old: &str, hashes: &[String]) -> Result<(), CoreError> {
        let form = vec![("hashes".to_string(), hashes.join("|"))];
        match self.call(new, Some(form.clone())).await {
            Err(CoreError::Service { code, .. }) if code == "http_404" => {
                self.call(old, Some(form)).await.map(|_| ())
            }
            other => other.map(|_| ()),
        }
    }

    // The wire --------------------------------------------------------------

    /// One API call, logged in as needed. Reads first without a session:
    /// a WebUI that bypasses authentication for this address answers as
    /// it is, and only a 403 sends it to the login.
    async fn call(
        &self,
        path: &str,
        form: Option<Vec<(String, String)>>,
    ) -> Result<HttpResponse, CoreError> {
        self.call_with(path, form.map(Body::Form)).await
    }

    /// `call` with any body: a POST, or a GET without one.
    async fn call_with(&self, path: &str, body: Option<Body>) -> Result<HttpResponse, CoreError> {
        let first = self.send(path, body.clone()).await?;
        if first.status != 403 {
            return judge(&self.base, first);
        }
        self.login().await?;
        judge(&self.base, self.send(path, body).await?)
    }

    async fn send(&self, path: &str, body: Option<Body>) -> Result<HttpResponse, CoreError> {
        let mut headers = vec![("Referer".to_string(), format!("{}/", self.base))];
        if let Some(cookie) = recover(&self.sid).clone() {
            headers.push(("Cookie".to_string(), cookie));
        }
        let method = if body.is_some() {
            Method::Post
        } else {
            Method::Get
        };
        self.http
            .send(
                HttpRequest::new(method, format!("{}/api/v2/{path}", self.base))
                    .headers(headers)
                    .body(body),
            )
            .await
            .map_err(|e| {
                CoreError::service(
                    SERVICE,
                    "unreachable",
                    anibeam_contract::i18n::tr(
                        "core-downloads-qbt-no-answer",
                        &[
                            ("address", self.base.as_str().into()),
                            ("message", e.message.into()),
                        ],
                    ),
                )
            })
    }

    async fn login(&self) -> Result<(), CoreError> {
        if *recover(&self.rejected) {
            return Err(unauthorized(anibeam_contract::i18n::tr(
                "core-downloads-qbt-password-rejected",
                &[],
            )));
        }
        let form = vec![
            ("username".to_string(), self.username.clone()),
            ("password".to_string(), self.password.clone()),
        ];
        let r = self
            .http
            .send(
                HttpRequest::post(format!("{}/api/v2/auth/login", self.base))
                    .header("Referer", format!("{}/", self.base))
                    .body(Body::Form(form)),
            )
            .await
            .map_err(|e| {
                CoreError::service(
                    SERVICE,
                    "unreachable",
                    anibeam_contract::i18n::tr(
                        "core-downloads-qbt-no-answer",
                        &[
                            ("address", self.base.as_str().into()),
                            ("message", e.message.into()),
                        ],
                    ),
                )
            })?;
        if r.status == 403 {
            return Err(CoreError::service(
                SERVICE,
                "banned",
                anibeam_contract::i18n::tr("core-downloads-qbt-banned", &[]),
            ));
        }
        // 4.x answers a good login with `Ok.` and a bad one with `Fails.`, both 200;
        // 5.x answers a good one with 204 and nothing. Only a refusal is a rejection;
        // anything else, a proxy's 502 say, is worth another try on the next call.
        let text = String::from_utf8_lossy(&r.body).trim().to_string();
        if r.status == 401 || (r.is_success() && text == "Fails.") {
            *recover(&self.rejected) = true;
            return Err(unauthorized(anibeam_contract::i18n::tr(
                "core-downloads-qbt-login-rejected",
                &[],
            )));
        }
        if r.status >= 500 {
            return Err(CoreError::service(
                SERVICE,
                "unreachable",
                anibeam_contract::i18n::tr(
                    "core-downloads-qbt-login-failed",
                    &[
                        ("address", self.base.as_str().into()),
                        ("status", r.status.to_string().into()),
                    ],
                ),
            ));
        }
        if !r.is_success() {
            return judge(&self.base, r).map(|_| ());
        }
        // The cookie's own `name=value`, the first part before the attributes
        let sid = r
            .headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
            .find_map(|(_, v)| {
                let pair = v.split(';').next().unwrap_or("").trim();
                let (name, value) = pair.split_once('=')?;
                (name.to_ascii_uppercase().contains("SID") && !value.is_empty())
                    .then(|| pair.to_string())
            });
        match sid {
            Some(sid) => {
                *recover(&self.sid) = Some(sid);
                Ok(())
            }
            // Logged in without a cookie: an auth bypass answered the
            // login too. Nothing to carry; later calls go as they are.
            None if text.is_empty() || text == "Ok." => Ok(()),
            // Anything else with no cookie, a proxy's or a portal's page say,
            // is some other program answering, not a login qBittorrent took
            None => Err(CoreError::service(
                SERVICE,
                format!("http_{}", r.status),
                anibeam_contract::i18n::tr(
                    "core-downloads-qbt-not-web-ui",
                    &[
                        ("address", self.base.as_str().into()),
                        ("status", r.status.to_string().into()),
                    ],
                ),
            )),
        }
    }
}

/// What the client holds of one torrent (`QbtClient::held`).
#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    Absent,
    /// Held, and private: never handed on.
    Private,
    /// Held, with its magnet, and whether it is stopped: then it seeds to nobody.
    Public {
        magnet: String,
        stopped: bool,
    },
}

/// The 5 of "v5.2.4". 0 for one that does not say its number, which is then asked what it
/// does at a limit as an old one is.
fn major_of(version: &str) -> u32 {
    let digits: String = version
        .trim_start_matches(['v', 'V'])
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap_or(0)
}

/// What the client does with a torrent that reaches a share limit.
struct Limits {
    /// It stops it, rather than removing it.
    stops: bool,
    /// Its own limit is reached the moment a torrent is done.
    stops_at_once: bool,
}

/// Tags trimmed, blanks dropped and repeats dropped in order. qBittorrent
/// splits tags on commas itself, so a comma inside one becomes two here.
pub fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        for piece in tag.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() && !out.iter().any(|t| t == piece) {
                out.push(piece.to_string());
            }
        }
    }
    out
}

/// `torrents/add`'s tags field, absent when there are no tags.
fn tags_field(tags: &[String]) -> Option<(String, String)> {
    let clean = clean_tags(tags);
    (!clean.is_empty()).then(|| ("tags".to_string(), clean.join(",")))
}

/// Whether `torrents/add` took the torrents. 4.x answers `Ok.`; 5.x a
/// JSON count, where a pending add is one still landing, not a failure.
fn added_or_not(r: &HttpResponse) -> Result<(), CoreError> {
    let body = String::from_utf8_lossy(&r.body);
    let body = body.trim();
    if body == "Ok." {
        return Ok(());
    }
    let failed = |message: String| Err(CoreError::service(SERVICE, "add_failed", message));
    let Ok(v) = serde_json::from_str::<Value>(body) else {
        return failed(anibeam_contract::i18n::tr(
            "core-downloads-qbt-not-added",
            &[("said", format!("{body:?}").into())],
        ));
    };
    if !v.is_object() {
        return failed(anibeam_contract::i18n::tr(
            "core-downloads-qbt-not-added",
            &[("said", format!("{body:?}").into())],
        ));
    }
    match num(&v["failure_count"]) {
        0 => Ok(()),
        n => failed(anibeam_contract::i18n::tr(
            "core-downloads-qbt-some-not-added",
            &[("count", n.into()), ("said", format!("{body:?}").into())],
        )),
    }
}

fn unauthorized(message: String) -> CoreError {
    CoreError::service(SERVICE, "unauthorized", message)
}

fn flatten_feeds(v: &Value, prefix: &str, out: &mut Vec<(String, String)>) {
    let Some(map) = v.as_object() else { return };
    for (name, item) in map {
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}\\{name}")
        };
        match item.get("url").and_then(|u| u.as_str()) {
            Some(url) => out.push((path, url.to_string())),
            None => flatten_feeds(item, &path, out),
        }
    }
}

fn judge(base: &str, r: HttpResponse) -> Result<HttpResponse, CoreError> {
    if r.is_success() {
        return Ok(r);
    }
    let code = match r.status {
        401 | 403 => "unauthorized".to_string(),
        s => format!("http_{s}"),
    };
    // qBittorrent's API errors are a line of plain text. A page of HTML is
    // some other program on the port, and 8080 is a popular one; reading
    // that page out to the user helps nobody.
    let text = r.text();
    let text = text.trim();
    let message = if text.starts_with('<') {
        anibeam_contract::i18n::tr(
            "core-downloads-qbt-not-web-ui",
            &[
                ("address", base.into()),
                ("status", r.status.to_string().into()),
            ],
        )
    } else {
        let line: String = text
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(160)
            .collect();
        anibeam_contract::i18n::tr(
            "core-downloads-qbt-answered",
            &[
                ("status", r.status.to_string().into()),
                ("line", line.into()),
            ],
        )
    };
    Err(CoreError::service(SERVICE, code, message))
}

/// A count off qBittorrent's JSON: negative (its "unknown") and absent
/// both read as nought.
fn num(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_i64().map(|i| i.max(0) as u64))
        .or_else(|| v.as_f64().map(|f| f.max(0.0) as u64))
        .unwrap_or(0)
}

fn int(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .unwrap_or(0)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn torrent(v: &Value) -> Torrent {
    Torrent {
        hash: text(&v["hash"]),
        name: text(&v["name"]),
        state: text(&v["state"]),
        progress: v["progress"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0),
        size: num(&v["size"]),
        dlspeed: num(&v["dlspeed"]),
        upspeed: num(&v["upspeed"]),
        eta: int(&v["eta"]),
        num_seeds: num(&v["num_seeds"]),
        num_leechs: num(&v["num_leechs"]),
        ratio: v["ratio"].as_f64().unwrap_or(0.0).max(0.0),
        save_path: text(&v["save_path"]),
        content_path: text(&v["content_path"]),
        added_on: int(&v["added_on"]),
        completion_on: finished_on(int(&v["completion_on"]), int(&v["added_on"])),
        tags: text(&v["tags"]),
        category: text(&v["category"]),
        series_id: None,
        episode: None,
        batch: false,
        files: Vec::new(),
        seq_dl: v["seq_dl"].as_bool().unwrap_or(false),
        f_l_piece_prio: v["f_l_piece_prio"].as_bool().unwrap_or(false),
        tracker: tracker_host(&text(&v["tracker"])),
        group: String::new(),
        resolution: String::new(),
        provider: String::new(),
        roll: None,
    }
}

/// When a torrent finished, -1 for one that never has. Before 5.0 the client gives the clock's
/// distance from UTC for that, and before 4.2 the largest 32-bit number, so a time ahead of the
/// add is none.
fn finished_on(at: i64, added: i64) -> i64 {
    if at <= 0 || at < added || at == i64::from(u32::MAX) {
        -1
    } else {
        at
    }
}

/// `http://t.example:7777/announce` to `t.example`.
fn tracker_host(url: &str) -> String {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    // The HTTP client ends an http(s) host at a backslash too, as at a slash, so
    // `https://t.example\0123abcd\announce` is `t.example`, never its path and passkey
    // (#493). The host is kept as written, so a udp or non-ASCII one stays readable, and
    // lowercased, so one tracker shows under one name whatever its scheme.
    let ends: &[char] =
        if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
            &['/', '\\', '?', '#']
        } else {
            &['/', '?', '#']
        };
    let host = rest.split(ends).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host.split(':').next().unwrap_or(""),
    };
    host.to_ascii_lowercase()
}

/// A blank torrent for other modules' tests, this crate's and the room's
/// above it. Compiled in, since a crate's `cfg(test)` items are not there
/// for the tests of the crates above it; nothing else calls it.
#[doc(hidden)]
pub fn tests_torrent() -> Torrent {
    torrent(&Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_net::FakeHttp;
    use serde_json::json;

    fn client(http: &Arc<FakeHttp>) -> QbtClient {
        QbtClient::new("http://localhost:9090/", "me", "pw", http.clone())
    }

    #[tokio::test]
    async fn many_torrents_are_asked_for_in_parts() {
        let http = Arc::new(FakeHttp::new());
        let hashes: Vec<String> = (0..NAMED_AT_ONCE + 1)
            .map(|i| format!("{i:040x}"))
            .collect();
        let last = &hashes[NAMED_AT_ONCE];
        http.push_for(
            "torrents/info",
            200,
            json!([{ "hash": hashes[0] }]).to_string(),
        );
        http.push_for("torrents/info", 200, json!([{ "hash": last }]).to_string());
        let named = client(&http).torrents_named(&hashes).await.unwrap();
        assert_eq!(
            named.iter().map(|t| &t.hash).collect::<Vec<_>>(),
            [&hashes[0], last]
        );
        let sent = http.requests();
        assert_eq!(sent.len(), 2);
        assert!(sent.iter().all(|r| r.url.len() < 4096));
        assert!(sent[1].url.ends_with(&format!("hashes={last}")));

        assert!(client(&http).torrents_named(&[]).await.unwrap().is_empty());
        assert_eq!(http.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_403_logs_in_once_and_carries_the_cookie() {
        let http = Arc::new(FakeHttp::new());
        http.push_for("app/version", 403, "Forbidden");
        http.push_for_with_headers(
            "auth/login",
            200,
            "Ok.",
            vec![(
                "set-cookie".to_string(),
                "SID=abc123; HttpOnly; path=/".to_string(),
            )],
        );
        http.push_for("app/version", 200, "v5.2.4");
        let c = client(&http);
        assert_eq!(c.version().await.unwrap(), "v5.2.4");
        let sent = http.requests();
        assert_eq!(sent.len(), 3);
        assert!(
            matches!(&sent[1].body, Some(Body::Form(f)) if f[0] == ("username".to_string(), "me".to_string()))
        );
        assert!(
            sent[2]
                .headers
                .iter()
                .any(|(k, v)| k == "Cookie" && v == "SID=abc123")
        );
    }

    #[tokio::test]
    async fn a_5x_login_answers_204_with_only_the_cookie() {
        let http = Arc::new(FakeHttp::new());
        http.push_for("app/version", 403, "");
        http.push_for_with_headers(
            "auth/login",
            204,
            "",
            vec![(
                "set-cookie".to_string(),
                "QBT_SID_9090=9R//Ql; HttpOnly; SameSite=Lax; path=/".to_string(),
            )],
        );
        http.push_for("app/version", 200, "v5.2.4");
        assert_eq!(client(&http).version().await.unwrap(), "v5.2.4");
        assert!(
            http.requests()[2]
                .headers
                .iter()
                .any(|(k, v)| k == "Cookie" && v == "QBT_SID_9090=9R//Ql")
        );
    }

    #[tokio::test]
    async fn a_rejected_password_is_not_retried() {
        let http = Arc::new(FakeHttp::new());
        http.push_for("app/version", 403, "");
        http.push_for("auth/login", 200, "Fails.");
        let c = client(&http);
        let e = c.version().await.unwrap_err();
        assert!(matches!(&e, CoreError::Service { code, .. } if code == "unauthorized"));
        // The next call still tries without a session (a bypass could answer),
        // but a 403 must not reach the login again
        http.push_for("transfer/info", 403, "");
        let e2 = c.transfer().await.unwrap_err();
        assert!(matches!(&e2, CoreError::Service { code, .. } if code == "unauthorized"));
        assert_eq!(
            http.requests().len(),
            3,
            "version, login, transfer: no second login"
        );
    }

    #[tokio::test]
    async fn a_proxys_502_at_login_is_unreachable_and_the_next_call_logs_in() {
        let http = Arc::new(FakeHttp::new());
        http.push_for("app/version", 403, "");
        http.push_for("auth/login", 502, "Bad Gateway");
        let c = client(&http);
        let e = c.version().await.unwrap_err();
        assert!(matches!(&e, CoreError::Service { code, .. } if code == "unreachable"));
        http.push_for("app/version", 403, "");
        http.push_for("auth/login", 200, "Ok.");
        http.push_for("app/version", 200, "v5.2.4");
        assert_eq!(c.version().await.unwrap(), "v5.2.4");
    }

    #[tokio::test]
    async fn stop_falls_back_to_pause_on_a_4x_server() {
        let http = Arc::new(FakeHttp::new());
        http.push_for("torrents/stop", 404, "Not Found");
        http.push_for("torrents/pause", 200, "");
        client(&http)
            .stop(&["h1".into(), "h2".into()])
            .await
            .unwrap();
        let sent = http.requests();
        assert!(sent[1].url.ends_with("torrents/pause"));
        assert!(matches!(&sent[1].body, Some(Body::Form(f)) if f[0].1 == "h1|h2"));
    }

    #[test]
    fn a_torrent_that_never_finished_has_no_finish_time_on_any_version() {
        let at = |done: i64| {
            torrent(&serde_json::json!({"added_on": 1_700_000_000, "completion_on": done}))
                .completion_on
        };
        // 5.0, east and west of UTC before it, and 4.1
        for never in [-1, -7200, 0, 21600, 4_294_967_295] {
            assert_eq!(at(never), -1, "{never}");
        }
        assert_eq!(at(1_700_000_600), 1_700_000_600);
    }

    /// The HTTP client reads a backslash in an http(s) URL as a slash, so the tracker is
    /// the host it would announce to, never its path and passkey (#493).
    #[test]
    fn a_tracker_written_with_backslashes_is_its_host() {
        assert_eq!(
            tracker_host("https://t.example\\0123abcd\\announce"),
            "t.example"
        );
        assert_eq!(
            tracker_host("http://user:pw@T.example:7777\\announce?passkey=x"),
            "t.example"
        );
        // A udp tracker reads backslashes as written, and keeps a readable host; one
        // tracker is one name whatever its scheme.
        assert_eq!(tracker_host("udp://трекер.рф:80/announce"), "трекер.рф");
        assert_eq!(tracker_host("udp://T.Example:80/announce"), "t.example");
    }

    #[tokio::test]
    async fn sequential_presses_the_toggle_only_for_torrents_that_differ() {
        let http = Arc::new(FakeHttp::new());
        http.push_for(
            "torrents/info",
            200,
            json!([{"hash": "aa", "seq_dl": true}, {"hash": "bb", "seq_dl": false}]).to_string(),
        );
        http.push_for("torrents/toggleSequentialDownload", 200, "");
        client(&http)
            .set_sequential(&["aa".into(), "bb".into()], true)
            .await
            .unwrap();
        let sent = http.requests();
        assert_eq!(sent.len(), 2);
        assert!(sent[0].url.ends_with("torrents/info?hashes=aa|bb"));
        assert!(sent[1].url.ends_with("torrents/toggleSequentialDownload"));
        assert!(matches!(&sent[1].body, Some(Body::Form(f)) if f[0].1 == "bb"));
    }

    #[tokio::test]
    async fn feeds_flatten_folders_and_a_taken_url_is_no_failure() {
        let http = FakeHttp::new();
        let client = client(&http);
        http.push(
            200,
            json!({"Frieren": {"uid": "a", "url": "https://tracker.example/?q=f"},
                   "TV": {"Avatar": {"uid": "b", "url": "http://127.0.0.1:9117/x"}}})
            .to_string(),
        );
        let mut feeds = client.feeds().await.unwrap();
        feeds.sort();
        assert_eq!(
            feeds,
            vec![
                (
                    "Frieren".to_string(),
                    "https://tracker.example/?q=f".to_string()
                ),
                (
                    "TV\\Avatar".to_string(),
                    "http://127.0.0.1:9117/x".to_string()
                ),
            ]
        );
        http.push(409, "Conflict");
        assert!(
            !client
                .add_feed("https://tracker.example/?q=f", "Frieren")
                .await
                .unwrap()
        );
        http.push(200, "");
        assert!(
            client
                .add_feed("https://tracker.example/?q=g", "G")
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn add_urls_sends_the_links_a_line_each_with_the_folder_and_tags() {
        let http = Arc::new(FakeHttp::new());
        http.push_for("torrents/add", 200, "Ok.");
        let links = vec![
            "magnet:?xt=urn:btih:aa".to_string(),
            "https://dl.example/b.torrent".to_string(),
        ];
        client(&http)
            .add_urls(
                &links,
                "/srv/TV/Show",
                &[" TV, New ".into(), "TV".into()],
                Share::Client,
            )
            .await
            .unwrap();
        let sent = http.requests();
        assert!(sent[0].url.ends_with("api/v2/torrents/add"));
        assert_eq!(
            sent[0].body,
            Some(Body::Form(vec![
                (
                    "urls".to_string(),
                    "magnet:?xt=urn:btih:aa\nhttps://dl.example/b.torrent".to_string()
                ),
                ("savepath".to_string(), "/srv/TV/Show".to_string()),
                ("tags".to_string(), "TV,New".to_string()),
            ]))
        );
        // No tags, no tags field: qBittorrent's own defaults apply
        http.push_for("torrents/add", 200, "Ok.");
        client(&http)
            .add_urls(&links[..1], "/srv/TV/Show", &[" ".into()], Share::Client)
            .await
            .unwrap();
        assert!(matches!(&http.requests()[1].body, Some(Body::Form(f)) if f.len() == 2));
    }

    #[tokio::test]
    async fn an_add_is_judged_by_its_answer() {
        let http = Arc::new(FakeHttp::new());
        let c = client(&http);
        let links = vec!["magnet:?xt=urn:btih:aa".to_string()];
        // 5.x counts; a pending add is still landing, not a failure
        http.push_for(
            "torrents/add",
            200,
            json!({"success_count": 0, "pending_count": 1, "failure_count": 0}).to_string(),
        );
        c.add_urls(&links, "/x", &[], Share::Client).await.unwrap();
        http.push_for(
            "torrents/add",
            200,
            json!({"success_count": 0, "failure_count": 1}).to_string(),
        );
        let e = c
            .add_urls(&links, "/x", &[], Share::Client)
            .await
            .unwrap_err();
        assert!(
            matches!(&e, CoreError::Service { code, .. } if code == "add_failed"),
            "{e:?}"
        );
        http.push_for("torrents/add", 200, "Fails.");
        let e = c
            .add_urls(&links, "/x", &[], Share::Client)
            .await
            .unwrap_err();
        assert!(
            matches!(&e, CoreError::Service { code, .. } if code == "add_failed"),
            "{e:?}"
        );
    }
    #[tokio::test]
    async fn a_torrent_stops_when_it_is_done_unless_the_client_would_remove_it() {
        let share = async |version: &str, prefs: Value, seeds: bool| {
            let http = Arc::new(FakeHttp::new());
            http.push_for("app/version", 200, version);
            http.push_for("app/preferences", 200, prefs.to_string());
            client(&http).share(seeds).await.unwrap()
        };
        // 0 pauses, 1 removes the torrent, 3 its files too
        let at_limit = |act: i64| json!({"max_ratio_act": act, "max_ratio_enabled": false});
        for (version, act, want) in [
            ("v5.2.4", 3, Share::Never),
            ("v5.0.0", 1, Share::Never),
            ("v4.6.7", 0, Share::Never),
            ("v4.6.7", 1, Share::Client),
            ("v4.6.7", 3, Share::Client),
            ("nightly", 3, Share::Client),
        ] {
            assert_eq!(
                share(version, at_limit(act), false).await,
                want,
                "{version} {act}"
            );
        }
        // Asked once, and never taken from another answer that came in before it
        let http = Arc::new(FakeHttp::new());
        http.push_for("app/defaultSavePath", 200, "/srv/TV");
        http.push_for("app/version", 200, "v5.2.4");
        let c = client(&http);
        c.default_save_path().await.unwrap();
        for _ in 0..2 {
            assert_eq!(c.share(false).await.unwrap(), Share::Never);
        }
        assert_eq!(http.requests().len(), 2);
        // Turned on, it seeds as the client is set, unless that is not at all
        assert_eq!(share("v5.2.4", at_limit(0), true).await, Share::Client);
        let none = json!({"max_ratio_act": 0, "max_ratio_enabled": true, "max_ratio": 0});
        assert_eq!(share("v5.2.4", none, true).await, Share::Always);
        let some = json!({"max_ratio_act": 0, "max_ratio_enabled": true, "max_ratio": 1.5});
        assert_eq!(share("v5.2.4", some, true).await, Share::Client);
    }

    #[tokio::test]
    async fn a_torrent_in_the_client_says_whether_it_is_stopped() {
        let http = Arc::new(FakeHttp::new());
        let c = client(&http);
        for (state, want) in [
            ("stoppedUP", true),
            ("pausedUP", true),
            ("stalledUP", false),
        ] {
            http.push_for(
                "torrents/info",
                200,
                json!([{"hash": "aa", "state": state, "private": false,
                        "magnet_uri": "magnet:?xt=urn:btih:aa"}])
                .to_string(),
            );
            http.push_for("torrents/properties", 200, "{}");
            let held = c.held("aa").await.unwrap();
            assert!(
                matches!(held, Held::Public { stopped, .. } if stopped == want),
                "{state}: {held:?}"
            );
        }
    }
}
