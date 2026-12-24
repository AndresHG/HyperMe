//! Spec 560, slice 1b: the provider layer's three clients against a local server with recorded
//! event streams (AC-13, AC-14, AC-19, AC-20a). No test calls a paid API or needs a key.

mod chat_server;

use chat_server::*;
use hyperme_core::config::ReasoningWire;
use hyperme_core::llm::{End, Event, LanguageModel, Message, Output, Request, ToolChoice};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_providers::llm::{AnthropicMessages, AnyModel, OpenAiChat, OpenAiResponses};
use serde_json::{Value, json};

const KEY: &str = "not-a-real-key-for-tests";

#[derive(Debug, Clone, Copy)]
enum Kind {
    Chat,
    Responses,
    Messages,
}

const KINDS: [Kind; 3] = [Kind::Chat, Kind::Responses, Kind::Messages];

/// Each client on the provider whose protocol it speaks in the catalogue.
fn client(kind: Kind, base: &str) -> AnyModel {
    match kind {
        Kind::Chat => {
            AnyModel::Chat(OpenAiChat::new("groq", base, "openai/gpt-oss-20b", KEY).unwrap())
        }
        Kind::Responses => {
            AnyModel::Responses(OpenAiResponses::new("openai", base, "gpt-6-luna", KEY).unwrap())
        }
        Kind::Messages => AnyModel::Messages(
            AnthropicMessages::new("anthropic", base, "claude-haiku-5-5", KEY).unwrap(),
        ),
    }
}

fn sse(events: &[Value]) -> Answer {
    let mut text = String::new();
    for event in events {
        // The event name line, as Anthropic and OpenAI send it; the client reads `data:` alone.
        if let Some(name) = event["type"].as_str() {
            text.push_str(&format!("event: {name}\n"));
        }
        text.push_str(&format!("data: {event}\n\n"));
    }
    answer("200 OK", "text/event-stream", &text)
}

fn chat_sse(chunks: &[Value]) -> Answer {
    let mut text = String::new();
    for chunk in chunks {
        text.push_str(&format!("data: {chunk}\n\n"));
    }
    text.push_str("data: [DONE]\n\n");
    answer("200 OK", "text/event-stream", &text)
}

fn request() -> Request<'static> {
    Request {
        system: "Rules.".to_owned(),
        messages: vec![Message::User(
            "<question>Capital of Peru?</question>".to_owned(),
        )],
        tools: &[],
        tool_choice: ToolChoice::Auto,
        output: Output::Text,
        reasoning: ReasoningWire::Omit,
        max_output_tokens: None,
        stream: true,
        usage: true,
        pass_back_reasoning: true,
        role: "tasks",
    }
}

async fn run(model: &AnyModel) -> (Vec<Event>, Result<(), Error>) {
    let mut events = Vec::new();
    let result = model.stream(&request(), &mut |e| events.push(e)).await;
    (events, result)
}

