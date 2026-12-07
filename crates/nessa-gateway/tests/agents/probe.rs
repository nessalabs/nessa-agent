//! What this machine answers, and what it admits it cannot answer.
//!
//! Every input is given to the probe as data, so none of these tests reads the
//! developer's own home directory, credentials, or keychain. The keychain is
//! only ever reached when the environment and the file have both said no, and
//! no test here drives it there, because its answer belongs to the host.
//!
//! What makes a credentials file a sign-in is shared and tested in
//! `credentials.rs`; where each agent keeps one is tested beside that agent.
//! These tests are about the order the sources are asked in and what an
//! unanswered source does to the whole answer.

use super::*;
use crate::agents::application::{AgentCredential, AgentCredentialFailure, AgentCredentialKind};
#[cfg(unix)]
use crate::agents::infrastructure::launched_provider::credential_environment;
use crate::agents::infrastructure::vendors::{claude::probe as claude, codex, VendorStore};
use std::collections::BTreeMap;
#[cfg(unix)]
use std::ffi::{OsStr, OsString};
use std::path::Path;
#[cfg(unix)]
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::TempDir;

struct Credentials(Result<Option<(AgentId, String)>, AgentCredentialFailure>);

impl AgentCredentialSource for Credentials {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        let Some((expected, secret)) = self.0.as_ref().map_err(|failure| *failure)? else {
            return Ok(None);
        };
        if *expected != agent {
            return Ok(None);
        }
        AgentCredential::new(AgentCredentialKind::ApiKey, secret.as_bytes().to_vec())
            .map(Some)
            .map_err(|_| AgentCredentialFailure::Invalid)
    }
}

fn no_credentials() -> Arc<dyn AgentCredentialSource> {
    Arc::new(Credentials(Ok(None)))
}

/// A probe told exactly what composition resolved and nothing more.
///
/// Built for one agent at a time: the probe answers per agent, and a test that
/// filled in both would not say which agent's sources produced the answer.
fn agent_probe(
    agent: AgentId,
    launch_files: Option<AgentLaunchFiles>,
    credentials: Option<&Path>,
    credential: Option<&str>,
    vendor_store: Option<VendorStore>,
) -> LocalAgentProbe {
    LocalAgentProbe {
        launch_files: launch_files
            .into_iter()
            .map(|files| (agent, files))
            .collect(),
        credentials: Arc::new(Credentials(Ok(
            credential.map(|secret| (agent, secret.to_owned()))
        ))),
        sign_in: HashMap::from([(
            agent,
            SignIn {
                credentials: CredentialsFile::found(credentials.map(Path::to_path_buf)),
                vendor_store,
                vendor_version: None,
            },
        )]),
    }
}

/// The Claude probe, which is the one with three sources to fall through.
fn probe(
    launch_files: Option<AgentLaunchFiles>,
    config: Option<&Path>,
    credential: Option<&str>,
) -> LocalAgentProbe {
    agent_probe(
        AgentId::CLAUDE,
        launch_files,
        config
            .map(|config| config.join(".credentials.json"))
            .as_deref(),
        credential,
        Some(|_| claude::keychain_sign_in()),
    )
}

