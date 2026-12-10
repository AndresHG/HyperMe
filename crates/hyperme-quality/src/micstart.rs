//! `hyperme-quality mic-start` (spec 671, AC-8, `design.md` 3.6): how late a real microphone
//! starts, and in which shape. It drives the capture code alone: `CpalMicrophone` through the
//! `Microphone` trait and its event channel, as the app does. No engine, no provider, no window.
//!
//! Each start is held 1.5 s. Four times come back, each in ms from the `mic start` mark: `mic
//! play` and `mic started` (around the stream's `play`) and `first sample` (the first callback
//! less its length), all from the marks the capture code already writes to the file named by
//! `HYPERME_PERF_LOG`; and the first sound, when the first 20 ms frame that is not all zeros
//! reaches this tool, off the audio thread. From them the shape follows: `play` returning late
//! is "blocks"; `play` early and the first sample late is "silent"; the first sample early and
//! the first sound late is "zeros". A start with no sound within its hold is "no sound", never a
//! shape: quiet below about -90 dBFS, or a microphone macOS has not allowed, also gives zeros.
//!
//! Numbers only: frames are looked at as they arrive and dropped, nothing is written but the
//! times, and nothing is sent anywhere. The numbers file never names a device.

use std::fmt::Write as _;
use std::time::Duration;

use hyperme_platform::timing::{median, percentile};

/// A step that takes this long or longer is late. The built-in microphone's `play` takes 42 to
/// 66 ms (`docs/results/2026-12-04-keydown-breakdown.md`); the headset's late start is 200 to
/// 450 ms (#645).
pub const LATE_MS: u64 = 150;

/// What one start shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    OnTime,
    /// `play` returned late.
    Blocks,
    /// `play` returned early; the first callback came late.
    Silent,
    /// The first callback came early, carrying zeros for a while.
    Zeros,
    /// No frame that is not all zeros within the hold.
    NoSound,
    /// `start` returned an error; no sound either.
    DidNotStart,
}

impl Shape {
    pub fn word(self) -> &'static str {
        match self {
            Shape::OnTime => "on time",
            Shape::Blocks => "blocks",
            Shape::Silent => "silent",
            Shape::Zeros => "zeros",
            Shape::NoSound => "no sound",
            Shape::DidNotStart => "did not start",
        }
    }
}

/// One start's times, in ms from its `mic start` mark; `None` when it never came.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Start {
    pub play: Option<u64>,
    pub started: Option<u64>,
    pub first_sample: Option<u64>,
    pub first_sound: Option<u64>,
    /// `start` returned an error.
    pub failed: bool,
}

impl Start {
    /// The step that took longest, if it took [`LATE_MS`] or more.
    pub fn shape(&self) -> Shape {
        if self.failed {
            return Shape::DidNotStart;
        }
        let Some(sound) = self.first_sound else {
            return Shape::NoSound;
        };
        let started = self.started.unwrap_or(0);
        let sample = self.first_sample.unwrap_or(sound);
        let steps = [
            (started, Shape::Blocks),
            (sample.saturating_sub(started), Shape::Silent),
            (sound.saturating_sub(sample), Shape::Zeros),
        ];
        steps
            .into_iter()
            .filter(|(ms, _)| *ms >= LATE_MS)
            .max_by_key(|(ms, _)| *ms)
            .map_or(Shape::OnTime, |(_, shape)| shape)
    }
}

/// AC-8: when the first frame that is not all zeros arrived, from frames with their arrival
/// times. It stops reading at that frame, so a caller can feed it straight from the channel.
pub fn first_sound<F: AsRef<[i16]>>(frames: impl IntoIterator<Item = (u64, F)>) -> Option<u64> {
    frames
        .into_iter()
        .find(|(_, frame)| frame.as_ref().iter().any(|&s| s != 0))
        .map(|(at, _)| at)
}

/// One start's times from the marks it wrote (`<mark>\t<ns>` lines) and the first sound's
/// arrival on the same clock.
pub fn start_times(marks: &str, first_sound_ns: Option<u64>) -> Result<Start, String> {
    let find = |name: &str| {
        marks.lines().rev().find_map(|line| {
            let (mark, ns) = line.split_once('\t')?;
            (mark == name).then(|| ns.trim().parse::<u64>().ok())?
        })
    };
    let at = find("mic start").ok_or(
        "the capture code wrote no `mic start` mark: set HYPERME_PERF_LOG to a new file's path \
         when starting the tool (macOS only)",
    )?;
    let ms = |ns: Option<u64>| ns.map(|ns| ns.saturating_sub(at) / 1_000_000);
    Ok(Start {
        play: ms(find("mic play")),
        started: ms(find("mic started")),
        first_sample: ms(find("first sample")),
        first_sound: ms(first_sound_ns),
        failed: false,
    })
}

