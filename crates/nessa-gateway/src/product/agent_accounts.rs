//! `agentAccount.*`: the account registry on the wire. The caller's
//! principal is the owner the registry scopes every read and change to.
//!
//! ```text
//! agentAccount.list | add | rename | setDefault ──▶ AgentAccounts ──▶ rows, folders
//! agentAccount.setKey ──▶ AgentAccounts::set_key ──▶ keychain item, then row
//! agentAccount.remove ──▶ AgentAccounts::remove ──▶ row removing, answered
//!                     ──▶ AgentAccounts::finish_removal in the background ──▶ row gone
//! agentAccount.signInCommand ──▶ AgentAccounts::sign_in_command ──▶ program, words, home
//! ```

use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::agents::application::{
    AccountCaller, AccountCommandError, AccountView, AddAccount, SetKey,
};
use crate::agents::domain::accounts::{AccountState, AgentAccount};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_auth::domain::MembershipRole;
use nessa_protocol::product::generated::{
    AgentAccount as WireAccount, AgentAccountAddParams, AgentAccountKind, AgentAccountListResult,
    AgentAccountRemoveParams, AgentAccountRenameParams, AgentAccountSetDefaultParams,
    AgentAccountSetKeyParams, AgentAccountSignIn, AgentAccountSignInCommandParams,
    AgentAccountSignInCommandResult, AgentAccountState, AgentAccountVariable, EmptyResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};

fn wire(account: &AgentAccount, is_default: bool) -> WireAccount {
    WireAccount {
        id: account.id().as_str().to_owned(),
        agent: account.agent().name().to_owned(),
        label: account.label().as_str().to_owned(),
        kind: match account.kind() {
            AccountKind::Default => AgentAccountKind::Default,
            AccountKind::Folder => AgentAccountKind::Folder,
            AccountKind::ApiKey => AgentAccountKind::ApiKey,
        },
        state: match account.state() {
            AccountState::Active => AgentAccountState::Active,
            AccountState::Removing => AgentAccountState::Removing,
        },
        sign_in: AgentAccountSignIn::Unknown,
        login_expires_at: None,
        is_default,
        revision: account.revision(),
        key_set: account.key_set(),
    }
}

fn refusal(error: AccountCommandError) -> &'static str {
    match error {
        AccountCommandError::InvalidLabel
        | AccountCommandError::InvalidKey
        | AccountCommandError::KindNotOffered
        | AccountCommandError::RequestReused => "invalid_request",
        AccountCommandError::NotFound => "account_not_found",
        AccountCommandError::Forbidden => "forbidden",
        AccountCommandError::NotInstalled => "agent_not_installed",
        AccountCommandError::AgentUnavailable => "agent_unavailable",
        AccountCommandError::LabelTaken => "label_taken",
        AccountCommandError::RevisionMoved => "revision_conflict",
        AccountCommandError::NotActive => "account_not_active",
        AccountCommandError::TooMany => "account_limit_reached",
        AccountCommandError::SignsInWithItsProvider => "agent_signs_in_with_its_provider",
        AccountCommandError::ProviderUnanswered => "temporarily_unavailable",
        AccountCommandError::Unavailable => "account_store_unavailable",
    }
}

fn kind(kind: AgentAccountKind) -> AccountKind {
    match kind {
        AgentAccountKind::Default => AccountKind::Default,
        AgentAccountKind::Folder => AccountKind::Folder,
        AgentAccountKind::ApiKey => AccountKind::ApiKey,
    }
}

