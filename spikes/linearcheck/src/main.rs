//! Live check of Linear's MCP sign-in and tool answers (spec 382, slice 1). Throwaway.
//!
//! Prints facts only: yes/no, numbers, key names and the shapes of answers with every value
//! replaced by its type. Tokens, codes, the verifier and the client id stay in memory and are
//! never printed; both tokens are revoked at the end. Run from `spikes/linearcheck/`:
//! `cargo run --release`. The browser opens Linear's consent page once.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rmcp::transport::auth::AuthorizationManager;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

const SERVER: &str = "https://mcp.linear.app/mcp";
const ISSUER: &str = "https://mcp.linear.app";
const CLIENT_NAME: &str = "HyperMe live check";
/// HyperMe's production redirect is `http://127.0.0.1:<port>/`; the registration names no port.
const REGISTERED_REDIRECT: &str = "http://127.0.0.1/";
const SEARCH_RUNS: usize = 7;

/// Facts in the order found, printed at the end.
#[derive(Default)]
struct Facts(Vec<(String, String)>);

impl Facts {
    fn put(&mut self, key: &str, value: impl ToString) {
        let value = value.to_string();
        println!("  {key}: {value}");
        self.0.push((key.to_owned(), value));
    }
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// The value with every leaf replaced by its type; arrays show their length and first item.
fn shape(value: &Value) -> Value {
    match value {
        Value::Null => json!("null"),
        Value::Bool(_) => json!("bool"),
        Value::Number(_) => json!("number"),
        Value::String(_) => json!("string"),
        Value::Array(items) => match items.first() {
            Some(first) => json!({ "array_len": items.len(), "item": shape(first) }),
            None => json!({ "array_len": 0 }),
        },
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), shape(v))).collect())
        }
    }
}

