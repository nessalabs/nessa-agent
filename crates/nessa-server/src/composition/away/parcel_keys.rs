use async_trait::async_trait;
use nessa_account_key::{
    application::{AccountKeeper, OpenedParcel, ParcelOf},
    domain::{AccountKeyProblem, KeyServiceProblem},
};
use nessa_away::{
    application::{ParcelKeys, ParcelLock},
    domain::AwayError,
};
use nessa_cloud_contract::{NewParcel, ParcelWay};
use nessa_cloud_sealing::{ArtifactSecret, ParcelPlace};
use nessa_telemetry::Run;
use std::{future::Future, sync::Arc};

pub(super) struct AccountParcelKeys(pub(super) Arc<AccountKeeper>);

struct OwnPlace {
    invitation: String,
    way: ParcelWay,
    giver: String,
    receiver: String,
}

impl OwnPlace {
    fn of(place: ParcelPlace<'_>) -> Self {
        Self {
            invitation: place.invitation.to_owned(),
            way: place.way,
            giver: place.from.to_owned(),
            receiver: place.to.to_owned(),
        }
    }

    fn parcel(&self) -> ParcelOf<'_> {
        ParcelOf {
            invitation: &self.invitation,
            way: self.way,
            giver: &self.giver,
            receiver: &self.receiver,
        }
    }
}

fn problem_of(problem: AccountKeyProblem) -> AwayError {
    use AccountKeyProblem as Problem;
    let later = |why: &str| AwayError::Cloud(why.into());
    match problem {
        Problem::VaultLocked | Problem::NeedsUnlock => {
            AwayError::NoSignIn("Nessa's vault is locked on this computer".into())
        }
        Problem::NotConnected | Problem::Service(KeyServiceProblem::SignInRequired) => {
            AwayError::NoSignIn("Sign in to Nessa on this computer".into())
        }
        Problem::Missing | Problem::Replaced { .. } => AwayError::NoSignIn(
            "This computer doesn't have your account key. Set it up in Settings".into(),
        ),
        Problem::KeyChanging => later("your account key is being changed"),
        Problem::PersonNotFound => AwayError::Stays(
            "they have no account key yet. Ask them to turn on Sync my artifacts in Nessa, in Settings under Accounts"
                .into(),
        ),
        Problem::PersonChanged { code } => AwayError::Cloud(format!(
            "their account key is a new one. Compare this code with them: {code}"
        )),
        Problem::NotTrusted | Problem::KeyNotFound => {
            AwayError::Parcel("it isn't signed by the person it says it is from".into())
        }
        Problem::StorageUnavailable | Problem::AuditUnavailable | Problem::NoRandomness => {
            AwayError::Record("the account key can't be read".into())
        }
        _ => later("it can't be reached"),
    }
}

impl AccountParcelKeys {
    async fn to_its_end<Made, Work>(
        &self,
        work: impl FnOnce(Arc<AccountKeeper>) -> Work,
    ) -> Result<Made, AwayError>
    where
        Made: Send + 'static,
        Work: Future<Output = Result<Made, AccountKeyProblem>> + Send + 'static,
    {
        let ended = tokio::spawn(Run::here().carry(work(self.0.clone())));
        ended
            .await
            .map_err(|_| AwayError::Record("the account key can't be read".into()))?
            .map_err(problem_of)
    }
}

#[async_trait]
impl ParcelKeys for AccountParcelKeys {
    async fn lock(&self, of: ParcelPlace<'_>) -> Result<ParcelLock, AwayError> {
        let place = OwnPlace::of(of);
        let made = self
            .to_its_end(|keeper| async move { keeper.keys().parcel_key(place.parcel()).await })
            .await?;
        Ok(ParcelLock {
            key: made.key,
            locked_for: made.locked_for,
            locked: made.locked,
            secret: made.secret,
        })
    }

    async fn sign(&self, of: ParcelPlace<'_>, parcel: NewParcel) -> Result<NewParcel, AwayError> {
        let place = OwnPlace::of(of);
        self.to_its_end(
            |keeper| async move { keeper.keys().sign_parcel(place.parcel(), parcel).await },
        )
        .await
    }

    async fn open(
        &self,
        of: ParcelPlace<'_>,
        parcel: &NewParcel,
    ) -> Result<ArtifactSecret, AwayError> {
        let (place, parcel) = (OwnPlace::of(of), parcel.clone());
        let opened = self.to_its_end(|keeper| async move {
            keeper.keys().open_parcel(place.parcel(), &parcel).await
        });
        match opened.await? {
            OpenedParcel::With(secret) => Ok(secret),
            OpenedParcel::SignedWithAnOlderKey => Err(AwayError::Parcel(
                "their account key changed after they sent it. Ask them to send it again".into(),
            )),
        }
    }
}
