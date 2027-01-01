#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod wire;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_work::methods::{
    DefinitionsAddFound, DefinitionsAddFoundError, DefinitionsConvert, DefinitionsConvertError,
    DefinitionsGet, DefinitionsGetError, DefinitionsList, DefinitionsListError,
    DefinitionsListFound, DefinitionsListFoundError, DefinitionsListNumbers,
    DefinitionsListNumbersError, DefinitionsListTurns, DefinitionsListTurnsError,
    DefinitionsListVersions, DefinitionsListVersionsError, DefinitionsReadFile,
    DefinitionsReadFileError, DefinitionsSave, DefinitionsSaveError, DefinitionsSetArchived,
    DefinitionsSetArchivedError, DefinitionsSetInUse, DefinitionsSetInUseError, DefinitionsSetLook,
    DefinitionsSetLookError,
};
use nessa_contract_work::shapes::{
    DefinitionChanged, DefinitionsAddFoundParams, DefinitionsConvertParams,
    DefinitionsConvertResult, DefinitionsGetParams, DefinitionsGetResult,
    DefinitionsListFoundParams, DefinitionsListFoundResult, DefinitionsListNumbersParams,
    DefinitionsListNumbersResult, DefinitionsListParams, DefinitionsListResult,
    DefinitionsListTurnsParams, DefinitionsListTurnsResult, DefinitionsListVersionsParams,
    DefinitionsListVersionsResult, DefinitionsReadFileParams, DefinitionsReadFileResult,
    DefinitionsSaveParams, DefinitionsSetArchivedParams, DefinitionsSetInUseParams,
    DefinitionsSetLookParams,
};
use nessa_definitions::application::{
    AddFound, Admission, Asker, By, ChangeProblem, Definitions, Elsewhere, FileProblem, Save,
    StoreProblem, TurnsAsked, MAX_NOTE_CHARACTERS,
};
use nessa_definitions::domain::{convert, DefinitionId, Look, Name, Owner, Place, Says};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::{Method, SharedRefusal, MAX_REQUEST_ID_BYTES};

pub struct DefinitionsArea {
    definitions: Option<Arc<Definitions>>,
    elsewhere: Arc<dyn Elsewhere>,
}

impl DefinitionsArea {
    pub fn new(definitions: Option<Arc<Definitions>>, elsewhere: Arc<dyn Elsewhere>) -> Arc<Self> {
        Arc::new(Self {
            definitions,
            elsewhere,
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<DefinitionsList, _>(self)
            .on::<DefinitionsGet, _>(self)
            .on::<DefinitionsReadFile, _>(self)
            .on::<DefinitionsListVersions, _>(self)
            .on::<DefinitionsListNumbers, _>(self)
            .on::<DefinitionsListTurns, _>(self)
            .on::<DefinitionsConvert, _>(self)
            .on::<DefinitionsSave, _>(self)
            .on::<DefinitionsSetInUse, _>(self)
            .on::<DefinitionsSetArchived, _>(self)
            .on::<DefinitionsSetLook, _>(self)
            .on::<DefinitionsListFound, _>(self)
            .on::<DefinitionsAddFound, _>(self)
    }

    pub async fn may_use(&self, caller: &Caller, call: &'static str) -> Result<(), SharedRefusal> {
        self.open(caller, call).await.map(drop)
    }

    async fn open(
        &self,
        caller: &Caller,
        call: &'static str,
    ) -> Result<(&Definitions, Owner), SharedRefusal> {
        let owner = Owner {
            organization: caller.organization().as_str().into(),
            person: caller.principal().as_str().into(),
        };
        let definitions = self.definitions.as_ref();
        let definitions = definitions.ok_or(SharedRefusal::NotSupported)?;
        let (admission, through) = admission(caller.admitted_as());
        let asker = Asker {
            who: caller.principal().as_str().into(),
            admission,
            through,
            call,
        };
        let admitted = definitions.admits(&owner, &asker).await;
        if admitted.map_err(|why| unavailable(&why))? {
            return Ok((definitions, owner));
        }
        Err(SharedRefusal::NotAllowed)
    }

    async fn change(
        &self,
        caller: &Caller,
        call: &'static str,
        request: String,
    ) -> Result<(&Definitions, Owner, By), SharedRefusal> {
        let (definitions, owner) = self.open(caller, call).await?;
        if !(1..=MAX_REQUEST_ID_BYTES).contains(&request.len()) {
            return Err(SharedRefusal::InvalidRequest);
        }
        let who = caller.principal().as_str().into();
        Ok((definitions, owner, By { who, request }))
    }
}

fn admission(admitted_as: &AdmittedAs) -> (Admission, String) {
    match admitted_as {
        AdmittedAs::Owner => (Admission::Owner, String::new()),
        AdmittedAs::Grant { receiver, .. } => (Admission::Grant, receiver.clone()),
        AdmittedAs::Share { person } => (Admission::Share, person.clone()),
        AdmittedAs::Visitor { person } => (Admission::Visitor, person.as_str().into()),
        AdmittedAs::App { app, .. } => (Admission::App, app.as_str().into()),
    }
}

fn note(note: Option<String>) -> Result<String, SharedRefusal> {
    let note = note.unwrap_or_default();
    if note.chars().count() > MAX_NOTE_CHARACTERS {
        return Err(SharedRefusal::InvalidRequest);
    }
    Ok(note)
}

fn place(id: &str) -> Result<Place, SharedRefusal> {
    Place::read(id).ok_or(SharedRefusal::InvalidRequest)
}

fn unavailable(StoreProblem(why): &StoreProblem) -> SharedRefusal {
    tracing::warn!(%why, "agents and skills could not be read");
    SharedRefusal::Unavailable
}

#[async_trait]
impl Handle<DefinitionsList> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        DefinitionsListParams { kind, after }: DefinitionsListParams,
    ) -> Result<DefinitionsListResult, Refused<DefinitionsListError>> {
        let (definitions, owner) = self
            .open(caller, DefinitionsList::NAME)
            .await
            .map_err(Refused::Shared)?;
        let after = after.map(|after| Name::new(&after)).transpose();
        let after = after.map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let page = definitions.list(&owner, wire::kind(kind), after.as_ref(), wire::PAGE);
        let page = page.await;
        let page = page.map_err(|why| Refused::Shared(unavailable(&why)))?;
        Ok(wire::listed(page))
    }
}

