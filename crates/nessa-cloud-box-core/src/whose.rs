#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    NoMachineYet,
    ThisMachine,
    AnotherMachine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claims {
    pub key_given_up: bool,
    pub box_with_its_key: Option<Saved>,
    pub box_with_its_id: bool,
    pub chat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    NobodysAnyMore,
    Boxs,
    ExtraOfABox,
    Chats,
    Unknown,
}

pub const fn whose(claims: Claims) -> Whose {
    if claims.key_given_up {
        return Whose::NobodysAnyMore;
    }
    if claims.box_with_its_id {
        return Whose::Boxs;
    }
    match claims.box_with_its_key {
        Some(Saved::NoMachineYet | Saved::ThisMachine) => Whose::Boxs,
        Some(Saved::AnotherMachine) => Whose::ExtraOfABox,
        None if claims.chat => Whose::Chats,
        None => Whose::Unknown,
    }
}
