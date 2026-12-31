-- 1 is a show an import stored before its files were there (#2238). The scan that finds the
-- show takes the mark off, and until then no scan removes the row. The match and the flags
-- cannot say it: a show whose files were deleted has those as well.
-- 2 is one whose files are there, but not in the folder its match was made with. When that
-- show turns out to be several, its row goes missing and waits as long as one of them is there.
ALTER TABLE series ADD COLUMN awaits_files INTEGER NOT NULL DEFAULT 0;

-- What an earlier import left waiting. It wrote one time in both columns, where a scan adds a
-- show and finds it gone at different times.
UPDATE series SET awaits_files = 1 WHERE missing_since = added_at;

-- The folder a show's files were in when its match and history were made, kept while the show
-- is missing. A show's row can be at the folder above, which another show's files can come to
-- after. NULL is a row no scan has written since this column came.
ALTER TABLE series ADD COLUMN files_folder TEXT;
