//! An in-memory [`TaskStore`] for tests of the rules and, later, of the card builders and the
//! scheduler. It applies the same pure rules as the SQLite store will (slice 2).

use std::sync::Mutex;

use hyperme_core::tasks::{
    Finish, NewTask, RevertStep, Source, Status, Task, TaskError, TaskId, TaskStore, TaskUpdate,
    cycle, roll_over,
};
use time::Date;

#[derive(Debug, Default)]
pub struct MemoryTaskStore {
    tasks: Mutex<Vec<Task>>,
    /// The tasks their source closed (issues #749, #703), as the SQLite store's mark.
    by_source: Mutex<std::collections::HashSet<TaskId>>,
}

impl MemoryTaskStore {
    fn with<R>(&self, f: impl FnOnce(&mut Vec<Task>) -> R) -> R {
        f(&mut self.tasks.lock().unwrap())
    }

    /// Records who closed `id`: its source (`true`) or the user or nobody (`false`).
    fn mark(&self, id: TaskId, by_source: bool) {
        let mut set = self.by_source.lock().unwrap();
        if by_source {
            set.insert(id);
        } else {
            set.remove(&id);
        }
    }
}

fn find(tasks: &mut [Task], id: TaskId) -> Result<&mut Task, TaskError> {
    tasks
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or(TaskError::NotFound(id))
}

/// What identifies a mirrored item: source name, account and reference.
fn mirror_key(source: &Source) -> Option<(&str, Option<&str>, &str)> {
    match source {
        Source::HyperMe => None,
        Source::Mirror {
            name,
            account,
            reference,
            ..
        } => Some((name, account.as_deref(), reference)),
    }
}

impl TaskStore for MemoryTaskStore {
    async fn add(&self, new: NewTask) -> Result<TaskId, TaskError> {
        self.with(|tasks| {
            if let Some(&missing) = new
                .blocked_by
                .iter()
                .find(|b| !tasks.iter().any(|t| t.id == **b))
            {
                return Err(TaskError::NotFound(missing));
            }
            let id = tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
            let mut task = Task::new(id, &new.title, new.created_at, new.arrived_day);
            task.notes = new.notes;
            task.day = new.day;
            task.due = new.due;
            task.source = new.source;
            task.blocked_by = new.blocked_by;
            task.check_date = new.check_date;
            tasks.push(task);
            Ok(id)
        })
    }

    async fn update(&self, id: TaskId, change: TaskUpdate) -> Result<(), TaskError> {
        self.with(|tasks| {
            let task = find(tasks, id)?;
            if let Some(title) = change.title {
                task.title = title;
            }
            if let Some(notes) = change.notes {
                task.notes = notes;
            }
            if let Some(day) = change.day {
                task.day = day;
            }
            if let Some(due) = change.due {
                task.due = due;
            }
            Ok(())
        })
    }

    async fn finish(&self, id: TaskId, how: Finish, at_ms: i64) -> Result<(), TaskError> {
        self.with(|tasks| {
            let task = find(tasks, id)?;
            task.status = match how {
                Finish::Done => Status::Done,
                Finish::Dropped => Status::Dropped,
            };
            task.finished_at = Some(at_ms);
            Ok::<(), TaskError>(())
        })?;
        self.mark(id, false);
        Ok(())
    }

    async fn reopen(&self, id: TaskId) -> Result<(), TaskError> {
        self.with(|tasks| {
            let task = find(tasks, id)?;
            task.status = Status::Open;
            task.finished_at = None;
            Ok::<(), TaskError>(())
        })?;
        self.mark(id, false);
        Ok(())
    }

    async fn finish_from_source(
        &self,
        id: TaskId,
        how: Finish,
        at_ms: i64,
    ) -> Result<(), TaskError> {
        let closed = self.with(|tasks| {
            let task = find(tasks, id)?;
            if task.status != Status::Open {
                return Ok::<bool, TaskError>(false);
            }
            task.status = match how {
                Finish::Done => Status::Done,
                Finish::Dropped => Status::Dropped,
            };
            task.finished_at = Some(at_ms);
            Ok(true)
        })?;
        if closed {
            self.mark(id, true);
        }
        Ok(())
    }

    async fn reopen_source_closed(&self, id: TaskId) -> Result<bool, TaskError> {
        if !self.by_source.lock().unwrap().contains(&id) {
            return Ok(false);
        }
        let opened = self.with(|tasks| {
            let Ok(task) = find(tasks, id) else {
                return false;
            };
            if task.status == Status::Open {
                return false;
            }
            task.status = Status::Open;
            task.finished_at = None;
            true
        });
        self.mark(id, false);
        Ok(opened)
    }

    async fn reopen_arrived(
        &self,
        id: TaskId,
        changed_at: i64,
        at_ms: i64,
        day: time::Date,
    ) -> Result<bool, TaskError> {
        self.with(|tasks| {
            // A missing id reopens nothing, as in the SQLite store.
            let Ok(task) = find(tasks, id) else {
                return Ok(false);
            };
            if task.status == Status::Open || task.finished_at.is_some_and(|f| f >= changed_at) {
                return Ok(false);
            }
            task.status = Status::Open;
            task.finished_at = None;
            task.created_at = at_ms;
            task.arrived_day = day;
            Ok(true)
        })
        .inspect(|&opened| {
            if opened {
                self.mark(id, false);
            }
        })
    }