/// Which microphone a round measures; the numbers say only this, never a device's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Headset,
    BuiltIn,
}

impl Phase {
    pub fn word(self) -> &'static str {
        match self {
            Phase::Headset => "headset",
            Phase::BuiltIn => "built-in",
        }
    }
}

/// The input a round uses: the system default, or one by its name as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Default,
    Named(String),
}

impl Input {
    fn parse(value: &str) -> Input {
        if value == "default" {
            Input::Default
        } else {
            Input::Named(value.to_owned())
        }
    }
}

/// One round: `starts` starts, `pause` from each stop to the next start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub phase: Phase,
    pub input: Input,
    pub starts: usize,
    pub pause: Duration,
    pub hold: Duration,
}

/// AC-8's run: on the headset 20 starts 3 s apart, 10 30 s apart and 5 90 s apart; then 20 on
/// the built-in microphone, 3 s apart.
pub fn ac8_plan(headset: &Input, built_in: &Input, hold: Duration) -> Vec<Plan> {
    let round = |phase, input: &Input, starts, pause_s| Plan {
        phase,
        input: input.clone(),
        starts,
        pause: Duration::from_secs(pause_s),
        hold,
    };
    vec![
        round(Phase::Headset, headset, 20, 3),
        round(Phase::Headset, headset, 10, 30),
        round(Phase::Headset, headset, 5, 90),
        round(Phase::BuiltIn, built_in, 20, 3),
    ]
}

/// Whether a round is still on the input it began on, after a stop: a named input must still
/// be listed (else the capture code falls back to the default without a word), and with the
/// default, the default must not have moved (macOS moves it when a headset drops or comes back).
pub fn still_on(
    input: &Input,
    default_at_start: Option<&str>,
    listed: &[String],
    default: Option<&str>,
) -> bool {
    match input {
        Input::Named(name) => listed.contains(name),
        Input::Default => default.is_some() && default == default_at_start,
    }
}

/// What the capture code is given for a round. The input named is measured as it is: the
/// Bluetooth switch (#645) is off, so a Bluetooth default is not redirected to the Mac's own
/// microphone. With `as_dictation` the switch is on, as in a dictation with the default setting:
/// #645 AC-8 measures that, on the headset phase with `--headset default`.
pub fn mic_settings(
    input: &Input,
    as_dictation: bool,
) -> hyperme_platform::microphone::MicSettings {
    let preference = match input {
        Input::Default => hyperme_core::microphones::Preference::default(),
        Input::Named(name) => hyperme_core::microphones::Preference::new(vec![name.clone()]),
    };
    hyperme_platform::microphone::MicSettings {
        preference,
        bluetooth: hyperme_core::microphones::BuiltInWithBluetooth::new(as_dictation),
    }
}

/// A round's plan and what each start showed.
#[derive(Debug, Clone)]
pub struct Round {
    pub plan: Plan,
    pub starts: Vec<Start>,
}

/// AC-8's rule: the run is void if any start on the built-in microphone has no sound, or more
/// than one start in ten on the headset. The reason, or `None` when it counts.
pub fn void(rounds: &[Round]) -> Option<String> {
    let count = |phase| {
        let starts = rounds
            .iter()
            .filter(|r| r.plan.phase == phase)
            .flat_map(|r| &r.starts);
        starts.fold((0, 0), |(all, none), s| {
            let silent = matches!(s.shape(), Shape::NoSound | Shape::DidNotStart);
            (all + 1, none + usize::from(silent))
        })
    };
    let (_, built_in_none) = count(Phase::BuiltIn);
    let (headset_all, headset_none) = count(Phase::Headset);
    if built_in_none > 0 {
        Some(format!(
            "{built_in_none} start(s) on the built-in microphone had no sound"
        ))
    } else if headset_none * 10 > headset_all {
        Some(format!(
            "{headset_none} of {headset_all} starts on the headset had no sound (one in ten at most)"
        ))
    } else {
        None
    }
}

/// The numbers file's first line.
pub const TSV_HEADER: &str =
    "phase\tpause_s\tstart\tplay_ms\tstarted_ms\tfirst_sample_ms\tfirst_sound_ms\tshape\n";

