//! The door that every answer goes through and that Forget closes (spec 12, `forget.md`, R-130): while
//! Forget looks and erases, no answer reads a chat, saves, sends or shows anything.
//!
//! Whoever starts an answer goes in once, before it reads the chat, and hands [`In`] on. Nothing below
//! asks again: with Forget waiting, a second time in the same answer would wait for itself.

use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::Duration;

use hyperme_platform::forgetting::Stop;
use tokio::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

/// The longest that Forget waits for the answers to end. One that is stopped ends at its next step.
pub const LONGEST: Duration = Duration::from_secs(5);

/// How often those that are in are stopped again: one may have come in just before it closed.
const AGAIN: Duration = Duration::from_millis(10);

pub static DOOR: Door = Door::new();

pub struct Door {
    all: RwLock<()>,
    closed: AtomicU64,
}

/// An answer is in, until this goes.
pub type In = RwLockReadGuard<'static, ()>;

/// No answer is in and none comes in, until this goes, however that is.
pub struct Closed {
    door: &'static Door,
    _all: RwLockWriteGuard<'static, ()>,
}

impl Drop for Closed {
    fn drop(&mut self) {
        // Before the door opens, which is when the fields go.
        self.door.closed.fetch_add(1, SeqCst);
    }
}

impl Door {
    pub const fn new() -> Self {
        Self {
            all: RwLock::const_new(()),
            closed: AtomicU64::new(0),
        }
    }

    /// Goes in, once Forget has ended.
    pub async fn enter(&'static self) -> In {
        self.all.read().await
    }

    /// Goes in now or not at all, for what is spoken: the next dictation would wait with it.
    pub fn try_enter(&'static self) -> Result<In, String> {
        self.all.try_read().map_err(|_| Stop::Changing.to_string())
    }

    /// Stops those that are in until none is, for as long as `longest`. `None`: one did not end.
    pub async fn close(&'static self, stop: impl Fn(), longest: Duration) -> Option<Closed> {
        stop();
        let mut all = std::pin::pin!(self.all.write());
        let alone = async {
            loop {
                tokio::select! {
                    biased;
                    all = &mut all => return all,
                    () = tokio::time::sleep(AGAIN) => stop(),
                }
            }
        };
        let all = tokio::time::timeout(longest, alone).await.ok()?;
        Some(Closed {
            door: self,
            _all: all,
        })
    }

    /// [`Self::close`], from a thread that may wait, as `knowledge_page::away`'s: on an async one it panics.
    pub fn close_here(&'static self, stop: impl Fn(), longest: Duration) -> Option<Closed> {
        tauri::async_runtime::block_on(self.close(stop, longest))
    }

