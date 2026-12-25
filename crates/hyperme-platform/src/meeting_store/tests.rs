//! Spec 1293, AC-17 and AC-18: what the store keeps, and what it must not. All words are invented.

use std::path::Path;

use super::*;

struct Place {
    dir: PathBuf,
    store: SqliteMeetingStore,
}

impl Place {
    fn new(name: &str) -> Place {
        let dir =
            std::env::temp_dir().join(format!("hyperme-meetings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = open(&dir);
        Place { dir, store }
    }

    /// As after HyperMe was killed and started again.
    fn relaunch(&mut self) {
        self.store = open(&self.dir);
    }

    fn sound(&self, id: &MeetingId) -> PathBuf {
        self.dir.join("meetings").join(&id.0)
    }

    /// One that has ended, with every step running by itself.
    fn meeting(&self) -> MeetingId {
        let id = self.recorded(&[Step::Read, Step::Clean, Step::Notes]);
        self.store.end(&id, 8_000).unwrap();
        id
    }

    /// One that is still recorded.
    fn recorded(&self, by_themselves: &[Step]) -> MeetingId {
        let id = self
            .store
            .create(
                &NewMeeting {
                    started_ms: 1_000,
                    utc_offset_min: 60,
                    started_by: StartedBy::Card,
                    language: "es-ES".into(),
                    cleanup: MeetingCleanup::ThisMac,
                    named: None,
                },
                by_themselves,
            )
            .unwrap();
        std::fs::create_dir_all(self.sound(&id)).unwrap();
        std::fs::write(self.sound(&id).join("me.wav"), "sound").unwrap();
        id
    }

    fn begin(&self, id: &MeetingId, step: Step) -> Run {
        let lines = self.store.steps(id).unwrap();
        let by_itself = lines.iter().any(|line| line.step == step && line.by_itself);
        self.store
            .begin(id, step, "apple", "default", by_itself, 5_000)
            .unwrap()
            .unwrap()
    }

    fn read(&self, id: &MeetingId, turns: &[NewTurn]) -> Vec<Turn> {
        let run = self.begin(id, Step::Read);
        assert_eq!(
            self.store.save_reading(&run, "es-ES", turns).unwrap(),
            Saved::Yes
        );
        self.store.turns(id).unwrap()
    }

    fn step(&self, id: &MeetingId, step: Step) -> StepLine {
        let lines = self.store.steps(id).unwrap();
        lines.into_iter().find(|line| line.step == step).unwrap()
    }

    /// A line of the notes that quotes these turns; the functions for it come with the notes.
    fn item(
        &self,
        id: &MeetingId,
        state: &str,
        task: Option<TaskId>,
        turns: &[TurnId],
        words: &str,
    ) -> i64 {
        let db = self.store.tasks.db();
        db.execute(
            "INSERT INTO meeting_item (meeting, kind, text, language, due_said, notes_run, state, task)
             VALUES (?1, 'open', ?2, 'es-ES', ?2, 1, ?3, ?4)",
            params![id.0, words, state, task],
        )
        .unwrap();
        let item = db.last_insert_rowid();
        for turn in turns {
            db.execute(
                "INSERT INTO meeting_quote (item, turn, words, words_from) VALUES (?1, ?2, ?3, 'raw')",
                params![item, turn.0, words],
            )
            .unwrap();
        }
        item
    }

    fn count(&self, of: &str) -> i64 {
        let db = self.store.tasks.db();
        db.query_row(&format!("SELECT count(*) FROM {of}"), [], |r| r.get(0))
            .unwrap()
    }

    /// Whether these words are anywhere in the bytes of the database or its journal.
    fn on_disk(&self, words: &str) -> bool {
        ["hyperme.sqlite3", "hyperme.sqlite3-wal"]
            .iter()
            .any(|file| {
                let bytes = std::fs::read(self.dir.join(file)).unwrap_or_default();
                bytes.windows(words.len()).any(|w| w == words.as_bytes())
            })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn open(dir: &Path) -> SqliteMeetingStore {
    let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    SqliteMeetingStore::open(Arc::new(tasks), dir.join("meetings")).unwrap()
}

fn turn(side: TurnSide, start_ms: i64, end_ms: i64, words: &str) -> NewTurn {
    NewTurn {
        side,
        start_ms,
        end_ms,
        words: words.into(),
    }
}

/// To-dos put straight in: their store's own functions are async and proven elsewhere.
fn todo(store: &SqliteMeetingStore, title: &str) -> TaskId {
    let db = store.tasks.db();
    db.execute(
        "INSERT INTO task (title, created_at, arrived_day) VALUES (?1, 1, '2026-12-24')",
        [title],
    )
    .unwrap();
    db.last_insert_rowid()
}

/// AC-18: turns keep their ids after a second reading, a correction wins, a deletion cut short
/// ends at the next launch, and a late step writes nothing back.
#[test]
fn readings_and_fixes() {
    let mut place = Place::new("readings");
    let id = place.meeting();
    let first = place.read(
        &id,
        &[
            turn(TurnSide::Them, 2_000, 4_000, "second"),
            turn(TurnSide::Me, 0, 1_000, "first"),
        ],
    );
    assert_eq!(
        first.iter().map(Turn::words).collect::<Vec<_>>(),
        ["first", "second"]
    );

    // A correction wins over the cleaned words, whichever comes first, and marks what came after.
    let run = place.begin(&id, Step::Clean);
    let cleaned = [
        (first[0].id, "First.".to_string()),
        (first[1].id, "Second.".to_string()),
    ];
    assert_eq!(
        place.store.save_cleaned(&run, &cleaned).unwrap(),
        Saved::Yes
    );
    let notes = place.begin(&id, Step::Notes);
    assert_eq!(
        place.store.end_step(&notes, StepState::Done).unwrap(),
        Saved::Yes
    );
    assert!(place.store.correct(first[0].id, Some("Fist.")).unwrap());
    let now = place.store.turns(&id).unwrap();
    assert_eq!(
        now.iter().map(Turn::words).collect::<Vec<_>>(),
        ["Fist.", "Second."]
    );
    assert!(place.step(&id, Step::Notes).from_older_words);
    assert!(!place.step(&id, Step::Clean).from_older_words);
    assert!(place.store.correct(first[0].id, None).unwrap());
    assert_eq!(place.store.turns(&id).unwrap()[0].words(), "First.");

    // A second reading: new turns, the old ones still there for what quotes them.
    let second = place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "again")]);
    assert_eq!(second.len(), 1);
    assert!(first.iter().all(|old| old.id != second[0].id));
    assert_eq!(place.count("meeting_turn"), 3);
    assert!(place.step(&id, Step::Clean).from_older_words);
    assert!(
        !place.store.correct(first[0].id, Some("late")).unwrap(),
        "a turn nobody sees"
    );

    // A step that was running when a word changed writes nothing, and waits again.
    let late = place.begin(&id, Step::Clean);
    assert!(place.store.correct(second[0].id, Some("mine")).unwrap());
    let words = [(second[0].id, "late".to_string())];
    assert_eq!(
        place.store.save_cleaned(&late, &words).unwrap(),
        Saved::WaitsAgain
    );
    assert_eq!(place.step(&id, Step::Clean).state, StepState::Waiting);
    assert_eq!(place.store.turns(&id).unwrap()[0].cleaned, None);

    // Begun twice, only the last one saves.
    let old = place.begin(&id, Step::Clean);
    let new = place.begin(&id, Step::Clean);
    assert_eq!(place.store.save_cleaned(&old, &words).unwrap(), Saved::No);
    assert_eq!(place.store.save_cleaned(&new, &words).unwrap(), Saved::Yes);

    // HyperMe ends in the middle of a step.
    let cut = place.begin(&id, Step::Read);
    place.relaunch();
    assert_eq!(place.step(&id, Step::Read).state, StepState::CutOff);
    assert_eq!(
        place.store.save_reading(&cut, "es-ES", &[]).unwrap(),
        Saved::No
    );

    // A reading with no words is not a failed one.
    place.read(&id, &[]);
    assert_eq!(place.step(&id, Step::Read).state, StepState::Empty);

    // Deleted while a step runs, and HyperMe ends before the sound goes.
    let running = place.begin(&id, Step::Read);
    let other = place.meeting();
    let sound = place.sound(&id);
    place.store.delete(&id, 9_000).unwrap();
    std::fs::create_dir_all(&sound).unwrap();
    std::fs::write(sound.join("me.wav"), "left").unwrap();
    let saved = place
        .store
        .save_reading(&running, "es-ES", &[turn(TurnSide::Me, 0, 1, "late")]);
    assert_eq!(saved.unwrap(), Saved::No);
    assert_eq!(
        place.store.begin(&id, Step::Read, "", "", true, 0).unwrap(),
        None
    );
    place.relaunch();
    assert!(!sound.exists());
    assert!(
        place.sound(&other).join("me.wav").exists(),
        "another meeting's sound stays"
    );
    assert_eq!(place.store.meeting(&id).unwrap(), None);
}

/// AC-18: `erase` blanks a stretch in every reading, one made afterwards too, removes what quoted
/// it, names the accepted to-dos, and does no harm twice or in the middle of a step.
#[test]
fn erase_reaches_every_reading() {
    let place = Place::new("erase");
    let id = place.meeting();
    let first = place.read(
        &id,
        &[
            turn(TurnSide::Me, 0, 10_000, "alpha-one"),
            turn(TurnSide::Me, 10_000, 20_000, "bravo-one"),
            turn(TurnSide::Them, 0, 10_000, "charlie-one"),
        ],
    );
    let of = |turns: &[Turn], words: &str| turns.iter().find(|t| t.raw == words).unwrap().id;
    let (alpha, bravo) = (of(&first, "alpha-one"), of(&first, "bravo-one"));
    let task = todo(&place.store, "Call the hotel");
    let kept = place.item(&id, "accepted", Some(task), &[alpha, bravo], "alpha-note");
    place.item(&id, "proposed", None, &[alpha], "alpha-idea");
    place.item(&id, "removed", None, &[alpha], "alpha-gone");
    place.item(&id, "proposed", None, &[bravo], "bravo-idea");

    // The second reading heard one long turn where the first had two.
    let second = place.read(
        &id,
        &[
            turn(TurnSide::Me, 5_000, 40_000, "alpha-two bravo-two"),
            turn(TurnSide::Me, 40_000, 50_000, "delta-two"),
            turn(TurnSide::Them, 0, 10_000, "charlie-two"),
        ],
    );
    let run = place.begin(&id, Step::Read);

    assert_eq!(place.store.erase(&[alpha]).unwrap(), [task]);
    assert_eq!(
        place.store.erase(&[alpha]).unwrap(),
        [task],
        "twice does no harm"
    );
    assert!(place.store.erase(&[TurnId(999)]).unwrap().is_empty());
    let shown = place.store.turns(&id).unwrap();
    assert_eq!(
        shown.iter().map(|t| t.id).collect::<BTreeSet<_>>(),
        second.iter().map(|t| t.id).collect()
    );
    let heard = |turns: &[Turn]| {
        turns
            .iter()
            .map(|t| (t.side, t.start_ms, t.raw.clone(), t.erased))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        heard(&shown),
        [
            (TurnSide::Them, 0, "charlie-two".into(), false),
            (TurnSide::Me, 5_000, String::new(), true),
            (TurnSide::Me, 40_000, "delta-two".into(), false),
        ]
    );
    // Its neighbour in the same reading stays, and so do the lines that do not quote it.
    assert_eq!(place.count("meeting_turn WHERE raw = 'bravo-one'"), 1);
    assert_eq!(place.count("meeting_item WHERE text = 'bravo-idea'"), 1);
    assert_eq!(place.count("meeting_item"), 2);
    assert_eq!(
        place.count(&format!(
            "meeting_item WHERE id = {kept} AND text = '' AND due_said IS NULL"
        )),
        1
    );
    assert_eq!(
        place.count("task WHERE title = 'Call the hotel'"),
        1,
        "the to-do stays"
    );
    for words in [
        "alpha-one",
        "alpha-two",
        "alpha-note",
        "alpha-idea",
        "alpha-gone",
    ] {
        assert!(!place.on_disk(words), "{words} is still in the file");
    }
    assert!(
        place.on_disk("bravo-one"),
        "the look at the bytes finds what is there"
    );

    // The step that was running, and a reading made afterwards.
    let again = [
        turn(TurnSide::Me, 1_000, 9_000, "alpha-three"),
        turn(TurnSide::Me, 10_000, 40_000, "bravo-three"),
        turn(TurnSide::Them, 0, 10_000, "charlie-three"),
    ];
    assert_eq!(
        place.store.save_reading(&run, "es-ES", &again).unwrap(),
        Saved::WaitsAgain
    );
    let third = place.read(&id, &again);
    // All that was blanked then, also what only the long turn covered.
    assert_eq!(
        heard(&third),
        [
            (TurnSide::Them, 0, "charlie-three".into(), false),
            (TurnSide::Me, 1_000, String::new(), true),
            (TurnSide::Me, 10_000, String::new(), true),
        ]
    );
    assert!(!place.on_disk("alpha-three"));
    let blank = third.iter().find(|t| t.erased).unwrap().id;
    assert!(!place.store.correct(blank, Some("alpha-back")).unwrap());
    let run = place.begin(&id, Step::Clean);
    assert_eq!(
        place
            .store
            .save_cleaned(&run, &[(blank, "alpha-clean".into())])
            .unwrap(),
        Saved::Yes
    );
    assert!(
        place
            .store
            .turns(&id)
            .unwrap()
            .iter()
            .all(|t| t.cleaned.is_none())
    );
}

/// A turn of any length; some take more than a page of the file.
fn long(m: usize, n: usize) -> String {
    format!("secret{m}x ").repeat(if n % 50 == 7 { 900 } else { n % 60 })
}

/// AC-17: Delete leaves only the `meeting_gone` row, in the bytes of the file too. Many meetings of
/// many turns, so that the words cross pages, move and leave holes.
#[test]
fn nothing_left() {
    let place = Place::new("nothing");
    let mut ids = vec![];
    for m in 0..6 {
        let id = place.meeting();
        let turns: Vec<_> = (0..400)
            .map(|n| {
                let words = format!("secret{m}x raw {n} {}", long(m, n));
                turn(
                    TurnSide::Me,
                    n as i64 * 1_000,
                    n as i64 * 1_000 + 900,
                    &words,
                )
            })
            .collect();
        let read = place.read(&id, &turns);
        let run = place.begin(&id, Step::Clean);
        let cleaned: Vec<_> = read
            .iter()
            .enumerate()
            .map(|(n, t)| (t.id, format!("secret{m}x clean {n} {}", long(m, n + 3))))
            .collect();
        assert_eq!(
            place.store.save_cleaned(&run, &cleaned).unwrap(),
            Saved::Yes
        );
        for (n, t) in read.iter().enumerate().step_by(7) {
            place
                .store
                .correct(t.id, Some(&format!("secret{m}x mine {n}")))
                .unwrap();
            place.store.correct(t.id, None).unwrap();
            place.item(
                &id,
                "proposed",
                None,
                &[t.id],
                &format!("secret{m}x note {n}"),
            );
        }
        let db = place.store.tasks.db();
        db.execute(
            "UPDATE meeting SET title = ?2, event_title = ?2 WHERE id = ?1",
            params![id.0, format!("secret{m}x title")],
        )
        .unwrap();
        db.execute(
            "INSERT INTO meeting_person (meeting, name, address, presence) VALUES (?1, ?2, ?2, 'invited')",
            params![id.0, format!("secret{m}x person")],
        )
        .unwrap();
        drop(db);
        ids.push(id);
    }
    // Inside out, so that what is deleted lies between what stays.
    for m in [2, 4, 0, 5, 1, 3] {
        let word = format!("secret{m}x");
        assert!(place.on_disk(&word));
        place.store.delete(&ids[m], 9_000 + m as i64).unwrap();
        place.store.delete(&ids[m], 10_000).unwrap();
        assert!(!place.on_disk(&word), "{word} is still in the file");
        assert!(!place.sound(&ids[m]).exists());
    }
    for table in [
        "meeting",
        "meeting_person",
        "meeting_reading",
        "meeting_turn",
        "meeting_item",
        "meeting_quote",
        "meeting_step",
    ] {
        assert_eq!(place.count(table), 0, "{table}");
    }
    assert_eq!(place.count("meeting_gone"), 6);
    assert_eq!(
        place.count(&format!(
            "meeting_gone WHERE id = '{}' AND deleted_ms = 9002",
            ids[2]
        )),
        1
    );
}

/// AC-17: when only the sound goes, nothing else changes; cut short, it ends at the next launch.
#[test]
fn the_sound_goes_alone() {
    let mut place = Place::new("sound");
    let id = place.meeting();
    place.read(&id, &[turn(TurnSide::Room, 0, 1_000, "words")]);
    place.store.end(&id, 70_000).unwrap();
    let before = place.store.meeting(&id).unwrap().unwrap();
    assert_eq!(
        (before.ended_ms, before.sound, before.reading),
        (Some(8_000), Sound::Kept, Some(1))
    );
    assert_eq!(
        (before.start.started_by, before.start.cleanup),
        (StartedBy::Card, MeetingCleanup::ThisMac)
    );
    place.relaunch();
    assert!(place.sound(&id).exists());

    place.store.remove_sound(&id).unwrap();
    assert!(!place.sound(&id).exists());
    std::fs::create_dir_all(place.sound(&id)).unwrap();
    place.relaunch();
    assert!(!place.sound(&id).exists());
    assert_eq!(
        place.store.meeting(&id).unwrap().unwrap(),
        Meeting {
            sound: Sound::Gone,
            ..before
        }
    );
    assert_eq!(place.store.turns(&id).unwrap()[0].words(), "words");
}

/// The to-dos' own work goes on beside it: one that goes away takes nothing of the notes with it.
#[test]
fn a_deleted_todo_leaves_its_line() {
    let place = Place::new("todo");
    let id = place.meeting();
    let read = place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "words")]);
    let task = todo(&place.store, "Write it");
    place.item(&id, "accepted", Some(task), &[read[0].id], "note");
    place
        .store
        .tasks
        .db()
        .execute("DELETE FROM task WHERE id = ?1", [task])
        .unwrap();
    assert_eq!(place.count("meeting_item WHERE task IS NULL"), 1);
    assert!(place.store.erase(&[read[0].id]).unwrap().is_empty());
}

