//! The provider against the contract's own conformance kit
//! (scripts/providers/mcp-conformance.mjs), over stdio, as the gateway runs it.
//!
//! The kit starts a command; this test binary is that command when given
//! `serve`: a synthetic GitHub in the same process, and the provider wired to
//! it exactly as `nessa issue-provider github` wires the real one, except that
//! the sign-in is held in memory instead of the OS credential store. Without
//! `serve` it runs the kit against itself. With no Node or no installed `ajv`
//! (a Rust-only checkout) it says so and passes; CI runs it after `pnpm install`.
mod support;

use nessa_gateway::github::domain::{AccessToken, GithubAccount, GithubSignIn};
use nessa_gateway::github::infrastructure::{GithubApp, GithubHttps};
use nessa_github_provider::application::provider::GithubProvider;
use nessa_github_provider::application::sign_in::{SignInStore, StoreFailed};
use nessa_github_provider::infrastructure::contract::Contract;
use nessa_github_provider::infrastructure::github::GraphGithub;
use nessa_github_provider::infrastructure::intent_files::IntentFiles;
use nessa_github_provider::infrastructure::mcp;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Arc, Mutex};
use support::fake_github::{self, World, TOKEN};

struct Held(GithubSignIn);

impl SignInStore for Held {
    fn load(&self) -> Result<Option<GithubSignIn>, StoreFailed> {
        Ok(Some(self.0.clone()))
    }
    fn save(&self, _: &GithubSignIn) -> Result<(), StoreFailed> {
        Err(StoreFailed)
    }
    fn delete(&self) -> Result<(), StoreFailed> {
        Err(StoreFailed)
    }
}

/// More issues than one page, comments and reactions, and an issue moved in
/// from the other repository so the scope sees a transfer.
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
        let sign_in = Held(GithubSignIn {
            account: GithubAccount {
                id: 7,
                login: "octo".into(),
            },
            token: AccessToken::new(TOKEN.into()).unwrap(),
            refresh_token: None,
        });
        let provider = GithubProvider::new(
            Arc::new(GraphGithub::new(api, Arc::new(sign_in))),
            Arc::new(IntentFiles::new(data.path().to_path_buf()).unwrap()),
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
    // `cargo test` passes libtest's flags; only a filter that rules this
    // check out stops it.
    let root = repository();
    if !root.join("node_modules/ajv").is_dir()
        || Command::new("node").arg("--version").output().is_err()
    {
        println!("conformance: skipped, Node or the repository's node_modules is missing");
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
