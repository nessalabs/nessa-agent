use crate::cli::infrastructure::hosted::{
    answered_with_code, callback_path, token_store, LoopbackReturn,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use nessa_client_core::hosted::{
    authorize_probe_refused, callback_code, current_token, gateway_origin, sign_in, sign_out,
    token_times, Answer, AuthorizationRequest, HeldTokens, HostedError, HostedHttp, HostedTokens,
    ReturnAddress, TokenStore,
};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{mpsc, Mutex, MutexGuard},
};

const GATEWAY: &str = "https://team.example.com";
const ISSUER: &str = "https://idp.example.com";

fn jwt(exp: u64, iat: u64) -> String {
    let claims = URL_SAFE_NO_PAD.encode(json!({"exp": exp, "iat": iat}).to_string());
    format!("e30.{claims}.sig")
}

#[derive(Default)]
struct Provider {
    /// What the token endpoint answers, in order.
    answers: Mutex<Vec<Answer>>,
    posted: Mutex<Vec<Vec<(String, String)>>>,
    hosted: bool,
    issuer: Option<&'static str>,
    presented: Option<&'static str>,
    scopes: Option<&'static [&'static str]>,
}

impl HostedHttp for Provider {
    fn get(&self, url: &str) -> Result<Answer, HostedError> {
        let body = if url == format!("{GATEWAY}/.well-known/nessa-identity") {
            if !self.hosted {
                return Ok(Answer {
                    status: 404,
                    body: Value::Null,
                });
            }
            json!({"issuer": ISSUER, "clientId": "client", "audience": "client", "scopes": self.scopes.unwrap_or(&["openid", "offline_access"]), "presentedToken": self.presented.unwrap_or("id_token"), "authorizeParameters": [{"name": "organization_id", "value": "org"}, {"name": "redirect_uri", "value": "https://evil.example.com/cb"}]})
        } else if url == format!("{ISSUER}/.well-known/openid-configuration") {
            json!({"issuer": self.issuer.unwrap_or(ISSUER), "authorization_endpoint": format!("{ISSUER}/authorize"), "token_endpoint": format!("{ISSUER}/token")})
        } else {
            return Err(HostedError::Unreachable);
        };
        Ok(Answer { status: 200, body })
    }
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, HostedError> {
        assert_eq!(url, format!("{ISSUER}/token"));
        self.posted.lock().unwrap().push(
            form.iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        );
        Ok(self.answers.lock().unwrap().remove(0))
    }
}

#[derive(Default)]
struct Store {
    held: Mutex<HashMap<String, HostedTokens>>,
    generations: Mutex<HashMap<String, u64>>,
    gate: Mutex<()>,
}

impl Store {
    fn save(&self, origin: &str, tokens: Option<&HostedTokens>) {
        self.hold(origin).unwrap().replace(tokens.cloned()).unwrap();
    }
    fn load(&self, origin: &str) -> Option<HostedTokens> {
        self.held.lock().unwrap().get(origin).cloned()
    }
}

struct HeldInMemory<'a> {
    store: &'a Store,
    origin: &'a str,
    tokens: Option<HostedTokens>,
    generation: u64,
    _gate: MutexGuard<'a, ()>,
}

impl TokenStore for Store {
    fn hold<'a>(&'a self, origin: &'a str) -> Result<Box<dyn HeldTokens + 'a>, HostedError> {
        let gate = self.gate.lock().unwrap();
        let generation = self
            .generations
            .lock()
            .unwrap()
            .get(origin)
            .copied()
            .unwrap_or(0);
        Ok(Box::new(HeldInMemory {
            store: self,
            origin,
            tokens: self.load(origin),
            generation,
            _gate: gate,
        }))
    }
}

