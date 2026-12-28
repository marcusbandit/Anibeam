-- Stats, activity and settings have databases of their own (#2026): `stats.db` and
-- `settings.db`, beside this one. What these tables held is copied there before this runs
-- (`store::one_file`). They have to go from here, because a name with no database in front
-- of it is looked up in this one first. `main.` for the same reason the other way round: the
-- new ones are attached while this runs, and must never be what goes.
DROP TABLE IF EXISTS main.watch_log;
DROP TABLE IF EXISTS main.events;
DROP TABLE IF EXISTS main.settings;
DROP TABLE IF EXISTS main.endpoint_repos;
DROP TABLE IF EXISTS main.installed_endpoints;
