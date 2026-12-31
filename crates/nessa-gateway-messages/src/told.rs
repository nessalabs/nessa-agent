use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_contract_machines::shapes::{
    MessageAddress, MessageContact, MessageEntries, MessageEntry, MessageFile, MessageMember,
    MessageMoment, MessagePeople, MessagePerson, MessagePicture, MessagePictureKind,
    MessageReaction, MessageReactionKind, MessageTalk, MessageTalks, MessagesMissing,
};
use nessa_gateway_frame::fit;
use nessa_messages::{
    Address, Behind, Chat, File, From, Message, Missing, Moment, Part, Person, Picture,
    PictureKind, Reaction, ReactionKind,
};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde::Serialize;

use super::MOST_LISTED;

const MOST_OF_ONE: usize = 50;
const MOST_NAMES: usize = 5;
const LONGEST_NAME: usize = 256;
const LONGEST_GLIMPSE: usize = 200;
const LONGEST_TEXT: usize = 16_384;
const TEXT_ROOM: usize = 32_768;
const ROOM_OF_LIST: usize = 16_384;
const _: () = assert!(TEXT_ROOM + ROOM_OF_LIST + 8_192 < LISTED_ROOM_BYTES);
const PICTURE_ROOM: usize = LISTED_ROOM_BYTES - MOST_NAMES * (LONGEST_NAME * 6 + 8) - 128;

pub(super) fn contact(Behind { names, picture }: Behind) -> MessageContact {
    let complete = names.len() <= MOST_NAMES;
    let names = names.into_iter().take(MOST_NAMES);
    let picture = picture.map(|Picture { kind, bytes }| MessagePicture {
        kind: match kind {
            PictureKind::Jpeg => MessagePictureKind::Jpeg,
            PictureKind::Png => MessagePictureKind::Png,
        },
        data: STANDARD.encode(bytes),
    });
    MessageContact {
        complete,
        names: names.map(|name| cut(name, LONGEST_NAME)).collect(),
        picture: picture.filter(|picture| picture.data.len() <= PICTURE_ROOM),
    }
}

pub(super) fn cut(text: String, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => text[..end].to_owned(),
        None => text,
    }
}

const fn told_bytes(letter: char) -> usize {
    match letter {
        '\0'..='\u{1f}' => 6,
        '"' | '\\' => 2,
        _ => letter.len_utf8(),
    }
}

fn words(text: String) -> String {
    let mut told = 0;
    let end = text.char_indices().take(LONGEST_TEXT).find(|(_, letter)| {
        told += told_bytes(*letter);
        told > TEXT_ROOM
    });
    match end {
        Some((end, _)) => text[..end].to_owned(),
        None => cut(text, LONGEST_TEXT),
    }
}

pub(super) const fn missing(part: Missing) -> MessagesMissing {
    match part {
        Missing::Mac => MessagesMissing::Mac,
        Missing::FullDiskAccess => MessagesMissing::FullDiskAccess,
        Missing::Messages => MessagesMissing::Messages,
    }
}

fn moment(Moment { unix_ms, here }: Moment) -> MessageMoment {
    MessageMoment {
        unix_ms: u64::try_from(unix_ms).unwrap_or_default(),
        here,
    }
}

fn address(Address { address, label }: Address) -> MessageAddress {
    MessageAddress {
        address,
        label: label.map(|label| cut(label, LONGEST_NAME / 2)),
    }
}

fn at_most<T, U: Serialize>(all: Vec<T>, told: impl Fn(T) -> U) -> (Vec<U>, Option<u64>) {
    let total = all.len();
    let (kept, whole) = fit(
        all.into_iter().map(told).collect(),
        MOST_OF_ONE,
        ROOM_OF_LIST,
    );
    let more = (total - kept.len()) as u64;
    (kept, (!whole).then_some(more))
}

