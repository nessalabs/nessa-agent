mod support;

use nessa_github::application::GithubApp;
use nessa_github_https::GithubHttps;
use nessa_github_provider::application::provider::GithubProvider;
use nessa_github_provider::infrastructure::contract::Contract;
use nessa_github_provider::infrastructure::github::GraphGithub;
use nessa_github_provider::infrastructure::intent_files::IntentFiles;
use nessa_github_provider::infrastructure::lineage_files::LineageFiles;
use nessa_github_provider::infrastructure::mcp;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Arc, Mutex};
use support::fake_github::{self, World, TOKEN};
use support::sign_ins::{account, SignIns};

fn seeded() -> World {
    let mut world = World::new();
    world.add_repo(101, "acme/api");
    world.add_repo(202, "acme/web");
    for n in 0..23 {
        let issue = world.add_issue(101, &format!("Issue {n}"));
        if n % 4 == 0 {
            world.add_comment(&issue, "A comment with **markdown**");
        }
    }
    let moved = world.add_issue(202, "Moved in");
    world.transfer(&moved, 101);
    world
}

fn serve() -> ExitCode {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let app = fake_github::start(Arc::new(Mutex::new(seeded()))).await;
        let data = tempfile::tempdir().unwrap();
        let api = Arc::new(GithubHttps::new(GithubApp::parse(app.as_bytes()).unwrap()).unwrap());
        let sign_in = SignIns::signed_in_as(&account(7, TOKEN, None));
        let provider = GithubProvider::new(
            Arc::new(GraphGithub::new(api, sign_in)),
            Arc::new(IntentFiles::new(data.path().to_path_buf()).unwrap()),
            Arc::new(LineageFiles::new(data.path()).unwrap()),
        );
        let contract = Contract::load().unwrap();
        mcp::serve(
            &provider,
            &contract,
            tokio::io::BufReader::new(tokio::io::stdin()),
            tokio::io::stdout(),
        )
        .await;
    });
    ExitCode::SUCCESS
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("serve") {
        return serve();
    }
    let root = repository();
    if !root.join("node_modules/ajv").is_dir()
        || Command::new("node").arg("--version").output().is_err()
    {
        println!("conformance: skipped, Node or the repository's node_modules is missing");
        if std::env::var_os("NESSA_REQUIRE_CONFORMANCE").is_some() {
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    let me = std::env::current_exe().unwrap();
    let output = Command::new("node")
        .current_dir(&root)
        .arg("scripts/providers/mcp-conformance.mjs")
        .args(["--scope", "repository-101", "--"])
        .arg(&me)
        .arg("serve")
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    println!("conformance: {report}");
    if output.status.success() {
        ExitCode::SUCCESS
    } else {
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        ExitCode::FAILURE
    }
}
