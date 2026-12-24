use nessa_contract_people::methods::{
    AgentProfilesAddConnectorError, AgentProfilesDeleteError, AgentProfilesListError,
    AgentProfilesRemoveConnectorError, AgentProfilesSaveError, ConnectorsAuthorizeError,
    ConnectorsCreateError, ConnectorsDeleteError, ConnectorsListError, ConnectorsRevokeError,
    GithubAppGetError, GithubAppRegisterError,
};
use nessa_conversation::application::TeamRegistryError;
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_product_values::SharedRefusal;

pub(super) trait FromTeam: Sized {
    const UNAVAILABLE: Reason<Self>;

    fn told(error: TeamRegistryError) -> Option<Reason<Self>>;

    fn refused(error: TeamRegistryError) -> Refused<Self> {
        let shared = match error {
            TeamRegistryError::Invalid => SharedRefusal::InvalidRequest,
            TeamRegistryError::Reused => SharedRefusal::RequestReused,
            TeamRegistryError::Stale(revision) => SharedRefusal::RevisionMoved {
                revision: Some(revision.get()),
            },
            TeamRegistryError::Unavailable => return Refused::nothing_done(Self::UNAVAILABLE),
            error => {
                let told = Self::told(error).map(Refused::nothing_done);
                return told.unwrap_or(Refused::maybe_done(Self::UNAVAILABLE));
            }
        };
        Refused::Shared(shared)
    }
}

macro_rules! from_team {
    ($($error:ident / $unavailable:ident { $($from:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl FromTeam for $error {
            const UNAVAILABLE: Reason<Self> = reason!(Self, $unavailable);

            fn told(error: TeamRegistryError) -> Option<Reason<Self>> {
                match error {
                    $(TeamRegistryError::$from => Some(reason!(Self, $code)),)*
                    $(TeamRegistryError::$never)|*
                    | TeamRegistryError::Invalid
                    | TeamRegistryError::Reused
                    | TeamRegistryError::Stale(_)
                    | TeamRegistryError::Unavailable
                    | TeamRegistryError::Unsettled => None,
                }
            }
        }
    )*};
}

from_team! {
    AgentProfilesListError / Unavailable {
    } never {
        Forbidden OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    AgentProfilesSaveError / Unavailable {
        Forbidden => NotAllowed,
        OwnerNotFound => ProfileOwnerNotFound,
        ProfileNotFound => ProfileNotFound,
        AgentUnsupported => ProfileAgentUnsupported,
        ModelUnknown => ProfileModelUnknown,
        ProfileCapacity => ProfileLimitReached,
    } never {
        NotAttachable ProfileInUse ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    AgentProfilesDeleteError / Unavailable {
        Forbidden => NotAllowed,
        ProfileNotFound => ProfileNotFound,
        ProfileInUse => ProfileInUse,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileCapacity
        ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    AgentProfilesAddConnectorError / Unavailable {
        Forbidden => NotAllowed,
        ProfileNotFound => ProfileNotFound,
        ConnectorNotFound => ConnectorNotFound,
        NotAttachable => ConnectorNotAttachable,
        ProfileCapacity => ProfileLimitReached,
    } never {
        OwnerNotFound AgentUnsupported ModelUnknown ProfileInUse ConnectorInUse
        ConnectorCapacity
    }
    AgentProfilesRemoveConnectorError / Unavailable {
        Forbidden => NotAllowed,
        ProfileNotFound => ProfileNotFound,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileInUse
        ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    ConnectorsListError / Unavailable {
    } never {
        Forbidden OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    ConnectorsCreateError / Unavailable {
        Forbidden => NotAllowed,
        OwnerNotFound => ConnectorOwnerNotFound,
        ConnectorNotFound => ConnectorNotFound,
        ConnectorCapacity => ConnectorLimitReached,
    } never {
        NotAttachable AgentUnsupported ModelUnknown ProfileNotFound ProfileInUse
        ProfileCapacity ConnectorInUse
    }
    ConnectorsDeleteError / Unavailable {
        Forbidden => NotAllowed,
        ConnectorNotFound => ConnectorNotFound,
        ConnectorInUse => ConnectorInUse,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorCapacity
    }
    ConnectorsAuthorizeError / Unavailable {
        Forbidden => NotAllowed,
        ConnectorNotFound => ConnectorNotFound,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorInUse ConnectorCapacity
    }
    ConnectorsRevokeError / Unavailable {
        Forbidden => NotAllowed,
        ConnectorNotFound => ConnectorNotFound,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorInUse ConnectorCapacity
    }
    GithubAppGetError / Unavailable {
        Forbidden => NotAllowed,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    GithubAppRegisterError / Unavailable {
        Forbidden => NotAllowed,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
}
