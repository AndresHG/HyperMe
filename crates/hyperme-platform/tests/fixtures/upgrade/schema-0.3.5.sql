-- dictionary.sqlite
CREATE TABLE entry (
        id INTEGER PRIMARY KEY,
        written TEXT NOT NULL,
        position INTEGER NOT NULL,
        source TEXT NOT NULL,
        created_ms INTEGER NOT NULL,
        uses INTEGER NOT NULL DEFAULT 0,
        last_used_ms INTEGER
    );
CREATE TABLE heard (
        id INTEGER PRIMARY KEY,
        entry_id INTEGER NOT NULL REFERENCES entry(id) ON DELETE CASCADE,
        heard TEXT NOT NULL,
        position INTEGER NOT NULL,
        source TEXT NOT NULL,
        created_ms INTEGER NOT NULL,
        uses INTEGER NOT NULL DEFAULT 0
    );
CREATE INDEX heard_entry ON heard(entry_id);
CREATE TABLE suggestion (
        entry_written TEXT NOT NULL,
        heard TEXT NOT NULL,
        seen INTEGER NOT NULL,
        first_seen_ms INTEGER NOT NULL,
        last_app TEXT,
        PRIMARY KEY (entry_written, heard)
    );
CREATE TABLE dismissed (
        entry_written TEXT NOT NULL,
        heard TEXT NOT NULL,
        PRIMARY KEY (entry_written, heard)
    );
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
-- user_version 1
-- history/history.sqlite3
CREATE TABLE trace (
        id INTEGER PRIMARY KEY,
        history_id INTEGER,
        kind TEXT NOT NULL,
        started_ms INTEGER NOT NULL,
        duration_us INTEGER NOT NULL,
        outcome TEXT NOT NULL,
        speech_provider TEXT,
        speech_model TEXT,
        cleanup_provider TEXT,
        cleanup_model TEXT,
        cleanup_level TEXT,
        trace_key INTEGER
    );
CREATE TABLE span (
        trace_id INTEGER NOT NULL REFERENCES trace(id) ON DELETE CASCADE,
        idx INTEGER NOT NULL,
        parent INTEGER,
        name TEXT NOT NULL,
        start_us INTEGER NOT NULL,
        duration_us INTEGER NOT NULL,
        fields TEXT NOT NULL,
        events TEXT NOT NULL,
        PRIMARY KEY (trace_id, idx)
    );
CREATE INDEX trace_history ON trace (history_id);
CREATE INDEX trace_started ON trace (started_ms);
CREATE INDEX trace_by_key ON trace (trace_key);
CREATE TABLE dictations (
                id INTEGER PRIMARY KEY,
                started_ms INTEGER NOT NULL,
                finished_ms INTEGER,
                app TEXT,
                language TEXT,
                text TEXT,
                state TEXT NOT NULL CHECK (state IN ('recording', 'done', 'failed')),
                message TEXT,
                audio_bytes INTEGER NOT NULL DEFAULT 0
            , transcript TEXT, first_text TEXT, kind TEXT, instruction TEXT, original TEXT);
CREATE INDEX dictations_started ON dictations (started_ms, id);
CREATE TABLE chat_threads (
            id INTEGER PRIMARY KEY,
            started_ms INTEGER NOT NULL,
            updated_ms INTEGER NOT NULL
        , title TEXT, mail_account TEXT, mail_thread TEXT, expires_ms INTEGER);
CREATE INDEX chat_threads_updated ON chat_threads (updated_ms, id);
CREATE TABLE chat_turns (
            id INTEGER PRIMARY KEY,
            thread_id INTEGER NOT NULL,
            asked_ms INTEGER NOT NULL,
            finished_ms INTEGER,
            question TEXT NOT NULL,
            answer TEXT,
            state TEXT NOT NULL CHECK (state IN ('asking', 'answered', 'failed')),
            message TEXT,
            model TEXT,
            audio_bytes INTEGER NOT NULL DEFAULT 0
        );
CREATE INDEX chat_turns_thread ON chat_turns (thread_id, id);
CREATE TABLE command_log (
            id INTEGER PRIMARY KEY,
            started_ms INTEGER NOT NULL,
            history_id INTEGER,
            said TEXT,
            tool TEXT NOT NULL,
            label TEXT NOT NULL,
            field TEXT,
            class TEXT NOT NULL,
            outcome TEXT NOT NULL,
            link TEXT,
            fields TEXT,
            steps TEXT,
            undo TEXT,
            undo_until_ms INTEGER NOT NULL DEFAULT 0,
            undo_started_ms INTEGER,
            search TEXT NOT NULL DEFAULT '',
            trace_key INTEGER,
            retry_of INTEGER,
            account TEXT
        );
CREATE INDEX command_log_started ON command_log (started_ms, id);
CREATE TABLE usage_day (
            day TEXT PRIMARY KEY,
            dictations INTEGER NOT NULL DEFAULT 0,
            words INTEGER NOT NULL DEFAULT 0,
            speaking_ms INTEGER NOT NULL DEFAULT 0,
            replacements INTEGER NOT NULL DEFAULT 0,
            cleanup_words INTEGER NOT NULL DEFAULT 0,
            commands_done INTEGER NOT NULL DEFAULT 0,
            commands_confirmed INTEGER NOT NULL DEFAULT 0,
            commands_dropped INTEGER NOT NULL DEFAULT 0,
            commands_undone INTEGER NOT NULL DEFAULT 0,
            commands_failed INTEGER NOT NULL DEFAULT 0,
            commands_took_too_long INTEGER NOT NULL DEFAULT 0,
            questions INTEGER NOT NULL DEFAULT 0
        ) WITHOUT ROWID;
