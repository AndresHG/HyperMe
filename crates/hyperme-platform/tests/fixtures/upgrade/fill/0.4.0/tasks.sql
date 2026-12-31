-- db: hyperme.sqlite3
-- Invented rows for the update test (T-8, #930), in 0.4.0's schema (user_version 21): 0.3.5's rows
-- (task.closed_by_source since 0.3.1, mail_not_now since 0.3.3), then what 0.4.0 added: put-off
-- reminders, calendar reminder fields and meetings. Times are Unix ms in November 2026 unless said.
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
-- sender, newline, snippet, as 0.3.3 to 0.4.0 write it. Time in Unix seconds, November 2026.
INSERT INTO mail_not_now (account, thread, received_at, mark)
VALUES
  ('google:work', 'thread-invented-1', 1795455000, 'sam@example.com' || char(10) || 'Notes from the workshop');
-- Put off with "Remind me later" (0.4.0): the reminder is the user's own, and losing it means the
-- to-do never comes back. 108 was given as a day and hour, so its day moved with it; 109 as a
-- length ("in 2 hours"), which has no local text, on a to-do with no day.
INSERT INTO task (id, title, status, day, due_date, source, created_at, arrived_day, remind_at,
                  remind_local)
VALUES
  (108, 'Call the venue about the projector', 'open', '2026-11-30', NULL, 'hyperme',
   1795424400000, '2026-11-23', 1796025600000, '2026-11-30T09:00'),
  (109, 'Reply to Sam about the dates', 'open', NULL, NULL, 'hyperme', 1795510800000,
   '2026-11-24', 1795518000000, NULL);
-- An alert the user answered, for the time 108 had before it was put off again. Losing it would show
-- an answered alert a second time. A start of the app deletes it once it is 30 days old, before the
-- update test takes its first look; upgrade_fixtures.rs plans no alerts, so there it must stay.
INSERT INTO alert (key, at, until, state, closed_at)
VALUES ('task:108:reminder:2026-11-27T09:00', 1795766400000, NULL, 'answered', 1795766460000);
-- The to-do made by accepting a line of a meeting's notes (0.4.0).
INSERT INTO task (id, title, status, day, due_date, source, created_at, arrived_day)
VALUES
  (110, 'Send Ana the workshop budget', 'open', '2026-11-27', '2026-11-27', 'hyperme',
   1795514400000, '2026-11-24');
-- A cached calendar event with the three columns 0.4.0 added for meeting alerts. Times in Unix
-- seconds.
INSERT INTO events (account, id, calendar, title, starts_at, ends_at, all_day, url, status, popups,
                    response, kind)
VALUES
  ('google:work', 'event-invented-1', 'sam@example.com', 'Workshop planning', 1795510800,
   1795512600, 0, 'https://meet.example.com/workshop', 'confirmed', '10,30', 'accepted',
   'default');

-- Meetings (0.4.0). Their text, notes and decisions have no other copy. All are ended, none waits
-- to be deleted or asked about, and no step waits or runs, so a start has nothing to do with them.
-- The two that were read have their sound deleted already: 0.4.0 deletes it 30 days after.
-- The first: a call, read, cleaned and turned into notes. The second: people in a room, cleanup
-- off, read twice. The third: a call whose reading failed, so its sound is still kept (no file
-- here: the fill writes databases only).
INSERT INTO meeting (id, started_ms, utc_offset_min, ended_ms, started_by, language, cleanup,
                     named_provider, named_endpoint, title, title_by, reading, not_read,
                     tried_language, sound, revision)
VALUES
  ('a1b2c3d4e5', 1795510800000, 60, 1795512600000, 'card', 'en-US', 'cloud', 'groq',
   'https://api.example.com/v1', 'Workshop planning', 'notes', 1, NULL, NULL, 'gone', 3),
  ('f6a7b8c9d0', 1795597200000, 60, 1795599000000, 'room', 'es-ES', 'off', NULL, NULL, NULL, NULL,
   2, NULL, NULL, 'gone', 4),
  ('0f1e2d3c4b', 1795683600000, 60, 1795684500000, 'hand', 'es-ES', 'cloud', 'groq',
   'https://api.example.com/v1', NULL, NULL, NULL, 'The speech reader did not answer.', 'es-ES',
   'kept', 0);
-- The store takes more than 0.4.0's app does yet: a room, the clean step with its cleaned words, words
-- corrected or forgotten. They are here so that a later version keeps them if they are there.
-- The user's own row, which gives a line of the notes to him. 0.4.0 writes no other people.
INSERT INTO meeting_person (id, meeting, is_user, presence)
VALUES (701, 'a1b2c3d4e5', 1, 'invited');
INSERT INTO meeting_reading (meeting, number, language, model, made_ms)
VALUES
  ('a1b2c3d4e5', 1, 'en-US', 'example-reader', 1795512610000),
  ('f6a7b8c9d0', 1, 'en-US', 'example-reader', 1795599010000),
  ('f6a7b8c9d0', 2, 'es-ES', 'example-reader', 1795599100000);
-- Reading 0 is the last try that gave no reading.
INSERT INTO meeting_side (meeting, reading, side, had)
VALUES
  ('a1b2c3d4e5', 1, 'me', 'words'),
  ('a1b2c3d4e5', 1, 'them', 'words'),
  ('f6a7b8c9d0', 1, 'room', 'sound_no_words'),
  ('f6a7b8c9d0', 2, 'room', 'words'),
  ('0f1e2d3c4b', 0, 'me', 'silence'),
  ('0f1e2d3c4b', 0, 'them', 'sound_no_words');
-- A stretch where one side was lost, in ms from the start.
INSERT INTO meeting_gap (id, meeting, side, from_ms, to_ms)
VALUES (711, 'a1b2c3d4e5', 'them', 600000, 612000);
-- The words as read, as cleaned and as the user corrected them; the last one he had forgotten.
INSERT INTO meeting_turn (id, meeting, reading, position, side, start_ms, end_ms, language, raw,
                          cleaned, corrected, erased)
VALUES
  (721, 'a1b2c3d4e5', 1, 0, 'me', 1000, 6000, 'en-US',
   'so i will send ana the budget on friday', 'I will send Ana the budget on Friday.', NULL, 0),
  (722, 'a1b2c3d4e5', 1, 1, 'them', 7000, 12000, 'en-US',
   'we agreed to hold it in the small room', 'We agreed to hold it in the small room.',
   'We agreed to hold it in the large room.', 0),
  (723, 'a1b2c3d4e5', 1, 2, 'them', 13000, 17000, 'en-US',
   'sam still has to book the catering', 'Sam still has to book the catering.', NULL, 0),
  (724, 'a1b2c3d4e5', 1, 3, 'me', 18000, 21000, 'en-US',
   'i could print the badges too', NULL, NULL, 0),
  (725, 'f6a7b8c9d0', 2, 0, 'room', 2000, 8000, 'es-ES',
   'quedamos en repasar la lista el lunes', NULL, NULL, 0),
  (726, 'f6a7b8c9d0', 2, 1, 'room', 9000, 11000, 'es-ES', '', NULL, NULL, 1);
-- The notes, with what the user did with each line: accepted (with its to-do), removed, made his
-- own, or still waiting.
INSERT INTO meeting_item (id, meeting, kind, text, language, owner, owner_said, owner_by, due_said,
                          due_day, notes_run, state, task)
VALUES
  (731, 'a1b2c3d4e5', 'summary', 'The workshop plan and its budget were reviewed.', 'en-US', NULL,
   NULL, NULL, NULL, NULL, 1, 'proposed', NULL),
  (732, 'a1b2c3d4e5', 'decision', 'The workshop is in the large room.', 'en-US', NULL, NULL, NULL,
   NULL, NULL, 1, 'proposed', NULL),
  (733, 'a1b2c3d4e5', 'open', 'Send Ana the workshop budget', 'en-US', 701, NULL, NULL,
   'on Friday', '2026-11-27', 1, 'accepted', 110),
  (734, 'a1b2c3d4e5', 'open', 'Book the catering', 'en-US', NULL, 'Sam', NULL, NULL, NULL, 1,
   'proposed', NULL),
  (735, 'a1b2c3d4e5', 'open', 'Print the badges', 'en-US', 701, NULL, 'user', NULL, NULL, 1,
   'proposed', NULL),
  (736, 'a1b2c3d4e5', 'open', 'Look at another room', 'en-US', NULL, NULL, NULL, NULL, NULL, 1,
   'removed', NULL);
-- A summary's quote names its turn and holds no words, as 0.4.0 writes every one.
INSERT INTO meeting_quote (id, item, turn, words, words_from)
VALUES
  (741, 732, 722, 'hold it in the large room', 'corrected'),
  (742, 733, 721, 'send Ana the budget on Friday', 'cleaned'),
  (743, 734, 723, 'Sam still has to book the catering', 'cleaned'),
  (744, 735, 724, 'print the badges', 'raw'),
  (745, 736, 722, 'large room', 'corrected'),
  (746, 731, 721, NULL, 'cleaned');
INSERT INTO meeting_step (meeting, step, state, service, model, at_ms, reading, run,
                          from_older_words, by_itself, left_out)
VALUES
  ('a1b2c3d4e5', 'read', 'done', '', 'example-reader', 1795512610000, NULL, 1, 0, 1, 0),
  ('a1b2c3d4e5', 'clean', 'done', 'groq', 'example-small', 1795512620000, 1, 1, 0, 1, 0),
  ('a1b2c3d4e5', 'notes', 'done', 'groq', 'example-notes', 1795512630000, 1, 1, 0, 1, 1),
  ('f6a7b8c9d0', 'read', 'done', '', 'example-reader', 1795599100000, 1, 2, 0, 0, 0),
  ('0f1e2d3c4b', 'read', 'failed', '', 'example-reader', 1795684510000, NULL, 1, 0, 1, 0);
-- A meeting the user deleted: its id stays so that it is never used again.
INSERT INTO meeting_gone (id, deleted_ms) VALUES ('9a8b7c6d5e', 1795690000000);
