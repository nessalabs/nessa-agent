use super::{SearchPath, SearchPathError};
use std::path::Path;

#[test]
fn the_system_path_is_the_floor_every_process_gets() {
    assert_eq!(
        SearchPath::system().as_str(),
        "/usr/bin:/bin:/usr/sbin:/sbin"
    );
}

#[test]
fn a_login_shell_path_keeps_its_absolute_entries_in_order() {
    let resolved = SearchPath::parse("/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin").unwrap();
    assert_eq!(
        resolved.as_str(),
        "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
    );
}
#[test]
fn empty_and_relative_entries_are_dropped_rather_than_searched() {
    for reported in [
        ":/usr/bin:/bin",
        "/usr/bin::/bin",
        "/usr/bin:/bin:",
        "/usr/bin:.:/bin",
        "/usr/bin:node_modules/.bin:/bin",
        "/usr/bin:../bin:/bin",
        "/usr/bin:~/bin:/bin",
    ] {
        assert_eq!(
            SearchPath::parse(reported).unwrap().as_str(),
            "/usr/bin:/bin",
            "{reported}"
        );
    }
}

#[test]
fn a_path_with_nothing_absolute_left_is_refused() {
    for reported in ["", ":", ".", "relative:./bin", "::"] {
        assert_eq!(
            SearchPath::parse(reported),
            Err(SearchPathError::NoAbsoluteEntry),
            "{reported}"
        );
    }
}
#[test]
fn control_characters_reject_the_whole_value() {
    for reported in [
        "/usr/bin\n/tmp/evil",
        "/usr/bin:/bin\n",
        "/usr/bin:\0/bin",
        "/usr/bin:/bin\r",
        "/usr/bin:\t/bin",
        "\u{7}/usr/bin",
    ] {
        assert_eq!(
            SearchPath::parse(reported),
            Err(SearchPathError::Control),
            "{reported:?}"
        );
    }
}

#[test]
fn an_unbounded_value_is_refused_before_it_is_parsed() {
    let longest = format!("/{}", "a".repeat(SearchPath::LIMIT - 1));
    assert_eq!(longest.len(), SearchPath::LIMIT);
    assert_eq!(SearchPath::parse(&longest).unwrap().as_str(), longest);
    assert_eq!(
        SearchPath::parse(&format!("{longest}a")),
        Err(SearchPathError::TooLong)
    );
}
#[test]
fn the_runtime_directory_is_excluded_wherever_it_appears() {
    let runtime = Path::new("/Users/me/Library/Application Support/Nessa/gateway-runtimes/abc");
    let resolved = SearchPath::parse(&format!(
        "{}:/opt/homebrew/bin:/usr/bin:{}",
        runtime.display(),
        runtime.display()
    ))
    .unwrap();
    assert_eq!(
        resolved.excluding(runtime).unwrap().as_str(),
        "/opt/homebrew/bin:/usr/bin"
    );
    let untouched = SearchPath::parse("/opt/homebrew/bin:/usr/bin").unwrap();
    assert_eq!(untouched.excluding(runtime), Some(untouched.clone()));
    assert_eq!(untouched.as_str(), "/opt/homebrew/bin:/usr/bin");
}

#[test]
fn excluding_the_only_entry_leaves_no_path_at_all() {
    let runtime = Path::new("/staged/runtime");
    assert_eq!(
        SearchPath::parse("/staged/runtime")
            .unwrap()
            .excluding(runtime),
        None
    );
}

#[cfg(unix)]
#[test]
fn a_directory_that_is_not_utf8_removes_nothing() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let resolved = SearchPath::parse("/opt/homebrew/bin:/usr/bin").unwrap();
    let invalid = OsString::from_vec(vec![b'/', 0xff, 0xfe]);
    assert_eq!(
        resolved.excluding(Path::new(&invalid)),
        Some(resolved.clone())
    );
}
#[test]
fn one_path_followed_by_another_keeps_order_and_adds_what_is_new() {
    let login = SearchPath::parse("/from-bash-profile:/usr/bin:/bin").unwrap();
    let interactive = SearchPath::parse("/from-bashrc:/usr/bin:/bin").unwrap();
    assert_eq!(
        login.followed_by(&interactive).unwrap().as_str(),
        "/from-bash-profile:/usr/bin:/bin:/from-bashrc"
    );
    assert_eq!(
        interactive.followed_by(&login).unwrap().as_str(),
        "/from-bashrc:/usr/bin:/bin:/from-bash-profile"
    );
}

#[test]
fn following_a_path_with_itself_changes_nothing() {
    let reported = SearchPath::parse("/opt/homebrew/bin:/usr/bin").unwrap();
    assert_eq!(reported.followed_by(&reported), Ok(reported.clone()));
    assert_eq!(reported.as_str(), "/opt/homebrew/bin:/usr/bin");
}
#[test]
fn what_is_added_is_added_once() {
    let first = SearchPath::parse("/a:/b").unwrap();
    let second = SearchPath::parse("/b:/c:/c:/a").unwrap();
    assert_eq!(first.followed_by(&second).unwrap().as_str(), "/a:/b:/c");
    let longest = SearchPath::parse(&format!("/{}", "a".repeat(SearchPath::LIMIT - 1))).unwrap();
    let other = SearchPath::parse(&format!("/{}", "b".repeat(SearchPath::LIMIT - 1))).unwrap();
    assert_eq!(longest.followed_by(&other), Err(SearchPathError::TooLong));
    let half = SearchPath::parse(&format!("/{}", "c".repeat(SearchPath::LIMIT / 2 - 2))).unwrap();
    let rest = SearchPath::parse(&format!("/{}", "d".repeat(SearchPath::LIMIT / 2 - 2))).unwrap();
    assert!(half.followed_by(&rest).is_ok());
}

#[test]
fn every_rejection_says_which_rule_it_broke() {
    for (error, wording) in [
        (SearchPathError::TooLong, "length limit"),
        (SearchPathError::Control, "control characters"),
        (SearchPathError::NoAbsoluteEntry, "no absolute entry"),
    ] {
        assert!(error.to_string().contains(wording), "{error:?}");
    }
}