fn random() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow!("random: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Only the OAuth `error` code of a refused token request, never the body.
fn oauth_error(body: &Value) -> String {
    body.get("error")
        .and_then(Value::as_str)
        .unwrap_or("(none)")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(64)
        .collect()
}

struct Tokens {
    access: String,
    refresh: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let mut facts = Facts::default();

    // 1. The unsigned request and its challenge.
    println!("1. Unsigned initialize");
    let response = http
        .post(SERVER)
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}))
        .send()
        .await?;
    let challenge = response
        .headers()
        .get("www-authenticate")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    facts.put("unsigned_status", response.status().as_u16());
    facts.put(
        "challenge_has_resource_metadata",
        yes(challenge.contains("resource_metadata=")),
    );

    // 2. Discovery through rmcp's auth feature, then HyperMe's own checks (R-4).
    println!("2. Discovery (rmcp auth)");
    let t = Instant::now();
    let mut manager = AuthorizationManager::new(SERVER)
        .await
        .context("rmcp manager")?;
    let resolution = manager
        .resolve_metadata_from_challenge(Some(&challenge))
        .await
        .context("rmcp resolve_metadata")?;
    facts.put("rmcp_discovery_ms", t.elapsed().as_millis());
    facts.put("rmcp_discovery_source", format!("{:?}", resolution.source));
    let meta = resolution.metadata.clone();
    let prm: Value = http
        .get(format!("{ISSUER}/.well-known/oauth-protected-resource/mcp"))
        .send()
        .await?
        .json()
        .await?;
    let host_ok = |u: &str| {
        Url::parse(u)
            .map(|u| u.scheme() == "https" && u.host_str() == Some("mcp.linear.app"))
            .unwrap_or(false)
    };
    let revocation = meta
        .additional_fields
        .get("revocation_endpoint")
        .and_then(Value::as_str)
        .map(str::to_owned);
    facts.put("resource_equals_server_url", yes(prm["resource"] == SERVER));
    facts.put(
        "issuer_equals_pinned",
        yes(meta.issuer.as_deref() == Some(ISSUER)),
    );
    facts.put(
        "endpoints_https_same_host",
        yes(host_ok(&meta.authorization_endpoint)
            && host_ok(&meta.token_endpoint)
            && meta.registration_endpoint.as_deref().is_some_and(host_ok)
            && revocation.as_deref().is_some_and(host_ok)),
    );
    facts.put(
        "s256_offered",
        yes(meta
            .code_challenge_methods_supported
            .as_ref()
            .is_some_and(|m| m.iter().any(|m| m == "S256"))),
    );
    facts.put(
        "iss_parameter_supported",
        yes(meta
            .additional_fields
            .get("authorization_response_iss_parameter_supported")
            == Some(&json!(true))),
    );
    facts.put(
        "revocation_endpoint_path",
        revocation
            .as_deref()
            .and_then(|u| Url::parse(u).ok())
            .map(|u| u.path().to_owned())
            .unwrap_or_default(),
    );

    if std::env::args().any(|a| a == "--discover-only") {
        return Ok(());
    }

    // 3. One registration through rmcp, handed to our own flow.
    println!("3. Registration (rmcp auth)");
    manager.set_metadata(meta.clone());
    let t = Instant::now();
    let client = manager
        .register_client(CLIENT_NAME, REGISTERED_REDIRECT, &["read", "write"])
        .await
        .context("rmcp register_client")?;
    facts.put("rmcp_register_ms", t.elapsed().as_millis());
    facts.put(
        "registration_client_secret_issued",
        yes(client.client_secret.is_some()),
    );
    let client_id = client.client_id;

    // 4. Consent in the browser, loopback on a port the OS picks (not in the registration).
    println!("4. Consent: approve in the browser, in the throwaway workspace");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://127.0.0.1:{port}/");
    let verifier = random()?;
    let challenge_s256 = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random()?;
    let mut consent = Url::parse(&meta.authorization_endpoint)?;
    consent
        .query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("scope", "read write")
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge_s256)
        .append_pair("code_challenge_method", "S256")
        .append_pair("resource", SERVER);
    tokio::process::Command::new("open")
        .arg(consent.as_str())
        .status()
        .await?;
    let t = Instant::now();
    let params = tokio::time::timeout(Duration::from_secs(600), wait_for_redirect(&listener))
        .await
        .context("no redirect in 10 minutes")??;
    drop(listener);
    facts.put("consent_wait_s", t.elapsed().as_secs());
    if let Some(error) = params.get("error") {
        bail!(
            "consent refused: {}",
            oauth_error(&json!({ "error": error }))
        );
    }
    facts.put(
        "redirect_state_matches",
        yes(params.get("state") == Some(&state)),
    );
    facts.put("redirect_has_iss", yes(params.contains_key("iss")));
    facts.put(
        "redirect_iss_equals_issuer",
        yes(params.get("iss").map(String::as_str) == Some(ISSUER)),
    );
    facts.put(
        "redirect_param_names",
        params.keys().cloned().collect::<Vec<_>>().join(","),
    );
    let code = params
        .get("code")
        .cloned()
        .ok_or_else(|| anyhow!("no code"))?;

    // 5. The code exchange, with `resource`.
    println!("5. Code exchange");
    let t = Instant::now();
    let (status, body) = token_request(
        &http,
        &meta.token_endpoint,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("client_id", &client_id),
            ("code_verifier", &verifier),
            ("resource", SERVER),
        ],
    )
    .await?;
    facts.put("exchange_ms", t.elapsed().as_millis());
    facts.put("exchange_status", status);
    if status != 200 {
        bail!("exchange refused: {}", oauth_error(&body));
    }
    facts.put("loopback_new_port_accepted", "yes");
    describe_token_answer(&mut facts, "exchange", &body);
    let mut tokens = Tokens {
        access: body["access_token"].as_str().unwrap_or_default().to_owned(),
        refresh: body["refresh_token"].as_str().map(str::to_owned),
    };
    describe_access_token(&mut facts, &tokens.access);

    // 6. MCP: tools/list and the reads (reads only; no write tool is called).
    println!("6. MCP session");
    let mut mcp = Mcp::open(&http, &tokens.access).await?;
    facts.put("mcp_session_id_header", yes(mcp.session.is_some()));
    facts.put("server_info", mcp.server_info.clone());
    let tools = mcp.request("tools/list", json!({})).await?;
    let tools = tools["tools"].as_array().cloned().unwrap_or_default();
    facts.put("tools_count", tools.len());
    let mut schemas = BTreeMap::new();
    println!("\n  TOOLS (name | annotations | required | optional)");
    for tool in &tools {
        let name = tool["name"].as_str().unwrap_or_default().to_owned();
        let props: Vec<String> = tool["inputSchema"]["properties"]
            .as_object()
            .map(|p| p.keys().cloned().collect())
            .unwrap_or_default();
        let required: Vec<String> = tool["inputSchema"]["required"]
            .as_array()
            .map(|r| {
                r.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let optional: Vec<&String> = props.iter().filter(|p| !required.contains(p)).collect();
        let ann = &tool["annotations"];
        let flags = [
            "readOnlyHint",
            "destructiveHint",
            "idempotentHint",
            "openWorldHint",
        ]
        .iter()
        .filter_map(|k| ann.get(*k).map(|v| format!("{k}={v}")))
        .collect::<Vec<_>>()
        .join(" ");
        println!(
            "  {name} | {flags} | {} | {}",
            required.join(","),
            optional
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(",")
        );
        schemas.insert(name, tool["inputSchema"].clone());
    }
    println!();
    for name in [
        "list_issues",
        "save_issue",
        "get_issue",
        "get_user",
        "list_teams",
    ] {
        if let Some(schema) = schemas.get(name) {
            println!(
                "  SCHEMA {name}: {}",
                serde_json::to_string(&strip_descriptions(schema))?
            );
        }
    }

    let teams = mcp.call("list_teams", json!({ "limit": 5 })).await?;
    facts.put("list_teams_shape", shape(&teams.payload));
    let team = first_id(&teams.payload).ok_or_else(|| anyhow!("no team id in list_teams"))?;

    let user = mcp.call("get_user", json!({ "query": "me" })).await?;
    facts.put("get_user_me_shape", shape(&user.payload));

    let page = mcp
        .call("list_issues", json!({ "assignee": "me", "limit": 2 }))
        .await?;
    facts.put("list_issues_shape", shape(&page.payload));
    facts.put("list_issues_structured_content", yes(page.structured));
    if let Some(cursor) = page.payload.get("cursor").and_then(Value::as_str) {
        let next = mcp
            .call(
                "list_issues",
                json!({ "assignee": "me", "limit": 2, "cursor": cursor }),
            )
            .await;
        facts.put("list_issues_cursor_page2_ok", yes(next.is_ok()));
    }
    let with_fields = mcp
        .call(
            "list_issues",
            json!({ "team": team, "limit": 2,
        "fields": ["uuid", "id", "title", "url", "updatedAt", "statusType", "assigneeId"] }),
        )
        .await;
    match with_fields {
        Ok(answer) => facts.put("list_issues_fields_shape", shape(&answer.payload)),
        Err(error) => facts.put("list_issues_fields_error", first_line(&error)),
    }
    let by_state = mcp
        .call(
            "list_issues",
            json!({ "team": team, "limit": 2, "state": "unstarted" }),
        )
        .await;
    facts.put("list_issues_state_type_accepted", yes(by_state.is_ok()));

    // 7. No write: the owner chose no test issue (3 December 2026). save_issue is not called.
    println!("7. save_issue skipped (owner: no test issue)");
    facts.put("save_issue_called", "no (not checked live, checked later)");
    let team_issues = mcp
        .call("list_issues", json!({ "team": team, "limit": 5 }))
        .await?;
    let identifier = first_issue_key(&team_issues.payload);
    facts.put("team_has_an_issue_to_read", yes(identifier.is_some()));

    // 8. Search latency (`query`) on whatever the workspace already holds.
    println!("8. list_issues query search x{SEARCH_RUNS}");
    let mut ms = Vec::new();
    let mut hits = 0;
    for _ in 0..SEARCH_RUNS {
        let t = Instant::now();
        let answer = mcp
            .call(
                "list_issues",
                json!({ "query": "Linear", "team": team, "limit": 10 }),
            )
            .await?;
        ms.push(t.elapsed().as_millis());
        hits = count_issue_keys(&answer.payload);
    }
    ms.sort();
    facts.put("search_ms_median", ms[ms.len() / 2]);
    facts.put(
        "search_ms_min_max",
        format!("{}-{}", ms[0], ms[ms.len() - 1]),
    );
    facts.put("search_hits", hits);

    // 9. get_issue by identifier and by uuid, on an existing issue.
    if let Some(identifier) = &identifier {
        let got = mcp.call("get_issue", json!({ "id": identifier })).await?;
        facts.put("get_issue_shape", shape(&got.payload));
        let uuid = got
            .payload
            .get("uuid")
            .and_then(Value::as_str)
            .map(str::to_owned);
        facts.put("get_issue_has_uuid", yes(uuid.is_some()));
        if let Some(uuid) = uuid {
            let by_uuid = mcp.call("get_issue", json!({ "id": uuid })).await;
            facts.put("get_issue_by_uuid_ok", yes(by_uuid.is_ok()));
        }
    }

    // 10. A bad token on the MCP server.
    let bad = http
        .post(SERVER)
        .bearer_auth("not-a-token")
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .send()
        .await?;
    facts.put("bad_token_status", bad.status().as_u16());

    // 11. One refresh, with `resource`; rotation; reuse of the old refresh token.
    println!("11. Refresh");
    // Every token issued and then superseded, so step 12 revokes it too (kept in memory only).
    let mut superseded: Vec<(String, &'static str)> = Vec::new();
    let old_refresh = tokens
        .refresh
        .clone()
        .ok_or_else(|| anyhow!("no refresh token"))?;
    let t = Instant::now();
    let (status, body) = token_request(
        &http,
        &meta.token_endpoint,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &old_refresh),
            ("client_id", &client_id),
            ("resource", SERVER),
        ],
    )
    .await?;
    facts.put("refresh_ms", t.elapsed().as_millis());
    facts.put("refresh_status", status);
    if status == 200 {
        describe_token_answer(&mut facts, "refresh", &body);
        let new_refresh = body["refresh_token"].as_str().map(str::to_owned);
        facts.put(
            "refresh_rotates",
            yes(new_refresh.as_ref().is_some_and(|r| *r != old_refresh)),
        );
        let new_access = body["access_token"].as_str().unwrap_or_default().to_owned();
        facts.put(
            "refresh_new_access_differs",
            yes(new_access != tokens.access),
        );
        superseded.push((tokens.access.clone(), "access_token"));
        tokens = Tokens {
            access: new_access,
            refresh: new_refresh.or(Some(old_refresh.clone())),
        };
        mcp = Mcp::open(&http, &tokens.access).await?;
        facts.put(
            "new_access_token_works",
            yes(mcp.request("tools/list", json!({})).await.is_ok()),
        );
        let (status, body) = token_request(
            &http,
            &meta.token_endpoint,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &old_refresh),
                ("client_id", &client_id),
                ("resource", SERVER),
            ],
        )
        .await?;
        facts.put("old_refresh_reuse_status", status);
        for (key, hint) in [
            ("access_token", "access_token"),
            ("refresh_token", "refresh_token"),
        ] {
            if let Some(token) = body[key].as_str() {
                superseded.push((token.to_owned(), hint));
            }
        }
        facts.put("old_refresh_reuse_error", oauth_error(&body));
        let still = Mcp::open(&http, &tokens.access).await.is_ok();
        facts.put("access_after_reuse_still_works", yes(still));
    } else {
        facts.put("refresh_error", oauth_error(&body));
    }

    // 12. Revoke both tokens at the published endpoint; check they are dead.
    println!("12. Revoke");
    let revoke_url = revocation
        .clone()
        .unwrap_or_else(|| meta.token_endpoint.clone());
    if let Some(refresh) = &tokens.refresh {
        let r = http
            .post(&revoke_url)
            .form(&[
                ("token", refresh.as_str()),
                ("token_type_hint", "refresh_token"),
                ("client_id", &client_id),
            ])
            .send()
            .await?;
        facts.put("revoke_refresh_status", r.status().as_u16());
    }
    let r = http
        .post(&revoke_url)
        .form(&[
            ("token", tokens.access.as_str()),
            ("token_type_hint", "access_token"),
            ("client_id", &client_id),
        ])
        .send()
        .await?;
    facts.put("revoke_access_status", r.status().as_u16());
    let mut extra = Vec::new();
    for (token, hint) in &superseded {
        let r = http
            .post(&revoke_url)
            .form(&[
                ("token", token.as_str()),
                ("token_type_hint", *hint),
                ("client_id", &client_id),
            ])
            .send()
            .await?;
        extra.push(r.status().as_u16().to_string());
    }
    facts.put("revoke_superseded_statuses", extra.join(","));
    tokio::time::sleep(Duration::from_secs(3)).await;
    let after = http.post(SERVER).bearer_auth(&tokens.access)
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":CLIENT_NAME,"version":"0"}}}))
        .send().await?;
    facts.put("access_after_revoke_status", after.status().as_u16());
    if let Some(refresh) = &tokens.refresh {
        let (status, body) = token_request(
            &http,
            &meta.token_endpoint,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh),
                ("client_id", &client_id),
                ("resource", SERVER),
            ],
        )
        .await?;
        facts.put("refresh_after_revoke_status", status);
        facts.put("refresh_after_revoke_error", oauth_error(&body));
    }

    println!("\nFACTS");
    for (k, v) in &facts.0 {
        println!("{k}\t{v}");
    }
    Ok(())
}

