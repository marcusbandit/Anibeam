-- The stats database (#2026): what was watched and what the app did, on this device.
-- It stands on its own. Nothing here is tied to a row of the library, so removing a show
-- there takes no hours out of the stats.

-- A show the library no longer holds and that was watched here, as it was the moment it
-- went. Stats reads its title, its length and its genres from this.
CREATE TABLE stats.gone_shows (
    id            INTEGER PRIMARY KEY,
    kind          TEXT NOT NULL,                 -- 'show' | 'movie'
    name          TEXT NOT NULL,                 -- the folder's name, the title of last resort
    provider      TEXT,
    anilist_id    INTEGER,
    mal_id        INTEGER,
    tvmaze_id     INTEGER,
    tmdb_id       INTEGER,
    tmdb_kind     TEXT,
    title_romaji  TEXT,
    title_english TEXT,
    title_native  TEXT,
    status        TEXT,                          -- the provider's own string
    episodes      INTEGER,
    duration      INTEGER,                       -- minutes
    genres        TEXT NOT NULL DEFAULT '[]',    -- JSON
    studio        TEXT,
    season        TEXT,
    year          INTEGER,
    cover_url     TEXT,
    gone_at       INTEGER NOT NULL
);

-- The watch log (#593): every finish of an episode, each with its own time. `how` is
-- 'played', 'marked' (by hand, Stats leaves it out), 'imported' or 'copied' (the history
-- from before the log). No row is ever unique: two finishes of one episode are two rows.
--
-- A finish belongs to a series of the library, or once that is gone to a gone show.
CREATE TABLE stats.watch_log (
    id            INTEGER PRIMARY KEY,
    profile_id    INTEGER NOT NULL DEFAULT 1,
    series_id     INTEGER,
    show_id       INTEGER REFERENCES gone_shows(id) ON DELETE CASCADE,
    episode_key   TEXT NOT NULL,
    at            INTEGER NOT NULL,
    how           TEXT NOT NULL,
    CHECK ((series_id IS NULL) <> (show_id IS NULL))
);
CREATE INDEX stats.watch_log_episode ON watch_log(series_id, episode_key, profile_id);
CREATE INDEX stats.watch_log_show ON watch_log(show_id) WHERE show_id IS NOT NULL;

-- The activity log: a ring, Info and above, the last 2000.
CREATE TABLE stats.events (
    seq           INTEGER PRIMARY KEY,
    at            INTEGER NOT NULL,
    level         TEXT NOT NULL,
    stage         TEXT NOT NULL,
    message       TEXT NOT NULL,
    job_id        INTEGER,
    job_kind      TEXT,
    job_phase     TEXT,
    body          TEXT NOT NULL,                 -- JSON EventBody
    plain         TEXT,
    plain_words   TEXT
);
