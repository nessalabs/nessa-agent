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

#[test]
fn redirect_refused_maps_one_to_one_from_hosted_error() {
    use nessa_client_core::hosted::HostedError;

    assert_eq!(
        NativeHostedError::from(HostedError::RedirectRefused),
        NativeHostedError::RedirectRefused
    );
    assert_eq!(
        NativeHostedError::from(HostedError::Refused),
        NativeHostedError::Refused
    );
}

#[test]
fn sign_in_propagates_redirect_uri_callback_error() {
    use super::NativeHostedBrowser;

    struct FailingBrowser;
    impl NativeHostedBrowser for FailingBrowser {
        fn redirect_uri(&self) -> Result<String, NativeHostedError> {
            Err(NativeHostedError::RedirectRefused)
        }
        fn authenticate(&self, _url: String) -> Result<Option<String>, NativeHostedError> {
            Ok(None)
        }
    }

    struct EmptyKeychain;
    impl NativeHostedKeychain for EmptyKeychain {
        fn load(&self, _origin: String) -> Result<Option<Vec<u8>>, NativeHostedError> {
            Ok(None)
        }
        fn save(&self, _origin: String, _bytes: Vec<u8>) -> Result<(), NativeHostedError> {
            Ok(())
        }
    }

    let gateway = NativeHostedGateway::new(
        "https://callback-error.example.test".to_owned(),
        Arc::new(EmptyKeychain),
    )
    .unwrap();
    assert_eq!(
        gateway.sign_in(Arc::new(FailingBrowser)),
        Err(NativeHostedError::RedirectRefused)
    );
}

#[test]
fn sheet_wait_records_authenticate_callback_error() {
    use super::{NativeHostedBrowser, ReturnAddress, Sheet};
    use std::cell::RefCell;

    struct FailingAuthBrowser;
    impl NativeHostedBrowser for FailingAuthBrowser {
        fn redirect_uri(&self) -> Result<String, NativeHostedError> {
            Ok("nessa://callback".to_owned())
        }
        fn authenticate(&self, _url: String) -> Result<Option<String>, NativeHostedError> {
            Err(NativeHostedError::Unreachable)
        }
    }

    let browser = FailingAuthBrowser;
    let shown = RefCell::new(Some("https://idp.example.test/authorize".to_owned()));
    let error = RefCell::new(None);
    let mut sheet = Sheet {
        browser: &browser,
        redirect_uri: "nessa://callback".to_owned(),
        shown: &shown,
        error: &error,
    };
    assert!(sheet.wait("state").is_err());
    assert_eq!(error.into_inner(), Some(NativeHostedError::Unreachable));
}
