//! The library page's sections, cut in Rust (#289, #1665). The page used to cut them in
//! JavaScript over every card object, which at 300 series was most of what a visit cost;
//! here it is a fraction of a millisecond, and QML is handed titles, facts, and tile
//! descriptors (single series or franchise stacks) only. A card reads its own record when
//! it is built (Door::card).
//!
//! The rules: when grouped (`arrange != "None"`), Airing comes first (each airing series
//! stands directly as its own playable card), Dropped comes last and nowhere else, and the
//! kept series are cut by Season (newest first, "No date" last), Type, Genre, or Watch state
//! (In progress, Caught up, Not started, On hold). Under None, all series form one flat grid.
//! When `group_franchises` is on, non-dropped franchises with two or more series collapse
//! into a single stacked franchise card placed at their lead series' position (ordered by
//! release date inside the stack). Filtering by `franchise` opens all non-dropped releases
//! of that franchise unstacked in release order so counts always agree.
//!
//! A section has a `box`, the name the code knows it by ("On hold", a season label), and
//! a `title` in the language the app speaks (#792). Every rule here sorts and groups by
//! the box; only the title is translated.

use std::collections::{HashMap, HashSet};

use anibeam_core::i18n::{Arg, tr};
use serde_json::{Value, json};

pub struct Params<'a> {
    pub arrange: &'a str,
    pub group_franchises: bool,
    /// A genre picked on Home; "" for every series
    pub genre: &'a str,
    /// A franchise stack opened from Library; "" for the full library
    pub franchise: &'a str,
    pub now_secs: f64,
    /// The season now, as a card's season label reads it ("Fall 2026")
    pub current_season: &'a str,
}

const SEASON_WORDS: [&str; 4] = ["Winter", "Spring", "Summer", "Fall"];

fn id_of(c: &Value) -> u64 {
    c["id"]
        .as_u64()
        .unwrap_or_else(|| c["id"].as_f64().unwrap_or(0.0) as u64)
}
fn str_of<'a>(c: &'a Value, k: &str) -> &'a str {
    c[k].as_str().unwrap_or("")
}
fn franchise_of(c: &Value) -> Option<(&str, &str)> {
    let f = c["franchise"].as_object()?;
    let id = f
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())?;
    let title = f.get("title").and_then(Value::as_str).unwrap_or("");
    Some((id, title))
}
fn in_genre(c: &Value, genre: &str) -> bool {
    genre.is_empty()
        || c["genres"]
            .as_array()
            .is_some_and(|g| g.iter().any(|x| x.as_str() == Some(genre)))
}

/// The box a series goes in under Type; [`shown`] gives its title.
fn type_of(c: &Value) -> &'static str {
    match str_of(c, "format") {
        "TV" | "TV_SHORT" => "TV",
        "MOVIE" => "Movies",
        "" if str_of(c, "kind") == "Movie" => "Movies",
        "OVA" | "ONA" | "SPECIAL" => "OVA, ONA and specials",
        "MUSIC" => "Music",
        _ => "Unknown",
    }
}

/// On hold is the tracker's list (AniList's Paused), whatever the episodes say. The box a
/// series goes in under Watch state; [`shown`] gives its title.
fn state_of(c: &Value) -> &'static str {
    if str_of(c, "list_status") == "Paused" {
        return "On hold";
    }
    // The list's word comes first: a list kept here has no watched count to go by
    if str_of(c, "list_status") == "Completed" {
        return "Completed";
    }
    match str_of(c, "watched_state") {
        "CaughtUp" if completed(c) => "Completed",
        "CaughtUp" => "Caught up",
        "Behind" => "In progress",
        _ if c["watched"].as_f64().unwrap_or(0.0) > 0.0 => "In progress",
        _ => "Not started",
    }
}

