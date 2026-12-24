//! A made-up library for measuring what crosses the wire (#1919): invented titles built from
//! invented words, with the fields a matched library fills. The same seed gives the same
//! library, so numbers compare across runs.

use anibeam_host_api as wire;

const SYLLABLES: &[&str] = &[
    "ka", "ri", "mo", "ten", "sha", "lu", "vor", "ne", "zi", "pa", "do", "mei", "tor", "an", "su",
    "gel", "bri", "o", "fen", "yu",
];

const WORDS: &[&str] = &[
    "the", "of", "a", "and", "last", "first", "night", "door", "river", "glass", "letter",
    "promise", "storm", "garden", "return", "secret", "festival", "summer", "winter", "light",
    "shadow", "friend", "station", "song", "tower", "rain", "after", "before", "home", "road",
];

const GENRES: &[&str] = &[
    "Action",
    "Comedy",
    "Drama",
    "Fantasy",
    "Romance",
    "Sci-Fi",
    "Slice of Life",
    "Mystery",
    "Sports",
    "Horror",
    "Adventure",
    "Music",
];

const RUNS: &[u32] = &[12, 12, 13, 24, 25, 26, 12, 10, 11, 1, 6, 12];

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }

    fn name(&mut self) -> String {
        let mut word = String::new();
        for _ in 0..2 + self.below(2) {
            word.push_str(SYLLABLES[self.below(SYLLABLES.len())]);
        }
        let mut c = word.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default()
    }

    fn title(&mut self) -> String {
        (0..2 + self.below(3))
            .map(|_| self.name())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn words(&mut self) -> String {
        let mut s = (0..2 + self.below(5))
            .map(|_| WORDS[self.below(WORDS.len())])
            .collect::<Vec<_>>()
            .join(" ");
        if let Some(f) = s.get_mut(0..1) {
            f.make_ascii_uppercase();
        }
        s
    }
}

/// `n` made-up series.
pub fn library(n: usize) -> Vec<wire::Series> {
    let mut d = Dice(0x9E37_79B9_7F4A_7C15);
    let now = 1_790_000_000i64;
    (0..n as u64)
        .map(|i| {
            let id = 1000 + i * 7;
            let run = RUNS[d.below(RUNS.len())];
            let on_disk = 1 + d.below(run as usize) as u32;
            let progress = d.below(on_disk as usize + 1) as u32;
            let added = now - (d.below(3 * 365) as i64) * 86_400;
            let airing = d.chance(10);
            let title = d.title();
            let episodes = (1..=on_disk)
                .map(|n| wire::Episode {
                    key: n.to_string(),
                    file: Some(id * 100 + u64::from(n)),
                    number: f64::from(n),
                    code: format!("E{n:02}"),
                    title: d.chance(85).then(|| d.words()),
                    watched: n <= progress,
                    aired_at: Some(added - 86_400 * 7 * i64::from(on_disk - n)),
                    ..wire::Episode::default()
                })
                .collect();
            let upcoming: Vec<wire::Airing> = if airing {
                (1..=3)
                    .map(|k| wire::Airing {
                        episode: on_disk + k,
                        season: None,
                        at: now + 86_400 * 7 * i64::from(k),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let watched_at = (progress > 0).then(|| now - d.below(90) as i64 * 86_400);
            wire::Series {
                id,
                kind: if run == 1 {
                    wire::Kind::Movie
                } else {
                    wire::Kind::Show
                },
                titles: wire::Titles {
                    romaji: Some(title.clone()),
                    english: d.chance(60).then(|| format!("{} {}", d.words(), d.name())),
                    native: None,
                },
                title,
                status: Some(if airing { "Releasing" } else { "Finished" }.into()),
                format: Some(if run == 1 { "MOVIE" } else { "TV" }.into()),
                year: Some(1995 + d.below(32) as u32),
                season: Some(format!(
                    "{} {}",
                    ["Winter", "Spring", "Summer", "Fall"][d.below(4)],
                    1995 + d.below(32)
                )),
                anilist_id: Some(10_000 + i * 13),
                mal_id: d.chance(90).then(|| 1000 + i * 11),
                tvmaze_id: None,
                total_episodes: Some(run),
                episodes_on_disk: u64::from(on_disk),
                progress: Some(progress),
                next_airing: upcoming.first().cloned(),
                upcoming,
                poster: Some(format!("{:016x}", d.next())),
                episodes,
                added_at: added,
                latest_activity_at: watched_at.unwrap_or(added),
                resume: None,
                last_watched_at: watched_at,
                downloaded_at: Some(added),
                genres: (0..2 + d.below(3))
                    .map(|_| GENRES[d.below(GENRES.len())].to_string())
                    .collect(),
                score: Some(5.0 + d.below(45) as f64 / 10.0),
                my_score: d.chance(30).then(|| 1.0 + d.below(10) as f64),
            }
        })
        .collect()
}

/// The same library after one more episode of the series at `index` was watched.
pub fn watch_one(series: &mut [wire::Series], index: usize) {
    let s = &mut series[index];
    let at = s.latest_activity_at + 3600;
    if let Some(e) = s.episodes.iter_mut().find(|e| !e.watched) {
        e.watched = true;
    }
    s.progress = Some(s.progress.unwrap_or(0) + 1);
    s.latest_activity_at = at;
    s.last_watched_at = Some(at);
}
