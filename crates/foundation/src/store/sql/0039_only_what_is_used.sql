-- Room for a library that keeps only what it can use (#2137). This makes the places and
-- moves nothing: `store::tidy` fills them at the start, and tries again at the next one if
-- it cannot. So no damaged row in a cache keeps a person out of their library.

-- Every IMDb title something in the library's reach leads to: Wikidata's links for any
-- AniList or MAL id, and the titles TVmaze and TMDB name themselves. `imdb_ratings` holds
-- these and no others.
CREATE VIEW imdb_wanted (id) AS
    SELECT imdb FROM imdb_links WHERE typeof(imdb) = 'integer' AND imdb > 0
    UNION
    SELECT CAST(substr(imdb, 3) AS INTEGER) FROM tvmaze_shows
     WHERE imdb GLOB 'tt[0-9]*' AND substr(imdb, 3) NOT GLOB '*[^0-9]*'
    UNION
    SELECT CAST(substr(imdb, 3) AS INTEGER) FROM tmdb_titles
     WHERE imdb GLOB 'tt[0-9]*' AND substr(imdb, 3) NOT GLOB '*[^0-9]*';

-- The wanted titles IMDb's dump has no rating for. One that is in neither table is one the
-- dump was never read for.
CREATE TABLE imdb_unrated (
    id              INTEGER PRIMARY KEY          -- the number after "tt"
);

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
