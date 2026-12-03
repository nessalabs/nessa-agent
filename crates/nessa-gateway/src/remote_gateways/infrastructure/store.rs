//! The list as one vault entry, `remote-gateways`, written whole.
use crate::remote_gateways::application::{RemoteStore, StoreFailure};
use crate::remote_gateways::domain::RemoteList;
use crate::secrets::{SecretStore, SecretUnavailable};
use std::sync::Arc;

pub struct VaultRemoteStore(pub Arc<dyn SecretStore>);

fn failure(problem: SecretUnavailable) -> StoreFailure {
    match problem {
        SecretUnavailable::Locked => StoreFailure::Locked,
        SecretUnavailable::Unavailable => StoreFailure::Unavailable,
    }
}

impl RemoteStore for VaultRemoteStore {
    fn load(&self) -> Result<RemoteList, StoreFailure> {
        match self.0.read().map_err(failure)? {
            None => Ok(RemoteList::default()),
            Some(bytes) => serde_json::from_slice(&bytes).map_err(|_| StoreFailure::Unavailable),
        }
    }

    fn save(&self, list: &RemoteList) -> Result<(), StoreFailure> {
        let bytes = zeroize::Zeroizing::new(
            serde_json::to_vec(list).map_err(|_| StoreFailure::Unavailable)?,
        );
        self.0.write(&bytes).map_err(failure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote_gateways::domain::NewRemote;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Memory(Mutex<Option<Vec<u8>>>, Option<SecretUnavailable>);

    impl SecretStore for Memory {
        fn read(&self) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, SecretUnavailable> {
            if let Some(problem) = self.1 {
                return Err(problem);
            }
            Ok(self.0.lock().unwrap().clone().map(zeroize::Zeroizing::new))
        }
        fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
            *self.0.lock().unwrap() = Some(bytes.to_vec());
            Ok(())
        }
        fn delete(&self) -> Result<(), SecretUnavailable> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    #[test]
    fn the_list_round_trips_and_a_locked_vault_says_so() {
        let store = VaultRemoteStore(Arc::new(Memory::default()));
        assert_eq!(store.load().unwrap(), RemoteList::default());
        let list = RemoteList::default()
            .add(
                NewRemote {
                    ssh_alias: "box".into(),
                    gateway_id: "g1".into(),
                    build_version: "0.2.2".into(),
                    credential: "c".into(),
                },
                "r1".into(),
                5000,
                1,
            )
            .unwrap()
            .list;
        store.save(&list).unwrap();
        assert_eq!(store.load().unwrap(), list);
        let locked = VaultRemoteStore(Arc::new(Memory(
            Mutex::default(),
            Some(SecretUnavailable::Locked),
        )));
        assert_eq!(locked.load(), Err(StoreFailure::Locked));
    }
}
