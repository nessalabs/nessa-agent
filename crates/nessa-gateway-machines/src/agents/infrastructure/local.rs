use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::agents::application::{
    AgentCredentialSource, AgentProbe, AgentProbeEvidence, ProbeFailure,
};
use crate::agents::domain::SignInVersion;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::vendors::{self, CredentialsFile, SignIn};
use nessa_types::agents::AgentId;
use sha2::{Digest, Sha256};

pub struct AgentLaunchFiles {
    pub command: PathBuf,
    pub paths: Vec<PathBuf>,
    pub environment: BTreeMap<OsString, OsString>,
}

pub struct LocalAgentProbe {
    launch_files: HashMap<AgentId, AgentLaunchFiles>,
    credentials: Arc<dyn AgentCredentialSource>,
    sign_in: HashMap<AgentId, SignIn>,
}

impl LocalAgentProbe {
    fn configured(&self, agent: AgentId) -> bool {
        self.launch_files.contains_key(&agent)
    }

    pub fn from_environment(
        launch_files: HashMap<AgentId, AgentLaunchFiles>,
        credentials: Arc<dyn AgentCredentialSource>,
    ) -> Self {
        Self {
            launch_files,
            credentials,
            sign_in: vendors::sign_ins(),
        }
    }

    pub fn with_launch_files(&self, launch_files: HashMap<AgentId, AgentLaunchFiles>) -> Self {
        Self {
            launch_files,
            credentials: self.credentials.clone(),
            sign_in: self.sign_in.clone(),
        }
    }

    fn credentials_file(sign_in: &SignIn) -> Option<Result<bool, ProbeFailure>> {
        match &sign_in.credentials {
            CredentialsFile::NotUsed => None,
            CredentialsFile::Nowhere => Some(Err(ProbeFailure::NothingToAsk)),
            CredentialsFile::At(path) => Some(credentials::credentials_file(path)),
        }
    }
}

impl AgentProbe for LocalAgentProbe {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        self.configured(agent).then_some(())?;
        Some(AgentProbeEvidence {
            installed: self.installed(agent),
            authenticated: nessa_types::agents::vendors::compiled(agent)
                .is_none_or(|descriptor| descriptor.needs_sign_in)
                .then(|| self.authenticated(agent)),
        })
    }

    fn sign_in_version(&self, agent: AgentId) -> Option<SignInVersion> {
        let sign_in = self.sign_in.get(&agent)?;
        if kept(agent) {
            if let Ok(Some(credential)) = self.credentials.read(agent) {
                let digest = Sha256::digest(credential.expose().as_bytes());
                return Some(SignInVersion::new(format!("nessa:{}", hex::encode(digest))));
            }
        }
        if let CredentialsFile::At(path) = &sign_in.credentials {
            if Self::credentials_file(sign_in) == Some(Ok(true)) {
                return credentials::file_version(path)
                    .map(|mark| SignInVersion::new(format!("file:{mark}")));
            }
        }
        sign_in
            .vendor_version
            .and_then(|version| version())
            .map(|mark| SignInVersion::new(format!("vendor:{mark}")))
    }
}

impl LocalAgentProbe {
    fn installed(&self, agent: AgentId) -> Result<bool, ProbeFailure> {
        let Some(files) = self.launch_files.get(&agent) else {
            return Err(ProbeFailure::NothingToAsk);
        };
        if !is_file(&files.command)? {
            return Ok(false);
        }
        for path in &files.paths {
            if !exists(path)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn authenticated(&self, agent: AgentId) -> Result<bool, ProbeFailure> {
        let sign_in = self.sign_in.get(&agent).ok_or(ProbeFailure::NothingToAsk)?;
        let mut unanswered = None;
        if kept(agent) {
            match self.credentials.read(agent) {
                Ok(Some(_)) => return Ok(true),
                Ok(None) => {}
                Err(_) => return Err(ProbeFailure::Unanswered),
            }
        }
        if let Some(file) = Self::credentials_file(sign_in) {
            if holds(&mut unanswered, file) {
                return Ok(true);
            }
        }
        if let Some(store) = sign_in.vendor_store {
            if holds(&mut unanswered, store(self.launch_files.get(&agent))) {
                return Ok(true);
            }
        }
        unanswered.map_or(Ok(false), Err)
    }
}

fn kept(agent: AgentId) -> bool {
    nessa_types::agents::vendors::compiled(agent).is_some_and(|descriptor| {
        matches!(
            descriptor.credential,
            nessa_types::agents::Credential::Kept { .. }
        )
    })
}

pub(super) fn is_file(path: &Path) -> Result<bool, ProbeFailure> {
    match path.metadata() {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ProbeFailure::Unanswered),
    }
}

fn exists(path: &Path) -> Result<bool, ProbeFailure> {
    match path.metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ProbeFailure::Unanswered),
    }
}

fn holds(unanswered: &mut Option<ProbeFailure>, source: Result<bool, ProbeFailure>) -> bool {
    match source {
        Ok(found) => found,
        Err(failure) => {
            *unanswered = Some(failure);
            false
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/probe.rs"]
mod tests;
