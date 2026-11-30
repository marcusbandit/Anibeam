-- TMDB, the third match provider (#1625) ------------------------------------
-- The films and the series TVmaze does not carry, matched by hand. A match
-- already lives in series.provider = 'tmdb' with tmdb_id and tmdb_kind, which
-- an export could always carry in; these are the records behind it, written
-- whole by every fetch the way tvmaze_shows is.

CREATE TABLE tmdb_titles (
    kind            TEXT NOT NULL,               -- 'tv' | 'movie'
    id              INTEGER NOT NULL,            -- the TMDB id, unique within its kind only
    name            TEXT,
    original_name   TEXT,                        -- set only when it differs from name
    url             TEXT,                        -- the title's page on themoviedb.org
    type            TEXT,                        -- a series' TMDB type: 'Scripted' | 'Miniseries' | ...
    language        TEXT,                        -- the original language's code
    genres          TEXT NOT NULL DEFAULT '[]',  -- JSON
    status          TEXT,                        -- TMDB's own: 'Returning Series' | 'Ended' | 'Released' | ...
    first_date      TEXT,                        -- YYYY-MM-DD: a series' first air date, a film's release
    last_date       TEXT,
    runtime         INTEGER,                     -- minutes: a film's, or a series' usual episode
    rating          REAL,                        -- already 0 to 10
    network         TEXT,                        -- a series' first network
    summary         TEXT,
    poster_url      TEXT,
    backdrop_url    TEXT,
    imdb            TEXT,
    fetched_at      INTEGER NOT NULL,
    PRIMARY KEY (kind, id)
);

CREATE TABLE tmdb_episodes (                     -- a series' numbered episodes; season 0's specials left out
    kind            TEXT NOT NULL DEFAULT 'tv' CHECK (kind = 'tv'),
    title_id        INTEGER NOT NULL,
    season          INTEGER NOT NULL,
    number          INTEGER NOT NULL,
    name            TEXT,
    airstamp        INTEGER,                     -- Unix seconds of the air date's midnight in UTC
    runtime         INTEGER,
    PRIMARY KEY (title_id, season, number),
    FOREIGN KEY (kind, title_id) REFERENCES tmdb_titles(kind, id) ON DELETE CASCADE
);

CREATE INDEX series_tmdb ON series(tmdb_id);

-- A TMDB match keeps anilist_id, mal_id and tvmaze_id NULL, so schedule notes
-- follow tmdb_id and tmdb_kind too: clearing a TMDB match or moving to another
-- title drops the notes written against the old one.
DROP TRIGGER schedule_notes_follow_match;
CREATE TRIGGER schedule_notes_follow_match
AFTER UPDATE OF anilist_id, mal_id, tvmaze_id, tmdb_id, tmdb_kind ON series
WHEN OLD.anilist_id IS NOT NEW.anilist_id
  OR OLD.mal_id IS NOT NEW.mal_id
  OR OLD.tvmaze_id IS NOT NEW.tvmaze_id
  OR OLD.tmdb_id IS NOT NEW.tmdb_id
  OR OLD.tmdb_kind IS NOT NEW.tmdb_kind
BEGIN
    DELETE FROM schedule_notes WHERE series_id = NEW.id;
END;