/// A round's lines for the numbers file: one per start, "none" for a time that never came.
pub fn tsv(round: &Round) -> String {
    let n = |ms: Option<u64>| ms.map_or_else(|| "none".to_owned(), |ms| ms.to_string());
    let mut out = String::new();
    for (i, s) in round.starts.iter().enumerate() {
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            round.plan.phase.word(),
            round.plan.pause.as_secs(),
            i + 1,
            n(s.play),
            n(s.started),
            n(s.first_sample),
            n(s.first_sound),
            s.shape().word(),
        );
    }
    out
}

/// A round in a few plain lines: the median and 90th percentile of each time, and how many
/// starts showed each shape.
pub fn summary(round: &Round) -> String {
    let mut out = format!(
        "{}, {} s pause, {} starts\n",
        round.plan.phase.word(),
        round.plan.pause.as_secs(),
        round.starts.len()
    );
    type Time = fn(&Start) -> Option<u64>;
    let times: [(&str, Time); 3] = [
        ("play returned", |s| s.started),
        ("first sample", |s| s.first_sample),
        ("first sound", |s| s.first_sound),
    ];
    for (what, time) in times {
        let values: Vec<u64> = round.starts.iter().filter_map(time).collect();
        match (median(&values), percentile(&values, 90)) {
            (Some(m), Some(p)) => {
                let _ = writeln!(out, "  {what:14} median {m:4} ms, p90 {p:4} ms");
            }
            _ => {
                let _ = writeln!(out, "  {what:14} none");
            }
        }
    }
    let mut shapes: Vec<Shape> = round.starts.iter().map(Start::shape).collect();
    shapes.sort();
    let mut counts: Vec<(Shape, usize)> = Vec::new();
    for shape in shapes {
        match counts.last_mut() {
            Some((last, n)) if *last == shape => *n += 1,
            _ => counts.push((shape, 1)),
        }
    }
    let words: Vec<String> = counts
        .iter()
        .map(|(shape, n)| format!("{} {n}", shape.word()))
        .collect();
    let _ = writeln!(out, "  shapes: {}", words.join(", "));
    out
}

const USAGE: &str = "\
usage:
  HYPERME_PERF_LOG=<a new file> hyperme-quality mic-start [--headset NAME] [--built-in NAME]
      [--only headset|built-in] [--hold-ms 1500] [--out FILE] [--as-dictation]
  hyperme-quality mic-start --list

Measures how late the microphone starts (spec 671, AC-8): on the headset 20 starts 3 s apart,
10 30 s apart and 5 90 s apart, then 20 on the built-in microphone, each held 1.5 s. About
16 minutes. Keep music or a video playing aloud in the room; do not dictate or take a call.

NAME is an input as --list shows it, or `default` (the system's default input, the default).
The times go to --out (mic-start.tsv) and a summary to the terminal. No audio is kept and
nothing is sent. macOS only.

Each input is measured as named: a Bluetooth default is not redirected to the Mac's own
microphone. --as-dictation turns on \"With Bluetooth headphones, listen with the Mac's
microphone\", as a dictation does by default (#645): #645's AC-8 is
`mic-start --only headset --headset default --as-dictation` with the headset as the default.
Each start prints the microphone it recorded from.";

/// Waits for the next item on `rx` until `deadline`, from plain (non-async) code such as the
/// live loop. The timer is built inside the runtime: built outside it, tokio panics with "no
/// reactor running", which stopped the first AirPods run (#645).
pub fn next_before<T>(
    runtime: &tokio::runtime::Runtime,
    deadline: tokio::time::Instant,
    rx: &mut tokio::sync::mpsc::Receiver<T>,
) -> Option<T> {
    runtime
        .block_on(async { tokio::time::timeout_at(deadline, rx.recv()).await })
        .ok()
        .flatten()
}

/// The `mic-start` subcommand.
pub fn main(args: &[String]) -> Result<(), String> {
    let mut headset = Input::Default;
    let mut built_in = Input::Default;
    let mut only: Option<Phase> = None;
    let mut hold = Duration::from_millis(1500);
    let mut out = std::path::PathBuf::from("mic-start.tsv");
    let mut list = false;
    let mut as_dictation = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value\n\n{USAGE}"))
        };
        match flag.as_str() {
            "--headset" => headset = Input::parse(&value()?),
            "--built-in" => built_in = Input::parse(&value()?),
            "--only" => {
                only = Some(match value()?.as_str() {
                    "headset" => Phase::Headset,
                    "built-in" => Phase::BuiltIn,
                    other => {
                        return Err(format!("--only takes headset or built-in, not {other:?}"));
                    }
                });
            }
            "--hold-ms" => {
                let v = value()?;
                let ms: u64 = v
                    .parse()
                    .map_err(|_| format!("--hold-ms takes a number, not {v:?}"))?;
                if ms < 1500 {
                    return Err("--hold-ms is 1500 or more: AC-8 holds each start 1.5 s".into());
                }
                hold = Duration::from_millis(ms);
            }
            "--out" => out = value()?.into(),
            "--list" => list = true,
            "--as-dictation" => as_dictation = true,
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown option {other}\n\n{USAGE}")),
        }
    }
    if list {
        let (names, default) = hyperme_platform::microphone::microphones();
        for name in names {
            let mark = if Some(&name) == default.as_ref() {
                "  (default)"
            } else {
                ""
            };
            println!("{name}{mark}");
        }
        return Ok(());
    }
    if only.is_none() && headset == built_in {
        return Err(
            "--headset and --built-in name the same input: name each, as `mic-start --list` \
             shows them"
                .into(),
        );
    }
    let plans: Vec<Plan> = ac8_plan(&headset, &built_in, hold)
        .into_iter()
        .filter(|p| only.is_none_or(|phase| p.phase == phase))
        .collect();
    live::run(&plans, &out, as_dictation)
}

