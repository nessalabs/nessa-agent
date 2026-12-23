use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    KeyRefused,
    AccountInactive,
    BillingAddress,
    Quota,
    NoRoom,
    NotFound,
    Duplicate,
    FilesystemInUse,
    FilesystemElsewhere,
    Invalid,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refused {
    pub status: u16,
    pub code: String,
    pub message: String,
}

impl Refused {
    pub fn reason(&self) -> Reason {
        match (self.status, self.code.as_str()) {
            (_, "global/invalid-api-key") | (401, _) => Reason::KeyRefused,
            (_, "global/account-inactive") => Reason::AccountInactive,
            (_, "global/invalid-address") => Reason::BillingAddress,
            (_, "global/quota-exceeded") => Reason::Quota,
            (_, "instance-operations/launch/insufficient-capacity") => Reason::NoRoom,
            (_, "instance-operations/launch/file-system-in-wrong-region") => {
                Reason::FilesystemElsewhere
            }
            (_, "filesystems/filesystem-in-use") => Reason::FilesystemInUse,
            (_, "global/duplicate") => Reason::Duplicate,
            (_, "global/invalid-parameters") => Reason::Invalid,
            (_, "global/object-does-not-exist" | "global/not-found") | (404, _) => Reason::NotFound,
            _ => Reason::Other,
        }
    }
}

impl Refused {
    pub(crate) fn is_settled(&self) -> bool {
        matches!(
            self.reason(),
            Reason::KeyRefused
                | Reason::AccountInactive
                | Reason::BillingAddress
                | Reason::Quota
                | Reason::NoRoom
        )
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {} {}", self.status, self.code, self.message)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LambdaError {
    NotDone(String),
    MaybeDone(String),
    Refused(Refused),
}

impl fmt::Display for LambdaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotDone(why) => write!(formatter, "nothing was changed: {why}"),
            Self::MaybeDone(why) => write!(formatter, "it may have happened: {why}"),
            Self::Refused(refused) => write!(formatter, "Lambda refused: {refused}"),
        }
    }
}

impl std::error::Error for LambdaError {}