fn first_line(error: &anyhow::Error) -> String {
    error
        .to_string()
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect()
}

fn strip_descriptions(schema: &Value) -> Value {
    match schema {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| k.as_str() != "description")
                .map(|(k, v)| (k.clone(), strip_descriptions(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(strip_descriptions).collect()),
        other => other.clone(),
    }
}

/// The first `id` found in a list answer (a team's id; kept in memory only).
fn first_id(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => map
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| map.values().find_map(first_id)),
        Value::Array(items) => items.iter().find_map(first_id),
        _ => None,
    }
}

/// The first issue key (`identifier`, or an `id` shaped like `ABC-1`) in a list answer.
fn first_issue_key(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => map
            .get("identifier")
            .and_then(Value::as_str)
            .or_else(|| {
                map.get("id")
                    .and_then(Value::as_str)
                    .filter(|id| looks_like_key(id))
            })
            .map(str::to_owned)
            .or_else(|| map.values().find_map(first_issue_key)),
        Value::Array(items) => items.iter().find_map(first_issue_key),
        _ => None,
    }
}

/// How many issue keys a list answer holds.
fn count_issue_keys(value: &Value) -> usize {
    match value {
        Value::Object(map) => {
            let own = map
                .get("identifier")
                .and_then(Value::as_str)
                .or_else(|| {
                    map.get("id")
                        .and_then(Value::as_str)
                        .filter(|id| looks_like_key(id))
                })
                .is_some();
            usize::from(own)
                + map
                    .iter()
                    .filter(|(k, _)| k.as_str() != "identifier" && k.as_str() != "id")
                    .map(|(_, v)| count_issue_keys(v))
                    .sum::<usize>()
        }
        Value::Array(items) => items.iter().map(count_issue_keys).sum(),
        _ => 0,
    }
}

