-- TVmaze stills, cast and logos (#1651) -----------------------------------------------------
-- A TVmaze show gets what an AniList series already has on its page: each episode's still,
-- the characters with who plays or voices them, and its clear logo from fanart.tv or TheTVDB
-- by the TheTVDB id TVmaze names.

ALTER TABLE tvmaze_episodes ADD COLUMN still_url TEXT;     -- the episode's picture, the original size

-- The cast as JSON, the shape anilist_media.characters has with `actor` added. NULL for a show
-- fetched before this, which the launch's backfill fetches again once to fill it in.
ALTER TABLE tvmaze_shows ADD COLUMN characters TEXT;

-- The fanart.tv and TheTVDB logos a TVmaze series may draw, picked the way logo_wanted picks
-- them for an AniList series: of each source, the first in English, the first in Japanese and
-- the first in anything else; TheTVDB's only while fanart.tv has no usable logo for the show.
CREATE VIEW tvmaze_logo_wanted AS
SELECT tvmaze_id, url FROM (
    SELECT t.id AS tvmaze_id, l.url, row_number() OVER (
        PARTITION BY t.id, l.source,
            CASE l.lang WHEN 'en' THEN 0 WHEN 'ja' THEN 1 ELSE 2 END
        ORDER BY l.rank
    ) AS pick
    FROM tvmaze_shows t
    JOIN show_logos l ON l.tvdb_id = t.thetvdb
    WHERE t.id IN (SELECT tvmaze_id FROM series WHERE provider = 'tvmaze')
      AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = l.url AND v.verdict = 0)
      AND (l.source = 'fanart' OR
          NOT EXISTS (SELECT 1 FROM show_logos f WHERE f.tvdb_id = l.tvdb_id AND f.source = 'fanart'
                        AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = f.url AND v.verdict = 0)))
) WHERE pick = 1;