fn person(person: Person) -> MessagePerson {
    let (addresses, more_addresses) = at_most(person.addresses, address);
    MessagePerson {
        name: cut(person.name, LONGEST_NAME),
        addresses,
        more_addresses,
        last: person.last.map(moment),
    }
}

pub(super) fn people((people, all): (Vec<Person>, bool)) -> MessagePeople {
    let told = people.into_iter().map(person).collect();
    let (items, all_fit) = fit(told, MOST_LISTED, LISTED_ROOM_BYTES);
    MessagePeople {
        items,
        complete: all && all_fit,
    }
}

fn member((address, name): (String, Option<String>)) -> MessageMember {
    MessageMember {
        address,
        name: name.map(|name| cut(name, LONGEST_NAME)),
    }
}

fn chat(chat: Chat) -> MessageTalk {
    let (people, more_people) = at_most(chat.people, member);
    MessageTalk {
        talk_id: chat.id,
        name: cut(chat.name, LONGEST_NAME),
        group: chat.group,
        people,
        more_people,
        unread: chat.unread,
        last: chat.last.map(moment),
        newest: chat.newest.map(|newest| shortly(message(newest))),
    }
}

fn shortly(mut entry: MessageEntry) -> MessageEntry {
    let whole = entry.text.len();
    entry.text = cut(entry.text, LONGEST_GLIMPSE);
    if entry.text.len() < whole {
        entry.cut = Some(true);
    }
    let left_out = entry.files.len().saturating_sub(1) as u64;
    if left_out > 0 {
        entry.files.truncate(1);
        entry.more_files = Some(entry.more_files.unwrap_or_default() + left_out);
    }
    entry
}

pub(super) fn chats((chats, all): (Vec<Chat>, bool)) -> MessageTalks {
    let told = chats.into_iter().map(chat).collect();
    let (items, all_fit) = fit(told, MOST_LISTED, LISTED_ROOM_BYTES);
    MessageTalks {
        items,
        complete: all && all_fit,
    }
}

const fn reaction_kind(kind: ReactionKind) -> MessageReactionKind {
    match kind {
        ReactionKind::Loved => MessageReactionKind::Loved,
        ReactionKind::Liked => MessageReactionKind::Liked,
        ReactionKind::Disliked => MessageReactionKind::Disliked,
        ReactionKind::Laughed => MessageReactionKind::Laughed,
        ReactionKind::Emphasized => MessageReactionKind::Emphasized,
        ReactionKind::Questioned => MessageReactionKind::Questioned,
        ReactionKind::Other => MessageReactionKind::Other,
    }
}

fn reaction(Reaction { kind, emoji, to }: Reaction) -> MessageReaction {
    MessageReaction {
        kind: reaction_kind(kind),
        emoji,
        to,
    }
}

fn file(File { name, path }: File) -> MessageFile {
    MessageFile {
        name: cut(name, LONGEST_NAME),
        path,
    }
}

fn message(message: Message) -> MessageEntry {
    let from = match message.from {
        From::Me => None,
        From::Them { address, name } => Some(member((address, name))),
    };
    let (files, more_files) = at_most(message.files, file);
    let whole = message.text.len();
    let text = words(message.text);
    MessageEntry {
        message_id: message.id,
        talk_id: message.chat,
        talk_name: cut(message.chat_name, LONGEST_NAME),
        from_me: from.is_none(),
        from,
        at: moment(message.at),
        cut: (text.len() < whole).then_some(true),
        text,
        unread: message.unread,
        reaction: message.reaction.map(reaction),
        files,
        more_files,
    }
}

pub(super) fn messages(Part { items, next }: Part<Message>) -> MessageEntries {
    let newest_first = items.into_iter().map(message).collect();
    let (mut items, all_fit) = fit(newest_first, MOST_LISTED, LISTED_ROOM_BYTES);
    let oldest = items.last().map(|oldest| oldest.message_id.clone());
    items.reverse();
    MessageEntries {
        items,
        next: if all_fit { next } else { oldest },
    }
}
