use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use nessa_browser_contracts::caps::MAX_HISTORY_ENTRIES;
use nessa_browser_contracts::everyday::{
    DownloadRecord, DownloadRegistry, HistoryStore, Journal, PermissionAnswer, Recorded,
    SiteOrigin, SitePermissionStore, SitePrompt, MAX_VISITS, PAGE,
};
use nessa_browser_contracts::identity::TabId;
use nessa_browser_contracts::page::PageUrl;

use super::menu::{menu_lines, MenuTarget};
use super::message::{page_script, parse_page_message, settle_script, PageEvent, Settle};
use super::store::{EverydayStores, SettleOrAsk, Travel};

fn scratch() -> std::path::PathBuf {
    static N: AtomicU64 = AtomicU64::new(1);
    let path = std::env::temp_dir().join(format!(
        "nessa-everyday-{}-{}.json",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_file(&path);
    path
}

fn page(text: &str) -> PageUrl {
    PageUrl::parse(text).expect("page")
}

#[test]
fn corrupt_file_keeps_valid_rows() {
    let path = scratch();
    fs::write(
        &path,
        r#"{
            "downloads": [
                {"id": "d1", "state": "saved", "name": "ok.pdf", "destination": "/tmp/ok.pdf"},
                {"id": "bad id", "state": "saved", "name": "bad", "destination": "/tmp/bad"},
                {"state": "saved"},
                {"id": "d2", "state": "failed", "name": "nope.bin"}
            ],
            "permissions": [
                {"origin": "https://example.com/a", "prompt": "camera", "answer": "allow"},
                {"origin": "notaurl", "prompt": "camera", "answer": "allow"},
                {"origin": "https://example.com/b", "prompt": "nope", "answer": "allow"}
            ],
            "tabs": [
                {"id": "web:1", "entries": ["https://example.com/a", "javascript:alert(1)", "https://example.com/b"], "index": 0, "omitted": 3},
                {"id": "nope", "entries": ["https://example.com/"]}
            ],
            "journal": {
                "next": 9,
                "visits": [
                    {"id": 3, "url": "https://example.com/a", "title": "Alpha", "at": 10},
                    {"id": 4, "url": "javascript:alert(1)", "title": "no", "at": 11},
                    {"id": 2, "url": "https://example.com/old", "title": "Alpha out of order", "at": 12},
                    "nope"
                ]
            }
        }"#,
    )
    .expect("write");
    let mut stores = EverydayStores::new();
    stores.use_path(path);
    assert_eq!(stores.saved().len(), 1);
    assert_eq!(stores.saved()[0].handoff().suggested_name(), "ok.pdf");
    assert_eq!(stores.downloads(false).len(), 2);
    assert_eq!(
        stores.answer(
            &SiteOrigin::parse("https://example.com/a").expect("origin"),
            SitePrompt::Camera
        ),
        Some(PermissionAnswer::Allow)
    );
    assert_eq!(
        stores.answer(
            &SiteOrigin::parse("https://example.com/a").expect("origin"),
            SitePrompt::Microphone
        ),
        None
    );
    let stack = stores.stack(TabId::from_number(1));
    assert_eq!(stack.entries().len(), 2);
    assert_eq!(stack.index(), Some(0));
    assert_eq!(stack.omitted(), 3);
    assert_eq!(stores.search("alpha", false).visits.len(), 1);
    assert_eq!(stores.search("alpha", false).omitted, 0);
    let listed = stores.history("", None);
    assert_eq!(listed.rows.len(), 1);
    assert_eq!(listed.rows[0].id, "3");
    assert_eq!(listed.rows[0].at, 10);
}

#[test]
fn unreadable_file_does_not_fail_the_store() {
    let path = scratch();
    fs::write(&path, "{not json").expect("write");
    let mut stores = EverydayStores::new();
    stores.use_path(path.clone());
    stores.note(
        Some(TabId::from_number(1)),
        "https://example.com/",
        "Example",
        false,
        0,
    );
    let again = EverydayStores::new();
    let mut loaded = again;
    loaded.use_path(path);
    assert_eq!(loaded.stack(TabId::from_number(1)).entries().len(), 1);
}

#[test]
fn private_history_and_permissions_are_not_written() {
    let path = scratch();
    let mut stores = EverydayStores::new();
    stores.use_path(path.clone());
    stores.private_opened();
    stores.note(
        Some(TabId::from_number(2)),
        "https://secret.example/a",
        "Secret",
        true,
        0,
    );
    let origin = SiteOrigin::parse("https://secret.example/a").expect("origin");
    stores.decide("tab", "1".into(), origin.clone(), SitePrompt::Camera, true);
    assert!(stores
        .resolve("tab", "1", "allow", Some("https://secret.example/a"))
        .is_some());
    stores.start_download(
        "https://secret.example/a",
        "secret.pdf",
        Some("/tmp/secret.pdf"),
        true,
        false,
    );
    let text = fs::read_to_string(&path).unwrap_or_default();
    assert!(!text.contains("secret"));
    assert!(stores
        .search("secret", true)
        .visits
        .iter()
        .any(|visit| visit.title == "Secret"));
    assert_eq!(stores.search("secret", false).visits.len(), 0);
    assert_eq!(
        stores.answer(&origin, SitePrompt::Camera),
        None,
        "a private allow is not the persisted answer"
    );
    stores.private_closed();
    assert_eq!(stores.search("secret", true).visits.len(), 0);
    assert!(stores.downloads(true).is_empty());
}

#[test]
fn download_is_listed_once_and_a_failure_is_not_saved() {
    let mut stores = EverydayStores::new();
    let row = stores.start_download(
        "https://example.com/a.pdf",
        "a.pdf",
        Some("/tmp/a.pdf"),
        false,
        false,
    );
    assert_eq!(row.state, "saving");
    assert!(stores.saved().is_empty());
    stores.finish_download("https://example.com/a.pdf", true);
    assert_eq!(
        stores.record(stores.saved()[0].id().clone(), DownloadRecord::Failed,),
        Recorded::AlreadyStored
    );
    assert_eq!(stores.saved().len(), 1);
    stores.finish_download("https://example.com/missing", false);
    let failed = stores.start_download(
        "https://example.com/b.pdf",
        "b.pdf",
        Some("/tmp/b.pdf"),
        false,
        false,
    );
    stores.finish_download("https://example.com/b.pdf", false);
    assert_eq!(failed.state, "saving");
    assert_eq!(stores.saved().len(), 1);
    assert!(stores
        .downloads(false)
        .iter()
        .any(|row| row.state == "failed"));
    let canceled = stores.start_download("https://example.com/c.pdf", "c.pdf", None, false, true);
    assert_eq!(canceled.state, "canceled");
    assert_eq!(stores.saved().len(), 1);
    assert!(stores.clear_download(Some(canceled.id.as_str()), false));
    assert!(!stores
        .downloads(false)
        .iter()
        .any(|row| row.id == canceled.id));
}

#[test]
fn closing_one_private_view_keeps_the_other() {
    let mut stores = EverydayStores::new();
    stores.private_opened();
    stores.private_opened();
    stores.note(
        Some(TabId::from_number(1)),
        "https://secret.example/a",
        "Secret",
        true,
        0,
    );
    stores.start_download(
        "https://secret.example/a.pdf",
        "a.pdf",
        Some("/tmp/a.pdf"),
        true,
        false,
    );
    stores.private_closed();
    assert_eq!(stores.search("secret", true).visits.len(), 1);
    assert_eq!(stores.downloads(false).len(), 0);
    assert_eq!(stores.downloads(true).len(), 1);
    stores.private_closed();
    assert!(stores.search("secret", true).visits.is_empty());
    assert!(stores.downloads(true).is_empty());
}

#[test]
fn permission_is_per_origin_and_reset_asks_again() {
    let mut stores = EverydayStores::new();
    let origin = SiteOrigin::parse("https://example.com/path").expect("origin");
    assert!(matches!(
        stores.decide("k", "1".into(), origin.clone(), SitePrompt::Camera, false),
        SettleOrAsk::Ask
    ));
    assert_eq!(stores.pending_request("k").as_deref(), Some("1"));
    assert!(matches!(
        stores.decide(
            "k",
            "9".into(),
            origin.clone(),
            SitePrompt::Microphone,
            false
        ),
        SettleOrAsk::Ask
    ));
    assert_eq!(stores.pending_request("k").as_deref(), Some("9"));
    assert!(stores
        .resolve("k", "1", "deny", Some("https://other.example/"))
        .is_none());
    assert!(matches!(
        stores.decide("k", "2".into(), origin.clone(), SitePrompt::Camera, false),
        SettleOrAsk::Ask
    ));
    assert_eq!(
        stores.resolve("k", "2", "deny", Some("https://example.com/other")),
        Some(("2".into(), Settle::Deny))
    );
    assert!(matches!(
        stores.decide("k", "3".into(), origin.clone(), SitePrompt::Camera, false),
        SettleOrAsk::Settle(Settle::Deny)
    ));
    assert!(matches!(
        stores.decide(
            "k",
            "4".into(),
            SiteOrigin::parse("https://other.example/").expect("origin"),
            SitePrompt::Camera,
            false
        ),
        SettleOrAsk::Ask
    ));
    assert!(stores.reset("https://example.com/anywhere", false));
    assert!(matches!(
        stores.decide("k", "5".into(), origin, SitePrompt::Camera, false),
        SettleOrAsk::Ask
    ));
}

#[test]
fn a_reused_permission_request_does_not_settle_the_waiting_prompt() {
    let mut stores = EverydayStores::new();
    let origin = SiteOrigin::parse("https://example.com/").expect("origin");
    assert!(matches!(
        stores.decide(
            "k",
            "7".into(),
            origin.clone(),
            SitePrompt::Microphone,
            false
        ),
        SettleOrAsk::Ask
    ));
    assert_eq!(
        stores.resolve("k", "7", "allow", Some("https://example.com/")),
        Some(("7".into(), Settle::Allow))
    );
    assert!(matches!(
        stores.decide("k", "1".into(), origin.clone(), SitePrompt::Camera, false),
        SettleOrAsk::Ask
    ));
    assert!(matches!(
        stores.decide(
            "k",
            "1".into(),
            origin.clone(),
            SitePrompt::Microphone,
            false
        ),
        SettleOrAsk::Held
    ));
    assert_eq!(stores.pending_request("k").as_deref(), Some("1"));
    assert_eq!(
        stores.answer(&origin, SitePrompt::Microphone),
        Some(PermissionAnswer::Allow)
    );
    assert!(stores.answer(&origin, SitePrompt::Camera).is_none());
}

#[test]
fn history_keeps_the_newest_cap_and_restores_the_cursor() {
    let path = scratch();
    let mut stores = EverydayStores::new();
    stores.use_path(path.clone());
    let tab = TabId::from_number(4);
    for number in 0..=MAX_HISTORY_ENTRIES {
        stores.note(
            Some(tab),
            &format!("https://example.com/{number}"),
            &format!("Page {number}"),
            false,
            0,
        );
    }
    let stack = stores.stack(tab);
    assert_eq!(stack.entries().len(), MAX_HISTORY_ENTRIES);
    assert_eq!(stack.omitted(), 1);
    assert!(stores.travel(Some(tab), false, Travel::Back).is_some());
    let mut restored = EverydayStores::new();
    restored.use_path(path);
    let stack = restored.stack(tab);
    assert_eq!(stack.entries().len(), MAX_HISTORY_ENTRIES);
    assert_eq!(stack.omitted(), 1);
    assert_eq!(
        stack.index(),
        Some(u32::try_from(MAX_HISTORY_ENTRIES - 2).expect("index"))
    );
    assert_eq!(restored.search("page 50", false).visits.len(), 1);
    assert_eq!(
        restored.history("", None).rows.len(),
        MAX_HISTORY_ENTRIES + 1
    );
    let again = restored.travel(Some(tab), false, Travel::Forward);
    assert!(again.unwrap().ends_with(&format!("/{MAX_HISTORY_ENTRIES}")));
}

#[test]
fn back_onto_the_current_entry_does_not_push() {
    let mut stores = EverydayStores::new();
    let tab = TabId::from_number(1);
    stores.note(Some(tab), "https://example.com/a", "", false, 0);
    stores.note(Some(tab), "https://example.com/b", "", false, 0);
    assert!(stores.back(tab).is_some());
    assert!(stores.note(Some(tab), "https://example.com/a", "A", false, 0));
    assert!(!stores.note(Some(tab), "https://example.com/a", "A", false, 0));
    assert_eq!(stores.stack(tab).entries().len(), 2);
    assert_eq!(stores.stack(tab).index(), Some(0));
    assert_eq!(stores.search("example.com", false).visits.len(), 2);
}

#[test]
fn menu_lines_follow_the_target() {
    let link = page("https://example.com/a");
    let image = page("https://example.com/a.png");
    let lines = menu_lines(&MenuTarget {
        can_back: false,
        can_forward: true,
        can_reload: true,
        link: Some(link),
        image: Some(image),
        page: Some(page("https://example.com/")),
    });
    let labels: Vec<_> = lines.iter().map(|line| line.label).collect();
    assert_eq!(
        labels,
        vec![
            "Back",
            "Forward",
            "Reload",
            "Copy link address",
            "Open link in new tab",
            "Open in default browser",
            "Copy image address",
            "Save image",
        ]
    );
    assert!(!lines[0].enabled);
    assert!(lines[1].enabled);
    let page_only = menu_lines(&MenuTarget {
        can_back: true,
        can_forward: false,
        can_reload: true,
        link: None,
        image: None,
        page: Some(page("https://example.com/")),
    });
    assert!(page_only
        .iter()
        .any(|line| line.label == "Open in default browser"));
    assert!(!page_only
        .iter()
        .any(|line| line.label == "Copy link address"));
    assert!(!page_only.iter().any(|line| line.label == "Save image"));
}

#[test]
fn page_message_uses_the_page_address_and_drops_the_rest() {
    let channel = "abc";
    let ask = |page: &str, body: &str| parse_page_message(page, body, channel);
    assert!(ask(
        "https://evil.test/",
        r#"{"kind":"permission","request":"1","prompt":"camera","origin":"https://bank.test","channel":"abc"}"#
    )
    .is_some());
    match ask(
        "https://example.com/a",
        r#"{"kind":"permission","request":"1","prompt":"camera","origin":"https://bank.test","channel":"abc"}"#,
    ) {
        Some(PageEvent::Permission { request, prompt }) => {
            assert_eq!(request, "1");
            assert_eq!(prompt, SitePrompt::Camera);
        }
        other => panic!("permission ask, got {other:?}"),
    }
    assert!(ask(
        "javascript:alert(1)",
        r#"{"kind":"permission","request":"1","prompt":"camera","channel":"abc"}"#
    )
    .is_none());
    assert!(ask(
        "https://example.com/",
        r#"{"kind":"permission","request":"01","prompt":"camera","channel":"abc"}"#
    )
    .is_none());
    assert!(ask(
        "https://example.com/",
        &format!(
            "{{\"kind\":\"permission\",\"request\":\"1\",\"prompt\":\"camera\",\"channel\":\"abc\",\"pad\":\"{}\"}}",
            "x".repeat(3000)
        )
    )
    .is_none());
    assert!(ask(
        "https://example.com/",
        r#"{"kind":"permission","request":"1","prompt":"camera","channel":"other"}"#
    )
    .is_none());
    assert!(ask(
        "https://example.com/",
        r#"{"kind":"permission","request":"1","prompt":"camera"}"#
    )
    .is_none());
    let script = page_script(channel, "key");
    assert!(script.contains("\"abc\""));
    assert!(script.contains("\"key\""));
    assert_eq!(
        settle_script("key", "1", Settle::Allow).as_deref(),
        Some("window.nessaBrowserSettle?.(\"key\",\"1\",true)")
    );
    assert!(!script.contains("__NESSA_"));
    match ask(
        "https://example.com/",
        r#"{"kind":"context","href":"javascript:alert(1)","image":"https://example.com/a.png","channel":"abc"}"#,
    ) {
        Some(PageEvent::Context { link, image }) => {
            assert!(link.is_none());
            assert_eq!(image.expect("image").as_str(), "https://example.com/a.png");
        }
        other => panic!("context, got {other:?}"),
    }
    assert!(ask(
        "https://example.com/",
        r#"{"kind":"navigate","url":"https://evil.test","channel":"abc"}"#
    )
    .is_none());
    match ask(
        "https://example.com/",
        r#"{"kind":"openTab","href":"https://example.com/next","channel":"abc"}"#,
    ) {
        Some(PageEvent::OpenTab(link)) => assert_eq!(link.as_str(), "https://example.com/next"),
        other => panic!("open tab, got {other:?}"),
    }
    assert!(ask(
        "https://example.com/",
        r#"{"kind":"openTab","href":"javascript:alert(1)","channel":"abc"}"#
    )
    .is_none());
    assert!(script.contains("metaKey || event.ctrlKey"));
}

#[test]
fn spec_linkpop_002_a_page_asks_for_a_preview_of_web_links_alone() {
    let ask = |href: &str, channel: &str| {
        parse_page_message(
            "https://example.com/",
            &serde_json::json!({ "kind": "openPreview", "href": href, "channel": channel })
                .to_string(),
            "abc",
        )
    };
    match ask("https://other.test/read", "abc") {
        Some(PageEvent::OpenPreview(link)) => assert_eq!(link.as_str(), "https://other.test/read"),
        other => panic!("open preview, got {other:?}"),
    }
    assert!(ask("javascript:alert(1)", "abc").is_none());
    assert!(ask("file:///etc/passwd", "abc").is_none());
    assert!(ask("https://other.test/read", "other").is_none());
}

#[test]
fn spec_linkpop_007_a_page_hands_on_the_two_keys_of_the_pop_up_alone() {
    let ask = |code: &str, channel: &str| {
        parse_page_message(
            "https://example.com/",
            &serde_json::json!({
                "kind": "key", "code": code, "metaKey": true, "ctrlKey": false,
                "shiftKey": false, "altKey": false, "channel": channel,
            })
            .to_string(),
            "abc",
        )
    };
    let Some(PageEvent::Key(key)) = ask("Enter", "abc") else {
        panic!("a key");
    };
    assert_eq!(
        serde_json::to_value(key).expect("json"),
        serde_json::json!({
            "code": "Enter", "metaKey": true, "ctrlKey": false,
            "shiftKey": false, "altKey": false,
        })
    );
    assert!(matches!(ask("Escape", "abc"), Some(PageEvent::Key(_))));
    assert!(ask("KeyA", "abc").is_none());
    assert!(ask("Escape", "other").is_none());
}

#[test]
fn spec_tabsplit_006_a_press_needs_the_pages_channel() {
    let ask = |channel: &str| {
        parse_page_message(
            "https://example.com/",
            &serde_json::json!({ "kind": "pressed", "channel": channel }).to_string(),
            "abc",
        )
    };
    assert_eq!(ask("abc"), Some(PageEvent::Pressed));
    assert_eq!(ask("other"), None);
}

#[test]
fn spec_browtab_009_a_first_paint_needs_the_pages_channel() {
    let ask = |channel: &str| {
        parse_page_message(
            "https://example.com/",
            &serde_json::json!({ "kind": "painted", "channel": channel }).to_string(),
            "abc",
        )
    };
    assert_eq!(ask("abc"), Some(PageEvent::Painted));
    assert_eq!(ask("other"), None);
}

#[test]
fn spec_browtab_009_a_page_is_opaque_and_pictured_only_once_it_painted() {
    let pane = include_str!("../../preview_pane.rs");
    let session = include_str!("session.rs");
    let made = pane.find("snapshot::opaque(&view, false);").unwrap();
    assert!(made < pane[made..].find("view.load_url").unwrap() + made);
    assert!(pane.contains("wry::PageLoadEvent::Finished => Request::PageLoaded"));
    assert!(pane.contains(".with_view(&key, BrowserChild::page_painted)"));
    assert!(session.contains("PageEvent::Painted => self.page_painted()"));
    assert!(!pane.contains("snapshot::take("));
}

#[test]
fn spec_browsertint_006_a_repaint_needs_the_pages_channel() {
    let ask = |channel: &str| {
        parse_page_message(
            "https://example.com/",
            &serde_json::json!({ "kind": "repainted", "channel": channel }).to_string(),
            "abc",
        )
    };
    assert_eq!(ask("abc"), Some(PageEvent::Repainted));
    assert_eq!(ask("other"), None);
}

#[test]
fn the_journal_lists_newest_first_with_times_and_pages_older_rows() {
    let path = scratch();
    let mut stores = EverydayStores::new();
    stores.use_path(path.clone());
    let tab = TabId::from_number(1);
    for number in 0..(PAGE + 5) {
        stores.note(
            Some(tab),
            &format!("https://example.com/{number}"),
            &format!("Page {number}"),
            false,
            1_000 + number as u64,
        );
    }
    let first = stores.history("", None);
    assert_eq!(first.rows.len(), PAGE);
    assert!(first.more);
    assert_eq!(
        first.rows[0].url,
        format!("https://example.com/{}", PAGE + 4)
    );
    assert_eq!(first.rows[0].at, 1_000 + (PAGE + 4) as u64);
    let last = first
        .rows
        .last()
        .expect("row")
        .id
        .parse::<u64>()
        .expect("id");
    let rest = stores.history("", Some(last));
    assert_eq!(rest.rows.len(), 5);
    assert!(!rest.more);
    assert_eq!(stores.history("page 204", None).rows.len(), 1);
    let mut restored = EverydayStores::new();
    restored.use_path(path);
    assert_eq!(restored.history("", None).rows, first.rows);
}

#[test]
fn reopening_the_same_page_moves_its_time_and_a_title_arrives_later() {
    let mut stores = EverydayStores::new();
    stores.note(None, "https://example.com/a", "", false, 1);
    stores.note(None, "https://example.com/a", "", false, 5);
    let tab = TabId::from_number(1);
    stores.note(Some(tab), "https://example.com/a", "", false, 6);
    stores.note(Some(tab), "https://example.com/a", "Alpha", false, 9);
    let rows = stores.history("", None).rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "Alpha");
    assert_eq!(rows[0].at, 6);
}