/// A vendor store that answers `Ok(true)`, standing in for a sign-in kept where
/// only the agent itself can read it. The real stores are the host's to answer
/// and are never driven here.
fn signed_in(_: Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure> {
    Ok(true)
}

/// What composition would resolve for a harness rooted at `root`: an
/// interpreter and the script handed to it, whether or not anything has been
/// written there yet.
fn launch_files(root: &Path) -> Option<AgentLaunchFiles> {
    Some(AgentLaunchFiles {
        command: root.join("node"),
        paths: vec![root.join("acp-entry.js")],
        environment: BTreeMap::new(),
    })
}

/// Put both files in place, as installing the agent would.
fn install(root: &Path) {
    std::fs::write(root.join("node"), b"#!/bin/sh\n").unwrap();
    std::fs::write(root.join("acp-entry.js"), b"// entry\n").unwrap();
}

#[test]
fn a_machine_with_no_agent_configured_at_all_is_asked_nothing_about_the_machine() {
    // Whether this server is configured for an agent is its own question, and
    // it is the one that gets asked. Answering "not installed" from here would
    // be this adapter deciding what the domain decides — and deciding it wrong,
    // since the agent may be sitting on the machine already.
    assert!(!probe(None, None, None).configured(AgentId::CLAUDE));
    assert_eq!(
        probe(None, None, None).installed(AgentId::CLAUDE),
        Err(ProbeFailure::NothingToAsk)
    );
}

#[test]
fn a_configured_agent_is_installed_wherever_this_executable_happens_to_live() {
    // The old probe answered this by looking for a `claude-acp` directory beside
    // the running binary. That binary is the test runner, which has no such
    // sibling, and a plain server deployment has no such sibling either — yet
    // both can have a perfectly good agent configured. What composition
    // resolved is the answer; where this process happens to live is not.
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|executable| executable.parent().map(|parent| parent.join("claude-acp")));
    assert!(
        sibling.is_some_and(|path| !path.is_dir()),
        "this test only means something where the old heuristic would have said no"
    );
    let root = TempDir::new().unwrap();
    install(root.path());
    assert_eq!(
        probe(launch_files(root.path()), None, None).installed(AgentId::CLAUDE),
        Ok(true)
    );
}

#[test]
fn a_configured_agent_missing_its_files_is_not_installed() {
    let root = TempDir::new().unwrap();
    assert_eq!(
        probe(launch_files(root.path()), None, None).installed(AgentId::CLAUDE),
        Ok(false)
    );
    // Half an install is not an install: the launcher needs both files.
    std::fs::write(root.path().join("node"), b"#!/bin/sh\n").unwrap();
    assert_eq!(
        probe(launch_files(root.path()), None, None).installed(AgentId::CLAUDE),
        Ok(false)
    );
}

#[test]
fn an_agent_that_is_one_binary_is_installed_once_that_binary_is_there() {
    // Not every agent is a script handed to an interpreter. One that speaks the
    // protocol itself is launched as its own executable with a word of its own
    // vocabulary after it — `acp`, here — and that word names nothing on this
    // machine. Looking for it as a file would report every such agent missing.
    let root = TempDir::new().unwrap();
    let files = || {
        Some(AgentLaunchFiles {
            command: root.path().join("opencode"),
            paths: vec![],
            environment: BTreeMap::new(),
        })
    };
    assert_eq!(
        probe(files(), None, None).installed(AgentId::CLAUDE),
        Ok(false)
    );
    std::fs::write(root.path().join("opencode"), b"#!/bin/sh\n").unwrap();
    assert_eq!(
        probe(files(), None, None).installed(AgentId::CLAUDE),
        Ok(true)
    );
}

#[test]
fn installing_the_agent_while_the_server_runs_changes_the_answer() {
    // The regression this file exists for. Setup's "check again" is for the
    // user who was not ready when it opened, and installing the agent is the
    // most obvious way to become ready. One probe, built before the files
    // existed, asked twice — the second answer must reflect the machine as it
    // is now, not as it was when this process started.
    let root = TempDir::new().unwrap();
    let probe = probe(launch_files(root.path()), None, None);
    assert_eq!(probe.installed(AgentId::CLAUDE), Ok(false));
    install(root.path());
    assert_eq!(probe.installed(AgentId::CLAUDE), Ok(true));
}

#[test]
fn a_directory_where_a_file_belongs_is_not_an_installed_agent() {
    let root = TempDir::new().unwrap();
    install(root.path());
    std::fs::remove_file(root.path().join("node")).unwrap();
    std::fs::create_dir(root.path().join("node")).unwrap();
    assert_eq!(
        probe(launch_files(root.path()), None, None).installed(AgentId::CLAUDE),
        Ok(false)
    );
}

/// Making a path unreadable needs Unix permissions, and root ignores them.
#[cfg(unix)]
mod when_the_path_cannot_be_read {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn an_unreadable_path_leaves_the_answer_undetermined_rather_than_no() {
        // "I am not allowed to look" is not "the agent is not installed".
        // Reported as a failure so setup does not offer an install to a user
        // who already has one.
        let root = TempDir::new().unwrap();
        let sealed = root.path().join("sealed");
        std::fs::create_dir(&sealed).unwrap();
        install(&sealed);
        std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Root is refused nothing, so on such a host there is no failure to see.
        let enforced = std::fs::read_dir(&sealed).is_err();
        let answer = probe(launch_files(&sealed), None, None).installed(AgentId::CLAUDE);
        // Restore before asserting so the temporary directory can be removed.
        std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o700)).unwrap();
        if enforced {
            assert_eq!(answer, Err(ProbeFailure::Unanswered));
        }
    }
}

