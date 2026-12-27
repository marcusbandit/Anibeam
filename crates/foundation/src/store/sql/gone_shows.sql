-- Runs once per writing connection, never as a migration: a trigger that reaches from the
-- library into the stats has to be temporary, SQLite keeps no other kind across databases.
--
-- A series about to go leaves what Stats needs to know about it, and its finishes with it,
-- whichever way it goes: a scan, a removed source, or the source's own cascade.
CREATE TEMP TRIGGER series_leaves_its_finishes BEFORE DELETE ON main.series
WHEN EXISTS (SELECT 1 FROM watch_log WHERE series_id = OLD.id)
BEGIN
    INSERT INTO gone_shows (kind, name, provider, anilist_id, mal_id, tvmaze_id, tmdb_id, tmdb_kind,
                            title_romaji, title_english, title_native, status, episodes, duration,
                            genres, studio, season, year, cover_url, gone_at)
    SELECT OLD.kind, OLD.folder_name, OLD.provider, OLD.anilist_id, OLD.mal_id, OLD.tvmaze_id,
           OLD.tmdb_id, OLD.tmdb_kind,
           coalesce(t.name, d.name, m.title_romaji),
           CASE WHEN t.id IS NULL AND d.id IS NULL THEN m.title_english END,
           CASE WHEN t.id IS NULL AND d.id IS NULL THEN m.title_native END,
           coalesce(t.status, d.status, m.status),
           CASE WHEN t.id IS NULL AND d.id IS NULL THEN m.episodes END,
           coalesce(t.average_runtime, d.runtime, m.duration),
           coalesce(t.genres, d.genres, m.genres, '[]'),
           CASE WHEN t.id IS NULL AND d.id IS NULL THEN m.studio END,
           CASE WHEN t.id IS NULL AND d.id IS NULL THEN m.season END,
           CASE WHEN t.id IS NULL AND d.id IS NULL THEN m.year END,
           coalesce(t.poster_url, d.poster_url, m.cover_url),
           CAST(strftime('%s', 'now') AS INTEGER)
    FROM (SELECT 1)
    LEFT JOIN anilist_media m ON m.id = OLD.anilist_id
    LEFT JOIN tvmaze_shows t ON t.id = OLD.tvmaze_id AND OLD.provider = 'tvmaze'
    LEFT JOIN tmdb_titles d ON d.id = OLD.tmdb_id AND d.kind = OLD.tmdb_kind AND OLD.provider = 'tmdb'
                              AND OLD.anilist_id IS NULL;
    UPDATE watch_log SET show_id = (SELECT max(id) FROM gone_shows), series_id = NULL
    WHERE series_id = OLD.id;
END;

CREATE TEMP TRIGGER profile_takes_its_finishes AFTER DELETE ON main.profiles
BEGIN
    DELETE FROM watch_log WHERE profile_id = OLD.id;
END;
