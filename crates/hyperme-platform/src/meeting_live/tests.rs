//! Spec 1293, AC-30 as section 6.2b has it: live text on the real files of a meeting, with a made-up
//! recognizer. The clock is the test's.

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use hyperme_core::meeting::{Side, State as Meeting};
use hyperme_core::meeting_recorder::{Hears, MeetingFiles, Recorded};
use hyperme_core::traits::{Error, ErrorKind};
use tokio::task::JoinHandle;

use super::*;
use crate::fake_reader::{FakeReader, Reads};
use crate::meeting_files::SoundFiles;
use crate::meeting_store::SqliteMeetingStore;
use crate::task_store::SqliteTaskStore;

const QUIET: i16 = 1;

struct Call<R> {
    dir: PathBuf,
    files: SoundFiles,
    live: Arc<LiveText<R>>,
    task: JoinHandle<()>,
    /// Where the sound of both sides ends, in ms.
    at: u64,
}

impl<R> Drop for Call<R> {
    fn drop(&mut self) {
        self.task.abort();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn id() -> MeetingId {
    MeetingId("m1".into())
}

fn shown(state: Meeting) -> Shown {
    let sides = vec![(Side::Me, Hears::Sound), (Side::Them, Hears::Sound)];
    let recorded = Recorded {
        id: id(),
        since: Duration::ZERO,
        sides,
    };
    Shown {
        state,
        recording: true,
        meeting: Some(recorded),
        card: None,
        call: None,
    }
}

impl<R: MeetingReader + 'static> Call<R> {
    /// A meeting that is recorded, and nobody looks.
    async fn new(name: &str, reader: R) -> Call<R> {
        let name = format!("hyperme-live-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("meetings")).unwrap();
        let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
        let root = dir.join("meetings");
        let store = SqliteMeetingStore::open(Arc::new(tasks), root.clone()).unwrap();
        let mut files = SoundFiles::after_the_last_run(root.clone(), &store).unwrap();
        files.begin(&id(), &[Side::Me, Side::Them]).unwrap();
        let live = Arc::new(LiveText::new(reader, root, |_| Some("en-US".into())));
        live.recorded(Some(&shown(Meeting::Recording)));
        let running = live.clone();
        let task = tokio::spawn(async move { running.run().await });
        // It sees that a meeting is recorded, as long before anybody clicks.
        tokio::task::yield_now().await;
        Call {
            dir,
            files,
            live,
            task,
            at: 0,
        }
    }

    /// Records this long of these two values, in pieces of 100 ms, all at once.
    fn records(&mut self, me: i16, them: i16, ms: u64) {
        for at in (self.at..self.at + ms).step_by(100) {
            let from = Duration::from_millis(at);
            self.files.write(Side::Me, from, &[me; 1_600]).unwrap();
            self.files.write(Side::Them, from, &[them; 1_600]).unwrap();
        }
        self.at += ms;
    }

    /// All that the page would show, by time, after this long with it open.
    async fn page(&self, wait: Duration) -> Vec<(Side, i64, String)> {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            let _ = self.live.page(&id(), 0, 0);
            sleep(EACH).await;
        }
        let page = self.live.page(&id(), u32::MAX, 0).unwrap();
        let mut lines: Vec<_> = page.lines.into_iter().chain(page.changing).collect();
        lines.sort_by_key(|line| line.start_ms);
        let line = |line: Line| (line.side, line.start_ms, line.words);
        lines.into_iter().map(line).collect()
    }

    fn note(&self) -> &'static str {
        self.live.page(&id(), 0, 0).unwrap().note
    }

    fn open(&self) -> usize {
        *self.live.open.borrow()
    }
}

fn line(side: Side, start_ms: i64, words: &str) -> (Side, i64, String) {
    (side, start_ms, words.to_owned())
}

const SOON: Duration = Duration::from_secs(2);

/// AC-30: opened late it has the call from its start, both sides in the order they spoke, and then
/// what is said after; what goes on may still change.
#[tokio::test(start_paused = true)]
async fn it_has_the_whole_call_also_when_it_is_opened_late() {
    let reader = FakeReader::default();
    let mut call = Call::new("whole", reader.live()).await;
    let first = reader.learn("We start on Monday").unwrap();
    let yes = reader.learn("That works").unwrap();
    call.records(QUIET, first, 1_000);
    call.records(yes, QUIET, 1_000);
    call.records(QUIET, QUIET, 600_000);
    sleep(Duration::from_secs(30)).await;
    assert_eq!((call.open(), reader.readings()), (0, 0));

    let before = [
        line(Side::Them, 0, "live: We start on Monday"),
        line(Side::Me, 1_000, "live: That works"),
    ];
    assert_eq!(call.page(SOON).await, before);
    assert_eq!(call.note(), "");

    let more = reader.learn("I will write to them").unwrap();
    call.records(more, QUIET, 500);
    let all = call.page(SOON).await;
    assert_eq!(all[..2], before);
    let now = line(Side::Me, 602_000, "hearing: I will write to them");
    assert_eq!(all[2..], [now]);
    call.records(QUIET, QUIET, 500);
    let all = call.page(SOON).await;
    assert_eq!(
        all[2..],
        [line(Side::Me, 602_000, "live: I will write to them")]
    );
    assert_eq!(
        reader.readings(),
        0,
        "none of these counts as the text that stays"
    );
}

