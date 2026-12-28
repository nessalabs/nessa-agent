use super::*;
use crate::domain::Creation;
use crate::domain::ReceiverBinding;
use crate::owner_phone_test_support::{fixture, ActualHolding, Fixture, Time};
use nessa_auth_pairing::application::pairing::*;
use nessa_auth_ports::{
    application::{ports::Clock, session::AuthenticatedSession},
    domain::*,
};
use std::sync::Arc;
fn decide(
    e: &CedarOwnerPhonePolicyEvaluator,
    f: &Fixture,
    receiver: &ReceiverBinding,
) -> Result<OwnerPhoneDecision, AccessError> {
    e.evaluate(OwnerPhonePolicyFacts {
        gateway: &f.gateway,
        context: f.session.context(),
        purpose: &f.purpose,
        receiver,
    })
}
fn allow(result: Result<OwnerPhoneDecision, AccessError>) {
    match result.unwrap() {
        OwnerPhoneDecision::Allow { rules } => assert!(!rules.is_empty()),
        _ => panic!("expected policy permit"),
    }
}
fn deny(result: Result<OwnerPhoneDecision, AccessError>) {
    assert!(matches!(result.unwrap(), OwnerPhoneDecision::Deny { .. }))
}
#[tokio::test]
async fn spec_authz_008_phone_holds_what_its_owner_holds() {
    use std::collections::BTreeSet;
    let f = fixture().await;
    let e = CedarOwnerPhonePolicyEvaluator::new().unwrap();
    allow(decide(&e, &f, &f.receiver));
    let grants = nessa_auth_pairing::domain::pairing::ConsentClass::OwnerPhoneReadWrite
        .grants(f.gateway.clone())
        .unwrap();
    let held: BTreeSet<_> = grants.iter().map(|grant| grant.action().as_str()).collect();
    assert_eq!(held.len(), grants.len());
    assert_eq!(
        held,
        nessa_types::permissions::owner().into_iter().collect()
    );
    for method in published_methods::ready_methods() {
        if let Some(action) = published_methods::action_for_method(method) {
            assert!(held.contains(action), "a phone may not call {method}");
        }
    }
}
#[tokio::test]
async fn owner_phone_cedar_current_linkage_fails_closed_before_person_admission() {
    let f = fixture().await;
    let e = CedarOwnerPhonePolicyEvaluator::new().unwrap();
    let foreign = PrincipalId::new("foreign").unwrap();
    let otherorg = OrganizationId::new("otherorg").unwrap();
    allow(decide(&e, &f, &f.receiver));
    for field in 0..5 {
        let mut receiver = f.receiver.clone();
        match field {
            0 => receiver.receiver_id = "foreign".into(),
            1 => receiver.owner_id = foreign.clone(),
            2 => receiver.organization_id = otherorg.clone(),
            3 => receiver.credential_id = CredentialId::new("foreign").unwrap(),
            _ => receiver.active = false,
        };
        deny(decide(&e, &f, &receiver));
    }
    let mut maximum = f.receiver.clone();
    maximum.access_epoch = u64::MAX;
    allow(decide(&e, &f, &maximum));
}
#[test]
fn owner_phone_cedar_bundle_validation_requires_unique_ids_and_strict_schema() {
    for (schema,policy) in [("{}",POLICIES),(SCHEMA,"permit(principal,action,resource);"),(SCHEMA,"@id(\"same\") permit(principal,action,resource); @id(\"same\") forbid(principal,action,resource);"),(SCHEMA,"@id(\"bad\") permit(principal,action,resource) when { principal.nonexistent == true };"),(SCHEMA,"not cedar")]{assert!(matches!(CedarOwnerPhonePolicyEvaluator::from_sources(schema,policy),Err(AccessError::Unavailable)));}
}
#[tokio::test]
async fn owner_phone_cedar_evaluation_diagnostics_never_become_allow() {
    let f = fixture().await;
    let policies="@id(\"arithmetic-overflow\") permit(principal is NessaPhone::Phone, action == NessaPhone::Action::\"phone.act\", resource is NessaPhone::Scope) when { (9223372036854775807 + 1) > 0 };";
    let e = CedarOwnerPhonePolicyEvaluator::from_sources(SCHEMA, policies).unwrap();
    assert!(matches!(
        decide(&e, &f, &f.receiver),
        Err(AccessError::Unavailable)
    ));
}

#[tokio::test]
async fn owner_phone_cedar_real_bootstrap_context_cannot_replace_delegated_context() {
    let f = fixture().await;
    let e = CedarOwnerPhonePolicyEvaluator::new().unwrap();
    deny(e.evaluate(OwnerPhonePolicyFacts {
        gateway: &f.gateway,
        context: f.bootstrap.context(),
        purpose: &f.purpose,
        receiver: &f.receiver,
    }));
    let other = Resource::new(
        f.gateway.organization_id().clone(),
        ResourceId::new("another-gateway").unwrap(),
    );
    deny(e.evaluate(OwnerPhonePolicyFacts {
        gateway: &other,
        context: f.session.context(),
        purpose: &f.purpose,
        receiver: &f.receiver,
    }));
}

