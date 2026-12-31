//! The engine on the torrent client (#119): subscribing, adding torrents,
//! listing and removing subscriptions, written to qBittorrent directly. Each
//! step follows the anirss port it came from, so a rule the retired anirss
//! engine wrote lists, updates and goes away the same here (#1418).
//!
//! One difference is deliberate: files a removal takes go to the trash
//! (`trash`), never deleted for good. A client on another machine keeps its
//! files out of the trash's reach, so there its own delete takes them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::Downloads;
use crate::seeding::Share;
use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_foundation::store::settings::{self as kv, EXCLUSIONS_OWED};
use anibeam_releases::Endpoint;
use anibeam_releases::kinds::FILTERED_RSS;
use anibeam_releases::native::Native;
use anibeam_releases::stats;

use super::paths::{self, SavePaths};
use super::qbt::{self, QbtClient};
use super::rewire;
use super::settings;
use anibeam_library::trash;

/// How `CoreError::Service` names a refusal that is the engine's own,
/// not the torrent client's.
const SERVICE: &str = "Anibeam";

/// The folder a download with no name and no show to name it after goes
/// into (anirss's fallback name).
const FALLBACK_NAME: &str = "anirss";

/// How long fetching the .torrent files before an add may take in all. anirss 0.7.1
/// `api.py` `FETCH_DEADLINE_S`.
const FETCH_DEADLINE: Duration = Duration::from_secs(20);

/// A web link with what a URL may not carry raw percent-encoded: a source's
/// torrent links come with spaces and square brackets in the file name, and
/// qBittorrent refuses them as they are. A magnet link, and anything already
/// encoded, passes unchanged.
pub fn url_safe(link: &str) -> String {
    if !(link.starts_with("http://") || link.starts_with("https://")) {
        return link.to_string();
    }
    let mut out = String::with_capacity(link.len());
    for c in link.chars() {
        match c {
            ' ' | '"' | '<' | '>' | '`' | '{' | '}' | '|' | '\\' | '^' | '[' | ']' => {
                out.push_str(&format!("%{:02X}", c as u32))
            }
            c if !c.is_ascii() || c.is_ascii_control() => {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
            c => out.push(c),
        }
    }
    out
}

fn not_found(message: String) -> CoreError {
    CoreError::service(SERVICE, "not_found", message)
}

// Subscribing ------------------------------------------------------------------

/// A feed and an auto-download rule saving into `save_base/<name>`
/// (anirss `subscribe`), or into `save_path` when given: the folder of a
/// show already in the library. The name defaults to the show's, from the
/// first release; the same show from another endpoint gains ` @endpoint`.
pub(super) async fn subscribe(
    downloads: &Downloads,
    native: &Native,
    query: &str,
    endpoint: &str,
    items: &[Release],
    name: Option<&str>,
    save_path: Option<&str>,
) -> Result<Subscribed, CoreError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(CoreError::invalid(
            "query",
            anibeam_contract::i18n::tr("core-downloads-native-empty-query", &[]),
        ));
    }
    if items.is_empty() {
        return Err(not_found(anibeam_contract::i18n::tr(
            "core-downloads-native-no-results",
            &[("query", format!("{query:?}").into())],
        )));
    }
    let name = paths::name_for(name, items, query)?;
    let spec = native.preview(query, endpoint, items).await?;
    let qbt = super::qbt_client(downloads).await?;
    let saving = paths::resolve(&downloads.services, &qbt).await?;
    // Naming is check-then-act: one subscription at a time
    let _one = downloads.rules.lock().await;
    let name = unique_name(&qbt, &name, &spec).await?;
    let save_path = match save_path {
        Some(p) => p.to_string(),
        None => paths::join(saving.for_shows()?, &name),
    };
    let tags = qbt::clean_tags(&saving.tags);
    let share = qbt.share(seeds(&downloads.services, endpoint)).await?;
    if !qbt.add_feed(&spec.feed_url, &name).await?
        && !qbt
            .feeds()
            .await?
            .iter()
            .any(|(_, url)| *url == spec.feed_url)
    {
        // A feed already sits at that path with another address
        return Err(CoreError::invalid(
            "name",
            anibeam_contract::i18n::tr(
                "core-downloads-native-feed-taken",
                &[("name", format!("{name:?}").into())],
            ),
        ));
    }
    qbt.set_rule(&name, &rule_def(&spec, &save_path, &tags, share))
        .await?;
    Ok(Subscribed {
        name,
        feed_url: spec.feed_url,
        save_path,
        must_contain: spec.must_contain,
        must_not_contain: spec.must_not_contain,
        tags,
        pending: false,
    })
}

