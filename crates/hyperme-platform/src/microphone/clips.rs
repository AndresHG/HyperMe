//! Generated clips and the word detector of the replay microphone (spec 671, section 7.2;
//! design.md 3.3). No audio file and no speech: a "word" is a tone of its own pitch, so a test
//! can tell which words reached the engine and for how long. Under the words a quiet room stands
//! for the room, so quiet air is never a run of zeros, and has a place on the timeline at every
//! moment, so a test can tell where on the air any 10 ms of delivered audio came from (#702).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

/// The pitch of each word, far enough apart to tell at 16 and 24 kHz. Each is a whole number of
/// cycles in the detector's 20 ms window, and a multiple of 200 Hz, so `comb` cancels every word.
const PITCHES: [f64; 8] = [400.0, 600.0, 800.0, 1000.0, 1200.0, 1400.0, 1600.0, 1800.0];
const WORD_LEVEL: f64 = 0.5;
/// The room (#702 f1): quiet noise that never repeats, so no stretch of air sounds like another
/// at any shift of a millisecond or more. It is made, not random: hashed values at `KNOTS` per
/// second, joined by a smooth curve, so every run and every rate hears the same room.
const KNOTS: f64 = 4000.0;
/// The room's peak: the curve between knots overshoots them by a quarter at most.
const ROOM_LEVEL: f64 = 0.01;
/// Raised-cosine edges, so a word starts and ends without a click.
const EDGE_MS: f64 = 10.0;
/// The detector's window and its step.
const WINDOW_MS: u32 = 20;
const HOP_MS: u32 = 1;
/// `repeats` places delivered audio on the air's timeline in blocks of this length.
const BLOCK_MS: u32 = 10;
/// The comb's delay: one period of 200 Hz, a whole number of periods of every word's pitch.
const COMB_HZ: u32 = 200;
/// A block is placed where its error is below this share of the room's energy there. The room's,
/// not the air's: where a word starts or ends, the comb leaves much of it, and a share of that
/// would let a block fit a few milliseconds off.
const MATCH: f64 = 0.3;
/// A place fits clearly when its error is below this share of what `MATCH` allows: one sample
/// off in the room is about a third, and a resampler's own error a few hundredths.
const CLEAR: f64 = 0.1;
/// A sample of the delivered audio belongs to no stretch when its error is above this share of
/// the room's energy per sample: zeros, and the few samples where two stretches meet.
const NONE: f64 = 0.1;
/// This many zeros in a row are lost air: the room is never exactly zero for so long.
const ZEROS: usize = 8;
/// Overlaps of this long or less are not repeats: where two stretches meet, the split may be off
/// by a few samples.
const TOUCH_MS: u32 = 2;
/// Audio left between stretches is searched for pieces of air in windows of this much comb: a
/// 10 ms piece holds 5 ms (its length less the comb's delay), less a few samples at its ends.
const PIECE_MS: u32 = 4;
/// The reference reaches this far before key-down and past key-up.
const MARGIN_MS: u32 = 300;
/// Two placements this many samples apart or less are one stretch of air.
const SAME: i64 = 3;

/// One word on the air's timeline, from key-down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    /// 1 to 8; word 1 stands for "Hyper".
    pub word: usize,
    pub start_ms: u32,
    pub length_ms: u32,
}

/// The air a dictation hears, as a function of time since key-down.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub words: Vec<Word>,
    /// When the key goes up.
    pub key_up_ms: u32,
    /// Recorded audio played in place of the words and the room (`Clip::recorded`).
    recording: Option<Recording>,
}

/// A saved sample as the air (spec 671 slice 1b, issue 753): the quality harness plays it
/// through the replay device.
#[derive(Clone, PartialEq)]
struct Recording {
    rate: u32,
    pcm: Arc<[i16]>,
}

impl fmt::Debug for Recording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recording")
            .field("rate", &self.rate)
            .field("samples", &self.pcm.len())
            .finish()
    }
}

impl Recording {
    /// The sample nearest to `t` seconds, scaled as the pipeline expects: its conversion
    /// (`* i16::MAX`, clamped to -1..1, then towards zero) gives back every value but
    /// `i16::MIN`, which comes back as `-i16::MAX`. Nothing outside the recording.
    fn at(&self, t: f64) -> f32 {
        let index = (t * f64::from(self.rate)).round();
        if index < 0.0 || index >= self.pcm.len() as f64 {
            return 0.0;
        }
        f32::from(self.pcm[index as usize]) / f32::from(i16::MAX)
    }
}

/// A stretch of a word that was heard, on the delivered audio's own timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    pub word: usize,
    pub from_ms: u32,
    pub to_ms: u32,
}

impl Heard {
    pub fn length_ms(&self) -> u32 {
        self.to_ms - self.from_ms
    }
}

