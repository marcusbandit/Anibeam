-- The settings database (#2026): what the person chose, on this device.
CREATE TABLE settings.settings (
    key           TEXT PRIMARY KEY,
    value         TEXT NOT NULL                  -- JSON
);

-- The endpoint repos the person added, and what they installed from them (0007 of the
-- library's migrations).
CREATE TABLE settings.endpoint_repos (
    url        TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    nsfw       INTEGER NOT NULL DEFAULT 0,
    key        TEXT NOT NULL,
    serial     INTEGER NOT NULL,
    payload    BLOB NOT NULL,
    fetched_at INTEGER NOT NULL,
    error      TEXT
) STRICT;

CREATE TABLE settings.installed_endpoints (
    install_id  TEXT PRIMARY KEY,
    repo_url    TEXT NOT NULL,
    endpoint_id TEXT NOT NULL,
    version     INTEGER NOT NULL,
    definition  TEXT NOT NULL,
    enabled     INTEGER NOT NULL DEFAULT 1,
    position    INTEGER NOT NULL,
    UNIQUE (repo_url, endpoint_id)
) STRICT;