struct RefusedHolding(bool);
impl crate::application::OwnerPhoneReceiverAuthority for RefusedHolding {
    fn holding<'a>(
        &'a self,
        _: &'a OwnerPhonePurpose,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<
                        Option<ReceiverBinding>,
                        nessa_session_view::read_scope::ReadRefusal,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            if self.0 {
                Err(nessa_session_view::read_scope::ReadRefusal::Unverifiable)
            } else {
                Ok(None)
            }
        })
    }
}
#[tokio::test]
async fn owner_phone_reader_factory_requires_actual_original_holding_without_owner_fallback() {
    use crate::application::AdmitOwnerPhoneReader;
    use nessa_session_view::read_scope::ReadRefusal;
    let f = fixture().await;
    let policy: Arc<dyn OwnerPhonePolicyEvaluator> =
        Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap());
    let actual = ActualHolding(f.receivers.clone());
    let factory = AdmitOwnerPhoneReader {
        purposes: f.devices.as_ref(),
        holding: Some(&actual),
        clock: &Time,
        gateway: &f.gateway,
        policy: policy.clone(),
        access_policy: Some(crate::conversation_test_support::access_policy()),
    };
    let reader = factory.execute(&f.session).await.unwrap().unwrap();
    assert_eq!(reader.receiver(), &f.receiver);
    use crate::application::AccessAction;
    use crate::domain::{Conversation, ConversationDeletion};
    use nessa_conversation_core::ConversationId;
    use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
    use nessa_types::agents::AgentId;
    let foreign = PrincipalId::new("foreign").unwrap();
    let otherorg = OrganizationId::new("foreign-org").unwrap();
    let target = |owner: PrincipalId, organization: OrganizationId| {
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth_ports::domain::Owner::person(organization, owner.clone()),
                owner,
                "test".into(),
                id.to_string(),
                110_001,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("model").unwrap(),
            ConversationApprovalMode::Ask,
        )
    };
    let owned = target(f.purpose.owner().clone(), f.purpose.organization().clone());
    for action in [AccessAction::Read, AccessAction::Act, AccessAction::Locate] {
        assert_eq!(reader.admit_conversation(&owned, action), Ok(()));
        assert_eq!(
            reader.admit_conversation(
                &target(foreign.clone(), f.purpose.organization().clone()),
                action
            ),
            Err(ReadRefusal::WrongOwner)
        );
        assert_eq!(
            reader.admit_conversation(&target(f.purpose.owner().clone(), otherorg.clone()), action),
            Err(ReadRefusal::WrongOwner)
        );
    }
    assert_eq!(
        reader.admit_catalogue(
            &nessa_auth_ports::domain::Owner::person(
                f.purpose.organization().clone(),
                f.purpose.owner().clone()
            ),
            AccessAction::List
        ),
        Ok(())
    );
    assert_eq!(
        reader.admit_catalogue(
            &nessa_auth_ports::domain::Owner::person(
                f.purpose.organization().clone(),
                foreign.clone()
            ),
            AccessAction::List
        ),
        Err(ReadRefusal::WrongOwner)
    );
    for deleted in [false, true] {
        assert_eq!(
            reader.admit_entry(
                &nessa_auth_ports::domain::Owner::person(
                    f.purpose.organization().clone(),
                    f.purpose.owner().clone()
                ),
                &AppNamespace::DEFAULT,
                deleted
            ),
            Ok(())
        );
        assert_eq!(
            reader.admit_entry(
                &nessa_auth_ports::domain::Owner::person(
                    f.purpose.organization().clone(),
                    foreign.clone()
                ),
                &AppNamespace::DEFAULT,
                deleted
            ),
            Err(ReadRefusal::WrongOwner)
        );
        assert!(
            reader
                .admit_entry(
                    &nessa_auth_ports::domain::Owner::person(
                        f.purpose.organization().clone(),
                        f.purpose.owner().clone()
                    ),
                    &AppNamespace::extension("acme").expect("extension namespace"),
                    deleted
                )
                .is_err(),
            "an entry in another app namespace is refused"
        );
    }
    let deleted = owned
        .clone()
        .deleted(
            ConversationDeletion::new(
                f.purpose.organization().clone(),
                f.purpose.owner().clone(),
                "test".into(),
                "actual-delete".into(),
                110_002,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        reader.admit_conversation(&deleted, AccessAction::Locate),
        Ok(())
    );
    for action in [AccessAction::Read, AccessAction::Act] {
        assert_eq!(
            reader.admit_conversation(&deleted, action),
            Err(ReadRefusal::WrongOwner)
        );
    }
    assert_eq!(
        reader.admit_conversation(&owned, AccessAction::Erase),
        Err(ReadRefusal::WrongOwner)
    );
    assert_eq!(
        reader.admit_conversation(&deleted, AccessAction::Erase),
        Ok(())
    );
    let foreign_deleted = target(foreign.clone(), f.purpose.organization().clone())
        .deleted(
            ConversationDeletion::new(
                f.purpose.organization().clone(),
                foreign.clone(),
                "test".into(),
                "foreign-delete".into(),
                110_002,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        reader.admit_conversation(&foreign_deleted, AccessAction::Erase),
        Err(ReadRefusal::WrongOwner)
    );
    for (holding, expected) in [
        (None, ReadRefusal::Unverifiable),
        (
            Some(&RefusedHolding(false) as &dyn crate::application::OwnerPhoneReceiverAuthority),
            ReadRefusal::Unauthorized,
        ),
        (
            Some(&RefusedHolding(true) as &dyn crate::application::OwnerPhoneReceiverAuthority),
            ReadRefusal::Unverifiable,
        ),
    ] {
        let factory = AdmitOwnerPhoneReader {
            purposes: f.devices.as_ref(),
            holding,
            clock: &Time,
            gateway: &f.gateway,
            policy: policy.clone(),
            access_policy: Some(crate::conversation_test_support::access_policy()),
        };
        assert!(matches!(factory.execute(&f.session).await,Err(failure) if failure==expected));
        assert!(factory.execute(&f.bootstrap).await.unwrap().is_none());
    }
    f.receivers
        .change(
            f.receiver.receiver_id.clone(),
            None,
            false,
            f.receiver.owner_id.clone(),
            "reader-revoke".into(),
        )
        .await
        .unwrap();
    assert!(matches!(
        factory.execute(&f.session).await,
        Err(ReadRefusal::Unauthorized)
    ));
}

#[path = "owner_phone_catalogue.rs"]
mod catalogue;

struct FixedPurpose<'a> {
    devices: &'a nessa_auth_adapters::local::DeviceStore,
    session: &'a AuthenticatedSession,
}
impl OwnerPhonePurposeSource for FixedPurpose<'_> {
    fn owner_phone_purpose<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        clock: &'a dyn Clock,
    ) -> nessa_auth_ports::application::ports::PortFuture<'a, Option<OwnerPhonePurpose>> {
        self.devices.owner_phone_purpose(self.session, clock)
    }
}
struct CountAccess {
    real: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    calls: std::sync::atomic::AtomicUsize,
}
impl crate::application::ConversationAccessPolicyEvaluator for CountAccess {
    fn evaluate(
        &self,
        ask: &crate::application::AccessAsk<'_>,
    ) -> crate::application::AccessDecision {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.real.evaluate(ask)
    }
}
#[tokio::test]
async fn owner_phone_person_subject_requires_current_linkage_before_shared_access() {
    use crate::application::{AccessAction, AdmitOwnerPhoneReader};
    use nessa_session_view::read_scope::ReadRefusal;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let f = fixture().await;
    let purposes = FixedPurpose {
        devices: f.devices.as_ref(),
        session: &f.session,
    };
    let actual = ActualHolding(f.receivers.clone());
    let shared = Arc::new(CountAccess {
        real: crate::conversation_test_support::access_policy(),
        calls: AtomicUsize::new(0),
    });
    let factory = AdmitOwnerPhoneReader {
        purposes: &purposes,
        holding: Some(&actual),
        clock: &Time,
        gateway: &f.gateway,
        policy: Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap()),
        access_policy: Some(shared.clone()),
    };
    assert!(matches!(
        factory.execute(&f.bootstrap).await,
        Err(ReadRefusal::WrongOwner)
    ));
    assert_eq!(shared.calls.load(Ordering::SeqCst), 0);
    let reader = factory.execute(&f.session).await.unwrap().unwrap();
    assert_eq!(shared.calls.load(Ordering::SeqCst), 0);
    reader
        .admit_catalogue(
            &nessa_auth_ports::domain::Owner::person(
                f.purpose.organization().clone(),
                f.purpose.owner().clone(),
            ),
            AccessAction::List,
        )
        .unwrap();
    assert_eq!(shared.calls.load(Ordering::SeqCst), 1);
}