/// Every episode there will be is watched, where caught up is every one so far: a known
/// count all seen, or a show or season that is over with all that came out seen.
fn completed(c: &Value) -> bool {
    let cubes = str_of(c, "cubes");
    let total = c["total_episodes"].as_f64().unwrap_or(0.0);
    // With no list to count by, caught up means every episode here is watched
    let watched = c["watched"]
        .as_f64()
        .or(c["distinct_episodes"].as_f64())
        .unwrap_or(0.0);
    // The cubes stop at 400 episodes, so a longer show goes by its count alone
    let row_seen = !cubes.is_empty()
        && cubes.len() as f64 >= total
        && cubes.chars().all(|x| matches!(x, 'w' | 'l'));
    // A recap or a second season in the folder can lift the count past what has aired
    let all_seen = row_seen || (watched > 0.0 && watched >= total && !cubes.contains('f'));
    let counted = total > 0.0 && c["total_is_estimate"] != Value::Bool(true);
    let between = c["next_airing"]["episode"].as_f64() == Some(1.0);
    let over = between || matches!(str_of(c, "status"), "Finished" | "Cancelled");
    if total == 0.0 && !between {
        return over;
    }
    all_seen && (counted || over)
}

/// The Watch state box of an entry. A franchise goes with the member there is most to go on
/// with, so it is Completed only when all of it is, and in progress between two seasons.
fn state_of_entry(e: &Entry) -> &'static str {
    let states: Vec<_> = e.members().into_iter().map(state_of).collect();
    match states.iter().min_by_key(|s| state_rank(s)) {
        Some(&"Not started") if states.contains(&"Completed") => "In progress",
        Some(state) => state,
        None => state_of(e.lead()),
    }
}

/// Watch state order: what there is to go on with first, Completed last.
fn state_rank(state: &str) -> u8 {
    match state {
        "In progress" => 0,
        "Caught up" => 1,
        "Not started" => 2,
        "On hold" => 3,
        "Completed" => 4,
        _ => 5,
    }
}

/// The box a series with no genre goes in under Genre.
const NO_GENRE: &str = "Unmatched";

/// The title of a box the code names itself, in the current language; any other box (a
/// season label, a genre) is its own title.
fn shown(key: &str) -> String {
    let id = match key {
        "Airing" => "library-view-airing",
        "No date" => "library-view-no-date",
        "Dropped" => "status-dropped",
        "TV" => "library-view-type-tv",
        "Movies" => "library-view-type-movies",
        "OVA, ONA and specials" => "library-view-type-extras",
        "Music" => "library-view-type-music",
        "Unknown" => "library-view-type-unknown",
        "On hold" => "status-on-hold",
        "Caught up" => "library-view-state-caught-up",
        "Completed" => "status-completed",
        "In progress" => "library-view-state-in-progress",
        "Not started" => "library-view-state-not-started",
        _ => return key.to_string(),
    };
    tr(id, &[])
}

fn season_rank(c: &Value) -> i64 {
    let label = str_of(c, "season");
    let parts: Vec<&str> = label.split(' ').collect();
    let word = SEASON_WORDS
        .iter()
        .position(|w| Some(w) == parts.first())
        .unwrap_or(0) as i64;
    let year = c["year"]
        .as_f64()
        .map(|y| y as i64)
        .or_else(|| parts.last().and_then(|p| p.parse::<i64>().ok()));
    match year {
        Some(y) => y * 4 + word,
        None => -1,
    }
}

/// The date a franchise sorts by: the start date, else the year, else none
fn release_of(c: &Value) -> Option<String> {
    match &c["start_date"] {
        Value::String(s) if !s.is_empty() => return Some(s.clone()),
        Value::Number(n) => return Some(n.to_string()),
        _ => {}
    }
    match &c["year"] {
        Value::Number(n) => Some(
            n.as_f64()
                .map(|y| (y as i64).to_string())
                .unwrap_or_default(),
        ),
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

enum Entry<'a> {
    Series(&'a Value),
    Stack {
        franchise_id: String,
        title: String,
        lead: &'a Value,
        members: Vec<&'a Value>,
    },
}

impl<'a> Entry<'a> {
    fn lead(&self) -> &'a Value {
        match self {
            Entry::Series(c) => c,
            Entry::Stack { lead, .. } => lead,
        }
    }

    fn members(&self) -> Vec<&'a Value> {
        match self {
            Entry::Series(c) => vec![*c],
            Entry::Stack { members, .. } => members.clone(),
        }
    }

    fn to_json(&self) -> Value {
        match self {
            Entry::Series(c) => json!({
                "kind": "series",
                "id": id_of(c),
            }),
            Entry::Stack {
                franchise_id,
                title,
                lead,
                members,
            } => json!({
                "kind": "stack",
                "id": id_of(lead),
                "franchise_id": franchise_id,
                "title": title,
                "count": members.len(),
                "ids": members.iter().map(|c| id_of(c)).collect::<Vec<_>>(),
            }),
        }
    }
}

