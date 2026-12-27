//! The sound of a meeting on the disk (specs/1293-meetings, R-9, R-13, R-16, 6.4): one file for
//! each side in the meeting's folder, beside the store that deletes it. Portable code.
//!
//! A sample's place in its file is its time from the start of the meeting, in both files, so that a
//! moment can be cut out of them.
//!
//! **The costly failure is keeping what came after the call.** The held sound is in files of its
//! own, named so from their first byte, and it leaves the meeting's file before it is written
//! there: cut short at any point, the meeting's file never has it.

use std::fmt::Display;
use std::fs::File;
use std::io::{self, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hyperme_core::meeting::Side;
use hyperme_core::meeting_reader::RATE;
use hyperme_core::meeting_recorder::{MeetingFiles, NO_FRAMES, length_of, millis, samples_in};
use hyperme_core::meeting_steps::{MeetingReader, Steps, StepsHost};
use hyperme_core::meeting_store::{Gap, MeetingId, MeetingStore};
use hyperme_core::traits::{Error, ErrorKind};

use crate::wav_file::{self, HEADER_BYTES};

/// How far a sample may be from its place, 50 ms: clocks drift, and each correction is heard. A
/// cut takes this much more.
const SLACK: u64 = RATE as u64 / 20;
const HELD: &str = "held-";
/// In the folder of a meeting while it is being cut, or when that failed: the sample to cut from,
/// 8 bytes.
const CUT_FROM: &str = "cut-from";

fn failed(what: impl Display) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: format!("a meeting's sound: {what}"),
    }
}

fn file_name(side: Side) -> &'static str {
    match side {
        Side::Me => "me.wav",
        Side::Them => "them.wav",
        Side::Room => "room.wav",
    }
}

/// The file of one side of a meeting, under the folder given to the store.
pub fn sound_path(root: &Path, id: &MeetingId, side: Side) -> PathBuf {
    root.join(&id.0).join(file_name(side))
}

/// A file that is being written.
#[derive(Debug)]
struct Part {
    path: PathBuf,
    file: File,
    /// The place of its first sample in the meeting.
    start: u64,
    /// In samples.
    len: u64,
}

impl Part {
    fn create(path: PathBuf, start: u64) -> io::Result<Self> {
        let file = wav_file::create(&path, RATE)?;
        Ok(Part {
            path,
            file,
            start,
            len: 0,
        })
    }

    fn end(&self) -> u64 {
        self.start + self.len
    }

    /// Cuts it, or makes it longer with silence, to end at this place.
    fn end_at(&mut self, place: u64) -> io::Result<()> {
        let len = place.saturating_sub(self.start);
        self.file.set_len(HEADER_BYTES + len * 2)?;
        self.file.seek(SeekFrom::End(0))?;
        self.len = len;
        Ok(())
    }

    fn append(&mut self, pcm: &[i16]) -> io::Result<()> {
        wav_file::append(&mut self.file, pcm)?;
        self.len += pcm.len() as u64;
        Ok(())
    }

    /// Adds a piece whose first sample belongs at `place`.
    fn add(&mut self, place: u64, pcm: &[i16]) -> io::Result<()> {
        if pcm.is_empty() {
            return Ok(());
        }
        let mut twice = 0;
        if place > self.end() + SLACK {
            self.end_at(place)?;
        } else if place + SLACK < self.end() {
            twice = usize::try_from(self.end() - place).unwrap_or(usize::MAX);
        }
        self.append(pcm.get(twice..).unwrap_or_default())
    }

    /// Its sound from this place on.
    fn sound_from(&self, place: u64) -> io::Result<Vec<i16>> {
        let mut file = wav_file::reopen(&self.path)?;
        let skip = place.saturating_sub(self.start).min(self.len);
        file.seek(SeekFrom::Start(HEADER_BYTES + skip * 2))?;
        wav_file::next(&mut file, (self.len - skip) as usize)
    }
}

/// One side of the open meeting.
#[derive(Debug)]
struct Track {
    side: Side,
    kept: Part,
    held: Option<Part>,
}

impl Track {
    fn write(&mut self, place: u64, pcm: &[i16]) -> io::Result<()> {
        let Some(held) = &mut self.held else {
            return self.kept.add(place, pcm);
        };
        // A piece from before the hold may come after it.
        let before = held.start.saturating_sub(place).min(pcm.len() as u64);
        let (kept, late) = pcm.split_at(before as usize);
        self.kept.add(place, kept)?;
        held.add(place + before, late)
    }

