#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

use std::os::unix::fs::MetadataExt;

use nessa_sandbox::infrastructure::runner_cli::{
    digest_line, hex, tree_digest, ArchiveLine, Archived, EntryKind, TreeEntry, ARCHIVE, DIGEST,
    EXIT_RESTORE_FAILED, EXIT_TOO_LARGE, RESTORED, RESTORE_SHA256, RESTORE_URL,
};
use sha2::{Digest, Sha256};

type Tree = BTreeMap<String, Vec<u8>>;

fn walk(base: &Path, folder: &Path, tree: &mut Tree) -> std::io::Result<()> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Ok(());
    };
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            walk(base, &path, tree)?;
        } else {
            let name = path
                .strip_prefix(base)
                .map_err(std::io::Error::other)?
                .to_string_lossy()
                .into_owned();
            tree.insert(name, std::fs::read(&path)?);
        }
    }
    Ok(())
}

fn tree(root: &Path) -> std::io::Result<Tree> {
    let mut tree = Tree::new();
    for part in ["workspace", "native"] {
        walk(root, &root.join(part), &mut tree)?;
    }
    Ok(tree)
}

fn entries(folder: &Path, name: &[u8], out: &mut Vec<TreeEntry>) -> std::io::Result<()> {
    let metadata = match std::fs::symlink_metadata(folder) {
        Ok(metadata) if metadata.is_dir() => metadata,
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    out.push(TreeEntry {
        path: name.to_vec(),
        kind: EntryKind::Directory,
        mode: metadata.mode(),
        content: None,
    });
    for child in std::fs::read_dir(folder)? {
        let child = child?;
        let child_name = [name, b"/", child.file_name().as_encoded_bytes()].concat();
        let metadata = std::fs::symlink_metadata(child.path())?;
        if metadata.is_dir() {
            entries(&child.path(), &child_name, out)?;
        } else if metadata.file_type().is_symlink() {
            let target = std::fs::read_link(child.path())?;
            out.push(TreeEntry {
                path: child_name,
                kind: EntryKind::Symlink,
                mode: metadata.mode(),
                content: Some(Sha256::digest(target.as_os_str().as_encoded_bytes()).into()),
            });
        } else if metadata.is_file() {
            out.push(TreeEntry {
                path: child_name,
                kind: EntryKind::File,
                mode: metadata.mode(),
                content: Some(Sha256::digest(std::fs::read(child.path())?).into()),
            });
        }
    }
    Ok(())
}

fn live_digest(root: &Path) -> std::io::Result<[u8; 32]> {
    let mut out = Vec::new();
    for part in ["workspace", "native"] {
        entries(&root.join(part), part.as_bytes(), &mut out)?;
    }
    Ok(tree_digest(out))
}

fn unpack(root: &Path, archive: &[u8]) -> std::io::Result<()> {
    let tree: Tree = serde_json::from_slice(archive).map_err(std::io::Error::other)?;
    for (path, bytes) in tree {
        let target = root.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(target, bytes)?;
    }
    Ok(())
}

struct Arguments {
    command: String,
    root: PathBuf,
    max_bytes: u64,
    out: Option<PathBuf>,
}

fn arguments() -> Arguments {
    let mut parsed = Arguments {
        command: "serve".to_owned(),
        root: PathBuf::from("/"),
        max_bytes: u64::MAX,
        out: None,
    };
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--root" => parsed.root = words.next().unwrap_or_default().into(),
            "--max-bytes" => {
                parsed.max_bytes = words.next().and_then(|n| n.parse().ok()).unwrap_or(0)
            }
            "--out" => parsed.out = words.next().map(PathBuf::from),
            "--upload" => {
                parsed.out = words
                    .next()
                    .and_then(|url| url.strip_prefix("file://").map(PathBuf::from))
            }
            other => parsed.command = other.to_owned(),
        }
    }
    parsed
}

fn main() -> ExitCode {
    let arguments = arguments();
    match arguments.command.as_str() {
        DIGEST => match live_digest(&arguments.root) {
            Ok(tree) => {
                println!("{}", digest_line(&tree));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("digest: {error}");
                ExitCode::from(1)
            }
        },
        ARCHIVE => {
            let (Ok(tree), Ok(digest)) = (tree(&arguments.root), live_digest(&arguments.root))
            else {
                return ExitCode::from(1);
            };
            let bytes = serde_json::to_vec(&tree).unwrap_or_default();
            if bytes.len() as u64 > arguments.max_bytes {
                let line = ArchiveLine::TooLarge {
                    max_bytes: arguments.max_bytes,
                };
                println!("{}", line.line());
                return ExitCode::from(EXIT_TOO_LARGE);
            }
            let Some(out) = arguments.out else {
                eprintln!("archive: no --out or file:// --upload");
                return ExitCode::from(1);
            };
            if let Err(error) = std::fs::write(&out, &bytes) {
                eprintln!("archive: {error}");
                return ExitCode::from(1);
            }
            let archived = Archived {
                bytes: bytes.len() as u64,
                sha256: Sha256::digest(&bytes).into(),
                tree: digest,
            };
            println!("{}", ArchiveLine::Archived(archived).line());
            ExitCode::SUCCESS
        }
        _ => {
            let restored = arguments.root.join(RESTORED.trim_start_matches('/'));
            let expected = std::env::var(RESTORE_SHA256).unwrap_or_default();
            let pending = std::fs::read_to_string(&restored).ok().as_deref() != Some(&expected);
            if let (Ok(url), true) = (std::env::var(RESTORE_URL), pending) {
                let archive = url
                    .strip_prefix("file://")
                    .and_then(|path| std::fs::read(path).ok());
                match archive {
                    Some(archive) if hex(&Sha256::digest(&archive)) == expected => {
                        if unpack(&arguments.root, &archive).is_err() {
                            return ExitCode::from(EXIT_RESTORE_FAILED);
                        }
                    }
                    _ => return ExitCode::from(EXIT_RESTORE_FAILED),
                }
                let marked = restored
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(&restored, &expected));
                if marked.is_err() {
                    return ExitCode::from(EXIT_RESTORE_FAILED);
                }
            }
            if std::fs::create_dir_all(&arguments.root)
                .and_then(|()| std::fs::write(arguments.root.join("ready"), b""))
                .is_err()
            {
                return ExitCode::from(1);
            }
            loop {
                nessa_timer::clock::os::sleep(Duration::from_secs(3600));
            }
        }
    }
}