/// `name`, or `name @endpoint` when a rule of that name reads another feed
/// (anirss `_unique_rule_name`), then `name @endpoint 2` and on while that
/// one is taken too. Subscribing the same feed again keeps the name and
/// overwrites the rule. A read that fails is an error, so no rule is
/// overwritten blind.
async fn unique_name(
    qbt: &QbtClient,
    name: &str,
    spec: &SubscriptionSpec,
) -> Result<String, CoreError> {
    let rules = qbt.rules().await?;
    let free = |candidate: &str| match rules.get(candidate) {
        None => true,
        Some(rule) => rule["affectedFeeds"]
            .as_array()
            .is_some_and(|f| f.iter().any(|u| u.as_str() == Some(&spec.feed_url))),
    };
    if free(name) || spec.endpoint_name.is_empty() {
        return Ok(name.to_string());
    }
    let suffixed = format!("{name} @{}", spec.endpoint_name);
    if free(&suffixed) {
        return Ok(suffixed);
    }
    Ok((2..)
        .map(|n| format!("{suffixed} {n}"))
        .find(|c| free(c))
        .expect("an unbounded range finds a free name"))
}

/// The rule as anirss writes it, and how its torrents share (`seeding`).
/// qBittorrent 4.6 learned tags and limits through `torrentParams`, which then
/// overrides the flat keys whole, so the save path is said again inside it;
/// older builds ignore the block. The excluded words are escaped, since the client
/// reads them as wildcards (#1341).
pub(super) fn rule_def(
    spec: &SubscriptionSpec,
    save_path: &str,
    tags: &[String],
    share: Share,
) -> Value {
    let mut rule = json!({
        "enabled": true,
        "mustContain": spec.must_contain,
        "mustNotContain": rewire::escaped(&spec.must_not_contain),
        "useRegex": false,
        "episodeFilter": "",
        "smartFilter": false,
        "previouslyMatchedEpisodes": [],
        "affectedFeeds": [spec.feed_url],
        "ignoreDays": 0,
        "lastMatch": "",
        "addPaused": null,
        "assignedCategory": "",
        "savePath": save_path,
    });
    if !tags.is_empty() || share != Share::Client {
        let mut params = serde_json::Map::new();
        params.insert("save_path".to_string(), json!(save_path));
        params.insert("use_auto_tmm".to_string(), json!(false));
        if !tags.is_empty() {
            params.insert("tags".to_string(), json!(tags));
        }
        if share != Share::Client {
            share.write_params(&mut params);
        }
        rule["torrentParams"] = Value::Object(params);
    }
    rule
}

/// Whether the person turned seeding on for the source `endpoint`. A pasted link has none.
pub(super) fn seeds(services: &Services, endpoint: &str) -> bool {
    !endpoint.is_empty() && anibeam_releases::repos::seeding(services).contains(endpoint)
}

// Adding torrents ----------------------------------------------------------------

/// The releases into `save_base/<name>`, or straight into `save_path` when
/// given: the folder of a show already in the library (anirss
/// `download_items`). `provider` is the source they were found on.
pub(super) async fn download(
    downloads: &Downloads,
    items: &[Release],
    name: Option<&str>,
    save_path: Option<&str>,
    provider: &str,
) -> Result<AddedTorrents, CoreError> {
    if items.is_empty() {
        return Err(CoreError::invalid(
            "items",
            anibeam_contract::i18n::tr("core-downloads-native-no-items", &[]),
        ));
    }
    let name = paths::name_for(name, items, FALLBACK_NAME)?;
    let links = checked_links(items.iter().map(|i| i.link.as_str()))?;
    let qbt = super::qbt_client(downloads).await?;
    let saving = paths::resolve(&downloads.services, &qbt).await?;
    let save_path = match save_path {
        Some(p) => p.to_string(),
        None => paths::join(saving.for_shows()?, &name),
    };
    add_links(
        &downloads.services,
        &qbt,
        &links,
        &save_path,
        &saving,
        provider,
    )
    .await
}

/// One torrent straight into the films' folder, with no folder of its own
/// (anirss `movie`).
pub(super) async fn movie(
    downloads: &Downloads,
    link: &str,
    provider: &str,
) -> Result<AddedTorrents, CoreError> {
    let links = checked_links([link])?;
    let qbt = super::qbt_client(downloads).await?;
    let saving = paths::resolve(&downloads.services, &qbt).await?;
    add_links(
        &downloads.services,
        &qbt,
        &links,
        saving.for_films()?,
        &saving,
        provider,
    )
    .await
}

