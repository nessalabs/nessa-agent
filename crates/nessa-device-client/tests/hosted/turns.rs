use super::{NativeHostedError, NativeHostedGateway, NativeHostedKeychain};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct GatedKeychain {
    entered: Mutex<Sender<()>>,
    release: Mutex<Receiver<()>>,
}
impl NativeHostedKeychain for GatedKeychain {
    fn load(&self, _origin: String) -> Result<Option<Vec<u8>>, NativeHostedError> {
        self.entered.lock().unwrap().send(()).unwrap();
        self.release.lock().unwrap().recv().unwrap();
        Ok(None)
    }
    fn save(&self, _origin: String, _bytes: Vec<u8>) -> Result<(), NativeHostedError> {
        Ok(())
    }
}

#[test]
fn gateways_built_apart_share_one_turn_per_origin() {
    let (entered_tx, entered) = channel();
    let (release, release_rx) = channel();
    let keychain: Arc<dyn NativeHostedKeychain> = Arc::new(GatedKeychain {
        entered: Mutex::new(entered_tx),
        release: Mutex::new(release_rx),
    });
    let origin = "https://turns.example.test";
    let first = NativeHostedGateway::new(origin.to_owned(), Arc::clone(&keychain)).unwrap();
    let second = NativeHostedGateway::new(origin.to_owned(), keychain).unwrap();

    let first_read = thread::spawn(move || first.signed_in());
    entered.recv().unwrap();
    let second_read = thread::spawn(move || second.signed_in());
    assert_eq!(
        entered.recv_timeout(Duration::from_millis(200)),
        Err(RecvTimeoutError::Timeout),
        "a second gateway over the same origin read the Keychain while the first held its turn"
    );

    release.send(()).unwrap();
    assert_eq!(first_read.join().unwrap(), Ok(false));
    entered.recv().unwrap();
    release.send(()).unwrap();
    assert_eq!(second_read.join().unwrap(), Ok(false));
}
