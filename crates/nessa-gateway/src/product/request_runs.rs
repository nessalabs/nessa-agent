use std::future::Future;

use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
use nessa_telemetry::{Failure, Run, RunId, Runs, StartedBy};
use tracing::Instrument;

const UNKNOWN: &str = "unknown_method";

pub(super) fn begin(runs: &Runs, frame: &RequestFrame) -> Run {
    runs.begin(
        RunId::read(&frame.id),
        StartedBy::Request(run_method(frame)),
    )
}

pub(crate) async fn of_http(
    runs: Runs,
    name: &'static str,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let run = runs.begin(None, StartedBy::Request(name));
    let span = tracing::error_span!("run", id = %run.id());
    let answer = run.carry(next.run(request)).instrument(span).await;
    if answer.status().is_server_error() && !run.has_failed() {
        let failure = Failure::of_request(name, answer.status().as_str());
        run.raise_failed(failure, Some(run.age()));
    }
    answer
}

fn run_method(frame: &RequestFrame) -> &'static str {
    ProductMethod::parse(&frame.method).map_or(UNKNOWN, ProductMethod::as_str)
}

pub(super) async fn answered<Answer>(
    run: &Run,
    method: &str,
    answering: impl Future<Output = Answer>,
    message: impl FnOnce(&Answer) -> Option<&OutgoingMessage>,
) -> Answer {
    let answer = carried(run, answering).await;
    if let Some(code) = message(&answer).and_then(refusal) {
        told(run, method, code);
    }
    answer
}

pub(super) fn carried<Work: Future>(
    run: &Run,
    work: Work,
) -> impl Future<Output = Work::Output> + use<Work> {
    let span = tracing::error_span!("run", id = %run.id());
    run.carry(work).instrument(span)
}

pub(super) fn told(run: &Run, method: &str, code: &str) {
    if is_outage(code) {
        broke(run, method, code);
    }
}

pub(super) fn broke(run: &Run, method: &str, problem: &str) {
    if !run.has_failed() {
        run.raise_failed(Failure::of_request(method, problem), Some(run.age()));
    }
}

pub(super) fn refused(runs: &Runs, frame: &RequestFrame, code: &'static str) {
    let run = begin(runs, frame);
    let method = run_method(frame);
    run.raise_failed(Failure::of_request(method, code), Some(run.age()));
}

pub(super) fn refusal(response: &OutgoingMessage) -> Option<&str> {
    let OutgoingMessage::Response(ResponseFrame {
        ok: false,
        error: Some(error),
        ..
    }) = response
    else {
        return None;
    };
    Some(error.code.as_str())
}

