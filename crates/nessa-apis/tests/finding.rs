use nessa_apis::answer;
use nessa_apis_talk::{Answer, Found, Question, Refusal, Text, MAX_ANSWER_BYTES, MOST_REQUESTS};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn project(files: &[(&str, &str)]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in files {
        write(folder.path(), path, text);
    }
    folder
}

fn write(folder: &Path, path: &str, text: &str) {
    let path = folder.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn list(folder: &Path) -> Found {
    let folder = folder.to_str().unwrap().to_owned();
    let answer = answer(&Question::List { folder });
    assert!(serde_json::to_vec(&answer).unwrap().len() <= MAX_ANSWER_BYTES);
    match answer {
        Answer::Found { found } => found,
        other => panic!("{other:?}"),
    }
}

fn get(folder: &Path, id: &str) -> Result<(Text, String), Refusal> {
    let folder = folder.to_str().unwrap().to_owned();
    match answer(&Question::Get {
        folder,
        id: id.into(),
    }) {
        Answer::Text { text, mark } => Ok((text, mark)),
        Answer::Refused { refusal } => Err(refusal),
        other @ Answer::Found { .. } => panic!("{other:?}"),
    }
}

fn addresses(folder: &Path) -> Vec<String> {
    let found = list(folder);
    found.requests.into_iter().map(|one| one.address).collect()
}

#[test]
fn spec_apitest_002_files_in_folders() {
    let folder = project(&[
        ("z.http", "GET /1\n###\nGET /2"),
        ("b/c/d/e/deep.rest", "GET /4"),
        ("b/c/d/e/f/deeper.http", "GET /no"),
        ("a/x.http", "@at = 3\nGET /{{at}}"),
        ("a/x.txt", "GET /no"),
        ("node_modules/p/x.http", "GET /no"),
        (".git/x.http", "GET /no"),
        ("kept/auth/secrets.sqlite3", ""),
        ("kept/conversations/x.http", "GET /no"),
        ("kept/x.http", "GET /no"),
    ]);
    assert_eq!(addresses(folder.path()), ["/1", "/2", "/3", "/4"]);
    let found = list(folder.path());
    assert!(!found.has_more);
    assert_eq!(found.requests[2].file, "a/x.http");
    for one in found.requests {
        let (text, mark) = get(folder.path(), &one.id).unwrap();
        assert_eq!((text.address, mark), (one.address, one.mark));
    }
}

#[test]
fn spec_apitest_002_bad_files_left_out() {
    let folder = project(&[("ok.http", "GET /ok"), ("folder.http/a.txt", "")]);
    fs::write(folder.path().join("a.http"), [0xff, 0xfe, 0]).unwrap();
    let large = format!("GET /large\n\n{}", "x".repeat(1024 * 1024));
    write(folder.path(), "large.http", &large);
    assert_eq!(addresses(folder.path()), ["/ok"]);
}

#[cfg(unix)]
#[test]
fn spec_apitest_002_link_left_out() {
    let outside = project(&[("x.http", "GET /outside")]);
    let folder = project(&[("ok.http", "GET /ok")]);
    for (to, name) in [("x.http", "link.http"), ("", "folder")] {
        std::os::unix::fs::symlink(outside.path().join(to), folder.path().join(name)).unwrap();
    }
    assert_eq!(addresses(folder.path()), ["/ok"]);
}

#[test]
fn spec_apitest_002_too_many_requests() {
    let many: String = (0..=MOST_REQUESTS)
        .map(|at| format!("GET /{at}\n###\n"))
        .collect();
    let folder = project(&[("a.http", &many)]);
    let found = list(folder.path());
    assert!(found.has_more && found.requests.len() > 100);
    let last = found.requests.last().unwrap();
    assert_eq!(
        get(folder.path(), &last.id).unwrap().0.address,
        last.address
    );
    let wide = format!("### {}\nGET /{}\n", "\u{1}".repeat(300), "\"".repeat(300));
    let folder = project(&[("a.http", &wide.repeat(200))]);
    let found = list(folder.path());
    assert!(found.has_more && !found.requests.is_empty());
    assert_eq!(found.requests[0].address.chars().count(), 200);
}

#[test]
fn spec_apitest_002_large_request() {
    let body = "\n".repeat(30_000);
    let text = format!("GET /small\n###\nPOST /large\n\na{body}b\n###\nGET /after");
    let folder = project(&[("a.http", &text)]);
    let found = list(folder.path());
    let addresses: Vec<_> = found.requests.iter().map(|one| &one.address).collect();
    assert_eq!(addresses, ["/small", "/large", "/after"]);
    assert_eq!(
        get(folder.path(), &found.requests[1].id),
        Err(Refusal::TooLarge)
    );
}

#[test]
fn spec_apitest_002_too_many_names() {
    let folder = project(&[("0.http", "GET /ok")]);
    fs::create_dir(folder.path().join("many")).unwrap();
    for at in 0..20_001 {
        fs::File::create(folder.path().join(format!("many/{at}"))).unwrap();
    }
    let found = list(folder.path());
    assert!(found.has_more);
    assert_eq!(found.requests.len(), 1);
}

#[test]
fn spec_apitest_002_one_of_the_same_name() {
    let one = "### a\nGET /1\n";
    let folder = project(&[("a.http", &format!("{one}### b\nGET /b"))]);
    let first = list(folder.path());
    let ids = |found: &Found| -> Vec<String> {
        found.requests.iter().map(|one| one.id.clone()).collect()
    };
    write(
        folder.path(),
        "a.http",
        &format!("### new\nGET /new\n### b\nGET /changed\n{one}"),
    );
    let moved = list(folder.path());
    assert_eq!(ids(&moved)[2], ids(&first)[0]);
    assert_eq!(ids(&moved)[1], ids(&first)[1]);
    assert_ne!(moved.requests[1].mark, first.requests[1].mark);
    assert_eq!(moved.requests[2].mark, first.requests[0].mark);
    write(
        folder.path(),
        "a.http",
        &format!("### a\nGET /2\n{one}### b\nGET /b"),
    );
    let doubled = list(folder.path());
    let known = ids(&first);
    assert!(ids(&doubled)[..2].iter().all(|id| !known.contains(id)));
    assert_eq!(get(folder.path(), &known[0]), Err(Refusal::Gone));
    let second = get(folder.path(), &ids(&doubled)[1]).unwrap().0;
    assert_eq!(second.address, "/1");
}

#[test]
fn spec_apitest_002_one_of_the_same_name_that_moves() {
    let (one, other) = ("### a\nGET /1\n", "### a\nGET /2\n");
    let folder = project(&[("a.http", &format!("{one}{other}"))]);
    let first = list(folder.path()).requests;
    write(folder.path(), "a.http", &format!("{other}{one}"));
    let moved = list(folder.path()).requests;
    assert_eq!(moved[0], first[1]);
    assert_eq!(moved[1], first[0]);
    write(folder.path(), "a.http", &format!("{one}{one}"));
    let same = list(folder.path()).requests;
    assert_ne!(same[0].id, same[1].id);
}

#[test]
fn spec_apitest_002_long_names_in_a_hostile_file() {
    let name = "n".repeat(4000);
    let many = format!("{{{{{name}}}}}").repeat(100);
    let asks = format!("###\nGET /{}\n", "{{a}}".repeat(300)).repeat(400);
    let hostile = format!("@{name} =\n@a = {many}\n{asks}");
    let folder = project(&[("z.http", &hostile), ("good.http", "GET /good")]);
    let started = std::time::Instant::now();
    let found = list(folder.path());
    assert!(started.elapsed().as_secs() < 3);
    assert_eq!(found.requests[0].address, "/good");
    assert!(found.requests.len() > 100);
}

#[test]
#[cfg(not(target_os = "macos"))]
fn spec_apitest_002_a_path_too_long_is_told() {
    let deep = vec!["d".repeat(250); 4].join("/");
    let folder = project(&[("a.http", "GET /a")]);
    let at = folder.path().join(&deep);
    fs::create_dir_all(&at).unwrap();
    fs::write(at.join(format!("{}.http", "f".repeat(100))), "GET /b").unwrap();
    let found = list(folder.path());
    assert_eq!(found.requests.len(), 1);
    assert!(found.has_more);
}

#[test]
fn spec_apitest_002_gone() {
    let folder = project(&[("a.http", "GET /1")]);
    let id = list(folder.path()).requests[0].id.clone();
    fs::remove_file(folder.path().join("a.http")).unwrap();
    assert_eq!(get(folder.path(), &id), Err(Refusal::Gone));
    let folder = folder.path().join("nowhere");
    assert_eq!(list(&folder).requests, []);
}
