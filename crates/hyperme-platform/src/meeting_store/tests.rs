//! Spec 1293, AC-17 and AC-18: what the store keeps, and what it must not. All words are invented.

use std::path::Path;

use hyperme_core::meeting_keep::{KeepSound, delete_old_sound, sound_due};
use hyperme_core::tasks::Source;

use super::*;

/// What every meeting here lost, and what every reading found.
const LOST: Gap = Gap {
    side: TurnSide::Them,
    from_ms: 3_000,
    to_ms: 5_500,
};
const SIDES: [ReadSide; 2] = [
    ReadSide {
        side: TurnSide::Me,
        had: Had::Words,
    },
    ReadSide {
        side: TurnSide::Them,
        had: Had::SoundNoWords,
    },
];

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
        self.store.end(&id, 8_000, &[LOST]).unwrap();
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
            self.store
                .save_reading(&run, "es-ES", &SIDES, turns)
                .unwrap(),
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
        place.store.save_reading(&cut, "es-ES", &[], &[]).unwrap(),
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
    let saved = place.store.save_reading(
        &running,
        "es-ES",
        &SIDES,
        &[turn(TurnSide::Me, 0, 1, "late")],
    );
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
        place
            .store
            .save_reading(&run, "es-ES", &SIDES, &again)
            .unwrap(),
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
        assert!(place.count("meeting_side") > 0 && place.count("meeting_gap") > 0);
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
        "meeting_side",
        "meeting_gap",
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
    place.store.end(&id, 70_000, &[]).unwrap();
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

    assert!(place.store.remove_sound(&id).unwrap());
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

/// AC-16 and AC-36: what each side had comes back with the reading that is shown, also when its
/// words were forgotten; the gaps are those of the first close; and why a reading could not be made
/// stays until another begins.
#[test]
fn each_side_and_its_gaps_come_back() {
    let mut place = Place::new("each-side");
    let id = place.recorded(&[Step::Read]);
    let early = Gap {
        side: TurnSide::Me,
        from_ms: 0,
        to_ms: 400,
    };
    place.store.end(&id, 8_000, &[LOST, early]).unwrap();
    place.store.end(&id, 9_000, &[LOST]).unwrap();
    place.store.say_not_read(&id, "no recognizer").unwrap();
    place.relaunch();
    let meeting = |place: &Place| place.store.meeting(&id).unwrap().unwrap();
    let before = meeting(&place);
    assert_eq!(before.gaps, [early, LOST]);
    assert!(before.sides.is_empty());
    assert_eq!(before.not_read.as_deref(), Some("no recognizer"));

    let read = place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "words")]);
    assert_eq!(meeting(&place).sides, SIDES);
    assert_eq!(meeting(&place).not_read, None);
    place.store.erase(&[read[0].id]).unwrap();
    assert_eq!(meeting(&place).sides, SIDES);

    let none = [TurnSide::Me, TurnSide::Them].map(|side| ReadSide {
        side,
        had: Had::NoFile,
    });
    let run = place.begin(&id, Step::Read);
    let saved = place.store.save_reading(&run, "es-ES", &none, &[]);
    assert_eq!(saved.unwrap(), Saved::Yes);
    let after = meeting(&place);
    assert_eq!((after.sides, after.gaps), (none.to_vec(), before.gaps));
}

/// AC-19 (R-30): what a failed try found in the sound goes with the sound, and the text stays.
#[test]
fn what_a_try_found_goes_with_the_sound() {
    let place = Place::new("tried-gone");
    let id = place.meeting();
    place.read(&id, &[turn(TurnSide::Me, 0, 1_000, "words")]);
    let run = place.begin(&id, Step::Read);
    let saved = place.store.save_not_read(&run, &SIDES, "no words");
    assert_eq!(saved, Ok(Saved::Yes));
    let meeting = || place.store.meeting(&id).unwrap().unwrap();
    assert_eq!(meeting().tried, SIDES);
    assert_eq!(meeting().tried_language.as_deref(), Some("es-ES"));

    assert!(place.store.remove_sound(&id).unwrap());
    assert!(meeting().tried.is_empty());
    assert_eq!(meeting().tried_language, None);
    assert_eq!(meeting().sides, SIDES);
    assert_eq!(place.store.turns(&id).unwrap().len(), 1);
}

/// AC-19 (R-30): a try in another language that gave no words leaves the meeting in the language of
/// its text, and says which one it tried. With no text there is none to go back to.
#[test]
fn a_try_with_no_words_goes_back_to_the_language_of_the_text() {
    let place = Place::new("tried-language");
    let fails = |id: &MeetingId| {
        let run = place.begin(id, Step::Read);
        let saved = place.store.save_not_read(&run, &SIDES, "no words");
        assert_eq!(saved, Ok(Saved::Yes));
        let meeting = place.store.meeting(id).unwrap().unwrap();
        (meeting.start.language, meeting.tried_language)
    };
    // The meeting is in Spanish, and the text there is was read in English.
    let id = place.meeting();
    let run = place.begin(&id, Step::Read);
    let words = [turn(TurnSide::Me, 0, 1_000, "words")];
    let saved = place.store.save_reading(&run, "en-US", &SIDES, &words);
    assert_eq!(saved, Ok(Saved::Yes));
    assert_eq!(fails(&id), ("en-US".into(), Some("es-ES".into())));

    let never_read = place.meeting();
    assert_eq!(fails(&never_read), ("es-ES".into(), Some("es-ES".into())));
}

