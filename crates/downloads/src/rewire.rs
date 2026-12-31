//! Keeping a subscription to what the search showed, on an endpoint the engine
//! narrows on its own side.
//!
//! The engine, ported from anirss, refines a generic RSS endpoint (a site behind a
//! search proxy) by fetching the broader query and filtering the releases itself; the
//! endpoint never sees the narrowing words. Subscribing hands the engine the narrowed
//! query, and it builds the feed from all of it, so the feed searches the
//! endpoint for words it cannot match ("Helluva Boss S03 1080p WEB-DL"
//! finds nothing behind the proxy where "Helluva Boss S03" finds six) and the rule
//! never fires. The fix keeps the engine's rule and moves it: the feed becomes
//! the one the search actually read, and the words narrowed away from it
//! go into the rule's own filters, which qBittorrent applies to every
//! article. Words the endpoint can answer after all ("TBK" behind the proxy) are
//! probed back into the feed's search, so the feed holds what was picked
//! and not every release of the show. A show feed is left alone: the engine
//! already moves its terms into the rule (its per-show feed), and a
//! filtered-rss endpoint searches server-side.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use anibeam_contract::{FeedEntry, Release};

/// anirss's own field split: a `-"quoted phrase"`, a `"quoted"` or a word.
static FIELDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"-?"[^"]*"|\S+"#).unwrap());

/// What the search narrowed on the engine's side, past the query the endpoint
/// was asked: words every release must hold, and words none may.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalTerms {
    pub must: Vec<String>,
    pub not: Vec<String>,
}

impl LocalTerms {
    pub fn is_empty(&self) -> bool {
        self.must.is_empty() && self.not.is_empty()
    }
}

fn split(query: &str) -> (Vec<String>, Vec<String>) {
    let mut positive = Vec::new();
    let mut excluded = Vec::new();
    for m in FIELDS.find_iter(query) {
        let field = m.as_str();
        if let Some(rest) = field.strip_prefix('-')
            && !rest.is_empty()
        {
            let core = rest.trim_matches('"').trim();
            if !core.is_empty() {
                excluded.push(core.to_string());
            }
            continue;
        }
        // qBittorrent reads `[` as a wildcard set, and a feed title rarely
        // carries a group's brackets anyway: the word alone
        let core = field
            .trim_matches('"')
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim();
        if !core.is_empty() {
            positive.push(core.to_string());
        }
    }
    (positive, excluded)
}

fn contains(list: &[String], word: &str) -> bool {
    list.iter().any(|w| w.eq_ignore_ascii_case(word))
}

