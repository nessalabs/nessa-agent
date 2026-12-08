#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::io::{Read, Write};

use nessa_kms_aws::fake::{FakeKms, ACCESS_KEY, REGION, SECRET_KEY};

fn main() -> std::process::ExitCode {
    let mut arguments = std::env::args().skip(1);
    let mut keys = Vec::new();
    while let Some(argument) = arguments.next() {
        match (argument.as_str(), arguments.next()) {
            ("--key", Some(key)) => keys.push(key),
            _ => {
                let _ = writeln!(
                    std::io::stderr(),
                    "usage: nessa-fake-kms --key ID [--key ID]"
                );
                return std::process::ExitCode::from(2);
            }
        }
    }
    let started = FakeKms::start(0).and_then(|fake| {
        for key in &keys {
            fake.add_key(key).map_err(std::io::Error::other)?;
        }
        Ok(fake)
    });
    let fake = match started {
        Ok(fake) => fake,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "nessa-fake-kms: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let line = format!(
        "{{\"endpoint\":\"{}\",\"accessKey\":\"{ACCESS_KEY}\",\"secretKey\":\"{SECRET_KEY}\",\"region\":\"{REGION}\"}}\n",
        fake.endpoint()
    );
    let mut output = std::io::stdout();
    if output
        .write_all(line.as_bytes())
        .and_then(|()| output.flush())
        .is_err()
    {
        return std::process::ExitCode::FAILURE;
    }
    let mut rest = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut rest);
    std::process::ExitCode::SUCCESS
}
