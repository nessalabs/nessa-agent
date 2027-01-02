use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Address {
    pub address: String,
    pub label: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum PictureKind {
    Jpeg,
    Png,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Picture {
    pub kind: PictureKind,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub struct Behind {
    pub names: Vec<String>,
    pub picture: Option<Picture>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Moment {
    pub unix_ms: i64,
    pub here: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Person {
    pub name: String,
    pub addresses: Vec<Address>,
    pub last: Option<Moment>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum From {
    Me,
    Them {
        address: String,
        name: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum ReactionKind {
    Loved,
    Liked,
    Disliked,
    Laughed,
    Emphasized,
    Questioned,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Reaction {
    pub kind: ReactionKind,
    pub emoji: Option<String>,
    pub to: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct File {
    pub name: String,
    pub path: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Message {
    pub id: String,
    pub chat: String,
    pub chat_name: String,
    pub from: From,
    pub at: Moment,
    pub text: String,
    pub unread: bool,
    pub reaction: Option<Reaction>,
    pub files: Vec<File>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub group: bool,
    pub people: Vec<(String, Option<String>)>,
    pub unread: u64,
    pub last: Option<Moment>,
    pub newest: Option<Message>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Part<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}
