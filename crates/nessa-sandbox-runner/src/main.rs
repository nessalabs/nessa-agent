#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_sandbox_runner::{
    cli::{self, Command},
    composition,
};

#[tokio::main]
async fn main() {
    let command = match cli::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("nessa-sandbox-runner: {message}");
            std::process::exit(cli::EXIT_USAGE);
        }
    };
    let code = match command {
        Command::Digest { paths } => composition::digest(&paths),
        Command::Archive {
            paths,
            max_bytes,
            target,
        } => composition::archive(&paths, max_bytes, &target).await,
        Command::Run { paths } => composition::run(paths).await,
    };
    std::process::exit(code);
}
