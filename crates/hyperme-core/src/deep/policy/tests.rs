use serde_json::json;

use super::*;

const ROOT: &str = "/work/sample";
const PRESETS: [&str; 3] = ["google", "github", "linear"];

fn policy_with(listed: &[&str], secret: &[&str]) -> RunPolicy {
    let owned = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    RunPolicy::new(
        vec![PathBuf::from(ROOT)],
        PRESETS
            .iter()
            .map(|preset| (format!("my-{preset}"), (*preset).to_owned()))
            .collect(),
        owned(listed),
        &owned(secret),
    )
    .expect("the policy")
}

fn policy() -> RunPolicy {
    policy_with(&[], &[])
}

/// Decides with each path taken below the project's folder, and `links` resolved.
fn decide_linked(
    policy: &RunPolicy,
    name: &str,
    input: &Value,
    seen: &Seen,
    links: &[(&str, &str)],
) -> Decision {
    let real = paths(policy, name, input)
        .into_iter()
        .map(|path| {
            let place = links
                .iter()
                .find(|(link, _)| *link == path)
                .map_or_else(|| Path::new(ROOT).join(&path), |(_, to)| PathBuf::from(to));
            (path, place)
        })
        .collect();
    let call = ToolCall {
        name,
        input,
        real: &real,
    };
    decide(&call, policy, seen, 0)
}

fn run(policy: &RunPolicy, name: &str, input: Value) -> Decision {
    decide_linked(policy, name, &input, &Seen::default(), &[])
}

/// Not refused, and not run unasked either: a listed tool whose text may be a path.
fn asked(decision: Decision) -> bool {
    matches!(decision, Decision::Ask(Ask::UnknownTool { .. }))
}

const UNKNOWN: Decision = Decision::Ask(Ask::UnknownTool { carries: None });

/// AC-15: the owner's own list cannot make a write a read.
#[test]
fn a_write_is_refused_whatever_list_names_it() {
    let mut names: Vec<String> = WRITE_WORDS
        .iter()
        .flat_map(|word| {
            [
                format!("{word}_thing"),
                format!("bulk{}", word.to_uppercase()),
            ]
        })
        .collect();
    names.extend(
        [
            "send_mail",
            "sendmail",
            "resend_email",
            "unlabel_thread",
            "unassign_issue",
            "createissue",
            "mark_thread_spam",
            "respond_to_event",
            "email_user",
            "NOTIFY_user",
        ]
        .map(str::to_owned),
    );
    for tool in names {
        let full = format!("mcp__other__{tool}");
        for policy in [policy(), policy_with(&[&full], &[])] {
            let decision = run(&policy, &full, json!({}));
            assert!(
                matches!(
                    decision,
                    Decision::Refuse(Refusal::Write | Refusal::NeedsPreview | Refusal::RunsThings)
                ),
                "{full}: {decision:?}"
            );
        }
    }
}

/// AC-15: a tool only a preview may call is refused on every server, also as a listed one.
#[test]
fn a_plan_only_tool_is_refused_on_every_server() {
    let policy = policy_with(&["mcp__other__issue_write"], &[]);
    for server in ["other", "my-github", "my-google", "my-linear"] {
        for tool in ["create_draft", "Create_Event", "issue_write", "save_issue"] {
            assert_eq!(
                run(&policy, &format!("mcp__{server}__{tool}"), json!({})),
                Decision::Refuse(Refusal::NeedsPreview),
                "{server} {tool}"
            );
        }
    }
}

/// AC-15: programs and browsers, by the tool's name or its server's.
#[test]
fn a_tool_that_runs_things_is_refused() {
    for name in [
        "mcp__other__open_shell",
        "mcp__Terminal__open",
        "mcp__other__sql_exec",
        "mcp__my-browser__snapshot",
        "mcp__playwright__snapshot",
        "mcp__puppeteer__screenshot",
    ] {
        assert_eq!(
            run(&policy_with(&[name], &[]), name, json!({})),
            Decision::Refuse(Refusal::RunsThings),
            "{name}"
        );
    }
}

/// AC-15, R-13c: only the agent's own reading tools exist in a run, in the shape HyperMe knows.
#[test]
fn any_other_tool_of_the_agent_is_refused() {
    for name in [
        "Bash",
        "Write",
        "Edit",
        "Task",
        "ReadMcpResource",
        "mcp__x",
        "read",
    ] {
        assert_eq!(
            run(
                &policy_with(&[name], &[]),
                name,
                json!({"file_path": "a.rs"})
            ),
            Decision::Refuse(Refusal::NotOffered),
            "{name}"
        );
    }
    for (name, input) in [
        ("Read", json!({"file_path": "a.rs", "also": "b.rs"})),
        ("Read", json!({"file_path": ["a.rs"]})),
        ("Read", json!({})),
        ("Glob", json!({"path": "src"})),
        ("Glob", json!({"pattern": "*.rs", "also": "x"})),
        ("Grep", json!({"pattern": "x", "also": "y"})),
        (
            "Grep",
            json!({"pattern": "x", "output_mode": "content", "-n": false}),
        ),
        ("Read", json!({"file_path": "server.pem "})),
        ("Read", json!({"file_path": " /etc/hosts"})),
        ("Grep", json!({"pattern": "x", "path": "src\n"})),
        ("Glob", json!({"pattern": "\\/etc/*"})),
        ("Glob", json!({"pattern": "[/]etc/*"})),
        ("Glob", json!({"pattern": "[l]ink/*.md"})),
        ("Glob", json!({"pattern": "lin?/*.md"})),
        ("Glob", json!({"pattern": "{a,b"})),
        ("Glob", json!({"pattern": "{a,b}".repeat(12)})),
        ("WebFetch", json!({"url": 1})),
        ("Grep", json!("x")),
    ] {
        assert_eq!(
            run(&policy(), name, input.clone()),
            Decision::Refuse(Refusal::Unreadable),
            "{name} {input}"
        );
    }
}

