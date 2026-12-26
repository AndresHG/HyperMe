//! How long the sound of a meeting is kept (specs/1293-meetings, R-40; issue 1356). Its text, its
//! notes and its to-dos have no limit.
//!
//! **The costly failure is deleting what cannot be had again**: a meeting that is being recorded,
//! or sound that nobody has read yet. So [`is_due`] wants a meeting that ended and whose text is
//! there, whatever the clock says, and [`MeetingStore::remove_sound`] looks again as it deletes.
//!
//! Known, and left so: a clock set wrongly ahead, or one that was far behind while the meeting was
//! recorded, makes the sound of a meeting that was read go early. Its text stays.

use serde::{Deserialize, Serialize};

use crate::meeting_store::{
    Had, Meeting, MeetingId, MeetingStore, Sound, Step, StepLine, StepState,
};
use crate::traits::Error;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// `[meetings] keep_sound`: when the sound of a meeting is deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum KeepSound {
    /// When its notes are ready. A meeting that gets no notes, or where no words were found in the
    /// sound of a side, keeps its sound for 30 days.
    #[serde(rename = "until-notes")]
    UntilNotes,
    #[serde(rename = "7-days")]
    SevenDays,
    #[default]
    #[serde(rename = "30-days")]
    ThirtyDays,
}

/// Whether the sound of this meeting is to be deleted at `now_ms`.
pub fn is_due(meeting: &Meeting, steps: &[StepLine], keep: KeepSound, now_ms: i64) -> bool {
    let state = |step: Step| steps.iter().find(|s| s.step == step).map(|s| s.state);
    let reading = state(Step::Read);
    // With no end it is being recorded, or a crash left it and somebody has to close it.
    let Some(ended_ms) = meeting.ended_ms else {
        return false;
    };
    // With no reading the sound is the only copy of what was said, also when reading it failed.
    if meeting.sound == Sound::Gone || meeting.reading.is_none() {
        return false;
    }
    // Being read again, or about to be.
    if matches!(
        reading,
        Some(StepState::Waiting | StepState::Running | StepState::CutOff)
    ) {
        return false;
    }
    // An empty reading ends the notes as empty too, but it may have been in the wrong language.
    // So may a side that had sound and gave no words: the page says that its sound is kept.
    let no_words = meeting.sides.iter().any(|s| s.had == Had::SoundNoWords);
    // Notes that were not mended are ready too: made again they need the text alone.
    let notes_ready = reading == Some(StepState::Done)
        && !no_words
        && matches!(
            state(Step::Notes),
            Some(StepState::Done | StepState::Empty | StepState::Unmended)
        );
    let days = match keep {
        KeepSound::UntilNotes if notes_ready => return true,
        KeepSound::SevenDays => 7,
        KeepSound::UntilNotes | KeepSound::ThirtyDays => 30,
    };
    // The clock may have gone back while it was recorded, and may be behind now.
    let from = ended_ms.max(meeting.start.started_ms);
    now_ms.saturating_sub(from) >= days * DAY_MS
}

/// How many meetings [`delete_old_sound`] would take the sound of at `now_ms` with this limit, for
/// Settings to say before a shorter one is saved. An error when it cannot tell of one of them.
pub fn sound_due(store: &impl MeetingStore, keep: KeepSound, now_ms: i64) -> Result<u32, Error> {
    let mut due = 0;
    for id in store.with_sound()? {
        if let Some(meeting) = store.meeting(&id)?
            && is_due(&meeting, &store.steps(&id)?, keep, now_ms)
        {
            due += 1;
        }
    }
    Ok(due)
}

/// Deletes the sound of every meeting that is due, and tries again with what could not be deleted
/// before. Answers with the meetings whose page may read otherwise now, those that failed among
/// them. One that fails does not stop the others. It deletes files, so not on a thread that draws
/// or records.
///
/// For whoever runs the app to call at launch, once a day, after the steps of a meeting, and when
/// the setting changes.
pub fn delete_old_sound(
    store: &impl MeetingStore,
    keep: KeepSound,
    now_ms: i64,
) -> Result<Vec<MeetingId>, Error> {
    // First, so that one that fails below is not tried twice at once.
    let mut changed = store.finish_deletions().unwrap_or_else(|e| {
        tracing::warn!("the sound left of meetings was not deleted: {:?}", e.kind);
        vec![]
    });
    for id in store.with_sound()? {
        match delete_if_due(store, &id, keep, now_ms) {
            Ok(true) => changed.push(id),
            Ok(false) => {}
            Err(e) => {
                tracing::warn!("the sound of a meeting was not deleted: {:?}", e.kind);
                changed.push(id);
            }
        }
    }
    Ok(changed)
}

