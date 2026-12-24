use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_cloud::shapes::{
    NessaCloudDeadLetter, NessaCloudDeadLetterReason, NessaCloudDeadLettersResult,
    NessaCloudDismissDeadLetterParams, NessaCloudHookCreateParams, NessaCloudHookCreateResult,
    NessaCloudHookProvider, NessaCloudHookRevokeParams, NessaCloudHookSetSigningSecretParams,
    NessaCloudHookSummary, NessaCloudHooksErrorCode, NessaCloudHooksListResult,
    NessaCloudHooksStreamState,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::NoParams;
use nessa_session_view::domain::ConversationId;

use super::answers;
use super::asked::cloud_caller;
use super::refusal::Refusal;
use crate::nessa_cloud::webhooks::{
    application::{CreatedHookView, HooksListView, NessaCloudWebhooks, NewHook, WebhooksError},
    domain::{DeadLetterEntry, DeadLetterReason, HookProvider, HookRecord, HooksStreamState},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatClosed {
    Forbidden,
    NotFound,
    NotConfigured,
    Unavailable,
}

#[async_trait]
pub trait HookChats: Send + Sync {
    async fn may_act(&self, caller: &Caller, chat: &ConversationId) -> Result<(), ChatClosed>;
}

pub struct WebhooksArea {
    pub webhooks: Option<Arc<NessaCloudWebhooks>>,
    pub chats: Arc<dyn HookChats>,
}

answers! {
    WebhooksArea {
        NessaCloudHooksList => list,
        NessaCloudHooksCreate => create,
        NessaCloudHooksRevoke => revoke,
        NessaCloudHooksSetSigningSecret => set_signing_secret,
        NessaCloudHooksDeadLetters => dead_letters,
        NessaCloudHooksDismissDeadLetter => dismiss_dead_letter,
    }
}

type Listed = Result<NessaCloudHooksListResult, Refusal>;
type DeadLetters = Result<NessaCloudDeadLettersResult, Refusal>;

async fn list(area: &WebhooksArea, _: &Caller, _: NoParams) -> Listed {
    let listed = area.webhooks()?.list_hooks().await;
    listed.map(map_list_wire).map_err(refused)
}

async fn create(
    area: &WebhooksArea,
    caller: &Caller,
    asked: NessaCloudHookCreateParams,
) -> Result<NessaCloudHookCreateResult, Refusal> {
    let webhooks = area.webhooks()?;
    let chat = ConversationId::new(&asked.conversation_id).map_err(|_| Refusal::INVALID)?;
    area.chats.may_act(caller, &chat).await.map_err(closed)?;
    let hook = NewHook {
        label: asked.label,
        provider: from_wire_provider(asked.provider),
        conversation_id: asked.conversation_id,
    };
    let created = webhooks
        .create_hook(cloud_caller(caller.session()), hook)
        .await;
    created.map(map_created_wire).map_err(not_changed)
}

async fn set_signing_secret(
    area: &WebhooksArea,
    caller: &Caller,
    asked: NessaCloudHookSetSigningSecretParams,
) -> Listed {
    let by = cloud_caller(caller.session());
    let webhooks = area.webhooks()?;
    let given = webhooks.set_signing_secret(by, &asked.hook_id, asked.signing_secret);
    given.await.map(map_list_wire).map_err(not_changed)
}

async fn revoke(area: &WebhooksArea, caller: &Caller, asked: NessaCloudHookRevokeParams) -> Listed {
    let by = cloud_caller(caller.session());
    let revoked = area.webhooks()?.revoke_hook(by, asked.hook_id).await;
    revoked.map(map_list_wire).map_err(not_changed)
}

async fn dead_letters(area: &WebhooksArea, _: &Caller, _: NoParams) -> DeadLetters {
    let listed = area.webhooks()?.dead_letters().await;
    listed.map(map_dead_letters_wire).map_err(refused)
}

async fn dismiss_dead_letter(
    area: &WebhooksArea,
    caller: &Caller,
    asked: NessaCloudDismissDeadLetterParams,
) -> DeadLetters {
    let by = cloud_caller(caller.session());
    let dismissed = area.webhooks()?.dismiss_dead_letter(by, asked.id).await;
    dismissed.map(map_dead_letters_wire).map_err(not_changed)
}

impl WebhooksArea {
    fn webhooks(&self) -> Result<&Arc<NessaCloudWebhooks>, Refusal> {
        self.webhooks
            .as_ref()
            .ok_or(own(NessaCloudHooksErrorCode::NessaCloudNotConfigured))
    }
}

fn own(code: NessaCloudHooksErrorCode) -> Refusal {
    Refusal::own(code.as_str())
}

fn closed(why: ChatClosed) -> Refusal {
    own(match why {
        ChatClosed::Forbidden => NessaCloudHooksErrorCode::ConversationForbidden,
        ChatClosed::NotFound => NessaCloudHooksErrorCode::ConversationNotFound,
        ChatClosed::NotConfigured => NessaCloudHooksErrorCode::NessaCloudNotConfigured,
        ChatClosed::Unavailable => NessaCloudHooksErrorCode::NessaCloudStorageUnavailable,
    })
}

fn refused(error: WebhooksError) -> Refusal {
    use NessaCloudHooksErrorCode as Code;
    own(match error {
        WebhooksError::InvalidRequest => return Refusal::INVALID,
        WebhooksError::VaultLocked => Code::VaultLocked,
        WebhooksError::NotConnected => Code::NessaCloudNotConnected,
        WebhooksError::HookLimitReached => Code::HookLimitReached,
        WebhooksError::HookNotFound => Code::HookNotFound,
        WebhooksError::DeadLetterNotFound => Code::DeadLetterNotFound,
        WebhooksError::Paused => Code::WebhooksPaused,
        WebhooksError::UpstreamUnavailable => Code::NessaCloudUpstreamUnavailable,
        WebhooksError::StorageUnavailable => Code::NessaCloudStorageUnavailable,
        WebhooksError::AuditUnavailable => Code::NessaCloudAuditUnavailable,
    })
}

fn not_changed(error: WebhooksError) -> Refusal {
    let is_sure = match error {
        WebhooksError::InvalidRequest
        | WebhooksError::HookLimitReached
        | WebhooksError::HookNotFound
        | WebhooksError::DeadLetterNotFound
        | WebhooksError::Paused => true,
        WebhooksError::VaultLocked
        | WebhooksError::NotConnected
        | WebhooksError::UpstreamUnavailable
        | WebhooksError::StorageUnavailable
        | WebhooksError::AuditUnavailable => false,
    };
    let refusal = refused(error);
    if is_sure {
        refusal
    } else {
        refusal.perhaps_done()
    }
}

fn from_wire_provider(provider: NessaCloudHookProvider) -> HookProvider {
    match provider {
        NessaCloudHookProvider::Github => HookProvider::Github,
        NessaCloudHookProvider::GithubApp => HookProvider::GithubApp,
        NessaCloudHookProvider::Linear => HookProvider::Linear,
        NessaCloudHookProvider::Stripe => HookProvider::Stripe,
        NessaCloudHookProvider::Sentry => HookProvider::Sentry,
        NessaCloudHookProvider::Custom => HookProvider::Custom,
    }
}

fn to_wire_provider(provider: HookProvider) -> NessaCloudHookProvider {
    match provider {
        HookProvider::Github => NessaCloudHookProvider::Github,
        HookProvider::GithubApp => NessaCloudHookProvider::GithubApp,
        HookProvider::Linear => NessaCloudHookProvider::Linear,
        HookProvider::Stripe => NessaCloudHookProvider::Stripe,
        HookProvider::Sentry => NessaCloudHookProvider::Sentry,
        HookProvider::Custom => NessaCloudHookProvider::Custom,
    }
}

fn to_wire_stream_state(state: HooksStreamState) -> NessaCloudHooksStreamState {
    match state {
        HooksStreamState::Idle => NessaCloudHooksStreamState::Idle,
        HooksStreamState::Connecting => NessaCloudHooksStreamState::Connecting,
        HooksStreamState::Live => NessaCloudHooksStreamState::Live,
        HooksStreamState::Reconnecting => NessaCloudHooksStreamState::Reconnecting,
    }
}

fn to_wire_hook(hook: HookRecord) -> NessaCloudHookSummary {
    NessaCloudHookSummary {
        hook_id: hook.hook_id().as_str().to_owned(),
        label: hook.label().as_str().to_owned(),
        provider: to_wire_provider(hook.provider()),
        conversation_id: hook.conversation_id().to_owned(),
        url: hook.url().to_owned(),
        created_at: hook.created_at_seconds(),
        last_delivered_at: hook.last_delivered_at_seconds(),
        delivered_count: hook.delivered_count(),
        needs_signing_secret: hook.needs_signing_secret(),
    }
}

fn map_list_wire(view: HooksListView) -> NessaCloudHooksListResult {
    match view {
        HooksListView::Locked => NessaCloudHooksListResult {
            state: "locked".into(),
            stream_state: NessaCloudHooksStreamState::Idle,
            hooks: Vec::new(),
        },
        HooksListView::Disconnected => NessaCloudHooksListResult {
            state: "disconnected".into(),
            stream_state: NessaCloudHooksStreamState::Idle,
            hooks: Vec::new(),
        },
        HooksListView::Connected {
            stream_state,
            hooks,
        } => NessaCloudHooksListResult {
            state: "connected".into(),
            stream_state: to_wire_stream_state(stream_state),
            hooks: hooks.into_iter().map(to_wire_hook).collect(),
        },
    }
}

fn map_created_wire(created: CreatedHookView) -> NessaCloudHookCreateResult {
    NessaCloudHookCreateResult {
        hook: to_wire_hook(created.hook),
        signing_secret: created.new_secret.map(|secret| secret.as_str().to_owned()),
        signature_header: created.signature_header.to_owned(),
    }
}

fn to_wire_reason(reason: DeadLetterReason) -> NessaCloudDeadLetterReason {
    match reason {
        DeadLetterReason::GivenUp => NessaCloudDeadLetterReason::GivenUp,
        DeadLetterReason::UnknownHook => NessaCloudDeadLetterReason::UnknownHook,
        DeadLetterReason::CannotBeOpened => NessaCloudDeadLetterReason::CannotBeOpened,
        DeadLetterReason::Unreadable => NessaCloudDeadLetterReason::Unreadable,
        DeadLetterReason::NoSigningSecret => NessaCloudDeadLetterReason::NoSigningSecret,
        DeadLetterReason::MissingSignature => NessaCloudDeadLetterReason::MissingSignature,
        DeadLetterReason::DuplicateSignature => NessaCloudDeadLetterReason::DuplicateSignature,
        DeadLetterReason::InvalidSignature => NessaCloudDeadLetterReason::InvalidSignature,
        DeadLetterReason::StaleTimestamp => NessaCloudDeadLetterReason::StaleTimestamp,
        DeadLetterReason::BudgetExceeded => NessaCloudDeadLetterReason::BudgetExceeded,
        DeadLetterReason::UnauthorizedCreator => NessaCloudDeadLetterReason::UnauthorizedCreator,
        DeadLetterReason::ConversationUnavailable => {
            NessaCloudDeadLetterReason::ConversationUnavailable
        }
        DeadLetterReason::TurnRefused => NessaCloudDeadLetterReason::TurnRefused,
        DeadLetterReason::TurnUnconfirmed => NessaCloudDeadLetterReason::TurnUnconfirmed,
        DeadLetterReason::EventIdReused => NessaCloudDeadLetterReason::EventIdReused,
    }
}

fn map_dead_letters_wire(items: Vec<DeadLetterEntry>) -> NessaCloudDeadLettersResult {
    let items = items.into_iter().map(|item| {
        let hook = item.hook();
        NessaCloudDeadLetter {
            id: item.id().to_owned(),
            hook_id: hook.map(|hook| hook.hook_id.as_str().to_owned()),
            hook_label: hook
                .and_then(|hook| hook.label.as_ref())
                .map(|label| label.as_str().to_owned()),
            provider: hook.and_then(|hook| hook.provider).map(to_wire_provider),
            conversation_id: item.conversation_id().map(str::to_owned),
            count: item.count(),
            at: item.at_seconds(),
            reason: to_wire_reason(item.reason()),
        }
    });
    NessaCloudDeadLettersResult {
        items: items.collect(),
    }
}
