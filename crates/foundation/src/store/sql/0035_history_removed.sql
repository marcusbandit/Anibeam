-- A completed episode taken back (#651) ----------------------------------------
-- History merges between computers newer-wins, row by row, so a finish one
-- computer deletes comes back from the other on the next pull. Each row here
-- says the finish of one episode was taken back at `at`: lowering progress
-- writes one for every episode past the new count. The history document
-- carries them, and a merge deletes a finish no newer than one, so a lowered
-- count stays lowered on every computer.
--
-- A row lives as long as it is needed and no longer: a finish of the same
-- episode written later, here or by a merge, makes it moot, and the trigger
-- below takes it away. The series going takes its rows with it.

CREATE TABLE history_removed (
    profile_id    INTEGER NOT NULL DEFAULT 1 REFERENCES profiles(id) ON DELETE CASCADE,
    series_id     INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    episode_key   TEXT NOT NULL,
    at            INTEGER NOT NULL,
    PRIMARY KEY (series_id, episode_key, profile_id)
);

CREATE TRIGGER completed_clears_removed AFTER INSERT ON completed BEGIN
    DELETE FROM history_removed
    WHERE profile_id = NEW.profile_id AND series_id = NEW.series_id
      AND episode_key = NEW.episode_key AND at <= NEW.at;
END;

CREATE TRIGGER completed_later_clears_removed AFTER UPDATE OF at ON completed BEGIN
    DELETE FROM history_removed
    WHERE profile_id = NEW.profile_id AND series_id = NEW.series_id
      AND episode_key = NEW.episode_key AND at <= NEW.at;
END;
