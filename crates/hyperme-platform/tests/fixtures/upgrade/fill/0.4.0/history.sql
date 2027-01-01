-- db: history/history.sqlite3
-- Invented dictations, an edit, a cancelled one, a chat, a command, usage and traces (T-8, #930),
-- in 0.2.0's schema, which 0.3.0 to 0.4.0 kept. No audio files: audio_bytes is 0. Times are Unix ms in November 2026.
INSERT INTO dictations (id, started_ms, finished_ms, app, language, text, state, message,
                        audio_bytes, transcript, first_text, kind, instruction, original)
VALUES
  (201, 1795166100000, 1795166104200, 'TextEdit', 'en',
   'Remember to water the plants on Friday.', 'done', NULL, 0,
   'remember to water the plants on friday', 'Remember to water the plants on Friday.',
   NULL, NULL, NULL),
  (202, 1795269720000, 1795269726100, 'Notes', 'es',
   'Comprar pan y fruta para el desayuno.', 'done', NULL, 0,
   'comprar pan y fruta para el desayuno', 'Comprar pan y fruta para el desayuno.',
   NULL, NULL, NULL),
  (203, 1795336800000, 1795336801500, 'Mail', 'en', NULL, 'failed',
   'The speech provider did not answer in time.', 0, NULL, NULL, NULL, NULL, NULL),
  (204, 1795455000000, 1795455003900, 'TextEdit', 'en',
   'The meeting moved to Thursday.', 'done', NULL, 0, 'make this shorter', NULL, 'edit',
   'make this shorter', 'The meeting that we had planned has been moved to Thursday.');
-- Cancelled (0.4.0): a failed row of its own kind, which History keeps and offers to retry.
INSERT INTO dictations (id, started_ms, finished_ms, app, language, text, state, message,
                        audio_bytes, kind)
VALUES
  (205, 1795455100000, 1795455101200, 'Notes', NULL, NULL, 'failed', 'Cancelled', 0, 'cancelled');
INSERT INTO chat_threads (id, started_ms, updated_ms, title)
VALUES (301, 1795269800000, 1795269830000, 'Workshop dates');
INSERT INTO chat_turns (id, thread_id, asked_ms, finished_ms, question, answer, state, message,
                        model, audio_bytes)
VALUES
  (311, 301, 1795269800000, 1795269803000, 'How many days until the workshop?',
   'Seven days, on the 28th.', 'answered', NULL, 'example-model', 0),
  (312, 301, 1795269830000, NULL, 'And the one after?', NULL, 'failed',
   'No answer in time.', 'example-model', 0);
INSERT INTO command_log (id, started_ms, history_id, said, tool, label, field, class, outcome,
                         link, fields, steps, undo, undo_until_ms, search, account)
VALUES
  (401, 1795336800000, NULL, 'add renew the domain to my list', 'add_task', 'Add a task',
   'Renew the domain', 'local', 'done', NULL, '{"title":"Renew the domain"}', NULL, NULL, 0,
   'add renew the domain to my list renew the domain', NULL),
  (402, 1795455000000, NULL, 'create a ticket for the broken link', 'create_issue',
   'Create a ticket', 'Fix the broken link on the docs page', 'outside', 'done',
   'https://github.com/example/notes/issues/12', '{"title":"Fix the broken link on the docs page"}',
   NULL, NULL, 0, 'create a ticket for the broken link', 'github:personal');
INSERT INTO usage_day (day, dictations, words, speaking_ms, replacements, cleanup_words,
                       commands_done, questions)
VALUES
  ('2026-11-20', 1, 7, 4200, 0, 7, 0, 0),
  ('2026-11-21', 1, 7, 6100, 1, 7, 0, 1),
  ('2026-11-22', 0, 0, 0, 0, 0, 1, 0);
INSERT INTO usage_app (day, app, words) VALUES ('2026-11-20', 'TextEdit', 7),
  ('2026-11-21', 'Notes', 7);
INSERT INTO trace (id, history_id, kind, started_ms, duration_us, outcome, speech_provider,
                   speech_model, cleanup_provider, cleanup_model, cleanup_level)
VALUES
  (501, 201, 'dictation', 1795166100000, 4200000, 'ok', 'example-speech', 'example-1',
   'example-cleanup', 'example-small', 'light'),
  (502, 202, 'dictation', 1795269720000, 6100000, 'ok', 'example-speech', 'example-1',
   'example-cleanup', 'example-small', 'light');
-- The timing of the first sample, as 0.3.4 to 0.4.0 write it (#1224): an update must keep these fields.
INSERT INTO span (trace_id, idx, parent, name, start_us, duration_us, fields, events)
VALUES
  (501, 0, NULL, 'dictation', 0, 4200000, '{"press_wait_us":1200}', '[]'),
  (501, 1, 0, 'speech', 3500000, 400000, '{}', '[]'),
  (501, 2, 0, 'mic_start', 0, 38000, '{"first_sample_ago_us":2500,"input":"built_in"}', '[]'),
  (502, 0, NULL, 'dictation', 0, 6100000, '{}', '[]');