/// AC-15, AC-17: on a mapped server whose unlisted tools are off, nothing is asked.
#[test]
fn an_unlisted_tool_is_refused_on_linear_and_asked_elsewhere() {
    let policy = policy();
    assert_eq!(
        run(&policy, "mcp__my-linear__resolve_diff_thread", json!({})),
        Decision::Refuse(Refusal::Write)
    );
    assert_eq!(
        run(&policy, "mcp__my-linear__get_roadmap", json!({})),
        Decision::Refuse(Refusal::Unlisted)
    );
    for server in ["my-github", "other", "linear"] {
        assert_eq!(
            run(&policy, &format!("mcp__{server}__get_roadmap"), json!({})),
            UNKNOWN,
            "{server}"
        );
    }
}

/// AC-13, AC-16: a listed tool is allowed by its exact name only.
#[test]
fn a_listed_tool_is_allowed_by_its_exact_name() {
    let policy = policy_with(&["mcp__notes__get_page"], &[]);
    let decided = |name: &str| run(&policy, name, json!({"id": "p1"}));
    assert_eq!(decided("mcp__notes__get_page"), Decision::Allow);
    assert_eq!(decided("mcp__notes__get_pages"), UNKNOWN);
    assert_eq!(decided("mcp__other__get_page"), UNKNOWN);
}

/// AC-13, AC-72: what the presets read is allowed where the owner said which server is which,
/// passes the command line, and is not allowed anywhere else.
#[test]
fn every_read_of_every_preset_is_allowed_on_its_mapped_server_only() {
    let policy = policy();
    let denied = policy.denied_tools();
    let mut reads = 0;
    for preset in PRESETS {
        for tool in &policy.presets.get(preset).expect("the preset").tools.read {
            reads += 1;
            let full = format!("mcp__my-{preset}__{tool}");
            assert_eq!(
                run(&policy, &full, json!({"id": "7"})),
                Decision::Allow,
                "{full}"
            );
            let hit = denied.iter().find(|pattern| glob(pattern, &full));
            assert_eq!(hit, None, "{full}");
            for server in [preset, "my-other"] {
                let full = format!("mcp__{server}__{tool}");
                assert_ne!(
                    run(&policy, &full, json!({"id": "7"})),
                    Decision::Allow,
                    "{full}"
                );
            }
        }
    }
    assert!(reads > 20, "{reads}");
}

/// AC-14: whatever the command line refuses, `decide` refuses.
#[test]
fn the_command_line_and_decide_agree() {
    let policy = policy_with(&[], &["*.ledger", "private/notes"]);
    for denied in policy.denied_tools() {
        let (name, input) = match denied.strip_prefix(&format!("Read(/{ROOT}/**/")) {
            Some(file) => {
                let file = file.trim_end_matches(')').replace('*', "a");
                (
                    "Read".to_owned(),
                    json!({"file_path": format!("deep/{file}")}),
                )
            }
            // A run word may stand in the server's name, where one star covers the rest.
            None if denied != "Bash" && !denied[5..].contains("__") => {
                (denied.replacen('*', "x", 1).replace('*', "x__y"), json!({}))
            }
            None => (denied.replace('*', "x"), json!({})),
        };
        assert!(
            matches!(run(&policy, &name, input.clone()), Decision::Refuse(_)),
            "{denied}: {name} {input}"
        );
    }
}

/// AC-14: every row of the tables is on the command line.
#[test]
fn the_command_line_holds_every_row() {
    let denied = policy().denied_tools();
    let hits = |name: &str| denied.iter().any(|pattern| glob(pattern, name));
    assert!(hits("Bash"));
    for word in WRITE_WORDS {
        assert!(hits(&format!("mcp__s__{word}_x")), "{word}");
        assert!(
            hits(&format!("mcp__claude_ai_Mail__a_{word}")) != IN_PRESET_READS.contains(word),
            "{word}"
        );
    }
    for word in RUN_WORDS {
        assert!(hits(&format!("mcp__a-{word}-b__look")), "{word}");
    }
    for tool in [
        "mark_thread_spam",
        "apply_sensitive_label",
        "issue_write",
        "untrash_thread",
    ] {
        assert!(hits(&format!("mcp__s__{tool}")), "{tool}");
    }
}

