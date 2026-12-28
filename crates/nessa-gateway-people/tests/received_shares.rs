use std::sync::Arc;

use nessa_auth::application::resource_shares::{ShareRole, SharedKind};
use nessa_auth::domain::{OrganizationId, OwnerRef, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, ConversationWiring, RequestedConversation,
    ResourceShareTransition, ShareAnswer, ShareAsk,
};
use nessa_conversation_stores::conversation_test_support::{access_policy, fixture_with_wiring};
use nessa_conversation_stores::infrastructure::LocalConversationStore;
use nessa_gateway_frame::testing::{admitted, owner, person};
use nessa_gateway_frame::AdmittedAs;
use nessa_gateway_people::WorkShares;
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;

fn named(principal: &str) -> PrincipalId {
    PrincipalId::new(principal).unwrap()
}

#[tokio::test]
async fn a_plugin_gets_the_shares_of_its_person_and_nobody_elses() {
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path().join("conversations");
    nessa_local_storage::create_directory(&place).unwrap();
    let store = LocalConversationStore::open(&place.join("metadata.sqlite3")).unwrap();
    let store = Arc::new(store.with_access_policy(access_policy()));
    let (service, _, _, _) = fixture_with_wiring(
        ConversationLimits::default(),
        ConversationWiring {
            org_links: Some(store.clone()),
            resource_shares: Some(store),
            ..ConversationWiring::default()
        },
    );
    let mut sent = Vec::new();
    for (number, receiver) in [(1, "grace"), (2, "kim")] {
        let id = uuid::Uuid::from_u128(number).to_string();
        let by = ConversationCaller {
            organization_id: OrganizationId::new("acme").unwrap(),
            principal_id: named("owner"),
            surface_id: "panel".into(),
            action_id: format!("create-{number}"),
            person: None,
        };
        let chat = ConversationId::new(&id).unwrap();
        let made = service.create(chat, by, RequestedConversation::default());
        made.await.unwrap();
        let ask = ShareAsk {
            kind: SharedKind::Conversation,
            id: id.clone(),
            subject: OwnerRef::Person(named(receiver)),
            transition: ResourceShareTransition::Grant {
                role: ShareRole::Use,
                ends_at_ms: None,
            },
            expected_revision: None,
            enterprise_subject: false,
        };
        let by = owner(person("owner", "acme"));
        let eligible = Box::pin(async { Ok(true) });
        let shared = service.change(&by, format!("share-{number}"), ask, 1, eligible);
        assert!(matches!(shared.await, Ok(ShareAnswer::Done(_))));
        sent.push(id);
    }
    let app = AdmittedAs::App {
        app: ExtensionAppId::new("app-notes").unwrap(),
        person: named("grace"),
        project: None,
    };
    let plugin = admitted(person("app:notes", "acme"), app);
    let received = service.received(&plugin, &named("grace"), None).await;
    let received = received.unwrap();
    let chats: Vec<_> = received.iter().map(|share| &share.target.id).collect();
    assert_eq!(chats, [&sent[0]]);
}
