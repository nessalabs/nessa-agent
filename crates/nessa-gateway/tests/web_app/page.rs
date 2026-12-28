use super::*;

#[test]
fn allows_each_inline_script_by_its_hash_and_no_module_by_one() {
    let page = Page::new(
        b"<script type=\"module\" src=\"/assets/a.js\"></script><script data-x>run()</script>"
            .to_vec(),
    )
    .unwrap();
    let expected = format!("'sha256-{}'", STANDARD.encode(Sha256::digest("run()")));
    assert_eq!(page.script_hashes, vec![expected.clone()]);
    let policy = page.content_policy("ws://127.0.0.1:51235", &[]);
    assert!(policy.contains(&format!("script-src 'self' 'wasm-unsafe-eval' {expected};")));
    assert!(policy.contains("connect-src 'self' ws://127.0.0.1:51235 "));
    let calls = page.content_policy("ws://127.0.0.1:51235", &["ws://127.0.0.1:4100".into()]);
    assert!(calls.contains(
        "connect-src 'self' ws://127.0.0.1:51235 blob: https: wss: ws://127.0.0.1:4100;"
    ));
}

#[test]
fn refuses_a_page_with_an_unclosed_script() {
    assert!(Page::new(b"<script>run()".to_vec()).is_none());
}
