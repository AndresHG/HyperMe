//! Slice 4 of specs/97-google-connectors: connector presets as data, the user's custom servers,
//! tool defaults and the allowlist for jobs. Tests cite the acceptance criteria and
//! requirements in `specs/97-google-connectors/spec.md`.

use std::path::{Path, PathBuf};

use hyperme_core::config::Config;
use hyperme_core::registry::{Auth, Registry, ToolAccess, Transport, send_like};

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("registry")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const TEST_PRESET: &str = r#"
id = "test"
name = "Test"
kind = "oauth-mcp"
tools_verified = true
auth_url = "http://127.0.0.1:1/authorize"
token_url = "http://127.0.0.1:1/token"

[[servers]]
id = "notes"
url = "http://127.0.0.1:1/mcp"
scopes = ["notes.read"]

[tools]
read = ["list_notes"]
off = ["delete_*"]
"#;

fn error_of(dir: &Path) -> String {
    Registry::load(Some(dir), &[]).unwrap_err().to_string()
}

/// R-2, R-14: the Google preset ships as data, with two servers, its read scopes, drafts as an
/// optional scope, and never a scope that sends or changes mail. Its tool names are marked
/// unverified until slice 1 checks them.
#[test]
fn the_google_preset_is_built_in_data() {
    let registry = Registry::load(None, &[]).unwrap();
    let google = registry.get("google").unwrap();
    assert_eq!(google.name, "Google");
    assert!(google.builtin);
    // Checked against the live servers in slice 1 (27 November 2026).
    assert!(google.tools_verified);
    let ids: Vec<&str> = google.servers.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["calendar", "gmail"]);
    let Auth::OAuth(endpoints) = &google.auth else {
        panic!("google signs in with OAuth: {:?}", google.auth);
    };
    assert_eq!(endpoints.token_url, "https://oauth2.googleapis.com/token");
    assert!(
        endpoints
            .extra_auth_params
            .contains(&("access_type".to_owned(), "offline".to_owned()))
    );
    let gmail = google.server("gmail").unwrap();
    assert_eq!(
        gmail.transport,
        // /mcp/v1: Google's endpoint with form elicitation (specs/166, A-2).
        Transport::Http("https://gmailmcp.googleapis.com/mcp/v1".to_owned())
    );
    assert_eq!(
        gmail.optional_scopes["drafts"],
        ["https://www.googleapis.com/auth/gmail.compose"]
    );
    let all_scopes: Vec<&String> = google
        .servers
        .iter()
        .flat_map(|s| s.scopes.iter().chain(s.optional_scopes.values().flatten()))
        .collect();
    for banned in ["gmail.send", "gmail.modify", "https://mail.google.com/"] {
        assert!(
            all_scopes.iter().all(|s| !s.contains(banned)),
            "{banned} in {all_scopes:?}"
        );
    }
    assert_eq!(google.pulls[0].server, "calendar");
    assert_eq!(google.pulls[0].tool, "list_events");
}