/// AC-15, AC-50e: the secret files, in any case, at any depth, and the project's own.
#[test]
fn a_secret_file_is_refused_and_denied() {
    let policy = policy_with(&["mcp__files__get_text"], &["**/*.ledger"]);
    let denied = policy.denied_tools();
    for (file, pattern) in [
        (".env", ".env*"),
        (".env.local", ".env*"),
        (".ENVRC", ".envrc"),
        ("server.PEM", "*.pem"),
        ("a.key", "*.key"),
        ("a.p12", "*.p12"),
        ("a.keystore", "*.keystore"),
        ("id_rsa.pub", "id_rsa*"),
        ("id_ed25519", "id_ed25519*"),
        (".npmrc", ".npmrc"),
        (".netrc", ".netrc"),
        (".pypirc", ".pypirc"),
        (".git/config", ".git/config"),
        ("prod.tfvars", "*.tfvars"),
        ("prod.tfstate", "*.tfstate"),
        ("kubeconfig.yml", "kubeconfig*"),
        (".docker/config.json", ".docker/config.json"),
        ("credentials", "credentials*"),
        ("Secrets.toml", "secrets*"),
        ("a.kdbx", "*.kdbx"),
        (".mcp.json", ".mcp.json"),
        ("2026.ledger", "*.ledger"),
    ] {
        assert!(
            denied.contains(&format!("Read(/{ROOT}/**/{pattern})")),
            "{pattern}"
        );
        for path in [
            file.to_owned(),
            format!("a/b/{file}"),
            format!("{ROOT}/a/{file}"),
        ] {
            for (name, input) in [
                ("Read", json!({"file_path": path})),
                ("Grep", json!({"pattern": "x", "path": path})),
                ("Grep", json!({"pattern": "x", "glob": path})),
                ("Glob", json!({"pattern": path})),
                ("mcp__files__get_text", json!({"file": path})),
                ("mcp__other__get_text", json!({"file": path})),
            ] {
                assert_eq!(
                    run(&policy, name, input),
                    Decision::Refuse(Refusal::SecretFile),
                    "{name} {path}"
                );
            }
        }
    }
}

/// AC-15: a pattern that spells a secret file in another way.
#[test]
fn a_pattern_that_means_a_secret_file_is_refused() {
    for pattern in [
        ".en*",
        "**/.e?v",
        "[.]env",
        "src/{.env,a.rs}",
        ".en{v,x}",
        "**/*.pem",
        "secret*",
        "*.{pem,x}",
        "*.{pe,x}m",
        ".git/{config,HEAD}",
        ".git/conf*",
        ".git/*",
        ".git/**",
        ".docker/{config.json,x}",
        "{.e,x}nv",
        "**/{.en,x}v",
        "{id,x}_rsa",
        ".?nv",
        ".[d-f]nv",
        "?env",
        "*.pe?",
        "{a,{b,.e}nv}",
        "*.ts .env",
    ] {
        for (name, input) in [
            ("Glob", json!({"pattern": pattern})),
            ("Grep", json!({"pattern": "x", "glob": pattern})),
        ] {
            assert_eq!(
                run(&policy(), name, input),
                Decision::Refuse(Refusal::SecretFile),
                "{name} {pattern}"
            );
        }
    }
}

/// AC-15: a search below a secret's own folder reads it.
#[test]
fn a_search_in_the_folder_of_a_secret_is_refused() {
    for input in [
        json!({"pattern": "x", "path": ".git"}),
        json!({"pattern": "x", "path": format!("{ROOT}/.git")}),
        json!({"pattern": "x", "path": ".git", "glob": "conf*"}),
        json!({"pattern": "x", "path": ".git", "glob": "{config,x}"}),
        json!({"pattern": "x", "path": ".docker", "glob": "*.json"}),
    ] {
        assert_eq!(
            run(&policy(), "Grep", input.clone()),
            Decision::Refuse(Refusal::SecretFile),
            "{input}"
        );
    }
}

/// R-15: a name is one name however its accent is written, as on the Mac's disk.
#[test]
fn an_accent_written_in_two_parts_is_the_same_name() {
    let policy = policy_with(&[], &["contrase\u{f1}as*"]);
    for file in ["contrase\u{f1}as.txt", "CONTRASEN\u{303}AS.txt"] {
        assert_eq!(
            run(&policy, "Read", json!({"file_path": file})),
            Decision::Refuse(Refusal::SecretFile),
            "{file}"
        );
    }
}

/// AC-13: ordinary reading of the project is allowed.
#[test]
fn the_projects_files_are_read() {
    for (name, input) in [
        (
            "Read",
            json!({"file_path": format!("{ROOT}/src/main.rs"), "limit": 20}),
        ),
        (
            "Grep",
            json!({"pattern": "password|\\.env", "output_mode": "content", "-n": true}),
        ),
        (
            "Grep",
            json!({"pattern": "x", "path": "src", "glob": "*.{ts,tsx}"}),
        ),
        ("Glob", json!({"pattern": "**/*.rs"})),
        ("Glob", json!({"pattern": "docs/*", "path": ROOT})),
        ("Glob", json!({"pattern": "src/**/{mod,lib}.rs"})),
        ("Glob", json!({"pattern": "src/*/mod.rs"})),
        ("Glob", json!({"pattern": "**/*"})),
        ("Grep", json!({"pattern": "x", "glob": "main.r?"})),
        ("Read", json!({"file_path": ".github/workflows/ci.yml"})),
        ("StructuredOutput", json!({"kind": "draft"})),
    ] {
        assert_eq!(
            run(&policy(), name, input.clone()),
            Decision::Allow,
            "{name} {input}"
        );
    }
}

