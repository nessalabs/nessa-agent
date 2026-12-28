#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_aws_setup::infrastructure::fake::{
    FakeCloudFormation, FakeZone, ACCESS_KEY, REGION, SECRET_KEY,
};
use std::io::{Read, Write};

const COMPANY: &str = "https://login.example.com/";

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let mut arguments = std::env::args().skip(1);
    let usage = || {
        let _ = writeln!(
            std::io::stderr(),
            "usage: nessa-fake-cloudformation --host-image AMI [--zone ID=NAME]"
        );
        std::process::ExitCode::from(2)
    };
    let image = match (arguments.next().as_deref(), arguments.next()) {
        (Some("--host-image"), Some(image)) => image,
        _ => return usage(),
    };
    let zone = match (arguments.next().as_deref(), arguments.next()) {
        (None, _) => None,
        (Some("--zone"), Some(zone)) => match zone.split_once('=') {
            Some((id, name)) if !id.is_empty() && !name.is_empty() => Some(FakeZone {
                id: id.to_owned(),
                name: name.to_owned(),
                private: false,
                records: Vec::new(),
            }),
            _ => return usage(),
        },
        _ => return usage(),
    };
    let fake = match FakeCloudFormation::serve().await {
        Ok(fake) => fake,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "nessa-fake-cloudformation: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    fake.lock().host_image = Some(image);
    fake.lock().company = Some(COMPANY.to_owned());
    fake.lock().zones.extend(zone);
    let line = serde_json::json!({
        "endpoint": fake.endpoint(),
        "accessKey": ACCESS_KEY,
        "secretKey": SECRET_KEY,
        "region": REGION,
    });
    let mut output = std::io::stdout();
    if writeln!(output, "{line}")
        .and_then(|()| output.flush())
        .is_err()
    {
        return std::process::ExitCode::FAILURE;
    }
    let waited = tokio::task::spawn_blocking(|| {
        let mut rest = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut rest);
    });
    let _ = waited.await;
    std::process::ExitCode::SUCCESS
}
