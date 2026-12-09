//! Generated clips and the word detector of the replay microphone (spec 671, section 7.2;
//! design.md 3.3). No audio file and no speech: a "word" is a tone of its own pitch, so a test
//! can tell which words reached the engine and for how long. Under the words a quiet room stands
//! for the room, so quiet air is never a run of zeros, and has a place on the timeline at every
//! moment, so a test can tell where on the air any 10 ms of delivered audio came from (#702).

use std::time::Duration;

/// The pitch of each word, far enough apart to tell at 16 and 24 kHz. Each is a whole number of
/// cycles in the detector's 20 ms window, and a multiple of 200 Hz, so `comb` cancels every word.
const PITCHES: [f64; 8] = [400.0, 600.0, 800.0, 1000.0, 1200.0, 1400.0, 1600.0, 1800.0];
const WORD_LEVEL: f64 = 0.5;
/// The room (#702 f1): quiet tones between the words' pitches, near odd multiples of 100 Hz so
/// `comb` passes them, at frequencies that never line up, so no two stretches of air sound
/// alike. Each is (frequency, phase).
const ROOM: [(f64, f64); 9] = [
    (97.3, 0.4),
    (311.7, 2.9),
    (503.1, 1.3),
    (689.9, 5.1),
    (907.7, 0.9),
    (1093.1, 3.7),
    (1301.9, 2.2),
    (1489.3, 4.6),
    (1697.7, 1.7),
];
/// The room's peak, its tones' levels added up: as quiet as the steady tone it replaced.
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
/// A block is placed where its error is below this share of the air's own energy there.
const MATCH: f64 = 0.3;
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
        Clip { words, key_up_ms }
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

    /// The air at `t` seconds from key-down; before key-down, only the room.
    pub fn at(&self, t: f64) -> f32 {
        let tau = std::f64::consts::TAU;
        let level = ROOM_LEVEL / ROOM.len() as f64;
        let mut air: f64 = ROOM
            .iter()
            .map(|&(pitch, phase)| level * (tau * pitch * t + phase).sin())
            .sum();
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
        air as f32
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
/// from the air stays the same make a stretch; a stretch counts for the part of it that lies at
/// or before air already delivered. Lost air (a late start, zeros, a gap) counts nothing.
///
/// The comparison is made after a comb (`x[n] - x[n - rate / 200]`) on both sides, which cancels
/// every word's steady tone whatever its phase or level, so the room alone, which differs at
/// every moment, places a block even in the middle of a word.
pub fn repeats(pcm: &[i16], rate: u32, clip: &Clip) -> Duration {
    let stretches = stretches(pcm, rate, clip);
    let mut furthest: Option<i64> = None;
    let mut late = 0i64;
    for (start, end) in stretches {
        if let Some(furthest) = furthest
            && start + SAME < furthest
        {
            late += (furthest - start).min(end - start);
        }
        furthest = Some(furthest.map_or(end, |f| f.max(end)));
    }
    Duration::from_micros((late * 1_000_000 / i64::from(rate)) as u64)
}

/// `x[n] - x[n - delay]` for every `n` from `delay`.
fn comb(pcm: &[i16], delay: usize) -> Vec<f64> {
    pcm.iter()
        .skip(delay)
        .zip(pcm)
        .map(|(&now, &before)| f64::from(now) - f64::from(before))
        .collect()
}

/// The delivered audio as stretches of air, `(start, end)` in samples from key-down, in the order
/// they were delivered. Each block that can be placed has an offset from the air; consecutive
/// placed blocks with the same offset are one stretch, which reaches back over the blocks that
/// could not be placed before it (where its join is), so a join is counted to the sample.
fn stretches(pcm: &[i16], rate: u32, clip: &Clip) -> Vec<(i64, i64)> {
    assert_eq!(
        rate % COMB_HZ,
        0,
        "the comb needs a whole number of samples"
    );
    let delay = (rate / COMB_HZ) as usize;
    let block = (rate * BLOCK_MS / 1000) as usize;
    // The air from `delay` samples before key-down, so the comb is whole from key-down, to well
    // past key-up, where a stop's last buffer may reach.
    let samples = (u64::from(clip.key_up_ms) + 300) * u64::from(rate) / 1000;
    let reference: Vec<i16> = (0..delay as u64 + samples)
        .map(|n| to_i16(clip.at((n as f64 - delay as f64) / f64::from(rate))))
        .collect();
    let air = comb(&reference, delay);
    // Energy of the air's comb up to each sample, for a block's energy at any place.
    let mut energy = vec![0.0f64; air.len() + 1];
    for (i, &x) in air.iter().enumerate() {
        energy[i + 1] = energy[i] + x * x;
    }
    let error = |got: &[f64], at: usize| -> Option<f64> {
        let allowed = MATCH * (energy[at + block] - energy[at]);
        let mut sum = 0.0;
        for (g, a) in got.iter().zip(&air[at..at + block]) {
            sum += (g - a) * (g - a);
            if sum > allowed {
                return None;
            }
        }
        Some(sum / allowed)
    };
    let delivered = comb(pcm, delay);
    let mut out: Vec<(i64, i64)> = Vec::new();
    // The current stretch: its offset (air less delivered, in samples) and where it began and
    // ended in the delivered audio.
    let mut current: Option<(i64, usize, usize)> = None;
    // Where the last stretch ended in the delivered audio, for the next one to reach back to.
    let mut last_end = 0usize;
    let mut start = 0;
    while start + block <= delivered.len() {
        let got = &delivered[start..start + block];
        // The samples behind this block's comb; a block with zeros on either side is lost air.
        let raw = &pcm[start..start + delay + block];
        let lost = raw[..block].iter().all(|&s| s == 0) || raw[delay..].iter().all(|&s| s == 0);
        let near = current.map(|(offset, _, _)| start as i64 + offset);
        // The best place among `places`: the one with the least error, if any is close enough.
        let best_of = |places: &mut dyn Iterator<Item = usize>| {
            places
                .filter(|&at| at + block <= air.len())
                .filter_map(|at| Some((error(got, at)?, at)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let best = if lost {
            None
        } else {
            near.and_then(|near| {
                best_of(&mut (near - SAME..=near + SAME).filter_map(|at| usize::try_from(at).ok()))
            })
            .or_else(|| best_of(&mut (0..air.len())))
        };
        if let Some((_, at)) = best {
            let offset = at as i64 - start as i64;
            match current {
                Some((o, _, ref mut end)) if (offset - o).abs() <= SAME => *end = start + block,
                _ => {
                    if let Some((o, from, end)) = current.take() {
                        out.push((from as i64 + o, end as i64 + o));
                        last_end = end;
                    }
                    let from = if out.is_empty() { start } else { last_end };
                    current = Some((offset, from, start + block));
                }
            }
        }
        start += block;
    }
    if let Some((o, from, end)) = current {
        out.push((from as i64 + o, end as i64 + o));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// #702 f1: quiet air (the room alone, before word 1) delivered twice is a repeat. With a
    /// steady room tone it looked the same at every moment and passed.
    #[test]
    fn quiet_air_twice_is_a_repeat() {
        let clip = Clip::name_first();
        let twice = joined(&clip, &[(0, 70), (10, 1600)]);
        let ms = repeated_ms(&twice, &clip);
        assert!(ms.abs_diff(60) <= 1, "{ms}");
    }

    /// #702 f1: 10 ms inside a word delivered twice is a repeat. Counting a word's heard length
    /// allowed 20 ms per word and missed it.
    #[test]
    fn air_inside_a_word_twice_is_a_repeat() {
        let clip = Clip::name_first();
        let twice = joined(&clip, &[(0, 250), (240, 1600)]);
        let ms = repeated_ms(&twice, &clip);
        assert!(ms.abs_diff(10) <= 1, "{ms}");
    }

    /// #702 f1: two stretches swapped. The one that comes late is out of order, for its length;
    /// nothing is heard twice, so counting words saw nothing.
    #[test]
    fn air_out_of_order_is_a_repeat() {
        let clip = Clip::name_first();
        let swapped = joined(&clip, &[(0, 300), (400, 700), (300, 400), (700, 1600)]);
        let ms = repeated_ms(&swapped, &clip);
        assert!(ms.abs_diff(100) <= 1, "{ms}");
    }

    /// #702 f1: air that is lost is not a repeat: a late start, a start in zeros, a gap.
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
