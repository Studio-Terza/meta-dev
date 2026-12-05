CREATE TABLE messages (
    uuid TEXT PRIMARY KEY NOT NULL,
    session TEXT NOT NULL,
    parent TEXT,
    at TEXT NOT NULL,
    author TEXT NOT NULL,
    body TEXT NOT NULL
) STRICT;

CREATE INDEX messages_by_session ON messages (session, author, at);

CREATE TABLE cursors (
    session TEXT PRIMARY KEY NOT NULL CHECK (session <> ''),
    read_to INTEGER NOT NULL CHECK (read_to >= 0)
) STRICT;

CREATE TABLE ended (
    task TEXT PRIMARY KEY NOT NULL CHECK (task <> '')
) STRICT;

CREATE TABLE overruns (
    task TEXT PRIMARY KEY NOT NULL CHECK (task <> '')
) STRICT;

CREATE TABLE failed_checks (
    pull INTEGER NOT NULL CHECK (pull > 0),
    head TEXT NOT NULL CHECK (length(head) = 40),
    name TEXT NOT NULL CHECK (name <> ''),
    PRIMARY KEY (pull, name)
) STRICT;

CREATE TABLE calls (
    message TEXT PRIMARY KEY NOT NULL CHECK (message <> ''),
    session TEXT NOT NULL,
    at TEXT NOT NULL,
    model TEXT NOT NULL CHECK (model <> ''),
    fresh INTEGER NOT NULL CHECK (fresh >= 0),
    written INTEGER NOT NULL CHECK (written >= 0),
    read INTEGER NOT NULL CHECK (read >= 0),
    output INTEGER NOT NULL CHECK (output >= 0),
    place TEXT
) STRICT;

CREATE INDEX calls_by_session ON calls (session, at);

CREATE TABLE tool_uses (
    id TEXT PRIMARY KEY NOT NULL CHECK (id <> ''),
    message TEXT NOT NULL REFERENCES calls (message),
    name TEXT NOT NULL CHECK (name <> ''),
    target TEXT
) STRICT;

CREATE INDEX tool_uses_by_message ON tool_uses (message);

CREATE TABLE openings (
    uuid TEXT NOT NULL,
    session TEXT NOT NULL,
    at TEXT NOT NULL,
    trigger TEXT NOT NULL CHECK (trigger <> ''),
    PRIMARY KEY (session, uuid)
) STRICT;

CREATE INDEX openings_by_session ON openings (session, at);

CREATE TABLE pulls (
    number INTEGER PRIMARY KEY NOT NULL CHECK (number > 0),
    branch TEXT NOT NULL CHECK (branch <> ''),
    state TEXT NOT NULL CHECK (state IN ('open', 'merged', 'closed'))
) STRICT;

CREATE TABLE pull_details (
    pull INTEGER NOT NULL REFERENCES pulls (number),
    project TEXT NOT NULL CHECK (project <> ''),
    detail INTEGER NOT NULL CHECK (detail > 0),
    PRIMARY KEY (pull, project, detail)
) STRICT;