/// The upload's file name: the link's last path segment, decoded.
fn link_file_name(link: &str) -> String {
    let path = link.split(['?', '#']).next().unwrap_or("");
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let last = match path.split_once('/') {
        Some((_, p)) => p.rsplit('/').next().unwrap_or(""),
        None => "",
    };
    // A path's `+` is a plus, not a form's space
    let name = anibeam_foundation::percent::decode(&last.replace('+', "%2B"));
    if name.is_empty() {
        "file.torrent".to_string()
    } else {
        name
    }
}

fn hex(hash: &stats::Hash) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// The links as qBittorrent should get them (anirss `_check_links`): a
/// magnet or an http(s) URL, a web link percent-encoded where it must be,
/// and nothing with whitespace left in it, since the links go
/// newline-separated and one could smuggle in another.
fn checked_links<'a>(links: impl IntoIterator<Item = &'a str>) -> Result<Vec<String>, CoreError> {
    let mut out = Vec::new();
    for link in links {
        let fits = ["magnet:", "http://", "https://"]
            .iter()
            .any(|s| link.starts_with(s))
            && !link.chars().any(|c| c.is_control());
        let safe = url_safe(link);
        if !fits || safe.chars().any(char::is_whitespace) {
            return Err(CoreError::invalid(
                "links",
                anibeam_contract::i18n::tr(
                    "core-downloads-native-bad-link",
                    &[("link", format!("{link:?}").into())],
                ),
            ));
        }
        out.push(safe);
    }
    if out.is_empty() {
        return Err(CoreError::invalid(
            "links",
            anibeam_contract::i18n::tr("core-downloads-native-no-links", &[]),
        ));
    }
    Ok(out)
}

/// Hands the links to qBittorrent (anirss `_add_links` and `add_links`).
/// qBittorrent fetches every web link at once, and a host that caps its
/// concurrent streams refuses the rest, so the .torrent files are fetched
/// here first and uploaded; a link that could not be fetched still goes as
/// a URL. One qBittorrent already has is not uploaded again. The hashes
/// are the ones known up front: an uploaded file's and a magnet's.
async fn add_links(
    services: &Services,
    qbt: &QbtClient,
    links: &[String],
    save_path: &str,
    saving: &SavePaths,
    provider: &str,
) -> Result<AddedTorrents, CoreError> {
    let share = qbt.share(seeds(services, provider)).await?;
    let web: Vec<String> = links
        .iter()
        .filter(|l| l.starts_with("http://") || l.starts_with("https://"))
        .cloned()
        .collect();
    let mut fetched = if web.is_empty() {
        HashMap::new()
    } else {
        stats::fetch_torrents(services.http.as_ref(), &web, FETCH_DEADLINE).await
    };
    let file_hashes: HashMap<String, String> = fetched
        .iter()
        .filter_map(|(link, bytes)| Some((link.clone(), hex(&stats::info_hash(bytes).ok()?))))
        .collect();
    let mut have: HashSet<String> = HashSet::new();
    if !file_hashes.is_empty() {
        let wanted: Vec<String> = file_hashes.values().cloned().collect();
        have = qbt
            .torrents_named(&wanted)
            .await?
            .into_iter()
            .map(|t| t.hash.to_ascii_lowercase())
            .collect();
    }
    let mut urls = Vec::new();
    for link in links {
        match file_hashes.get(link) {
            None => urls.push(link.clone()),
            Some(hash) if !have.contains(hash) => {
                let bytes = fetched.remove(link).unwrap_or_default();
                qbt.add_file(bytes, &link_file_name(link), save_path, &saving.tags, share)
                    .await?;
                have.insert(hash.clone());
            }
            Some(_) => {}
        }
    }
    if !urls.is_empty() {
        qbt.add_urls(&urls, save_path, &saving.tags, share).await?;
    }
    let hashes = links
        .iter()
        .filter_map(|l| {
            file_hashes
                .get(l)
                .cloned()
                .or_else(|| anibeam_foundation::magnet::hash(l))
        })
        .collect();
    Ok(AddedTorrents {
        count: links.len() as u64,
        save_path: save_path.to_string(),
        tags: qbt::clean_tags(&saving.tags),
        hashes,
        pending: false,
    })
}

// Listing ------------------------------------------------------------------------