impl HeldTokens for HeldInMemory<'_> {
    fn tokens(&self) -> Option<&HostedTokens> {
        self.tokens.as_ref()
    }
    fn replace(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError> {
        let mut held = self.store.held.lock().unwrap();
        match &next {
            Some(tokens) => held.insert(self.origin.to_owned(), tokens.clone()),
            None => held.remove(self.origin),
        };
        self.tokens = next;
        Ok(())
    }
    fn generation(&self) -> u64 {
        self.generation
    }
    fn renew(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError> {
        self.generation += 1;
        self.store
            .generations
            .lock()
            .unwrap()
            .insert(self.origin.to_owned(), self.generation);
        self.replace(next)
    }
}

/// Answers with what the provider's page would redirect to for the address shown.
struct Browser<'a, F: FnMut(&str) -> String> {
    answer: F,
    shown: &'a RefCell<Option<String>>,
}

impl<F: FnMut(&str) -> String> ReturnAddress for Browser<'_, F> {
    fn redirect_uri(&self) -> String {
        "http://127.0.0.1:4000/callback".into()
    }
    fn wait(&mut self, _expected_state: &str) -> Result<String, HostedError> {
        let shown = self
            .shown
            .borrow()
            .clone()
            .expect("the address is shown first");
        Ok((self.answer)(&shown))
    }
}

fn query(url: &str, name: &str) -> String {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == name)
        .unwrap()
        .1
        .into_owned()
}

fn run_sign_in(
    http: &Provider,
    store: &Store,
    answer: impl FnMut(&str) -> String,
) -> Result<HostedTokens, HostedError> {
    let shown = RefCell::new(None);
    let mut browser = Browser {
        answer,
        shown: &shown,
    };
    sign_in(http, store, &mut browser, GATEWAY, &[7; 72], &mut |url| {
        *shown.borrow_mut() = Some(url.to_owned());
    })
}

#[test]
fn a_sign_in_runs_pkce_and_keeps_the_tokens_under_the_gateway() {
    let http = Provider {
        hosted: true,
        ..Provider::default()
    };
    let token = jwt(2_000, 1_000);
    http.answers.lock().unwrap().push(Answer {
        status: 200,
        body: json!({"id_token": token, "refresh_token": "r1"}),
    });
    let store = Store::default();
    let mut asked = String::new();
    let tokens = run_sign_in(&http, &store, |url| {
        asked = url.to_owned();
        format!(
            "http://127.0.0.1:4000/callback?code=c1&state={}",
            query(url, "state")
        )
    })
    .unwrap();
    assert_eq!(tokens.expires_at, 2_000);
    assert_eq!(tokens.issued_at, Some(1_000));
    assert_eq!(query(&asked, "code_challenge_method"), "S256");
    assert_eq!(query(&asked, "organization_id"), "org");
    assert_eq!(
        query(&asked, "redirect_uri"),
        "http://127.0.0.1:4000/callback"
    );
    let posted = http.posted.lock().unwrap()[0].clone();
    let verifier = posted
        .iter()
        .find(|(key, _)| key == "code_verifier")
        .unwrap()
        .1
        .clone();
    let challenge =
        URL_SAFE_NO_PAD.encode(<sha2::Sha256 as sha2::Digest>::digest(verifier.as_bytes()));
    assert_eq!(query(&asked, "code_challenge"), challenge);
    assert_eq!(store.load(GATEWAY), Some(tokens));
}

#[test]
fn a_gateway_that_names_the_access_token_gets_the_access_token() {
    let http = Provider {
        hosted: true,
        presented: Some("access_token"),
        ..Provider::default()
    };
    let identity_only = jwt(2_000, 1_000);
    let with_organization = jwt(1_600, 1_000);
    http.answers.lock().unwrap().push(Answer {
        status: 200,
        body: json!({"access_token": with_organization, "id_token": identity_only, "refresh_token": "r1", "token_type": "bearer", "expires_in": 600}),
    });
    let store = Store::default();
    let tokens = run_sign_in(&http, &store, |url| {
        format!(
            "http://127.0.0.1:4000/callback?code=c1&state={}",
            query(url, "state")
        )
    })
    .unwrap();
    assert_eq!(tokens.token, with_organization);
    assert_eq!(tokens.expires_at, 1_600);
    assert_eq!(
        current_token(&http, &store, GATEWAY, 1_100).unwrap(),
        with_organization
    );
}

