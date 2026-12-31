use std::process::ExitCode;
fn main() -> ExitCode {
    nessa_sync_client::composition::run_read_only_example(std::env::args().skip(1).collect())
}
