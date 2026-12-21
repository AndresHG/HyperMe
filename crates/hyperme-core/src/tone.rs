//! Tone per app (issue 219): the cleanup's style follows the app the text goes into, from its
//! name alone, which is already inside the privacy boundary. Casual in chat, formal in mail,
//! lists and paragraphs in notes, and no rewriting in code editors and terminals.
//!
//! As in Wispr Flow's styles (docs.wisprflow.ai, "How to setup Flow Styles", read 27 November
//! 2026), a style changes capitals, punctuation and line breaks, never the words. The defaults
//! live here; a later version lets the user change them in Settings.

/// How text is shaped for the app in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStyle {
    /// Slack, WhatsApp, Messages ...: casual, no full stop after a short message.
    Chat,
    /// Mail, Outlook ...: formal, greeting and sign-off on their own lines, paragraphs.
    Mail,
    /// Notes, Notion, Obsidian ...: lists and paragraphs.
    Notes,
    /// Code editors: hesitations out, nothing else changed, no formatting.
    Code,
    /// Terminals: as code, and never a line break, which a shell could run.
    Terminal,
    /// Any other app, or none known: the fixed prompt's rules only.
    Other,
}

/// App names as macOS shows them (`localizedName`), lower case.
const CHAT: &[&str] = &[
    "slack",
    "whatsapp",
    "messages",
    "telegram",
    "discord",
    "signal",
    "microsoft teams",
    "teams",
    "messenger",
    "beeper",
    "element",
    "zoom",
];
const MAIL: &[&str] = &[
    "mail",
    "microsoft outlook",
    "outlook",
    "spark",
    "spark desktop",
    "superhuman",
    "airmail",
    "mimestream",
    "thunderbird",
    "missive",
    "canary mail",
    "hey",
];
const NOTES: &[&str] = &[
    "notes",
    "notion",
    "obsidian",
    "bear",
    "craft",
    "pages",
    "microsoft word",
    "word",
    "textedit",
    "linear",
    "apple notes",
    "logseq",
    "things",
    "reminders",
];
const CODE: &[&str] = &[
    "code",
    "visual studio code",
    "visual studio code - insiders",
    "cursor",
    "windsurf",
    "zed",
    "xcode",
    "sublime text",
    "nova",
    "bbedit",
    "fleet",
    "android studio",
    "intellij idea",
    "pycharm",
    "webstorm",
    "rustrover",
    "goland",
    "clion",
    "rider",
    "phpstorm",
    "datagrip",
];
const TERMINAL: &[&str] = &[
    "terminal",
    "iterm",
    "iterm2",
    "warp",
    "ghostty",
    "alacritty",
    "kitty",
    "wezterm",
    "tabby",
    "hyper",
];

impl AppStyle {
    /// The style for the app named `app`, as the frontmost app reports it. Unknown is `Other`.
    pub fn for_app(app: Option<&str>) -> AppStyle {
        let Some(name) = app.map(|a| a.trim().to_lowercase()) else {
            return AppStyle::Other;
        };
        let name = name.as_str();
        let table: [(&[&str], AppStyle); 5] = [
            (TERMINAL, AppStyle::Terminal),
            (CODE, AppStyle::Code),
            (CHAT, AppStyle::Chat),
            (MAIL, AppStyle::Mail),
            (NOTES, AppStyle::Notes),
        ];
        table
            .iter()
            .find(|(names, _)| names.contains(&name))
            .map(|&(_, style)| style)
            // JetBrains apps add the edition: "IntelliJ IDEA Ultimate", "PyCharm CE".
            .or_else(|| {
                CODE.iter()
                    .any(|c| c.len() > 4 && name.starts_with(c))
                    .then_some(AppStyle::Code)
            })
            .unwrap_or(AppStyle::Other)
    }

