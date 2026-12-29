use std::path::PathBuf;

use super::*;

/// A folder with a config and a file for a Claude Code, and what a HyperMe knows of it.
struct Here {
    folder: PathBuf,
    file: ConfigFile,
    knows: Knows,
}

impl Here {
    fn new(name: &str) -> Here {
        let folder = format!("hyperme-page-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("home/garden-planner")).unwrap();
        std::fs::write(folder.join("claude"), "one").unwrap();
        Here {
            file: ConfigFile::new(folder.join("config.toml")),
            folder,
            knows: Knows::new(),
        }
    }

    fn add(&self, folder: &str) -> Result<(), String> {
        let home = self.folder.join("home");
        added(&self.file, &home.join(folder), &home, &[&home.join("data")])
    }

    fn turn(&self, on: bool) -> Result<(), String> {
        let program = self.folder.join("claude");
        turned(&self.knows, Some(&program), &self.file, on)
    }

    fn page(&self) -> DeepTasks {
        let config = self.file.load().unwrap();
        page(&self.knows, Some(&self.folder.join("claude")), &config)
    }
}

impl Drop for Here {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// AC-3 (R-10): the command itself refuses the switch until a check counts and there is a folder,
/// whatever the page offers. Off works without a check.
#[test]
fn the_switch_needs_a_check_and_a_folder() {
    let here = Here::new("switch");
    here.add("garden-planner").unwrap();
    assert_eq!(here.turn(true).unwrap_err(), "Check Claude Code first.");
    assert!(!here.page().on);

    let program = here.folder.join("claude");
    here.knows.invent(&program, "2.1.355");
    here.turn(true).unwrap();
    assert!(here.page().on);

    // Updated: it stays on, says "not checked" and can be turned off, not on again.
    std::fs::write(&program, "another").unwrap();
    let page = here.page();
    assert!(page.on && matches!(page.claude, DeepClaude::NotChecked { .. }));
    here.turn(false).unwrap();
    assert!(!here.page().on && here.turn(true).is_err());

    here.knows.invent(&program, "2.1.360");
    let text = std::fs::read_to_string(here.file.path()).unwrap();
    let text = remove_deep_project(&text, "garden-planner").unwrap();
    std::fs::write(here.file.path(), text).unwrap();
    assert!(here.turn(true).is_err() && !here.page().on);
}

/// AC-12 (R-8): a refusal is said in the page's words, with no file's name before it.
#[test]
fn a_refused_folder_says_why() {
    let here = Here::new("folder");
    let why = here.add("").unwrap_err();
    assert_eq!(
        why,
        "That is your home folder. Pick a project's folder inside it."
    );
    assert_eq!(here.page().folders, []);
    here.add("garden-planner").unwrap();
    assert_eq!(here.page().folders[0].name, "garden-planner");
}
