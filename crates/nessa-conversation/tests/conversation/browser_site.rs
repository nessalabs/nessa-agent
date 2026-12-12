use super::Site;

#[test]
fn a_site_is_one_dns_host_and_not_the_local_machine() {
    assert_eq!(
        Site::parse("wiki.corp.example").unwrap().as_str(),
        "wiki.corp.example"
    );
    assert_eq!(Site::parse("wiki.test").unwrap().as_str(), "wiki.test");
    assert_eq!(
        Site::parse("localhost.example").unwrap().as_str(),
        "localhost.example"
    );
    for host in [
        "localhost",
        "app.localhost",
        "wiki.localhost",
        "127.0.0.1",
        "::1",
        "[::1]",
        "app.localhost.",
        "Wiki.Corp.Example",
    ] {
        assert!(Site::parse(host).is_none(), "{host}");
    }
}
