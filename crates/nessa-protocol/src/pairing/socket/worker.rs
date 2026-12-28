use nessa_auth_pairing::application::pairing::PairingWorkerFault;
use tokio::task::JoinError;
pub fn worker_fault(error: JoinError) -> PairingWorkerFault {
    if error.is_panic() {
        PairingWorkerFault::Panic
    } else {
        PairingWorkerFault::Cancelled
    }
}
