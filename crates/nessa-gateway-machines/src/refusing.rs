use nessa_gateway_frame::Refused;

pub(crate) fn already_changed<E>(refused: Refused<E>) -> Refused<E> {
    match refused {
        Refused::Because(code) => Refused::Unknown(code),
        Refused::Shared(code) => Refused::UnknownShared(code),
        unknown => unknown,
    }
}
