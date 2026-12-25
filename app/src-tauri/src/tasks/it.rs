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

    /// What "it" may mean at `now_ms`, by R-42's order: one, several to ask among, or none. Only
    /// the to-dos still `open`: with an alert's all done, it is the next in the order.
    pub fn means(&self, now_ms: i64, open: &[TaskId]) -> Vec<TaskId> {
        let lately = |at: i64| now_ms - at <= LATELY_MS;
        let shown = self.alert.as_ref();
        let shown = shown.filter(|shown| shown.left_ms.is_none_or(lately));
        let mut todos = shown.map_or_else(Vec::new, |shown| shown.todos.clone());
        todos.retain(|id| open.contains(id));
        if todos.is_empty() {
            let voice = self.voice.iter().filter(|(_, at)| lately(*at));
            todos = voice.map(|(id, _)| *id).collect();
            todos.retain(|id| open.contains(id));
        }
        todos
    }
}

#[cfg(test)]
mod tests {
    use super::It;

    const MINUTE: i64 = 60_000;

    /// The open to-dos.
    const OPEN: [i64; 7] = [1, 2, 3, 4, 7, 8, 9];

    /// Spec 1291, AC-24 (R-42): the alert's to-do while it is up and for 5 minutes after, also
    /// over one said since; then the one said in the last 5 minutes; then none.
    #[test]
    fn it_is_the_alerts_then_the_last_said() {
        let mut it = It::default();
        assert!(it.means(0, &OPEN).is_empty());
        it.alert(vec![7, 7], 0);
        assert_eq!(it.means(20 * MINUTE, &OPEN), [7], "up");
        it.alert(vec![], 20 * MINUTE);
        it.wrote(&[9], 21 * MINUTE);
        it.alert(vec![], 23 * MINUTE);
        assert_eq!(it.means(24 * MINUTE, &OPEN), [7], "left 4 minutes ago");
        assert_eq!(it.means(26 * MINUTE, &OPEN), [9], "left 6 minutes ago");
        assert!(it.means(27 * MINUTE, &OPEN).is_empty());
    }

    /// Spec 1291, AC-24 (R-42): an alert of several, or several said, are all given, to ask.
    #[test]
    fn several_are_never_one() {
        let mut it = It::default();
        it.wrote(&[1], 0);
        it.wrote(&[2], MINUTE);
        it.wrote(&[1], 2 * MINUTE);
        assert_eq!(it.means(3 * MINUTE, &OPEN), [2, 1]);
        it.alert(vec![4, 3], 3 * MINUTE);
        assert_eq!(it.means(3 * MINUTE, &OPEN), [3, 4]);
    }

    /// Spec 1291, AC-24 (R-42): a to-do done meanwhile is not "it": the next in the order is.
    #[test]
    fn one_done_since_is_not_it() {
        let mut it = It::default();
        it.alert(vec![7], 0);
        it.wrote(&[8], 0);
        it.wrote(&[9], MINUTE);
        assert_eq!(it.means(2 * MINUTE, &[8, 9]), [8, 9]);
        assert_eq!(it.means(2 * MINUTE, &[9]), [9]);
        assert!(it.means(2 * MINUTE, &[3]).is_empty());
    }
}