/// AC-19 (R-30): there is sound only when a file of some side has more than its header, so a crash
/// that left none, or empty files, is told from a sound that is kept.
#[test]
fn there_is_sound_when_a_file_has_some() {
    let place = Place::new("has-sound");
    let id = place.meeting();
    let write = |side: &str, bytes: usize| {
        std::fs::write(place.sound(&id).join(side), vec![0u8; bytes]).unwrap();
    };
    write("me.wav", 44);
    assert!(!place.store.has_sound(&id));
    write("them.wav", 46);
    assert!(place.store.has_sound(&id));
    std::fs::remove_dir_all(place.sound(&id)).unwrap();
    assert!(!place.store.has_sound(&id));
}

/// 1356 AC-1, AC-3, and spec 1293's AC-17: after 30 days the sound of a meeting that was read is
/// gone and nothing else is. One that is recorded, and one whose reading failed, keep theirs.
#[test]
fn old_sound_is_deleted_and_nothing_else() {
    const DAYS_30: i64 = 30 * 24 * 60 * 60 * 1000;
    let mut place = Place::new("old-sound");
    let old = place.meeting();
    let turns = place.read(&old, &[turn(TurnSide::Me, 0, 1_000, "words")]);
    let task = todo(&place.store, "a to-do");
    place.item(&old, "accepted", Some(task), &[turns[0].id], "words");
    let recorded = place.recorded(&[Step::Read]);
    let unread = place.meeting();
    let run = place.begin(&unread, Step::Read);
    assert_eq!(
        place.store.end_step(&run, StepState::Failed).unwrap(),
        Saved::Yes
    );
    let kept = |place: &Place| {
        let meeting = place.store.meeting(&old).unwrap().unwrap();
        let (turns, items) = (place.store.turns(&old), place.store.items(&old));
        (meeting, turns.unwrap(), items.unwrap(), place.count("task"))
    };
    let before = kept(&place);

    let sweep = |place: &Place, now_ms| {
        delete_old_sound(&place.store, KeepSound::ThirtyDays, now_ms).unwrap()
    };
    assert!(sweep(&place, 8_000 + DAYS_30 - 1).is_empty());
    assert_eq!(sweep(&place, 8_000 + DAYS_30), std::slice::from_ref(&old));
    assert!(!place.sound(&old).exists());
    let mut after = kept(&place);
    assert_eq!(after.0.sound, Sound::Gone, "what the page reads");
    after.0.sound = Sound::Kept;
    assert_eq!(after, before);

    // A second time there is nothing to do, and the others stay, however long it takes.
    assert!(sweep(&place, i64::MAX).is_empty());
    place.relaunch();
    for id in [&recorded, &unread] {
        assert!(place.sound(id).join("me.wav").exists());
    }
}

/// 1356 AC-1, AC-3: sound that could not be deleted is seen to be there still, and the next daily
/// look deletes it, with HyperMe open all the time; so it does with what is left of a meeting that
/// was deleted. The one being recorded, one that is kept and a folder that is nobody's stay.
#[cfg(unix)]
#[test]
fn sound_that_stays_is_tried_again() {
    use std::os::unix::fs::PermissionsExt;
    const DAYS_30: i64 = 30 * 24 * 60 * 60 * 1000;
    // One that cannot be changed, and one that cannot even be looked into.
    for (name, locked) in [("stays-500", 0o500), ("stays-000", 0o000)] {
        let place = Place::new(name);
        let [old, deleted] = [place.meeting(), place.meeting()];
        place.read(&old, &[turn(TurnSide::Me, 0, 1_000, "words")]);
        let unread = place.meeting();
        let recorded = place.recorded(&[Step::Read]);
        let nobodys = MeetingId("nobodys".into());
        std::fs::create_dir_all(place.sound(&nobodys)).unwrap();
        for id in [&old, &deleted, &unread, &recorded, &nobodys] {
            std::fs::write(place.sound(id).join("me.wav"), [0u8; 100]).unwrap();
        }
        let lock = |mode| {
            for id in [&old, &deleted] {
                let mode = std::fs::Permissions::from_mode(mode);
                std::fs::set_permissions(place.sound(id), mode).unwrap();
            }
        };
        let sweep = |now_ms| delete_old_sound(&place.store, KeepSound::ThirtyDays, now_ms).unwrap();
        let sound = |id| place.store.meeting(id).unwrap().unwrap().sound;

        lock(locked);
        assert!(place.store.delete(&deleted, 1).is_err());
        let first = sweep(8_000 + DAYS_30);
        let after_first = (sound(&old), place.store.sound_left(&old));
        let second = sweep(8_000 + DAYS_30);
        let after_second = place.store.sound_left(&old);
        lock(0o700);
        assert_eq!(
            first,
            std::slice::from_ref(&old),
            "its page reads otherwise"
        );
        assert_eq!(after_first, (Sound::Gone, true));
        assert!(second.is_empty() && after_second, "nothing changed");

        let third = sweep(8_000 + DAYS_30);
        assert!(third.contains(&old), "its page reads otherwise again");
        assert!(!place.sound(&old).exists() && !place.sound(&deleted).exists());
        assert!(!place.store.sound_left(&old));
        assert_eq!(place.store.turns(&old).unwrap()[0].words(), "words");
        for id in [&unread, &recorded] {
            assert_eq!(sound(id), Sound::Kept);
        }
        for id in [&unread, &recorded, &nobodys] {
            assert!(place.sound(id).join("me.wav").exists());
        }
        assert!(sweep(i64::MAX).is_empty(), "there is nothing left to do");
    }
}

