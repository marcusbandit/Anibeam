//! The rest of a search whose answer was cut short. A feed answers with one page of its
//! newest releases, so a show many groups post fills it before the early episodes come up
//! (#1714). Each group on a full page is then searched for by name, and a group whose own
//! page is full once more per resolution.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::future::Future;
use std::time::Duration;

use tokio::time::{Instant, timeout_at};

use super::endpoints::split_exclusions;
use super::kinds::FILTERED_RSS;
use super::refinement::{auto_resolution, build_refined_query};
use super::titles::{RES_RE, poster_of};
use anibeam_contract::{CoreError, Release};

/// An answer this long is taken for a full page. Feeds hand out 50, 75 or 100.
const FULL_PAGE: usize = 50;

/// The biggest page a single feed hands out. A source that joins several feeds answers more,
/// and how much more says nothing about the next answer.
const BIG_PAGE: usize = 100;

/// The most searches one answer may lead to. They go out a pace apart, so each one is a
/// wait for the person searching.
const MOST: usize = 8;

/// How long those searches may take together. What was found by then is the answer.
pub const LONGEST: Duration = Duration::from_secs(15);

/// Group searches in a row that add nothing before the page is suspected to have held
/// everything. A group that started late has all its releases on the page, so a search by
/// resolution, which every group is in, then settles it. With no such search to make, the
/// groups still queued are searched.
const IDLE: usize = 2;

/// How many releases a full page of `query` has from a source of `kind`. Excluded words are
/// taken out of most answers after they arrive, so with one a page counts as full at half the
/// size. A filtered-rss source leaves them out itself.
pub fn full_page(query: &str, kind: &str) -> usize {
    if kind == FILTERED_RSS || split_exclusions(query).1.is_empty() {
        FULL_PAGE
    } else {
        FULL_PAGE / 2
    }
}

/// A first answer with what the narrower searches added after it.
#[derive(Clone, Debug, Default)]
pub struct Deeper {
    pub items: Vec<Release>,
    /// The searches that added something.
    pub searches: Vec<String>,
    /// The first page was booked on its source's pace already, so nothing books it again.
    pub booked: bool,
}

/// One search still to make. One that names a group already is only split by resolution.
struct Next {
    query: String,
    grouped: bool,
    /// The group this search adds, as titles carry it.
    group: Option<String>,
}

/// The tokens `of` finds on `items`, the one most of them carry first.
fn common(items: &[Release], of: impl Fn(&Release) -> Option<String>) -> Vec<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for token in items.iter().filter_map(of) {
        *counts.entry(token).or_default() += 1;
    }
    let mut tokens: Vec<(String, usize)> = counts.into_iter().collect();
    tokens.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    tokens.into_iter().map(|(token, _)| token).collect()
}

/// The searches that split `items`: by group, then by resolution when that leaves releases no
/// group search covers, which are those with no group in front and those of a group `query`
/// names already. A show's own name may start with a bracket, so only a bracket that leads
/// the titles counts as a group.
fn narrower(query: &str, items: &[Release], grouped: bool) -> Vec<Next> {
    let asked = query.to_lowercase();
    let group = |it: &Release| {
        poster_of(&it.title).filter(|g| !grouped && !asked.contains(&g.to_lowercase()))
    };
    let mut next: Vec<Next> = common(items, group)
        .into_iter()
        .map(|g| Next {
            query: format!("{g} {query}"),
            grouped: true,
            group: Some(g),
        })
        .collect();
    if items.iter().any(|it| group(it).is_none()) {
        next.extend(by_resolution(query, items, grouped));
    }
    next
}

/// The searches that split `items` by resolution, none when `query` names one.
fn by_resolution(query: &str, items: &[Release], grouped: bool) -> Vec<Next> {
    if RES_RE.is_match(&split_exclusions(query).0) {
        return Vec::new();
    }
    let resolution = |it: &Release| RES_RE.find(&it.title).map(|m| m.as_str().to_lowercase());
    common(items, resolution)
        .into_iter()
        .map(|r| Next {
            query: build_refined_query(query, &[r], items),
            grouped,
            group: None,
        })
        .collect()
}

