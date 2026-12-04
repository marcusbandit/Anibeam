//! The rest of a search whose answer was cut short. A feed answers with one page of its
//! newest releases, so a show many groups post fills it before the early episodes come up
//! (#1714). Each group on a full page is then searched for by name, and a group whose own
//! page is full once more per resolution.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::future::Future;

use super::refinement::build_refined_query;
use super::titles::{RES_RE, poster_of};
use anibeam_contract::{CoreError, Release};

/// An answer this long is taken for a full page. Feeds hand out 50, 75 or 100.
pub const FULL_PAGE: usize = 50;

/// The most searches one answer may lead to. They go out a pace apart, so each one is a
/// wait for the person searching.
const MOST: usize = 8;

/// The searches that split `items`, the one most of them answer first: by group, or by
/// resolution when `query` already names a group. None when it names both.
fn narrower(query: &str, items: &[Release]) -> VecDeque<String> {
    let named = query.trim_start().starts_with('[');
    if named && RES_RE.is_match(query) {
        return VecDeque::new();
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for item in items {
        let token = if named {
            RES_RE.find(&item.title).map(|m| m.as_str().to_string())
        } else {
            poster_of(&item.title)
        };
        if let Some(token) = token {
            *counts.entry(token).or_default() += 1;
        }
    }
    let mut tokens: Vec<(String, usize)> = counts.into_iter().collect();
    tokens.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    tokens
        .into_iter()
        .map(|(token, _)| build_refined_query(query, &[token], items))
        .collect()
}

/// `items`, and when they are a full page what the narrower searches add to them, each
/// release once. `search` asks the source that answered. One that fails ends the asking,
/// since a source that turns a request away should not be sent more, and what was found
/// by then stays.
pub async fn deepen<F, Fut>(query: &str, mut items: Vec<Release>, search: F) -> Vec<Release>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Vec<Release>, CoreError>>,
{
    if items.len() < FULL_PAGE {
        return items;
    }
    let mut queue = narrower(query, &items);
    let mut seen: HashSet<String> = items.iter().map(|it| it.link.clone()).collect();
    for _ in 0..MOST {
        let Some(next) = queue.pop_front() else { break };
        let found = match search(next.clone()).await {
            Ok(found) => found,
            Err(e) => {
                tracing::debug!("the rest of a full page was not read: {e}");
                break;
            }
        };
        if found.len() >= FULL_PAGE {
            queue.extend(narrower(&next, &found));
        }
        items.extend(found.into_iter().filter(|it| seen.insert(it.link.clone())));
    }
    items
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
        .await;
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
        .await;
        assert_eq!((items.len(), *asked.lock().unwrap()), (FULL_PAGE, 1));
    }
}
