use serde_json::json;

use super::wire::*;
use crate::caps::BRIDGE_ALLOWANCE;
use crate::identity::{DocumentToken, RequestId, TabId};
use crate::page::PublishedSite;

#[test]
fn a_navigation_result_rejects_a_query() {
    let request = RequestId::parse("nav-1").unwrap();
    let leaked = json!({
        "id": "nav-1",
        "op": "navigate",
        "request": "nav-1",
        "outcome": "ok",
        "tab": "web:1",
        "document": "doc:2",
        "site": "https://wiki.example/docs?token=secret",
    })
    .to_string();
    assert!(accept_navigate(&leaked, "nav-1", &request).is_err());
    let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
    let line = navigate_line(
        "nav-1",
        &request,
        &NavigateReport::Loaded {
            tab: TabId::from_number(1),
            document: DocumentToken::from_number(2),
            site,
        },
    );
    assert!(!line.contains('?'));
    assert!(!line.contains('#'));
    assert!(accept_navigate(&line, "nav-1", &request).is_ok());
}

#[test]
fn spec_browser_024_every_request_carries_how_long_it_may_wait() {
    let tab = TabId::from_number(1);
    let document = DocumentToken::from_number(2);
    let request = RequestId::parse("ask-1").unwrap();
    let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
    let step = json!({ "kind": "press", "key": "Enter" });
    let lines = ["read", "screenshot", "navigate", "act"].map(|op| {
        let mut line = json!({
            "id": "ask-1",
            "op": op,
            "tab": tab.to_string(),
            "document": document.to_string(),
            "request": request.as_str(),
            "revision": 1,
        });
        match op {
            "navigate" => line["url"] = json!("https://wiki.example/next"),
            "act" => {
                line["site"] = json!(site.as_str());
                line["steps"] = json!([step]);
            }
            _ => line["site"] = json!(site.as_str()),
        }
        line
    });
    let longest = u64::try_from(BRIDGE_ALLOWANCE.as_millis()).unwrap();
    for line in lines {
        let with = |allowed: serde_json::Value| {
            let mut line = line.clone();
            line["allowedMs"] = allowed;
            accept_call(&line.to_string())
        };
        assert!(with(json!(1)).is_ok(), "{line}");
        assert!(with(json!(longest)).is_ok(), "{line}");
        assert!(accept_call(&line.to_string()).is_err(), "{line}");
        assert!(with(json!(0)).is_err(), "{line}");
        assert!(with(json!(longest + 1)).is_err(), "{line}");
    }
}