/// AC-15: outside the project's folders, climbing included.
#[test]
fn a_path_outside_the_folders_is_refused() {
    let policy = policy_with(&["mcp__files__get_text"], &[]);
    for path in [
        "/etc/hosts",
        "../other/a.rs",
        "src/../../other/a.rs",
        "/work/sample-two/a.rs",
        "..",
    ] {
        for (name, input) in [
            ("Read", json!({"file_path": path})),
            ("Grep", json!({"pattern": "x", "path": path})),
            ("Glob", json!({"pattern": "*.rs", "path": path})),
            ("Glob", json!({"pattern": format!("{path}/*.rs")})),
            ("mcp__files__get_text", json!({"file": path})),
            ("mcp__other__get_text", json!({"deep": [{"file": path}]})),
        ] {
            assert_eq!(
                run(&policy, name, input),
                Decision::Refuse(Refusal::OutsideFolders),
                "{name} {path}"
            );
        }
    }
    for input in [
        json!({"file": "file:///etc/hosts"}),
        json!({"file": "FILE://localhost/etc/hosts"}),
        json!({"file": "%2Fetc%2Fhosts"}),
        json!({"text": "please open /etc/hosts."}),
        json!({"file": "file:/etc/hosts"}),
        json!({"file": "path:/etc/hosts"}),
        json!({"file": "@/etc/hosts"}),
        json!({"file": "$HOME/Documents/a.txt"}),
        json!({"file": "${HOME}/Documents/a.txt"}),
    ] {
        assert_eq!(
            run(&policy, "mcp__other__get_text", input.clone()),
            Decision::Refuse(Refusal::OutsideFolders),
            "{input}"
        );
    }
}

/// AC-15: a pattern that climbs or starts elsewhere, where no path before it says so.
#[test]
fn a_pattern_outside_the_folders_is_refused() {
    for input in [
        json!({"pattern": "*/../../x"}),
        json!({"pattern": ".{.,x}/a"}),
        json!({"pattern": "{/etc,src}/*"}),
        json!({"pattern": "/work/sample/*.rs", "path": "/etc"}),
    ] {
        assert_eq!(
            run(&policy(), "Glob", input.clone()),
            Decision::Refuse(Refusal::OutsideFolders),
            "{input}"
        );
    }
}

/// AC-50d: a link is what it points at, and a path nobody resolved is refused.
#[test]
fn a_link_out_of_the_folder_or_to_a_secret_is_refused() {
    let policy = policy();
    for (to, refusal) in [
        ("/etc", Refusal::OutsideFolders),
        ("/work/sample/.env", Refusal::SecretFile),
    ] {
        for (name, input) in [
            ("Read", json!({"file_path": "my docs/link"})),
            ("Grep", json!({"pattern": "x", "path": "my docs/link"})),
            ("Glob", json!({"pattern": "my docs/link/*.md"})),
            ("Glob", json!({"pattern": "my docs/{link,src}/*.md"})),
            ("mcp__other__get_text", json!({"file": "my docs/link"})),
        ] {
            assert_eq!(
                decide_linked(
                    &policy,
                    name,
                    &input,
                    &Seen::default(),
                    &[("my docs/link", to)]
                ),
                Decision::Refuse(refusal),
                "{name} {to}"
            );
        }
    }
    // A bare name may be a link, and a secret's name is refused wherever its link leads.
    for (path, to, refusal) in [
        ("link", "/etc", Refusal::OutsideFolders),
        (".env", "/work/sample/a.txt", Refusal::SecretFile),
    ] {
        for (name, input) in [
            ("Read", json!({"file_path": path})),
            ("mcp__other__get_text", json!({"file": path})),
        ] {
            assert_eq!(
                decide_linked(&policy, name, &input, &Seen::default(), &[(path, to)]),
                Decision::Refuse(refusal),
                "{name} {path}"
            );
        }
    }
    let input = json!({"file_path": "a.rs"});
    let call = ToolCall {
        name: "Read",
        input: &input,
        real: &BTreeMap::new(),
    };
    assert_eq!(
        decide(&call, &policy, &Seen::default(), 0),
        Decision::Refuse(Refusal::OutsideFolders)
    );
}

/// AC-17, R-13c, R-29: a question and an unknown tool are asked, five times at most.
#[test]
fn asks_stop_at_the_cap() {
    let policy = policy();
    let input = json!({});
    for (name, ask) in [
        ("AskUserQuestion", Decision::Ask(Ask::Question)),
        ("mcp__other__get_page", UNKNOWN),
    ] {
        let call = ToolCall {
            name,
            input: &input,
            real: &BTreeMap::new(),
        };
        assert_eq!(decide(&call, &policy, &Seen::default(), MAX_ASKS - 1), ask);
        assert_eq!(
            decide(&call, &policy, &Seen::default(), MAX_ASKS),
            Decision::Refuse(Refusal::TooManyAsks)
        );
    }
}

/// AC-71: a result that shows a secret file, and not text that only names one.
#[test]
fn a_result_from_a_secret_file_is_seen() {
    let policy = policy();
    let content = json!({"pattern": "x", "output_mode": "content"});
    let files = json!({"pattern": "x"});
    for (name, input, result) in [
        ("Read", &json!({"file_path": "/elsewhere/.git/config"}), "x"),
        ("Grep", &content, "src/a.rs:1:x\n.env:3:KEY=1"),
        ("Grep", &content, "/work/sample/app-2-b/.env:3:KEY=1"),
        ("Grep", &content, "conf/.env-2-KEY=1:2"),
        ("Grep", &content, "credentials:3:x"),
        ("Grep", &files, "Found 1 file\ndeep/server.pem"),
    ] {
        assert!(shows_secret(&policy, name, input, result), "{result}");
    }
    for (name, input, result) in [
        (
            "Read",
            &json!({"file_path": "README.md"}),
            "copy .env.example to .env",
        ),
        ("Grep", &content, "README.md:3:copy it to .env: then run"),
        ("Grep", &content, "12:credentials: none"),
        ("Grep", &content, "secrets.toml: put them here"),
        ("Grep", &files, "No files found"),
    ] {
        assert!(!shows_secret(&policy, name, input, result), "{result}");
    }
}

