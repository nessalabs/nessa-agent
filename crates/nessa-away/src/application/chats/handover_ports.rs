use crate::domain::{AwayError, Between};
use async_trait::async_trait;
use nessa_cloud_contract::{
    Invitation, InvitationWithMissing, InvitedPerson, NewParcel, ParcelWay,
};
use nessa_cloud_sealing::{ArtifactSecret, ParcelPlace};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedInAs {
    pub account: String,
    pub device: String,
}

#[async_trait]
pub trait InvitationDesk: Send + Sync {
    async fn signed_in(&self) -> Result<Option<SignedInAs>, AwayError>;
    async fn person(&self, account: &str) -> Result<Option<InvitedPerson>, AwayError>;
    async fn named(&self, username: &str) -> Result<Option<InvitedPerson>, AwayError>;
    async fn read(&self, invitation: &str) -> Result<Option<Invitation>, AwayError>;
    async fn received(&self) -> Result<Vec<Invitation>, AwayError>;
    async fn offer(
        &self,
        invitation: &str,
        to: &str,
        parcel: &NewParcel,
    ) -> Result<InvitationWithMissing, AwayError>;
    async fn cancel(&self, invitation: &str, to: &str) -> Result<(), AwayError>;
    async fn accept(&self, invitation: &str) -> Result<(), AwayError>;
    async fn decline(&self, invitation: &str) -> Result<Invitation, AwayError>;
    async fn take_back(&self, invitation: &str) -> Result<(), AwayError>;
    async fn give_back(
        &self,
        invitation: &str,
        parcel: &NewParcel,
    ) -> Result<InvitationWithMissing, AwayError>;
    async fn say_taken(&self, invitation: &str, key: &str) -> Result<(), AwayError>;
    async fn put_part(
        &self,
        invitation: &str,
        way: ParcelWay,
        digest: &str,
        sealed: Vec<u8>,
    ) -> Result<(), AwayError>;
    async fn part(
        &self,
        invitation: &str,
        way: ParcelWay,
        digest: &str,
    ) -> Result<Vec<u8>, AwayError>;
}

pub struct ParcelLock {
    pub key: String,
    pub locked_for: u32,
    pub locked: String,
    pub secret: ArtifactSecret,
}

#[async_trait]
pub trait ParcelKeys: Send + Sync {
    async fn lock(&self, of: ParcelPlace<'_>) -> Result<ParcelLock, AwayError>;
    async fn sign(&self, of: ParcelPlace<'_>, parcel: NewParcel) -> Result<NewParcel, AwayError>;
    async fn open(
        &self,
        of: ParcelPlace<'_>,
        parcel: &NewParcel,
    ) -> Result<ArtifactSecret, AwayError>;
}

impl Between {
    pub(super) fn place(&self, way: ParcelWay) -> ParcelPlace<'_> {
        ParcelPlace {
            invitation: &self.invitation,
            way,
            from: &self.giver,
            to: &self.receiver,
        }
    }
}
