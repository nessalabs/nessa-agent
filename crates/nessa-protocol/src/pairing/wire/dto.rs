use super::{NativePairingStatus, NativeWireError, RecordCarrierMode};
use nessa_auth_pairing::{
    domain::pairing::AttemptFailure, domain::pairing::AttemptId, domain::pairing::AttemptOutcome,
    domain::pairing::ConsentClass, domain::pairing::ConsentIntentId,
    domain::pairing::DisclosedConsent, domain::pairing::IntroductionRefusal,
    domain::pairing::InvitationId, domain::pairing::PairingError, domain::pairing::PublicIntent,
    domain::pairing::TerminalCause,
};
use nessa_auth_ports::{
    domain::Action, domain::AudienceId, domain::CredentialId, domain::Grant,
    domain::OrganizationId, domain::Resource, domain::ResourceId,
};
use nessa_product_values::shapes::RecordScope;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct WirePublic<'a> {
    invitation: [u8; InvitationId::LENGTH],
    attempt: [u8; AttemptId::LENGTH],
    consent: [u8; ConsentIntentId::LENGTH],
    generation: u64,
    expiry_ms: u64,
    class: Cow<'a, str>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_choice"
    )]
    same_person: Option<bool>,
}
fn present_choice<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<bool>, D::Error> {
    bool::deserialize(deserializer).map(Some)
}

