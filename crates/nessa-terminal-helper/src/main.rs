#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

fn main() {
    #[cfg(feature = "engine")]
    nessa_gateway::terminal::engine_main();
    #[cfg(not(feature = "engine"))]
    {
        eprintln!("nessa-terminal-helper requires its engine feature");
        std::process::exit(1);
    }
}
