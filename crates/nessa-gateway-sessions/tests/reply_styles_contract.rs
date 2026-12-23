use std::sync::atomic::Ordering;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, ConversationService, SettingsOutcome,
};
use nessa_conversation::domain::{
    ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
    ReplyStyle, StyleRole,
};
use nessa_conversation_stores::conversation_test_support::{fixture, RecordingSettingsAudit};
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};
use nessa_gateway_sessions::contract_tests::{reply_styles_contract, ReplyStylesHarness};
use nessa_gateway_sessions::stand_ins::KeptReplyStyles;
use nessa_gateway_sessions::{ReplyStyleChoices, ServiceReplyStyles, StylesFailed};
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationModelId};

fn person(principal: &str, action_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".to_owned(),
        action_id: action_id.to_owned(),
        person: None,
    }
}

struct Real {
    service: ConversationService,
    styles: ServiceReplyStyles,
    audit: Arc<RecordingSettingsAudit>,
    _directory: tempfile::TempDir,
}

impl Real {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("gateway");
        nessa_local_storage::create_directory(&root).unwrap();
        let (service, ..) = fixture(ConversationLimits::default());
        let kept = Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
        service.bind_reply_styles(kept.clone());
        let folders = LocalChannelFolders::with_system(&root, None, Vec::new()).unwrap();
        service.bind_channels(kept, Arc::new(folders));
        let audit = Arc::new(RecordingSettingsAudit::default());
        service.bind_settings_audit(audit.clone());
        Self {
            styles: ServiceReplyStyles(service.clone()),
            service,
            audit,
            _directory: directory,
        }
    }
}

#[async_trait]
impl ReplyStylesHarness for Real {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller {
        person(principal, action_id)
    }

    fn styles(&self) -> &dyn ReplyStyleChoices {
        &self.styles
    }

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId {
        let request = ChannelRequest {
            name: ChannelName::new(&owner.action_id).unwrap(),
            folder: None,
            defaults: ChannelDefaults {
                agent: nessa_types::agents::AgentId::CLAUDE,
                model: ConversationModelId::new("test-model").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(Vec::new()).unwrap(),
            coordinator_on: true,
            twin_of: None,
            made_for: None,
        };
        self.service
            .create_channel(
                owner.clone(),
                owner.owner(),
                owner.action_id.clone(),
                request,
            )
            .await
            .unwrap()
            .id()
            .clone()
    }

    fn changed_by(&self) -> Vec<ConversationCaller> {
        let records = self.audit.records.lock().unwrap();
        records
            .iter()
            .filter(|record| matches!(record.outcome, SettingsOutcome::Applied { .. }))
            .map(|record| record.caller.clone())
            .collect()
    }
}

#[derive(Default)]
struct Fake(KeptReplyStyles);

#[async_trait]
impl ReplyStylesHarness for Fake {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller {
        person(principal, action_id)
    }

    fn styles(&self) -> &dyn ReplyStyleChoices {
        &self.0
    }

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId {
        let id = match owner.action_id.as_str() {
            "follow" => "ch_bbbbbbbbbb",
            _ => "ch_cccccccccc",
        };
        let id = ChannelId::new(id).unwrap();
        self.0.put_channel(owner, &id);
        id
    }

    fn changed_by(&self) -> Vec<ConversationCaller> {
        self.0.changed_by()
    }
}

#[tokio::test]
async fn spec_sessarea_006_contract_on_the_stand_in() {
    reply_styles_contract(&Fake::default()).await;
}

#[tokio::test]
async fn spec_sessarea_006_contract_on_the_service() {
    reply_styles_contract(&Real::new()).await;
}

#[tokio::test]
async fn a_choice_that_cannot_be_recorded_is_not_kept() {
    let real = Real::new();
    real.audit.failing.store(true, Ordering::SeqCst);
    let by = person("person", "set");
    let chose = real
        .styles
        .choose(by.clone(), None, StyleRole::Thread, Some(ReplyStyle::Off))
        .await;
    assert_eq!(chose, Err(StylesFailed::Unavailable));
    let read = real.styles.read(by, None).await.unwrap();
    assert_eq!(read.effective(StyleRole::Thread), ReplyStyle::Plain);
}
