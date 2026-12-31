-- A TMDB match that still carries an AniList id (#1683) draws AniList's record on its page,
-- while its IMDb score, its pictures and its ani.zip episodes went by the provider column.
-- No writer leaves such a row now: each clears the ids of the others. What an older build
-- left becomes the AniList match it already reads as.
--
-- Only the provider changes. Every read of a TMDB title asks for it, so the TMDB id left
-- behind draws nothing, and it still pairs the show with another device that knows it by
-- that id (`history::map` in anibeam-host). With no id changed, `schedule_notes_follow_match`
-- leaves the show's schedule notes alone.
UPDATE series SET provider = 'anilist' WHERE provider = 'tmdb' AND anilist_id IS NOT NULL;