#[test]
fn forgetting_and_clearing_history_are_saved_and_private_pages_are_never_listed() {
    let path = scratch();
    let mut stores = EverydayStores::new();
    stores.use_path(path.clone());
    let tab = TabId::from_number(1);
    stores.note(Some(tab), "https://example.com/a", "A", false, 1);
    stores.note(Some(tab), "https://example.com/b", "B", false, 2);
    stores.private_opened();
    stores.note(
        Some(TabId::from_number(2)),
        "https://secret.example/",
        "S",
        true,
        3,
    );
    let rows = stores.history("", None).rows;
    assert_eq!(rows.len(), 2);
    assert!(stores.forget_visit(rows[0].id.parse().expect("id")));
    assert!(!stores.forget_visit(999));
    let mut restored = EverydayStores::new();
    restored.use_path(path.clone());
    assert_eq!(restored.history("", None).rows.len(), 1);
    assert!(stores.clear_history());
    assert!(stores.history("", None).rows.is_empty());
    assert_eq!(stores.stack(tab).entries().len(), 1);
    assert!(!stores.note(Some(tab), "https://example.com/b", "B", false, 4));
    assert!(stores.history("", None).rows.is_empty());
    let text = fs::read_to_string(&path).unwrap_or_default();
    assert!(!text.contains("example.com/a"));
}

