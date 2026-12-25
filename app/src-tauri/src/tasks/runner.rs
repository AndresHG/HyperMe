//! The daily runner: rolls the day over, builds the morning card and runs the connectors' sync
//! jobs. Tested with a fake clock, a fake UI and a fake syncer on a temporary store.

use super::*;

/// The sync jobs that fill each part of the morning card, by job name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Feeds {
    /// Jobs that pull calendar events.
    pub events: Vec<String>,
    /// Jobs that pull mail.
    pub mail: Vec<String>,
    /// The mirror names of the mail pulls' Reply tasks (spec 381 R-7).
    pub mail_mirrors: Vec<String>,
    /// The mail pull's link to a thread, with `{id}` (spec 381 R-5).
    pub mail_link: Option<String>,
    /// The mail pull's done label (`SENT`): what marks the account's own addresses, for the
    /// account part of Reply's link (spec 381 R-5, R-17).
    pub mail_done: Option<String>,
    /// A mail pull is off because its list tool is switched Off (issue #745): the card says
    /// mail is not updating.
    pub mail_off: bool,
}

/// What the runner shows.
pub trait Ui: Send + Sync {
    /// Today changed: Home reloads it if open.
    fn refresh(&self);
    /// A put-off to-do is back in today's list (specs/1291-alerts, R-33): the lists show it where
    /// they are. Nobody looked, so nothing typed in Home and no alert goes.
    fn came_back(&self);
    /// The morning card, built now. `update` is true when a sync filled in a card already
    /// shown today (R-18); the view replaces it only if it is still on screen. `moments`: the
    /// to-dos' that wait; the card is the alert of those it shows (spec 1291 R-12).
    fn morning(&self, card: &MorningCard, update: bool, moments: Vec<String>);
    /// What the alert shows may have changed (spec 1291, section 5): it is worked out again.
    fn alerts(&self);
    /// A new day began (spec 1293, R-40): what is done once a day besides the to-dos.
    fn day_began(&self) {}
    /// Sync job `job` ended, done or failed: Calendar's ⌘R may start again (spec 232, R-17).
    fn sync_ended(&self, _job: &str) {}
}

/// Runs one connector's pulls for every account that has it.
pub trait Syncer: Send + Sync {
    /// Runs sync job `id` (`<connector>-<server>`) with only the tools in `allowlist`.
    fn sync(
        &self,
        id: &str,
        allowlist: &[String],
        now: UtcDateTime,
    ) -> impl Future<Output = Result<(), String>> + Send;
    /// Which sync jobs fill which part, from the connectors connected now.
    fn feeds(&self) -> Feeds;
}

/// Does each job's work (R-13, R-15 to R-18, R-21).
pub struct DailyRunner<C, Y, U> {
    pub store: Arc<SqliteTaskStore>,
    pub alerts: Arc<Alerts>,
    pub clock: C,
    pub rules: DayRules,
    /// Shared with the sync that runs beside the scheduler's loop.
    pub syncer: Arc<Y>,
    /// Held by the sync that runs until it truly ends: one stopped while it blocks its thread goes
    /// on, and the next waits for it.
    pub syncs: Arc<tokio::sync::Mutex<()>>,
    pub ui: U,
}