/// 1356 AC-1: before the first meeting there is no folder of sound, and nothing to say. One that
/// cannot be looked into is an error, not "nothing left".
#[cfg(unix)]
#[test]
fn a_folder_of_sound_that_cannot_be_read_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new("sound-root");
    assert!(place.store.finish_deletions().unwrap().is_empty());

    place.meeting();
    let root = place.dir.join("meetings");
    let lock = |mode| {
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    lock(0o000);
    let looked = place.store.finish_deletions();
    lock(0o700);
    assert!(looked.is_err());
}

/// #1502 AC-2: Settings counts the meetings whose sound a limit would delete now, before it is saved:
/// those that [`delete_old_sound`] then deletes, and it deletes nothing itself.
#[test]
fn what_a_limit_would_delete_is_counted() {
    const DAYS_7: i64 = 7 * 24 * 60 * 60 * 1000;
    let place = Place::new("counted");
    for _ in 0..2 {
        place.read(&place.meeting(), &[turn(TurnSide::Me, 0, 1_000, "words")]);
    }
    place.meeting();
    place.recorded(&[Step::Read]);
    let now_ms = 8_000 + DAYS_7;
    let due = |keep| sound_due(&place.store, keep, now_ms).unwrap();
    assert_eq!(due(KeepSound::ThirtyDays), 0);
    assert_eq!(due(KeepSound::SevenDays), 2);
    assert_eq!(place.store.with_sound().unwrap().len(), 4);
    let gone = delete_old_sound(&place.store, KeepSound::SevenDays, now_ms).unwrap();
    assert_eq!(gone.len(), 2);
    assert_eq!(due(KeepSound::SevenDays), 0);
}

