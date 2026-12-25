//! What "it" is in "remind me of it on Thursday" (specs/1291-alerts, R-42), from what the user
//! saw and said in this run of the app: the alert, then what a voice command added or changed.
//! Never a guess: more than one is all of them, and the card asks.

use hyperme_core::tasks::TaskId;

/// How long an alert that left, or a voice command, is still what "it" means.
const LATELY_MS: i64 = 5 * 60 * 1000;

#[derive(Default)]
pub struct It {
    alert: Option<Shown>,
    /// The to-dos added or changed by voice, and when, Unix ms.
    voice: Vec<(TaskId, i64)>,
}

struct Shown {
    todos: Vec<TaskId>,
    /// When it left the screen, Unix ms; `None` while it is up.
    left_ms: Option<i64>,
}

impl It {
    /// The to-dos of the alert on screen at `now_ms`; none when there is no such alert.
    pub fn alert(&mut self, mut todos: Vec<TaskId>, now_ms: i64) {
        if todos.is_empty() {
            if let Some(shown) = &mut self.alert {
                shown.left_ms.get_or_insert(now_ms);
            }
            return;
        }
        // One to-do can have two moments.
        todos.sort_unstable();
        todos.dedup();
        self.alert = Some(Shown {
            todos,
            left_ms: None,
        });
    }

    /// A voice command added or changed `ids`.
    pub fn wrote(&mut self, ids: &[TaskId], now_ms: i64) {
        self.voice
            .retain(|(id, at)| now_ms - at <= LATELY_MS && !ids.contains(id));
        self.voice.extend(ids.iter().map(|id| (*id, now_ms)));
    }

    /// What "it" may mean at `now_ms`, by R-42's order: one, several to ask among, or none.
    pub fn means(&self, now_ms: i64) -> Vec<TaskId> {
        let lately = |at: i64| now_ms - at <= LATELY_MS;
        match &self.alert {
            Some(shown) if shown.left_ms.is_none_or(lately) => shown.todos.clone(),
            _ => (self.voice.iter())
                .filter(|(_, at)| lately(*at))
                .map(|(id, _)| *id)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::It;

    const MINUTE: i64 = 60_000;

    /// Spec 1291, AC-24 (R-42): the alert's to-do while it is up and for 5 minutes after, also
    /// over one said since; then the one said in the last 5 minutes; then none.
    #[test]
    fn it_is_the_alerts_then_the_last_said() {
        let mut it = It::default();
        assert!(it.means(0).is_empty());
        it.alert(vec![7, 7], 0);
        assert_eq!(it.means(20 * MINUTE), [7], "up");
        it.alert(vec![], 20 * MINUTE);
        it.wrote(&[9], 21 * MINUTE);
        it.alert(vec![], 23 * MINUTE);
        assert_eq!(it.means(24 * MINUTE), [7], "left 4 minutes ago");
        assert_eq!(it.means(26 * MINUTE), [9], "left 6 minutes ago");
        assert!(it.means(27 * MINUTE).is_empty());
    }

    /// Spec 1291, AC-24 (R-42): an alert of several, or several said, are all given, to ask.
    #[test]
    fn several_are_never_one() {
        let mut it = It::default();
        it.wrote(&[1], 0);
        it.wrote(&[2], MINUTE);
        it.wrote(&[1], 2 * MINUTE);
        assert_eq!(it.means(3 * MINUTE), [2, 1]);
        it.alert(vec![4, 3], 3 * MINUTE);
        assert_eq!(it.means(3 * MINUTE), [3, 4]);
    }
}
