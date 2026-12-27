pub mod application;
pub mod domain;
pub mod infrastructure;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    MachineFoldersCreate, MachineFoldersCreateError, MachineFoldersList, MachineFoldersListError,
    MachineFoldersListPlaces, MachineFoldersListPlacesError, MachineFoldersSearch,
    MachineFoldersSearchError,
};
use nessa_contract_machines::shapes::{
    MachineEntry, MachineEntryKind, MachineFoldersCreateParams, MachineFoldersListParams,
    MachineFoldersListPlacesResult, MachineFoldersListResult, MachineFoldersSearchParams,
    MachineFoldersSearchResult, MachinePlace, MachinePlaceKind,
};
use nessa_gateway_frame::{fit, page, Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use application::{MachineFiles, MachineFolders, MakeRequest, NotMade};
use domain::{Entry, FolderName, FolderRefusal, PlaceKind, WholePath};

const LISTED: usize = 500;
const FOUND: usize = 60;

pub struct MachineFoldersArea {
    folders: MachineFolders,
}

impl MachineFoldersArea {
    pub fn new(files: Arc<dyn MachineFiles>) -> Self {
        Self {
            folders: MachineFolders::new(files),
        }
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<MachineFoldersListPlaces, _>(&area)
            .on::<MachineFoldersList, _>(&area)
            .on::<MachineFoldersSearch, _>(&area)
            .on::<MachineFoldersCreate, _>(&area)
    }
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn whole<E>(path: &str) -> Result<WholePath, Refused<E>> {
    WholePath::new(path).ok_or_else(invalid)
}

macro_rules! read_refusal {
    ($($error:ident)*) => {$(
        impl From<FolderRefusal> for Refused<$error> {
            fn from(refusal: FolderRefusal) -> Self {
                match refusal {
                    FolderRefusal::Missing => Refused::Because($error::PathNotFound),
                    FolderRefusal::NotAFolder => Refused::Because($error::NotAFolder),
                    FolderRefusal::Denied => Refused::Because($error::FolderDenied),
                    FolderRefusal::Exists
                    | FolderRefusal::NameRefused
                    | FolderRefusal::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
                }
            }
        }
    )*};
}

read_refusal! { MachineFoldersListError MachineFoldersSearchError }

fn not_made(refusal: FolderRefusal) -> Refused<MachineFoldersCreateError> {
    match refusal {
        FolderRefusal::Missing => Refused::Because(MachineFoldersCreateError::PathNotFound),
        FolderRefusal::NotAFolder => Refused::Because(MachineFoldersCreateError::NotAFolder),
        FolderRefusal::Denied => Refused::Because(MachineFoldersCreateError::FolderDenied),
        FolderRefusal::Exists => Refused::Because(MachineFoldersCreateError::FolderExists),
        FolderRefusal::NameRefused => {
            Refused::Because(MachineFoldersCreateError::FolderNameRefused)
        }
        FolderRefusal::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
    }
}

fn told(path: &WholePath, entry: Entry) -> Option<MachineEntry> {
    Some(MachineEntry {
        path: path.text()?.to_owned(),
        name: entry.name,
        kind: match entry.folder {
            true => MachineEntryKind::Folder,
            false => MachineEntryKind::File,
        },
        repository: entry.repository,
        changed_at_ms: entry.changed_at_ms,
    })
}

#[async_trait]
impl Handle<MachineFoldersListPlaces> for MachineFoldersArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<MachineFoldersListPlacesResult, Refused<MachineFoldersListPlacesError>> {
        let places = self.folders.places().await;
        let places = places.map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
        let items = places.into_iter().filter_map(|(kind, path)| {
            Some(MachinePlace {
                kind: match kind {
                    PlaceKind::Home => MachinePlaceKind::Home,
                    PlaceKind::Desktop => MachinePlaceKind::Desktop,
                    PlaceKind::Documents => MachinePlaceKind::Documents,
                    PlaceKind::Downloads => MachinePlaceKind::Downloads,
                },
                name: path.name()?.to_owned(),
                path: path.text()?.to_owned(),
            })
        });
        Ok(MachineFoldersListPlacesResult {
            items: items.collect(),
        })
    }
}

#[async_trait]
impl Handle<MachineFoldersList> for MachineFoldersArea {
    async fn handle(
        &self,
        _: &Caller,
        params: MachineFoldersListParams,
    ) -> Result<MachineFoldersListResult, Refused<MachineFoldersListError>> {
        let folder = whole(&params.path)?;
        let entries = self.folders.list(folder.clone()).await?;
        let rows = entries.into_iter().filter_map(|entry| {
            let key = format!("{}\0{}", entry.name.to_lowercase(), entry.name);
            Some((key, told(&folder.join(&entry.name), entry)?))
        });
        let listed = page(
            rows.collect(),
            params.after.as_deref(),
            LISTED,
            LISTED_ROOM_BYTES,
        );
        let (items, next) = listed.ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        Ok(MachineFoldersListResult {
            path: folder.text().unwrap_or(&params.path).to_owned(),
            items,
            next,
        })
    }
}

#[async_trait]
impl Handle<MachineFoldersSearch> for MachineFoldersArea {
    async fn handle(
        &self,
        _: &Caller,
        params: MachineFoldersSearchParams,
    ) -> Result<MachineFoldersSearchResult, Refused<MachineFoldersSearchError>> {
        let under = whole(&params.path)?;
        if params.words.trim().is_empty() {
            return Err(invalid());
        }
        let found = self.folders.find(under, params.words, FOUND).await?;
        let entries = found.entries.into_iter();
        let items = entries.filter_map(|(path, entry)| told(&path, entry));
        let (items, complete) = fit(items.collect(), FOUND, LISTED_ROOM_BYTES);
        Ok(MachineFoldersSearchResult {
            items,
            truncated: found.more || !complete,
        })
    }
}

#[async_trait]
impl Handle<MachineFoldersCreate> for MachineFoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: MachineFoldersCreateParams,
    ) -> Result<MachineEntry, Refused<MachineFoldersCreateError>> {
        let parent = whole(&params.path)?;
        let name = FolderName::new(&params.name).ok_or(FolderRefusal::NameRefused);
        let name = name.map_err(not_made)?;
        let request = MakeRequest {
            principal: caller.principal().as_str().to_owned(),
            request_id: params.request_id,
        };
        let made = self.folders.make(request, parent, name).await;
        let made = made.map_err(|problem| match problem {
            NotMade::RequestReused => Refused::Shared(SharedRefusal::RequestReused),
            NotMade::Refused(refusal) => not_made(refusal),
        })?;
        let entry = Entry {
            name: params.name,
            folder: true,
            link: false,
            repository: false,
            changed_at_ms: None,
        };
        told(&made, entry).ok_or(Refused::UnknownShared(SharedRefusal::Unavailable))
    }
}