impl Clip {
    /// Words as `(word, start_ms, length_ms)`; the key goes up 200 ms after the last one ends.
    pub fn words(words: &[(usize, u32, u32)]) -> Clip {
        let words: Vec<Word> = words
            .iter()
            .map(|&(word, start_ms, length_ms)| {
                assert!((1..=PITCHES.len()).contains(&word), "words are 1 to 8");
                Word {
                    word,
                    start_ms,
                    length_ms,
                }
            })
            .collect();
        let key_up_ms = words
            .iter()
            .map(|w| w.start_ms + w.length_ms)
            .max()
            .unwrap_or(0)
            + 200;
        Clip {
            words,
            key_up_ms,
            recording: None,
        }
    }

    /// A recorded sample (mono, `rate` Hz) as the air from key-down, with no words or room: a
    /// device at the same rate delivers it sample for sample. The key goes up where it ends.
    pub fn recorded(pcm: &[i16], rate: u32) -> Clip {
        let key_up_ms = (pcm.len() as u64 * 1000).div_ceil(u64::from(rate)) as u32;
        Clip {
            words: Vec::new(),
            key_up_ms,
            recording: Some(Recording {
                rate,
                pcm: pcm.into(),
            }),
        }
    }

    /// The #645 case: 80 ms of quiet, then word 1 ("Hyper") from 80 to 380 ms, then words 2 to
    /// 4; the key goes up at 1600 ms.
    pub fn name_first() -> Clip {
        Clip {
            key_up_ms: 1600,
            ..Clip::words(&[(1, 80, 300), (2, 480, 300), (3, 880, 300), (4, 1180, 220)])
        }
    }

    /// The hardest case: word 1 from 0 to 300 ms, as the user speaks while the key goes down.
    pub fn name_at_once() -> Clip {
        Clip {
            key_up_ms: 1600,
            ..Clip::words(&[(1, 0, 300), (2, 400, 300), (3, 800, 300), (4, 1200, 200)])
        }
    }

    /// Steady words around a drop-out from 600 to 900 ms (the device model holds the gap).
    pub fn gap() -> Clip {
        Clip {
            key_up_ms: 1500,
            ..Clip::words(&[(1, 80, 300), (2, 420, 160), (3, 950, 300)])
        }
    }

    /// Steady words while the first device goes away at 700 ms (the scenario holds the switch).
    pub fn switch() -> Clip {
        Clip {
            key_up_ms: 1800,
            ..Clip::words(&[(1, 80, 300), (2, 480, 300), (3, 880, 300), (4, 1280, 300)])
        }
    }

    /// The air at `t` seconds from key-down; before key-down, only the room. A recording has no
    /// room: before key-down and after its end, nothing.
    pub fn at(&self, t: f64) -> f32 {
        if let Some(recording) = &self.recording {
            return recording.at(t);
        }
        (room(t) + self.words_at(t)) as f32
    }

    /// The words alone at `t` seconds.
    fn words_at(&self, t: f64) -> f64 {
        let tau = std::f64::consts::TAU;
        let mut air = 0.0;
        let ms = t * 1000.0;
        for w in &self.words {
            let start = f64::from(w.start_ms);
            let end = start + f64::from(w.length_ms);
            if ms < start || ms >= end {
                continue;
            }
            let edge = (ms - start).min(end - ms).min(EDGE_MS) / EDGE_MS;
            let envelope = 0.5 - 0.5 * (std::f64::consts::PI * edge).cos();
            air += WORD_LEVEL * envelope * (tau * PITCHES[w.word - 1] * t).sin();
        }
        air
    }

    /// The clip as the pipeline would deliver it with nothing lost: `rate` Hz, whole numbers.
    pub fn render(&self, rate: u32) -> Vec<i16> {
        let samples = u64::from(self.key_up_ms) * u64::from(rate) / 1000;
        (0..samples)
            .map(|n| to_i16(self.at(n as f64 / f64::from(rate))))
            .collect()
    }

    /// Where `word` is on the air's timeline.
    pub fn word(&self, word: usize) -> Option<Word> {
        self.words.iter().copied().find(|w| w.word == word)
    }
}

/// The room at `t` seconds: a Catmull-Rom curve through the knots, peak `ROOM_LEVEL`.
fn room(t: f64) -> f64 {
    let x = t * KNOTS;
    let i = x.floor() as i64;
    let f = x - x.floor();
    let [p0, p1, p2, p3] = [i - 1, i, i + 1, i + 2].map(knot);
    let curve = 0.5
        * (2.0 * p1
            + (p2 - p0) * f
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f * f
            + (3.0 * (p1 - p2) + p3 - p0) * f * f * f);
    curve * ROOM_LEVEL / 1.25
}

