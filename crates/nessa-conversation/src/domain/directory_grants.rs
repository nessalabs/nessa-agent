pub const MAX_DIRECTORY_PATH_BYTES: usize = 4096;
pub const MAX_DIRECTORY_RULES: usize = 16;
pub const MAX_DIRECTORY_PROGRAM_BYTES: usize = 128;
pub const MAX_DIRECTORY_ARGV_ITEMS: usize = 8;
pub const MAX_DIRECTORY_ARGV_PATTERN_BYTES: usize = 128;
pub const MAX_DIRECTORY_SELECTOR_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectorySubjectKind {
    Principal,
    Receiver,
    Project,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectorySubject {
    kind: DirectorySubjectKind,
    id: Box<str>,
}

impl DirectorySubject {
    pub fn new(kind: DirectorySubjectKind, id: String) -> Result<Self, InvalidDirectoryGrant> {
        if !selector_valid(&id) {
            return Err(InvalidDirectoryGrant);
        }
        Ok(Self {
            kind,
            id: id.into_boxed_str(),
        })
    }

    pub fn kind(&self) -> DirectorySubjectKind {
        self.kind
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryResource {
    environment: Box<str>,
    canonical_path: Box<str>,
}

impl DirectoryResource {
    pub fn from_canonical(
        environment: String,
        canonical_path: String,
    ) -> Result<Self, InvalidDirectoryGrant> {
        if !selector_valid(&environment) || !valid_text(&canonical_path, MAX_DIRECTORY_PATH_BYTES) {
            return Err(InvalidDirectoryGrant);
        }
        Ok(Self {
            environment: environment.into_boxed_str(),
            canonical_path: canonical_path.into_boxed_str(),
        })
    }

    pub fn environment(&self) -> &str {
        &self.environment
    }

    pub fn canonical_path(&self) -> &str {
        &self.canonical_path
    }
}

pub(crate) fn selector_valid(value: &str) -> bool {
    valid_text(value, MAX_DIRECTORY_SELECTOR_BYTES)
}

fn valid_text(value: &str, bound: usize) -> bool {
    !value.trim().is_empty() && value.len() <= bound && !value.chars().any(char::is_control)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryCapability {
    Read,
    Write,
    Exec,
}

impl DirectoryCapability {
    fn bit(self) -> u8 {
        match self {
            Self::Read => 1,
            Self::Write => 2,
            Self::Exec => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectoryCapabilities(u8);

impl DirectoryCapabilities {
    pub fn new(values: &[DirectoryCapability]) -> Result<Self, InvalidDirectoryGrant> {
        let bits = values.iter().fold(0, |bits, one| bits | one.bit());
        Self::from_bits(bits)
    }

    pub(crate) fn from_bits(bits: u8) -> Result<Self, InvalidDirectoryGrant> {
        if (1..=7).contains(&bits) {
            Ok(Self(bits))
        } else {
            Err(InvalidDirectoryGrant)
        }
    }

    pub fn contains(self, one: DirectoryCapability) -> bool {
        self.0 & one.bit() != 0
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub(crate) fn facts(self) -> [bool; 3] {
        [self.0 & 1 != 0, self.0 & 2 != 0, self.0 & 4 != 0]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryRuleEffect {
    Allow,
    Deny,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryCommandRule {
    effect: DirectoryRuleEffect,
    program: Box<str>,
    argv: Box<[Box<str>]>,
}

impl DirectoryCommandRule {
    pub fn new(
        effect: DirectoryRuleEffect,
        program: String,
        argv: Vec<String>,
    ) -> Result<Self, InvalidDirectoryGrant> {
        if !valid_directory_program(&program)
            || argv.len() > MAX_DIRECTORY_ARGV_ITEMS
            || argv.iter().any(|part| {
                part.len() > MAX_DIRECTORY_ARGV_PATTERN_BYTES || part.chars().any(char::is_control)
            })
        {
            return Err(InvalidDirectoryGrant);
        }
        Ok(Self {
            effect,
            program: program.into_boxed_str(),
            argv: compact_argv(argv),
        })
    }

    pub fn effect(&self) -> DirectoryRuleEffect {
        self.effect
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn argv(&self) -> &[Box<str>] {
        &self.argv
    }
}

pub(crate) fn valid_directory_program(value: &str) -> bool {
    valid_text(value, MAX_DIRECTORY_PROGRAM_BYTES) && !value.contains(['/', '\\'])
}

pub(crate) fn compact_argv(values: Vec<String>) -> Box<[Box<str>]> {
    values.into_iter().map(String::into_boxed_str).collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryGrant {
    capabilities: DirectoryCapabilities,
    command_rules: Box<[DirectoryCommandRule]>,
}

impl DirectoryGrant {
    pub fn new(
        capabilities: DirectoryCapabilities,
        command_rules: Vec<DirectoryCommandRule>,
    ) -> Result<Self, InvalidDirectoryGrant> {
        if command_rules.len() > MAX_DIRECTORY_RULES {
            return Err(InvalidDirectoryGrant);
        }
        Ok(Self {
            capabilities,
            command_rules: command_rules.into_boxed_slice(),
        })
    }

    pub fn capabilities(&self) -> DirectoryCapabilities {
        self.capabilities
    }

    pub fn command_rules(&self) -> &[DirectoryCommandRule] {
        &self.command_rules
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidDirectoryGrant;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DirectoryConstraint {
    Live {
        resource: DirectoryResource,
        grant: DirectoryGrant,
        revision: i64,
    },
    Revoked {
        revision: i64,
    },
}

impl DirectoryConstraint {
    pub fn revision(&self) -> i64 {
        match self {
            Self::Live { revision, .. } | Self::Revoked { revision } => *revision,
        }
    }
}

#[cfg(test)]
mod retained_capacity_tests {
    use super::*;

    fn spare(text: &str) -> String {
        let mut retained = String::with_capacity(16_384);
        retained.push_str(text);
        retained
    }

    #[test]
    fn directory_value_objects_discard_spare_input_allocations() {
        let subject = DirectorySubject::new(DirectorySubjectKind::Principal, spare("id")).unwrap();
        assert_eq!(subject.id.into_string().capacity(), 2);

        let resource = DirectoryResource::from_canonical(spare("host"), spare("/fixture")).unwrap();
        assert_eq!(resource.environment.into_string().capacity(), 4);
        assert_eq!(resource.canonical_path.into_string().capacity(), 8);

        let mut args = Vec::with_capacity(256);
        args.push(spare("arg"));
        let mut rules = Vec::with_capacity(256);
        rules.push(
            DirectoryCommandRule::new(DirectoryRuleEffect::Allow, spare("program"), args).unwrap(),
        );
        let rights = DirectoryCapabilities::new(&[DirectoryCapability::Exec]).unwrap();
        let grant = DirectoryGrant::new(rights, rules).unwrap();
        let mut rules = grant.command_rules.into_vec();
        assert_eq!(rules.capacity(), 1);
        let rule = rules.pop().unwrap();
        assert_eq!(rule.program.into_string().capacity(), 7);
        let mut args = rule.argv.into_vec();
        assert_eq!(args.capacity(), 1);
        assert_eq!(args.pop().unwrap().into_string().capacity(), 3);
    }
}
