use nessa_copies_core::artifact::{CopyFact, CopyStep};
use nessa_copies_core::standing::{Phase, Standing};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountStanding {
    pub account: String,
    pub person: String,
    pub revision: u64,
    pub standing: Standing,
    pub start_request: String,
    pub last_copied_at_ms: Option<u64>,
}

impl AccountStanding {
    pub fn off(account: &str) -> Self {
        Self {
            account: account.to_owned(),
            person: String::new(),
            revision: 0,
            standing: Standing::OFF,
            start_request: String::new(),
            last_copied_at_ms: None,
        }
    }

    pub fn is_off(&self) -> bool {
        self.standing.phase == Phase::Off
    }

    pub fn copies(&self) -> bool {
        matches!(self.standing.phase, Phase::Starting | Phase::On)
    }

    pub fn copies_for_another(&self, person: &str) -> bool {
        self.copies() && self.person != person
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactsChange {
    Keep,
    ForgetWhatTheySay,
    ForgetCopies,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByPerson {
    pub organization: String,
    pub principal: String,
    pub credential: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum By {
    Person(ByPerson),
    Gateway,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Asked,
    SignedOut,
    OtherAccount,
    NotSignedIn,
    LeftOut,
    ArtifactGone,
    CloudAnswered,
    StoppedElsewhere,
    StartedElsewhere,
    Refused(&'static str),
}

impl Cause {
    pub fn text(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::SignedOut => "signed_out",
            Self::OtherAccount => "other_account",
            Self::NotSignedIn => "not_signed_in",
            Self::LeftOut => "left_out",
            Self::ArtifactGone => "artifact_gone",
            Self::CloudAnswered => "cloud_answered",
            Self::StoppedElsewhere => "stopped_elsewhere",
            Self::StartedElsewhere => "started_elsewhere",
            Self::Refused(code) => code,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyNote {
    pub by: By,
    pub cause: Cause,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyEvent {
    pub account: Option<String>,
    pub artifact: Option<String>,
    pub asked: Option<String>,
    pub before: String,
    pub after: String,
    pub cause: String,
    pub principal: Option<String>,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub account: Option<String>,
    pub artifact: Option<String>,
    pub asked: Option<&'static str>,
    pub note: CopyNote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRequest {
    pub principal: String,
    pub request: String,
    pub what: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingChange {
    pub to: AccountStanding,
    pub facts: FactsChange,
    pub note: CopyNote,
    pub request: Option<CopyRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub artifact: String,
    pub key: Option<String>,
    pub fact: CopyFact,
    pub left_out: bool,
    pub version: u64,
}

impl Item {
    pub fn new(artifact: &str) -> Self {
        Self {
            artifact: artifact.to_owned(),
            key: None,
            fact: CopyFact::default(),
            left_out: false,
            version: 0,
        }
    }

    pub fn says_nothing(&self) -> bool {
        self.key.is_none() && self.fact == CopyFact::default() && !self.left_out
    }

    pub fn wanted(&self, change: Option<u64>) -> Option<u64> {
        change.filter(|_| !self.left_out)
    }

    pub fn next(&self, change: Option<u64>) -> CopyStep {
        let wanted = self.wanted(change);
        match self.fact.next(wanted) {
            CopyStep::Rest if wanted.is_none() && self.key.is_some() => CopyStep::Remove,
            step => step,
        }
    }
}
