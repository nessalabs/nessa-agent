use crate::{s3::Object, transport::SendError};

#[derive(Clone, Eq, PartialEq)]
pub struct Presigned {
    pub url: String,
    pub expires_at_ms: u64,
}

impl std::fmt::Debug for Presigned {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Presigned")
            .field("url", &"<signed>")
            .field("expires_at_ms", &self.expires_at_ms)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum S3Error {
    Send(SendError),
    Refused { status: u16 },
    Key(String),
}

impl std::fmt::Display for S3Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Send(error) => write!(formatter, "the bucket was not reached: {error:?}"),
            Self::Refused { status } => write!(formatter, "the bucket answered {status}"),
            Self::Key(key) => write!(formatter, "{key:?} is not an object key"),
        }
    }
}

impl std::error::Error for S3Error {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ServerSideEncryption {
    Aes256,
    AwsKms { key_id: String },
}

impl ServerSideEncryption {
    pub fn from_env_vars(read: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, String> {
        let trimmed = |name: &str| {
            read(name)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let sse = trimmed("NESSA_ARTIFACT_SSE");
        let kms_key = trimmed("NESSA_ARTIFACT_KMS_KEY_ID");
        match (sse.as_deref(), kms_key) {
            (None, None) => Ok(None),
            (None, Some(key_id)) => Ok(Some(Self::AwsKms { key_id })),
            (Some(mode), key) if mode.eq_ignore_ascii_case("aes256") => {
                if key.is_some() {
                    return Err(
                        "NESSA_ARTIFACT_KMS_KEY_ID cannot be set when NESSA_ARTIFACT_SSE=AES256"
                            .into(),
                    );
                }
                Ok(Some(Self::Aes256))
            }
            (Some(mode), Some(key_id)) if mode.eq_ignore_ascii_case("aws:kms") => {
                Ok(Some(Self::AwsKms { key_id }))
            }
            (Some(mode), None) if mode.eq_ignore_ascii_case("aws:kms") => {
                Err("NESSA_ARTIFACT_KMS_KEY_ID must be set when NESSA_ARTIFACT_SSE=aws:kms".into())
            }
            (Some(other), _) => Err(format!(
                "unsupported NESSA_ARTIFACT_SSE value {other:?}; expected AES256 or aws:kms"
            )),
        }
    }

    pub(crate) fn headers(&self) -> Vec<(&'static str, &str)> {
        match self {
            Self::Aes256 => vec![("x-amz-server-side-encryption", "AES256")],
            Self::AwsKms { key_id } => vec![
                ("x-amz-server-side-encryption", "aws:kms"),
                (
                    "x-amz-server-side-encryption-aws-kms-key-id",
                    key_id.as_str(),
                ),
            ],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListPage {
    pub objects: Vec<Object>,
    pub next: Option<String>,
}

impl ListPage {
    pub(crate) fn size_of(&self, key: &str) -> Option<u64> {
        self.objects
            .first()
            .filter(|first| first.key == key)
            .map(|first| first.size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_from_env_vars_handles_none_aes256_kms_and_rejects_invalid() {
        assert_eq!(ServerSideEncryption::from_env_vars(|_| None), Ok(None));
        assert_eq!(
            ServerSideEncryption::from_env_vars(|k| match k {
                "NESSA_ARTIFACT_SSE" => Some("AES256".into()),
                _ => None,
            }),
            Ok(Some(ServerSideEncryption::Aes256))
        );
        assert_eq!(
            ServerSideEncryption::from_env_vars(|k| match k {
                "NESSA_ARTIFACT_SSE" => Some("aws:kms".into()),
                "NESSA_ARTIFACT_KMS_KEY_ID" => Some("arn:aws:kms:us-east-1:123:key/abc".into()),
                _ => None,
            }),
            Ok(Some(ServerSideEncryption::AwsKms {
                key_id: "arn:aws:kms:us-east-1:123:key/abc".into()
            }))
        );
        assert_eq!(
            ServerSideEncryption::from_env_vars(|k| match k {
                "NESSA_ARTIFACT_KMS_KEY_ID" => Some("key-1".into()),
                _ => None,
            }),
            Ok(Some(ServerSideEncryption::AwsKms {
                key_id: "key-1".into()
            }))
        );
        assert!(ServerSideEncryption::from_env_vars(|k| match k {
            "NESSA_ARTIFACT_SSE" => Some("aws:kms".into()),
            _ => None,
        })
        .is_err());
        assert!(ServerSideEncryption::from_env_vars(|k| match k {
            "NESSA_ARTIFACT_SSE" => Some("AES256".into()),
            "NESSA_ARTIFACT_KMS_KEY_ID" => Some("key-1".into()),
            _ => None,
        })
        .is_err());
        assert!(ServerSideEncryption::from_env_vars(|k| match k {
            "NESSA_ARTIFACT_SSE" => Some("invalid".into()),
            _ => None,
        })
        .is_err());
    }
}
