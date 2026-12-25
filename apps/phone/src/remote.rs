//! Another Anibeam's library, read from its tailnet snapshot, in the shapes the Slint pages
//! take. The phone never changes that library; its episodes stream from there.

use std::collections::HashMap;

use anibeam_companion::api::Airing;
use anibeam_companion::format;
use anibeam_companion::library::{self, Tile as LibraryTile};
use anibeam_companion::store::{AniListCache, Cache};
use slint::Image;

use crate::posters;
use crate::{CalDay, CalItem, EpisodeLine, EpisodeVersionLine, SeriesHead, Tile};

/// Decoded posters and their hues, by series id.
#[derive(Default)]
pub struct Art {
    pub posters: HashMap<u64, Image>,
    pub tones: HashMap<u64, Option<[u8; 3]>>,
}

impl Art {
    pub fn poster(&self, id: Option<u64>) -> (Image, bool) {
        match id.and_then(|id| self.posters.get(&id)) {
            Some(image) => (image.clone(), true),
            None => (Image::default(), false),
        }
    }

    pub fn tone(&self, id: u64) -> Option<[u8; 3]> {
        self.tones.get(&id).copied().flatten()
    }
}

fn id(series_id: Option<u64>) -> i32 {
    series_id
        .and_then(|id| i32::try_from(id).ok())
        .unwrap_or(-1)
}

fn tile(art: &Art, series_id: Option<u64>, title: &str) -> Tile {
    let (poster, has_poster) = art.poster(series_id);
    Tile {
        id: id(series_id),
        title: title.into(),
        poster,
        has_poster,
        initials: format::initials(title).into(),
        ..Default::default()
    }
}

fn code(a: &Airing) -> String {
    format::episode_code(a.season, a.episode)
}

fn library_tile(t: &LibraryTile, art: &Art, now: i64) -> Tile {
    let mut out = tile(art, Some(t.id), &t.title);
    if let Some(next) = &t.next {
        out.badge = code(next).into();
        out.ledger = format::countdown(next.at - now).into();
        out.ledger_tone = 1;
    } else if t.movie {
        out.ledger = if t.watched > 0 {
            tr!("remote-watched").into()
        } else {
            tr!("remote-movie").into()
        };
    } else if let Some(total) = t.total.filter(|n| *n > 0) {
        out.ledger = tr!(
            "remote-watched-of",
            done = t.watched.min(total).to_string(),
            total = total.to_string()
        )
        .into();
    } else if t.on_disk > 0 {
        out.ledger = tr!("remote-on-disk", count = t.on_disk.to_string()).into();
    }
    out
}

/// The device's library as one grid, airing first, soonest first, then the most recently
/// active, narrowed by `query`.
pub fn library(
    cache: Option<&Cache>,
    anilist: &AniListCache,
    art: &Art,
    now: i64,
    query: &str,
) -> Vec<Tile> {
    let Some(cache) = cache else {
        return Vec::new();
    };
    let query = query.trim().to_lowercase();
    // The tiles come airing first already.
    library::tiles(cache, anilist, now)
        .iter()
        .filter(|t| query.is_empty() || t.title.to_lowercase().contains(&query))
        .map(|t| library_tile(t, art, now))
        .collect()
}

