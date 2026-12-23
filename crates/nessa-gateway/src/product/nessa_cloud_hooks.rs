use super::{
    socket::{admit_grant, failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{AccessAction, ConversationError};
use crate::nessa_cloud::{
    application::CloudCaller,
    webhooks::{
        application::{CreatedHookView, HooksListView, NewHook, WebhooksError},
        domain::{DeadLetterEntry, DeadLetterReason, HookProvider, HookRecord, HooksStreamState},
    },
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{
    NessaCloudDeadLetter, NessaCloudDeadLetterReason, NessaCloudDeadLettersResult,
    NessaCloudDismissDeadLetterParams, NessaCloudHookCreateParams, NessaCloudHookCreateResult,
    NessaCloudHookProvider, NessaCloudHookRevokeParams, NessaCloudHookSetSigningSecretParams,
    NessaCloudHookSummary, NessaCloudHooksErrorCode, NessaCloudHooksListResult,
    NessaCloudHooksStreamState,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::json;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(webhooks) = state.accounts.nessa_cloud_hooks.as_ref() else {
        return failure(
            &frame.id,
            NessaCloudHooksErrorCode::NessaCloudNotConfigured.as_str(),
        );
    };

    let caller = caller_from_session(session);
    match frame.method.as_str() {
        "nessaCloudHooks.list" => {
            if frame.params != json!({}) {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            }
            match webhooks.list_hooks().await {
                Ok(view) => success(&frame.id, &map_list_wire(view)),
                Err(err) => failure(&frame.id, map_error_code(err).as_str()),
            }
        }
        "nessaCloudHooks.create" => {
            if !frame.params.is_object() {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            }
            let Ok(params) = serde_json::from_value::<NessaCloudHookCreateParams>(frame.params)
            else {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            };
            if let Err(code) =
                verify_writable_conversation(state, session, &params.conversation_id).await
            {
                return failure(&frame.id, code.as_str());
            }
            match webhooks
                .create_hook(
                    caller,
                    NewHook {
                        label: params.label,
                        provider: from_wire_provider(params.provider),
                        conversation_id: params.conversation_id,
                    },
                )
                .await
            {
                Ok(created) => success(&frame.id, &map_created_wire(created)),
                Err(err) => failure(&frame.id, map_error_code(err).as_str()),
            }
        }
        "nessaCloudHooks.setSigningSecret" => {
            let params = serde_json::from_value::<NessaCloudHookSetSigningSecretParams>;
            let Ok(params) = params(frame.params) else {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            };
            let given = webhooks
                .set_signing_secret(caller, &params.hook_id, params.signing_secret)
                .await;
            match given {
                Ok(view) => success(&frame.id, &map_list_wire(view)),
                Err(err) => failure(&frame.id, map_error_code(err).as_str()),
            }
        }
        "nessaCloudHooks.revoke" => {
            if !frame.params.is_object() {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            }
            let Ok(params) = serde_json::from_value::<NessaCloudHookRevokeParams>(frame.params)
            else {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            };
            match webhooks.revoke_hook(caller, params.hook_id).await {
                Ok(view) => success(&frame.id, &map_list_wire(view)),
                Err(err) => failure(&frame.id, map_error_code(err).as_str()),
            }
        }
        "nessaCloudHooks.deadLetters" => {
            if frame.params != json!({}) {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            }
            match webhooks.dead_letters().await {
                Ok(items) => success(&frame.id, &map_dead_letters_wire(items)),
                Err(err) => failure(&frame.id, map_error_code(err).as_str()),
            }
        }
        "nessaCloudHooks.dismissDeadLetter" => {
            if !frame.params.is_object() {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            }
            let Ok(params) =
                serde_json::from_value::<NessaCloudDismissDeadLetterParams>(frame.params)
            else {
                return failure(&frame.id, NessaCloudHooksErrorCode::InvalidRequest.as_str());
            };
            match webhooks.dismiss_dead_letter(caller, params.id).await {
                Ok(items) => success(&frame.id, &map_dead_letters_wire(items)),
                Err(err) => failure(&frame.id, map_error_code(err).as_str()),
            }
        }
        _ => failure(&frame.id, "unknown_method"),
    }
}

async fn verify_writable_conversation(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    conversation_id_raw: &str,
) -> Result<(), NessaCloudHooksErrorCode> {
    if admit_grant(state, session, "conversation.write")
        .await
        .is_err()
    {
        return Err(NessaCloudHooksErrorCode::ConversationForbidden);
    }
    let id = ConversationId::new(conversation_id_raw)
        .map_err(|_| NessaCloudHooksErrorCode::InvalidRequest)?;
    if super::read_access::admit_command_target(state, session, &id, AccessAction::Act)
        .await
        .is_err()
    {
        return Err(NessaCloudHooksErrorCode::ConversationForbidden);
    }
    let Some(service) = state.conversation.service.as_ref() else {
        return Err(NessaCloudHooksErrorCode::NessaCloudNotConfigured);
    };
    let check_caller = super::conversation::caller(session, format!("cloud-hook-check-{id}"));
    match service.active_execution(id, check_caller).await {
        Ok(_) => Ok(()),
        Err(ConversationError::NotFound | ConversationError::Deleted) => {
            Err(NessaCloudHooksErrorCode::ConversationNotFound)
        }
        Err(
            ConversationError::Unavailable
            | ConversationError::Metadata
            | ConversationError::Storage(_),
        ) => Err(NessaCloudHooksErrorCode::NessaCloudStorageUnavailable),
        Err(_) => Err(NessaCloudHooksErrorCode::ConversationForbidden),
    }
}

fn caller_from_session(session: &AuthenticatedSession) -> CloudCaller {
    let context = session.context();
    CloudCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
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

fn map_error_code(error: WebhooksError) -> NessaCloudHooksErrorCode {
    match error {
        WebhooksError::VaultLocked => NessaCloudHooksErrorCode::VaultLocked,
        WebhooksError::NotConnected => NessaCloudHooksErrorCode::NessaCloudNotConnected,
        WebhooksError::InvalidRequest => NessaCloudHooksErrorCode::InvalidRequest,
        WebhooksError::HookLimitReached => NessaCloudHooksErrorCode::HookLimitReached,
        WebhooksError::HookNotFound => NessaCloudHooksErrorCode::HookNotFound,
        WebhooksError::DeadLetterNotFound => NessaCloudHooksErrorCode::DeadLetterNotFound,
        WebhooksError::Paused => NessaCloudHooksErrorCode::WebhooksPaused,
        WebhooksError::UpstreamUnavailable => {
            NessaCloudHooksErrorCode::NessaCloudUpstreamUnavailable
        }
        WebhooksError::StorageUnavailable => NessaCloudHooksErrorCode::NessaCloudStorageUnavailable,
        WebhooksError::AuditUnavailable => NessaCloudHooksErrorCode::NessaCloudAuditUnavailable,
    }
}
