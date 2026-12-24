use nessa_contract_work::shapes::IssueErrorCode;
use nessa_product_values::SharedRefusal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackerCode {
    Issue(IssueErrorCode),
    Shared(SharedRefusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackerRefused {
    pub code: TrackerCode,
    pub may_have_happened: bool,
}

impl TrackerRefused {
    pub fn before(code: impl Into<TrackerCode>) -> Self {
        Self {
            code: code.into(),
            may_have_happened: false,
        }
    }

    pub fn during(code: impl Into<TrackerCode>) -> Self {
        Self {
            code: code.into(),
            may_have_happened: true,
        }
    }
}

impl From<IssueErrorCode> for TrackerCode {
    fn from(code: IssueErrorCode) -> Self {
        Self::Issue(code)
    }
}

impl From<SharedRefusal> for TrackerCode {
    fn from(refusal: SharedRefusal) -> Self {
        Self::Shared(refusal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeRefused {
    NotAsked(SharedRefusal),
    Asked(SharedRefusal),
    NotRecorded { asked: bool },
}
