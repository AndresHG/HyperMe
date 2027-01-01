//! Slice 6 of specs/27-voice-commands, PR A (also specs/92-daily-tasks slice 9): a valid task
//! tool call becomes task changes, questions for what is not clear, apply and undo. Tests cite
//! the slice's criteria on issue #281 (AC-1a, AC-2a, AC-3a, AC-6b, AC-7a, AC-10a, AC-11a).

mod common;

use common::tasks::MemoryTaskStore;
use hyperme_core::commands::dates::check_dates;
use hyperme_core::commands::task_actions::{
    self, AddTask, Change, Heard, Pick, Plan, PlanError, Question, UndoError,
};
use hyperme_core::commands::tools::{ToolCall, ToolRegistry, validate_call};
use hyperme_core::schedule::Zone;
use hyperme_core::tasks::{
    DayRules, Due, Finish, NewTask, Reminder, Source, Status, Task, TaskError, TaskId, TaskStore,
    TaskUpdate,
};
use serde_json::{Value, json};
use time::macros::{date, datetime, time, utc_datetime};
use time::{Date, PrimitiveDateTime, UtcDateTime, UtcOffset};

/// Thursday 26 November 2026, 09:00 in Europe/Madrid.
const NOW: PrimitiveDateTime = datetime!(2026-11-26 09:00);
const NOW_MS: i64 = 1_795_680_000_000;
const TODAY: Date = date!(2026 - 11 - 26);

/// UTC, for the hours a due time is compared at.
struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

async fn add(store: &MemoryTaskStore, title: &str) -> TaskId {
    store
        .add(NewTask {
            title: title.to_owned(),
            notes: None,
            day: None,
            due: None,
            source: Source::HyperMe,
            blocked_by: vec![],
            created_at: 0,
            arrived_day: TODAY,
            check_date: false,
        })
        .await
        .unwrap()
}

async fn task(store: &MemoryTaskStore, id: TaskId) -> Task {
    store
        .snapshot(TODAY, 0, 0)
        .await
        .unwrap()
        .into_iter()
        .chain(store.open().await.unwrap())
        .find(|t| t.id == id)
        .unwrap()
}

async fn titles(store: &MemoryTaskStore) -> Vec<String> {
    store
        .open()
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.title)
        .collect()
}

/// The plan for a call, as stage 3 would hand it over: validated, with its dates checked.
async fn plan(
    store: &MemoryTaskStore,
    said: &str,
    name: &str,
    arguments: Value,
) -> Result<Plan, PlanError> {
    let now = UtcDateTime::new(NOW.date(), NOW.time());
    plan_at(store, said, name, arguments, now, &[]).await
}

/// As [`plan`], said at `now` with `it` for what "it" may mean (specs/1291-alerts, R-42).
async fn plan_at(
    store: &MemoryTaskStore,
    said: &str,
    name: &str,
    arguments: Value,
    now: UtcDateTime,
    it: &[TaskId],
) -> Result<Plan, PlanError> {
    plan_by(&DayRules::default(), store, said, name, arguments, now, it).await
}

/// As [`plan_at`], by the `rules` of Settings.
async fn plan_by(
    rules: &DayRules,
    store: &MemoryTaskStore,
    said: &str,
    name: &str,
    arguments: Value,
    now: UtcDateTime,
    it: &[TaskId],
) -> Result<Plan, PlanError> {
    let registry = ToolRegistry::built_in();
    let calls = [ToolCall {
        name: name.to_owned(),
        arguments,
    }];
    let call = validate_call(&registry, &[name], &calls).unwrap();
    let local = PrimitiveDateTime::new(now.date(), now.time());
    let dates = check_dates(&call.arguments, said, local, rules);
    let open = store.open().await.unwrap();
    let heard = Heard {
        said,
        now,
        zone: &Utc,
        rules,
        it,
        remember: hyperme_core::knowledge::to_do::asks_to_remember(said),
    };
    task_actions::plan(&call, &dates, &open, &heard)
}

async fn apply(store: &MemoryTaskStore, plan: Plan) -> task_actions::Applied {
    task_actions::apply(plan, store, NOW_MS, TODAY, &Utc, &DayRules::default())
        .await
        .unwrap()
}

/// AC-1a (spec 92 AC-1, R-2, R-3): "tomorrow at 10" said on Thursday 26 November adds a task
/// for Friday 27 due at 10:00, at once, and its undo removes it.
#[tokio::test]
async fn a_task_is_added_at_once_and_undone() {
    let store = MemoryTaskStore::default();
    let plan = plan(
        &store,
        "add call the dentist tomorrow at 10",
        "add_tasks",
        json!({"tasks": [{"title": "Call the dentist", "due": "tomorrow at 10",
                          "due_iso": "2026-11-27T10:00:00+01:00"}]}),
    )
    .await
    .unwrap();
    assert!(plan.questions.is_empty());
    let applied = apply(&store, plan).await;
    let added = task(&store, applied.ids[0]).await;
    assert_eq!(added.title, "Call the dentist");
    assert_eq!(added.day, Some(date!(2026 - 11 - 27)));
    assert_eq!(
        added.due,
        Some(Due {
            date: date!(2026 - 11 - 27),
            time: Some(time!(10:00))
        })
    );
    assert!(!added.check_date);

    task_actions::undo(applied.undo, &store).await.unwrap();
    assert!(titles(&store).await.is_empty());
}

/// AC-1a (spec 92 AC-1 and Day start; spec 27 R-11 as amended 5 December 2026): "add … at 2"
/// said at 01:00 on Saturday 5 December is due Saturday 02:00 and planned for Friday 4, the day
/// the list is still on, so it shows in Today at once rather than at 04:00.
#[tokio::test]
async fn a_due_time_before_the_day_start_is_on_the_day_before() {
    let store = MemoryTaskStore::default();
    let rules = DayRules::default();
    let night = datetime!(2026-12-05 01:00);
    let registry = ToolRegistry::built_in();
    let calls = [ToolCall {
        name: "add_tasks".to_owned(),
        arguments: json!({"tasks": [{"title": "Take the pill", "due": "at 2",
                                     "due_iso": "2026-12-05T02:00"}]}),
    }];
    let call = validate_call(&registry, &["add_tasks"], &calls).unwrap();
    let said = "add take the pill at 2";
    let dates = check_dates(&call.arguments, said, night, &rules);
    let heard = Heard {
        said,
        now: UtcDateTime::new(night.date(), night.time()),
        zone: &Utc,
        rules: &rules,
        it: &[],
        remember: false,
    };
    let plan = task_actions::plan(&call, &dates, &[], &heard).unwrap();
    let today = rules.day_of(night);
    let applied = task_actions::apply(plan, &store, NOW_MS, today, &Utc, &rules)
        .await
        .unwrap();
    let added = task(&store, applied.ids[0]).await;
    assert_eq!(added.day, Some(date!(2026 - 12 - 04)));
    assert_eq!(
        added.due,
        Some(Due {
            date: date!(2026 - 12 - 05),
            time: Some(time!(02:00))
        })
    );
    assert_eq!(added.arrived_day, date!(2026 - 12 - 04));
}