#[async_trait]
impl Handle<DefinitionsGet> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsGetParams,
    ) -> Result<DefinitionsGetResult, Refused<DefinitionsGetError>> {
        let (definitions, owner) = self
            .open(caller, DefinitionsGet::NAME)
            .await
            .map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let version = params.version.map(wire::version).transpose();
        let version = version.map_err(Refused::Shared)?;
        let read = definitions.read(&owner, &id, version).await;
        read.map(wire::read).map_err(wire::refused)
    }
}

#[async_trait]
impl Handle<DefinitionsListVersions> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsListVersionsParams,
    ) -> Result<DefinitionsListVersionsResult, Refused<DefinitionsListVersionsError>> {
        let (definitions, owner) = self
            .open(caller, DefinitionsListVersions::NAME)
            .await
            .map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let before = params.before.map(wire::version).transpose();
        let before = before.map_err(Refused::Shared)?;
        let page = definitions.versions(&owner, &id, before, wire::VERSIONS_PAGE);
        page.await.map(wire::versions).map_err(wire::refused)
    }
}

#[async_trait]
impl Handle<DefinitionsListNumbers> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsListNumbersParams,
    ) -> Result<DefinitionsListNumbersResult, Refused<DefinitionsListNumbersError>> {
        let (definitions, owner) = self
            .open(caller, DefinitionsListNumbers::NAME)
            .await
            .map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let before = params.before.map(wire::version).transpose();
        let before = before.map_err(Refused::Shared)?;
        let page = definitions.numbers(&owner, &id, before, wire::PAGE).await;
        let page = page.map_err(|why| Refused::Shared(unavailable(&why)))?;
        let page = page.ok_or_else(|| wire::refused(ChangeProblem::NotFound))?;
        Ok(wire::numbers(page))
    }
}

#[async_trait]
impl Handle<DefinitionsListTurns> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsListTurnsParams,
    ) -> Result<DefinitionsListTurnsResult, Refused<DefinitionsListTurnsError>> {
        let (definitions, owner) = self
            .open(caller, DefinitionsListTurns::NAME)
            .await
            .map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let version = params.version.map(wire::version).transpose();
        let asked = TurnsAsked {
            version: version.map_err(Refused::Shared)?,
            before: params.before,
            most: wire::TURNS_PAGE,
        };
        let page = definitions.turns(&owner, &id, asked).await;
        let page = page.map_err(|why| Refused::Shared(unavailable(&why)))?;
        let page = page.ok_or_else(|| wire::refused(ChangeProblem::NotFound))?;
        Ok(wire::turns(page))
    }
}

#[async_trait]
impl Handle<DefinitionsConvert> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        DefinitionsConvertParams { from, to, text }: DefinitionsConvertParams,
    ) -> Result<DefinitionsConvertResult, Refused<DefinitionsConvertError>> {
        self.open(caller, DefinitionsConvert::NAME)
            .await
            .map_err(Refused::Shared)?;
        let from = wire::format(from).map_err(Refused::Shared)?;
        let to = wire::format(to).map_err(Refused::Shared)?;
        let turned = convert(&text, from, to);
        let turned = turned.and_then(|turned| wire::turned(turned, to));
        turned.map_err(|why| {
            Refused::Because(DefinitionsConvertError::DefinitionInvalid(wire::invalid(
                why,
            )))
        })
    }
}