/// Collapse multi-release non-dropped franchises into stacked entries positioned at their
/// lead member (the first member in the current sorted order). Dropped series stay
/// standalone so stack counts match across all arrangements and the opened franchise view.
/// Members inside a stack are ordered by release date when every member carries one.
fn stack_entries<'a>(list: &[&'a Value], group_franchises: bool) -> Vec<Entry<'a>> {
    if !group_franchises {
        return list.iter().copied().map(Entry::Series).collect();
    }
    let mut by_franchise: HashMap<&str, (String, Vec<&'a Value>)> = HashMap::new();
    for &c in list {
        if str_of(c, "list_status") == "Dropped" {
            continue;
        }
        if let Some((fid, title)) = franchise_of(c) {
            by_franchise
                .entry(fid)
                .or_insert_with(|| (title.to_string(), Vec::new()))
                .1
                .push(c);
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<Entry<'a>> = Vec::with_capacity(list.len());
    for &c in list {
        if str_of(c, "list_status") == "Dropped" {
            out.push(Entry::Series(c));
            continue;
        }
        let Some((fid, _)) = franchise_of(c) else {
            out.push(Entry::Series(c));
            continue;
        };
        if seen.contains(fid) {
            continue;
        }
        let count = by_franchise.get(fid).map_or(0, |(_, m)| m.len());
        if count < 2 {
            out.push(Entry::Series(c));
            continue;
        }
        seen.insert(fid);
        let (title, mut members) = by_franchise.remove(fid).unwrap_or_default();
        if members.iter().all(|m| release_of(m).is_some()) {
            members.sort_by_key(|m| release_of(m));
        }
        out.push(Entry::Stack {
            franchise_id: fid.to_string(),
            title,
            lead: c,
            members,
        });
    }
    out
}

/// A section's one fact: what its name and count do not already say
fn fact_of(list: &[&Value], now: f64) -> String {
    let (mut going, mut fresh, mut done, mut files) = (0, 0, 0, 0u64);
    let mut soon: Option<f64> = None;
    for c in list {
        let w = c["watched"].as_f64().unwrap_or(0.0);
        files += c["episodes_on_disk"].as_f64().unwrap_or(0.0) as u64;
        let airing = !c["next_airing"].is_null();
        if str_of(c, "watched_state") == "CaughtUp" && !airing {
            done += 1;
        } else if w > 0.0 || str_of(c, "watched_state") == "Behind" {
            going += 1;
        } else {
            fresh += 1;
        }
        if let Some(at) = c["next_airing"]["at"].as_f64()
            && at > now
            && soon.is_none_or(|s| at < s)
        {
            soon = Some(at);
        }
    }
    let n = list.len();
    if let Some(at) = soon {
        return tr(
            "library-view-next-episode",
            &[(
                "span",
                Arg::from(crate::format::card_short_countdown(at - now)),
            )],
        );
    }
    if going > 0 && going < n {
        return tr("library-view-in-progress", &[("count", Arg::from(going))]);
    }
    if fresh > 0 && fresh < n {
        return tr("library-view-not-started", &[("count", Arg::from(fresh))]);
    }
    if n > 0 && done == n {
        return tr("library-view-all-watched", &[]);
    }
    if files > 0 {
        return tr("library-view-on-disk", &[("count", Arg::from(files))]);
    }
    String::new()
}

fn dropped_fact(list: &[&Value]) -> String {
    let files: u64 = list
        .iter()
        .map(|c| c["episodes_on_disk"].as_f64().unwrap_or(0.0) as u64)
        .sum();
    tr(
        "library-view-dropped-on-disk",
        &[("count", Arg::from(files))],
    )
}

struct Section<'a> {
    /// What the code knows the section by, the same in every language
    key: String,
    /// What the page shows
    title: String,
    entries: Vec<Entry<'a>>,
    airing: bool,
    dropped: bool,
}

impl<'a> Section<'a> {
    fn flat_cards(&self) -> Vec<&'a Value> {
        self.entries.iter().flat_map(|e| e.members()).collect()
    }
}

