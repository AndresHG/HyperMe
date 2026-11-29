//! Spec 235 slice 1: the numbers a dictation adds to the daily totals, computed in the core.

use hyperme_core::usage::{CommandOutcome, speaking_ms, words_changed};

/// AC-1 (R-1): cleanup's changes are counted in words; case and punctuation alone are not a
/// change, a filler removed or a word replaced is.
#[test]
fn words_changed_counts_word_edits_not_punctuation() {
    assert_eq!(words_changed("hello world", "Hello, world."), 0);
    assert_eq!(words_changed("um so I think we go", "So I think we go."), 1);
    assert_eq!(words_changed("send it tomorow", "Send it tomorrow."), 1);
    assert_eq!(words_changed("", "Hi."), 1);
    assert_eq!(words_changed("a b c", ""), 3);
    assert_eq!(words_changed("uno dos tres", "uno, dos y tres"), 1);
}

/// A dictation far longer than any real one is still counted, without a quadratic table.
#[test]
fn words_changed_stays_cheap_on_huge_texts() {
    let long: String = "word ".repeat(20_000);
    let longer = format!("{long} extra more");
    let started = std::time::Instant::now();
    assert_eq!(words_changed(&long, &longer), 2);
    assert!(started.elapsed().as_millis() < 200);
}

/// R-1: speaking time is the audio's length, at the microphone's rate.
#[test]
fn speaking_ms_is_the_audio_length() {
    assert_eq!(speaking_ms(24_000, 24_000), 1_000);
    assert_eq!(speaking_ms(36_000, 24_000), 1_500);
    assert_eq!(speaking_ms(10, 0), 0);
}

/// Spec 27 R-28: the six outcomes, in the Commands page's order and words.
#[test]
fn six_command_outcomes_in_order() {
    let labels: Vec<&str> = CommandOutcome::ALL.iter().map(|o| o.label()).collect();
    assert_eq!(
        labels,
        [
            "Done",
            "Confirmed",
            "Dropped",
            "Undone",
            "Failed",
            "Took too long"
        ]
    );
}

mod reading {
    use hyperme_core::usage::{
        DayApps, GRID_WEEKS, HistoryWeek, Insights, UsageDay, insights, seconds_saved,
        speaking_speed, streaks,
    };
    use time::{Date, Duration, Month, Weekday};

    fn day(d: Date, words: u64, speaking_ms: u64, commands: u64) -> UsageDay {
        UsageDay {
            day: d,
            dictations: u64::from(words > 0),
            words,
            speaking_ms,
            replacements: 1,
            cleanup_words: 2,
            commands: [commands, 0, 0, 0, 0, 0],
            questions: 1,
        }
    }

    /// Sunday 29 November 2026.
    fn today() -> Date {
        Date::from_calendar_date(2026, Month::November, 29).unwrap()
    }

    fn ago(n: i64) -> Date {
        today() - Duration::days(n)
    }

    /// AC-6 (R-10): 40 words a minute less speaking time, never below zero; the same function
    /// the Home page's number uses.
    #[test]
    fn time_saved_is_typing_at_40_wpm_less_speaking() {
        assert_eq!(seconds_saved(400, 60_000), 540);
        assert_eq!(seconds_saved(10, 60_000), 0);
        assert_eq!(seconds_saved(0, 0), 0);
    }

    /// AC-7 (R-11): speaking speed shows only from 200 words, rounded to a whole number.
    #[test]
    fn speaking_speed_needs_200_words() {
        assert_eq!(speaking_speed(150, 60_000), None);
        assert_eq!(speaking_speed(200, 60_000), Some(200));
        assert_eq!(speaking_speed(250, 100_000), Some(150));
        assert_eq!(speaking_speed(1000, 0), None);
    }

    /// AC-6 (R-9): a streak ends today or yesterday; a gap breaks it; a command alone keeps
    /// a day; the longest run anywhere is kept.
    #[test]
    fn streaks_count_consecutive_active_days() {
        let mut days = vec![];
        for n in (10..=14).rev() {
            days.push(day(ago(n), 50, 10_000, 0)); // five days, the longest
        }
        days.push(day(ago(3), 0, 0, 2)); // commands only
        days.push(day(ago(2), 20, 5_000, 0));
        days.push(day(ago(1), 20, 5_000, 0));
        let s = streaks(&days, today());
        assert_eq!(
            (s.current, s.longest),
            (3, 5),
            "a run ending yesterday counts"
        );

        days.push(day(today(), 5, 1_000, 0));
        assert_eq!(streaks(&days, today()).current, 4);

        let old: Vec<UsageDay> = days.iter().copied().filter(|d| d.day <= ago(2)).collect();
        let s = streaks(&old, today());
        assert_eq!(
            (s.current, s.longest),
            (0, 5),
            "a gap at yesterday breaks it"
        );

        // A row with nothing finished is no activity.
        let empty = vec![UsageDay {
            questions: 3,
            ..day(today(), 0, 0, 0)
        }];
        assert_eq!(streaks(&empty, today()).current, 0);
    }

