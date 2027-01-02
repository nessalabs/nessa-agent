use nessa_device_client::{
    NativeCloudError, NativeCloudKeychain, NativeDeviceSession, NativeHostedBrowser,
    NativeHostedError, NativeNessaCloud, NativeProductSession, CLOUD_CALLBACK,
};
use nessa_local_storage::create_directory_beneath;
use std::{
    env, fs,
    io::{self, BufRead},
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(Default)]
struct Keychain(Mutex<Option<Vec<u8>>>);
impl NativeCloudKeychain for Keychain {
    fn load(&self) -> Result<Option<Vec<u8>>, NativeCloudError> {
        Ok(self.0.lock().expect("keychain").clone())
    }
    fn save(&self, bytes: Vec<u8>) -> Result<(), NativeCloudError> {
        *self.0.lock().expect("keychain") = Some(bytes);
        Ok(())
    }
}

struct Sheet;
impl NativeHostedBrowser for Sheet {
    fn redirect_uri(&self) -> Result<String, NativeHostedError> {
        Ok(CLOUD_CALLBACK.to_owned())
    }
    fn authenticate(&self, url: String) -> Result<Option<String>, NativeHostedError> {
        println!("open {url}");
        Ok(line())
    }
}

fn line() -> Option<String> {
    io::stdin().lock().lines().next()?.ok()
}

fn called(open: Option<&NativeProductSession>, asked: &str) -> Result<String, String> {
    let mut words = asked.splitn(3, ' ').skip(1);
    let (Some(method), Some(params), Some(product)) = (words.next(), words.next(), open) else {
        return Err("a method, its values and a connection are needed".to_owned());
    };
    let ticket = product
        .request(method.to_owned(), params.to_owned())
        .map_err(|error| format!("{error:?}"))?;
    let response = ticket.wait().response_json();
    let response = response.map_err(|error| format!("{error:?}"))?;
    response.ok_or_else(|| "no answer".to_owned())
}

fn main() {
    let [_, config, root] = env::args()
        .collect::<Vec<_>>()
        .try_into()
        .expect("two paths");
    let config = fs::read_to_string(config).expect("the addresses of Nessa Cloud");
    let cloud = NativeNessaCloud::new(Arc::new(Keychain::default()), Some(config)).expect("cloud");
    create_directory_beneath(Path::new(&root), Path::new("phone")).expect("a private folder");
    let session =
        NativeDeviceSession::open(root, "phone".to_owned(), None, None, false).expect("session");
    let mut open = None;
    while let Some(asked) = line() {
        let answer = match asked.as_str() {
            "connect" => session
                .open_product("test-phone".to_owned())
                .map_err(|error| format!("{error:?}"))
                .and_then(|product| {
                    let ready = product.wait_ready().map_err(|error| format!("{error:?}"));
                    open = Some(product);
                    ready.map(|_| "connected".to_owned())
                }),
            "hang-up" => match open.take() {
                Some(product) => product
                    .close()
                    .map(|()| "gone".to_owned())
                    .map_err(|error| format!("{error:?}")),
                None => Err("not connected".to_owned()),
            },
            asked if asked.starts_with("call ") => called(open.as_deref(), asked),
            "sign-in" => cloud
                .sign_in(Arc::new(Sheet), "Test phone".to_owned())
                .map(|_| "signed-in".to_owned())
                .map_err(|error| format!("{error:?}")),
            "devices" => cloud
                .devices()
                .map(|devices| format!("{}", devices.len()))
                .map_err(|error| format!("{error:?}")),
            "introduce" => cloud
                .devices()
                .map_err(|error| format!("{error:?}"))
                .and_then(|devices| {
                    devices
                        .into_iter()
                        .find_map(|device| device.computer)
                        .ok_or_else(|| "no computer".to_owned())
                })
                .and_then(|computer| {
                    session
                        .introduce(cloud.clone(), computer, "Test phone".to_owned())
                        .map(|receipt| format!("{:?}", receipt.phase()))
                        .map_err(|error| format!("{error:?}"))
                }),
            "status" => session
                .status()
                .map(|status| match (status.receipt(), status.failure()) {
                    (Some(receipt), _) => format!("{:?}", receipt.phase()),
                    _ => "failed".to_owned(),
                })
                .map_err(|error| format!("{error:?}")),
            _ => Err("unknown".to_owned()),
        };
        println!(
            "{}",
            answer.unwrap_or_else(|error| format!("error {error}"))
        );
    }
}
