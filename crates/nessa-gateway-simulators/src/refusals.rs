use nessa_contract_machines::methods::{
    SimulatorsCancelInstallError, SimulatorsDragError, SimulatorsFoldError, SimulatorsGetLookError,
    SimulatorsGetPictureError, SimulatorsGetScreenError, SimulatorsInstallError,
    SimulatorsListError, SimulatorsPressError, SimulatorsRepairError, SimulatorsSetLookError,
    SimulatorsStartError, SimulatorsStopError, SimulatorsTapError, SimulatorsTouchError,
    SimulatorsTurnError, SimulatorsTypeError, SimulatorsWatchError,
};
use nessa_contract_machines::shapes::{SimulatorFailedDetails, SimulatorsNotReadyDetails};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_simulators::application::SimulatorError as Why;

use super::told::{missing, short};

pub(super) struct Odd;

pub(super) struct Failed(pub(super) Why);

fn perhaps<E>(error: E, perhaps_done: bool) -> Refused<E> {
    if perhaps_done {
        Refused::Unknown(error)
    } else {
        Refused::Because(error)
    }
}

fn failed(words: String) -> SimulatorFailedDetails {
    SimulatorFailedDetails {
        reason: short(words),
    }
}

macro_rules! refuses {
    ($($error:ident { $($why:ident => $code:ident)* } $(cut $stopped:ident)? $(off $touch_off:ident)? $(never { $($never:pat_param)|+ })?;)*) => {$(
        impl From<Odd> for Refused<$error> {
            fn from(Odd: Odd) -> Self {
                Self::Shared(SharedRefusal::InvalidRequest)
            }
        }

        impl From<Failed> for Refused<$error> {
            fn from(Failed(why): Failed) -> Self {
                match why {
                    Why::NotReady(part) => {
                        let details = SimulatorsNotReadyDetails { missing: missing(part) };
                        Self::Because($error::SimulatorsNotReady(details))
                    }
                    Why::NotFound => Self::Because($error::SimulatorNotFound),
                    Why::RequestReused => Self::Shared(SharedRefusal::RequestReused),
                    Why::Busy => Self::Shared(SharedRefusal::Busy),
                    Why::Failed { words, perhaps_done } => {
                        perhaps($error::SimulatorFailed(failed(words)), perhaps_done)
                    }
                    $(Why::Stopped { perhaps_done } => perhaps($error::$stopped, perhaps_done),)?
                    $(Why::TouchOff { perhaps_done } => perhaps($error::$touch_off, perhaps_done),)?
                    $(Why::$why => Self::Because($error::$code),)*
                    $($($never)|+ => Self::UnknownShared(SharedRefusal::Unavailable),)?
                }
            }
        }
    )*};
}

refuses! {
    SimulatorsGetScreenError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsGetPictureError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsWatchError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsStartError {} cut SimulatorStopped never { Why::Off | Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsStopError {} never { Why::Off | Why::ElementGone | Why::TouchOff { .. } | Why::Stopped { .. } };
    SimulatorsTapError {
        Off => SimulatorOff
        ElementGone => SimulatorElementGone
    } cut SimulatorStopped off SimulatorTouchOff;
    SimulatorsDragError { Off => SimulatorOff } cut SimulatorStopped off SimulatorTouchOff never { Why::ElementGone };
    SimulatorsTypeError { Off => SimulatorOff } cut SimulatorStopped off SimulatorTouchOff never { Why::ElementGone };
    SimulatorsTouchError { Off => SimulatorOff } cut SimulatorStopped off SimulatorTouchOff never { Why::ElementGone };
    SimulatorsFoldError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsTurnError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsGetLookError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsSetLookError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsRepairError { Off => SimulatorOff } cut SimulatorStopped never { Why::ElementGone | Why::TouchOff { .. } };
    SimulatorsPressError { Off => SimulatorOff } cut SimulatorStopped off SimulatorTouchOff never { Why::ElementGone };
}

impl From<Failed> for Refused<SimulatorsListError> {
    fn from(Failed(why): Failed) -> Self {
        match why {
            Why::Failed { words, .. } => {
                Self::Because(SimulatorsListError::SimulatorFailed(failed(words)))
            }
            _ => Self::Shared(SharedRefusal::Unavailable),
        }
    }
}

impl From<Odd> for Refused<SimulatorsInstallError> {
    fn from(Odd: Odd) -> Self {
        Self::Shared(SharedRefusal::InvalidRequest)
    }
}

impl From<Failed> for Refused<SimulatorsInstallError> {
    fn from(Failed(why): Failed) -> Self {
        match why {
            Why::NotReady(part) => {
                let details = SimulatorsNotReadyDetails {
                    missing: missing(part),
                };
                Self::Because(SimulatorsInstallError::SimulatorsNotReady(details))
            }
            Why::Busy => Self::Shared(SharedRefusal::Busy),
            Why::RequestReused => Self::Shared(SharedRefusal::RequestReused),
            Why::Failed {
                words,
                perhaps_done,
            } => perhaps(
                SimulatorsInstallError::SimulatorFailed(failed(words)),
                perhaps_done,
            ),
            _ => Self::UnknownShared(SharedRefusal::Unavailable),
        }
    }
}

impl From<Odd> for Refused<SimulatorsCancelInstallError> {
    fn from(Odd: Odd) -> Self {
        Self::Shared(SharedRefusal::InvalidRequest)
    }
}

impl From<Failed> for Refused<SimulatorsCancelInstallError> {
    fn from(Failed(why): Failed) -> Self {
        match why {
            Why::RequestReused => Self::Shared(SharedRefusal::RequestReused),
            Why::Failed {
                words,
                perhaps_done,
            } => perhaps(
                SimulatorsCancelInstallError::SimulatorFailed(failed(words)),
                perhaps_done,
            ),
            _ => Self::UnknownShared(SharedRefusal::Unavailable),
        }
    }
}
