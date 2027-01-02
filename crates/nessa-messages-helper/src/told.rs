use std::io::{self, Read, Write};

use nessa_messages::{
    Behind, Chat, Library, Message, Missing, Outcome, Part, Person, Refused, Sender, Which,
};
use serde::{Deserialize, Serialize};

use super::MOST_ASKED;

#[derive(Debug, Deserialize, Serialize)]
pub enum Ask {
    Missing,
    People {
        words: String,
        most: usize,
    },
    Behind {
        address: String,
    },
    Chats {
        words: Option<String>,
        unread: bool,
        most: usize,
    },
    Messages(Which),
    Send {
        to: String,
        text: String,
    },
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Answer {
    Missing(Result<Option<Missing>, Refused>),
    People(Result<(Vec<Person>, bool), Refused>),
    Behind(Result<Behind, Refused>),
    Chats(Result<(Vec<Chat>, bool), Refused>),
    Messages(Result<Part<Message>, Refused>),
    Sent(Outcome),
}

pub fn answer(
    library: &dyn Library,
    sender: &dyn Sender,
    input: impl Read,
    output: impl Write,
) -> io::Result<()> {
    let ask: Ask = serde_json::from_reader(input.take(MOST_ASKED))?;
    let answer = match ask {
        Ask::Missing => Answer::Missing(library.missing()),
        Ask::People { words, most } => Answer::People(library.people(&words, most)),
        Ask::Behind { address } => Answer::Behind(library.behind(&address)),
        Ask::Chats {
            words,
            unread,
            most,
        } => Answer::Chats(library.chats(words.as_deref(), unread, most)),
        Ask::Messages(which) => Answer::Messages(library.messages(&which)),
        Ask::Send { to, text } => Answer::Sent(sender.send(&to, &text)),
    };
    let mut output = io::BufWriter::new(output);
    serde_json::to_writer(&mut output, &answer)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use nessa_messages::{
        Address, File, From, Moment, NotSent, Picture, PictureKind, Reaction, ReactionKind, Time,
    };

    use super::*;

    struct Pretend;

    impl Sender for Pretend {
        fn send(&self, to: &str, text: &str) -> Outcome {
            assert_eq!((to, text), ("+16045550142", "On my way 🚲"));
            Outcome::NotSent(NotSent::NotAllowed)
        }
    }

    fn at() -> Moment {
        Moment {
            unix_ms: 1_767_139_200_000,
            here: "2026-12-30 16:00".to_owned(),
        }
    }

    fn said() -> Message {
        Message {
            id: "1".to_owned(),
            chat: "c".to_owned(),
            chat_name: "Mia".to_owned(),
            from: From::Them {
                address: "+16045550142".to_owned(),
                name: Some("Mia".to_owned()),
            },
            at: at(),
            text: "On my way 🚲\nsoon".to_owned(),
            unread: true,
            reaction: Some(Reaction {
                kind: ReactionKind::Loved,
                emoji: None,
                to: "0".to_owned(),
            }),
            files: vec![File {
                name: "map.png".to_owned(),
                path: None,
            }],
        }
    }

    impl Library for Pretend {
        fn missing(&self) -> Result<Option<Missing>, Refused> {
            Ok(Some(Missing::FullDiskAccess))
        }

        fn people(&self, words: &str, most: usize) -> Result<(Vec<Person>, bool), Refused> {
            assert_eq!((words, most), ("mia", 3));
            let address = Address {
                address: "+16045550142".to_owned(),
                label: Some("mobile".to_owned()),
            };
            let person = Person {
                name: "Mia".to_owned(),
                addresses: vec![address],
                last: Some(at()),
            };
            Ok((vec![person], false))
        }

        fn behind(&self, address: &str) -> Result<Behind, Refused> {
            let picture = Picture {
                kind: PictureKind::Jpeg,
                bytes: vec![0, 255],
            };
            Ok(Behind {
                names: vec![address.to_owned()],
                picture: Some(picture),
            })
        }

        fn chats(
            &self,
            words: Option<&str>,
            unread: bool,
            most: usize,
        ) -> Result<(Vec<Chat>, bool), Refused> {
            assert_eq!((words, unread, most), (Some("mia"), true, 3));
            Err(Refused::NotReady(Missing::Messages))
        }

        fn messages(&self, which: &Which) -> Result<Part<Message>, Refused> {
            assert_eq!(which, &asked());
            Ok(Part {
                items: vec![said()],
                next: Some("0".to_owned()),
            })
        }
    }

    fn asked() -> Which {
        Which {
            with: Some("Mia".to_owned()),
            since: Time::read("2026-12-30"),
            until: Time::read("2026-12-30 16:00"),
            unread: true,
            most: 3,
            ..Which::default()
        }
    }

    fn told(ask: &Ask) -> Answer {
        let mut said = Vec::new();
        let asked = serde_json::to_vec(ask).unwrap();
        answer(&Pretend, &Pretend, &asked[..], &mut said).unwrap();
        serde_json::from_slice(&said).unwrap()
    }

    #[test]
    fn spec_messages_015_what_the_app_says_arrives_unchanged() {
        assert_eq!(told(&Ask::Missing), Answer::Missing(Pretend.missing()));
        let (words, most) = ("mia".to_owned(), 3);
        let people = told(&Ask::People { words, most });
        assert_eq!(people, Answer::People(Pretend.people("mia", 3)));
        let address = "+16045550142".to_owned();
        let behind = told(&Ask::Behind { address });
        assert_eq!(behind, Answer::Behind(Pretend.behind("+16045550142")));
        let sent = told(&Ask::Send {
            to: "+16045550142".to_owned(),
            text: "On my way 🚲".to_owned(),
        });
        assert_eq!(sent, Answer::Sent(Outcome::NotSent(NotSent::NotAllowed)));
        let chats = told(&Ask::Chats {
            words: Some("mia".to_owned()),
            unread: true,
            most,
        });
        assert_eq!(chats, Answer::Chats(Pretend.chats(Some("mia"), true, 3)));
        let messages = told(&Ask::Messages(asked()));
        assert_eq!(messages, Answer::Messages(Pretend.messages(&asked())));
    }

    #[test]
    fn spec_messages_015_an_ask_that_is_none_gets_no_answer() {
        for odd in ["", "{}", r#"{"Messages":{"since":"soon"}}"#] {
            let mut said = Vec::new();
            assert!(
                answer(&Pretend, &Pretend, odd.as_bytes(), &mut said).is_err(),
                "{odd}"
            );
            assert!(said.is_empty());
        }
    }
}