#[cfg(not(target_os = "macos"))]
mod live {
    use super::Plan;

    pub fn run(_: &[Plan], _: &std::path::Path, _: bool) -> Result<(), String> {
        Err("mic-start runs on macOS only: the capture code writes its marks only there".into())
    }
}

#[cfg(target_os = "macos")]
mod live {
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use hyperme_core::dictation::Event;
    use hyperme_core::traits::Microphone;
    use hyperme_platform::microphone::{CpalMicrophone, microphones};
    use hyperme_platform::perf_marks::uptime_ns;
    use tokio::sync::mpsc;

    use super::{
        Input, Plan, Round, Start, TSV_HEADER, first_sound, mic_settings, next_before, start_times,
        still_on, summary, tsv,
    };

    /// The speech provider's rate; the capture code resamples to it and cuts 20 ms frames.
    const RATE: u32 = 16_000;
    /// The first start waits at least this long for `prepare`'s build on its own thread.
    const PREPARED: Duration = Duration::from_secs(2);

    pub fn run(plans: &[Plan], out: &Path, as_dictation: bool) -> Result<(), String> {
        let log = marks_file()?;
        if out.exists() {
            return Err(format!(
                "{} already exists: pass --out with a new file",
                out.display()
            ));
        }
        for plan in plans {
            if let Input::Named(name) = &plan.input
                && !microphones().0.contains(name)
            {
                return Err(format!(
                    "no input named {name:?} is connected; see `mic-start --list`"
                ));
            }
        }
        let total: Duration = plans
            .iter()
            .map(|p| (p.pause.max(PREPARED) + p.hold) * p.starts as u32)
            .sum();
        eprintln!(
            "About {} minutes. Keep something playing aloud; do not dictate.",
            total.as_secs().div_ceil(60)
        );
        std::fs::write(out, TSV_HEADER).map_err(|e| format!("{}: {e}", out.display()))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .map_err(|e| format!("starting the runtime: {e}"))?;
        let mut rounds = Vec::new();
        let result = plans.iter().try_for_each(|plan| {
            let round = measure(&runtime, plan, &log, as_dictation)?;
            print!("{}", summary(&round));
            std::fs::OpenOptions::new()
                .append(true)
                .open(out)
                .and_then(|mut f| f.write_all(tsv(&round).as_bytes()))
                .map_err(|e| format!("{}: {e}", out.display()))?;
            rounds.push(round);
            Ok::<(), String>(())
        });
        let _ = std::fs::remove_file(&log);
        result?;
        match super::void(&rounds) {
            Some(why) => println!("The run is void and must be done again: {why}."),
            None if plans.len() < 4 => {
                println!("Enough sound in these rounds; the void rule is for the whole run.");
            }
            None => println!("The run counts."),
        }
        println!("Numbers in {}", out.display());
        Ok(())
    }