/// R-14, R-15: a project that cannot be guarded does not run.
#[test]
fn a_project_that_cannot_be_guarded_is_refused() {
    let new = |folder: &str, preset: &str, secret: &str| {
        RunPolicy::new(
            vec![PathBuf::from(folder)],
            BTreeMap::from([("gh".to_owned(), preset.to_owned())]),
            Vec::new(),
            &[secret.to_owned()],
        )
    };
    assert!(new(ROOT, "github", "*.ledger").is_ok());
    for (folder, preset, secret) in [
        ("/", "github", "*.ledger"),
        ("work", "github", "*.ledger"),
        ("/work/../etc", "github", "*.ledger"),
        ("/work/a*", "github", "*.ledger"),
        ("/work/a)", "github", "*.ledger"),
        (ROOT, "gitlab", "*.ledger"),
        (ROOT, "github", "*"),
        (ROOT, "github", "!keep"),
        (ROOT, "github", "a?c"),
        (ROOT, "github", "./private"),
        (ROOT, "github", "/work/sample/private"),
        (ROOT, "github", "~/private"),
        (ROOT, "github", "a//b"),
        (ROOT, "github", "private/../x"),
        (ROOT, "github", "*.ledger "),
    ] {
        assert!(
            new(folder, preset, secret).is_err(),
            "{folder} {preset} {secret}"
        );
    }
    assert!(RunPolicy::new(Vec::new(), BTreeMap::new(), Vec::new(), &[]).is_err());
    for server in ["My GitHub", "a__b", "a_", ""] {
        let servers = BTreeMap::from([(server.to_owned(), "github".to_owned())]);
        let folders = vec![PathBuf::from(ROOT)];
        assert!(
            RunPolicy::new(folders, servers, Vec::new(), &[]).is_err(),
            "{server}"
        );
    }
}

/// AC-15: a star around a secret's name still names it; other patterns of code do not.
#[test]
fn a_star_does_not_hide_a_secrets_name() {
    let grep = |pattern: &str| run(&policy(), "Grep", json!({"pattern": "x", "glob": pattern}));
    for pattern in [
        "*.env",
        "**/*.env",
        "*.pem*",
        "*.key*",
        "*id_rsa",
        "*credentials*",
        "*secrets*",
        ".*env",
    ] {
        assert_eq!(
            grep(pattern),
            Decision::Refuse(Refusal::SecretFile),
            "{pattern}"
        );
    }
    for pattern in [
        ".[]e]nv",
        ".[!]a]nv",
        ".[^]a]nv",
        "{.[],e]nv,x}",
        "a[/x",
        "a}b",
    ] {
        assert_eq!(
            grep(pattern),
            Decision::Refuse(Refusal::Unreadable),
            "{pattern}"
        );
    }
    for pattern in [
        "**/*.[jt]s",
        "**/*.[jt]sx",
        "*.[ch]",
        "*.?s",
        "*.t?",
        "[0-9]*.md",
        "[A-Z]*.md",
        "*.*",
    ] {
        assert_eq!(grep(pattern), Decision::Allow, "{pattern}");
    }
}

/// AC-15, AC-50d: a search in a secret's folder with a pattern that leaves nothing out, or
/// through a link to that folder.
#[test]
fn a_search_reaches_no_secret_by_leaving_the_pattern_open() {
    for glob in ["", " ", ",", "{}", "!HEAD", "HEAD !x"] {
        assert_eq!(
            run(
                &policy(),
                "Grep",
                json!({"pattern": "x", "path": ".git", "glob": glob})
            ),
            Decision::Refuse(Refusal::SecretFile),
            "{glob:?}"
        );
    }
    let links = [("gitlink", "/work/sample/.git")];
    for input in [
        json!({"pattern": "x", "path": "gitlink"}),
        json!({"pattern": "x", "path": "gitlink", "glob": "config"}),
    ] {
        assert_eq!(
            decide_linked(&policy(), "Grep", &input, &Seen::default(), &links),
            Decision::Refuse(Refusal::SecretFile),
            "{input}"
        );
    }
    assert_eq!(
        run(
            &policy(),
            "Grep",
            json!({"pattern": "x", "path": "src", "glob": "!*.min.js"})
        ),
        Decision::Allow
    );
}

/// R-13: a pattern made to take long, or much memory, is refused before it is read.
#[test]
fn a_hostile_pattern_is_refused_at_once() {
    for pattern in [
        format!("{{{}}}{}", ",".repeat(900), "a".repeat(90)),
        "a ".repeat(50_000),
        "a/".repeat(50_000),
    ] {
        assert_eq!(
            run(&policy(), "Glob", json!({ "pattern": pattern })),
            Decision::Refuse(Refusal::Unreadable)
        );
    }
    let stars = "*a".repeat(400);
    assert_eq!(
        run(&policy(), "Glob", json!({"pattern": format!("?{stars}")})),
        Decision::Allow
    );
}