#[test]
fn the_journal_keeps_the_newest_visits() {
    let mut journal = Journal::default();
    for number in 0..(MAX_VISITS + 3) {
        journal.visit(&format!("https://example.com/{number}"), "", number as u64);
    }
    assert_eq!(
        journal.export()["visits"].as_array().map(Vec::len),
        Some(MAX_VISITS)
    );
    let found = journal.search("example.com/2", 3);
    assert_eq!(found.visits.len(), 3);
    assert!(found.omitted > 0);
    assert!(journal
        .search("example.com/0", 8)
        .visits
        .iter()
        .all(|visit| visit.url != "https://example.com/0"));
}

#[test]
fn signing_out_forgets_history_and_the_open_pages_do_not_come_back() {
    let mut stores = EverydayStores::new();
    let tab = TabId::from_number(1);
    stores.note(Some(tab), "https://example.com/a", "A", false, 1);
    stores.note(Some(tab), "https://example.com/b", "B", false, 2);
    assert!(stores.wipe());
    assert!(stores.history("", None).rows.is_empty());
    assert_eq!(stores.stack(tab).entries().len(), 1);
    assert!(!stores.note(Some(tab), "https://example.com/b", "B", false, 3));
    assert!(stores.history("", None).rows.is_empty());
}

fn pages(names: &[&str]) -> Vec<PageUrl> {
    names
        .iter()
        .map(|name| page(&format!("https://{name}.test/")))
        .collect()
}