/// Every rule qBittorrent holds, whoever wrote it, by name with case
/// ignored, each with the torrents saving into its folder and the files in
/// it (anirss `list_subscriptions`). Files are counted only when the client
/// saves on this machine; a path on another is someone else's folder.
pub(super) async fn subscriptions(
    downloads: &Downloads,
) -> Result<Vec<SubscriptionRule>, CoreError> {
    let qbt = super::qbt_client(downloads).await?;
    let rules = qbt.rules().await?;
    if let Err(e) = mend_old_rules(downloads, &qbt, &rules).await {
        tracing::warn!("old exclusions not escaped: {e}");
    }
    listed(downloads, &qbt, rules).await
}

/// [`subscriptions`] on a client already in hand, which nothing here starts or changes.
pub(super) async fn subscriptions_on(
    downloads: &Downloads,
    qbt: &QbtClient,
) -> Result<Vec<SubscriptionRule>, CoreError> {
    let rules = qbt.rules().await?;
    listed(downloads, qbt, rules).await
}

/// `rules`, all the client holds, as the app lists them.
async fn listed(
    downloads: &Downloads,
    qbt: &QbtClient,
    rules: Value,
) -> Result<Vec<SubscriptionRule>, CoreError> {
    let rules: Vec<(String, Value)> = rules
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let mut counts: HashMap<String, u64> = HashMap::new();
    for t in qbt.torrents().await? {
        *counts.entry(paths::norm(&t.save_path)).or_default() += 1;
    }
    let here = files_here(&downloads.services)?;
    let mut out: Vec<SubscriptionRule> = rules
        .iter()
        .map(|(name, rule)| {
            let feed_url = first_feed(rule);
            let save_path = rule_save_path(rule).unwrap_or("").to_string();
            SubscriptionRule {
                name: name.clone(),
                query: crate::query::decode_search_query(&feed_url).unwrap_or_default(),
                feed_url,
                torrent_count: counts.get(&paths::norm(&save_path)).copied().unwrap_or(0),
                file_count: 0,
                rule_enabled: rule["enabled"].as_bool().unwrap_or(true),
                save_path,
                show: None,
                followable: true,
            }
        })
        .collect();
    out.sort_by_key(|r| r.name.to_lowercase());
    if here {
        let folders: Vec<String> = out.iter().map(|r| r.save_path.clone()).collect();
        let found: Vec<u64> = blocking(move || {
            folders
                .iter()
                .map(|f| walk(Path::new(f)).0)
                .collect::<Vec<u64>>()
        })
        .await?;
        for (r, n) in out.iter_mut().zip(found) {
            r.file_count = n;
        }
    }
    Ok(out)
}

/// Escapes the bracketed exclusions of the subscriptions written before #1341, which kept a
/// rule from ever taking a release. `rules` is what the client holds. Only a rule on a feed
/// of an installed endpoint is changed: in one made by hand, `[0-9]` may be meant.
///
/// The first look at a client settles which words are old. Those in a rule on no known
/// endpoint's feed, one not installed yet or without its credentials among them, are kept and
/// tried again; every other word is left alone from then on, so a set written later stays.
/// What was settled is kept in this data folder: another one on the same client looks anew.
/// A core on a copy of the library leaves the real client's rules as they are.
async fn mend_old_rules(
    downloads: &Downloads,
    qbt: &QbtClient,
    rules: &Value,
) -> Result<(), CoreError> {
    if !downloads.unattended_allowed() {
        return Ok(());
    }
    let services = &downloads.services;
    // However its address is written, `localhost` or `127.0.0.1`, it is one client. Not the
    // saved client's id: that one can be pointed at another server, whose rules are its own.
    let client = settings::address_key(qbt.address());
    let owed: BTreeMap<String, OldWords> = services
        .store
        .read(|c| kv::get_or_default(c, EXCLUSIONS_OWED))?;
    let owed = owed.get(&client);
    if owed.is_some_and(OldWords::is_empty) {
        return Ok(());
    }
    let old: OldWords = rules
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, def)| {
            let mut words = rewire::bare_sets(def);
            if let Some(owed) = owed {
                let owed = owed.get(name)?;
                words.retain(|w| owed.contains(w));
            }
            (!words.is_empty()).then(|| (name.clone(), words))
        })
        .collect();
    // Before any rule is written, so a run cut short still knows what was old
    if owed != Some(&old) {
        keep_owed(services, &client, old.clone())?;
    }
    if old.is_empty() {
        return Ok(());
    }
    let owner = services.clone();
    let endpoints: Vec<Endpoint> = blocking(move || anibeam_releases::repos::fillers(&owner))
        .await?
        .into_iter()
        .map(|r| r.endpoint)
        .collect();
    if old
        .keys()
        .all(|name| excluded_by_us(&endpoints, &rules[name.as_str()]).is_none())
    {
        return Ok(());
    }
    let _one = downloads.rules.lock().await;
    // Read again under the lock: a subscribe or a removal may have come between
    let now = qbt.rules().await?;
    let mut unplaced = OldWords::new();
    for (name, words) in old {
        let Some(def) = now.get(name.as_str()) else {
            continue;
        };
        let Some(mended) = rewire::mended(def, &words) else {
            continue;
        };
        match excluded_by_us(&endpoints, def) {
            Some(true) => {
                qbt.set_rule(&name, &mended).await?;
                tracing::info!("escaped the exclusions of the subscription {name}");
            }
            Some(false) => {}
            None => {
                unplaced.insert(name, words);
            }
        }
    }
    keep_owed(services, &client, unplaced)
}