/// AC-18: a reading that cuts the turns elsewhere brings no forgotten word back, and the stretch
/// does not grow with each reading.
#[test]
fn a_forgotten_stretch_stays_as_it_was() {
    let place = Place::new("stretch");
    let id = place.meeting();
    let me = |from, to, words| turn(TurnSide::Me, from, to, words);
    place.read(
        &id,
        &[
            me(0, 10_000, "hello the secret is blue"),
            me(10_000, 20_000, "next"),
        ],
    );
    let second = place.read(
        &id,
        &[
            me(0, 4_000, "hello the"),
            me(4_200, 10_000, "secret is blue"),
        ],
    );
    place.store.erase(&[second[1].id]).unwrap();
    let words = |turns: Vec<Turn>| turns.into_iter().map(|t| t.raw).collect::<Vec<_>>();
    let third = [
        me(0, 4_200, "hello the secret"),
        me(4_200, 9_000, "is blue"),
        me(9_000, 30_000, "next and on"),
    ];
    assert_eq!(words(place.read(&id, &third)), ["", "", ""]);
    place.store.erase(&[second[1].id]).unwrap();
    let fourth = [
        me(0, 10_000, "hello the secret is blue"),
        me(10_000, 20_000, "next"),
        me(20_000, 30_000, "on"),
    ];
    assert_eq!(words(place.read(&id, &fourth)), ["", "next", "on"]);
}

