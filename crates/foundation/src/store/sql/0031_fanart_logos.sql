-- fanart.tv logos (#1576) --------------------------------------------------------------------
-- A show's clear logo comes from fanart.tv first, by TheTVDB id, with the language each one is
-- in; then from ani.zip; then from TheTVDB's own pages, which are asked only for a show neither
-- has one for. Both kinds are kept per TheTVDB series, so two seasons of one series share them,
-- and so is each ask: ani.zip's logos no longer decide when TheTVDB is asked again, and the
-- language ani.zip gives a TheTVDB logo is no longer borrowed.

CREATE TABLE show_logos (
    tvdb_id  INTEGER NOT NULL,
    source   TEXT NOT NULL,              -- 'fanart' or 'tvdb'
    url      TEXT NOT NULL,
    lang     TEXT,                       -- 'en', 'ja', another code; NULL when in none or unnamed
    rank     INTEGER NOT NULL,           -- the source's own order, best first
    PRIMARY KEY (tvdb_id, source, url)
);

CREATE TABLE logo_asks (
    tvdb_id     INTEGER NOT NULL,
    source      TEXT NOT NULL,
    fetched_at  INTEGER NOT NULL,
    PRIMARY KEY (tvdb_id, source)
);

INSERT INTO show_logos (tvdb_id, source, url, lang, rank)
SELECT tvdb_id, 'tvdb', url, lang, rank FROM tvdb_logos;
INSERT INTO logo_asks (tvdb_id, source, fetched_at)
SELECT tvdb_id, 'tvdb', max(fetched_at) FROM tvdb_logo_asks GROUP BY tvdb_id;

DROP VIEW tvdb_logo_wanted;
DROP TABLE tvdb_logos;
DROP TABLE tvdb_logo_asks;

-- The fanart.tv and TheTVDB logos a series in the library may draw: of each source, the first
-- in English, the first in Japanese and the first in anything else, so whichever the logo
-- language setting picks is on disk. TheTVDB's only while the show has no usable logo from
-- fanart.tv or ani.zip, the only time the series page draws one.
CREATE VIEW logo_wanted AS
SELECT anilist_id, url FROM (
    SELECT z.anilist_id, l.url, row_number() OVER (
        PARTITION BY z.anilist_id, l.source,
            CASE l.lang WHEN 'en' THEN 0 WHEN 'ja' THEN 1 ELSE 2 END
        ORDER BY l.rank
    ) AS pick
    FROM anizip_shows z
    JOIN show_logos l ON l.tvdb_id = z.tvdb_id
    WHERE z.found = 1
      AND z.anilist_id IN (SELECT anilist_id FROM series WHERE provider = 'anilist')
      AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = l.url AND v.verdict = 0)
      AND (l.source = 'fanart' OR (
          NOT EXISTS (SELECT 1 FROM show_logos f WHERE f.tvdb_id = l.tvdb_id AND f.source = 'fanart'
                        AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = f.url AND v.verdict = 0))
          AND NOT EXISTS (SELECT 1 FROM anizip_images a WHERE a.anilist_id = z.anilist_id AND a.kind = 'Clearlogo'
                        AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = a.url AND v.verdict = 0))))
) WHERE pick = 1;