/// A knot of the room, -1 to 1, from its index (splitmix64).
fn knot(i: i64) -> f64 {
    let mut z = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

/// The share of a window's energy at `pitch` (Goertzel), 0 to 1.
fn share(window: &[i16], rate: u32, pitch: f64) -> f64 {
    let coeff = 2.0 * (std::f64::consts::TAU * pitch / f64::from(rate)).cos();
    let (mut s1, mut s2, mut energy) = (0.0f64, 0.0f64, 0.0f64);
    for &x in window {
        let x = f64::from(x);
        energy += x * x;
        let s = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    if energy == 0.0 {
        return 0.0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    power / (window.len() as f64 / 2.0 * energy)
}

/// The words heard in `pcm` (mono, `rate` Hz) and where, on its own timeline: a word is counted
/// where its pitch holds most of a 20 ms window's energy, the window placed at its centre.
pub fn heard(pcm: &[i16], rate: u32) -> Vec<Heard> {
    let window = (rate * WINDOW_MS / 1000) as usize;
    let hop = (rate * HOP_MS / 1000) as usize;
    let mut found: Vec<Heard> = Vec::new();
    let mut open: Option<Heard> = None;
    let mut start = 0;
    while start + window <= pcm.len() {
        let centre_ms = ((start + window / 2) * 1000 / rate as usize) as u32;
        let slice = &pcm[start..start + window];
        let word = PITCHES
            .iter()
            .position(|&pitch| share(slice, rate, pitch) > 0.5)
            .map(|i| i + 1);
        match (open.as_mut(), word) {
            (Some(run), Some(w)) if run.word == w => run.to_ms = centre_ms + HOP_MS,
            (_, word) => {
                found.extend(open.take());
                open = word.map(|word| Heard {
                    word,
                    from_ms: centre_ms,
                    to_ms: centre_ms + HOP_MS,
                });
            }
        }
        start += hop;
    }
    found.extend(open);
    found
}

/// How long `word` was heard in `pcm`, over all its stretches.
pub fn heard_for(pcm: &[i16], rate: u32, word: usize) -> Duration {
    let ms: u32 = heard(pcm, rate)
        .iter()
        .filter(|h| h.word == word)
        .map(Heard::length_ms)
        .sum();
    Duration::from_millis(u64::from(ms))
}

/// The offset from `pcm`'s timeline to the air's, in ms: found from the first word that starts
/// (or else ends) inside the delivered audio, not at its edge, compared with the same edge of
/// the clip heard by the same detector, so the detector's own bias cancels.
fn offset_ms(pcm: &[i16], rate: u32, clip: &Clip) -> Option<i64> {
    let sound = first_sound_ms(pcm, rate)?;
    let delivered = heard(pcm, rate);
    let reference = heard(&clip.render(rate), rate);
    let end_ms = (pcm.len() * 1000 / rate as usize) as u32;
    let edge = |of: &[Heard], word: usize, start: bool| {
        of.iter()
            .find(|h| h.word == word)
            .map(|h| if start { h.from_ms } else { h.to_ms })
    };
    let onset = delivered
        .iter()
        .find(|h| h.from_ms > sound + WINDOW_MS)
        .and_then(|h| Some((edge(&reference, h.word, true)?, h.from_ms)));
    let ending = || {
        delivered
            .iter()
            .find(|h| h.to_ms + WINDOW_MS < end_ms)
            .and_then(|h| Some((edge(&reference, h.word, false)?, h.to_ms)))
    };
    let (air, delivered) = onset.or_else(ending)?;
    Some(i64::from(air) - i64::from(delivered))
}

/// The time of the first sample that is not zero.
fn first_sound_ms(pcm: &[i16], rate: u32) -> Option<u32> {
    let index = pcm.iter().position(|&s| s != 0)?;
    Some((index * 1000 / rate as usize) as u32)
}

/// How much air from key-down is missing at the start of what was delivered. Leading samples of
/// zeros count as missing. `None` when no word edge places the audio on the air's timeline.
pub fn lost_lead(pcm: &[i16], rate: u32, clip: &Clip) -> Option<Duration> {
    let offset = offset_ms(pcm, rate, clip)?;
    let lead = i64::from(first_sound_ms(pcm, rate)?) + offset;
    Some(Duration::from_millis(lead.max(0) as u64))
}

/// Air delivered twice or out of order, in ms of air (spec 671 R-14; #702 f1): a fix that joins
/// two inputs must not double a stretch or send it late. Each 10 ms block of `pcm` is placed on
/// the air's timeline by comparing it sample by sample with the clip; placed blocks whose offset
/// from the air stays the same make a stretch, and where one stretch gives way to the next is
/// then found to the sample. Audio left between stretches (one stale 10 ms buffer, a short piece
/// out of order, air after a gap) is searched for pieces of air, 4 ms of comb at a time, each
/// grown to the sample. The count is the air delivered beyond the longest run of new air the
/// stretches make in the order delivered: what came twice, and the least that came out of order
/// (of two pieces swapped, the shorter). Lost air (a late start, zeros, a gap) counts nothing;
/// nor does an overlap of 2 ms or less.
///
/// The comparison is made after a comb (`x[n] - x[n - rate / 200]`) on both sides, which cancels
/// every word's steady tone whatever its phase or level, so the room, which never repeats,
/// places a block even in the middle of a word, and through a resampler.
///
/// Its floor. At 24 kHz without a resampler (the rate the policy delivers, and every test's), a
/// repeat is counted within 2 ms (5 ms short when it starts at
/// key-down, the comb's delay), and a piece shorter than 10 ms between two stretches is not
/// seen: of two pieces swapped, the shorter must be 10 ms or more. Through a resampler, a block at a word's edge may not be placed, so a repeat within
/// about 30 ms of a word's edge may be missed or undercounted by up to 30 ms; and at a device
/// rate that is not a multiple of 200 Hz (44.1 kHz) the comb leaves the words' resampling
/// error, so no block inside a word is placed and a repeat there is not seen. The device models
/// run at 16 and 48 kHz. Called directly at 48 kHz, a gap of a few samples may read as a repeat
/// of up to 3 ms.
pub fn repeats(pcm: &[i16], rate: u32, clip: &Clip) -> Duration {
    let stretches = stretches(pcm, rate, clip);
    let touch = i64::from(rate * TOUCH_MS / 1000);
    // For each stretch, the most new air a chain of stretches ending with it can deliver, and
    // the furthest air that chain reaches. A stretch adds the air it brings past that furthest
    // point; an overlap of `touch` or less is forgiven.
    let mut chains: Vec<(i64, i64)> = Vec::new();
    for (i, &(start, end)) in stretches.iter().enumerate() {
        let adds = |furthest: i64| {
            let new = end - start.max(furthest).min(end);
            if end - start - new <= touch {
                end - start
            } else {
                new
            }
        };
        let mut best = (adds(i64::MIN), end);
        for &(value, furthest) in &chains[..i] {
            let candidate = (value + adds(furthest), furthest.max(end));
            if candidate.0 > best.0 || (candidate.0 == best.0 && candidate.1 < best.1) {
                best = candidate;
            }
        }
        chains.push(best);
    }
    let delivered: i64 = stretches.iter().map(|&(start, end)| end - start).sum();
    let new = chains.iter().map(|&(value, _)| value).max().unwrap_or(0);
    Duration::from_micros(((delivered - new) * 1_000_000 / i64::from(rate)) as u64)
}

/// `x[n] - x[n - delay]` for every `n` from `delay`.
fn comb(pcm: &[i16], delay: usize) -> Vec<f64> {
    pcm.iter()
        .skip(delay)
        .zip(pcm)
        .map(|(&now, &before)| f64::from(now) - f64::from(before))
        .collect()
}

/// The delivered audio as stretches of air, `(start, end)` in samples of air, in the order they
/// were delivered.
fn stretches(pcm: &[i16], rate: u32, clip: &Clip) -> Vec<(i64, i64)> {
    assert_eq!(
        rate % COMB_HZ,
        0,
        "the comb needs a whole number of samples"
    );
    let delay = (rate / COMB_HZ) as usize;
    let block = (rate * BLOCK_MS / 1000) as usize;
    // The air from well before key-down (a prepared stream may deliver some), to well past
    // key-up, where a stop's last buffer may reach.
    let before = u64::from(rate * MARGIN_MS / 1000) + delay as u64;
    let samples = (u64::from(clip.key_up_ms) + u64::from(MARGIN_MS)) * u64::from(rate) / 1000;
    let time = |n: u64| (n as f64 - before as f64) / f64::from(rate);
    let rooms: Vec<f64> = (0..before + samples).map(|n| room(time(n))).collect();
    // As `Clip::at` makes it: the room and the words added, then rounded.
    let reference: Vec<i16> = rooms
        .iter()
        .enumerate()
        .map(|(n, &r)| to_i16((r + clip.words_at(time(n as u64))) as f32))
        .collect();
    let air = comb(&reference, delay);
    // The room's comb energy up to each place, for how close a match must be.
    let room_alone: Vec<f64> = rooms.iter().map(|r| r * f64::from(i16::MAX)).collect();
    let mut room_energy = vec![0.0f64; air.len() + 1];
    for i in 0..air.len() {
        let x = room_alone[i + delay] - room_alone[i];
        room_energy[i + 1] = room_energy[i] + x * x;
    }
    let per_sample = room_energy[air.len()] / air.len() as f64;

    // The error of `got` at `at`, as a share of what is allowed there, if it is allowed. Plain
    // loops: this runs for every place of the air in a search.
    let error = |got: &[f64], at: usize| -> Option<f64> {
        let block = got.len();
        let allowed = MATCH * (room_energy[at + block] - room_energy[at]);
        let air = &air[at..at + block];
        // Every fourth sample first, against twice its share: most places fail within a few.
        let (mut sum, mut i) = (0.0, 0);
        while i < block {
            let d = got[i] - air[i];
            sum += d * d;
            if sum > allowed / 2.0 {
                return None;
            }
            i += 4;
        }
        let mut sum = 0.0;
        for i in 0..block {
            let d = got[i] - air[i];
            sum += d * d;
            if sum > allowed {
                return None;
            }
        }
        Some(sum / allowed)
    };
    // The place of `got`: near the current stretch if it fits clearly there, else the first clear
    // fit outward from there, else none: a fit that is not clear may be off place (a resampler's
    // error at a word's edge), and a block left out never breaks a stretch.
    let place = |got: &[f64], near: Option<i64>| -> Option<usize> {
        let last = air.len().checked_sub(got.len())?;
        let fit = |at: i64| {
            usize::try_from(at)
                .ok()
                .filter(|&at| at <= last)
                .and_then(|at| Some((error(got, at)?, at)))
        };
        let best_around = |at: i64| {
            (at - SAME..=at + SAME)
                .filter_map(fit)
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let centre = near.unwrap_or(0);
        if let Some((e, at)) = near.and_then(best_around)
            && e < CLEAR
        {
            return Some(at);
        }
        for step in 0..=(2 * last as i64 + 2) {
            let at = if step % 2 == 0 {
                centre + step / 2
            } else {
                centre - (step + 1) / 2
            };
            let Some((e, at)) = fit(at) else { continue };
            if e < CLEAR {
                return best_around(at as i64).map(|(_, at)| at);
            }
        }
        None
    };
    let delivered = comb(pcm, delay);
    // Runs of placed blocks with one offset (air less delivered, in samples): the offset and the
    // first and last placed block, in the delivered comb. A block that is not placed ends a run,
    // so what it holds is looked at between the two (a short piece, or two swapped, may keep
    // the offset the same on both sides).
    let mut runs: Vec<(i64, usize, usize)> = Vec::new();
    let mut broken = false;
    let mut start = 0;
    while start + block <= delivered.len() {
        let got = &delivered[start..start + block];
        // The samples behind this block's comb; a block with zeros on either side is lost air.
        let raw = &pcm[start..start + delay + block];
        let lost = raw[..block].iter().all(|&s| s == 0) || raw[delay..].iter().all(|&s| s == 0);
        let near = runs.last().map(|&(offset, _, _)| start as i64 + offset);
        if let Some(at) = (!lost).then(|| place(got, near)).flatten() {
            let offset = at as i64 - start as i64;
            match runs.last_mut() {
                Some((o, _, end)) if !broken && (offset - *o).abs() <= SAME => *end = start + block,
                _ => runs.push((offset, start, start + block)),
            }
            broken = false;
        } else {
            broken = true;
        }
        start += block;
    }
    // Where each run gives way to the next, to the sample: around the two, each sample belongs to
    // the first run, then to none, then to the second, split where the errors add up least. A
    // sample's error is capped, so one far-off sample weighs no more than a few.
    let cap = 4.0 * per_sample;
    let none = NONE * per_sample;
    // Samples inside a run of zeros (a few in a row never happen in the room): a comb sample that
    // stands on one is lost air, whatever it compares with.
    let mut zeros = vec![false; pcm.len()];
    let mut run = 0;
    for i in 0..=pcm.len() {
        if i < pcm.len() && pcm[i] == 0 {
            run += 1;
        } else {
            if run >= ZEROS {
                zeros[i - run..i].fill(true);
            }
            run = 0;
        }
    }
    // A sample's cost under an offset; with none (before the first run, after the last), the cap.
    let cost = |k: usize, offset: Option<i64>| -> f64 {
        let Some(offset) = offset else { return cap };
        if zeros[k] || zeros[k + delay] {
            return cap;
        }
        usize::try_from(k as i64 + offset)
            .ok()
            .and_then(|at| air.get(at))
            .map_or(cap, |&a| ((delivered[k] - a) * (delivered[k] - a)).min(cap))
    };
    let mut bounds: Vec<(usize, usize)> = runs.iter().map(|&(_, from, to)| (from, to)).collect();
    // Also before the first run and after the last, against nothing, so a run's outer ends are
    // found to the sample too.
    for i in (!runs.is_empty())
        .then_some(0..=runs.len())
        .into_iter()
        .flatten()
    {
        // From the first run's start as its own join found it (the joins go in order).
        let (first, lo) = match i.checked_sub(1) {
            Some(i) => {
                let (offset, _, to) = runs[i];
                (
                    Some(offset),
                    bounds[i].0.max(to.saturating_sub(block + delay)),
                )
            }
            None => (None, 0),
        };
        let (second, hi) = match runs.get(i) {
            Some(&(offset, from, to)) => (Some(offset), to.min(from + block + delay)),
            None => (None, delivered.len()),
        };
        let n = hi - lo;
        let mut before = vec![0.0f64; n + 1];
        for m in 0..n {
            before[m + 1] = before[m] + cost(lo + m, first);
        }
        let mut after = vec![0.0f64; n + 1];
        for m in (0..n).rev() {
            after[m] = after[m + 1] + cost(lo + m, second);
        }
        // For each start of the second run, the best end of the first at or before it.
        let (mut best, mut split) = (f64::INFINITY, (0, 0));
        let mut end = (0, before[0]);
        for j in 0..=n {
            if before[j] - none * (j as f64) < end.1 - none * (end.0 as f64) {
                end = (j, before[j]);
            }
            let total = end.1 + none * (j - end.0) as f64 + after[j];
            if total < best {
                (best, split) = (total, (end.0, j));
            }
        }
        if i > 0 {
            bounds[i - 1].1 = lo + split.0;
        }
        if i < runs.len() {
            bounds[i].0 = lo + split.1;
        }
    }
    // From the comb back to the air: a comb sample `k` stands on samples `k` to `k + delay`.
    let mut stretches: Vec<(usize, i64, i64, i64)> = runs
        .iter()
        .zip(&bounds)
        .map(|(&(offset, _, _), &(from, to))| {
            let to = to.max(from);
            (
                from,
                offset,
                from as i64 + offset - delay as i64,
                to as i64 + offset,
            )
        })
        .collect();
    // Audio no stretch holds, between them, before the first or after the last, may hold short
    // pieces of air: a window of `PIECE_MS` of comb, moved 1 ms at a time, that fits clearly
    // somewhere starts a piece, which grows while the next windows fit at the same offset.
    let window = (rate * PIECE_MS / 1000) as usize;
    let hop = (rate / 1000) as usize;
    let clean = |k: usize| !zeros[k] && !zeros[k + delay];
    let fits_at = |k: usize, offset: i64| {
        usize::try_from(k as i64 + offset)
            .ok()
            .filter(|&at| at + window <= air.len())
            .and_then(|at| error(&delivered[k..k + window], at))
            .is_some_and(|e| e < CLEAR)
    };
    for i in 0..=runs.len() {
        let from = if i == 0 { 0 } else { bounds[i - 1].1 + delay };
        let to = if i == runs.len() {
            pcm.len()
        } else {
            bounds[i].0
        };
        let end = to.saturating_sub(delay);
        let mut k = from;
        let mut taken = from;
        while k + window <= end {
            if !(k..k + window).all(clean) {
                k += 1;
                continue;
            }
            let near = i.checked_sub(1).map(|i| k as i64 + runs[i].0);
            let Some(at) = place(&delivered[k..k + window], near) else {
                k += hop;
                continue;
            };
            let offset = at as i64 - k as i64;
            let piece = k;
            let mut last = k + window;
            while last + hop <= end
                && (last..last + hop).all(clean)
                && fits_at(last + hop - window, offset)
            {
                last += hop;
            }
            // Then to the sample, at both ends.
            while last < end && clean(last) && fits_at(last + 1 - window, offset) {
                last += 1;
            }
            let mut piece = piece;
            while piece > taken && clean(piece - 1) && fits_at(piece - 1, offset) {
                piece -= 1;
            }
            let delay = delay as i64;
            let raw_to = (last as i64 + delay).min(to as i64);
            stretches.push((
                piece,
                offset,
                piece as i64 + offset - delay,
                raw_to + offset - delay,
            ));
            k = last;
            taken = last;
        }
    }
    stretches.sort_by_key(|&(delivered_at, ..)| delivered_at);
    // Neighbours in the order delivered with one offset (within `SAME`) are one stretch: what lay
    // between them, if anything, was their own air.
    let mut out: Vec<(i64, i64, i64)> = Vec::new();
    for (_, offset, start, end) in stretches {
        match out.last_mut() {
            Some((o, first, last)) if (offset - *o).abs() <= SAME => {
                (*first, *last) = ((*first).min(start), (*last).max(end));
            }
            _ => out.push((offset, start, end)),
        }
    }
    out.into_iter()
        .map(|(_, start, end)| (start, end))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 671 AC-10 (issue 753): a recorded sample played as the air comes back sample for
    /// sample through the pipeline's own conversion at its own rate, as nothing before key-down
    /// or after its end, and its key goes up where it ends.
    #[test]
    fn a_recording_plays_back_its_own_samples() {
        let pcm: Vec<i16> = (0..2_400)
            .map(|n| ((n * 37) % 65_535 - 32_767) as i16)
            .chain([i16::MAX, -i16::MAX, 0, 1, -1])
            .collect();
        let clipped = Clip::recorded(&[i16::MIN], 24_000).render(24_000);
        assert_eq!(clipped[0], -i16::MAX, "the pipeline's own floor");
        let clip = Clip::recorded(&pcm, 24_000);
        assert_eq!(clip.key_up_ms, 101, "2405 samples are 100.2 ms");
        assert!(clip.words.is_empty());
        assert_eq!(clip.render(24_000)[..pcm.len()], pcm[..]);
        assert_eq!(clip.at(-1.0 / 24_000.0), 0.0);
        assert_eq!(clip.at(pcm.len() as f64 / 24_000.0), 0.0);
    }

    /// Spec 671 AC-5, design.md 3.3: the detector finds each word of a generated clip, in order,
    /// for its whole length, within the detector's window.
    #[test]
    fn the_detector_finds_the_words_of_a_clip() {
        let clip = Clip::name_first();
        let heard = heard(&clip.render(24_000), 24_000);
        assert_eq!(
            heard.iter().map(|h| h.word).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );
        for (h, w) in heard.iter().zip(&clip.words) {
            assert!(h.from_ms.abs_diff(w.start_ms) <= 10, "{h:?} {w:?}");
            assert!(h.length_ms().abs_diff(w.length_ms) <= 10, "{h:?} {w:?}");
        }
        assert_eq!(repeats(&clip.render(24_000), 24_000, &clip), Duration::ZERO);
    }

    /// AC-1's measure: leading zeros are missing air, as is air never delivered.
    #[test]
    fn lost_lead_counts_leading_zeros_as_lost() {
        let clip = Clip::name_first();
        let full = clip.render(24_000);
        assert_eq!(lost_lead(&full, 24_000, &clip), Some(Duration::ZERO));
        // 300 ms never delivered.
        let late = &full[300 * 24..];
        let lead = lost_lead(late, 24_000, &clip).unwrap().as_millis();
        assert!(lead.abs_diff(300) <= 2, "{lead}");
        // 300 ms delivered as zeros.
        let mut zeros = full.clone();
        zeros[..300 * 24].fill(0);
        let lead = lost_lead(&zeros, 24_000, &clip).unwrap().as_millis();
        assert!(lead.abs_diff(300) <= 2, "{lead}");
        // Word 1 is heard only past the zeros.
        assert!(heard_for(&zeros, 24_000, 1) < Duration::from_millis(100));
    }

    /// The clip's air from `from` to `to` ms, at 24 kHz, joined in the order given.
    fn joined(clip: &Clip, stretches: &[(usize, usize)]) -> Vec<i16> {
        let full = clip.render(24_000);
        let mut out = Vec::new();
        for &(from, to) in stretches {
            out.extend_from_slice(&full[from * 24..(to * 24).min(full.len())]);
        }
        out
    }

    fn repeated_ms(pcm: &[i16], clip: &Clip) -> u128 {
        repeats(pcm, 24_000, clip).as_millis()
    }

    /// Spec 671 R-14: a stretch of air delivered twice shows as a repeat, for its own length.
    #[test]
    fn air_delivered_twice_is_a_repeat() {
        let clip = Clip::name_first();
        let twice = joined(&clip, &[(0, 500), (60, 1600)]);
        let ms = repeated_ms(&twice, &clip);
        assert!(ms.abs_diff(440) <= 1, "{ms}");
    }

    /// Spec 671 R-14: quiet air at the start (the room alone, before word 1, where the sweep does
    /// not reach) delivered twice is a repeat. With a steady room tone it looked the same at every
    /// moment and passed.
    #[test]
    fn quiet_air_twice_is_a_repeat() {
        let clip = Clip::name_first();
        let twice = joined(&clip, &[(0, 70), (10, 1600)]);
        let ms = repeated_ms(&twice, &clip);
        assert!(ms.abs_diff(60) <= 1, "{ms}");
    }

    /// Spec 671 R-14: two stretches swapped. The one that comes late is out of order, for its length;
    /// nothing is heard twice, so counting words saw nothing.
    #[test]
    fn air_out_of_order_is_a_repeat() {
        let clip = Clip::name_first();
        let swapped = joined(&clip, &[(0, 300), (400, 700), (300, 400), (700, 1600)]);
        let ms = repeated_ms(&swapped, &clip);
        assert!(ms.abs_diff(100) <= 1, "{ms}");
    }

    /// Spec 671 R-14: a sweep, so the claims hold wherever a join lands, not at chosen points.
    /// Joins every 97 ms and 7 samples from 100 ms to 30 ms before key-up; at each, air delivered
    /// twice (7 samples, 5 ms, 50 ms) is counted within 2 ms of its length, as is one 10 ms piece
    /// from earlier or from later put in between two stretches; air
    /// lost (4 samples or 30 ms skipped, 5 samples or 7 ms of zeros put in) counts nothing.
    fn sweep(clip: &Clip) {
        let full = clip.render(24_000);
        let end = (clip.key_up_ms as usize - 30) * 24;
        for j in (100 * 24..end).step_by(97 * 24 + 7) {
            for rep in [7usize, 120, 1200] {
                let mut v = full[..j].to_vec();
                v.extend_from_slice(&full[j - rep..]);
                let got = repeats(&v, 24_000, clip).as_micros() as i64;
                let want = rep as i64 * 1_000_000 / 24_000;
                assert!(
                    (got - want).abs() <= 2000,
                    "join {j}, {rep} twice: {got} us"
                );
            }
            for from in [j.saturating_sub(5000), j + 5000] {
                let Some(piece) = full.get(from..from + 240) else {
                    continue;
                };
                let mut v = full[..j].to_vec();
                v.extend_from_slice(piece);
                v.extend_from_slice(&full[j..]);
                let got = repeats(&v, 24_000, clip).as_micros() as i64;
                assert!(
                    (got - 10_000).abs() <= 2000,
                    "join {j}, 10 ms from {from}: {got} us"
                );
            }
            let mut skipped = full[..j].to_vec();
            skipped.extend_from_slice(&full[j + 30 * 24..]);
            let mut zeros = full[..j].to_vec();
            zeros.extend(std::iter::repeat_n(0, 7 * 24));
            zeros.extend_from_slice(&full[j..]);
            let mut nudged = full[..j].to_vec();
            nudged.extend_from_slice(&full[j + 4..]);
            let mut few_zeros = full[..j].to_vec();
            few_zeros.extend([0; 5]);
            few_zeros.extend_from_slice(&full[j..]);
            for (what, v) in [
                ("skipped", skipped),
                ("zeros", zeros),
                ("4 skipped", nudged),
                ("5 zeros", few_zeros),
            ] {
                let got = repeats(&v, 24_000, clip);
                assert_eq!(got, Duration::ZERO, "join {j}, {what}");
            }
        }
    }

    #[test]
    fn repeats_and_gaps_wherever_they_land_name_first() {
        sweep(&Clip::name_first());
    }

    #[test]
    fn repeats_and_gaps_wherever_they_land_name_at_once() {
        sweep(&Clip::name_at_once());
    }

    #[test]
    fn repeats_and_gaps_wherever_they_land_switch() {
        sweep(&Clip::switch());
    }

    /// Spec 671 R-14: pieces too short to make a stretch are seen. A stale 10 ms buffer
    /// before the air or after it counts for its length, and of two short pieces swapped (15 and
    /// 20 ms), the shorter, which is enough to put the rest in order; nothing else counts.
    #[test]
    fn short_pieces_out_of_place_are_repeats() {
        let clip = Clip::name_first();
        let full = clip.render(24_000);
        let piece = &full[12_000..12_240];
        let ms = |v: &[i16]| repeats(v, 24_000, &clip).as_micros() as i64;
        let stale_first = [piece, &full[..]].concat();
        assert!(
            (ms(&stale_first) - 10_000).abs() <= 2000,
            "{}",
            ms(&stale_first)
        );
        let stale_last = [&full[..], piece].concat();
        assert!(
            (ms(&stale_last) - 10_000).abs() <= 2000,
            "{}",
            ms(&stale_last)
        );
        // 15 ms and 20 ms swapped, inside word 2.
        let swapped = [
            &full[..14_000],
            &full[14_360..14_840],
            &full[14_000..14_360],
            &full[14_840..],
        ]
        .concat();
        let got = ms(&swapped);
        assert!((got - 15_000).abs() <= 2000, "{got}");
    }

    /// The clip as a device at `rate` hears it, `offset` samples (at 24 kHz) late, through the
    /// pipeline's resampler to 24 kHz.
    fn resampled(clip: &Clip, rate: u32, offset: f64) -> Vec<i16> {
        let n = (u64::from(clip.key_up_ms) * u64::from(rate) / 1000) as usize;
        let device: Vec<f32> = (0..n)
            .map(|k| clip.at(offset / 24_000.0 + k as f64 / f64::from(rate)))
            .collect();
        let mut resampler = hyperme_core::audio::Resampler::new(rate, 24_000);
        let mut out = Vec::new();
        for buffer in device.chunks((rate / 100) as usize) {
            resampler.push(buffer, &mut out);
        }
        out
    }

    /// Spec 671 R-14: through the resampler, from the device models' rates, a whole clip and
    /// a gap count nothing, and a repeat away from a word's edge is counted; one at a word's edge
    /// may be missed for up to 30 ms (the floor, in the doc of `repeats`).
    #[test]
    fn repeats_through_a_resampler() {
        let clip = Clip::name_first();
        for rate in [16_000, 48_000] {
            let full = resampled(&clip, rate, 0.5);
            assert_eq!(
                repeats(&full, 24_000, &clip),
                Duration::ZERO,
                "{rate}: whole"
            );
            // In quiet, inside word 1, inside word 3, in the quiet after word 4.
            for j in [40usize, 230, 1030, 1500] {
                let mut skipped = full[..j * 24].to_vec();
                skipped.extend_from_slice(&full[(j + 30) * 24..]);
                let got = repeats(&skipped, 24_000, &clip);
                assert_eq!(got, Duration::ZERO, "{rate}: gap at {j}");
                let mut twice = full[..j * 24].to_vec();
                twice.extend_from_slice(&full[(j - 30) * 24..]);
                let got = repeats(&twice, 24_000, &clip).as_millis();
                assert!(got.abs_diff(30) <= 3, "{rate}: 30 ms twice at {j}: {got}");
            }
            // At word 1's end: undercounted, never more than it is.
            let mut twice = full[..391 * 24].to_vec();
            twice.extend_from_slice(&full[331 * 24..]);
            let got = repeats(&twice, 24_000, &clip).as_millis();
            assert!(
                (30..=61).contains(&got),
                "{rate}: 60 ms twice at a word's end: {got}"
            );
        }
    }

    /// Spec 671 R-14: air that is lost is not a repeat: a late start, a start in zeros, a gap of
    /// 300 ms across a word's edge (the sweep skips 30 ms).
    #[test]
    fn lost_air_is_not_a_repeat() {
        let clip = Clip::name_first();
        let mut zeros = clip.render(24_000);
        zeros[..300 * 24].fill(0);
        for pcm in [
            joined(&clip, &[(300, 1600)]),
            zeros,
            joined(&clip, &[(0, 600), (900, 1600)]),
        ] {
            assert_eq!(repeats(&pcm, 24_000, &clip), Duration::ZERO);
        }
    }
}
