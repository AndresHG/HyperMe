//! From microphone blocks to the speech provider's frames (design.md, "Audio"): mix to mono,
//! resample to the provider's rate, cut into 20 ms frames. Pure code; `hyperme-platform`
//! feeds it from the real microphone.

/// Frames are 20 ms long.
pub const FRAME_MS: u32 = 20;

/// Samples in one 20 ms frame at `rate`.
pub fn frame_samples(rate: u32) -> usize {
    (rate * FRAME_MS / 1000) as usize
}

/// The rate of every captured frame the engine gets.
pub const CAPTURE_RATE: u32 = 24_000;

/// The warning before the maximum length (#1233) is one pure tone at this frequency, so [`Notch`]
/// can take it out of the captured audio: a whole number of periods in a 20 ms frame, between the
/// second and third formants of most vowels.
pub const WARNING_HZ: u16 = 2_650;

/// How long the warning sounds.
pub const WARNING_LENGTH: std::time::Duration = std::time::Duration::from_millis(220);

/// How long a muted output is given back for the warning (#1233 AC-6): its length, plus a moment
/// for the player to start. A late output loses the end of the tone; nothing else gets in.
pub const WARNING_HEARD: std::time::Duration = std::time::Duration::from_millis(500);

/// How much captured audio is filtered from the moment the warning is asked for: its length, plus
/// the time the player and a Bluetooth output take to start.
pub const WARNING_LISTEN: std::time::Duration = std::time::Duration::from_millis(1_500);

/// Takes one frequency out of the captured audio and leaves the rest: two notches in a row, each a
/// two-pole filter (the "notch" of Robert Bristow-Johnson's Audio EQ Cookbook), about 100 Hz wide.
#[derive(Debug, Clone)]
pub struct Notch {
    /// b0 (= b2), b1 (= a1) and a2, over a0.
    b0: f64,
    b1: f64,
    a2: f64,
    /// Each notch's two delays.
    delays: [[f64; 2]; 2],
}

impl Notch {
    pub fn new(hz: f64, rate: u32) -> Self {
        const WIDTH_HZ: f64 = 100.0;
        let w = std::f64::consts::TAU * hz / f64::from(rate);
        let alpha = w.sin() * WIDTH_HZ / (2.0 * hz);
        let a0 = 1.0 + alpha;
        Notch {
            b0: 1.0 / a0,
            b1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            delays: [[0.0; 2]; 2],
        }
    }

    /// Filters the next samples in place.
    pub fn run(&mut self, pcm: &mut [i16]) {
        for sample in pcm {
            let mut x = f64::from(*sample);
            for [d1, d2] in &mut self.delays {
                let y = self.b0 * x + *d1;
                *d1 = self.b1 * (x - y) + *d2;
                *d2 = self.b0 * x - self.a2 * y;
                x = y;
            }
            // A float to integer cast saturates.
            *sample = x.round() as i16;
        }
    }
}

/// Averages interleaved `channels` into one.
pub fn mix_to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks(channels)
        .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
        .collect()
}

/// Converts mono `f32` at the device rate to PCM16 at the provider's rate, block by block.
///
/// Ported from flowbench. It averages when the device rate is higher (a simple low-pass) and
/// interpolates linearly when it is lower: enough for speech, not a general-purpose resampler.
#[derive(Debug, Clone)]
pub struct Resampler {
    /// Input samples per output sample.
    step: f64,
    /// Position of the next output sample, in input samples from the start of `buf`.
    pos: f64,
    buf: Vec<f32>,
}

