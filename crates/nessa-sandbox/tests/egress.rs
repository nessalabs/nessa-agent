use std::sync::Arc;

use async_trait::async_trait;
use nessa_sandbox::{
    application::{
        EgressAllowSet, EgressCandidate, EgressError, EgressHostPolicy, EgressOrigin,
        ProfileGitHosts,
    },
    egress::DEFAULT_HOSTS,
    HostName,
};

struct Hosts(Vec<&'static str>);

#[async_trait]
impl ProfileGitHosts for Hosts {
    async fn github_hosts(&self, _conversation: &str) -> Result<Vec<HostName>, EgressError> {
        Ok(self
            .0
            .iter()
            .map(|host| HostName::new(*host).unwrap())
            .collect())
    }
}

struct Refusing(Vec<(&'static str, EgressOrigin)>);

impl EgressHostPolicy for Refusing {
    fn admits(
        &self,
        _conversation: &str,
        candidate: &EgressCandidate,
    ) -> Result<bool, EgressError> {
        Ok(!self
            .0
            .iter()
            .any(|(host, origin)| candidate.host.as_str() == *host && candidate.origin == *origin))
    }
}

struct Unavailable;

impl EgressHostPolicy for Unavailable {
    fn admits(
        &self,
        _conversation: &str,
        _candidate: &EgressCandidate,
    ) -> Result<bool, EgressError> {
        Err(EgressError("policy down".to_owned()))
    }
}

async fn derive(
    hosts: Vec<&'static str>,
    policy: impl EgressHostPolicy,
) -> Result<nessa_sandbox::application::AllowSet, EgressError> {
    EgressAllowSet::new(Arc::new(Hosts(hosts)), Arc::new(policy))
        .derive("conversation-1")
        .await
}

#[tokio::test]
async fn every_default_host_and_each_connector_host_once() {
    let set = derive(
        vec!["github.com", "github.com", "ghe.example.com"],
        Refusing(vec![]),
    )
    .await
    .unwrap();
    let defaults: Vec<&str> = DEFAULT_HOSTS.iter().map(|host| host.host).collect();
    let hosts: Vec<&str> = set.hosts.iter().map(|kept| kept.host.as_str()).collect();
    assert_eq!(hosts[..defaults.len()], defaults[..]);
    assert_eq!(hosts[defaults.len()..], ["github.com", "ghe.example.com"]);
    let git: Vec<&str> = set.git_hosts.iter().map(HostName::as_str).collect();
    assert_eq!(git, ["github.com", "ghe.example.com"]);
}

#[tokio::test]
async fn a_connector_host_that_is_also_a_default_is_still_a_git_host() {
    let set = derive(vec!["crates.io"], Refusing(vec![])).await.unwrap();
    assert_eq!(set.hosts.len(), DEFAULT_HOSTS.len());
    let git: Vec<&str> = set.git_hosts.iter().map(HostName::as_str).collect();
    assert_eq!(git, ["crates.io"]);
}

#[tokio::test]
async fn a_refused_candidate_is_left_out_of_hosts_and_git_hosts() {
    let set = derive(
        vec!["github.com", "ghe.example.com"],
        Refusing(vec![
            ("pypi.org", EgressOrigin::Default),
            ("github.com", EgressOrigin::Connector),
        ]),
    )
    .await
    .unwrap();
    assert!(set
        .hosts
        .iter()
        .all(|kept| kept.host.as_str() != "pypi.org"));
    assert!(set
        .hosts
        .iter()
        .all(|kept| kept.host.as_str() != "github.com"));
    let git: Vec<&str> = set.git_hosts.iter().map(HostName::as_str).collect();
    assert_eq!(git, ["ghe.example.com"]);
}

#[tokio::test]
async fn an_undecidable_policy_derives_no_set() {
    assert!(derive(vec![], Unavailable).await.is_err());
}
