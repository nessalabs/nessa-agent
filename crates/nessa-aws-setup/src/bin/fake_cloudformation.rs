#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_aws_setup::infrastructure::fake::{FakeCloudFormation, ACCESS_KEY, REGION, SECRET_KEY};
use std::io::{Read, Write};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let mut arguments = std::env::args().skip(1);
    let image = match (arguments.next().as_deref(), arguments.next()) {
        (Some("--host-image"), Some(image)) => image,
        _ => {
            let _ = writeln!(
                std::io::stderr(),
                "usage: nessa-fake-cloudformation --host-image AMI"
            );
            return std::process::ExitCode::from(2);
        }
    };
    let fake = match FakeCloudFormation::serve().await {
        Ok(fake) => fake,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "nessa-fake-cloudformation: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    fake.lock().host_image = Some(image);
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
