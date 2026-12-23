//! Foreign adapter for the disposable Swift relay verifier only.
use super::{NativeDeviceSession, NativePhoneStamp, NativeReadStop, NativeTranscript};
use crate::{failures::NativeCallError, session::JoinedRetainedRoute};
use nessa_client_core::retained::JoinedRecordDisposition;
use nessa_protocol::pairing::wire::NativePairingStatus;
use nessa_session_view::domain::ConversationId;
use std::{
    io::{self, BufRead, Read},
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use uuid::Uuid;

const MAX_LAUNCH_BYTES: u64 = 4096;
// A verifier child owns one fixture profile and consumes one host launch.
static LAUNCHED: AtomicBool = AtomicBool::new(false);

#[uniffi::export]
impl NativeDeviceSession {
    /// Open the profile selected by the disposable fixture host on inherited stdin.
    #[uniffi::constructor]
    pub fn open_joined_record_verifier() -> Result<Self, NativeCallError> {
        if LAUNCHED.swap(true, Ordering::AcqRel) {
            return Err(NativeCallError::InvalidArgument);
        }
        let mut line = Vec::new();
        io::stdin()
            .lock()
            .take(MAX_LAUNCH_BYTES)
            .read_until(b'\n', &mut line)
            .map_err(|_| NativeCallError::InvalidArgument)?;
        if line.last() != Some(&b'\n') {
            return Err(NativeCallError::InvalidArgument);
        }
        let (root, directory, relay, pin, conversation): (
            PathBuf,
            String,
            SocketAddr,
            Vec<u8>,
            String,
        ) = serde_json::from_slice(&line).map_err(|_| NativeCallError::InvalidArgument)?;
        if !root.is_absolute()
            || Path::new(&directory) != Path::new("device")
            || !relay.ip().is_loopback()
            || relay.port() == 0
        {
            return Err(NativeCallError::InvalidArgument);
        }
        let route = JoinedRetainedRoute {
            relay,
            pin: pin
                .try_into()
                .map_err(|_| NativeCallError::InvalidArgument)?,
            held_conversation: ConversationId::new(&conversation)
                .map_err(|_| NativeCallError::InvalidArgument)?,
        };
        // A direct connection to port zero is refused. The verifier has no tunnel.
        let refused = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let value = super::NativeSession::open(&root, Path::new(&directory), Some(refused), None)
            .map_err(NativeCallError::from)?;
        Ok(Self {
            value,
            verifier_route: Some(route),
        })
    }

    /// Return the downloaded position for one successful joined Page.
    pub fn joined_record_verifier_page(
        &self,
        stamp: Arc<NativePhoneStamp>,
        stop: Arc<NativeReadStop>,
    ) -> Result<u64, NativeCallError> {
        let route = self
            .verifier_route
            .as_ref()
            .ok_or(NativeCallError::InvalidArgument)?;
        let completion = self
            .value
            .catch_up_joined_record(
                route,
                &stamp.stamp(),
                route.held_conversation.clone(),
                stop.value.clone(),
            )
            .map_err(NativeCallError::from)?
            .ok_or(NativeCallError::InvalidArgument)?;
        match (
            completion.initial().enrollment(),
            completion.initial().purge(),
            completion.record(),
        ) {
            (
                Ok(NativePairingStatus::Active { .. }),
                None,
                JoinedRecordDisposition::Page(Ok(receipt)),
            ) if receipt.pages == 1 => Ok(receipt.downloaded),
            _ => Err(NativeCallError::InvalidArgument),
        }
    }

    /// Reopen and observe the fixture conversation through the same saved owner.
    pub fn joined_record_verifier_snapshot(
        &self,
        stamp: Arc<NativePhoneStamp>,
    ) -> Result<Arc<NativeTranscript>, NativeCallError> {
        let route = self
            .verifier_route
            .as_ref()
            .ok_or(NativeCallError::InvalidArgument)?;
        self.value
            .published_transcript(&stamp.stamp(), &route.held_conversation, Uuid::nil())
            .map(|value| Arc::new(NativeTranscript { value }))
            .map_err(Into::into)
    }
}