#[test]
fn nowhere_to_look_for_a_credentials_file_is_not_the_same_as_not_finding_one() {
    // No CLAUDE_CONFIG_DIR and no home directory: the question was never asked,
    // and with the keychain the only source left, a host without one has
    // nothing to answer from.
    assert_eq!(
        agent_probe(AgentId::CLAUDE, None, None, None, None).authenticated(AgentId::CLAUDE),
        Err(ProbeFailure::NothingToAsk)
    );
}

#[test]
fn an_agent_this_server_knows_nothing_about_is_a_question_it_cannot_answer() {
    // Not a no: reporting "signed out" for an agent whose sources were never
    // resolved would send someone to sign in to something already signed in.
    let claude_only = agent_probe(AgentId::CLAUDE, None, None, Some("key"), None);
    assert_eq!(
        claude_only.authenticated(AgentId::CODEX),
        Err(ProbeFailure::NothingToAsk)
    );
    // Installation answers the same way, for the same reason: nothing was
    // resolved for this agent, so there is nothing here to have looked at.
    assert_eq!(
        claude_only.installed(AgentId::CODEX),
        Err(ProbeFailure::NothingToAsk)
    );
    assert!(!claude_only.configured(AgentId::CODEX));
}

#[test]
fn a_sign_in_kept_where_only_the_agent_can_read_it_is_still_a_sign_in() {
    // Codex keeps its login wherever `cli_auth_credentials_store` says to, and
    // `keyring` leaves no `auth.json` behind at all. Answering from the file
    // alone reported a valid login as a signed-out machine, and told someone
    // who was already signed in to go and sign in again.
    let config = TempDir::new().unwrap();
    let credentials = config.path().join("auth.json");
    let root = TempDir::new().unwrap();
    assert_eq!(
        agent_probe(
            AgentId::CODEX,
            launch_files(root.path()),
            Some(&credentials),
            None,
            Some(signed_in),
        )
        .authenticated(AgentId::CODEX),
        Ok(true),
        "no file, no environment credential, and a store that says yes"
    );
    // The file still settles it on its own, without the agent being started.
    std::fs::write(&credentials, b"{\"tokens\":{\"id\":\"x\"}}").unwrap();
    assert_eq!(
        agent_probe(AgentId::CODEX, None, Some(&credentials), None, None)
            .authenticated(AgentId::CODEX),
        Ok(true)
    );
}

#[test]
fn an_agent_with_no_launch_configured_has_no_copy_of_itself_to_ask() {
    // The store is asked by starting the agent, so an agent this server has no
    // launch for leaves that question unasked — never answered no, which would
    // be a signed-out machine claimed on the strength of a missing file.
    let config = TempDir::new().unwrap();
    assert_eq!(
        agent_probe(
            AgentId::CODEX,
            None,
            Some(&config.path().join("auth.json")),
            None,
            Some(codex::sign_in),
        )
        .authenticated(AgentId::CODEX),
        Err(ProbeFailure::NothingToAsk)
    );
    // Nothing was started to find that out: the answer comes from there being
    // no launch to start, which is why this test can name the real source.
    assert_eq!(codex::sign_in(None), Err(ProbeFailure::NothingToAsk));
}

#[test]
fn the_probe_this_server_really_builds_asks_codex_about_its_own_store() {
    // Every test above hands the sources in, which says nothing about the ones
    // composition resolves — and Codex reaching a release with no third source
    // is precisely the bug: a login kept in the keyring reported as no login.
    //
    // Nothing is launched and no credential is read to check it. Building the
    // probe resolves paths from this process's environment and stats nothing;
    // the store is then asked about a launch that does not exist, which it
    // answers without starting anything.
    let probe = LocalAgentProbe::from_environment(HashMap::new(), no_credentials());
    let store = probe
        .sign_in
        .get(&AgentId::CODEX)
        .and_then(|sign_in| sign_in.vendor_store)
        .expect("Codex keeps a sign-in its own file cannot account for");
    let root = TempDir::new().unwrap();
    let files = launch_files(root.path()).unwrap();
    assert_eq!(store(Some(&files)), Err(ProbeFailure::NothingToAsk));
}

