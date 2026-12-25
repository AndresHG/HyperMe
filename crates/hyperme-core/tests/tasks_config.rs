//! Tasks slice 4: the `[tasks]` section of the config file. Tests cite
//! `specs/92-daily-tasks/spec.md`.

use std::path::Path;

use hyperme_core::alerts::{MeetingAlerts, Rules};
use hyperme_core::config::{Alerts, Config, ConfigError, DEFAULT_CONFIG};
use hyperme_core::schedule::Schedule;
use hyperme_core::tasks::WeekdaySet;
use time::{SignedDuration, Time, Weekday};

fn parse(text: &str) -> Result<Config, ConfigError> {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml"))
}

fn default_with(from: &str, to: &str) -> String {
    assert!(DEFAULT_CONFIG.contains(from), "no `{from}` in the defaults");
    DEFAULT_CONFIG.replacen(from, to, 1)
}

fn hm(h: u8, m: u8) -> Time {
    Time::from_hms(h, m, 0).unwrap()
}

/// "Day start", "Workday", R-14 and T-1: 04:00, Monday to Friday, three roll-overs, and the
/// morning card from 06:00 with 09:30 as the latest.
#[test]
fn the_task_defaults_are_the_spec_decisions() {
    let tasks = Config::default().tasks;
    let rules = tasks.day_rules();
    assert_eq!(rules.day_start, hm(4, 0));
    assert_eq!(
        rules.workdays,
        WeekdaySet::from_array([
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
            Weekday::Thursday,
            Weekday::Friday,
        ])
    );
    assert_eq!(rules.stale_after, 3);
    assert_eq!(
        tasks.morning(),
        Schedule::OnPresenceAfter {
            from: hm(6, 0),
            latest: hm(9, 30),
            weekdays: rules.workdays,
        }
    );
}

/// The settings are the user's: a Sunday-to-Thursday week, a day that turns over at midnight.
#[test]
fn the_task_settings_can_be_changed() {
    let text = default_with("day_start = \"04:00\"", "day_start = \"00:00\"");
    let text = text.replacen(
        "workdays = [\"mon\", \"tue\", \"wed\", \"thu\", \"fri\"]",
        "workdays = [\"sun\", \"mon\", \"tue\", \"wed\", \"thu\"]",
        1,
    );
    let rules = parse(&text).unwrap().tasks.day_rules();
    assert_eq!(rules.day_start, hm(0, 0));
    assert!(rules.workdays.contains(Weekday::Sunday));
    assert!(!rules.workdays.contains(Weekday::Friday));
}

/// An older file without `[tasks]` still loads, with the defaults.
#[test]
fn a_file_without_the_tasks_section_takes_the_defaults() {
    let start = DEFAULT_CONFIG.find("[tasks]").expect("a [tasks] section");
    let end = DEFAULT_CONFIG[start + 1..]
        .find("\n[")
        .map_or(DEFAULT_CONFIG.len(), |i| start + 1 + i);
    let text = format!("{}{}", &DEFAULT_CONFIG[..start], &DEFAULT_CONFIG[end..]);
    assert!(!text.contains("[tasks]"));
    assert_eq!(parse(&text).unwrap().tasks, Config::default().tasks);
}

/// Values out of range name their key, like the rest of the file.
#[test]
fn bad_task_settings_are_named() {
    let cases = [
        ("day_start = \"04:00\"", "day_start = \"4 am\"", "day_start"),
        (
            "day_start = \"04:00\"",
            "day_start = \"25:00\"",
            "day_start",
        ),
        (
            "workdays = [\"mon\", \"tue\", \"wed\", \"thu\", \"fri\"]",
            "workdays = [\"mon\", \"funday\"]",
            "workdays",
        ),
        (
            "workdays = [\"mon\", \"tue\", \"wed\", \"thu\", \"fri\"]",
            "workdays = []",
            "tasks.workdays",
        ),
        ("stale_after = 3", "stale_after = 0", "tasks.stale_after"),
        ("stale_after = 3", "stale_after = 31", "tasks.stale_after"),
        (
            "morning_latest = \"09:30\"",
            "morning_latest = \"05:00\"",
            "tasks.morning_latest",
        ),
    ];
    for (from, to, key) in cases {
        let err = parse(&default_with(from, to)).unwrap_err().to_string();
        assert!(err.contains(key), "{to}: {err}");
    }
}

// --- `[alerts]` (specs/1291-alerts, slice 7) -----------------------------------------------------

