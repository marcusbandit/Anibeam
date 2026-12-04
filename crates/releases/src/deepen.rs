//! The rest of a search whose answer was cut short. A feed answers with one page of its
//! newest releases, so a show many groups post fills it before the early episodes come up
//! (#1714). Each group on a full page is then searched for by name, and a group whose own
//! page is full once more per resolution.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::future::Future;
use std::time::Duration;

use tokio::time::{Instant, timeout_at};

use super::endpoints::split_exclusions;
use super::refinement::build_refined_query;
use super::titles::{RES_RE, poster_of};
use anibeam_contract::{CoreError, Release};

/// An answer this long is taken for a full page. Feeds hand out 50, 75 or 100.
const FULL_PAGE: usize = 50;

/// The most searches one answer may lead to. They go out a pace apart, so each one is a
/// wait for the person searching.
const MOST: usize = 8;

/// How long those searches may take together. What was found by then is the answer.
pub const LONGEST: Duration = Duration::from_secs(15);

/// Group searches in a row that add nothing before the page is suspected to have held
/// everything. A group that started late has all its releases on the page, so a search by
/// resolution, which every group is in, then settles it.
const IDLE: usize = 2;

/// Whether `items` look like a full page of the answer to `query`. Excluded words are taken
/// out of most answers after they arrive, so with one a page counts as full at half the size.
pub fn is_full(query: &str, items: &[Release]) -> bool {
    let excludes = !split_exclusions(query).1.is_empty();
    items.len() >= if excludes { FULL_PAGE / 2 } else { FULL_PAGE }
}

/// A first answer with what the narrower searches added after it.
#[derive(Clone, Debug, Default)]
pub struct Deeper {
    pub items: Vec<Release>,
    /// The searches that added something.
    pub searches: Vec<String>,
}

/// One search still to make. One that names a group already is only split by resolution.
struct Next {
    query: String,
    grouped: bool,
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
        })
        .collect();
    if items.iter().any(|it| group(it).is_none()) {
        next.extend(by_resolution(query, items, grouped));
    }
    next
}

/// The searches that split `items` by resolution, none when `query` names one.
fn by_resolution(query: &str, items: &[Release], grouped: bool) -> Vec<Next> {
    if RES_RE.is_match(query) {
        return Vec::new();
    }
    let resolution = |it: &Release| RES_RE.find(&it.title).map(|m| m.as_str().to_lowercase());
    common(items, resolution)
        .into_iter()
        .map(|r| Next {
            query: build_refined_query(query, &[r], items),
            grouped,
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
pub async fn deepen<F, Fut>(query: &str, items: Vec<Release>, search: F) -> Deeper
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Vec<Release>, CoreError>>,
{
    deepen_within(LONGEST, query, items, search).await
}

async fn deepen_within<F, Fut>(
    longest: Duration,
    query: &str,
    items: Vec<Release>,
    search: F,
) -> Deeper
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Vec<Release>, CoreError>>,
{
    let mut out = Deeper {
        items,
        searches: Vec::new(),
    };
    if !is_full(query, &out.items) {
        return out;
    }
    let until = Instant::now() + longest;
    let source = out.items[0].source.clone();
    let mut queue = VecDeque::from(narrower(query, &out.items, false));
    let mut seen: HashSet<(String, String)> = out.items.iter().map(key).collect();
    let mut by_res = by_resolution(query, &out.items, false);
    let mut asked: HashSet<String> = HashSet::new();
    let mut idle = 0;
    while asked.len() < MOST {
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
        if is_full(&next.query, &found) {
            queue.extend(narrower(&next.query, &found, next.grouped));
        }
        let before = out.items.len();
        out.items.extend(
            found
                .into_iter()
                .filter(|it| seen.insert(key(it)))
                .map(|mut it| {
                    if it.source.is_empty() {
                        it.source.clone_from(&source);
                    }
                    it
                }),
        );
        if out.items.len() > before {
            out.searches.push(next.query);
            idle = 0;
        } else {
            idle += 1;
            if idle > IDLE || (idle == IDLE && by_res.is_empty()) {
                break;
            }
            if idle == IDLE {
                for next in by_res.drain(..).rev() {
                    queue.push_front(next);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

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
        let items = deepen(query, page(all, query), |q| {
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
        let items = deepen("Example Show", page(&all, "Example Show"), |_| {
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
        let items = deepen("Example Show", page(&all, "Example Show"), |q| {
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
        let out = deepen("Example Show", first.clone(), |_| {
            *asked.lock().unwrap() += 1;
            let found = first[..10].to_vec();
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
        let out = deepen_within(short, "Example Show", first, |_| async {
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
        let out = deepen("Example Show", first, |q| {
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
        let items = feed(&["Lumen"], 49, &["1080p"]);
        assert!(!is_full("Example Show", &items));
        assert!(is_full("Example Show -batch", &items));
    }
}
