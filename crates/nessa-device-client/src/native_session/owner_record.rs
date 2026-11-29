use super::{
    NativeCallError, NativeDeviceSession, NativeEnrollmentFailure, NativeOwnerStatus,
    NativePhoneStamp, NativeReadFailure, NativeReadStop,
};
use nessa_client_core::retained::{JoinedRecordDisposition, RecordPilotEndpoint};
use nessa_protocol::conversation::domain::ConversationId;
use std::{net::SocketAddr, sync::Arc};

#[doc(hidden)]
#[derive(uniffi::Enum)]
pub enum NativeOwnerRecordRoute {
    Direct,
    Relay { address: String },
}

#[doc(hidden)]
#[derive(uniffi::Enum)]
pub enum NativeOwnerRecordCatchUp {
    NoHeldCheckpoint,
    StatusOnly {
        status: Arc<NativeOwnerStatus>,
    },
    SelectionRefused {
        status: Arc<NativeOwnerStatus>,
        failure: Arc<NativeEnrollmentFailure>,
    },
    ReadFailed {
        status: Arc<NativeOwnerStatus>,
        failure: NativeReadFailure,
    },
    Page {
        status: Arc<NativeOwnerStatus>,
        downloaded: u64,
        pages: u64,
    },
}

impl NativeOwnerRecordRoute {
    fn relay(self) -> Result<Option<SocketAddr>, NativeCallError> {
        match self {
            Self::Direct => Ok(None),
            Self::Relay { address } => {
                let endpoint: SocketAddr = address
                    .parse()
                    .map_err(|_| NativeCallError::InvalidArgument)?;
                RecordPilotEndpoint::Relay(endpoint)
                    .validated_address()
                    .map(Some)
                    .map_err(|_| NativeCallError::InvalidArgument)
            }
        }
    }
}

#[uniffi::export]
impl NativeDeviceSession {
    #[doc(hidden)]
    pub fn catch_up_owner_record(
        &self,
        route: NativeOwnerRecordRoute,
        stamp: Arc<NativePhoneStamp>,
        conversation: String,
        stop: Arc<NativeReadStop>,
    ) -> Result<NativeOwnerRecordCatchUp, NativeCallError> {
        let relay = route.relay()?;
        let conversation =
            ConversationId::new(&conversation).map_err(|_| NativeCallError::InvalidArgument)?;
        let Some((initial, record)) = self.value.catch_up_profile_record(
            relay,
            conversation,
            &stamp.stamp(),
            stop.value.clone(),
        )?
        else {
            return Ok(NativeOwnerRecordCatchUp::NoHeldCheckpoint);
        };
        let status = Arc::new(NativeOwnerStatus { value: Ok(initial) });
        Ok(match record {
            JoinedRecordDisposition::StatusOnly => NativeOwnerRecordCatchUp::StatusOnly { status },
            JoinedRecordDisposition::SelectionRefused(value) => {
                NativeOwnerRecordCatchUp::SelectionRefused {
                    status,
                    failure: Arc::new(NativeEnrollmentFailure { value }),
                }
            }
            JoinedRecordDisposition::Page(Err(failure)) => NativeOwnerRecordCatchUp::ReadFailed {
                status,
                failure: failure.into(),
            },
            JoinedRecordDisposition::Page(Ok(progress)) => NativeOwnerRecordCatchUp::Page {
                status,
                downloaded: progress.downloaded,
                pages: progress.pages as u64,
            },
        })
    }
}

#[cfg(test)]
#[path = "../../tests/session/owner_record_bridge.rs"]
mod tests;
