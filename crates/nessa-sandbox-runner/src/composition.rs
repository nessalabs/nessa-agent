use serde_json::json;

use crate::{
    cli::{ArchiveTarget, EXIT_TOO_LARGE},
    domain::paths::RunnerPaths,
    infrastructure::{
        archive::{live_tree_digest, write_archive, ArchiveError},
        transfer,
    },
};

pub fn digest(paths: &RunnerPaths) -> i32 {
    match live_tree_digest(paths) {
        Ok(tree) => {
            println!("{}", json!({ "tree": hex::encode(tree) }));
            0
        }
        Err(error) => {
            eprintln!("nessa-sandbox-runner digest: {error}");
            1
        }
    }
}

pub async fn archive(paths: &RunnerPaths, max_bytes: u64, target: &ArchiveTarget) -> i32 {
    let staging = paths.at("/var/lib/nessa-runner/snapshot.tar.zst");
    if let Some(parent) = staging.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!("nessa-sandbox-runner archive: {error}");
            return 1;
        }
    }
    let written = match write_archive(paths, &staging, max_bytes) {
        Ok(written) => written,
        Err(ArchiveError::TooLarge { max_bytes }) => {
            println!("{}", json!({ "tooLarge": true, "maxBytes": max_bytes }));
            return EXIT_TOO_LARGE;
        }
        Err(error) => {
            eprintln!("nessa-sandbox-runner archive: {error}");
            return 1;
        }
    };
    let delivered = match target {
        ArchiveTarget::Upload(url) => transfer::upload(&written.path, url).await,
        ArchiveTarget::File(file) => tokio::fs::rename(&written.path, file)
            .await
            .or_else(|_| std::fs::copy(&written.path, file).map(|_| ()))
            .map_err(transfer::TransferError::Io),
    };
    let _ = std::fs::remove_file(&written.path);
    match delivered {
        Ok(()) => {
            println!(
                "{}",
                json!({
                    "bytes": written.bytes,
                    "sha256": hex::encode(written.sha256),
                    "tree": hex::encode(written.tree),
                })
            );
            0
        }
        Err(error) => {
            eprintln!("nessa-sandbox-runner archive: {error}");
            1
        }
    }
}

pub async fn run(_paths: RunnerPaths) -> i32 {
    eprintln!("nessa-sandbox-runner: the runner service is not built yet");
    1
}
