use nessa_workflows_core::workflow::StepId;

const MOST_BYTES: usize = 64;

fn plain(id: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
    !id.is_empty() && id.len() <= MOST_BYTES && id.bytes().all(allowed)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Owner {
    pub organization: String,
    pub person: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct By {
    pub who: String,
    pub request: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkflowId(String);

impl WorkflowId {
    pub fn new(id: impl Into<String>) -> Option<Self> {
        let id = id.into();
        plain(&id).then_some(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RunId(String);

impl RunId {
    pub fn new(id: impl Into<String>) -> Option<Self> {
        let id = id.into();
        plain(&id).then_some(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorkName {
    pub run: RunId,
    pub step: StepId,
    pub tries: u32,
}
