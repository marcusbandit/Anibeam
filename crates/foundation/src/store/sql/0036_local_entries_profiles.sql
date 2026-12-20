-- The list kept on this device belongs to a person (#632) -----------------------
-- local_entries (#213) is the owner's status and score for a series, kept here
-- when no tracker carries it. Another person on the tailnet keeps their own in a
-- table of its own, so local_entries itself keeps its shape: a release opened on a
-- database a nightly migrated still writes it as before (migrations only add).
-- local_lists reads both as one, every person's rows with their profile.

CREATE TABLE profile_local_entries (
    profile_id  INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    series_id   INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    status      TEXT,                        -- watching, planning, completed, paused, dropped
    score       REAL,                        -- 0 to 10 in tenths, NULL for unrated
    updated_at  INTEGER NOT NULL,
    PRIMARY KEY (series_id, profile_id),
    CHECK (profile_id <> 1)                  -- the owner's rows are local_entries
);

CREATE VIEW local_lists AS
    SELECT 1 AS profile_id, series_id, status, score, updated_at FROM local_entries
    UNION ALL
    SELECT profile_id, series_id, status, score, updated_at FROM profile_local_entries;