#[test]
fn a_sign_in_never_writes_back_over_a_sign_out_or_a_newer_sign_in_made_while_it_waited() {
    for newer in [None, Some(jwt(9_000, 1_000))] {
        let http = Provider {
            hosted: true,
            ..Provider::default()
        };
        http.answers.lock().unwrap().push(Answer {
            status: 200,
            body: json!({"id_token": jwt(2_000, 1_000), "refresh_token": "late"}),
        });
        let store = Store::default();
        let replacement = newer.clone().map(|token| HostedTokens {
            token,
            refresh_token: Some("newer".into()),
            expires_at: 9_000,
            issued_at: Some(1_000),
        });
        let late = run_sign_in(&http, &store, |url| {
            match &replacement {
                None => sign_out(&store, GATEWAY).unwrap(),
                Some(tokens) => store
                    .hold(GATEWAY)
                    .unwrap()
                    .renew(Some(tokens.clone()))
                    .unwrap(),
            }
            format!(
                "http://127.0.0.1:4000/callback?code=c1&state={}",
                query(url, "state")
            )
        });
        assert_eq!(late, Err(HostedError::Superseded));
        assert_eq!(store.load(GATEWAY), replacement);
    }
}

#[test]
fn an_answer_for_another_sign_in_is_refused() {
    let http = Provider {
        hosted: true,
        ..Provider::default()
    };
    let store = Store::default();
    let refused = run_sign_in(&http, &store, |_| {
        "http://127.0.0.1:4000/callback?code=c1&state=other".into()
    });
    assert_eq!(refused, Err(HostedError::StateMismatch));
    assert!(http.posted.lock().unwrap().is_empty());
    assert_eq!(store.load(GATEWAY), None);
}

#[test]
fn a_gateway_that_is_not_hosted_or_names_another_issuer_is_refused() {
    let store = Store::default();
    let plain = Provider::default();
    assert_eq!(
        run_sign_in(&plain, &store, |_| String::new()),
        Err(HostedError::NotHosted)
    );
    let lying = Provider {
        hosted: true,
        issuer: Some("https://evil.example.com"),
        ..Provider::default()
    };
    assert_eq!(
        run_sign_in(&lying, &store, |_| String::new()),
        Err(HostedError::Mismatch)
    );
}

#[test]
fn a_token_near_its_end_is_refreshed_and_a_refused_refresh_signs_out() {
    let http = Provider {
        hosted: true,
        ..Provider::default()
    };
    let store = Store::default();
    let first = HostedTokens {
        token: jwt(1_100, 1_000),
        refresh_token: Some("r1".into()),
        expires_at: 1_100,
        issued_at: Some(1_000),
    };
    store.save(GATEWAY, Some(&first));
    assert_eq!(
        current_token(&http, &store, GATEWAY, 1_070).unwrap(),
        first.token
    );
    let next = jwt(1_200, 1_080);
    http.answers.lock().unwrap().push(Answer {
        status: 200,
        body: json!({"id_token": next}),
    });
    assert_eq!(current_token(&http, &store, GATEWAY, 1_080).unwrap(), next);
    let kept = store.load(GATEWAY).unwrap();
    assert_eq!(kept.refresh_token.as_deref(), Some("r1"));
    http.answers.lock().unwrap().push(Answer {
        status: 400,
        body: json!({"error": "invalid_grant"}),
    });
    assert_eq!(
        current_token(&http, &store, GATEWAY, 1_190),
        Err(HostedError::SignedOut)
    );
    assert_eq!(store.load(GATEWAY), None);
    assert_eq!(
        current_token(&http, &store, GATEWAY, 1_190),
        Err(HostedError::SignedOut)
    );
}

