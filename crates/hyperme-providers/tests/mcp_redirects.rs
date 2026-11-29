//! Coordinator's review of PR 342: an MCP server's redirect to another origin is not followed,
//! so the bearer token and the tool call never leave the server the preset names. Against a
//! local redirector and the fake MCP server; no network.

mod fake_mcp;

use std::sync::Arc;

use fake_mcp::FakeMcp;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::mcp::{AccountAuth, RemoteServer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Answers every request with a 307 to `target`.
async fn redirector(target: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let target = target.clone();
            tokio::spawn(async move {
                let mut buffer = [0u8; 8192];
                let _ = stream.read(&mut buffer).await;
                let reply = format!(
                    "HTTP/1.1 307 Temporary Redirect\r\nlocation: {target}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    });
    url
}

#[tokio::test]
async fn a_redirect_to_another_origin_is_not_followed() {
    let elsewhere = FakeMcp::start(Arc::new(|_| true)).await;
    let url = redirector(elsewhere.url().to_owned()).await;
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("github:work", "fake-gh-token").unwrap();
    let server = RemoteServer::new(
        "issues",
        &url,
        Arc::new(AccountAuth::stored(store, "github:work", None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::November, 29).unwrap()),
    );
    assert!(server.list_tools().await.is_err());
    assert!(
        elsewhere.auth_headers().is_empty(),
        "the token reached another origin"
    );
    assert!(elsewhere.messages().is_empty());
}