#[test]
fn spec_pageswipe_007_a_tabs_pages_are_kept_as_its_view_has_them() {
    let mut stores = EverydayStores::new();
    let tab = Some(TabId::from_number(1));
    assert!(stores.arrived(tab, false, (pages(&["a"]), 0), "a", Some(1)));
    assert!(stores.arrived(tab, false, (pages(&["a", "b"]), 1), "b", Some(2)));
    assert!(!stores.arrived(tab, false, (pages(&["a", "b"]), 0), "", None));
    let kept = stores.kept(tab, false);
    assert_eq!(
        (kept.entries(), kept.index()),
        (&pages(&["a", "b"])[..], Some(0))
    );
    assert_eq!(
        stores.history("", None).rows.len(),
        2,
        "going back is no visit"
    );
    assert!(stores.arrived(tab, false, (pages(&["login", "b"]), 0), "Log in", Some(4)));
    assert_eq!(stores.title(&pages(&["login"])[0], false), "Log in");
    assert_eq!(
        stores.kept(Some(TabId::from_number(2)), false).index(),
        None
    );
}

#[test]
fn spec_pageswipe_007_the_newest_pages_and_the_one_shown_are_kept() {
    let mut stores = EverydayStores::new();
    let tab = Some(TabId::from_number(1));
    let names: Vec<String> = (0..60).map(|at| format!("p{at}")).collect();
    let all = pages(&names.iter().map(String::as_str).collect::<Vec<_>>());
    stores.arrived(tab, false, (all.clone(), 59), "", Some(1));
    let newest = stores.kept(tab, false);
    assert_eq!((newest.entries(), newest.omitted()), (&all[10..], 10));
    for shown in [58, 10] {
        stores.arrived(tab, false, (all.clone(), shown), "", None);
        assert_eq!(stores.kept(tab, false).entries(), &all[10..]);
    }
    for shown in [55, 3] {
        stores.arrived(tab, false, (all.clone(), shown), "", None);
        let kept = stores.kept(tab, false);
        assert_eq!(kept.omitted(), 10);
        assert_eq!(kept.entries().len(), 50);
        let at = kept.index().expect("shown") as usize;
        assert_eq!(kept.entries()[at], all[shown]);
    }
}