#[test]
fn a_provider_without_refresh_tokens_is_asked_for_the_gateways_scopes_and_signs_in_again_at_expiry()
{
    let http = Provider {
        hosted: true,
        scopes: Some(&["openid", "profile", "email"]),
        ..Provider::default()
    };
    let token = jwt(2_000, 1_000);
    http.answers.lock().unwrap().push(Answer {
        status: 200,
        body: json!({"id_token": token}),
    });
    let store = Store::default();
    let mut asked = String::new();
    let tokens = run_sign_in(&http, &store, |url| {
        asked = url.to_owned();
        format!(
            "http://127.0.0.1:4000/callback?code=c1&state={}",
            query(url, "state")
        )
    })
    .unwrap();
    assert_eq!(query(&asked, "scope"), "openid profile email");
    assert_eq!(tokens.refresh_token, None);
    assert_eq!(current_token(&http, &store, GATEWAY, 1_999).unwrap(), token);
    assert_eq!(
        current_token(&http, &store, GATEWAY, 2_000),
        Err(HostedError::SignedOut)
    );
    assert_eq!(http.posted.lock().unwrap().len(), 1);
}

#[test]
fn tokens_are_only_found_under_their_own_gateway() {
    let http = Provider::default();
    let store = Store::default();
    store.save(
        GATEWAY,
        Some(&HostedTokens {
            token: jwt(9_000, 1_000),
            refresh_token: None,
            expires_at: 9_000,
            issued_at: Some(1_000),
        }),
    );
    assert_eq!(
        current_token(&http, &store, "https://other.example.com", 2_000),
        Err(HostedError::SignedOut)
    );
}

#[test]
fn gateway_addresses_are_https_origins_or_this_machine() {
    assert_eq!(gateway_origin("team.example.com").unwrap(), GATEWAY);
    assert_eq!(gateway_origin("wss://team.example.com/").unwrap(), GATEWAY);
    assert_eq!(
        gateway_origin("ws://127.0.0.1:4100").unwrap(),
        "http://127.0.0.1:4100"
    );
    assert_eq!(
        gateway_origin("http://team.example.com"),
        Err(HostedError::InvalidAddress)
    );
    assert_eq!(
        gateway_origin("https://someone@team.example.com"),
        Err(HostedError::InvalidAddress)
    );
}

#[test]
fn token_times_read_exp_and_iat() {
    assert_eq!(
        token_times(&jwt(2_000, 1_000)).unwrap(),
        (2_000, Some(1_000))
    );
    assert_eq!(token_times("not-a-jwt"), Err(HostedError::Mismatch));
}

#[test]
fn only_the_callback_is_taken() {
    assert_eq!(
        callback_path("GET /callback?code=a&state=b HTTP/1.1\r\n").as_deref(),
        Some("/callback?code=a&state=b")
    );
    assert_eq!(callback_path("GET /favicon.ico HTTP/1.1"), None);
    assert_eq!(callback_path("POST /callback HTTP/1.1"), None);
    assert_eq!(callback_path("GET /callbackx HTTP/1.1"), None);
    assert!(answered_with_code("/callback?code=a&state=b"));
    assert!(!answered_with_code("/callback?error=access_denied&state=b"));
}

fn near_its_end() -> HostedTokens {
    HostedTokens {
        token: jwt(1_100, 1_000),
        refresh_token: Some("r1".into()),
        expires_at: 1_100,
        issued_at: Some(1_000),
    }
}

/// A provider that accepts each refresh token once, as a rotating provider does.
struct Rotating {
    discovery: Provider,
    current: Mutex<u32>,
    started: Mutex<Option<mpsc::Sender<()>>>,
    release: Mutex<Option<mpsc::Receiver<()>>>,
}

impl Rotating {
    fn new() -> Self {
        Self {
            discovery: Provider {
                hosted: true,
                ..Provider::default()
            },
            current: Mutex::new(1),
            started: Mutex::new(None),
            release: Mutex::new(None),
        }
    }
}

