-- Apply Nook initial schema.
-- Instants are RFC 3339 UTC text, dates YYYY-MM-DD, JSON columns hold serde payloads.

CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Applications -----------------------------------------------------------

CREATE TABLE applications (
    id               TEXT PRIMARY KEY,
    title            TEXT NOT NULL,
    company          TEXT NOT NULL,
    url              TEXT,
    source           TEXT,
    location         TEXT,
    work_mode        TEXT,
    contract_type    TEXT,
    salary           TEXT,
    status           TEXT NOT NULL,
    close_reason     TEXT,
    notes            TEXT NOT NULL DEFAULT '',
    notes_updated_at TEXT,
    archived_at      TEXT,
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL,
    origin           TEXT NOT NULL,
    version          INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE steps (
    id             TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    position       INTEGER NOT NULL,
    title          TEXT NOT NULL,
    description    TEXT,
    comment        TEXT,
    planned_date   TEXT,
    planned_time   TEXT,
    done           INTEGER NOT NULL DEFAULT 0,
    done_on        TEXT,
    created_at     TEXT NOT NULL,
    updated_at     TEXT NOT NULL
);
CREATE INDEX steps_by_application ON steps(application_id, position);

CREATE TABLE actions (
    id             TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    description    TEXT NOT NULL,
    due_date       TEXT,
    due_time       TEXT,
    done           INTEGER NOT NULL DEFAULT 0,
    done_at        TEXT,
    step_id        TEXT REFERENCES steps(id) ON DELETE SET NULL,
    created_at     TEXT NOT NULL,
    updated_at     TEXT NOT NULL,
    origin         TEXT NOT NULL
);
CREATE INDEX actions_by_application ON actions(application_id);

CREATE TABLE feedback (
    id             TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    received_on    TEXT NOT NULL,
    channel        TEXT,
    content        TEXT NOT NULL,
    created_at     TEXT NOT NULL,
    origin         TEXT NOT NULL
);
CREATE INDEX feedback_by_application ON feedback(application_id);

CREATE TABLE events (
    seq            INTEGER PRIMARY KEY AUTOINCREMENT,
    id             TEXT NOT NULL UNIQUE,
    application_id TEXT REFERENCES applications(id) ON DELETE CASCADE,
    kind           TEXT NOT NULL,
    occurred_at    TEXT NOT NULL,
    recorded_at    TEXT NOT NULL,
    origin         TEXT NOT NULL,
    payload        TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX events_by_application ON events(application_id, seq);
CREATE INDEX events_by_time ON events(occurred_at);

CREATE TABLE descriptions (
    id             TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    number         INTEGER NOT NULL,
    text           TEXT NOT NULL,
    captured_at    TEXT NOT NULL,
    lang           TEXT,
    lang_confirmed INTEGER NOT NULL DEFAULT 0,
    created_at     TEXT NOT NULL,
    origin         TEXT NOT NULL,
    UNIQUE (application_id, number)
);

-- Profile (one per installation) -----------------------------------------

CREATE TABLE profile_identity (
    id           TEXT PRIMARY KEY,
    display_name TEXT NOT NULL DEFAULT '',
    headline     TEXT,
    email        TEXT,
    phone        TEXT,
    location     TEXT,
    revision     INTEGER NOT NULL DEFAULT 1,
    updated_at   TEXT NOT NULL
);

CREATE TABLE experiences (
    id          TEXT PRIMARY KEY,
    role        TEXT NOT NULL,
    org         TEXT NOT NULL,
    location    TEXT,
    start_month TEXT NOT NULL,
    end_month   TEXT,
    current     INTEGER NOT NULL DEFAULT 0,
    bullets     TEXT NOT NULL DEFAULT '[]',
    position    INTEGER NOT NULL,
    revision    INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE education (
    id          TEXT PRIMARY KEY,
    course      TEXT NOT NULL,
    institution TEXT NOT NULL,
    start_year  INTEGER,
    end_year    INTEGER,
    status      TEXT,
    position    INTEGER NOT NULL,
    revision    INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE projects (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    context     TEXT,
    period      TEXT,
    description TEXT,
    link        TEXT,
    position    INTEGER NOT NULL,
    revision    INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE skills (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    aliases    TEXT NOT NULL DEFAULT '[]',
    position   INTEGER NOT NULL,
    revision   INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Every preferred name and alias, lower-cased, unique across all skills.
CREATE TABLE skill_names (
    name_key TEXT PRIMARY KEY,
    skill_id TEXT NOT NULL REFERENCES skills(id) ON DELETE CASCADE
);

CREATE TABLE experience_skills (
    experience_id TEXT NOT NULL REFERENCES experiences(id) ON DELETE CASCADE,
    skill_id      TEXT NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    PRIMARY KEY (experience_id, skill_id)
);

CREATE TABLE project_skills (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    skill_id   TEXT NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, skill_id)
);

CREATE TABLE links (
    id         TEXT PRIMARY KEY,
    link_type  TEXT NOT NULL,
    title      TEXT NOT NULL,
    url        TEXT NOT NULL,
    note       TEXT,
    position   INTEGER NOT NULL,
    revision   INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE languages (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    level      TEXT,
    position   INTEGER NOT NULL,
    revision   INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE certifications (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    issuer     TEXT,
    year       INTEGER,
    url        TEXT,
    position   INTEGER NOT NULL,
    revision   INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE volunteer (
    id         TEXT PRIMARY KEY,
    role       TEXT NOT NULL,
    org        TEXT,
    period     TEXT,
    position   INTEGER NOT NULL,
    revision   INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Resumes ------------------------------------------------------------------

CREATE TABLE resumes (
    id             TEXT PRIMARY KEY,
    application_id TEXT NOT NULL UNIQUE REFERENCES applications(id) ON DELETE CASCADE,
    created_at     TEXT NOT NULL
);

CREATE TABLE resume_revisions (
    id                  TEXT PRIMARY KEY,
    resume_id           TEXT NOT NULL REFERENCES resumes(id) ON DELETE CASCADE,
    application_id      TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    number              INTEGER NOT NULL,
    content             TEXT NOT NULL,
    lang                TEXT NOT NULL,
    layout              TEXT NOT NULL DEFAULT 'classic',
    description_id      TEXT REFERENCES descriptions(id) ON DELETE SET NULL,
    ignored_suggestions TEXT NOT NULL DEFAULT '[]',
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    origin              TEXT NOT NULL,
    version             INTEGER NOT NULL DEFAULT 1,
    UNIQUE (resume_id, number)
);

CREATE TABLE approvals (
    id                  TEXT PRIMARY KEY,
    revision_id         TEXT NOT NULL REFERENCES resume_revisions(id) ON DELETE CASCADE,
    application_id      TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    revision_version    INTEGER NOT NULL,
    snapshot            TEXT NOT NULL,
    lang                TEXT NOT NULL,
    layout              TEXT NOT NULL,
    description_id      TEXT,
    approved_at         TEXT NOT NULL,
    invalidated_at      TEXT,
    invalidation_reason TEXT
);
CREATE UNIQUE INDEX approvals_one_valid ON approvals(revision_id) WHERE invalidated_at IS NULL;

CREATE TABLE generations (
    id             TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    resume_id      TEXT NOT NULL REFERENCES resumes(id) ON DELETE CASCADE,
    revision_id    TEXT NOT NULL REFERENCES resume_revisions(id) ON DELETE CASCADE,
    approval_id    TEXT NOT NULL,
    number         INTEGER NOT NULL,
    description_id TEXT,
    sha256         TEXT NOT NULL,
    pages          INTEGER NOT NULL,
    versions       TEXT NOT NULL,
    legibility     TEXT NOT NULL,
    verdict        TEXT NOT NULL,
    coverage       TEXT NOT NULL,
    historical     INTEGER NOT NULL DEFAULT 0,
    background     INTEGER NOT NULL DEFAULT 0,
    job_id         TEXT,
    origin         TEXT NOT NULL,
    created_at     TEXT NOT NULL,
    UNIQUE (resume_id, number)
);

CREATE TABLE submissions (
    id                 TEXT PRIMARY KEY,
    application_id     TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    source             TEXT NOT NULL,
    state              TEXT NOT NULL,
    revision_id        TEXT REFERENCES resume_revisions(id) ON DELETE SET NULL,
    generation_id      TEXT REFERENCES generations(id) ON DELETE SET NULL,
    external_file_name TEXT,
    sent_on            TEXT,
    channel            TEXT,
    note               TEXT,
    document_pending   INTEGER NOT NULL DEFAULT 0,
    previous_status    TEXT,
    cause_event_seq    INTEGER,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL,
    origin             TEXT NOT NULL,
    version            INTEGER NOT NULL DEFAULT 1
);
-- At most one presumption per revision, ever (kept after discard).
CREATE UNIQUE INDEX submissions_one_presumption ON submissions(revision_id) WHERE source = 'generation';

CREATE TABLE downloads (
    id             TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    generation_id  TEXT NOT NULL REFERENCES generations(id) ON DELETE CASCADE,
    sha256         TEXT NOT NULL,
    file_name      TEXT NOT NULL,
    path           TEXT NOT NULL,
    state          TEXT NOT NULL,
    created_at     TEXT NOT NULL,
    completed_at   TEXT
);

-- Operational state (not part of backups) --------------------------------------

CREATE TABLE generation_jobs (
    id               TEXT PRIMARY KEY,
    application_id   TEXT REFERENCES applications(id) ON DELETE SET NULL,
    revision_id      TEXT REFERENCES resume_revisions(id) ON DELETE SET NULL,
    approval_id      TEXT NOT NULL,
    description_id   TEXT,
    revision_number  INTEGER NOT NULL,
    label_title      TEXT NOT NULL,
    label_company    TEXT NOT NULL,
    origin           TEXT NOT NULL,
    connection_id    TEXT,
    idempotency_key  TEXT,
    state            TEXT NOT NULL,
    attempt_token    TEXT,
    lease_expires_at TEXT,
    stage            TEXT,
    attempts         INTEGER NOT NULL DEFAULT 0,
    generation_id    TEXT,
    failure          TEXT,
    cancel_reason    TEXT,
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL,
    finished_at      TEXT
);
CREATE INDEX generation_jobs_by_state ON generation_jobs(state, created_at);

CREATE TABLE notifications (
    id             TEXT PRIMARY KEY,
    kind           TEXT NOT NULL,
    state          TEXT NOT NULL,
    connection_id  TEXT,
    client_kind    TEXT,
    client_name    TEXT,
    application_id TEXT REFERENCES applications(id) ON DELETE SET NULL,
    payload        TEXT NOT NULL,
    result         TEXT,
    link           TEXT,
    created_at     TEXT NOT NULL,
    resolved_at    TEXT
);
CREATE INDEX notifications_by_state ON notifications(state, created_at);

CREATE TABLE mcp_connections (
    id           TEXT PRIMARY KEY,
    client_kind  TEXT NOT NULL,
    display_name TEXT NOT NULL,
    token_hash   TEXT NOT NULL UNIQUE,
    created_at   TEXT NOT NULL,
    last_seen_at TEXT,
    revoked_at   TEXT
);

CREATE TABLE mcp_scopes (
    connection_id TEXT NOT NULL REFERENCES mcp_connections(id) ON DELETE CASCADE,
    scope         TEXT NOT NULL,
    granted_at    TEXT NOT NULL,
    PRIMARY KEY (connection_id, scope)
);

CREATE TABLE idempotency_keys (
    connection_id TEXT NOT NULL,
    operation     TEXT NOT NULL,
    key           TEXT NOT NULL,
    request_hash  TEXT NOT NULL,
    result_ref    TEXT NOT NULL,
    created_at    TEXT NOT NULL,
    PRIMARY KEY (connection_id, operation, key)
);

CREATE TABLE intake_requests (
    id              TEXT PRIMARY KEY,
    connection_id   TEXT NOT NULL,
    state           TEXT NOT NULL,
    request         TEXT NOT NULL,
    duplicates      TEXT NOT NULL DEFAULT '[]',
    proposal        TEXT,
    resolution      TEXT,
    application_id  TEXT REFERENCES applications(id) ON DELETE SET NULL,
    notification_id TEXT,
    created_at      TEXT NOT NULL,
    resolved_at     TEXT
);

CREATE TABLE service_status (
    id                   INTEGER PRIMARY KEY CHECK (id = 1),
    installed            INTEGER NOT NULL DEFAULT 0,
    state                TEXT NOT NULL,
    version              TEXT,
    heartbeat_at         TEXT,
    state_changed_at     TEXT,
    cancelled_on_disable INTEGER NOT NULL DEFAULT 0,
    updated_at           TEXT NOT NULL
);
