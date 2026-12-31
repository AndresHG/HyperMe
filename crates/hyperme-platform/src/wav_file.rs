//! A sound file written while it is recorded: mono PCM16 in a WAV, at the rate the caller says.
//! Dictation's history uses it, and the two sides of a meeting (specs/1293-meetings, section 6.4).
//!
//! Each piece reaches the system at once, so a crash of HyperMe loses at most the piece being
//! written. The sizes in the header are written by [`close`], which is also the repair of a file
//! that a crash left open: until then the sound runs to the end of the file, whatever the header
//! says.

use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

pub(crate) const HEADER_BYTES: u64 = 44;

/// A WAV header for `data_bytes` of mono PCM16.
pub(crate) fn header(rate: u32, data_bytes: u32) -> [u8; HEADER_BYTES as usize] {
    let mut h = [0u8; HEADER_BYTES as usize];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data_bytes).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
    h[24..28].copy_from_slice(&rate.to_le_bytes());
    h[28..32].copy_from_slice(&(rate * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    h
}

/// Starts the file at `path`, with a header that holds no sizes yet.
pub(crate) fn create(path: &Path, rate: u32) -> io::Result<File> {
    let mut file = File::create(path)?;
    file.write_all(&header(rate, 0))?;
    Ok(file)
}

/// Adds `pcm`. Unbuffered: it reaches the system before this returns. After an error the file may
/// end in half a sample, and what is added next would be noise.
pub(crate) fn append(file: &mut File, pcm: &[i16]) -> io::Result<()> {
    let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
    file.write_all(&bytes)
}

/// Opens a file made before, to [`close`] it. The caller decides what a file that is there and
/// cannot be opened means: it is not the same as no sound.
pub(crate) fn reopen(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).write(true).open(path)
}

/// Writes the sizes, whether the file ended well or a crash cut it, and answers with its length
/// before that.
pub(crate) fn close(file: &mut File, rate: u32) -> io::Result<u64> {
    let len = file.metadata()?.len();
    let data = u32::try_from(len.saturating_sub(HEADER_BYTES)).unwrap_or(u32::MAX);
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&header(rate, data))?;
    Ok(len)
}

/// The sound in the bytes of a file, closed or not. Half a sample at the end is left out.
pub(crate) fn samples(bytes: &[u8]) -> Vec<i16> {
    decode(bytes.get(HEADER_BYTES as usize..).unwrap_or_default())
}

fn decode(data: &[u8]) -> Vec<i16> {
    data.as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect()
}

/// Opens a file at its first sample, closed or not, to read it with [`next`]. One that is not a
/// sound at `rate`, or has less sound than its header says, is an error: part of it is gone.
/// `None` when there is no file, or it was cut before its header was whole.
pub(crate) fn open(path: &Path, rate: u32) -> io::Result<Option<File>> {
    let mut file = match File::open(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        file => file?,
    };
    let len = file.metadata()?.len();
    if len < HEADER_BYTES {
        return Ok(None);
    }
    let mut found = [0u8; HEADER_BYTES as usize];
    file.read_exact(&mut found)?;
    let ours = header(rate, 0);
    // All but the two sizes.
    if found[..4] != ours[..4] || found[8..40] != ours[8..40] {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    let says = u32::from_le_bytes([found[40], found[41], found[42], found[43]]);
    if len - HEADER_BYTES < u64::from(says) {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    Ok(Some(file))
}

/// The next `count` samples of a file that [`open`] opened: fewer at the end, and then none.
pub(crate) fn next(file: &mut File, count: usize) -> io::Result<Vec<i16>> {
    let mut bytes = Vec::with_capacity(count * 2);
    file.take(count as u64 * 2).read_to_end(&mut bytes)?;
    Ok(decode(&bytes))
}

/// The next `count` samples of a file that is still recorded, from the sample at `place` on: fewer at
/// its end, and none when it ends before that. By place, since the file may end in half a sample.
pub(crate) fn next_at(file: &mut File, place: u64, count: usize) -> io::Result<Vec<i16>> {
    file.seek(SeekFrom::Start(HEADER_BYTES + place * 2))?;
    next(file, count)
}

/// How many samples a file has now, whatever its header says.
pub(crate) fn length(file: &Metadata) -> u64 {
    file.len().saturating_sub(HEADER_BYTES) / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hyperme-wav-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn number(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    /// The file's part of AC-9: a meeting's side is kept at 16 kHz, and a crash at any byte leaves
    /// a file that closes with everything that had arrived.
    #[test]
    fn a_file_cut_anywhere_keeps_what_had_arrived() {
        let dir = temp_dir("cut");
        let path = dir.join("me.wav");
        let sound = [1, -2, 300, i16::MIN, i16::MAX, -6];
        let mut file = create(&path, 16_000).unwrap();
        append(&mut file, &sound[..4]).unwrap();
        append(&mut file, &sound[4..]).unwrap();
        drop(file);
        let whole = std::fs::read(&path).unwrap();
        assert_eq!(whole.len(), 44 + 12);

        for cut in 0..=whole.len() {
            std::fs::write(&path, &whole[..cut]).unwrap();
            let mut file = reopen(&path).unwrap();
            assert_eq!(close(&mut file, 16_000).unwrap(), cut as u64);
            let bytes = std::fs::read(&path).unwrap();
            let kept = cut.saturating_sub(44);
            assert_eq!(samples(&bytes), sound[..kept / 2], "cut at {cut}");
            assert_eq!(number(&bytes, 24), 16_000);
            assert_eq!(number(&bytes, 28), 32_000, "bytes a second");
            assert_eq!(number(&bytes, 40) as usize, kept);
            assert_eq!(number(&bytes, 4) as usize, bytes.len() - 8);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// AC-30 (6.2b): a file read while it is written, cut in the middle of a sample, goes on with the
    /// right samples, and one that got shorter gives nothing.
    #[test]
    fn a_file_that_grows_is_read_by_place() {
        let dir = temp_dir("grows");
        let path = dir.join("me.wav");
        let mut file = create(&path, 16_000).unwrap();
        append(&mut file, &[1, 2, 3]).unwrap();
        file.write_all(&4_i16.to_le_bytes()[..1]).unwrap();
        let mut read = open(&path, 16_000).unwrap().unwrap();
        assert_eq!(next_at(&mut read, 0, 2).unwrap(), [1, 2]);
        assert_eq!(next_at(&mut read, 2, 2).unwrap(), [3]);
        assert_eq!(length(&read.metadata().unwrap()), 3);
        file.write_all(&4_i16.to_le_bytes()[1..]).unwrap();
        append(&mut file, &[5]).unwrap();
        assert_eq!(next_at(&mut read, 3, 9).unwrap(), [4, 5]);
        file.set_len(HEADER_BYTES + 4).unwrap();
        assert!(next_at(&mut read, 5, 9).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
