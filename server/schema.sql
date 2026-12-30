-- The land itself is never stored: a world is its seed plus what players did.
CREATE TABLE IF NOT EXISTS players (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    token      TEXT UNIQUE NOT NULL,      -- the guest id a browser keeps; accounts will attach here
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE IF NOT EXISTS worlds (
    code       TEXT PRIMARY KEY,          -- 6 characters; will double as the invite code
    owner      INTEGER NOT NULL REFERENCES players(id),
    seed       TEXT NOT NULL,             -- exactly what the player typed
    generator  INTEGER NOT NULL,          -- which version of the map maker made it
    mode       TEXT NOT NULL DEFAULT 'story',
    played_at  INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX IF NOT EXISTS worlds_by_owner ON worlds(owner);

-- Storage, pads, machines and dug-up ground, as one JSON document per world
-- (see Save in game/src/world.rs). Written whole, so it can't be half saved.
CREATE TABLE IF NOT EXISTS saves (
    world  TEXT PRIMARY KEY REFERENCES worlds(code),
    data   TEXT NOT NULL
);