fn looks_like_key(id: &str) -> bool {
    id.split_once('-').is_some_and(|(team, n)| {
        !team.is_empty()
            && team.chars().all(|c| c.is_ascii_alphanumeric())
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
    })
}

async fn wait_for_redirect(listener: &TcpListener) -> Result<BTreeMap<String, String>> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let mut buf = vec![0u8; 16 * 1024];
        let n = stream.read(&mut buf).await.unwrap_or(0);
        let text = String::from_utf8_lossy(&buf[..n]);
        let target = text
            .lines()
            .next()
            .and_then(|l| l.split(' ').nth(1))
            .unwrap_or("/")
            .to_owned();
        let url = Url::parse(&format!("http://127.0.0.1{target}"))?;
        let params: BTreeMap<String, String> = url
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        let page =
            "<!doctype html><title>HyperMe live check</title><p>Done. You can close this tab.</p>";
        let found = params.contains_key("code") || params.contains_key("error");
        let status = if found { "200 OK" } else { "404 Not Found" };
        let _ = stream.write_all(format!("HTTP/1.1 {status}\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{page}", page.len()).as_bytes()).await;
        if found {
            return Ok(params);
        }
    }
}

async fn token_request(
    http: &reqwest::Client,
    url: &str,
    form: &[(&str, &str)],
) -> Result<(u16, Value)> {
    let response = http
        .post(url)
        .header("accept", "application/json")
        .form(form)
        .send()
        .await?;
    let status = response.status().as_u16();
    let body = response.json::<Value>().await.unwrap_or(Value::Null);
    Ok((status, body))
}