/// A recorded stream per client: thinking, the text "Li" "ma.", a `day_context` call with its
/// arguments in pieces, and usage of 42 in and 30 out (thinking included).
fn recorded(kind: Kind) -> Answer {
    match kind {
        Kind::Chat => chat_sse(&[
            json!({"choices": [{"index": 0, "delta": {"reasoning": "secret plan"}}]}),
            json!({"choices": [{"index": 0, "delta": {"content": "Li"}}]}),
            json!({"choices": [{"index": 0, "delta": {"content": "ma."}}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "id": "call_9", "type": "function", "function": {"name": "day_context", "arguments": ""}}]}}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "function": {"arguments": "{\"range\":"}}]}}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "function": {"arguments": "\"today\"}"}}]}}]}),
            json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 42, "completion_tokens": 30}}),
        ]),
        Kind::Responses => sse(&[
            json!({"type": "response.created", "sequence_number": 0, "response": {"id": "resp_1", "status": "in_progress"}}),
            json!({"type": "response.output_item.added", "sequence_number": 1, "output_index": 0, "item": {"type": "reasoning", "id": "rs_1", "summary": []}}),
            json!({"type": "response.output_item.done", "sequence_number": 2, "output_index": 0, "item": {"type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "secret plan"}}),
            json!({"type": "response.output_text.delta", "sequence_number": 3, "item_id": "msg_1", "output_index": 1, "content_index": 0, "delta": "Li"}),
            json!({"type": "response.output_text.delta", "sequence_number": 4, "item_id": "msg_1", "output_index": 1, "content_index": 0, "delta": "ma."}),
            json!({"type": "response.output_item.added", "sequence_number": 5, "output_index": 2, "item": {"type": "function_call", "id": "fc_1", "call_id": "call_9", "name": "day_context", "arguments": ""}}),
            json!({"type": "response.function_call_arguments.delta", "sequence_number": 6, "item_id": "fc_1", "output_index": 2, "delta": "{\"range\":"}),
            json!({"type": "response.function_call_arguments.delta", "sequence_number": 7, "item_id": "fc_1", "output_index": 2, "delta": "\"today\"}"}),
            json!({"type": "response.function_call_arguments.done", "sequence_number": 8, "item_id": "fc_1", "output_index": 2, "arguments": "{\"range\":\"today\"}"}),
            json!({"type": "response.output_item.done", "sequence_number": 9, "output_index": 2, "item": {"type": "function_call", "id": "fc_1", "call_id": "call_9", "name": "day_context", "arguments": "{\"range\":\"today\"}", "status": "completed"}}),
            json!({"type": "response.completed", "sequence_number": 10, "response": {"id": "resp_1", "status": "completed", "usage": {"input_tokens": 42, "output_tokens": 30, "output_tokens_details": {"reasoning_tokens": 20}, "total_tokens": 72}}}),
        ]),
        Kind::Messages => sse(&[
            json!({"type": "message_start", "message": {"id": "msg_1", "type": "message", "role": "assistant", "content": [], "model": "claude-haiku-5-5", "stop_reason": null, "usage": {"input_tokens": 42, "output_tokens": 1}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "secret plan"}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig-1"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "ping"}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Li"}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "ma."}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "content_block_start", "index": 2, "content_block": {"type": "tool_use", "id": "call_9", "name": "day_context", "input": {}}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "{\"range\":"}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "\"today\"}"}}),
            json!({"type": "content_block_stop", "index": 2}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use", "stop_sequence": null}, "usage": {"output_tokens": 30}}),
            json!({"type": "message_stop"}),
        ]),
    }
}

/// AC-13 (R-1c): each client turns its recorded stream into the same text pieces, the same tool
/// call with parsed arguments and the same usage; thinking adds no text, only output tokens, and
/// comes back as an opaque item only where the API needs it passed back.
#[tokio::test]
async fn ac13_each_client_reads_its_stream_into_the_same_events() {
    for kind in KINDS {
        let (base, _) = serve(models(), recorded(kind)).await;
        let (events, result) = run(&client(kind, &base)).await;
        result.unwrap();
        let text: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                Event::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, ["Li", "ma."], "{kind:?}");
        let calls: Vec<&Event> = events
            .iter()
            .filter(|e| matches!(e, Event::ToolCall { .. }))
            .collect();
        assert_eq!(
            calls,
            [&Event::ToolCall {
                id: "call_9".to_owned(),
                name: "day_context".to_owned(),
                arguments: json!({"range": "today"}),
            }],
            "{kind:?}"
        );
        let usage: Vec<&Event> = events
            .iter()
            .filter(|e| matches!(e, Event::Usage { .. }))
            .collect();
        assert_eq!(
            usage,
            [&Event::Usage {
                input: 42,
                output: 30
            }],
            "{kind:?}"
        );
        assert_eq!(events.last(), Some(&Event::End(End::ToolUse)), "{kind:?}");
        let reasoning = events
            .iter()
            .filter(|e| matches!(e, Event::Reasoning(_)))
            .count();
        // Messages: the thinking block. Responses: the reasoning item, and the call's own item,
        // replayed as returned with its id. Chat completions: nothing to pass back.
        let expected = match kind {
            Kind::Chat => 0,
            Kind::Responses => 2,
            Kind::Messages => 1,
        };
        assert_eq!(reasoning, expected, "{kind:?}");
    }
}

