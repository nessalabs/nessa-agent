//! An agent account as the registry keeps it. Its id, presence and the one
//! admission rule are `nessa_types::agents::accounts`; this is the row.

use nessa_auth::domain::PrincipalId;
use nessa_types::agents::accounts::{AccountPresence, AgentAccountId};
use nessa_types::agents::{AccountKind, AgentId};

/// The longest label, in characters.
pub const LABEL_MAX_CHARS: usize = 40;

/// What a person calls an account: trimmed, 1 to 40 characters, no control
/// characters. Unique per agent and owner.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AccountLabel(String);

impl AccountLabel {
    pub fn parse(text: &str) -> Result<Self, AccountError> {
        let trimmed = text.trim();
        let length = trimmed.chars().count();
        if length == 0 || length > LABEL_MAX_CHARS || trimmed.chars().any(char::is_control) {
            return Err(AccountError::InvalidLabel);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A stored row is active or being removed; a deleted row is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccountState {
    Active,
    Removing,
}

/// Why an account row cannot be made as asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountError {
    InvalidLabel,
    KindNotOffered,
    DefaultIsBuiltIn,
}

/// One agent account. `owner` is none only for `default`. Who may run a
/// chat on it is not decided here: the owner is a fact Cedar reads
/// (`AgentAccountPolicyEvaluator`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentAccount {
    id: AgentAccountId,
    agent: AgentId,
    owner: Option<PrincipalId>,
    label: AccountLabel,
    kind: AccountKind,
    state: AccountState,
    revision: u64,
    /// Whether an `apiKey` account's key is in the vault, as its last
    /// answered key change left it.
    key_set: bool,
}

impl AgentAccount {
    /// The account `agent` has without being added.
    pub fn default_of(agent: AgentId, label: AccountLabel) -> Self {
        Self {
            id: AgentAccountId::default_account(),
            agent,
            owner: None,
            label,
            kind: AccountKind::Default,
            state: AccountState::Active,
            revision: 0,
            key_set: false,
        }
    }

    /// A new account a person adds, when `agent` offers `kind`.
    pub fn added(
        id: AgentAccountId,
        agent: AgentId,
        owner: PrincipalId,
        label: AccountLabel,
        kind: AccountKind,
    ) -> Result<Self, AccountError> {
        if id.is_default() || kind == AccountKind::Default {
            return Err(AccountError::DefaultIsBuiltIn);
        }
        if !nessa_types::agents::vendors::compiled(agent)
            .is_some_and(|descriptor| descriptor.account_kinds.contains(&kind))
        {
            return Err(AccountError::KindNotOffered);
        }
        Ok(Self {
            id,
            agent,
            owner: Some(owner),
            label,
            kind,
            state: AccountState::Active,
            revision: 1,
            key_set: false,
        })
    }

    /// A row as the store keeps it, checked as an add would check it.
    pub fn restored(
        id: AgentAccountId,
        agent: AgentId,
        owner: Option<PrincipalId>,
        label: AccountLabel,
        kind: AccountKind,
        state: AccountState,
        revision: u64,
    ) -> Result<Self, AccountError> {
        if id.is_default() != owner.is_none() || id.is_default() != (kind == AccountKind::Default) {
            return Err(AccountError::DefaultIsBuiltIn);
        }
        if nessa_types::agents::vendors::compiled(agent)
            .is_some_and(|descriptor| !descriptor.account_kinds.contains(&kind))
        {
            return Err(AccountError::KindNotOffered);
        }
        Ok(Self {
            id,
            agent,
            owner,
            label,
            kind,
            state,
            revision,
            key_set: false,
        })
    }

    /// The same row with the key flag the store keeps; only an `apiKey`
    /// account can have a key.
    pub fn with_key_set(self, key_set: bool) -> Result<Self, AccountError> {
        if key_set && self.kind != AccountKind::ApiKey {
            return Err(AccountError::KindNotOffered);
        }
        Ok(Self { key_set, ..self })
    }

    /// The same account with its key set, one revision on.
    pub fn keyed(&self) -> Self {
        Self {
            key_set: true,
            revision: self.revision + 1,
            ..self.clone()
        }
    }

