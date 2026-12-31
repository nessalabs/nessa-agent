use nessa_contract_machines::shapes::{
    MessageAddress, MessageEntries, MessageEntry, MessageFile, MessageMember, MessageMoment,
    MessagePeople, MessagePerson, MessageReaction, MessageReactionKind, MessageTalk, MessageTalks,
    MessagesMissing,
};
use nessa_gateway_frame::fit;
use nessa_messages::{
    Address, Chat, File, From, Message, Missing, Moment, Part, Person, Reaction, ReactionKind,
};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::MOST_LISTED;

const MOST_OF_ONE: usize = 50;
const LONGEST_NAME: usize = 256;
const LONGEST_TEXT: usize = 16_384;

pub(super) fn cut(text: String, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => text[..end].to_owned(),
        None => text,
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

fn at_most<T>(mut all: Vec<T>) -> (Vec<T>, Option<u64>) {
    let more = all.len().saturating_sub(MOST_OF_ONE) as u64;
    all.truncate(MOST_OF_ONE);
    (all, (more > 0).then_some(more))
}

fn person(person: Person) -> MessagePerson {
    let (addresses, more_addresses) = at_most(person.addresses);
    MessagePerson {
        name: cut(person.name, LONGEST_NAME),
        addresses: addresses.into_iter().map(address).collect(),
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
    let (people, more_people) = at_most(chat.people);
    MessageTalk {
        talk_id: chat.id,
        name: cut(chat.name, LONGEST_NAME),
        group: chat.group,
        people: people.into_iter().map(member).collect(),
        more_people,
        unread: chat.unread,
        last: chat.last.map(moment),
    }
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
    let (files, more_files) = at_most(message.files);
    let whole = message.text.len();
    let text = cut(message.text, LONGEST_TEXT);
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
        files: files.into_iter().map(file).collect(),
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
