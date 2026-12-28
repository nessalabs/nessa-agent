use std::sync::Arc;

use nessa_auth::{domain::AppNamespace, domain::OrganizationId, domain::PrincipalId};
use nessa_docs::application::{AccessAsk, DocPorts, LiveDocs};
use nessa_docs::domain::{DocId, PersonId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_gateway_cloud::live_docs::{DocHub, DocOwner};
use nessa_gateway_people::WhoReaches;

use super::LiveDocuments;

#[tokio::test]
async fn spec_livedoc_015_a_document_open_through_a_group_ends_when_the_group_changes() {
    let (doc, ana) = (DocId::new("doc-1"), PersonId::new("ana"));
    let versions = MemoryVersions::new(200);
    versions.publish(&doc, "a plan");
    let access = MemoryAccess::default();
    access.allow(&doc, &ana, Some(AccessAsk::Write));
    let documents = DocHub::new(
        Arc::new(LiveDocs::new(DocPorts {
            merge: Arc::new(YrsMerge),
            log: Arc::new(MemoryDocLog::default()),
            versions: Arc::new(versions),
            access: Arc::new(access.clone()),
            clock: Arc::new(ManualClock::default()),
            document_bytes: 1 << 20,
        })),
        None,
    );
    let (desk, mut told) = documents.connect(DocOwner {
        organization: OrganizationId::new("org").unwrap(),
        principal: PrincipalId::new("ana").unwrap(),
        app: AppNamespace::DEFAULT,
        surface: "desktop".into(),
    });
    desk.join("doc-1", None).await.unwrap();
    access.allow(&doc, &ana, None);
    LiveDocuments(Some(documents)).may_have_changed();
    assert_eq!(told.recv().await.unwrap().name, "docs.followEnded");
}