fn delete_if_due(
    store: &impl MeetingStore,
    id: &MeetingId,
    keep: KeepSound,
    now_ms: i64,
) -> Result<bool, Error> {
    let Some(meeting) = store.meeting(id)? else {
        return Ok(false);
    };
    Ok(is_due(&meeting, &store.steps(id)?, keep, now_ms) && store.remove_sound(id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting_store::{MeetingCleanup, NewMeeting, ReadSide, StartedBy, TurnSide};
    use KeepSound::{SevenDays, ThirtyDays, UntilNotes};
    use StepState::{CutOff, Done, Empty, Failed, Running, Waiting};

    const START: i64 = 1_800_000_000_000;
    const END: i64 = START + 60 * 60 * 1000;

    /// A closed meeting with a reading.
    fn meeting() -> Meeting {
        Meeting {
            id: MeetingId("a".into()),
            start: NewMeeting {
                started_ms: START,
                utc_offset_min: 60,
                started_by: StartedBy::Hand,
                language: "es-ES".into(),
                cleanup: MeetingCleanup::Off,
                named: None,
            },
            ended_ms: Some(END),
            title: None,
            sound: Sound::Kept,
            reading: Some(1),
            sides: vec![],
            gaps: vec![],
            not_read: None,
            tried: vec![],
            tried_language: None,
        }
    }

    fn line(step: Step, state: StepState) -> StepLine {
        StepLine {
            step,
            state,
            service: String::new(),
            model: String::new(),
            from_older_words: false,
            left_out: 0,
            by_itself: true,
        }
    }

    /// 1356 AC-1, AC-2: each limit counts from the end of the meeting, and not before.
    #[test]
    fn each_limit_counts_from_the_end() {
        let steps = [line(Step::Read, Done)];
        for (keep, days) in [(SevenDays, 7), (ThirtyDays, 30)] {
            let at = END + days * DAY_MS;
            assert!(!is_due(&meeting(), &steps, keep, at - 1), "{keep:?}");
            assert!(is_due(&meeting(), &steps, keep, at), "{keep:?}");
        }
    }

    /// 1356 AC-2: when the notes are ready it goes at once; when they are not, it has 30 days.
    #[test]
    fn until_the_notes_are_ready() {
        for (read, notes, at_once) in [
            (Done, Some(Done), true),
            (Done, Some(Empty), true),
            // No words, maybe for the wrong language, also after a reading that had some.
            (Empty, Some(Empty), false),
            (Empty, Some(Done), false),
            (Done, Some(Waiting), false),
            (Done, Some(Running), false),
            (Done, Some(Failed), false),
            (Done, Some(StepState::Unmended), true),
            // They don't run by themselves, and nobody asked for them.
            (Done, None, false),
            // Notes of the reading before: this one can be tried again.
            (Failed, Some(Done), false),
        ] {
            let mut steps = vec![line(Step::Read, read)];
            steps.extend(notes.map(|state| line(Step::Notes, state)));
            let due = |at| is_due(&meeting(), &steps, UntilNotes, at);
            assert_eq!(due(END), at_once, "{read:?}, {notes:?}");
            assert!(due(END + 30 * DAY_MS), "{read:?}, {notes:?}");
        }
    }

    /// 1356 AC-2: the notes are ready, but a side had sound and no words: it has 30 days.
    #[test]
    fn a_side_without_words_keeps_its_sound() {
        let steps = [line(Step::Read, Done), line(Step::Notes, Done)];
        for (had, at_once) in [
            (Had::Words, true),
            (Had::Silence, true),
            (Had::NoFile, true),
            (Had::SoundNoWords, false),
        ] {
            let meeting = Meeting {
                sides: vec![
                    ReadSide {
                        side: TurnSide::Me,
                        had: Had::Words,
                    },
                    ReadSide {
                        side: TurnSide::Them,
                        had,
                    },
                ],
                ..meeting()
            };
            assert_eq!(
                is_due(&meeting, &steps, UntilNotes, END),
                at_once,
                "{had:?}"
            );
            assert!(is_due(&meeting, &steps, UntilNotes, END + 30 * DAY_MS));
        }
    }

    /// 1356 AC-3: no limit and no clock deletes a meeting that is being recorded, one that is being
    /// read, or sound that is the only copy.
    #[test]
    fn what_cannot_be_had_again_stays() {
        let recorded = Meeting {
            ended_ms: None,
            ..meeting()
        };
        let never_read = Meeting {
            reading: None,
            ..meeting()
        };
        let mut kept = vec![(recorded, Done)];
        kept.extend([Waiting, Running, CutOff, Failed].map(|state| (never_read.clone(), state)));
        kept.extend([Waiting, Running, CutOff].map(|state| (meeting(), state)));
        for (meeting, read) in kept {
            let steps = [line(Step::Read, read), line(Step::Notes, Done)];
            for keep in [UntilNotes, SevenDays, ThirtyDays] {
                assert!(
                    !is_due(&meeting, &steps, keep, i64::MAX),
                    "{meeting:?}, {read:?}, {keep:?}"
                );
            }
        }
    }

    /// 1356 AC-3: a clock that went back, now or during the meeting, makes nothing older.
    #[test]
    fn a_clock_that_goes_back_deletes_nothing() {
        let steps = [line(Step::Read, Done)];
        assert!(!is_due(&meeting(), &steps, SevenDays, 0));
        assert!(!is_due(&meeting(), &steps, SevenDays, i64::MIN));
        let went_back = Meeting {
            ended_ms: Some(0),
            ..meeting()
        };
        assert!(!is_due(&went_back, &steps, SevenDays, END));
    }
}
