use super::{Admission, Begun, Lifetime, OpenSetup};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SignInCause {
    Cancelled,
    Expired,
    NotAllowed,
    Refused,
    Unreachable,
    UnknownAddress,
    NoAccess,
    NotSaved,
    NotRecorded,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AwsAccount {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum SignInStage {
    Opening,
    Waiting {
        url: String,
    },
    Finishing,
    Account {
        accounts: Vec<AwsAccount>,
        truncated: bool,
    },
    Role {
        account: AwsAccount,
        roles: Vec<String>,
        truncated: bool,
    },
    Saving,
    Done {
        profile: String,
    },
    Failed(SignInCause),
}

impl SignInStage {
    pub fn is_over(&self) -> bool {
        matches!(self, Self::Done { .. } | Self::Failed(_))
    }

    fn leads_to(&self, next: &Self) -> bool {
        match (self, next) {
            (Self::Saving, Self::Failed(cause)) => {
                matches!(cause, SignInCause::NotSaved | SignInCause::NotRecorded)
            }
            (Self::Done { .. } | Self::Failed(_), _) => false,
            (_, Self::Failed(_))
            | (Self::Opening, Self::Waiting { .. })
            | (Self::Waiting { .. }, Self::Finishing)
            | (Self::Finishing, Self::Account { .. } | Self::Role { .. } | Self::Saving)
            | (Self::Account { .. } | Self::Role { .. }, Self::Finishing)
            | (Self::Saving, Self::Done { .. }) => true,
            _ => false,
        }
    }

    pub fn takes(&self, account: &str, role: Option<&str>) -> bool {
        match (self, role) {
            (Self::Account { accounts, .. }, None) => {
                accounts.iter().any(|known| known.id == account)
            }
            (
                Self::Role {
                    account: held,
                    roles,
                    ..
                },
                Some(role),
            ) => held.id == account && roles.iter().any(|known| known == role),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SignIns {
    attempts: OpenSetup,
    stage: Option<SignInStage>,
}

impl SignIns {
    pub fn of(life: Lifetime) -> Self {
        Self {
            attempts: OpenSetup::of(life),
            stage: None,
        }
    }

    pub fn current(&self) -> Option<(u64, &SignInStage)> {
        Some((self.attempts.open()?, self.stage.as_ref()?))
    }

    pub fn is_saving(&self) -> bool {
        self.stage == Some(SignInStage::Saving)
    }

    pub fn begin(self) -> (Self, u64) {
        let (attempts, Begun { setup, .. }) = self.attempts.begin();
        (
            Self {
                attempts,
                stage: Some(SignInStage::Opening),
            },
            setup,
        )
    }

    pub fn moved(self, attempt: u64, next: SignInStage) -> Result<Self, Self> {
        let ours = self.attempts.admits(attempt) == Admission::Taken;
        let leads = self
            .stage
            .as_ref()
            .is_some_and(|stage| stage.leads_to(&next));
        if ours && leads {
            Ok(Self {
                stage: Some(next),
                ..self
            })
        } else {
            Err(self)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    fn ada() -> AwsAccount {
        AwsAccount {
            id: "111122223333".to_owned(),
            name: "Ada".to_owned(),
        }
    }

    fn stages() -> Vec<SignInStage> {
        vec![
            SignInStage::Waiting {
                url: "https://aws".to_owned(),
            },
            SignInStage::Finishing,
            SignInStage::Account {
                accounts: vec![ada()],
                truncated: false,
            },
            SignInStage::Role {
                truncated: false,
                account: ada(),
                roles: vec!["Admin".to_owned()],
            },
            SignInStage::Saving,
            SignInStage::Done {
                profile: "ada".to_owned(),
            },
            SignInStage::Failed(SignInCause::Cancelled),
            SignInStage::Failed(SignInCause::NotSaved),
            SignInStage::Failed(SignInCause::NotRecorded),
        ]
    }

    #[derive(Clone, Eq, Hash, PartialEq)]
    struct Walk {
        signs: SignIns,
        begun: u8,
        over: BTreeSet<u64>,
        committed: BTreeSet<u64>,
    }

    #[test]
    fn spec_awssign_002_only_the_newest_attempt_moves_and_one_that_is_over_stays_over() {
        let start = Walk {
            signs: SignIns::of(Lifetime::new(0)),
            begun: 0,
            over: BTreeSet::new(),
            committed: BTreeSet::new(),
        };
        let mut seen = HashSet::from([start.clone()]);
        let mut queue = vec![start];
        while let Some(walk) = queue.pop() {
            let mut next = Vec::new();
            if walk.begun < 3 {
                let (signs, attempt) = walk.signs.clone().begin();
                assert_eq!(signs.current().map(|(held, _)| held), Some(attempt));
                next.push(Walk {
                    signs,
                    begun: walk.begun + 1,
                    ..walk.clone()
                });
            }
            for attempt in 0..=u64::from(walk.begun) + 1 {
                for stage in stages() {
                    let newest = walk.signs.current().map(|(held, _)| held);
                    match walk.signs.clone().moved(attempt, stage.clone()) {
                        Err(unmoved) => assert!(unmoved == walk.signs),
                        Ok(signs) => {
                            assert_eq!(newest, Some(attempt), "an old attempt moved");
                            assert!(!walk.over.contains(&attempt), "it moved after its end");
                            let mut to = Walk {
                                signs,
                                ..walk.clone()
                            };
                            if stage == SignInStage::Saving {
                                to.committed.insert(attempt);
                            }
                            if matches!(stage, SignInStage::Done { .. }) {
                                assert!(walk.committed.contains(&attempt), "done, never saved");
                            }
                            if stage == SignInStage::Failed(SignInCause::Cancelled) {
                                assert!(!walk.committed.contains(&attempt), "cancelled a save");
                            }
                            if stage.is_over() {
                                to.over.insert(attempt);
                            }
                            next.push(to);
                        }
                    }
                }
            }
            for walk in next {
                if seen.insert(walk.clone()) {
                    queue.push(walk);
                }
            }
        }
        assert!(seen.len() > 100, "{}", seen.len());
    }

    #[test]
    fn spec_awssign_006_only_what_was_shown_can_be_chosen() {
        let stages = stages();
        let (account, role) = (&stages[2], &stages[3]);
        assert!(account.takes("111122223333", None));
        assert!(!account.takes("111122223333", Some("Admin")));
        assert!(!account.takes("999999999999", None));
        assert!(role.takes("111122223333", Some("Admin")));
        assert!(!role.takes("111122223333", Some("Root")));
        assert!(!role.takes("999999999999", Some("Admin")));
        assert!(!role.takes("111122223333", None));
        assert!(!SignInStage::Finishing.takes("111122223333", None));
    }
}