/// Whether the core wrote the exclusions in `rule`. A filtered-rss endpoint takes them in its
/// address, so there any in the rule are someone's own, unless Repair moved them out of the
/// search. None when no endpoint made the rule's feed.
fn excluded_by_us(endpoints: &[Endpoint], rule: &Value) -> Option<bool> {
    let feed = first_feed(rule);
    let mut made = endpoints.iter().filter(|e| e.made_feed(&feed)).peekable();
    made.peek()?;
    Some(made.any(|e| e.kind != FILTERED_RSS) || rewire::repaired(rule, &feed))
}

/// Words a rule leaves out, still to be escaped, by the rule's name.
type OldWords = BTreeMap<String, Vec<String>>;

/// Notes what is still to be escaped in the rules of `client`.
fn keep_owed(services: &Services, client: &str, words: OldWords) -> Result<(), CoreError> {
    let client = client.to_string();
    services.store.write(move |c| {
        let mut owed: BTreeMap<String, OldWords> = kv::get_or_default(c, EXCLUSIONS_OWED)?;
        owed.insert(client, words);
        kv::set(c, EXCLUSIONS_OWED, &owed)
    })
}

fn first_feed(rule: &Value) -> String {
    rule["affectedFeeds"][0].as_str().unwrap_or("").to_string()
}

