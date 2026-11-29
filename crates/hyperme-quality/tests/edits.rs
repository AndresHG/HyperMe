//! Voice edits in the harness (specs/151-voice-edits, AC-9): the set loads, the checks a program
//! can make (language, shape) hold, and a run goes through the app's edit path with a fake
//! editor. No model is called.

use std::path::Path;

use hyperme_core::edit::{Answer, MARKER};
use hyperme_core::traits::{CleanupProvider, Error, TextEditor};
use hyperme_quality::edits::{self, EditSample, Edited, language};
use hyperme_quality::set::{self, Lang};

/// Answers each edit with a fixed text, as a model would stream it.
struct Fixed(&'static str);

impl CleanupProvider for Fixed {
    async fn warm(&self) -> Result<(), Error> {
        Ok(())
    }
    async fn clean(
        &self,
        _: &str,
        _: Option<&str>,
        _: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        Ok(())
    }
}

impl TextEditor for Fixed {
    async fn edit(
        &self,
        _: &str,
        _: &str,
        _: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        on_text(self.0);
        Ok(())
    }
}

fn sample(selection: &str, language: Option<Lang>, keeps_shape: bool) -> EditSample {
    EditSample {
        id: "t".into(),
        instruction: "x".into(),
        selection: selection.into(),
        language,
        keeps_shape,
    }
}

fn edited(sample: EditSample, text: &str) -> Edited {
    Edited {
        answer: Ok(Answer::Text(text.into())),
        sample,
        first_ms: Some(1),
        total_ms: 2,
        via: None,
    }
}

/// AC-9: the invented set in the repository loads, has at least 30 edits, both languages,
/// translations both ways, mixed-language pairs, and passes the privacy location check.
#[test]
fn ac9_the_invented_edit_set_loads() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("sets/edits");
    set::check_location(&dir).unwrap();
    let samples = edits::load(&dir, &[]).unwrap();
    assert!(samples.len() >= 30, "{}", samples.len());
    let has = |prefix: &str| samples.iter().any(|s| s.id.starts_with(prefix));
    for prefix in [
        "en-",
        "es-",
        "mixed-",
        "en-translate",
        "es-translate",
        "en-list",
    ] {
        assert!(has(prefix), "{prefix}");
    }
    assert!(samples.iter().any(|s| s.language == Some(Lang::Es)));
    assert!(samples.iter().any(|s| !s.keeps_shape));
    let only = edits::load(&dir, &["es-list-1".to_owned()]).unwrap();
    assert_eq!(only.len(), 1);
    assert!(
        edits::parse(
            r#"[{"id":"a","instruction":"x","selection":"y","language":"fr"}]"#,
            &[]
        )
        .is_err()
    );
}

/// AC-9: every other edit keeps the selection's language; a translation lands in the asked one.
#[test]
fn ac9_language_is_kept_or_the_asked_one() {
    assert_eq!(
        language("Te mando el contrato mañana por la mañana."),
        Some(Lang::Es)
    );
    assert_eq!(
        language("I will send you the contract tomorrow."),
        Some(Lang::En)
    );
    assert_eq!(language("OK"), None);
    let es = "Te mando el contrato mañana por la mañana.";
    let en = "I will send you the contract tomorrow.";
    assert_eq!(edited(sample(es, None, true), es).language_ok(), Some(true));
    assert_eq!(
        edited(sample(es, None, true), en).language_ok(),
        Some(false)
    );
    assert_eq!(
        edited(sample(es, Some(Lang::En), true), en).language_ok(),
        Some(true)
    );
}

/// AC-9 (R-14): line breaks and list markers survive, unless the sample changes the shape.
#[test]
fn ac9_line_breaks_and_list_markers_are_checked() {
    let s = "- one thing\n- another";
    assert_eq!(
        edited(sample(s, None, true), "- One.\n- Two.").shape_ok(),
        Some(true)
    );
    assert_eq!(
        edited(sample(s, None, true), "One and two.").shape_ok(),
        Some(false)
    );
    assert_eq!(
        edited(sample("1. a\n2. b", None, true), "1. A\n2. B").shape_ok(),
        Some(true)
    );
    assert_eq!(
        edited(sample("a, b", None, false), "- a\n- b").shape_ok(),
        None
    );
}

/// AC-9, AC-10: a run fits each answer through the app's own rules and times it; the report
/// leaves the owner's verdict blank.
#[tokio::test]
async fn ac9_a_run_fits_answers_and_reports_them() {
    let samples = vec![sample("  A long one.\n", None, true)];
    let results = edits::run(&Fixed("\"Short.\""), &samples, None, |_| {}).await;
    assert_eq!(results[0].answer, Ok(Answer::Text("  Short.\n".into())));
    let not = edits::run(&Fixed(MARKER), &samples, None, |_| {}).await;
    assert_eq!(not[0].answer, Ok(Answer::NotAnEdit));
    let report = edits::markdown(&results, "## Edits");
    assert!(report.contains("| 1 | 1 | 0 | 0 |"), "{report}");
    assert!(report.contains("Right? (owner)"));
    assert!(edits::texts(&not).contains("(not an edit)"));
}
