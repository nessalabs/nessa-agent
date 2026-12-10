//! Installed launch resolution over a substitute runtime store.

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

use super::*;
use crate::composition::desktop::bundled_launch;
use nessa_agent_install::application::{
    ManagedExecutableUse, ManagedExecutableUseAdmissionFailure, ManagedExecutableUseFailure,
    ManagedExecutableUseGuard, ManagedLaunchSnapshot, Publication, PublicationLease,
    PublishFailure, RuntimeStore, StoreFailure,
};
use nessa_agent_install::domain::{
    AgentName, ArchiveDigest, HostPlatform, PinnedRelease, ReleasePlatform,
};
use nessa_agent_install::infrastructure::releases_for;
use nessa_https_archives::application::StagedArchive;
use nessa_sdk::application::agent_execution::providers::ExecutableUseAdmissionOwner;

struct Answers {
    installed: Result<Option<PathBuf>, StoreFailure>,
    asked: Mutex<Vec<(String, String)>>,
}

struct FailedAdmission {
    releases: Arc<AtomicUsize>,
    uncertain: bool,
}

impl ManagedExecutableUse for FailedAdmission {
    fn admit(
        &self,
    ) -> Result<Box<dyn ManagedExecutableUseGuard>, ManagedExecutableUseAdmissionFailure> {
        Err(if self.uncertain {
            ManagedExecutableUseAdmissionFailure::with_uncertain_generation(
                ManagedExecutableUseFailure::new("admission durability is uncertain"),
                Box::new(ReleaseOwner(self.releases.clone())),
            )
        } else {
            ManagedExecutableUseAdmissionFailure::with_confirmed_generation(
                ManagedExecutableUseFailure::new("admission durability is uncertain"),
                Box::new(ReleaseOwner(self.releases.clone())),
            )
        })
    }
}

struct ReleaseOwner(Arc<AtomicUsize>);

impl ManagedExecutableUseGuard for ReleaseOwner {
    fn release(&mut self) -> Result<(), ManagedExecutableUseFailure> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

impl Answers {
    fn saying(installed: Result<Option<PathBuf>, StoreFailure>) -> Self {
        Self {
            installed,
            asked: Mutex::new(Vec::new()),
        }
    }
}

impl RuntimeStore for Answers {
    fn installed(
        &self,
        _agent: &AgentName,
        _release: &PinnedRelease,
    ) -> Result<Option<PathBuf>, StoreFailure> {
        self.installed.clone()
    }

    fn managed_launch(
        &self,
        agent: &AgentName,
        release: &PinnedRelease,
    ) -> Result<Option<ManagedLaunchSnapshot>, StoreFailure> {
        self.asked.lock().unwrap().push((
            agent.as_str().to_owned(),
            release.version().as_str().to_owned(),
        ));
        self.installed
            .clone()
            .map(|path| path.map(ManagedLaunchSnapshot::unmanaged))
    }

    fn reclamation_lease(
        &self,
        _agent: &AgentName,
    ) -> Result<Box<dyn PublicationLease>, StoreFailure> {
        unreachable!("launch resolution does not reclaim runtimes")
    }

    fn stage(&self, _agent: &AgentName) -> Result<StagedArchive, StoreFailure> {
        unreachable!("launch resolution does not stage downloads")
    }

    fn digest(&self, _staged: &mut StagedArchive) -> Result<ArchiveDigest, StoreFailure> {
        unreachable!("launch resolution does not hash archives")
    }

    fn publish(
        &self,
        _agent: &AgentName,
        _release: &PinnedRelease,
        _staged: &mut StagedArchive,
    ) -> Result<Publication, PublishFailure> {
        unreachable!("launch resolution does not publish runtimes")
    }

