//! The computer's library beside the phone's own (#1778). With "This phone" picked, a show
//! both hold is one tile that says it is also on the computer, a show only the computer
//! holds is a tile of its own that opens the computer's page, and a phone show's page gains
//! the episodes only the computer has, which stream from there. Each says where it lives
//! with a location tag; what is on the phone alone says nothing, as it always has.
//!
//! The same matching as the desktop's (`library::overlay::same_series`), over the snapshot
//! the worker thread last synced. Nothing of the computer's goes into the phone's core.

use std::collections::HashSet;

use anibeam_companion::api;
use anibeam_companion::store::{AniListCache, Cache};
use anibeam_core::SeriesCard;
use anibeam_core::library::overlay::same_series;

use crate::remote::Art;
use crate::{EpisodeLine, Tile};

fn holds_any(s: &api::Series) -> bool {
    !s.episodes.is_empty() || s.episodes_on_disk > 0
}

/// The computer's series this phone card is, when the computer holds some of it.
pub fn host_series<'a>(cache: &'a Cache, card: &SeriesCard) -> Option<&'a api::Series> {
    cache
        .snapshot
        .series
        .iter()
        .find(|s| holds_any(s) && same_series(card, s))
}

pub fn on_host(cache: &Cache) -> String {
    tr!("lib-place-on-host", device = cache.host.as_str())
}

pub fn also_on_host(cache: &Cache) -> String {
    tr!("lib-place-also-on-host", device = cache.host.as_str())
}

/// Tags the phone's tiles, built one per card in `cards`' order, and adds a tile for each
/// show only the computer holds that `query` matches. `all` is every phone card, so a show
/// the phone holds is never a second tile however the query cuts the phone's.
#[allow(clippy::too_many_arguments)]
pub fn library(
    mut tiles: Vec<Tile>,
    cards: &[&SeriesCard],
    all: &[SeriesCard],
    cache: Option<&Cache>,
    anilist: &AniListCache,
    art: &Art,
    now: i64,
    query: &str,
) -> Vec<Tile> {
    let Some(cache) = cache else {
        return tiles;
    };
    for (tile, card) in tiles.iter_mut().zip(cards) {
        if host_series(cache, card).is_some() {
            tile.place = also_on_host(cache).into();
        }
    }
    let theirs: HashSet<u64> = all
        .iter()
        .filter_map(|c| host_series(cache, c))
        .map(|s| s.id)
        .collect();
    let holding: HashSet<u64> = cache
        .snapshot
        .series
        .iter()
        .filter(|s| holds_any(s))
        .map(|s| s.id)
        .collect();
    let on_host = on_host(cache);
    tiles.extend(
        crate::remote::library(Some(cache), anilist, art, now, query)
            .into_iter()
            .filter(|t| {
                u64::try_from(t.id).is_ok_and(|id| holding.contains(&id) && !theirs.contains(&id))
            })
            .map(|mut t| {
                t.remote = true;
                t.place = on_host.clone().into();
                t
            }),
    );
    tiles
}

fn slot(l: &EpisodeLine) -> (i32, f32) {
    (l.season, l.number)
}

/// A phone show's page with the computer's episodes laid in: a row both hold says it is
/// also on the computer, and an episode only the computer holds takes the place of the
/// phone's absent row, or joins in number order, and streams from there. Not while picking
/// files to delete: those are the phone's own. A row the computer fills in is marked as
/// the phone's was, held for the mark sheet when a tracker keeps the show (`tracked`).
pub fn lines(
    mut phone: Vec<EpisodeLine>,
    host: Vec<EpisodeLine>,
    cache: &Cache,
    tracked: bool,
) -> Vec<EpisodeLine> {
    let (on, also) = (on_host(cache), also_on_host(cache));
    for theirs in host.into_iter().filter(|l| l.remote && l.file != 0) {
        let at = slot(&theirs);
        match phone.iter().position(|l| slot(l) == at && l.cube != 5) {
            // On the phone, or on its way there: the computer's copy is "also".
            Some(i) if (phone[i].file != 0 || phone[i].downloading) && !phone[i].remote => {
                phone[i].place = also.clone().into();
            }
            Some(i) if phone[i].file == 0 => {
                // The phone's own code, so the column reads one way down the page, and its
                // own mark, so holding the row still opens the mark sheet.
                phone[i] = EpisodeLine {
                    code: phone[i].code.clone(),
                    markable: phone[i].markable,
                    watched: phone[i].watched,
                    place: on.clone().into(),
                    ..theirs
                };
            }
            Some(_) => {}
            None => {
                let i = phone
                    .iter()
                    .position(|l| l.cube == 5 || slot(l) > at)
                    .unwrap_or(phone.len());
                // Not on the phone: only a tracker keeps its mark, as for an absent row.
                let markable = tracked && theirs.number >= 1.0 && theirs.season != 0;
                phone.insert(
                    i,
                    EpisodeLine {
                        place: on.clone().into(),
                        markable,
                        ..theirs
                    },
                );
            }
        }
    }
    phone
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(number: f32, file: i32, remote: bool, cube: i32) -> EpisodeLine {
        EpisodeLine {
            number,
            season: 1,
            file,
            remote,
            cube,
            ..Default::default()
        }
    }

    #[test]
    fn the_computers_episodes_fill_in_and_tag_the_phones() {
        let cache = Cache {
            host: "desk".into(),
            ..Default::default()
        };
        let mut phone = vec![
            line(1.0, 11, false, 4),
            line(2.0, 0, false, 3),
            line(5.0, 0, false, 5),
        ];
        phone[1].code = "EP 2".into();
        phone[1].markable = true;
        phone[1].watched = true;
        phone.insert(2, line(3.0, 0, false, 2));
        phone[2].downloading = true;
        let host = vec![
            line(1.0, 21, true, 2),
            line(2.0, 22, true, 2),
            line(3.0, 23, true, 2),
            line(4.0, 24, true, 2),
            line(4.5, 0, false, 2),
        ];
        let out = lines(phone, host, &cache, true);
        let got: Vec<(f32, i32, bool, bool)> = out
            .iter()
            .map(|l| (l.number, l.file, l.remote, l.place.is_empty()))
            .collect();
        assert_eq!(
            got,
            [
                (1.0, 11, false, false),
                (2.0, 22, true, false),
                (3.0, 0, false, false),
                (4.0, 24, true, false),
                (5.0, 0, false, true),
            ]
        );
        assert_eq!(out[0].place.as_str(), also_on_host(&cache));
        assert_eq!(out[1].place.as_str(), on_host(&cache));
        assert_eq!(
            out[1].code.as_str(),
            "EP 2",
            "a filled row keeps the phone's code"
        );
        assert!(
            out[1].markable && out[1].watched,
            "a filled row keeps the phone's mark"
        );
        assert!(out[3].markable, "a tracked show's new row takes a mark");
        let untracked = lines(vec![], vec![line(4.0, 24, true, 2)], &cache, false);
        assert!(!untracked[0].markable);
    }
}
