//! The folders and the switch of deep tasks in the config's text (specs/507-check-it).

use std::path::{Path, PathBuf};

use hyperme_core::config::{
    Config, DEFAULT_CONFIG, FolderRefused, Role, add_deep_folder, choose_provider, deep_folder,
    remove_deep_project, set_deep_runs, set_value,
};
use hyperme_core::config_file::{ConfigFile, Migrated, migrate_models_at};

/// An invented home with a few folders, gone at the end of the test.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let root =
            std::env::temp_dir().join(format!("hyperme-folders-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in [
            "home/work/sample",
            "home/other/sample",
            "home/Library/Mail",
            "home/data/in",
        ] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        Home(std::fs::canonicalize(root).unwrap())
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn add(&self, text: &str, path: &str) -> Result<String, FolderRefused> {
        add_deep_folder(
            text,
            &self.at(path),
            &self.at("home"),
            &[&self.at("home/data"), &self.at("home/HyperMe")],
        )
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(text: &str) -> Vec<String> {
    let config = Config::parse(text, Path::new("config.toml")).unwrap();
    let projects = config.deep_runs.projects.into_iter();
    projects.map(|project| project.name).collect()
}

/// The default file with these lines for `[deep_runs]`'s switch.
fn with(section: &str) -> String {
    let text = DEFAULT_CONFIG.replacen("[deep_runs]\nenabled = false", section, 1);
    assert_ne!(text, DEFAULT_CONFIG);
    text
}

/// AC-12: a folder is added with its own name, a second of that name gets a number, and every
/// line that was there stays.
#[test]
fn a_folder_is_added_at_the_end() {
    let home = Home::new("added");
    let one = home.add(DEFAULT_CONFIG, "home/work/sample").unwrap();
    assert!(one.starts_with(DEFAULT_CONFIG));
    let two = home.add(&one, "home/other/sample").unwrap();
    assert!(two.starts_with(&one));
    assert_eq!(names(&two), ["sample", "sample 2"]);
    let config = Config::parse(&two, Path::new("config.toml")).unwrap();
    let folder = home.at("home/work/sample").display().to_string();
    assert_eq!(config.deep_runs.projects[0].folders, [folder]);
}

/// AC-12: each folder of R-8 that is refused, through a link too.
#[cfg(unix)]
#[test]
fn a_folder_that_must_not_be_read_is_refused() {
    let home = Home::new("refused");
    std::os::unix::fs::symlink(home.at("home"), home.at("home/work/link")).unwrap();
    std::fs::create_dir(home.at("home/work/odd*name")).unwrap();
    std::fs::write(home.at("home/work/file"), "").unwrap();
    std::fs::create_dir_all(home.at("home/.config/tool")).unwrap();
    let refused = |path: &str| home.add(DEFAULT_CONFIG, path).unwrap_err();
    assert!(matches!(refused("home"), FolderRefused::Home));
    assert!(matches!(refused("home/work/.."), FolderRefused::Home));
    assert!(matches!(refused("home/work/link"), FolderRefused::Home));
    assert!(matches!(
        refused("home/work/link/Library/Mail"),
        FolderRefused::Library
    ));
    assert!(matches!(refused("home/Library"), FolderRefused::Library));
    assert!(matches!(refused(""), FolderRefused::HoldsHome));
    assert!(matches!(refused("home/data"), FolderRefused::Ours));
    assert!(matches!(refused("home/data/in"), FolderRefused::Ours));
    assert!(matches!(
        refused("home/work/odd*name"),
        FolderRefused::Unguarded
    ));
    assert!(matches!(refused("home/.config"), FolderRefused::Hidden));
    assert!(matches!(
        refused("home/.config/tool"),
        FolderRefused::Hidden
    ));
    assert!(matches!(refused("home/work/file"), FolderRefused::Missing));
    assert!(matches!(refused("home/work/none"), FolderRefused::Missing));
    let holds_ours = add_deep_folder(
        DEFAULT_CONFIG,
        &home.at("home/work"),
        &home.at("home"),
        &[&home.at("home/work/sample")],
    );
    assert!(matches!(holds_ours, Err(FolderRefused::Ours)));
}

/// Spec 12, AC-22 (R-54, #1357): the knowledge folder is no project, nor is one inside it, one that holds
/// it, or a link to it; when it is itself a link, neither is what it leads to. Before it is there,
/// nothing else changes.
#[cfg(unix)]
#[test]
fn the_knowledge_folder_is_refused() {
    let home = Home::new("knowledge");
    home.add(DEFAULT_CONFIG, "home/work").unwrap();
    std::fs::create_dir_all(home.at("home/HyperMe/people")).unwrap();
    std::os::unix::fs::symlink(home.at("home/HyperMe"), home.at("home/work/notes")).unwrap();
    let refused = |path: &str| {
        let why = home.add(DEFAULT_CONFIG, path).unwrap_err();
        assert!(matches!(why, FolderRefused::Ours), "{path}: {why}");
    };
    for path in [
        "home/HyperMe",
        "home/HyperMe/people",
        "home/work/../HyperMe",
        "home/work/notes",
    ] {
        refused(path);
    }
    home.add(DEFAULT_CONFIG, "home/work").unwrap();

    std::fs::rename(home.at("home/HyperMe"), home.at("home/other/synced")).unwrap();
    std::os::unix::fs::symlink(home.at("home/other/synced"), home.at("home/HyperMe")).unwrap();
    refused("home/other/synced");
    refused("home/other");
    home.add(DEFAULT_CONFIG, "home/work").unwrap();
}

/// AC-12b: a folder that was fine when it was added is judged by what stands there now, and the path
/// that comes back is the one judged.
#[cfg(unix)]
#[test]
fn a_folder_is_judged_by_what_is_there_now() {
    let home = Home::new("now");
    let judged =
        |path: &str| deep_folder(&home.at(path), &home.at("home"), &[&home.at("home/data")]);
    assert_eq!(
        judged("home/work/sample").unwrap(),
        home.at("home/work/sample")
    );
    std::fs::remove_dir(home.at("home/work/sample")).unwrap();
    let put = |to: &str| {
        let _ = std::fs::remove_file(home.at("home/work/sample"));
        std::os::unix::fs::symlink(home.at(to), home.at("home/work/sample")).unwrap();
    };
    put("home");
    assert!(matches!(
        judged("home/work/sample"),
        Err(FolderRefused::Home)
    ));
    put("home/Library/Mail");
    assert!(matches!(
        judged("home/work/sample"),
        Err(FolderRefused::Library)
    ));
    put("home/other/sample");
    assert_eq!(
        judged("home/work/sample").unwrap(),
        home.at("home/other/sample")
    );
}

/// AC-12: the home folder has a second path on macOS, below `/System/Volumes/Data`.
#[cfg(target_os = "macos")]
#[test]
fn the_second_path_of_the_home_folder_is_refused() {
    let home = Home::new("second");
    let second = |path: &str| {
        let path = home.at(path).display().to_string();
        PathBuf::from(format!("/System/Volumes/Data{path}"))
    };
    assert!(second("home").is_dir());
    for path in ["home", "home/Library", "home/work/sample"] {
        let added = add_deep_folder(
            DEFAULT_CONFIG,
            &second(path),
            &home.at("home"),
            &[&home.at("home/data")],
        );
        assert!(added.is_err(), "{path}");
    }
}

/// AC-12: one that is there already is not added again, however it is written; nor a fifth.
#[test]
fn a_folder_is_added_once_and_four_at_most() {
    let home = Home::new("once");
    let text = with(
        "[deep_runs]\nenabled = false\nprojects = [{ name = \"By hand\", folders = [\"~/work/sample\"] }]",
    );
    let again = home.add(&text, "home/work/sample").unwrap_err();
    assert!(matches!(again, FolderRefused::Already(name) if name == "By hand"));
    let mut text = text;
    for n in 0..3 {
        std::fs::create_dir(home.at(&format!("home/{n}"))).unwrap();
        text = home.add(&text, &format!("home/{n}")).unwrap();
    }
    assert_eq!(names(&text), ["By hand", "0", "1", "2"]);
    let fifth = home.add(&text, "home/other/sample").unwrap_err();
    assert!(matches!(fifth, FolderRefused::Full));
}

const BY_HAND: &str = "
# Mine, by hand.
[[deep_runs.projects]]
name = \"First\" # the first
folders = [
  \"/first\", # where it is
]
presets.mail = \"google\"
# about the second
[[deep_runs.projects]]
name = \"Second\"
folders = [\"/second\"]

[deep_runs.projects.presets]
tracker = \"linear\"
# the end
";

/// AC-12: a project goes with its own tables, and every other line and comment stays.
#[test]
fn a_project_written_by_hand_is_removed_whole() {
    let text = format!("{}{BY_HAND}", with("[deep_runs]\nenabled = true"));
    let first = remove_deep_project(&text, "First").unwrap();
    let gone = "[[deep_runs.projects]]\nname = \"First\" # the first\nfolders = [\n  \"/first\", # where it is\n]\npresets.mail = \"google\"\n";
    assert_eq!(first, text.replacen(gone, "", 1));
    let second = remove_deep_project(&text, "Second").unwrap();
    let gone = "[[deep_runs.projects]]\nname = \"Second\"\nfolders = [\"/second\"]\n";
    let below = "[deep_runs.projects.presets]\ntracker = \"linear\"\n";
    assert_eq!(second, text.replacen(gone, "", 1).replacen(below, "", 1));
    assert!(remove_deep_project(&text, "Third").is_err());
}

/// AC-12: the same in the other way to write projects: only the project goes.
#[test]
fn a_project_in_a_list_is_removed_and_its_comments_stay() {
    let text = with(
        "[deep_runs]\nenabled = true # on\nprojects = [\n  # mine\n  \
         { name = \"One\", folders = [\"/one\"] }, # about one\n  \
         # { name = \"Old\", folders = [\"/old\"] },\n  \
         { name = \"Two\", folders = [\"/two\"] } # about, two\n]",
    );
    let one = remove_deep_project(&text, "One").unwrap();
    let gone = "{ name = \"One\", folders = [\"/one\"] },";
    assert_eq!(one, text.replacen(gone, "", 1));
    let two = remove_deep_project(&text, "Two").unwrap();
    let gone = "{ name = \"Two\", folders = [\"/two\"] }";
    assert_eq!(two, text.replacen(gone, "", 1));
}

/// AC-12, AC-3: without a project left the switch goes off, however the section is written, and
/// every other byte stays, line ends included.
#[test]
fn the_last_project_removed_turns_the_switch_off() {
    let list = "projects = [{ name = \"One\", folders = [\"/one\"] }]";
    for (section, after) in [
        (
            format!("[deep_runs]\nenabled = true # on\n{list}"),
            "[deep_runs]\nenabled = false # on\nprojects = []",
        ),
        (
            format!("[ deep_runs ]\n\"enabled\" = true\n{list}"),
            "[ deep_runs ]\n\"enabled\" = false\nprojects = []",
        ),
        (
            format!("[deep_runs]\r\nenabled = true\r\n{list}\r"),
            "[deep_runs]\r\nenabled = false\r\nprojects = []\r",
        ),
    ] {
        let off = remove_deep_project(&with(&section), "One").unwrap();
        assert_eq!(off, with(after));
    }
}

/// AC-12: a folder joins a list where the user keeps one, and nothing else moves.
#[test]
fn a_folder_joins_a_list_in_its_place() {
    let home = Home::new("list");
    let folder = home.at("home/work/sample").display().to_string();
    let new = format!("{{ name = \"sample\", folders = [\"{folder}\"] }}");
    let one = "{ name = \"One\", folders = [\"/one\"] }";
    for (before, after) in [
        ("[]".to_owned(), format!("[{new}]")),
        (format!("[{one}]"), format!("[{one}, {new}]")),
        (
            format!("[\n  {one} # about, one\n]"),
            format!("[\n  {one}, # about, one\n  {new},\n]"),
        ),
        (
            format!("[\n  {one},\n  # last\n]"),
            format!("[\n  {one},\n  # last\n  {new},\n]"),
        ),
    ] {
        let list = |list: &str| with(&format!("[deep_runs]\nenabled = false\nprojects = {list}"));
        let added = home.add(&list(&before), "home/work/sample").unwrap();
        assert_eq!(added, list(&after));
    }
}

/// AC-3: the switch needs a folder.
#[test]
fn the_switch_needs_a_folder() {
    let home = Home::new("switch");
    assert!(set_deep_runs(DEFAULT_CONFIG, true).is_err());
    let text = home.add(DEFAULT_CONFIG, "home/work/sample").unwrap();
    let on = set_deep_runs(&text, true).unwrap();
    assert_eq!(
        on,
        text.replacen(
            "[deep_runs]\nenabled = false",
            "[deep_runs]\nenabled = true",
            1
        )
    );
    assert_eq!(set_deep_runs(&on, false).unwrap(), text);
}

/// AC-3: no other edit of the file changes deep tasks, however it is asked, also in a file from
/// before the section existed; and the edits that are about something else still work.
#[test]
fn only_its_own_way_writes_the_section() {
    let home = Home::new("only");
    let start = DEFAULT_CONFIG.find("[deep_runs]").unwrap();
    let end = DEFAULT_CONFIG[start + 1..]
        .find("\n[")
        .map_or(DEFAULT_CONFIG.len(), |i| start + i + 2);
    let older = format!("{}{}", &DEFAULT_CONFIG[..start], &DEFAULT_CONFIG[end..]);
    let on = "enabled = true\n[[deep_runs.projects]]\nname = 'p'\nfolders = ['/p']";
    for (n, text) in [DEFAULT_CONFIG, &older].into_iter().enumerate() {
        let path = home.at(&format!("{n}.toml"));
        std::fs::write(&path, text).unwrap();
        let file = ConfigFile::new(path);
        let value = format!("6000\n[deep_runs]\n{on}");
        let key = format!("deadline_ms = 6000\n[deep_runs]\n{on}\n#");
        for (section, key, value) in [
            ("deep_runs", "enabled", "true"),
            (
                "deep_runs",
                "projects",
                "[{ name = 'p', folders = ['/p'] }]",
            ),
            ("answers", "deadline_ms", value.as_str()),
            ("answers", key.as_str(), "1"),
            ("answers]\n[deep_runs", "enabled", "true"),
        ] {
            let set = file.rewrite(|text| set_value(text, section, key, value));
            assert!(set.is_err(), "{section} {key} {value}");
        }
        // A model's name over several lines, whose rest the next edit would leave as settings.
        let model = format!("# a\n[deep_runs]\n{on}\n[later]\n# ");
        for model in [model.as_str(), "plain", "plain"] {
            let _ = file.rewrite(|text| choose_provider(text, Role::Cleanup, "groq", model));
            assert!(!file.load().unwrap().deep_runs.enabled);
        }
        assert_eq!(file.load().unwrap().cleanup.model, "plain");
        let folder = |text: &str| Ok(home.add(text, "home/work/sample").unwrap());
        file.rewrite_deep_runs(folder).unwrap();
        file.rewrite_deep_runs(|text| set_deep_runs(text, true))
            .unwrap();
        assert!(file.load().unwrap().deep_runs.enabled);
        file.rewrite(|text| set_value(text, "answers", "deadline_ms", "5000"))
            .unwrap();
        assert!(file.load().unwrap().deep_runs.enabled);
    }
}

/// R-10: one edit writes one line. Each of the three parts is refused by itself, in any section, and
/// not only where the file's own guard of `[deep_runs]` would stop it later.
#[test]
fn an_edit_over_several_lines_is_refused() {
    // Without the line, as in an older file: a second one would be refused for being a second.
    let (before, answers) = DEFAULT_CONFIG.split_once("\n[answers]\n").unwrap();
    let line = answers.find("deadline_ms = ").unwrap();
    let after = &answers[line + answers[line..].find('\n').unwrap() + 1..];
    let older = format!("{before}\n[answers]\n{}{after}", &answers[..line]);
    let set = |key: &str, value: &str| set_value(&older, "answers", key, value);
    assert!(set("deadline_ms", "6000").is_ok());
    assert!(set("deadline_ms = 6000\n#", "1").is_err());
    assert!(set("deadline_ms", "6000\n# more").is_err());
    assert!(set("deadline_ms", "6000\r\n# more").is_err());
    assert!(set_value(DEFAULT_CONFIG, "answers]\n#", "deadline_ms", "6000").is_err());
}

/// AC-3: a line planted in a string of an older file, without the section, does not come to life
/// when the switch is turned on.
#[test]
fn the_switch_brings_nothing_else_with_it() {
    let start = DEFAULT_CONFIG.find("[deep_runs]").unwrap();
    let end = DEFAULT_CONFIG[start + 1..]
        .find("\n[")
        .map_or(DEFAULT_CONFIG.len(), |i| start + i + 2);
    let planted = "zz = \"\"\"\n[deep_runs]\nenabled = \"\"\"\nyy = \"\"\"\n[deep_runs]\nenabled = true\n\
                   [[deep_runs.projects]]\nname = 'x'\nfolders = ['/x']\n[later]\n#\"\"\" # = 1\n";
    // At the end of the section before, as an edit by hand or an older version may leave it.
    let older = format!(
        "{}{planted}{}",
        &DEFAULT_CONFIG[..start],
        &DEFAULT_CONFIG[end..]
    );
    let home = Home::new("planted");
    let text = home.add(&older, "home/work/sample").unwrap();
    assert_eq!(names(&text), ["sample"]);
    if let Ok(on) = set_deep_runs(&text, true) {
        assert_eq!(names(&on), ["sample"]);
    }
}

/// AC-3: nor when an older file's models are moved at start, which writes the file by itself.
#[test]
fn the_move_of_an_older_file_does_not_write_the_section() {
    let older = include_str!("fixtures/config-before-560.toml");
    let start = older.find("\n[commands]\n").unwrap();
    let line = start + older[start..].find("\nmodel = ").unwrap() + 1;
    let end = line + older[line..].find('\n').unwrap();
    let planted = "model = \"\"\"\n[deep_runs]\nenabled = true\n[[deep_runs.projects]]\nname = 'x'\n\
                   folders = ['/x']\n[later]\n# \"\"\"";
    let text = format!("{}{planted}{}", &older[..line], &older[end..]);
    let home = Home::new("moved");
    let path = home.at("config.toml");
    std::fs::write(&path, &text).unwrap();
    assert_eq!(migrate_models_at(&path), Migrated::Nothing);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    assert!(!ConfigFile::new(path).load().unwrap().deep_runs.enabled);
}