#[test]
fn an_adapter_that_is_not_there_is_never_read_as_a_signed_out_account() {
    // Codex answers "nothing is signed in" with exit status 1, and its launcher
    // answers "I could not start" with the same one. Running it anyway would
    // turn a missing adapter into an instruction to sign in to an account that
    // was never the problem — so the launch is established first, and a launch
    // that is not there leaves the question unasked.
    let root = TempDir::new().unwrap();
    let files = launch_files(root.path()).unwrap();
    assert_eq!(
        codex::sign_in(Some(&files)),
        Err(ProbeFailure::NothingToAsk)
    );
}

#[test]
fn a_credentials_file_settles_the_question_before_the_keychain_is_asked() {
    let config = TempDir::new().unwrap();
    std::fs::write(
        config.path().join(".credentials.json"),
        b"{\"token\":\"secret\"}",
    )
    .unwrap();
    assert_eq!(
        probe(None, Some(config.path()), None).authenticated(AgentId::CLAUDE),
        Ok(true)
    );
}

#[cfg(unix)]
#[test]
fn readiness_and_launch_agree_on_every_canonical_source_state() {
    for (answer, readiness, launch) in [
        (
            Ok(Some((AgentId::CLAUDE, "present".into()))),
            Ok(true),
            Ok(true),
        ),
        (Ok(None), Ok(true), Ok(false)),
        (
            Err(AgentCredentialFailure::Unavailable),
            Err(ProbeFailure::Unanswered),
            Err(AgentCredentialFailure::Unavailable),
        ),
        (
            Err(AgentCredentialFailure::Invalid),
            Err(ProbeFailure::Unanswered),
            Err(AgentCredentialFailure::Invalid),
        ),
    ] {
        let source = Credentials(answer.clone());
        let probe = LocalAgentProbe {
            launch_files: HashMap::new(),
            credentials: Arc::new(Credentials(answer)),
            sign_in: HashMap::from([(
                AgentId::CLAUDE,
                SignIn {
                    credentials: CredentialsFile::Nowhere,
                    vendor_store: Some(signed_in),
                    vendor_version: None,
                },
            )]),
        };
        assert_eq!(probe.authenticated(AgentId::CLAUDE), readiness);
        assert_eq!(
            credential_environment(AgentId::CLAUDE, BTreeMap::new(), &source)
                .map(|environment| environment.contains_key(OsStr::new("ANTHROPIC_API_KEY"))),
            launch
        );
    }
}

#[cfg(unix)]
#[test]
fn readiness_and_agent_start_read_one_substituted_credential_port() {
    struct Shared {
        reads: AtomicUsize,
        secret: Vec<u8>,
    }

    impl AgentCredentialSource for Shared {
        fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
            assert_eq!(agent, AgentId::CLAUDE);
            self.reads.fetch_add(1, Ordering::SeqCst);
            AgentCredential::new(AgentCredentialKind::ApiKey, self.secret.clone())
                .map(Some)
                .map_err(|_| AgentCredentialFailure::Invalid)
        }
    }

    let source = Arc::new(Shared {
        reads: AtomicUsize::new(0),
        secret: b"saved-key".to_vec(),
    });
    let probe = LocalAgentProbe {
        launch_files: HashMap::new(),
        credentials: source.clone(),
        sign_in: HashMap::from([(
            AgentId::CLAUDE,
            SignIn {
                credentials: CredentialsFile::Nowhere,
                vendor_store: None,
                vendor_version: None,
            },
        )]),
    };

    assert_eq!(probe.authenticated(AgentId::CLAUDE), Ok(true));
    let environment =
        credential_environment(AgentId::CLAUDE, BTreeMap::new(), source.as_ref()).unwrap();
    assert_eq!(
        environment
            .get(OsStr::new("ANTHROPIC_API_KEY"))
            .map(OsString::as_os_str),
        Some(OsStr::new("saved-key"))
    );
    assert!(!environment.contains_key(OsStr::new("CLAUDE_CODE_OAUTH_TOKEN")));
    assert_eq!(source.reads.load(Ordering::SeqCst), 2);
}