fn any_airing(entries: &[Entry<'_>], ids: &HashSet<u64>) -> bool {
    entries.iter().any(|e| ids.contains(&id_of(e.lead())))
}

fn season_sections<'a>(
    entries: Vec<Entry<'a>>,
    ids: &HashSet<u64>,
    current: &str,
) -> Vec<Section<'a>> {
    let mut buckets: HashMap<String, (i64, Vec<Entry<'a>>)> = HashMap::new();
    let mut keys: Vec<String> = vec![];
    let mut undated: Vec<Entry<'a>> = vec![];
    for e in entries {
        let c = e.lead();
        let s = str_of(c, "season");
        if s.is_empty() {
            undated.push(e);
            continue;
        }
        // A lone airing series in the current season already sits under Airing, so it is
        // not duplicated directly beneath it; a multi-release franchise stack still stays
        // in its season so its older releases remain reachable.
        if matches!(e, Entry::Series(_)) && s == current && ids.contains(&id_of(c)) {
            continue;
        }
        let b = buckets.entry(s.to_string()).or_insert_with(|| {
            keys.push(s.to_string());
            (season_rank(c), vec![])
        });
        b.1.push(e);
    }
    keys.sort_by(|p, q| buckets[q].0.cmp(&buckets[p].0));
    let mut out: Vec<Section> = keys
        .into_iter()
        .map(|k| {
            let entries = buckets.remove(&k).map(|b| b.1).unwrap_or_default();
            Section {
                airing: any_airing(&entries, ids),
                title: k.clone(),
                key: k,
                entries,
                dropped: false,
            }
        })
        .collect();
    if !undated.is_empty() {
        out.push(Section {
            key: "No date".into(),
            title: shown("No date"),
            airing: any_airing(&undated, ids),
            entries: undated,
            dropped: false,
        });
    }
    out
}