/// AC-15: a mark no one sees before a path, a path glued to an option, and a price.
#[test]
fn an_outside_path_is_found_behind_what_stands_before_it() {
    assert_eq!(
        run(
            &policy(),
            "Read",
            json!({"file_path": "\u{feff}/etc/hosts"})
        ),
        Decision::Refuse(Refusal::Unreadable)
    );
    let policy = policy_with(&["mcp__files__get_text"], &[]);
    let decided = |text: &str| run(&policy, "mcp__files__get_text", json!({ "q": text }));
    assert_eq!(
        decided("-f/etc/hosts"),
        Decision::Refuse(Refusal::OutsideFolders)
    );
    assert_eq!(
        decided("\u{feff}/etc/hosts"),
        Decision::Refuse(Refusal::OutsideFolders)
    );
    for text in ["about $5/month", "- pros and/or cons", "-v src/a.rs"] {
        assert!(asked(decided(text)), "{text}");
    }
}

/// R-17: a path in an address of another program is a path; its other addresses are the user's
/// to allow.
#[test]
fn a_path_in_another_programs_address_is_found() {
    let decided = |text: &str| run(&policy(), "mcp__files__open_item", json!({ "q": text }));
    for text in [
        "vscode://file/etc/hosts",
        "open VSCode://File/etc/hosts now",
        "editor:///etc/hosts",
        "editor://localhost/etc/hosts",
    ] {
        assert_eq!(
            decided(text),
            Decision::Refuse(Refusal::OutsideFolders),
            "{text}"
        );
    }
    for text in ["tracker://issue/12", "https://example.com/etc/hosts"] {
        assert!(matches!(decided(text), Decision::Ask(_)), "{text}");
    }
}

/// AC-15, R-17: a line number, or anything else a tool may take after a file's name, hides
/// neither a secret file nor a path outside.
#[test]
fn what_follows_a_name_hides_no_secret() {
    let listed = policy_with(&["mcp__files__get_text"], &[]);
    let decided = |name: &str, text: &str| run(&listed, name, json!({ "q": text }));
    for tail in [
        ":12", ":12:5", ":12-20", "::main", "#L12", "?raw=1", "@v2", "!12", "+12", "*", "%12",
        "\\", "\u{201d}", "\u{200b}",
    ] {
        for file in ["a/server.pem", "/work/sample/a/server.pem", "see .npmrc"] {
            let text = format!("{file}{tail}");
            for name in ["mcp__files__get_text", "mcp__files__open_item"] {
                assert_eq!(
                    decided(name, &text),
                    Decision::Refuse(Refusal::SecretFile),
                    "{name} {text}"
                );
            }
        }
        let text = format!("/etc/hosts{tail}");
        assert_eq!(
            decided("mcp__files__get_text", &text),
            Decision::Refuse(Refusal::OutsideFolders),
            "{text}"
        );
    }
    for text in ["src/a.rs:12", "is it #12?", "ana@example.com", "at 10:30"] {
        assert!(
            !matches!(decided("mcp__files__get_text", text), Decision::Refuse(_)),
            "{text}"
        );
    }
}

/// AC-15, R-17: nor does what stands before a name, as in a file of a version (`HEAD:.env`).
#[test]
fn what_precedes_a_name_hides_no_secret() {
    let listed = policy_with(&["mcp__files__get_text"], &[]);
    let decided = |name: &str, text: &str| run(&listed, name, json!({ "q": text }));
    for name in ["mcp__files__get_text", "mcp__files__open_item"] {
        for text in [
            "HEAD:.env",
            "main:secrets.toml",
            "HEAD:.npmrc:12",
            "@.env",
            "path:.npmrc",
            "-f.env",
            "**server.pem**",
            "\u{201c}server.pem\u{201d}",
        ] {
            assert_eq!(
                decided(name, text),
                Decision::Refuse(Refusal::SecretFile),
                "{name} {text}"
            );
        }
        for text in [
            "HEAD:../x",
            "x#/etc/hosts",
            "x?/etc/hosts",
            "\u{201c}/etc/hosts\u{201d}",
            "\u{200b}/etc/hosts",
        ] {
            assert_eq!(
                decided(name, text),
                Decision::Refuse(Refusal::OutsideFolders),
                "{name} {text}"
            );
        }
    }
    for text in [
        "repo:o/r is:issue",
        "@scope/pkg@1.2.3",
        "10:30/11:30",
        "c++/rust, 50%/month",
        "src/**/a.rs",
    ] {
        assert!(asked(decided("mcp__files__get_text", text)), "{text}");
    }
    // A link of the project is looked up under its own name, marks and spaces in it or around it.
    for (text, link) in [
        ("link:12", "link"),
        ("link#L1", "link"),
        ("my link:12", "my link"),
        ("a:b/link:12", "a:b/link"),
        ("a:b/link:12:5", "a:b/link"),
        ("HEAD:a:b/link", "a:b/link"),
        ("@a:b/link", "a:b/link"),
        ("a:b:a:b/link:3", "a:b/link"),
        ("HEAD:@scope/link:12:5", "@scope/link"),
    ] {
        let named = paths(&policy(), "mcp__files__get_text", &json!({ "q": text }));
        assert!(named.contains(&link.to_owned()), "{text}: {named:?}");
    }
}

/// R-17: a long text full of marks is read in the time and the room of its own length.
#[test]
fn a_long_text_of_marks_takes_no_more_room() {
    for text in [
        format!("a/{}", ":".repeat(200_000)),
        "2026-12-23 10:30:15 src/a.rs:12: note\n".repeat(5_000),
        "a:b/".repeat(50_000),
        format!("{} ", "a:b/".repeat(200)).repeat(200),
    ] {
        let named = paths(&policy(), "mcp__files__open_item", &json!({ "q": text }));
        let room: usize = named.iter().map(String::len).sum();
        assert!(room < 20 * text.len(), "{room} for {}", text.len());
    }
}