/// One series page: the band and the episode rows.
pub fn series(
    cache: Option<&Cache>,
    anilist: &AniListCache,
    art: &Art,
    series_id: u64,
    now: i64,
) -> Option<(SeriesHead, Vec<EpisodeLine>)> {
    let cache = cache?;
    let page = library::detail(cache, anilist, series_id, now)?;
    let (poster, has_poster) = art.poster(Some(series_id));
    let tone = art.tone(series_id);
    let movie = page.movie;

    let progress_text = if movie {
        let seen = page.episodes.iter().any(|e| e.watched) || page.watched > 0;
        if seen {
            tr!("remote-watched")
        } else {
            tr!("remote-not-watched-yet")
        }
    } else {
        match page.total.filter(|n| *n > 0) {
            Some(total) => tr!(
                "remote-watched-of",
                done = page.watched.min(total).to_string(),
                total = total.to_string()
            ),
            None if page.watched > 0 => {
                tr!("remote-watched-count", count = page.watched.to_string())
            }
            None => String::new(),
        }
    };

    let (season, missing) = missing_episodes(
        page.subscription.as_ref(),
        &page.episodes,
        page.upcoming.first(),
    );

    let head = SeriesHead {
        id: id(Some(series_id)),
        title: page.title.clone().into(),
        alt_title: page.alt_title.clone().unwrap_or_default().into(),
        // The computer's snapshot names the season in English ("Fall 2026"); the phone's
        // own page words it in the language the app speaks, and so does this one.
        facts: page
            .facts
            .iter()
            .map(|f| crate::seasons::localized(f))
            .collect::<Vec<_>>()
            .join("  ")
            .into(),
        poster,
        has_poster,
        initials: format::initials(&page.title).into(),
        band: posters::band(tone),
        ink: posters::ink(tone),
        next: page
            .upcoming
            .first()
            .map(|a| {
                let countdown = format::countdown_full(a.at - now);
                match a.season.filter(|s| *s > 1) {
                    Some(s) => tr!(
                        "remote-airs-in-season",
                        season = s.to_string(),
                        n = a.episode.to_string(),
                        countdown = countdown
                    ),
                    None => tr!(
                        "remote-airs-in",
                        n = a.episode.to_string(),
                        countdown = countdown
                    ),
                }
            })
            .unwrap_or_default()
            .into(),
        progress_text: progress_text.into(),
        ..Default::default()
    };
    // Play opens the first episode not watched yet, or the first of all when every one is.
    let next = page
        .episodes
        .iter()
        .find(|e| !e.watched && e.file.is_some());
    let up = next.or_else(|| page.episodes.iter().find(|e| e.file.is_some()));
    let head = match up.and_then(|e| Some((e, i32::try_from(e.file?).ok()?))) {
        Some((e, file)) => SeriesHead {
            play_file: file,
            play_remote: true,
            play_label: if movie {
                tr!("common-play").into()
            } else if next.is_some() {
                tr!("remote-play-episode", n = e.number.to_string()).into()
            } else {
                tr!("remote-watch-again", n = e.number.to_string()).into()
            },
            ..head
        },
        None => head,
    };

    let mut lines: Vec<((u32, f64), EpisodeLine)> = page
        .episodes
        .iter()
        .map(|e| {
            let title = e.title.clone().unwrap_or_else(|| {
                if movie {
                    page.title.clone()
                } else {
                    tr!("common-episode-n", n = e.number.to_string())
                }
            });
            let line = EpisodeLine {
                code: e.code.clone().into(),
                title: title.into(),
                date: e.aired_at.map(format::day_month).unwrap_or_default().into(),
                // A host too old to stream lists no files; the row says what to do.
                note: if e.file.is_none() {
                    tr!("remote-update-host")
                } else {
                    String::new()
                }
                .into(),
                note_kind: 0,
                cube: if e.watched { 0 } else { 2 },
                // Streamed from the other device, from a host that can.
                file: e.file.and_then(|f| i32::try_from(f).ok()).unwrap_or(0),
                picked: false,
                remote: e.file.is_some(),
                versions: version_lines(e),
                // Its slot, so a phone page can lay it beside its own rows.
                number: e.number as f32,
                season: e.season.unwrap_or(1) as i32,
                ..Default::default()
            };
            ((e.season.unwrap_or(1), e.number), line)
        })
        .collect();
    for n in &missing {
        let line = EpisodeLine {
            code: format::episode_code(Some(season), *n).into(),
            title: tr!("common-episode-n", n = n.to_string()).into(),
            date: tr!("remote-aired").into(),
            note: tr!("remote-missing").into(),
            note_kind: 2,
            cube: 3,
            file: 0,
            picked: false,
            remote: false,
            versions: Default::default(),
            number: *n as f32,
            season: season as i32,
            ..Default::default()
        };
        lines.push(((season, f64::from(*n)), line));
    }
    lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut lines: Vec<EpisodeLine> = lines.into_iter().map(|(_, l)| l).collect();
    for a in page.upcoming.iter().take(6) {
        let soon = a.at - now < 7 * 86_400;
        lines.push(EpisodeLine {
            code: code(a).into(),
            title: tr!("common-episode-n", n = a.episode.to_string()).into(),
            date: if soon {
                format::countdown(a.at - now)
            } else {
                format::day_month(a.at)
            }
            .into(),
            note: Default::default(),
            note_kind: 0,
            cube: 5,
            file: 0,
            picked: false,
            remote: false,
            versions: Default::default(),
            ..Default::default()
        });
    }
    Some((head, lines))
}