/// AC-14 (R-1d): an error the provider reports after the first text piece ends the request with
/// an error naming the provider and the model; the piece already sent stays sent.
#[tokio::test]
async fn ac14_an_error_after_the_first_piece_names_the_provider_and_model() {
    let streams = [
        (
            Kind::Chat,
            chat_sse(&[
                json!({"choices": [{"index": 0, "delta": {"content": "Li"}}]}),
                json!({"error": {"message": "overloaded"}}),
            ]),
        ),
        (
            Kind::Responses,
            sse(&[
                json!({"type": "response.output_text.delta", "delta": "Li"}),
                json!({"type": "response.failed", "response": {"status": "failed", "error": {"code": "server_error", "message": "overloaded"}}}),
            ]),
        ),
        (
            Kind::Responses,
            sse(&[
                json!({"type": "response.output_text.delta", "delta": "Li"}),
                json!({"type": "response.incomplete", "response": {"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}}}),
            ]),
        ),
        (
            Kind::Messages,
            sse(&[
                json!({"type": "message_start", "message": {"usage": {"input_tokens": 5}}}),
                json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
                json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Li"}}),
                json!({"type": "error", "error": {"type": "overloaded_error", "message": "Overloaded"}}),
            ]),
        ),
    ];
    for (kind, stream) in streams {
        let (base, _) = serve(models(), stream).await;
        let model = client(kind, &base);
        let (events, result) = run(&model).await;
        assert_eq!(
            events.first(),
            Some(&Event::Text("Li".to_owned())),
            "{kind:?}"
        );
        let error = result.unwrap_err();
        assert!(
            error.message.contains(model.provider()) && error.message.contains(model.model()),
            "{kind:?}: {}",
            error.message
        );
    }
}

/// AC-14 (R-1d): a stream that closes before Anthropic's `message_stop` or Responses'
/// `response.completed` is an answer cut off, so it ends with an error naming the provider and
/// the model; a chat completions stream without `[DONE]` stays as it was.
#[tokio::test]
async fn ac14_a_stream_that_ends_early_is_an_error() {
    let streams = [
        (
            Kind::Messages,
            sse(&[
                json!({"type": "message_start", "message": {"usage": {"input_tokens": 5}}}),
                json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
                json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Li"}}),
            ]),
        ),
        (
            Kind::Responses,
            sse(&[json!({"type": "response.output_text.delta", "delta": "Li"})]),
        ),
    ];
    for (kind, stream) in streams {
        let (base, _) = serve(models(), stream).await;
        let model = client(kind, &base);
        let (_, result) = run(&model).await;
        let error = result.unwrap_err();
        assert!(
            error.message.contains(model.provider())
                && error.message.contains(model.model())
                && error.message.contains("ended early"),
            "{kind:?}: {}",
            error.message
        );
    }
    let no_done = answer(
        "200 OK",
        "text/event-stream",
        &format!(
            "data: {}\n\n",
            json!({"choices": [{"index": 0, "delta": {"content": "Li"}}]})
        ),
    );
    // Issue #641: a chat stream that closes with no `finish_reason` and no `[DONE]` stopped
    // before the end too; with `[DONE]` alone it is whole (`cleanup_layer.rs`, i3).
    let (base, _) = serve(models(), no_done).await;
    let model = client(Kind::Chat, &base);
    let (_, result) = run(&model).await;
    let error = result.unwrap_err();
    assert!(error.message.contains("ended early"), "{}", error.message);
}

/// AC-14 (R-1d): an answer the output cap cut off ends with an error naming the provider and
/// the model, as Responses' `response.incomplete` does.
#[tokio::test]
async fn ac14_an_answer_cut_at_the_token_limit_is_an_error() {
    let streams = [
        (
            Kind::Chat,
            chat_sse(&[
                json!({"choices": [{"index": 0, "delta": {"content": "Li"}}]}),
                json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "length"}]}),
            ]),
        ),
        (
            Kind::Messages,
            sse(&[
                json!({"type": "message_start", "message": {"usage": {"input_tokens": 5}}}),
                json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
                json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Li"}}),
                json!({"type": "content_block_stop", "index": 0}),
                json!({"type": "message_delta", "delta": {"stop_reason": "max_tokens"}, "usage": {"output_tokens": 8192}}),
                json!({"type": "message_stop"}),
            ]),
        ),
        (
            Kind::Responses,
            sse(&[json!({"type": "response.incomplete", "response": {
                "status": "incomplete",
                "incomplete_details": {"reason": "max_output_tokens"},
            }})]),
        ),
    ];
    for (kind, stream) in streams {
        let (base, _) = serve(models(), stream).await;
        let model = client(kind, &base);
        let (_, result) = run(&model).await;
        let error = result.unwrap_err();
        assert_eq!(error.kind, ErrorKind::CutOff);
        assert!(
            error.message.contains(model.provider())
                && error.message.contains(model.model())
                && error.message.contains("token limit"),
            "{kind:?}: {}",
            error.message
        );
    }
}