#[test]
fn an_api_key_in_the_environment_answers_before_anything_is_looked_at() {
    // A machine account signs in this way; no file and no keychain is consulted.
    assert_eq!(
        probe(None, None, Some("key")).authenticated(AgentId::CLAUDE),
        Ok(true)
    );
}

/// On a host with a keychain the last source is the machine's own, and its
/// answer is not the test's to fix. These two cover the fall-through where it
/// can be run honestly.
#[cfg(not(target_os = "macos"))]
mod without_a_keychain {
    use super::*;

    #[test]
    fn a_host_with_no_keychain_answers_from_the_file_and_the_environment_alone() {
        let config = TempDir::new().unwrap();
        assert_eq!(
            probe(None, Some(config.path()), None).authenticated(AgentId::CLAUDE),
            Ok(false)
        );
    }

    #[test]
    fn with_nowhere_to_look_at_all_the_answer_is_undetermined_rather_than_no() {
        assert_eq!(
            probe(None, None, None).authenticated(AgentId::CLAUDE),
            Err(ProbeFailure::NothingToAsk)
        );
    }
}

#[test]
fn an_agent_composition_resolved_nothing_for_is_one_with_nothing_to_launch() {
    // Kept apart from "its files are missing": one is a fact about this build's
    // configuration and the other about this machine, and only the second is
    // fixed by installing anything.
    let root = TempDir::new().unwrap();
    install(root.path());
    let configured = probe(launch_files(root.path()), None, None);
    assert!(configured.configured(AgentId::CLAUDE));
    assert!(!configured.configured(AgentId::CODEX));
    assert!(!probe(None, None, None).configured(AgentId::CLAUDE));
}

#[test]
fn the_credentials_file_version_moves_when_the_person_signs_in_again() {
    let home = tempfile::TempDir::new().unwrap();
    let file = home.path().join(".credentials.json");
    std::fs::write(&file, b"{\"token\":\"a\"}").unwrap();
    let probe = agent_probe(AgentId::CODEX, None, Some(&file), None, None);
    let before = probe.sign_in_version(AgentId::CODEX).unwrap();
    std::fs::write(&file, b"{\"token\":\"new\"}").unwrap();
    assert_ne!(probe.sign_in_version(AgentId::CODEX).unwrap(), before);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(probe.sign_in_version(AgentId::CODEX), None);
}

#[test]
fn a_credential_nessa_stores_is_versioned_by_its_digest() {
    let first = agent_probe(AgentId::CLAUDE, None, None, Some("one"), None)
        .sign_in_version(AgentId::CLAUDE)
        .unwrap();
    let second = agent_probe(AgentId::CLAUDE, None, None, Some("two"), None)
        .sign_in_version(AgentId::CLAUDE)
        .unwrap();
    assert_ne!(first, second);
    assert!(!format!("{first:?}").contains("one"));
}

#[test]
fn an_agent_without_a_credentials_file_is_answered_by_its_own_store() {
    fn signed_out(_: Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure> {
        Ok(false)
    }
    fn signed_in(_: Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure> {
        Ok(true)
    }
    fn unknown(_: Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure> {
        Err(ProbeFailure::NothingToAsk)
    }
    for (store, answer) in [
        (signed_out as VendorStore, Ok(false)),
        (signed_in as VendorStore, Ok(true)),
        (unknown as VendorStore, Err(ProbeFailure::NothingToAsk)),
    ] {
        let probe = LocalAgentProbe {
            launch_files: HashMap::new(),
            credentials: Arc::new(Credentials(Ok(None))),
            sign_in: HashMap::from([(
                AgentId::ANTIGRAVITY,
                SignIn {
                    credentials: CredentialsFile::NotUsed,
                    vendor_store: Some(store),
                    vendor_version: None,
                },
            )]),
        };
        assert_eq!(probe.authenticated(AgentId::ANTIGRAVITY), answer);
    }
}