impl WirePublic<'_> {
    pub(super) fn from_domain(public: PublicIntent) -> WirePublic<'static> {
        WirePublic {
            invitation: *public.invitation().bytes(),
            attempt: *public.attempt().bytes(),
            consent: *public.consent().bytes(),
            generation: public.generation(),
            expiry_ms: public.expiry_ms(),
            class: Cow::Borrowed(public.class().as_str()),
            same_person: public.class().is_peer().then_some(public.same_person()),
        }
    }
    pub(super) fn into_domain(self) -> Result<PublicIntent, NativeWireError> {
        let class = ConsentClass::parse(&self.class).ok_or(NativeWireError::Invalid)?;
        let choice = match (class.is_peer(), self.same_person) {
            (true, Some(choice)) => choice,
            (false, None) => false,
            _ => return Err(NativeWireError::Invalid),
        };
        PublicIntent::new(
            InvitationId::new(self.invitation),
            AttemptId::new(self.attempt),
            ConsentIntentId::new(self.consent),
            self.generation,
            self.expiry_ms,
            class,
        )
        .and_then(|public| public.with_same_person(choice))
        .map_err(NativeWireError::Correlation)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct WireConsent<'a> {
    public: WirePublic<'a>,
    audience: Cow<'a, str>,
    organization: Cow<'a, str>,
    resource: Cow<'a, str>,
    action: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    additional_actions: Vec<Cow<'a, str>>,
}
impl WireConsent<'_> {
    pub(super) fn from_domain(consent: &DisclosedConsent) -> WireConsent<'_> {
        WireConsent {
            public: WirePublic::from_domain(consent.public()),
            audience: consent.audience().as_str().into(),
            organization: consent.grant().resource().organization_id().as_str().into(),
            resource: consent.grant().resource().id().as_str().into(),
            action: consent.grant().action().as_str().into(),
            additional_actions: consent
                .additional_grants()
                .iter()
                .map(|grant| grant.action().as_str().into())
                .collect(),
        }
    }
    fn into_domain(self) -> Result<Box<DisclosedConsent>, NativeWireError> {
        let public = self.public.into_domain()?;
        let audience =
            AudienceId::new(self.audience.into_owned()).map_err(|_| NativeWireError::Invalid)?;
        let resource = Resource::new(
            OrganizationId::new(self.organization.into_owned())
                .map_err(|_| NativeWireError::Invalid)?,
            ResourceId::new(self.resource.into_owned()).map_err(|_| NativeWireError::Invalid)?,
        );
        let grant = Grant::new(
            Action::new(self.action.into_owned()).map_err(|_| NativeWireError::Invalid)?,
            resource,
        );
        let mut grants = vec![grant];
        for action in self.additional_actions {
            grants.push(Grant::new(
                Action::new(action.into_owned()).map_err(|_| NativeWireError::Invalid)?,
                grants[0].resource().clone(),
            ));
        }
        DisclosedConsent::with_grants(public, audience, grants)
            .map(Box::new)
            .map_err(NativeWireError::Correlation)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum WireRequest<'a> {
    Hello {
        attempt: [u8; AttemptId::LENGTH],
    },
    Begin {
        public: WirePublic<'a>,
        request: Cow<'a, [u8]>,
    },
    Confirm {
        public: WirePublic<'a>,
        message: Cow<'a, [u8]>,
    },
    Status {
        public: WirePublic<'a>,
    },
    RecoverOwnerPhone {
        #[serde(rename = "requestId")]
        request_id: [u8; 16],
        digest: [u8; 32],
    },
    OpenProduct {},
    OpenGuest {},
    #[serde(rename = "openRecordCarrierV1")]
    OpenRecordCarrierV1 {
        credential: Cow<'a, str>,
        #[serde(rename = "accessEpoch")]
        access_epoch: u64,
        scope: RecordScope,
        mode: RecordCarrierMode,
    },
    /// Identify existing discovery enrollment; the credential ID is not a bearer secret.
    /// This grants nothing; pairing still requires the one-use code.
    OpenDiscovery {
        public: WirePublic<'a>,
        credential: Cow<'a, str>,
    },
    #[serde(rename_all = "camelCase")]
    IntroduceDevice {
        attempt: [u8; AttemptId::LENGTH],
        account: Cow<'a, str>,
        device: Cow<'a, str>,
        sign_in: Cow<'a, str>,
        device_name: Cow<'a, str>,
        platform: Cow<'a, str>,
        issued_at_ms: u64,
        signature: Cow<'a, [u8]>,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum WireReply<'a> {
    Hello {
        public: WirePublic<'a>,
    },
    Challenge {
        public: WirePublic<'a>,
        response: Cow<'a, [u8]>,
    },
    Status {
        status: WireStatus<'a>,
    },
    OwnerPhoneRecovery {
        #[serde(rename = "requestId")]
        request_id: [u8; 16],
        digest: [u8; 32],
        status: WireStatus<'a>,
    },
    Refused {},
    #[serde(rename = "recordCarrierV1Accepted")]
    RecordCarrierV1Accepted {},
    IntroductionRefused {
        cause: WireIntroductionRefusal,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum WireStatus<'a> {
    Pending {
        public: WirePublic<'a>,
    },
    Unclaimed {
        public: WirePublic<'a>,
        outcome: WireUnclaimed,
        terminal: Option<WireTerminalCause>,
    },
    Claimed {
        consent: WireConsent<'a>,
    },
    Approved {
        consent: WireConsent<'a>,
    },
    Staging {
        consent: WireConsent<'a>,
    },
    Active {
        consent: WireConsent<'a>,
        credential: Cow<'a, str>,
        receiver: Cow<'a, str>,
        #[serde(rename = "accessEpoch")]
        access_epoch: u64,
        #[serde(rename = "tunnelSecret")]
        tunnel_secret: Cow<'a, str>,
    },
    Terminal {
        consent: WireConsent<'a>,
        cause: WireTerminalCause,
    },
}
impl WireStatus<'_> {
    pub(super) fn unclaimed(
        public: PublicIntent,
        outcome: AttemptOutcome,
        terminal: Option<TerminalCause>,
    ) -> Result<Self, NativeWireError> {
        let outcome = match outcome {
            AttemptOutcome::Failed(cause) => WireUnclaimed::Failed {
                cause: cause.into(),
            },
            AttemptOutcome::Superseded => WireUnclaimed::Superseded {},
            AttemptOutcome::Pending | AttemptOutcome::Claimed => {
                return Err(NativeWireError::Correlation(PairingError::Conflict))
            }
        };
        Ok(Self::Unclaimed {
            public: WirePublic::from_domain(public),
            outcome,
            terminal: terminal.map(Into::into),
        })
    }
    pub(super) fn into_domain(self) -> Result<NativePairingStatus, NativeWireError> {
        Ok(match self {
            Self::Pending { public } => NativePairingStatus::Pending(public.into_domain()?),
            Self::Unclaimed {
                public,
                outcome,
                terminal,
            } => NativePairingStatus::Unclaimed {
                public: public.into_domain()?,
                outcome: outcome.into(),
                terminal: terminal.map(Into::into),
            },
            Self::Claimed { consent } => NativePairingStatus::Claimed(consent.into_domain()?),
            Self::Approved { consent } => NativePairingStatus::Approved(consent.into_domain()?),
            Self::Staging { consent } => NativePairingStatus::Staging(consent.into_domain()?),
            Self::Active {
                consent,
                credential,
                receiver,
                access_epoch,
                tunnel_secret,
            } => NativePairingStatus::Active {
                consent: consent.into_domain()?,
                credential: CredentialId::new(credential.into_owned())
                    .map_err(|_| NativeWireError::Invalid)?,
                receiver: ResourceId::new(receiver.into_owned())
                    .map_err(|_| NativeWireError::Invalid)?,
                access_epoch,
                tunnel_secret: crate::tunnel::TunnelSecret::decode(&tunnel_secret)
                    .ok_or(NativeWireError::Invalid)?,
            },
            Self::Terminal { consent, cause } => NativePairingStatus::Terminal {
                consent: consent.into_domain()?,
                cause: cause.into(),
            },
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum WireUnclaimed {
    Failed { cause: WireAttemptFailure },
    Superseded {},
}
impl From<WireUnclaimed> for AttemptOutcome {
    fn from(value: WireUnclaimed) -> Self {
        match value {
            WireUnclaimed::Failed { cause } => Self::Failed(cause.into()),
            WireUnclaimed::Superseded {} => Self::Superseded {},
        }
    }
}
macro_rules! mapped_enum {
    ($wire:ident, $domain:ident, {$($variant:ident),+ $(,)?}) => {
        #[derive(Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub(super) enum $wire { $($variant),+ }
        impl From<$domain> for $wire {
            fn from(value: $domain) -> Self { match value { $($domain::$variant => Self::$variant),+ } }
        }
        impl From<$wire> for $domain {
            fn from(value: $wire) -> Self { match value { $($wire::$variant => Self::$variant),+ } }
        }
    };
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum WireTerminalCause {
    CredentialRevoked,
    Denied,
    Cancelled,
    Expired,
    Restarted,
}
impl From<TerminalCause> for WireTerminalCause {
    fn from(value: TerminalCause) -> Self {
        match value {
            TerminalCause::CredentialRevoked => Self::CredentialRevoked,
            TerminalCause::Denied => Self::Denied,
            TerminalCause::Cancelled | TerminalCause::SignedOut => Self::Cancelled,
            TerminalCause::Expired => Self::Expired,
            TerminalCause::Restarted => Self::Restarted,
        }
    }
}
impl From<WireTerminalCause> for TerminalCause {
    fn from(value: WireTerminalCause) -> Self {
        match value {
            WireTerminalCause::CredentialRevoked => Self::CredentialRevoked,
            WireTerminalCause::Denied => Self::Denied,
            WireTerminalCause::Cancelled => Self::Cancelled,
            WireTerminalCause::Expired => Self::Expired,
            WireTerminalCause::Restarted => Self::Restarted,
        }
    }
}
mapped_enum!(WireAttemptFailure, AttemptFailure, {InvalidProof, ConnectionClosed, HandshakeDeadline, VerifierUnavailable});
mapped_enum!(WireIntroductionRefusal, IntroductionRefusal, {NotThisAccount, Unavailable, Busy, RecentlyDeclined, Invalid});