fn describe_token_answer(facts: &mut Facts, step: &str, body: &Value) {
    let keys: Vec<&str> = body
        .as_object()
        .map(|m| m.keys().map(String::as_str).collect())
        .unwrap_or_default();
    facts.put(&format!("{step}_answer_keys"), keys.join(","));
    facts.put(
        &format!("{step}_token_type"),
        body["token_type"].as_str().unwrap_or("(none)"),
    );
    facts.put(&format!("{step}_expires_in_s"), &body["expires_in"]);
    facts.put(
        &format!("{step}_scope"),
        body["scope"].as_str().unwrap_or("(none)"),
    );
    facts.put(
        &format!("{step}_has_refresh_token"),
        yes(body["refresh_token"].is_string()),
    );
    for key in ["refresh_token_expires_in", "refresh_expires_in"] {
        if let Some(v) = body.get(key) {
            facts.put(&format!("{step}_{key}"), v);
        }
    }
}

/// Whether the access token is a JWT, and if so its claim names and whether `aud` names the
/// resource. Claim values are never printed.
fn describe_access_token(facts: &mut Facts, token: &str) {
    let parts: Vec<&str> = token.split('.').collect();
    facts.put("access_token_is_jwt", yes(parts.len() == 3));
    facts.put("access_token_len", token.len());
    if parts.len() == 3
        && let Ok(bytes) = URL_SAFE_NO_PAD.decode(parts[1])
        && let Ok(claims) = serde_json::from_slice::<Value>(&bytes)
    {
        let names: Vec<&str> = claims
            .as_object()
            .map(|m| m.keys().map(String::as_str).collect())
            .unwrap_or_default();
        facts.put("access_token_claims", names.join(","));
        let aud = &claims["aud"];
        facts.put(
            "access_token_aud_is_resource",
            yes(aud == SERVER
                || aud
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v == SERVER))),
        );
    }
}