    fn hold(&mut self, place: u64) -> io::Result<()> {
        let mut sound = self.kept.sound_from(place)?;
        if let Some(held) = &self.held {
            let more = held.sound_from(held.start)?;
            if !more.is_empty() {
                let gap = usize::try_from(held.start.saturating_sub(place)).unwrap_or(0);
                sound.resize(gap.max(sound.len()), 0);
                sound.extend(more);
            }
        }
        // Out of the meeting's file before it is anywhere else.
        if self.kept.end() > place {
            self.kept.end_at(place)?;
        }
        let path = self
            .kept
            .path
            .with_file_name(format!("{HELD}{}", file_name(self.side)));
        self.held.insert(Part::create(path, place)?).append(&sound)
    }

    fn join(&mut self) -> io::Result<()> {
        if let Some(held) = &self.held {
            let sound = held.sound_from(held.start)?;
            self.kept.add(held.start, &sound)?;
        }
        self.drop_held()
    }

    fn drop_held(&mut self) -> io::Result<()> {
        match self.held.take() {
            Some(held) => std::fs::remove_file(held.path),
            None => Ok(()),
        }
    }

    /// Also takes away the half of a piece that a full disk left.
    fn close(&mut self, cut: Option<u64>) -> io::Result<()> {
        let held = self.drop_held();
        let end = self.kept.end();
        let cut = self.kept.end_at(cut.map_or(end, |cut| cut.min(end)));
        let closed = wav_file::close(&mut self.kept.file, RATE).map(|_| ());
        held.and(cut).and(closed)
    }
}

/// The files of the meeting that is being recorded.
#[derive(Debug)]
pub struct SoundFiles {
    root: PathBuf,
    /// The folder of the open meeting.
    folder: PathBuf,
    tracks: Vec<Track>,
    /// Closing does nothing and fails.
    #[cfg(test)]
    cannot_close: bool,
}

impl SoundFiles {
    /// The files to record with, once the meetings that the last run left open are closed. **The
    /// only way to get them**: `close_left_open` would close a meeting that is being recorded
    /// too, so it has to be over before anybody can record.
    ///
    /// `root`: the folder given to the store. A meeting that cannot be closed waits for the next
    /// launch and does not keep the others from being recorded.
    pub fn after_the_last_run(root: PathBuf, store: &dyn MeetingStore) -> Result<Self, Error> {
        if let Err(e) = close_left_open(&root, store) {
            tracing::warn!("a meeting of the last run was not closed: {e}");
        }
        Self::new(root)
    }

    fn new(root: PathBuf) -> Result<Self, Error> {
        std::fs::create_dir_all(&root).map_err(failed)?;
        Ok(SoundFiles {
            folder: root.clone(),
            root,
            tracks: Vec::new(),
            #[cfg(test)]
            cannot_close: false,
        })
    }

    /// On every side, also after one that fails.
    fn each(&mut self, mut work: impl FnMut(&mut Track) -> io::Result<()>) -> Result<(), Error> {
        let mut done = Ok(());
        for track in &mut self.tracks {
            done = done.and(work(track));
        }
        done.map_err(failed)
    }
}

/// Writes a small file so that a crash leaves all of it or none.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let unfinished = path.with_extension("new");
    std::fs::write(&unfinished, bytes)?;
    std::fs::rename(unfinished, path)
}

/// The place to cut at for this moment, on the careful side.
fn cut_at(from: Duration) -> u64 {
    samples_in(from).saturating_sub(SLACK)
}

impl MeetingFiles for SoundFiles {
    fn free(&self) -> Option<u64> {
        free(&self.root)
    }

    fn begin(&mut self, id: &MeetingId, sides: &[Side]) -> Result<(), Error> {
        self.tracks.clear();
        if let Err(e) = delete_held(&self.root) {
            tracing::warn!("held sound of an earlier meeting is still there: {e}");
        }
        self.folder = self.root.join(&id.0);
        std::fs::create_dir_all(&self.folder).map_err(failed)?;
        for side in sides {
            let path = sound_path(&self.root, id, *side);
            self.tracks.push(Track {
                side: *side,
                kept: Part::create(path, 0).map_err(failed)?,
                held: None,
            });
        }
        Ok(())
    }

    fn write(&mut self, side: Side, from: Duration, pcm: &[i16]) -> Result<(), Error> {
        match self.tracks.iter_mut().find(|track| track.side == side) {
            Some(track) => track.write(samples_in(from), pcm).map_err(failed),
            None => Err(failed("no such side is recorded")),
        }
    }

    fn hold(&mut self, from: Duration) -> Result<(), Error> {
        self.each(|track| track.hold(cut_at(from)))
    }

    fn join_hold(&mut self) -> Result<(), Error> {
        self.each(Track::join)
    }

    fn close(&mut self, cut_from: Option<Duration>) -> Result<(), Error> {
        // Written first, so that a cut that fails or is cut short can still be made later.
        let cut_file = self.folder.join(CUT_FROM);
        if let Some(from) = cut_from
            && let Err(e) = write_whole(&cut_file, &samples_in(from).to_le_bytes())
        {
            tracing::warn!("where to cut a meeting was not written down: {e}");
        }
        #[cfg(test)]
        if self.cannot_close {
            self.tracks.clear();
            return Err(failed("the test says so"));
        }
        let done = self.each(|track| track.close(cut_from.map(cut_at)));
        self.tracks.clear();
        if done.is_ok() && cut_from.is_some() {
            let _ = std::fs::remove_file(cut_file);
        }
        done
    }
}

