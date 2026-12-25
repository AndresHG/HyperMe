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
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hyperme_core::meeting::Side;
use hyperme_core::meeting_recorder::{MeetingFiles, RATE, length_of, samples_in};
use hyperme_core::meeting_store::{MeetingId, MeetingStore};
use hyperme_core::traits::{Error, ErrorKind};

use crate::wav_file::{self, HEADER_BYTES};

/// How far a sample may be from its place, 50 ms: clocks drift, and each correction is heard. A
/// cut takes this much more.
const SLACK: u64 = RATE as u64 / 20;
const HELD: &str = "held-";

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
        let mut bytes = vec![0; HEADER_BYTES as usize];
        file.read_to_end(&mut bytes)?;
        Ok(wav_file::samples(&bytes))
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
    tracks: Vec<Track>,
}

impl SoundFiles {
    /// `root`: the folder given to the store.
    pub fn new(root: PathBuf) -> Result<Self, Error> {
        std::fs::create_dir_all(&root).map_err(failed)?;
        Ok(SoundFiles {
            root,
            tracks: Vec::new(),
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

/// The place to cut at for this moment, on the careful side.
fn cut_at(from: Duration) -> u64 {
    samples_in(from).saturating_sub(SLACK)
}

impl MeetingFiles for SoundFiles {
    fn free(&self) -> Option<u64> {
        free(&self.root)
    }

    fn begin(&mut self, id: &MeetingId, sides: &[Side]) -> Result<(), Error> {
        std::fs::create_dir_all(self.root.join(&id.0)).map_err(failed)?;
        self.tracks.clear();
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
        let done = self.each(|track| track.close(cut_from.map(cut_at)));
        self.tracks.clear();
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

/// Once, at launch, before anything is recorded or the steps left are run: deletes every held file
/// that a crash left, and closes the meetings it cut, at their last sound (R-13, R-16). Tries every
/// folder, also after one that fails.
pub fn close_left_open(root: &Path, store: &dyn MeetingStore) -> Result<(), Error> {
    let folders = match std::fs::read_dir(root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        folders => folders.map_err(failed)?,
    };
    let mut done = Ok(());
    for folder in folders {
        let folder = folder.map_err(failed)?.path();
        if folder.is_dir() {
            done = done.and(close_folder(&folder, store));
        }
    }
    done
}

fn close_folder(folder: &Path, store: &dyn MeetingStore) -> Result<(), Error> {
    let name = |path: &Path| path.file_name()?.to_str().map(str::to_owned);
    let mut done = Ok(());
    let mut sides = Vec::new();
    for file in std::fs::read_dir(folder).map_err(failed)? {
        let path = file.map_err(failed)?.path();
        if name(&path).is_some_and(|name| name.starts_with(HELD)) {
            done = done.and(std::fs::remove_file(&path).map_err(failed));
        } else if path.extension().is_some_and(|e| e == "wav") {
            sides.push(path);
        }
    }
    let Some(id) = name(folder).map(MeetingId) else {
        return done;
    };
    let Some(meeting) = store.meeting(&id)?.filter(|m| m.ended_ms.is_none()) else {
        return done;
    };
    let mut longest = 0;
    for path in sides {
        let closed = wav_file::reopen(&path).and_then(|mut file| wav_file::close(&mut file, RATE));
        match closed {
            Ok(bytes) => longest = longest.max(bytes.saturating_sub(HEADER_BYTES) / 2),
            Err(e) => done = done.and(Err(failed(e))),
        }
    }
    let length = i64::try_from(length_of(longest).as_millis()).unwrap_or(0);
    done.and(store.end(&id, meeting.start.started_ms + length))
}

#[cfg(test)]
mod tests;
