-- MyAnimeList's community score (#1654) -------------------------------------
-- Read keyless from Jikan's anime/{id} by a match or a refresh of a series
-- with a MAL id, and kept by that id the way imdb_ratings keeps IMDb's. The
-- series page shows it beside the AniList and IMDb scores. A row with a null
-- score is an answer: MyAnimeList has no score for that anime yet.
--
-- Numbered 0034 so #1652's 0033 can land on either side of it. The runner
-- counts positions in migrations.rs, not file numbers, so the gap is a name
-- and nothing more.

CREATE TABLE mal_scores (
    mal_id      INTEGER PRIMARY KEY,
    score       REAL,                -- MyAnimeList's own, already 0 to 10
    votes       INTEGER,             -- how many members scored it
    fetched_at  INTEGER NOT NULL
);

-- An id whose last score request failed on its own (a bad answer, or none
-- inside the budget), and when the launch walk may ask again. The wait
-- doubles with each try. An answer deletes the row; an outage writes none,
-- since the walk after Jikan is back asks anyway.
CREATE TABLE mal_score_misses (
    mal_id      INTEGER PRIMARY KEY,
    tries       INTEGER NOT NULL,
    retry_at    INTEGER NOT NULL
);
