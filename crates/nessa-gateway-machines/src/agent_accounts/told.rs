use nessa_contract_machines::shapes::{
    AgentAccount as Told, AgentAccountKind, AgentAccountSignIn, AgentAccountState,
};
use nessa_types::agents::AccountKind;

use crate::agents::application::AccountView;
use crate::agents::domain::accounts::AccountState;

pub(super) fn account(view: &AccountView) -> Told {
    let account = &view.account;
    Told {
        account_id: account.id().as_str().to_owned(),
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
        login_expires_at_ms: None,
        is_default: view.is_default,
        revision: account.revision(),
        key_set: account.key_set(),
    }
}

pub(super) fn kind(kind: AgentAccountKind) -> AccountKind {
    match kind {
        AgentAccountKind::Default => AccountKind::Default,
        AgentAccountKind::Folder => AccountKind::Folder,
        AgentAccountKind::ApiKey => AccountKind::ApiKey,
    }
}