/// The single words of positive fields, brackets dropped as `split` drops
/// them: a quoted phrase is its words, since `mustContain` reads space as AND.
fn words(fields: &[String]) -> Vec<String> {
    fields
        .iter()
        .flat_map(|f| f.split_whitespace())
        .map(|w| w.trim_start_matches('[').trim_end_matches(']'))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The words in `query` that `wire` (the query the endpoint was asked)
/// does not carry. A quoted phrase counts as carried only when the wire
/// holds the same phrase: the engine's own feed searches it quoted, which the
/// endpoint may answer otherwise than the loose words it was asked.
pub fn local_terms(query: &str, wire: &str) -> LocalTerms {
    let (q_pos, q_not) = split(query);
    let (w_pos, w_not) = split(wire);
    let mut out = LocalTerms::default();
    for w in q_pos {
        if !contains(&w_pos, &w) && !contains(&out.must, &w) {
            out.must.push(w);
        }
    }
    for w in q_not {
        if !contains(&w_not, &w) && !contains(&out.not, &w) {
            out.not.push(w);
        }
    }
    out
}

/// The sets that stand for one wildcard character itself. qBittorrent reads an excluded word
/// as a wildcard, where `[JP]` is any title with a J or a P in it, and Qt's conversion takes
/// a backslash as a plain character, so a set of one is the only escape it has. A `]` with no
/// set open is itself already.
const LITERALS: [(&str, char); 3] = [("[[]", '['), ("[*]", '*'), ("[?]", '?')];

/// Excluded words (`|` between them) as a rule's `mustNotContain` says them, each matching
/// only itself (#1341).
pub fn escaped(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for c in words.chars() {
        match LITERALS.iter().find(|(_, literal)| *literal == c) {
            Some((set, _)) => out.push_str(set),
            None => out.push(c),
        }
    }
    out
}

/// `escaped` undone, for showing: the words as they were typed. Anything else a rule holds
/// stays as it is.
fn unescaped(filter: &str) -> String {
    let mut out = String::with_capacity(filter.len());
    let mut rest = filter;
    while let Some(c) = rest.chars().next() {
        let (len, c) = LITERALS
            .iter()
            .find(|(set, _)| rest.starts_with(set))
            .map_or((c.len_utf8(), c), |(set, literal)| (set.len(), *literal));
        out.push(c);
        rest = &rest[len..];
    }
    out
}

/// What a rule leaves out, for showing. A rule read as regular expressions has no escape of
/// ours to take off: `v2[?]` means that there.
pub fn excluded(def: &Value) -> String {
    let filter = def["mustNotContain"].as_str().unwrap_or("");
    if def["useRegex"].as_bool() == Some(true) {
        return filter.to_string();
    }
    unescaped(filter)
}

/// The words a rule leaves out that hold a `[` and no escape, as a rule written before #1341
/// has them. The core wrote no escape until then, so a word with one was escaped by hand, a
/// set beside it meant. A word with only `*` or `?` is none of them either, since it excludes
/// what it names and may have been written as a wildcard.
pub fn bare_sets(def: &Value) -> Vec<String> {
    if def["useRegex"].as_bool() == Some(true) {
        return Vec::new();
    }
    let bare =
        |word: &&str| word.contains('[') && !LITERALS.iter().any(|(set, _)| word.contains(set));
    def["mustNotContain"]
        .as_str()
        .unwrap_or("")
        .split('|')
        .filter(bare)
        .map(str::to_string)
        .collect()
}

/// The rule with those of `words` it still leaves out escaped, and nothing else touched:
/// None when it holds none of them any more.
pub fn mended(def: &Value, words: &[String]) -> Option<Value> {
    let bare = bare_sets(def);
    let ours = |word: &str| bare.iter().any(|w| w == word) && words.iter().any(|w| w == word);
    let now = def["mustNotContain"].as_str()?;
    if !now.split('|').any(ours) {
        return None;
    }
    let new: Vec<String> = now
        .split('|')
        .map(|w| if ours(w) { escaped(w) } else { w.to_string() })
        .collect();
    let mut out = def.clone();
    out["mustNotContain"] = Value::String(new.join("|"));
    Some(out)
}

/// The rule as qBittorrent holds it, reading `feed_url` and keeping the
/// local terms: each must-word added to `mustContain` (space is qBittorrent's
/// AND), each not-word to `mustNotContain` (`|` is its OR), escaped, in place of
/// the same word unescaped. Everything else
/// in the rule (save path, tags, episode filter) stays as the engine wrote it.
pub fn narrowed(def: &Value, terms: &LocalTerms, feed_url: &str) -> Value {
    let mut out = def.clone();
    let must_now = def
        .get("mustContain")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let mut must: Vec<String> = must_now.split_whitespace().map(str::to_string).collect();
    for w in words(&terms.must) {
        if !contains(&must, &w) {
            must.push(w);
        }
    }
    let not_now = def
        .get("mustNotContain")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let mut not: Vec<String> = not_now
        .split('|')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    for w in &terms.not {
        let word = escaped(w);
        if !contains(&not, &word) {
            not.retain(|kept| !kept.eq_ignore_ascii_case(w));
            not.push(word);
        }
    }
    if let Some(map) = out.as_object_mut() {
        map.insert("mustContain".to_string(), Value::String(must.join(" ")));
        map.insert("mustNotContain".to_string(), Value::String(not.join("|")));
        map.insert(
            "affectedFeeds".to_string(),
            Value::Array(vec![Value::String(feed_url.to_string())]),
        );
    }
    out
}

/// The rule saving into `save_path`, said again in `torrentParams` when
/// the rule has it, since qBittorrent 4.6 reads the path from there.
pub fn rehomed(def: &Value, save_path: &str) -> Value {
    let mut out = def.clone();
    if let Some(map) = out.as_object_mut() {
        map.insert("savePath".to_string(), Value::String(save_path.to_string()));
        if let Some(params) = map.get_mut("torrentParams").and_then(Value::as_object_mut) {
            params.insert(
                "save_path".to_string(),
                Value::String(save_path.to_string()),
            );
        }
    }
    out
}

/// Whether a feed still holds every picked release, judged by title as
/// the endpoint writes it (case and spacing aside): a torznab download link
/// can change from one search to the next, a title does not.
pub fn holds_all(entries: &[FeedEntry], picked: &[Release]) -> bool {
    let norm = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let titles: std::collections::HashSet<String> =
        entries.iter().map(|e| norm(&e.title)).collect();
    picked.iter().all(|r| titles.contains(&norm(&r.title)))
}

/// The rules besides `keep` that follow the same show it does (#1486): one saving into
/// `folder`, the show's own; one whose folder `fills` says fills the same library series;
/// and the one named as the subscription asked, `asked`, or that name with the ` @endpoint`
/// (and ` @endpoint 2`) an engine adds beside a rule on another feed, case aside, unless
/// `fills` says its folder fills another series (a season of its own named like the
/// first). `fills` is None when no series is known.
pub fn twins(
    rules: &Value,
    keep: &str,
    asked: Option<&str>,
    folder: &str,
    fills: impl Fn(&str) -> Option<bool>,
) -> Vec<String> {
    let folder = crate::paths::norm(folder);
    let asked = asked.map(str::to_lowercase).filter(|a| !a.is_empty());
    let named = |name: &str| {
        asked.as_deref().is_some_and(|a| {
            let name = name.to_lowercase();
            name == a || name.starts_with(&format!("{a} @"))
        })
    };
    let mut out: Vec<String> = rules
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, def)| {
            if name.as_str() == keep || !def.is_object() {
                return false;
            }
            let saves = crate::native::rule_save_path(def).unwrap_or("");
            let filled = if saves.is_empty() { None } else { fills(saves) };
            (!saves.is_empty() && crate::paths::norm(saves) == folder)
                || filled == Some(true)
                || (named(name) && filled != Some(false))
        })
        .map(|(name, _)| name.clone())
        .collect();
    out.sort_by_key(|n| n.to_lowercase());
    out
}

