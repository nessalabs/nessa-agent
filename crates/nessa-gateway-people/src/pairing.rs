use nessa_conversation::application::{binding_of, ReceiverAuthority};
use nessa_conversation::domain::ReceiverBinding;
use nessa_gateway_frame::{Caller, Refused};
use nessa_product_values::SharedRefusal;
use nessa_session_view::read_scope::ReadRefusal;

pub(crate) async fn binding<E>(
    devices: &dyn ReceiverAuthority,
    caller: &Caller,
) -> Result<Option<ReceiverBinding>, Refused<E>> {
    let binding = binding_of(devices, caller.session().context()).await;
    binding.map_err(|refusal| {
        Refused::Shared(match refusal {
            ReadRefusal::Unauthorized => SharedRefusal::NotSignedIn,
            ReadRefusal::Unverifiable => SharedRefusal::Unavailable,
            ReadRefusal::WrongOwner
            | ReadRefusal::InvalidRequest
            | ReadRefusal::Forbidden
            | ReadRefusal::WrongReceiver
            | ReadRefusal::StaleEpoch => SharedRefusal::NotAllowed,
        })
    })
}