    /// The last line of the cleanup prompt for this style and `app`: where the text goes and
    /// how to shape it. Always after the fixed prompt and the dictionary, so their start stays
    /// the same for every app and a provider's prompt cache keeps working.
    pub fn prompt_line(self, app: &str) -> String {
        let how = match self {
            AppStyle::Chat => {
                "a chat app. Keep the tone casual: capitals as usual, lighter punctuation, \
                 no full stop at the end of a short message, and no greeting or sign-off \
                 lines unless they were said."
            }
            AppStyle::Mail => {
                "an email. Keep the tone formal: full punctuation and capitals. When a \
                 greeting (Hi Ana, Hola Ana) was said, put it on its own line ending in a \
                 comma, even when the speaker ran it into the first sentence, and start the \
                 next line with a capital. When a sign-off (Thanks, Un saludo) was said, put \
                 it on its own line with the name alone under it, with no full stop. Separate \
                 topics into paragraphs. Never add a greeting or sign-off that was not said."
            }
            AppStyle::Notes => "a notes app. Use lists and paragraphs where they help the reading.",
            AppStyle::Code => {
                "a code editor. Do not rewrite: remove only hesitations and false starts, \
                 keep code words, file names and commands exactly as said, and add no lists, \
                 line breaks or other formatting."
            }
            AppStyle::Terminal => {
                "a terminal. Do not rewrite: remove only hesitations and false starts, keep \
                 commands, flags and file names exactly as said, and output a single line \
                 with no lists, line breaks or full stop at the end."
            }
            AppStyle::Other => return format!("\n\nThe text will be pasted into {app}."),
        };
        format!("\n\nThe text will be pasted into {app}, {how}")
    }

    /// Shapes the cleaned text after the model, where a rule is certain enough to need no
    /// model: list markers made plain (`- `), extra blank lines dropped, a long line laid out
    /// in paragraphs outside code editors and terminals, a terminal's text on one line, and a
    /// chat message's final full stop dropped when it is one short paragraph.
    pub fn finish(self, text: &str) -> String {
        let mut lines: Vec<String> = Vec::new();
        for line in text.trim().lines() {
            let line = line.trim_end();
            let indent = line.len() - line.trim_start().len();
            let body = line.trim_start();
            let body = ["* ", "• ", "· ", "– "]
                .iter()
                .find_map(|m| body.strip_prefix(m))
                .map_or_else(
                    || body.to_owned(),
                    |rest| format!("- {}", rest.trim_start()),
                );
            let body = body.replace("**", "");
            if body.is_empty() && lines.last().is_none_or(String::is_empty) {
                continue;
            }
            lines.push(format!("{}{body}", &line[..indent]));
        }
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        even_lists(&mut lines);
        if !matches!(self, AppStyle::Code | AppStyle::Terminal) {
            lines = lines.into_iter().flat_map(paragraphs).collect();
        }
        match self {
            AppStyle::Terminal => {
                let line = lines
                    .iter()
                    .map(|l| l.trim().trim_start_matches("- "))
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                // A shell takes a final full stop as part of the command.
                match line.strip_suffix('.') {
                    Some(rest) if !rest.ends_with('.') => rest.to_owned(),
                    _ => line,
                }
            }
            AppStyle::Mail => {
                // "Thanks," then "Peter.": a name under a sign-off takes no full stop.
                let n = lines.len();
                if n >= 2
                    && lines[n - 2].ends_with(',')
                    && let Some(name) = lines[n - 1].strip_suffix('.')
                    && !name.is_empty()
                    && name.split_whitespace().count() <= 3
                    && name
                        .split_whitespace()
                        .all(|w| w.starts_with(char::is_uppercase))
                {
                    lines[n - 1] = name.to_owned();
                }
                lines.join("\n")
            }
            AppStyle::Chat if lines.len() == 1 => {
                let line = &lines[0];
                let sentences = line.matches(['.', '!', '?']).count();
                match line.strip_suffix('.') {
                    Some(rest) if sentences <= 2 && !rest.ends_with('.') => rest.to_owned(),
                    _ => line.clone(),
                }
            }
            _ => lines.join("\n"),
        }
    }
}

/// From this many words a prose line is laid out in paragraphs (issue 1179). The cleanup
/// models rarely break a long dictation themselves: on 90 long dictations the default one
/// broke 6 in 100 of the places the owner's approved references do.
const PARAGRAPH_WORDS: usize = 60;
/// A paragraph that holds this many words ends before a turn: a sentence that opens with a
/// [`TURN_WORDS`] word or a Spanish question, or one after a question.
const PARAGRAPH_TURN: usize = 30;
/// A paragraph that holds this many words ends at the next sentence.
const PARAGRAPH_MOST: usize = 60;
/// No break leaves fewer words than this after it.
const PARAGRAPH_TAIL: usize = 25;