fn target(agent: &str, id: &str) -> Option<(AgentId, AgentAccountId)> {
    Some((AgentId::parse(agent)?, AgentAccountId::parse(id).ok()?))
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(accounts) = state.agents.accounts.clone() else {
        return failure(&frame.id, "account_store_unavailable");
    };
    let id = frame.id.clone();
    let snapshot = match (ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    })
    .execute(session)
    .await
    {
        Ok(snapshot) => snapshot,
        Err(AccessError::Unavailable | AccessError::Unsupported) => {
            return failure(&id, "temporarily_unavailable");
        }
        Err(_) => return failure(&id, "forbidden"),
    };
    let caller = AccountCaller {
        principal: snapshot.credential.principal_id().clone(),
        role: match snapshot.membership.role() {
            MembershipRole::Admin => "admin",
            MembershipRole::Member => "member",
        }
        .to_owned(),
        active: snapshot.membership.is_active(),
        surface: snapshot.credential.id().as_str().to_owned(),
    };
    let answer = match frame.method.as_str() {
        "agentAccount.list" => {
            if frame.params != serde_json::json!({}) {
                return failure(&id, "invalid_request");
            }
            tokio::task::spawn_blocking(move || {
                accounts.list(&caller).map(|views| {
                    let accounts = views
                        .iter()
                        .map(|view: &AccountView| wire(&view.account, view.is_default))
                        .collect();
                    serde_json::to_value(AgentAccountListResult { accounts })
                })
            })
            .await
        }
        "agentAccount.add" => {
            let Ok(params) = serde_json::from_value::<AgentAccountAddParams>(frame.params) else {
                return failure(&id, "invalid_request");
            };
            let Some(agent) = AgentId::parse(&params.agent) else {
                return failure(&id, "invalid_request");
            };
            let add = AddAccount {
                caller,
                agent,
                label: params.label,
                kind: kind(params.kind),
                request_id: params.request_id,
            };
            tokio::task::spawn_blocking(move || {
                let caller = add.caller.clone();
                let view = accounts.view(&caller, accounts.add(add)?)?;
                Ok(serde_json::to_value(wire(&view.account, view.is_default)))
            })
            .await
        }
        "agentAccount.rename" => {
            let Ok(params) = serde_json::from_value::<AgentAccountRenameParams>(frame.params)
            else {
                return failure(&id, "invalid_request");
            };
            let Some((agent, account)) = target(&params.agent, &params.id) else {
                return failure(&id, "invalid_request");
            };
            tokio::task::spawn_blocking(move || {
                let renamed = accounts.rename(
                    &caller,
                    agent,
                    &account,
                    &params.label,
                    params.expected_revision,
                )?;
                let view = accounts.view(&caller, renamed)?;
                Ok(serde_json::to_value(wire(&view.account, view.is_default)))
            })
            .await
        }
        "agentAccount.setDefault" => {
            let Ok(params) = serde_json::from_value::<AgentAccountSetDefaultParams>(frame.params)
            else {
                return failure(&id, "invalid_request");
            };
            let Some((agent, account)) = target(&params.agent, &params.id) else {
                return failure(&id, "invalid_request");
            };
            tokio::task::spawn_blocking(move || {
                accounts
                    .set_default(&caller, agent, &account)
                    .map(|()| serde_json::to_value(EmptyResult {}))
            })
            .await
        }
        "agentAccount.setKey" => {
            let Ok(params) = serde_json::from_value::<AgentAccountSetKeyParams>(frame.params)
            else {
                return failure(&id, "invalid_request");
            };
            let Some((agent, account)) = target(&params.agent, &params.id) else {
                return failure(&id, "invalid_request");
            };
            let key = zeroize::Zeroizing::new(params.key);
            tokio::task::spawn_blocking(move || {
                let keyed = accounts.set_key(SetKey {
                    caller: &caller,
                    agent,
                    id: &account,
                    key: &key,
                    expected_revision: params.expected_revision,
                    request_id: &params.request_id,
                })?;
                let view = accounts.view(&caller, keyed)?;
                Ok(serde_json::to_value(wire(&view.account, view.is_default)))
            })
            .await
        }
        "agentAccount.remove" => {
            let Ok(params) = serde_json::from_value::<AgentAccountRemoveParams>(frame.params)
            else {
                return failure(&id, "invalid_request");
            };
            let Some((agent, account)) = target(&params.agent, &params.id) else {
                return failure(&id, "invalid_request");
            };
            tokio::task::spawn_blocking(move || {
                let marked = accounts.remove(&caller, agent, &account, params.expected_revision)?;
                let finishing = accounts.clone();
                let removed = account.clone();
                std::mem::drop(tokio::task::spawn_blocking(move || {
                    if let Err(error) = finishing.finish_removal(agent, &removed) {
                        tracing::warn!(
                            agent = agent.name(),
                            ?error,
                            "an account's removal stopped; the next start carries it on"
                        );
                    }
                }));
                let view = accounts.view(&caller, marked)?;
                Ok(serde_json::to_value(wire(&view.account, view.is_default)))
            })
            .await
        }
        "agentAccount.signInCommand" => {
            let Ok(params) =
                serde_json::from_value::<AgentAccountSignInCommandParams>(frame.params)
            else {
                return failure(&id, "invalid_request");
            };
            let Some((agent, account)) = target(&params.agent, &params.id) else {
                return failure(&id, "invalid_request");
            };
            tokio::task::spawn_blocking(move || {
                let command = accounts.sign_in_command(&caller, agent, &account)?;
                let Some(program) = command.program.to_str() else {
                    return Err(AccountCommandError::Unavailable);
                };
                let mut environment = Vec::new();
                for (name, value) in command.environment {
                    let value = value.to_str().ok_or(AccountCommandError::Unavailable)?;
                    environment.push(AgentAccountVariable {
                        name,
                        value: value.to_owned(),
                    });
                }
                Ok(serde_json::to_value(AgentAccountSignInCommandResult {
                    program: program.to_owned(),
                    args: command.args,
                    environment,
                }))
            })
            .await
        }
        _ => return failure(&id, "unknown_method"),
    };
    match answer {
        Ok(Ok(Ok(value))) => success(&id, &value),
        Ok(Err(error)) => failure(&id, refusal(error)),
        Ok(Ok(Err(_))) | Err(_) => failure(&id, "internal_error"),
    }
}