/// Where a rule saves. qBittorrent 4.6 and later read `torrentParams`
/// over the flat keys, and a rule made in its own window may keep the
/// folder only there.
pub(crate) fn rule_save_path(rule: &Value) -> Option<&str> {
    [&rule["torrentParams"]["save_path"], &rule["savePath"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|p| !p.is_empty())
}

// Removing ------------------------------------------------------------------------

/// What removing one subscription touches (anirss `RemovePlan`).
struct Plan {
    name: String,
    feed_url: String,
    feed_path: Option<String>,
    save_path: String,
    torrents: Vec<Torrent>,
    size_bytes: u64,
}

/// Removes the subscriptions (feed and rule), with their torrents and the
/// files in their folders when asked (anirss `remove`). Every name is
/// checked before anything changes, so a typo cannot half-remove a list;
/// with `dry_run` the plan comes back and nothing changes, the same
/// function deciding both so they cannot disagree. Files are only taken
/// from strictly inside the save folders.
pub(super) async fn remove(
    downloads: &Downloads,
    names: &[String],
    torrents: bool,
    files: bool,
    dry_run: bool,
) -> Result<Vec<RemovePlan>, CoreError> {
    let mut unique: Vec<String> = Vec::new();
    for n in names {
        if !unique.contains(n) {
            unique.push(n.clone());
        }
    }
    if unique.is_empty() {
        return Err(CoreError::invalid(
            "names",
            anibeam_contract::i18n::tr("core-downloads-native-no-names", &[]),
        ));
    }
    let here = files_here(&downloads.services)?;
    if files && !torrents && !here {
        return Err(CoreError::invalid(
            "files",
            anibeam_contract::i18n::tr("core-downloads-native-files-elsewhere", &[]),
        ));
    }
    let qbt = super::qbt_client(downloads).await?;
    let saving = paths::resolve(&downloads.services, &qbt).await?;
    let _one = downloads.rules.lock().await;
    let plans = plan(&qbt, &unique, torrents, files, here, &saving.save_base).await?;
    if files {
        // With the drive out nothing would reach the trash, and the files would come back
        // with it
        if here {
            for p in &plans {
                if let Some(path) = paths::drive_away(&downloads.services, &p.save_path)? {
                    return Err(CoreError::Unavailable { path });
                }
            }
        }
        let s = settings::read(&downloads.services)?;
        let default = match s.torrent_mode {
            TorrentMode::Managed => qbt.default_save_path().await.ok(),
            _ => None,
        };
        confined(&downloads.services, &plans, &saving, default, here)?;
    }
    if !dry_run {
        execute(&qbt, &plans, torrents, files, here).await?;
        if torrents && files && !here {
            let gone = plans.iter().flat_map(|p| &p.torrents);
            let gone: Vec<String> = gone.map(|t| t.hash.clone()).collect();
            super::replace::forget(&downloads.services, &gone).await;
        }
    }
    Ok(plans
        .into_iter()
        .map(|p| RemovePlan {
            name: p.name,
            feed_url: p.feed_url,
            save_path: p.save_path,
            torrent_count_in_qb: p.torrents.len() as u64,
            size_bytes: p.size_bytes,
            torrents: p.torrents.into_iter().map(|t| t.name).collect(),
        })
        .collect())
}

async fn plan(
    qbt: &QbtClient,
    names: &[String],
    torrents: bool,
    files: bool,
    here: bool,
    save_base: &str,
) -> Result<Vec<Plan>, CoreError> {
    let rules = qbt.rules().await?;
    let missing: Vec<&str> = names
        .iter()
        .filter(|n| !rules.get(n.as_str()).is_some_and(Value::is_object))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return Err(not_found(anibeam_contract::i18n::tr(
            "core-downloads-native-unknown-feeds",
            &[("names", missing.join(", ").into())],
        )));
    }
    let mut plans = Vec::new();
    let mut feeds: Option<Vec<(String, String)>> = None;
    let mut held: Option<Vec<Torrent>> = None;
    for name in names {
        let rule = &rules[name.as_str()];
        let feed_url = first_feed(rule);
        let saved = rule_save_path(rule)
            .map(str::to_string)
            .unwrap_or_else(|| paths::join(save_base, name));
        let save_path = paths::norm(&saved);
        let feed_path = if feed_url.is_empty() {
            None
        } else {
            if feeds.is_none() {
                feeds = Some(qbt.feeds().await?);
            }
            feeds
                .iter()
                .flatten()
                .find(|(_, url)| *url == feed_url)
                .map(|(path, _)| path.clone())
        };
        let mut taken = Vec::new();
        if torrents || files {
            if held.is_none() {
                held = Some(qbt.torrents().await?);
            }
            taken = held
                .iter()
                .flatten()
                .filter(|t| paths::norm(&t.save_path) == save_path)
                .cloned()
                .collect();
        }
        let size_bytes = if files && here {
            let folder = PathBuf::from(&save_path);
            blocking(move || walk(&folder).1).await?
        } else {
            0
        };
        plans.push(Plan {
            name: name.clone(),
            feed_url,
            feed_path,
            save_path,
            torrents: taken,
            size_bytes,
        });
    }
    Ok(plans)
}

/// Refuses files outside the save folders (anirss `check_confined`), and on
/// this machine a folder that is the home folder, holds it, or holds a
/// library folder, as the trash's own checks refuse them.
fn confined(
    services: &Services,
    plans: &[Plan],
    saving: &SavePaths,
    default: Option<String>,
    here: bool,
) -> Result<(), CoreError> {
    let roots = paths::remove_roots(services, saving, default)?;
    let roots: Vec<&str> = roots.iter().map(String::as_str).collect();
    let outside: Vec<&str> = plans
        .iter()
        .filter(|p| !paths::inside(&p.save_path, &roots))
        .map(|p| p.save_path.as_str())
        .collect();
    if !outside.is_empty() {
        return Err(CoreError::invalid(
            "files",
            anibeam_contract::i18n::tr(
                "core-downloads-native-outside-folders",
                &[("paths", outside.join(", ").into())],
            ),
        ));
    }
    if !here {
        return Ok(());
    }
    for p in plans {
        // A folder the library reads as a show is trashed only when every episode in it
        // came from this subscription's torrents: a new show downloads into the library
        // folder (#1005) and becomes a series there, and removing it with its files must
        // still work, while a show the person had before keeps its own episodes.
        if !only_its_own(p) {
            super::not_a_library_show(services, &p.save_path)?;
        }
    }
    let sources: Vec<String> = services.store.read(|c| {
        let mut stmt = c.prepare("SELECT path FROM sources")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut all = Vec::new();
        for row in rows {
            all.push(row?);
        }
        Ok(all)
    })?;
    // Links resolved on both sides, as `paths::inside` compares them
    let home = std::env::home_dir().map(|h| paths::real(&h.to_string_lossy()));
    let sources: Vec<PathBuf> = sources.iter().map(|s| paths::real(s)).collect();
    for p in plans {
        let folder = paths::real(&p.save_path);
        let holds = |inner: &Path| inner.starts_with(&folder);
        if home.as_deref().is_some_and(holds) {
            return Err(CoreError::invalid(
                "files",
                anibeam_contract::i18n::tr(
                    "core-downloads-refuse-home-folder",
                    &[("path", p.save_path.as_str().into())],
                ),
            ));
        }
        if sources.iter().any(|s| holds(s)) {
            return Err(CoreError::invalid(
                "files",
                anibeam_contract::i18n::tr(
                    "core-downloads-refuse-library-folder",
                    &[("path", p.save_path.as_str().into())],
                ),
            ));
        }
    }
    Ok(())
}

