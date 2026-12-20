-- The list kept on this device belongs to a person (#632) -----------------------
-- local_entries (#213) is one person's status and score for a series, kept here
-- when no tracker carries it. Like history and tracker accounts since 0021, it
-- gains a profile, so another person on the tailnet keeps their own list beside
-- the owner's. Every row already here is the owner's, profile 1, and nothing is
-- lost. `profile_id` comes last in the key, so every read by series keeps its index.

CREATE TABLE local_entries_p (
    profile_id  INTEGER NOT NULL DEFAULT 1 REFERENCES profiles(id) ON DELETE CASCADE,
    series_id   INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    status      TEXT,                        -- watching, planning, completed, paused, dropped
    score       REAL,                        -- 0 to 10 in tenths, NULL for unrated
    updated_at  INTEGER NOT NULL,
    PRIMARY KEY (series_id, profile_id)
);
INSERT INTO local_entries_p (profile_id, series_id, status, score, updated_at)
SELECT 1, series_id, status, score, updated_at FROM local_entries;
DROP TABLE local_entries;
ALTER TABLE local_entries_p RENAME TO local_entries;
