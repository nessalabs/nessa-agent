//! Pure native enrollment JSON codec. It performs no physical framing or IO.
//! Domain constructors own identities, read class and consent correlation.
//! Syntax and envelope bounds are exercised through the public codec in
//! `tests/pairing/wire.rs`; the codec establishes no key proof or current authority.
#![deny(missing_docs)]
mod dto;
use super::status::DevicePairingStatus;
use crate::product::passive_read::{decode_scope, wire_scope};
use dto::{WireConsent, WirePublic, WireReply, WireRequest, WireStatus};
use nessa_auth::domain::{
    pairing::{
        AttemptId, AttemptOutcome, DisclosedConsent, IntroductionRefusal, OwnerPhoneRequestId,
        PairingError, PairingPhase, PairingRecord, PublicIntent, TerminalCause,
    },
    CredentialId, ResourceId,
};
use nessa_sync::replication::domain::Scope;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    borrow::Cow,
    error::Error,
    fmt::{Display, Formatter, Result as FmtResult},
    io::{Error as IoError, ErrorKind, Result as IoResult, Write},
};

/// Maximum bytes in a complete native enrollment JSON envelope, excluding framing.
/// This native representation policy is distinct from Auth's raw crypto-message
/// bound. JSON numeric arrays and metadata count toward this envelope.
/// `envelope_limits_apply_before_decode_and_during_encode` checks its boundary.
pub const MAX_ENROLLMENT_ENVELOPE_BYTES: usize = 4096;

/// Expected native representation refusals; physical IO is a separate owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeWireError {
    /// The complete encoded envelope exceeds the native representation bound.
    TooLarge,
    /// Unknown, malformed or contradictory current representation.
    Invalid,
    /// Public operation or protected consent contradicts canonical evidence.
    Correlation(PairingError),
}
impl Display for NativeWireError {
    fn fmt(&self, output: &mut Formatter<'_>) -> FmtResult {
        write!(output, "{self:?}")
    }
}
impl Error for NativeWireError {}
/// Bounded record operations selected for this connection.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordCarrierMode {
    /// Bind and read an advisory Head, without selecting Page.
    Head,
    /// Bind and read one bounded Page, including its advisory Head.
    Page,
    /// A live-capable peer can park one bounded page read from its durable position.
    LivePage,
}

/// Untrusted first-envelope selectors for the native v1 record carrier.
#[derive(Debug)]
pub struct RecordCarrierOpen {
    /// Issued credential identifier; the proved device key must own it.
    pub credential: CredentialId,
    /// Product receiver access epoch requested by this peer, not an origin epoch.
    pub access_epoch: u64,
    /// Selected scope, not evidence of physical source identity.
    pub scope: Scope,
    /// Advisory Head only or bounded Page.
    pub mode: RecordCarrierMode,
}

/// Untrusted account introduction: a phone signed in to Nessa Cloud asks to
/// be paired under the key it proves on this connection. The gateway's
/// introduction verifier, not this codec, checks the token and signature.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountIntroduction {
    /// Fresh attempt chosen by the phone; the claimed record's attempt.
    pub attempt: AttemptId,
    /// The issuer-signed phone token, exactly as the phone received it.
    pub phone_token: String,
    /// The phone's account key the token names.
    pub phone_key: [u8; 32],
    /// The name the phone shows for itself.
    pub device_name: String,
    /// The phone's platform.
    pub platform: String,
    /// When the phone signed the introduction, in Unix milliseconds.
    pub issued_at_ms: u64,
    /// The phone account key's signature over the introduction message.
    pub signature: [u8; 64],
}

/// Untrusted introduction of a phone that is signed in to Nessa Cloud, without
/// its token. The gateway looks the sign-in up in its own account's list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhoneOnListIntroduction {
    /// Fresh attempt chosen by the phone; the claimed record's attempt.
    pub attempt: AttemptId,
    /// The account the phone is signed in to.
    pub account: String,
    /// The phone's device id in that account's list.
    pub device: String,
    /// The phone's sign-in in that list.
    pub sign_in: String,
    /// The name the phone shows for itself.
    pub device_name: String,
    /// The phone's platform.
    pub platform: String,
    /// When the phone signed the introduction, in Unix milliseconds.
    pub issued_at_ms: u64,
    /// The signature by the phone's device key over the introduction message.
    pub signature: [u8; 64],
}