/// 1356 AC-3: a reading that began after somebody looked still keeps its sound.
#[test]
fn the_sound_stays_while_it_is_recorded_or_read() {
    let place = Place::new("in-use");
    let id = place.recorded(&[Step::Read]);
    assert!(!place.store.remove_sound(&id).unwrap());
    place.store.end(&id, 8_000, &[]).unwrap();
    let run = place.begin(&id, Step::Read);
    assert!(!place.store.remove_sound(&id).unwrap());
    assert!(place.sound(&id).join("me.wav").exists());
    assert_eq!(
        place.store.end_step(&run, StepState::Failed).unwrap(),
        Saved::Yes
    );
    assert!(place.store.remove_sound(&id).unwrap());
    assert!(!place.sound(&id).exists());
    let late = place.store.begin(&id, Step::Read, "s", "m", true, 9_000);
    assert_eq!(late.unwrap(), None, "half of it could still be there");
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

/// AC-17: a deletion that fails after the wish was kept shows the meeting nowhere, before and
/// after a launch that fails too; the first launch that can takes the rest, words included.
#[test]
fn a_deletion_that_fails_half_way_is_finished_later() {
    let mut place = Place::new("half-way");
    let id = place.meeting();
    let run = place.begin(&id, Step::Read);
    let turns = [turn(TurnSide::Me, 0, 1_000, "secret-words")];
    let save = |place: &Place, run: &Run| place.store.save_reading(run, "es-ES", &SIDES, &turns);
    assert_eq!(save(&place, &run).unwrap(), Saved::Yes);
    let read = place.store.turns(&id).unwrap();
    place.item(&id, "proposed", None, &[read[0].id], "secret-words");
    let again = place.begin(&id, Step::Read);
    let no_delete = "CREATE TRIGGER stays BEFORE DELETE ON meeting
                     BEGIN SELECT raise(ABORT, 'the test says so'); END";
    place.store.tasks.db().execute_batch(no_delete).unwrap();

    assert!(place.store.delete(&id, 1).is_err(), "it says so");
    assert_eq!(save(&place, &again).unwrap(), Saved::No);
    for _ in 0..2 {
        let store = &place.store;
        assert!(store.meeting(&id).unwrap().is_none());
        assert!(store.all().unwrap().is_empty());
        assert!(store.left_to_do().unwrap().is_empty());
        assert!(store.with_sound().unwrap().is_empty());
        assert!(store.steps(&id).unwrap().is_empty());
        assert!(store.turns(&id).unwrap().is_empty());
        assert!(store.items(&id).unwrap().is_empty());
        assert!(!place.sound(&id).exists());
        assert_eq!(place.count("meeting"), 1);
        place.relaunch();
    }

    let db = place.store.tasks.db();
    db.execute_batch("DROP TRIGGER stays").unwrap();
    drop(db);
    place.relaunch();
    assert_eq!(place.count("meeting"), 0);
    assert!(!place.on_disk("secret-words"));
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
            let named = match any(6) {
                again if turns.is_empty() || again == 5 => {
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
            let file: String = ["hyperme.sqlite3", "hyperme.sqlite3-wal"]
                .iter()
                .map(|file| std::fs::read(place.dir.join(file)).unwrap_or_default())
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .collect();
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

// ---- The notes (AC-25) ----

fn line(kind: Kind, text: &str, owner: Owner, turn: &Turn, words: &str) -> Line {
    Line {
        kind,
        text: text.into(),
        owner,
        due_said: None,
        due: None,
        quotes: vec![Quote {
            turn: turn.id,
            words: (kind != Kind::Summary).then(|| words.into()),
            from: WordsFrom::Raw,
        }],
    }
}

fn new_task(title: &str) -> NewTask {
    let day = parse_date("2026-12-24").unwrap();
    NewTask {
        title: title.into(),
        notes: None,
        day: Some(day),
        due: None,
        source: Source::HyperMe,
        blocked_by: vec![],
        created_at: 7,
        arrived_day: day,
        check_date: false,
    }
}

impl Place {
    fn note(&self, id: &MeetingId, lines: Vec<Line>) -> Vec<Item> {
        let run = self.begin(id, Step::Notes);
        let notes = Notes {
            title: Some("Hotel and report".into()),
            lines,
            dropped: 0,
            unmended: false,
        };
        assert_eq!(self.store.save_notes(&run, &notes).unwrap(), Saved::Yes);
        self.store.items(id).unwrap()
    }

    fn texts(&self, id: &MeetingId) -> Vec<(String, ItemState)> {
        let items = self.store.items(id).unwrap();
        items.into_iter().map(|i| (i.line.text, i.state)).collect()
    }

    fn waiting(&self) -> Vec<String> {
        let items = self.store.waiting_items().unwrap();
        items.into_iter().map(|i| i.line.text).collect()
    }
}

fn talk() -> [NewTurn; 3] {
    [
        turn(
            TurnSide::Me,
            0,
            10_000,
            "mando el informe a Ana y llamo al hotel",
        ),
        turn(
            TurnSide::Them,
            10_000,
            20_000,
            "yo reviso los textos de la web",
        ),
        turn(
            TurnSide::Them,
            20_000,
            30_000,
            "quedamos en el plan pequeño",
        ),
    ]
}

/// What the notes say comes back as it was saved, with the turns it stands on.
#[test]
fn notes_come_back_as_they_were() {
    let place = Place::new("notes");
    let id = place.meeting();
    let read = place.read(&id, &talk());
    place
        .store
        .tasks
        .db()
        .execute_batch(&format!(
            "INSERT INTO meeting_person (meeting, name, is_user, role, presence) VALUES
                ('{id}', 'Leo', 1, 'organiser', 'invited'), ('{id}', 'Marta Ruiz', 0, 'guest', 'invited'),
                ('{id}', NULL, 0, 'guest', 'invited')"
        ))
        .unwrap();
    let guests = place.store.guests(&id).unwrap();
    assert_eq!(guests.len(), 1, "not the user, nor one with no name");
    assert_eq!(guests[0].name, "Marta Ruiz");

    let mut report = line(
        Kind::Open,
        "Mandar el informe",
        Owner::Me,
        &read[0],
        "mando el informe",
    );
    report.due_said = Some("el viernes".into());
    report.due = Some(parse_date("2026-12-25").unwrap());
    let lines = vec![
        line(
            Kind::Summary,
            "Hablaron de la web.",
            Owner::Unknown,
            &read[1],
            "",
        ),
        line(
            Kind::Decision,
            "El plan pequeño",
            Owner::Unknown,
            &read[2],
            "el plan pequeño",
        ),
        report,
        line(
            Kind::Open,
            "Revisar",
            Owner::Guest(guests[0].id),
            &read[1],
            "reviso los textos",
        ),
        line(
            Kind::Open,
            "Mirar",
            Owner::Said("Paco".into()),
            &read[1],
            "los textos",
        ),
    ];
    let items = place.note(&id, lines.clone());
    let kept: Vec<Line> = items.iter().map(|i| i.line.clone()).collect();
    assert_eq!(kept, lines);
    assert_eq!(items[2].turns, [read[0].clone()]);
    assert_eq!(
        place.waiting(),
        ["Mandar el informe"],
        "only his own open items wait"
    );
    assert_eq!(place.count("meeting_person WHERE is_user = 1"), 1);
    let title = || place.store.meeting(&id).unwrap().unwrap().title;
    assert_eq!(title().as_deref(), Some("Hotel and report"));
    place
        .store
        .tasks
        .db()
        .execute("UPDATE meeting SET title = 'Mine', title_by = 'user'", [])
        .unwrap();
    place.note(&id, vec![]);
    assert_eq!(title().as_deref(), Some("Mine"));
}

/// AC-25: notes made again bring back nothing removed and double nothing accepted, also after a
/// new reading; what nobody answered gives way.
#[test]
fn notes_made_again_keep_his_answers() {
    let place = Place::new("again");
    let id = place.meeting();
    let read = place.read(&id, &talk());
    let lines = |read: &[Turn], more: &str| {
        vec![
            line(
                Kind::Summary,
                &format!("Resumen{more}"),
                Owner::Unknown,
                &read[0],
                "",
            ),
            line(
                Kind::Open,
                &format!("Informe{more}"),
                Owner::Me,
                &read[0],
                "mando el informe a Ana",
            ),
            line(
                Kind::Open,
                &format!("Hotel{more}"),
                Owner::Me,
                &read[0],
                "llamo al hotel",
            ),
            line(
                Kind::Open,
                &format!("Textos{more}"),
                Owner::Unknown,
                &read[1],
                "reviso los textos de la web",
            ),
            line(
                Kind::Decision,
                &format!("Plan{more}"),
                Owner::Unknown,
                &read[2],
                "el plan pequeño",
            ),
        ]
    };
    let items = place.note(&id, lines(&read, ""));
    let task = place
        .store
        .accept(items[1].id, &new_task("Mandar el informe a Ana"))
        .unwrap();
    assert_eq!(
        place.count(
            "task WHERE title = 'Mandar el informe a Ana' AND source = 'hyperme' AND notes IS NULL"
        ),
        1
    );
    assert!(place.store.remove_item(items[2].id).unwrap());
    assert!(place.store.make_mine(items[3].id).unwrap());
    assert_eq!(place.waiting(), ["Textos"]);

    use ItemState::{Accepted, Proposed, Removed};
    let of = |list: &[(&str, ItemState)]| -> Vec<(String, ItemState)> {
        list.iter().map(|(t, s)| ((*t).to_owned(), *s)).collect()
    };
    let again = [
        ("Informe", Accepted),
        ("Hotel", Removed),
        ("Textos", Proposed),
        ("Resumen 2", Proposed),
        ("Plan 2", Proposed),
    ];
    place.note(&id, lines(&read, " 2"));
    assert_eq!(place.texts(&id), of(&again));
    assert_eq!(place.waiting(), ["Textos"], "what he made his is still his");

    // The same words in the turns of a new reading.
    let read = place.read(&id, &talk());
    place.note(&id, lines(&read, " 2"));
    assert_eq!(place.texts(&id), of(&again));
    assert_eq!(place.count("task"), 1);
    assert_eq!(
        place.count("task WHERE title = 'Mandar el informe a Ana'"),
        1,
        "with the title he gave it"
    );
    assert!(task.is_some());
}

/// AC-25: each answer counts once, and only on a line that waits.
#[test]
fn answers_count_once() {
    let place = Place::new("answers");
    let id = place.meeting();
    let read = place.read(&id, &talk());
    let items = place.note(
        &id,
        vec![
            line(
                Kind::Open,
                "Informe",
                Owner::Me,
                &read[0],
                "mando el informe",
            ),
            line(
                Kind::Open,
                "Textos",
                Owner::Said("Paco".into()),
                &read[1],
                "reviso los textos",
            ),
            line(
                Kind::Decision,
                "Plan",
                Owner::Unknown,
                &read[2],
                "el plan pequeño",
            ),
            line(Kind::Summary, "Resumen", Owner::Unknown, &read[2], ""),
        ],
    );
    let [report, texts, plan] = [items[0].id, items[1].id, items[2].id];
    let store = &place.store;
    let accept = |item| store.accept(item, &new_task("To-do")).unwrap();

    assert!(accept(texts).is_none(), "somebody else's");
    assert!(!store.make_mine(plan).unwrap(), "nobody does a decision");
    assert!(
        !store.remove_item(items[3].id).unwrap(),
        "it would come back"
    );
    assert!(!store.put_back(report).unwrap());
    assert!(store.remove_item(report).unwrap());
    assert!(!store.remove_item(report).unwrap());
    assert!(accept(report).is_none());
    assert!(store.put_back(report).unwrap());
    assert!(accept(report).is_some());
    assert!(accept(report).is_none(), "a second press");
    assert!(!store.remove_item(report).unwrap());
    assert!(!store.make_mine(report).unwrap());
    assert!(store.make_mine(texts).unwrap());
    assert_eq!(place.count("meeting_item WHERE owner_said IS NOT NULL"), 0);
    assert!(accept(texts).is_some());
    assert!(accept(ItemId(999)).is_none());
    assert_eq!(place.count("task"), 2);
    // A to-do that cannot be added leaves the line waiting.
    let item = place.note(
        &id,
        vec![line(
            Kind::Open,
            "Hotel",
            Owner::Me,
            &read[0],
            "llamo al hotel",
        )],
    );
    let mut bad = new_task("To-do");
    bad.blocked_by = vec![999];
    assert!(store.accept(item.last().unwrap().id, &bad).is_err());
    assert_eq!(place.waiting(), ["Hotel"]);
}

/// Section 5 and AC-22: a step that is no longer the last one, or whose words changed, writes
/// nothing; what was left out is told, and an empty step is only one where nothing was found.
#[test]
fn notes_of_other_words_are_not_saved() {
    let place = Place::new("late");
    let id = place.meeting();
    let read = place.read(&id, &talk());
    let notes = Notes {
        title: None,
        lines: vec![line(
            Kind::Open,
            "Informe",
            Owner::Me,
            &read[0],
            "mando el informe",
        )],
        dropped: 2,
        unmended: false,
    };
    let run = place.begin(&id, Step::Notes);
    assert!(
        place
            .store
            .correct(read[0].id, Some("no mando nada"))
            .unwrap()
    );
    assert_eq!(
        place.store.save_notes(&run, &notes).unwrap(),
        Saved::WaitsAgain
    );
    let old = place.begin(&id, Step::Notes);
    let run = place.begin(&id, Step::Notes);
    assert_eq!(place.store.save_notes(&old, &notes).unwrap(), Saved::No);
    assert!(place.store.items(&id).unwrap().is_empty());
    let step = |dropped, lines: &[Line]| {
        let run = place.begin(&id, Step::Notes);
        let notes = Notes {
            title: None,
            lines: lines.to_vec(),
            dropped,
            unmended: false,
        };
        assert_eq!(place.store.save_notes(&run, &notes).unwrap(), Saved::Yes);
        let step = place.step(&id, Step::Notes);
        (step.state, step.left_out, step.from_older_words)
    };
    assert_eq!(place.store.save_notes(&run, &notes).unwrap(), Saved::Yes);
    let facts = place.begin(&id, Step::Facts);
    let _ = place.store.end_step(&facts, StepState::Done).unwrap();
    assert_eq!(step(2, &notes.lines), (StepState::Done, 2, false));
    assert!(place.step(&id, Step::Facts).from_older_words);
    assert_eq!(step(1, &[]), (StepState::Done, 1, false));
    assert_eq!(step(0, &[]), (StepState::Empty, 0, false));
}

/// R-33, R-37: notes made again change nothing when they left out more lines than those of the same
/// text, or as many and were not mended: neither what waits nor what was answered, nor who made them. Better ones, and those of
/// another text, take the place of what waits, and what was answered stays.
#[test]
fn notes_no_better_leave_all_as_it_was() {
    let place = Place::new("no-better");
    let id = place.meeting();
    let read = place.read(&id, &talk());
    let all = [
        line(
            Kind::Open,
            "Informe",
            Owner::Me,
            &read[0],
            "mando el informe a Ana",
        ),
        line(Kind::Open, "Hotel", Owner::Me, &read[0], "llamo al hotel"),
        line(
            Kind::Open,
            "Textos",
            Owner::Unknown,
            &read[1],
            "yo reviso los textos",
        ),
        line(
            Kind::Decision,
            "Plan",
            Owner::Unknown,
            &read[2],
            "el plan pequeño",
        ),
    ];
    let save = |service: &str, lines: &[Line], dropped, unmended| {
        let run = place
            .store
            .begin(&id, Step::Notes, service, "m", false, 5_000);
        let notes = Notes {
            title: Some(service.into()),
            lines: lines.to_vec(),
            dropped,
            unmended,
        };
        let run = run.unwrap().unwrap();
        place.store.save_notes(&run, &notes).unwrap()
    };
    let step = || {
        let step = place.step(&id, Step::Notes);
        (step.state, step.left_out, step.service)
    };
    assert_eq!(save("first", &all, 1, true), Saved::Yes);
    let made = place.store.items(&id).unwrap();
    assert!(
        place
            .store
            .accept(made[0].id, &new_task("Informe"))
            .unwrap()
            .is_some()
    );
    assert!(place.store.remove_item(made[1].id).unwrap());
    assert!(place.store.make_mine(made[2].id).unwrap());
    let before = place.store.items(&id).unwrap();

    for (dropped, unmended) in [(1, true), (3, true), (2, false)] {
        assert_eq!(save("second", &all[..1], dropped, unmended), Saved::Kept);
        assert_eq!(place.store.items(&id).unwrap(), before);
        assert_eq!(step(), (StepState::Unmended, 1, "first".into()));
        let title = place.store.meeting(&id).unwrap().unwrap().title;
        assert_eq!(title.as_deref(), Some("first"));
    }

    assert_eq!(save("second", &all, 1, false), Saved::Yes);
    assert_eq!(step(), (StepState::Done, 1, "second".into()));
    let after = place.store.items(&id).unwrap();
    assert_eq!(after[..3], before[..3]);
    assert_eq!(after.len(), 4);

    assert!(place.store.correct(read[2].id, Some("yo no")).unwrap());
    assert_eq!(save("third", &[], 3, true), Saved::Yes);
    assert_eq!(place.store.items(&id).unwrap(), before[..3]);
}

/// AC-18 and AC-17 on the notes as they are saved: what quotes a forgotten turn goes, with the
/// summary and the title, and deleting the meeting leaves the to-do alone.
#[test]
fn forgetting_reaches_the_notes() {
    let place = Place::new("forget-notes");
    let id = place.meeting();
    let read = place.read(&id, &talk());
    let lines = || {
        vec![
            line(Kind::Summary, "zulu-summary", Owner::Unknown, &read[1], ""),
            line(
                Kind::Open,
                "zulu-report",
                Owner::Me,
                &read[0],
                "mando el informe a Ana",
            ),
            line(
                Kind::Open,
                "zulu-hotel",
                Owner::Me,
                &read[0],
                "llamo al hotel",
            ),
            line(
                Kind::Open,
                "Textos",
                Owner::Me,
                &read[1],
                "reviso los textos",
            ),
        ]
    };
    let items = place.note(&id, lines());
    let task = place
        .store
        .accept(items[1].id, &new_task("To-do"))
        .unwrap()
        .unwrap();
    assert_eq!(place.store.erase(&[read[0].id]).unwrap(), [task]);
    assert_eq!(place.waiting(), ["reviso los textos"]);
    let kept = place.store.items(&id).unwrap();
    assert_eq!(kept.len(), 2);
    assert!(kept[0].line.text.is_empty() && kept[0].answered().quotes.is_empty());
    assert_eq!(place.store.meeting(&id).unwrap().unwrap().title, None);
    assert!(place.step(&id, Step::Notes).from_older_words);
    for words in ["zulu-", "Hotel and report", "mando el informe"] {
        assert!(!place.on_disk(words), "{words} is still in the file");
    }

    // Asked again after new notes, it finds nothing new to forget and leaves them whole.
    place.note(
        &id,
        vec![line(Kind::Summary, "La web.", Owner::Unknown, &read[1], "")],
    );
    assert_eq!(place.store.erase(&[read[0].id]).unwrap(), [task]);
    assert_eq!(place.texts(&id).len(), 2);
    assert!(place.store.meeting(&id).unwrap().unwrap().title.is_some());

    place.store.delete(&id, 9).unwrap();
    for table in ["meeting_item", "meeting_quote", "meeting_person"] {
        assert_eq!(place.count(table), 0, "{table}");
    }
    assert_eq!(place.count("task WHERE title = 'To-do'"), 1);
}

/// AC-18: a line that quotes another turn may hold the day, the name and the matter of the
/// forgotten one. It stays, with what its own turn holds.
#[test]
fn forgotten_words_leave_the_other_lines() {
    let place = Place::new("forget-lines");
    let id = place.meeting();
    let them = |from, to, words| turn(TurnSide::Them, from, to, words);
    let read = place.read(
        &id,
        &[
            them(0, 1_000, "Manda la zulufusion a Xaquin el viernes."),
            turn(TurnSide::Me, 1_000, 2_000, "Vale, lo hago sin falta."),
            them(2_000, 3_000, "Nora llama el lunes al hotel."),
        ],
    );
    let taken = |text: &str, owner, words| {
        let mut line = line(Kind::Open, text, owner, &read[1], words);
        line.due_said = Some("el viernes".into());
        line.due = Some(parse_date("2026-12-25").unwrap());
        line
    };
    let mut nora = line(
        Kind::Open,
        "Llamar al hotel",
        Owner::Said("Nora".into()),
        &read[2],
        "llama el lunes",
    );
    nora.due_said = Some("el lunes".into());
    nora.due = Some(parse_date("2026-12-28").unwrap());
    let items = place.note(
        &id,
        vec![
            taken("Mandar la zulufusion", Owner::Me, "lo hago sin falta"),
            taken("Pedir la zulufusion", Owner::Said("Xaquin".into()), "Vale"),
            taken("Ver la zulufusion", Owner::Me, "sin falta"),
            nora.clone(),
        ],
    );
    // Whose it is came from the forgotten words, also when it is a guest.
    place
        .store
        .tasks
        .db()
        .execute_batch(&format!(
            "INSERT INTO meeting_person (meeting, name, presence) VALUES ('{id}', 'Xaquin', 'invited');
             UPDATE meeting_item SET owner = last_insert_rowid(), owner_said = NULL WHERE id = {}",
            items[1].id.0
        ))
        .unwrap();
    let task = place.store.accept(items[2].id, &new_task("To-do")).unwrap();
    assert!(task.is_some());
    assert!(place.store.erase(&[read[0].id]).unwrap().is_empty());

    let kept = place.store.items(&id).unwrap();
    let texts: Vec<_> = kept.iter().map(|i| i.line.text.as_str()).collect();
    assert_eq!(
        texts,
        ["lo hago sin falta", "Vale", "sin falta", "llama el lunes"]
    );
    assert_eq!(kept[0].line.owner, Owner::Me);
    assert_eq!(kept[1].line.owner, Owner::Unknown);
    assert_eq!((&kept[0].line.due_said, kept[0].line.due), (&None, None));
    nora.text = "llama el lunes".into();
    assert_eq!(kept[3].line, nora);
    assert_eq!(
        place.waiting(),
        ["lo hago sin falta"],
        "his to-do still waits"
    );
    for words in ["zulufusion", "el viernes", "2026-12-25"] {
        assert!(!place.on_disk(words), "{words} is still in the file");
    }

    // Lines made from words read before that, by a step begun after it.
    let late = vec![
        line(
            Kind::Open,
            "zulufusion",
            Owner::Me,
            &read[0],
            "Manda la zulufusion",
        ),
        line(Kind::Summary, "zulufusion", Owner::Unknown, &read[0], ""),
    ];
    place.note(&id, late);
    assert_eq!(
        place.texts(&id),
        [("sin falta".to_owned(), ItemState::Accepted)]
    );
    assert_eq!(place.step(&id, Step::Notes).left_out, 2);
    assert!(!place.on_disk("zulufusion"));
}

/// Nothing done to one meeting reaches another with the same words.
#[test]
fn two_meetings_stay_apart() {
    let place = Place::new("two");
    let (old, new) = (place.meeting(), place.meeting());
    place
        .store
        .tasks
        .db()
        .execute(
            "UPDATE meeting SET started_ms = 2000 WHERE id = ?1",
            [&new.0],
        )
        .unwrap();
    let (first, second) = (place.read(&old, &talk()), place.read(&new, &talk()));
    let lines = |of: &str, read: &[Turn]| {
        vec![
            line(
                Kind::Summary,
                &format!("Resumen {of}"),
                Owner::Unknown,
                &read[1],
                "",
            ),
            line(
                Kind::Open,
                &format!("Informe {of}"),
                Owner::Me,
                &read[0],
                "mando el informe a Ana",
            ),
            line(
                Kind::Open,
                &format!("Hotel {of}"),
                Owner::Me,
                &read[0],
                "llamo al hotel",
            ),
        ]
    };
    let items = place.note(&old, lines("old", &first));
    // A line that quotes the other meeting is left out, of both notes of this one: the second ones
    // would not take the place of the first if they left out more (R-33).
    let with_lost = |of: &str| {
        let mut lines = lines(of, &second);
        let other = "of the other meeting";
        lines.push(line(Kind::Open, other, Owner::Me, &first[0], "mando"));
        lines
    };
    assert_eq!(place.note(&new, with_lost("new")).len(), 3);
    assert_eq!(
        place.waiting(),
        ["Informe new", "Hotel new", "Informe old", "Hotel old"],
        "the newest meeting first"
    );
    let task = place.store.accept(items[1].id, &new_task("To-do")).unwrap();
    assert!(place.store.remove_item(items[2].id).unwrap());
    place.note(&new, with_lost("newer"));
    assert_eq!(place.step(&new, Step::Notes).left_out, 1);
    let whole = place.texts(&new);
    let texts: Vec<_> = whole.iter().map(|(text, _)| &**text).collect();
    assert_eq!(texts, ["Resumen newer", "Informe newer", "Hotel newer"]);

    assert_eq!(
        place.store.erase(&[first[0].id]).unwrap(),
        Vec::from_iter(task)
    );
    assert_eq!(place.texts(&new), whole);
    assert!(place.store.meeting(&new).unwrap().unwrap().title.is_some());
    assert!(!place.step(&new, Step::Notes).from_older_words);
    place.store.delete(&old, 9).unwrap();
    assert_eq!(place.texts(&new), whole);
    assert_eq!(place.waiting(), ["Informe newer", "Hotel newer"]);
}

/// AC-21: the setting of when it was recorded comes back as it was, with the service it named,
/// and a word nobody knows is an error, never Cloud.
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
    place.store.end(&id, 9_000, &[]).unwrap();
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

/// AC-12 (R-19): the language changes only for sound that can be read again now, and then the
/// reading waits, so that a launch goes on with it. The text of before stays, and what a failed try
/// found in the other language does not.
#[test]
fn the_language_changes_while_the_sound_can_be_read() {
    let place = Place::new("language");
    let language = |id: &MeetingId| place.store.meeting(id).unwrap().unwrap().start.language;
    let open = place.recorded(&[Step::Read]);
    assert!(!place.store.set_language(&open, "en-US").unwrap());

    let id = place.meeting();
    place.read(&id, &[]);
    let run = place.begin(&id, Step::Read);
    let tried = place.store.save_not_read(&run, &SIDES, "no words");
    assert_eq!(tried, Ok(Saved::Yes));
    assert!(place.store.set_language(&id, "en-US").unwrap());
    let after = place.store.meeting(&id).unwrap().unwrap();
    assert_eq!((after.tried, after.sides), (vec![], SIDES.to_vec()));
    assert_eq!(language(&id), "en-US");
    assert_eq!(place.step(&id, Step::Read).state, StepState::Waiting);
    assert_eq!(place.store.meeting(&id).unwrap().unwrap().reading, Some(1));
    let run = place.begin(&id, Step::Read);
    assert!(!place.store.set_language(&id, "es-ES").unwrap());
    let _ = place.store.end_step(&run, StepState::Failed).unwrap();

    assert!(place.store.remove_sound(&id).unwrap());
    assert!(!place.store.set_language(&id, "es-ES").unwrap());
    assert_eq!(language(&id), "en-US");
}

/// AC-19: the list has every meeting, the newest first, also one that is still recorded, and none
/// that was deleted.
#[test]
fn every_meeting_is_listed() {
    let place = Place::new("all");
    let (old, gone) = (place.meeting(), place.meeting());
    let new = NewMeeting {
        started_ms: 9_000,
        ..place.store.meeting(&old).unwrap().unwrap().start
    };
    let new = place.store.create(&new, &[Step::Read]).unwrap();
    place.store.delete(&gone, 10_000).unwrap();
    assert_eq!(place.store.all().unwrap(), [new, old]);
}

/// AC-17 (R-21): the question of Stop and delete is written while the meeting is recorded, and is
/// open after a restart, however the recording closed. Nothing of the meeting is deleted for it.
#[test]
fn an_open_question_outlives_a_restart() {
    let mut place = Place::new("asked");
    let (id, other) = (place.recorded(&[Step::Read]), place.meeting());
    place.store.ask_delete(&id).unwrap();
    place.relaunch();
    assert_eq!(
        place.store.asked_delete().unwrap(),
        std::slice::from_ref(&id)
    );
    place.store.end(&id, 8_000, &[]).unwrap();
    place.relaunch();
    assert_eq!(
        place.store.asked_delete().unwrap(),
        std::slice::from_ref(&id)
    );
    assert!(place.sound(&id).join("me.wav").exists());
    assert_eq!(place.step(&id, Step::Read).state, StepState::Waiting);
    assert!(place.store.meeting(&other).unwrap().is_some());
}

/// AC-17 (R-21, #1490): a store from before the question could be written down keeps its meeting,
/// asks nothing about it, and can write one down from then on.
#[test]
fn an_older_store_gains_the_question_and_keeps_its_meetings() {
    let mut place = Place::new("asked-upgrade");
    let id = place.meeting();
    let before = place.store.meeting(&id).unwrap();
    assert!(before.is_some());
    // As the file was at the meetings' own migration.
    place
        .store
        .tasks
        .db()
        .execute_batch("ALTER TABLE meeting DROP COLUMN asked_delete; PRAGMA user_version = 19;")
        .unwrap();
    place.relaunch();
    assert_eq!(place.store.meeting(&id).unwrap(), before);
    assert!(place.store.asked_delete().unwrap().is_empty());
    place.store.ask_delete(&id).unwrap();
    assert_eq!(
        place.store.asked_delete().unwrap(),
        std::slice::from_ref(&id)
    );
}

/// AC-17 (R-21): Keep takes the question back, also for the next launch, and the steps are as they
/// were.
#[test]
fn a_kept_meeting_is_not_asked_about_again() {
    let mut place = Place::new("asked-kept");
    let id = place.meeting();
    let steps = place.store.steps(&id).unwrap();
    place.store.ask_delete(&id).unwrap();
    place.store.keep(&id).unwrap();
    place.relaunch();
    assert!(place.store.asked_delete().unwrap().is_empty());
    assert_eq!(place.store.steps(&id).unwrap(), steps);
}

/// AC-17 (R-21, R-42): Delete, the answer to the question, wins over it at the next launch.
#[test]
fn a_delete_after_the_question_is_done_by_the_next_launch() {
    let mut place = Place::new("asked-deleted");
    let id = place.meeting();
    place.store.ask_delete(&id).unwrap();
    place.store.to_delete(&id, 9_000).unwrap();
    place.relaunch();
    assert!(place.store.asked_delete().unwrap().is_empty());
    assert_eq!(place.store.meeting(&id).unwrap(), None);
    assert!(!place.sound(&id).exists());
}