/// What tells releases apart across answers. An indexer may write a new download link into
/// every answer, so two links with one title and size are one release. A magnet names its
/// torrent.
fn key(it: &Release) -> (String, String) {
    if it.link.starts_with("magnet:") {
        (it.link.clone(), String::new())
    } else {
        (it.title.clone(), it.size.clone())
    }
}

/// `items`, and when they are a full page what the narrower searches add after them, each
/// release once. `search` asks the source that answered. One that fails ends the asking,
/// since a source that turns a request away should not be sent more, and what was found
/// by then stays.
///
/// `page` is what `full_page` says of the query and the source.
///
/// `one_resolution` is for a list the auto-resolution step narrows afterwards. The resolution
/// it would pick on the first page is then the only one searched for, so a lone older release
/// in a higher one cannot push out the rest.
pub async fn deepen<F, Fut>(
    query: &str,
    items: Vec<Release>,
    page: usize,
    one_resolution: bool,
    search: F,
) -> Deeper
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Vec<Release>, CoreError>>,
{
    deepen_within(LONGEST, query, items, page, one_resolution, search).await
}

async fn deepen_within<F, Fut>(
    longest: Duration,
    query: &str,
    items: Vec<Release>,
    page: usize,
    one_resolution: bool,
    search: F,
) -> Deeper
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Vec<Release>, CoreError>>,
{
    let mut out = Deeper {
        items,
        ..Deeper::default()
    };
    if out.items.len() < page {
        return out;
    }
    let until = Instant::now() + longest;
    let source = out.items[0].source.clone();
    let auto = one_resolution
        .then(|| auto_resolution(query, &out.items))
        .filter(|auto| !auto.token.is_empty());
    // With a resolution picked, one search in it often holds everything.
    let (mut queue, mut by_res) = match &auto {
        Some(auto) => (
            VecDeque::from([Next {
                query: auto.query.clone(),
                grouped: false,
                group: None,
            }]),
            VecDeque::new(),
        ),
        None => (
            VecDeque::from(narrower(query, &out.items, false)),
            VecDeque::from(by_resolution(query, &out.items, false)),
        ),
    };
    let mut seen: HashSet<(String, String)> = out.items.iter().map(key).collect();
    let mut asked: HashSet<String> = HashSet::new();
    let mut idle = 0;
    let mut settling = false;
    // The source finds nothing for a resolution, so no search names one.
    let mut no_resolutions = false;
    // The source answers a group's name with other groups, so no search names one.
    let mut no_groups = false;
    let mut longest = out.items.len();
    let shortened = page < FULL_PAGE;
    while asked.len() < MOST {
        // A queue that ran out on an idle search leaves the resolutions to ask for.
        if queue.is_empty() && idle > 0 {
            queue.append(&mut by_res);
        }
        let Some(next) = queue.pop_front() else { break };
        if !asked.insert(next.query.clone()) {
            continue;
        }
        let found = match timeout_at(until, search(next.query.clone())).await {
            Ok(Ok(found)) => found,
            Ok(Err(e)) => {
                tracing::debug!("the rest of a full page was not read: {e}");
                break;
            }
            Err(_) => break,
        };
        // A source that has handed out more than this had more room on the page. Excluded
        // words leave every answer short by its own number.
        let full = found.len() >= page && (shortened || found.len() >= longest.min(BIG_PAGE));
        longest = longest.max(found.len());
        // Mostly other groups' releases: the source does not search by a group's name, and
        // each further group would answer the same. What it found is still kept, and the
        // resolutions are still asked.
        let stray = next.group.as_ref().is_some_and(|group| {
            let its = found
                .iter()
                .filter(|it| poster_of(&it.title).as_ref() == Some(group));
            its.count() * 2 < found.len()
        });
        match &auto {
            _ if stray => {}
            // Fewer than the first page already had: the source did not take the resolution
            // as a word to search for, so its groups are searched without it.
            Some(auto) if asked.len() == 1 => {
                if full || found.len() < auto.items.len() {
                    let all = [auto.items.as_slice(), &found].concat();
                    no_resolutions = !full;
                    let of = if full { &next.query } else { query };
                    queue.extend(narrower(of, &all, false));
                }
            }
            _ if full => {
                queue.extend(narrower(&next.query, &found, next.grouped));
            }
            _ => {}
        }
        if no_resolutions {
            queue.retain(|n| !RES_RE.is_match(&split_exclusions(&n.query).0));
        }
        if stray && !no_groups {
            no_groups = true;
            queue.append(&mut by_res);
        }
        if no_groups {
            queue.retain(|n| !n.grouped);
        }
        let picked = |it: &Release| {
            auto.as_ref().is_none_or(|auto| {
                auto_resolution("", std::slice::from_ref(it)).token == auto.token
            })
        };
        let before = out.items.len();
        for mut it in found {
            if picked(&it) && seen.insert(key(&it)) {
                if it.source.is_empty() {
                    it.source.clone_from(&source);
                }
                out.items.push(it);
            }
        }
        if out.items.len() > before {
            out.searches.push(next.query);
            idle = 0;
            continue;
        }
        idle += 1;
        // A full page that adds nothing is the first one again, which settles nothing.
        if settling && idle > IDLE && !full {
            break;
        }
        if idle == IDLE && !by_res.is_empty() {
            settling = true;
            for next in by_res.drain(..).rev() {
                queue.push_front(next);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// `deepen` on a source that takes excluded words out after the answer arrives.
    async fn deepen<F, Fut>(query: &str, items: Vec<Release>, one: bool, search: F) -> Deeper
    where
        F: Fn(String) -> Fut,
        Fut: Future<Output = Result<Vec<Release>, CoreError>>,
    {
        super::deepen(query, items, full_page(query, "rss"), one, search).await
    }

    fn release(group: &str, episode: usize, res: &str) -> Release {
        let title = format!("[{group}] Example Show - {episode:02} ({res})");
        serde_json::from_value(serde_json::json!({
            "link": format!("https://feed.example/{group}/{episode}/{res}"),
            "title": title,
        }))
        .unwrap()
    }

    /// A feed of `all`, newest first, that answers one page of what holds every word.
    fn page(all: &[Release], query: &str) -> Vec<Release> {
        all.iter()
            .filter(|it| query.split_whitespace().all(|w| it.title.contains(w)))
            .take(FULL_PAGE)
            .cloned()
            .collect()
    }

    /// What a search over `all` ends with, and the searches it took after the first.
    async fn run(all: &[Release], query: &str) -> (Vec<Release>, Vec<String>) {
        let asked = Mutex::new(Vec::new());
        let items = deepen(query, page(all, query), false, |q| {
            asked.lock().unwrap().push(q.clone());
            let found = page(all, &q);
            async move { Ok(found) }
        })
        .await
        .items;
        (items, asked.into_inner().unwrap())
    }

    fn feed(groups: &[&str], episodes: usize, versions: &[&str]) -> Vec<Release> {
        (1..=episodes)
            .rev()
            .flat_map(|e| {
                groups
                    .iter()
                    .flat_map(move |g| versions.iter().map(move |v| release(g, e, v)))
            })
            .collect()
    }

    #[tokio::test]
    async fn a_full_page_is_followed_by_a_search_for_each_group() {
        let all = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"]);
        assert!(
            !page(&all, "Example Show")
                .iter()
                .any(|it| it.title.contains("- 01"))
        );
        let (items, asked) = run(&all, "Example Show").await;
        assert_eq!(items.len(), all.len());
        assert_eq!(asked.len(), 3);
        assert!(asked.contains(&"[Lumen] Example Show".to_string()));
    }

    #[tokio::test]
    async fn a_group_with_a_full_page_of_its_own_is_searched_by_resolution() {
        let all = feed(&["Lumen"], 24, &["480p", "720p", "1080p"]);
        let (items, _) = run(&all, "Example Show").await;
        assert_eq!(items.len(), all.len());
    }

    #[tokio::test]
    async fn a_short_answer_is_left_alone() {
        let all = feed(&["Lumen", "Moss"], 9, &["1080p"]);
        let (items, asked) = run(&all, "Example Show").await;
        assert_eq!((items.len(), asked.len()), (18, 0));
    }

    #[tokio::test]
    async fn a_search_never_leads_to_more_than_the_most() {
        let groups: Vec<String> = (0..20).map(|n| format!("Group{n}")).collect();
        let groups: Vec<&str> = groups.iter().map(String::as_str).collect();
        let (_, asked) = run(&feed(&groups, 9, &["1080p"]), "Example Show").await;
        assert_eq!(asked.len(), MOST);
    }

    #[tokio::test]
    async fn a_source_that_turns_one_away_is_not_asked_again() {
        let all = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"]);
        let asked = Mutex::new(0);
        let items = deepen("Example Show", page(&all, "Example Show"), false, |_| {
            *asked.lock().unwrap() += 1;
            async { Err(CoreError::internal("busy")) }
        })
        .await
        .items;
        assert_eq!((items.len(), *asked.lock().unwrap()), (FULL_PAGE, 1));
    }

    #[tokio::test]
    async fn a_show_named_in_brackets_is_still_searched_by_group() {
        let all: Vec<Release> = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"])
            .into_iter()
            .map(|mut it| {
                it.title = it.title.replace("Example Show", "[Example Show]");
                it
            })
            .collect();
        let (items, asked) = run(&all, "[Example Show]").await;
        assert_eq!(items.len(), all.len());
        assert!(asked.contains(&"[Lumen] [Example Show]".to_string()));
    }

    #[tokio::test]
    async fn releases_with_no_group_are_searched_by_resolution() {
        let all: Vec<Release> = feed(&["Lumen"], 24, &["480p", "720p", "1080p"])
            .into_iter()
            .map(|mut it| {
                it.title = it.title.replace("[Lumen] ", "");
                it
            })
            .collect();
        let (items, _) = run(&all, "Example Show").await;
        assert_eq!(items.len(), all.len());
    }

    #[tokio::test]
    async fn a_release_under_a_new_link_is_the_same_release() {
        let all = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"]);
        let answers = Mutex::new(0);
        let items = deepen("Example Show", page(&all, "Example Show"), false, |q| {
            let n = {
                let mut answers = answers.lock().unwrap();
                *answers += 1;
                *answers
            };
            let mut found = page(&all, &q);
            for it in &mut found {
                it.link = format!("{}?answer={n}", it.link);
            }
            async move { Ok(found) }
        })
        .await
        .items;
        assert_eq!(items.len(), all.len());
    }

    #[tokio::test]
    async fn a_page_that_held_everything_is_soon_left_alone() {
        let first = feed(&["Lumen", "Moss", "Tern", "Wren"], 14, &["1080p"]);
        let asked = Mutex::new(0);
        let out = deepen("Example Show", first.clone(), false, |q| {
            *asked.lock().unwrap() += 1;
            let found: Vec<Release> = first
                .iter()
                .filter(|it| q.split_whitespace().all(|w| it.title.contains(w)))
                .take(10)
                .cloned()
                .collect();
            async move { Ok(found) }
        })
        .await;
        assert_eq!((out.items.len(), *asked.lock().unwrap()), (56, IDLE + 1));
        assert!(out.searches.is_empty());
    }

    #[tokio::test]
    async fn a_slow_source_is_cut_off_with_what_was_found() {
        let all = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"]);
        let short = Duration::from_millis(50);
        let first = page(&all, "Example Show");
        let out = deepen_within(short, "Example Show", first, FULL_PAGE, false, |_| async {
            tokio::time::sleep(Duration::from_secs(60)).await;
            Ok(Vec::new())
        })
        .await;
        assert_eq!(out.items.len(), FULL_PAGE);
    }

    #[tokio::test]
    async fn groups_that_started_late_do_not_hide_the_one_that_did_not() {
        let versions = ["360p", "480p", "540p", "720p", "1080p"];
        let mut all = feed(&["Moss", "Tern"], 12, &versions);
        all.retain(|it| !(1..8).any(|e| it.title.contains(&format!("- {e:02}"))));
        all.extend(feed(&["Lumen"], 12, &["1080p"]));
        let mut first = page(&all, "Example Show");
        first.extend(feed(&["Lumen"], 12, &["1080p"]).into_iter().take(1));
        let out = deepen("Example Show", first, false, |q| {
            let found = page(&all, &q);
            async move { Ok(found) }
        })
        .await;
        assert!(
            out.items
                .iter()
                .any(|it| it.title.contains("[Lumen] Example Show - 01"))
        );
    }

    #[test]
    fn a_page_with_words_taken_out_of_it_still_counts_as_full() {
        assert_eq!(full_page("Example Show", "rss"), FULL_PAGE);
        assert_eq!(full_page("Example Show -batch", "rss"), FULL_PAGE / 2);
        assert_eq!(full_page("Example Show -batch", FILTERED_RSS), FULL_PAGE);
    }

    /// `run` for a list whose resolution is picked afterwards.
    async fn run_picked(all: &[Release], query: &str) -> (Vec<Release>, Vec<String>) {
        let asked = Mutex::new(Vec::new());
        let out = deepen(query, page(all, query), true, |q| {
            asked.lock().unwrap().push(q.clone());
            let found = page(all, &q);
            async move { Ok(found) }
        })
        .await;
        let kept = auto_resolution(query, &out.items).items;
        (kept, asked.into_inner().unwrap())
    }

    #[tokio::test]
    async fn one_search_in_the_picked_resolution_is_often_enough() {
        let all = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"]);
        let (kept, asked) = run_picked(&all, "Example Show").await;
        assert_eq!(
            (kept.len(), asked),
            (27, vec!["Example Show 1080p".to_string()])
        );
    }

    #[tokio::test]
    async fn a_lone_release_in_a_higher_resolution_does_not_push_out_the_rest() {
        let mut all = feed(&["Lumen", "Moss", "Tern", "Wren"], 24, &["720p", "1080p"]);
        all.push(release("Lumen", 1, "2160p"));
        let (kept, _) = run_picked(&all, "Example Show").await;
        assert_eq!(kept.len(), 96);
    }

    #[tokio::test]
    async fn a_named_resolution_leaves_no_group_out() {
        let mut all = feed(&["Moss", "Tern"], 40, &["1080p"]);
        all.retain(|it| !(1..15).any(|e| it.title.contains(&format!("- {e:02}"))));
        all.extend(feed(&["Lumen"], 12, &["1080p"]));
        let mut first = page(&all, "1080p");
        first.push(release("Lumen", 12, "1080p"));
        let out = deepen("Example Show 1080p", first, false, |q| {
            let found = if q.contains("Lumen") {
                feed(&["Lumen"], 12, &["1080p"])
            } else {
                Vec::new()
            };
            async move { Ok(found) }
        })
        .await;
        assert!(
            out.items
                .iter()
                .any(|it| it.title.contains("[Lumen] Example Show - 01"))
        );
    }

    #[test]
    fn an_excluded_resolution_is_not_a_named_one() {
        let items = feed(&["Lumen"], 9, &["720p", "1080p"]);
        assert_eq!(by_resolution("Example Show -480p", &items, true).len(), 2);
    }

    #[tokio::test]
    async fn a_source_that_finds_no_resolution_is_searched_by_group_without_it() {
        let all = feed(&["Lumen", "Moss", "Tern"], 24, &["1080p"]);
        let out = deepen("Example Show", page(&all, "Example Show"), true, |q| {
            let found = if q.contains("1080p") {
                Vec::new()
            } else {
                page(&all, &q)
            };
            async move { Ok(found) }
        })
        .await;
        assert_eq!(out.items.len(), all.len());
    }

    #[tokio::test]
    async fn a_source_that_finds_no_resolution_is_asked_for_none_again() {
        let all = feed(&["Lumen", "Moss"], 24, &["480p", "720p", "1080p"]);
        let asked = Mutex::new(Vec::new());
        deepen("Example Show", page(&all, "Example Show"), true, |q| {
            let found = if RES_RE.is_match(&q) {
                Vec::new()
            } else {
                page(&all, &q)
            };
            asked.lock().unwrap().push(q);
            async move { Ok(found) }
        })
        .await;
        let asked = asked.into_inner().unwrap();
        assert_eq!(asked.iter().filter(|q| RES_RE.is_match(q)).count(), 1);
        assert_eq!(asked.len(), 3);
    }

    #[tokio::test]
    async fn a_source_that_ignores_a_group_is_not_asked_for_the_others() {
        let all = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"]);
        let asked = Mutex::new(Vec::new());
        deepen("Example Show", page(&all, "Example Show"), false, |q| {
            asked.lock().unwrap().push(q);
            let found = page(&all, "Example Show");
            async move { Ok(found) }
        })
        .await;
        let asked = asked.into_inner().unwrap();
        assert_eq!(asked.iter().filter(|q| q.contains('[')).count(), 1);
    }

    #[tokio::test]
    async fn a_source_that_ignores_a_group_is_still_searched_by_resolution() {
        let all = feed(&["Lumen", "Moss", "Tern"], 9, &["480p", "720p", "1080p"]);
        let out = deepen("Example Show", page(&all, "Example Show"), false, |q| {
            let words: String = q
                .split_whitespace()
                .filter(|w| !w.starts_with('['))
                .collect::<Vec<_>>()
                .join(" ");
            let found = page(&all, &words);
            async move { Ok(found) }
        })
        .await;
        assert_eq!(out.items.len(), all.len());
    }

    #[tokio::test]
    async fn a_source_that_finds_no_group_in_brackets_is_searched_by_resolution() {
        let all = feed(&["Lumen"], 24, &["480p", "720p", "1080p"]);
        let out = deepen("Example Show", page(&all, "Example Show"), false, |q| {
            let found = if q.contains('[') {
                Vec::new()
            } else {
                page(&all, &q)
            };
            async move { Ok(found) }
        })
        .await;
        assert_eq!(out.items.len(), all.len());
    }

    #[tokio::test]
    async fn the_first_page_again_does_not_end_the_search() {
        let mut first = feed(&["Moss", "Tern"], 30, &["1080p"]);
        first.truncate(FULL_PAGE);
        first.push(release("Lumen", 12, "1080p"));
        let out = deepen("Example Show", first.clone(), false, |q| {
            let found = if q.contains("[Lumen]") {
                feed(&["Lumen"], 12, &["1080p"])
            } else if q.contains('[') {
                Vec::new()
            } else {
                first.clone()
            };
            async move { Ok(found) }
        })
        .await;
        assert!(
            out.items
                .iter()
                .any(|it| it.title.contains("[Lumen] Example Show - 01"))
        );
    }

    #[tokio::test]
    async fn an_answer_shorter_than_the_first_page_is_all_there_is() {
        let all = feed(
            &["Lumen", "Moss", "Tern", "Wren", "Finch"],
            12,
            &["720p", "1080p"],
        );
        let asked = Mutex::new(0);
        let out = deepen("Example Show", all[..75].to_vec(), true, |q| {
            *asked.lock().unwrap() += 1;
            let found: Vec<Release> = all
                .iter()
                .filter(|it| q.split_whitespace().all(|w| it.title.contains(w)))
                .take(75)
                .cloned()
                .collect();
            async move { Ok(found) }
        })
        .await;
        let shown = auto_resolution("Example Show", &out.items).items.len();
        assert_eq!((shown, *asked.lock().unwrap()), (60, 1));
    }
}
