use super::{
    DownloadHandoff, DownloadId, DownloadRecord, DownloadRegistry, FakeDownloadRegistry,
    FakeHistoryStore, FakeSearchEngines, FakeSitePermissions, History, HistoryStore,
    PermissionAnswer, Recorded, SavedDownload, SearchEngine, SearchEngineConfig, SearchTemplate,
    SiteOrigin, SitePermissionStore, SitePrompt,
};
use crate::caps::MAX_HISTORY_ENTRIES;
use crate::identity::TabId;
use crate::page::PageUrl;

fn page(text: &str) -> PageUrl {
    PageUrl::parse(text).expect("page")
}

#[test]
fn spec_bcon_008_history_survives_restart() {
    let tab = TabId::from_number(1);
    let mut store = FakeHistoryStore::new();
    store.push(tab, page("https://example.com/a"));
    store.push(tab, page("https://example.com/b?x=1"));
    assert!(store.back(tab).is_some());
    let snapshot = store.snapshot();
    store.push(tab, page("https://example.com/c"));
    let restored = snapshot;
    let stack = restored.stack(tab);
    assert_eq!(stack.entries().len(), 2);
    assert_eq!(stack.index(), Some(0));
    assert_eq!(stack.omitted(), 0);
    assert_eq!(stack.entries()[0].as_str(), "https://example.com/a");
    assert!(stack.entries()[1].as_str().contains("x=1"));
}

#[test]
fn spec_bcon_008_history_restore_keeps_omitted() {
    let kept = History::restore(
        vec![page("https://example.com/a"), page("https://example.com/b")],
        Some(0),
        4,
    );
    let stack = kept.stack();
    assert_eq!(stack.entries().len(), 2);
    assert_eq!(stack.index(), Some(0));
    assert_eq!(stack.omitted(), 4);
    let mut again = History::restore(stack.entries().to_vec(), Some(0), stack.omitted());
    again.push(page("https://example.com/c"));
    assert_eq!(again.stack().index(), Some(1));
    assert_eq!(again.stack().omitted(), 4);
}

#[test]
fn spec_bcon_008_saved_download_pairs_the_handoff() {
    let id = DownloadId::parse("dl-9").expect("id");
    let handoff = DownloadHandoff::new("a.txt", "/tmp/a.txt").expect("handoff");
    let saved = SavedDownload::new(id.clone(), handoff.clone());
    assert_eq!(saved.id(), &id);
    assert_eq!(saved.handoff(), &handoff);
}

#[test]
fn spec_bcon_008_history_keeps_newest_cap() {
    let tab = TabId::from_number(1);
    let mut store = FakeHistoryStore::new();
    for number in 0..=MAX_HISTORY_ENTRIES {
        store.push(tab, page(&format!("https://example.com/{number}")));
    }
    let stack = store.stack(tab);
    assert_eq!(stack.entries().len(), MAX_HISTORY_ENTRIES);
    assert_eq!(
        stack.index(),
        Some(u32::try_from(MAX_HISTORY_ENTRIES - 1).expect("index"))
    );
    assert_eq!(stack.omitted(), 1);
    assert!(!stack.entries()[0].as_str().ends_with("/0"));
    assert!(stack
        .entries()
        .last()
        .expect("newest")
        .as_str()
        .ends_with(&format!("/{MAX_HISTORY_ENTRIES}")));
}

#[test]
fn spec_bcon_008_download_listed_once() {
    let mut registry = FakeDownloadRegistry::new();
    let id = DownloadId::parse("dl-1").expect("id");
    let handoff = DownloadHandoff::new("report.pdf", "/tmp/report.pdf").expect("handoff");
    assert_eq!(
        registry.record(id.clone(), DownloadRecord::Saved(handoff.clone())),
        Recorded::Stored
    );
    assert_eq!(
        registry.record(id.clone(), DownloadRecord::Failed),
        Recorded::AlreadyStored
    );
    assert_eq!(registry.saved().len(), 1);
    assert_eq!(registry.saved()[0].id(), &id);
    assert_eq!(registry.saved()[0].handoff(), &handoff);
    let failed = DownloadId::parse("dl-2").expect("id");
    assert_eq!(
        registry.record(failed, DownloadRecord::Failed),
        Recorded::Stored
    );
    assert_eq!(registry.saved().len(), 1);
    assert!(DownloadHandoff::new("../x", "/tmp/x").is_err());
}

