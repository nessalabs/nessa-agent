use std::time::{Duration, UNIX_EPOCH};

use nessa_deployment_core::{DeploymentId, StoreIncarnation};
use x509_parser::{
    extensions::{GeneralName, ParsedExtension},
    pem::Pem,
};

use crate::{
    application::{IssueError, WorkloadIssuer, WORKLOAD_TTL},
    domain::{Generation, InstanceKey, SandboxId},
};

pub async fn workload_contract(issuer: &dyn WorkloadIssuer, root_pem: &str) {
    let deployment = DeploymentId::new("acme").unwrap();
    let key = InstanceKey {
        sandbox: SandboxId::for_conversation("0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5").unwrap(),
        store: StoreIncarnation::from_bytes([0x5a; 16]),
        generation: Generation::new(3).unwrap(),
    };
    let name = key.workload_name(&deployment);
    let before = nessa_timer::clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let certificate = issuer.issue(&key, &deployment, WORKLOAD_TTL).await.unwrap();
    assert!(!certificate.key_pem.is_empty());
    assert!(!format!("{certificate:?}").contains(certificate.key_pem.as_str()));

    let chain: Vec<Pem> = Pem::iter_from_buffer(certificate.chain_pem.as_bytes())
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(
        chain.len() >= 2,
        "the chain carries the leaf and the sandbox root"
    );
    let leaf = chain[0].parse_x509().unwrap();
    let root = Pem::iter_from_buffer(root_pem.as_bytes())
        .next()
        .unwrap()
        .unwrap();
    let root = root.parse_x509().unwrap();
    assert_eq!(
        chain.last().unwrap().contents,
        Pem::iter_from_buffer(root_pem.as_bytes())
            .next()
            .unwrap()
            .unwrap()
            .contents,
        "the chain ends at the sandbox root"
    );
    assert_eq!(leaf.issuer(), root.subject(), "the sandbox root signs it");
    leaf.verify_signature(Some(root.public_key())).unwrap();

    let dns: Vec<String> = leaf
        .extensions()
        .iter()
        .filter_map(|extension| match extension.parsed_extension() {
            ParsedExtension::SubjectAlternativeName(names) => Some(names),
            _ => None,
        })
        .flat_map(|names| names.general_names.iter())
        .filter_map(|general| match general {
            GeneralName::DNSName(dns) => Some((*dns).to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(
        dns,
        vec![name.clone()],
        "the only name it proves is the workload name"
    );
    assert!(!leaf.is_ca());
    let usage = leaf
        .extended_key_usage()
        .unwrap()
        .expect("a workload certificate names its usage");
    assert!(
        usage.value.client_auth,
        "the egress takes it as a client certificate"
    );
    let pair = rcgen::KeyPair::from_pem(certificate.key_pem.as_str()).unwrap();
    assert_eq!(
        rcgen::PublicKeyData::subject_public_key_info(&pair),
        leaf.public_key().raw,
        "key_pem is the key the certificate certifies"
    );

    let not_after = leaf.validity().not_after.timestamp() as u64;
    assert_eq!(certificate.not_after_ms, not_after * 1000);
    let ttl = WORKLOAD_TTL.as_secs();
    assert!(
        not_after >= before + ttl && not_after <= before + ttl + 60,
        "it lives the asked TTL"
    );

    let other = InstanceKey {
        generation: key.generation.next().unwrap(),
        ..key.clone()
    };
    let hour = Duration::from_secs(60 * 60);
    let next = issuer.issue(&other, &deployment, hour).await.unwrap();
    let after = nessa_timer::clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let next_leaf = Pem::iter_from_buffer(next.chain_pem.as_bytes())
        .next()
        .unwrap()
        .unwrap();
    let next_leaf = next_leaf.parse_x509().unwrap();
    let next_dns: Vec<String> = next_leaf
        .extensions()
        .iter()
        .filter_map(|extension| match extension.parsed_extension() {
            ParsedExtension::SubjectAlternativeName(names) => Some(names),
            _ => None,
        })
        .flat_map(|names| names.general_names.iter())
        .filter_map(|general| match general {
            GeneralName::DNSName(dns) => Some((*dns).to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(
        next_dns,
        vec![other.workload_name(&deployment)],
        "each instance key gets its own name"
    );
    let short = next_leaf.validity().not_after.timestamp() as u64;
    assert_eq!(next.not_after_ms, short * 1000);
    assert!(
        short + 60 >= after + hour.as_secs() && short <= after + hour.as_secs() + 60,
        "a shorter TTL is honoured"
    );

    assert_eq!(
        issuer
            .issue(&key, &deployment, WORKLOAD_TTL + Duration::from_secs(1))
            .await
            .err(),
        Some(IssueError::TtlTooLong { max: WORKLOAD_TTL })
    );
}