/// Whether any rule but `except` reads `feed_url`.
pub fn feed_shared(rules: &Value, except: &str, feed_url: &str) -> bool {
    rules.as_object().is_some_and(|map| {
        map.iter().any(|(name, def)| {
            name != except
                && def["affectedFeeds"]
                    .as_array()
                    .is_some_and(|f| f.iter().any(|u| u.as_str() == Some(feed_url)))
        })
    })
}

/// The search a feed URL carries: the `q` parameter (torznab, filtered-rss), else
/// `s` (show feeds), as (name, decoded value).
pub fn search_param(url: &str) -> Option<(String, String)> {
    let query = url.split_once('?')?.1;
    let pairs: Vec<(&str, &str)> = query.split('&').filter_map(|p| p.split_once('=')).collect();
    for want in ["q", "s"] {
        if let Some((k, v)) = pairs.iter().find(|(k, _)| *k == want) {
            let value = anibeam_foundation::percent::decode(v);
            if !value.trim().is_empty() {
                return Some((k.to_string(), value));
            }
        }
    }
    None
}

/// `url` with its `key` parameter set to `value`, the rest untouched.
pub fn with_search(url: &str, key: &str, value: &str) -> String {
    let Some((base, query)) = url.split_once('?') else {
        return url.to_string();
    };
    let parts: Vec<String> = query
        .split('&')
        .map(|p| match p.split_once('=') {
            Some((k, _)) if k == key => {
                format!("{k}={}", anibeam_foundation::percent::encode(value))
            }
            _ => p.to_string(),
        })
        .collect();
    format!("{base}?{}", parts.join("&"))
}

/// Whether Repair made `rule`, whose feed is `feed`: it leaves a search written by
/// `with_search`, `%20` for a space where the engine writes `+`, and the words it dropped in
/// `mustContain`. A search of one word has no space, so only those words tell.
pub fn repaired(rule: &Value, feed: &str) -> bool {
    let dropped = rule["mustContain"].as_str().unwrap_or("").trim();
    !dropped.is_empty()
        && search_param(feed).is_some_and(|(key, value)| with_search(feed, &key, &value) == feed)
}