pub(super) fn ms(at: UtcDateTime) -> i64 {
    (at - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64
}

/// Today's date by the day start, and when it began (Unix ms), at `at`.
pub(crate) fn today_of(zone: &dyn Zone, rules: &DayRules, at: UtcDateTime) -> (Date, i64) {
    let offset = zone.offset_at(at);
    let local = at.to_offset(offset);
    let today = rules.day_of(PlainDateTime::new(local.date(), local.time()));
    let began = rules.starts_at(today).assume_offset(offset).to_utc();
    (today, ms(began))
}

/// When the day [`today_of`] counts at `at` ends: the next day's start, with the zone's offset a
/// day on (a change of clock in between moves it), as Unix ms. The quick panel reads To do again
/// then, so its header's date is today's (spec 1049 AC-7).
pub(crate) fn next_day_start(
    zone: &dyn Zone,
    rules: &DayRules,
    at: UtcDateTime,
) -> Result<i64, String> {
    let (today, _) = today_of(zone, rules, at);
    let next = today.next_day().ok_or("today is the last day")?;
    let offset = zone.offset_at(at + time::Duration::DAY);
    Ok(ms(rules.starts_at(next).assume_offset(offset).to_utc()))
}

/// Today as Home shows it, from the store at `now` (R-10, R-21).
pub(super) async fn load_today(
    store: &SqliteTaskStore,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
    now: UtcDateTime,
) -> Result<TodayView, String> {
    let (snapshot, at) = load_snapshot(store, zone, rules, now).await?;
    Ok(brief::today(&snapshot, &at))
}

/// What sits below the thin line (#531; specs/1291-alerts, R-30): the open to-dos put off or dated
/// after today, today counted from Day start.
pub(super) async fn load_later(
    store: &SqliteTaskStore,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
    now: UtcDateTime,
    labels: &RowLabels,
) -> Result<Vec<LineRow>, String> {
    let (today, _) = today_of(zone, rules, now);
    let open = store.open().await.map_err(|e| e.to_string())?;
    Ok(later_rows(
        &order_later(&open, today, ms(now), zone),
        today,
        now,
        zone,
        labels,
    ))
}

/// The snapshot Today is built from, and the moment it is built for.
pub(super) async fn load_snapshot(
    store: &SqliteTaskStore,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
    now: UtcDateTime,
) -> Result<(Vec<hyperme_core::tasks::Task>, Now), String> {
    let (today, day_began_ms) = today_of(zone, rules, now);
    let snapshot = store
        .snapshot(today, day_began_ms, ms(now))
        .await
        .map_err(|e| e.to_string())?;
    let at = Now {
        today,
        day_began_ms,
        now_ms: ms(now),
        rules: *rules,
        morning_shown_ms: store.morning_at(today).map_err(|e| e.to_string())?,
        today_seen_ms: store.seen_at(today).map_err(|e| e.to_string())?,
    };
    Ok((snapshot, at))
}

impl<C: Clock + Sync, Y: Syncer, U: Ui> DailyRunner<C, Y, U> {
    fn today(&self, at: UtcDateTime) -> (Date, i64) {
        today_of(&self.clock, &self.rules, at)
    }

    /// The morning card from the store and the caches, never the network (R-18). A part
    /// whose sync has not yet gone through shows "Updating…"; `synced` is a sync job that just
    /// did, before the scheduler saved it. `alerting`: the to-dos it lists first.
    async fn morning_card(
        &self,
        now: UtcDateTime,
        shown_ms: i64,
        synced: Option<&str>,
        alerting: Vec<TaskId>,
    ) -> Result<MorningCard, String> {
        let (today, day_began_ms) = self.today(now);
        let snapshot = self
            .store
            .snapshot(today, day_began_ms, ms(now))
            .await
            .map_err(|e| e.to_string())?;
        let jobs = self.store.jobs().await.map_err(|e| e.to_string())?;
        let feeds = self.syncer.feeds();
        let ready = |names: &[String]| {
            names.is_empty()
                || names.iter().any(|name| {
                    synced == Some(name.as_str())
                        || jobs
                            .iter()
                            .any(|j| &j.name == name && j.last_status == Some(JobStatus::Ok))
                })
        };
        let meetings = if ready(&feeds.events) {
            let zone = &self.clock;
            Part::Ready(
                sync::meetings_on(&*self.store, today, zone)?
                    .into_iter()
                    .map(|m| Meeting {
                        title: m.title,
                        start: m.start.to_offset(zone.offset_at(m.start)).time(),
                        end: m.end.to_offset(zone.offset_at(m.end)).time(),
                        account: Some(m.account),
                        link: m.url,
                    })
                    .collect(),
            )
        } else {
            Part::Pending
        };
        // Threads whose Reply to-do was closed leave the mail count and list (#697).
        let closed = if !feeds.mail.is_empty() && ready(&feeds.mail) {
            sync::closed_replies(&*self.store, &feeds.mail_mirrors, now).await?
        } else {
            Vec::new()
        };
        // No mail feed (no mail account): no count, even from threads kept earlier.
        let mail_to_answer = if feeds.mail.is_empty() {
            Part::Ready(0)
        } else if ready(&feeds.mail) {
            Part::Ready(sync::threads_to_answer(&*self.store, &closed, now)? as u32)
        } else {
            Part::Pending
        };
        // Spec 381 R-1, R-7, R-8: the mail part, only with a mail feed; newest first from the
        // cache, "Updating…" until the pull returns. No model call.
        let mail = if !feeds.mail.is_empty() {
            let waiting = if ready(&feeds.mail) {
                let zone = &self.clock;
                let mut addresses: std::collections::HashMap<String, Option<String>> =
                    std::collections::HashMap::new();
                Part::Ready(
                    sync::waiting(&*self.store, &closed, now)?
                        .into_iter()
                        .map(|m| {
                            let local = m.received_at.to_offset(zone.offset_at(m.received_at));
                            brief::MailLine {
                                link: feeds.mail_link.as_deref().and_then(|template| {
                                    // The thread's own account (R-5, #452), once known.
                                    let address =
                                        addresses.entry(m.account.clone()).or_insert_with(|| {
                                            hyperme_core::mail::account_address(
                                                &*self.store,
                                                &m.account,
                                                feeds.mail_done.as_deref(),
                                            )
                                        });
                                    hyperme_core::mail::thread_link(
                                        template,
                                        &m.id,
                                        address.as_deref(),
                                    )
                                }),
                                sender: m
                                    .sender
                                    .name
                                    .clone()
                                    .or_else(|| m.sender.address.clone())
                                    .unwrap_or_default(),
                                account: m.account,
                                thread: m.id,
                                subject: m.subject,
                                preview: m.snippet,
                                at: time::PrimitiveDateTime::new(local.date(), local.time()),
                            }
                        })
                        .collect(),
                )
            } else {
                Part::Pending
            };
            Some(brief::MailSource {
                waiting,
                mirrors: feeds.mail_mirrors.clone(),
            })
        } else {
            None
        };
        let yesterday = today
            .checked_sub(Duration::days(1))
            .map(|day| self.store.day_log(day))
            .transpose()
            .map_err(|e| e.to_string())?
            .filter(|log| *log != Default::default())
            .map(|log| DayCounts {
                captured: log.captured,
                done: log.done,
                moved: log.moved,
                dropped: log.dropped,
            });
        let now_view = Now {
            today,
            day_began_ms,
            now_ms: ms(now),
            rules: self.rules,
            morning_shown_ms: Some(shown_ms),
            today_seen_ms: self.store.seen_at(today).map_err(|e| e.to_string())?,
        };
        let sources = Sources {
            meetings,
            mail_to_answer,
            proposals: 0,
            yesterday,
            mail,
            mail_off: feeds.mail_off,
            alerting,
        };
        Ok(brief::morning(&snapshot, &now_view, &sources))
    }

    /// The morning card's content now, for "what's on today?" (spec 271, R-6; spec 92, R-20):
    /// from the store and the caches, never the network. Items after today's morning card stay
    /// marked new; nothing is marked shown.
    pub async fn day_card(&self) -> Result<MorningCard, String> {
        let now = self.clock.now();
        let (today, _) = self.today(now);
        let shown = self
            .store
            .morning_at(today)
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| ms(now));
        self.morning_card(now, shown, None, Vec::new()).await
    }

    /// The morning card with the to-dos whose moment waits first, shown (spec 1291 R-12).
    async fn show_morning(
        &self,
        now: UtcDateTime,
        shown_ms: i64,
        synced: Option<&str>,
        update: bool,
    ) -> Result<(), String> {
        use hyperme_core::alerts::task_of;
        let moments = self.alerts.waiting_todos(now);
        let alerting = moments.iter().filter_map(|key| task_of(key)).collect();
        let card = self.morning_card(now, shown_ms, synced, alerting).await?;
        self.ui.morning(&card, update, moments);
        Ok(())
    }
}

