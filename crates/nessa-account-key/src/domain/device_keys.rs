use nessa_cloud_sealing::{
    public_half, signing_half, Entropy, SealingProblem, SealingSecret, SigningSecret,
};

use super::DeviceCard;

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

    pub fn card(&self, device: &str) -> Result<DeviceCard, SealingProblem> {
        Ok(DeviceCard {
            device: device.to_owned(),
            sealing: public_half(&self.sealing)?,
            signing: signing_half(&self.signing),
        })
    }
}