#[async_trait]
impl Handle<DefinitionsSave> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsSaveParams,
    ) -> Result<DefinitionChanged, Refused<DefinitionsSaveError>> {
        let change = self
            .change(caller, DefinitionsSave::NAME, params.request_id)
            .await;
        let (definitions, owner, by) = change.map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let base = params.base_version.map(wire::version).transpose();
        let runs = params.runs.map(wire::runs_said).transpose();
        let save = Save {
            pieces: wire::pieces(params.files).map_err(Refused::Shared)?,
            base: base.map_err(Refused::Shared)?,
            says: Says {
                description: params.description,
                runs: runs.map_err(Refused::Shared)?,
            },
            note: note(params.note).map_err(Refused::Shared)?,
            seen_latest: wire::number(params.if_latest).map_err(Refused::Shared)?,
        };
        let done = definitions.save(&owner, &id, &by, save).await;
        done.map(wire::changed).map_err(wire::refused)
    }
}

#[async_trait]
impl Handle<DefinitionsSetInUse> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsSetInUseParams,
    ) -> Result<DefinitionChanged, Refused<DefinitionsSetInUseError>> {
        let change = self
            .change(caller, DefinitionsSetInUse::NAME, params.request_id)
            .await;
        let (definitions, owner, by) = change.map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let version = wire::version(params.version).map_err(Refused::Shared)?;
        let seen = wire::version(params.if_in_use).map_err(Refused::Shared)?;
        let done = definitions.use_version(&owner, &id, &by, version, seen);
        done.await.map(wire::changed).map_err(wire::refused)
    }
}

#[async_trait]
impl Handle<DefinitionsSetArchived> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsSetArchivedParams,
    ) -> Result<DefinitionChanged, Refused<DefinitionsSetArchivedError>> {
        let change = self
            .change(caller, DefinitionsSetArchived::NAME, params.request_id)
            .await;
        let (definitions, owner, by) = change.map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let done = definitions.put_away(&owner, &id, &by, params.archived);
        done.await.map(wire::changed).map_err(wire::refused)
    }
}

#[async_trait]
impl Handle<DefinitionsReadFile> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsReadFileParams,
    ) -> Result<DefinitionsReadFileResult, Refused<DefinitionsReadFileError>> {
        let (definitions, owner) = self
            .open(caller, DefinitionsReadFile::NAME)
            .await
            .map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let version = wire::version(params.version).map_err(Refused::Shared)?;
        let from = wire::bytes(params.from).map_err(Refused::Shared)?;
        let most = wire::PART_JSON_BYTES;
        let read = definitions.read_file(&owner, &id, version, &params.path, from, most);
        read.await.map(wire::file_read).map_err(|why| match why {
            FileProblem::Version(why) => wire::refused(why),
            FileProblem::NoSuchFile => {
                Refused::Because(DefinitionsReadFileError::DefinitionFileNotFound)
            }
            FileProblem::NoSuchPlace => Refused::Shared(SharedRefusal::InvalidRequest),
        })
    }
}

#[async_trait]
impl Handle<DefinitionsSetLook> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsSetLookParams,
    ) -> Result<DefinitionChanged, Refused<DefinitionsSetLookError>> {
        let change = self
            .change(caller, DefinitionsSetLook::NAME, params.request_id)
            .await;
        let (definitions, owner, by) = change.map_err(Refused::Shared)?;
        let id = wire::id(params.kind, &params.name).map_err(Refused::Shared)?;
        let look = Look::new(&params.look.color, &params.look.picture);
        let look = look.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let done = definitions.set_look(&owner, &id, &by, look).await;
        done.map(wire::changed).map_err(wire::refused)
    }
}

#[async_trait]
impl Handle<DefinitionsListFound> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        DefinitionsListFoundParams { after }: DefinitionsListFoundParams,
    ) -> Result<DefinitionsListFoundResult, Refused<DefinitionsListFoundError>> {
        let (definitions, owner) = self
            .open(caller, DefinitionsListFound::NAME)
            .await
            .map_err(Refused::Shared)?;
        let after = after.map(|after| place(&after)).transpose();
        let after = after.map_err(Refused::Shared)?;
        let page = definitions.found(&owner, &*self.elsewhere, after.as_ref(), wire::FOUND_PAGE);
        let page = page
            .await
            .map_err(|why| Refused::Shared(unavailable(&why)))?;
        Ok(wire::found(page))
    }
}

#[async_trait]
impl Handle<DefinitionsAddFound> for DefinitionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: DefinitionsAddFoundParams,
    ) -> Result<DefinitionChanged, Refused<DefinitionsAddFoundError>> {
        let change = self
            .change(caller, DefinitionsAddFound::NAME, params.request_id)
            .await;
        let (definitions, owner, by) = change.map_err(Refused::Shared)?;
        let place = place(&params.id).map_err(Refused::Shared)?;
        let name = Name::new(&params.name);
        let id = DefinitionId {
            kind: place.kind,
            name: name.map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?,
        };
        let asked = AddFound {
            place,
            note: note(params.note).map_err(Refused::Shared)?,
            seen_latest: wire::number(params.if_latest).map_err(Refused::Shared)?,
        };
        let done = definitions.add_found(&owner, &*self.elsewhere, &id, &by, asked);
        done.await.map(wire::changed).map_err(wire::refused)
    }
}