impl HostedHttp for Rotating {
    fn get(&self, url: &str) -> Result<Answer, HostedError> {
        self.discovery.get(url)
    }
    fn post_form(&self, _url: &str, form: &[(&str, &str)]) -> Result<Answer, HostedError> {
        if let Some(started) = self.started.lock().unwrap().take() {
            started.send(()).unwrap();
        }
        if let Some(release) = self.release.lock().unwrap().take() {
            release.recv().unwrap();
        }
        nessa_timer::clock::os::sleep(std::time::Duration::from_millis(50));
        let presented = form
            .iter()
            .find(|(key, _)| *key == "refresh_token")
            .map(|(_, value)| *value);
        let mut current = self.current.lock().unwrap();
        if presented != Some(format!("r{current}").as_str()) {
            return Ok(Answer {
                status: 400,
                body: json!({"error": "invalid_grant"}),
            });
        }
        *current += 1;
        Ok(Answer {
            status: 200,
            body: json!({"id_token": jwt(1_200 + u64::from(*current), 1_080), "refresh_token": format!("r{current}")}),
        })
    }
}

fn private_auth_directory() -> (tempfile::TempDir, std::path::PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&auth).unwrap();
    (directory, auth)
}

#[test]
fn two_processes_refreshing_at_once_spend_the_refresh_token_once() {
    let (_directory, auth) = private_auth_directory();
    token_store(&auth)
        .hold(GATEWAY)
        .unwrap()
        .replace(Some(near_its_end()))
        .unwrap();
    let provider = Rotating::new();
    let answers: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..2)
            .map(|_| {
                let (provider, auth) = (&provider, &auth);
                scope.spawn(move || current_token(provider, &token_store(auth), GATEWAY, 1_080))
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert_eq!(answers[0], answers[1]);
    assert_eq!(answers[0], Ok(jwt(1_202, 1_080)));
    assert_eq!(*provider.current.lock().unwrap(), 2);
    let store = token_store(&auth);
    let held = store.hold(GATEWAY).unwrap();
    assert_eq!(held.tokens().unwrap().refresh_token.as_deref(), Some("r2"));
}

#[test]
fn a_sign_out_or_sign_in_while_a_refresh_is_out_waits_for_it_and_stays() {
    let newer = HostedTokens {
        token: jwt(5_000, 1_050),
        refresh_token: Some("r9".into()),
        expires_at: 5_000,
        issued_at: Some(1_050),
    };
    for person in [None, Some(newer)] {
        let (_directory, auth) = private_auth_directory();
        token_store(&auth)
            .hold(GATEWAY)
            .unwrap()
            .replace(Some(near_its_end()))
            .unwrap();
        let provider = Rotating::new();
        let (started, on_start) = mpsc::channel();
        let (release, on_release) = mpsc::channel();
        *provider.started.lock().unwrap() = Some(started);
        *provider.release.lock().unwrap() = Some(on_release);
        let refreshed = std::thread::scope(|scope| {
            let refresh =
                scope.spawn(|| current_token(&provider, &token_store(&auth), GATEWAY, 1_080));
            on_start.recv().unwrap();
            let write = scope.spawn(|| {
                token_store(&auth)
                    .hold(GATEWAY)
                    .unwrap()
                    .renew(person.clone())
                    .unwrap();
            });
            nessa_timer::clock::os::sleep(std::time::Duration::from_millis(100));
            release.send(()).unwrap();
            write.join().unwrap();
            refresh.join().unwrap()
        });
        assert_eq!(refreshed, Ok(jwt(1_202, 1_080)));
        let store = token_store(&auth);
        let held = store.hold(GATEWAY).unwrap();
        assert_eq!(held.tokens(), person.as_ref());
        assert_eq!(held.generation(), 1);
    }
}

#[test]
fn every_provider_answer_in_the_shared_table_means_what_the_table_says() {
    let table: Value = serde_json::from_str(include_str!(
        "../../../../protocol/fixtures/hosted-token-answers.json"
    ))
    .unwrap();
    let held = HostedTokens {
        token: jwt(1_100, 1_000),
        refresh_token: Some("r1".into()),
        expires_at: 1_100,
        issued_at: Some(1_000),
    };
    for case in table["answers"].as_array().unwrap() {
        let http = Provider {
            hosted: true,
            ..Provider::default()
        };
        let store = Store::default();
        store.save(GATEWAY, Some(&held));
        let sent = case["raw"]
            .as_str()
            .map_or_else(|| case["body"].to_string(), str::to_owned);
        http.answers.lock().unwrap().push(Answer::from_bytes(
            case["status"].as_u64().unwrap() as u16,
            sent.as_bytes(),
        ));
        let (error, kept) = match case["outcome"].as_str().unwrap() {
            "refused" => (HostedError::SignedOut, None),
            "unreachable" => (HostedError::Unreachable, Some(held.clone())),
            "mismatch" => (HostedError::Mismatch, Some(held.clone())),
            other => panic!("unknown outcome {other}"),
        };
        assert_eq!(
            current_token(&http, &store, GATEWAY, 1_090),
            Err(error),
            "{}",
            case["name"]
        );
        assert_eq!(store.load(GATEWAY), kept, "{}", case["name"]);
    }
}

#[test]
fn the_cli_reads_provider_answers_only_through_the_strict_decoder() {
    let infrastructure = include_str!("../../../nessa-client-core/src/hosted/http.rs");
    assert!(infrastructure.contains("Answer::from_bytes(status, &body)"));
    let application = include_str!("../../../nessa-client-core/src/hosted.rs");
    assert!(
        !application.contains("serde_json::from_slice")
            && !application.contains("serde_json::from_str"),
        "application/hosted.rs decodes JSON without refusing repeated keys; use Answer::from_bytes"
    );
}

#[test]
fn a_provider_answer_past_the_limit_is_refused_rather_than_cut_short() {
    use std::io::Write as _;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while !request.ends_with(b"\r\n\r\n")
            && std::io::Read::read(&mut stream, &mut byte).unwrap_or(0) == 1
        {
            request.push(byte[0]);
        }
        let _ = stream.write_all(
            b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n",
        );
        let chunk = vec![b' '; 64 * 1024];
        for _ in 0..20 {
            let _ = stream.write_all(format!("{:x}\r\n", chunk.len()).as_bytes());
            let _ = stream.write_all(&chunk);
            let _ = stream.write_all(b"\r\n");
        }
        let _ = stream.write_all(b"0\r\n\r\n");
        let _ = stream.shutdown(std::net::Shutdown::Write);
        let _ = std::io::Read::read_to_end(&mut stream, &mut request);
    });
    let http = nessa_client_core::hosted::http::ReqwestHttp::new().unwrap();
    assert_eq!(
        HostedHttp::get(&http, &format!("http://{address}/")).err(),
        Some(HostedError::Unreachable)
    );
    server.join().unwrap();
}