/// The season and numbers the rule lists as missing, aired and not on disk. The host names
/// the season its numbers are in (#1091); from an older host, `missing_season` works it out
/// (#1087). Only a next airing in that same season cuts the list short.
fn missing_episodes(
    sub: Option<&library::SubscriptionInfo>,
    episodes: &[library::DiskEpisode],
    next: Option<&Airing>,
) -> (u32, Vec<u32>) {
    let on_disk: Vec<(u32, u32)> = episodes
        .iter()
        .filter(|e| e.number.fract() == 0.0)
        .map(|e| (e.season.unwrap_or(1), e.number as u32))
        .collect();
    let season = sub
        .and_then(|s| s.missing_season)
        .unwrap_or_else(|| missing_season(episodes, next));
    let next_number = next
        .filter(|a| a.season.unwrap_or(1) == season)
        .map(|a| a.episode);
    let missing = sub
        .iter()
        .flat_map(|s| s.missing.iter().copied())
        .filter(|n| !on_disk.contains(&(season, *n)) && next_number.is_none_or(|next| *n < next))
        .collect();
    (season, missing)
}

/// The season the missing numbers of a host that does not name it belong to: the one airing
/// next, the way its row is coded, else the one season every file is in. Files across
/// several seasons, or none, leave them in the first, since such a host counts every
/// season's numbers together. Specials (season 0) never decide it.
fn missing_season(episodes: &[library::DiskEpisode], next: Option<&Airing>) -> u32 {
    if let Some(a) = next {
        return a.season.unwrap_or(1);
    }
    let mut seasons = episodes
        .iter()
        .map(|e| e.season.unwrap_or(1))
        .filter(|s| *s > 0);
    match seasons.next() {
        Some(first) if seasons.all(|s| s == first) => first,
        _ => 1,
    }
}

/// The versions the other device keeps of an episode, streamed from there at a tap.
fn version_lines(e: &library::DiskEpisode) -> slint::ModelRc<EpisodeVersionLine> {
    let list: Vec<(u64, String)> = e
        .versions
        .iter()
        .map(|v| (v.file, v.label.clone()))
        .collect();
    crate::versions::model(crate::versions::offered(&list, |_| true))
}

/// The calendar's window around `now` on the computer, in air order.
fn cal_entries(
    cache: &Cache,
    anilist: &AniListCache,
    now: i64,
) -> Vec<anibeam_companion::calendar::Entry> {
    use anibeam_companion::calendar;
    let today = calendar::today(now);
    let from = calendar::midnight(today - chrono::Days::new(crate::phone::CAL_BACK as u64));
    let to = calendar::midnight(
        today + chrono::Days::new((crate::phone::CAL_DAYS - crate::phone::CAL_BACK) as u64),
    );
    calendar::entries(cache, anilist, from, to, now)
}

