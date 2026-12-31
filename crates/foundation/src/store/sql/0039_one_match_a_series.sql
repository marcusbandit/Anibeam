-- A TMDB match that still carries an AniList id (#1683) draws AniList's record on its page,
-- while its IMDb score, its pictures and its ani.zip episodes went by the provider column.
-- No writer leaves such a row now: each clears the ids of the others. What an older build
-- left becomes the AniList match it already reads as.
--
-- The show stays the same, so its schedule notes stay too. `schedule_notes_follow_match`
-- drops them when an id changes, so they are put aside and back.
CREATE TEMP TABLE one_match AS
    SELECT id FROM main.series WHERE provider = 'tmdb' AND anilist_id IS NOT NULL;
CREATE TEMP TABLE one_match_notes AS
    SELECT * FROM main.schedule_notes WHERE series_id IN (SELECT id FROM one_match);

UPDATE main.series
   SET provider = 'anilist', tmdb_id = NULL, tmdb_kind = NULL, tvmaze_id = NULL
 WHERE id IN (SELECT id FROM one_match);

INSERT INTO main.schedule_notes SELECT * FROM one_match_notes;
DROP TABLE one_match_notes;
DROP TABLE one_match;
