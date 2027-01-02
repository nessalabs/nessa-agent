use super::effects::act_result;
use super::*;
use nessa_browser_contracts::{describe_request, BRIDGE_ALLOWANCE};

fn after(waited: Duration) -> Arrival {
    Arrival {
        waited,
        wall: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
    }
}

fn fresh() -> Arrival {
    after(Duration::ZERO)
}

fn quiet(_: TabId) -> TabFacts {
    TabFacts {
        live: false,
        site: None,
        private: false,
    }
}

fn allow_wiki(desk: &mut AgentDesk) {
    let decoded = nessa_browser_policy::decode_policy(
        r#"{"agentAccess":"on","allowlist":["wiki.example"],"revision":1,"source":{"kind":"local"}}"#,
    )
    .expect("policy");
    desk.set_policy(Some(decoded.policy().clone()));
}

#[test]
fn a_published_tab_drops_the_query_and_the_fragment() {
    let mut desk = AgentDesk::new();
    allow_wiki(&mut desk);
    desk.publish(
        "project",
        vec![serde_json::json!({
            "id": "web:1",
            "title": "Docs",
            "url": "https://wiki.example/docs?token=supersecretvalue#frag",
            "front": true,
        })],
    );
    let Decision::Line(line) = desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
    else {
        panic!("describe answers a line");
    };
    assert!(!line.contains("supersecretvalue"), "{line}");
    assert!(!line.contains('?'), "{line}");
    assert!(!line.contains('#'), "{line}");
    assert!(line.contains("https://wiki.example/docs"), "{line}");
}

#[test]
fn off_refuses_a_read_without_the_page_text() {
    let mut desk = AgentDesk::new();
    desk.note_show("native", "web:1");
    desk.publish(
        "project",
        vec![serde_json::json!({
            "id": "web:1",
            "title": "Secret title",
            "url": "https://wiki.example/docs",
            "front": true,
        })],
    );
    let ask = nessa_browser_contracts::read_request(&HostAsk {
        id: "call-1".to_owned(),
        tab: TabId::from_number(1),
        document: None,
        shape: ReadShape::Page,
        request: RequestId::parse("call-1").unwrap(),
        revision: 0,
        allowed: BRIDGE_ALLOWANCE,
        site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
    })
    .unwrap();
    let Decision::Line(line) = desk.handle(&ask, fresh(), |tab| TabFacts {
        live: tab == TabId::from_number(1),
        site: PublishedSite::parse("https://wiki.example/docs").ok(),
        private: false,
    }) else {
        panic!("off answers a line");
    };
    assert!(line.contains("browser_off"), "{line}");
    assert!(!line.contains("Secret title"), "{line}");
    assert!(!line.contains("page-secret"), "{line}");
}

fn open_wiki(desk: &mut AgentDesk) {
    let decoded = nessa_browser_policy::decode_policy(
        r#"{"agentAccess":"on","allowlist":["wiki.example"],"revision":1,"source":{"kind":"local"}}"#,
    )
    .expect("policy");
    desk.set_policy(Some(decoded.policy().clone()));
    desk.note_show("native", "web:1");
    desk.publish(
        "project",
        vec![serde_json::json!({
            "id": "web:1",
            "title": "Docs",
            "url": "https://wiki.example/docs",
            "front": true,
        })],
    );
}

fn live_wiki(tab: TabId) -> TabFacts {
    TabFacts {
        live: tab == TabId::from_number(1),
        site: PublishedSite::parse("https://wiki.example/docs").ok(),
        private: false,
    }
}

fn read_ask(document: Option<DocumentToken>, request: &str) -> String {
    nessa_browser_contracts::read_request(&HostAsk {
        id: request.to_owned(),
        tab: TabId::from_number(1),
        document,
        shape: ReadShape::Page,
        request: RequestId::parse(request).unwrap(),
        revision: 1,
        allowed: BRIDGE_ALLOWANCE,
        site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
    })
    .unwrap()
}

#[test]
fn a_preexisting_world_token_is_reported_and_a_mismatch_hides_the_text() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let Decision::Extract { ticket, .. } =
        desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
    else {
        panic!("the first read extracts");
    };
    let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
    let line = desk.complete_read(
        ticket,
        r#"{"mismatch":false,"token":"doc:9","text":"visible page","elements":[]}"#,
        Some(&site),
    );
    assert!(line.contains("doc:9"), "{line}");
    assert!(!line.contains("doc:1"), "{line}");
    desk.ack(&line);
    let Decision::Extract { ticket, .. } = desk.handle(
        &read_ask(Some(DocumentToken::from_number(1)), "call-2"),
        fresh(),
        live_wiki,
    ) else {
        panic!("a bound read still extracts");
    };
    let line = desk.complete_read(
        ticket,
        r#"{"mismatch":false,"token":"doc:9","text":"hidden-page-text","elements":[]}"#,
        Some(&site),
    );
    assert!(line.contains("document_mismatch"), "{line}");
    assert!(!line.contains("hidden-page-text"), "{line}");
}