/// One calendar row for an entry. Home's list spans days, so `with_day` names the day.
fn cal_item(
    e: &anibeam_companion::calendar::Entry,
    art: &Art,
    now: i64,
    next_at: Option<i64>,
    with_day: bool,
) -> CalItem {
    use anibeam_companion::calendar::{self, State};
    let (poster, has_poster) = art.poster(e.series_id);
    let (state, when) = match e.state {
        State::Upcoming => (0, format::countdown(e.at - now)),
        State::OnDisk => (1, tr!("remote-on-computer")),
        State::Missing => (2, tr!("remote-out", ago = format::ago(now - e.at))),
    };
    let episode = match e.season {
        Some(s) if s > 1 => tr!(
            "remote-season-episode",
            season = s.to_string(),
            n = e.episode.to_string()
        ),
        _ => tr!("common-episode-n", n = e.episode.to_string()),
    };
    CalItem {
        id: id(e.series_id),
        title: e.title.clone().into(),
        poster,
        has_poster,
        initials: format::initials(&e.title).into(),
        time: format::clock(e.at).into(),
        episode: if with_day {
            tr!(
                "phone-episode-day",
                episode = episode,
                day = crate::phone::day_word(calendar::today(e.at), calendar::today(now))
            )
        } else {
            episode
        }
        .into(),
        when: when.into(),
        state,
        soonest: Some(e.at) == next_at,
        remote: true,
    }
}

/// The computer's calendar over the same days as this phone's, from its cached snapshot:
/// what it has on disk, what aired and it lacks, and what is still to air.
pub fn calendar(
    cache: Option<&Cache>,
    anilist: &AniListCache,
    art: &Art,
    now: i64,
) -> Vec<(CalDay, Vec<CalItem>)> {
    let Some(cache) = cache else {
        return crate::phone::days_of(Vec::new(), now);
    };
    let entries = cal_entries(cache, anilist, now);
    let next_at = entries.iter().map(|e| e.at).find(|at| *at > now);
    let timed = entries
        .iter()
        .map(|e| (e.at, cal_item(e, art, now, next_at, false)))
        .collect();
    crate::phone::days_of(timed, now)
}

