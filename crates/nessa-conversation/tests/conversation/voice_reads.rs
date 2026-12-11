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
    assert!(!found.more);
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
    assert!(!found.more);
    let none = search(&LocalDirectoryFiles, &root, "nowhere");
    assert!(none
        .text
        .ends_with("(Only part of the folder was searched.)"));
    assert!(!none.more);
}