/// Carries the plans out (anirss `execute_remove`): the torrents, the feed,
/// the rule, then the folder. On this machine the torrents go without
/// their files and the folder goes to the trash; on another the client's
/// own delete takes the files.
async fn execute(
    qbt: &QbtClient,
    plans: &[Plan],
    torrents: bool,
    files: bool,
    here: bool,
) -> Result<(), CoreError> {
    for p in plans {
        if torrents && !p.torrents.is_empty() {
            let hashes: Vec<String> = p.torrents.iter().map(|t| t.hash.clone()).collect();
            qbt.delete(&hashes, files && !here).await?;
        }
        match &p.feed_path {
            Some(path) => qbt.remove_item(path).await?,
            None if !p.feed_url.is_empty() => {
                tracing::warn!("no feed in qBittorrent reads the rule {}'s feed", p.name)
            }
            None => {}
        }
        qbt.remove_rule(&p.name).await?;
        if files && here && Path::new(&p.save_path).is_dir() {
            let folder = vec![PathBuf::from(&p.save_path)];
            blocking(move || trash::move_to_trash(&folder)).await??;
        }
    }
    Ok(())
}

// Disk ------------------------------------------------------------------------

/// Whether the client in use saves on this machine (`settings::files_here`).
fn files_here(services: &Services) -> Result<bool, CoreError> {
    Ok(settings::files_here(&settings::read(services)?))
}

/// Whether every video file under the plan's folder is one of its torrents' own: the
/// torrent's file, or a file inside its folder. A torrent whose content is the save folder
/// itself (no folder of its own) vouches for nothing, and an empty plan for nothing.
fn only_its_own(p: &Plan) -> bool {
    let folder = paths::real(&p.save_path);
    let own: Vec<PathBuf> = p
        .torrents
        .iter()
        .filter(|t| !t.content_path.trim().is_empty())
        .map(|t| paths::real(&t.content_path))
        .filter(|c| *c != folder && c.starts_with(&folder))
        .collect();
    if own.is_empty() {
        return false;
    }
    fn videos(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = path.symlink_metadata() else {
                continue;
            };
            if meta.is_dir() {
                videos(&path, out);
            } else if anibeam_foundation::names::is_video(&path.to_string_lossy()) {
                out.push(path);
            }
        }
    }
    let mut found = Vec::new();
    videos(&folder, &mut found);
    found
        .iter()
        .all(|f| own.iter().any(|o| f == o || f.starts_with(o)))
}

