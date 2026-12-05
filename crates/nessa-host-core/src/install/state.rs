use super::VersionName;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostState {
    pub machine: String,
    pub current: Option<VersionName>,
    pub previous: Option<VersionName>,
    pub pending: Option<VersionName>,
}

impl HostState {
    pub fn empty(machine: String) -> Self {
        Self {
            machine,
            current: None,
            previous: None,
            pending: None,
        }
    }

    pub fn reserving(&self, version: VersionName) -> Self {
        Self {
            pending: Some(version),
            ..self.clone()
        }
    }

    pub fn unreserved(&self) -> Self {
        Self {
            pending: None,
            ..self.clone()
        }
    }

    pub fn committing(&self, version: VersionName) -> Self {
        Self {
            machine: self.machine.clone(),
            previous: self.current.clone(),
            current: Some(version),
            pending: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Data {
    Absent,
    Unmarked,
    At(VersionName),
}

impl Data {
    pub fn is_at(&self, version: Option<&VersionName>) -> bool {
        match (self, version) {
            (Data::At(at), Some(version)) => at == version,
            (Data::Absent, None) => true,
            _ => false,
        }
    }
}