#[cfg(unix)]
fn free(path: &Path) -> Option<u64> {
    let disk = rustix::fs::statvfs(path).ok()?;
    Some(disk.f_bavail.saturating_mul(disk.f_frsize))
}

#[cfg(not(unix))]
fn free(_: &Path) -> Option<u64> {
    None
}

/// Deletes every held file under `root` but those of the open meeting, which has none yet. Tries
/// all, also after one that fails.
fn delete_held(root: &Path) -> io::Result<()> {
    let mut done = Ok(());
    for folder in std::fs::read_dir(root)? {
        let folder = folder?.path();
        if !folder.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(folder)? {
            let file = file?;
            if file.file_name().to_string_lossy().starts_with(HELD) {
                done = done.and(std::fs::remove_file(file.path()));
            }
        }
    }
    done
}

/// What is done at launch, in this order: the meetings that the last run left open are closed, and
/// only then `record` gets the files; the steps left are run; and `delete` takes the sound that is
/// due, also that of the notes just made. `root` is the folder given to the store.
///
/// It works on files and waits for a language model: not for a thread that draws or records.
pub async fn launch<S: MeetingStore, R: MeetingReader, H: StepsHost>(
    root: &Path,
    store: &S,
    steps: &Steps<S, R, H>,
    record: impl FnOnce(SoundFiles),
    delete: impl FnOnce(),
) {
    match SoundFiles::after_the_last_run(root.to_owned(), store) {
        Ok(files) => record(files),
        Err(e) => tracing::warn!("no meeting can be recorded: {e}"),
    }
    if let Err(e) = steps.left().await {
        tracing::warn!("the steps left of the meetings were not run: {:?}", e.kind);
    }
    delete();
}

/// Once, at launch, before anything is recorded or the steps left are run: deletes every held file
/// that was left, and closes the meetings with no end, at the end the rules gave or else at their
/// last sound (R-13, R-16). Tries every meeting, also after one that fails.
fn close_left_open(root: &Path, store: &dyn MeetingStore) -> Result<(), Error> {
    let mut done = match delete_held(root) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(failed(e)),
        _ => Ok(()),
    };
    for id in store.left_open()? {
        done = done.and(close_one(root, &id, store));
    }
    done
}

/// One that cannot be cut keeps no end, so that nobody reads it, and is tried again at the next
/// launch. Of its gaps only a side that ends well before the meeting can still be told: the others
/// are silence in the file.
fn close_one(root: &Path, id: &MeetingId, store: &dyn MeetingStore) -> Result<(), Error> {
    let Some(meeting) = store.meeting(id)? else {
        return Ok(());
    };
    let cut_file = root.join(&id.0).join(CUT_FROM);
    let cut_from = match std::fs::read(&cut_file) {
        Ok(bytes) => {
            let bytes: [u8; 8] = bytes.try_into().map_err(|_| failed("no end to cut at"))?;
            Some(u64::from_le_bytes(bytes))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(failed(e)),
    };
    let mut lengths = vec![];
    for side in [Side::Me, Side::Them, Side::Room] {
        let len = match close_side(&sound_path(root, id, side), cut_from) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
            len => len.map_err(failed)?,
        };
        lengths.push((side, length_of(len)));
    }
    let longest = lengths.iter().map(|(_, length)| *length).max();
    let end = cut_from.map(length_of).or(longest).unwrap_or_default();
    let sides = meeting.start.started_by.sides();
    let gaps: Vec<Gap> = lengths
        .into_iter()
        .filter(|(side, length)| sides.contains(side) && *length + NO_FRAMES < end)
        .map(|(side, length)| Gap {
            side,
            from_ms: millis(length),
            to_ms: millis(end),
        })
        .collect();
    store.end(id, meeting.start.started_ms + millis(end), &gaps)?;
    match cut_from {
        Some(_) => std::fs::remove_file(cut_file).map_err(failed),
        None => Ok(()),
    }
}

/// Answers with its length in samples.
fn close_side(path: &Path, cut_from: Option<u64>) -> io::Result<u64> {
    let mut file = wav_file::reopen(path)?;
    if let Some(from) = cut_from {
        let end = HEADER_BYTES + from.saturating_sub(SLACK) * 2;
        if file.metadata()?.len() > end {
            file.set_len(end)?;
        }
    }
    let bytes = wav_file::close(&mut file, RATE)?;
    Ok(bytes.saturating_sub(HEADER_BYTES) / 2)
}

#[cfg(test)]
mod tests;
