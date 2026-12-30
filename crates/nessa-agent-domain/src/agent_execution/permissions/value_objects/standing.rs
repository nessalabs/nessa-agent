/// Whose turn an execution is, as the host armed it when it was admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnStanding {
    /// The owner sent the message that started it.
    OwnerPresent,
    /// The owner's, started with nobody there: a schedule, an app, a helper.
    OwnerAway,
    /// Somebody else's, or an owner's whose membership may not use rules.
    Other,
}

impl TurnStanding {
    /// Whether the turn may use and be offered the owner's remembered rules.
    pub fn is_owner(self) -> bool {
        matches!(self, Self::OwnerPresent | Self::OwnerAway)
    }
}
