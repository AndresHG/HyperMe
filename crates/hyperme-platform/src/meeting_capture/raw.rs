//! The call's sound just as macOS gave it, for one measuring run of the rig (#1630): the files of a
//! meeting have 16 bits, where a tiny value and a zero are the same. Only with the `rig` feature and
//! [`WHERE`], and only for the call's side: never the microphone.
//!
//! One file for each stream, `<number>.raw`, written by a thread of its own, so the keeper only copies
//! and sends. It is a row of blocks, little endian (rig/live/raw-gaps.py reads it): `HRAW`, the rate
//! (u32), the stream (u64), when the block came in ns (u64), whether the system said so (u32), the
//! frames (u32), and that many f32. A file that is whole ends with `HEND` in the same form, with the
//! number of its blocks where they have their moment.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use hyperme_core::call_sense::At;

/// The folder to write to.
const WHERE: &str = "HYPERME_RIG_RAW_CALL";

/// A block: when it came, whether the system said so, and its samples.
type Block = (At, bool, Vec<f32>);

pub(super) struct Raw(Sender<Block>);

impl Raw {
    pub(super) fn asked_for(stream: u64, rate: u32) -> Option<Self> {
        Some(Self::to(std::env::var_os(WHERE)?.into(), stream, rate))
    }

    fn to(folder: PathBuf, stream: u64, rate: u32) -> Self {
        let (blocks, sent) = channel();
        super::spawn("raw call sound", move || {
            let path = folder.join(format!("{stream}.raw"));
            let written = File::create_new(path).and_then(|file| write(file, stream, rate, sent));
            if let Err(why) = written {
                tracing::warn!("rig: the raw sound of stream {stream} is not whole: {why}");
            }
        });
        Raw(blocks)
    }

    pub(super) fn keep(&self, came: At, timed: bool, samples: &[f32]) {
        // It fails only when the file does, which its thread has told.
        let _ = self.0.send((came, timed, samples.to_vec()));
    }
}

fn write(file: File, stream: u64, rate: u32, sent: Receiver<Block>) -> io::Result<()> {
    let mut file = BufWriter::new(file);
    let mut head = |kind: &[u8], at: u64, timed: bool, samples: &[f32]| {
        file.write_all(kind)?;
        file.write_all(&rate.to_le_bytes())?;
        file.write_all(&stream.to_le_bytes())?;
        file.write_all(&at.to_le_bytes())?;
        file.write_all(&u32::from(timed).to_le_bytes())?;
        file.write_all(&(samples.len() as u32).to_le_bytes())?;
        for sample in samples {
            file.write_all(&sample.to_bits().to_le_bytes())?;
        }
        io::Result::Ok(())
    };
    let mut blocks = 0;
    // Until the stream's `Ear` is gone.
    for (came, timed, samples) in sent {
        head(b"HRAW", came.as_nanos() as u64, timed, &samples)?;
        blocks += 1;
    }
    head(b"HEND", blocks, false, &[])?;
    file.flush()
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("hyperme-raw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The rig's reader, on a file that has its end.
    fn read(file: &Path) -> String {
        let reader = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rig/live/raw-gaps.py");
        let start = Instant::now();
        loop {
            let out = Command::new("python3")
                .args(["-I", reader, "--bits"])
                .arg(file)
                .output()
                .unwrap();
            if out.status.success() {
                return String::from_utf8(out.stdout).unwrap();
            }
            let why = String::from_utf8_lossy(&out.stderr);
            assert!(start.elapsed() < Duration::from_secs(20), "{why}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn line(stream: u64, came: u64, timed: u8, samples: &[f32]) -> String {
        let bits: Vec<String> = samples
            .iter()
            .map(|s| format!("{:08x}", s.to_bits()))
            .collect();
        format!(
            "{stream} 48000 {came} {timed} {} {}\n",
            samples.len(),
            bits.join(" ")
        )
    }

    /// #1630: what is written is read bit for bit, and each block with its moment.
    #[test]
    fn the_raw_sound_is_read_as_it_was_written() {
        let folder = folder("bits");
        let odd = [
            -0.0,
            0.0,
            1e-7,
            -1e-7,
            f32::from_bits(1),
            f32::from_bits(0x7fc0_1234),
            0.1,
        ];
        let raw = Raw::to(folder.clone(), 7, 48_000);
        raw.keep(At::from_nanos(9_876_543_210_123), true, &odd);
        raw.keep(At::from_nanos(9_876_553_876_789), false, &[1.0, -1.0]);
        drop(raw);
        let said = read(&folder.join("7.raw"));
        let first = line(7, 9_876_543_210_123, 1, &odd);
        assert_eq!(said, first + &line(7, 9_876_553_876_789, 0, &[1.0, -1.0]));
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// #1630: the call's streams are written, each in its file, and the microphone never. In a process of
    /// its own, since the folder comes by the environment.
    #[test]
    fn only_the_calls_side_is_written() {
        let folder = folder("sides");
        let own = "meeting_capture::tests::a_call_with_both_sides_for_the_raw_sound";
        let out = Command::new(std::env::current_exe().unwrap())
            .args([own, "--exact", "--ignored"])
            .env(WHERE, &folder)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
        let mut files: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        // The microphone was the first stream.
        assert_eq!(files, ["2.raw"]);
        let block = |at: u64, value| line(2, at * 1_000_000, 1, &[value; 480]);
        assert_eq!(
            read(&folder.join("2.raw")),
            block(10_010, 1e-7) + &block(10_020, 0.5)
        );
        std::fs::remove_dir_all(folder).unwrap();
    }
}