#[test]
fn an_unpublished_address_does_not_keep_its_title() {
    let mut desk = AgentDesk::new();
    allow_wiki(&mut desk);
    desk.publish(
        "project",
        vec![
            serde_json::json!({
                "id": "web:1",
                "title": "payroll-secret",
                "url": "http://localhost/payroll",
                "front": false,
            }),
            serde_json::json!({
                "id": "web:2",
                "title": "Docs",
                "url": "https://wiki.example/docs",
                "front": true,
            }),
            serde_json::json!({
                "id": "web:3",
                "title": "userinfo-secret",
                "url": "https://user:token@evil.example/secret",
                "front": false,
            }),
        ],
    );
    let Decision::Line(line) = desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
    else {
        panic!("describe answers a line");
    };
    assert!(!line.contains("payroll-secret"), "{line}");
    assert!(!line.contains("userinfo-secret"), "{line}");
    assert!(!line.contains("localhost"), "{line}");
    assert!(line.contains("https://wiki.example/docs"), "{line}");
}

#[test]
fn denied_tabs_do_not_crowd_out_allowed_ones() {
    let mut desk = AgentDesk::new();
    allow_wiki(&mut desk);
    let mut tabs = Vec::new();
    for number in 1..=40 {
        tabs.push(serde_json::json!({
            "id": format!("web:{number}"),
            "title": format!("denied-{number}"),
            "url": "https://other.example/hidden",
            "front": false,
        }));
    }
    for number in 41..=50 {
        tabs.push(serde_json::json!({
            "id": format!("web:{number}"),
            "title": format!("wiki-{number}"),
            "url": "https://wiki.example/docs",
            "front": number == 41,
        }));
    }
    desk.publish("project", tabs);
    let Decision::Line(line) = desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
    else {
        panic!("describe answers a line");
    };
    assert!(!line.contains("denied-"), "{line}");
    assert!(line.contains("wiki-50"), "{line}");
    assert!(line.contains("\"unsent\":0"), "{line}");
}

#[test]
fn a_changed_origin_hides_the_capture_and_keeps_the_baseline() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let Decision::Extract { ticket, .. } =
        desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
    else {
        panic!("the read extracts");
    };
    let elsewhere = PublishedSite::parse("https://other.example/").unwrap();
    let line = desk.complete_read(
        ticket,
        r#"{"mismatch":false,"token":"doc:1","text":"hidden-cross-origin","elements":[]}"#,
        Some(&elsewhere),
    );
    assert!(line.contains("site_changed"), "{line}");
    assert!(!line.contains("hidden-cross-origin"), "{line}");
    desk.ack(&line);
    assert!(desk.reads.baseline(TabId::from_number(1)).is_none());
}

#[test]
fn a_clipped_capture_reports_the_remainder_and_does_not_collapse_a_diff() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
    let Decision::Extract { ticket, .. } =
        desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
    else {
        panic!("the read extracts");
    };
    let line = desk.complete_read(
        ticket,
        r#"{"mismatch":false,"token":"doc:1","text":"hello","textOmitted":80,"elements":[],"elementsOmitted":0}"#,
        Some(&site),
    );
    assert!(line.contains("\"textOmittedBytes\":80"), "{line}");
    desk.ack(&line);
    let second = nessa_browser_contracts::read_request(&HostAsk {
        id: "call-2".to_owned(),
        tab: TabId::from_number(1),
        document: Some(DocumentToken::from_number(1)),
        shape: ReadShape::Diff,
        request: RequestId::parse("call-2").unwrap(),
        revision: 1,
        allowed: BRIDGE_ALLOWANCE,
        site: site.clone(),
    })
    .unwrap();
    let Decision::Extract { ticket, .. } = desk.handle(&second, fresh(), live_wiki) else {
        panic!("the diff extracts");
    };
    let line = desk.complete_read(
        ticket,
        r#"{"mismatch":false,"token":"doc:1","text":"hello","textOmitted":80,"elements":[],"elementsOmitted":0}"#,
        Some(&site),
    );
    assert!(line.contains("hello"), "{line}");
    assert!(line.contains("\"textOmittedBytes\":80"), "{line}");
}