#[path = "owner_phone_refusal_trace.rs"]
mod refusal_trace;

#[tokio::test]
async fn owner_phone_access_owner_availability_follows_canonical_classification() {
    use crate::application::AdmitOwnerPhoneReader;
    use nessa_session_view::read_scope::ReadRefusal;
    let f = fixture().await;
    let factory = AdmitOwnerPhoneReader {
        purposes: f.devices.as_ref(),
        holding: None,
        clock: &Time,
        gateway: &f.gateway,
        policy: Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap()),
        access_policy: None,
    };
    assert!(factory.execute(&f.bootstrap).await.unwrap().is_none());
    assert!(matches!(
        factory.execute(&f.session).await,
        Err(ReadRefusal::Unverifiable)
    ));
}

#[tokio::test]
async fn spec_ophone_002_a_phone_is_no_paired_device() {
    use crate::application::{binding_of, ReceiverAuthority};
    let f = fixture().await;
    let devices = f.paired_devices();
    let phone = f.session.context();
    assert_eq!(binding_of(devices.as_ref(), phone).await.unwrap(), None);
    let known = devices.resolve(phone.credential_id()).await.unwrap();
    assert_eq!(known.as_ref(), Some(&f.receiver));
    let device = binding_of(f.receivers.as_ref(), phone).await.unwrap();
    assert_eq!(device.as_ref(), Some(&f.receiver));
}