impl Resampler {
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        Resampler {
            step: f64::from(input_rate) / f64::from(output_rate),
            pos: 0.0,
            buf: Vec::new(),
        }
    }

    /// Adds input and appends every output sample it completes to `out`.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<i16>) {
        self.buf.extend_from_slice(input);
        loop {
            let start = self.pos.floor() as usize;
            let value = if self.step > 1.0 {
                let end = (self.pos + self.step).floor() as usize;
                if end > self.buf.len() {
                    break;
                }
                let window = &self.buf[start..end];
                window.iter().sum::<f32>() / window.len() as f32
            } else {
                if start + 1 >= self.buf.len() {
                    break;
                }
                let frac = (self.pos - start as f64) as f32;
                self.buf[start] * (1.0 - frac) + self.buf[start + 1] * frac
            };
            out.push((value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16);
            self.pos += self.step;
        }
        let consumed = (self.pos.floor() as usize).min(self.buf.len());
        self.buf.drain(..consumed);
        self.pos -= consumed as f64;
    }
}

/// Cuts a stream of samples into frames of a fixed length.
#[derive(Debug, Clone)]
pub struct Framer {
    len: usize,
    pending: Vec<i16>,
}

impl Framer {
    pub fn new(len: usize) -> Self {
        Framer {
            len,
            pending: Vec::with_capacity(len),
        }
    }

    /// Adds samples and calls `emit` with each full frame.
    pub fn push(&mut self, samples: &[i16], mut emit: impl FnMut(Vec<i16>)) {
        let mut rest = samples;
        while !rest.is_empty() {
            let take = (self.len - self.pending.len()).min(rest.len());
            self.pending.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            if self.pending.len() == self.len {
                emit(std::mem::replace(
                    &mut self.pending,
                    Vec::with_capacity(self.len),
                ));
            }
        }
    }

    /// Sends what is left as a shorter last frame, if anything is.
    pub fn flush(&mut self, mut emit: impl FnMut(Vec<i16>)) {
        if !self.pending.is_empty() {
            emit(std::mem::take(&mut self.pending));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half a second of a tone at `hz`, as `level(t)` shapes it, and the filter's output.
    fn filtered(hz: f64, level: impl Fn(f64) -> f64) -> (Vec<i16>, Vec<i16>) {
        let input: Vec<i16> = (0..CAPTURE_RATE / 2)
            .map(|n| {
                let t = f64::from(n) / f64::from(CAPTURE_RATE);
                (level(t) * (std::f64::consts::TAU * hz * t).sin()) as i16
            })
            .collect();
        let mut out = input.clone();
        let mut notch = Notch::new(f64::from(WARNING_HZ), CAPTURE_RATE);
        out.chunks_mut(480).for_each(|frame| notch.run(frame));
        (input, out)
    }

    fn energy(pcm: &[i16]) -> f64 {
        pcm.iter().map(|&s| f64::from(s).powi(2)).sum()
    }

    /// #1233 AC-5: the warning itself, with its soft start and end, comes out at least 30 dB
    /// quieter, whatever moment it reaches the microphone.
    #[test]
    fn the_notch_removes_the_warning() {
        let length = WARNING_LENGTH.as_secs_f64();
        let (tone, left) = filtered(f64::from(WARNING_HZ), |t| {
            let at = (t - 0.1) / length;
            if (0.0..1.0).contains(&at) {
                8000.0 * (std::f64::consts::PI * at).sin().powi(2)
            } else {
                0.0
            }
        });
        let db = 10.0 * (energy(&left) / energy(&tone)).log10();
        assert!(db < -30.0, "only {db:.1} dB");
    }

    /// #1233 AC-5: speech beside the tone passes: within 1 dB from 300 Hz to 8 kHz, but for
    /// 200 Hz either side of it.
    #[test]
    fn the_notch_leaves_speech_alone() {
        for hz in [300.0, 1_000.0, 2_000.0, 2_450.0, 2_850.0, 4_000.0, 8_000.0] {
            let (tone, left) = filtered(hz, |_| 8000.0);
            let db = 10.0 * (energy(&left) / energy(&tone)).log10();
            assert!(db.abs() < 1.0, "{hz} Hz changed by {db:.2} dB");
        }
    }
}
