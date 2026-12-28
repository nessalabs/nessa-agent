#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

fn main() {
    #[cfg(feature = "engine")]
    nessa_gateway_desk::terminal::engine_main();
    #[cfg(not(feature = "engine"))]
    {
        eprintln!("nessa-terminal-helper requires its engine feature");
        std::process::exit(1);
    }
}
