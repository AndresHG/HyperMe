-- db: hyperme.sqlite3
-- Invented rows for the update test (T-8, #930), as in 0.3.3's fill: 0.3.4 has the same schema
-- (task.closed_by_source since 0.3.1, mail_not_now since 0.3.3). Times are Unix ms in November 2026.
INSERT INTO task (id, title, notes, status, day, due_date, due_time, source, created_at,
                  arrived_day, rolled, finished_at, check_date)
VALUES
  (101, 'Write the launch post', 'Two paragraphs, then the list of changes', 'open', NULL,
   '2026-11-27', '17:00', 'hyperme', 1795166100000, '2026-11-20', 0, NULL, 0),
  (102, 'Book the train to the workshop', NULL, 'open', NULL, NULL, NULL, 'hyperme',
   1795166190000, '2026-11-20', 2, NULL, 1),
  (103, 'Send the slides after the train is booked', NULL, 'open', NULL, NULL, NULL,
   'hyperme', 1795269720000, '2026-11-21', 0, NULL, 0),
  (104, 'Renew the domain', NULL, 'done', NULL, NULL, NULL, 'hyperme', 1795269720000,
   '2026-11-21', 0, 1795336800000, 0),
  (105, 'Try the other note app', 'Not needed after all', 'dropped', NULL, NULL, NULL,
   'hyperme', 1795336800000, '2026-11-22', 1, 1795455000000, 0);
INSERT INTO task (id, title, status, source, source_account, source_ref, source_url,
                  created_at, arrived_day, source_untrusted)
VALUES
  (106, 'Fix the broken link on the docs page', 'open', 'github', 'github:personal',
   'example/notes#12', 'https://github.com/example/notes/issues/12', 1795455000000,
   '2026-11-23', 1);
-- Closed on GitHub, so 0.3.1 and later mark it closed by its source: an update must keep that mark, or
-- reopening the ticket would no longer reopen the task.
INSERT INTO task (id, title, status, source, source_account, source_ref, source_url,
                  created_at, arrived_day, finished_at, source_untrusted, closed_by_source)
VALUES
  (107, 'Update the screenshots in the guide', 'done', 'github', 'github:personal',
   'example/notes#14', 'https://github.com/example/notes/issues/14', 1795455000000,
   '2026-11-23', 1795500000000, 1, 1);
INSERT INTO task_block (blocked, blocker) VALUES (103, 102);
INSERT INTO day_log (day, captured, done, moved, dropped, morning_at, evening_at, closed_at,
                     seen_at)
VALUES
  ('2026-11-20', 2, 0, 0, 0, 1795164000000, NULL, NULL, 1795166200000),
  ('2026-11-21', 2, 1, 1, 0, 1795250400000, NULL, 1795300000000, 1795269800000),
  ('2026-11-22', 1, 0, 1, 1, NULL, NULL, NULL, NULL);
-- The built-in morning job, turned off by the user, saved with a schedule and tools no release
-- builds: the update must keep the user's state and take the rest from its own code (PR 739).
-- A job of the user's own (Settings → Automations) must come through unchanged.
INSERT OR REPLACE INTO job (name, kind, schedule, enabled, catch_up_min, allowlist, prompt,
                            last_run, last_status, fails_today, fails_day)
VALUES ('morning', 'morning', 'at 06:10 1111111', 0, 0, 'search_threads', NULL, 1795164000000,
        'ok', 0, NULL);
INSERT INTO job (name, kind, schedule, enabled, catch_up_min, allowlist, prompt, last_run,
                 last_status, fails_today, fails_day)
VALUES
  ('weekly-review', 'prompt', 'at 08:30 1111100', 1, 60, '', 'List what I finished this week.',
   1795336800000, 'ok', 0, NULL);
-- A mail thread hidden with the quick panel's Not now (mail_not_now, added in 0.3.3): an update
-- must keep it hidden until a newer message arrives, whatever the account's features. Its mark is
-- sender, newline, snippet, as 0.3.3 and 0.3.4 write it. Time in Unix seconds, November 2026.
INSERT INTO mail_not_now (account, thread, received_at, mark)
VALUES
  ('google:work', 'thread-invented-1', 1795455000, 'sam@example.com' || char(10) || 'Notes from the workshop');