    async fn open(&self) -> Result<Vec<Task>, TaskError> {
        Ok(self.with(|tasks| {
            tasks
                .iter()
                .filter(|t| t.status == Status::Open)
                .cloned()
                .collect()
        }))
    }

    async fn finished_since(&self, since_ms: i64) -> Result<Vec<Task>, TaskError> {
        Ok(self.with(|tasks| {
            tasks
                .iter()
                .filter(|t| {
                    t.status != Status::Open && t.finished_at.is_some_and(|f| f >= since_ms)
                })
                .cloned()
                .collect()
        }))
    }

    async fn task(&self, id: TaskId) -> Result<Option<Task>, TaskError> {
        Ok(self.with(|tasks| tasks.iter().find(|t| t.id == id).cloned()))
    }

    async fn remove(&self, id: TaskId) -> Result<(), TaskError> {
        self.with(|tasks| {
            find(tasks, id)?;
            tasks.retain(|t| t.id != id);
            for t in tasks.iter_mut() {
                t.blocked_by.retain(|b| *b != id);
            }
            Ok(())
        })
    }

    async fn upsert_mirror(
        &self,
        new: NewTask,
        closed_at: Option<i64>,
    ) -> Result<TaskId, TaskError> {
        let existing = self.with(|tasks| {
            tasks
                .iter()
                .find(|t| mirror_key(&new.source).is_some_and(|k| mirror_key(&t.source) == Some(k)))
                .map(|t| t.id)
        });
        let id = match existing {
            Some(id) => {
                self.with(|tasks| {
                    let task = find(tasks, id)?;
                    task.title = new.title;
                    task.notes = new.notes;
                    task.due = new.due;
                    // The untrusted mark is set, never cleared (#389), as in the SQLite store.
                    let was = matches!(
                        task.source,
                        Source::Mirror {
                            untrusted: true,
                            ..
                        }
                    );
                    task.source = new.source;
                    if let Source::Mirror { untrusted, .. } = &mut task.source {
                        *untrusted |= was;
                    }
                    Ok::<_, TaskError>(())
                })?;
                id
            }
            None => self.add(new).await?,
        };
        if let Some(at) = closed_at {
            // Only an open task is closed, and marked as its source's close (#749).
            let closed = self.with(|tasks| {
                let task = find(tasks, id)?;
                if task.status != Status::Open {
                    return Ok::<_, TaskError>(false);
                }
                task.status = Status::Done;
                task.finished_at = Some(at);
                Ok(true)
            })?;
            if closed {
                self.mark(id, true);
            }
        }
        Ok(id)
    }

    async fn block(&self, blocked: TaskId, blocker: TaskId) -> Result<(), TaskError> {
        self.with(|tasks| {
            find(tasks, blocker)?;
            find(tasks, blocked)?;
            if let Some(path) = cycle(tasks, blocked, blocker) {
                return Err(TaskError::Cycle(path));
            }
            let task = find(tasks, blocked)?;
            if !task.blocked_by.contains(&blocker) {
                task.blocked_by.push(blocker);
            }
            Ok(())
        })
    }

    async fn unblock(&self, blocked: TaskId, blocker: TaskId) -> Result<(), TaskError> {
        self.with(|tasks| {
            find(tasks, blocked)?.blocked_by.retain(|b| *b != blocker);
            Ok(())
        })
    }

    async fn revert(&self, steps: Vec<RevertStep>, force: bool) -> Result<usize, TaskError> {
        self.with(|tasks| {
            let mut run = Vec::new();
            for step in steps {
                let current = tasks.iter().find(|t| t.id == step.id());
                if step.check(current, force)? {
                    run.push(step);
                }
            }
            // On a copy, so a failing step leaves the tasks as they were.
            let ran = run.len();
            let mut copy = tasks.clone();
            for step in run {
                match step {
                    RevertStep::Remove(g) => {
                        find(&mut copy, g.id)?;
                        copy.retain(|t| t.id != g.id);
                        for t in copy.iter_mut() {
                            t.blocked_by.retain(|b| *b != g.id);
                        }
                    }
                    RevertStep::Restore {
                        task,
                        before,
                        unblock,
                    } => {
                        let t = find(&mut copy, task.id)?;
                        if let Some(title) = before.title {
                            t.title = title;
                        }
                        if let Some(notes) = before.notes {
                            t.notes = notes;
                        }
                        if let Some(day) = before.day {
                            t.day = day;
                        }
                        if let Some(due) = before.due {
                            t.due = due;
                        }
                        if let Some(b) = unblock {
                            t.blocked_by.retain(|x| *x != b);
                        }
                    }
                    RevertStep::Reopen { id, .. } => {
                        let t = find(&mut copy, id)?;
                        t.status = Status::Open;
                        t.finished_at = None;
                    }
                }
            }
            *tasks = copy;
            Ok(ran)
        })
    }

    async fn roll_over(&self, today: Date) -> Result<Vec<TaskId>, TaskError> {
        self.with(|tasks| Ok(roll_over(tasks, today)))
    }

    async fn snapshot(&self, today: Date, day_began_ms: i64) -> Result<Vec<Task>, TaskError> {
        // Small enough to hand back everything; the rules pick what belongs to Today.
        let _ = (today, day_began_ms);
        self.with(|tasks| Ok(tasks.clone()))
    }
}
