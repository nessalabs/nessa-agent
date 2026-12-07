use std::sync::Arc;

use async_trait::async_trait;
use nessa_sandbox::{
    application::{
        EgressAllowSet, EgressCandidate, EgressError, EgressHostPolicy, EgressOrigin,
        EgressVerdict, ProfileGitHosts,
    },
    egress::DEFAULT_HOSTS,
    infrastructure::MemorySandboxAudit,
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

#[async_trait]
impl EgressHostPolicy for Refusing {
    async fn decide(
        &self,
        _conversation: &str,
        candidate: &EgressCandidate,
    ) -> Result<EgressVerdict, EgressError> {
        let refused = self
            .0
            .iter()
            .any(|(host, origin)| candidate.host.as_str() == *host && candidate.origin == *origin);
        Ok(if refused {
            EgressVerdict::Forbidden {
                policies: vec!["refuse".to_owned()],
            }
        } else {
            EgressVerdict::Allowed {
                policies: vec!["open".to_owned()],
            }
        })
    }
}

struct Unavailable;

#[async_trait]
impl EgressHostPolicy for Unavailable {
    async fn decide(
        &self,
        _conversation: &str,
        _candidate: &EgressCandidate,
    ) -> Result<EgressVerdict, EgressError> {
        Ok(EgressVerdict::Unavailable)
    }
}

async fn derive(
    hosts: Vec<&'static str>,
    policy: impl EgressHostPolicy,
) -> Result<nessa_sandbox::application::AllowSet, EgressError> {
    audited(hosts, policy, &MemorySandboxAudit::new()).await
}

async fn audited(
    hosts: Vec<&'static str>,
    policy: impl EgressHostPolicy,
    audit: &MemorySandboxAudit,
) -> Result<nessa_sandbox::application::AllowSet, EgressError> {
    EgressAllowSet::new(
        Arc::new(Hosts(hosts)),
        Arc::new(policy),
        Arc::new(audit.clone()),
    )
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

#[tokio::test]
async fn every_candidate_decision_is_audited_with_its_policies() {
    let audit = MemorySandboxAudit::new();
    let set = audited(
        vec!["github.com"],
        Refusing(vec![("github.com", EgressOrigin::Connector)]),
        &audit,
    )
    .await
    .unwrap();
    let decisions = audit.egress_decisions();
    assert_eq!(decisions.len(), DEFAULT_HOSTS.len() + 1);
    assert!(decisions
        .iter()
        .all(|decision| decision.conversation == "conversation-1"));
    let refused = decisions.last().unwrap();
    assert_eq!(refused.candidate.host.as_str(), "github.com");
    assert_eq!(
        refused.verdict,
        EgressVerdict::Forbidden {
            policies: vec!["refuse".to_owned()]
        }
    );
    assert!(set.git_hosts.is_empty());
}

#[tokio::test]
async fn an_undecided_candidate_is_audited_before_the_set_fails() {
    let audit = MemorySandboxAudit::new();
    assert!(audited(vec![], Unavailable, &audit).await.is_err());
    assert_eq!(
        audit.egress_decisions()[0].verdict,
        EgressVerdict::Unavailable
    );
}

#[tokio::test]
async fn an_unrecorded_decision_fails_the_allow_set() {
    let audit = MemorySandboxAudit::new();
    audit.fail(true);
    assert!(audited(vec![], Refusing(vec![]), &audit).await.is_err());
}

#[tokio::test]
async fn a_reading_is_what_a_derivation_would_read_and_records_nothing() {
    let audit = MemorySandboxAudit::new();
    let set = |refused: Vec<(&'static str, EgressOrigin)>| {
        EgressAllowSet::new(
            Arc::new(Hosts(vec!["github.com"])),
            Arc::new(Refusing(refused)),
            Arc::new(audit.clone()),
        )
    };
    let open = set(vec![]);
    let reading = open.reading("conversation-1").await.unwrap();
    assert!(audit.egress_decisions().is_empty());
    assert_eq!(reading.len(), DEFAULT_HOSTS.len() + 1);
    assert_eq!(open.derive("conversation-1").await.unwrap().read, reading);
    let closed = set(vec![("github.com", EgressOrigin::Connector)]);
    assert_ne!(
        closed.reading("conversation-1").await.unwrap(),
        reading,
        "the same hosts under another answer of the policy read differently"
    );
}