/// Words that open a new turn of what is said, in English and Spanish, lower case.
const TURN_WORDS: &[&str] = &[
    "also",
    "but",
    "so",
    "then",
    "now",
    "anyway",
    "however",
    "another",
    "finally",
    "next",
    "additionally",
    "okay",
    "ok",
    "by the way",
    "on the other hand",
    "and then",
    "the other thing",
    "one more thing",
    "in any case",
    "lastly",
    "first",
    "second",
    "third",
    "además",
    "por otro lado",
    "entonces",
    "luego",
    "después",
    "bueno",
    "pero",
    "otra cosa",
    "por último",
    "finalmente",
    "y luego",
    "vale",
    "ahora",
    "también",
    "por cierto",
    "en cualquier caso",
    "y también",
    "otro tema",
    "lo otro",
    "sin embargo",
    "así que",
    "primero",
    "segundo",
    "tercero",
];

/// Titles whose full stop never ends a sentence.
const TITLES: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "st", "vs", "sr", "sra", "srta", "dña", "ud", "uds",
];

/// The sentences of a line: each ends in `.`, `?`, `!` or `…` followed by a space and a word
/// that starts with a capital, a digit, `¿`, `¡` or a quote.
fn sentences(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = line.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if !matches!(c, '.' | '?' | '!' | '…') || !chars.peek().is_some_and(|(_, n)| *n == ' ') {
            continue;
        }
        let end = at + c.len_utf8();
        let next = line[end..].trim_start();
        let opens = next.chars().next().is_some_and(|n| {
            n.is_uppercase() || n.is_ascii_digit() || matches!(n, '¿' | '¡' | '"' | '“')
        });
        let word = line[start..at]
            .rsplit(' ')
            .next()
            .unwrap_or_default()
            .trim_start_matches(|w: char| !w.is_alphanumeric())
            .to_lowercase();
        // "Mr.", an initial ("J."), a dotted abbreviation ("e.g.", "U.S."), or "No. 5".
        let short = c == '.'
            && (TITLES.contains(&word.as_str())
                || word.chars().count() == 1
                || word.contains('.')
                || (word == "no" && next.starts_with(|n: char| n.is_ascii_digit())));
        if opens && !short {
            out.push(line[start..end].trim());
            start = line.len() - next.len();
        }
    }
    out.push(line[start..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// Whether a sentence opens a new turn (see [`PARAGRAPH_TURN`]).
fn turns(sentence: &str) -> bool {
    let start = sentence
        .trim_start_matches(['¿', '¡', '"', '“'])
        .to_lowercase();
    sentence.starts_with('¿')
        || TURN_WORDS.iter().any(|w| {
            start
                .strip_prefix(w)
                .is_some_and(|rest| rest.starts_with([' ', ',']))
        })
}

/// A long prose line as paragraphs with a blank line between them (issue 1179); any other
/// line as it is. Only whitespace changes.
fn paragraphs(line: String) -> Vec<String> {
    let count = |s: &str| s.split_whitespace().count();
    // An indented line keeps its indent: it is left as it is.
    if item(&line).is_some()
        || line.starts_with(char::is_whitespace)
        || count(&line) < PARAGRAPH_WORDS
    {
        return vec![line];
    }
    let all = sentences(&line);
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    let mut held = 0;
    for (i, &sentence) in all.iter().enumerate() {
        let rest: usize = all[i..].iter().map(|s| count(s)).sum();
        let after_question = parts
            .last()
            .and_then(|p| p.last())
            .is_some_and(|s| s.ends_with('?'));
        // `held` is 0 only at a paragraph's first sentence, which the sizes below never break.
        if rest >= PARAGRAPH_TAIL
            && (held >= PARAGRAPH_MOST
                || (held >= PARAGRAPH_TURN && (turns(sentence) || after_question)))
        {
            parts.push(Vec::new());
            held = 0;
        }
        if let Some(part) = parts.last_mut() {
            part.push(sentence);
        }
        held += count(sentence);
    }
    if parts.len() == 1 {
        // No break: the line as it came, spacing and all.
        return vec![line];
    }
    let mut out = Vec::new();
    for part in parts {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(part.join(" "));
    }
    out
}

/// The list item a line holds, after its `- ` or `1.` marker, if it is one.
fn item(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix("- ") {
        return Some(rest);
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    (digits > 0)
        .then(|| line[digits..].strip_prefix(". "))
        .flatten()
}

/// Lists made even, which the model does not always do: no blank line between a lead-in and
/// its first item, and one ending for every item of a list. Items of three words or fewer end
/// with nothing; longer ones end with a full stop when any of them has one.
fn even_lists(lines: &mut Vec<String>) {
    let mut at = 1;
    while at + 1 < lines.len() {
        if lines[at].is_empty() && lines[at - 1].ends_with(':') && item(&lines[at + 1]).is_some() {
            lines.remove(at);
        } else {
            at += 1;
        }
    }
    let mut start = 0;
    while start < lines.len() {
        let end = (start..lines.len())
            .find(|&i| item(&lines[i]).is_none())
            .unwrap_or(lines.len());
        if end > start + 1 {
            let block = &mut lines[start..end];
            let short = block
                .iter()
                .all(|l| item(l).is_some_and(|i| i.split_whitespace().count() <= 3));
            let stop = !short && block.iter().any(|l| l.ends_with('.') && !l.ends_with(".."));
            for line in block {
                let open = !line.ends_with(['.', '!', '?', '…']);
                if short && line.ends_with('.') && !line.ends_with("..") {
                    line.pop();
                } else if stop && open {
                    line.push('.');
                }
            }
        }
        start = end.max(start + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue 219, AC-1: the app name picks the style; unknown apps and no app are `Other`.
    #[test]
    fn the_app_name_picks_the_style() {
        let style = |a| AppStyle::for_app(Some(a));
        assert_eq!(style("Slack"), AppStyle::Chat);
        assert_eq!(style("WhatsApp"), AppStyle::Chat);
        assert_eq!(style("Mail"), AppStyle::Mail);
        assert_eq!(style("Microsoft Outlook"), AppStyle::Mail);
        assert_eq!(style("Notes"), AppStyle::Notes);
        assert_eq!(style("Cursor"), AppStyle::Code);
        assert_eq!(style("Code"), AppStyle::Code);
        assert_eq!(style("PyCharm CE"), AppStyle::Code);
        assert_eq!(style("iTerm2"), AppStyle::Terminal);
        assert_eq!(style("Ghostty"), AppStyle::Terminal);
        assert_eq!(style("Safari"), AppStyle::Other);
        assert_eq!(style("Codeshot"), AppStyle::Other);
        assert_eq!(AppStyle::for_app(None), AppStyle::Other);
    }

    /// Issue 219, AC-2: an unknown app keeps today's line; a known one adds how to shape it.
    #[test]
    fn the_prompt_line_names_the_app_and_the_style() {
        assert_eq!(
            AppStyle::Other.prompt_line("Safari"),
            "\n\nThe text will be pasted into Safari."
        );
        let chat = AppStyle::Chat.prompt_line("Slack");
        assert!(chat.starts_with("\n\nThe text will be pasted into Slack, a chat app."));
        assert!(
            AppStyle::Terminal
                .prompt_line("Warp")
                .contains("single line")
        );
    }

    /// Issue 219, AC-3: a chat message loses its final full stop only when short.
    #[test]
    fn chat_drops_the_final_full_stop_of_a_short_message() {
        assert_eq!(AppStyle::Chat.finish("Sounds good."), "Sounds good");
        assert_eq!(
            AppStyle::Chat.finish("Yes. See you at 5."),
            "Yes. See you at 5"
        );
        assert_eq!(AppStyle::Chat.finish("Wait..."), "Wait...");
        assert_eq!(AppStyle::Chat.finish("Done? Sure!"), "Done? Sure!");
        let long = "One. Two. Three.";
        assert_eq!(AppStyle::Chat.finish(long), long);
        // A list keeps its last item's ending (here none, as its items are short).
        let list = "Need:\n- milk\n- eggs";
        assert_eq!(AppStyle::Chat.finish(list), list);
        assert_eq!(AppStyle::Mail.finish("Thanks."), "Thanks.");
    }

    /// Issue 219, AC-4: a terminal never gets a line break, which a shell could run, nor a
    /// final full stop.
    #[test]
    fn a_terminal_gets_one_line() {
        assert_eq!(
            AppStyle::Terminal.finish("git status\n\n- then git diff."),
            "git status then git diff"
        );
        assert_eq!(AppStyle::Terminal.finish("ls ..."), "ls ...");
    }

    /// Issue 219, AC-3: the name under a mail sign-off loses its full stop; a last sentence
    /// keeps it.
    #[test]
    fn a_mail_sign_off_name_has_no_full_stop() {
        let mail = "Hi Laura,\n\nSee you then.\n\nThanks,\nPeter.";
        assert_eq!(
            AppStyle::Mail.finish(mail),
            "Hi Laura,\n\nSee you then.\n\nThanks,\nPeter"
        );
        let sentence = "Hi Laura,\n\nSee you at the office tomorrow morning.";
        assert_eq!(AppStyle::Mail.finish(sentence), sentence);
    }

    /// Formatting, AC-9 (harness run 3): no blank line after a lead-in, and one ending for
    /// every item: none for short items, a full stop for longer ones when any has one.
    #[test]
    fn list_items_end_alike() {
        let short = "Things to buy:\n\n- Milk\n- Eggs\n- Tomatoes.";
        assert_eq!(
            AppStyle::Notes.finish(short),
            "Things to buy:\n- Milk\n- Eggs\n- Tomatoes"
        );
        let steps = "Los pasos son:\n1. Hacer merge a master\n2. Esperar a que pase el build.";
        assert_eq!(
            AppStyle::Chat.finish(steps),
            "Los pasos son:\n1. Hacer merge a master.\n2. Esperar a que pase el build."
        );
        let plain = "Hecho.\n\nAhora lo otro.";
        assert_eq!(AppStyle::Notes.finish(plain), plain);
    }

    /// Formatting, AC-5: list markers become `- `, bold and extra blank lines go.
    #[test]
    fn markers_are_made_plain_and_blank_lines_kept_single() {
        let text = "Three things:\n\n\n* **milk**\n• eggs\n  * bread\n\n";
        assert_eq!(
            AppStyle::Notes.finish(text),
            "Three things:\n- milk\n- eggs\n  - bread"
        );
        assert_eq!(AppStyle::Other.finish("1. one\n2. two"), "1. one\n2. two");
    }

    /// Issue 1179: invented sentences, each its opening words then filler words up to its
    /// count, ending in a full stop, joined as one line.
    fn block(sentences: &[(&str, usize)]) -> String {
        sentences
            .iter()
            .map(|(start, words)| {
                let filler = vec!["word"; words - start.split_whitespace().count()].join(" ");
                format!("{start} {filler}.")
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Issue 1179, AC-2: a long block breaks before a turn word once a paragraph holds about
    /// 30 words, and after about 60 words at the next sentence without one.
    #[test]
    fn a_long_block_is_laid_out_in_paragraphs() {
        let text = block(&[
            ("We met today", 20),
            ("The plan holds", 15),
            ("Also the budget", 20),
            ("It is low", 15),
        ]);
        let laid = AppStyle::Other.finish(&text);
        assert_eq!(laid.matches("\n\n").count(), 1, "{laid}");
        assert!(laid.contains(".\n\nAlso the budget"), "{laid}");

        let plain = block(&[
            ("One", 20),
            ("Two", 20),
            ("Three", 25),
            ("Four", 15),
            ("Five", 15),
        ]);
        let laid = AppStyle::Notes.finish(&plain);
        assert!(laid.contains(".\n\nFour"), "{laid}");

        let spanish = block(&[
            ("Hoy vimos el plan", 35),
            ("Por otro lado el presupuesto", 30),
        ]);
        assert!(
            AppStyle::Mail
                .finish(&spanish)
                .contains(".\n\nPor otro lado")
        );
        let question = format!(
            "{} ¿Lo vemos mañana a las diez y lo cerramos ya con todo el equipo antes de comer?",
            block(&[("Hoy vimos el plan", 35)])
        );
        let question = format!("{question} {}", block(&[("Luego", 20)]));
        assert!(AppStyle::Other.finish(&question).contains(".\n\n¿Lo vemos"));
        let english = format!(
            "{} Can we close it today with the whole team before lunch? {}",
            block(&[("We saw the plan", 35)]),
            block(&[("Maybe", 28)])
        );
        assert!(AppStyle::Other.finish(&english).contains("lunch?\n\nMaybe"));
    }

    /// Issue 1179, AC-3: an initial, a dotted abbreviation or "No. 5" never ends a paragraph,
    /// and a line with no break, or an indented one, keeps its spacing.
    #[test]
    fn abbreviations_and_unbroken_lines_stay_as_they_are() {
        // 65 words with no full stop, so the next sentence end is where a break would fall.
        let lead = block(&[("We met", 65)]).trim_end_matches('.').to_owned();
        let tail = block(&[("Rest", 30)]);
        for (abbreviation, next) in [
            ("e.g.", "The"),
            ("with J.", "Smith"),
            ("in the U.S.", "Army"),
            ("(Mr.", "Smith)"),
            ("No.", "5"),
        ] {
            let text = format!("{lead} {abbreviation} {next} {tail}");
            let laid = AppStyle::Other.finish(&text);
            assert!(!laid.contains(&format!("{abbreviation}\n")), "{laid}");
        }
        // A plain sentence end there does break, before a digit too; a lower-case word does not.
        let text = format!("{lead}. 5 {tail}");
        assert!(AppStyle::Other.finish(&text).contains(".\n\n5 "));
        let text = format!("{lead}. and {tail}");
        assert!(!AppStyle::Other.finish(&text).contains('\n'));
        // The 60-word edge: 59 words stay one line, 60 break before the turn word.
        let under = block(&[("We met", 30), ("Also this", 29)]);
        assert_eq!(AppStyle::Other.finish(&under), under);
        let at = block(&[("We met", 30), ("Also this", 30)]);
        assert!(AppStyle::Other.finish(&at).contains(".\n\nAlso this"));
        let spaced = block(&[("We met", 40), ("Plain", 24)]).replace(". ", ".  ");
        assert_eq!(AppStyle::Other.finish(&spaced), spaced);
        let indented = format!(
            "Notes:\n    {}",
            block(&[("We met", 35), ("Also this", 35)])
        );
        assert_eq!(AppStyle::Notes.finish(&indented), indented);
    }

    /// Issue 1179, AC-3: short texts, a short tail, list items, code editors and terminals are
    /// left alone, and only whitespace ever changes.
    #[test]
    fn paragraphs_change_only_whitespace_and_only_where_they_may() {
        let short = block(&[("We met today", 25), ("Also the budget", 25)]);
        assert_eq!(AppStyle::Other.finish(&short), short);
        let tail = block(&[("We met today", 40), ("Also the budget", 24)]);
        assert_eq!(AppStyle::Other.finish(&tail), tail);
        let long = block(&[
            ("We met today", 35),
            ("Also the budget", 30),
            ("Then Mr. Smith left", 30),
        ]);
        assert_eq!(AppStyle::Code.finish(&long), long);
        assert!(!AppStyle::Terminal.finish(&long).contains('\n'));
        let item = format!("- {long}");
        assert_eq!(AppStyle::Notes.finish(&item), item);
        let laid = AppStyle::Chat.finish(&long);
        assert!(laid.contains("\n\n"), "{laid}");
        assert!(!laid.contains("Mr.\n"), "{laid}");
        assert_eq!(
            laid.split_whitespace().collect::<Vec<_>>(),
            long.split_whitespace().collect::<Vec<_>>()
        );
        let broken = format!("{}\n\n{}", block(&[("Hello", 40)]), block(&[("Bye", 40)]));
        assert_eq!(AppStyle::Other.finish(&broken), broken);
    }
}