fn visit(stores: &mut EverydayStores, url: &str) {
    stores.note(Some(TabId::from_number(1)), url, "", false, 1);
}

fn unread(path: &std::path::Path) -> std::path::PathBuf {
    path.with_extension("unread.json")
}

#[test]
fn spec_browser_044_a_damaged_file_is_kept_aside_and_a_new_one_is_started() {
    for damaged in [&b"{\"journal\": {\"vis"[..], b"[]", b"", b"\xff\xfe"] {
        let path = scratch();
        fs::write(&path, damaged).unwrap();
        let mut stores = EverydayStores::new();
        stores.use_path(path.clone());
        visit(&mut stores, "https://new.example/");

        assert_eq!(fs::read(unread(&path)).unwrap(), damaged);
        assert!(fs::read_to_string(&path).unwrap().contains("new.example"));
        fs::remove_file(unread(&path)).unwrap();
    }
}

#[test]
fn spec_browser_044_a_file_that_cannot_be_opened_is_left_alone() {
    let path = scratch();
    fs::create_dir(&path).unwrap();
    let mut stores = EverydayStores::new();
    stores.use_path(path.clone());
    visit(&mut stores, "https://new.example/");

    assert!(path.is_dir());
    assert!(!unread(&path).exists());
    assert!(!path.with_extension("json.tmp").exists());
    fs::remove_dir(&path).unwrap();
}

