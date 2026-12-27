-- Stats, activity and settings have databases of their own (#2026): `stats.db` and
-- `settings.db`, beside this one. What these tables held is copied there before this runs
-- (`store::one_file`). They have to go from here, because a name with no database in front
-- of it is looked up in this one first.
DROP TABLE IF EXISTS watch_log;
DROP TABLE IF EXISTS events;
DROP TABLE IF EXISTS settings;
DROP TABLE IF EXISTS endpoint_repos;
DROP TABLE IF EXISTS installed_endpoints;