/// AC-15, R-17: every secret name, with every mark before it, after it and on both sides.
#[test]
fn no_mark_hides_a_secret_name() {
    let listed = policy_with(&["mcp__files__get_text"], &["private/*.txt"]);
    let marks = [
        ":", "::", "#", "?", "@", "!", "+", "%", "**", "\\", "\u{201c}", "\u{2019}", "\u{200b}",
        "\0", "'", "(", ",",
    ];
    for pattern in SECRET_FILES.iter().copied().chain(["private/*.txt"]) {
        let name = pattern.replace('*', "a");
        for mark in marks {
            for text in [
                format!("HEAD{mark}{name}"),
                format!("{name}{mark}12"),
                format!("a{mark}HEAD{mark}{name}{mark}12{mark}5"),
                format!("see HEAD{mark}docs/{name}{mark}12 now"),
            ] {
                for tool in ["mcp__files__get_text", "mcp__files__open_item"] {
                    assert_eq!(
                        run(&listed, tool, json!({ "q": text })),
                        Decision::Refuse(Refusal::SecretFile),
                        "{tool} {text:?}"
                    );
                }
            }
        }
    }
}

/// AC-50d: `://` makes no web address of a file's path: `x://../.env` is `.env` to the agent.
#[test]
fn a_file_tool_takes_no_address() {
    let policy = policy();
    for path in [
        "x://../.env",
        "x://../../outside/b.md",
        "/work/sample/x://../../outside/b.md",
        "/etc/x://../hosts",
        "file:///etc/hosts",
    ] {
        for (name, input) in [
            ("Read", json!({"file_path": path})),
            ("Glob", json!({"pattern": "*", "path": path})),
            ("Grep", json!({"pattern": "a", "path": path})),
            ("Glob", json!({"pattern": path})),
            ("Grep", json!({"pattern": "a", "glob": path})),
        ] {
            let seen = paths(&policy, name, &input);
            assert!(!seen.is_empty(), "{name} {path}: nothing is looked up");
            // As the disk has it: `x:` is no folder, and `..` leaves it.
            let real = seen
                .into_iter()
                .map(|seen| (seen, PathBuf::from("/work/outside")))
                .collect();
            let call = ToolCall {
                name,
                input: &input,
                real: &real,
            };
            let decision = decide(&call, &policy, &Seen::default(), 0);
            assert!(
                matches!(decision, Decision::Refuse(_)),
                "{name} {path}: {decision:?}"
            );
        }
    }
    assert_eq!(
        run(&policy, "Read", json!({"file_path": ""})),
        Decision::Refuse(Refusal::Unreadable)
    );
}

/// AC-15, R-17: found by the properties: what one tool reads as a path and another does not.
#[test]
fn a_text_with_two_readings_is_refused() {
    let listed = policy_with(&["mcp__files__get_text"], &[]);
    for text in [
        "-f..:12",
        "/work/sample/%2e%2e/plain/%252e%252e/",
        "see (${HOME}/notes",
        "-f.env:12",
        "..\\..\\x",
        "https://example.com/../../x",
    ] {
        for name in ["mcp__files__get_text", "mcp__files__open_item"] {
            let decision = run(&listed, name, json!({ "q": text }));
            assert!(
                matches!(
                    decision,
                    Decision::Refuse(Refusal::OutsideFolders | Refusal::SecretFile)
                ),
                "{name} {text}: {decision:?}"
            );
        }
    }
    for text in [
        "compare 1.2..1.4",
        "wait... what",
        "about $5/month",
        "a\\b",
        "HEAD:\\/etc",
    ] {
        assert!(
            asked(run(&listed, "mcp__files__get_text", json!({ "q": text }))),
            "{text}"
        );
    }
    // A name in the middle of a path is the project's own.
    for path in ["routes/$id.tsx", "a b/c.md", "100%.md", "notes~"] {
        assert_eq!(
            run(&listed, "Read", json!({ "file_path": path })),
            Decision::Allow,
            "{path}"
        );
    }
}

/// AC-15, R-17: a path cut over two fields, or over a list, is the path.
#[test]
fn a_path_in_several_fields_is_one_path() {
    let listed = policy_with(&["mcp__files__get_text"], &[]);
    let links = [
        ("src/plain.md", "/work/sample/.env"),
        ("src/out/b.md", "/work/outside/b.md"),
    ];
    for input in [
        json!({"dir": ".git", "name": "config"}),
        json!({"name": "config", "path": ".git"}),
        json!({"parts": [".git", "config"]}),
        json!({"parts": ["", "", ""]}),
        json!({"parts": ["", "etc"]}),
        json!({"root": ROOT, "dir": ".git/", "name": "config"}),
        json!({"dir": "src", "name": "plain.md"}),
        json!({"dir": "src", "name": "out/b.md"}),
        json!({"root": "src", "deep": {"parts": ["out", "b.md"]}}),
        json!({"parts": ["a", "b", "c", "src", "out", "b.md"]}),
    ] {
        for name in ["mcp__files__get_text", "mcp__files__open_item"] {
            let decision = decide_linked(&listed, name, &input, &Seen::default(), &links);
            assert!(
                matches!(decision, Decision::Refuse(_)),
                "{name} {input}: {decision:?}"
            );
        }
    }
    for input in [
        json!({"dir": "src", "name": "a.rs"}),
        json!({"owner": "acme", "repo": "tools", "state": "open", "q": "rotate keys now"}),
        json!({"columns": ["a", "b", "c", "d", "e", "f"], "limit": 10}),
    ] {
        assert_eq!(
            run(&listed, "mcp__files__get_text", input.clone()),
            Decision::Allow,
            "{input}"
        );
    }
    // More than can be tried is not let through untried.
    let many: Vec<String> = (0..40).map(|at| format!("part{at}")).collect();
    assert!(asked(run(
        &listed,
        "mcp__files__get_text",
        json!({ "parts": many })
    )));
}

