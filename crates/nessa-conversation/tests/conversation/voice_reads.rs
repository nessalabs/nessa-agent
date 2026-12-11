use super::*;
use crate::application::DirectoryFiles;
use crate::infrastructure::LocalDirectoryFiles;

fn folder() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    std::fs::create_dir_all(base.join("billing")).unwrap();
    std::fs::create_dir_all(base.join(".git")).unwrap();
    std::fs::write(
        base.join("billing/webhook.rs"),
        "fn handle() {\n    retry_three_times();\n}\n",
    )
    .unwrap();
    std::fs::write(base.join(".env"), "STRIPE_KEY=sk_live_1").unwrap();
    std::fs::write(base.join(".git/config"), "retry_three_times").unwrap();
    std::fs::write(base.join("logo.png"), [0x89, b'P', b'N', b'G', 0, 0, 1]).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", base.join("outside")).unwrap();
    let root = LocalDirectoryFiles.folder(base.to_str().unwrap()).unwrap();
    (dir, root)
}

#[test]
fn dvoice_002_a_listing_leaves_out_hidden_and_secret_entries() {
    let (_dir, root) = folder();
    let listed = list(&LocalDirectoryFiles, &root, "");
    assert!(
        listed.text.contains("billing/") && listed.text.contains("logo.png"),
        "{listed:?}"
    );
    assert!(
        !listed.text.contains(".env") && !listed.text.contains(".git"),
        "{listed:?}"
    );
}

#[test]
fn dvoice_002_a_read_refuses_secrets_binaries_links_and_the_outside() {
    let (_dir, root) = folder();
    let files = LocalDirectoryFiles;
    let read = |path: &str| read_file(&files, &root, path, 0).text;
    assert!(read("billing/webhook.rs").contains("retry_three_times"));
    assert_eq!(
        read(".env"),
        "That file may hold secrets, so it is not read on a call."
    );
    assert_eq!(
        read(".git/config"),
        "That file may hold secrets, so it is not read on a call."
    );
    assert_eq!(read("logo.png"), "That is not a text file.");
    assert_eq!(read("../x"), "That path is outside this chat's folder.");
    assert_eq!(
        read("/etc/hostname"),
        "That path is outside this chat's folder."
    );
    assert!(
        read("outside").starts_with("That "),
        "a link is never followed"
    );
    assert_eq!(read(""), "Name a file to read.");
}

#[test]
fn dvoice_002_a_search_finds_lines_and_never_looks_in_secrets() {
    let (_dir, root) = folder();
    let found = search(&LocalDirectoryFiles, &root, "RETRY_three");
    assert_eq!(found.text, "billing/webhook.rs:2: retry_three_times();");
    assert_eq!(found.next, None);
    assert_eq!(
        search(&LocalDirectoryFiles, &root, "  ").text,
        "Say the words to look for."
    );
    assert!(search(&LocalDirectoryFiles, &root, "sk_live")
        .text
        .starts_with("No line"));
}

#[test]
fn dvoice_002_one_crowded_folder_does_not_end_the_search() {
    let (dir, root) = folder();
    let crowded = std::fs::canonicalize(dir.path()).unwrap().join("assets");
    std::fs::create_dir_all(&crowded).unwrap();
    for n in 0..=MAX_LISTED * 5 {
        std::fs::write(crowded.join(format!("{n:04}.txt")), "x").unwrap();
    }
    let found = search(&LocalDirectoryFiles, &root, "retry_three");
    assert_eq!(
        found.text,
        "billing/webhook.rs:2: retry_three_times();\n(Only part of the folder was searched.)"
    );
    assert_eq!(found.next, None);
    let none = search(&LocalDirectoryFiles, &root, "nowhere");
    assert!(none
        .text
        .ends_with("(Only part of the folder was searched.)"));
    assert_eq!(none.next, None);
}

#[test]
fn dvoice_002_a_refusal_carries_its_code_for_the_record() {
    let (_dir, root) = folder();
    let files = LocalDirectoryFiles;
    let code = |path: &str| read_file(&files, &root, path, 0).refused;
    assert_eq!(code(".env"), Some("secret_path"));
    assert_eq!(code("../x"), Some("outside_folder"));
    assert_eq!(code("logo.png"), Some("not_text"));
    assert_eq!(code("missing.rs"), Some("missing"));
    assert_eq!(code(""), Some("no_path"));
    assert_eq!(code("billing/webhook.rs"), None);
    assert_eq!(list(&files, &root, ".git").refused, Some("secret_path"));
    assert_eq!(search(&files, &root, " ").refused, Some("no_query"));
    assert_eq!(search(&files, &root, "nowhere").refused, None);
}

#[test]
fn dvoice_002_a_folder_of_only_hidden_entries_says_so() {
    let (dir, root) = folder();
    let hidden = std::fs::canonicalize(dir.path()).unwrap().join("conf");
    std::fs::create_dir_all(&hidden).unwrap();
    std::fs::write(hidden.join(".npmrc"), "token").unwrap();
    assert_eq!(
        list(&LocalDirectoryFiles, &root, "conf").text,
        "Nothing in this folder can be read on a call."
    );
}

#[test]
fn dvoice_002_a_long_file_is_read_on_from_the_offset_it_names() {
    let (dir, root) = folder();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let body: String = (0..4000).map(|n| format!("line {n}\n")).collect();
    std::fs::write(base.join("long.txt"), &body).unwrap();
    let mut read = String::new();
    let mut offset = 0;
    loop {
        let page = read_file(&LocalDirectoryFiles, &root, "long.txt", offset);
        read.push_str(&page.text);
        match page.next {
            Some(next) => offset = next as usize,
            None => break,
        }
    }
    assert_eq!(read, body);
}

#[test]
fn dvoice_002_a_search_answer_cut_for_size_says_so() {
    let (dir, root) = folder();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let line = format!("needle {}\n", "x".repeat(600));
    std::fs::write(base.join("wide.txt"), line.repeat(40)).unwrap();
    let found = search(&LocalDirectoryFiles, &root, "needle");
    assert!(found.text.len() <= MAX_ANSWER_BYTES);
    assert!(found
        .text
        .ends_with("(More lines match than fit: use more words to narrow it.)"));
}
