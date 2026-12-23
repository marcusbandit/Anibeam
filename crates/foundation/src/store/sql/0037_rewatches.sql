-- Rewatches (#1915) -----------------------------------------------------------
-- What this device knows about one person's latest rewatch of a series, beside
-- the list status that says one is under way (Repeating, on a tracker or on the
-- list kept here).
--
-- A tracker counts a rewatch's episodes itself. The list kept here has no count,
-- so `progress` is the one the rewatch began at and `began_at` when: what was
-- finished here since then comes on top.
--
-- `stopped_at` is when the person last said they were done rewatching. A play
-- from before it is not taken for a rewatch again.

CREATE TABLE rewatches (
    profile_id    INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    series_id     INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    began_at      INTEGER,
    progress      INTEGER NOT NULL DEFAULT 0,
    stopped_at    INTEGER,
    PRIMARY KEY (series_id, profile_id)
);