/// The default file with `[alerts]` replaced by `lines`.
fn with_alerts(lines: &str) -> String {
    let start = DEFAULT_CONFIG.find("[alerts]").unwrap();
    let body = &DEFAULT_CONFIG[start + 1..];
    let end = start + 1 + body.find("\n[").unwrap();
    format!(
        "{}{lines}{}",
        &DEFAULT_CONFIG[..start],
        &DEFAULT_CONFIG[end..]
    )
}

/// Spec 1291, AC-30 (R-62): 10 minutes before, as in the calendar, and 9:00; an older file, with no
/// `[alerts]`, has the same.
#[test]
fn the_alert_defaults_are_the_spec_decisions() {
    let decided = Alerts {
        rules: Rules {
            todos: Some(SignedDuration::minutes(10)),
            meetings: MeetingAlerts::Calendar,
        },
        no_hour: hm(9, 0),
    };
    assert_eq!(Config::default().alerts, decided);
    assert_eq!(parse(&with_alerts("")).unwrap().alerts, decided);
}

/// Spec 1291, AC-30 (R-62): each value Settings writes is the one used and the one it shows again.
#[test]
fn each_alert_setting_is_read_as_settings_writes_it() {
    let set = |key: &str, value: &str| {
        let text = hyperme_core::config::set_value(&with_alerts(""), "alerts", key, value);
        parse(&text.unwrap()).unwrap()
    };
    for minutes in ["0", "5", "10", "15", "30"] {
        let alerts = set("todos", minutes).alerts;
        let lead = SignedDuration::minutes(minutes.parse().unwrap());
        assert_eq!(alerts.rules.todos, Some(lead));
        assert_eq!(alerts.todos_text(), minutes);
    }
    let off = set("todos", "\"off\"").alerts;
    assert_eq!((off.rules.todos, off.todos_text().as_str()), (None, "off"));
    for (word, meetings) in [
        ("calendar", MeetingAlerts::Calendar),
        ("join", MeetingAlerts::JoinOnly),
        ("off", MeetingAlerts::Off),
    ] {
        let alerts = set("meetings", &format!("{word:?}")).alerts;
        assert_eq!(alerts.rules.meetings, meetings);
        assert_eq!(alerts.meetings_text(), word);
    }
    let config = set("no_hour", "\"08:00\"");
    assert_eq!(config.alerts.no_hour_text(), "08:00");
    assert_eq!(config.day_rules().no_hour, hm(8, 0));
}

/// Spec 1291, AC-30: a value a hand wrote wrong counts as its default, and the others are followed;
/// refusing the file would silence every alert.
#[test]
fn a_bad_alert_value_never_refuses_the_file() {
    for bad in ["7", "-10", "\"never\"", "true", "[10]", "1.5"] {
        let text = with_alerts(&format!("[alerts]\ntodos = {bad}\nmeetings = \"join\"\n"));
        let alerts = parse(&text).unwrap().alerts;
        assert_eq!(alerts.todos_text(), "10", "{bad}");
        assert_eq!(alerts.meetings_text(), "join", "{bad}");
    }
    let text = with_alerts("[alerts]\nmeetings = 2\nno_hour = \"9\"\ntodos = \"off\"\n");
    let config = parse(&text).unwrap();
    let alerts = config.alerts;
    assert_eq!(alerts.meetings_text(), "calendar");
    assert_eq!(alerts.no_hour_text(), "09:00");
    assert_eq!(alerts.todos_text(), "off");
    let warned: Vec<_> = config.unknown_keys().iter().map(|k| &k.key).collect();
    assert_eq!(warned, ["alerts.meetings", "alerts.no_hour"]);
    let line = config.unknown_keys()[0].to_string();
    assert!(line.contains("cannot read; its default is used"), "{line}");
}

/// Spec 1291, AC-30: a slip in the name of a row, or of the section, is a warning. Elsewhere it
/// refuses the file (#327), which here would silence every alert.
#[test]
fn a_misspelt_alert_setting_warns_and_silences_nothing() {
    for (lines, key, hour) in [
        (
            "[alerts]\ntodo = 5\nno_hour = \"08:00\"\n",
            "alerts.todo",
            "08:00",
        ),
        ("[alert]\ntodos = 5\n", "alert", "09:00"),
    ] {
        let config = parse(&with_alerts(lines)).unwrap();
        assert_eq!(config.alerts.todos_text(), "10", "{key}");
        assert_eq!(config.alerts.no_hour_text(), hour, "{key}");
        let warned: Vec<_> = config.unknown_keys().iter().map(|k| &k.key).collect();
        assert_eq!(warned, [key]);
    }
}
