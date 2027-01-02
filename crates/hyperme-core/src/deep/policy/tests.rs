use std::collections::BTreeSet;

use serde_json::json;

use super::*;

const ROOT: &str = "/work/sample";
const PRESETS: [&str; 3] = ["google", "github", "linear"];

fn policy_with(secret: &[&str]) -> RunPolicy {
    let owned = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    RunPolicy::new(
        vec![PathBuf::from(ROOT)],
        PRESETS
            .iter()
            .map(|preset| (format!("my-{preset}"), (*preset).to_owned()))
            .collect(),
        &owned(secret),
    )
    .expect("the policy")
}

fn policy() -> RunPolicy {
    policy_with(&[])
}

/// Decides with each path taken below the project's folder, and `links` resolved.
fn decide_linked(
    policy: &RunPolicy,
    name: &str,
    input: &Value,
    seen: &Seen,
    links: &[(&str, &str)],
) -> Decision {
    let real = paths(name, input)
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
        only_reads: true,
    };
    decide(&call, policy, seen, 0)
}

fn run(policy: &RunPolicy, name: &str, input: Value) -> Decision {
    decide_linked(policy, name, &input, &Seen::default(), &[])
}

const UNKNOWN: Decision = Decision::Ask(Ask::UnknownTool { carries: None });

/// AC-15: a write is refused on any server, by any word of its name.
#[test]
fn a_write_is_refused() {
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
        let decision = run(&policy(), &full, json!({}));
        assert!(
            matches!(
                decision,
                Decision::Refuse(Refusal::Write | Refusal::NeedsPreview | Refusal::RunsThings)
            ),
            "{full}: {decision:?}"
        );
    }
}