#[test]
fn spec_bcon_008_permission_is_per_site() {
    let mut store = FakeSitePermissions::new();
    let example = SiteOrigin::parse("https://example.com/a").expect("origin");
    let same = SiteOrigin::parse("https://example.com/b").expect("origin");
    let other = SiteOrigin::parse("https://other.example/a").expect("origin");
    let http = SiteOrigin::parse("http://example.com/a").expect("origin");
    assert_eq!(example, same);
    store.remember(example.clone(), SitePrompt::Camera, PermissionAnswer::Allow);
    assert_eq!(
        store.answer(&same, SitePrompt::Camera),
        Some(PermissionAnswer::Allow)
    );
    assert_eq!(store.answer(&example, SitePrompt::Microphone), None);
    assert_eq!(store.answer(&other, SitePrompt::Camera), None);
    assert_eq!(store.answer(&http, SitePrompt::Camera), None);
    store.remember(
        example.clone(),
        SitePrompt::Microphone,
        PermissionAnswer::Deny,
    );
    assert_eq!(
        store.answer(&example, SitePrompt::Microphone),
        Some(PermissionAnswer::Deny)
    );
}

#[test]
fn spec_bcon_009_known_engines() {
    let search = FakeSearchEngines::new();
    for engine in [
        SearchEngine::Google,
        SearchEngine::Bing,
        SearchEngine::DuckDuckGo,
    ] {
        let url = url::Url::parse(&engine.search_url("hello").expect("search")).expect("url");
        assert!(matches!(url.scheme(), "http" | "https"));
        let pairs: Vec<_> = url.query_pairs().collect();
        assert_eq!(pairs, vec![("q".into(), "hello".into())]);
    }
    assert!(matches!(search.engine(), SearchEngine::Google));
}

#[test]
fn spec_bcon_009_custom_template_rejected() {
    assert!(SearchTemplate::parse("javascript:alert(%s)").is_err());
    assert!(SearchTemplate::parse("https://example.com/search").is_err());
    assert!(SearchTemplate::parse("https://example.com/%s/%s").is_err());
    assert!(SearchTemplate::parse("https://user:pass@example.com/?q=%s").is_err());
    assert!(SearchTemplate::parse("https://@example.com/?q=%s").is_err());
    assert!(SearchTemplate::parse("https://:@example.com/?q=%s").is_err());
    assert!(SearchTemplate::parse("file:///tmp/%s").is_err());
    assert!(SearchTemplate::parse("http://127.0.0.1/search?q=%s").is_ok());
}

#[test]
fn spec_bcon_009_query_is_encoded() {
    let template = SearchTemplate::parse("https://example.com/search?q=%s").expect("template");
    let expanded = template.expand("a&b=c d").expect("expand");
    let url = url::Url::parse(&expanded).expect("url");
    assert_eq!(url.host_str(), Some("example.com"));
    let pairs: Vec<_> = url.query_pairs().collect();
    assert_eq!(pairs, vec![("q".into(), "a&b=c d".into())]);
    let over = "q".repeat(crate::caps::MAX_QUERY_BYTES + 1);
    assert!(template.expand(&over).is_err());
    let sneaky = template.expand("https://evil.test/%s").expect("expand");
    let url = url::Url::parse(&sneaky).expect("url");
    assert_eq!(url.host_str(), Some("example.com"));
    assert!(!url.as_str().contains("%s"));

    let mut search = FakeSearchEngines::new();
    search.select(SearchEngine::Custom(template));
    assert_eq!(
        search.search_url("a b").expect("search"),
        search.engine().search_url("a b").expect("same")
    );
}