/// L-1: it reads while the sign is open, from a second after the click, or while the page asks, and
/// stops by itself when neither does. Opened again it goes on, and nothing shows twice.
#[tokio::test(start_paused = true)]
async fn it_reads_only_while_somebody_looks() {
    let reader = FakeReader::default();
    let mut call = Call::new("looks", reader.live()).await;
    let first = reader.learn("Hello").unwrap();
    call.records(first, QUIET, 1_000);
    call.records(QUIET, QUIET, 1_000);
    let catching_up = Words::new(CATCHING_UP, String::new());
    call.live.sign(true);
    assert_eq!(call.live.words(), catching_up);
    sleep(Duration::from_millis(500)).await;
    assert_eq!(call.open(), 0);
    sleep(SOON).await;
    assert_eq!(call.open(), 2);
    let sign = Words::new("", "Me: live: Hello".into());
    assert_eq!(call.live.words(), sign);
    call.live.sign(false);
    sleep(Duration::from_millis(100)).await;
    assert_eq!(call.open(), 0);

    let second = reader.learn("Good morning").unwrap();
    call.records(QUIET, second, 1_000);
    call.records(QUIET, QUIET, 1_000);
    let both = [
        line(Side::Me, 0, "live: Hello"),
        line(Side::Them, 2_000, "live: Good morning"),
    ];
    call.live.sign(true);
    // Not the last words of before, as if they were just said.
    assert_eq!(call.live.words(), catching_up);
    call.live.sign(false);
    assert_eq!(call.page(SOON).await, both);
    assert_eq!(call.open(), 2);
    // The page is gone, and nobody said so.
    sleep(LEASE + Duration::from_millis(100)).await;
    assert_eq!(call.open(), 0);
    assert_eq!(call.page(SOON).await, both);
}

/// L-2: the recorder's callback waits for nothing: neither for a reader that takes no sound nor for
/// somebody who holds the text.
#[tokio::test(start_paused = true)]
async fn the_recorder_never_waits_for_it() {
    let mut call = Call::new("waits", Stuck::default()).await;
    call.live.sign(true);
    call.records(QUIET, QUIET, 20_000);
    sleep(SOON).await;
    assert_eq!(call.open(), 2);
    let holds = call.live.state();
    let live = call.live.clone();
    let (done, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        live.recorded(Some(&shown(Meeting::Closing)));
        live.recorded(None);
        done.send(()).unwrap();
    });
    told.recv_timeout(Duration::from_secs(10)).unwrap();
    drop(holds);
}

/// L-4, R-13: a hold that begins 2 s back takes away the lines after it, settled ones too, and
/// nothing said in it shows; Keep going shows all of it, once; and after the end there is nothing.
#[tokio::test(start_paused = true)]
async fn nothing_said_after_the_hang_up_shows() {
    let reader = FakeReader::default();
    let mut call = Call::new("hold", reader.live()).await;
    let kept = reader.learn("Goodbye").unwrap();
    let after = reader.learn("At last").unwrap();
    call.records(kept, QUIET, 1_000);
    call.records(QUIET, QUIET, 1_000);
    call.records(after, QUIET, 1_000);
    call.records(QUIET, QUIET, 1_000);
    assert_eq!(call.page(SOON).await.len(), 2);

    let epoch = call.live.page(&id(), 0, 0).unwrap().epoch;
    call.files.hold(Duration::from_millis(2_000)).unwrap();
    call.live.recorded(Some(&shown(Meeting::Closing)));
    call.records(after, QUIET, 1_000);
    let left = [line(Side::Me, 0, "live: Goodbye")];
    assert_eq!(call.page(SOON).await, left);
    assert_eq!(call.open(), 0);
    // The page had two lines and is told to let go of them.
    let page = call.live.page(&id(), epoch, 2).unwrap();
    assert!(page.epoch != epoch && page.lines.len() == 1);
    // A second one, further back, with nothing new to show.
    call.files.hold(Duration::from_millis(500)).unwrap();
    assert_eq!(call.page(SOON).await, []);

    call.files.join_hold().unwrap();
    call.live.recorded(Some(&shown(Meeting::Recording)));
    let all = call.page(SOON).await;
    let words: Vec<_> = all.iter().map(|(_, _, words)| &**words).collect();
    assert_eq!(
        words,
        ["live: Goodbye", "live: At last", "hearing: At last"]
    );

    call.files.close(None).unwrap();
    call.live.recorded(None);
    call.live.gone().await;
    assert_eq!(call.open(), 0);
    assert_eq!(call.live.page(&id(), 0, 0), None);
    assert!(!format!("{:?}", call.live.words()).contains("last"));
    assert!(call.live.state().lines.is_empty());
}

