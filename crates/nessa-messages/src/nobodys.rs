use async_trait::async_trait;

use crate::{
    Behind, Chat, Library, Message, Missing, NotKept, NotSent, Order, Orders, Outcome, Part,
    Person, Refused, Sender, Standing, Stood, Which,
};

pub struct NobodysMac;

impl Sender for NobodysMac {
    fn send(&self, _: &str, _: &str) -> Outcome {
        Outcome::NotSent(NotSent::NotOnThisComputer)
    }
}

pub struct NothingKept;

fn cannot_open() -> NotKept {
    NotKept("the record of what was sent can't be opened".to_owned())
}

#[async_trait]
impl Orders for NothingKept {
    async fn begin(&self, _: &Order, _: u64) -> Result<Standing, NotKept> {
        Err(cannot_open())
    }

    async fn stood(&self, _: &str, _: &str) -> Result<Stood, NotKept> {
        Err(cannot_open())
    }

    async fn ended(&self, _: &Order, _: &Outcome, _: u64) -> Result<(), NotKept> {
        Ok(())
    }

    async fn forget(&self, _: &str) -> Result<(), NotKept> {
        Ok(())
    }
}

const NONE: Refused = Refused::NotReady(Missing::Mac);

impl Library for NobodysMac {
    fn missing(&self) -> Result<Option<Missing>, Refused> {
        Ok(Some(Missing::Mac))
    }

    fn people(&self, _: &str, _: usize) -> Result<(Vec<Person>, bool), Refused> {
        Err(NONE)
    }

    fn behind(&self, _: &str) -> Result<Behind, Refused> {
        Err(NONE)
    }

    fn chats(&self, _: Option<&str>, _: bool, _: usize) -> Result<(Vec<Chat>, bool), Refused> {
        Err(NONE)
    }

    fn messages(&self, _: &Which) -> Result<Part<Message>, Refused> {
        Err(NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_messages_014_a_hosted_server_reads_nobodys_messages() {
        let library = NobodysMac;
        assert_eq!(library.missing(), Ok(Some(Missing::Mac)));
        assert_eq!(library.people("mia", 5), Err(NONE));
        assert_eq!(library.chats(None, false, 5), Err(NONE));
        assert_eq!(library.messages(&Which::default()), Err(NONE));
    }
}
