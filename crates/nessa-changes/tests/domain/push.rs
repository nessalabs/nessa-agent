use super::*;

fn read(line: &str) -> Option<PushCommand> {
    let argv: Vec<String> = line.split(' ').map(str::to_owned).collect();
    PushCommand::read(&argv)
}

fn named(from: PushSource, to: Option<PushDestination>) -> Option<PushCommand> {
    Some(PushCommand::Named {
        remote: "origin".into(),
        from,
        to,
    })
}

#[test]
fn spec_pushreview_001_a_plain_push_is_read() {
    let work = || PushSource::Branch("work".into());
    let branch = PushDestination::Branch("main".into());
    let either = PushDestination::BranchOrTag("main".into());
    for (line, expected) in [
        ("git push", Some(PushCommand::AsConfigured { remote: None })),
        (
            "/usr/bin/git push -q origin",
            Some(PushCommand::AsConfigured {
                remote: Some("origin".into()),
            }),
        ),
        ("git push -u origin work", named(work(), None)),
        ("git push origin HEAD", named(PushSource::Head, None)),
        ("git push origin +work:main", named(work(), Some(either))),
        (
            "git push --force origin refs/heads/work:refs/heads/main",
            named(work(), Some(branch)),
        ),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn spec_pushreview_001_any_other_command_is_left_alone() {
    for line in [
        "git",
        "git status",
        "git -C other push",
        "mygit push",
        "git push --delete origin work",
        "git push --tags",
        "git push --all origin",
        "git push --mirror",
        "git push --dry-run origin work",
        "git push -uf origin work",
        "git push origin :work",
        "git push origin work:",
        "git push origin work:refs/tags/v1",
        "git push origin refs/tags/v1",
        "git push origin work main",
        "git push origin a:b:c",
        "git push -- origin work",
        "git push origin wo\u{202e}rk",
    ] {
        assert_eq!(read(line), None, "{line}");
    }
}

#[test]
fn spec_pushreview_003_a_title_hides_nothing() {
    let id = ObjectId::parse(&"ab".repeat(20)).unwrap();
    let commit = PushedCommit::new(id, "Add\u{202e} the\u{1b}[2m door");
    assert_eq!(commit.title, "Add\u{fffd} the\u{fffd}[2m door");
}

#[test]
fn spec_pushreview_004_settings_that_send_more_or_elsewhere() {
    let set = |key: &str, value: &str| {
        let settings = [(key.to_owned(), value.to_owned())];
        sends_only_what_is_named(&settings, "origin")
    };
    for (key, value) in [
        ("push.default", "matching"),
        ("push.followtags", "true"),
        ("push.recursesubmodules", "on-demand"),
        ("push.recursesubmodules", "only"),
        ("submodule.recurse", "yes"),
        ("remote.origin.push", "refs/heads/*:refs/heads/*"),
        ("remote.origin.pushurl", "https://example.com/x"),
        ("remote.origin.mirror", "true"),
    ] {
        assert!(!set(key, value), "{key}");
    }
    for (key, value) in [
        ("push.default", "simple"),
        ("push.followtags", "false"),
        ("push.recursesubmodules", "check"),
        ("remote.origin.url", "https://example.com/x"),
        ("remote.origin.mirror", "false"),
        ("remote.other.push", "main"),
        ("remote.origin.other.push", "main"),
    ] {
        assert!(set(key, value), "{key}");
    }
}

#[test]
fn spec_pushreview_004_a_remote_kept_under_other_names() {
    let kept = |fetched: &[&str]| {
        let settings: Vec<_> = fetched
            .iter()
            .map(|fetched| ("remote.origin.fetch".to_owned(), (*fetched).to_owned()))
            .collect();
        keeps_branches_under_their_names(&settings, "origin")
    };
    let usual = "+refs/heads/*:refs/remotes/origin/*";
    let one = "+refs/heads/main:refs/remotes/origin/main";
    assert!(kept(&[usual]));
    assert!(kept(&[one, "refs/tags/*:refs/tags/*"]));
    for other in [
        "+refs/heads/*:refs/remotes/origin/prefix/*",
        "+refs/heads/main:refs/remotes/origin/work",
        "+refs/heads/*:refs/remotes/other/*",
        "+refs/pull/*/head:refs/remotes/origin/pr/*",
        "refs/heads/main",
    ] {
        assert!(!kept(&[other]), "{other}");
        assert!(!kept(&[usual, other]), "{other}");
    }
    assert!(!kept(&[]));
}

#[test]
fn a_push_that_can_replace_what_is_there_is_told_apart() {
    for (line, forced) in [
        ("git push origin work", false),
        ("git push -u --no-verify origin work", false),
        ("git push -f origin work", true),
        ("git push --force", true),
        ("git push --force-with-lease origin work", true),
        ("git push --force-if-includes origin work", true),
        ("git push origin +work", true),
        ("git push origin +work:main", true),
    ] {
        let argv: Vec<String> = line.split(' ').map(str::to_owned).collect();
        assert!(PushCommand::read(&argv).is_some(), "{line}");
        assert_eq!(forces_push(&argv), forced, "{line}");
    }
}