    /// How often it was closed and opened again: with another number, what was read from a chat before
    /// may be gone.
    pub fn times_closed(&self) -> u64 {
        self.closed.load(SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use std::pin::{Pin, pin};
    use std::sync::atomic::{AtomicBool, AtomicU32};
    use std::task::{Context, Poll, Waker};

    use tokio::sync::Notify;

    use super::*;

    fn once<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
        future.poll(&mut Context::from_waker(Waker::noop()))
    }

    /// Spec 12 AC-97 (R-130): while it is closed no answer begins: a typed one waits, and a spoken one is
    /// told at once.
    #[tokio::test(start_paused = true)]
    async fn none_begins_until_it_opens() {
        static DOOR: Door = Door::new();
        let closed = DOOR.close(|| (), LONGEST).await.unwrap();
        let mut waits = pin!(DOOR.enter());
        assert!(once(waits.as_mut()).is_pending());
        assert_eq!(
            DOOR.try_enter().err().as_deref(),
            Some("Your knowledge is changing right now. Try again in a moment.")
        );
        assert_eq!(DOOR.times_closed(), 0);
        drop(closed);
        assert!(once(waits.as_mut()).is_ready());
        assert_eq!(DOOR.times_closed(), 1);
        assert!(DOOR.try_enter().is_ok());
    }

    /// Spec 12 AC-97 (R-130): it is closed only when those that were in have ended, and one that did not
    /// hear the first stop hears a later one.
    #[tokio::test(start_paused = true)]
    async fn those_that_are_in_end_first() {
        static DOOR: Door = Door::new();
        let (stops, saved, heard) = (AtomicU32::new(0), AtomicBool::new(false), Notify::new());
        let within = DOOR.enter().await;
        let stop = || {
            if stops.fetch_add(1, SeqCst) == 2 {
                heard.notify_one();
            }
        };
        let forget = async {
            let closed = DOOR.close(stop, LONGEST).await;
            (closed.is_some(), saved.load(SeqCst))
        };
        let answer = async {
            // Never told, it fails below and does not hang.
            let _ = tokio::time::timeout(LONGEST * 2, heard.notified()).await;
            saved.store(true, SeqCst);
            drop(within);
        };
        let (ended, ()) = tokio::join!(forget, answer);
        assert_eq!(ended, (true, true));
    }

    /// Spec 12 AC-97 (R-130): with one that never ends it gives up, and Chat is not left closed.
    #[tokio::test(start_paused = true)]
    async fn one_that_never_ends() {
        static DOOR: Door = Door::new();
        let _within = DOOR.enter().await;
        let since = tokio::time::Instant::now();
        let gives_up = DOOR.close(|| (), LONGEST);
        let gave_up = tokio::time::timeout(LONGEST * 3, gives_up).await;
        assert!(gave_up.expect("it waits for ever").is_none());
        assert!(since.elapsed() < LONGEST * 2);
        assert!(DOOR.try_enter().is_ok());
        assert_eq!(DOOR.times_closed(), 0);
    }

    /// Spec 12 AC-97 (R-130): a Forget that fails in the middle opens it too.
    #[tokio::test(start_paused = true)]
    async fn it_opens_after_a_panic() {
        static DOOR: Door = Door::new();
        let closed = DOOR.close(|| (), LONGEST).await.unwrap();
        let fails = std::panic::AssertUnwindSafe(move || {
            let _closed = closed;
            panic!("in the middle");
        });
        assert!(std::panic::catch_unwind(fails).is_err());
        assert!(DOOR.try_enter().is_ok());
    }

    /// Spec 12 AC-97 (R-130): each way to an answer goes in once. Neither it nor what every answer runs calls
    /// one that goes in, or that leads to one: with Forget waiting it would wait for itself. A new function
    /// between the two has to be added here.
    #[test]
    fn nobody_goes_in_twice() {
        let files = [
            include_str!("chats.rs"),
            include_str!("mail_summary.rs"),
            include_str!("ask_box.rs"),
            include_str!("agent.rs"),
            include_str!("mail_draft.rs"),
            include_str!("voice_commands.rs"),
            include_str!("runtime.rs"),
        ];
        // Each function that goes in, with what it does from there on.
        let mut ways: Vec<(&str, &str)> = Vec::new();
        // And what every answer runs when it is in.
        let inside = [
            "answer_any",
            "ask_in_page",
            "stream_into_card",
            "run_turn",
            "answer",
            "show_change",
        ];
        let mut runs: Vec<(&str, &str)> = Vec::new();
        for file in files {
            let file = file.split("\n#[cfg(test)]\nmod tests").next().unwrap();
            for name in inside {
                for (at, _) in file.match_indices(&format!("fn {name}")) {
                    let after = &file[at + 3 + name.len()..];
                    if after.starts_with(['(', '<']) {
                        let line = file[..at].rfind('\n').unwrap() + 1;
                        let indent = file[line..].len() - file[line..].trim_start().len();
                        let end = format!("\n{}}}\n", " ".repeat(indent));
                        runs.push((name, &after[..after.find(&end).unwrap()]));
                    }
                }
            }
            for (at, _) in file
                .match_indices("DOOR.enter()")
                .chain(file.match_indices("DOOR.try_enter()"))
            {
                let start = file[..at].rfind("fn ").unwrap();
                let name = file[start + 3..].split(['(', '<']).next().unwrap();
                let line = file[..start].rfind('\n').unwrap() + 1;
                let indent = file[line..].len() - file[line..].trim_start().len();
                let end = format!("\n{}}}\n", " ".repeat(indent));
                let rest = &file[at..];
                ways.push((name, &rest[..rest.find(&end).unwrap()]));
            }
        }
        let mut names: Vec<_> = ways.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "after_forget",
                "answer_day",
                "answer_retry",
                "ask",
                "ask_from_voice",
                "ask_in_thread",
                "chat_regenerate",
                "regenerate_answer",
                "summary_into_card",
                "summary_into_page",
                "work_it_out",
            ]
        );
        // What is spoken never waits: the next dictation would wait with it.
        for (way, then) in &ways {
            let waits = then.starts_with("DOOR.enter()");
            assert_eq!(waits, *way != "ask_from_voice", "{way}");
        }
        for name in inside {
            assert!(runs.iter().any(|(run, _)| *run == name), "{name}");
        }
        names.extend([
            "ask_typed",
            "ask_typed_new",
            "summarize",
            "summarize_in_page",
        ]);
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
        for (way, then) in ways.iter().chain(&runs) {
            for name in &names {
                let calls = then.match_indices(&format!("{name}(")).any(|(at, _)| {
                    let hands_on = then[at..].split(')').next().unwrap().contains("door");
                    // `Threads::ask` keeps a question, and the loop of the agent's answer, in the core, has the
                    // name of a way in.
                    let its_loop = (*way, *name) == ("answer", "work_it_out");
                    let another = then[..at].ends_with(word)
                        || then[..at].ends_with("Threads::")
                        || its_loop && !then[..at].ends_with("chats::");
                    !another && !hands_on
                });
                assert!(!calls, "{way} calls {name} when it is in");
            }
        }
        // And the old answer is taken back before it goes out.
        for name in ["chat_regenerate", "regenerate_answer"] {
            let (_, then) = ways.iter().find(|(way, _)| *way == name).unwrap();
            assert!(then.contains("regenerated("), "{name}");
            // Which is read, or read again, once it is in.
            let reads = ["h.turns(view.thread)", "still_last(pressed, last()?)"];
            assert!(reads.iter().any(|reads| then.contains(reads)), "{name}");
        }
    }

    /// Spec 12 AC-97 (R-130): a Regenerate is in until the old answer is taken back. Both need the app, so this
    /// reads their source: in a function's own body, what `let door = &…` holds has no name to let go of it
    /// by, and goes when the function ends.
    #[test]
    fn a_regenerate_is_in_until_the_old_answer_goes() {
        let chats = include_str!("chats.rs");
        for name in ["chat_regenerate", "regenerate_answer"] {
            let start = chats.find(&format!("async fn {name}(")).unwrap();
            let body = &chats[start..][..chats[start..].find("\n}\n").unwrap()];
            let (_, then) = body
                .split_once("\n    let door = &DOOR.enter().await;\n")
                .unwrap_or_else(|| panic!("{name} can let go before its end"));
            assert!(then.contains("\n    regenerated(&app, last.id, "), "{name}");
        }
    }
}
