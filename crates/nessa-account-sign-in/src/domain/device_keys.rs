use nessa_cloud_sealing::{Entropy, SealingProblem, SealingSecret, SigningSecret};

#[derive(Clone, Debug)]
pub struct DeviceKeys {
    pub signing: SigningSecret,
    pub sealing: SealingSecret,
}

impl DeviceKeys {
    pub fn random(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
        Ok(Self {
            signing: SigningSecret::random(entropy)?,
            sealing: SealingSecret::random(entropy)?,
        })
    }
}