/// R-5: reading tools default to read, creating tools to ask before, and trashing, spam and
/// label tools to off, through glob patterns. A tool no list names asks before, and the
/// strictest list wins.
#[test]
fn tool_defaults_follow_the_preset_with_globs() {
    let registry = Registry::load(None, &[]).unwrap();
    let google = registry.get("google").unwrap();
    assert_eq!(google.access("list_events"), ToolAccess::Read);
    assert_eq!(google.access("get_thread"), ToolAccess::Read);
    assert_eq!(google.access("create_draft"), ToolAccess::Ask);
    assert_eq!(google.access("trash_thread"), ToolAccess::Off);
    assert_eq!(google.access("mark_thread_spam"), ToolAccess::Off);
    assert_eq!(google.access("label_message"), ToolAccess::Off);
    assert_eq!(google.access("untrash_thread"), ToolAccess::Ask);
    assert_eq!(google.access("some_new_tool"), ToolAccess::Ask);

    let dir = temp_dir("strictest");
    std::fs::write(
        dir.join("both.toml"),
        TEST_PRESET.replace(r#"off = ["delete_*"]"#, r#"off = ["list_*"]"#),
    )
    .unwrap();
    let registry = Registry::load(Some(&dir), &[]).unwrap();
    assert_eq!(
        registry.get("test").unwrap().access("list_notes"),
        ToolAccess::Off
    );
}

/// AC-1: a preset added as a file in the presets folder is a connector like the built-in ones,
/// with no Rust change.
#[test]
fn a_preset_file_in_the_folder_adds_a_connector() {
    let dir = temp_dir("added");
    std::fs::write(dir.join("test.toml"), TEST_PRESET).unwrap();
    std::fs::write(dir.join("notes.txt"), "not a preset").unwrap();
    let registry = Registry::load(Some(&dir), &[]).unwrap();
    let ids: Vec<&str> = registry
        .connectors()
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ids, ["google", "github", "linear", "test"]);
    let test = registry.get("test").unwrap();
    assert!(!test.builtin);
    assert_eq!(
        test.server("notes").unwrap().transport,
        Transport::Http("http://127.0.0.1:1/mcp".to_owned())
    );
    assert_eq!(test.access("list_notes"), ToolAccess::Read);
    assert_eq!(test.access("delete_note"), ToolAccess::Off);
}

/// AC-10, R-22: a job's allowlist may hold read tools only; asking for a tool that asks
/// before or is off is refused, naming the tool.
#[test]
fn a_job_allowlist_takes_read_tools_only() {
    let registry = Registry::load(None, &[]).unwrap();
    let google = registry.get("google").unwrap();
    let allowed = google
        .job_allowlist(&["list_events".to_owned(), "search_threads".to_owned()])
        .unwrap();
    assert_eq!(allowed, ["list_events", "search_threads"]);
    for tool in ["create_draft", "trash_thread", "some_new_tool"] {
        let error = google
            .job_allowlist(&["list_events".to_owned(), tool.to_owned()])
            .unwrap_err();
        assert!(error.to_string().contains(tool), "{error}");
    }
}

/// A preset whose mail pull has `keys` in its `look`.
fn look(keys: &str) -> String {
    format!(
        "{TEST_PRESET}\n[[pull]]\nserver = \"notes\"\ntool = \"list_notes\"\n\
         fields = {{ id = \"id\", labels = \"labels\" }}\n\
         look = {{ arg = \"query\", {keys} }}\ninto = \"mail\"\n"
    )
}