/// AC-15: a tool only a preview may call is refused on every server.
#[test]
fn a_plan_only_tool_is_refused_on_every_server() {
    let policy = policy();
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
            run(&policy(), name, json!({})),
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
        "mcp____open_item",
        "mcp__files__",
        "read",
    ] {
        assert_eq!(
            run(&policy(), name, json!({"file_path": "a.rs"})),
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

/// AC-81, AC-82, R-70: a tool that did not say it only reads is refused, whatever its server, but
/// for the reads of a preset. One that writes by its name is refused though it said so.
#[test]
fn a_tool_that_did_not_say_it_only_reads_is_refused() {
    let policy = policy();
    let decided = |name: &str, only_reads: bool| {
        let call = ToolCall {
            name,
            input: &json!({}),
            real: &BTreeMap::new(),
            only_reads,
        };
        decide(&call, &policy, &Seen::default(), 0)
    };
    for name in [
        "mcp__notes__get_page",
        "mcp__project-4821-notes__get_page",
        "mcp__my-github__get_roadmap",
    ] {
        assert_eq!(decided(name, true), UNKNOWN, "{name}");
        let refused = Decision::Refuse(Refusal::Undeclared);
        assert_eq!(decided(name, false), refused, "{name}");
    }
    for (tool, refusal) in [
        ("save_page", Refusal::Write),
        ("delete_page", Refusal::NeedsPreview),
        ("sendmail", Refusal::Write),
    ] {
        let decision = decided(&format!("mcp__notes__{tool}"), true);
        assert_eq!(decision, Decision::Refuse(refusal), "{tool}");
    }
    for name in ["mcp__my-github__list_issues", "Read"] {
        assert_eq!(decided(name, false), decided(name, true), "{name}");
    }
}

/// AC-80, R-63: a project's server called like a preset has none of its reads.
#[test]
fn a_projects_server_is_never_a_preset() {
    let name = "mcp__project-4821-my-github__list_issues";
    assert_eq!(run(&policy(), name, json!({})), UNKNOWN);
}

/// AC-13, AC-16, R-17: a tool of any other server never runs unasked, whatever it is called and
/// whatever it is given, each call again.
#[test]
fn another_servers_tool_always_asks() {
    for input in [
        json!({}),
        json!({"id": "p1"}),
        json!({"q": "what changed in node.js 22?"}),
        json!({"path": "src/a.rs"}),
        json!({"q": "HEAD:src/a.rs:12"}),
        json!({"q": "- pros and/or cons, about $5/month, wait... what"}),
        json!({"url": "https://example.com/a/b?q=node"}),
        json!({"parts": ["src", "a.rs"], "limit": 10}),
    ] {
        for name in [
            "mcp__notes__get_page",
            "mcp__files__read_text",
            "mcp__notes__fetch_page",
        ] {
            for _ in 0..2 {
                assert_eq!(
                    run(&policy(), name, input.clone()),
                    UNKNOWN,
                    "{name} {input}"
                );
            }
        }
    }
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
    let policy = policy_with(&["*.ledger", "private/notes"]);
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
    let policy = policy_with(&["**/*.ledger"]);
    let denied = policy.denied_tools();
    for (file, pattern) in [
        (".env", ".env*"),
        (".env.local", ".env*"),
        (".ENVRC", ".env*"),
        ("prod.env", "*.env"),
        ("staging.env.local", "*.env.local"),
        ("staging.env.production", "*.env.production"),
        ("api.env.staging", "*.env.staging"),
        ("api.env.development", "*.env.development"),
        ("api.env.test", "*.env.test"),
        ("api.env.prod", "*.env.prod"),
        ("api.env.dev", "*.env.dev"),
        ("api.env.stage", "*.env.stage"),
        ("api.env.qa", "*.env.qa"),
        ("api.env.staging.local", "*.env.*.local"),
        (".dev.vars", ".dev.vars*"),
        ("server.PEM", "*.pem"),
        ("a.key", "*.key"),
        ("config/master.key", "*.key"),
        ("a.p8", "*.p8"),
        ("a.p12", "*.p12"),
        ("a.pfx", "*.pfx"),
        ("a.pkcs12", "*.pkcs12"),
        ("a.ppk", "*.ppk"),
        ("a.jks", "*.jks"),
        ("a.keystore", "*.keystore"),
        ("login.keychain", "*.keychain"),
        ("login.keychain-db", "*.keychain-db"),
        ("a.kdb", "*.kdb"),
        ("a.kdbx", "*.kdbx"),
        ("a.psafe3", "*.psafe3"),
        ("a.ovpn", "*.ovpn"),
        ("id_rsa.pub", "id_rsa*"),
        ("id_ed25519", "id_ed25519*"),
        ("id_ecdsa", "id_ecdsa*"),
        ("id_ecdsa_sk", "id_ecdsa*"),
        ("id_dsa", "id_dsa*"),
        ("deploy_rsa", "*_rsa"),
        ("deploy_ed25519", "*_ed25519"),
        ("deploy_ecdsa", "*_ecdsa"),
        ("deploy_dsa", "*_dsa"),
        (".npmrc", ".npmrc"),
        (".yarnrc.yml", ".yarnrc.yml"),
        (".netrc", ".netrc"),
        ("_netrc", "_netrc"),
        (".pypirc", ".pypirc"),
        (".pgpass", ".pgpass"),
        (".my.cnf", ".my.cnf"),
        (".htpasswd", ".htpasswd"),
        (".s3cfg", ".s3cfg"),
        (".dockercfg", ".dockercfg"),
        (".docker/config.json", ".docker/config.json"),
        (".kube/config", ".kube/config"),
        ("kubeconfig.yml", "kubeconfig*"),
        (".git-credentials", ".git-credentials"),
        (".git/config", ".git"),
        (".git/config.worktree", ".git"),
        (".git/modules/lib/config", ".git"),
        ("prod.tfvars", "*.tfvars*"),
        ("prod.tfvars.json", "*.tfvars*"),
        ("prod.tfstate", "*.tfstate*"),
        ("prod.tfstate.backup", "*.tfstate*"),
        (".terraformrc", ".terraformrc"),
        (".vault-token", ".vault-token"),
        (".vault_pass.txt", ".vault_pass*"),
        ("credentials", "credentials*"),
        (".credentials", ".credentials*"),
        ("aws-credentials", "*-credentials"),
        ("aws_credentials", "*_credentials"),
        ("prod-credentials.yaml", "*credentials.yaml"),
        ("prod-credentials.yml", "*credentials.yml"),
        ("app-firebase-adminsdk-x1.json", "*firebase-adminsdk*.json"),
        (".config/gh/hosts.yml", ".config/gh/hosts.yml"),
        (".databrickscfg", ".databrickscfg"),
        (".boto", ".boto"),
        ("rclone.conf", "rclone.conf"),
        ("gcp-credentials.json", "*credentials.json"),
        ("Secrets.toml", "secrets*"),
        ("secret.txt", "secret.txt"),
        ("secret.toml", "secret.toml"),
        ("client_secret_12.json", "*secret*.json"),
        ("secret.json", "*secret*.json"),
        ("db-secret.yaml", "*secret*.yaml"),
        ("db-secret.yml", "*secret*.yml"),
        ("service-account.json", "service-account*.json"),
        ("service_account_1.json", "service_account*.json"),
        ("token.json", "token.json"),
        ("auth.json", "auth.json"),
        ("password.txt", "password*.txt"),
        ("passwords.txt", "password*.txt"),
        ("sftp-config.json", "sftp-config.json"),
        (".vscode/sftp.json", ".vscode/sftp.json"),
        (".ftpconfig", ".ftpconfig"),
        ("filezilla.xml", "filezilla.xml"),
        (".zsh_history", ".*_history"),
        (".bash_history", ".*_history"),
        ("wp-config.php", "wp-config.php"),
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

/// AC-15: files whose names only come near a secret's stay open, and so do patterns for them.
#[test]
fn an_ordinary_file_is_no_secret() {
    let policy = policy();
    for file in [
        "src/env.rs",
        "src/environment.ts",
        "src/auth.ts",
        "src/secret.rs",
        "src/password.tsx",
        "src/token.rs",
        "design/tokens.json",
        "src/keychain.rs",
        "src/history.rs",
        "settings.py",
        "database.yml",
        "package.json",
        ".gitignore",
        ".gitattributes",
        ".github/workflows/ci.yml",
        "docs/service-accounts.md",
        "id/rsa.md",
    ] {
        let input = json!({"file_path": file});
        assert_eq!(run(&policy, "Read", input), Decision::Allow, "{file}");
    }
    for pattern in [
        "auth*.ts",
        "token*.rs",
        "service*.ts",
        "password*.tsx",
        "src/client*",
        ".github/*",
        ".github*/*.yml",
        "*.json",
        "*.txt",
        "wp-*.css",
    ] {
        for (name, input) in [
            ("Glob", json!({"pattern": pattern})),
            ("Grep", json!({"pattern": "x", "glob": pattern})),
        ] {
            assert_eq!(
                run(&policy, name, input),
                Decision::Allow,
                "{name} {pattern}"
            );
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
        "a,.npmrc b",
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

/// AC-15: one letter names no secret, and a whole name is no other that only starts so.
#[test]
fn a_pattern_that_names_no_secret_is_allowed() {
    let policy = policy_with(&["contrase\u{f1}as*"]);
    for pattern in ["s*", "i*", "contrase\u{f1}"] {
        assert_eq!(
            run(&policy, "Glob", json!({ "pattern": pattern })),
            Decision::Allow,
            "{pattern}"
        );
    }
}

/// R-15: a name is one name however its accent is written, as on the Mac's disk.
#[test]
fn an_accent_written_in_two_parts_is_the_same_name() {
    let policy = policy_with(&["contrase\u{f1}as*"]);
    for file in ["contrase\u{f1}as.txt", "CONTRASEN\u{303}AS.txt"] {
        assert_eq!(
            run(&policy, "Read", json!({"file_path": file})),
            Decision::Refuse(Refusal::SecretFile),
            "{file}"
        );
    }
}

/// AC-15: found by the review: a `?` or a set for the letter with the accent hides nothing.
#[test]
fn a_wildcard_does_not_hide_a_letter_with_an_accent() {
    for (secret, globs) in [
        (
            "contrase\u{f1}as*",
            [
                "contrase?as*",
                "contrase[\u{f1}]as*",
                "contrase?as.txt",
                "contrase[\u{f1}n]as.t*",
            ],
        ),
        (
            "pa\u{df}wort*",
            ["pa?wort*", "pa[\u{df}]wort*", "pa?wort.txt", "pa?wort.t*"],
        ),
    ] {
        for glob in globs {
            assert_eq!(
                run(
                    &policy_with(&[secret]),
                    "Grep",
                    json!({"pattern": "x", "glob": glob, "output_mode": "content"})
                ),
                Decision::Refuse(Refusal::SecretFile),
                "{glob}"
            );
        }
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
    let policy = policy();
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
        json!({"file": "%2Fetc%2Fhosts"}),
        json!({"text": "please open /etc/hosts."}),
        json!({"text": "(see \"../other/a.rs\")"}),
        json!({"a": {"/etc/hosts": 1}}),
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
    // A link to a folder where only some files are secret, told by the folder's own name.
    for (name, input) in [
        (
            "Grep",
            json!({"pattern": "x", "path": "cfg", "glob": "config.json"}),
        ),
        ("Glob", json!({"pattern": "cfg/config*"})),
        ("Glob", json!({"pattern": "config*", "path": "cfg"})),
    ] {
        let links = [("cfg", "/work/sample/.docker")];
        assert_eq!(
            decide_linked(&policy, name, &input, &Seen::default(), &links),
            Decision::Refuse(Refusal::SecretFile),
            "{input}"
        );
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
        only_reads: true,
    };
    assert_eq!(
        decide(&call, &policy, &Seen::default(), 0),
        Decision::Refuse(Refusal::OutsideFolders)
    );
}

/// AC-15: a path below a folder named as a secret is refused however deep it goes; one written
/// from the root is not refused for a folder above the project (`/private/tmp` for `/tmp`).
#[test]
fn a_written_path_is_judged_from_where_it_starts() {
    for (path, decision) in [
        ("secrets/a/b/c.md", Decision::Refuse(Refusal::SecretFile)),
        ("/other/secrets/work/sample/c.md", Decision::Allow),
        ("/other/.git/config", Decision::Refuse(Refusal::SecretFile)),
    ] {
        let input = json!({"file_path": path});
        let links = [(path, "/work/sample/c.md")];
        assert_eq!(
            decide_linked(&policy(), "Read", &input, &Seen::default(), &links),
            decision,
            "{path}"
        );
    }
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
            only_reads: true,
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
        // Finder's `Q1/Q2` is `Q1:Q2` on the disk.
        ("Grep", &content, "Q1:Q2/.env:3:KEY=1"),
        ("Grep", &content, "Q1:Q2/.env-2-KEY=1"),
        ("Grep", &content, "12:24 notes/.env:3:KEY=1"),
        ("Grep", &content, "12:24:2026/.env:3:KEY=1"),
        ("Grep", &content, "12:24:2026/.env-2-KEY=1"),
        ("Grep", &content, "Invoices 24:12:2026/.env:3:KEY=1"),
        ("Grep", &content, "Invoices 24:12:2026/.env-2-KEY=1"),
        ("Grep", &content, "notes/12:24:2026/.env:3:KEY=1"),
        ("Grep", &content, "12:24:30:x/.env:3:KEY=1"),
        ("Grep", &content, "a::b/.env:3:KEY=1"),
        ("Grep", &files, ".docker//config.json"),
        ("Grep", &files, "Q1:Q2/.env"),
        ("Grep", &files, "Q1:Q2/.env:4"),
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
        (
            "Grep",
            &content,
            "CHANGELOG.md:12:Removed config/.env on 2026-12-24",
        ),
        ("Grep", &content, "app.log:3:GET /.git/config at 10:30:00"),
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
    assert!(RunPolicy::new(Vec::new(), BTreeMap::new(), &[]).is_err());
    for server in ["My GitHub", "a__b", "a_", ""] {
        let servers = BTreeMap::from([(server.to_owned(), "github".to_owned())]);
        let folders = vec![PathBuf::from(ROOT)];
        assert!(RunPolicy::new(folders, servers, &[]).is_err(), "{server}");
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
        // From `d` to `f` to some that match names.
        ".{d..f}nv",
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
    for path in [".git", ".docker"] {
        for glob in ["", " ", ",", "{}", "!HEAD", "HEAD !x"] {
            let input = json!({"pattern": "x", "path": path, "glob": glob});
            assert_eq!(
                run(&policy(), "Grep", input),
                Decision::Refuse(Refusal::SecretFile),
                "{path} {glob:?}"
            );
        }
    }
    let links = [
        ("gitlink", "/work/sample/.git"),
        ("/work/sample/gitlink", "/work/sample/.git"),
    ];
    for input in [
        json!({"pattern": "x", "path": "gitlink"}),
        json!({"pattern": "x", "path": "gitlink", "glob": "config"}),
        json!({"pattern": "x", "glob": "gitlink/*"}),
        json!({"pattern": "x", "glob": "gitlink/conf*"}),
        json!({"pattern": "x", "glob": "src/*.rs gitlink/**"}),
        json!({"pattern": "x", "glob": "{src,gitlink}/*"}),
        json!({"pattern": "x", "glob": "/work/sample/gitlink/c*"}),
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

/// AC-15: a mark no one sees before a path.
#[test]
fn a_path_behind_a_hidden_mark_is_refused() {
    assert_eq!(
        run(
            &policy(),
            "Read",
            json!({"file_path": "\u{feff}/etc/hosts"})
        ),
        Decision::Refuse(Refusal::Unreadable)
    );
}

/// AC-15, R-17: what plainly names a secret or a link out never reaches the card; a plain word of
/// a sentence is no file.
#[test]
fn a_file_named_in_a_text_is_looked_up() {
    let decided = |text: &str| {
        let links = [
            ("My Drive", "/work/outside"),
            ("linked/..", "/work/outside"),
            ("plain.md", "/work/sample/.env"),
        ];
        let input = json!({ "q": text });
        decide_linked(
            &policy(),
            "mcp__files__get_text",
            &input,
            &Seen::default(),
            &links,
        )
    };
    for (text, refusal) in [
        (".env", Refusal::SecretFile),
        ("credentials", Refusal::SecretFile),
        ("see a/server.pem, please", Refusal::SecretFile),
        ("open plain.md.", Refusal::SecretFile),
        ("My Drive", Refusal::OutsideFolders),
        // The dots are the path, not the end of the sentence.
        ("what is in .. now", Refusal::OutsideFolders),
        ("list linked/.. please", Refusal::OutsideFolders),
    ] {
        assert_eq!(decided(text), Decision::Refuse(refusal), "{text}");
    }
    assert_eq!(decided("rotate credentials"), UNKNOWN);
}

/// R-17: a long text is read in the time and the room of its own length.
#[test]
fn a_long_text_takes_no_more_room() {
    let text = "2026-12-23 10:30:15 src/a.rs:12: note\n".repeat(5_000);
    let named = paths("mcp__files__open_item", &json!({ "q": text }));
    let room: usize = named.iter().map(String::len).sum();
    assert!(room < 3 * text.len(), "{room} for {}", text.len());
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
            let seen = paths(name, &input);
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
                only_reads: true,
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

/// AC-13: a name in the middle of a path is the project's own.
#[test]
fn odd_names_of_the_project_are_read() {
    for path in ["routes/$id.tsx", "a b/c.md", "100%.md", "notes~"] {
        assert_eq!(
            run(&policy(), "Read", json!({ "file_path": path })),
            Decision::Allow,
            "{path}"
        );
    }
}

/// AC-15: a set or a `?` among the first letters hides the start of a secret's name no better.
#[test]
fn a_set_does_not_hide_the_start_of_a_secrets_name() {
    let grep = |glob: &str| run(&policy(), "Grep", json!({"pattern": "x", "glob": glob}));
    for glob in [
        ".en*",
        "[.]en*",
        ".[e]n*",
        ".[e]*",
        "?en*",
        ".?n*",
        "[s]ecr*",
        "[xs]ecr*",
        "[c]red*",
        "k[u]be*",
        "**/[s]ecret*",
    ] {
        assert_eq!(grep(glob), Decision::Refuse(Refusal::SecretFile), "{glob}");
    }
    for glob in [
        "[0-9]*.md",
        "*.?s",
        "?*.rs",
        "[a-c]*",
        "main.r?",
        "[A-Z]pp*.tsx",
        "src/id/*.ts",
        "kube/*.yaml",
        "id",
    ] {
        assert_eq!(grep(glob), Decision::Allow, "{glob}");
    }
}

/// AC-15, R-13c: a count is a number, not words that a search program could take for an option.
#[test]
fn a_count_is_a_number() {
    for value in [json!("--pre=x"), json!("/etc"), json!(["1"]), json!("")] {
        for (name, mut input, field) in [
            ("Grep", json!({"pattern": "x"}), "head_limit"),
            ("Grep", json!({"pattern": "x"}), "-A"),
            ("Read", json!({"file_path": "a.md"}), "offset"),
        ] {
            input[field] = value.clone();
            assert_eq!(
                run(&policy(), name, input.clone()),
                Decision::Refuse(Refusal::Unreadable),
                "{name} {input}"
            );
        }
    }
    let input =
        json!({"pattern": "x", "-A": 3, "head_limit": "20", "-i": true, "multiline": false});
    assert_eq!(run(&policy(), "Grep", input), Decision::Allow);
}

/// AC-50d: found by the properties: in a list of patterns, a link with a space in its name.
#[test]
fn a_link_with_a_space_in_a_list_is_looked_up() {
    for (pattern, link) in [
        ("My Drive,src", "My Drive"),
        ("src, My Drive", "My Drive"),
        ("src My,Drive", "My,Drive"),
    ] {
        for (name, input) in [
            ("Glob", json!({ "pattern": pattern })),
            ("Grep", json!({"pattern": "x", "glob": pattern})),
        ] {
            let links = [(link, "/work/outside")];
            assert_eq!(
                decide_linked(&policy(), name, &input, &Seen::default(), &links),
                Decision::Refuse(Refusal::OutsideFolders),
                "{name} {pattern}"
            );
        }
    }
}

/// AC-15: a `[` in the middle of a name opens a set, not a secret's name.
#[test]
fn a_set_of_letters_in_an_ordinary_name_is_searched() {
    assert_eq!(
        run(&policy(), "Glob", json!({"pattern": "a[0-9].md"})),
        Decision::Allow
    );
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

/// Spec 922, R-17, and AC-13: a deep task reads nothing of a preset's pulls, which hold what the
/// agent and the sync ask a service for. Without any, the policy answers every call the same, for
/// every word of the presets as a tool, and denies the same on the command line.
#[test]
fn no_pull_of_a_preset_changes_a_deep_task() {
    let settings = |text: &'static str| text.lines().filter(|l| !l.trim_start().starts_with('#'));
    let presets = crate::registry::BUILT_IN.iter();
    let words: BTreeSet<&str> = presets
        .flat_map(|&(_, text)| settings(text))
        .flat_map(|line| line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'))
        .filter(|word| !word.is_empty())
        .collect();
    let shipped = policy();
    let answers = |policy: &RunPolicy| {
        let mut answers = Vec::new();
        for server in ["my-google", "my-github", "my-linear"] {
            for word in &words {
                let tool = format!("mcp__{server}__{word}");
                for input in [json!({}), json!({ *word: "x" }), json!({ "query": word })] {
                    answers.push(run(policy, &tool, input));
                }
            }
        }
        (answers, policy.denied_tools())
    };
    let expected = answers(&shipped);
    let mut without = shipped.clone();
    for id in PRESETS {
        let preset = without.presets.get_mut(id).expect("the preset");
        let pulls = std::mem::take(&mut preset.pulls);
        // And it would show: a policy that took a pull's tool into its own lists answers otherwise,
        // to a call that is among those compared.
        for pull in pulls {
            assert!(words.contains(pull.tool.as_str()), "{}", pull.tool);
            let tool = format!("mcp__my-{id}__{}", pull.tool);
            let mut reads = shipped.clone();
            let preset = reads.presets.get_mut(id).expect("the preset");
            preset.forbidden_tools.push(pull.tool);
            let answer = |policy: &RunPolicy| run(policy, &tool, json!({}));
            assert_ne!(answer(&reads), answer(&shipped), "{tool}");
        }
    }
    assert_eq!(answers(&without), expected);
}