#[test]
fn a_full_element_list_keeps_the_remainder() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
    let Decision::Extract { ticket, .. } =
        desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
    else {
        panic!("the read extracts");
    };
    let elements: Vec<_> = (0..200)
        .map(|_| serde_json::json!({"role": "link", "name": "a"}))
        .collect();
    let raw = serde_json::json!({
        "mismatch": false,
        "token": "doc:1",
        "text": "hello",
        "textOmitted": 0,
        "elements": elements,
        "elementsOmitted": 4,
    })
    .to_string();
    let line = desk.complete_read(ticket, &raw, Some(&site));
    assert!(line.contains("\"elementsOmitted\":4"), "{line}");
}

#[test]
fn a_private_tab_is_omitted_and_navigation_does_not_publish_a_query() {
    let mut desk = AgentDesk::new();
    allow_wiki(&mut desk);
    desk.note_show("native", "web:1");
    desk.publish(
        "project",
        vec![serde_json::json!({
            "id": "web:1",
            "title": "Hidden title",
            "url": "https://wiki.example/docs?token=secret",
            "front": true,
            "private": true,
        })],
    );
    let Decision::Line(described) =
        desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
    else {
        panic!("describe answers a line");
    };
    assert!(!described.contains("Hidden title"), "{described}");
    let policy = nessa_browser_contracts::policy_request("policy", "wiki.example", 443).unwrap();
    let Decision::Line(allowed) = desk.handle(&policy, fresh(), quiet) else {
        panic!("policy answers a line");
    };
    assert!(allowed.contains("\"allowed\":true"), "{allowed}");
    assert!(!allowed.contains("wiki.example"), "{allowed}");
    let denied = nessa_browser_contracts::policy_request("policy", "other.example", 443).unwrap();
    let Decision::Line(denied) = desk.handle(&denied, fresh(), quiet) else {
        panic!("policy answers a line");
    };
    assert!(denied.contains("\"allowed\":false"), "{denied}");
    let mut ordinary = AgentDesk::new();
    open_wiki(&mut ordinary);
    let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
    let Decision::Extract { ticket, .. } =
        ordinary.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
    else {
        panic!("the read extracts");
    };
    ordinary.complete_read(
        ticket,
        r#"{"mismatch":false,"token":"doc:1","text":"visible","elements":[]}"#,
        Some(&site),
    );
    let shot = nessa_browser_contracts::screenshot_request(&HostAsk {
        id: "shot-1".to_owned(),
        tab: TabId::from_number(1),
        document: Some(DocumentToken::from_number(1)),
        shape: ReadShape::Page,
        request: RequestId::parse("shot-1").unwrap(),
        revision: 1,
        allowed: BRIDGE_ALLOWANCE,
        site: site.clone(),
    })
    .unwrap();
    assert!(matches!(
        ordinary.handle(&shot, fresh(), live_wiki),
        Decision::Shoot { .. }
    ));
    let url = PageUrl::parse("https://wiki.example/docs?token=secret#frag").unwrap();
    let ask = nessa_browser_contracts::navigate_request(&nessa_browser_contracts::NavigateAsk {
        id: "nav-1".to_owned(),
        tab: TabId::from_number(1),
        url,
        request: RequestId::parse("nav-1").unwrap(),
        document: DocumentToken::from_number(1),
        revision: 1,
        allowed: BRIDGE_ALLOWANCE,
    })
    .unwrap();
    let Decision::Navigate { ticket, .. } = ordinary.handle(&ask, fresh(), live_wiki) else {
        panic!("an allowed tab navigates");
    };
    let script = ordinary.plant_script(ticket);
    let token = script
        .split("var expected=")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .unwrap();
    let batch = nessa_browser_contracts::ActBatch::try_new(
        vec![nessa_browser_contracts::ActStep::click(1).unwrap()],
        false,
    )
    .unwrap();
    let act = nessa_browser_contracts::act_request(&nessa_browser_contracts::ActAsk {
        id: "act-1".to_owned(),
        tab: TabId::from_number(1),
        request: RequestId::parse("act-1").unwrap(),
        document: DocumentToken::from_number(1),
        revision: 1,
        site: site.clone(),
        batch,
        allowed: BRIDGE_ALLOWANCE,
    })
    .unwrap();
    let Decision::Act {
        ticket: act_ticket, ..
    } = ordinary.handle(&act, fresh(), live_wiki)
    else {
        panic!("an allowed tab acts");
    };
    let acted = ordinary.complete_act(
        act_ticket,
        r#"{"mismatch":true,"steps":0,"text":"page-secret"}"#,
        Some(&site),
    );
    assert!(acted.contains("document_mismatch"), "{acted}");
    assert!(!acted.contains("page-secret"), "{acted}");
    let line = ordinary.complete_navigate(ticket, &format!(r#"{{"token":{token}}}"#));
    assert!(!line.contains('?'), "{line}");
    assert!(!line.contains('#'), "{line}");
    assert!(!line.contains("secret"), "{line}");
    assert!(line.contains("https://wiki.example/docs"), "{line}");
    let private_nav = ordinary.handle(&ask, fresh(), |tab| TabFacts {
        live: tab == TabId::from_number(1),
        site: Some(site.clone()),
        private: true,
    });
    let Decision::Line(refused) = private_nav else {
        panic!("a private tab does not navigate");
    };
    assert!(refused.contains("incognito"), "{refused}");
}

fn read_bound(desk: &mut AgentDesk) -> DocumentToken {
    let Decision::Extract { ticket, .. } =
        desk.handle(&read_ask(None, "read-1"), fresh(), live_wiki)
    else {
        panic!("the first read extracts");
    };
    let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
    let line = desk.complete_read(
        ticket,
        r#"{"mismatch":false,"token":"doc:7","text":"page","elements":[]}"#,
        Some(&site),
    );
    desk.ack(&line);
    DocumentToken::parse("doc:7").unwrap()
}

fn act_on(document: DocumentToken, request: &str) -> String {
    let batch = nessa_browser_contracts::ActBatch::try_new(
        vec![nessa_browser_contracts::ActStep::click(3).unwrap()],
        false,
    )
    .unwrap();
    nessa_browser_contracts::act_request(&nessa_browser_contracts::ActAsk {
        id: request.to_owned(),
        tab: TabId::from_number(1),
        request: RequestId::parse(request).unwrap(),
        document,
        revision: 1,
        site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
        batch,
        allowed: BRIDGE_ALLOWANCE,
    })
    .unwrap()
}

fn open_on(document: DocumentToken, request: &str) -> String {
    nessa_browser_contracts::navigate_request(&NavigateAsk {
        id: request.to_owned(),
        tab: TabId::from_number(1),
        url: PageUrl::parse("https://wiki.example/next").unwrap(),
        request: RequestId::parse(request).unwrap(),
        document,
        revision: 1,
        allowed: BRIDGE_ALLOWANCE,
    })
    .unwrap()
}

#[test]
fn spec_browser_024_a_request_whose_time_has_passed_is_not_run() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let document = read_bound(&mut desk);
    let in_time = after(BRIDGE_ALLOWANCE - Duration::from_millis(1));
    let late = after(BRIDGE_ALLOWANCE);

    assert!(matches!(
        desk.handle(&act_on(document, "act-in-time"), in_time, live_wiki),
        Decision::Act { .. }
    ));
    assert!(matches!(
        desk.handle(&open_on(document, "open-in-time"), in_time, live_wiki),
        Decision::Navigate { .. }
    ));
    assert!(matches!(
        desk.handle(&read_ask(None, "read-in-time"), in_time, live_wiki),
        Decision::Extract { .. }
    ));

    let other = DocumentToken::from_number(99);
    for request in [
        act_on(document, "act-late"),
        act_on(other, "act-late-elsewhere"),
        open_on(document, "open-late"),
        open_on(other, "open-late-elsewhere"),
    ] {
        let Decision::Line(line) = desk.handle(&request, late, live_wiki) else {
            panic!("a late request runs nothing: {request}");
        };
        assert!(line.contains(r#""outcome":"unconfirmed""#), "{line}");
        assert!(line.contains(r#""ran":false"#), "{line}");
    }
    let read = read_ask(None, "read-late");
    for request in [read.clone(), read.replace(r#""read""#, r#""screenshot""#)] {
        let Decision::Line(line) = desk.handle(&request, late, live_wiki) else {
            panic!("a late read reads nothing: {request}");
        };
        assert!(line.contains(r#""outcome":"unconfirmed""#), "{line}");
    }
}

#[test]
fn spec_browser_024_the_page_is_given_only_the_time_that_is_left() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let document = read_bound(&mut desk);
    for (request, waited, until) in [("act-1", 0, 1_002_000), ("act-2", 500, 1_001_500)] {
        let Decision::Act { script, .. } = desk.handle(
            &act_on(document, request),
            after(Duration::from_millis(waited)),
            live_wiki,
        ) else {
            panic!("the act runs");
        };
        assert!(script.contains(&format!("var until={until};")), "{script}");
    }
}

#[test]
fn a_live_tab_that_is_no_longer_published_takes_no_act() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let document = read_bound(&mut desk);
    desk.publish("project", Vec::new());
    let Decision::Line(line) = desk.handle(&act_on(document, "act-1"), fresh(), live_wiki) else {
        panic!("an unpublished tab refuses");
    };
    assert!(line.contains("tab_not_live"), "{line}");
    open_wiki(&mut desk);
    assert!(matches!(
        desk.handle(&act_on(document, "act-2"), fresh(), live_wiki),
        Decision::Act { .. }
    ));
}

#[test]
fn spec_browser_039_the_act_the_card_was_about_checks_what_the_card_showed() {
    let mut desk = AgentDesk::new();
    open_wiki(&mut desk);
    let document = read_bound(&mut desk);
    let query = |document: &str, request: &str| DescribeQuery {
        tab: "web:1".into(),
        document: document.into(),
        request: request.into(),
        elements: vec![3, 3, 0],
    };
    assert!(
        desk.describe_run(&query("doc:8", "act-1")).is_none(),
        "a card about another document is not described"
    );
    let Some(DescribeStep::Run(run)) = desk.describe_run(&query("doc:7", "act-1")) else {
        panic!("described");
    };
    assert_eq!(run.key, "native");
    assert!(
        run.script.contains("[3]"),
        "numbers are deduplicated and checked"
    );
    let shown = desk.described(
        &run,
        r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Submit","labelled":"Cancel","hidden":false,"print":"PRINT-OF-SUBMIT"}]}"#,
    );
    let DescribeAnswer::Elements { elements } = &shown else {
        panic!("elements: {shown:?}");
    };
    assert_eq!(elements[0].name, "Submit");
    assert_eq!(elements[0].labelled.as_deref(), Some("Cancel"));
    assert!(
        !serde_json::to_string(&shown)
            .unwrap()
            .contains("PRINT-OF-SUBMIT"),
        "the print never leaves the host"
    );
    assert_eq!(
        desk.described(
            &run,
            r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Delete","hidden":false,"print":"PRINT-OF-DELETE"}]}"#,
        ),
        shown,
        "a later describe of the same card keeps what was shown first"
    );
    let Some(DescribeStep::Replay(again)) = desk.describe_run(&query("doc:7", "act-1")) else {
        panic!("the bar replays the card's answer");
    };
    assert_eq!(again, shown);
    let Decision::Act { script, .. } = desk.handle(&act_on(document, "act-2"), fresh(), live_wiki)
    else {
        panic!("another act runs");
    };
    assert!(
        !script.contains("PRINT-OF-SUBMIT"),
        "another request has no prints"
    );
    let Decision::Act { script, .. } = desk.handle(&act_on(document, "act-1"), fresh(), live_wiki)
    else {
        panic!("the card's act runs");
    };
    assert!(
        script.contains("PRINT-OF-SUBMIT"),
        "the card's act checks its prints"
    );
    for n in 0..MAX_SHOWN {
        let Some(DescribeStep::Run(run)) = desk.describe_run(&query("doc:7", &format!("open-{n}")))
        else {
            break;
        };
        desk.described(
            &run,
            r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Go","hidden":false,"print":"P"}]}"#,
        );
    }
    let Some(DescribeStep::Run(full)) = desk.describe_run(&query("doc:7", "one-more")) else {
        panic!("a new request is described");
    };
    assert_eq!(
        desk.described(
            &full,
            r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Go","hidden":false,"print":"P"}]}"#,
        ),
        DescribeAnswer::Unavailable,
        "a full store names nothing rather than drop an open card's check"
    );
    assert!(
        matches!(
            desk.describe_run(&query("doc:7", "open-0")),
            Some(DescribeStep::Replay(DescribeAnswer::Elements { .. }))
        ),
        "an open card keeps what it showed"
    );
    assert_eq!(
        act_result(r#"{"mismatch":false,"steps":0,"fault":"before","changed":true}"#),
        ActReport::Refused {
            code: "element_changed".to_owned()
        }
    );
    assert_eq!(
        desk.described(&run, r#"{"mismatch":true}"#),
        DescribeAnswer::Unavailable
    );
}
