//! Spec 1293, 6.2b: what live text costs on this Mac, with Apple's recognizer on both sides of a call
//! that is made here from two WAVs (mono, 16-bit, 16 kHz). It opens no microphone and prints no words.
//! By hand:
//!
//!   cargo run --release -p hyperme-platform --example live_text -- es-ES me.wav them.wav 10 5
//!
//! The first 10 minutes are there when it is opened, and 5 more are then recorded as the clock goes.
//! A WAV that is shorter begins again. Use speech: with music it never counts as caught up. Add
//! `third` to read one more file at the same time, as when the last meeting is still being read, or
//! `closed` to never open live text, which is what a meeting costs without it. The CPU and the memory are this program's own and, apart,
//! those of Apple's service, which other apps may use too.
//!
//! With `words` alone it measures nothing: it is the check of AC-30 with Apple's recognizer, which no
//! hosted Mac has. Two invented calls, in Spanish and in English, are said by macOS voices into files and
//! opened 5 minutes late; it is red unless what each side opened with shows on that side
//! (live_text/words.rs). The same call with the sides swapped, and with its opening left out, must be red.
//! It plays nothing, opens no window or microphone and installs nothing.

#[cfg(target_os = "macos")]
#[path = "live_text/words.rs"]
mod words;

#[cfg(target_os = "macos")]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    mac::run().await
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::OsStr;
    use std::path::Path;
    use std::process::Command;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use hyperme_core::meeting::{Side, State};
    use hyperme_core::meeting_recorder::{Hears, MeetingFiles, Recorded, Shown};
    use hyperme_core::meeting_steps::MeetingReader;
    use hyperme_core::meeting_store::MeetingId;
    use hyperme_platform::meeting_files::SoundFiles;
    use hyperme_platform::meeting_live::{Line, LiveText};
    use hyperme_platform::meeting_reader::{macos::AppleReader, sound};
    use hyperme_platform::meeting_store::SqliteMeetingStore;
    use hyperme_platform::task_store::SqliteTaskStore;

    use super::words::{CALLS, Call, SIDES, fault, sound_of};

    type Fault = Box<dyn std::error::Error>;
    type Live = LiveText<AppleReader>;
    const RATE: usize = 16_000;

    pub async fn run() -> Result<(), Fault> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args == ["words"] {
            return check_words().await;
        }
        let [language, me, them, there, more, rest @ ..] = args.as_slice() else {
            return Err("usage: live_text <language> <me.wav> <them.wav> <minutes there> <minutes more> [third|closed]".into());
        };
        let there = there.parse::<usize>()? * 60 * RATE;
        let more = more.parse::<usize>()? * 60 * RATE;
        let sides = [
            (Side::Me, samples(Path::new(me)).await?),
            (Side::Them, samples(Path::new(them)).await?),
        ];

        let dir = std::env::temp_dir().join(format!("hyperme-live-text-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let rest = rest.first().map_or("", String::as_str);
        let done = measure(&dir, language, &sides, there, more, them, rest).await;
        std::fs::remove_dir_all(&dir)?;
        done
    }

    /// A meeting that is being recorded in `dir`, with no sound yet, and its live text.
    fn begin(dir: &Path, language: &str) -> Result<(Arc<Live>, SoundFiles, MeetingId), Fault> {
        let root = dir.join("meetings");
        std::fs::create_dir_all(&root)?;
        let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3"))?;
        let store = SqliteMeetingStore::open(Arc::new(tasks), root.clone())?;
        let mut files = SoundFiles::after_the_last_run(root.clone(), &store)?;
        let id = MeetingId("measured".into());
        files.begin(&id, &[Side::Me, Side::Them])?;
        let spoken = language.to_owned();
        let live = LiveText::new(AppleReader::live(), root, move |_| Some(spoken.clone()));
        Ok((Arc::new(live), files, id))
    }

    /// The recorder says that it records, and live text runs.
    fn show(live: &Arc<Live>, id: &MeetingId) {
        live.recorded(Some(&Shown {
            state: State::Recording,
            recording: true,
            meeting: Some(Recorded {
                id: id.clone(),
                since: Duration::ZERO,
                sides: vec![(Side::Me, Hears::Sound), (Side::Them, Hears::Sound)],
            }),
            card: None,
            call: None,
        }));
        let running = live.clone();
        tokio::spawn(async move { running.run().await });
    }

    // --- AC-30, with Apple's recognizer ---

    /// The call is this long when live text is opened.
    const LATE: usize = 5 * 60 * RATE;
    /// It has this long to show the opening of a call, and the whole check this long.
    const SOON: Duration = Duration::from_secs(60);
    const LIMIT: Duration = Duration::from_secs(8 * 60);

    /// What is done to the sound of a call: nothing, or what the check must notice.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Sound {
        AsSaid,
        Swapped,
        NoOpening,
    }

    async fn check_words() -> Result<(), Fault> {
        let dir = std::env::temp_dir().join(format!("hyperme-live-words-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let done = tokio::time::timeout(LIMIT, every_call(&dir)).await;
        std::fs::remove_dir_all(&dir)?;
        done.map_err(|_| "red: it did not end in 8 minutes")?
    }

    async fn every_call(dir: &Path) -> Result<(), Fault> {
        // Before any sound is made. It asks only what is there: nothing is downloaded.
        for call in &CALLS {
            if !AppleReader::live().ready(call.language).await? {
                let language = call.language;
                return Err(format!("not measured: this Mac has no model for {language}").into());
            }
        }
        let mut red = false;
        for call in &CALLS {
            let said = Said::new(dir, call).await?;
            for sound in [Sound::AsSaid, Sound::Swapped, Sound::NoOpening] {
                let dir = dir.join(format!("{}-{sound:?}", call.language));
                let shown = opening_shown(&dir, call, &said, sound).await?;
                let why = fault(call, &shown);
                let ok = why.is_none() == (sound == Sound::AsSaid);
                red |= !ok;
                println!(
                    "{} {} {sound:?}: {}",
                    if ok { "ok" } else { "not ok" },
                    call.language,
                    why.as_deref().unwrap_or("each opening is on its side")
                );
                // The words are invented, by this program.
                if !ok || sound == Sound::AsSaid {
                    for (side, shown) in SIDES.iter().zip(&shown) {
                        println!("#   {side:?} shows: {shown}");
                    }
                }
            }
        }
        match red {
            true => Err("red".into()),
            false => Ok(()),
        }
    }

    /// What `say` prints. It is stopped when it hangs, here or at the limit of the whole check.
    async fn say(args: &[&OsStr]) -> Result<Vec<u8>, Fault> {
        let mut say = tokio::process::Command::new("/usr/bin/say");
        let said = say.args(args).kill_on_drop(true).output();
        let said = tokio::time::timeout(Duration::from_secs(30), said).await;
        let said = said.map_err(|_| "not measured: say did not end in 30 s")??;
        match said.status.success() {
            true => Ok(said.stdout),
            false => Err("not measured: say failed".into()),
        }
    }

    /// The sound of a call, by side as in `SIDES`.
    struct Said {
        opening: [Vec<i16>; 2],
        after: [Vec<i16>; 2],
    }

    impl Said {
        async fn new(dir: &Path, call: &Call) -> Result<Said, Fault> {
            let voices = say(&["-v".as_ref(), "?".as_ref()]).await?;
            let voices = String::from_utf8(voices)?;
            let place = call.language.replace('-', "_");
            let voice = voices
                .lines()
                .filter_map(|line| line.split('#').next()?.trim_end().strip_suffix(&place))
                .map(str::trim_end)
                .find(|name| name.starts_with(call.voice))
                .ok_or_else(|| format!("not measured: no voice {} for {place}", call.voice))?;
            let mut all = vec![];
            for n in 0..SIDES.len() {
                for (part, words) in [("opening", call.opening[n]), ("after", call.after[n])] {
                    let file = dir.join(format!("{place}-{n}-{part}.wav"));
                    // With -o it plays nothing.
                    let how = ["-v", voice, "--data-format=LEI16@16000", "-o"].map(OsStr::new);
                    say(&[&how[..], &[file.as_os_str(), words.as_ref()]].concat()).await?;
                    let sound = sound_of(&std::fs::read(&file)?);
                    let sound = sound.filter(|sound| sound.len() > RATE);
                    all.push(sound.ok_or("not measured: say wrote no sound that can be read")?);
                }
            }
            let [my_opening, my_after, opening, after] =
                all.try_into().map_err(|_| "four sounds are said")?;
            Ok(Said {
                opening: [my_opening, opening],
                after: [my_after, after],
            })
        }

        /// The first `length` samples of both sides, and where the opening has ended. The others open,
        /// then the user; after 4 seconds of silence they take turns until the end.
        fn call(&self, sound: Sound, length: usize) -> ([Vec<i16>; 2], usize) {
            let mut sides = [vec![0; length], vec![0; length]];
            let mut put = |side: usize, at: usize, said: &[i16]| {
                let side = if sound == Sound::Swapped {
                    1 - side
                } else {
                    side
                };
                let end = (at + said.len()).min(length);
                sides[side][at..end].copy_from_slice(&said[..end - at]);
                at + said.len()
            };
            let mut at = 2 * RATE;
            for side in [1, 0] {
                let silent = vec![0; self.opening[side].len()];
                let opening = match sound {
                    Sound::NoOpening => &silent,
                    _ => &self.opening[side],
                };
                at = put(side, at, opening) + RATE;
            }
            let opened = at + RATE;
            at += 3 * RATE;
            for side in [1, 0].into_iter().cycle() {
                if at >= length {
                    break;
                }
                at = put(side, at, &self.after[side]) + RATE;
            }
            (sides, opened)
        }
    }

    /// What each side shows of the opening once live text, opened late, has settled it.
    async fn opening_shown(
        dir: &Path,
        call: &Call,
        said: &Said,
        sound: Sound,
    ) -> Result<[String; 2], Fault> {
        let (live, mut files, id) = begin(dir, call.language)?;
        let (sides, opened) = said.call(sound, LATE + (SOON.as_secs() as usize + 1) * RATE);
        let opened = (opened * 1_000 / RATE) as i64;
        let mut write = |at: usize, count: usize| -> Result<(), Fault> {
            let from = Duration::from_millis((at * 1_000 / RATE) as u64);
            for (side, sound) in SIDES.iter().zip(&sides) {
                files.write(*side, from, &sound[at..at + count])?;
            }
            Ok(())
        };
        for at in (0..LATE).step_by(RATE) {
            write(at, RATE)?;
        }
        show(&live, &id);

        let began = Instant::now();
        let mut at = LATE;
        let mut epoch = 0;
        let mut lines: Vec<Line> = vec![];
        let mut note = "";
        let settled = loop {
            let now = LATE + began.elapsed().as_millis() as usize * RATE / 1_000;
            while at < now && at + RATE / 10 <= sides[0].len() {
                write(at, RATE / 10)?;
                at += RATE / 10;
            }
            // Both sides are past the opening: nothing of it can still change.
            let past = |side: &Side| {
                let mut of = lines.iter().filter(|line| line.side == *side);
                of.any(|line| line.start_ms >= opened)
            };
            if SIDES.iter().all(past) {
                break true;
            }
            if began.elapsed() >= SOON {
                break false;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
            let Some(page) = live.page(&id, epoch, lines.len()) else {
                continue;
            };
            if page.epoch != epoch {
                lines.clear();
                epoch = page.epoch;
            }
            lines.extend(page.lines);
            note = page.note;
        };
        live.recorded(None);
        live.gone().await;
        if !settled {
            println!("#   the page says: {note:?}");
            for line in &lines {
                println!("#   {line:?}: {}", line.words);
            }
            return Err("red: 60 s after it was opened, live text is not past the opening".into());
        }
        println!(
            "#   {} {sound:?}: opened at minute 5, past the opening in {:.1} s",
            call.language,
            began.elapsed().as_secs_f64()
        );
        lines.retain(|line| line.start_ms < opened);
        lines.sort_by_key(|line| line.start_ms);
        Ok(SIDES.map(|side| {
            let of = lines.iter().filter(|line| line.side == side);
            of.map(|line| line.words.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        }))
    }

    async fn measure(
        dir: &Path,
        language: &str,
        sides: &[(Side, Vec<i16>); 2],
        there: usize,
        more: usize,
        third: &str,
        rest: &str,
    ) -> Result<(), Fault> {
        let (live, mut files, id) = begin(dir, language)?;
        let mut write = |at: usize, count: usize| -> Result<(), Fault> {
            for (side, sound) in sides {
                let pcm: Vec<i16> = (at..at + count).map(|n| sound[n % sound.len()]).collect();
                let from = Duration::from_millis((at * 1_000 / RATE) as u64);
                files.write(*side, from, &pcm)?;
            }
            Ok(())
        };
        for at in (0..there).step_by(RATE) {
            write(at, RATE)?;
        }

        show(&live, &id);
        if rest == "third" {
            let (language, path) = (language.to_owned(), third.to_owned());
            tokio::spawn(async move {
                let began = Instant::now();
                let Ok(Some(pieces)) = sound(Path::new(&path)) else {
                    return;
                };
                let read = AppleReader::default();
                let ended = read.hear(&language, pieces, &mut |_| {}).await.is_ok();
                let took = began.elapsed().as_secs_f64();
                println!("the third reading: it took {took:.1} s and ended well: {ended}");
            });
        }

        // The page's part, five times a second, while the sound is recorded in tenths.
        let began = Instant::now();
        let cpu = cpu_seconds();
        let mut at = there;
        let (mut epoch, mut has) = (0, 0);
        let mut settled = [0; 2];
        // Where the words of each side end, and how late each new one was.
        let mut last = [0; 2];
        let mut delays: [Vec<i64>; 2] = [vec![], vec![]];
        let closed = rest == "closed";
        let mut caught_up = closed;
        let mut note = "";
        let mut wrote_ms = 0;
        while at < there + more || !caught_up {
            let due = there + began.elapsed().as_millis() as usize * RATE / 1_000;
            while at + RATE / 10 <= due {
                let from = Instant::now();
                write(at, RATE / 10)?;
                wrote_ms = wrote_ms.max(from.elapsed().as_millis());
                at += RATE / 10;
            }
            if began.elapsed() > Duration::from_secs(3_600) {
                return Err("it did not catch up in an hour".into());
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
            if closed {
                continue;
            }
            // Nothing until it has seen that a meeting is recorded.
            let Some(page) = live.page(&id, epoch, has) else {
                continue;
            };
            has = if page.epoch == epoch { has } else { 0 } + page.lines.len();
            epoch = page.epoch;
            let seconds = began.elapsed().as_secs_f64();
            if page.note != note {
                note = page.note;
                println!("at {seconds:.1} s it says: '{note}'");
            }
            let now = (at * 1_000 / RATE) as i64;
            for (n, (side, _)) in sides.iter().enumerate() {
                settled[n] += page.lines.iter().filter(|line| line.side == *side).count();
                let lines = page.lines.iter().chain(&page.changing);
                let end = lines
                    .filter(|line| line.side == *side)
                    .map(|line| line.end_ms);
                let end = end.max().unwrap_or(0);
                if end > last[n] {
                    if caught_up {
                        delays[n].push(now - end);
                    }
                    last[n] = end;
                }
            }
            // Its words are out, not only its sound given.
            let near = |n: usize| last[n] + 5_000 >= spoken_until(&sides[n].1, at);
            if !caught_up && note.is_empty() && near(0) && near(1) {
                caught_up = true;
                println!(
                    "caught up:        {seconds:.1} s, {}",
                    spent(cpu, cpu_seconds())
                );
            }
        }
        for (n, (side, _)) in sides.iter().enumerate() {
            let delays = &mut delays[n];
            delays.sort_unstable();
            let part = |part: usize| delays.get(delays.len().saturating_sub(1) * part / 100);
            println!(
                "{side:?}: {} settled lines; sound to words {:?} ms at half and {:?} ms at 95 in 100, of {}",
                settled[n],
                part(50),
                part(95),
                delays.len()
            );
        }
        println!("slowest write:    {wrote_ms} ms");
        let all = began.elapsed().as_secs_f64();
        println!(
            "CPU in all:       {} in {all:.0} s",
            spent(cpu, cpu_seconds())
        );
        let held: usize = sides.iter().map(|(_, sound)| sound.len() * 2).sum();
        println!(
            "memory now:       {}, of which {} MB are the sound to record",
            footprint(std::process::id()),
            held / 1_000_000
        );
        for pid in service() {
            println!("Apple's service:  {}", footprint(pid));
        }
        println!("Key-down was not measured: that needs the microphone.");
        Ok(())
    }

    /// Where the last tenth of a second that is loud enough for a voice ends, in ms, up to `at`.
    fn spoken_until(sound: &[i16], at: usize) -> i64 {
        let tenth = RATE / 10;
        let loud = |from: usize| {
            let all = (from..from + tenth).map(|n| i64::from(sound[n % sound.len()]).abs());
            all.sum::<i64>() / tenth as i64 > 300
        };
        let last = (0..at / tenth).rev().take(600).find(|n| loud(n * tenth));
        last.map_or(0, |n| (n as i64 + 1) * 100)
    }

    async fn samples(path: &Path) -> Result<Vec<i16>, Fault> {
        let mut pieces = sound(path)?.ok_or("no sound there")?;
        let mut all = vec![];
        while let Some(piece) = pieces.recv().await {
            all.extend(piece?);
        }
        match all.is_empty() {
            true => Err("no sound there".into()),
            false => Ok(all),
        }
    }

    fn text_of(program: &str, args: &[&str]) -> String {
        let out = Command::new(program).args(args).output();
        out.map_or(String::new(), |out| {
            String::from_utf8_lossy(&out.stdout).into_owned()
        })
    }

    /// The processes that recognize speech for all apps.
    fn service() -> Vec<u32> {
        let all = text_of("/usr/bin/pgrep", &["-f", "localspeechrecognition"]);
        all.lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect()
    }

    /// The CPU spent so far by this program and by Apple's service, in seconds.
    fn cpu_seconds() -> (f64, f64) {
        let of = |pid: u32| {
            let time = text_of("/bin/ps", &["-o", "time=", "-p", &pid.to_string()]);
            // `[hours:]minutes:seconds`
            let parts = time.trim().split(':');
            parts.fold(0.0, |all, part| {
                all * 60.0 + part.parse::<f64>().unwrap_or(0.0)
            })
        };
        (of(std::process::id()), service().into_iter().map(of).sum())
    }

    fn spent(before: (f64, f64), now: (f64, f64)) -> String {
        format!(
            "{:.1} s here, {:.1} s in Apple's service",
            now.0 - before.0,
            now.1 - before.1
        )
    }

    fn footprint(pid: u32) -> String {
        let text = text_of("/usr/bin/footprint", &["-p", &pid.to_string()]);
        let mut lines = text.lines().map(str::trim);
        let line = lines.find(|line| line.starts_with("phys_footprint"));
        line.map_or("not known".into(), str::to_owned)
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("macOS only for now");
}