    /// The marks file, which the capture code opens once, from the variable set by whoever
    /// started the tool. It must be new or empty: the tool deletes it at the end.
    fn marks_file() -> Result<PathBuf, String> {
        let path = std::env::var_os("HYPERME_PERF_LOG")
            .map(PathBuf::from)
            .ok_or("set HYPERME_PERF_LOG to a new file's path, as `hyperme-quality mic-start --help` shows")?;
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 0) {
            return Err(format!(
                "{} is not empty: name a new file in HYPERME_PERF_LOG",
                path.display()
            ));
        }
        Ok(path)
    }

    fn measure(
        runtime: &tokio::runtime::Runtime,
        plan: &Plan,
        log: &Path,
        as_dictation: bool,
    ) -> Result<Round, String> {
        let settings = mic_settings(&plan.input, as_dictation);
        let used = hyperme_platform::microphone::LastUsed::default();
        let (events, mut frames) = mpsc::channel(512);
        let mut microphone = CpalMicrophone::with_settings(events, RATE, settings, used.clone());
        // Later starts reuse the paused stream, as in the app.
        microphone.prepare(true);
        let default_at_start = microphones().1;
        let mut starts = Vec::with_capacity(plan.starts);
        for i in 0..plan.starts {
            std::thread::sleep(if i == 0 {
                plan.pause.max(PREPARED)
            } else {
                plan.pause
            });
            while frames.try_recv().is_ok() {}
            let offset = std::fs::metadata(log).map_or(0, |m| m.len());
            let started = microphone.start();
            // Held from when `start` returns, so a start that blocks still gets its full hold.
            let deadline = Instant::now() + plan.hold;
            let sound = if started.is_ok() {
                let tokio_deadline = tokio::time::Instant::from_std(deadline);
                first_sound(std::iter::from_fn(|| {
                    let frame = next_before(runtime, tokio_deadline, &mut frames);
                    match frame? {
                        Event::Audio(frame) => Some((uptime_ns(), frame)),
                        _ => Some((uptime_ns(), Vec::new())),
                    }
                }))
            } else {
                None
            };
            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
            microphone.stop();
            if let Err(e) = &started {
                eprintln!("start {} did not start: {}", i + 1, e.message);
            }
            let (listed, default) = microphones();
            if !still_on(
                &plan.input,
                default_at_start.as_deref(),
                &listed,
                default.as_deref(),
            ) {
                return Err(format!(
                    "the {} input went away or the default input changed by start {}: this \
                     round is not kept. Reconnect it and run that phase again with --only",
                    plan.phase.word(),
                    i + 1
                ));
            }
            let start = match read_from(log, offset) {
                Ok(marks) => Start {
                    failed: started.is_err(),
                    ..start_times(&marks, sound)?
                },
                Err(e) => return Err(format!("reading the marks: {e}")),
            };
            eprintln!(
                "  {} {}/{}: {}, recorded from {}",
                plan.phase.word(),
                i + 1,
                plan.starts,
                start.shape().word(),
                used.get()
                    .filter(|_| !start.failed)
                    .unwrap_or_else(|| "nothing".into())
            );
            starts.push(start);
        }
        Ok(Round {
            plan: plan.clone(),
            starts,
        })
    }

    fn read_from(path: &Path, offset: u64) -> std::io::Result<String> {
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(offset))?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The live loop waits for frames from plain code, outside any runtime: an item that is
    /// there comes back, and an empty channel gives up at the deadline instead of panicking.
    #[test]
    fn frames_are_awaited_from_outside_the_runtime() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        tx.try_send(7).unwrap();
        let soon = tokio::time::Instant::now() + Duration::from_millis(50);
        assert_eq!(next_before(&runtime, soon, &mut rx), Some(7));
        let soon = tokio::time::Instant::now() + Duration::from_millis(50);
        assert_eq!(next_before(&runtime, soon, &mut rx), None);
    }

    /// AC-8: the first frame that is not all zeros is found, and buffers of zeros before it
    /// do not count as sound; with only zeros there is none.
    #[test]
    fn the_first_sound_is_found() {
        let frames = vec![
            (10, vec![0i16; 320]),
            (30, vec![0; 320]),
            (50, {
                let mut f = vec![0; 320];
                f[319] = -1;
                f
            }),
            (70, vec![500; 320]),
        ];
        assert_eq!(first_sound(frames), Some(50));
        assert_eq!(first_sound(vec![(10, vec![0i16; 320]); 3]), None);
        assert_eq!(first_sound(Vec::<(u64, Vec<i16>)>::new()), None);
    }

    /// AC-8: the three late-start shapes, a healthy start and a start without sound are told
    /// apart from the four times, read from the marks the capture code writes.
    #[test]
    fn the_shapes_are_told_apart() {
        let ms = 1_000_000u64;
        let at = 5_000 * ms;
        let marks = |play: u64, started: u64, sample: u64| {
            format!(
                "mic start\t{at}\nmic play\t{}\nmic started\t{}\nfirst buffer\t{}\nfirst sample\t{}\n",
                at + play * ms,
                at + started * ms,
                at + sample * ms + 10 * ms,
                at + sample * ms
            )
        };
        let shape = |play, started, sample, sound: Option<u64>| {
            start_times(&marks(play, started, sample), sound.map(|s| at + s * ms))
                .unwrap()
                .shape()
        };
        assert_eq!(shape(1, 50, 40, Some(60)), Shape::OnTime);
        assert_eq!(shape(1, 400, 390, Some(420)), Shape::Blocks);
        assert_eq!(shape(1, 50, 380, Some(400)), Shape::Silent);
        assert_eq!(shape(1, 50, 40, Some(400)), Shape::Zeros);
        assert_eq!(shape(1, 50, 40, None), Shape::NoSound);
        let failed = Start {
            failed: true,
            ..Start::default()
        };
        assert_eq!(failed.shape(), Shape::DidNotStart);

        let start = start_times(&marks(1, 400, 390), Some(at + 420 * ms)).unwrap();
        assert_eq!(
            start,
            Start {
                play: Some(1),
                started: Some(400),
                first_sample: Some(390),
                first_sound: Some(420),
                failed: false
            }
        );
        assert!(start_times("first sample\t1\n", None).is_err());
    }

    /// #645 (review of PR 720): each input is measured as named, the Bluetooth switch off, so a
    /// run with `--headset default` measures the headset and not the Mac's own microphone; only
    /// `--as-dictation` turns the switch on, as a dictation has it.
    #[test]
    fn the_bluetooth_switch_is_off_unless_asked() {
        for input in [Input::Default, Input::parse("AirPods Pro")] {
            assert!(!mic_settings(&input, false).bluetooth.is_on());
            assert!(mic_settings(&input, true).bluetooth.is_on());
        }
        assert_eq!(
            mic_settings(&Input::parse("AirPods Pro"), false)
                .preference
                .get(),
            ["AirPods Pro"]
        );
        assert!(
            mic_settings(&Input::Default, false)
                .preference
                .get()
                .is_empty()
        );
    }

    /// AC-8: a round that has left its input (the headset dropped and the capture code fell
    /// back to another) is caught, so its starts are never labelled as the headset's.
    #[test]
    fn a_round_that_leaves_its_input_is_caught() {
        let listed = vec!["Headset".to_owned(), "Built-in".to_owned()];
        let named = Input::Named("Headset".to_owned());
        assert!(still_on(&named, None, &listed, Some("Built-in")));
        assert!(!still_on(&named, None, &listed[1..], Some("Built-in")));
        let default = Input::Default;
        assert!(still_on(
            &default,
            Some("Headset"),
            &listed,
            Some("Headset")
        ));
        assert!(!still_on(
            &default,
            Some("Headset"),
            &listed,
            Some("Built-in")
        ));
        assert!(!still_on(&default, None, &listed, None));
    }

    /// AC-8's void rule: any built-in start without sound, or more than one headset start in
    /// ten.
    #[test]
    fn a_run_without_enough_sound_is_void() {
        let heard = Start {
            first_sound: Some(60),
            ..Start::default()
        };
        let plans = ac8_plan(
            &Input::Default,
            &Input::Default,
            Duration::from_millis(1500),
        );
        let run = |headset_silent: usize, built_in_silent: usize| {
            let rounds: Vec<Round> = plans
                .iter()
                .map(|plan| {
                    let silent = match plan.phase {
                        Phase::Headset if plan.starts == 20 => headset_silent,
                        Phase::BuiltIn => built_in_silent,
                        Phase::Headset => 0,
                    };
                    let mut starts = vec![heard; plan.starts];
                    starts[..silent].fill(Start::default());
                    Round {
                        plan: plan.clone(),
                        starts,
                    }
                })
                .collect();
            void(&rounds)
        };
        // 35 headset starts: three without sound is fewer than one in ten, four is more.
        assert_eq!(run(3, 0), None);
        assert!(run(4, 0).is_some());
        assert!(run(0, 1).is_some());
    }
}