/// AC-3a (spec 92 AC-3, R-8): a chain of three adds three tasks, each blocked by the one before.
#[tokio::test]
async fn a_chain_blocks_each_task_on_the_one_before() {
    let store = MemoryTaskStore::default();
    let plan = plan(
        &store,
        "first book the room, then send the invite, then prepare the slides",
        "add_tasks",
        json!({"chain": true, "tasks": [
            {"title": "Book the room"}, {"title": "Send the invite"}, {"title": "Prepare the slides"}
        ]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, plan).await;
    let [room, invite, slides] = applied.ids[..] else {
        panic!("{:?}", applied.ids);
    };
    assert!(task(&store, room).await.blocked_by.is_empty());
    assert_eq!(task(&store, invite).await.blocked_by, [room]);
    assert_eq!(task(&store, slides).await.blocked_by, [invite]);
}

/// AC-2a (spec 92 AC-2, R-9): one open match for "after the insurance call" links to it.
#[tokio::test]
async fn a_named_blocker_with_one_match_is_linked() {
    let store = MemoryTaskStore::default();
    let insurance = add(&store, "Call the insurance").await;
    add(&store, "Buy milk").await;
    let plan = plan(
        &store,
        "send Ana the numbers after the insurance call",
        "add_tasks",
        json!({"tasks": [{"title": "Send Ana the numbers", "after": "the insurance call"}]}),
    )
    .await
    .unwrap();
    assert!(plan.questions.is_empty(), "{:?}", plan.questions);
    let applied = apply(&store, plan).await;
    assert_eq!(task(&store, applied.ids[0]).await.blocked_by, [insurance]);
}

/// AC-2a (spec 92 AC-2, R-9; spec 27 R-24): two matches ask which, and nothing is written until
/// one is picked.
#[tokio::test]
async fn a_named_blocker_with_two_matches_asks_which() {
    let store = MemoryTaskStore::default();
    let car = add(&store, "Call the car insurance").await;
    let home = add(&store, "Call the home insurance").await;
    let mut plan = plan(
        &store,
        "send Ana the numbers after the insurance call",
        "add_tasks",
        json!({"tasks": [{"title": "Send Ana the numbers", "after": "the insurance call"}]}),
    )
    .await
    .unwrap();
    let Some(Question::WhichTask { candidates, .. }) = plan.questions.first() else {
        panic!("{:?}", plan.questions);
    };
    assert_eq!(
        candidates.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [car, home]
    );
    assert!(
        task_actions::apply(
            plan.clone(),
            &store,
            NOW_MS,
            TODAY,
            &Utc,
            &DayRules::default()
        )
        .await
        .is_err()
    );
    assert_eq!(titles(&store).await.len(), 2, "nothing written yet");

    plan.answer(1).unwrap();
    let applied = apply(&store, plan).await;
    assert_eq!(task(&store, applied.ids[0]).await.blocked_by, [home]);
}

/// AC-2a (spec 92 AC-2, R-9): no match offers to add the blocker as a new task first.
#[tokio::test]
async fn a_named_blocker_with_no_match_offers_to_add_it() {
    let store = MemoryTaskStore::default();
    let mut plan = plan(
        &store,
        "send Ana the numbers after the insurance call",
        "add_tasks",
        json!({"tasks": [{"title": "Send Ana the numbers", "after": "the insurance call"}]}),
    )
    .await
    .unwrap();
    assert!(
        matches!(plan.questions.first(), Some(Question::AddBlocker { said, .. }) if said == "the insurance call"),
        "{:?}",
        plan.questions
    );
    plan.answer(0).unwrap();
    let applied = apply(&store, plan).await;
    let numbers = task(&store, applied.ids[0]).await;
    let blocker = task(&store, numbers.blocked_by[0]).await;
    assert_eq!(
        blocker.title, "The insurance call",
        "#1027: a capital first letter"
    );

    task_actions::undo(applied.undo, &store).await.unwrap();
    assert!(titles(&store).await.is_empty(), "undo removes both");
}

/// AC-11a (spec 27 AC-11, R-24): a change naming "the report" with two open matches asks
/// which; nothing changes until the answer. No match changes nothing.
#[tokio::test]
async fn an_ambiguous_task_name_asks_which() {
    let store = MemoryTaskStore::default();
    let first = add(&store, "Write the report").await;
    let second = add(&store, "Send the report to Ana").await;
    let mut plan = plan(
        &store,
        "done with the report",
        "finish_task",
        json!({"task": "the report", "how": "done"}),
    )
    .await
    .unwrap();
    let Some(Question::WhichTask { candidates, .. }) = plan.questions.first() else {
        panic!("{:?}", plan.questions);
    };
    assert_eq!(candidates.len(), 2);
    assert_eq!(task(&store, first).await.status, Status::Open);

    plan.answer(1).unwrap();
    apply(&store, plan).await;
    assert_eq!(task(&store, second).await.status, Status::Done);
    assert_eq!(task(&store, first).await.status, Status::Open);

    let missing = self::plan(
        &store,
        "done with the dentist",
        "finish_task",
        json!({"task": "the dentist", "how": "done"}),
    )
    .await;
    assert!(
        matches!(&missing, Err(PlanError::NoTask(said)) if said == "the dentist"),
        "{missing:?}"
    );
}

/// AC-6b (spec 27 AC-6, R-11, owner 29 November 2026): when the words and the model's date
/// disagree, the words' own reading is saved at once, with no question.
#[tokio::test]
async fn a_disagreeing_date_takes_the_words() {
    let store = MemoryTaskStore::default();
    let plan = plan(
        &store,
        "add call the dentist tomorrow",
        "add_tasks",
        json!({"tasks": [{"title": "Call the dentist", "day": "tomorrow", "day_iso": "2026-11-28"}]}),
    )
    .await
    .unwrap();
    assert!(plan.questions.is_empty(), "{:?}", plan.questions);
    let applied = apply(&store, plan).await;
    assert_eq!(
        task(&store, applied.ids[0]).await.day,
        Some(date!(2026 - 11 - 27))
    );
}

/// AC-7a (spec 27 AC-7, R-15): undo puts an update's old fields back, and reopens a finished
/// task.
#[tokio::test]
async fn undo_reverses_an_update_and_a_finish() {
    let store = MemoryTaskStore::default();
    let report = add(&store, "Write the report").await;
    let insurer = add(&store, "Call the insurer").await;

    let moved = plan(
        &store,
        "rename the report to write the Q4 report and move it to el lunes, after the insurer",
        "update_task",
        json!({"task": "the report", "title": "Write the Q4 report", "day": "el lunes",
               "day_iso": "2026-11-30", "after": "the insurer"}),
    )
    .await
    .unwrap();
    let applied = apply(&store, moved).await;
    let changed = task(&store, report).await;
    assert_eq!(changed.title, "Write the Q4 report");
    assert_eq!(changed.day, Some(date!(2026 - 11 - 30)));
    assert_eq!(changed.blocked_by, [insurer]);
    task_actions::undo(applied.undo, &store).await.unwrap();
    let back = task(&store, report).await;
    assert_eq!(back.title, "Write the report");
    assert_eq!(back.day, None);
    assert!(back.blocked_by.is_empty());

    let done = plan(
        &store,
        "drop the insurer",
        "finish_task",
        json!({"task": "the insurer", "how": "dropped"}),
    )
    .await
    .unwrap();
    // A finish named by one word is confirmed first.
    let mut done = done;
    assert_eq!(done.questions.len(), 1);
    done.answer(0).unwrap();
    let applied = apply(&store, done).await;
    assert_eq!(task(&store, insurer).await.status, Status::Dropped);
    task_actions::undo(applied.undo, &store).await.unwrap();
    assert_eq!(task(&store, insurer).await.status, Status::Open);
}

/// AC-7a (R-15): undoing an update that added its blocker removes that new task and no other.
#[tokio::test]
async fn undo_of_an_update_removes_only_the_blocker_it_added() {
    let store = MemoryTaskStore::default();
    let report = add(&store, "Write the report").await;
    add(&store, "Book the room").await;
    let update = Plan {
        worked_out: false,
        change: Change::Update {
            task: Pick::Task(report),
            update: TaskUpdate::default(),
            after: Some(Pick::New("Ask for the budget".to_owned())),
        },
        questions: vec![],
    };

    let applied = apply(&store, update).await;
    assert_eq!(titles(&store).await.len(), 3);
    assert_eq!(task(&store, report).await.blocked_by.len(), 1);

    task_actions::undo(applied.undo, &store).await.unwrap();
    assert_eq!(titles(&store).await, ["Write the report", "Book the room"]);
    assert!(task(&store, report).await.blocked_by.is_empty());
}

/// AC-10a (spec 27 AC-10, R-22): offline, the spoken words become the title, marked to check the
/// date.
#[tokio::test]
async fn offline_saves_the_words_to_check_the_date() {
    let store = MemoryTaskStore::default();
    let new = task_actions::offline(
        "remind me to call the dentist tomorrow at 10",
        NOW_MS,
        TODAY,
    );
    let id = store.add(new).await.unwrap();
    let saved = task(&store, id).await;
    assert_eq!(saved.title, "Remind me to call the dentist tomorrow at 10");
    assert!(saved.check_date);
    assert_eq!(saved.day, None);
}

/// AC-11a (R-24, review of PR 329): more matches than a card can list ask for a more specific
/// name instead of offering only some; nothing changes.
#[tokio::test]
async fn too_many_matches_ask_for_a_more_specific_name() {
    let store = MemoryTaskStore::default();
    for title in ["Q1 report", "Q2 report", "Q3 report", "Q4 report"] {
        add(&store, title).await;
    }
    let plan = plan(
        &store,
        "move the report to Monday",
        "update_task",
        json!({"task": "the report", "day": "Monday", "day_iso": "2026-11-30"}),
    )
    .await;
    assert!(
        matches!(&plan, Err(PlanError::TooMany { count: 4, .. })),
        "{plan:?}"
    );
}

/// AC-11a: a finish named by one word is never certain; even one match is asked, with 1 to
/// confirm. Two significant words with one match finish at once.
#[tokio::test]
async fn a_vague_finish_is_confirmed() {
    let store = MemoryTaskStore::default();
    let dentist = add(&store, "Call the dentist").await;
    let vague = plan(
        &store,
        "done with the dentist",
        "finish_task",
        json!({"task": "the dentist", "how": "done"}),
    )
    .await
    .unwrap();
    assert!(
        matches!(vague.questions.as_slice(), [Question::WhichTask { candidates, .. }] if candidates.len() == 1),
        "{:?}",
        vague.questions
    );
    let sure = plan(
        &store,
        "done with calling the dentist",
        "finish_task",
        json!({"task": "call the dentist", "how": "done"}),
    )
    .await
    .unwrap();
    assert!(sure.questions.is_empty());
    apply(&store, sure).await;
    assert_eq!(task(&store, dentist).await.status, Status::Done);
}

/// AC-7a (R-7, review of PR 329): an update whose blocker is the task itself, or a task that
/// waits on it, is refused before anything is written.
#[tokio::test]
async fn a_blocker_loop_writes_nothing() {
    let store = MemoryTaskStore::default();
    let a = add(&store, "Write the report").await;
    let b = add(&store, "Send the report").await;
    store.block(b, a).await.unwrap();

    for blocker in [a, b] {
        let change = Plan {
            worked_out: false,
            change: Change::Update {
                task: Pick::Task(a),
                update: TaskUpdate {
                    title: Some("Renamed".to_owned()),
                    ..TaskUpdate::default()
                },
                after: Some(Pick::Task(blocker)),
            },
            questions: vec![],
        };
        let error = task_actions::apply(change, &store, NOW_MS, TODAY, &Utc, &DayRules::default())
            .await
            .unwrap_err();
        assert!(matches!(error, TaskError::Cycle(_)), "{error:?}");
        let unchanged = task(&store, a).await;
        assert_eq!(unchanged.title, "Write the report");
        assert!(unchanged.blocked_by.is_empty());
    }
    assert_eq!(titles(&store).await.len(), 2, "no blocker was orphaned");
}

/// AC-3a (review of PR 329): when a later task of a chain fails, the earlier ones are removed,
/// so a retry does not duplicate them.
#[tokio::test]
async fn a_failed_chain_leaves_nothing() {
    let store = MemoryTaskStore::default();
    let task = |title: &str, after| AddTask {
        title: title.to_owned(),
        notes: None,
        day: None,
        due: None,
        remind: None,
        after,
    };
    let chain = Plan {
        worked_out: false,
        change: Change::Add(vec![
            task(
                "Book the room",
                Some(Pick::New("Ask for the budget".to_owned())),
            ),
            task("Send the invite", Some(Pick::Earlier(0))),
            task("Prepare the slides", Some(Pick::Task(999))),
        ]),
        questions: vec![],
    };
    let error = task_actions::apply(chain, &store, NOW_MS, TODAY, &Utc, &DayRules::default())
        .await
        .unwrap_err();
    assert_eq!(error, TaskError::NotFound(999));
    assert!(
        titles(&store).await.is_empty(),
        "{:?}",
        titles(&store).await
    );
}

/// AC-7a (R-15, review of PR 329): ⌘Z after the task was edited, finished or reopened since
/// changes nothing and says "edited since". The `Undo` is taken by value, so one command is
/// undone at most once.
#[tokio::test]
async fn undo_refuses_after_an_edit() {
    let store = MemoryTaskStore::default();
    let added = plan(
        &store,
        "remind me to call the dentist",
        "add_tasks",
        json!({"tasks": [{"title": "Call the dentist"}]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, added).await;
    let id = applied.ids[0];
    store
        .update(
            id,
            TaskUpdate {
                title: Some("Call the dentist about the crown".to_owned()),
                ..TaskUpdate::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        task_actions::undo(applied.undo, &store).await,
        Err(UndoError::EditedSince)
    );
    assert_eq!(
        task(&store, id).await.title,
        "Call the dentist about the crown"
    );

    let added = plan(
        &store,
        "add buy milk",
        "add_tasks",
        json!({"tasks": [{"title": "Buy milk"}]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, added).await;
    store
        .finish(applied.ids[0], Finish::Done, NOW_MS)
        .await
        .unwrap();
    assert_eq!(
        task_actions::undo(applied.undo, &store).await,
        Err(UndoError::EditedSince)
    );
    assert_eq!(
        task(&store, applied_id(&store, "Buy milk").await)
            .await
            .status,
        Status::Done
    );

    let report = add(&store, "Write the report").await;
    let mut done = plan(
        &store,
        "done with the report",
        "finish_task",
        json!({"task": "the report", "how": "done"}),
    )
    .await
    .unwrap();
    done.answer(0).unwrap();
    let applied = apply(&store, done).await;
    store.reopen(report).await.unwrap();
    assert_eq!(
        task_actions::undo(applied.undo, &store).await,
        Err(UndoError::EditedSince)
    );
}

async fn applied_id(store: &MemoryTaskStore, title: &str) -> TaskId {
    store
        .snapshot(TODAY, 0, 0)
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.title == title)
        .unwrap()
        .id
}

/// AC-6c (R-11, R-30, review of PR 329): a date the model gives with no words said is not saved.
#[tokio::test]
async fn an_unsaid_date_is_not_saved() {
    let store = MemoryTaskStore::default();
    let plan = plan(
        &store,
        "remind me to call the dentist",
        "add_tasks",
        json!({"tasks": [{"title": "Call the dentist", "day_iso": "2026-11-27", "due": "at 10",
                          "due_iso": "2026-11-27T10:00"}]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, plan).await;
    let saved = task(&store, applied.ids[0]).await;
    assert_eq!((saved.day, saved.due), (None, None));
}

/// Commands page (#231) AC-3 to AC-5: the undo of a command survives being kept (JSON, until
/// midnight); a chain's undo removes all three tasks in one step; when a task was edited since,
/// undo refuses with EditedSince, and undo anyway applies it.
#[tokio::test]
async fn a_kept_undo_reverses_a_chain_and_undo_anyway_overrides_an_edit() {
    let store = MemoryTaskStore::default();
    let chain = plan(
        &store,
        "first book the room, then send the invite, then prepare the slides",
        "add_tasks",
        json!({"chain": true, "tasks": [
            {"title": "Book the room"}, {"title": "Send the invite"}, {"title": "Prepare the slides"}
        ]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, chain).await;
    let kept = serde_json::to_string(&applied.undo).unwrap();
    let back: task_actions::Undo = serde_json::from_str(&kept).unwrap();
    task_actions::undo(back, &store).await.unwrap();
    assert!(titles(&store).await.is_empty(), "all three in one step");

    let one = plan(
        &store,
        "remind me to call the dentist",
        "add_tasks",
        json!({"tasks": [{"title": "Call the dentist"}]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, one).await;
    let kept = serde_json::to_string(&applied.undo).unwrap();
    store
        .update(
            applied.ids[0],
            TaskUpdate {
                title: Some("Call the dentist about Friday".to_owned()),
                ..TaskUpdate::default()
            },
        )
        .await
        .unwrap();
    let back: task_actions::Undo = serde_json::from_str(&kept).unwrap();
    assert_eq!(
        task_actions::undo(back, &store).await,
        Err(UndoError::EditedSince)
    );
    assert_eq!(titles(&store).await.len(), 1, "nothing changed");
    let back: task_actions::Undo = serde_json::from_str(&kept).unwrap();
    task_actions::undo_anyway(back, &store).await.unwrap();
    assert!(titles(&store).await.is_empty());
}

/// #1345: the undo kept for the Commands page clears again what the command was the first to give:
/// notes, a day and a due time.
#[tokio::test]
async fn a_kept_undo_clears_what_the_task_did_not_have() {
    let store = MemoryTaskStore::default();
    let id = add(&store, "Send the budget").await;
    let before = task(&store, id).await;
    assert_eq!((&before.notes, before.day, before.due), (&None, None, None));
    let due = plan(
        &store,
        "do the budget tomorrow, due Friday at 17:00, notes: ask Ana",
        "update_task",
        json!({"task": "Send the budget", "notes": "ask Ana",
               "day": "tomorrow", "day_iso": "2026-11-27",
               "due": "Friday at 17:00", "due_iso": "2026-11-27T17:00"}),
    )
    .await
    .unwrap();
    let applied = apply(&store, due).await;
    let given = task(&store, id).await;
    assert!(given.notes.is_some() && given.day.is_some() && given.due.is_some());

    let kept = serde_json::to_string(&applied.undo).unwrap();
    let back: task_actions::Undo = serde_json::from_str(&kept).unwrap();
    assert_eq!(back, applied.undo);
    task_actions::undo(back, &store).await.unwrap();
    assert_eq!(task(&store, id).await, before);
}

/// #1345: an undo 0.3.3 kept still reads as it was written, with `null` for a field the command
/// left alone, so the first Undo after an update wipes nothing.
#[test]
fn an_undo_kept_by_an_older_version_leaves_the_other_fields() {
    let kept = r#"{"title":null,"notes":"ask Ana","day":[2026,331],
                   "due":{"date":[2026,331],"time":null}}"#;
    let day = date!(2026 - 11 - 27);
    let full = TaskUpdate {
        title: None,
        notes: Some(Some("ask Ana".into())),
        day: Some(Some(day)),
        due: Some(Some(Due {
            date: day,
            time: None,
        })),
        remind: None,
        rolled: None,
    };
    assert_eq!(serde_json::from_str::<TaskUpdate>(kept).unwrap(), full);
    assert_eq!(
        serde_json::to_value(&full).unwrap(),
        serde_json::from_str::<serde_json::Value>(kept).unwrap()
    );
    let untouched = r#"{"title":"Send the budget","notes":null,"day":null,"due":null}"#;
    assert_eq!(
        serde_json::from_str::<TaskUpdate>(untouched).unwrap(),
        TaskUpdate {
            title: Some("Send the budget".into()),
            ..TaskUpdate::default()
        }
    );
}

/// Commands page (#231) AC-5, review of PR 358: "Undo anyway" never touches a task that reused
/// the id of the one the command added, nor a task finished since; a reopen is skipped when
/// the task was reopened and finished again since. Each changes nothing and says so
/// (NothingLeft), never Undone.
#[tokio::test]
async fn undo_anyway_skips_a_reused_id_and_a_finished_task() {
    let store = MemoryTaskStore::default();
    let one = plan(
        &store,
        "remind me to call the dentist",
        "add_tasks",
        json!({"tasks": [{"title": "Call the dentist"}]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, one).await;
    let kept = serde_json::to_string(&applied.undo).unwrap();
    // The task is deleted and a new one takes its id.
    store.remove(applied.ids[0]).await.unwrap();
    let other = add(&store, "Pay the rent").await;
    assert_eq!(other, applied.ids[0], "the id was reused");
    let back: task_actions::Undo = serde_json::from_str(&kept).unwrap();
    assert_eq!(
        task_actions::undo(back, &store).await,
        Err(UndoError::EditedSince)
    );
    let back: task_actions::Undo = serde_json::from_str(&kept).unwrap();
    assert_eq!(
        task_actions::undo_anyway(back, &store).await,
        Err(UndoError::NothingLeft),
        "nothing changed is not reported as undone"
    );
    assert_eq!(titles(&store).await, ["Pay the rent"]);

    // Finished since: undo anyway leaves the finished task alone.
    store.remove(other).await.unwrap();
    let two = plan(
        &store,
        "remind me to water the plants",
        "add_tasks",
        json!({"tasks": [{"title": "Water the plants"}]}),
    )
    .await
    .unwrap();
    let applied = apply(&store, two).await;
    let id = applied.ids[0];
    store.finish(id, Finish::Done, NOW_MS + 1).await.unwrap();
    assert_eq!(
        task_actions::undo_anyway(applied.undo, &store).await,
        Err(UndoError::NothingLeft)
    );
    assert_eq!(task(&store, id).await.status, Status::Done);

    // Reopened and finished again since: the old reopen is skipped.
    store.reopen(id).await.unwrap();
    let finish = task_actions::apply(
        Plan {
            worked_out: false,
            change: Change::Finish {
                task: Pick::Task(id),
                how: Finish::Dropped,
            },
            questions: vec![],
        },
        &store,
        NOW_MS + 2,
        TODAY,
        &Utc,
        &DayRules::default(),
    )
    .await
    .unwrap();
    store.reopen(id).await.unwrap();
    store.finish(id, Finish::Done, NOW_MS + 3).await.unwrap();
    assert_eq!(
        task_actions::undo_anyway(finish.undo, &store).await,
        Err(UndoError::NothingLeft)
    );
    assert_eq!(task(&store, id).await.status, Status::Done, "not reopened");
}

/// #1027 (owner's feedback 22): a task a command adds starts with a capital letter, in English
/// and Spanish, and only that letter changes. A leading quote or emoji is kept, an accented
/// letter is capitalised, and a title that already starts with a capital, a first word with a
/// capital inside it, a link or a digit is left as it was; so is a bare domain, a path or a file
/// name (#1057).
#[tokio::test]
async fn an_added_task_starts_with_a_capital_letter() {
    let cases = [
        ("call the bank", "Call the bank"),
        ("llamar al banco", "Llamar al banco"),
        ("ápice de la propuesta", "Ápice de la propuesta"),
        ("ñandú para Ana", "Ñandú para Ana"),
        ("\"review the PR for Ana\"", "\"Review the PR for Ana\""),
        ("¿llamar a Juan?", "¿Llamar a Juan?"),
        ("📞 call mum about NASA", "📞 Call mum about NASA"),
        ("Call the bank", "Call the bank"),
        ("iPhone setup", "iPhone setup"),
        ("https://example.com read it", "https://example.com read it"),
        ("ana@example.com reply", "ana@example.com reply"),
        ("3 calls to make", "3 calls to make"),
        ("@ana review the draft", "@ana review the draft"),
        ("#bug triage", "#bug triage"),
        // #1057: a first word that is a bare domain, a path or a file name is left as said.
        ("example.com review", "example.com review"),
        ("ejemplo.es revisar", "ejemplo.es revisar"),
        ("github.com/org/repo triage", "github.com/org/repo triage"),
        ("github.com/org/repo revisar", "github.com/org/repo revisar"),
        ("src/main.rs fix", "src/main.rs fix"),
        ("docs/x.md revisar", "docs/x.md revisar"),
        ("~/notes.md tidy up", "~/notes.md tidy up"),
        ("~/Documentos ordenar", "~/Documentos ordenar"),
        ("package.json update", "package.json update"),
        ("www.example.com check", "www.example.com check"),
        ("ana@ejemplo.es contestar", "ana@ejemplo.es contestar"),
        ("etc. llamar al banco", "Etc. llamar al banco"),
    ];
    for (said, want) in cases {
        let store = MemoryTaskStore::default();
        let plan = plan(
            &store,
            said,
            "add_tasks",
            json!({"tasks": [{"title": said}]}),
        )
        .await
        .unwrap();
        let Change::Add(tasks) = &plan.change else {
            panic!("{:?}", plan.change);
        };
        assert_eq!(tasks[0].title, want, "the card shows {said:?} as {want:?}");
        let applied = apply(&store, plan).await;
        assert_eq!(task(&store, applied.ids[0]).await.title, want, "{said:?}");
    }
}

/// #1027: a blocker added as a new task, a renamed title and the offline task start with a
/// capital letter too.
#[tokio::test]
async fn every_title_a_command_writes_starts_with_a_capital_letter() {
    let store = MemoryTaskStore::default();
    let mut added = plan(
        &store,
        "send Ana the numbers after the insurance call",
        "add_tasks",
        json!({"tasks": [{"title": "send Ana the numbers", "after": "the insurance call"}]}),
    )
    .await
    .unwrap();
    added.answer(0).unwrap();
    let Change::Add(tasks) = &added.change else {
        panic!("{:?}", added.change);
    };
    assert_eq!(
        tasks[0].after,
        Some(Pick::New("The insurance call".to_owned())),
        "the card shows the blocker as it is written"
    );
    let applied = apply(&store, added).await;
    let numbers = task(&store, applied.ids[0]).await;
    assert_eq!(numbers.title, "Send Ana the numbers");
    assert_eq!(
        task(&store, numbers.blocked_by[0]).await.title,
        "The insurance call"
    );

    let renamed = plan(
        &store,
        "rename send Ana the numbers to send Ana the slides",
        "update_task",
        json!({"task": "send Ana the numbers", "title": "send Ana the slides"}),
    )
    .await
    .unwrap();
    apply(&store, renamed).await;
    assert_eq!(task(&store, numbers.id).await.title, "Send Ana the slides");

    let offline = task_actions::offline("  llamar al banco ", NOW_MS, TODAY);
    assert_eq!(offline.title, "Llamar al banco");
}

/// Spec 1291, AC-17 (R-23): a due time given by voice brings back a to-do put off past it, and
/// ⌘Z puts it off again, also from an undo kept as JSON. One after the reminder leaves it.
#[tokio::test]
async fn a_due_time_given_before_the_reminder_brings_it_back() {
    let store = MemoryTaskStore::default();
    let id = add(&store, "Send the budget").await;
    let monday = Reminder::on(date!(2026 - 11 - 30), time!(9:00), &Utc);
    let put_off = TaskUpdate {
        remind: Some(Some(monday)),
        ..TaskUpdate::default()
    };
    store.update(id, put_off).await.unwrap();

    for (said, iso, left) in [
        ("today at 17:00", "2026-11-26T17:00", None),
        ("on 2 December at 17:00", "2026-12-02T17:00", Some(monday)),
    ] {
        let plan = plan(
            &store,
            &format!("the budget is due {said}"),
            "update_task",
            json!({"task": "Send the budget", "due": said, "due_iso": iso}),
        )
        .await
        .unwrap();
        let applied = apply(&store, plan).await;
        let given = task(&store, id).await;
        assert!(given.due.is_some(), "{said}");
        assert_eq!(given.remind, left, "{said}");
        let kept = serde_json::to_string(&applied.undo).unwrap();
        task_actions::undo(serde_json::from_str(&kept).unwrap(), &store)
            .await
            .unwrap();
        assert_eq!(task(&store, id).await.remind, Some(monday), "{said}");
    }
}

/// Spec 1291, AC-17 (R-23): the undo of a first put-off, kept as JSON, still says there was no
/// reminder; one kept by a version without reminders leaves them alone.
#[test]
fn a_kept_undo_tells_no_reminder_from_an_untouched_one() {
    let undo = TaskUpdate {
        remind: Some(None),
        ..TaskUpdate::default()
    };
    let kept = serde_json::to_string(&undo).unwrap();
    assert_eq!(serde_json::from_str::<TaskUpdate>(&kept).unwrap(), undo);
    let old = r#"{"title": null, "notes": null, "day": null, "due": null}"#;
    let old: TaskUpdate = serde_json::from_str(old).unwrap();
    assert_eq!(old, TaskUpdate::default());
}

/// Thursday 26 November 2026, 14:00.
const TWO: UtcDateTime = utc_datetime!(2026-11-26 14:00);
const TWO_MS: i64 = NOW_MS + 6 * 3_600_000;

/// The reminder of `id`, on the clock.
async fn reminder(store: &MemoryTaskStore, id: TaskId) -> Option<PrimitiveDateTime> {
    task(store, id).await.remind.map(|r| r.local_in(&Utc))
}

async fn apply_at_two(store: &MemoryTaskStore, plan: Plan) -> task_actions::Applied {
    task_actions::apply(plan, store, TWO_MS, TODAY, &Utc, &DayRules::default())
        .await
        .unwrap()
}

/// Spec 1291, AC-23 (R-40, R-43): "remind me to …" adds a to-do put off until then, with no due
/// time and no day, wherever the model put the time; "at 5" said at 14:00 is 17:00 today, and the
/// words win over the model's value. ⌘Z removes it.
#[tokio::test]
async fn remind_me_to_adds_a_task_put_off() {
    let thursday = datetime!(2026-12-03 09:00);
    let five = datetime!(2026-11-26 17:00);
    for (said, fields, wanted) in [
        (
            "remind me to call Ana on Thursday",
            json!({"remind": "on Thursday", "remind_iso": "2026-12-03"}),
            thursday,
        ),
        (
            "recuérdame llamar a Ana el jueves",
            json!({"day": "el jueves", "day_iso": "2026-12-03"}),
            thursday,
        ),
        (
            "remind me at 5 to call Ana",
            json!({"due": "at 5", "due_iso": "2026-11-27T05:00"}),
            five,
        ),
        (
            "recuérdame llamar a Ana a las 5",
            json!({"remind": "a las 5", "remind_iso": "2026-11-27T05:00", "due": "a las 5",
                   "due_iso": "2026-11-27T05:00"}),
            five,
        ),
        (
            "recuérdame a las 5: llamar a Ana",
            json!({"remind": "a las 5", "remind_iso": "2026-11-27T05:00"}),
            five,
        ),
        (
            "remind me on Thursday to call Ana at 5",
            json!({"remind": "on Thursday", "remind_iso": "2026-12-03", "due": "at 5",
                   "due_iso": "2026-12-03T17:00"}),
            datetime!(2026-12-03 17:00),
        ),
        (
            "remind me to call Ana on Thursday at 5",
            json!({"day": "on Thursday", "day_iso": "2026-12-03", "remind": "at 5"}),
            datetime!(2026-12-03 17:00),
        ),
        (
            "pon un recordatorio para el viernes: llamar a Ana",
            json!({"day": "para el viernes", "day_iso": "2026-11-27"}),
            datetime!(2026-11-27 09:00),
        ),
    ] {
        let store = MemoryTaskStore::default();
        let mut item = json!({"title": "Call Ana"});
        for (key, value) in fields.as_object().unwrap() {
            item[key] = value.clone();
        }
        let plan = plan_at(
            &store,
            said,
            "add_tasks",
            json!({"tasks": [item]}),
            TWO,
            &[],
        )
        .await
        .unwrap();
        assert!(plan.questions.is_empty(), "{said}: {:?}", plan.questions);
        let applied = apply_at_two(&store, plan).await;
        let id = applied.ids[0];
        assert_eq!(reminder(&store, id).await, Some(wanted), "{said}");
        let added = task(&store, id).await;
        assert_eq!((added.day, added.due), (None, None), "{said}");
        task_actions::undo(applied.undo, &store).await.unwrap();
        assert!(titles(&store).await.is_empty(), "{said}");
    }
}

/// Spec 1291, AC-30 (R-62): a day said with no hour comes back at the hour of Settings, whether the
/// reader took it, only the model could, or the model left it out; so do the choices of a card.
#[tokio::test]
async fn a_day_said_with_no_hour_is_at_the_hour_of_settings() {
    let rules = DayRules {
        no_hour: time!(8:30),
        ..DayRules::default()
    };
    for (said, item, wanted) in [
        (
            "remind me to call Ana on Thursday",
            json!({"title": "Call Ana", "remind": "on Thursday", "remind_iso": "2026-12-03"}),
            datetime!(2026-12-03 08:30),
        ),
        (
            "remind me to call Ana the Thursday after next",
            json!({"title": "Call Ana", "remind": "the Thursday after next",
                   "remind_iso": "2026-12-10"}),
            datetime!(2026-12-10 08:30),
        ),
        (
            "recuérdame llamar a Ana el jueves",
            json!({"title": "Llamar a Ana"}),
            datetime!(2026-12-03 08:30),
        ),
    ] {
        let store = MemoryTaskStore::default();
        let tasks = json!({"tasks": [item]});
        let plan = plan_by(&rules, &store, said, "add_tasks", tasks, TWO, &[]).await;
        let id = apply_at_two(&store, plan.unwrap()).await.ids[0];
        assert_eq!(reminder(&store, id).await, Some(wanted), "{said}");
    }
    let store = MemoryTaskStore::default();
    let tasks = json!({"tasks": [{"title": "Call Ana", "remind": "later"}]});
    let said = "remind me to call Ana later";
    let mut asks = plan_by(&rules, &store, said, "add_tasks", tasks, TWO, &[])
        .await
        .unwrap();
    // "Tomorrow", the fourth.
    asks.answer(3).unwrap();
    let id = apply_at_two(&store, asks).await.ids[0];
    let tomorrow = datetime!(2026-11-27 08:30);
    assert_eq!(reminder(&store, id).await, Some(tomorrow));
}

/// Spec 1291, AC-23 (R-40): a date said as a deadline stays the due date, with a reminder of its
/// own only when one was said too.
#[tokio::test]
async fn a_deadline_in_a_reminder_stays_a_due_date() {
    let friday = date!(2026 - 11 - 27);
    let store = MemoryTaskStore::default();
    let by = plan_at(
        &store,
        "remind me to finish the report by Friday",
        "add_tasks",
        json!({"tasks": [{"title": "Finish the report", "day": "Friday", "day_iso": "2026-11-27"}]}),
        TWO,
        &[],
    )
    .await
    .unwrap();
    let id = apply_at_two(&store, by).await.ids[0];
    let due = Due {
        date: friday,
        time: None,
    };
    assert_eq!(task(&store, id).await.due, Some(due));
    assert_eq!(reminder(&store, id).await, None);

    let both = plan_at(
        &store,
        "remind me tonight to send the slides due Friday at 10",
        "add_tasks",
        json!({"tasks": [{"title": "Send the slides", "remind": "tonight",
                          "remind_iso": "2026-11-26T20:00", "due": "Friday at 10",
                          "due_iso": "2026-11-27T10:00"}]}),
        TWO,
        &[],
    )
    .await
    .unwrap();
    let id = apply_at_two(&store, both).await.ids[0];
    let due = Due {
        date: friday,
        time: Some(time!(10:00)),
    };
    assert_eq!(task(&store, id).await.due, Some(due));
    assert_eq!(
        reminder(&store, id).await,
        Some(datetime!(2026-11-26 20:00))
    );
}

/// Spec 1291, AC-23: a command that asks for no reminder gets none, though the model fills one:
/// its words are the day they were before.
#[tokio::test]
async fn without_remind_me_nothing_is_a_reminder() {
    let store = MemoryTaskStore::default();
    let plan = plan_at(
        &store,
        "add call Ana on Friday",
        "add_tasks",
        json!({"tasks": [{"title": "Call Ana", "remind": "on Friday", "remind_iso": "2026-11-27"}]}),
        TWO,
        &[],
    )
    .await
    .unwrap();
    let id = apply_at_two(&store, plan).await.ids[0];
    let added = task(&store, id).await;
    assert_eq!(
        (added.day, added.remind),
        (Some(date!(2026 - 11 - 27)), None)
    );
}

/// Spec 1291, AC-23 (R-23, R-41): "remind me of the budget" puts that to-do off: its day becomes
/// the reminder's and its due time stays. Two that fit are asked. ⌘Z puts it all back.
#[tokio::test]
async fn remind_me_of_a_task_puts_it_off() {
    let store = MemoryTaskStore::default();
    let budget = add(&store, "Send the budget").await;
    let due = Due {
        date: date!(2026 - 12 - 04),
        time: Some(time!(10:00)),
    };
    let planned = TaskUpdate {
        day: Some(Some(TODAY)),
        due: Some(Some(due)),
        ..TaskUpdate::default()
    };
    store.update(budget, planned).await.unwrap();
    let before = task(&store, budget).await;
    let said = "recuérdame lo del budget mañana a las 8";
    let args = json!({"task": "lo del budget", "remind": "mañana a las 8"});
    let one = plan_at(&store, said, "update_task", args.clone(), TWO, &[])
        .await
        .unwrap();
    assert!(one.questions.is_empty(), "{:?}", one.questions);
    let applied = apply_at_two(&store, one).await;
    let put_off = task(&store, budget).await;
    assert_eq!(put_off.day, Some(date!(2026 - 11 - 27)));
    assert_eq!(put_off.due, Some(due));
    assert_eq!(
        reminder(&store, budget).await,
        Some(datetime!(2026-11-27 08:00))
    );
    task_actions::undo(applied.undo, &store).await.unwrap();
    assert_eq!(task(&store, budget).await, before);

    let other = add(&store, "Print the budget").await;
    let mut two = plan_at(&store, said, "update_task", args, TWO, &[])
        .await
        .unwrap();
    assert!(
        matches!(two.questions.as_slice(), [Question::WhichTask { candidates, .. }] if candidates.len() == 2),
        "{:?}",
        two.questions
    );
    two.answer(1).unwrap();
    apply_at_two(&store, two).await;
    assert_eq!(task(&store, budget).await, before);
    assert!(reminder(&store, other).await.is_some());
}

/// Spec 1291, AC-24 (R-42): "it" is the to-do the app knows; with none, or several, it asks, also
/// when the list has only one. A model that adds a task called "it" adds none.
#[tokio::test]
async fn remind_me_of_it_is_the_one_known_or_asks() {
    let store = MemoryTaskStore::default();
    let budget = add(&store, "Send the budget").await;
    let update = json!({"task": "it", "remind": "el jueves"});
    let new = json!({"tasks": [{"title": "Lo", "remind": "el jueves"}]});
    let said = "recuérdamelo el jueves";

    let alone = plan_at(&store, said, "update_task", update.clone(), TWO, &[])
        .await
        .unwrap();
    assert!(
        matches!(alone.questions.as_slice(), [Question::WhichTask { .. }]),
        "{:?}",
        alone.questions
    );

    let ana = add(&store, "Call Ana").await;
    add(&store, "Book the room").await;
    for (name, args) in [("update_task", update), ("add_tasks", new)] {
        let asked = |plan: &Plan| match plan.questions.as_slice() {
            [Question::WhichTask { candidates, .. }] => candidates.len(),
            other => panic!("{name}: {other:?}"),
        };
        let none = plan_at(&store, said, name, args.clone(), TWO, &[]).await;
        assert_eq!(asked(&none.unwrap()), 3, "{name}");
        let several = plan_at(&store, said, name, args.clone(), TWO, &[budget, ana]).await;
        assert_eq!(asked(&several.unwrap()), 2, "{name}");

        let one = plan_at(&store, said, name, args, TWO, &[ana])
            .await
            .unwrap();
        assert!(one.questions.is_empty(), "{name}: {:?}", one.questions);
        let applied = apply_at_two(&store, one).await;
        assert_eq!(applied.ids, [ana], "{name}");
        assert_eq!(
            reminder(&store, ana).await,
            Some(datetime!(2026-12-03 09:00)),
            "{name}"
        );
        assert_eq!(titles(&store).await.len(), 3, "{name}");
        task_actions::undo(applied.undo, &store).await.unwrap();
    }
}

/// The arguments of `add_tasks` for one new to-do put off to `remind`.
fn new_reminder(title: &str, remind: &str) -> Value {
    json!({"tasks": [{"title": title, "remind": remind}]})
}

/// Spec 1291, AC-26 (R-41): Haiku 5.5 answers "remind me of the budget" with a new to-do, as it did
/// here on 30 December 2026. The to-do on the list is put off, and none is added.
#[tokio::test]
async fn a_new_reminder_of_a_to_do_on_the_list_puts_it_off() {
    for (said, title, remind, on_the_list, at) in [
        (
            "remind me of the budget in half an hour",
            "the budget",
            "in half an hour",
            "Review the budget",
            datetime!(2026-11-26 14:30),
        ),
        (
            "remind me about the report at 5:30",
            "the report",
            "at 5:30",
            "Write the report",
            datetime!(2026-11-26 17:30),
        ),
        (
            "remind me of the tax form on Friday",
            "tax form",
            "on Friday",
            "Send the tax form",
            datetime!(2026-11-27 09:00),
        ),
        (
            "remind me of the slides tonight at 9",
            "the slides",
            "tonight at 9",
            "Prepare the slides",
            datetime!(2026-11-26 21:00),
        ),
        (
            "recuérdame lo del presupuesto en media hora",
            "lo del presupuesto",
            "en media hora",
            "Revisar el presupuesto",
            datetime!(2026-11-26 14:30),
        ),
        (
            "recuérdame lo del informe a las cinco y media",
            "lo del informe",
            "a las cinco y media",
            "Escribir el informe",
            datetime!(2026-11-26 17:30),
        ),
        (
            "recuérdame lo de la renta el viernes",
            "lo de la renta",
            "el viernes",
            "Presentar la renta",
            datetime!(2026-11-27 09:00),
        ),
        (
            "recuérdame lo de las diapositivas esta noche a las 10",
            "lo de las diapositivas",
            "esta noche a las 10",
            "Preparar las diapositivas",
            datetime!(2026-11-26 22:00),
        ),
        // The time first, and a word of courtesy.
        (
            "on Friday remind me of the tax form, please",
            "The tax form",
            "on Friday",
            "Send the tax form",
            datetime!(2026-11-27 09:00),
        ),
        (
            "recuérdame el viernes lo de la renta",
            "La renta",
            "el viernes",
            "Presentar la renta",
            datetime!(2026-11-27 09:00),
        ),
    ] {
        let store = MemoryTaskStore::default();
        let known = add(&store, on_the_list).await;
        add(&store, "Call Ana").await;
        let plan = plan_at(
            &store,
            said,
            "add_tasks",
            new_reminder(title, remind),
            TWO,
            &[],
        )
        .await
        .unwrap();
        assert!(plan.questions.is_empty(), "{said}: {:?}", plan.questions);
        let applied = apply_at_two(&store, plan).await;
        assert_eq!(applied.ids, [known], "{said}");
        assert_eq!(reminder(&store, known).await, Some(at), "{said}");
        assert_eq!(titles(&store).await, [on_the_list, "Call Ana"], "{said}");
    }
}

/// Spec 1291, AC-26 (R-40, R-41): two that fit are asked, and any doubt adds a to-do, as before: the
/// wrong one is never put off.
#[tokio::test]
async fn a_new_reminder_with_any_doubt_adds_a_to_do() {
    let store = MemoryTaskStore::default();
    for title in [
        "Review the budget",
        "Call Ana",
        "Plant the tulips",
        "Llamar al banco",
        "Buy wine for the party",
    ] {
        add(&store, title).await;
    }
    for (said, title, remind) in [
        // "Remind me to": always a new one.
        (
            "remind me to review the budget at 5",
            "Review the budget",
            "at 5",
        ),
        (
            "remind me to ask Ana about the budget at 5",
            "the budget",
            "at 5",
        ),
        ("remind me to call Ana at 5", "Call Ana", "at 5"),
        (
            "recuérdame llamar al banco a las 5",
            "Llamar al banco",
            "a las 5",
        ),
        (
            "recuérdame hablar de lo del banco a las 5",
            "lo del banco",
            "a las 5",
        ),
        // Not on the list, or only a word that starts alike.
        ("remind me of the dentist at 5", "the dentist", "at 5"),
        ("remind me of the plan at 5", "the plan", "at 5"),
        // A to-do that only has the word: the call may be another, and the wine is not the party.
        ("remind me about the call at 5", "the call", "at 5"),
        ("remind me about the party at 8", "the party", "at 8"),
        // Nothing here asks for a reminder as HyperMe reads it.
        (
            "podrías recordarme lo del banco a las 5",
            "lo del banco",
            "a las 5",
        ),
        // Not a known one: "a budget", "calling Ana".
        ("remind me of a budget at 5", "budget", "at 5"),
        ("remind me about calling Ana at 5", "calling Ana", "at 5"),
        // More was said than the title and the time.
        ("remind me of the budget meeting at 5", "the budget", "at 5"),
        (
            "remind me of the budget and the dentist at 5",
            "the budget",
            "at 5",
        ),
        // A deadline, not when to remind.
        (
            "recuérdame lo del banco para el viernes",
            "lo del banco",
            "para el viernes",
        ),
        // No reminder was asked for.
        ("add the budget at 5", "the budget", "at 5"),
    ] {
        let plan = plan_at(
            &store,
            said,
            "add_tasks",
            new_reminder(title, remind),
            TWO,
            &[],
        )
        .await
        .unwrap();
        assert!(matches!(plan.change, Change::Add(_)), "{said}: {plan:?}");
    }
    let said = "remind me of the budget at 5";
    for item in [
        json!({"title": "the budget", "remind": "at 5", "notes": "With Ana"}),
        json!({"title": "the budget", "remind": "at 5", "after": "call Ana"}),
        json!({"title": "the budget"}),
    ] {
        let args = json!({"tasks": [item]});
        let plan = plan_at(&store, said, "add_tasks", args, TWO, &[]).await;
        assert!(matches!(plan.unwrap().change, Change::Add(_)));
    }

    // Two times: the to-do on the list never loses its due time.
    let two_times =
        json!({"tasks": [{"title": "the budget", "remind": "tomorrow at 9", "due": "on Friday"}]});
    let words = "remind me tomorrow at 9 of the budget on Friday";
    let plan = plan_at(&store, words, "add_tasks", two_times, TWO, &[]).await;
    assert!(matches!(plan.unwrap().change, Change::Add(_)));

    add(&store, "Send the budget").await;
    let two = plan_at(
        &store,
        said,
        "add_tasks",
        new_reminder("the budget", "at 5"),
        TWO,
        &[],
    );
    assert!(
        matches!(two.await.unwrap().questions.as_slice(), [Question::WhichTask { candidates, .. }] if candidates.len() == 2)
    );
    // One that is it, and one that may be: asked too.
    for title in ["Write the report", "Send reports to Ana"] {
        add(&store, title).await;
    }
    let args = new_reminder("the report", "at 5");
    let either = plan_at(
        &store,
        "remind me of the report at 5",
        "add_tasks",
        args,
        TWO,
        &[],
    )
    .await;
    assert!(
        matches!(either.unwrap().questions.as_slice(), [Question::WhichTask { candidates, .. }] if candidates.len() == 2)
    );
    // More than the card can list: added, so that nothing is lost.
    for title in ["Print the budget", "Check the budget"] {
        add(&store, title).await;
    }
    let args = new_reminder("the budget", "at 5");
    let many = plan_at(&store, said, "add_tasks", args, TWO, &[]).await;
    assert!(matches!(many.unwrap().change, Change::Add(_)));
}

/// Spec 1291, AC-23, AC-25 (R-43, R-44): a time the model left out that is not clear asks, for each
/// new to-do. With no reminder, a date in a title ("Thursday's demo") may be the one that was meant.
#[tokio::test]
async fn an_unclear_time_the_model_left_out_asks() {
    for (said, titles) in [
        (
            "remind me to prepare Thursday's demo",
            &["Prepare Thursday's demo"][..],
        ),
        (
            "recuérdame preparar la demo del jueves",
            &["Preparar la demo del jueves"],
        ),
        ("remind me on Thursday or Friday to call Ana", &["Call Ana"]),
        ("recuérdame llamar a Ana por la mañana", &["Llamar a Ana"]),
        (
            "recuérdame a las 12 de la noche llamar a Ana",
            &["Llamar a Ana"],
        ),
        ("remind me to cook the rice for 2 hours", &["Cook the rice"]),
        ("remind me to pay the rent on January 5", &["Pay the rent"]),
        (
            "remind me on Thursday to call Ana and buy milk",
            &["Call Ana", "Buy milk"],
        ),
    ] {
        let store = MemoryTaskStore::default();
        let tasks: Vec<Value> = titles.iter().map(|t| json!({"title": t})).collect();
        let args = json!({"tasks": tasks});
        let plan = plan_at(&store, said, "add_tasks", args, TWO, &[])
            .await
            .unwrap();
        let asked = plan
            .questions
            .iter()
            .filter(|q| matches!(q, Question::When { past: false, .. }))
            .count();
        assert_eq!(asked, titles.len(), "{said}: {:?}", plan.questions);
    }
}

/// What a "remind me" command gives, in one line: "26 17:00", or "asks", and "due 27" beside it.
async fn said_back(said: &str, name: &str, args: Value) -> String {
    let store = MemoryTaskStore::default();
    add(&store, "Send the budget").await;
    add(&store, "Print the Monday report").await;
    let mut plan = plan_at(&store, said, name, args, TWO, &[]).await.unwrap();
    let asks = !plan.questions.is_empty();
    while let Some(question) = plan.questions.first() {
        assert!(matches!(question, Question::When { .. }), "{said}");
        plan.answer(0).unwrap();
    }
    let id = apply_at_two(&store, plan).await.ids[0];
    let reminder = reminder(&store, id).await;
    let mut line = match reminder {
        _ if asks => "asks".to_owned(),
        Some(at) => format!("{:02} {:02}:{:02}", at.day(), at.hour(), at.minute()),
        None => "none".to_owned(),
    };
    if let Some(due) = task(&store, id).await.due {
        line += &format!(", due {:02}", due.date.day());
        if let Some(time) = due.time {
            line += &format!(" {:02}:{:02}", time.hour(), time.minute());
        }
    }
    line
}

/// Spec 1291, AC-23 to AC-25 (R-40, R-43, R-44): every time in a "remind me" command is the
/// reminder, the due date or a part of the to-do's name, whatever the model filled; with one left
/// over, or cut short, it asks. Said on Thursday 26 November at 14:00.
#[tokio::test]
async fn every_time_in_a_reminder_is_accounted_for() {
    let title = |title: &str| json!({"title": title});
    let with = |key: &str, words: &str, iso: &str| {
        let mut item = json!({"title": "Call Ana"});
        item[key] = json!(words);
        item[format!("{key}_iso")] = json!(iso);
        item
    };
    let day_and = |day: &str, remind: &str| json!({"title": "Call Ana", "day": day, "day_iso": "2026-12-03", "remind": remind});
    for (said, item, wanted) in [
        // Nothing filled: one clear time is the reminder.
        ("remind me at 5 to call Ana", title("Call Ana"), "26 17:00"),
        (
            "remind me on Thursday to call Ana",
            title("Call Ana"),
            "03 09:00",
        ),
        (
            "remind me in half an hour to call Ana",
            title("Call Ana"),
            "26 14:30",
        ),
        (
            "recuérdame a las 5 llamar a Ana",
            title("Llamar a Ana"),
            "26 17:00",
        ),
        (
            "puedes recordarme el jueves llamar a Ana",
            title("Llamar a Ana"),
            "03 09:00",
        ),
        ("remind me to call Ana", title("Call Ana"), "none"),
        (
            "recuérdame pedir hora en el banco",
            title("Pedir hora en el banco"),
            "none",
        ),
        ("remind me to buy 3 lamps", title("Buy 3 lamps"), "none"),
        (
            "remind me Monday to Friday to call Ana",
            title("Call Ana"),
            "asks",
        ),
        (
            "remind me every Monday to call Ana",
            title("Call Ana"),
            "asks",
        ),
        // Two halves apart, and only one of them.
        (
            "remind me on Thursday to call Ana at 5",
            day_and("on Thursday", "at 5"),
            "03 17:00",
        ),
        (
            "recuérdame el jueves llamar a Ana a las 5",
            day_and("el jueves", "a las 5"),
            "03 17:00",
        ),
        (
            "remind me on Thursday to call Ana at 5",
            with("remind", "at 5", "2026-12-03T17:00"),
            "asks",
        ),
        (
            "remind me to call Ana tomorrow at 5",
            with("remind", "tomorrow", "2026-11-27T17:00"),
            "asks",
        ),
        (
            "remind me tomorrow to prepare Thursday's demo",
            json!({"title": "Prepare Thursday's demo", "remind": "tomorrow"}),
            "27 09:00",
        ),
        (
            "recuérdame mañana preparar la demo del jueves",
            json!({"title": "Preparar la demo del jueves", "remind": "mañana"}),
            "27 09:00",
        ),
        (
            "remind me to call Ana on Thursday at 5",
            json!({"title": "Call Ana on Thursday", "remind": "at 5"}),
            "asks",
        ),
        // The first part of a longer time, and the halves of the day.
        (
            "recuérdame a las 5 menos cuarto llamar a Ana",
            title("Llamar a Ana"),
            "asks",
        ),
        (
            "recuérdame a las 5 y 20 llamar a Ana",
            title("Llamar a Ana"),
            "asks",
        ),
        (
            "recuérdame a las 5 y 20 llamar a Ana",
            with("remind", "a las 5", "2026-11-26T17:20"),
            "asks",
        ),
        (
            "recuérdame mañana a las 8 p.m. llamar a Ana",
            title("Llamar a Ana"),
            "27 20:00",
        ),
        (
            "remind me tomorrow at 8 p.m. to call Ana",
            title("Call Ana"),
            "27 20:00",
        ),
        (
            "remind me at 9 a.m. to call Ana",
            title("Call Ana"),
            "27 09:00",
        ),
        // A time that is not read.
        (
            "remind me at half past five to call Ana",
            title("Call Ana"),
            "asks",
        ),
        (
            "remind me at quarter to 6 to call Ana",
            title("Call Ana"),
            "asks",
        ),
        ("remind me around 5 to call Ana", title("Call Ana"), "asks"),
        ("remind me to call Ana by 5", title("Call Ana"), "asks"),
        (
            "recuérdame a las 17h llamar a Ana",
            title("Llamar a Ana"),
            "asks",
        ),
        (
            "recuérdame el 15 llamar a Ana",
            title("Llamar a Ana"),
            "asks",
        ),
        (
            "recuérdame en un rato llamar a Ana",
            title("Llamar a Ana"),
            "asks",
        ),
        ("remind me in a bit to call Ana", title("Call Ana"), "asks"),
        // A deadline, and words of one that belong to something else.
        (
            "remind me to call Ana by Friday",
            with("remind", "by Friday", "2026-11-27"),
            "none, due 27",
        ),
        (
            "recuérdame comprar pan para cenar mañana",
            with("day", "mañana", "2026-11-27"),
            "27 09:00",
        ),
        (
            "recuérdame llamar a Ana para confirmar el viernes",
            with("day", "el viernes", "2026-11-27"),
            "27 09:00",
        ),
        (
            "remind me to call Ana before lunch tomorrow",
            with("day", "tomorrow", "2026-11-27"),
            "27 09:00",
        ),
        // A time beside the due date: the answer keeps the due date.
        (
            "remind me on Thursday to send the slides due Friday",
            with("due", "Friday", "2026-11-27T00:00"),
            "asks, due 27",
        ),
        (
            "recuérdame el jueves enviar las fotos para el viernes",
            with("due", "el viernes", "2026-11-27T00:00"),
            "asks, due 27",
        ),
        (
            "recuérdame enviar las fotos para el viernes",
            with("due", "el viernes", "2026-11-27T00:00"),
            "none, due 27",
        ),
        // A deadline's hour with no day is the model's, or asks. "Recordatorio … para" is none.
        (
            "recuérdame enviar el informe para las 5",
            with("remind", "para las 5", "2026-11-26T17:00"),
            "none, due 26 17:00",
        ),
        (
            "recuérdame enviar el informe para las 5",
            with("due", "las 5", "2026-11-26T17:00"),
            "none, due 26 17:00",
        ),
        (
            "recuérdame enviar el informe para las 5",
            json!({"title": "Enviar el informe", "remind": "para las 5"}),
            "asks",
        ),
        (
            "recuérdame enviar el informe antes de las 5",
            with("remind", "antes de las 5", "2026-11-26T17:00"),
            "none, due 26 17:00",
        ),
        (
            "recuérdame enviar el informe para las 8",
            with("remind", "para las 8", "2026-11-26T20:00"),
            "none, due 26 20:00",
        ),
        (
            "recuérdame enviar el informe para las 8",
            json!({"title": "Enviar el informe", "remind": "para las 8"}),
            "asks",
        ),
        (
            "recuérdame enviar el informe para mañana a las 8",
            json!({"title": "Enviar el informe", "remind": "para mañana a las 8"}),
            "none, due 27 08:00",
        ),
        (
            "ponme un recordatorio de llamar a Ana para mañana a las 5",
            with("remind", "para mañana a las 5", "2026-11-27T17:00"),
            "27 17:00",
        ),
        (
            "ponme un recordatorio de llamar a Ana para mañana",
            with("remind", "para mañana", "2026-11-27"),
            "27 09:00",
        ),
        // Hours and minutes in words.
        (
            "remind me at five thirty to call Ana",
            with("remind", "at five", "2026-11-26T17:30"),
            "asks",
        ),
        (
            "remind me at five thirty to call Ana",
            with("remind", "at five thirty", "2026-11-26T17:30"),
            "26 17:30",
        ),
        (
            "recuérdame a las cinco y veinticinco llamar a Ana",
            with("remind", "a las cinco", "2026-11-26T17:25"),
            "asks",
        ),
        (
            "recuérdame a las diecisiete llamar a Ana",
            title("Llamar a Ana"),
            "26 17:00",
        ),
        (
            "recuérdame llamar a Ana a las 5 y comprar leche",
            json!({"title": "Llamar a Ana y comprar leche", "remind": "a las 5"}),
            "26 17:00",
        ),
        // A repetition or two times in the model's own words, and an hour its value leaves out.
        (
            "remind me every Monday at 9 to call Ana",
            with("remind", "every Monday at 9", "2026-11-30T09:00"),
            "asks",
        ),
        (
            "recuérdame todos los lunes llamar a Ana",
            with("remind", "todos los lunes", "2026-11-30"),
            "asks",
        ),
        (
            "remind me on Monday and on Friday to call Ana",
            with("remind", "on Monday and on Friday", "2026-11-30"),
            "asks",
        ),
        (
            "remind me at 5 or 6 to call Ana",
            with("remind", "at 5 or 6", "2026-11-26T17:00"),
            "asks",
        ),
        (
            "remind me tomorrow at half past five to call Ana",
            with("remind", "tomorrow at half past five", "2026-11-27"),
            "asks",
        ),
        (
            "recuérdame no llegar tarde",
            title("No llegar tarde"),
            "none",
        ),
    ] {
        let got = said_back(said, "add_tasks", json!({"tasks": [item]})).await;
        assert_eq!(got, wanted, "{said}: {item}");
    }

    let budget = json!({"task": "the budget"});
    let got = said_back("remind me of the budget on Friday", "update_task", budget).await;
    assert_eq!(got, "27 09:00");
    let monday = json!({"task": "the Monday report", "remind": "tomorrow"});
    let said = "remind me of the Monday report tomorrow";
    assert_eq!(said_back(said, "update_task", monday).await, "27 09:00");

    // Two to-dos and a time on the first only: the second asks for its own.
    let store = MemoryTaskStore::default();
    let said = "remind me tomorrow to call Ana and buy milk";
    let args = json!({"tasks": [{"title": "Call Ana", "remind": "tomorrow"},
                                {"title": "Buy milk"}]});
    let plan = plan_at(&store, said, "add_tasks", args, TWO, &[])
        .await
        .unwrap();
    assert!(
        matches!(
            plan.questions.as_slice(),
            [Question::When { at: Some(1), .. }]
        ),
        "{:?}",
        plan.questions
    );
}

/// Spec 1291, AC-23: without "remind me", an hour the model put under `remind` beside a day is not
/// lost: it is the due time, read as due times are.
#[tokio::test]
async fn an_hour_beside_a_day_is_the_due_time() {
    let store = MemoryTaskStore::default();
    let args = json!({"tasks": [{"title": "Call Ana", "day": "on Friday", "day_iso": "2026-11-27",
                                 "remind": "at 17:00"}]});
    let plan = plan_at(
        &store,
        "add call Ana on Friday at 17:00",
        "add_tasks",
        args,
        TWO,
        &[],
    )
    .await
    .unwrap();
    let id = apply_at_two(&store, plan).await.ids[0];
    let due = Due {
        date: date!(2026 - 11 - 27),
        time: Some(time!(17:00)),
    };
    let added = task(&store, id).await;
    assert_eq!((added.due, added.remind), (Some(due), None));
}

/// Spec 1291, AC-24 (R-42): with none known and more to-dos than a card lists, "it" is not counted
/// as a name that fits them all.
#[tokio::test]
async fn it_among_too_many_is_not_known() {
    let store = MemoryTaskStore::default();
    for title in ["Call Ana", "Book the room", "Send the budget", "Buy milk"] {
        add(&store, title).await;
    }
    let args = json!({"task": "it", "remind": "on Thursday"});
    let said = "remind me of it on Thursday";
    let plan = plan_at(&store, said, "update_task", args, TWO, &[]).await;
    assert_eq!(plan, Err(PlanError::WhichIt));
}

/// Spec 1291, AC-25 (R-44): "later", a part of the day already past and words the model did not
/// take from the command open the choices; the answer is the reminder. A new to-do is added with
/// the answer, and one whose choice has passed since is not left on the list.
#[tokio::test]
async fn no_time_in_a_reminder_asks_when() {
    let store = MemoryTaskStore::default();
    let budget = add(&store, "Send the budget").await;
    let five = utc_datetime!(2026-11-26 17:00);
    for (said, remind, is_past) in [
        ("remind me of the budget later", "later", false),
        ("recuérdame lo del budget luego", "luego", false),
        (
            "remind me of the budget this afternoon",
            "this afternoon",
            false,
        ),
        ("remind me of the budget on Friday", "el viernes", false),
        (
            "remind me of the budget today at 3 pm",
            "today at 3 pm",
            true,
        ),
    ] {
        let args = json!({"task": "the budget", "remind": remind});
        let mut plan = plan_at(&store, said, "update_task", args, five, &[])
            .await
            .unwrap();
        let [Question::When { at, past, choices }] = plan.questions.as_slice() else {
            panic!("{said}: {:?}", plan.questions);
        };
        assert_eq!((*at, *past, choices.len()), (None, is_past, 5), "{said}");
        plan.answer(1).unwrap();
        let applied = apply(&store, plan).await;
        assert_eq!(
            reminder(&store, budget).await,
            Some(datetime!(2026-11-26 18:00)),
            "{said}"
        );
        task_actions::undo(applied.undo, &store).await.unwrap();
    }

    let mut new = plan_at(
        &store,
        "remind me to call Ana later",
        "add_tasks",
        json!({"tasks": [{"title": "Call Ana"}]}),
        TWO,
        &[],
    )
    .await
    .unwrap();
    assert!(
        matches!(
            new.questions.as_slice(),
            [Question::When { at: Some(0), .. }]
        ),
        "{:?}",
        new.questions
    );
    new.answer(0).unwrap();
    let late = TWO_MS + 31 * 60_000;
    let refused =
        task_actions::apply(new.clone(), &store, late, TODAY, &Utc, &DayRules::default()).await;
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(titles(&store).await, ["Send the budget"]);
    let id = apply_at_two(&store, new).await.ids[0];
    assert_eq!(
        reminder(&store, id).await,
        Some(datetime!(2026-11-26 14:30))
    );
}

/// Spec 27 R-11: a deadline given only in part keeps the day the rest of the words show, in "remind me"
/// too.
#[tokio::test]
async fn a_deadline_keeps_the_day_worked_out() {
    let store = MemoryTaskStore::default();
    for said in [
        "apunta mandar el informe para el viernes 4",
        "recuérdame mandar el informe para el viernes 4",
    ] {
        let task =
            json!({"title": "Mandar el informe", "due": "el viernes", "due_iso": "2026-12-04"});
        let plan = plan(&store, said, "add_tasks", json!({"tasks": [task]}));
        let plan = plan.await.unwrap();
        assert!(plan.worked_out, "{said}");
        let Change::Add(tasks) = plan.change else {
            panic!("{said}");
        };
        let due = tasks[0].due.map(|due| due.date);
        assert_eq!(due, Some(date!(2026 - 12 - 04)), "{said}");
    }
}

/// Spec 27 R-11, in a reminder: the day the model gave with only a part of its words, wherever it put them.
/// What has no such words beside its weekday, or is another date's, stays as it is read.
#[tokio::test]
async fn a_reminder_keeps_the_day_worked_out() {
    let fourth = datetime!(2026-12-04 09:00);
    let friday = datetime!(2026-11-27 09:00);
    let late = datetime!(2026-12-04 17:00);
    for (said, fields, wanted, worked_out) in [
        (
            "recuérdame llamar a Ana el viernes 4",
            json!({"remind": "el viernes", "remind_iso": "2026-12-04"}),
            fourth,
            true,
        ),
        (
            "recuérdame el viernes 4 llamar a Ana",
            json!({"day": "el viernes", "day_iso": "2026-12-04"}),
            fourth,
            true,
        ),
        (
            "remind me on Friday 4 to call Ana",
            json!({"remind": "on Friday", "remind_iso": "2026-12-04T09:00"}),
            fourth,
            true,
        ),
        (
            "recuérdame el viernes 4 a las 5 llamar a Ana",
            json!({"remind": "el viernes a las 5", "remind_iso": "2026-12-04T17:00"}),
            late,
            true,
        ),
        (
            "recuérdame el viernes 4 llamar a Ana a las 5",
            json!({"day": "el viernes", "day_iso": "2026-12-04", "remind": "a las 5"}),
            late,
            true,
        ),
        // The model's day with no word for it.
        (
            "recuérdame llamar a Ana el viernes",
            json!({"remind": "el viernes", "remind_iso": "2026-12-04"}),
            friday,
            false,
        ),
        (
            "remind me on Friday to buy 4 lamps",
            json!({"remind": "on Friday", "remind_iso": "2026-12-04"}),
            friday,
            false,
        ),
        // No weekday in the reminder's own words.
        (
            "recuérdame a las 9 lo del jueves 3",
            json!({"title": "Lo del jueves 3", "remind": "a las 9",
                   "remind_iso": "2026-12-03T09:00"}),
            datetime!(2026-11-26 21:00),
            false,
        ),
        (
            "recuérdame mañana lo del viernes 4",
            json!({"title": "Lo del viernes 4", "remind": "mañana", "remind_iso": "2026-12-04"}),
            friday,
            false,
        ),
        // The 4th is another thing's day.
        (
            "recuérdame el viernes lo del viernes 4",
            json!({"title": "Lo del viernes 4", "remind": "el viernes",
                   "remind_iso": "2026-11-27", "day": "viernes 4", "day_iso": "2026-12-04"}),
            friday,
            false,
        ),
        (
            "recuérdame el viernes lo del viernes 4",
            json!({"title": "Lo del viernes 4", "remind": "el viernes",
                   "remind_iso": "2026-12-04"}),
            friday,
            false,
        ),
        (
            "recuérdame el viernes la demo del viernes 4",
            json!({"title": "La demo del viernes 4", "remind": "el viernes",
                   "remind_iso": "2026-12-04"}),
            friday,
            false,
        ),
    ] {
        let store = MemoryTaskStore::default();
        let mut item = json!({"title": "Llamar a Ana"});
        for (key, value) in fields.as_object().unwrap() {
            item[key] = value.clone();
        }
        let tasks = json!({"tasks": [item]});
        let plan = plan_at(&store, said, "add_tasks", tasks, TWO, &[]).await;
        let plan = plan.unwrap();
        assert!(plan.questions.is_empty(), "{said}: {:?}", plan.questions);
        assert_eq!(plan.worked_out, worked_out, "{said}");
        let id = apply_at_two(&store, plan).await.ids[0];
        assert_eq!(reminder(&store, id).await, Some(wanted), "{said}");
    }
}

/// Spec 12, R-135: "remember" with a day comes back that day, as "remind me" does, wherever the
/// model put the day; with none it is in Today and does not alert. A deadline stays one.
#[tokio::test]
async fn remember_comes_back_as_remind_me_does() {
    let thursday = datetime!(2026-12-03 09:00);
    let friday = datetime!(2026-11-27 09:00);
    for (said, fields, wanted) in [
        (
            "recuerda llamar a Ana el jueves",
            json!({"day": "el jueves", "day_iso": "2026-12-03"}),
            Some(thursday),
        ),
        (
            "remember to call Ana on Thursday",
            json!({"remind": "on Thursday", "remind_iso": "2026-12-03"}),
            Some(thursday),
        ),
        (
            "recuerda que el viernes entregamos el informe",
            json!({"day": "el viernes", "day_iso": "2026-11-27"}),
            Some(friday),
        ),
        ("recuerda llamar a Ana", json!({}), None),
        (
            "recuerda que hay que mandar las actas antes del viernes",
            json!({"due": "antes del viernes"}),
            None,
        ),
    ] {
        let mut item = fields;
        item["title"] = json!("Llamar a Ana");
        let store = MemoryTaskStore::default();
        let plan = plan(&store, said, "add_tasks", json!({"tasks": [item]})).await;
        let plan = plan.unwrap();
        assert!(plan.questions.is_empty(), "{said}: {:?}", plan.questions);
        let applied = apply(&store, plan).await;
        assert_eq!(reminder(&store, applied.ids[0]).await, wanted, "{said}");
    }
}

/// Spec 922, AC-24a (R-32a): a day the user did not say, which only a look at the calendar could give, is
/// no date of the ready command's to-do, wherever the model puts it. All that kept one are named at once.
#[tokio::test]
async fn a_day_only_the_calendar_knows_is_dropped() {
    let said = "see when the car's check-up is and remind me the day before";
    let mut kept = Vec::new();
    for fields in [
        json!({"day_iso": "2026-12-10"}),
        json!({"day": "10 December", "day_iso": "2026-12-10"}),
        json!({"day": "the day before", "day_iso": "2026-12-10"}),
        json!({"due": "the day before", "due_iso": "2026-12-10"}),
        json!({"remind": "the day before", "remind_iso": "2026-12-10"}),
    ] {
        let (task, _) = one_added(said, "Car's check-up", &fields).await;
        if (task.day, task.due, task.remind) != (None, None, None) {
            kept.push(format!(
                "{fields}: {:?} {:?} {:?}",
                task.day, task.due, task.remind
            ));
        }
    }
    assert!(kept.is_empty(), "{kept:#?}");
}

/// Spec 922, AC-24a (R-32a): with nothing in the words to count "the day before" or "an hour before" from, a
/// reminder asks when, also when its hour is said apart or its day was given as a deadline. What only the
/// selected text says is not in the words.
#[tokio::test]
async fn a_reminder_counted_from_a_day_nobody_said_asks_when() {
    let mut kept = Vec::new();
    for (said, fields) in [
        (
            "see when the car's check-up is and remind me the day before",
            json!({"remind": "the day before", "remind_iso": "2026-12-10"}),
        ),
        (
            "recuérdame esto el día antes",
            json!({"remind": "el día antes", "remind_iso": "2026-12-10"}),
        ),
        (
            "remind me of the trip the day before at 9",
            json!({"remind": "at 9", "remind_iso": "2026-12-10T09:00"}),
        ),
        ("remind me of the trip the day before at 9", json!({})),
        (
            "recuérdame la reunión una hora antes",
            json!({"remind": "una hora antes", "remind_iso": "2026-12-10T16:00"}),
        ),
        (
            "remind me of the meeting 10 minutes before",
            json!({"remind": "10 minutes before", "remind_iso": "2026-12-10T16:50"}),
        ),
        (
            "recuérdame comprar aceite para el día antes del viaje",
            json!({"due": "el día antes del viaje", "due_iso": "2026-12-10"}),
        ),
    ] {
        let (task, questions) = one_added(said, "Lo del viaje", &fields).await;
        let asks = matches!(questions[..], [Question::When { past: false, .. }]);
        if !asks || (task.day, task.due, task.remind) != (None, None, None) {
            kept.push(format!("{said} {fields}: {task:?} {questions:?}"));
        }
    }
    assert!(kept.is_empty(), "{kept:#?}");
}

/// Spec 922, AC-24a (R-32a): the same with no "remind me", wherever the model puts the day, and with an hour
/// said beside it: an hour of no known day is no date.
#[tokio::test]
async fn a_day_counted_from_one_nobody_said_is_no_date() {
    let plain = "add buy oil for the day before the trip";
    let at_nine = "add buy oil the day before the trip at 9";
    let mut kept = Vec::new();
    for (said, fields) in [
        (
            plain,
            json!({"day": "the day before", "day_iso": "2026-12-10"}),
        ),
        (
            plain,
            json!({"due": "the day before the trip", "due_iso": "2026-12-10"}),
        ),
        (
            plain,
            json!({"remind": "the day before the trip", "remind_iso": "2026-12-10"}),
        ),
        (
            at_nine,
            json!({"day": "the day before the trip", "day_iso": "2026-12-10", "remind": "at 9"}),
        ),
        (
            at_nine,
            json!({"due": "at 9", "due_iso": "2026-12-10T09:00"}),
        ),
    ] {
        let (task, _) = one_added(said, "Buy oil", &fields).await;
        if (task.day, task.due) != (None, None) {
            kept.push(format!("{said} {fields}: {:?} {:?}", task.day, task.due));
        }
    }
    assert!(kept.is_empty(), "{kept:#?}");
}

/// Spec 27 R-11, spec 1291 R-43: the day it is counted from is in the words, so the model can count it
/// and its date stands.
#[tokio::test]
async fn a_day_counted_from_one_that_was_said_is_kept() {
    for (said, words, iso, day) in [
        (
            "remind me the day before 11 December to buy oil",
            "the day before 11 December",
            "2026-12-10",
            date!(2026 - 12 - 10),
        ),
        (
            "recuérdame el día antes del 11 de diciembre comprar aceite",
            "el día antes del 11 de diciembre",
            "2026-12-10",
            date!(2026 - 12 - 10),
        ),
        (
            "recuérdame el día antes del martes comprar aceite",
            "el día antes del martes",
            "2026-11-30",
            date!(2026 - 11 - 30),
        ),
    ] {
        let fields = json!({"remind": words, "remind_iso": iso});
        let (task, questions) = one_added(said, "Buy oil", &fields).await;
        assert!(questions.is_empty(), "{said}: {questions:?}");
        let nine = Some(day.with_time(time!(9:00)));
        assert_eq!(task.remind.map(|r| r.local_in(&Utc)), nine, "{said}");
    }
    for (said, words) in [
        (
            "the trip is on 11 December, add buy oil for the day before",
            "the day before",
        ),
        (
            "el viaje es el 11, añade comprar aceite para el día antes",
            "el día antes",
        ),
        (
            "the trip is in two weeks, add buy oil for the day before",
            "the day before",
        ),
    ] {
        let fields = json!({"day": words, "day_iso": "2026-12-10"});
        let (task, _) = one_added(said, "Buy oil", &fields).await;
        assert_eq!(task.day, Some(date!(2026 - 12 - 10)), "{said}");
    }
}

/// Spec 1291, R-43 (`every_time_in_a_reminder_is_accounted_for`): a day said beside the reminder's own words
/// is a time left over, so the reminder asks rather than choose.
#[tokio::test]
async fn a_day_said_apart_from_the_reminder_asks_when() {
    let said = "the check-up is on 11 December, remind me the day before";
    let fields = json!({"remind": "the day before", "remind_iso": "2026-12-10"});
    let (task, questions) = one_added(said, "Car's check-up", &fields).await;
    assert_eq!(task.remind, None);
    assert!(
        matches!(questions[..], [Question::When { .. }]),
        "{questions:?}"
    );
}

/// The one to-do that `said` adds, called `title` with the model's `fields`, and what its card asks.
async fn one_added(said: &str, title: &str, fields: &Value) -> (AddTask, Vec<Question>) {
    let mut item = fields.clone();
    item["title"] = json!(title);
    let store = MemoryTaskStore::default();
    let tasks = json!({"tasks": [item]});
    let plan = plan(&store, said, "add_tasks", tasks).await.unwrap();
    let Change::Add(mut tasks) = plan.change else {
        panic!("{said} {fields}");
    };
    (tasks.remove(0), plan.questions)
}
