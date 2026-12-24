use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use nessa_account_key::application::{KeyReaders, StillReads};
use nessa_account_key::domain::KeyServiceProblem;

#[derive(Default)]
pub struct ReadersOnceKnown(OnceLock<Weak<dyn KeyReaders>>);

impl ReadersOnceKnown {
    pub fn bind(&self, readers: &Arc<dyn KeyReaders>) {
        if self.0.set(Arc::downgrade(readers)).is_err() {
            tracing::error!("who reads a page's key was already bound; the first stays");
        }
    }
}

#[async_trait]
impl KeyReaders for ReadersOnceKnown {
    async fn still_reads(&self, key: &str, person: &str) -> Result<StillReads, KeyServiceProblem> {
        match self.0.get().and_then(Weak::upgrade) {
            Some(readers) => readers.still_reads(key, person).await,
            None => Ok(StillReads::NotKnownHere),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Zoe;

    #[async_trait]
    impl KeyReaders for Zoe {
        async fn still_reads(&self, _: &str, who: &str) -> Result<StillReads, KeyServiceProblem> {
            Ok(match who {
                "zoe" => StillReads::Yes,
                _ => StillReads::No,
            })
        }
    }

    #[tokio::test]
    async fn spec_shareddoc_010_readers_are_asked_while_somebody_keeps_them() {
        let known = ReadersOnceKnown::default();
        let ask = |who| known.still_reads("key", who);
        assert_eq!(ask("zoe").await, Ok(StillReads::NotKnownHere));
        let zoe: Arc<dyn KeyReaders> = Arc::new(Zoe);
        known.bind(&zoe);
        assert_eq!(ask("zoe").await, Ok(StillReads::Yes));
        assert_eq!(ask("max").await, Ok(StillReads::No));
        drop(zoe);
        assert_eq!(ask("max").await, Ok(StillReads::NotKnownHere));
    }
}
