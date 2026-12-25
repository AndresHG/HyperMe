//! A run that stays inside a provider's free plan (`--commands --free-plan`; specs/1291-alerts,
//! AC-26): its requests are spaced, a refusal for the limit is asked once more after a short
//! wait, and a second one ends the run. It never tries another model or provider.
//!
//! The numbers are for Groq's `gpt-oss-20b`. On 18 December 2026 the app's own free key had 100
//! requests a day and 8,000 tokens a minute (`docs/research/2026-12-18-command-stage-split.md`).
//! Groq's page (console.groq.com/docs/rate-limits, read 25 December 2026) gives the same two,
//! 10 requests a minute and 200,000 tokens a day, but calls them the Developer plan's base
//! limits. So the pace is a cautious one.

use std::future::Future;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use hyperme_core::traits::{Error, ErrorKind};
use tokio::time::{Instant, sleep, sleep_until, timeout};

/// Between two requests: 2.4 a minute, 6,000 tokens at 2,500 each.
pub const GAP: Duration = Duration::from_secs(25);
/// After a refusal: a limit by the minute is over by then.
pub const WAIT: Duration = Duration::from_secs(65);
/// Requests in one start: 175,000 tokens at 2,500 each, and 30 of the day's 100 requests are left
/// for the app, whose dictation may use the same account.
pub const MOST: u32 = 70;

/// No single request may hang the run.
const ONE_REQUEST: Duration = Duration::from_secs(60);

pub struct Allowance {
    gap: Duration,
    wait: Duration,
    most: u32,
    state: Mutex<State>,
}

struct State {
    next_at: Instant,
    sent: u32,
    answered: u32,
    over: Option<String>,
}

impl Allowance {
    /// The first request waits `gap` too, so there is time to stop a run started by mistake.
    pub fn new(gap: Duration, wait: Duration, most: u32) -> Self {
        Allowance {
            gap,
            wait,
            most,
            state: Mutex::new(State {
                next_at: Instant::now() + gap,
                sent: 0,
                answered: 0,
                over: None,
            }),
        }
    }

    /// Why nothing more is asked, once the allowance is used up.
    pub fn over(&self) -> Option<String> {
        self.state().over.clone()
    }

    /// The requests that got an answer.
    pub fn answered(&self) -> u32 {
        self.state().answered
    }

    /// Sends `request` in its turn, and its answer's time without the waits. While the wait the
    /// provider named (`retry-after`) is on, the app's client refuses the second try itself and
    /// sends nothing.
    pub async fn ask<T, F>(&self, request: impl Fn() -> F) -> (Result<T, Error>, u64)
    where
        F: Future<Output = Result<T, Error>>,
    {
        let mut waited = false;
        loop {
            if let Err(over) = self.turn().await {
                return (Err(over), 0);
            }
            let start = Instant::now();
            let answer = match timeout(ONE_REQUEST, request()).await {
                Ok(answer) => answer,
                Err(_) => Err(Error {
                    kind: ErrorKind::Network,
                    message: "the request timed out".to_owned(),
                }),
            };
            let ms = start.elapsed().as_millis() as u64;
            let limited = matches!(&answer, Err(error) if error.kind == ErrorKind::Limited);
            if !limited {
                if answer.is_ok() {
                    self.state().answered += 1;
                }
                return (answer, ms);
            }
            if waited {
                self.state().over = Some("the provider's limit is reached".to_owned());
                return (answer, ms);
            }
            waited = true;
            sleep(self.wait).await;
        }
    }

    /// Waits for the next request's turn, or says that there is none left.
    async fn turn(&self) -> Result<(), Error> {
        let at = {
            let mut state = self.state();
            if state.over.is_none() && state.sent >= self.most {
                state.over = Some(format!("this start's {} requests are used", self.most));
            }
            if let Some(over) = &state.over {
                return Err(Error {
                    kind: ErrorKind::Limited,
                    message: over.clone(),
                });
            }
            state.sent += 1;
            let at = state.next_at.max(Instant::now());
            state.next_at = at + self.gap;
            at
        };
        sleep_until(at).await;
        Ok(())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }
}