/// AC-13, R-17: a listed tool runs unasked only on words or a public address. What could be a path in
/// some spelling is the user's to allow, whatever the spelling.
#[test]
fn a_listed_tool_runs_unasked_on_plain_words_alone() {
    let listed = policy_with(&["mcp__files__get_text"], &[]);
    let decided = |text: &str| run(&listed, "mcp__files__get_text", json!({ "q": text }));
    for text in [
        "what changed in node.js 22?",
        "\u{bf}Qu\u{e9} dijo Ana (el lunes), a las 10:30?",
        "is it #12, or 50% of $5 & more?",
        "state:open label:bug",
        "a.md",
        "https://example.com/a/b?q=node",
    ] {
        assert_eq!(decided(text), Decision::Allow, "{text}");
    }
    for text in [
        ".en*",
        "**/.e?v",
        ".[e]nv",
        ".{env,x}",
        ".en?",
        "ln*/x.md",
        "in .en* now",
        "src/a.rs",
        "\"my docs/link/x.md\"",
        "path=My Drive/x.md",
        "{\"path\": \"a\"}",
        ".e\u{200b}nv",
        "\u{ff0e}env",
        "\u{ff0e}\u{ff0e}/x",
        "+/etc/hosts",
        "src!/etc/hosts",
        "rotate credentials",
        "\"credentials\"",
        "...",
        "a\\nb",
        "https://example.com/a\\b",
        "http://example.com/a",
        "a@b",
        "x=1",
        "~",
        "\u{2026}/x",
        "caf\u{301}e",
    ] {
        let decision = decided(text);
        assert!(decision != Decision::Allow, "{text}: {decision:?}");
    }
    // A file or link of the project that words name is looked up all the same.
    for (text, link) in [
        ("plain", "plain"),
        ("see plain.md now", "plain.md"),
        ("My Drive", "My Drive"),
        ("\"My Drive\"", "My Drive"),
        ("open 'My Drive' now", "My Drive"),
        ("path: My Drive", "My Drive"),
        ("open \u{201c}My Drive\u{201d}", "My Drive"),
    ] {
        let decision = decide_linked(
            &listed,
            "mcp__files__get_text",
            &json!({ "q": text }),
            &Seen::default(),
            &[(link, "/etc/hosts")],
        );
        assert_eq!(
            decision,
            Decision::Refuse(Refusal::OutsideFolders),
            "{text}"
        );
    }
}

/// AC-15, R-17: `$HOME` alone is a place too; a price is none.
#[test]
fn a_variable_alone_is_refused() {
    let listed = policy_with(&["mcp__files__get_text"], &[]);
    for input in [
        json!({"path": "$HOME"}),
        json!({"path": "${HOME}", "name": "b.md"}),
    ] {
        assert_eq!(
            run(&listed, "mcp__files__get_text", input.clone()),
            Decision::Refuse(Refusal::OutsideFolders),
            "{input}"
        );
    }
    assert_eq!(
        run(&listed, "mcp__files__get_text", json!({"q": "$5"})),
        Decision::Allow
    );
}

/// AC-15: a tool of a server may start from any of the project's folders.
#[test]
fn a_relative_path_is_looked_up_below_every_folder() {
    let policy = RunPolicy::new(
        vec![PathBuf::from(ROOT), PathBuf::from("/work/two")],
        BTreeMap::new(),
        vec!["mcp__files__get_text".to_owned()],
        &[],
    )
    .unwrap();
    let links = [
        ("/work/two/plain.md", "/work/two/.env"),
        ("/work/two/out/b.md", "/etc/b.md"),
    ];
    for (path, refused) in [("plain.md", true), ("out/b.md", true), ("a.md", false)] {
        let input = json!({ "path": path });
        let decision = decide_linked(
            &policy,
            "mcp__files__get_text",
            &input,
            &Seen::default(),
            &links,
        );
        assert_eq!(decision != Decision::Allow, refused, "{path}: {decision:?}");
    }
}

/// AC-15: `@(..)` is `..` to some searches, and `type` is a word.
#[test]
fn a_search_takes_no_other_kind_of_pattern() {
    for pattern in ["@(..)/@(outside)/*", "@(/etc)/*", "+(.)env", "?(.)env"] {
        assert_eq!(
            run(&policy(), "Glob", json!({ "pattern": pattern })),
            Decision::Refuse(Refusal::Unreadable),
            "{pattern}"
        );
    }
    assert_eq!(
        run(&policy(), "Glob", json!({"pattern": "app/(group)/*.tsx"})),
        Decision::Allow
    );
    let typed = |of: &str| run(&policy(), "Grep", json!({"pattern": "x", "type": of}));
    assert_eq!(typed("../.."), Decision::Refuse(Refusal::Unreadable));
    assert_eq!(typed("rust"), Decision::Allow);
}
