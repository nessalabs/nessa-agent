use crate::cli::application::hosted::{
    gateway_origin, id_token, sign_in, token_times, Answer, Expected, HostedError, HostedHttp,
    HostedTokens, ReturnAddress, TokenStore,
};
use crate::cli::infrastructure::hosted::{answered_with_code, callback_path, FileTokenStore};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashMap};

const GATEWAY: &str = "https://team.example.com";
const ISSUER: &str = "https://idp.example.com";

fn jwt(exp: u64, iat: u64) -> String {
    let claims = URL_SAFE_NO_PAD.encode(json!({"exp": exp, "iat": iat}).to_string());
    format!("e30.{claims}.sig")
}

#[derive(Default)]
struct Provider {
    /// What the token endpoint answers, in order.
    answers: RefCell<Vec<Answer>>,
    posted: RefCell<Vec<Vec<(String, String)>>>,
    hosted: bool,
    issuer: Option<&'static str>,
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
            json!({"issuer": ISSUER, "clientId": "client", "audience": "client", "scopes": ["openid", "offline_access"], "authorizeParameters": [{"name": "organization_id", "value": "org"}, {"name": "redirect_uri", "value": "https://evil.example.com/cb"}]})
        } else if url == format!("{ISSUER}/.well-known/openid-configuration") {
            json!({"issuer": self.issuer.unwrap_or(ISSUER), "authorization_endpoint": format!("{ISSUER}/authorize"), "token_endpoint": format!("{ISSUER}/token")})
        } else {
            return Err(HostedError::Unreachable);
        };
        Ok(Answer { status: 200, body })
    }
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, HostedError> {
        assert_eq!(url, format!("{ISSUER}/token"));
        self.posted.borrow_mut().push(
            form.iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        );
        Ok(self.answers.borrow_mut().remove(0))
    }
}

#[derive(Default)]
struct Store {
    held: RefCell<HashMap<String, HostedTokens>>,
    /// What another process writes just before this one's next write.
    meanwhile: RefCell<Option<Option<HostedTokens>>>,
}

impl Store {
    fn save(&self, origin: &str, tokens: Option<&HostedTokens>) {
        self.write(origin, Expected::Anything, tokens).unwrap();
    }
}

