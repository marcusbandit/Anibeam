-- The library keeps what it can use, and keeps it small (#2137). Everything here is a
-- cache of what a provider sent: nothing a person made is touched.

-- Every IMDb title something in the library's reach leads to: Wikidata's links for any
-- AniList or MAL id, and the titles TVmaze and TMDB name themselves.
CREATE VIEW imdb_wanted (id) AS
    SELECT imdb FROM imdb_links WHERE imdb > 0
    UNION
    SELECT CAST(substr(imdb, 3) AS INTEGER) FROM tvmaze_shows
     WHERE imdb GLOB 'tt[0-9]*' AND substr(imdb, 3) NOT GLOB '*[^0-9]*'
    UNION
    SELECT CAST(substr(imdb, 3) AS INTEGER) FROM tmdb_titles
     WHERE imdb GLOB 'tt[0-9]*' AND substr(imdb, 3) NOT GLOB '*[^0-9]*';

-- IMDb's dump rates 1.7 million titles, and about five thousand of them are wanted. Only
-- those stay. One the dump has no rating for has a row without a rating, so that a wanted
-- title with no row at all is one the dump was never read for. A library that never read
-- the dump stays empty.
CREATE TABLE imdb_kept (
    id              INTEGER PRIMARY KEY,         -- the number after "tt"
    rating          INTEGER,                     -- tenths: 8.9 is 89
    votes           INTEGER
);
INSERT INTO imdb_kept (id, rating, votes)
    SELECT w.id, r.rating, r.votes FROM imdb_wanted w LEFT JOIN imdb_ratings r ON r.id = w.id
     WHERE EXISTS (SELECT 1 FROM imdb_ratings);
DROP TABLE imdb_ratings;
ALTER TABLE imdb_kept RENAME TO imdb_ratings;

-- The replies the recommender keeps, compressed (`store::packed`). New tables rather than
-- new contents: an older build opens this database too, and it finds its own two empty,
-- which it fills again. `mal_id` is the reply's own, for a MAL list to find a show by.
CREATE TABLE rec_media (
    anilist_id      INTEGER PRIMARY KEY,
    mal_id          INTEGER,
    media           BLOB,                        -- NULL when AniList no longer has the show
    fetched_at      INTEGER NOT NULL,
    page            BLOB,
    page_fetched_at INTEGER
);
CREATE INDEX rec_media_mal ON rec_media (mal_id);
CREATE TABLE rec_lists (
    user_id         INTEGER PRIMARY KEY,
    entries         BLOB,                        -- NULL for a list that is private or gone
    fetched_at      INTEGER NOT NULL
);

-- `anilist_media.raw`, compressed. `raw` itself stays for an older build to write.
ALTER TABLE anilist_media ADD COLUMN raw_packed BLOB;
