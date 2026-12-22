use super::sealing::{contents_digest, open_details, FilesOf};
use super::{CopyKey, CopyKeys, CopyPorts, Signature, Unsigned};
use crate::domain::{KeyProblem, Place, SignedIn, StoreProblem};
use nessa_cloud_contract::{Copy, CopyDetails};

pub(super) enum OpenProblem {
    Key(KeyProblem),
    Store(StoreProblem),
}

impl From<KeyProblem> for OpenProblem {
    fn from(problem: KeyProblem) -> Self {
        Self::Key(problem)
    }
}

impl From<StoreProblem> for OpenProblem {
    fn from(problem: StoreProblem) -> Self {
        Self::Store(problem)
    }
}

pub(super) type Opened = Option<(CopyKey, CopyDetails)>;

pub(super) async fn signed_details(
    keys: &dyn CopyKeys,
    copy: Unsigned<'_>,
    signature: &Signature,
    known: Option<CopyKey>,
) -> Result<Opened, KeyProblem> {
    if !keys.is_signed(copy, signature).await? {
        return Ok(None);
    }
    let key = match known {
        Some(key) => key,
        None => keys.open_key(&copy.place.owner, copy.key).await?,
    };
    let details = open_details(
        copy.place,
        key.pair(),
        copy.revision,
        copy.contents,
        copy.details,
    );
    Ok(details.ok().map(|details| (key, details)))
}

impl CopyPorts {
    pub(super) async fn signed_in(&self) -> Result<Option<SignedIn>, KeyProblem> {
        match self.sign_ins.current().await {
            Err(KeyProblem::NotSignedIn) => Ok(None),
            answer => answer,
        }
    }

    pub(super) async fn open_copy(
        &self,
        copy: Unsigned<'_>,
        signature: &Signature,
        known: Option<CopyKey>,
    ) -> Result<Opened, OpenProblem> {
        let opened = signed_details(&*self.keys, copy, signature, known).await?;
        let Some(opened) = opened else {
            return Ok(None);
        };
        let is_newest = self.store.saw(copy.place, copy.revision).await?;
        Ok(is_newest.then_some(opened))
    }

    pub(super) async fn open_whole(
        &self,
        place: &Place,
        copy: &Copy,
        known: Option<CopyKey>,
    ) -> Result<Opened, OpenProblem> {
        let Ok(contents) = contents_digest(&copy.parts) else {
            return Ok(None);
        };
        let unsigned = Unsigned {
            place,
            revision: copy.revision,
            key: &copy.key,
            details: &copy.details,
            contents: &contents,
        };
        let signature = Signature {
            account_key_version: copy.account_key_version,
            signature: copy.signature.clone(),
        };
        let opened = self.open_copy(unsigned, &signature, known).await?;
        Ok(opened.filter(|(_, details)| details.is_whole(copy.parts.len())))
    }
}
