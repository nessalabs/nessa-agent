use nessa_sandbox_runner::{domain::firewall::Ruleset, infrastructure::firewall::apply};

fn can_check() -> bool {
    (unsafe { libc::geteuid() }) == 0 && std::path::Path::new("/usr/sbin/nft").exists()
}

#[tokio::test]
async fn nft_accepts_the_rendered_ruleset() {
    if !can_check() {
        assert!(
            std::env::var_os("NESSA_REQUIRE_ROOT_TESTS").is_none(),
            "NESSA_REQUIRE_ROOT_TESTS is set, and this needs root and /usr/sbin/nft"
        );
        eprintln!("skipped: needs root and nft");
        return;
    }
    for targets in [
        None,
        Some(vec![]),
        Some(vec![
            "10.0.0.2:443".parse().unwrap(),
            "[2001:db8::1]:443".parse().unwrap(),
        ]),
    ] {
        let ruleset = Ruleset {
            turn_uids: (20000, 20999),
            runner_uid: 0,
            runner_targets: targets,
        };
        apply(&ruleset, true)
            .await
            .unwrap_or_else(|error| panic!("{error}\n{}", ruleset.render()));
    }
}
