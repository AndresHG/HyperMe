-- db: dictionary.sqlite
-- Invented dictionary words (T-8, #930).
INSERT INTO entry (id, written, position, source, created_ms, uses, last_used_ms)
VALUES
  (601, 'Kubernetes', 0, 'manual', 1795166100000, 4, 1795455000000),
  (602, 'Zaragoza', 1, 'learned', 1795269720000, 0, NULL);
INSERT INTO heard (id, entry_id, heard, position, source, created_ms, uses)
VALUES (611, 601, 'cooper netties', 0, 'manual', 1795166100000, 2);
INSERT INTO suggestion (entry_written, heard, seen, first_seen_ms, last_app)
VALUES ('Zaragoza', 'sara gosa', 2, 1795336800000, 'Notes');
INSERT INTO dismissed (entry_written, heard) VALUES ('Kubernetes', 'cube');
