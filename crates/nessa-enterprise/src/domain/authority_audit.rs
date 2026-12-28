use super::view::AuthorityRotation;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_deployment_core::Epoch;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Operator(String);

impl Operator {
    pub(crate) fn named(text: &str) -> Self {
        Self(text.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct AuditNumber(u64);

impl AuditNumber {
    pub const FIRST: Self = Self(1);

    pub fn new(value: u64) -> Option<Self> {
        (value > 0).then_some(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }

    fn of_position(index: usize) -> Self {
        Self(u64::try_from(index).unwrap_or(u64::MAX).saturating_add(1))
    }

    fn position(self) -> usize {
        usize::try_from(self.0.saturating_sub(1)).unwrap_or(usize::MAX)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NotMade {
    Moved,
    Deposed,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthorityEvent {
    RotationAsked {
        from: DeviceKey,
    },
    KeyRotated {
        asked: AuditNumber,
        epoch: Epoch,
        rotation: AuthorityRotation,
        before: u64,
        after: u64,
    },
    RotationNotMade {
        asked: AuditNumber,
        reason: NotMade,
    },
    RotationFound {
        asked: Option<AuditNumber>,
        epoch: Option<Epoch>,
        rotation: AuthorityRotation,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityAppend {
    initiator: Option<Operator>,
    event: AuthorityEvent,
}

impl AuthorityAppend {
    pub fn new(initiator: Option<Operator>, event: AuthorityEvent) -> Self {
        Self { initiator, event }
    }

    pub fn asked(initiator: Operator, from: DeviceKey) -> Self {
        Self::new(Some(initiator), AuthorityEvent::RotationAsked { from })
    }

    pub fn initiator(&self) -> Option<&Operator> {
        self.initiator.as_ref()
    }

    pub fn event(&self) -> &AuthorityEvent {
        &self.event
    }

    fn settles(&self) -> Option<AuditNumber> {
        match &self.event {
            AuthorityEvent::RotationAsked { .. } => None,
            AuthorityEvent::KeyRotated { asked, .. }
            | AuthorityEvent::RotationNotMade { asked, .. } => Some(*asked),
            AuthorityEvent::RotationFound { asked, .. } => *asked,
        }
    }

    fn rotation(&self) -> Option<&AuthorityRotation> {
        match &self.event {
            AuthorityEvent::KeyRotated { rotation, .. }
            | AuthorityEvent::RotationFound { rotation, .. } => Some(rotation),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityAuditEntry {
    at_ms: u64,
    append: AuthorityAppend,
}

impl AuthorityAuditEntry {
    pub fn stamped(append: AuthorityAppend, at_ms: u64) -> Self {
        Self { at_ms, append }
    }

    pub fn at_ms(&self) -> u64 {
        self.at_ms
    }

    pub fn initiator(&self) -> Option<&Operator> {
        self.append.initiator()
    }

    pub fn event(&self) -> &AuthorityEvent {
        self.append.event()
    }

    pub fn append(&self) -> &AuthorityAppend {
        &self.append
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImpossibleAuthorityAudit(pub &'static str);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AuthorityHistory {
    entries: Vec<AuthorityAuditEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RotationAsk {
    pub number: AuditNumber,
    pub from: DeviceKey,
    pub initiator: Operator,
}

impl AuthorityHistory {
    pub fn restored(entries: Vec<AuthorityAuditEntry>) -> Result<Self, ImpossibleAuthorityAudit> {
        let mut history = Self::default();
        for entry in entries {
            history.append(entry)?;
        }
        Ok(history)
    }

    pub fn entries(&self) -> &[AuthorityAuditEntry] {
        &self.entries
    }

    pub fn next_number(&self) -> AuditNumber {
        AuditNumber::of_position(self.entries.len())
    }

    pub fn append(
        &mut self,
        entry: AuthorityAuditEntry,
    ) -> Result<AuditNumber, ImpossibleAuthorityAudit> {
        self.admits(&entry.append)?;
        let number = self.next_number();
        self.entries.push(entry);
        Ok(number)
    }

    pub fn admits(&self, entry: &AuthorityAppend) -> Result<(), ImpossibleAuthorityAudit> {
        let refuse = |why| Err(ImpossibleAuthorityAudit(why));
        if let AuthorityEvent::KeyRotated { before, after, .. } = &entry.event {
            if after <= before {
                return refuse("a rotation moves the keyring forward");
            }
        }
        if let Some(rotation) = entry.rotation() {
            if rotation.from == rotation.to {
                return refuse("a rotation replaces its key with another");
            }
            if self.audited(rotation) {
                return refuse("a rotation is audited once");
            }
        }
        let ask = match entry.settles() {
            Some(number) => match self.open_ask(number) {
                Some(ask) => Some(ask),
                None => return refuse("a settlement names an earlier open ask"),
            },
            None => None,
        };
        match (&entry.event, ask) {
            (AuthorityEvent::RotationAsked { .. }, _) if entry.initiator.is_none() => {
                refuse("an ask names its operator")
            }
            (AuthorityEvent::RotationAsked { .. }, _) => Ok(()),
            (AuthorityEvent::RotationFound { asked: None, .. }, _) if entry.initiator.is_some() => {
                refuse("a rotation found with no ask names no operator")
            }
            (AuthorityEvent::RotationFound { asked: None, .. }, _) => Ok(()),
            (_, Some(ask)) if entry.initiator.as_ref() != Some(&ask.initiator) => {
                refuse("a settlement keeps its ask's operator")
            }
            (
                AuthorityEvent::KeyRotated { rotation, .. }
                | AuthorityEvent::RotationFound { rotation, .. },
                Some(ask),
            ) if rotation.from != ask.from => refuse("a rotation starts from the key its ask read"),
            _ => Ok(()),
        }
    }

    fn audited(&self, rotation: &AuthorityRotation) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.append.rotation())
            .any(|kept| kept.from == rotation.from)
    }

    fn settled(&self) -> BTreeSet<AuditNumber> {
        self.entries
            .iter()
            .filter_map(|entry| entry.append.settles())
            .collect()
    }

    fn open_ask(&self, number: AuditNumber) -> Option<RotationAsk> {
        if self.settled().contains(&number) {
            return None;
        }
        let entry = self.entries.get(number.position())?;
        match (entry.event(), entry.initiator()) {
            (AuthorityEvent::RotationAsked { from }, Some(initiator)) => Some(RotationAsk {
                number,
                from: *from,
                initiator: initiator.clone(),
            }),
            _ => None,
        }
    }

    pub fn open_asks(&self) -> Vec<RotationAsk> {
        let settled = self.settled();
        self.entries
            .iter()
            .enumerate()
            .map(|(index, _)| AuditNumber::of_position(index))
            .filter(|number| !settled.contains(number))
            .filter_map(|number| self.open_ask(number))
            .collect()
    }

    pub fn reconcile(
        &self,
        kept: &[AuthorityRotation],
    ) -> Result<Vec<AuthorityAppend>, ImpossibleAuthorityAudit> {
        let mut next = self.clone();
        let mut planned = Vec::new();
        let mut push = |next: &mut Self, append: AuthorityAppend| {
            next.append(AuthorityAuditEntry::stamped(append.clone(), 0))?;
            planned.push(append);
            Ok::<(), ImpossibleAuthorityAudit>(())
        };
        for rotation in kept {
            if next.audited(rotation) {
                continue;
            }
            let ask = next
                .open_asks()
                .into_iter()
                .rfind(|ask| ask.from == rotation.from);
            let append = AuthorityAppend::new(
                ask.as_ref().map(|ask| ask.initiator.clone()),
                AuthorityEvent::RotationFound {
                    asked: ask.map(|ask| ask.number),
                    epoch: None,
                    rotation: *rotation,
                },
            );
            push(&mut next, append)?;
        }
        for ask in next.open_asks() {
            let append = AuthorityAppend::new(
                Some(ask.initiator),
                AuthorityEvent::RotationNotMade {
                    asked: ask.number,
                    reason: NotMade::Deposed,
                },
            );
            push(&mut next, append)?;
        }
        Ok(planned)
    }
}
