use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Response};
use axum::routing::{get, post};
use axum::Router;
use bytes::Bytes;
use futures_util::StreamExt;
use nessa_agent_launch::spec::EgressProvider;
use nessa_model_egress::application::{
    KeyModels, KeyProbe, ModelGateway, ProviderKey, UpstreamRequest, UpstreamUsage,
};
use nessa_model_egress::domain::{Reported, RequestId};
use nessa_model_egress::infrastructure::anthropic::AnthropicGateway;
use nessa_model_egress::infrastructure::openai::OpenaiGateway;

#[derive(Default)]
struct Heard {
    headers: Vec<HeaderMap>,
}

type Shared = Arc<Mutex<Heard>>;

const ANTHROPIC_STREAM: &str = "event: message_start\r\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"cache_read_input_tokens\":3,\"cache_creation_input_tokens\":0,\"output_tokens\":1}}}\r\n\r\nevent: content_block_delta\ndata: {\"type\":\"content_block_delta\"}\n\nevent: message_delta\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":40}}\n\nevent: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";

const OPENAI_STREAM: &str = "data: {\"type\":\"response.created\"}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"input_tokens\":30,\"input_tokens_details\":{\"cached_tokens\":10},\"output_tokens\":7,\"output_tokens_details\":{\"reasoning_tokens\":2}}}}\n\n";

fn answer(content_type: &str, body: &'static str) -> Response<Body> {
    Response::builder()
        .header("content-type", content_type)
        .header("request-id", "req_anthropic_1")
        .header("x-request-id", "req_openai_1")
        .body(Body::from(body))
        .unwrap()
}

