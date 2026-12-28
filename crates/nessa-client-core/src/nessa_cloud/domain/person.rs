/// Whose account the phone is signed in to, to show on screen. Neither part is
/// an id: both can change, and either may be missing.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CloudPerson {
    /// The name they gave.
    pub name: Option<String>,
    /// An address they proved is theirs.
    pub email: Option<String>,
}