    fn sample() -> Vec<UsageDay> {
        vec![
            day(ago(400), 1000, 300_000, 0),
            day(ago(40), 300, 60_000, 1),
            day(ago(6), 100, 20_000, 2), // Monday 23 November: this week
            day(ago(1), 200, 40_000, 0),
            day(today(), 50, 10_000, 3),
        ]
    }

    fn week() -> HistoryWeek {
        HistoryWeek {
            words: 350,
            seconds_saved: 391,
        }
    }

    fn read(page: u32) -> Insights {
        let apps = vec![("Mail".to_owned(), 300), ("Slack".to_owned(), 50)];
        let day_apps = vec![DayApps {
            day: today(),
            apps: vec![("Slack".to_owned(), 30), ("Mail".to_owned(), 20)],
        }];
        insights(&sample(), today(), page, week(), apps, &day_apps, (2, 9))
    }

    /// AC-6 (R-8, R-10, R-11): every number against a hand count. The week's words and time
    /// saved are the Home page's numbers, passed through unchanged.
    #[test]
    fn insights_match_a_hand_count() {
        let i = read(0);
        assert_eq!(i.words_week, 350);
        assert_eq!(i.seconds_saved_week, 391);
        assert_eq!(i.words_all, 1650);
        let saved_all: i64 = sample()
            .iter()
            .map(|d| seconds_saved(d.words, d.speaking_ms))
            .sum();
        assert_eq!(i.seconds_saved_all, saved_all);
        // Last 30 days: 350 words over 70 s.
        assert_eq!(i.speaking_speed, Some(300));
        assert_eq!((i.streak.current, i.streak.longest), (2, 2));
        assert_eq!(i.commands_week, [5, 0, 0, 0, 0, 0]);
        assert_eq!(i.commands_all, [6, 0, 0, 0, 0, 0]);
        assert_eq!((i.questions_week, i.questions_all), (3, 5));
        assert_eq!((i.tasks_week, i.tasks_all), (2, 9));
        assert_eq!((i.replacements_week, i.cleanup_words_week), (3, 6));
        assert_eq!(
            i.top_apps,
            [("Mail".to_owned(), 300), ("Slack".to_owned(), 50)]
        );
    }

    /// R-8: 26 weeks, Monday first, ending with this week; each day with its words, commands
    /// and top app; earlier pages go back 26 weeks at a time while totals reach that far.
    #[test]
    fn the_grid_is_26_weeks_monday_first() {
        let i = read(0);
        assert_eq!(i.grid.len(), GRID_WEEKS * 7);
        let first = i.grid[0].day;
        assert_eq!(first.weekday(), Weekday::Monday);
        assert_eq!(i.grid.last().unwrap().day, today(), "Sunday ends the week");
        let cell = i.grid.iter().find(|c| c.day == today()).unwrap();
        assert_eq!((cell.words, cell.commands), (50, 3));
        assert_eq!(cell.top_app.as_deref(), Some("Slack"));
        let quiet = i.grid.iter().find(|c| c.day == ago(2)).unwrap();
        assert_eq!((quiet.words, quiet.top_app.as_deref()), (0, None));
        assert!(i.earlier, "the day 400 days ago is on an earlier page");

        let back = read(1);
        assert_eq!(back.grid[0].day, first - Duration::weeks(GRID_WEEKS as i64));
        assert!(back.earlier, "400 days ago is two pages back");
        let further = read(2);
        assert!(!further.earlier);
        assert!(
            further
                .grid
                .iter()
                .any(|c| c.day == ago(400) && c.words == 1000)
        );
    }

    /// A page number from the page far past any date (a `u32`) never panics: the grid stops at
    /// the earliest page dates allow, with nothing earlier.
    #[test]
    fn a_huge_page_never_panics() {
        for page in [5_000, 1_000_000, u32::MAX] {
            let i = insights(&sample(), today(), page, week(), vec![], &[], (0, 0));
            assert_eq!(i.grid.len(), GRID_WEEKS * 7);
            assert!(!i.earlier);
        }
    }

    /// R-12: nothing yet is zeros and no speed, never a panic.
    #[test]
    fn an_empty_store_reads_as_zeros() {
        let i = insights(&[], today(), 0, HistoryWeek::default(), vec![], &[], (0, 0));
        assert_eq!(i.words_all, 0);
        assert_eq!(i.speaking_speed, None);
        assert_eq!(i.streak.current, 0);
        assert!(!i.earlier);
        assert_eq!(i.grid.len(), GRID_WEEKS * 7);
    }
}
