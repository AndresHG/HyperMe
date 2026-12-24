//! A task store the tests' pulls must never touch, because they do not mirror: every method
//! panics. Shared by the pull tests (`pull.rs`, `standin.rs`).

use hyperme_core::tasks::{Finish, NewTask, Task, TaskError, TaskId, TaskStore, TaskUpdate};
use time::Date;

/// A task store that must not be touched: this pull does not mirror.
pub struct NoTasks;

impl TaskStore for NoTasks {
    async fn add(&self, _: NewTask) -> Result<TaskId, TaskError> {
        unreachable!()
    }
    async fn update(&self, _: TaskId, _: TaskUpdate) -> Result<(), TaskError> {
        unreachable!()
    }
    async fn finish(&self, _: TaskId, _: Finish, _: i64) -> Result<(), TaskError> {
        unreachable!()
    }
    async fn reopen(&self, _: TaskId) -> Result<(), TaskError> {
        unreachable!()
    }
    async fn reopen_arrived(&self, _: TaskId, _: i64, _: i64, _: Date) -> Result<bool, TaskError> {
        unreachable!()
    }
    async fn finish_from_source(&self, _: TaskId, _: Finish, _: i64) -> Result<(), TaskError> {
        unreachable!()
    }
    async fn reopen_source_closed(&self, _: TaskId) -> Result<bool, TaskError> {
        unreachable!()
    }
    async fn open(&self) -> Result<Vec<Task>, TaskError> {
        unreachable!()
    }
    async fn task(&self, _: TaskId) -> Result<Option<Task>, TaskError> {
        unreachable!()
    }
    async fn finished_since(&self, _: i64) -> Result<Vec<Task>, TaskError> {
        unreachable!()
    }
    async fn remove(&self, _: TaskId) -> Result<(), TaskError> {
        unreachable!()
    }
    async fn upsert_mirror(&self, _: NewTask, _: Option<i64>) -> Result<TaskId, TaskError> {
        unreachable!()
    }
    async fn block(&self, _: TaskId, _: TaskId) -> Result<(), TaskError> {
        unreachable!()
    }
    async fn unblock(&self, _: TaskId, _: TaskId) -> Result<(), TaskError> {
        unreachable!()
    }
    async fn revert(
        &self,
        _: Vec<hyperme_core::tasks::RevertStep>,
        _: bool,
    ) -> Result<usize, TaskError> {
        unreachable!()
    }
    async fn roll_over(&self, _: Date) -> Result<Vec<TaskId>, TaskError> {
        unreachable!()
    }
    async fn snapshot(&self, _: Date, _: i64, _: i64) -> Result<Vec<Task>, TaskError> {
        unreachable!()
    }
}
