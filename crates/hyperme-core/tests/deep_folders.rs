//! The folders and the switch of deep tasks in the config's text (specs/507-check-it).

use std::path::{Path, PathBuf};

use hyperme_core::config::{
    Config, DEFAULT_CONFIG, FolderRefused, add_deep_folder, remove_deep_project, set_deep_runs,
    set_value,
};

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
            &self.at("home/data"),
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
    assert!(matches!(refused("home/work/file"), FolderRefused::Missing));
    assert!(matches!(refused("home/work/none"), FolderRefused::Missing));
    let holds_ours = add_deep_folder(
        DEFAULT_CONFIG,
        &home.at("home/work"),
        &home.at("home"),
        &home.at("home/work/sample"),
    );
    assert!(matches!(holds_ours, Err(FolderRefused::Ours)));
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
            &home.at("home/data"),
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

/// AC-12: the same in the other way to write projects, and the last one turns the switch off.
#[test]
fn a_project_in_a_list_is_removed_and_the_last_turns_it_off() {
    let list = "[deep_runs]\nenabled = true # on\nprojects = [{ name = \"One\", folders = [\"/one\"] }, { name = \"Two\", folders = [\"/two\"] }]";
    let text = with(list);
    let one = remove_deep_project(&text, "One").unwrap();
    assert_eq!(names(&one), ["Two"]);
    let on = |text: &str| {
        let config = Config::parse(text, Path::new("config.toml")).unwrap();
        config.deep_runs.enabled
    };
    assert!(on(&one));
    let none = remove_deep_project(&one, "Two").unwrap();
    assert!(names(&none).is_empty() && !on(&none));
    // All that is not the section is as it was.
    let after = |text: &str| text[text.find("# claude_path").unwrap()..].to_owned();
    assert_eq!(after(&none), after(&text));
}

/// AC-3: the switch needs a folder, and only its own function writes it.
#[test]
fn the_switch_needs_a_folder_and_its_own_way() {
    let home = Home::new("switch");
    assert!(set_deep_runs(DEFAULT_CONFIG, true).is_err());
    let text = home.add(DEFAULT_CONFIG, "home/work/sample").unwrap();
    for section in [
        "deep_runs",
        "\"deep_runs\"",
        " deep_runs ",
        "answers]\n[deep_runs",
    ] {
        assert!(
            set_value(&text, section, "enabled", "true").is_err(),
            "{section}"
        );
    }
    assert!(
        set_value(
            &text,
            "answers",
            "deadline_ms",
            "5000\n[deep_runs]\nenabled = true"
        )
        .is_err()
    );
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
    // Every other setting is written as before.
    assert!(set_value(&on, "answers", "deadline_ms", "5000").is_ok());
}