    fn discard(&self, _staged: StagedArchive) {
        unreachable!("launch resolution stages nothing to discard")
    }
}

fn unbundled() -> Option<AgentId> {
    AgentId::ALL
        .iter()
        .copied()
        .find(|agent| bundled_launch(*agent).is_none())
}

fn served() -> Option<(AgentId, HostPlatform)> {
    let agent = unbundled()?;
    let name = AgentName::parse(agent.name()).expect("agent names are valid pin names");
    let release = releases_for(&name)
        .expect("compiled pins parse")
        .into_iter()
        .next()?;
    let host = HostPlatform::new(
        release.platform().clone(),
        release.requirements().libc(),
        release.requirements().avx2(),
    );
    Some((agent, host))
}

#[test]
fn verified_current_pin_is_the_launch() {
    let Some((agent, host)) = served() else {
        return;
    };
    let executable = PathBuf::from("/managed/opencode");
    let store = Answers::saying(Ok(Some(executable.clone())));

    let InstalledLaunch::Ready(launch) = installed_launch(agent, &host, &store).unwrap() else {
        panic!("verified current pin should be ready")
    };
    assert_eq!(launch.executable(), executable);
}

#[test]
fn no_record_is_missing() {
    let Some((agent, host)) = served() else {
        return;
    };
    assert_eq!(
        installed_launch(agent, &host, &Answers::saying(Ok(None))).unwrap(),
        InstalledLaunch::Missing
    );
}

#[test]
fn unsupported_host_is_distinct_and_does_not_query_the_store() {
    let Some((agent, _)) = served() else { return };
    let host = HostPlatform::new(
        ReleasePlatform::new("plan9", "sparc64").unwrap(),
        None,
        false,
    );
    let store = Answers::saying(Ok(Some(PathBuf::from("/wrong-host/opencode"))));

    assert_eq!(
        installed_launch(agent, &host, &store).unwrap(),
        InstalledLaunch::UnsupportedHost
    );
    assert!(store.asked.lock().unwrap().is_empty());
}

#[test]
fn unreadable_record_is_unknown_instead_of_missing() {
    let Some((agent, host)) = served() else {
        return;
    };
    let failure = StoreFailure::Unreadable("permission denied".into());

    assert_eq!(
        installed_launch(agent, &host, &Answers::saying(Err(failure.clone()))).unwrap(),
        InstalledLaunch::Unknown(failure)
    );
}

#[test]
fn the_store_is_asked_about_the_current_preferred_release() {
    let Some((agent, host)) = served() else {
        return;
    };
    let store = Answers::saying(Ok(None));

    let _ = installed_launch(agent, &host, &store);

    let asked = store.asked.lock().unwrap();
    let (name, version) = asked.first().expect("served hosts query the store");
    assert_eq!(name, agent.name());
    assert!(!version.is_empty());
}

#[test]
fn installed_arguments_are_agent_specific() {
    assert_eq!(installed_arguments(AgentId::OPENCODE), ["acp"]);
    assert!(installed_arguments(AgentId::CLAUDE).is_empty());
    assert!(installed_arguments(AgentId::CODEX).is_empty());
}

#[test]
fn composition_preserves_a_failed_pre_spawn_generations_release_owner() {
    let releases = Arc::new(AtomicUsize::new(0));
    let managed = ManagedLaunchSnapshot::new(
        PathBuf::from("/managed/opencode"),
        Arc::new(FailedAdmission {
            releases: releases.clone(),
            uncertain: false,
        }),
    );
    let sdk = managed_launch(managed).unwrap();

    let failure = match sdk.admit() {
        Ok(_) => panic!("managed admission failure must cross composition"),
        Err(failure) => failure,
    };
    assert_eq!(
        failure.error(),
        &ExecutableUseError::new("admission durability is uncertain")
    );
    let (_, guard) = failure.into_parts();
    let owner = guard.expect("composition must carry the exact managed generation owner");
    assert!(matches!(owner, ExecutableUseAdmissionOwner::Confirmed(_)));
    let mut guard = owner.into_guard();
    guard.release().unwrap();
    assert_eq!(releases.load(Ordering::SeqCst), 1);
}

#[test]
fn composition_preserves_uncertain_pre_admission_reconciliation_ownership() {
    let releases = Arc::new(AtomicUsize::new(0));
    let managed = ManagedLaunchSnapshot::new(
        PathBuf::from("/managed/opencode"),
        Arc::new(FailedAdmission {
            releases: releases.clone(),
            uncertain: true,
        }),
    );
    let sdk = managed_launch(managed).unwrap();

    let failure = match sdk.admit() {
        Ok(_) => panic!("uncertain managed admission must cross composition"),
        Err(failure) => failure,
    };
    let (_, owner) = failure.into_parts();
    let owner = owner.expect("composition must carry uncertain reconciliation ownership");
    assert!(matches!(owner, ExecutableUseAdmissionOwner::Uncertain(_)));
    let mut guard = owner.into_guard();
    guard.release().unwrap();
    assert_eq!(releases.load(Ordering::SeqCst), 1);
}

#[test]
fn every_agent_launches_from_its_pins_on_every_platform_they_name() {
    // A pin file this build refuses leaves that agent "not configured" on every
    // gateway, Macs and cloud boxes alike, with nothing the person can do.
    for agent in AgentId::ALL.iter().copied() {
        let name = AgentName::parse(agent.name()).expect("a plain agent name");
        let releases = releases_for(&name)
            .unwrap_or_else(|error| panic!("{}'s pins do not parse: {error}", agent.name()));
        for release in &releases {
            let host = HostPlatform::new(
                release.platform().clone(),
                release.requirements().libc(),
                release.requirements().avx2(),
            );
            assert!(
                matches!(supports_installed_launch(agent, &host), Ok(true)),
                "{} cannot launch on {}",
                agent.name(),
                release.platform()
            );
        }
    }
}
