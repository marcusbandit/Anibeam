-- Rewatches (#1915) -----------------------------------------------------------
-- What this device knows about one person's latest rewatch of a series, beside
-- the list status that says one is under way (Repeating, on a tracker or on the
-- list kept here).
--
-- A tracker counts a rewatch's episodes itself. The list kept here has no count,
-- so `season` and `progress` say how far had been seen again when the rewatch
-- began and `began_at` when: what was finished here since then comes on top. No
-- season is the first one on disk.
--
-- `total` is the count a tracker had the show completed at, kept because a
-- rewatch lowers it and not every match has a length to fill it back from.
--
-- `stopped_at` is when the person last said they were done rewatching. A play
-- from before it is not taken for a rewatch again.

CREATE TABLE rewatches (
    profile_id    INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    series_id     INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    began_at      INTEGER,
    season        INTEGER,
    progress      INTEGER NOT NULL DEFAULT 0,
    total         INTEGER,
    stopped_at    INTEGER,
    PRIMARY KEY (series_id, profile_id)
);