/// Home from the computer's snapshot, for a phone whose default library is the computer's
/// (#1773): the next to air as the hero, the few after it, and two shelves, the
/// started shows most recently active and the ones added most recently. The snapshot says
/// when a show was last active (added, a new file or watched), not when it was last
/// watched, so that shelf is titled "Recently active".
/// None without a snapshot, so Home keeps to this phone.
pub fn home(
    cache: Option<&Cache>,
    anilist: &AniListCache,
    art: &Art,
    now: i64,
) -> Option<crate::phone::HomeView> {
    let cache = cache?;
    let tiles = library::tiles(cache, anilist, now);
    let series: HashMap<u64, &anibeam_companion::api::Series> =
        cache.snapshot.series.iter().map(|s| (s.id, s)).collect();

    let next = tiles
        .iter()
        .filter_map(|t| t.next.as_ref().map(|a| (t, a)))
        .filter(|(_, a)| a.at > now)
        .min_by_key(|(t, a)| (a.at, t.id));
    let hero = next
        .map(|(t, a)| {
            let tone = art.tone(t.id);
            let (poster, has_poster) = art.poster(Some(t.id));
            crate::Hero {
                show: true,
                id: id(Some(t.id)),
                title: t.title.clone().into(),
                poster,
                has_poster,
                initials: format::initials(&t.title).into(),
                episode: format!("{}  {}", code(a), format::when(a.at, now)).into(),
                countdown: format::countdown(a.at - now).into(),
                band: posters::band(tone),
                ink: posters::ink(tone),
            }
        })
        .unwrap_or_default();
    let hero_at = next.map(|(t, a)| (Some(t.id), a.at));

    let entries = cal_entries(cache, anilist, now);
    let next_at = entries.iter().map(|e| e.at).find(|at| *at > now);
    let timed = entries
        .iter()
        .map(|e| (e.at, cal_item(e, art, now, next_at, false)))
        .collect();
    let calendar = crate::phone::days_of(timed, now);
    // The hero is the next to air; the list leaves it out rather than say it twice. Shows
    // that are only subscribed to stay on Calendar: they have no page to open, and one could
    // air before the hero, which is always a show in the library.
    let coming = entries
        .iter()
        .filter(|e| e.series_id.is_some())
        .filter(|e| e.at > now && Some((e.series_id, e.at)) != hero_at)
        .take(crate::phone::COMING)
        .map(|e| cal_item(e, art, now, next_at, true))
        .collect();

    let shelf = |mut picked: Vec<(&LibraryTile, i64)>| -> Vec<crate::Tile> {
        picked.sort_by_key(|(t, at)| (std::cmp::Reverse(*at), t.id));
        picked
            .into_iter()
            .take(crate::phone::SHELF)
            .map(|(t, at)| {
                let mut out = tile(art, Some(t.id), &t.title);
                out.ledger = format::ago(now - at).into();
                out
            })
            .collect()
    };
    let watched = shelf(
        tiles
            .iter()
            .filter(|t| t.watched > 0)
            .filter_map(|t| series.get(&t.id).map(|s| (t, s.latest_activity_at)))
            .collect(),
    );
    let added = shelf(
        tiles
            .iter()
            .filter_map(|t| series.get(&t.id).map(|s| (t, s.added_at)))
            .collect(),
    );

    Some(crate::phone::HomeView {
        hero,
        watched,
        downloaded: added,
        calendar,
        coming,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(
        id: u64,
        next_in: Option<i64>,
        progress: u32,
        added_at: i64,
        latest: i64,
        now: i64,
    ) -> anibeam_companion::api::Series {
        anibeam_companion::api::Series {
            id,
            title: format!("Show {id}"),
            progress: Some(progress),
            episodes_on_disk: 1,
            next_airing: next_in.map(|d| Airing {
                episode: 3,
                season: None,
                at: now + d,
            }),
            added_at,
            latest_activity_at: latest,
            ..Default::default()
        }
    }

    /// #1773: Home from the computer: the next to air leads, the list after it leaves it
    /// out, the watched shelf is the shows with progress by last activity, the added shelf
    /// every show by when it came.
    #[test]
    fn home_from_the_computer_leads_with_its_next_to_air() {
        let now = 1_800_000_000;
        let mut cache = Cache {
            synced_at: now - 60,
            ..Default::default()
        };
        cache.snapshot.series = vec![
            show(1, Some(3_600), 2, 100, 500, now),
            show(2, None, 0, 300, 300, now),
            show(3, Some(7_200), 1, 200, 900, now),
        ];
        // Airs before the hero, with no show in the library to open: Calendar's alone.
        let fixture: anibeam_companion::api::Snapshot = serde_json::from_str(include_str!(
            "../../../crates/host-api/fixtures/snapshot.json"
        ))
        .unwrap();
        let mut followed = fixture.subscriptions[0].clone();
        followed.enabled = true;
        followed.series_id = None;
        followed.next_airing = Some(Airing {
            episode: 1,
            season: None,
            at: now + 1_800,
        });
        cache.snapshot.subscriptions = vec![followed];
        let home = home(Some(&cache), &AniListCache::default(), &Art::default(), now).unwrap();
        assert!(home.hero.show);
        assert_eq!(home.hero.id, 1);
        let coming: Vec<i32> = home.coming.iter().map(|c| c.id).collect();
        assert_eq!(coming, [3]);
        assert!(home.coming.iter().all(|c| c.remote));
        let ids = |tiles: &[crate::Tile]| tiles.iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids(&home.watched), [3, 1]);
        assert_eq!(ids(&home.downloaded), [2, 3, 1]);
        assert_eq!(home.calendar.len(), crate::phone::CAL_DAYS);
    }

    #[test]
    fn no_snapshot_leaves_home_to_the_phone() {
        assert!(home(None, &AniListCache::default(), &Art::default(), 0).is_none());
    }

    fn on_disk(season: Option<u32>, number: f64) -> library::DiskEpisode {
        library::DiskEpisode {
            season,
            number,
            code: format::episode_code(season, number as u32),
            watched: false,
            title: None,
            aired_at: None,
            file: Some(1),
            versions: Vec::new(),
        }
    }

    #[test]
    fn missing_episodes_belong_to_the_season_airing_now() {
        let files = [on_disk(Some(3), 1.0), on_disk(Some(3), 7.0)];
        let next = Airing {
            episode: 16,
            season: Some(3),
            at: 0,
        };
        assert_eq!(missing_season(&files, Some(&next)), 3);
        assert_eq!(missing_season(&files, None), 3);
        assert_eq!(missing_season(&[on_disk(None, 1.0)], None), 1);
        assert_eq!(missing_season(&[], None), 1);
        // A next airing that names no season is the first.
        let unnamed = Airing {
            season: None,
            ..next
        };
        assert_eq!(missing_season(&files, Some(&unnamed)), 1);
        // Several seasons, or only specials, leave the first.
        let mixed = [on_disk(Some(1), 10.0), on_disk(Some(2), 5.0)];
        assert_eq!(missing_season(&mixed, None), 1);
        let specials = [on_disk(None, 1.0), on_disk(Some(0), 1.0)];
        assert_eq!(missing_season(&specials, None), 1);
    }

    /// Each row of a computer's page knows its slot, so a phone page holding the same
    /// show lays it beside its own row rather than piling every row on one slot.
    #[test]
    fn a_computers_rows_carry_their_slot() {
        let snapshot: anibeam_companion::api::Snapshot = serde_json::from_str(include_str!(
            "../../../crates/host-api/fixtures/snapshot.json"
        ))
        .unwrap();
        let show = snapshot
            .series
            .iter()
            .find(|s| s.episodes.len() > 1)
            .unwrap();
        let (id, want): (u64, Vec<(i32, f32)>) = (
            show.id,
            show.episodes
                .iter()
                .map(|e| (e.season.unwrap_or(1) as i32, e.number as f32))
                .collect(),
        );
        let cache = Cache {
            snapshot,
            ..Default::default()
        };
        let (_, lines) = series(
            Some(&cache),
            &AniListCache::default(),
            &Art::default(),
            id,
            0,
        )
        .unwrap();
        let got: Vec<(i32, f32)> = lines
            .iter()
            .filter(|l| l.cube != 5)
            .map(|l| (l.season, l.number))
            .collect();
        for slot in &want {
            assert!(got.contains(slot), "{slot:?} missing from {got:?}");
        }
    }

    fn rule(missing: Vec<u32>, missing_season: Option<u32>) -> library::SubscriptionInfo {
        library::SubscriptionInfo {
            missing,
            missing_season,
        }
    }

    #[test]
    fn the_hosts_season_places_the_missing_numbers() {
        // S01E01-10 and S02E01-04 on disk; the host says 5 is missing in season 2
        let mut files: Vec<_> = (1..=10).map(|n| on_disk(Some(1), n as f64)).collect();
        files.extend((1..=4).map(|n| on_disk(Some(2), n as f64)));
        let sub = rule(vec![5], Some(2));
        assert_eq!(missing_episodes(Some(&sub), &files, None), (2, vec![5]));
        // a next airing in another season does not cut season 2's list
        let next = Airing {
            episode: 1,
            season: Some(3),
            at: 0,
        };
        assert_eq!(
            missing_episodes(Some(&sub), &files, Some(&next)),
            (2, vec![5])
        );
        // one in the same season drops what has not aired yet
        let sub = rule(vec![5, 6, 7], Some(2));
        let next = Airing {
            episode: 7,
            season: Some(2),
            at: 0,
        };
        assert_eq!(
            missing_episodes(Some(&sub), &files, Some(&next)),
            (2, vec![5, 6])
        );
        // an older host names no season: the guess decides, as before
        let sub = rule(vec![5], None);
        assert_eq!(missing_episodes(Some(&sub), &files, None), (1, Vec::new()));
    }
}