impl<C: Clock, Y, U: Ui> DailyRunner<C, Y, U> {
    /// A to-do that came back since the last plan is in today's list now, whatever became of its
    /// alert (specs/1291-alerts, R-33): also one whose time passed with the Mac asleep.
    fn read_lists_again(&self) {
        if self.alerts.came_back(self.clock.now()) {
            self.ui.came_back();
        }
    }
}

/// A sync's task, stopped when the scheduler no longer waits for it.
struct Beside(tauri::async_runtime::JoinHandle<Result<(), String>>);

impl Drop for Beside {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl<C: Clock + Sync, Y: Syncer + 'static, U: Ui> Runner for DailyRunner<C, Y, U> {
    async fn plan_alerts(&mut self) -> Vec<hyperme_core::scheduler::Nudge> {
        let nudges = self.alerts.plan(&self.clock);
        self.ui.alerts();
        self.read_lists_again();
        nudges
    }

    async fn run(&mut self, job: &Job) -> Result<(), String> {
        let now = self.clock.now();
        match &job.kind {
            JobKind::RollOver => {
                // First: a roll-over that fails must not hold it back.
                self.ui.day_began();
                let (today, _) = self.today(now);
                self.store
                    .roll_over(today)
                    .await
                    .map_err(|e| e.to_string())?;
                self.ui.refresh();
            }
            JobKind::Morning => {
                let (today, _) = self.today(now);
                self.store
                    .mark_morning(today, ms(now))
                    .map_err(|e| e.to_string())?;
                self.show_morning(now, ms(now), None, false).await?;
                self.ui.refresh();
            }
            JobKind::Nudge => {
                // The rows as they are now: it may have been answered, or its task done.
                self.alerts.plan(&self.clock);
                self.ui.alerts();
                self.read_lists_again();
            }
            // The evening card and prompt jobs are later slices; a sync goes through `sync`.
            JobKind::Evening | JobKind::Prompt | JobKind::Sync(_) => {}
        }
        Ok(())
    }

    fn sync(&self, job: &Job) -> SyncRun {
        let JobKind::Sync(id) = job.kind.clone() else {
            return Box::pin(std::future::ready(Ok(())));
        };
        let (syncer, allowlist) = (self.syncer.clone(), job.allowlist.clone());
        let syncs = self.syncs.clone();
        let now = self.clock.now();
        // A task of its own: reading the Keychain blocks its thread.
        let mut run = Beside(tauri::async_runtime::spawn(async move {
            let _one = syncs.lock().await;
            syncer.sync(&id, &allowlist, now).await
        }));
        Box::pin(async move {
            (&mut run.0)
                .await
                .unwrap_or_else(|_| Err("the sync stopped".to_owned()))
        })
    }

    async fn synced(&mut self, job: &Job, outcome: Result<(), String>) -> Result<(), String> {
        self.ui.sync_ended(&job.name);
        outcome?;
        let now = self.clock.now();
        let (today, _) = self.today(now);
        if let Some(shown) = self.store.morning_at(today).map_err(|e| e.to_string())? {
            self.show_morning(now, shown, Some(&job.name), true).await?;
        }
        self.ui.refresh();
        Ok(())
    }
}

// --- Nudges (slice 10, R-22, AC-10) -------------------------------------------------------