/// R-2: a broken preset is refused with the file and the reason, never half loaded.
#[test]
fn broken_presets_are_refused_with_the_reason() {
    let cases = [
        (
            "unknown field",
            TEST_PRESET.replace("tools_verified", "tools_checked"),
            "tools_checked",
        ),
        (
            "duplicate server",
            format!(
                "{TEST_PRESET}\n[[servers]]\nid = \"notes\"\nurl = \"http://127.0.0.1:1/b\"\nscopes = []\n"
            ),
            "notes",
        ),
        (
            "plain http to a remote host",
            TEST_PRESET.replace("http://127.0.0.1:1/mcp", "http://example.com/mcp"),
            "https",
        ),
        (
            "bad id",
            TEST_PRESET.replace(r#"id = "test""#, r#"id = "Test Preset""#),
            "id",
        ),
        (
            "secret in the file",
            TEST_PRESET.replace("tools_verified = true", "client_secret = \"x\""),
            "client_secret",
        ),
        (
            "pull from an unknown server",
            format!(
                "{TEST_PRESET}\n[[pull]]\nserver = \"mail\"\ntool = \"list_notes\"\nkeep = []\ninto = \"notes\"\n"
            ),
            "mail",
        ),
        (
            "pull with a tool that is not read",
            format!(
                "{TEST_PRESET}\n[[pull]]\nserver = \"notes\"\ntool = \"delete_note\"\nkeep = []\ninto = \"notes\"\n"
            ),
            "delete_note",
        ),
        // Spec 922: what the agent looks for mail with.
        (
            "look with an unknown key",
            look("from = \"from:{from}\", since = \"newer_than:{days}d\", inbox = true"),
            "inbox",
        ),
        (
            "look that drops the sender",
            look("from = \"from:me\", since = \"newer_than:{days}d\""),
            "{from}",
        ),
        (
            "look that drops the days",
            look("from = \"from:{from}\", since = \"\""),
            "{days}",
        ),
    ];
    for (case, text, expected) in cases {
        let dir = temp_dir(&case.replace(' ', "_"));
        std::fs::write(dir.join("test.toml"), text).unwrap();
        let error = error_of(&dir);
        assert!(error.contains("test.toml"), "{case}: {error}");
        assert!(error.contains(expected), "{case}: {error}");
    }

    let dir = temp_dir("duplicate_id");
    std::fs::write(
        dir.join("google.toml"),
        TEST_PRESET.replace(r#"id = "test""#, r#"id = "google""#),
    )
    .unwrap();
    assert!(error_of(&dir).contains("google"));
}

/// #675 AC-2a: a preset file written while the 0.3 switch existed, which says
/// `preview = "v0_3"` at connector, server and implied level and uses a built-in preset's id
/// ("linear"), loads: the lines are ignored, the user's preset replaces the built-in one and the
/// registry does not fail on the id.
#[test]
fn an_old_preset_file_with_preview_lines_loads_and_replaces_the_built_in() {
    let dir = temp_dir("old_preview_lines");
    let text = TEST_PRESET
        .replace(r#"id = "test""#, "id = \"linear\"\npreview = \"v0_3\"")
        .replace(
            r#"scopes = ["notes.read"]"#,
            "scopes = [\"notes.read\"]\npreview = \"v0_3\"\n\
             optional_scopes = { write = [\"notes.write\"] }\n\
             [servers.implied.write]\npreview = \"v0_3\"\n\
             missing = \"Sign in again to let Hyper write notes\"",
        );
    std::fs::write(dir.join("linear.toml"), text).unwrap();
    let registry = Registry::load(Some(&dir), &[]).unwrap();
    let linear = registry.get("linear").unwrap();
    assert!(!linear.builtin);
    assert_eq!(linear.name, "Test");
    assert!(
        linear
            .server("notes")
            .unwrap()
            .implied
            .contains_key("write")
    );
    let count = registry
        .connectors()
        .iter()
        .filter(|c| c.id == "linear")
        .count();
    assert_eq!(count, 1);
}

const CUSTOM: &str = r#"
[[connectors.custom]]
id = "wiki"
name = "Team wiki"
url = "https://wiki.example.com/mcp"
auth = "bearer"

[[connectors.custom]]
id = "files"
name = "Local files"
command = "files-mcp"
args = ["--root", "/tmp"]
auth = "none"
tools = { read = ["read_*"], off = ["delete_*"] }

[[connectors.custom]]
id = "tracker"
name = "Tracker"
url = "https://tracker.example.com/mcp"
auth = "oauth"
auth_url = "https://tracker.example.com/authorize"
token_url = "https://tracker.example.com/token"
scopes = ["read"]
"#;

fn config_with(extra: &str) -> Result<Config, String> {
    let text = format!("{}\n{extra}", hyperme_core::config::DEFAULT_CONFIG);
    Config::parse(&text, Path::new("config.toml")).map_err(|e| e.to_string())
}

/// R-4: the user adds MCP servers by URL or by command, with OAuth, a bearer token (kept in the
/// keychain, never the file) or nothing. They join the registry with every tool asking before
/// unless the user's lists say otherwise.
#[test]
fn custom_servers_come_from_the_config() {
    let config = config_with(CUSTOM).unwrap();
    let registry = Registry::load(None, &config.connectors.custom).unwrap();
    let ids: Vec<&str> = registry
        .connectors()
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(
        ids,
        ["google", "github", "linear", "wiki", "files", "tracker"]
    );

    let wiki = registry.get("wiki").unwrap();
    assert_eq!(wiki.auth, Auth::Bearer);
    assert_eq!(
        wiki.servers[0].transport,
        Transport::Http("https://wiki.example.com/mcp".to_owned())
    );
    assert_eq!(wiki.access("anything"), ToolAccess::Ask);

    let files = registry.get("files").unwrap();
    assert_eq!(files.auth, Auth::None);
    assert_eq!(
        files.servers[0].transport,
        Transport::Command {
            program: "files-mcp".to_owned(),
            args: vec!["--root".to_owned(), "/tmp".to_owned()],
        }
    );
    assert_eq!(files.access("read_file"), ToolAccess::Read);
    assert_eq!(files.access("delete_file"), ToolAccess::Off);

    let tracker = registry.get("tracker").unwrap();
    let Auth::OAuth(endpoints) = &tracker.auth else {
        panic!("{:?}", tracker.auth);
    };
    assert_eq!(endpoints.auth_url, "https://tracker.example.com/authorize");
    assert_eq!(tracker.servers[0].scopes, ["read"]);
}

/// A custom server with no lists of its own, or with `lists` (a TOML inline table).
fn custom_chat(lists: &str) -> hyperme_core::registry::Connector {
    let tools = if lists.is_empty() {
        String::new()
    } else {
        format!("tools = {lists}\n")
    };
    let config = config_with(&format!(
        "[[connectors.custom]]\nid = \"chat\"\nname = \"Team chat\"\nurl = \"https://chat.example.com/mcp\"\nauth = \"none\"\n{tools}"
    ))
    .unwrap();
    Registry::load(None, &config.connectors.custom)
        .unwrap()
        .get("chat")
        .unwrap()
        .clone()
}

/// Asserts each of `tools` starts off on a custom server with no lists, as its default too, so
/// the Settings row shows Off.
fn starts_off(tools: &[&str]) {
    let chat = custom_chat("");
    for tool in tools {
        assert!(send_like(tool), "{tool}");
        assert_eq!(chat.access(tool), ToolAccess::Off, "{tool}");
        assert_eq!(chat.default_access(tool), ToolAccess::Off, "{tool}");
    }
}

/// Issue #380 (owner, 6 December 2026): on a custom server, a tool named with a sending word
/// starts off until the user switches it on, whether the word stands alone or among others.
#[test]
fn sending_words_start_off_anywhere_in_the_name() {
    starts_off(&[
        "send",
        "send_message",
        "message_send",
        "slack_post_message",
        "chat_reply",
        "reply",
        "forward",
        "x_publish",
        "share_file",
        "invite_user",
        "respond_to_event",
    ]);
}

/// Issue #380, review of PR 570: camelCase and hyphenated names are split into words too.
#[test]
fn camel_case_and_hyphenated_names_are_read_by_word() {
    starts_off(&["sendEmail", "postMessage", "chat-reply", "share-file"]);
}

/// Issue #380, review of PR 570: a tool that makes a thing that is sent starts off.
#[test]
fn making_a_message_or_comment_starts_off() {
    starts_off(&[
        "create_message",
        "add_comment",
        "add_reaction",
        "compose_mail",
    ]);
}

/// Issue #380: tools that only read, and tools with no sending word, still ask before; a word
/// that merely contains a sending word does not count.
#[test]
fn other_unlisted_tools_still_ask() {
    let chat = custom_chat("");
    for tool in [
        "search",
        "create_page",
        "get_post",
        "list_messages",
        "list_replies",
        "get_message",
        "repost_count",
        "sender_info",
    ] {
        assert!(!send_like(tool), "{tool}");
        assert_eq!(chat.access(tool), ToolAccess::Ask, "{tool}");
    }
}

/// Issue #380: a tool the server's own lists name keeps that list's access: the user wrote it.
#[test]
fn a_hand_listed_tool_keeps_its_list() {
    let chat = custom_chat(r#"{ ask = ["send_report"] }"#);
    assert_eq!(chat.access("send_report"), ToolAccess::Ask);
}

/// Issue #380: the user's switch in Settings turns one on.
#[test]
fn the_users_switch_turns_one_on() {
    let mut chat = custom_chat("");
    chat.user_tools.ask = vec!["send_message".to_owned()];
    assert_eq!(chat.access("send_message"), ToolAccess::Ask);
}

/// Issue #380, review of PR 570 (CLAUDE.md: anything that sends or posts shows a preview and
/// waits for Enter): such a tool is never read, not from a hand-written `read = ["*"]` nor from
/// the user's switch, and Settings does not offer read for it.
#[test]
fn a_tool_that_sends_always_shows_its_preview() {
    let mut chat = custom_chat(r#"{ read = ["*"] }"#);
    assert_eq!(chat.access("send_message"), ToolAccess::Ask);
    assert_eq!(chat.access("search"), ToolAccess::Read);
    chat.user_tools.read = vec!["post_message".to_owned()];
    assert_eq!(chat.access("post_message"), ToolAccess::Ask);
    assert!(!chat.read_allowed("post_message") && chat.read_allowed("search"));
}

/// Issue #380: the presets are unchanged: their own lists decide, and an unlisted tool that
/// sends keeps the preset's default (Google's sending tools stay forbidden by the preset).
#[test]
fn the_presets_are_unchanged() {
    let registry = Registry::load(None, &[]).unwrap();
    for connector in registry.connectors() {
        assert!(!connector.guard_send_like, "{}", connector.id);
        assert_eq!(
            connector.access("broadcast_update"),
            connector.unlisted,
            "{}",
            connector.id
        );
    }
    let google = registry.get("google").unwrap();
    assert_eq!(google.access("send_message"), ToolAccess::Off);
    assert_eq!(google.access("list_events"), ToolAccess::Read);
}

/// R-4: a custom server needs a URL or a command (not both), OAuth needs its endpoints, ids
/// are unique across presets and custom servers, and a token never goes in the file. An older
/// config with no connectors section still loads.
#[test]
fn custom_servers_are_checked() {
    assert!(config_with("").unwrap().connectors.custom.is_empty());

    let both = "[[connectors.custom]]\nid = \"x\"\nname = \"X\"\nurl = \"https://x.example/mcp\"\ncommand = \"x\"\nauth = \"none\"\n";
    assert!(config_with(both).unwrap_err().contains("url or a command"));
    let neither = "[[connectors.custom]]\nid = \"x\"\nname = \"X\"\nauth = \"none\"\n";
    assert!(
        config_with(neither)
            .unwrap_err()
            .contains("url or a command")
    );
    let no_endpoints = "[[connectors.custom]]\nid = \"x\"\nname = \"X\"\nurl = \"https://x.example/mcp\"\nauth = \"oauth\"\n";
    assert!(
        config_with(no_endpoints)
            .unwrap_err()
            .contains("OAuth needs auth_url")
    );
    let token = "[[connectors.custom]]\nid = \"x\"\nname = \"X\"\nurl = \"https://x.example/mcp\"\nauth = \"bearer\"\nbearer_token = \"abc\"\n";
    let error = config_with(token).unwrap_err();
    assert!(error.contains("bearer_token"), "{error}");
    assert!(!error.contains("abc"), "{error}");

    let clash = "[[connectors.custom]]\nid = \"google\"\nname = \"Mine\"\nurl = \"https://x.example/mcp\"\nauth = \"none\"\n";
    let config = config_with(clash).unwrap();
    let error = Registry::load(None, &config.connectors.custom)
        .unwrap_err()
        .to_string();
    assert!(error.contains("google"), "{error}");
}
