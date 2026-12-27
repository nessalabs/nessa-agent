use nessa_cloud_contract::{KeyId, NewParcel, ParcelWay};
use nessa_cloud_sealing::{
    from_text, lock_parcel_key, open_parcel_key, parcel_statement, random_id, to_text,
    AccountKeys as KeyPairs, ArtifactSecret, ParcelPlace,
};

use super::{artifact_keys::Signed, AccountKeys};
use crate::domain::AccountKeyProblem;

#[derive(Clone, Copy, Debug)]
pub struct ParcelOf<'a> {
    pub invitation: &'a str,
    pub way: ParcelWay,
    pub giver: &'a str,
    pub receiver: &'a str,
}

pub struct ParcelKey {
    pub key: KeyId,
    pub locked_for: u32,
    pub locked: String,
    pub secret: ArtifactSecret,
}

pub enum OpenedParcel {
    With(ArtifactSecret),
    SignedWithAnOlderKey,
}

impl<'a> ParcelOf<'a> {
    pub fn place(&self) -> ParcelPlace<'a> {
        ParcelPlace {
            invitation: self.invitation,
            way: self.way,
            from: self.giver,
            to: self.receiver,
        }
    }
}

impl AccountKeys {
    pub async fn parcel_key(&self, parcel: ParcelOf<'_>) -> Result<ParcelKey, AccountKeyProblem> {
        let here = self.here(&self.holds().await?).await?;
        let place = parcel.place();
        let is_mine = place.sender() == here.line.session().account;
        if !is_mine || place.receiver() == place.sender() {
            return Err(AccountKeyProblem::NotAllowed);
        }
        let person = self.person_key(&here, place.receiver()).await?;
        let entropy = &*self.world.entropy;
        let key = random_id(entropy, "key_")?;
        let secret = ArtifactSecret::random(entropy)?;
        let sealing = &person.halves.sealing;
        Ok(ParcelKey {
            locked: lock_parcel_key(entropy, &secret, place, &key, person.version, sealing)?,
            locked_for: person.version,
            key,
            secret,
        })
    }

    pub async fn sign_parcel(
        &self,
        of: ParcelOf<'_>,
        mut parcel: NewParcel,
    ) -> Result<NewParcel, AccountKeyProblem> {
        let here = self.here(&self.holds().await?).await?;
        if of.place().sender() != here.line.session().account {
            return Err(AccountKeyProblem::NotAllowed);
        }
        parcel.signed_with = here.now.version();
        let statement = parcel_statement(of.place(), &parcel)?;
        parcel.signature = to_text(&KeyPairs::of(&here.now.own.secret)?.sign(&statement));
        Ok(parcel)
    }

    pub async fn open_parcel(
        &self,
        of: ParcelOf<'_>,
        parcel: &NewParcel,
    ) -> Result<OpenedParcel, AccountKeyProblem> {
        let here = self.here(&self.holds().await?).await?;
        let place = of.place();
        if place.receiver() != here.line.session().account {
            return Err(AccountKeyProblem::NotAllowed);
        }
        let statement = parcel_statement(place, parcel)?;
        let signature = from_text(&parcel.signature)?;
        let version = parcel.signed_with;
        match self
            .has_signed(&here, place.sender(), version, &statement, &signature)
            .await?
        {
            Signed::Yes => {}
            Signed::No => return Err(AccountKeyProblem::NotTrusted),
            Signed::WithAnOlderKey => return Ok(OpenedParcel::SignedWithAnOlderKey),
        }
        let keys = here.now.keys_of(parcel.locked_for)?;
        let (key, locked) = (&parcel.key, &parcel.locked);
        let locked_for = parcel.locked_for;
        Ok(OpenedParcel::With(open_parcel_key(
            keys.sealing_secret(),
            place,
            key,
            locked_for,
            locked,
        )?))
    }
}
