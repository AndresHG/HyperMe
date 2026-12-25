//! The careful level and `earshot`, over files. It gives what each piece of sound scored; `run.py` draws the lines.
//!   who-hears level|earshot hear FILE...    one JSON line for each file
//!   who-hears level|earshot load FILE       milliseconds to the first answer, twice in this process
//!   who-hears level|earshot pace A B        two sides at real speed, then both let go
use std::io::Write;
use std::time::{Duration, Instant};

/// 100 ms at 16 kHz, as the recorder hands it over.
const PIECE: usize = 1600;
const FRAME: usize = 256;
/// Zeros are not a floor.
const LOWEST: f32 = -75.0;

enum Ear {
    /// The levels of all pieces until now, from quiet to loud.
    Level(Vec<f32>),
    Earshot(Box<earshot::Detector>, Vec<i16>),
}

impl Ear {
    fn new(kind: &str) -> Self {
        match kind {
            "level" => Self::Level(Vec::new()),
            "earshot" => Self::Earshot(earshot::Detector::default_boxed(), Vec::new()),
            _ => panic!("level or earshot"),
        }
    }

    /// `level`: dB over the floor of its side, one for the piece. `earshot`: a score for each whole frame.
    fn hear(&mut self, pcm: &[i16]) -> Vec<f32> {
        match self {
            Self::Level(sorted) => {
                let power = pcm
                    .iter()
                    .map(|v| (f64::from(*v) / 32768.0).powi(2))
                    .sum::<f64>();
                let level = (10.0 * (power / pcm.len() as f64).max(1e-12).log10()) as f32;
                sorted.insert(sorted.partition_point(|v| *v < level), level);
                vec![level - sorted[sorted.len() / 10].max(LOWEST)]
            }
            Self::Earshot(detector, rest) => {
                rest.extend_from_slice(pcm);
                let whole = rest.len() / FRAME * FRAME;
                let scores = rest[..whole]
                    .chunks_exact(FRAME)
                    .map(|f| detector.predict_i16(f))
                    .collect();
                rest.drain(..whole);
                scores
            }
        }
    }
}

/// A WAV as `sound.py` writes it: 44 bytes, then 16-bit mono at 16 kHz.
fn samples(path: &str) -> Option<Vec<i16>> {
    let all = std::fs::read(path).ok()?;
    let data = all.get(44..).filter(|_| all.get(36..40) == Some(b"data"))?;
    Some(
        data.chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect(),
    )
}

fn say(line: &str) {
    println!("{line}");
    std::io::stdout().flush().expect("stdout");
}

fn first_answer(kind: &str, pcm: &[i16]) -> f64 {
    let start = Instant::now();
    let mut ear = Ear::new(kind);
    assert!(
        pcm.chunks_exact(PIECE).any(|p| !ear.hear(p).is_empty()),
        "no answer"
    );
    start.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (kind, what, files) = (args[0].as_str(), args[1].as_str(), &args[2..]);
    match what {
        "hear" => {
            for (n, file) in files.iter().enumerate() {
                let Some(pcm) = samples(file) else {
                    say(&format!(r#"{{"n":{n},"error":"cannot read the file"}}"#));
                    continue;
                };
                let mut ear = Ear::new(kind);
                let scores: Vec<String> = pcm
                    .chunks_exact(PIECE)
                    .flat_map(|p| ear.hear(p))
                    .map(|v| format!("{v:.4}"))
                    .collect();
                say(&format!(r#"{{"n":{n},"scores":[{}]}}"#, scores.join(",")));
            }
        }
        "load" => {
            let pcm = samples(&files[0]).expect("the file");
            let (first, second) = (first_answer(kind, &pcm), first_answer(kind, &pcm));
            say(&format!(r#"{{"first":{first:.3},"second":{second:.3}}}"#));
        }
        "pace" => {
            let sides = [&files[0], &files[1]].map(|f| samples(f).expect("the file"));
            say("ready");
            std::thread::sleep(Duration::from_secs(2));
            let mut ears = [Ear::new(kind), Ear::new(kind)];
            say("hearing");
            let start = Instant::now();
            for n in 0..sides[0].len().min(sides[1].len()) / PIECE {
                let due = Duration::from_millis(100 * (n as u64 + 1));
                std::thread::sleep(due.saturating_sub(start.elapsed()));
                for (ear, side) in ears.iter_mut().zip(&sides) {
                    std::hint::black_box(ear.hear(&side[n * PIECE..(n + 1) * PIECE]));
                }
            }
            drop(ears);
            say("released");
            std::thread::sleep(Duration::from_secs(12));
        }
        _ => panic!("hear, load or pace"),
    }
}
