use super::IdentityError;

pub const MAX_LABEL_BYTES: usize = 63;

fn validate(value: String, field: &'static str) -> Result<Box<str>, IdentityError> {
    if value.is_empty() {
        return Err(IdentityError::Empty { field });
    }
    if value.len() > MAX_LABEL_BYTES {
        return Err(IdentityError::TooLong { field });
    }
    let bytes = value.as_bytes();
    let allowed = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-';
    if !bytes.iter().all(allowed) || bytes[0] == b'-' || bytes[bytes.len() - 1] == b'-' {
        return Err(IdentityError::NotALabel { field });
    }
    Ok(value.into_boxed_str())
}

macro_rules! label {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(Box<str>);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, IdentityError> {
                validate(value.into(), $field).map(Self)
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

label!(CellId, "cell id");
label!(DeploymentId, "deployment id");
label!(SlotId, "slot id");

impl DeploymentId {
    pub fn replica_name(&self) -> String {
        format!("{}.replicas.nessa.internal", self.0)
    }
}