/// AC-17: a folder that cannot be deleted keeps no word in the database, and closes nothing.
#[cfg(unix)]
#[test]
fn a_folder_that_stays_keeps_no_words() {
    use std::os::unix::fs::PermissionsExt;
    let mut place = Place::new("folder");
    let id = place.meeting();
    place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "secret-words")]);
    let lock = |place: &Place, mode| {
        std::fs::set_permissions(place.sound(&id), std::fs::Permissions::from_mode(mode)).unwrap();
    };
    lock(&place, 0o500);
    let deleted = place.store.delete(&id, 1);
    let left = place.on_disk("secret-words");
    place.relaunch();
    lock(&place, 0o700);
    assert!(deleted.is_err(), "it says so");
    assert!(!left, "the words are still in the file");
    place.relaunch();
    assert!(!place.sound(&id).exists());
}

/// Somebody else reading the file: the words go when they can, at the next launch at the latest.
#[test]
fn a_busy_file_is_swept_later() {
    let mut place = Place::new("busy");
    let id = place.meeting();
    place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "secret-words")]);
    let other = Connection::open(place.dir.join("hyperme.sqlite3")).unwrap();
    other
        .execute_batch("BEGIN; SELECT * FROM meeting_turn;")
        .unwrap();
    place
        .store
        .tasks
        .db()
        .busy_timeout(std::time::Duration::from_millis(10))
        .unwrap();
    assert!(place.store.delete(&id, 1).is_err(), "it says so");
    drop(other);
    place.relaunch();
    assert!(!place.on_disk("secret-words"));
}