/// A bare MCP client over streamable HTTP, enough for a spike.
struct Mcp<'a> {
    http: &'a reqwest::Client,
    token: String,
    session: Option<String>,
    server_info: String,
    next_id: u64,
}

struct Called {
    payload: Value,
    structured: bool,
}

impl<'a> Mcp<'a> {
    async fn open(http: &'a reqwest::Client, token: &str) -> Result<Self> {
        let mut mcp = Mcp {
            http,
            token: token.to_owned(),
            session: None,
            server_info: String::new(),
            next_id: 1,
        };
        let init = mcp
            .request(
                "initialize",
                json!({ "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": CLIENT_NAME, "version": "0.1.0" } }),
            )
            .await?;
        mcp.server_info = format!(
            "{} {} protocol {}",
            init["serverInfo"]["name"].as_str().unwrap_or("?"),
            init["serverInfo"]["version"].as_str().unwrap_or("?"),
            init["protocolVersion"].as_str().unwrap_or("?")
        );
        mcp.notify("notifications/initialized").await?;
        Ok(mcp)
    }

    fn post(&self, body: &Value) -> reqwest::RequestBuilder {
        let mut request = self
            .http
            .post(SERVER)
            .bearer_auth(&self.token)
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-06-18")
            .json(body);
        if let Some(session) = &self.session {
            request = request.header("mcp-session-id", session);
        }
        request
    }

    async fn notify(&self, method: &str) -> Result<()> {
        self.post(&json!({ "jsonrpc": "2.0", "method": method }))
            .send()
            .await?;
        Ok(())
    }

    async fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let response = self
            .post(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .send()
            .await?;
        let status = response.status();
        if let Some(session) = response
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
        {
            self.session = Some(session.to_owned());
        }
        let is_sse = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|c| c.starts_with("text/event-stream"));
        let text = response.text().await?;
        if !status.is_success() {
            bail!("{method}: HTTP {}", status.as_u16());
        }
        let messages: Vec<Value> = if is_sse {
            text.lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .filter_map(|d| serde_json::from_str(d.trim()).ok())
                .collect()
        } else {
            vec![serde_json::from_str(&text)?]
        };
        let reply = messages
            .into_iter()
            .find(|m| m["id"] == json!(id))
            .ok_or_else(|| anyhow!("{method}: no reply"))?;
        if let Some(error) = reply.get("error") {
            bail!("{method}: JSON-RPC error {}", error["code"]);
        }
        Ok(reply["result"].clone())
    }

    /// `tools/call`; the payload is `structuredContent` when given, else the first text item
    /// parsed as JSON. A tool error (`isError`) is an `Err` carrying only the error's length.
    async fn call(&mut self, name: &str, arguments: Value) -> Result<Called> {
        let result = self
            .request(
                "tools/call",
                json!({ "name": name, "arguments": arguments }),
            )
            .await?;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        if result["isError"] == json!(true) {
            bail!("{name}: tool error ({} characters)", text.len());
        }
        if let Some(structured) = result.get("structuredContent") {
            return Ok(Called {
                payload: structured.clone(),
                structured: true,
            });
        }
        let payload = serde_json::from_str(text)
            .unwrap_or_else(|_| json!({ "text_not_json_len": text.len() }));
        Ok(Called {
            payload,
            structured: false,
        })
    }
}
