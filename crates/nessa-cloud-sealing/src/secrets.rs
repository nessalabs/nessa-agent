use std::fmt;

use zeroize::Zeroizing;

use crate::SealingProblem;

pub trait Entropy: Send + Sync {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem>;
}

macro_rules! secret {
    ($name:ident) => {
        #[derive(Clone)]
        pub struct $name(Zeroizing<[u8; 32]>);

        impl $name {
            pub fn random(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
                let mut bytes = Zeroizing::new([0u8; 32]);
                entropy.fill(bytes.as_mut())?;
                Ok(Self(bytes))
            }

            pub fn from_bytes(bytes: Zeroizing<[u8; 32]>) -> Self {
                Self(bytes)
            }

            pub fn read(bytes: &[u8]) -> Result<Self, SealingProblem> {
                let mut held = Zeroizing::new([0u8; 32]);
                if bytes.len() != held.len() {
                    return Err(SealingProblem::Malformed);
                }
                held.copy_from_slice(bytes);
                Ok(Self(held))
            }

            pub fn expose(&self) -> &[u8; 32] {
                &self.0
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str(concat!(stringify!($name), "(..)"))
            }
        }
    };
}

secret!(AccountSecret);
secret!(ArtifactSecret);
secret!(SealingSecret);
secret!(SigningSecret);
secret!(ApprovalNonce);