fn is_outage(code: &str) -> bool {
    const OUTAGES: [&str; 5] = [
        "internal_error",
        "unavailable",
        "unconfirmed",
        "timeout",
        "unreachable",
    ];
    OUTAGES.iter().any(|outage| code.ends_with(outage))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(id: &str, method: &str) -> RequestFrame {
        serde_json::from_value(serde_json::json!({
            "type": "req", "id": id, "method": method, "params": {}
        }))
        .unwrap()
    }

    #[test]
    fn spec_devrun_002_a_request_keeps_the_id_it_came_with_when_it_is_one() {
        assert_eq!(
            begin(&Runs::default(), &frame("0123456789AB", "page.list"))
                .id()
                .as_str(),
            "0123456789AB"
        );
        assert_ne!(
            begin(&Runs::default(), &frame("my secret", "page.list"))
                .id()
                .as_str(),
            "my secret"
        );
    }

    #[tokio::test]
    async fn spec_devrun_002_what_an_http_request_starts_is_in_its_one_run() {
        use axum::{body::Body, extract::Request, http::StatusCode, routing::put, Router};
        use nessa_telemetry::{testing::Told, Fact};
        use tower::ServiceExt;

        let told = Told::new();
        let runs = told.runs();
        let handler = async || {
            Run::here().raise(Fact::new("test.asked"));
            let work = nessa_telemetry::spawn(async {
                Run::here().raise(Fact::new("test.done"));
            });
            work.await.unwrap();
            StatusCode::NO_CONTENT
        };
        let layer = axum::middleware::from_fn(move |request, next| {
            of_http(runs.clone(), "test.upload", request, next)
        });
        let request = Request::put("/").body(Body::empty()).unwrap();
        let answer = Router::new()
            .route("/", put(handler).layer(layer))
            .oneshot(request)
            .await
            .unwrap();
        assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        let facts = told.about("test.");
        assert_eq!(facts.len(), 2);
        assert_eq!(facts[0].0, facts[1].0);
        assert_eq!(told.works("test.asked")[0].0, "test.upload");
    }

    #[tokio::test]
    async fn spec_devrun_001_an_http_outage_is_told_once() {
        use axum::{body::Body, extract::Request, http::StatusCode, routing::get, Router};
        use nessa_telemetry::{Event, Shape, Sink, Telemetry};
        use std::sync::{Arc, Mutex};
        use tower::ServiceExt;

        #[derive(Clone, Default)]
        struct Kept(Arc<Mutex<Vec<String>>>);
        impl Sink for Kept {
            fn emit(&self, event: &Event) {
                if let Shape::Failed { failure, .. } = event.shape() {
                    let told = format!("{} {}", failure.step(), failure.problem());
                    self.0.lock().unwrap().push(told);
                }
            }
        }
        let kept = Kept::default();
        let telemetry = Telemetry::new(vec![Box::new(kept.clone())], 8).unwrap();
        let runs = Runs::new(telemetry.clone());
        let bare = async || StatusCode::SERVICE_UNAVAILABLE;
        let told_before = async || {
            Run::here().raise_failed(Failure::new("store", "write", "full"), None);
            StatusCode::SERVICE_UNAVAILABLE
        };
        let refused = async || StatusCode::UNAUTHORIZED;
        let layer = axum::middleware::from_fn(move |request, next| {
            of_http(runs.clone(), "test.upload", request, next)
        });
        let router = Router::new()
            .route("/bare", get(bare))
            .route("/told", get(told_before))
            .route("/refused", get(refused))
            .layer(layer);
        for path in ["/bare", "/told", "/refused"] {
            let request = Request::get(path).body(Body::empty()).unwrap();
            router.clone().oneshot(request).await.unwrap();
        }
        assert!(telemetry.flush(std::time::Duration::from_secs(10)));
        assert_eq!(*kept.0.lock().unwrap(), ["test.upload 503", "write full"]);
    }

    #[tokio::test]
    async fn spec_devrun_001_an_outage_as_the_answer_is_told_once() {
        use nessa_telemetry::{Event, Shape, Sink, Telemetry};
        use std::sync::{Arc, Mutex};

        #[derive(Clone, Default)]
        struct Kept(Arc<Mutex<Vec<String>>>);
        impl Sink for Kept {
            fn emit(&self, event: &Event) {
                if let Shape::Failed { failure, .. } = event.shape() {
                    let told = format!("{} {}", failure.step(), failure.problem());
                    self.0.lock().unwrap().push(told);
                }
            }
        }
        let kept = Kept::default();
        let telemetry = Telemetry::new(vec![Box::new(kept.clone())], 8).unwrap();
        let runs = Runs::new(telemetry.clone());
        let answer = |code: &'static str, fails: bool| {
            let run = runs.begin(None, StartedBy::Request("page.list"));
            async move {
                let answering = async {
                    if fails {
                        Run::here().raise_failed(Failure::new("store", "read", "broken"), None);
                    }
                    super::super::socket::failure("1", code)
                };
                answered(&run, "page.list", answering, |answer| Some(answer)).await
            }
        };
        refused(&runs, &frame("1", "page.list"), "temporarily_unavailable");
        answer("forbidden", false).await;
        answer("temporarily_unavailable", false).await;
        answer("temporarily_unavailable", true).await;
        assert!(telemetry.flush(std::time::Duration::from_secs(10)));
        assert_eq!(
            *kept.0.lock().unwrap(),
            [
                "page.list temporarily_unavailable",
                "page.list temporarily_unavailable",
                "read broken"
            ]
        );
    }

    #[test]
    fn an_outage_is_told_apart_from_a_refusal() {
        for code in [
            "temporarily_unavailable",
            "vault_audit_unavailable",
            "publish_unconfirmed",
            "internal_error",
            "read_timeout",
        ] {
            assert!(is_outage(code), "{code}");
        }
        for code in [
            "forbidden",
            "invalid_request",
            "stale_change",
            "vault_locked",
        ] {
            assert!(!is_outage(code), "{code}");
        }
    }
}