/// L-6: a side that has kept up for a minute is not read again from before that; but a hold may take
/// away words that began earlier and had not settled, and Keep going reads those from their start.
#[tokio::test(start_paused = true)]
async fn a_long_sentence_is_whole_after_a_hold() {
    let reader = FakeReader::default();
    let mut call = Call::new("long", reader.live()).await;
    let long = reader.learn("And one more thing").unwrap();
    call.records(long, QUIET, 3_000);
    let whole = [line(Side::Me, 0, "hearing: And one more thing")];
    assert_eq!(call.page(KEPT_UP * 2 + SOON).await, whole);
    let sure = || call.live.reach(Side::Me).sure.load(Ordering::Relaxed);
    assert_eq!(sure(), 48_000);

    call.files.hold(Duration::from_millis(2_900)).unwrap();
    call.live.recorded(Some(&shown(Meeting::Closing)));
    assert_eq!(call.page(SOON).await, []);
    call.files.join_hold().unwrap();
    call.live.recorded(Some(&shown(Meeting::Recording)));
    assert_eq!(call.page(SOON).await, whole);

    // Opened again, two readings fail before one goes well.
    call.page(KEPT_UP * 2 + SOON).await;
    assert_eq!(sure(), 48_000);
    sleep(LEASE * 2).await;
    reader.reads(Reads::Fails);
    assert_eq!(call.page(AGAIN.0 + SOON).await, []);
    reader.reads(Reads::Well);
    assert_eq!(call.page(AGAIN.0 * 2 + SOON).await, whole);
}

/// L-7: words that may change give their place to the next ones of their side, and to a settled
/// line, which may settle after a later one of the other side.
#[test]
fn the_next_words_take_the_place_of_those_they_overlap() {
    let mut state = State::default();
    let line = |side, start_ms, end_ms, words: &str| Line {
        side,
        start_ms,
        end_ms,
        words: words.into(),
    };
    state.put(line(Side::Them, 0, 900, "We"), false);
    state.put(line(Side::Me, 500, 700, "Yes"), true);
    state.put(line(Side::Them, 0, 2_000, "We start"), false);
    state.put(line(Side::Them, 2_000, 2_500, "on"), false);
    assert_eq!(state.changing.len(), 2);
    assert_eq!(state.from(Side::Them, 9), 0);
    state.put(line(Side::Them, 0, 2_000, ""), false);
    state.put(line(Side::Them, 0, 2_000, "We started"), true);
    let words = |lines: &[Line]| lines.iter().map(|l| l.words.clone()).collect::<Vec<_>>();
    assert_eq!(words(&state.lines), ["Yes", "We started"]);
    assert_eq!(words(&state.changing), ["on"]);
    assert_eq!(state.from(Side::Them, 9), 32_000);
    state.changing.clear();
    assert_eq!(state.from(Side::Them, 9), 32_000);
    assert_eq!(state.from(Side::Them, 40_000), 40_000);
    assert_eq!(format!("{:?}", state.lines[0]), "Me 500..700 ms");
}

/// L-8: a side that fails says so, is opened again later each time, and shows all when it works; and
/// with no model it is not tried again by itself.
#[tokio::test(start_paused = true)]
async fn a_side_that_fails_is_opened_again() {
    let reader = FakeReader::default();
    let mut call = Call::new("fails", reader.live()).await;
    let first = reader.learn("Hello").unwrap();
    call.records(first, QUIET, 1_000);
    call.records(QUIET, QUIET, 1_000);
    reader.reads(Reads::Fails);
    assert_eq!(call.page(SOON).await, []);
    assert_eq!(call.note(), STOPPED);
    reader.reads(Reads::Well);
    let all = call.page(Duration::from_secs(20)).await;
    assert_eq!(all, [line(Side::Me, 0, "live: Hello")]);
    assert_eq!(call.note(), "", "the side where nobody spoke works too");

    sleep(LEASE * 2).await;
    reader.reads(Reads::NoModel);
    call.page(SOON).await;
    assert_eq!((call.note(), call.open()), (NO_MODEL, 0));
}