CREATE TABLE usage_app (
            day TEXT NOT NULL,
            app TEXT NOT NULL,
            words INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (day, app)
        ) WITHOUT ROWID;
CREATE TABLE usage_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        ) WITHOUT ROWID;
-- user_version 0
-- hyperme.sqlite3
CREATE TABLE task (
        id             INTEGER PRIMARY KEY,
        title          TEXT    NOT NULL,
        notes          TEXT,
        status         TEXT    NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'dropped')),
        day            TEXT,
        due_date       TEXT,
        due_time       TEXT,
        source         TEXT    NOT NULL DEFAULT 'hyperme',
        source_account TEXT,
        source_ref     TEXT,
        source_url     TEXT,
        created_at     INTEGER NOT NULL,
        arrived_day    TEXT    NOT NULL,
        rolled         INTEGER NOT NULL DEFAULT 0,
        finished_at    INTEGER, check_date INTEGER NOT NULL DEFAULT 0, source_untrusted INTEGER NOT NULL DEFAULT 0, closed_by_source INTEGER NOT NULL DEFAULT 0,
        UNIQUE (source, source_account, source_ref)
    );
CREATE TABLE task_block (
        blocked INTEGER NOT NULL REFERENCES task (id) ON DELETE CASCADE,
        blocker INTEGER NOT NULL REFERENCES task (id) ON DELETE CASCADE,
        PRIMARY KEY (blocked, blocker)
    ) WITHOUT ROWID;
CREATE INDEX task_block_blocker ON task_block (blocker);
CREATE INDEX task_open ON task (day, due_date) WHERE status = 'open';
CREATE INDEX task_finished ON task (finished_at) WHERE status != 'open';
CREATE TABLE day_log (
        day TEXT PRIMARY KEY,
        captured INTEGER NOT NULL DEFAULT 0, done INTEGER NOT NULL DEFAULT 0,
        moved INTEGER NOT NULL DEFAULT 0,    dropped INTEGER NOT NULL DEFAULT 0,
        morning_at INTEGER, evening_at INTEGER, closed_at INTEGER
    , seen_at INTEGER) WITHOUT ROWID;
CREATE TABLE job (
        name         TEXT PRIMARY KEY,
        kind         TEXT NOT NULL,
        schedule     TEXT NOT NULL,
        enabled      INTEGER NOT NULL DEFAULT 1,
        catch_up_min INTEGER NOT NULL,
        allowlist    TEXT,
        prompt       TEXT,
        last_run     INTEGER,
        last_status  TEXT,
        fails_today  INTEGER NOT NULL DEFAULT 0,
        fails_day    TEXT
    ) WITHOUT ROWID;
CREATE TABLE connector_requests (
        account TEXT    NOT NULL,
        day     TEXT    NOT NULL,
        server  TEXT    NOT NULL,
        calls   INTEGER NOT NULL DEFAULT 0,
        units   INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (account, day, server)
    ) WITHOUT ROWID;
CREATE TABLE events (
        account   TEXT    NOT NULL,
        id        TEXT    NOT NULL,
        calendar  TEXT,
        title     TEXT    NOT NULL,
        starts_at INTEGER NOT NULL,
        ends_at   INTEGER NOT NULL,
        all_day   INTEGER NOT NULL DEFAULT 0,
        url       TEXT,
        status    TEXT,
        PRIMARY KEY (account, id)
    ) WITHOUT ROWID;
CREATE INDEX events_start ON events (starts_at);
CREATE TABLE connector_sign_in (
        account TEXT    PRIMARY KEY,
        since   INTEGER NOT NULL
    ) WITHOUT ROWID;
CREATE TABLE connector_server_status (
        account    TEXT    NOT NULL,
        server     TEXT    NOT NULL,
        state      TEXT,
        last_try   TEXT,
        last_alert TEXT,
        held_back  INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (account, server)
    ) WITHOUT ROWID;
CREATE TABLE "mail_meta" (
        account        TEXT    NOT NULL,
        id             TEXT    NOT NULL,
        subject        TEXT    NOT NULL,
        sender_address TEXT,
        sender_name    TEXT,
        snippet        TEXT    NOT NULL,
        received_at    INTEGER NOT NULL,
        labels         TEXT    NOT NULL,
        to_answer      INTEGER NOT NULL,
        PRIMARY KEY (account, id)
    ) WITHOUT ROWID;
CREATE TABLE event_people (
        account  TEXT    NOT NULL,
        event_id TEXT    NOT NULL,
        role     TEXT    NOT NULL CHECK (role IN ('organizer', 'attendee')),
        position INTEGER NOT NULL,
        address  TEXT,
        name     TEXT,
        PRIMARY KEY (account, event_id, role, position),
        FOREIGN KEY (account, event_id) REFERENCES events (account, id) ON DELETE CASCADE
    ) WITHOUT ROWID;
CREATE INDEX task_day_due ON task (day, due_date);
CREATE TABLE mail_not_now (
        account     TEXT    NOT NULL,
        thread      TEXT    NOT NULL,
        received_at INTEGER NOT NULL,
        mark        TEXT    NOT NULL DEFAULT '',
        PRIMARY KEY (account, thread)
    ) WITHOUT ROWID;
-- user_version 15