#[test]
fn spec_browser_044_clearing_history_and_signing_out_remove_the_file_kept_aside() {
    for clear in [EverydayStores::clear_history, EverydayStores::wipe] {
        let path = scratch();
        fs::write(&path, "{\"journal\"").unwrap();
        let mut stores = EverydayStores::new();
        stores.use_path(path.clone());
        assert!(unread(&path).exists());
        fs::write(path.with_extension("json.tmp"), "history").unwrap();
        assert!(clear(&mut stores));
        assert!(!unread(&path).exists());
        assert!(!path.with_extension("json.tmp").exists());
    }
}

#[test]
fn spec_browser_044_a_section_of_the_wrong_kind_is_kept_and_the_rest_is_read() {
    for damaged in [
        r#"{"journal":5,"permissions":[{"origin":"https://a.example","prompt":"camera","answer":"allow"}]}"#,
        r#"{"journal":{"visits":"x"},"permissions":[{"origin":"https://a.example","prompt":"camera","answer":"allow"}]}"#,
        r#"{"downloads":{},"permissions":[{"origin":"https://a.example","prompt":"camera","answer":"allow"}]}"#,
    ] {
        let path = scratch();
        fs::write(&path, damaged).unwrap();
        let mut stores = EverydayStores::new();
        stores.use_path(path.clone());

        assert_eq!(fs::read_to_string(unread(&path)).unwrap(), damaged);
        assert!(fs::read_to_string(&path).unwrap().contains("a.example"));
    }
}

#[test]
fn spec_browser_044_history_that_could_not_be_removed_is_not_called_cleared() {
    for clear in [EverydayStores::clear_history, EverydayStores::wipe] {
        let path = scratch();
        fs::create_dir(&path).unwrap();
        let mut stores = EverydayStores::new();
        stores.use_path(path.clone());
        assert!(!clear(&mut stores));
        fs::remove_dir(&path).unwrap();
        assert!(clear(&mut stores));
        visit(&mut stores, "https://new.example/");
        assert!(fs::read_to_string(&path).unwrap().contains("new.example"));
    }
}

#[test]
fn spec_browser_042_only_the_newest_menu_opens_and_one_at_a_time() {
    let mut stores = EverydayStores::new();
    let lines = menu_lines(&MenuTarget {
        can_back: false,
        can_forward: false,
        can_reload: true,
        link: None,
        image: None,
        page: None,
    });
    let first = stores.arm("view", &lines);
    let second = stores.arm("view", &lines);
    assert!(!stores.open_menu(&first));
    assert!(!stores.menu_is_open());
    assert!(stores.open_menu(&second));
    assert!(stores.menu_is_open());
    stores.close_menu();
    assert!(!stores.menu_is_open());
}
