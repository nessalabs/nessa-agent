use nessa_conversation::application::TeamRegistryError;
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    ConnectorAuthorizeError, ConnectorCreateError, ConnectorListError, ConnectorRemoveError,
    ConnectorRevokeError, GithubAppReadError, GithubAppRegisterError, ProfileAttachConnectorError,
    ProfileDetachConnectorError, ProfileListError, ProfileRemoveError, ProfileSaveError,
};

pub(super) trait FromTeam: Sized {
    const UNAVAILABLE: Self;

    fn told(error: TeamRegistryError) -> Option<Self>;

    fn refused(error: TeamRegistryError) -> Refused<Self> {
        let shared = match error {
            TeamRegistryError::Invalid => SharedRefusal::InvalidRequest,
            TeamRegistryError::Reused => SharedRefusal::RequestReused,
            TeamRegistryError::Stale(revision) => SharedRefusal::RevisionMoved {
                revision: revision.get(),
            },
            TeamRegistryError::Unavailable => return Refused::Because(Self::UNAVAILABLE),
            error => {
                let told = Self::told(error).map(Refused::Because);
                return told.unwrap_or(Refused::Unknown(Self::UNAVAILABLE));
            }
        };
        Refused::Shared(shared)
    }
}

macro_rules! from_team {
    ($($error:ident / $unavailable:ident { $($from:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl FromTeam for $error {
            const UNAVAILABLE: Self = Self::$unavailable;

            fn told(error: TeamRegistryError) -> Option<Self> {
                match error {
                    $(TeamRegistryError::$from => Some(Self::$code),)*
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
    ProfileListError / ProfileStoreUnavailable {
    } never {
        Forbidden OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    ProfileSaveError / ProfileStoreUnavailable {
        Forbidden => ProfileForbidden,
        OwnerNotFound => ProfileOwnerNotFound,
        ProfileNotFound => ProfileNotFound,
        AgentUnsupported => ProfileAgentUnsupported,
        ModelUnknown => ProfileModelUnknown,
        ProfileCapacity => ProfileCapacity,
    } never {
        NotAttachable ProfileInUse ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    ProfileRemoveError / ProfileStoreUnavailable {
        Forbidden => ProfileForbidden,
        ProfileNotFound => ProfileNotFound,
        ProfileInUse => ProfileInUse,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileCapacity
        ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    ProfileAttachConnectorError / ProfileStoreUnavailable {
        Forbidden => ProfileForbidden,
        ProfileNotFound => ProfileNotFound,
        ConnectorNotFound => ConnectorNotFound,
        NotAttachable => ConnectorNotAttachable,
        ProfileCapacity => ProfileCapacity,
    } never {
        OwnerNotFound AgentUnsupported ModelUnknown ProfileInUse ConnectorInUse
        ConnectorCapacity
    }
    ProfileDetachConnectorError / ProfileStoreUnavailable {
        Forbidden => ProfileForbidden,
        ProfileNotFound => ProfileNotFound,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileInUse
        ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    ConnectorListError / ConnectorStoreUnavailable {
    } never {
        Forbidden OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    ConnectorCreateError / ConnectorStoreUnavailable {
        Forbidden => ConnectorForbidden,
        OwnerNotFound => ConnectorOwnerNotFound,
        ConnectorNotFound => ConnectorNotFound,
        ConnectorCapacity => ConnectorCapacity,
    } never {
        NotAttachable AgentUnsupported ModelUnknown ProfileNotFound ProfileInUse
        ProfileCapacity ConnectorInUse
    }
    ConnectorRemoveError / ConnectorStoreUnavailable {
        Forbidden => ConnectorForbidden,
        ConnectorNotFound => ConnectorNotFound,
        ConnectorInUse => ConnectorInUse,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorCapacity
    }
    ConnectorAuthorizeError / ConnectorStoreUnavailable {
        Forbidden => ConnectorForbidden,
        ConnectorNotFound => ConnectorNotFound,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorInUse ConnectorCapacity
    }
    ConnectorRevokeError / ConnectorStoreUnavailable {
        Forbidden => ConnectorForbidden,
        ConnectorNotFound => ConnectorNotFound,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorInUse ConnectorCapacity
    }
    GithubAppReadError / ConnectorStoreUnavailable {
        Forbidden => ConnectorForbidden,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
    GithubAppRegisterError / ConnectorStoreUnavailable {
        Forbidden => ConnectorForbidden,
    } never {
        OwnerNotFound NotAttachable AgentUnsupported ModelUnknown ProfileNotFound
        ProfileInUse ProfileCapacity ConnectorNotFound ConnectorInUse ConnectorCapacity
    }
}
