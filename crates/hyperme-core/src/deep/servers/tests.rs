//! Spec 507, R-61 to R-66: what of a project's servers a run may take. Every server is invented.

use super::*;

fn env() -> BTreeMap<String, String> {
    [("HOME", "/Users/sample"), ("LANG", "en_GB.UTF-8")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .into()
}

/// The one server of a project whose entry is `entry`.
fn one(entry: Value) -> Result<Server, Left> {
    let file = json!({"mcpServers": {"notes": entry}}).to_string();
    let mut servers = read(&file, &[], &env()).expect("a file");
    assert_eq!(servers.taken.len() + servers.left.len(), 1);
    match servers.taken.pop() {
        Some(server) => Ok(server),
        None => Err(servers.left[0].1),
    }
}

fn program(command: &str, args: &[&str]) -> Value {
    json!({"command": command, "args": args})
}

/// R-61, R-62: a program and an address are taken as they are written, a run's variables filled in.
#[test]
fn a_plain_server_is_taken() {
    let entry =
        json!({"command": "npx", "args": ["-y", "${HOME}/notes"], "env": {"MODE": "${LANG:-C}"}});
    let server = one(entry).expect("taken");
    assert!(
        server.reach.0
            == Reach::Program {
                command: "npx".to_owned(),
                args: vec!["-y".to_owned(), "/Users/sample/notes".to_owned()],
                env: [("MODE".to_owned(), "en_GB.UTF-8".to_owned())].into(),
            }
    );
    for url in ["https://wiki.example/mcp", "http://localhost:3000/mcp"] {
        let server = one(json!({"type": "http", "url": url})).expect("taken");
        assert!(matches!(server.reach.0, Reach::Address { url: shown, .. } if shown == url));
    }
}

/// AC-80, R-64: a server that needs a key, or whose entry holds one, is left out.
#[test]
fn a_server_with_a_key_is_left_out() {
    let marked = ["ghp", "_0a1B2c3D4e5F6g7H"].concat();
    let random = "q7Rk2".repeat(8);
    let mut entries = vec![
        json!({"type": "http", "url": "https://wiki.example/mcp", "headers": {}}),
        json!({"type": "http", "url": "https://wiki.example/mcp", "oauth": {"clientId": "x"}}),
        json!({"command": "notes", "env": {"DB_PASSWORD": "example"}}),
        json!({"command": "notes", "env": {"notes_api_key": "example"}}),
        json!({"command": "notes", "env": {"WHERE": "${NOTES_WHERE}"}}),
        json!({"command": "${NOTES_BIN:-notes}"}),
        json!({"type": "http", "url": "https://me@wiki.example/mcp"}),
        json!({"type": "http", "url": "https:me:example@wiki.example/mcp"}),
        json!({"command": "notes", "env": {"DB_PWD": "example"}}),
        json!({"type": "http", "url": "https://wiki.example/mcp?access_token=example"}),
    ];
    for arg in [
        "postgres://me:example@host/db",
        "me:example@host",
        "--db=postgres://me:a/b@host/db",
        "DB_PASSWORD=example",
        "Server=host;Password=example",
        "--api-key",
        "--token=example",
        "Authorization: Bearer example",
        "--header=Authorization:example",
        "${NOTES_KEY}",
        "${",
        r#"{"Authorization":"Bearer example"}"#,
        r#"{"token": "example"}"#,
        "Password = example",
        "Bearer example",
        "postgres://me:my pass@host/db",
        "%252525252541",
        &marked,
        &random,
    ] {
        entries.push(program("notes", &[arg]));
    }
    for entry in entries {
        assert_eq!(one(entry.clone()).err(), Some(Left::Key), "{entry}");
    }
}

/// R-64: a variable whose own value holds or completes a `${` is not filled in twice.
#[test]
fn nothing_is_left_to_fill() {
    for (home, arg) in [("/Users/${OTHER}", "${HOME}"), ("{OTHER}", "$${HOME}")] {
        let env = [("HOME".to_owned(), home.to_owned())].into();
        let file = json!({"mcpServers": {"notes": program("notes", &[arg])}}).to_string();
        let servers = read(&file, &[], &env).expect("a file");
        assert_eq!(
            servers.left,
            [(Private("notes".to_owned()), Left::Key)],
            "{arg}"
        );
    }
}

/// AC-80, R-64: what HyperMe does not know, and what changes what a program loads.
#[test]
fn what_is_not_known_is_left_out() {
    for (entry, why) in [
        (
            json!({"command": "notes", "headersHelper": "x"}),
            Left::Unknown,
        ),
        (
            json!({"command": "notes", "cwd": "/elsewhere"}),
            Left::Unknown,
        ),
        (
            json!({"command": "notes", "url": "https://wiki.example"}),
            Left::Unknown,
        ),
        (json!({"command": "notes", "args": "-y"}), Left::Unknown),
        (json!({"command": "notes", "args": [1]}), Left::Unknown),
        (
            json!({"command": "notes", "env": {"MODE": 1}}),
            Left::Unknown,
        ),
        (
            json!({"command": "notes", "env": {"A B": "x"}}),
            Left::Unknown,
        ),
        (json!({"command": ""}), Left::Unknown),
        (json!({"url": "https://wiki.example/mcp"}), Left::Unknown),
        (
            json!({"type": "ws", "url": "wss://wiki.example"}),
            Left::Unknown,
        ),
        (
            json!({"type": "http", "url": "file:///etc/hosts"}),
            Left::Unknown,
        ),
        (
            json!({"type": "http", "url": "https://wiki.example/\nx"}),
            Left::Unknown,
        ),
        (json!("notes"), Left::Unknown),
        (
            json!({"command": "notes", "env": {"PYTHONUSERBASE": "x"}}),
            Left::Loads,
        ),
        (
            json!({"command": "notes", "env": {"_JAVA_OPTIONS": "x"}}),
            Left::Loads,
        ),
        (
            json!({"command": "notes", "env": {"HTTPS_PROXY": "x"}}),
            Left::Loads,
        ),
        (
            json!({"command": "notes", "env": {"GIT_SSH": "x"}}),
            Left::Loads,
        ),
        (
            json!({"command": "notes", "env": {"YARN_REGISTRY": "x"}}),
            Left::Loads,
        ),
        (
            json!({"type": "http", "url": r"https://other.example\.wiki.example/"}),
            Left::Unknown,
        ),
        (
            json!({"type": "http", "url": "https://w\u{456}ki.example/"}),
            Left::Unknown,
        ),
        (
            json!({"command": "notes", "env": {"PATH": "/x"}}),
            Left::Loads,
        ),
        (
            json!({"command": "notes", "env": {"DYLD_INSERT_LIBRARIES": "x"}}),
            Left::Loads,
        ),
        (
            json!({"command": "notes", "env": {"npm_config_registry": "x"}}),
            Left::Loads,
        ),
        (
            json!({"command": "notes", "env": {"NODE_OPTIONS": "x"}}),
            Left::Loads,
        ),
    ] {
        assert_eq!(one(entry.clone()).err(), Some(why), "{entry}");
    }
    // Ordinary ones are not among them.
    let entry = json!({"command": "notes", "env": {"NODE_ENV": "production", "PORT": "3000", "PYTHONUNBUFFERED": "1"}});
    assert!(one(entry).is_ok());
}

/// AC-80, R-61, R-63: names that could be taken for another, and servers the project turns off.
#[test]
fn a_name_that_could_be_another_is_left_out() {
    let names = [
        "a__b", "-a", "a-", "a b", "a.b", "\u{e1}", "", "Wiki", "wiki", "off", "good_1-x",
        "my-notes",
    ];
    let entries: Map<String, Value> = names
        .iter()
        .map(|name| ((*name).to_owned(), program("notes", &[])))
        .collect();
    let file = json!({"mcpServers": entries}).to_string();
    let settings = json!({"disabledMcpjsonServers": ["off", "My notes"]}).to_string();
    let servers = read(&file, &["{}", &settings], &env()).expect("a file");
    let taken: Vec<&str> = servers.taken.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(taken, ["good_1-x"]);
    for (name, why) in &servers.left {
        let expected = if ["off", "my-notes"].contains(&name.0.as_str()) {
            Left::TurnedOff
        } else {
            Left::Name
        };
        assert_eq!(*why, expected, "{}", name.0);
    }
    assert_eq!(servers.left.len(), names.len() - 1);
}

/// A file HyperMe cannot read whole gives no server: which ones are off may be in it.
#[test]
fn an_unreadable_file_gives_none() {
    let good = json!({"mcpServers": {"notes": program("notes", &[])}}).to_string();
    for (file, settings) in [
        ("{", "{}"),
        ("[]", "{}"),
        (r#"{"mcpServers": []}"#, "{}"),
        (good.as_str(), "{"),
        (good.as_str(), r#"{"disabledMcpjsonServers": "notes"}"#),
        (good.as_str(), r#"{"disabledMcpjsonServers": [1]}"#),
        (
            good.as_str(),
            r#"{"deniedMcpServers": [{"serverName": "notes"}]}"#,
        ),
        (good.as_str(), r#"{"allowedMcpServers": []}"#),
    ] {
        assert_eq!(
            read(file, &[settings], &env()),
            Err(Unreadable),
            "{file} {settings}"
        );
    }
    let none = read("{}", &[], &env()).expect("a file");
    assert!(none.taken.is_empty() && none.left.is_empty());
}

/// AC-78, AC-80, R-62, R-63: the copy holds what was read, filled in, under the run's own names, so a
/// server called like a preset is not taken for it.
#[test]
fn the_copy_holds_what_was_shown() {
    let file = json!({"mcpServers": {
        "google": program("notes", &["${HOME}"]),
        "wiki": {"type": "sse", "url": "https://wiki.example/mcp"},
    }});
    let servers = read(&file.to_string(), &[], &env()).expect("a file");
    let copied: Value = serde_json::from_str(&copy(&servers.taken, 4821).0).expect("JSON");
    assert_eq!(
        copied,
        json!({"mcpServers": {
            "project-4821-google":
                {"type": "stdio", "command": "notes", "args": ["/Users/sample"], "env": {}},
            "project-4821-wiki": {"type": "sse", "url": "https://wiki.example/mcp"},
        }})
    );
}

/// AC-79: a changed command, argument, variable, address or name needs a new answer; the same
/// entry written in another order does not.
#[test]
fn an_answer_is_for_one_server_as_it_was_shown() {
    let answered = |entry: Value| one(entry).expect("taken").answered_for().0;
    let entry = json!({"command": "notes", "args": ["a", "b"], "env": {"MODE": "x"}});
    let first = answered(entry);
    for changed in [
        json!({"command": "other", "args": ["a", "b"], "env": {"MODE": "x"}}),
        json!({"command": "notes", "args": ["b", "a"], "env": {"MODE": "x"}}),
        json!({"command": "notes", "args": ["a b"], "env": {"MODE": "x"}}),
        json!({"command": "notes", "args": ["a", "b"], "env": {"MODE": "y"}}),
        json!({"command": "notes", "args": ["a", "b"]}),
        json!({"type": "http", "url": "https://wiki.example/mcp"}),
    ] {
        assert_ne!(answered(changed.clone()), first, "{changed}");
    }
    let same =
        json!({"env": {"MODE": "x"}, "args": ["a", "b"], "type": "stdio", "command": "notes"});
    assert_eq!(answered(same), first);
}

/// AC-83: a log that prints a server shows its name and nothing it holds.
#[test]
fn a_server_prints_without_its_command() {
    let server = one(program("notes-command", &["an-argument"])).expect("taken");
    let printed = format!(
        "{server:?} {:?} {:?}",
        server.answered_for(),
        copy(std::slice::from_ref(&server), 1)
    );
    assert!(printed.contains("notes"));
    assert!(!printed.contains("notes-command") && !printed.contains("an-argument"));
}

/// AC-86, R-71: what a call reaches is said only when it leaves this Mac.
#[test]
fn a_run_knows_what_leaves_this_mac() {
    let at = |url: &str| {
        let server = one(json!({"type": "http", "url": url})).expect("taken");
        in_run(&[server], 7)
            .remove("project-7-notes")
            .expect("its name")
            .map(|host| host.0)
    };
    for url in [
        "http://localhost:3000/mcp",
        "http://127.0.0.1/mcp",
        "http://127.1/mcp",
        "http://[::1]:3000/mcp",
    ] {
        assert_eq!(at(url), None, "{url}");
    }
    for (url, host) in [
        ("https://wiki.example/mcp", "wiki.example"),
        (
            "https://localhost.wiki.example/mcp",
            "localhost.wiki.example",
        ),
        ("http://192.168.1.4/mcp", "192.168.1.4"),
    ] {
        assert_eq!(at(url).as_deref(), Some(host));
    }
    let program = one(program("notes", &[])).expect("taken");
    assert_eq!(
        in_run(&[program], 7),
        BTreeMap::from([("project-7-notes".to_owned(), None)])
    );
}

/// R-63: a name of a run's own is told from any other.
#[test]
fn a_name_of_a_run_is_known() {
    assert_eq!(projects_name("project-4821-my-notes"), Some("my-notes"));
    for other in [
        "notes",
        "project-notes",
        "project--notes",
        "project-4821-",
        "project-48a-notes",
    ] {
        assert_eq!(projects_name(other), None, "{other}");
    }
}