impl TokenStore for Store {
    fn load(&self, origin: &str) -> Result<Option<HostedTokens>, HostedError> {
        Ok(self.held.borrow().get(origin).cloned())
    }
    fn write(
        &self,
        origin: &str,
        expected: Expected<'_>,
        next: Option<&HostedTokens>,
    ) -> Result<bool, HostedError> {
        let set = |tokens: Option<&HostedTokens>| match tokens {
            Some(tokens) => {
                self.held
                    .borrow_mut()
                    .insert(origin.to_owned(), tokens.clone());
            }
            None => {
                self.held.borrow_mut().remove(origin);
            }
        };
        if let Some(other) = self.meanwhile.borrow_mut().take() {
            set(other.as_ref());
        }
        if !expected.holds(self.load(origin)?.as_ref()) {
            return Ok(false);
        }
        set(next);
        Ok(true)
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
    fn wait(&mut self) -> Result<String, HostedError> {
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
    http.answers.borrow_mut().push(Answer {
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
    let posted = http.posted.borrow()[0].clone();
    let verifier = posted
        .iter()
        .find(|(key, _)| key == "code_verifier")
        .unwrap()
        .1
        .clone();
    let challenge =
        URL_SAFE_NO_PAD.encode(<sha2::Sha256 as sha2::Digest>::digest(verifier.as_bytes()));
    assert_eq!(query(&asked, "code_challenge"), challenge);
    assert_eq!(store.load(GATEWAY).unwrap(), Some(tokens));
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
    assert!(http.posted.borrow().is_empty());
    assert_eq!(store.load(GATEWAY).unwrap(), None);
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
        id_token: jwt(1_100, 1_000),
        refresh_token: Some("r1".into()),
        expires_at: 1_100,
        issued_at: Some(1_000),
    };
    store.save(GATEWAY, Some(&first));
    assert_eq!(
        id_token(&http, &store, GATEWAY, 1_070).unwrap(),
        first.id_token
    );
    let next = jwt(1_200, 1_080);
    http.answers.borrow_mut().push(Answer {
        status: 200,
        body: json!({"id_token": next}),
    });
    assert_eq!(id_token(&http, &store, GATEWAY, 1_080).unwrap(), next);
    let kept = store.load(GATEWAY).unwrap().unwrap();
    assert_eq!(kept.refresh_token.as_deref(), Some("r1"));
    http.answers.borrow_mut().push(Answer {
        status: 400,
        body: json!({"error": "invalid_grant"}),
    });
    assert_eq!(
        id_token(&http, &store, GATEWAY, 1_190),
        Err(HostedError::SignedOut)
    );
    assert_eq!(store.load(GATEWAY).unwrap(), None);
    assert_eq!(
        id_token(&http, &store, GATEWAY, 1_190),
        Err(HostedError::SignedOut)
    );
}

#[test]
fn tokens_are_only_found_under_their_own_gateway() {
    let http = Provider::default();
    let store = Store::default();
    store.save(
        GATEWAY,
        Some(&HostedTokens {
            id_token: jwt(9_000, 1_000),
            refresh_token: None,
            expires_at: 9_000,
            issued_at: Some(1_000),
        }),
    );
    assert_eq!(
        id_token(&http, &store, "https://other.example.com", 2_000),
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
    assert_eq!(token_times("not-a-jwt"), Err(HostedError::Refused));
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
        id_token: jwt(1_100, 1_000),
        refresh_token: Some("r1".into()),
        expires_at: 1_100,
        issued_at: Some(1_000),
    }
}

#[test]
fn a_sign_out_while_a_refresh_is_out_is_not_undone() {
    let http = Provider {
        hosted: true,
        ..Provider::default()
    };
    let store = Store::default();
    store.save(GATEWAY, Some(&near_its_end()));
    http.answers.borrow_mut().push(Answer {
        status: 200,
        body: json!({"id_token": jwt(1_200, 1_080)}),
    });
    *store.meanwhile.borrow_mut() = Some(None);
    assert_eq!(
        id_token(&http, &store, GATEWAY, 1_080),
        Err(HostedError::SignedOut)
    );
    assert_eq!(store.load(GATEWAY).unwrap(), None);
}

#[test]
fn a_newer_sign_in_while_a_refresh_is_out_is_kept_and_used() {
    let http = Provider {
        hosted: true,
        ..Provider::default()
    };
    let store = Store::default();
    store.save(GATEWAY, Some(&near_its_end()));
    let newer = HostedTokens {
        id_token: jwt(5_000, 1_050),
        refresh_token: Some("r9".into()),
        expires_at: 5_000,
        issued_at: Some(1_050),
    };
    http.answers.borrow_mut().push(Answer {
        status: 400,
        body: json!({"error": "invalid_grant"}),
    });
    *store.meanwhile.borrow_mut() = Some(Some(newer.clone()));
    assert_eq!(
        id_token(&http, &store, GATEWAY, 1_080).unwrap(),
        newer.id_token
    );
    assert_eq!(store.load(GATEWAY).unwrap(), Some(newer));
}

#[test]
fn the_file_store_writes_only_over_what_the_writer_read() {
    let directory = tempfile::tempdir().unwrap();
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&auth).unwrap();
    let store = FileTokenStore::new(&auth);
    let first = near_its_end();
    assert!(store
        .write(GATEWAY, Expected::Anything, Some(&first))
        .unwrap());
    let other = HostedTokens {
        id_token: jwt(2_000, 1_500),
        ..near_its_end()
    };
    assert!(!store
        .write(GATEWAY, Expected::Exactly(Some(&other)), None)
        .unwrap());
    assert_eq!(store.load(GATEWAY).unwrap(), Some(first.clone()));
    assert!(store
        .write(GATEWAY, Expected::Exactly(Some(&first)), Some(&other))
        .unwrap());
    assert!(!store
        .write(GATEWAY, Expected::Exactly(None), Some(&first))
        .unwrap());
    assert!(store.write(GATEWAY, Expected::Anything, None).unwrap());
    assert_eq!(store.load(GATEWAY).unwrap(), None);
}