/// AC-25's ground: a step ended as done is of today's words.
#[test]
fn a_step_done_again_is_not_of_older_words() {
    let place = Place::new("older");
    let id = place.meeting();
    let read = place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "words")]);
    let facts = |state| {
        let run = place.begin(&id, Step::Facts);
        assert_eq!(place.store.end_step(&run, state).unwrap(), Saved::Yes);
        place.step(&id, Step::Facts).from_older_words
    };
    assert!(!facts(StepState::Done));
    assert!(place.store.correct(read[0].id, Some("mine")).unwrap());
    assert!(facts(StepState::Failed), "a failed one changes nothing");
    assert!(!facts(StepState::Empty));
}

/// AC-17 and AC-18 in any order: SQLite leaves old copies of a row where it moves it, so what
/// matters is the bytes, right after each time. Always the same sequences.
#[test]
fn no_order_leaves_forgotten_words() {
    let mut seed = 1_293_u64;
    let mut any = move |below: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % below
    };
    let mut left = vec![];
    for round in 0..40 {
        let place = Place::new(&format!("order-{round}"));
        let mut made = 0;
        let mut words = |length: usize| {
            made += 1;
            format!("<{round}-{made}>").repeat(1 + length)
        };
        let mut ids = vec![];
        for _ in 0..12 {
            if ids.len() < 2 {
                ids.push(place.meeting());
            }
            let at = any(ids.len());
            let id: MeetingId = ids[at].clone();
            let turns = place.store.turns(&id).unwrap();
            let named = match any(5) {
                _ if turns.is_empty() => {
                    let new: Vec<_> = (0..1 + any(80) as i64)
                        .map(|n| turn(TurnSide::Me, n * 1_000, n * 1_000 + 900, &words(any(60))))
                        .collect();
                    place.read(&id, &new);
                    continue;
                }
                0 | 1 => {
                    let run = place.begin(&id, Step::Clean);
                    let new: Vec<_> = turns.iter().map(|t| (t.id, words(any(60)))).collect();
                    assert_eq!(place.store.save_cleaned(&run, &new).unwrap(), Saved::Yes);
                    continue;
                }
                2 => {
                    for _ in 0..10 {
                        let t = &turns[any(turns.len())];
                        place.store.correct(t.id, Some(&words(any(60)))).unwrap();
                    }
                    continue;
                }
                3 => {
                    let from = any(turns.len());
                    let named = &turns[from..turns.len().min(from + 5)];
                    let ids: Vec<_> = named.iter().map(|t| t.id).collect();
                    place.store.erase(&ids).unwrap();
                    named
                }
                _ => {
                    place.store.delete(&id, 1).unwrap();
                    ids.remove(at);
                    &turns[..]
                }
            };
            let file = std::fs::read(place.dir.join("hyperme.sqlite3")).unwrap();
            let file = String::from_utf8_lossy(&file);
            for t in named {
                let all = [Some(&t.raw), t.cleaned.as_ref(), t.corrected.as_ref()];
                for words in all.into_iter().flatten().filter(|w| !w.is_empty()) {
                    let one = words.split_inclusive('>').next().unwrap();
                    if file.contains(one) {
                        left.push(one.to_string());
                    }
                }
            }
        }
    }
    assert!(left.is_empty(), "still in the file: {left:?}");
}