async fn messages(State(heard): State<Shared>, headers: HeaderMap, body: Bytes) -> Response<Body> {
    heard.lock().unwrap().headers.push(headers);
    let body = String::from_utf8_lossy(&body).into_owned();
    if body.contains("\"cut\"") {
        let chunks = futures_util::stream::iter(vec![
            Ok::<_, std::io::Error>(Bytes::from_static(
                b"event: message_start\ndata: {\"message\":{\"usage\":{\"input_tokens\":5}}}\n\n",
            )),
            Err(std::io::Error::other("cut")),
        ]);
        return Response::builder()
            .header("content-type", "text/event-stream")
            .body(Body::from_stream(chunks))
            .unwrap();
    }
    if body.contains("\"stream\":true") {
        return answer("text/event-stream; charset=utf-8", ANTHROPIC_STREAM);
    }
    if body.contains("\"bare\"") {
        return answer("application/json", r#"{"usage":{"output_tokens":4}}"#);
    }
    answer(
        "application/json",
        r#"{"usage":{"input_tokens":20,"cache_creation_input_tokens":8,"cache_creation":{"ephemeral_5m_input_tokens":6,"ephemeral_1h_input_tokens":2},"cache_read_input_tokens":0,"output_tokens":9,"server_tool_use":{"web_search_requests":1}}}"#,
    )
}

async fn responses(State(heard): State<Shared>, headers: HeaderMap) -> Response<Body> {
    heard.lock().unwrap().headers.push(headers);
    answer("text/event-stream", OPENAI_STREAM)
}

async fn models(State(heard): State<Shared>, headers: HeaderMap) -> Response<Body> {
    heard.lock().unwrap().headers.push(headers.clone());
    let presented = headers
        .get("x-api-key")
        .or_else(|| headers.get("authorization"))
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .trim_start_matches("Bearer ")
        .to_owned();
    let status = match presented.as_str() {
        "good" | "lists" | "more" | "none" => 200,
        "revoked" => 401,
        "banned" => 403,
        _ => 529,
    };
    Response::builder()
        .status(status)
        .body(Body::from(match presented.as_str() {
            "lists" => r#"{"data":[{"id":"model-a"},{"id":"model-b","owned_by":"x"}]}"#,
            "more" => r#"{"data":[{"id":"model-a"}],"has_more":true}"#,
            "none" => r#"{"data":[]}"#,
            _ => "{}",
        }))
        .unwrap()
}

async fn stub() -> (String, Shared) {
    let heard = Shared::default();
    let router = Router::new()
        .route("/v1/messages", post(messages))
        .route("/v1/responses", post(responses))
        .route("/v1/models", get(models))
        .with_state(heard.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (format!("http://{address}"), heard)
}

fn request(provider: EgressProvider, path: &str, body: &'static str) -> UpstreamRequest {
    UpstreamRequest {
        provider,
        method: "POST".into(),
        path: path.into(),
        headers: vec![("content-type".into(), "application/json".into())],
        body: Bytes::from_static(body.as_bytes()),
        model: "m".into(),
        stream: body.contains("\"stream\":true"),
    }
}

async fn usage_of(
    gateway: &dyn ModelGateway,
    request: UpstreamRequest,
) -> (Option<String>, UpstreamUsage) {
    let idempotency = RequestId::v7(1, [7; 10]);
    let exchange = gateway
        .forward(request, ProviderKey::new("sk-upstream".into()), idempotency)
        .await
        .unwrap();
    let _: Vec<_> = exchange.body.collect().await;
    (exchange.provider_request_id, exchange.usage.await.unwrap())
}

fn reported(usage: UpstreamUsage) -> nessa_model_egress::domain::UsageReport {
    match usage {
        UpstreamUsage::Reported(report) => report,
        UpstreamUsage::Missing => panic!("usage was missing"),
    }
}

#[tokio::test]
async fn the_anthropic_adapter_reads_usage_from_a_body_and_a_stream() {
    let (base, heard) = stub().await;
    let gateway = AnthropicGateway::new(base);
    let (id, usage) = usage_of(
        &gateway,
        request(
            EgressProvider::Anthropic,
            "/v1/messages",
            r#"{"model":"m"}"#,
        ),
    )
    .await;
    assert_eq!(id.as_deref(), Some("req_anthropic_1"));
    let report = reported(usage);
    assert_eq!(report.input_total, Reported::Count(20));
    assert_eq!(report.cache_write_total, Reported::Count(8));
    assert_eq!(report.cache_write_by_ttl.as_ref().map(Vec::len), Some(2));
    assert_eq!(report.server_tool_uses, Reported::Count(1));

    let (_, usage) = usage_of(
        &gateway,
        request(
            EgressProvider::Anthropic,
            "/v1/messages",
            r#"{"model":"m","stream":true}"#,
        ),
    )
    .await;
    let report = reported(usage);
    assert_eq!(report.input_total, Reported::Count(12));
    assert_eq!(report.cache_read, Reported::Count(3));
    assert_eq!(report.output, Reported::Count(40));

    let (_, usage) = usage_of(
        &gateway,
        request(
            EgressProvider::Anthropic,
            "/v1/messages",
            r#"{"model":"bare"}"#,
        ),
    )
    .await;
    let report = reported(usage);
    assert_eq!(report.input_total, Reported::Absent);
    assert_eq!(report.output, Reported::Count(4));

    match gateway
        .forward(
            request(
                EgressProvider::Anthropic,
                "/v1/messages",
                r#"{"model":"cut","stream":true}"#,
            ),
            ProviderKey::new("sk".into()),
            RequestId::v7(1, [2; 10]),
        )
        .await
    {
        Ok(exchange) => {
            let _: Vec<_> = exchange.body.collect().await;
            assert!(matches!(
                exchange.usage.await.unwrap(),
                UpstreamUsage::Missing
            ));
        }
        Err(failure) => assert_eq!(
            failure,
            nessa_model_egress::application::UpstreamFailure::Lost
        ),
    }

    let heard = heard.lock().unwrap();
    let first = &heard.headers[0];
    assert_eq!(first.get("x-api-key").unwrap(), "sk-upstream");
    assert_eq!(
        first.get("idempotency-key").unwrap().to_str().unwrap(),
        RequestId::v7(1, [7; 10]).to_string()
    );
}

#[tokio::test]
async fn the_openai_adapter_reads_usage_from_the_final_event() {
    let (base, heard) = stub().await;
    let gateway = OpenaiGateway::new(format!("{base}/v1"));
    let (id, usage) = usage_of(
        &gateway,
        request(
            EgressProvider::Openai,
            "/responses",
            r#"{"model":"m","stream":true}"#,
        ),
    )
    .await;
    assert_eq!(id.as_deref(), Some("req_openai_1"));
    let report = reported(usage);
    assert_eq!(report.input_total, Reported::Count(30));
    assert_eq!(report.cache_read, Reported::Count(10));
    assert_eq!(report.reasoning, Reported::Count(2));
    assert_eq!(
        heard.lock().unwrap().headers[0]
            .get("authorization")
            .unwrap(),
        "Bearer sk-upstream"
    );
}

#[tokio::test]
async fn a_body_dropped_before_its_end_reports_missing() {
    let (base, _) = stub().await;
    let gateway = AnthropicGateway::new(base);
    let exchange = gateway
        .forward(
            request(
                EgressProvider::Anthropic,
                "/v1/messages",
                r#"{"model":"m","stream":true}"#,
            ),
            ProviderKey::new("sk".into()),
            RequestId::v7(1, [1; 10]),
        )
        .await
        .unwrap();
    drop(exchange.body);
    assert!(matches!(
        exchange.usage.await.unwrap(),
        UpstreamUsage::Missing
    ));
}

#[tokio::test]
async fn spec_macc_003_a_key_probe_reads_only_the_answer_status() {
    let (base, heard) = stub().await;
    let anthropic = AnthropicGateway::new(base.clone());
    let openai = OpenaiGateway::new(format!("{base}/v1"));
    for gateway in [&anthropic as &dyn ModelGateway, &openai] {
        let forbidden = match gateway.provider() {
            EgressProvider::Anthropic => KeyProbe::Rejected,
            EgressProvider::Openai => KeyProbe::Accepted,
        };
        for (key, expected) in [
            ("good", KeyProbe::Accepted),
            ("revoked", KeyProbe::Rejected),
            ("banned", forbidden),
            ("overloaded", KeyProbe::Unanswered),
        ] {
            assert_eq!(
                gateway.probe(&ProviderKey::new(key.into())).await,
                expected,
                "{:?} {key}",
                gateway.provider()
            );
        }
    }
    {
        let heard = heard.lock().unwrap();
        assert_eq!(heard.headers[0]["anthropic-version"], "2023-06-01");
        assert_eq!(heard.headers[0]["x-api-key"], "good");
        assert_eq!(heard.headers[4]["authorization"], "Bearer good");
    }
    let closed = AnthropicGateway::new("http://127.0.0.1:9");
    assert_eq!(
        closed.probe(&ProviderKey::new("good".into())).await,
        KeyProbe::Unanswered
    );
}

#[tokio::test]
async fn spec_macc_007_only_a_whole_answered_list_says_which_models_a_key_has() {
    let (base, _) = stub().await;
    let anthropic = AnthropicGateway::new(base.clone());
    let openai = OpenaiGateway::new(format!("{base}/v1"));
    let listed = KeyModels::Listed(["model-a".to_owned(), "model-b".to_owned()].into());
    for gateway in [&anthropic as &dyn ModelGateway, &openai] {
        for (key, expected) in [
            ("lists", &listed),
            ("more", &KeyModels::Unknown),
            ("none", &KeyModels::Unknown),
            ("good", &KeyModels::Unknown),
            ("banned", &KeyModels::Unknown),
            ("overloaded", &KeyModels::Unknown),
        ] {
            let models = gateway.models(&ProviderKey::new(key.into())).await;
            assert_eq!(&models, expected, "{:?} {key}", gateway.provider());
        }
    }
    let closed = AnthropicGateway::new("http://127.0.0.1:9");
    assert_eq!(
        closed.models(&ProviderKey::new("lists".into())).await,
        KeyModels::Unknown
    );
}

#[tokio::test]
async fn the_key_file_keeps_each_key_until_it_is_cleared() {
    use nessa_model_egress::application::{ModelKeyWriter, ModelKeys};
    use nessa_model_egress::infrastructure::keys_file::FileModelKeys;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("model-keys.json");
    let keys = FileModelKeys::new(path.clone());
    let read = |org: &'static str, group: &'static str| {
        let keys = &keys;
        async move {
            keys.key(org, group, EgressProvider::Anthropic)
                .await
                .unwrap()
                .map(|key| key.expose().to_owned())
        }
    };
    assert_eq!(read("org", "red").await, None);
    keys.clear("org", "red", EgressProvider::Anthropic)
        .await
        .unwrap();
    assert!(!path.exists(), "clearing nothing writes nothing");
    keys.set(
        "org",
        "red",
        EgressProvider::Anthropic,
        &ProviderKey::new("k1".into()),
    )
    .await
    .unwrap();
    keys.set(
        "org",
        "blue",
        EgressProvider::Anthropic,
        &ProviderKey::new("k2".into()),
    )
    .await
    .unwrap();
    let replaced = keys
        .set(
            "org",
            "red",
            EgressProvider::Anthropic,
            &ProviderKey::new("k3".into()),
        )
        .await
        .unwrap();
    assert_eq!(
        replaced.map(|key| key.expose().to_owned()).as_deref(),
        Some("k1")
    );
    assert_eq!(read("org", "red").await.as_deref(), Some("k3"));
    assert_eq!(read("org", "blue").await.as_deref(), Some("k2"));
    assert_eq!(read("other", "red").await, None);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "the key file is private");
    }
    keys.clear("org", "red", EgressProvider::Anthropic)
        .await
        .unwrap();
    assert_eq!(read("org", "red").await, None);
    assert_eq!(read("org", "blue").await.as_deref(), Some("k2"));
    std::fs::write(&path, b"not json").unwrap();
    assert!(keys
        .set(
            "org",
            "red",
            EgressProvider::Anthropic,
            &ProviderKey::new("k4".into())
        )
        .await
        .is_err());
}