#[test]
fn loopback_return_binds_preferred_port_when_free_and_falls_back_when_occupied() {
    let occupied = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let occupied_port = occupied.local_addr().unwrap().port();

    let fallback =
        LoopbackReturn::open_preferring(occupied_port, std::time::Duration::from_secs(1)).unwrap();
    assert_eq!(fallback.fell_back_from(), Some(occupied_port));
    assert_ne!(
        fallback.redirect_uri(),
        format!("http://127.0.0.1:{occupied_port}/callback")
    );
    assert!(fallback.redirect_uri().starts_with("http://127.0.0.1:"));
    assert!(fallback.redirect_uri().ends_with("/callback"));

    let bound_any = LoopbackReturn::open_preferring(0, std::time::Duration::from_secs(1)).unwrap();
    assert_eq!(bound_any.fell_back_from(), None);
}

#[test]
fn every_redirect_refusal_answer_in_the_shared_table_means_what_the_table_says() {
    let table: Value = serde_json::from_str(include_str!(
        "../../../../protocol/fixtures/hosted-redirect-refusals.json"
    ))
    .unwrap();
    assert_eq!(
        HostedError::RedirectRefused.to_string(),
        table["message"].as_str().unwrap()
    );

    for row in table["callback"].as_array().unwrap() {
        let name = row["name"].as_str().unwrap();
        let request = AuthorizationRequest {
            state: "st".into(),
            verifier: "v".into(),
            redirect_uri: "http://127.0.0.1:27420/callback".into(),
        };
        let mut url = url::Url::parse("http://127.0.0.1:27420/callback").unwrap();
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("state", "st");
            if let Some(error) = row["error"].as_str() {
                pairs.append_pair("error", error);
            }
            if let Some(description) = row["errorDescription"].as_str() {
                pairs.append_pair("error_description", description);
            }
        }
        let expected = match row["outcome"].as_str().unwrap() {
            "redirect_refused" => HostedError::RedirectRefused,
            "refused" => HostedError::Refused,
            other => panic!("unexpected callback outcome {other}"),
        };
        assert_eq!(
            callback_code(&request, url.as_str()),
            Err(expected),
            "{name}"
        );
    }

    for row in table["token"].as_array().unwrap() {
        let name = row["name"].as_str().unwrap();
        let status = u16::try_from(row["status"].as_u64().unwrap()).unwrap();
        let bytes = match row.get("raw").and_then(Value::as_str) {
            Some(raw) => raw.as_bytes().to_vec(),
            None => serde_json::to_vec(&row["body"]).unwrap(),
        };
        let http = Provider {
            hosted: true,
            ..Provider::default()
        };
        http.answers
            .lock()
            .unwrap()
            .push(Answer::from_bytes(status, &bytes));
        let store = Store::default();
        let result = run_sign_in(&http, &store, |url| {
            format!(
                "http://127.0.0.1:4000/callback?code=c1&state={}",
                query(url, "state")
            )
        });
        let expected = match row["outcome"].as_str().unwrap() {
            "redirect_refused" => HostedError::RedirectRefused,
            "refused" => HostedError::Refused,
            "unreachable" => HostedError::Unreachable,
            "mismatch" => HostedError::Mismatch,
            other => panic!("unexpected token outcome {other}"),
        };
        assert_eq!(result, Err(expected), "{name}");
    }

    for row in table["authorize"].as_array().unwrap() {
        let name = row["name"].as_str().unwrap();
        let status = u16::try_from(row["status"].as_u64().unwrap()).unwrap();
        let actual = authorize_probe_refused(
            status,
            row.get("location").and_then(Value::as_str),
            row.get("contentType").and_then(Value::as_str),
            row.get("raw").and_then(Value::as_str),
        );
        assert_eq!(actual, row["redirectRefused"].as_bool().unwrap(), "{name}");
    }
}

#[test]
fn loopback_return_ignores_stale_callback_state_and_accepts_current_state() {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let mut back = LoopbackReturn::open_preferring(0, Duration::from_secs(5)).unwrap();
    let redirect = back.redirect_uri();
    let parsed = url::Url::parse(&redirect).unwrap();
    let port = parsed.port().unwrap();

    let browser = std::thread::spawn(move || {
        let mut stale = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stale
            .write_all(b"GET /callback?code=old&state=attempt-a HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let mut stale_reply = String::new();
        let _ = stale.read_to_string(&mut stale_reply);

        let mut fresh = TcpStream::connect(("127.0.0.1", port)).unwrap();
        fresh
            .write_all(b"GET /callback?code=new&state=attempt-b HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let mut fresh_reply = String::new();
        let _ = fresh.read_to_string(&mut fresh_reply);
        (stale_reply, fresh_reply)
    });

    let returned = back.wait("attempt-b").unwrap();
    assert_eq!(
        returned,
        format!("http://127.0.0.1:{port}/callback?code=new&state=attempt-b")
    );
    let (stale_reply, fresh_reply) = browser.join().unwrap();
    assert!(stale_reply.contains("not signed in"));
    assert!(fresh_reply.contains("You are signed in"));
}