/// A recognizer that cannot say at first whether it has the language.
struct Busy(FakeReader, AtomicUsize);

impl MeetingReader for Busy {
    fn provider(&self) -> &str {
        self.0.provider()
    }
    fn model(&self) -> &str {
        self.0.model()
    }
    async fn ready(&self, language: &str) -> Result<bool, Error> {
        if self.1.fetch_add(1, Ordering::Relaxed) == 0 {
            return Err(Error {
                kind: ErrorKind::Other,
                message: String::new(),
            });
        }
        self.0.ready(language).await
    }
    async fn read(
        &self,
        language: &str,
        sound: Pieces,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) -> Result<(), Error> {
        self.0.read(language, sound, on_heard).await
    }
}

/// L-8: a recognizer that cannot be asked is asked again, with live text left open.
#[tokio::test(start_paused = true)]
async fn a_recognizer_that_does_not_answer_is_asked_again() {
    let reader = FakeReader::default();
    let first = reader.learn("Hello").unwrap();
    let mut call = Call::new("busy", Busy(reader.live(), AtomicUsize::new(0))).await;
    call.records(first, QUIET, 1_000);
    call.records(QUIET, QUIET, 1_000);
    assert_eq!(call.page(SOON).await, []);
    assert_eq!(call.note(), STOPPED);
    let all = call.page(AGAIN.0).await;
    assert_eq!(all, [line(Side::Me, 0, "live: Hello")]);
}

/// A recognizer that takes no sound and says nothing.
#[derive(Default)]
struct Stuck {
    opened: Arc<AtomicUsize>,
}

impl MeetingReader for Stuck {
    fn provider(&self) -> &str {
        "test"
    }
    fn model(&self) -> &str {
        "stuck"
    }
    async fn ready(&self, _: &str) -> Result<bool, Error> {
        Ok(true)
    }
    async fn read(
        &self,
        _: &str,
        _sound: Pieces,
        _: &mut (dyn FnMut(Heard) + Send),
    ) -> Result<(), Error> {
        self.opened.fetch_add(1, Ordering::Relaxed);
        std::future::pending::<()>().await;
        Err(Error {
            kind: ErrorKind::Other,
            message: String::new(),
        })
    }
}

/// L-10: with a note the sign has one line of words, since its box has no room for two.
#[tokio::test(start_paused = true)]
async fn a_note_takes_the_place_of_a_line_on_the_sign() {
    let reader = FakeReader::default();
    let mut call = Call::new("room", reader.live()).await;
    let first = reader.learn("Hello").unwrap();
    let second = reader.learn("Good morning").unwrap();
    call.records(first, QUIET, 1_000);
    call.records(QUIET, second, 1_000);
    call.records(QUIET, QUIET, 1_000);
    call.live.sign(true);
    sleep(SOON).await;
    let two = Words::new("", "Me: live: Hello\nOthers: live: Good morning".into());
    assert_eq!(call.live.words(), two);
    call.live.state().fails.push(Side::Me);
    let one = Words::new(NOT_ME, "Others: live: Good morning".into());
    assert_eq!(call.live.words(), one);
}

/// L-8: a recognizer that hangs with sound to read counts as one that failed.
#[tokio::test(start_paused = true)]
async fn a_recognizer_that_hangs_has_failed() {
    let reader = Stuck::default();
    let opened = reader.opened.clone();
    let mut call = Call::new("hangs", reader).await;
    call.records(QUIET, QUIET, 20_000);
    call.page(Duration::from_secs(5)).await;
    assert_eq!(call.note(), CATCHING_UP);
    call.page(HANGS).await;
    assert_eq!(call.note(), STOPPED);
    call.page(Duration::from_secs(5)).await;
    assert_eq!(opened.load(Ordering::Relaxed), 4);
}

/// L-5: the end of a text is cut at words and never inside a letter, whatever its letters.
#[test]
fn the_end_of_a_text_is_cut_by_letters() {
    let text = "¿Qué hacían mañana? 👍🏽 Ñandú";
    for most in 0..40 {
        let cut = end_of(text, most);
        let end = cut.trim_start_matches('…');
        assert!(text.ends_with(end) && end.chars().count() <= most);
    }
    assert_eq!(end_of("We start on Monday", 10), "…on Monday");
    assert_eq!(end_of("Hello", 10), "Hello");
}