/// The files under `dir` and their bytes, links not followed; nothing for
/// a folder that is not there.
fn walk(dir: &Path) -> (u64, u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut total = (0, 0);
    for entry in entries.flatten() {
        let Ok(meta) = entry.path().symlink_metadata() else {
            continue;
        };
        if meta.is_dir() {
            let (n, bytes) = walk(&entry.path());
            total.0 += n;
            total.1 += bytes;
        } else {
            total.0 += 1;
            total.1 += meta.len();
        }
    }
    total
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CoreError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| CoreError::Internal {
            message: format!("blocking task: {e}"),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bracketed_link_is_encoded_and_a_magnet_is_not() {
        assert_eq!(
            url_safe(
                "https://t.keyed.example/Torrent/2026/Spring/[Kumo-Subs] Show - 24 [1080p].mkv.torrent"
            ),
            "https://t.keyed.example/Torrent/2026/Spring/%5BKumo-Subs%5D%20Show%20-%2024%20%5B1080p%5D.mkv.torrent"
        );
        assert_eq!(
            url_safe("https://x.org/a%20b?q=1&r=2"),
            "https://x.org/a%20b?q=1&r=2"
        );
        assert_eq!(
            url_safe("magnet:?xt=urn:btih:abc&dn=a b"),
            "magnet:?xt=urn:btih:abc&dn=a b"
        );
        assert_eq!(url_safe("https://x.org/é"), "https://x.org/%C3%A9");
    }

    /// A filtered-rss endpoint takes `-word` in its address, so a rule on it holds only what
    /// someone wrote there by hand, or what Repair took out of the search (#1341).
    #[test]
    fn only_exclusions_the_core_wrote_into_a_rule_are_mended() {
        let endpoints = [
            Endpoint::new("board", FILTERED_RSS, "https://board.example/?page=rss"),
            Endpoint::new("feed", "rss", "https://feed.example/rss?q={query}"),
        ];
        let on = |feed: &str, must: &str| json!({"affectedFeeds": [feed], "mustContain": must});
        let by_us = |feed: &str| excluded_by_us(&endpoints, &on(feed, ""));
        assert_eq!(by_us("https://feed.example/rss?q=Show"), Some(true));
        assert_eq!(by_us("https://board.example/?page=rss&q=Show"), Some(false));
        assert_eq!(by_us("https://other.example/rss?q=Show"), None);
        assert_eq!(
            excluded_by_us(&[], &on("https://feed.example/rss?q=Show", "")),
            None
        );

        let search = |q: &str| anibeam_releases::endpoints::search_url(&endpoints[0], q);
        let asked = "Show S03 1080p -[JP]";
        for shorter in ["Show S03", "Show"] {
            let feed = rewire::with_search(&search(asked), "q", shorter);
            let terms = rewire::local_terms(asked, shorter);
            let rule = rewire::narrowed(&on(&search(asked), ""), &terms, &feed);
            assert_eq!(excluded_by_us(&endpoints, &rule), Some(true), "{rule}");
        }
        // As the search itself writes it, whatever was added to the rule by hand
        for rule in [on(&search("Show S03"), "1080p"), on(&search("Show"), "")] {
            assert_eq!(excluded_by_us(&endpoints, &rule), Some(false), "{rule}");
        }
    }

    #[test]
    fn a_rule_saves_where_its_torrent_params_say_first() {
        let both = json!({"savePath": "/flat", "torrentParams": {"save_path": "/params"}});
        assert_eq!(rule_save_path(&both), Some("/params"));
        let only_params = json!({"savePath": "", "torrentParams": {"save_path": "/params"}});
        assert_eq!(rule_save_path(&only_params), Some("/params"));
        let flat = json!({"savePath": "/flat", "torrentParams": {"save_path": ""}});
        assert_eq!(rule_save_path(&flat), Some("/flat"));
        assert_eq!(rule_save_path(&json!({})), None);
    }

    #[test]
    fn a_link_with_a_space_is_encoded_and_a_bad_one_refused() {
        assert_eq!(
            checked_links(["https://dl.example/a b.torrent"]).unwrap(),
            vec!["https://dl.example/a%20b.torrent"]
        );
        assert!(checked_links(["ftp://dl.example/a.torrent"]).is_err());
        assert!(checked_links(["magnet:?xt=urn:btih:aa\nmagnet:?xt=x"]).is_err());
        assert!(checked_links(["magnet:?xt=urn:btih:aa&dn=a b"]).is_err());
        assert!(checked_links([] as [&str; 0]).is_err());
    }

    #[test]
    fn a_library_show_counts_as_its_own_only_when_its_torrents_hold_every_episode() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Show");
        std::fs::create_dir_all(show.join("Batch")).unwrap();
        std::fs::write(show.join("ep01.mkv"), b"a").unwrap();
        std::fs::write(show.join("Batch/ep02.mkv"), b"b").unwrap();
        std::fs::write(show.join("cover.jpg"), b"c").unwrap();
        let held = |content: &Path| {
            let mut t = super::super::qbt::tests_torrent();
            t.content_path = content.to_string_lossy().into_owned();
            t
        };
        let plan = |torrents: Vec<Torrent>| Plan {
            name: "Show".to_string(),
            feed_url: String::new(),
            feed_path: None,
            save_path: show.to_string_lossy().into_owned(),
            torrents,
            size_bytes: 0,
        };
        // Both episodes came from the subscription's torrents; the cover is no episode
        assert!(only_its_own(&plan(vec![
            held(&show.join("ep01.mkv")),
            held(&show.join("Batch")),
        ])));
        // ep01 was in the folder before the subscription
        assert!(!only_its_own(&plan(vec![held(&show.join("Batch"))])));
        // A torrent with no folder of its own vouches for nothing, nor does no torrent
        assert!(!only_its_own(&plan(vec![held(&show)])));
        assert!(!only_its_own(&plan(Vec::new())));
    }
}