/// AC-21: the setting of when it was recorded comes back as it was, with the service it named, and a word nobody knows is an
/// error, never Cloud.
#[test]
fn the_setting_it_was_recorded_with_stays() {
    let place = Place::new("setting");
    let service = Service {
        provider: "groq".into(),
        endpoint: "https://api.groq.com/openai/v1".into(),
    };
    for (cleanup, named) in [
        (MeetingCleanup::Off, None),
        (MeetingCleanup::ThisMac, None),
        (MeetingCleanup::Cloud, Some(service)),
    ] {
        let new = NewMeeting {
            started_ms: 1_000,
            utc_offset_min: 60,
            started_by: StartedBy::Card,
            language: "es-ES".into(),
            cleanup,
            named,
        };
        let id = place.store.create(&new, &[]).unwrap();
        assert_eq!(place.store.meeting(&id).unwrap().unwrap().start, new);
        let db = place.store.tasks.db();
        db.execute("UPDATE meeting SET cleanup = 'x' WHERE id = ?1", [&id.0])
            .unwrap();
        drop(db);
        assert!(place.store.meeting(&id).is_err());
    }
}

/// AC-38: only what the yes or the switch asked for runs by itself. The switch turns on only
/// while the meeting is recorded, and a pressed step that is interrupted never starts again.
#[test]
fn only_what_was_asked_for_runs_by_itself() {
    let mut place = Place::new("by-itself");
    let steps = |place: &Place, id: &MeetingId| -> Vec<(Step, StepState, bool)> {
        let lines = place.store.steps(id).unwrap();
        lines
            .iter()
            .map(|l| (l.step, l.state, l.by_itself))
            .collect()
    };
    let begin = |place: &Place, id: &MeetingId, step, by_itself| {
        let run = place.store.begin(id, step, "groq", "m", by_itself, 0);
        run.unwrap()
    };
    let read = (Step::Read, StepState::Waiting, true);
    let clean = (Step::Clean, StepState::Waiting, true);
    let notes = (Step::Notes, StepState::Waiting, true);

    // Cleaning sends the text too, so it is never on without the notes.
    let id = place.recorded(&[Step::Read, Step::Clean]);
    assert_eq!(steps(&place, &id), [read]);
    let set = |place: &Place, id: &MeetingId, step, on| place.store.set_by_itself(id, step, on);
    assert!(!set(&place, &id, Step::Clean, true).unwrap());
    assert!(set(&place, &id, Step::Notes, true).unwrap());
    assert!(set(&place, &id, Step::Clean, true).unwrap());
    assert_eq!(steps(&place, &id), [read, clean, notes]);
    assert_eq!(begin(&place, &id, Step::Read, true), None, "still recorded");
    assert!(set(&place, &id, Step::Notes, false).unwrap());
    assert!(!set(&place, &id, Step::Notes, false).unwrap());
    assert_eq!(steps(&place, &id), [read]);
    place.store.end(&id, 9_000).unwrap();
    assert!(!set(&place, &id, Step::Notes, true).unwrap());
    assert_eq!(begin(&place, &id, Step::Notes, true), None, "turned off");
    let words = place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "alpha")]);

    // From a press, also on a step that ran by itself before: a correction in the middle, and
    // HyperMe ending.
    let asked = place.meeting();
    let more = place.read(&asked, &[turn(TurnSide::Me, 0, 1_000, "alpha")]);
    let run = begin(&place, &asked, Step::Notes, true).unwrap();
    let saved = place.store.end_step(&run, StepState::Done).unwrap();
    assert_eq!(saved, Saved::Yes);
    let failed = (Step::Notes, StepState::Failed, false);
    for (id, turn) in [(&id, words[0].id), (&asked, more[0].id)] {
        let pressed = begin(&place, id, Step::Notes, false).unwrap();
        assert_eq!(begin(&place, id, Step::Clean, true), None);
        assert!(place.store.correct(turn, Some("bravo")).unwrap());
        let saved = place.store.end_step(&pressed, StepState::Done).unwrap();
        assert_eq!(saved, Saved::No);
        assert_eq!(*steps(&place, id).last().unwrap(), failed);
        place.store.wait(id, Step::Notes).unwrap();
        assert_eq!(*steps(&place, id).last().unwrap(), failed);
        let _cut = begin(&place, id, Step::Notes, false).unwrap();
        place.relaunch();
        assert_eq!(*steps(&place, id).last().unwrap(), failed);
    }

    // By itself: cut off, and left to run, until the service may no longer read by itself.
    let cut = place.meeting();
    let _cut = begin(&place, &cut, Step::Notes, true).unwrap();
    place.relaunch();
    let left = (Step::Notes, StepState::CutOff, true);
    assert_eq!(steps(&place, &cut), [read, clean, left]);
    assert!(set(&place, &cut, Step::Notes, false).unwrap());
    assert_eq!(steps(&place, &cut), [read, failed]);
}