/// AC-19 (R-8): no client's error shows the key, for 401, 403, 404 and 500 answers whose body
/// echoes it; a rejected key is an Auth error.
#[tokio::test]
async fn ac19_no_error_shows_the_key() {
    let body = format!("{{\"error\":{{\"message\":\"bad request with key {KEY}\"}}}}");
    for kind in KINDS {
        for status in [
            "401 Unauthorized",
            "403 Forbidden",
            "404 Not Found",
            "500 Internal Server Error",
        ] {
            let (base, _) = serve(models(), answer(status, "application/json", &body)).await;
            let (_, result) = run(&client(kind, &base)).await;
            let error = result.unwrap_err();
            assert!(
                !error.message.contains(KEY),
                "{kind:?} {status}: {}",
                error.message
            );
            if status.starts_with("40") && !status.starts_with("404") {
                assert_eq!(error.kind, ErrorKind::Auth, "{kind:?} {status}");
            }
        }
    }
}

/// A whole answer of "OK", as each API sends it unstreamed.
fn ok_answer(kind: Kind) -> Answer {
    let body = match kind {
        Kind::Chat => {
            json!({"choices": [{"index": 0, "message": {"role": "assistant", "content": "OK"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 1}})
        }
        Kind::Responses => {
            json!({"id": "resp_1", "status": "completed", "output": [{"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "OK"}]}], "usage": {"input_tokens": 9, "output_tokens": 1}})
        }
        Kind::Messages => {
            json!({"id": "msg_1", "type": "message", "role": "assistant", "content": [{"type": "text", "text": "OK"}], "stop_reason": "end_turn", "usage": {"input_tokens": 9, "output_tokens": 1}})
        }
    };
    answer("200 OK", "application/json", &body.to_string())
}

/// AC-20a (R-2): each client's `check` succeeds with a good key and a known model, and fails
/// naming the provider for a 401 and the model for an unknown model.
#[tokio::test]
async fn ac20a_check_tests_the_key_and_the_model() {
    for kind in KINDS {
        let (base, seen) = serve(models(), ok_answer(kind)).await;
        let model = client(kind, &base);
        model.check().await.unwrap();
        let sent = seen.lock().unwrap()[0].clone();
        assert!(!sent.contains("\"stream\":true"), "{kind:?}: {sent}");

        let (base, _) = serve(
            models(),
            answer("401 Unauthorized", "application/json", "{}"),
        )
        .await;
        let error = client(kind, &base).check().await.unwrap_err();
        assert!(
            error.message.contains(model.provider()),
            "{kind:?}: {}",
            error.message
        );

        let (base, _) = serve(
            models(),
            answer(
                "404 Not Found",
                "application/json",
                r#"{"error":{"type":"not_found_error","code":"model_not_found","message":"model not found"}}"#,
            ),
        )
        .await;
        let error = client(kind, &base).check().await.unwrap_err();
        assert!(
            error.message.contains(model.model()),
            "{kind:?}: {}",
            error.message
        );
    }
}

/// What a client makes of an end reason: the `End` it hands on, or an error (`None`).
fn ending(events: &[Event], result: &Result<(), Error>) -> Option<End> {
    result.as_ref().ok()?;
    events.iter().rev().find_map(|e| match e {
        Event::End(end) => Some(end.clone()),
        _ => None,
    })
}

/// "Half", then the end `reason`, streamed (`stream`) or whole, the way `kind`'s API says so.
fn ended(kind: Kind, reason: &str, stream: bool) -> Answer {
    match (kind, stream) {
        (Kind::Chat, true) => chat_sse(&[
            json!({"choices": [{"index": 0, "delta": {"content": "Half"}}]}),
            json!({"choices": [{"index": 0, "delta": {}, "finish_reason": reason}]}),
        ]),
        (Kind::Chat, false) => answer(
            "200 OK",
            "application/json",
            &json!({"choices": [{"message": {"content": "Half"}, "finish_reason": reason}]})
                .to_string(),
        ),
        (Kind::Messages, true) => sse(&[
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 9}}}),
            json!({"type": "content_block_start", "index": 0,
                "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                "delta": {"type": "text_delta", "text": "Half"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta", "delta": {"stop_reason": reason},
                "usage": {"output_tokens": 3}}),
            json!({"type": "message_stop"}),
        ]),
        (Kind::Messages, false) => answer(
            "200 OK",
            "application/json",
            &json!({"content": [{"type": "text", "text": "Half"}], "stop_reason": reason})
                .to_string(),
        ),
        (Kind::Responses, _) => {
            let mut response = if reason == "completed" {
                json!({"status": "completed"})
            } else {
                json!({"status": "incomplete", "incomplete_details": {"reason": reason}})
            };
            if stream {
                let kind = if reason == "completed" {
                    "response.completed"
                } else {
                    "response.incomplete"
                };
                sse(&[
                    json!({"type": "response.output_text.delta", "delta": "Half"}),
                    json!({"type": kind, "response": response}),
                ])
            } else {
                response["output"] = json!([{"type": "message",
                    "content": [{"type": "output_text", "text": "Half"}]}]);
                answer("200 OK", "application/json", &response.to_string())
            }
        }
    }
}

/// Issue #641, i3, from the verifier of PR 829: every end reason each API documents, on each
/// client, streamed and whole. Only a finished answer ends in `Stop`: chat completions' `stop`,
/// Messages' `end_turn` and `stop_sequence` (the model wrote one of the request's stop
/// sequences: the answer is whole), a `completed` response. A cut-off answer is an error
/// (`None`); every other reason is handed on as `Other`, which cleanup fails. Docs read on
/// 10 December 2026: OpenAI's chat completion chunk (`finish_reason`), Anthropic's "Handling stop
/// reasons", OpenAI's Response object (`incomplete_details.reason`).
#[tokio::test]
async fn i3_every_documented_end_reason_on_each_client() {
    let other = |r: &str| Some(End::Other(r.to_owned()));
    let cases = [
        (Kind::Chat, "stop", Some(End::Stop)),
        (Kind::Chat, "tool_calls", Some(End::ToolUse)),
        (Kind::Chat, "length", None),
        (Kind::Chat, "content_filter", other("content_filter")),
        (Kind::Chat, "function_call", other("function_call")),
        (Kind::Responses, "completed", Some(End::Stop)),
        (Kind::Responses, "max_output_tokens", None),
        (Kind::Responses, "max_messages", None),
        (Kind::Responses, "content_filter", None),
        (Kind::Responses, "steered", None),
        (Kind::Messages, "end_turn", Some(End::Stop)),
        (Kind::Messages, "stop_sequence", Some(End::Stop)),
        (Kind::Messages, "tool_use", Some(End::ToolUse)),
        (Kind::Messages, "max_tokens", None),
        (Kind::Messages, "refusal", other("refusal")),
        (Kind::Messages, "pause_turn", other("pause_turn")),
        (
            Kind::Messages,
            "model_context_window_exceeded",
            other("model_context_window_exceeded"),
        ),
    ];
    for (kind, reason, want) in cases {
        for stream in [true, false] {
            let (base, _) = serve(models(), ended(kind, reason, stream)).await;
            let model = client(kind, &base);
            let mut events = Vec::new();
            let request = Request {
                stream,
                ..request()
            };
            let result = model.stream(&request, &mut |e| events.push(e)).await;
            assert_eq!(
                ending(&events, &result),
                want,
                "{kind:?} {reason} stream={stream}: {result:?} {events:?}"
            );
        }
    }
}