    /// The same account marked for removal, one revision on. `default` is
    /// never removed.
    pub fn marked_removing(&self) -> Result<Self, AccountError> {
        if self.kind == AccountKind::Default {
            return Err(AccountError::DefaultIsBuiltIn);
        }
        Ok(Self {
            state: AccountState::Removing,
            revision: self.revision + 1,
            ..self.clone()
        })
    }

    /// The same account under `label`, one revision on.
    pub fn renamed(&self, label: AccountLabel) -> Self {
        Self {
            label,
            revision: self.revision + 1,
            ..self.clone()
        }
    }

    pub fn id(&self) -> &AgentAccountId {
        &self.id
    }

    pub fn agent(&self) -> AgentId {
        self.agent
    }

    pub fn owner(&self) -> Option<&PrincipalId> {
        self.owner.as_ref()
    }

    pub fn label(&self) -> &AccountLabel {
        &self.label
    }

    pub fn kind(&self) -> AccountKind {
        self.kind
    }

    pub fn state(&self) -> AccountState {
        self.state
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn key_set(&self) -> bool {
        self.key_set
    }

    pub fn presence(&self) -> AccountPresence {
        match self.state {
            AccountState::Active => AccountPresence::Active,
            AccountState::Removing => AccountPresence::Removing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str) -> PrincipalId {
        PrincipalId::new(id).expect("principal id")
    }

    fn label(text: &str) -> AccountLabel {
        AccountLabel::parse(text).expect("label")
    }

    fn id() -> AgentAccountId {
        AgentAccountId::parse("acct_abcde23456").expect("id")
    }

    #[test]
    fn an_agent_offers_only_its_descriptors_kinds() {
        for agent in nessa_types::agents::vendors::ids() {
            for kind in [AccountKind::Folder, AccountKind::ApiKey] {
                let made = AgentAccount::added(id(), agent, person("p1"), label("Work"), kind);
                assert_eq!(
                    made.is_ok(),
                    nessa_types::agents::vendors::compiled(agent)
                        .expect("compiled")
                        .account_kinds
                        .contains(&kind),
                    "{} {kind:?}",
                    agent.name()
                );
            }
        }
    }

    #[test]
    fn default_is_built_in_and_shared() {
        let agent = AgentId::CLAUDE;
        assert_eq!(
            AgentAccount::added(
                AgentAccountId::default_account(),
                agent,
                person("p1"),
                label("x"),
                AccountKind::Folder
            ),
            Err(AccountError::DefaultIsBuiltIn)
        );
        assert_eq!(
            AgentAccount::added(id(), agent, person("p1"), label("x"), AccountKind::Default),
            Err(AccountError::DefaultIsBuiltIn)
        );
        let default = AgentAccount::default_of(agent, label("Default"));
        assert_eq!(default.owner(), None);
    }

    #[test]
    fn an_added_account_records_its_owner() {
        let agent = nessa_types::agents::vendors::ids()
            .find(|agent| {
                nessa_types::agents::vendors::compiled(*agent)
                    .expect("compiled")
                    .account_kinds
                    .contains(&AccountKind::Folder)
            })
            .expect("an agent with folder accounts");
        let work = AgentAccount::added(
            id(),
            agent,
            person("p1"),
            label("Work"),
            AccountKind::Folder,
        )
        .expect("folder account");
        assert_eq!(work.owner(), Some(&person("p1")));
        assert_eq!(work.presence(), AccountPresence::Active);
    }

    #[test]
    fn labels_are_trimmed_bounded_and_printable() {
        assert_eq!(label("  Work ").as_str(), "Work");
        assert_eq!(AccountLabel::parse("   "), Err(AccountError::InvalidLabel));
        assert_eq!(AccountLabel::parse("a\nb"), Err(AccountError::InvalidLabel));
        assert!(AccountLabel::parse(&"é".repeat(40)).is_ok());
        assert_eq!(
            AccountLabel::parse(&"é".repeat(41)),
            Err(AccountError::InvalidLabel)
        );
    }
}