/// The positive fields of a query as written (quotes kept), the order kept.
pub fn positive_fields(query: &str) -> Vec<String> {
    FIELDS
        .find_iter(query)
        .map(|m| m.as_str().to_string())
        .filter(|f| !(f.starts_with('-') && f.len() > 1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What a new rule for a show replaces: the rule of the name it asked for and that
    /// name's ` @endpoint` siblings, any rule filling the show's folder or its library
    /// series, and nothing else (#1486).
    #[test]
    fn a_rules_twins_are_the_rules_of_its_show() {
        let rules = json!({
            "Show": {"affectedFeeds": ["a"], "savePath": "/srv/TV/Show"},
            "show @other 2": {"affectedFeeds": ["b"], "savePath": "/srv/TV/show @other 2"},
            "Show @feed": {"affectedFeeds": ["c"], "savePath": "/srv/TV/Show @feed"},
            "By hand": {"affectedFeeds": ["d"], "torrentParams": {"save_path": "/lib/Show/"}},
            "Other mount": {"affectedFeeds": ["e"], "savePath": "/mnt/tv/Show"},
            "Show 2": {"affectedFeeds": ["f"], "savePath": "/srv/TV/Show 2"},
            "Showa": {"affectedFeeds": ["g"], "savePath": "/srv/TV/Showa"},
        });
        let none = |_: &str| None;
        assert_eq!(
            twins(
                &rules,
                "Show @feed",
                Some("Show"),
                "/srv/TV/Show @feed",
                none
            ),
            vec!["Show".to_string(), "show @other 2".to_string()]
        );
        // A library show: its folder, and a folder the library links to it
        let linked = |p: &str| Some(p == "/mnt/tv/Show");
        assert_eq!(
            twins(&rules, "Show @feed", None, "/lib/Show", linked),
            vec!["By hand".to_string(), "Other mount".to_string()]
        );
        assert!(twins(&rules, "Show 2", Some("Show 2"), "/srv/TV/Show 2", none).is_empty());
        // A second season of its own, its releases named like the first: the first
        // season's rule fills another series and stays
        let season_two = |p: &str| Some(p == "/lib/Show 2");
        assert!(
            twins(
                &rules,
                "Show @feed",
                Some("Show"),
                "/lib/Show 2",
                season_two
            )
            .is_empty()
        );
    }

    #[test]
    fn the_words_narrowed_past_the_wire_query_are_local() {
        let t = local_terms("Helluva.Boss. S03 1080p WEB-DL", "Helluva.Boss. S03");
        assert_eq!(t.must, vec!["1080p", "WEB-DL"]);
        assert!(t.not.is_empty());

        let t = local_terms(
            "Helluva Boss S03 -x265 \"AMZN WEB\" [TBK]",
            "helluva boss s03",
        );
        assert_eq!(t.must, vec!["AMZN WEB", "TBK"]);
        assert_eq!(t.not, vec!["x265"]);

        assert!(local_terms("Frieren 1080p", "Frieren 1080p").is_empty());
        // A phrase the wire quoted too is no local word
        assert!(
            local_terms("Show S03 \"AMZN WEB\" 1080p", "Show S03 \"amzn web\" 1080p").is_empty()
        );
    }

    #[test]
    fn narrowing_keeps_the_rule_and_moves_its_feed() {
        let def = json!({
            "enabled": true, "mustContain": "", "mustNotContain": "HEVC",
            "affectedFeeds": ["http://j/x?q=Helluva+Boss+S03+1080p+WEB-DL"],
            "savePath": "/media/Helluva Boss", "torrentParams": {"tags": ["TV"]}
        });
        let terms = LocalTerms {
            must: vec!["1080p".into(), "WEB-DL".into()],
            not: vec!["x265".into(), "hevc".into()],
        };
        let out = narrowed(&def, &terms, "http://j/x?q=Helluva+Boss+S03");
        assert_eq!(out["mustContain"], "1080p WEB-DL");
        assert_eq!(out["mustNotContain"], "HEVC|x265");
        assert_eq!(
            out["affectedFeeds"],
            json!(["http://j/x?q=Helluva+Boss+S03"])
        );
        assert_eq!(out["savePath"], "/media/Helluva Boss");
        assert_eq!(out["torrentParams"]["tags"], json!(["TV"]));
        assert_eq!(out["enabled"], true);
    }

    /// `[JP]` as it is typed is a set to qBittorrent: any title with a J or a P (#1341).
    #[test]
    fn an_excluded_word_is_written_to_match_only_itself() {
        assert_eq!(escaped("[Group-raws]|HEVC"), "[[]Group-raws]|HEVC");
        assert_eq!(escaped("what?*"), "what[?][*]");
        for typed in [
            "[Group-raws]",
            "[*]",
            "[[]",
            "[Some Group]|x?",
            "ひ[JP]",
            "a]b",
        ] {
            assert_eq!(unescaped(&escaped(typed)), typed);
        }
        assert_eq!(unescaped("[0-9]"), "[0-9]");
        let shown = |regex: bool| excluded(&json!({"mustNotContain": "v2[?]", "useRegex": regex}));
        assert_eq!(
            (shown(false).as_str(), shown(true).as_str()),
            ("v2?", "v2[?]")
        );

        let def = json!({"mustContain": "", "mustNotContain": "HEVC|[jp]", "affectedFeeds": []});
        let terms = local_terms("Show S03 -[JP]", "Show S03");
        let once = narrowed(&def, &terms, "http://j/x?q=Show+S03");
        assert_eq!(once["mustNotContain"], "HEVC|[[]JP]");
        let twice = narrowed(&once, &terms, "http://j/x?q=Show+S03");
        assert_eq!(twice["mustNotContain"], "HEVC|[[]JP]");
    }

    #[test]
    fn an_old_rules_own_words_are_escaped_and_no_others() {
        let rule = |not: &str| json!({"mustNotContain": not, "savePath": "/x", "useRegex": false});
        let old = rule("HEVC|[Group-raws]|x26?");
        let words = bare_sets(&old);
        assert_eq!(words, ["[Group-raws]"]);
        assert_eq!(mended(&old, &words), Some(rule("HEVC|[[]Group-raws]|x26?")));
        // A set written beside it since then stays, and one in its place leaves nothing to do
        assert_eq!(
            mended(&rule("[Group-raws]|[0-9]v"), &words),
            Some(rule("[[]Group-raws]|[0-9]v"))
        );
        for later in ["[0-9]v", "[[]Group-raws]", ""] {
            assert_eq!(mended(&rule(later), &words), None, "{later}");
        }
        for fine in [
            "",
            "HEVC|x26?",
            "HEVC|[[]Group-raws]",
            "[[]a[?][*]]",
            "[[]Group]*[0-9]v",
            "what[?][0-9]",
        ] {
            assert!(bare_sets(&rule(fine)).is_empty(), "{fine}");
        }
        assert!(bare_sets(&json!({"savePath": "/x"})).is_empty());
        assert!(bare_sets(&json!({"mustNotContain": "[JP]", "useRegex": true})).is_empty());
    }

    #[test]
    fn narrowing_twice_writes_each_phrase_word_once() {
        let def = json!({"mustContain": "", "mustNotContain": "", "affectedFeeds": []});
        let terms = local_terms("Show S03 1080p \"AMZN WEB\"", "Show S03");
        let once = narrowed(&def, &terms, "http://j/x?q=Show+S03");
        assert_eq!(once["mustContain"], "1080p AMZN WEB");
        let twice = narrowed(&once, &terms, "http://j/x?q=Show+S03");
        assert_eq!(twice["mustContain"], "1080p AMZN WEB");
    }

    #[test]
    fn a_feeds_search_reads_and_rewrites() {
        let url = "http://127.0.0.1:9117/api/torznab/api?apikey=K&t=search&q=Helluva.Boss.+S03+TBK";
        assert_eq!(
            search_param(url),
            Some(("q".to_string(), "Helluva.Boss. S03 TBK".to_string()))
        );
        let shorter = with_search(url, "q", "Helluva.Boss. S03");
        assert_eq!(
            shorter,
            "http://127.0.0.1:9117/api/torznab/api?apikey=K&t=search&q=Helluva.Boss.%20S03"
        );
        assert_eq!(search_param(&shorter).unwrap().1, "Helluva.Boss. S03");
        let keyed = "https://www.keyed.example/episodes/feed/?res=1080p&s=Ranma+1%2F2&token=t";
        assert_eq!(
            search_param(keyed).unwrap(),
            ("s".to_string(), "Ranma 1/2".to_string())
        );
        assert_eq!(search_param("https://x/feed"), None);
        assert_eq!(
            positive_fields("Helluva S03 -HEVC \"AMZN WEB\""),
            vec!["Helluva", "S03", "\"AMZN WEB\""]
        );
    }
}
