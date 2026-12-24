use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_auth::domain::Owner;
use nessa_contract_sessions::methods::{
    ChannelCreate, ChannelFolderPack, ChannelFolderRead, ChannelFolderSeed, ChannelIcon,
    ChannelList, ChannelSetCoordinator, ChannelSetDefaults, ChannelSetHome,
};
use nessa_contract_sessions::shapes::{
    ChannelCreateParams, ChannelCreateResult, ChannelFolderPack as WirePack,
    ChannelFolderPackParams, ChannelFolderPackResult, ChannelFolderReadParams,
    ChannelFolderReadResult, ChannelFolderSeedParams, ChannelFolderSeedResult, ChannelIconParams,
    ChannelIconResult, ChannelListParams, ChannelListResult, ChannelSetCoordinatorParams,
    ChannelSetCoordinatorResult, ChannelSetDefaultsParams, ChannelSetDefaultsResult,
    ChannelSetHomeParams, ChannelSetHomeResult,
};
use nessa_conversation::application::{ConversationCaller, SeedChunk, SeedState};
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_product_values::{Method, ReadBack, SharedRefusal};
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

use super::making::Wanted;
use super::{answers, fit, icon, request, NotDone, ProjectsArea};
use crate::door::{themselves, this_request};
use crate::failed::told;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn refused<E: ReadBack>(not_done: NotDone) -> Refused<E> {
    told(not_done.code.as_str(), None, not_done.applied)
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn project<E>(id: &str) -> Result<ChannelId, Refused<E>> {
    ChannelId::new(id).map_err(|_| invalid())
}

impl ProjectsArea {
    fn whose<E: ReadBack>(&self, by: &ConversationCaller) -> Result<Owner, Refused<E>> {
        self.kept
            .whose(by)
            .map_err(|not_done| refused(not_done.before_the_work()))
    }
}

#[async_trait]
impl Handle<ChannelCreate> for ProjectsArea {
    async fn handle(&self, caller: &Caller, params: ChannelCreateParams) -> Answer<ChannelCreate> {
        let is_app = matches!(caller.admitted_as(), AdmittedAs::App { .. });
        if is_app && params.issues.is_some() {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        }
        let by = themselves(caller, params.request_id.clone());
        let project = request::project(&params).ok_or_else(invalid)?;
        let repository = request::repository(params.issues.as_ref()).ok_or_else(invalid)?;
        let whose = self.whose(&by)?;
        let owner = request::owner(&whose, params.owner.as_ref()).ok_or_else(invalid)?;
        let held = self.hold(caller.credential(), &owner).await;
        let _held = held.map_err(refused)?;
        let wanted = Wanted {
            by,
            owner,
            request_id: params.request_id,
            project,
            repository,
        };
        let made = self.make(wanted).await.map_err(refused)?;
        Ok(ChannelCreateResult {
            channel: answers::made(&made.project, &made.place),
            issues: made
                .issues
                .as_ref()
                .filter(|_| !is_app)
                .and_then(answers::issues),
        })
    }
}

#[async_trait]
impl Handle<ChannelList> for ProjectsArea {
    async fn handle(&self, caller: &Caller, params: ChannelListParams) -> Answer<ChannelList> {
        let after = params.after.as_deref().map(project).transpose()?;
        if after.as_ref().is_some_and(ChannelId::is_default) {
            return Err(invalid());
        }
        let by = this_request(caller);
        let whose = self.whose(&by)?;
        let listing = self.kept.list(&by).await.map_err(refused)?;
        let rows = answers::listed(&listing, after.as_ref(), &whose).ok_or_else(invalid)?;
        let page: Result<ChannelListResult, _> = fit::page(caller.frame(), rows);
        page.map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<ChannelIcon> for ProjectsArea {
    async fn handle(&self, caller: &Caller, params: ChannelIconParams) -> Answer<ChannelIcon> {
        let project = project(&params.channel_id)?;
        let by = this_request(caller);
        let icon = self.kept.icon(&by, &project, icon::fitted).await;
        Ok(ChannelIconResult {
            icon: icon.map_err(refused)?,
        })
    }
}

#[async_trait]
impl Handle<ChannelSetCoordinator> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChannelSetCoordinatorParams,
    ) -> Answer<ChannelSetCoordinator> {
        let project = project(&params.channel_id)?;
        let by = themselves(caller, params.request_id);
        let whose = self.whose(&by)?;
        let set = self.kept.set_coordinator(&by, &project, params.on).await;
        Ok(ChannelSetCoordinatorResult {
            channel: answers::placed(&set.map_err(refused)?, &whose),
        })
    }
}

#[async_trait]
impl Handle<ChannelSetDefaults> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChannelSetDefaultsParams,
    ) -> Answer<ChannelSetDefaults> {
        let project = project(&params.channel_id)?;
        let agent = AgentId::parse(&params.agent).ok_or_else(invalid)?;
        let model = ConversationModelId::new(params.model).map_err(|_| invalid())?;
        let by = themselves(caller, params.request_id);
        let whose = self.whose(&by)?;
        let set = self.kept.set_defaults(&by, &project, agent, model).await;
        Ok(ChannelSetDefaultsResult {
            channel: answers::placed(&set.map_err(refused)?, &whose),
        })
    }
}

#[async_trait]
impl Handle<ChannelSetHome> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChannelSetHomeParams,
    ) -> Answer<ChannelSetHome> {
        let project = project(&params.channel_id)?;
        let home = match &params.home {
            Some(home) => Some(request::twin(home).ok_or_else(invalid)?),
            None => None,
        };
        let by = themselves(caller, params.request_id);
        let whose = self.whose(&by)?;
        let expected = params.expected_version;
        let set = self.kept.set_home(&by, &project, expected, home).await;
        Ok(ChannelSetHomeResult {
            channel: answers::placed(&set.map_err(refused)?, &whose),
        })
    }
}

#[async_trait]
impl Handle<ChannelFolderPack> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChannelFolderPackParams,
    ) -> Answer<ChannelFolderPack> {
        let project = project(&params.channel_id)?;
        let by = themselves(caller, params.request_id);
        let pack = self.copies.pack(&by, &project).await.map_err(refused)?;
        Ok(ChannelFolderPackResult {
            pack: WirePack {
                size: pack.size,
                digest: pack.digest,
                history: pack.history,
            },
        })
    }
}

#[async_trait]
impl Handle<ChannelFolderRead> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChannelFolderReadParams,
    ) -> Answer<ChannelFolderRead> {
        let project = project(&params.channel_id)?;
        let by = this_request(caller);
        let (digest, offset) = (params.digest, params.offset);
        let part = self.copies.read(&by, &project, digest, offset).await;
        Ok(ChannelFolderReadResult {
            data: STANDARD.encode(part.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<ChannelFolderSeed> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChannelFolderSeedParams,
    ) -> Answer<ChannelFolderSeed> {
        let project = project(&params.channel_id)?;
        let size = params.size;
        let part = SeedChunk {
            digest: params.digest,
            size,
            offset: params.offset,
            data: STANDARD.decode(&params.data).map_err(|_| invalid())?,
        };
        let by = themselves(caller, params.request_id);
        let state = self.copies.seed(&by, &project, part).await;
        Ok(match state.map_err(refused)? {
            SeedState::Seeded => ChannelFolderSeedResult {
                received: size,
                seeded: true,
            },
            SeedState::Receiving { received } => ChannelFolderSeedResult {
                received,
                seeded: false,
            },
        })
    }
}