/// Decoded requests remain untrusted input until the runtime admission owner acts.
#[derive(Debug)]
pub enum NativePairingRequest {
    /// Public slot lookup for a new random attempt.
    Hello(AttemptId),
    /// Untrusted KE1 representation; later admission precedes physical server login.
    Begin {
        /// Exact opaque operation correlation.
        public: PublicIntent,
        /// Raw untrusted KE1 bytes; cryptographic validation belongs to Auth.
        request: Vec<u8>,
    },
    /// Untrusted KE3 for the later original-channel/retained-handshake consumer.
    Confirm {
        /// Exact opaque operation correlation.
        public: PublicIntent,
        /// Raw untrusted KE3 bytes for the retained original handshake.
        message: Vec<u8>,
    },
    /// Exact earlier attempt; fresh actual TLS possession is required by the owner.
    Status(PublicIntent),
    /// Read the exact earlier owner-phone original. The server must separately
    /// verify actual TLS key possession and the stored UUID/digest linkage.
    RecoverOwnerPhone {
        /// Original allocated request, not an invitation or credential.
        request_id: OwnerPhoneRequestId,
        /// Digest of the locally saved signed original.
        digest: [u8; 32],
    },
    /// Select the protected product session on this connection. Only a first
    /// envelope selects it; it carries no credential and grants nothing.
    OpenProduct,
    /// Select a guest product session of a linked organization's person on
    /// this connection. Only a first envelope selects it; the guest's signed
    /// statement is presented when the session authenticates.
    OpenGuest,
    /// Select the bounded record carrier on this proved native connection.
    OpenRecordCarrierV1(RecordCarrierOpen),
    /// Select discovery-key agreement on this connection. Only a first
    /// envelope selects it. Identifiers correlate an existing enrollment, never enroll.
    OpenDiscovery {
        /// Exact retained enrollment intent.
        public: PublicIntent,
        /// Issued identifier, not a bearer secret.
        credential: CredentialId,
    },
    /// Ask to be paired as a phone signed in to this gateway's Nessa Cloud
    /// account. Only a first envelope selects it; it creates a claimed
    /// enrollment that still waits for the owner's approval.
    Introduce(AccountIntroduction),
    /// The same ask by a phone on this gateway's own Nessa Cloud device list.
    IntroduceDevice(PhoneOnListIntroduction),
}
/// Client-side decoded enrollment state; no variant grants product access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NativePairingStatus {
    /// The original attempt may still claim; no terminal cause is invented.
    Pending(PublicIntent),
    /// Original failed/superseded attempt without private selectors.
    Unclaimed {
        /// Exact opaque operation correlation.
        public: PublicIntent,
        /// Original failed or superseded attempt outcome.
        outcome: AttemptOutcome,
        /// Original invitation terminal cause, if known.
        terminal: Option<TerminalCause>,
    },
    /// Claim before explicit owner consent.
    Claimed(Box<DisclosedConsent>),
    /// Explicit owner consent; staging/publication may still be pending.
    Approved(Box<DisclosedConsent>),
    /// Durable stage precedes physical receiver and registry publication.
    Staging(Box<DisclosedConsent>),
    /// Historical enrollment completion; each product request asks current authority.
    Active {
        /// Scope from the canonical confirmed enrollment projection.
        consent: Box<DisclosedConsent>,
        /// Historical issued credential identifier, not a bearer secret.
        credential: CredentialId,
        /// The receiver the gateway paired with the credential.
        receiver: ResourceId,
        /// That receiver's access epoch when this status was read.
        access_epoch: u64,
        /// The tunnel secret this device sends on every tunnel request.
        tunnel_secret: crate::tunnel::TunnelSecret,
    },
    /// Original claimed enrollment ended; it is not product authorization.
    Terminal {
        /// Scope from the canonical confirmed enrollment projection.
        consent: Box<DisclosedConsent>,
        /// First cause retained by the canonical invitation.
        cause: TerminalCause,
    },
}
impl NativePairingStatus {
    /// Exact operation correlation, including preclaim status.
    pub fn public(&self) -> PublicIntent {
        match self {
            Self::Pending(public) | Self::Unclaimed { public, .. } => *public,
            Self::Claimed(consent)
            | Self::Approved(consent)
            | Self::Staging(consent)
            | Self::Active { consent, .. }
            | Self::Terminal { consent, .. } => consent.public(),
        }
    }
    /// Disclosed scope when present. Its authenticity requires the later channel owner.
    pub fn consent(&self) -> Option<&DisclosedConsent> {
        match self {
            Self::Pending(_) | Self::Unclaimed { .. } => None,
            Self::Claimed(consent)
            | Self::Approved(consent)
            | Self::Staging(consent)
            | Self::Active { consent, .. }
            | Self::Terminal { consent, .. } => Some(consent),
        }
    }
    /// Ask the projection owner before replacing received same-operation evidence.
    pub fn correlate(
        &self,
        pending: PublicIntent,
        received: Option<&DisclosedConsent>,
    ) -> Result<(), NativeWireError> {
        match self.consent() {
            Some(consent) => consent
                .correlate(pending, received)
                .map_err(NativeWireError::Correlation),
            None if self.public() == pending && received.is_none() => Ok(()),
            None => Err(NativeWireError::Correlation(PairingError::Conflict)),
        }
    }
}
/// Decoded peer reply. Authentication comes from the complete native channel/PAKE.
#[derive(Debug)]
pub enum NativePairingReply {
    /// Public slot metadata contains no private owner or grant selectors.
    Hello(PublicIntent),
    /// Selected-library KE2 for the exact admitted operation.
    Challenge {
        /// Exact opaque operation correlation.
        public: PublicIntent,
        /// Raw KE2 bytes; decode does not establish validity.
        response: Vec<u8>,
    },
    /// Decoded enrollment status; authenticity remains with its channel consumer.
    Status(NativePairingStatus),
    /// Compact historical status for the exact signed original; successful
    /// decoding alone cannot authorize local issuance or product access.
    OwnerPhoneRecovery {
        /// Exact original request correlation.
        request_id: OwnerPhoneRequestId,
        /// Exact original signed-request digest.
        digest: [u8; 32],
        /// Existing complete canonical consent and enrollment projection.
        status: NativePairingStatus,
    },
    /// Redacted refusal; it does not authorize a pin/cache change.
    Refused,
    /// The v1 carrier was selected; exact physical binding still follows.
    RecordCarrierV1Accepted,
    /// The gateway refused an account introduction for this cause.
    IntroductionRefused(IntroductionRefusal),
}
/// Refuse oversized complete envelopes before decoding their syntax and domain values.
/// Decoded requests remain untrusted; no key proof or admission is established.
pub fn decode_request(bytes: &[u8]) -> Result<NativePairingRequest, NativeWireError> {
    let request: WireRequest = decode(bytes)?;
    match request {
        WireRequest::Hello { attempt } => Ok(NativePairingRequest::Hello(AttemptId::new(attempt))),
        WireRequest::Begin { public, request } => Ok(NativePairingRequest::Begin {
            public: public.into_domain()?,
            request: request.into_owned(),
        }),
        WireRequest::Confirm { public, message } => Ok(NativePairingRequest::Confirm {
            public: public.into_domain()?,
            message: message.into_owned(),
        }),
        WireRequest::Status { public } => Ok(NativePairingRequest::Status(public.into_domain()?)),
        WireRequest::RecoverOwnerPhone { request_id, digest } => {
            Ok(NativePairingRequest::RecoverOwnerPhone {
                request_id: OwnerPhoneRequestId::new(request_id)
                    .map_err(NativeWireError::Correlation)?,
                digest,
            })
        }
        WireRequest::OpenProduct {} => Ok(NativePairingRequest::OpenProduct),
        WireRequest::OpenGuest {} => Ok(NativePairingRequest::OpenGuest),
        WireRequest::OpenRecordCarrierV1 {
            credential,
            access_epoch,
            scope,
            mode,
        } => {
            if access_epoch == 0 {
                return Err(NativeWireError::Invalid);
            }
            Ok(NativePairingRequest::OpenRecordCarrierV1(
                RecordCarrierOpen {
                    credential: CredentialId::new(credential.into_owned())
                        .map_err(|_| NativeWireError::Invalid)?,
                    access_epoch,
                    scope: decode_scope(&scope).map_err(|_| NativeWireError::Invalid)?,
                    mode,
                },
            ))
        }
        WireRequest::OpenDiscovery { public, credential } => {
            Ok(NativePairingRequest::OpenDiscovery {
                public: public.into_domain()?,
                credential: CredentialId::new(credential.into_owned())
                    .map_err(|_| NativeWireError::Invalid)?,
            })
        }
        WireRequest::Introduce {
            attempt,
            phone_token,
            phone_key,
            device_name,
            platform,
            issued_at_ms,
            signature,
        } => Ok(NativePairingRequest::Introduce(AccountIntroduction {
            attempt: AttemptId::new(attempt),
            phone_token: phone_token.into_owned(),
            phone_key,
            device_name: device_name.into_owned(),
            platform: platform.into_owned(),
            issued_at_ms,
            signature: signature
                .as_ref()
                .try_into()
                .map_err(|_| NativeWireError::Invalid)?,
        })),
        WireRequest::IntroduceDevice {
            attempt,
            account,
            device,
            sign_in,
            device_name,
            platform,
            issued_at_ms,
            signature,
        } => Ok(NativePairingRequest::IntroduceDevice(
            PhoneOnListIntroduction {
                attempt: AttemptId::new(attempt),
                account: account.into_owned(),
                device: device.into_owned(),
                sign_in: sign_in.into_owned(),
                device_name: device_name.into_owned(),
                platform: platform.into_owned(),
                issued_at_ms,
                signature: signature
                    .as_ref()
                    .try_into()
                    .map_err(|_| NativeWireError::Invalid)?,
            },
        )),
    }
}
/// Encode a client request without retaining an unbounded serde output buffer.
pub fn encode_request(request: &NativePairingRequest) -> Result<Vec<u8>, NativeWireError> {
    let request = match request {
        NativePairingRequest::Hello(attempt) => WireRequest::Hello {
            attempt: *attempt.bytes(),
        },
        NativePairingRequest::Begin { public, request } => WireRequest::Begin {
            public: WirePublic::from_domain(*public),
            request: Cow::Borrowed(request),
        },
        NativePairingRequest::Confirm { public, message } => WireRequest::Confirm {
            public: WirePublic::from_domain(*public),
            message: Cow::Borrowed(message),
        },
        NativePairingRequest::Status(public) => WireRequest::Status {
            public: WirePublic::from_domain(*public),
        },
        NativePairingRequest::RecoverOwnerPhone { request_id, digest } => {
            WireRequest::RecoverOwnerPhone {
                request_id: *request_id.bytes(),
                digest: *digest,
            }
        }
        NativePairingRequest::OpenProduct => WireRequest::OpenProduct {},
        NativePairingRequest::OpenGuest => WireRequest::OpenGuest {},
        NativePairingRequest::OpenRecordCarrierV1(opening) => {
            if opening.access_epoch == 0 {
                return Err(NativeWireError::Invalid);
            }
            WireRequest::OpenRecordCarrierV1 {
                credential: Cow::Borrowed(opening.credential.as_str()),
                access_epoch: opening.access_epoch,
                scope: wire_scope(&opening.scope),
                mode: opening.mode,
            }
        }
        NativePairingRequest::OpenDiscovery { public, credential } => WireRequest::OpenDiscovery {
            public: WirePublic::from_domain(*public),
            credential: Cow::Borrowed(credential.as_str()),
        },
        NativePairingRequest::Introduce(introduction) => WireRequest::Introduce {
            attempt: *introduction.attempt.bytes(),
            phone_token: Cow::Borrowed(&introduction.phone_token),
            phone_key: introduction.phone_key,
            device_name: Cow::Borrowed(&introduction.device_name),
            platform: Cow::Borrowed(&introduction.platform),
            issued_at_ms: introduction.issued_at_ms,
            signature: Cow::Borrowed(&introduction.signature),
        },
        NativePairingRequest::IntroduceDevice(introduction) => WireRequest::IntroduceDevice {
            attempt: *introduction.attempt.bytes(),
            account: Cow::Borrowed(&introduction.account),
            device: Cow::Borrowed(&introduction.device),
            sign_in: Cow::Borrowed(&introduction.sign_in),
            device_name: Cow::Borrowed(&introduction.device_name),
            platform: Cow::Borrowed(&introduction.platform),
            issued_at_ms: introduction.issued_at_ms,
            signature: Cow::Borrowed(&introduction.signature),
        },
    };
    encode(&request)
}
/// Encode public metadata. The later query owner decides whether its slot is Available.
pub fn encode_hello(public: PublicIntent) -> Result<Vec<u8>, NativeWireError> {
    encode(&WireReply::Hello {
        public: WirePublic::from_domain(public),
    })
}
/// Encode raw KE2 bytes. Their validity belongs to the later retained-handshake owner.
pub fn encode_challenge(public: PublicIntent, response: &[u8]) -> Result<Vec<u8>, NativeWireError> {
    encode(&WireReply::Challenge {
        public: WirePublic::from_domain(public),
        response: Cow::Borrowed(response),
    })
}
/// Project trusted application status, checking claimed record correlation before encoding.
/// This function does not itself verify key possession or current authority.
pub fn encode_status(
    public: PublicIntent,
    status: &DevicePairingStatus,
) -> Result<Vec<u8>, NativeWireError> {
    with_status(public, status, |status| {
        encode(&WireReply::Status { status })
    })
}
/// Encode one complete compact recovery envelope using the same canonical
/// status projection and unchanged native byte bound as legacy enrollment.
/// The route owns fresh key/original/current-receiver evidence, not this codec.
pub fn encode_owner_phone_recovery(
    request_id: OwnerPhoneRequestId,
    digest: [u8; 32],
    public: PublicIntent,
    status: &DevicePairingStatus,
) -> Result<Vec<u8>, NativeWireError> {
    with_status(public, status, |status| {
        encode(&WireReply::OwnerPhoneRecovery {
            request_id: *request_id.bytes(),
            digest,
            status,
        })
    })
}
// WireConsent borrows a local canonical DisclosedConsent. Encoding inside this
// scope preserves that owner without allocating a second consent representation.
fn with_status(
    public: PublicIntent,
    status: &DevicePairingStatus,
    envelope: impl for<'a> FnOnce(WireStatus<'a>) -> Result<Vec<u8>, NativeWireError>,
) -> Result<Vec<u8>, NativeWireError> {
    let value = match status {
        DevicePairingStatus::Pending => WireStatus::Pending {
            public: WirePublic::from_domain(public),
        },
        DevicePairingStatus::Unclaimed { outcome, terminal } => {
            WireStatus::unclaimed(public, *outcome, *terminal)?
        }
        DevicePairingStatus::Claimed(record) => {
            let consent = DisclosedConsent::from_intent(public, record.intent())
                .map_err(NativeWireError::Correlation)?;
            return with_claimed(public, record, &consent, None, None, envelope);
        }
        DevicePairingStatus::Active {
            record,
            access_epoch,
            tunnel_secret,
        } => {
            let consent = DisclosedConsent::from_intent(public, record.intent())
                .map_err(NativeWireError::Correlation)?;
            return with_claimed(
                public,
                record,
                &consent,
                Some(*access_epoch),
                Some(tunnel_secret),
                envelope,
            );
        }
    };
    envelope(value)
}
/// Redacted refusal contains no diagnostic, private selector or password-dependent detail.
pub fn encode_refused() -> Result<Vec<u8>, NativeWireError> {
    encode(&WireReply::Refused {})
}
/// Encode an account introduction refusal; the cause says nothing about
/// whether, or to whom, this gateway is signed in.
pub fn encode_introduction_refused(cause: IntroductionRefusal) -> Result<Vec<u8>, NativeWireError> {
    encode(&WireReply::IntroductionRefused {
        cause: cause.into(),
    })
}
/// Encode explicit selection of the v1 carrier. Physical binding still follows.
pub fn encode_record_carrier_accepted() -> Result<Vec<u8>, NativeWireError> {
    encode(&WireReply::RecordCarrierV1Accepted {})
}
/// Decode a complete bounded peer reply through the domain projection/identity owners.
/// Successful decode alone does not authenticate the peer or authorize replacing prior scope.
pub fn decode_reply(bytes: &[u8]) -> Result<NativePairingReply, NativeWireError> {
    let reply: WireReply = decode(bytes)?;
    match reply {
        WireReply::Hello { public } => Ok(NativePairingReply::Hello(public.into_domain()?)),
        WireReply::Challenge { public, response } => Ok(NativePairingReply::Challenge {
            public: public.into_domain()?,
            response: response.into_owned(),
        }),
        WireReply::Status { status } => Ok(NativePairingReply::Status(status.into_domain()?)),
        WireReply::OwnerPhoneRecovery {
            request_id,
            digest,
            status,
        } => Ok(NativePairingReply::OwnerPhoneRecovery {
            request_id: OwnerPhoneRequestId::new(request_id)
                .map_err(NativeWireError::Correlation)?,
            digest,
            status: status.into_domain()?,
        }),
        WireReply::Refused {} => Ok(NativePairingReply::Refused),
        WireReply::RecordCarrierV1Accepted {} => Ok(NativePairingReply::RecordCarrierV1Accepted),
        WireReply::IntroductionRefused { cause } => {
            Ok(NativePairingReply::IntroductionRefused(cause.into()))
        }
    }
}
/// `access_epoch` is the current epoch an Active status carries, and only an
/// Active status: the record's phase and its presence must agree.
fn with_claimed(
    public: PublicIntent,
    record: &PairingRecord,
    consent: &DisclosedConsent,
    access_epoch: Option<u64>,
    tunnel_secret: Option<&crate::tunnel::TunnelSecret>,
    envelope: impl for<'a> FnOnce(WireStatus<'a>) -> Result<Vec<u8>, NativeWireError>,
) -> Result<Vec<u8>, NativeWireError> {
    if PublicIntent::from_record(record, public.attempt()).map_err(NativeWireError::Correlation)?
        != public
        || record
            .claim_binding()
            .is_none_or(|(attempt, _)| attempt != public.attempt())
    {
        return Err(NativeWireError::Correlation(PairingError::Conflict));
    }
    let consent = WireConsent::from_domain(consent);
    let status = match (record.phase(), access_epoch) {
        (PairingPhase::Available, _)
        | (PairingPhase::Active, None)
        | (
            PairingPhase::Claimed
            | PairingPhase::Approved
            | PairingPhase::Staging
            | PairingPhase::Terminal,
            Some(_),
        ) => return Err(NativeWireError::Invalid),
        (PairingPhase::Claimed, None) => WireStatus::Claimed { consent },
        (PairingPhase::Approved, None) => WireStatus::Approved { consent },
        (PairingPhase::Staging, None) => WireStatus::Staging { consent },
        (PairingPhase::Active, Some(access_epoch)) => WireStatus::Active {
            consent,
            credential: record
                .credential()
                .ok_or(NativeWireError::Invalid)?
                .as_str()
                .into(),
            receiver: record
                .receiver_binding()
                .ok_or(NativeWireError::Invalid)?
                .0
                .as_str()
                .into(),
            access_epoch,
            tunnel_secret: tunnel_secret
                .ok_or(NativeWireError::Invalid)?
                .encode()
                .into(),
        },
        (PairingPhase::Terminal, None) => WireStatus::Terminal {
            consent,
            cause: record.terminal().ok_or(NativeWireError::Invalid)?.0.into(),
        },
    };
    envelope(status)
}
fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, NativeWireError> {
    if bytes.len() > MAX_ENROLLMENT_ENVELOPE_BYTES {
        return Err(NativeWireError::TooLarge);
    }
    serde_json::from_slice(bytes).map_err(|_| NativeWireError::Invalid)
}
fn encode(value: &impl Serialize) -> Result<Vec<u8>, NativeWireError> {
    let mut writer = BoundedFrame {
        bytes: Vec::with_capacity(MAX_ENROLLMENT_ENVELOPE_BYTES),
    };
    serde_json::to_writer(&mut writer, value).map_err(|error| {
        if error.io_error_kind() == Some(ErrorKind::WriteZero) {
            NativeWireError::TooLarge
        } else {
            NativeWireError::Invalid
        }
    })?;
    Ok(writer.bytes)
}
struct BoundedFrame {
    bytes: Vec<u8>,
}
impl Write for BoundedFrame {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        if bytes.len() > MAX_ENROLLMENT_ENVELOPE_BYTES - self.bytes.len() {
            return Err(IoError::from(ErrorKind::WriteZero));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> IoResult<()> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../tests/pairing/wire.rs"]
mod tests;
