//! A live check against the real Speechmatics service, run by hand only: dictations and cancels
//! a moment apart, as in the owner's speed test of 29 November 2026, on one key. Every session
//! must open at once (under a second, so without the busy retry) and none may be refused. On
//! the free plan (2 places, each held ~10 s after its connection opens) this fails by design;
//! it is the check after a plan upgrade.
//!
//! `HYPERME_LIVE_SPEECHMATICS_KEY=… cargo test -p hyperme-providers --test speechmatics_live -- --ignored --nocapture`
//!
//! It sends silence only, about a minute of audio in all. It never prints the key.

use std::time::{Duration, Instant};

use hyperme_core::config;
use hyperme_core::traits::{LiveSession, SpeechProvider};
use hyperme_providers::speechmatics::{MAX_CHUNK_SAMPLES, Speechmatics};

/// Speaks for `ms` in real time, in 100 ms frames of silence.
async fn speak<L: LiveSession>(session: &mut L, ms: u64) -> Result<(), String> {
    for _ in 0..ms / 100 {
        session
            .send_audio(&vec![0i16; MAX_CHUNK_SAMPLES])
            .await
            .map_err(|e| e.message)?;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "calls the real Speechmatics service with the owner's key"]
async fn dictations_and_cancels_a_moment_apart_all_open_at_once() {
    let Ok(key) = std::env::var("HYPERME_LIVE_SPEECHMATICS_KEY") else {
        panic!("set HYPERME_LIVE_SPEECHMATICS_KEY");
    };
    let speech = Speechmatics::new(&config::Config::default().speech, key);
    // (what, spoken ms, then the gap before the next key-down)
    let mut plan = Vec::new();
    for _ in 0..8 {
        plan.push(("dictation", 1500, 700));
    }
    for _ in 0..4 {
        plan.push(("cancel", 500, 300));
    }
    for _ in 0..6 {
        plan.push(("dictation", 1500, 700));
    }
    let start = Instant::now();
    let (mut refused, mut slow) = (0, 0);
    for (n, (what, spoken, gap)) in plan.into_iter().enumerate() {
        let opened = Instant::now();
        let outcome = match speech.open().await {
            Err(error) => Err(error.message),
            Ok(mut session) => {
                let open_ms = opened.elapsed().as_millis();
                if open_ms >= 1000 {
                    slow += 1;
                }
                let spoke = speak(&mut session, spoken).await;
                let result = match (what, spoke) {
                    (_, Err(e)) => Err(e),
                    ("cancel", Ok(())) => {
                        drop(session);
                        Ok(open_ms)
                    }
                    (_, Ok(())) => session
                        .finish()
                        .await
                        .map(|_| open_ms)
                        .map_err(|e| e.message),
                };
                result
            }
        };
        match &outcome {
            Ok(open_ms) => println!(
                "{:>6} ms  #{n:<2} {what:<9} opened in {open_ms} ms",
                start.elapsed().as_millis()
            ),
            Err(message) => {
                refused += 1;
                println!(
                    "{:>6} ms  #{n:<2} {what:<9} FAILED: {message}",
                    start.elapsed().as_millis()
                );
            }
        }
        tokio::time::sleep(Duration::from_millis(gap)).await;
    }
    println!("failed: {refused}, opens over 1 s (a retry was needed): {slow}");
    assert_eq!((refused, slow), (0, 0));
}

/// Probe, by hand: one session closed properly, then Speechmatics' own count of sessions in use
/// (`Info` `concurrent_session_usage`, sent after each handshake) every half second.
#[tokio::test]
#[ignore = "calls the real Speechmatics service with the owner's key"]
async fn probe_how_long_a_closed_session_is_counted() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let key = std::env::var("HYPERME_LIVE_SPEECHMATICS_KEY").expect("key");
    let endpoint = config::Config::default().speech.endpoint;
    let connect = || {
        let mut request = endpoint.as_str().into_client_request().unwrap();
        let mut auth = format!("Bearer {key}")
            .parse::<tokio_tungstenite::tungstenite::http::HeaderValue>()
            .unwrap();
        auth.set_sensitive(true);
        request.headers_mut().insert("Authorization", auth);
        tokio_tungstenite::connect_async(request)
    };
    let usage = |text: &str| -> Option<String> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        (v["type"] == "concurrent_session_usage").then(|| {
            format!(
                "usage {} of {} (updated {})",
                v["usage"], v["quota"], v["last_updated"]
            )
        })
    };
    let t0 = Instant::now();
    let at = || t0.elapsed().as_millis();
    let (mut ws, _) = connect().await.unwrap();
    let start = serde_json::json!({"message": "StartRecognition",
        "audio_format": {"type": "raw", "encoding": "pcm_s16le", "sample_rate": 24000},
        "transcription_config": {"model": config::Config::default().speech.model, "language": "multi"}});
    ws.send(Message::text(start.to_string())).await.unwrap();
    let mut sent = 0;
    loop {
        let Some(Ok(Message::Text(t))) = ws.next().await else {
            panic!("closed")
        };
        if let Some(u) = usage(t.as_str()) {
            println!("{:>6} ms  session's own handshake: {u}", at());
        }
        if t.as_str().contains("RecognitionStarted") {
            println!("{:>6} ms  started", at());
            break;
        }
    }
    for _ in 0..15 {
        ws.send(Message::binary(vec![0u8; MAX_CHUNK_SAMPLES * 2]))
            .await
            .unwrap();
        sent += 1;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    ws.send(Message::text(r#"{"message":"ForceEndOfUtterance"}"#))
        .await
        .unwrap();
    ws.send(Message::text(
        serde_json::json!({"message":"EndOfStream","last_seq_no":sent}).to_string(),
    ))
    .await
    .unwrap();
    println!("{:>6} ms  EndOfStream sent", at());
    while let Some(Ok(m)) = ws.next().await {
        if let Message::Text(t) = &m {
            let kind = serde_json::from_str::<serde_json::Value>(t.as_str()).unwrap()["message"]
                .as_str()
                .unwrap_or("")
                .to_owned();
            println!("{:>6} ms  got {kind}", at());
            if kind == "EndOfTranscript" {
                break;
            }
        }
        if m.is_close() {
            println!("{:>6} ms  server closed", at());
            break;
        }
    }
    ws.send(Message::Close(None)).await.ok();
    while let Some(Ok(m)) = ws.next().await {
        if m.is_close() {
            break;
        }
    }
    println!("{:>6} ms  close handshake done", at());
    drop(ws);
    for _ in 0..24 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let (mut probe, _) = connect().await.unwrap();
        if let Ok(Some(Ok(Message::Text(t)))) =
            tokio::time::timeout(Duration::from_secs(2), probe.next()).await
        {
            println!(
                "{:>6} ms  probe: {}",
                at(),
                usage(t.as_str()).unwrap_or_else(|| t.as_str().chars().take(80).collect())
            );
        }
        probe.send(Message::Close(None)).await.ok();
        while let Ok(Some(Ok(m))) = tokio::time::timeout(Duration::from_secs(1), probe.next()).await
        {
            if m.is_close() {
                break;
            }
        }
    }
}
