-- MyAnimeList's community score (#1654) -------------------------------------
-- Read keyless from Jikan's anime/{id} by a match or a refresh of a series
-- with a MAL id, and kept by that id the way imdb_ratings keeps IMDb's. The
-- series page shows it beside the AniList and IMDb scores. A row with a null
-- score is an answer: MyAnimeList has no score for that anime yet.

CREATE TABLE mal_scores (
    mal_id      INTEGER PRIMARY KEY,
    score       REAL,                -- MyAnimeList's own, already 0 to 10
    votes       INTEGER,             -- how many members scored it
    fetched_at  INTEGER NOT NULL
);