/// The sections of `reply` (ListLibrary's, lean or whole) as QML reads them: `{ key,
/// sections: [{ box, title, airing, dropped, count, series_count, ids, items }],
/// facts: [one per section], ids, count, counts }`. `key` names the structure, so a view
/// that only moved its facts is seen as one.
pub fn view(reply: &Value, p: &Params) -> Value {
    let mut series: Vec<&Value> = reply["series"]
        .as_array()
        .map(|a| a.iter().filter(|c| in_genre(c, p.genre)).collect())
        .unwrap_or_default();
    let airing_ids: HashSet<u64> = reply["airing"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| in_genre(c, p.genre))
                .map(id_of)
                .collect()
        })
        .unwrap_or_default();

    let sections: Vec<Section> = if !p.franchise.is_empty() {
        series.retain(|c| {
            str_of(c, "list_status") != "Dropped"
                && franchise_of(c).is_some_and(|(fid, _)| fid == p.franchise)
        });
        if series.iter().all(|c| release_of(c).is_some()) {
            series.sort_by_key(|c| release_of(c));
        }
        if series.is_empty() {
            vec![]
        } else {
            vec![Section {
                key: String::new(),
                title: String::new(),
                entries: series.iter().copied().map(Entry::Series).collect(),
                airing: false,
                dropped: false,
            }]
        }
    } else if p.arrange == "None" {
        if series.is_empty() {
            vec![]
        } else {
            vec![Section {
                key: String::new(),
                title: String::new(),
                entries: stack_entries(&series, p.group_franchises),
                airing: false,
                dropped: false,
            }]
        }
    } else {
        cut(&series, &airing_ids, p)
    };

    let structure: Vec<Value> = sections
        .iter()
        .map(|s| {
            let series_count: usize = s.entries.iter().map(|e| e.members().len()).sum();
            json!({
                "box": s.key,
                "title": s.title,
                "airing": s.airing,
                "dropped": s.dropped,
                "count": s.entries.len(),
                "series_count": series_count,
                "ids": s.entries.iter().map(|e| id_of(e.lead())).collect::<Vec<_>>(),
                "items": s.entries.iter().map(Entry::to_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    // The facts move with the clock ("Next episode in 4h 12m"); kept apart from the
    // structure, and the structure keyed by a hash, so the page's 30 s tick changes a few
    // labels and never rebuilds a section or a card (#289)
    let facts: Vec<String> = sections
        .iter()
        .map(|s| {
            let cards = s.flat_cards();
            if s.dropped {
                dropped_fact(&cards)
            } else {
                fact_of(&cards, p.now_secs)
            }
        })
        .collect();
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&structure)
            .unwrap_or_default()
            .hash(&mut h);
        h.finish().to_string()
    };
    json!({
        "key": key,
        "sections": structure,
        "facts": facts,
        "ids": series.iter().map(|c| id_of(c)).collect::<Vec<_>>(),
        "count": series.len(),
        "counts": reply["counts"].clone(),
    })
}

fn cut<'a>(series: &[&'a Value], ids: &HashSet<u64>, p: &Params) -> Vec<Section<'a>> {
    let airing: Vec<Entry<'a>> = series
        .iter()
        .copied()
        .filter(|c| ids.contains(&id_of(c)))
        .map(Entry::Series)
        .collect();
    let mut out: Vec<Section> = vec![];
    if !airing.is_empty() {
        out.push(Section {
            key: "Airing".into(),
            title: shown("Airing"),
            entries: airing,
            airing: true,
            dropped: false,
        });
    }
    let dropped: Vec<&Value> = series
        .iter()
        .copied()
        .filter(|c| str_of(c, "list_status") == "Dropped")
        .collect();
    let kept: Vec<&Value> = series
        .iter()
        .copied()
        .filter(|c| str_of(c, "list_status") != "Dropped")
        .collect();
    let entries = stack_entries(&kept, p.group_franchises);

    if p.arrange == "Season" {
        out.extend(season_sections(entries, ids, p.current_season));
    } else {
        let mut buckets: HashMap<String, Vec<Entry<'a>>> = HashMap::new();
        let mut order: Vec<String> = vec![];
        for e in entries {
            let c = e.lead();
            let key = match p.arrange {
                "Type" => type_of(c).to_string(),
                "Genre" => c["genres"][0].as_str().unwrap_or(NO_GENRE).to_string(),
                _ => state_of_entry(&e).to_string(),
            };
            buckets
                .entry(key.clone())
                .or_insert_with(|| {
                    order.push(key);
                    vec![]
                })
                .push(e);
        }
        if p.arrange == "WatchState" {
            order.sort_by_key(|k| state_rank(k));
        } else if let Some(i) = order.iter().position(|k| k == "On hold") {
            let k = order.remove(i);
            order.push(k);
        }
        for k in order {
            let entries = buckets.remove(&k).unwrap_or_default();
            // A genre is the provider's word ("Music" among them), never one of the boxes
            // `shown` names, so only the series with no genre get a translated title
            let title = match p.arrange {
                "Genre" if k == NO_GENRE => tr("library-view-no-genre", &[]),
                "Genre" => k.clone(),
                _ => shown(&k),
            };
            out.push(Section {
                airing: any_airing(&entries, ids),
                title,
                key: k,
                entries,
                dropped: false,
            });
        }
    }
    if !dropped.is_empty() {
        out.push(Section {
            key: "Dropped".into(),
            title: shown("Dropped"),
            entries: dropped.into_iter().map(Entry::Series).collect(),
            airing: false,
            dropped: true,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: u64, extra: Value) -> Value {
        let mut c = json!({ "id": id, "title": format!("S{id}"), "kind": "Show" });
        if let (Some(o), Some(e)) = (c.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        c
    }
    fn params(arrange: &'static str) -> Params<'static> {
        Params {
            arrange,
            group_franchises: true,
            genre: "",
            franchise: "",
            now_secs: 1000.0,
            current_season: "Fall 2026",
        }
    }
    fn titles(v: &Value) -> Vec<String> {
        v["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["title"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn airing_leads_dropped_closes_and_seasons_run_newest_first() {
        let reply = json!({
            "series": [
                card(1, json!({ "season": "Spring 2024", "year": 2024 })),
                card(2, json!({ "season": "Fall 2025", "year": 2025 })),
                card(3, json!({ "season": "Fall 2026", "year": 2026 })),
                card(4, json!({ "list_status": "Dropped", "episodes_on_disk": 3 })),
                card(5, json!({})),
            ],
            "airing": [card(3, json!({}))],
            "counts": { "all": 5 }
        });
        let v = view(&reply, &params("Season"));
        assert_eq!(
            titles(&v),
            ["Airing", "Fall 2025", "Spring 2024", "No date", "Dropped"]
        );
        assert_eq!(
            v["sections"][0]["ids"],
            json!([3]),
            "the current season's airing series is under Airing only"
        );
        assert_eq!(v["facts"][4], "3 files still on disk");
        assert_eq!(v["sections"][3]["box"], "No date");
        assert_eq!(v["sections"][1]["box"], "Fall 2025");
        assert_eq!(v["count"], 5);
    }

    #[test]
    fn franchise_of_two_collapses_into_a_stack_in_its_lead_section() {
        let f = json!({ "id": "7", "title": "Saga" });
        let reply = json!({
            "series": [
                card(1, json!({ "franchise": f, "start_date": "2020-04-01", "season": "Spring 2020", "watched": 3 })),
                card(2, json!({ "franchise": f, "start_date": "2017-01-01", "season": "Winter 2017", "watched": 12 })),
                card(3, json!({ "season": "Spring 2020", "year": 2020, "watched": 1 })),
            ],
            "airing": []
        });
        let v = view(&reply, &params("WatchState"));
        assert_eq!(titles(&v), ["In progress"]);
        assert_eq!(v["sections"][0]["count"], 2);
        assert_eq!(v["sections"][0]["series_count"], 3);
        let items = v["sections"][0]["items"].as_array().unwrap();
        assert_eq!(items[0]["kind"], "stack");
        assert_eq!(items[0]["franchise_id"], "7");
        assert_eq!(items[0]["title"], "Saga");
        assert_eq!(items[0]["id"], 1);
        assert_eq!(items[0]["count"], 2);
        assert_eq!(items[0]["ids"], json!([2, 1]));
        assert_eq!(items[1]["kind"], "series");
        assert_eq!(items[1]["id"], 3);
    }

    #[test]
    fn franchise_filter_shows_all_releases_unstacked_in_release_order() {
        let f = json!({ "id": "101", "title": "Girls und Panzer" });
        let reply = json!({
            "series": [
                card(1, json!({ "franchise": f, "start_date": "2015-11-21" })),
                card(2, json!({ "franchise": f, "start_date": "2012-10-09" })),
                card(3, json!({ "start_date": "2020-01-01" })),
            ],
            "airing": []
        });
        let mut p = params("WatchState");
        p.franchise = "101";
        let v = view(&reply, &p);
        assert_eq!(v["count"], 2);
        assert_eq!(v["sections"][0]["ids"], json!([2, 1]));
        assert_eq!(v["sections"][0]["items"][0]["kind"], "series");
        assert_eq!(v["sections"][0]["items"][1]["kind"], "series");
    }

    #[test]
    fn unstacked_when_group_franchises_is_off() {
        let f = json!({ "id": "101", "title": "Girls und Panzer" });
        let reply = json!({
            "series": [
                card(1, json!({ "franchise": f, "season": "Spring 2020" })),
                card(2, json!({ "franchise": f, "season": "Spring 2020" })),
            ],
            "airing": []
        });
        let mut p = params("Season");
        p.group_franchises = false;
        let v = view(&reply, &p);
        assert_eq!(v["sections"][0]["count"], 2);
        assert_eq!(v["sections"][0]["items"][0]["kind"], "series");
        assert_eq!(v["sections"][0]["items"][1]["kind"], "series");
    }

    #[test]
    fn a_franchise_without_a_usable_id_stands_alone() {
        let reply = json!({
            "series": [
                card(1, json!({ "franchise": { "id": "", "title": "A" }, "season": "Spring 2020" })),
                card(2, json!({ "franchise": { "id": "", "title": "B" }, "season": "Spring 2020" })),
                card(3, json!({ "franchise": { "title": "C" }, "season": "Spring 2020" })),
                card(4, json!({ "franchise": { "id": 7, "title": "D" }, "season": "Spring 2020" })),
            ],
            "airing": []
        });
        let v = view(&reply, &params("Season"));
        assert_eq!(titles(&v), ["Spring 2020"]);
        assert_eq!(v["sections"][0]["ids"], json!([1, 2, 3, 4]));
        for item in v["sections"][0]["items"].as_array().unwrap() {
            assert_eq!(item["kind"], "series");
        }
    }

    #[test]
    fn none_stacks_franchises_and_genre_filters_first() {
        let f = json!({ "id": "77", "title": "Duo" });
        let reply = json!({
            "series": [
                card(1, json!({ "franchise": f, "genres": ["Action"] })),
                card(2, json!({ "franchise": f, "genres": ["Action"] })),
                card(3, json!({ "genres": ["Drama"] })),
            ],
            "airing": []
        });
        let mut p = params("None");
        let v = view(&reply, &p);
        assert_eq!(v["sections"][0]["count"], 2);
        assert_eq!(v["sections"][0]["items"][0]["kind"], "stack");
        p.genre = "Drama";
        assert_eq!(view(&reply, &p)["ids"], json!([3]));
    }

    #[test]
    fn the_clock_moves_the_facts_and_not_the_key() {
        let reply = json!({ "series": [card(1, json!({ "season": "Fall 2025", "next_airing": { "at": 5000.0 } }))], "airing": [] });
        let mut p = params("Season");
        let a = view(&reply, &p);
        p.now_secs = 2000.0;
        let b = view(&reply, &p);
        assert_eq!(a["key"], b["key"]);
        assert_ne!(a["facts"], b["facts"]);
    }

    #[test]
    fn facts_say_what_the_count_does_not() {
        let a = card(1, json!({ "watched": 2 }));
        let b = card(2, json!({}));
        assert_eq!(fact_of(&[&a, &b], 0.0), "1 in progress");
        let c = card(3, json!({ "next_airing": { "at": 1000.0 + 3600.0 * 5.0 } }));
        assert_eq!(fact_of(&[&c], 1000.0), "Next episode in 5h 0m");
        let d = card(4, json!({ "watched_state": "CaughtUp" }));
        assert_eq!(fact_of(&[&d], 0.0), "All watched");
    }

    #[test]
    fn completed_stands_apart_from_caught_up() {
        let state = |extra: Value| {
            let mut c = card(1, extra);
            c["watched_state"] = json!("CaughtUp");
            state_of(&c)
        };
        assert_eq!(state(json!({ "status": "Finished" })), "Completed");
        let airing = json!({ "status": "Releasing", "total_episodes": 12, "cubes": "wwwff" });
        assert_eq!(state(airing), "Caught up");
        let endless = json!({ "status": "Releasing", "cubes": "www" });
        assert_eq!(state(endless), "Caught up");
        let season = json!({ "status": "Releasing", "total_episodes": 3, "cubes": "lll" });
        assert_eq!(state(season), "Completed");
        let between =
            json!({ "status": "Releasing", "cubes": "ll", "next_airing": { "episode": 1 } });
        assert_eq!(state(between), "Completed");
        let part =
            json!({ "status": "Finished", "total_episodes": 24, "watched": 3, "cubes": "lllggg" });
        assert_eq!(state(part), "Caught up");
        let upcoming = json!({ "status": "NotYetReleased", "total_episodes": 12, "watched": 0,
            "cubes": "ffffffffffff", "next_airing": { "episode": 1 } });
        assert_eq!(state(upcoming), "Caught up");
        let long = json!({ "status": "Releasing", "total_episodes": 1100, "watched": 450, "cubes": "w".repeat(400) });
        assert_eq!(state(long), "Caught up");
        let unmatched = json!({ "status": null, "distinct_episodes": 3 });
        assert_eq!(state(unmatched), "Caught up");
        let film = json!({ "status": "Finished", "total_episodes": 1, "watched": null, "distinct_episodes": 1 });
        assert_eq!(state(film), "Completed");
        let part_of_season = json!({ "status": "Releasing", "total_episodes": 10, "watched": null,
            "distinct_episodes": 3, "next_airing": { "episode": 1 } });
        assert_eq!(state(part_of_season), "Caught up");
        let cancelled = json!({ "status": "Cancelled", "total_episodes": 22, "total_is_estimate": true,
            "watched": null, "distinct_episodes": 3 });
        assert_eq!(state(cancelled), "Caught up");
        let recap = json!({ "status": "Releasing", "total_episodes": 12, "watched": null,
            "distinct_episodes": 12, "cubes": "lllllllllllf" });
        assert_eq!(state(recap), "Caught up");
        let mut listed = card(1, json!({ "list_status": "Completed" }));
        listed["watched_state"] = json!("Unknown");
        assert_eq!(state_of(&listed), "Completed");
    }

    #[test]
    fn a_franchise_is_completed_when_all_of_it_is() {
        let done = card(1, json!({ "list_status": "Completed" }));
        let mut next = card(2, json!({ "watched": 3 }));
        next["watched_state"] = json!("Behind");
        let stack = |members| Entry::Stack {
            franchise_id: "1".into(),
            title: "Example".into(),
            lead: &done,
            members,
        };
        assert_eq!(state_of_entry(&stack(vec![&done, &next])), "In progress");
        assert_eq!(state_of_entry(&stack(vec![&done])), "Completed");
        let mut untouched = card(3, json!({}));
        untouched["watched_state"] = json!("Unwatched");
        assert_eq!(state_of(&untouched), "Not started");
        assert_eq!(
            state_of_entry(&stack(vec![&done, &untouched])),
            "In progress"
        );
    }

    #[test]
    fn dropped_member_is_excluded_from_stacks_and_franchise_view() {
        let f = json!({ "id": "55", "title": "Trilogy" });
        let reply = json!({
            "series": [
                card(1, json!({ "franchise": f, "start_date": "2019-01-01", "season": "Winter 2019" })),
                card(2, json!({ "franchise": f, "start_date": "2020-01-01", "season": "Winter 2020" })),
                card(3, json!({ "franchise": f, "start_date": "2021-01-01", "season": "Winter 2021", "list_status": "Dropped" })),
            ],
            "airing": []
        });
        let v_season = view(&reply, &params("Season"));
        assert_eq!(v_season["sections"][0]["items"][0]["count"], 2);
        let v_none = view(&reply, &params("None"));
        assert_eq!(v_none["sections"][0]["items"][0]["count"], 2);
        let mut p_open = params("Season");
        p_open.franchise = "55";
        let v_open = view(&reply, &p_open);
        assert_eq!(v_open["count"], 2);
        assert_eq!(v_open["sections"][0]["ids"], json!([1, 2]));
    }

    #[test]
    fn old_season_is_not_marked_airing_by_a_stacks_sequel() {
        let f = json!({ "id": "88", "title": "LongRun" });
        let reply = json!({
            "series": [
                card(1, json!({ "franchise": f, "start_date": "2017-01-01", "season": "Winter 2017" })),
                card(2, json!({ "franchise": f, "start_date": "2026-10-01", "season": "Fall 2026" })),
            ],
            "airing": [card(2, json!({}))]
        });
        let v = view(&reply, &params("Season"));
        let winter = v["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["box"] == "Winter 2017")
            .unwrap();
        assert_eq!(winter["airing"], false);
    }
}
